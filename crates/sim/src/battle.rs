//! Battle state, decisions, objectives and victory. Movement and combat have their own files.
use crate::ai;
use crate::api::*;
use crate::decisions::{Affairs, Duty};
use crate::field::{self, Hull, Nav};
use crate::kinds::Shell;
use crate::rng::Rng;
use crate::rules::Rules;
use crate::situations::*;
use crate::types::*;
use std::cmp::Ordering;

pub(crate) const DT: f32 = 1.0 / TICKS_PER_SECOND as f32;
const THINK_TICKS: u32 = TICKS_PER_SECOND / 2;
const COVER_SEARCH: f32 = 40.0;
/// A squad that stops this close to a low obstacle lines up behind it.
const SHELTER_REACH: f32 = 3.5;
/// How far from its destination a squad may settle to use cover.
const SHELTER_DRIFT: f32 = 6.0;

/// Private working state of a squad, indexed like `Battle::squads`.
pub(crate) struct State {
    /// The point the formation is built around.
    pub anchor: Pos,
    pub facing: Pos,
    /// Requested destination, before clamping and pathfinding.
    pub goal: Option<Pos>,
    /// Waypoints, next one last.
    pub path: Vec<Pos>,
    pub moving: bool,
    /// Low obstacle the squad shelters behind, and the direction to the threat.
    pub shelter: Option<(Obstacle, Pos)>,
    pub home: Pos,
    /// The carrier this squad is on its way to.
    pub boarding: Option<usize>,
    pub reboard_at: u32,
    /// Indices of visible enemy squads, nearest first.
    pub seen: Vec<usize>,
    /// Per soldier: seconds until ready to fire, current victim, way round an obstacle.
    pub reload: Vec<f32>,
    pub victim: Vec<Option<(usize, usize)>>,
    pub detour: Vec<Option<Pos>>,
    /// Ticks of the last shot fired and received.
    pub fired: Option<u32>,
    pub shot_at: Option<u32>,
    pub routs: u32,
    /// A vehicle pulling back after losing its nerve.
    pub withdrawing: bool,
    /// Decide at once and report it: the order changed or the squad rallied.
    pub fresh: bool,
    /// Explicit commander orders take precedence over stage changes.
    pub commanded: bool,
    pub kills: u32,
    /// Hits dealt, and those from outside the target's front.
    pub hits: u32,
    pub flank_hits: u32,
    pub departed: Option<bool>,
    pub duty: Option<Duty>,
    pub offered_terms: bool,
    pub evacuated: bool,
}

#[derive(Clone, Copy, Default)]
struct Capture {
    side: Option<Side>,
    seconds: f32,
    contested: bool,
}

pub struct Battle {
    pub(crate) tick: u32,
    pub(crate) rng: Rng,
    pub(crate) rules: Rules,
    name: String,
    pub(crate) terrain: Terrain,
    pub(crate) infantry_nav: Nav,
    pub(crate) walker_nav: Nav,
    pub(crate) vehicle_nav: Nav,
    objectives: Vec<Objective>,
    captures: Vec<Capture>,
    /// Sides that took an objective during the battle. A defender who starts as owner
    /// can't win just by standing still.
    has_captured: Vec<Side>,
    hold: Capture,
    /// Sorted by id.
    pub(crate) squads: Vec<Squad>,
    pub(crate) state: Vec<State>,
    events: Vec<Event>,
    pub(crate) shells: Vec<Shell>,
    pub(crate) affairs: Affairs,
    result: Option<BattleResult>,
    pub(crate) time_limit: u32,
    pub(crate) descent: bool,
    pub(crate) operations: Operations,
    pub(crate) destroyed: Vec<usize>,
    pub(crate) orbital_order: [Side; 2],
    pub(crate) strike: Option<crate::descent::Strike>,
    pub(crate) gunship: Option<crate::highwater::Run>,
}

fn mean(points: impl Iterator<Item = Pos>) -> Option<Pos> {
    let (sum, n) = points.fold((Pos::default(), 0.0), |(s, n), p| (s + p, n + 1.0));
    (n > 0.0).then(|| sum * (1.0 / n))
}

