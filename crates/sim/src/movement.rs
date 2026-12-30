//! Formations, marching and keeping bodies apart.
use crate::api::*;
use crate::battle::{Battle, DT, State};
use crate::field;
use crate::types::*;

/// Ticks after a shot during which a soldier or squad counts as shooting.
const SHOOTING_TICKS: u32 = TICKS_PER_SECOND;
/// The formation waits when its soldiers are further than this from their places on average.
const MAX_LAG: f32 = 4.0;
/// Free space between two squads with the same destination.
const SQUAD_GAP: f32 = 8.0;
/// Radians per second at which an infantry formation wheels.
const WHEEL: f32 = 1.5;

fn turn(facing: Pos, want: Pos, max: f32) -> Pos {
    if want == Pos::default() {
        return facing;
    }
    let cross = facing.x * want.y - facing.y * want.x;
    let dot = facing.x * want.x + facing.y * want.y;
    let (sin, cos) = cross.atan2(dot).clamp(-max, max).sin_cos();
    Pos::new(facing.x * cos - facing.y * sin, facing.x * sin + facing.y * cos).normalized()
}

pub(crate) struct Body {
    pos: Pos,
    radius: f32,
    squad: usize,
    soldier: usize,
}

impl Battle {
    /// Where the squad is heading, or stands.
    pub(crate) fn destination(&self, i: usize) -> Pos {
        self.state[i].path.first().copied().unwrap_or(self.state[i].anchor)
    }

    pub(crate) fn shooting(&self, i: usize) -> bool {
        self.state[i].fired.is_some_and(|t| self.tick - t <= SHOOTING_TICKS)
    }

    pub(crate) fn set_goal(&mut self, i: usize, goal: Option<Pos>, seeking_cover: bool) {
        let Some(goal) = goal else {
            self.state[i].goal = None;
            self.state[i].path.clear();
            return;
        };
        let same = |p: Pos| p.distance(goal) < 1.5;
        if self.state[i].goal.is_some_and(same) || same(self.destination(i)) {
            return;
        }
        let side = self.squads[i].setup.side;
        let hull = self.hull(i);
        let start = self.state[i].anchor;
        let taken = |p: Pos| {
            (0..self.squads.len()).any(|k| {
                k != i
                    && self.squads[k].setup.side == side
                    && self.on_field(k)
                    && self.destination(k).distance(p) < SQUAD_GAP * 0.8
            })
        };
        let mut end = goal;
        if taken(goal) {
            // Stand beside the squad already there, on our own side of it if possible.
            let toward = (start - goal).normalized();
            let toward = if toward == Pos::default() { self.state[i].facing } else { toward };
            let across = Pos::new(-toward.y, toward.x);
            let spots = [across, across * -1.0, toward, toward + across, toward - across, toward * -1.0];
            let near = spots.iter().map(|d| goal + d.normalized() * SQUAD_GAP);
            let far = spots.iter().map(|d| goal + d.normalized() * (SQUAD_GAP * 2.0));
            end = near.chain(far).find(|&p| !taken(field::push_out(&self.terrain, p, hull))).unwrap_or(goal);
        }
        let path = self.nav(i).path(&self.terrain, start, end);
        // Don't reverse a pinned squad's approach just because the next
        // wall is occupied and spacing would send it back the other way.
        let st = &self.state[i];
        if seeking_cover && end != goal
            && let (Some(&old), Some(&new)) = (st.path.last(), path.last())
            && crate::combat::dot(old - start, new - start) < 0.0
        {
            return;
        }
        let st = &mut self.state[i];
        st.goal = Some(goal);
        st.path = path;
        st.shelter = None;
    }

    /// The place of the `soldier`-th of `count` living soldiers. Survivors close ranks, and
    /// the first soldier, the officer while alive, stands in the rear rank.
    pub(crate) fn slot(setup: &SquadSetup, st: &State, soldier: usize, count: usize) -> Pos {
        let radius = setup.stats.radius;
        let (space, columns) = match setup.kind {
            UnitKind::Line => (1.2, count.div_ceil(2)),
            UnitKind::Skirmisher => (2.6, count.div_ceil(2)),
            UnitKind::Heavy => (2.2, count),
            UnitKind::Support => (2.4, count.div_ceil(2)),
            UnitKind::Breacher => (0.7, count.div_ceil(2)),
            UnitKind::Walker | UnitKind::Siege | UnitKind::Carrier => (4.0, count),
        };
        let columns = columns.clamp(1, 8);
        let gap = radius * 2.0 + space;
        let rows = count.div_ceil(columns).max(1);
        let officer = ((rows - 1) * columns + columns / 2).min(count.saturating_sub(1));
        let place = match soldier {
            0 => officer,
            s if s <= officer => s - 1,
            s => s,
        };
        if let Some((o, threat)) = st.shelter {
            // Line up on the safe side of the obstacle, in up to three ranks.
            let gap = radius * 2.0 + 0.5;
            let per_row = ((std::f32::consts::PI * 0.7 * (o.radius + radius) / gap) as usize).max(1);
            let row = place / per_row;
            if row < 3 {
                let in_row = per_row.min(count - row * per_row);
                let reach = o.radius + radius + 0.3 + row as f32 * gap;
                let angle = ((place % per_row) as f32 - (in_row as f32 - 1.0) / 2.0) * gap / (o.radius + radius);
                let (sin, cos) = angle.sin_cos();
                let back = threat * -1.0;
                return o.pos + Pos::new(back.x * cos - back.y * sin, back.x * sin + back.y * cos) * reach;
            }
        }
        let row = place / columns;
        let in_row = columns.min(count - row * columns);
        let mut across = (place % columns) as f32 - (in_row as f32 - 1.0) / 2.0;
        if setup.kind == UnitKind::Skirmisher && row % 2 == 1 {
            across += 0.5;
        }
        let right = Pos::new(st.facing.y, -st.facing.x);
        let back = row as f32 - (rows as f32 - 1.0) / 2.0;
        st.anchor + right * (across * gap) - st.facing * (back * gap)
    }

