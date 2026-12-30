//! Shooting, casualties and morale.
use crate::api::*;
use crate::battle::{Battle, DT};
use crate::field;
use crate::types::*;

/// Seconds a soldier without a clear shot waits before looking again.
pub(crate) const RETRY: f32 = 0.3;

struct Impact {
    shooter: usize,
    target: usize,
    victim: usize,
    from: Pos,
    /// Zero for a miss.
    damage: f32,
}

pub(crate) fn dot(a: Pos, b: Pos) -> f32 {
    a.x * b.x + a.y * b.y
}

impl Battle {
    /// Everyone fires on the same state, so squad order gives no advantage.
    pub(crate) fn fire_all(&mut self) {
        self.land_shells();
        let carriers: Vec<Obstacle> = (0..self.squads.len()).filter_map(|i| self.carrier_hull(i)).collect();
        let living: Vec<Vec<usize>> = self
            .squads
            .iter()
            .map(|s| {
                if s.arrival.is_some() || s.carrier.is_some() || s.exit.is_some() {
                    return Vec::new();
                }
                (0..s.soldiers.len()).filter(|&k| s.soldiers[k].health > 0.0).collect()
            })
            .collect();
        let mut impacts = Vec::new();
        for i in 0..self.squads.len() {
            self.fire(i, &living, &carriers, &mut impacts);
        }
        for hit in impacts {
            self.land(hit);
        }
    }

    fn in_reach(&self, i: usize, from: Pos, target: usize, victim: usize) -> bool {
        let to = self.squads[target].soldiers[victim].pos;
        let edge = from.distance(to) - self.squads[target].setup.stats.radius;
        edge <= self.squads[i].setup.stats.range && field::can_see(&self.terrain, from, to)
    }

    fn pick(&mut self, i: usize, n: usize, targets: &[usize], living: &[Vec<usize>]) -> Option<(usize, usize)> {
        let from = self.squads[i].soldiers[n].pos;
        let held = self.state[i].victim[n];
        for &t in targets {
            if let Some((_, k)) = held.filter(|h| h.0 == t)
                && self.squads[t].soldiers[k].health > 0.0
                && self.in_reach(i, from, t, k)
            {
                return held;
            }
            // The nearest of three random soldiers: spreads fire without wasting it.
            let mut best: Option<(f32, usize)> = None;
            for _ in 0..3 {
                let k = living[t][(self.rng.next_u64() % living[t].len() as u64) as usize];
                let d = self.squads[t].soldiers[k].pos.distance(from);
                if best.is_none_or(|(b, _)| d < b) && self.in_reach(i, from, t, k) {
                    best = Some((d, k));
                }
            }
            if let Some((_, k)) = best {
                return Some((t, k));
            }
        }
        None
    }

    fn fire(&mut self, i: usize, living: &[Vec<usize>], carriers: &[Obstacle], impacts: &mut Vec<Impact>) {
        if self.squads[i].arrival.is_some() {
            return;
        }
        for r in &mut self.state[i].reload {
            *r = (*r - DT).max(0.0);
        }
        if self.disabled(i) || self.guarding(i) || self.squads[i].routed || living[i].is_empty() {
            return;
        }
        if self.kind(i) == UnitKind::Siege {
            self.launch(i, living);
            return;
        }
        let chosen = self.squads[i].decision.and_then(|d| d.target);
        let mut targets: Vec<usize> = self.state[i].seen.iter().copied()
            .filter(|&t| !living[t].is_empty() && !self.screened(t) && !self.withholding(i, t))
            .collect();
        targets.sort_by_key(|&t| Some(self.squads[t].setup.id) != chosen);
        if targets.is_empty() {
            return;
        }
        let stats = self.squads[i].setup.stats;
        let vehicle = self.is_vehicle(i);
        let id = self.squads[i].setup.id;
        let mut skill = stats.accuracy * (1.0 - self.rules.suppressed_accuracy * self.squads[i].suppression);
        if self.state[i].moving {
            skill *= self.rules.moving_accuracy;
        }
        for &n in &living[i] {
            if self.state[i].reload[n] > 0.0 {
                continue;
            }
            let picked = self.pick(i, n, &targets, living);
            self.state[i].victim[n] = picked;
            let Some((t, k)) = picked else {
                self.state[i].reload[n] = RETRY;
                continue;
            };
            let from = self.squads[i].soldiers[n].pos;
            let to = self.squads[t].soldiers[k].pos;
            let dir = (to - from).normalized();
            if vehicle && dot(self.state[i].facing, dir) < self.rules.front_arc {
                continue;
            }
            let body = self.squads[t].setup.stats.radius;
            let distance = (from.distance(to) - body).max(0.0);
            let mut chance = self.exposure(t) * skill * (1.5 - distance / stats.range.max(1.0));
            let digs_out = self.kind(i) == UnitKind::Breacher;
            if !digs_out && !self.is_vehicle(t) && field::has_cover(&self.terrain, carriers, from, to, self.rules.cover_reach) {
                chance *= self.rules.cover;
            }
            let hit = self.rng.chance(chance.min(0.95));
            let end = if hit {
                to
            } else {
                // Misses pass to one side and land behind the target.
                let (side, over) = (self.rng.unit() - 0.5, self.rng.unit());
                let across = Pos::new(-dir.y, dir.x) * side.signum();
                to + across * (body + 0.4 + side.abs() * 3.0) + dir * (1.0 + over * 5.0)
            };
            self.state[i].reload[n] = stats.fire_interval * (0.85 + 0.3 * self.rng.unit());
            self.state[i].fired = Some(self.tick);
            let target = self.squads[t].setup.id;
            self.emit(EventKind::Shot { squad: id, soldier: n as u32, target, from, to: end, hit });
            let damage = if hit { stats.damage } else { 0.0 };
            impacts.push(Impact { shooter: i, target: t, victim: k, from, damage });
        }
    }