impl Operations {
    fn landing(&self, squad: &SquadSetup) -> Option<u32> {
        if squad.kind.is_vehicle() && !self.highwater {
            return None;
        }
        self.arrivals.iter().find_map(|&(id, tick)| (id == squad.id && tick > 0).then_some(tick))
    }
}

/// Future campaign landing zones must not turn the initial front or retreat direction.
fn front(squads: &[SquadSetup], side: Side, ops: &Operations) -> Pos {
    let deployed = squads.iter().filter(|s| ops.landing(s).is_none());
    let ours = mean(deployed.clone().filter(|s| s.side == side).map(|s| s.pos)).unwrap_or_default();
    let theirs = mean(deployed.filter(|s| s.side != side).map(|s| s.pos)).unwrap_or_default();
    let dir = (theirs - ours).normalized();
    if dir != Pos::default() {
        return dir;
    }
    Pos::new(0.0, if side == Side::League { 1.0 } else { -1.0 })
}

/// The point where a line from `p` along `dir` leaves the field.
fn edge(terrain: &Terrain, p: Pos, dir: Pos) -> Pos {
    let reach = |p: f32, d: f32, half: f32| {
        if d.abs() < 1e-4 { f32::MAX } else { ((half * d.signum() - p) / d).max(0.0) }
    };
    p + dir * reach(p.x, dir.x, terrain.half_size.x).min(reach(p.y, dir.y, terrain.half_size.y))
}

impl Battle {
    pub fn new(setup: BattleSetup, seed: u64) -> Self {
        Self::with_rules(setup, seed, Rules::standard())
    }

    pub fn with_rules(mut setup: BattleSetup, seed: u64, mut rules: Rules) -> Self {
        if setup.operations.highwater {
            crate::highwater::equip(&mut setup.squads, &mut rules);
        }
        setup.squads.sort_by_key(|s| s.id);
        let mut terrain = setup.terrain;
        let mut operations = setup.operations;
        if setup.descent {
            operations.orbital = [true, true];
        }
        // Keep the original indices, but remove ruins before navigation or deployment.
        for &index in &operations.ruins {
            if let Some(o) = terrain.obstacles.get_mut(index) {
                o.radius = 0.0;
            }
        }
        let nav = |kinds: &[UnitKind], least: f32| {
            let widest = setup.squads.iter().filter(|s| kinds.contains(&s.kind)).map(|s| s.stats.radius);
            Nav::new(&terrain, Hull::of(kinds[0], widest.fold(least, f32::max)))
        };
        use UnitKind::*;
        let infantry_nav = nav(&[Line, Skirmisher, Heavy, Support, Breacher], 0.4);
        let walker_nav = nav(&[Walker], 1.5);
        let vehicle_nav = nav(&[Siege, Carrier], 1.5);
        let fronts = [Side::League, Side::Synod].map(|s| front(&setup.squads, s, &operations));
        let mut rng = Rng::new(seed);
        let mut squads = Vec::new();
        let mut state = Vec::new();
        for s in setup.squads {
            let facing = fronts[usize::from(s.side == Side::Synod)];
            let count = s.stats.soldiers as usize;
            let hull = Hull::of(s.kind, s.stats.radius);
            let anchor = field::push_out(&terrain, s.pos, hull);
            let st = State {
                anchor,
                facing,
                goal: None,
                path: Vec::new(),
                moving: false,
                shelter: None,
                boarding: None,
                reboard_at: 0,
                home: field::push_out(&terrain, edge(&terrain, anchor, facing * -1.0), Hull { radius: hull.radius + 2.0, ..hull }),
                seen: Vec::new(),
                reload: (0..count).map(|_| rng.unit() * s.stats.fire_interval).collect(),
                victim: vec![None; count],
                detour: vec![None; count],
                fired: None,
                shot_at: None,
                routs: 0,
                withdrawing: false,
                fresh: true,
                commanded: false,
                kills: 0,
                hits: 0,
                flank_hits: 0,
                departed: None,
                duty: None,
                offered_terms: false,
                evacuated: false,
            };
            let soldiers = (0..count)
                .map(|i| {
                    let pos = field::push_out(&terrain, Self::slot(&s, &st, i, count), hull);
                    Soldier { pos, prev_pos: pos, facing, health: s.stats.health }
                })
                .collect();
            squads.push(Squad {
                order: s.order,
                arrival: if setup.descent {
                    crate::descent::arrival(s.id)
                } else {
                    operations.landing(&s)
                },
                setup: s,
                decision: None,
                morale: 1.0,
                suppression: 0.0,
                routed: false,
                carrier: None,
                exit: None,
                soldiers,
            });
            state.push(st);
        }
        Self {
            tick: 0,
            rng,
            rules,
            name: setup.name,
            descent: setup.descent,
            // A lone fleet takes the opening slot but never the absent side's slot.
            // Breakwater always opens with the League. No combat RNG is consumed.
            orbital_order: match operations.orbital {
                [false, true] => [Side::Synod, Side::League],
                [true, true] if !setup.descent && seed & 1 == 1 => [Side::Synod, Side::League],
                _ => [Side::League, Side::Synod],
            },
            operations,
            destroyed: Vec::new(),
            strike: None,
            gunship: None,
            terrain,
            infantry_nav,
            walker_nav,
            vehicle_nav,
            captures: vec![Capture::default(); setup.objectives.len()],
            objectives: setup.objectives,
            has_captured: Vec::new(),
            hold: Capture::default(),
            squads,
            state,
            events: Vec::new(),
            shells: Vec::new(),
            affairs: Affairs::default(),
            result: None,
            time_limit: setup.time_limit_seconds * TICKS_PER_SECOND,
        }
    }