    pub(crate) fn move_all(&mut self) {
        let mut bodies = Vec::new();
        for (squad, s) in self.squads.iter().enumerate() {
            if s.arrival.is_some() || s.carrier.is_some() || s.exit == Some(crate::Exit::Recovered) {
                continue;
            }
            for (soldier, m) in s.soldiers.iter().enumerate().filter(|(_, m)| m.health > 0.0) {
                bodies.push(Body { pos: m.pos, radius: s.setup.stats.radius, squad, soldier });
            }
        }
        for i in 0..self.squads.len() {
            for m in &mut self.squads[i].soldiers {
                m.prev_pos = m.pos;
            }
            // A disabled walker still blocks other bodies, but cannot turn, close
            // the gap to its anchor or be pushed by another vehicle.
            if self.disabled(i) {
                self.state[i].moving = false;
            } else if self.on_field(i) {
                self.march(i);
                self.step_soldiers(i, &bodies);
            }
        }
    }

    /// The terrain grid doesn't include parked vehicles. A Bastion wedged against
    /// one can otherwise wait forever for its body to reach an anchor inside it.
    fn pass_parked_vehicle(&mut self, i: usize) {
        let at = self.squads[i].centre();
        let hull = self.hull(i);
        let Some(blocker) = (0..self.squads.len()).find(|&k| {
            k != i && self.is_vehicle(k) && self.on_field(k) && !self.state[k].moving
                && at.distance(self.squads[k].centre()) <= hull.radius + self.hull(k).radius + 0.3
        }) else { return };
        let mut terrain = self.terrain.clone();
        terrain.obstacles.push(Obstacle {
            pos: self.squads[blocker].centre(),
            radius: self.hull(blocker).radius + 0.25,
            tall: true,
        });
        let path = field::Nav::new(&terrain, hull).path(&terrain, at, self.destination(i));
        let st = &mut self.state[i];
        st.anchor = at;
        st.path = path;
        st.detour.fill(None);
    }

    /// Moves and wheels the formation itself.
    fn march(&mut self, i: usize) {
        if self.highwater() && self.kind(i) == UnitKind::Walker
            && self.tick.wrapping_add(self.squads[i].setup.id.0).is_multiple_of(TICKS_PER_SECOND)
            && self.state[i].anchor.distance(self.squads[i].centre()) >= MAX_LAG * 0.75
        {
            self.pass_parked_vehicle(i);
        }
        let vehicle = self.is_vehicle(i);
        let shooting = self.shooting(i);
        let squad = &self.squads[i];
        let stance = squad.decision.map_or(Stance::Hold, |d| d.stance);
        let advancing = stance == Stance::Advance;
        let mut speed = squad.setup.stats.speed;
        if squad.routed {
            speed *= self.rules.rout_speed;
        } else if !vehicle && squad.suppression >= self.rules.pinned {
            speed *= if advancing { 0.0 } else { self.rules.pinned_speed };
        }
        if advancing && shooting {
            speed *= self.rules.advance_firing_speed;
        }
        let target = squad.decision.and_then(|d| d.target);
        let seen = if self.kind(i) == UnitKind::Siege { self.seen_by_side(i) } else { self.state[i].seen.clone() };
        let enemy = seen
            .into_iter()
            .filter(|&k| self.on_field(k))
            .min_by_key(|&k| Some(self.squads[k].setup.id) != target)
            .map(|k| self.squads[k].centre());
        let mut lag = 0.0;
        let count = squad.alive();
        for (k, m) in squad.soldiers.iter().filter(|m| m.health > 0.0).enumerate() {
            lag += m.pos.distance(Self::slot(&squad.setup, &self.state[i], k, count));
        }
        let waits = !squad.routed && lag / count as f32 > MAX_LAG
            || self.kind(i) == UnitKind::Carrier && self.waits_for_boarding(i);
        let faces_enemy = !squad.routed
            && (self.state[i].path.is_empty() || stance == Stance::Retreat || (advancing && shooting));

        let st = &mut self.state[i];
        let before = st.anchor;
        let heading = st.path.last().map_or(Pos::default(), |&p| (p - st.anchor).normalized());
        let want = match enemy {
            Some(e) if faces_enemy => (e - st.anchor).normalized(),
            _ => heading,
        };
        st.facing = turn(st.facing, want, DT * if vehicle { self.rules.walker_turn } else { WHEEL });
        if vehicle && !faces_enemy {
            // A vehicle has to turn before it can stride off.
            speed *= (st.facing.x * heading.x + st.facing.y * heading.y).max(0.0);
        }
        let mut left = if waits { 0.0 } else { speed * DT };
        while let Some(&next) = st.path.last() {
            let d = next.distance(st.anchor);
            if d > left {
                st.anchor = st.anchor + (next - st.anchor).normalized() * left;
                break;
            }
            st.anchor = next;
            left -= d;
            st.path.pop();
        }
        st.moving = st.anchor != before;
    }