    fn land(&mut self, hit: Impact) {
        let rules = self.rules;
        let t = hit.target;
        let vehicle = self.is_vehicle(t);
        let stats = self.squads[t].setup.stats;
        let at = self.squads[t].soldiers[hit.victim].pos;
        let flanked = dot(self.state[t].facing, (hit.from - at).normalized()) < rules.front_arc;
        let (armour, pressure, weight) = if flanked {
            (rules.flank_armour, rules.flank_suppression, rules.flank_morale)
        } else {
            (1.0, 1.0, 1.0)
        };
        // A breacher squad's plates stop much of what comes from the front.
        let (through, pressure) = if self.kind(t) == UnitKind::Breacher && !flanked {
            (rules.breacher_front_damage, pressure * rules.breacher_front_suppression)
        } else if self.highwater() && self.kind(t) == UnitKind::Walker && !flanked {
            // Bastion glacis: flanking and indirect hits bypass the added plating.
            (0.72, pressure)
        } else {
            (1.0, pressure)
        };
        self.state[t].shot_at = Some(self.tick);
        if hit.damage > 0.0 {
            self.state[hit.shooter].hits += 1;
            self.state[hit.shooter].flank_hits += u32::from(flanked);
        }
        if !vehicle {
            let added = self.squads[hit.shooter].setup.stats.suppression * pressure;
            let level = &mut self.squads[t].suppression;
            *level = (*level + added).min(1.0);
        }
        if hit.damage > 0.0 {
            let damage = hit.damage * through * (1.0 - stats.armour * armour);
            self.wound(Some(hit.shooter), t, hit.victim, damage, weight);
        }
    }

    /// Takes health from a soldier. `damage` is what gets through armour; `weight` scales
    /// what it costs in morale.
    pub(crate) fn wound(&mut self, shooter: Option<usize>, t: usize, victim: usize, damage: f32, weight: f32) {
        let rules = self.rules;
        let stats = self.squads[t].setup.stats;
        let vehicle = self.is_vehicle(t);
        let soldier = &mut self.squads[t].soldiers[victim];
        if soldier.health <= 0.0 {
            return;
        }
        let at = soldier.pos;
        let dealt = damage.min(soldier.health);
        soldier.health -= dealt;
        let dead = soldier.health <= 0.0;
        let count = stats.soldiers as f32;
        if vehicle {
            self.shake(t, rules.walker_damage_morale * weight * dealt / (stats.health * count));
        }
        if !dead {
            return;
        }
        let side = self.squads[t].setup.side;
        if let Some(i) = shooter.filter(|&i| self.squads[i].setup.side != side) {
            self.state[i].kills += 1;
        }
        let squad = self.squads[t].setup.id;
        self.emit(EventKind::Casualty { squad, soldier: victim as u32, pos: at });
        if self.kind(t) == UnitKind::Walker {
            let loss = match side {
                Side::League => rules.walker_loss_league,
                Side::Synod => rules.walker_loss_synod,
            };
            self.shake_allies(t, at, rules.walker_loss_range, loss);
        } else if self.kind(t) == UnitKind::Carrier {
            self.wreck(shooter, t);
        } else if !vehicle {
            let officer = if victim == 0 { rules.officer_morale } else { 0.0 };
            self.shake(t, rules.casualty_morale * weight / count + officer);
        }
    }

