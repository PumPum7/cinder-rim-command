//! Large engagements use the same squads, capture rules and campaign casualty records.
//! The phase clock changes the value of ground, not its ownership.
use crate::rules::Rules;
use crate::{Battle, EventKind, Order, Pos, Side, SquadSetup, TICKS_PER_SECOND as SECOND, UnitKind};

#[cfg(test)]
mod tests;

const BREACH: u32 = 40 * SECOND;
const HIGH_TIDE: u32 = 85 * SECOND;
const FIRST_PASS: u32 = 25 * SECOND;
const SORTIE: u32 = 22 * SECOND;

pub const GUNSHIP_DURATION: u32 = 6 * SECOND;
pub const GUNSHIP_RADIUS: f32 = 10.0;
/// (Ticks since GunshipRun, fraction of the ground track struck). Half a second of flight.
pub const GUNSHIP_IMPACTS: [(u32, f32); 5] = [
    (5 * SECOND / 2, 1.0 / 3.0),
    (3 * SECOND, 5.0 / 12.0),
    (7 * SECOND / 2, 0.5),
    (4 * SECOND, 7.0 / 12.0),
    (9 * SECOND / 2, 2.0 / 3.0),
];

#[derive(Clone, Copy)]
pub(crate) struct Run {
    start: u32,
    side: Side,
    from: Pos,
    to: Pos,
}

/// Scale the actual fielded stats, retaining a veteran's bonuses and existing damage.
pub(crate) fn equip(squads: &mut [SquadSetup], rules: &mut Rules) {
    for s in squads {
        let stats = &mut s.stats;
        match s.kind {
            UnitKind::Walker => {
                stats.speed *= 0.8;
                stats.health *= 1.3;
                stats.range += 8.0;
                stats.damage *= 1.3;
                stats.fire_interval *= 1.15;
            }
            UnitKind::Siege => {
                stats.range *= 1.3;
                stats.fire_interval *= 1.15;
            }
            _ => {}
        }
    }
    // All Siege chassis here are howitzers. Use the same larger radius for
    // friendly-fire avoidance, structure damage and actual shell impacts.
    rules.blast_radius *= 1.4;
    rules.shell_rise += 0.8;
}

impl Battle {
    pub fn highwater(&self) -> bool {
        self.operations.highwater
    }

    /// One-based phase. Ordinary fields stay in phase one throughout.
    pub fn stage(&self) -> usize {
        if !self.highwater() || self.tick < BREACH {
            1
        } else if self.tick < HIGH_TIDE {
            2
        } else {
            3
        }
    }

