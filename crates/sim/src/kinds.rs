//! What only one kind of unit does. Its numbers are in `rules.rs`.
use crate::api::*;
use crate::battle::Battle;
use crate::combat::{RETRY, dot};
use crate::field::{self, Hull};
use crate::types::*;

/// A siege shell in the air.
pub(crate) struct Shell {
    /// Index of the squad that launched it.
    squad: usize,
    to: Pos,
    lands: u32,
}

impl Battle {
    /// Whether the squad is a support squad in a state to help others.
    pub(crate) fn can_support(&self, i: usize) -> bool {
        let s = &self.squads[i];
        self.kind(i) == UnitKind::Support && !self.guarding(i) && self.on_field(i) && !s.routed && s.suppression < self.rules.pinned
    }

    /// Each living support soldier treats one of the worst-hit infantry soldiers in reach.
    pub(crate) fn tend_wounded(&mut self) {
        let rules = self.rules;
        let interval = ((rules.heal_interval * TICKS_PER_SECOND as f32) as u32).max(1);
        for i in 0..self.squads.len() {
            let id = self.squads[i].setup.id;
            if !self.tick.wrapping_add(id.0).is_multiple_of(interval) || !self.can_support(i) {
                continue;
            }
            let at = self.squads[i].centre();
            let mut wounded: Vec<(f32, usize, usize)> = Vec::new();
            for (k, s) in self.squads.iter().enumerate() {
                if s.setup.side != self.squads[i].setup.side || s.setup.kind.is_vehicle() || !self.on_field(k) {
                    continue;
                }
                for (n, m) in s.soldiers.iter().enumerate() {
                    let share = m.health / s.setup.stats.health;
                    if m.health > 0.0 && share < rules.heal_limit && m.pos.distance(at) <= rules.support_range {
                        wounded.push((share, k, n));
                    }
                }
            }
            wounded.sort_by(|a, b| a.0.total_cmp(&b.0));
            for &(_, k, n) in wounded.iter().take(self.squads[i].alive()) {
                let full = self.squads[k].setup.stats.health;
                let target = self.squads[k].setup.id;
                let m = &mut self.squads[k].soldiers[n];
                let before = m.health;
                m.health = (before + rules.heal_amount).min(full * rules.heal_limit);
                let (pos, healed) = (m.pos, m.health > before);
                if healed {
                    self.emit(EventKind::Healed { squad: id, target, soldier: n as u32, pos });
                }
            }
        }
    }

    /// Living enemies that anyone on the squad's side sees, nearest first.
    pub(crate) fn seen_by_side(&self, i: usize) -> Vec<usize> {
        let side = self.squads[i].setup.side;
        let mut seen: Vec<usize> = Vec::new();
        for (s, st) in self.squads.iter().zip(&self.state) {
            if s.setup.side == side && s.arrival.is_none() && s.exit.is_none() && s.alive() > 0 {
                seen.extend(&st.seen);
            }
        }
        seen.sort_unstable();
        seen.dedup();
        seen.retain(|&k| self.on_field(k));
        let at = self.squads[i].centre();
        seen.sort_by(|&a, &b| self.squads[a].centre().distance(at).total_cmp(&self.squads[b].centre().distance(at)));
        seen
    }

    /// Siege shoots over obstacles, but only from a standstill, at a target its side sees,
    /// and never where its own side might be hit.
    pub(crate) fn launch(&mut self, i: usize, living: &[Vec<usize>]) {
        let rules = self.rules;
        let stats = self.squads[i].setup.stats;
        let side = self.squads[i].setup.side;
        let chosen = self.squads[i].decision.and_then(|d| d.target);
        for &n in &living[i] {
            if self.state[i].reload[n] > 0.0 {
                continue;
            }
            self.state[i].reload[n] = RETRY;
            if self.state[i].moving {
                continue;
            }
            let from = self.squads[i].soldiers[n].pos;
            let facing = self.state[i].facing;
            let mut targets = self.seen_by_side(i);
            targets.sort_by_key(|&t| Some(self.squads[t].setup.id) != chosen);
            let mut aim = None;
            for t in targets {
                if living[t].is_empty() || self.screened(t) {
                    continue;
                }
                let k = living[t][(self.rng.next_u64() % living[t].len() as u64) as usize];
                let to = self.squads[t].soldiers[k].pos;
                let distance = from.distance(to);
                let stray = rules.shell_scatter * distance / stats.range.max(1.0);
                let friends_near = self.squads.iter().filter(|s| s.setup.side == side && s.arrival.is_none()).any(|s| {
                    s.soldiers.iter().any(|m| m.health > 0.0 && m.pos.distance(to) < rules.blast_radius + stray)
                });
                if (rules.siege_min_range..=stats.range).contains(&distance)
                    && dot(facing, (to - from).normalized()) >= rules.front_arc
                    && !friends_near
                {
                    aim = Some((to, stray, distance));
                    break;
                }
            }
            let Some((to, stray, distance)) = aim else { continue };
            let (turn, reach) = (self.rng.unit() * std::f32::consts::TAU, self.rng.unit().sqrt() * stray);
            let (sin, cos) = turn.sin_cos();
            let to = to + Pos::new(cos, sin) * reach;
            let flight = rules.shell_rise + distance / rules.shell_speed.max(1.0);
            let lands = self.tick + ((flight * TICKS_PER_SECOND as f32) as u32).max(1);
            self.state[i].reload[n] = stats.fire_interval * (0.85 + 0.3 * self.rng.unit());
            self.state[i].fired = Some(self.tick);
            self.shells.push(Shell { squad: i, to, lands });
            let squad = self.squads[i].setup.id;
            self.emit(EventKind::ShellLaunched { squad, soldier: n as u32, from, to, lands });
        }
    }

