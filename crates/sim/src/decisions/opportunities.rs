use super::*;
use crate::field;

const COVER_TIME: u32 = 20 * SECOND;

impl Battle {
    fn retreating(&self, side: Side) -> impl Iterator<Item = usize> + '_ {
        (0..self.squads.len()).filter(move |&i| {
            let s = &self.squads[i];
            s.setup.side == side && matches!(s.order, Order::FallBack(_)) && self.available(i)
        })
    }

    pub(super) fn volunteer(&self, side: Side) -> Option<SquadId> {
        self.retreating(side)
            .filter(|&i| self.squads[i].setup.officer.traits.loyalty >= 0.6)
            .map(|i| self.squads[i].setup.id)
            .next()
    }

    pub(super) fn try_rearguard(&mut self, side: Side) -> bool {
        let group: Vec<_> = self.retreating(side).collect();
        if group.len() < 2 {
            return false;
        }
        let Some((i, k)) = group
            .iter()
            .filter_map(|&i| {
                let from = self.squads[i].centre();
                self.state[i]
                    .seen
                    .iter()
                    .copied()
                    .find(|&k| {
                        self.on_field(k)
                            && !self.squads[k].routed
                            && from.distance(self.squads[k].centre()) <= self.squads[k].setup.stats.range
                    })
                    .map(|k| (i, k))
            })
            .max_by(|&(a, _), &(b, _)| {
                self.squads[a].setup.officer.traits.loyalty.total_cmp(&self.squads[b].setup.officer.traits.loyalty)
            })
        else {
            return false;
        };
        let i = group.iter().copied().find(|&j| self.squads[j].setup.officer.traits.loyalty >= 0.8).unwrap_or(i);
        let s = &self.squads[i];
        let squad = s.setup.id;
        let t = s.setup.officer.traits;
        let prefers = if t.loyalty >= 0.8 {
            Choice::A
        } else if t.loyalty <= 0.3 || t.caution > t.aggression {
            Choice::B
        } else {
            Choice::C
        };
        let costs = group.iter().map(|&j| Cost::Exposed(self.squads[j].setup.id)).collect();
        self.raise(
            PendingDecision {
                id: 0,
                situation: Situation::Rearguard,
                side,
                squad,
                other: Some(self.squads[k].setup.id),
                ally: None,
                prize: None,
                pos: s.centre(),
                prefers,
                options: vec![
                    option(Choice::A, vec![Cost::LikelyLost(squad)]),
                    option(Choice::B, costs),
                    option(Choice::C, vec![]),
                ],
            },
            t.loyalty >= 0.8 || t.loyalty <= 0.3,
        );
        true
    }

    pub(super) fn start_rearguard(&mut self, n: usize, d: SettledDecision) {
        let until = self.tick + COVER_TIME;
        let group: Vec<_> = self.retreating(d.side).collect();
        for i in group {
            let s = &self.squads[i];
            let task = if Some(s.setup.id) == d.acting {
                Duty::Rearguard
            } else {
                Duty::Retreat { until, covered: d.acting.is_some(), to: s.order.pos() }
            };
            self.assign(i, Some(task));
        }
        if let Some(squad) = d.acting {
            self.affairs.consequences.push(Consequence::FriendsLoyalty { squad, change: -0.05 });
            if d.choice == Choice::A && d.by == SettledBy::Player {
                self.mark(squad, Mark::LeftBehind);
            }
        } else {
            self.conclude(n, Outcome::Done);
        }
    }

    pub(super) fn resolve_rearguard(&mut self, n: usize, d: SettledDecision, ending: bool) {
        let squad = d.acting.unwrap();
        let i = self.index(squad);
        let lives = self.on_field(i);
        if lives && !ending && self.tick < d.tick + COVER_TIME {
            return;
        }
        self.assign(i, None);
        if lives {
            self.mark(squad, Mark::HeldTheDoor);
            self.loyalty(squad, 0.08);
        }
        self.conclude(n, if lives { Outcome::Lived } else { Outcome::Lost });
    }

    pub(super) fn try_prize(&mut self, side: Side) -> bool {
        let Some(i) = (0..self.squads.len())
            .filter(|&i| {
                let s = &self.squads[i];
                s.setup.side == side
                    && self.available(i)
                    && !matches!(s.order, Order::FallBack(_))
                    && Self::strength(s) >= 0.5
                    && self.state[i].seen.iter().any(|&k| self.on_field(k))
            })
            .max_by(|&a, &b| Self::strength(&self.squads[a]).total_cmp(&Self::strength(&self.squads[b])))
        else {
            return false;
        };
        let s = &self.squads[i];
        let squad = s.setup.id;
        let t = s.setup.officer.traits;
        let start = s.centre();
        let core = self.squads.iter().find(|w| {
            w.setup.kind == UnitKind::Walker
                && w.setup.side != side
                && w.alive() == 0
                && !self.state[self.index(w.setup.id)].evacuated
                && w.soldiers.first().is_some_and(|m| m.pos.distance(start) > 15.0)
        });
        let (kind, target) = if let Some(w) = core {
            (PrizeKind::WalkerCore, w.soldiers[0].pos)
        } else {
            let forward = (start - self.state[i].home).normalized();
            let flank = Pos::new(-forward.y, forward.x);
            if self.rng.chance(0.5) {
                (PrizeKind::CommandPost, start + forward * 48.0 + flank * 24.0)
            } else {
                (PrizeKind::FuelStore, start + forward * 36.0 - flank * 32.0)
            }
        };
        let pos = field::push_out(&self.terrain, target, self.hull(i));
        if pos.distance(start) < 15.0
            || self.nav(i).path(&self.terrain, self.state[i].anchor, pos).first().is_none_or(|p| p.distance(pos) > 6.0)
        {
            return false;
        }
        let prize = Prize { side, pos, kind, until: self.tick + 120 * SECOND };
        self.affairs.prizes.push(prize);
        self.emit(EventKind::PrizeExposed(prize));
        let bold = t.aggression >= 0.7 && t.cunning >= 0.6 && t.loyalty < 0.5;
        let careful = t.caution >= 0.7;
        let prefers = if bold || !careful && t.aggression > t.caution { Choice::A } else { Choice::B };
        self.raise(
            PendingDecision {
                id: 0,
                situation: Situation::Prize,
                side,
                squad,
                other: None,
                ally: None,
                prize: Some(kind),
                pos,
                prefers,
                options: vec![option(Choice::A, vec![Cost::Exposed(squad)]), option(Choice::B, vec![])],
            },
            bold || careful,
        );
        true
    }

    pub(super) fn start_raid(&mut self, n: usize, d: SettledDecision, pos: Pos) {
        let i = self.index(d.squad);
        if d.choice == Choice::A {
            self.assign(i, Some(Duty::Raid(pos)));
        } else {
            if self.squads[i].setup.officer.traits.aggression >= 0.7 {
                self.loyalty(d.squad, -0.03);
            }
            self.close_prize(d.side, false);
            self.conclude(n, Outcome::Done);
        }
    }

    fn close_prize(&mut self, side: Side, taken: bool) {
        let k = self.affairs.prizes.iter().position(|p| p.side == side).unwrap();
        let prize = self.affairs.prizes.remove(k);
        self.emit(EventKind::PrizeClosed { prize, taken });
    }

    pub(super) fn resolve_raid(&mut self, n: usize, d: SettledDecision, ending: bool) {
        let i = self.index(d.squad);
        let prize = *self.prizes().iter().find(|p| p.side == d.side).unwrap();
        let s = &self.squads[i];
        let fit = self.on_field(i) && !s.routed && self.tick < prize.until;
        let taken = fit && s.centre().distance(prize.pos) <= 6.0;
        if fit && !taken && !ending {
            return;
        }
        let t = s.setup.officer.traits;
        if d.by != SettledBy::Player && t.loyalty < 0.5 && t.aggression >= 0.7 && t.cunning >= 0.6 {
            if taken || s.alive() == 0 {
                self.state[i].departed = Some(taken);
            }
            if taken {
                self.mark(d.squad, Mark::TookTheInitiative);
            }
        }
        let outcome = if taken {
            self.affairs.consequences.push(Consequence::Prize { side: d.side, kind: prize.kind });
            if self.blocker(i).is_some() { Outcome::CutOff } else { Outcome::Taken }
        } else {
            Outcome::Failed
        };
        self.assign(i, None);
        self.close_prize(d.side, taken);
        self.conclude(n, outcome);
    }
}