    /// Advances one tick. Does nothing once the battle has ended or while it waits for an answer.
    pub fn step(&mut self) {
        if self.result.is_some() || self.affairs.pending.is_some() {
            return;
        }
        self.tick += 1;
        if !self.operations.arrivals.is_empty() || self.operations.orbital != [false, false] {
            self.advance_descent();
        }
        if self.highwater() {
            self.advance_highwater();
        }
        for i in 0..self.squads.len() {
            let due = self.tick.wrapping_add(self.squads[i].setup.id.0).is_multiple_of(THINK_TICKS);
            if (due || self.state[i].fresh) && self.squads[i].arrival.is_none()
                && self.squads[i].alive() > 0 && self.squads[i].exit.is_none() {
                self.look(i);
                self.think(i);
            }
        }
        self.move_all();
        self.load_and_carry();
        self.fire_all();
        self.tend_wounded();
        self.update_morale();
        self.update_objectives();
        self.update_decisions();
        if self.pending().is_none() {
            self.check_end();
        }
    }

    pub(crate) fn emit(&mut self, kind: EventKind) {
        self.events.push(Event { tick: self.tick, kind });
    }

    /// Alive, not riding in a carrier and still in the battle.
    pub(crate) fn on_field(&self, i: usize) -> bool {
        let s = &self.squads[i];
        s.arrival.is_none() && s.alive() > 0 && s.carrier.is_none() && s.exit.is_none()
    }

    pub(crate) fn kind(&self, i: usize) -> UnitKind {
        self.squads[i].setup.kind
    }

    pub(crate) fn is_vehicle(&self, i: usize) -> bool {
        self.kind(i).is_vehicle()
    }

    pub(crate) fn hull(&self, i: usize) -> Hull {
        Hull::of(self.kind(i), self.squads[i].setup.stats.radius)
    }

    pub(crate) fn nav(&self, i: usize) -> &Nav {
        match self.kind(i) {
            UnitKind::Walker => &self.walker_nav,
            UnitKind::Siege | UnitKind::Carrier => &self.vehicle_nav,
            _ => &self.infantry_nav,
        }
    }

    /// Share of the squad's full health that remains.
    pub(crate) fn strength(squad: &Squad) -> f32 {
        let full = squad.soldiers.len() as f32 * squad.setup.stats.health;
        let left: f32 = squad.soldiers.iter().map(|s| s.health.max(0.0)).sum();
        if full > 0.0 { left / full } else { 0.0 }
    }

    /// Up to four living soldiers spread over the squad, for sight checks.
    fn lookouts(squad: &Squad) -> Vec<Pos> {
        let living: Vec<Pos> = squad.soldiers.iter().filter(|s| s.health > 0.0).map(|s| s.pos).collect();
        let n = living.len().min(4);
        (0..n).map(|k| living[k * (living.len() - 1) / (n - 1).max(1)]).collect()
    }

