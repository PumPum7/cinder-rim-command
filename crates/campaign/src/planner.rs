//! Plans a turn for an automated side through the same commands the player has, and with
//! the same sight.
use crate::campaign::{Campaign, capital};
use crate::intelligence::PressureTrend;
use crate::rules::*;
use crate::types::*;
use sim::{Side, SquadId, Traits, UnitKind};

/// Guess for an enemy world out of sight.
const UNKNOWN_POWER: f32 = 1.5;
/// Fleets below this share of their full strength go home, and stay until `FIT`.
const SPENT: f32 = 0.5;
const FIT: f32 = 0.8;
/// Materiel kept back for replacements.
const RESERVE: u32 = 3;

/// Rough fighting value; a full League line squad is 1.
fn power(squad: &Squad) -> f32 {
    let worth = match squad.kind {
        UnitKind::Line => 1.0,
        UnitKind::Skirmisher => 0.8,
        UnitKind::Heavy => 1.1,
        UnitKind::Walker => 2.0,
        UnitKind::Support | UnitKind::Carrier => 0.8,
        UnitKind::Breacher | UnitKind::Siege => 1.1,
    };
    // Synod squads cost more and fight better; see the battle tables in docs/campaign.md.
    let worth = if squad.side == Side::Synod { worth * 1.3 } else { worth };
    worth * squad.strength() * (1.0 + 0.05 * squad.rank() as f32)
}

fn total(squads: &[Squad]) -> f32 {
    squads.iter().map(power).sum()
}

/// One fleet while its orders are being decided.
struct Unit {
    id: FleetId,
    at: WorldId,
    power: f32,
    supply: u32,
    stalled: bool,
    traits: Traits,
    goal: Option<usize>,
}

struct Goal {
    at: WorldId,
    worth: f32,
    enemy: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Doctrine {
    Expeditionary,
    FurnaceSpear,
    Chainbreakers,
    IronRing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Posture {
    Normal,
    Guard,
    Consolidate,
}

#[derive(Clone, Copy)]
struct Strategy {
    doctrine: Doctrine,
    difficulty: Difficulty,
    posture: Posture,
}

#[derive(Clone, Copy)]
struct Approach {
    lanes: usize,
    next: Option<WorldId>,
}

impl Campaign {
    /// Public intelligence: stable for a campaign seed, independent of local observations.
    pub fn doctrine(&self, side: Side) -> &'static str {
        match self.seed_doctrine(side) {
            Doctrine::Expeditionary => "Expeditionary Command",
            Doctrine::FurnaceSpear => "Furnace Spear",
            Doctrine::Chainbreakers => "Chainbreak Covenant",
            Doctrine::IronRing => "Iron Ring",
        }
    }

    pub fn doctrine_hint(&self, side: Side) -> &'static str {
        match self.seed_doctrine(side) {
            Doctrine::Expeditionary => "Balances territorial gains against relief of threatened yards.",
            Doctrine::FurnaceSpear => "Favors assaults on muster yards and the enemy capital.",
            Doctrine::Chainbreakers => "Favors junctions whose loss would sever enemy supply.",
            Doctrine::IronRing => "Favors defending yards and consolidating nearby territory.",
        }
    }