    /// A blast hurts everyone near it on both sides, unless a tall obstacle is in between.
    pub(crate) fn land_shells(&mut self) {
        let rules = self.rules;
        let now = self.tick;
        let due: Vec<Shell> = self.shells.extract_if(.., |s| s.lands <= now).collect();
        for shell in due {
            let stats = self.squads[shell.squad].setup.stats;
            let squad = self.squads[shell.squad].setup.id;
            self.emit(EventKind::ShellLanded { squad, pos: shell.to, radius: rules.blast_radius });
            self.destroy_cover(shell.to, rules.blast_radius, false);
            for t in 0..self.squads.len() {
                if !self.on_field(t) || self.screened(t) {
                    continue;
                }
                let theirs = self.squads[t].setup.stats;
                let mut touched = false;
                for k in 0..self.squads[t].soldiers.len() {
                    let m = &self.squads[t].soldiers[k];
                    let gap = (m.pos.distance(shell.to) - theirs.radius).max(0.0);
                    if m.health <= 0.0 || gap >= rules.blast_radius || !field::can_see(&self.terrain, shell.to, m.pos) {
                        continue;
                    }
                    touched = true;
                    let share = 1.0 - (1.0 - rules.blast_edge) * gap / rules.blast_radius;
                    self.wound(Some(shell.squad), t, k, stats.damage * share * (1.0 - theirs.armour), 1.0);
                }
                if touched {
                    self.state[t].shot_at = Some(now);
                    if !self.is_vehicle(t) {
                        let level = &mut self.squads[t].suppression;
                        *level = (*level + stats.suppression).min(1.0);
                    }
                }
            }
        }
    }

    /// A living carrier as a piece of cover.
    pub(crate) fn carrier_hull(&self, i: usize) -> Option<Obstacle> {
        let s = &self.squads[i];
        (self.kind(i) == UnitKind::Carrier && self.on_field(i))
            .then(|| Obstacle { pos: s.centre(), radius: s.setup.stats.radius, tall: false })
    }

    pub(crate) fn passenger(&self, carrier: usize) -> Option<usize> {
        let id = self.squads[carrier].setup.id;
        self.squads.iter().position(|s| s.carrier == Some(id) && s.alive() > 0)
    }

    /// The carrier with this id, if squad `i` may ride in it.
    pub(crate) fn ride(&self, i: usize, id: SquadId) -> Option<usize> {
        let me = &self.squads[i];
        let c = self.squads.iter().position(|s| s.setup.id == id)?;
        let fits = self.kind(c) == UnitKind::Carrier
            && self.on_field(c)
            && self.squads[c].setup.side == me.setup.side
            && !self.is_vehicle(i)
            && !me.routed;
        let free = self.passenger(c).is_none_or(|k| k == i)
            && !(0..self.squads.len()).any(|k| k != i && self.state[k].boarding == Some(c) && self.on_field(k));
        (fits && free).then_some(c)
    }

    pub(crate) fn rides(&self, i: usize) -> Vec<Ride> {
        if self.squads[i].carrier.is_some() || self.tick < self.state[i].reboard_at {
            return Vec::new();
        }
        let at = self.squads[i].centre();
        let mut rides: Vec<Ride> = (0..self.squads.len())
            .filter_map(|c| self.ride(i, self.squads[c].setup.id))
            .map(|c| {
                let s = &self.squads[c];
                Ride { carrier: s.setup.id, pos: s.centre(), goal: s.order.pos() }
            })
            .collect();
        rides.sort_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
        rides
    }

    /// Whether a carrier should stand still because its passengers are nearly there.
    pub(crate) fn waits_for_boarding(&self, carrier: usize) -> bool {
        let at = self.state[carrier].anchor;
        (0..self.squads.len()).any(|k| {
            self.state[k].boarding == Some(carrier)
                && self.on_field(k)
                && self.squads[k].centre().distance(at) <= self.rules.carrier_wait
        })
    }