    /// Refreshes what the squad sees and the cover it stands behind.
    fn look(&mut self, i: usize) {
        let me = &self.squads[i];
        let eyes = Self::lookouts(me);
        let centre = me.centre();
        let mut seen: Vec<(f32, usize)> = Vec::new();
        for (k, other) in self.squads.iter().enumerate().filter(|(k, s)| s.setup.side != me.setup.side && self.on_field(*k)) {
            let visible = Self::lookouts(other).iter().any(|&p| {
                eyes.iter().any(|&e| e.distance(p) <= me.setup.stats.sight && field::can_see(&self.terrain, e, p))
            });
            if visible {
                seen.push((other.centre().distance(centre), k));
            }
        }
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        let threat = seen.first().map(|&(_, k)| self.squads[k].centre());
        self.state[i].seen = seen.into_iter().map(|(_, k)| k).collect();
        self.take_shelter(i, threat);
    }

    /// Lines a stopped squad up behind the nearest low obstacle, if that keeps it close to
    /// where it was sent.
    fn take_shelter(&mut self, i: usize, threat: Option<Pos>) {
        self.state[i].shelter = None;
        let st = &self.state[i];
        if !st.path.is_empty() || self.is_vehicle(i) || !self.on_field(i) || st.boarding.is_some() {
            return;
        }
        let near = |o: &Obstacle| o.pos.distance(st.anchor) - o.radius;
        let nearest = self
            .low_cover(i)
            .filter(|o| near(o) < SHELTER_REACH)
            .min_by(|a, b| near(a).total_cmp(&near(b)));
        let Some(o) = nearest else { return };
        let dir = threat.map_or(st.facing, |t| (t - o.pos).normalized());
        let goal = st.goal.unwrap_or(st.anchor);
        self.state[i].shelter = Some((o, dir));
        let squad = &self.squads[i];
        let count = squad.alive();
        let slots = (0..count).map(|n| Self::slot(&squad.setup, &self.state[i], n, count));
        let centre = mean(slots).unwrap_or(goal);
        if centre.distance(goal) <= SHELTER_DRIFT {
            self.state[i].anchor = field::push_out(&self.terrain, centre, self.hull(i));
        } else {
            self.state[i].shelter = None;
        }
    }

    /// Low obstacles, and halted carriers of the squad's own side.
    fn low_cover(&self, i: usize) -> impl Iterator<Item = Obstacle> {
        let side = self.squads[i].setup.side;
        let halted = move |&k: &usize| self.squads[k].setup.side == side && !self.state[k].moving;
        let carriers = (0..self.squads.len()).filter(halted).filter_map(|k| self.carrier_hull(k));
        self.terrain.obstacles.iter().copied().filter(|o| !o.tall && o.radius > 0.0).chain(carriers)
    }

    fn think(&mut self, i: usize) {
        if self.squads[i].routed {
            return;
        }
        let decision = if let Some(task) = self.duty_decision(i) {
            task
        } else if self.state[i].withdrawing {
            self.withdrawal(i)
        } else {
            let view = self.view(i);
            ai::decide(&view, &mut self.rng)
        };
        let fresh = std::mem::take(&mut self.state[i].fresh);
        self.apply(i, decision, fresh);
    }

    /// The forced decision of a broken squad.
    pub(crate) fn withdrawal(&self, i: usize) -> Decision {
        let target = if self.squads[i].routed { None } else { self.state[i].seen.first() };
        Decision {
            stance: Stance::Retreat,
            move_to: Some(self.state[i].home),
            target: target.map(|&k| self.squads[k].setup.id),
            board: None,
            reason: Reason::MoraleBroken,
        }
    }

