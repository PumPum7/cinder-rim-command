use super::*;
use crate::{combat::dot, field};

const LOSS: f32 = 0.05;

fn opposite(side: Side) -> Side {
    match side {
        Side::League => Side::Synod,
        Side::Synod => Side::League,
    }
}

impl Battle {
    pub(crate) fn mercy_pressure(&self, i: usize) -> f32 {
        self.affairs.history.mercy[opposite(self.squads[i].setup.side) as usize] as f32 * 0.025
    }

    /// An enemy is across the route home, or close enough to overrun the squad.
    pub(super) fn blocker(&self, i: usize) -> Option<usize> {
        let s = &self.squads[i];
        let at = s.centre();
        let home = (self.state[i].home - at).normalized();
        (0..self.squads.len())
            .filter(|&k| {
                let e = &self.squads[k];
                if e.setup.side == s.setup.side || !self.on_field(k) || e.routed || self.kind(k) == UnitKind::Carrier {
                    return false;
                }
                let delta = e.centre() - at;
                let range = e.centre().distance(at);
                (range <= 24.0 || range <= 60.0 && dot(home, delta) > range * 0.55)
                    && field::can_see(&self.terrain, at, e.centre())
            })
            .min_by(|&a, &b| at.distance(self.squads[a].centre()).total_cmp(&at.distance(self.squads[b].centre())))
    }

    pub(super) fn try_surrender(&mut self) -> bool {
        for i in 0..self.squads.len() {
            let s = &self.squads[i];
            if self.state[i].offered_terms
                || self.state[i].duty.is_some()
                || !self.on_field(i)
                || self.is_vehicle(i)
                || self.mercy_pressure(i) < 0.0
            {
                continue;
            }
            let strength = Self::strength(s);
            let theirs = s.routed && strength < 0.30;
            if !theirs && (strength >= 0.35 || s.morale >= 0.3) {
                continue;
            }
            let Some(k) = self.blocker(i) else {
                continue;
            };
            let squad = s.setup.id;
            let side = s.setup.side;
            let pos = s.centre();
            if theirs && self.available(k) {
                let guard = &self.squads[k].setup;
                let t = guard.officer.traits;
                let refuse = t.aggression >= 0.75 && t.loyalty < 0.5;
                let accept = t.caution >= 0.7 || t.loyalty >= 0.8;
                let prefers = if refuse || !accept && t.aggression > t.caution { Choice::B } else { Choice::A };
                self.raise(
                    PendingDecision {
                        id: 0,
                        situation: Situation::TheirSurrender,
                        side: guard.side,
                        squad: guard.id,
                        other: Some(squad),
                        ally: None,
                        prize: None,
                        pos,
                        prefers,
                        options: vec![
                            option(Choice::A, vec![Cost::Busy { squad: guard.id, seconds: 60.0 }]),
                            option(Choice::B, vec![Cost::Exposed(guard.id)]),
                        ],
                    },
                    refuse || accept,
                );
                return true;
            }
            if strength >= 0.35 || s.morale >= 0.3 {
                continue;
            }
            let t = s.setup.officer.traits;
            let mut options = vec![
                option(Choice::A, vec![Cost::Captured(squad), Cost::Morale { side, loss: LOSS }]),
                option(Choice::B, vec![Cost::LikelyLost(squad)]),
            ];
            let ally = self
                .allies_near(i, pos, f32::INFINITY)
                .filter(|&j| self.available(j))
                .min_by(|&a, &b| {
                    pos.distance(self.squads[a].centre()).total_cmp(&pos.distance(self.squads[b].centre()))
                })
                .map(|j| self.squads[j].setup.id);
            if let Some(id) = ally {
                options.push(ChoiceOption {
                    choice: Choice::C,
                    squad: ally,
                    costs: vec![Cost::Exposed(id), Cost::LikelyLost(squad)],
                });
            }
            let stand = t.loyalty >= 0.85 && t.aggression >= 0.6;
            let friends = ally.is_some_and(|id| {
                self.affairs
                    .history
                    .bonds
                    .iter()
                    .any(|&(a, b, bond)| bond > 0 && ((a, b) == (squad, id) || (b, a) == (squad, id)))
            });
            let prefers = if stand {
                Choice::B
            } else if t.loyalty <= 0.3 {
                Choice::A
            } else if friends {
                Choice::C
            } else if t.aggression > t.caution {
                Choice::B
            } else {
                Choice::A
            };
            self.raise(
                PendingDecision {
                    id: 0,
                    situation: Situation::OurSurrender,
                    side,
                    squad,
                    other: ally,
                    ally,
                    prize: None,
                    pos,
                    prefers,
                    options,
                },
                stand || t.loyalty <= 0.3,
            );
            return true;
        }
        false
    }