    /// Takes squads aboard once every soldier has reached the halted carrier, and moves
    /// passengers along with it.
    pub(crate) fn load_and_carry(&mut self) {
        for i in 0..self.squads.len() {
            if let Some(c) = self.state[i].boarding.filter(|_| self.on_field(i)) {
                let (at, hull) = (self.squads[c].centre(), self.squads[c].setup.stats.radius);
                let reach = hull + self.rules.board_range;
                let living = self.squads[i].soldiers.iter().filter(|m| m.health > 0.0);
                let ready = !self.state[c].moving && self.squads[c].alive() > 0;
                if ready && living.into_iter().all(|m| m.pos.distance(at) <= reach) {
                    let (carrier, squad) = (self.squads[c].setup.id, self.squads[i].setup.id);
                    self.squads[i].carrier = Some(carrier);
                    let st = &mut self.state[i];
                    (st.boarding, st.goal, st.shelter, st.moving) = (None, None, None, false);
                    st.path.clear();
                    st.detour.fill(None);
                    self.emit(EventKind::Loaded { carrier, squad });
                }
            }
            let Some(c) = self.squads[i].carrier.and_then(|id| self.squads.iter().position(|s| s.setup.id == id)) else {
                continue;
            };
            let (pos, facing) = (self.squads[c].centre(), self.state[c].facing);
            (self.state[i].anchor, self.state[i].facing) = (pos, facing);
            for m in self.squads[i].soldiers.iter_mut().filter(|m| m.health > 0.0) {
                (m.pos, m.facing) = (pos, facing);
            }
        }
    }

    /// Puts a passenger on the ground behind its carrier, or beside it if there is a wall.
    pub(crate) fn unload(&mut self, i: usize) {
        let Some(carrier) = self.squads[i].carrier.take() else { return };
        let Some(c) = self.squads.iter().position(|s| s.setup.id == carrier) else { return };
        let (at, ahead) = (self.squads[c].centre(), self.state[c].facing);
        // Let the squad clear the ramp before it can request another ride.
        self.state[i].reboard_at = self.tick + 5 * TICKS_PER_SECOND;
        let hull = self.hull(i);
        let side = Pos::new(-ahead.y, ahead.x);
        let gap = self.squads[c].setup.stats.radius + 2.0;
        let clear = |a: Pos, b: Pos, hull: Hull| field::first_block(&self.terrain, a, b, hull).is_none();
        let anchor = [ahead * -1.0, side, side * -1.0, ahead]
            .into_iter()
            .map(|d| field::push_out(&self.terrain, at + d * gap, hull))
            .find(|&p| clear(at, p, hull))
            .unwrap_or(at);
        self.state[i].anchor = anchor;
        let count = self.squads[i].alive();
        let living: Vec<usize> =
            (0..self.squads[i].soldiers.len()).filter(|&n| self.squads[i].soldiers[n].health > 0.0).collect();
        for (rank, n) in living.into_iter().enumerate() {
            let place = Self::slot(&self.squads[i].setup, &self.state[i], rank, count);
            let place = field::push_out(&self.terrain, place, hull);
            let place = if field::first_block(&self.terrain, anchor, place, hull).is_none() { place } else { anchor };
            let m = &mut self.squads[i].soldiers[n];
            (m.pos, m.prev_pos, m.facing) = (place, place, ahead);
        }
        let squad = self.squads[i].setup.id;
        self.emit(EventKind::Unloaded { carrier, squad, pos: anchor });
    }

    /// A destroyed carrier throws its passengers out hurt.
    pub(crate) fn wreck(&mut self, shooter: Option<usize>, carrier: usize) {
        let Some(k) = self.passenger(carrier) else { return };
        self.unload(k);
        self.state[k].fresh = true;
        for n in 0..self.squads[k].soldiers.len() {
            self.wound(shooter, k, n, self.rules.wreck_damage, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siege_breaches_before_splash_only_for_designated_structures() {
        for designated in [false, true] {
            let mut setup = crate::data::specialists();
            setup.terrain.obstacles = vec![Obstacle { pos: Pos::default(), radius: 1.0, tall: true }];
            if designated {
                setup.operations.structures.push(0);
            }
            let mut b = Battle::new(setup, 11);
            let squad = b.squads.iter().position(|s| s.setup.kind == UnitKind::Siege).unwrap();
            let victim = b.squads.iter().position(|s| s.setup.side != b.squads[squad].setup.side).unwrap();
            b.squads[victim].soldiers[0].pos = Pos::new(2.0, 0.0);
            let before = b.squads[victim].soldiers[0].health;
            b.shells.push(Shell { squad, to: Pos::new(-2.0, 0.0), lands: 0 });
            b.land_shells();
            assert_eq!(b.cover_destroyed(0), designated);
            assert_eq!(b.squads[victim].soldiers[0].health < before, designated);
        }
    }
}