    /// Stores the decision with the destination the squad can really reach.
    pub(crate) fn apply(&mut self, i: usize, mut decision: Decision, report: bool) {
        let ride = decision.board.and_then(|id| self.ride(i, id));
        decision.board = ride.map(|c| self.squads[c].setup.id);
        if self.squads[i].carrier.is_some() && self.squads[i].carrier != decision.board {
            self.unload(i);
        }
        self.state[i].boarding = ride.filter(|_| self.squads[i].carrier.is_none());
        if self.squads[i].carrier.is_some() {
            decision.move_to = None;
        } else if let Some(c) = ride {
            let to = self.state[c].anchor;
            let path = self.nav(i).path(&self.terrain, self.state[i].anchor, to);
            let st = &mut self.state[i];
            (st.goal, st.path, st.shelter) = (Some(to), path, None);
            decision.move_to = Some(to);
        } else {
            let seeking_cover = self.descent && !report && self.squads[i].suppression >= self.rules.pinned
                && decision.reason == Reason::BetterCover
                && self.squads[i].decision.is_some_and(|d| d.reason == Reason::BetterCover);
            // Two moving patients on opposite sides of a pump shed can swap priority
            // every think tick. Finish rounding the obstruction before changing course.
            let rounding = self.highwater() && !report && self.kind(i) == UnitKind::Support
                && self.state[i].path.len() > 1 && decision.move_to.is_some()
                && decision.reason == Reason::SupportingAlly
                && self.squads[i].decision.is_some_and(|d| d.reason == Reason::SupportingAlly);
            if !rounding {
                self.set_goal(i, decision.move_to, seeking_cover);
            }
            decision.move_to = decision.move_to.map(|_| self.destination(i));
        }
        let changed = self.squads[i].decision.is_none_or(|d| {
            (d.stance, d.target, d.board, d.reason) != (decision.stance, decision.target, decision.board, decision.reason)
        });
        self.squads[i].decision = Some(decision);
        if changed || report {
            self.emit(EventKind::Decided { squad: self.squads[i].setup.id, decision });
        }
    }

    fn view(&self, i: usize) -> SquadView {
        let squad = &self.squads[i];
        let st = &self.state[i];
        let me = self.contact(i);
        let allies = (0..self.squads.len()).filter(|&k| {
            k != i && self.squads[k].setup.side == squad.setup.side && self.on_field(k)
        });
        let mut seen = st.seen.clone();
        seen.sort_unstable();
        let mut spotted = Vec::new();
        if squad.setup.kind == UnitKind::Siege {
            let mut others = self.seen_by_side(i);
            others.retain(|k| !seen.contains(k));
            others.sort_unstable();
            spotted = others.into_iter().map(|k| self.contact(k)).collect();
        }
        SquadView {
            me,
            side: squad.setup.side,
            traits: squad.setup.officer.traits,
            order: squad.order,
            previous: squad.decision.filter(|_| !st.fresh).map(|d| Decision {
                move_to: d.move_to.filter(|_| !st.path.is_empty()),
                ..d
            }),
            home: st.home,
            morale: squad.morale,
            suppression: squad.suppression,
            weapon_range: squad.setup.stats.range,
            min_range: if squad.setup.kind == UnitKind::Siege { self.rules.siege_min_range } else { 0.0 },
            carrier: squad.carrier,
            passenger: self.passenger(i).map(|k| (self.squads[k].setup.id, self.squads[k].order)),
            rides: self.rides(i),
            objectives: self.objectives.clone(),
            allies: allies.map(|k| self.contact(k)).collect(),
            enemies: seen.iter().map(|&k| self.contact(k)).collect(),
            spotted,
            cover: self.cover_near(i, me.pos),
        }
    }

    fn cover_near(&self, i: usize, me: Pos) -> Vec<Pos> {
        if self.is_vehicle(i) {
            return Vec::new();
        }
        let hull = self.hull(i);
        let threat = self.state[i].seen.first().map(|&k| self.squads[k].centre());
        let ahead = (me - self.state[i].home).normalized();
        let taken = |p: Pos| {
            (0..self.squads.len())
                .any(|k| {
                    k != i
                        && self.squads[k].setup.side == self.squads[i].setup.side
                        && self.on_field(k)
                        && self.destination(k).distance(p) < 4.0
                })
        };
        let low = self.low_cover(i).filter(|o| o.pos.distance(me) < COVER_SEARCH);
        let mut found: Vec<Pos> = low
            .map(|o| {
                let dir = threat.map_or(ahead, |t| (t - o.pos).normalized());
                field::push_out(&self.terrain, o.pos - dir * (o.radius + hull.radius + 0.8), hull)
            })
            .filter(|&p| !taken(p))
            .collect();
        found.sort_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
        found
    }