    /// Public estimate of the enemy's adaptive doctrine, without naming its scouts or reserve.
    pub fn enemy_response(&self) -> Option<&'static str> {
        let side = enemy_of(self.player?);
        if self.planning_difficulty(side) != Difficulty::Veteran {
            return None;
        }
        let strategy = self.strategy(side, &self.threats(side));
        self.pressured_frontier(side, strategy, &self.supply_network(side))
            .map(|_| "Repeated contacts may draw a frontier reserve.")
    }

    fn seed_doctrine(&self, side: Side) -> Doctrine {
        if side == Side::League {
            return Doctrine::Expeditionary;
        }
        // A separate draw: this must not change existing battle or officer outcomes.
        match sim::rng::Rng::new(self.seed ^ 0xD0C7_21AE).next_u64() % 3 {
            0 => Doctrine::FurnaceSpear,
            1 => Doctrine::Chainbreakers,
            _ => Doctrine::IronRing,
        }
    }

    fn planning_difficulty(&self, side: Side) -> Difficulty {
        if side == Side::Synod { self.difficulty() } else { Difficulty::Standard }
    }

    fn strategy(&self, side: Side, threats: &[f32]) -> Strategy {
        let doctrine = self.seed_doctrine(side);
        let difficulty = self.planning_difficulty(side);
        let mut posture = Posture::Normal;
        if difficulty == Difficulty::Veteran {
            let home = &self.worlds[capital(side).0 as usize];
            if home.owner != Some(side) || threats[home.id.0 as usize] > total(&home.garrison) {
                posture = Posture::Guard;
            } else {
                let low_income = self.materiel(side) < RESERVE * 2 && self.output(side) <= self.upkeep(side);
                let running_dry = self.fleets.iter().any(|f| {
                    f.side == side && f.supply <= 1 && !self.in_supply(side, f.at)
                });
                if low_income || running_dry {
                    posture = Posture::Consolidate;
                }
            }
        }
        Strategy { doctrine, difficulty, posture }
    }

    /// Steady pressure means the same local count was observed on consecutive turns. This
    /// is evidence of sustained concentration, not knowledge of a fleet's orders or intent.
    fn pressured_frontier(&self, side: Side, strategy: Strategy, network: &[bool]) -> Option<WorldId> {
        if strategy.difficulty != Difficulty::Veteran || strategy.posture != Posture::Normal {
            return None;
        }
        self.front_intel(side).pressure.into_iter()
            .filter(|report| {
                report.contacts >= 2
                    && report.trend == PressureTrend::Steady
                    && self.turn.saturating_sub(report.last_seen) <= 1
                    && network[report.at.0 as usize]
                    // Leave battles on the world itself to ordinary relief planning.
                    && self.power_at(side, report.at) == 0.0
            })
            .max_by_key(|report| {
                let world = &self.worlds[report.at.0 as usize];
                (report.contacts, world.yard_works(), world.output, std::cmp::Reverse(world.id))
            })
            .map(|report| report.at)
    }

    /// Borrow at most one fit fleet, without giving up the last mobile command or exposing
    /// another pressured world. Keep the patrol within friendly supply and one jump away.
    fn screen_frontier(
        &mut self, side: Side, at: WorldId, units: &mut Vec<Unit>, threats: &[f32], network: &[bool],
    ) {
        if units.iter().filter(|unit| !unit.stalled).take(2).count() < 2 {
            return;
        }
        let nearby = self.neighbours(at);
        let reserve = units.iter().enumerate()
            .filter(|(_, unit)| {
                let i = unit.at.0 as usize;
                let safe_neighbor = nearby.contains(&unit.at) && threats[i] == 0.0;
                !unit.stalled && network[i] && (unit.at == at || safe_neighbor)
            })
            .min_by(|(_, a), (_, b)| {
                (a.at != at).cmp(&(b.at != at))
                    .then_with(|| a.power.total_cmp(&b.power))
                    .then_with(|| a.id.cmp(&b.id))
            });
        let Some((i, unit)) = reserve else { return };
        let order = if unit.at == at { FleetOrder::Hold } else { FleetOrder::Move(at) };
        if self.order_fleet(side, unit.id, order).is_ok() {
            units.remove(i);
        }
    }

    /// Gives `side` the orders an automated side would give itself: raises squads, fills
    /// fleets and moves them. Later commands override it.
    pub fn delegate_turn(&mut self, side: Side) -> Result<(), CommandError> {
        self.orders_phase()?;
        self.plan_turn(side);
        Ok(())
    }

    pub(crate) fn plan_turn(&mut self, side: Side) {
        self.maintain_worlds(side);
        self.invest_industry(side);
        self.plan_yards(side);
        self.plan_musters(side);
        self.plan_moves(side);
    }

    fn plan_yards(&mut self, side: Side) {
        // Cadet budgets an extra allotment for future repairs rather than expanding as fast.
        let reserve = if self.planning_difficulty(side) == Difficulty::Cadet { RESERVE + 3 } else { RESERVE };
        let mut yards: Vec<WorldId> =
            self.worlds.iter().filter(|w| w.yard_works() && w.owner == Some(side)).map(|w| w.id).collect();
        // The yard nearest the enemy's capital first.
        yards.sort_by_key(|&w| (self.lanes_to(side, w, capital(enemy_of(side))), w));
        for yard in yards {
            loop {
                let kind = self.wanted_kind(side);
                let coming: u32 = self
                    .worlds
                    .iter()
                    .filter(|w| w.owner == Some(side))
                    .flat_map(|w| &w.building)
                    .map(|b| upkeep(side, b.kind))
                    .sum();
                let sustainable = self.output(side) >= self.upkeep(side) + coming + upkeep(side, kind);
                let funds = self.materiel(side);
                let (cost, _) = build_cost(side, kind);
                let affordable = funds >= if sustainable { cost + reserve } else { (cost + reserve) * 2 };
                if !affordable || self.raise_squad(side, yard, kind).is_err() {
                    break;
                }
            }
        }
    }

    /// The kind furthest below its share of the army.
    fn wanted_kind(&self, side: Side) -> UnitKind {
        // In the order of `UnitKind::ALL`.
        let shares: [f32; 8] = match side {
            Side::League => [0.36, 0.14, 0.14, 0.08, 0.10, 0.08, 0.06, 0.04],
            Side::Synod => [0.30, 0.10, 0.14, 0.20, 0.08, 0.10, 0.05, 0.03],
        };
        let shares: Vec<(UnitKind, f32)> = UnitKind::ALL.into_iter().zip(shares).collect();
        let filled = |&(kind, share): &(UnitKind, f32)| {
            let ready = self.squads().filter(|s| s.side == side && s.kind == kind).count();
            let coming = self.worlds.iter().filter(|w| w.owner == Some(side)).flat_map(|w| &w.building);
            (ready + coming.filter(|b| b.kind == kind).count()) as f32 / share
        };
        shares.iter().min_by(|a, b| filled(a).total_cmp(&filled(b))).map_or(UnitKind::Line, |s| s.0)
    }

    /// Fills fleets from garrisons, joins small fleets, and forms new ones.
    fn plan_musters(&mut self, side: Side) {
        let split_commands = self.planning_difficulty(side) == Difficulty::Cadet;
        for w in 0..self.worlds.len() {
            let at = WorldId(w as u32);
            let here: Vec<FleetId> = self.fleets.iter()
                .filter(|f| f.side == side && f.at == at && !self.has_feint_order(side, f.id))
                .map(|f| f.id).collect();
            let merge_here = !split_commands || self.worlds[w].yard_works();
            for pair in here.windows(2).filter(|_| merge_here) {
                let ids = |id| -> Vec<SquadId> {
                    self.fleet(id).into_iter().flat_map(|f| &f.squads).map(|s| s.id).collect()
                };
                let moving = ids(pair[0]);
                if moving.len() + ids(pair[1]).len() > MAX_FLEET_SQUADS {
                    continue;
                }
                for squad in moving {
                    let _ = self.transfer(side, squad, Station::Fleet(pair[1]));
                }
            }
            if self.worlds[w].owner != Some(side) {
                continue;
            }
            let keep = match (self.worlds[w].capital_of == Some(side), self.worlds[w].yard_works()) {
                (true, _) => 2,
                (_, true) => 1,
                _ => 0,
            };
            let garrison = &self.worlds[w].garrison;
            let spare: Vec<SquadId> =
                garrison.iter().take(garrison.len().saturating_sub(keep)).map(|s| s.id).collect();
            let mut left = vec![];
            for squad in spare {
                if !here.iter().any(|&f| self.transfer(side, squad, Station::Fleet(f)).is_ok()) {
                    left.push(squad);
                }
            }
            if left.len() >= 2 {
                left.truncate(MAX_FLEET_SQUADS);
                // Fails when there are enough fleets; the squads then wait for room.
                let _ = self.form_fleet(side, at, &left);
            }
        }
    }

    fn plan_moves(&mut self, side: Side) {
        let mut units = self.fit_units(side);
        let threats = self.threats(side);
        let strategy = self.strategy(side, &threats);
        // Leave one fleet to finish each occupation; the rest can advance or return to supply.
        let mut securing = vec![false; self.worlds.len()];
        units.retain(|unit| {
            let i = unit.at.0 as usize;
            if self.worlds[i].occupation.is_some_and(|o| o.by == side) && !securing[i] {
                securing[i] = true;
                let _ = self.order_fleet(side, unit.id, FleetOrder::Hold);
                return false;
            }
            true
        });
        let network = self.supply_network(side);
        if let Some(at) = self.pressured_frontier(side, strategy, &network) {
            self.screen_frontier(side, at, &mut units, &threats, &network);
        }
        let goals = self.goals(side, strategy, &threats);
        let veteran = strategy.difficulty == Difficulty::Veteran;
        let cadet = strategy.difficulty == Difficulty::Cadet;
        let danger: Vec<_> = self.worlds.iter().map(|w| self.power_at(side, w.id)).collect();
        let supplied: Vec<_> = self.worlds.iter().map(|w| {
            network[w.id.0 as usize] || self.neighbours(w.id).into_iter().any(|id| network[id.0 as usize])
        }).collect();
        let approaches: Vec<Vec<_>> = units.iter().map(|u| {
            goals.iter().map(|g| {
                self.route(side, u.at, g.at).map_or(Approach { lanes: usize::MAX, next: None }, |route| {
                    Approach { lanes: route.len(), next: route.first().copied() }
                })
            }).collect()
        }).collect();


        // Take the best pairing of fleet and goal until every fleet has one.
        let mut committed = vec![0.0; goals.len()];
        for _ in 0..units.len() {
            let mut best: Option<(f32, usize, usize)> = None;
            for (u, unit) in units.iter().enumerate().filter(|(_, u)| u.goal.is_none()) {
                if veteran && unit.stalled {
                    continue;
                }
                let nerve = self.nerve(unit.traits, strategy.difficulty);
                for (g, goal) in goals.iter().enumerate() {
                    let approach = approaches[u][g];
                    if approach.lanes == usize::MAX || cadet && committed[g] > 0.0 {
                        continue;
                    }
                    let need = goal.enemy * nerve - committed[g];
                    let help = if committed[g] > 0.0 && need <= 0.0 {
                        0.0
                    } else {
                        (unit.power / need.max(0.1)).min(1.0)
                    };
                    let mut score = goal.worth * (0.1 + help) / (approach.lanes as f32 + 1.0);
                    if cadet {
                        if approach.lanes == 1 && unit.power < goal.enemy * nerve {
                            score *= 0.25;
                        } else if approach.lanes > 1 && goal.enemy > 0.0 {
                            // Prefer a safe gain now to a fight several jumps away.
                            score *= 0.8;
                        }
                    }
                    if veteran && let Some(next) = approach.next {
                        let i = next.0 as usize;
                        if !supplied[i] && (strategy.posture == Posture::Consolidate || unit.supply <= 1) {
                            score *= 0.5;
                        }
                        if approach.lanes > 1 && danger[i] * nerve > unit.power {
                            score *= 0.6;
                        }
                    }
                    if best.is_none_or(|(b, ..)| score > b) {
                        best = Some((score, u, g));
                    }
                }
            }
            let Some((_, u, g)) = best else { break };
            committed[g] += units[u].power;
            units[u].goal = Some(g);
        }

        // Veteran fleets synchronize their next jump, even if they are marching toward
        // different final objectives. A stalled or supply-bound fleet cannot promise support.
        let mut en_route = vec![0.0; self.worlds.len()];
        let mut waiting = vec![0.0; self.worlds.len()];
        let mut required = vec![0.0_f32; self.worlds.len()];
        if veteran {
            for (u, unit) in units.iter().enumerate() {
                let jump = unit.goal.and_then(|g| approaches[u][g].next.map(|next| (g, next)))
                    .filter(|&(_, next)| supplied[next.0 as usize] || unit.supply > 1);
                let Some((g, next)) = jump else {
                    waiting[unit.at.0 as usize] += unit.power;
                    continue;
                };
                let i = next.0 as usize;
                en_route[i] += unit.power;
                let enemy = if goals[g].at == next { goals[g].enemy } else { danger[i] };
                required[i] = required[i].max(enemy * self.nerve(unit.traits, strategy.difficulty));
            }
        }
        for (u, unit) in units.iter().enumerate() {
            let mut order = FleetOrder::Patrol;
            if let Some(g) = unit.goal {
                let goal = &goals[g];
                let approach = approaches[u][g];
                let nerve = self.nerve(unit.traits, strategy.difficulty);
                if let Some(next) = approach.next {
                    let i = next.0 as usize;
                    let go = if veteran {
                        (supplied[i] || unit.supply > 1) && en_route[i] + waiting[i] >= required[i]
                    } else if approach.lanes == 1 {
                        let gathered: f32 = units.iter().enumerate()
                            .filter(|(v, other)| other.goal == Some(g) && approaches[*v][g].lanes <= 1)
                            .map(|(_, other)| other.power).sum();
                        gathered >= goal.enemy * nerve
                    } else {
                        unit.power >= danger[i] * nerve
                    };
                    if go {
                        order = FleetOrder::Move(goal.at);
                    }
                }
            }
            let occupying = self.worlds[unit.at.0 as usize].occupation.is_some_and(|o| o.by == side);
            if order == FleetOrder::Patrol && occupying {
                order = FleetOrder::Hold;
            }
            let _ = self.order_fleet(side, unit.id, order);
        }
        if veteran && strategy.posture == Posture::Normal {
            self.plan_feint(side, &threats);
        }
    }

    /// Commit only a spare patrol on another front while a real assault is already ordered.
    fn plan_feint(&mut self, side: Side, threats: &[f32]) {
        let enemy = enemy_of(side);
        let advances: Vec<_> = self.fleets.iter().filter(|f| f.side == side).filter_map(|f| {
            let FleetOrder::Move(to) = f.order else { return None };
            if self.world(to)?.owner != Some(enemy) {
                return None;
            }
            self.route(side, f.at, to)?.first().copied()
        }).collect();
        if advances.is_empty() {
            return;
        }
        let diversion = self.fleets.iter().filter(|f| {
            f.side == side && f.order == FleetOrder::Patrol && threats[f.at.0 as usize] == 0.0
                && !self.worlds[f.at.0 as usize].yard_works()
        }).find_map(|f| {
            self.neighbours(f.at).into_iter().find(|&at| {
                let near = self.neighbours(at);
                advances.iter().all(|&advance| advance != at && !near.contains(&advance))
                    && self.can_order_feint(side, f.id, at).is_ok()
            }).map(|at| (f.id, at))
        });
        if let Some((fleet, toward)) = diversion {
            let _ = self.order_feint(side, fleet, toward);
        }
    }

    /// Sends spent fleets to refit and returns the rest.
    fn fit_units(&mut self, side: Side) -> Vec<Unit> {
        let network = self.supply_network(side);
        let refits: Vec<WorldId> = self
            .worlds
            .iter()
            .filter(|w| network[w.id.0 as usize] && (w.yard_works() || refit(side).anywhere))
            .map(|w| w.id)
            .collect();
        let mut units = vec![];
        for f in self.fleets.clone().into_iter().filter(|f| f.side == side) {
            if self.has_feint_order(side, f.id) {
                continue;
            }
            let health = f.strength() / f.squads.len().max(1) as f32;
            let hungry = f.supply <= 1 && !self.in_supply(side, f.at);
            let resting = refits.contains(&f.at) && health < FIT && self.materiel(side) > 0;
            if health < SPENT || hungry || resting {
                // Field replacements cannot repair hulls. A League fleet that would
                // still be unfit at full infantry strength needs a working yard.
                let hull_loss: f32 = f.squads.iter().filter(|s| s.kind.is_vehicle()).map(|s| 1.0 - s.strength()).sum();
                let needs_yard = hull_loss > (1.0 - FIT) * f.squads.len() as f32;
                let home = refits.iter().filter_map(|&at| {
                    let distance = self.route(side, f.at, at)?.len();
                    let field_only = needs_yard && !self.worlds[at.0 as usize].yard_works();
                    Some((field_only, distance, at))
                }).min();
                let order = home.map_or(FleetOrder::Hold, |(_, _, w)| FleetOrder::Move(w));
                let _ = self.order_fleet(side, f.id, order);
                continue;
            }
            let plain = Traits { aggression: 0.5, caution: 0.5, loyalty: 0.5, cunning: 0.5 };
            let traits = self.commander(&f).map_or(plain, |o| o.traits);
            units.push(Unit {
                id: f.id, at: f.at, power: total(&f.squads), supply: f.supply, stalled: f.stalled, traits, goal: None,
            });
        }
        units
    }

    /// Worlds to take, and own ones to relieve.
    fn goals(&self, side: Side, strategy: Strategy, threats: &[f32]) -> Vec<Goal> {
        let veteran = strategy.difficulty == Difficulty::Veteran;
        let cut_weight = match (strategy.doctrine, strategy.difficulty) {
            (Doctrine::Chainbreakers, Difficulty::Cadet) => 0.4,
            (Doctrine::Chainbreakers, _) => 1.0,
            (_, Difficulty::Veteran) => 0.6,
            _ => 0.0,
        };
        let cut_value = if cut_weight > 0.0 { self.supply_cuts(side) } else { vec![0.0; self.worlds.len()] };
        self.worlds.iter().filter_map(|w| {
            let i = w.id.0 as usize;
            let capital = w.capital_of.is_some();
            let visible = self.sees(side, w.id);
            let yard = if visible { w.yard_works() } else { w.yard };
            if w.owner == Some(side) {
                let occupied = w.occupation.is_some();
                let mut worth = if capital { 14.0 } else if yard { 6.0 } else { w.output as f32 + 2.0 };
                let enemy = if yard || veteran && capital {
                    threats[i] - total(&w.garrison)
                } else {
                    self.power_at(side, w.id)
                };
                if strategy.doctrine == Doctrine::IronRing {
                    worth += 1.5;
                }
                if strategy.posture == Posture::Guard {
                    worth += if capital { 10.0 } else { 3.0 };
                } else if strategy.posture == Posture::Consolidate {
                    worth += 2.0;
                }
                return ((yard || occupied || veteran && (capital || strategy.posture != Posture::Normal)) && enemy > 0.0)
                    .then_some(Goal { at: w.id, worth, enemy });
            }
            let neutral = w.owner.is_none();
            if side == Side::Synod && !visible && !neutral {
                // Scout nearby yards on Cadet. Veteran contests the wider frontier
                // for two council sittings before attempting a blind capital rush.
                let reach = match strategy.difficulty {
                    Difficulty::Cadet if yard && !capital => Some(2),
                    Difficulty::Standard if capital => Some(3),
                    Difficulty::Standard if yard => Some(2),
                    Difficulty::Veteran if !capital || self.turn > 8 => None,
                    _ => return None,
                };
                if let Some(limit) = reach
                    && !self.fleets.iter().any(|f| f.side == side && self.lanes_to(side, f.at, w.id) <= limit)
                {
                    return None;
                }
            }
            let mut worth = w.output as f32
                + if yard { 3.0 } else { 0.0 }
                + if capital { 5.0 } else { 0.0 }
                + if neutral { 1.0 } else { 0.0 };
            worth += match strategy.doctrine {
                Doctrine::FurnaceSpear if capital => 2.0,
                Doctrine::FurnaceSpear if yard => 1.0,
                Doctrine::IronRing if neutral => 1.0,
                _ => 0.0,
            };
            worth += cut_weight * cut_value[i];
            if strategy.difficulty == Difficulty::Cadet {
                worth *= if neutral { 1.2 } else if visible { 0.8 } else { 0.64 };
            }
            if strategy.posture == Posture::Guard {
                worth *= if w.capital_of == Some(side) { 2.0 } else { 0.8 };
            } else if strategy.posture == Posture::Consolidate && !neutral && w.capital_of != Some(side) {
                worth *= 0.8;
            }
            Some(Goal { at: w.id, worth, enemy: self.power_at(side, w.id) })
        }).collect()
    }

    /// Estimate collateral supply loss, not the value of the target itself. Ownership and the
    /// lane chart are public; beyond sight assume friendly-to-the-defender worlds are open and
    /// their charted yards work. Never use the actual enemy supply network or unseen damage.
    fn supply_cuts(&self, side: Side) -> Vec<f32> {
        let enemy = enemy_of(side);
        let visible: Vec<_> = self.worlds.iter().map(|w| self.sees(side, w.id)).collect();
        let owned = |w: &World| w.owner == Some(enemy);
        let open = |w: &World| owned(w) && (!visible[w.id.0 as usize] || w.occupation.is_none());
        let yard = |w: &World| if visible[w.id.0 as usize] { w.yard_works() } else { w.yard };
        let home = &self.worlds[capital(enemy).0 as usize];
        let sources: Vec<_> = if owned(home) {
            vec![home.id]
        } else {
            self.worlds.iter().filter(|w| owned(w) && yard(w)).map(|w| w.id).collect()
        };
        let network = |cut: Option<WorldId>| {
            let mut result = vec![false; self.worlds.len()];
            let mut pending = sources.clone();
            while let Some(at) = pending.pop() {
                if Some(at) == cut || std::mem::replace(&mut result[at.0 as usize], true) {
                    continue;
                }
                pending.extend(self.neighbours(at).into_iter().filter(|id| open(&self.worlds[id.0 as usize])));
            }
            result
        };
        let before = network(None);
        self.worlds.iter().map(|target| {
            let i = target.id.0 as usize;
            if !visible[i] || !before[i] || sources.contains(&target.id) {
                return 0.0;
            }
            let after = network(Some(target.id));
            self.worlds.iter().filter(|w| {
                let j = w.id.0 as usize;
                j != i && before[j] && !after[j]
            }).map(|w| 0.5 * w.output as f32 + if yard(w) { 1.5 } else { 0.0 }).sum::<f32>().min(4.0)
        }).collect()
    }

    fn lanes_to(&self, side: Side, from: WorldId, to: WorldId) -> usize {
        self.route(side, from, to).map_or(usize::MAX / 2, |r| r.len())
    }

    /// Superiority a commander wants before attacking. Patience runs out as the war drags on.
    fn nerve(&self, t: Traits, difficulty: Difficulty) -> f32 {
        let margin = match difficulty {
            Difficulty::Cadet => 0.25,
            Difficulty::Standard => 0.0,
            Difficulty::Veteran => -0.07,
        };
        (1.25 + margin + 0.4 * (t.caution - t.aggression) - 0.01 * self.turn as f32).max(0.7 + margin)
    }

    /// Enemy power `side` sees or assumes at a world.
    fn power_at(&self, side: Side, at: WorldId) -> f32 {
        let w = &self.worlds[at.0 as usize];
        let hostile = w.owner == Some(enemy_of(side));
        if !self.sees(side, at) {
            let garrison = if hostile { UNKNOWN_POWER } else { 0.0 };
            let contacts = if self.planning_difficulty(side) == Difficulty::Veteran {
                self.remembered_fleets(side, at) as f32 * UNKNOWN_POWER
            } else {
                0.0
            };
            return garrison + contacts;
        }
        let garrison = if hostile { total(&w.garrison) } else { 0.0 };
        let fleets = self.fleets.iter().filter(|f| f.side != side && f.at == at);
        garrison + fleets.map(|f| total(&f.squads)).sum::<f32>()
    }

    /// Visible enemy fleet power on or next to each world, and up to two lanes from the capital.
    fn threats(&self, side: Side) -> Vec<f32> {
        let mut threats = vec![0.0; self.worlds.len()];
        for f in self.fleets.iter().filter(|f| f.side != side && self.sees(side, f.at)) {
            let home = self.lanes_to(side, f.at, capital(side)) <= 2;
            let near = std::iter::once(f.at).chain(self.neighbours(f.at)).filter(|&w| w != capital(side));
            for w in near.chain(home.then_some(capital(side))) {
                threats[w.0 as usize] += total(&f.squads);
            }
        }
        threats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATTACKER: Side = Side::Synod;
    const JUNCTION: WorldId = WorldId(1);
    const TERMINAL: WorldId = WorldId(4);

    fn chainbreak_front() -> Campaign {
        let seed = (0..).find(|&seed| Campaign::new(seed, None).seed_doctrine(ATTACKER) == Doctrine::Chainbreakers).unwrap();
        let mut c = Campaign::new(seed, Some(Side::League));
        let camp = capital(ATTACKER);
        c.lanes = [(0, 1), (1, 2), (1, 3), (0, 4), (camp.0, 1), (camp.0, 4)]
            .into_iter().map(|(a, b)| Lane { a: WorldId(a), b: WorldId(b) }).collect();
        c.fleets.retain(|f| f.side == ATTACKER);
        c.fleets.truncate(1);
        c.fleets[0].at = camp;
        for w in &mut c.worlds {
            w.garrison.clear();
        }
        c.worlds[0].output = 0;
        c.worlds[JUNCTION.0 as usize].output = 4;
        c.worlds[TERMINAL.0 as usize].output = 5;
        c
    }

    #[test]
    fn chainbreakers_order_a_supply_cut_and_stay_to_secure_it() {
        let mut c = chainbreak_front();
        assert!(c.supply_cuts(ATTACKER)[1] > 0.0);
        assert_eq!(c.supply_cuts(ATTACKER)[4], 0.0);
        c.plan_moves(ATTACKER);
        assert_eq!(c.fleets[0].order, FleetOrder::Move(JUNCTION));
        c.fleets[0].at = JUNCTION;
        c.worlds[1].occupation = Some(Occupation { by: ATTACKER, turns_left: 1 });
        c.plan_moves(ATTACKER);
        assert_eq!(c.fleets[0].order, FleetOrder::Hold);
    }

    #[test]
    fn league_delegation_also_finishes_an_occupation() {
        let side = Side::League;
        let mut c = Campaign::new(72, Some(side));
        let at = WorldId(11);
        c.fleets.retain(|f| f.side == side);
        c.fleets.truncate(1);
        c.fleets[0].at = at;
        c.worlds[at.0 as usize].owner = Some(enemy_of(side));
        c.worlds[at.0 as usize].occupation = Some(Occupation { by: side, turns_left: 1 });
        c.delegate_turn(side).unwrap();
        assert_eq!(c.fleets[0].order, FleetOrder::Hold);
    }

    #[test]
    fn cadet_prefers_the_immediate_prize_over_the_cut() {
        let mut c = chainbreak_front();
        c.set_difficulty(Difficulty::Cadet);
        c.plan_moves(ATTACKER);
        assert_eq!(c.fleets[0].order, FleetOrder::Move(TERMINAL));
    }

    #[test]
    fn standard_can_stage_near_a_charted_capital_but_veteran_plans_farther() {
        let mut c = chainbreak_front();
        let home = capital(enemy_of(ATTACKER));
        assert!(!c.sees(ATTACKER, home));
        let targets_home = |c: &Campaign| {
            let threats = c.threats(ATTACKER);
            let strategy = c.strategy(ATTACKER, &threats);
            c.goals(ATTACKER, strategy, &threats).iter().any(|g| g.at == home)
        };
        c.set_difficulty(Difficulty::Cadet);
        assert!(!targets_home(&c));
        c.set_difficulty(Difficulty::Standard);
        assert!(targets_home(&c));
        c.lanes.retain(|lane| lane.a != home && lane.b != home);
        c.lanes.push(Lane { a: home, b: WorldId(3) });
        assert!(targets_home(&c));
        c.lanes.pop();
        c.lanes.push(Lane { a: WorldId(3), b: WorldId(5) });
        c.lanes.push(Lane { a: home, b: WorldId(5) });
        assert!(!targets_home(&c));
        c.set_difficulty(Difficulty::Veteran);
        c.turn = 8;
        assert!(!targets_home(&c));
        c.turn = 9;
        assert!(targets_home(&c));
    }

    #[test]
    fn veteran_reacts_to_visible_pressure_on_home() {
        let mut c = chainbreak_front();
        c.set_difficulty(Difficulty::Veteran);
        assert!(c.strategy(ATTACKER, &c.threats(ATTACKER)).posture == Posture::Normal);
        let mut enemy = Campaign::new(c.seed, None).fleets.into_iter().find(|f| f.side == Side::League).unwrap();
        enemy.at = TERMINAL;
        c.fleets.push(enemy);
        assert!(c.strategy(ATTACKER, &c.threats(ATTACKER)).posture == Posture::Guard);
    }

    #[test]
    fn alternate_supply_lanes_reduce_the_cut() {
        let mut c = chainbreak_front();
        let cut_before = c.supply_cuts(ATTACKER)[1];
        c.lanes.push(Lane { a: TERMINAL, b: WorldId(2) });
        c.lanes.push(Lane { a: TERMINAL, b: WorldId(3) });
        assert!(cut_before > 0.0);
        assert_eq!(c.supply_cuts(ATTACKER)[1], 0.0);
    }

    #[test]
    fn unseen_damage_and_occupation_do_not_change_orders() {
        let mut baseline = chainbreak_front();
        baseline.set_difficulty(Difficulty::Veteran);
        assert!(!baseline.sees(ATTACKER, WorldId(2)));
        let mut hidden = baseline.clone();
        hidden.worlds[2].wrecked = 5;
        hidden.worlds[2].damage = 3;
        hidden.worlds[2].occupation = Some(Occupation { by: ATTACKER, turns_left: 2 });
        baseline.plan_moves(ATTACKER);
        hidden.plan_moves(ATTACKER);
        assert_eq!(baseline.fleets, hidden.fleets);
        assert_eq!(baseline.supply_cuts(ATTACKER), hidden.supply_cuts(ATTACKER));
    }

    #[test]
    fn a_spare_patrol_can_feint_away_from_a_real_advance() {
        let side = Side::League;
        let mut c = Campaign::new(72, Some(side));
        let scout = c.fleets.iter_mut().find(|f| f.side == side).unwrap();
        scout.at = WorldId(9);
        scout.order = FleetOrder::Patrol;
        let scout_id = scout.id;
        let extras: Vec<_> = scout.squads.iter().skip(3).map(|s| s.id).collect();
        for squad in extras {
            c.transfer(side, squad, Station::World(WorldId(9))).unwrap();
        }
        let assault = c.fleets.iter().find(|f| f.side == side && f.at == WorldId(8)).unwrap().id;
        let assault_order = FleetOrder::Move(WorldId(19));
        c.order_fleet(side, assault, assault_order).unwrap();
        c.plan_feint(side, &c.threats(side));
        assert_eq!(c.fleet(assault).unwrap().order, assault_order);
        assert_eq!(c.fleet(scout_id).unwrap().order, FleetOrder::Move(WorldId(17)));
        assert_eq!(c.front_intel(side).feint.unwrap().fleet, scout_id);
    }

    const PROBES: WorldId = WorldId(10);
    const SCREEN: WorldId = WorldId(18);

    fn pressure_front() -> Campaign {
        let mut c = Campaign::new(72, Some(Side::League));
        c.set_difficulty(Difficulty::Veteran);
        for f in c.fleets.iter_mut().filter(|f| f.side == Side::League).take(2) {
            f.at = PROBES;
        }
        c.observe_front();
        c.turn += 1;
        c
    }

    #[test]
    fn veteran_assigns_one_reserve_only_after_sustained_pressure() {
        let mut c = pressure_front();
        assert_eq!(c.enemy_response(), None);
        c.observe_front();
        c.turn += 1;
        assert!(c.enemy_response().is_some());

        let mut standard = c.clone();
        standard.set_difficulty(Difficulty::Standard);
        assert_eq!(standard.enemy_response(), None);
        c.plan_moves(ATTACKER);
        let screen_orders = |c: &Campaign| c.fleets.iter().filter(|f| {
            f.side == ATTACKER && f.order == FleetOrder::Move(SCREEN)
        }).count();
        assert_eq!(screen_orders(&c), 1);
        standard.plan_moves(ATTACKER);
        assert_eq!(screen_orders(&standard), 0);
        // A reserve already on station holds rather than issuing a new movement order.
        let reserve = c.fleets.iter_mut().find(|f| f.order == FleetOrder::Move(SCREEN)).unwrap();
        reserve.at = SCREEN;
        let id = reserve.id;
        c.plan_moves(ATTACKER);
        assert_eq!(c.fleet(id).unwrap().order, FleetOrder::Hold);
    }

    #[test]
    fn frontier_response_expires_or_yields_to_an_emergency() {
        let mut c = pressure_front();
        c.observe_front();
        c.turn += 1;
        let mut stale = c.clone();
        stale.turn += 1;
        assert_eq!(stale.enemy_response(), None);

        let mut emergency = c.clone();
        emergency.worlds[capital(ATTACKER).0 as usize].owner = Some(Side::League);
        assert_eq!(emergency.enemy_response(), None);

        c.fleets.iter_mut().find(|f| f.side == Side::League && f.at == PROBES).unwrap().at = WorldId(5);
        c.observe_front();
        c.turn += 1;
        assert_eq!(c.enemy_response(), None);
    }

    #[test]
    fn reserve_uses_saved_reports_not_unseen_motion_or_orders() {
        let mut original = pressure_front();
        original.observe_front();
        original.turn += 1;
        let mut loaded = Campaign::load(&original.save()).unwrap();
        assert!(original.enemy_response().is_some());
        assert_eq!(loaded.enemy_response(), original.enemy_response());
        assert!(!loaded.sees(ATTACKER, WorldId(2)));
        let hidden = loaded.fleets.iter_mut().find(|f| f.side == Side::League && f.at != PROBES).unwrap();
        hidden.at = WorldId(2);
        let probe = loaded.fleets.iter_mut().find(|f| f.side == Side::League && f.at == PROBES).unwrap();
        probe.order = FleetOrder::Move(SCREEN);
        original.plan_moves(ATTACKER);
        loaded.plan_moves(ATTACKER);
        for f in original.fleets.iter().filter(|f| f.side == ATTACKER) {
            assert_eq!(loaded.fleet(f.id).unwrap().order, f.order);
        }
    }

    #[test]
    fn doctrine_and_orders_repeat_after_loading() {
        let mut original = Campaign::new(72, Some(Side::League));
        original.set_difficulty(Difficulty::Veteran);
        let mut loaded = Campaign::load(&original.save()).unwrap();
        assert_eq!(loaded.doctrine(ATTACKER), original.doctrine(ATTACKER));
        assert_eq!(loaded.doctrine_hint(ATTACKER), original.doctrine_hint(ATTACKER));
        original.plan_turn(ATTACKER);
        loaded.plan_turn(ATTACKER);
        assert_eq!(original.save(), loaded.save());
    }
}
