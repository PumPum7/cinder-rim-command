use super::*;
use crate::{battle::DT, field};

const DANGER: f32 = 15.0;
const SHARE: f32 = 1.0 / 3.0;

impl Battle {
    fn locked(&self, enemy: usize, ally: usize) -> bool {
        self.on_field(enemy)
            && self.on_field(ally)
            && !self.squads[enemy].routed
            && !self.squads[ally].routed
            && self.squads[enemy].centre().distance(self.squads[ally].centre()) <= DANGER
    }

    /// Keep a hold-fire order specific to the dangerous target, not the whole field.
    pub(crate) fn withholding(&self, i: usize, target: usize) -> bool {
        matches!(self.state[i].duty,Some(Duty::Withhold{enemy,..}) if enemy==target)
    }

    pub(super) fn clear_of_fire(&self, enemy: usize, ally: usize) -> bool {
        !self.locked(enemy, ally)
    }

    fn exchanging_fire(&self, a: usize, b: usize) -> bool {
        self.shooting(a)
            && self.state[a]
                .victim
                .iter()
                .zip(&self.squads[a].soldiers)
                .any(|(victim, m)| m.health > 0.0 && victim.is_some_and(|(t, _)| t == b))
    }

    /// Normal shooting has already happened this tick. Look for a gun due next tick,
    /// without running the combat hit rolls or changing anyone's normal target.
    fn ready_gun(&self, i: usize, pos: Pos) -> Option<usize> {
        let s = &self.squads[i];
        s.soldiers.iter().enumerate().position(|(n, m)| {
            m.health > 0.0
                && self.state[i].reload[n] <= DT
                && m.pos.distance(pos) <= s.setup.stats.range
                && field::can_see(&self.terrain, m.pos, pos)
        })
    }

    pub(super) fn try_danger_close(&mut self, side: Side) -> bool {
        let Some((holder, _)) = self.countdown().filter(|(holder, _)| *holder != side) else {
            return false;
        };
        for i in 0..self.squads.len() {
            let heavy = &self.squads[i];
            if heavy.setup.side != side || self.kind(i) != UnitKind::Heavy || self.state[i].moving || !self.available(i)
            {
                continue;
            }
            for &k in &self.state[i].seen {
                if !self.available(k) || !self.shooting(k) {
                    continue;
                }
                let pos = self.squads[k].centre();
                let decisive =
                    self.objectives().iter().any(|o| o.owner == Some(holder) && o.pos.distance(pos) <= o.radius);
                if !decisive || self.ready_gun(i, pos).is_none() {
                    continue;
                }
                let Some(j) = (0..self.squads.len()).find(|&j| {
                    j != i
                        && self.squads[j].setup.side == side
                        && self.available(j)
                        && self.squads[j].suppression >= self.rules.pinned
                        && Self::strength(&self.squads[j]) >= self.rules.spent_strength
                        && self.locked(k, j)
                        && self.exchanging_fire(k, j)
                        && self.exchanging_fire(j, k)
                        && field::can_see(&self.terrain, pos, self.squads[j].centre())
                }) else {
                    continue;
                };
                let squad = heavy.setup.id;
                let ally = self.squads[j].setup.id;
                let t = heavy.setup.officer.traits;
                let bond = self
                    .affairs
                    .history
                    .bonds
                    .iter()
                    .find_map(|&(a, b, bond)| (((a, b) == (squad, ally)) || ((b, a) == (squad, ally))).then_some(bond))
                    .unwrap_or(0);
                let cautious = t.caution >= 0.6;
                let rival = t.aggression >= 0.8 && bond <= -2;
                let prefers =
                    if !cautious && (rival || t.aggression >= 0.7 && bond <= 0) { Choice::A } else { Choice::B };
                self.raise(
                    PendingDecision {
                        id: 0,
                        situation: Situation::DangerClose,
                        side,
                        squad,
                        other: Some(self.squads[k].setup.id),
                        ally: Some(ally),
                        prize: None,
                        pos,
                        prefers,
                        options: vec![
                            option(Choice::A, vec![Cost::Damage { squad: ally, share: SHARE }]),
                            option(Choice::B, vec![]),
                        ],
                    },
                    cautious || rival,
                );
                return true;
            }
        }
        false
    }

    pub(super) fn danger_close(&mut self, n: usize, d: SettledDecision, pos: Pos) {
        let i = self.index(d.squad);
        let target = d.other.unwrap();
        let ally = d.ally.unwrap();
        let enemy = self.index(target);
        let j = self.index(ally);
        if d.choice == Choice::B {
            self.assign(i, Some(Duty::Withhold { enemy, ally: j }));
        } else {
            let gun = self.ready_gun(i, pos).expect("pending shot is frozen");
            let from = self.squads[i].soldiers[gun].pos;
            self.state[i].reload[gun] = self.squads[i].setup.stats.fire_interval;
            self.state[i].fired = Some(self.tick);
            self.state[i].hits += 1;
            self.emit(EventKind::Shot { squad: d.squad, soldier: gun as u32, target, from, to: pos, hit: true });
            // Concentrated fire and spillover use the usual casualty and morale path.
            for (victim, share) in [(enemy, 1.0), (j, SHARE)] {
                self.state[victim].shot_at = Some(self.tick);
                for soldier in 0..self.squads[victim].soldiers.len() {
                    let health = self.squads[victim].soldiers[soldier].health;
                    self.wound(Some(i), victim, soldier, health * share, 1.0);
                }
            }
            self.mark(d.squad, Mark::FiredOnTheirOwn);
            self.loyalty(ally, -0.08);
            self.affairs.consequences.push(Consequence::Bond { a: d.squad, b: ally, steps: -1 });
            if d.overruled() {
                self.loyalty(d.squad, 0.05);
            }
        }
        self.conclude(n, Outcome::Done);
    }
}