    fn contact(&self, i: usize) -> Contact {
        let squad = &self.squads[i];
        Contact {
            id: squad.setup.id,
            kind: squad.setup.kind,
            pos: squad.centre(),
            facing: self.state[i].facing,
            strength: Self::strength(squad),
            stance: squad.decision.map_or(Stance::Hold, |d| d.stance),
        }
    }

    fn update_objectives(&mut self) {
        for o in 0..self.objectives.len() {
            let spot = self.objectives[o];
            let present = |side: Side| {
                self.squads.iter().enumerate().any(|(i, s)| {
                    s.setup.side == side
                        && s.arrival.is_none()
                        && !self.guarding(i)
                        && !s.routed
                        && !s.setup.kind.is_vehicle()
                        && s.carrier.is_none()
                        && s.exit.is_none()
                        && s.soldiers.iter().any(|m| m.health > 0.0 && m.pos.distance(spot.pos) <= spot.radius)
                })
            };
            let (league, synod) = (present(Side::League), present(Side::Synod));
            let c = &mut self.captures[o];
            c.contested = league && synod;
            if c.contested {
                continue;
            }
            let taker = if league { Some(Side::League) } else { synod.then_some(Side::Synod) };
            let taker = taker.filter(|&s| spot.owner != Some(s));
            if taker.is_some() && (c.side == taker || c.side.is_none()) {
                c.side = taker;
                c.seconds += DT;
            } else {
                c.seconds -= DT;
                if c.seconds <= 0.0 {
                    (c.side, c.seconds) = (None, 0.0);
                }
            }
            if let Some(side) = taker.filter(|_| c.seconds >= self.rules.capture_time) {
                *c = Capture::default();
                self.objectives[o].owner = Some(side);
                if !self.has_captured.contains(&side) {
                    self.has_captured.push(side);
                }
                self.emit(EventKind::ObjectiveTaken { objective: o as u32, side });
            }
        }
        let holder = [Side::League, Side::Synod]
            .into_iter()
            .find(|&s| self.has_captured.contains(&s) && self.held(s) >= self.hold_requirement().0);
        let disputed = |s: Side| self.objectives.iter().zip(&self.captures).any(|(o, c)| o.owner == Some(s) && c.contested);
        if holder != self.hold.side {
            self.hold = Capture { side: holder, ..Capture::default() };
        } else if holder.is_some_and(|s| !disputed(s)) {
            self.hold.seconds += DT;
        }
    }

    /// Current objective points, including any stage bonus.
    pub fn held(&self, side: Side) -> usize {
        self.objectives.iter().enumerate().filter(|(_, o)| o.owner == Some(side))
            .map(|(index, _)| self.objective_weight(index)).sum()
    }

    pub(crate) fn fighting(&self, side: Side) -> impl Iterator<Item = &Squad> {
        // Carriers stay behind once their squads are out, so alone they would only run down the clock.
        self.squads.iter().filter(move |s| {
            s.setup.side == side
                && s.arrival.is_none()
                && s.setup.kind != UnitKind::Carrier
                && s.exit.is_none()
                && !s.routed
                && s.alive() > 0
                && Self::strength(s) >= self.rules.spent_strength
        })
    }

    pub(crate) fn check_end(&mut self) {
        let fighting = |side| self.fighting(side).next().is_some();
        let (winner, end) = match (fighting(Side::League), fighting(Side::Synod)) {
            (true, false) => (Some(Side::League), EndReason::Collapse),
            (false, true) => (Some(Side::Synod), EndReason::Collapse),
            (false, false) => (None, EndReason::Collapse),
            _ if self.hold.seconds >= self.rules.hold_time => (self.hold.side, EndReason::Objectives),
            _ if self.tick >= self.time_limit => {
                let winner = match self.held(Side::League).cmp(&self.held(Side::Synod)) {
                    Ordering::Greater => Some(Side::League),
                    Ordering::Less => Some(Side::Synod),
                    Ordering::Equal => None,
                };
                (winner, EndReason::TimeLimit)
            }
            _ => return,
        };
        self.close_decisions();
        let squads = (0..self.squads.len()).map(|i| self.squad_result(i, winner)).collect();
        self.destroyed.sort_unstable();
        self.result = Some(BattleResult {
            destroyed: std::mem::take(&mut self.destroyed),
            unlanded: self.squads.iter().filter(|s| s.arrival.is_some()).map(|s| s.setup.id).collect(),
            winner,
            end,
            seconds: self.tick / TICKS_PER_SECOND,
            squads,
            decisions: self.affairs.settled.clone(),
            consequences: self.affairs.consequences.clone(),
        });
        self.emit(EventKind::Ended { winner });
    }