    pub(super) fn terms(&mut self, n: usize, d: SettledDecision) {
        let theirs = d.situation == Situation::TheirSurrender;
        let captive = if theirs { d.other.unwrap() } else { d.squad };
        let i = self.index(captive);
        self.state[i].offered_terms = true;
        let captor = opposite(self.squads[i].setup.side);
        if theirs {
            let mercy = &mut self.affairs.history.mercy[captor as usize];
            // Even a captor with a spotless record loses all goodwill for refusing terms.
            let change = if d.choice == Choice::A { 1 } else { -2 - (*mercy).clamp(-2, 2) };
            *mercy = mercy.saturating_add(change).clamp(-2, 2);
            self.affairs.consequences.push(Consequence::Mercy { side: captor, change });
        }
        if d.choice == Choice::A {
            let s = &mut self.squads[i];
            s.exit = Some(Exit::Surrendered);
            s.decision = None;
            self.affairs.consequences.push(Consequence::Prisoners {
                captor,
                squad: captive,
                soldiers: s.alive() as u32,
            });
            self.emit(EventKind::Surrendered { squad: captive, to: captor });
            for st in &mut self.state {
                st.seen.retain(|&j| j != i);
            }
            if theirs {
                self.assign(self.index(d.squad), Some(Duty::Guard(self.tick + 60 * SECOND)));
            } else {
                for s in &mut self.squads {
                    if s.setup.side == d.side && s.arrival.is_none() && s.exit.is_none() {
                        s.morale = (s.morale - LOSS).max(0.0);
                    }
                }
            }
            self.conclude(n, Outcome::Done);
            return;
        }
        if self.squads[i].routed {
            self.squads[i].routed = false;
            self.emit(EventKind::Rallied { squad: captive });
        }
        if d.choice == Choice::C {
            self.assign(i, Some(Duty::AwaitRelief));
            self.assign(self.index(d.other.unwrap()), Some(Duty::Rescue(i)));
        } else {
            self.assign(i, Some(Duty::LastStand));
            if theirs {
                let k = self.index(d.squad);
                let t = self.squads[k].setup.officer.traits;
                if d.by != SettledBy::Player && t.aggression >= 0.75 && t.loyalty < 0.5 {
                    self.state[k].departed = Some(false);
                }
                for s in &self.squads {
                    if s.setup.side == d.side && s.arrival.is_none() && s.setup.officer.traits.caution >= 0.7 {
                        self.affairs.consequences.push(Consequence::Loyalty { squad: s.setup.id, change: -0.05 });
                    }
                }
                self.conclude(n, Outcome::Done);
            } else {
                self.loyalty(captive, -0.08);
            }
        }
    }

    pub(super) fn resolve_resistance(&mut self, n: usize, d: SettledDecision, ending: bool) {
        let i = self.index(d.squad);
        if d.choice == Choice::B {
            if !self.on_field(i) {
                self.conclude(n, Outcome::Lost);
            } else if ending {
                self.mark(d.squad, Mark::Unbroken);
                self.conclude(n, Outcome::Lived);
            }
            return;
        }
        let ally = d.other.unwrap();
        let k = self.index(ally);
        let fit = self.on_field(i) && self.on_field(k) && !self.squads[k].routed;
        let saved = fit && self.squads[i].centre().distance(self.squads[k].centre()) <= 12.0;
        if fit && !ending && !saved && self.tick < d.tick + 60 * SECOND {
            return;
        }
        self.assign(k, None);
        self.assign(i, None);
        if saved {
            self.affairs.consequences.push(Consequence::Bond { a: d.squad, b: ally, steps: 1 });
            for j in [i, k] {
                self.squads[j].morale = self.squads[j].morale.max(self.rules.rally_at);
                self.assign(
                    j,
                    Some(Duty::Retreat { until: self.tick + 15 * SECOND, covered: false, to: self.state[j].home }),
                );
            }
        }
        self.conclude(n, if saved { Outcome::Saved } else { Outcome::Failed });
    }
}