    pub fn objective_weight(&self, index: usize) -> usize {
        let stage = self.stage();
        if stage == 1 || self.objectives().len() < 2 {
            return 1;
        }
        // Campaign fields may be rotated and their objective indices differ.
        let centre = self
            .objectives()
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.pos.length().total_cmp(&b.pos.length()))
            .map(|(i, _)| i);
        1 + usize::from((centre == Some(index)) == (stage == 2))
    }

    pub(crate) fn advance_highwater(&mut self) {
        if self.tick == BREACH || (self.tick >= HIGH_TIDE && (self.tick - HIGH_TIDE).is_multiple_of(25 * SECOND)) {
            self.retask();
        }
        if self.tick >= FIRST_PASS
            && (self.tick - FIRST_PASS).is_multiple_of(SORTIE)
            && self.tick + GUNSHIP_DURATION <= self.time_limit
        {
            let slot = (self.tick - FIRST_PASS) / SORTIE;
            let side = self.orbital_order[slot as usize % 2];
            if let Some((from, to)) = self.attack_line(side) {
                self.gunship = Some(Run { start: self.tick, side, from, to });
                self.emit(EventKind::GunshipRun { side, from, to });
            }
        }
        if let Some(run) = self.gunship {
            let age = self.tick - run.start;
            if let Some((_, fraction)) = GUNSHIP_IMPACTS.into_iter().find(|&(tick, _)| age == tick) {
                let pos = run.from + (run.to - run.from) * fraction;
                self.air_blast(pos, GUNSHIP_RADIUS, 24.0, 0.5, Some(run.side));
            }
            if age >= GUNSHIP_DURATION {
                self.gunship = None;
            }
        }
    }

    /// Allocate capture teams first and then supporting armour. Don't countermand
    /// player orders, split a mounted team, or interrupt a decision in progress.
    fn retask(&mut self) {
        for side in [Side::League, Side::Synod] {
            let mut assigned = vec![0.0; self.objectives().len()];
            let mut teams: Vec<_> = (0..self.squads.len())
                .filter(|&i| {
                    let s = &self.squads[i];
                    self.on_field(i)
                        && s.setup.side == side
                        && !s.routed
                        && !self.state[i].commanded
                        && self.state[i].duty.is_none()
                        && self.state[i].boarding.is_none()
                        && !matches!(s.order, Order::FallBack(_))
                        && !matches!(s.setup.kind, UnitKind::Siege | UnitKind::Carrier | UnitKind::Support)
                })
                .collect();
            teams.sort_by_key(|&i| self.is_vehicle(i));
            for i in teams {
                let pos = self.squads[i].centre();
                let score = |(j, o): (usize, &crate::Objective)| {
                    let value = self.objective_weight(j) as f32;
                    let need = if o.owner == Some(side) { 0.0 } else { 42.0 };
                    // Diminishing returns keep a garrison on each flank instead
                    // of marching the entire army towards the double-value gate.
                    62.0 * value + need - 53.0 * assigned[j] / value - pos.distance(o.pos)
                };
                let Some((j, &spot)) =
                    self.objectives().iter().enumerate().max_by(|&a, &b| score(a).total_cmp(&score(b)))
                else {
                    break;
                };
                assigned[j] += 1.0;
                // A Bastion can't capture. Screen the approach from its own bank rather
                // than driving onto the same point as the assault infantry and enemy tanks.
                let order = if self.kind(i) == UnitKind::Walker {
                    let rear = (self.state[i].home - spot.pos).normalized();
                    Order::Hold(spot.pos + rear * (spot.radius + 2.0))
                } else if spot.owner == Some(side) {
                    Order::Hold(spot.pos)
                } else {
                    Order::Take(spot.pos)
                };
                if self.squads[i].order != order {
                    self.squads[i].order = order;
                    self.state[i].fresh = true;
                }
            }
        }
    }

    /// Ground spotters designate concentrations near valuable ground. Once the
    /// run starts the pilot cannot adjust, so moving out of the lane works.
    fn attack_line(&self, side: Side) -> Option<(Pos, Pos)> {
        let observer =
            self.squads.iter().enumerate().position(|(i, s)| s.setup.side == side && self.on_field(i) && !s.routed)?;
        let targets: Vec<_> = self
            .seen_by_side(observer)
            .into_iter()
            .filter(|&i| !self.screened(i) && !self.squads[i].routed)
            .map(|i| self.squads[i].centre())
            .collect();
        let &aim = targets.iter().max_by_key(|&&p| {
            let nearby = targets.iter().filter(|&&q| q.distance(p) < 24.0).count();
            let value = self
                .objectives()
                .iter()
                .enumerate()
                .filter(|(_, o)| p.distance(o.pos) < o.radius + 12.0)
                .map(|(j, _)| self.objective_weight(j))
                .sum::<usize>();
            nearby + value
        })?;
        let partner = targets
            .iter()
            .copied()
            .filter(|&p| (6.0..24.0).contains(&p.distance(aim)))
            .min_by(|a, b| a.distance(aim).total_cmp(&b.distance(aim)));
        let dir = partner.map_or_else(|| (aim - self.state[observer].home).normalized(), |p| (p - aim).normalized());
        let track = if dir == Pos::default() { Pos::new(60.0, 0.0) } else { dir * 60.0 };
        Some((aim - track, aim + track))
    }
}