    fn squad_result(&mut self, i: usize, winner: Option<Side>) -> SquadResult {
        let killed = self.rng.chance(self.rules.officer_death);
        let captured = self.rng.chance(self.rules.officer_capture);
        let squad = &self.squads[i];
        let captive = squad.exit == Some(Exit::Surrendered);
        let living = squad.alive() as u32;
        let survivors = if captive { 0 } else { living };
        let share = squad.soldiers.len() as f32 / survivors.max(1) as f32;
        let beaten = winner.is_some_and(|w| w != squad.setup.side) && (squad.routed || survivors == 0);
        let health = squad.soldiers.first().map_or(0.0, |s| s.health);
        let officer = if squad.arrival.is_some() {
            OfficerFate::Unhurt
        } else if self.state[i].evacuated || squad.exit == Some(Exit::Recovered) {
            OfficerFate::Wounded
        } else if !captive && health <= 0.0 && killed {
            OfficerFate::Killed
        } else if captive || beaten && captured {
            OfficerFate::Captured
        } else if health < squad.setup.stats.health * 0.5 {
            OfficerFate::Wounded
        } else {
            OfficerFate::Unhurt
        };
        SquadResult {
            id: squad.setup.id,
            side: squad.setup.side,
            started: squad.soldiers.len() as u32,
            survivors,
            health: if captive { 0.0 } else if squad.arrival.is_some() { 1.0 } else { Self::strength(squad) * share },
            kills: self.state[i].kills,
            routed: squad.routed,
            officer,
            captured: if captive { living } else { 0 },
            departed: self.state[i].departed,
            flanked: self.state[i].flank_hits * 2 > self.state[i].hits,
        }
    }

    /// Reject orders while waiting for an answer or for squads no longer in battle.
    pub fn set_order(&mut self, id: SquadId, order: Order) -> bool {
        let Some(i) = self.squads.iter().position(|s| s.setup.id == id) else { return false };
        if self.pending().is_some() || self.squads[i].arrival.is_some() || self.squads[i].exit.is_some() {
            return false;
        }
        self.state[i].commanded = true;
        if self.squads[i].order != order {
            self.squads[i].order = order;
            self.state[i].fresh = true;
        }
        true
    }

    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }
    pub fn objectives(&self) -> &[Objective] {
        &self.objectives
    }
    /// The side taking an objective and its progress from 0 to 1.
    pub fn capture(&self, objective: usize) -> Option<(Side, f32)> {
        let c = self.captures.get(objective)?;
        c.side.map(|s| (s, (c.seconds / self.rules.capture_time).min(1.0)))
    }
    /// The side about to win by holding most objectives, and the seconds left.
    pub fn countdown(&self) -> Option<(Side, f32)> {
        self.hold.side.map(|s| (s, (self.rules.hold_time - self.hold.seconds).max(0.0)))
    }
    /// How many objective points a side must hold to win early, and for how many seconds.
    pub fn hold_requirement(&self) -> (usize, f32) {
        let total: usize = (0..self.objectives.len()).map(|i| self.objective_weight(i)).sum();
        (total / 2 + 1, self.rules.hold_time)
    }
    /// Sorted by id.
    pub fn squads(&self) -> &[Squad] {
        &self.squads
    }
    pub fn squad(&self, id: SquadId) -> Option<&Squad> {
        self.squads.iter().find(|s| s.setup.id == id)
    }
    /// `None` while fighting, `Some(None)` for a draw.
    pub fn outcome(&self) -> Option<Option<Side>> {
        self.result.as_ref().map(|r| r.winner)
    }
    /// `None` while fighting.
    pub fn result(&self) -> Option<BattleResult> {
        self.result.clone()
    }
}