    fn step_soldiers(&mut self, i: usize, bodies: &[Body]) {
        let vehicle = self.is_vehicle(i);
        let hull = self.hull(i);
        let shooting = self.shooting(i);
        let replan = self.tick.wrapping_add(self.squads[i].setup.id.0).is_multiple_of(TICKS_PER_SECOND);
        let count = self.squads[i].alive();
        let mut rank = 0;
        for n in 0..self.squads[i].soldiers.len() {
            let squad = &self.squads[i];
            let stats = squad.setup.stats;
            let pos = squad.soldiers[n].pos;
            if squad.soldiers[n].health <= 0.0 {
                continue;
            }
            let place = Self::slot(&squad.setup, &self.state[i], rank, count);
            rank += 1;
            // Close to the carrier, everyone runs for its hatch.
            let hatch = self.state[i].boarding.map(|c| self.squads[c].centre());
            let place = hatch.filter(|h| h.distance(pos) < self.rules.carrier_wait).unwrap_or(place);
            let place = field::push_out(&self.terrain, place, hull);
            let reached = self.state[i].detour[n].is_some_and(|d| d.distance(pos) < 0.5);
            if replan || reached {
                // A straggler behind a wall of obstacles plans its own way back.
                let stuck = pos.distance(place) > MAX_LAG
                    && field::first_block(&self.terrain, pos, place, hull).is_some();
                let way = stuck.then(|| self.nav(i).path(&self.terrain, pos, place));
                self.state[i].detour[n] = way.filter(|w| w.len() > 1).and_then(|w| w.last().copied());
            }
            let goal = self.state[i].detour[n].unwrap_or(place);
            let distance = goal.distance(pos);
            let mut dir = (goal - pos).normalized();
            if let Some(o) = field::first_block(&self.terrain, pos, goal, hull) {
                let away = pos - o.pos;
                if away.length() < o.radius + stats.radius + 1.5 {
                    let along = Pos::new(-away.y, away.x).normalized();
                    let sign = if along.x * dir.x + along.y * dir.y < 0.0 { -1.0 } else { 1.0 };
                    dir = (along * sign + away.normalized() * 0.1).normalized();
                }
            }
            let hurry = if vehicle {
                1.0
            } else if squad.routed {
                self.rules.rout_speed * 1.1
            } else {
                1.0 + 0.3 * distance.min(1.0)
            };
            let max = stats.speed * hurry * DT;
            let stride = if distance > 0.1 { dir * distance.min(max) } else { Pos::default() };

            let mut push = Pos::default();
            for b in bodies.iter().filter(|b| b.squad != i || b.soldier != n) {
                if vehicle && !self.is_vehicle(b.squad) {
                    // Infantry get out of a vehicle's way.
                    continue;
                }
                let gap = b.radius + stats.radius + 0.2;
                let away = pos - b.pos;
                if away.x.abs() >= gap || away.y.abs() >= gap || away.length() >= gap {
                    continue;
                }
                let d = away.length();
                // Exactly stacked bodies part in opposite directions.
                let first = if (i, n) < (b.squad, b.soldier) { 1.0 } else { -1.0 };
                let away = if d > 1e-4 { away * (1.0 / d) } else { Pos::new(first, 0.0) };
                push = push + away * ((gap - d) * b.radius / (b.radius + stats.radius));
            }
            let push = push.normalized() * (push.length() * 0.5).min(stats.speed * DT);
            let to = field::push_out(&self.terrain, pos + stride + push, hull);

            let victim = self.state[i].victim[n].filter(|_| shooting).map(|(t, k)| self.squads[t].soldiers[k].pos);
            let facing = self.state[i].facing;
            let want = match victim {
                Some(v) => (v - to).normalized(),
                None if stride.length() > max * 0.3 => dir,
                None => facing,
            };
            let me = &mut self.squads[i].soldiers[n];
            me.pos = to;
            me.facing = if vehicle { facing } else { turn(me.facing, want, self.rules.infantry_turn * DT) };
        }
    }
}