    fn shake(&mut self, i: usize, loss: f32) {
        let spread = self.rules.loyalty_spread * (1.0 - 2.0 * self.squads[i].setup.officer.traits.loyalty);
        let morale = &mut self.squads[i].morale;
        *morale = (*morale - loss * (1.0 + spread)).max(0.0);
    }

    /// Living allies of squad `i` within `range` of `at`.
    pub(crate) fn allies_near(&self, i: usize, at: Pos, range: f32) -> impl Iterator<Item = usize> {
        (0..self.squads.len()).filter(move |&k| {
            let s = &self.squads[k];
            k != i && s.arrival.is_none() && s.exit.is_none() && s.setup.side == self.squads[i].setup.side
                && s.alive() > 0 && s.centre().distance(at) <= range
        })
    }

    fn shake_allies(&mut self, i: usize, at: Pos, range: f32, loss: f32) {
        let near: Vec<usize> = self.allies_near(i, at, range).collect();
        for k in near {
            self.shake(k, loss);
        }
    }

    pub(crate) fn update_morale(&mut self) {
        for i in 0..self.squads.len() {
            if self.squads[i].arrival.is_some() || self.squads[i].alive() == 0 || self.squads[i].exit.is_some() {
                continue;
            }
            self.drift(i);
            if self.is_vehicle(i) {
                self.check_vehicle_nerve(i);
            } else if self.squads[i].carrier.is_none() {
                self.check_rout(i);
            }
        }
    }

    /// Slow changes: suppression fades and wears morale down, quiet restores it.
    fn drift(&mut self, i: usize) {
        let rules = self.rules;
        let pressure = self.squads[i].suppression;
        let at = self.squads[i].centre();
        let tended = self.allies_near(i, at, rules.support_range).any(|k| self.can_support(k));
        let decay = rules.suppression_decay * if tended { rules.support_calm } else { 1.0 };
        self.squads[i].suppression = (pressure - decay * DT).max(0.0);
        if pressure > rules.suppression_drain_from {
            self.shake(i, rules.suppression_drain * DT);
        }
        let quiet = |t: u32| (self.tick - t) as f32 * DT >= rules.recovery_delay;
        if self.state[i].shot_at.is_none_or(quiet) {
            let company = self.allies_near(i, at, rules.ally_recovery_range).any(|k| !self.squads[k].routed);
            let mut rate = rules.recovery + if company { rules.ally_recovery } else { 0.0 };
            if tended {
                rate += rules.support_recovery;
            }
            let limit = rules.recovery_limit + (1.0 - rules.recovery_limit) * Self::strength(&self.squads[i]);
            let morale = &mut self.squads[i].morale;
            *morale = morale.max((*morale + rate * DT).min(limit));
        }
    }

    /// Vehicles never rout. They pull back while still shooting.
    fn check_vehicle_nerve(&mut self, i: usize) {
        if self.disabled(i) {
            return;
        }
        let morale = self.squads[i].morale;
        if morale < self.rules.rout_below && !self.state[i].withdrawing {
            self.state[i].withdrawing = true;
            let decision = self.withdrawal(i);
            self.apply(i, decision, false);
        } else if morale >= self.rules.rally_at && self.state[i].withdrawing {
            self.state[i].withdrawing = false;
            self.state[i].fresh = true;
        }
    }

    fn check_rout(&mut self, i: usize) {
        let rules = self.rules;
        let morale = self.squads[i].morale;
        let squad = self.squads[i].setup.id;
        let threshold = rules.rout_below + self.mercy_pressure(i);
        if !self.squads[i].routed && morale < threshold && !self.stands_fast(i) {
            self.squads[i].routed = true;
            self.state[i].routs += 1;
            self.emit(EventKind::Routed { squad });
            let decision = self.withdrawal(i);
            self.apply(i, decision, false);
            self.shake_allies(i, self.squads[i].centre(), rules.ally_rout_range, rules.ally_rout);
        } else if self.squads[i].routed
            && morale >= rules.rally_at
            && self.state[i].routs <= rules.rallies
            && self.state[i].seen.is_empty()
            && Self::strength(&self.squads[i]) >= rules.rally_strength
        {
            self.squads[i].routed = false;
            self.state[i].fresh = true;
            self.emit(EventKind::Rallied { squad });
        }
    }
}
