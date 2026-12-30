use super::*;

const RITE: u32 = 20 * SECOND;
const LIFT: u32 = 90 * SECOND;
const RING: f32 = 12.0;

impl Battle {
    pub(super) fn try_machine(&mut self, side: Side) -> bool {
        // A contested objective can buy time on the hold clock, never on the battle clock.
        if self.time_limit.saturating_sub(self.tick) < LIFT {
            return false;
        }
        let ours = self.objectives().iter().filter(|o| o.owner == Some(side)).count();
        let theirs = self.objectives().iter().filter(|o| o.owner.is_some_and(|s| s != side)).count();
        if ours >= theirs || self.countdown().is_none_or(|(holder, left)| holder == side || left < 20.0) {
            return false;
        }
        for i in 0..self.squads.len() {
            let walker = &self.squads[i];
            if walker.setup.side != side
                || self.kind(i) != UnitKind::Walker
                || !self.on_field(i)
                || Self::strength(walker) >= 0.25
            {
                continue;
            }
            let pos = walker.centre();
            let Some(j) = self.allies_near(i, pos, 18.0).filter(|&j| self.available(j)).min_by(|&a, &b| {
                pos.distance(self.squads[a].centre()).total_cmp(&pos.distance(self.squads[b].centre()))
            }) else {
                continue;
            };
            let squad = walker.setup.id;
            let ally = self.squads[j].setup.id;
            let t = walker.setup.officer.traits;
            let faithful = side == Side::Synod && t.loyalty >= 0.7;
            let cautious = side == Side::League && t.caution >= 0.7;
            let prefers = if cautious {
                Choice::A
            } else if faithful || t.loyalty >= 0.6 {
                Choice::B
            } else if t.loyalty < 0.4 {
                Choice::C
            } else {
                Choice::A
            };
            let mut costs = vec![Cost::LikelyLost(squad)];
            if side == Side::Synod {
                costs.push(Cost::Busy { squad, seconds: (RITE / SECOND) as f32 });
            }
            self.raise(
                PendingDecision {
                    id: 0,
                    situation: Situation::FallenMachine,
                    side,
                    squad,
                    other: None,
                    ally: Some(ally),
                    prize: None,
                    pos,
                    prefers,
                    options: vec![
                        option(Choice::A, costs),
                        ChoiceOption {
                            choice: Choice::B,
                            squad: Some(ally),
                            costs: vec![Cost::Busy { squad: ally, seconds: (LIFT / SECOND) as f32 }],
                        },
                        option(Choice::C, vec![Cost::LikelyLost(squad)]),
                    ],
                },
                faithful || cautious,
            );
            return true;
        }
        false
    }

    pub(super) fn start_machine(&mut self, n: usize, d: SettledDecision) {
        let i = self.index(d.squad);
        match d.choice {
            Choice::B => {
                self.assign(i, Some(Duty::Disabled));
                self.assign(self.index(d.ally.unwrap()), Some(Duty::Rescue(i)));
            }
            Choice::A if d.side == Side::Synod => self.assign(i, Some(Duty::Disabled)),
            Choice::A | Choice::C => {
                if d.choice == Choice::C {
                    self.affairs.consequences.push(Consequence::Salvaged { squad: d.squad });
                }
                self.discard_machine(i);
                self.conclude(n, Outcome::Done);
            }
        }
    }

    // Only the machine is lost. A crew still aboard when hit uses normal officer fate.
    fn discard_machine(&mut self, i: usize) {
        self.state[i].evacuated = true;
        self.wound(None, i, 0, self.squads[i].soldiers[0].health, 1.0);
    }

    pub(super) fn resolve_machine(&mut self, n: usize, d: SettledDecision, ending: bool) {
        let i = self.index(d.squad);
        let alive = self.on_field(i);
        let recovering = d.choice == Choice::B;
        let elapsed = self.tick - d.tick;
        let ready = elapsed >= if recovering { LIFT } else { RITE };
        let j = self.index(d.ally.unwrap());
        let guarded = self.on_field(j)
            && !self.squads[j].routed
            && (elapsed < 20 * SECOND || self.squads[j].centre().distance(self.squads[i].centre()) <= RING);
        if alive && (!recovering || guarded) && !ready && !ending {
            return;
        }
        self.assign(i, None);
        if recovering {
            self.assign(j, None);
        }
        let outcome = if !alive {
            Outcome::Failed
        } else if recovering && guarded && ready {
            self.squads[i].exit = Some(Exit::Recovered);
            self.squads[i].decision = None;
            for st in &mut self.state {
                st.seen.retain(|&j| j != i);
            }
            self.affairs.consequences.push(Consequence::Recovered { squad: d.squad });
            Outcome::Saved
        } else {
            self.discard_machine(i);
            if !recovering && ready { Outcome::Done } else { Outcome::Failed }
        };
        self.conclude(n, outcome);
    }
}
