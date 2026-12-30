//! Lasting decisions during a battle: when they come up, who settles them, what they do.
use crate::api::*;
use crate::battle::Battle;
use crate::situations::*;
use crate::types::*;

mod danger;
mod machine;
mod opportunities;
#[cfg(test)]
mod stage_tests;
mod surrender;
#[cfg(test)]
mod tests;

const SECOND: u32 = TICKS_PER_SECOND;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Duty {
    Guard(u32),
    Rearguard,
    Retreat { until: u32, covered: bool, to: Pos },
    Disabled,
    Withhold { enemy: usize, ally: usize },
    LastStand,
    AwaitRelief,
    Rescue(usize),
    Raid(Pos),
}

fn option(choice: Choice, costs: Vec<Cost>) -> ChoiceOption {
    ChoiceOption { choice, squad: None, costs }
}

/// How often one battle may ask the player.
const MOST_QUESTIONS: u32 = 2;

#[derive(Default)]
pub(crate) struct Affairs {
    player: Option<Side>,
    pub history: History,
    pub pending: Option<PendingDecision>,
    asked: u32,
    raised: u32,
    prizes: Vec<Prize>,
    pub settled: Vec<SettledDecision>,
    pub consequences: Vec<Consequence>,
}

impl Battle {
    /// Lets this side's player answer lasting decisions. Without it nothing is ever asked, and
    /// officers do what they prefer. Call before the first step.
    pub fn set_player(&mut self, side: Side) {
        self.affairs.player = Some(side);
    }

    /// What earlier battles left behind. Call before the first step.
    pub fn set_history(&mut self, history: History) {
        self.affairs.history = history;
    }

    /// The decision the battle waits for.
    pub fn pending(&self) -> Option<&PendingDecision> {
        self.affairs.pending.as_ref()
    }

    /// Targets that can be taken now.
    pub fn prizes(&self) -> &[Prize] {
        &self.affairs.prizes
    }

    /// Answers the pending decision, and the battle goes on. Returns false for another id or
    /// an option that wasn't offered.
    pub fn answer(&mut self, id: u32, choice: Choice) -> bool {
        let fits = |p: &mut PendingDecision| p.id == id && p.options.iter().any(|o| o.choice == choice);
        let Some(p) = self.affairs.pending.take_if(fits) else { return false };
        self.settle(p, choice, SettledBy::Player);
        self.check_end();
        true
    }

    /// Asks the player or lets the officer settle it. `strong` means the officer's traits
    /// leave nothing to ask.
    pub(crate) fn raise(&mut self, mut p: PendingDecision, strong: bool) {
        self.affairs.raised += 1;
        p.id = self.affairs.raised;
        let mute = self.squads[self.index(p.squad)].suppression >= self.rules.pinned;
        let prefers = p.prefers;
        if self.affairs.player != Some(p.side) {
            self.settle(p, prefers, SettledBy::Default);
        } else if strong || mute || self.affairs.asked >= MOST_QUESTIONS {
            self.settle(p, prefers, SettledBy::Officer);
        } else {
            self.affairs.asked += 1;
            self.emit(EventKind::Asked { decision: p.id });
            self.affairs.pending = Some(p);
        }
    }

    fn index(&self, id: SquadId) -> usize {
        self.squads.binary_search_by_key(&id, |s| s.setup.id).expect("decision participant")
    }

    fn available(&self, i: usize) -> bool {
        self.on_field(i) && !self.is_vehicle(i) && !self.squads[i].routed && self.state[i].duty.is_none()
    }

    fn assign(&mut self, i: usize, duty: Option<Duty>) {
        self.state[i].duty = duty;
        self.state[i].fresh = true;
    }

    pub(crate) fn disabled(&self, i: usize) -> bool {
        self.state[i].duty == Some(Duty::Disabled)
    }

    pub(crate) fn guarding(&self, i: usize) -> bool {
        matches!(self.state[i].duty, Some(Duty::Guard(_)))
    }

    pub(crate) fn stands_fast(&self, i: usize) -> bool {
        matches!(self.state[i].duty, Some(Duty::Rearguard | Duty::LastStand | Duty::AwaitRelief))
    }

    pub(crate) fn screened(&self, i: usize) -> bool {
        matches!(self.state[i].duty, Some(Duty::Retreat { covered: true, .. }))
    }

    pub(crate) fn exposure(&self, i: usize) -> f32 {
        match self.state[i].duty {
            Some(Duty::Retreat { covered: false, .. }) => 1.6,
            Some(Duty::Rearguard) => 1.3,
            _ => 1.0,
        }
    }

    pub(crate) fn duty_decision(&self, i: usize) -> Option<Decision> {
        use Duty::*;
        let (stance, move_to, reason) = match self.state[i].duty? {
            Withhold { .. } => return None,
            Disabled | Guard(_) | Rearguard | LastStand | AwaitRelief => (Stance::Hold, None, Reason::FollowingOrder),
            Retreat { to, .. } => (Stance::Retreat, Some(to), Reason::FollowingOrder),
            Rescue(k) => (Stance::Advance, Some(self.squads[k].centre()), Reason::SupportingAlly),
            Raid(pos) => (Stance::Advance, Some(pos), Reason::PressingAdvantage),
        };
        let target = self.state[i].seen.first().map(|&k| self.squads[k].setup.id);
        Some(Decision { stance, move_to, target, board: None, reason })
    }

    pub(crate) fn update_decisions(&mut self) {
        self.resolve_tasks(false);
        for i in 0..self.state.len() {
            if let Some(Duty::Withhold { enemy, ally }) = self.state[i].duty
                && self.clear_of_fire(enemy, ally)
            {
                self.assign(i, None);
            }
            if let Some(Duty::Guard(end) | Duty::Retreat { until: end, .. }) = self.state[i].duty
                && (self.tick >= end || self.squads[i].routed)
            {
                self.assign(i, None);
            }
        }
        if self.try_surrender() {
            return;
        }
        if self.tick.is_multiple_of(SECOND) {
            let league = self.fighting(Side::League).count();
            let synod = self.fighting(Side::Synod).count();
            if league > 0 && synod > 0 && league.abs_diff(synod) <= 1 {
                for side in [Side::League, Side::Synod] {
                    let offered = |kind| self.affairs.settled.iter().any(|d| d.side == side && d.situation == kind);
                    let machine = !offered(Situation::FallenMachine);
                    let close = !offered(Situation::DangerClose);
                    if machine && self.try_machine(side) || close && self.try_danger_close(side) {
                        return;
                    }
                }
            }
        }
        for side in [Side::League, Side::Synod] {
            let offered = |kind| self.affairs.settled.iter().any(|d| d.side == side && d.situation == kind);
            let rear = !offered(Situation::Rearguard);
            let prize = !offered(Situation::Prize);
            if rear && self.try_rearguard(side) {
                return;
            }
            // The relief flights have priority over a discretionary raid.
            let raid_from = if self.descent { 75 } else { 30 };
            if prize && self.tick >= raid_from * SECOND && self.tick.is_multiple_of(SECOND) && self.try_prize(side) {
                return;
            }
        }
    }

    fn settle(&mut self, p: PendingDecision, choice: Choice, by: SettledBy) {
        let acting = match (p.situation, choice) {
            (Situation::Rearguard, Choice::C) => self.volunteer(p.side),
            (Situation::OurSurrender, Choice::C) => p.other,
            (Situation::Prize | Situation::Rearguard, Choice::B) => None,
            _ => Some(p.squad),
        };
        let d = SettledDecision {
            id: p.id,
            tick: self.tick,
            situation: p.situation,
            side: p.side,
            squad: p.squad,
            other: p.other,
            ally: p.ally,
            prize: p.prize,
            prefers: p.prefers,
            choice,
            by,
            acting,
            outcome: None,
        };
        let n = self.affairs.settled.len();
        self.affairs.settled.push(d);
        self.emit(EventKind::Settled(d));
        if d.overruled() {
            self.loyalty(d.squad, -0.05);
        }
        match p.situation {
            Situation::DangerClose => self.danger_close(n, d, p.pos),
            Situation::FallenMachine => self.start_machine(n, d),
            Situation::Rearguard => self.start_rearguard(n, d),
            Situation::Prize => self.start_raid(n, d, p.pos),
            Situation::TheirSurrender | Situation::OurSurrender => self.terms(n, d),
            _ => unreachable!("not a field decision"),
        }
    }

    fn loyalty(&mut self, squad: SquadId, change: f32) {
        self.affairs.consequences.push(Consequence::Loyalty { squad, change });
    }

    fn mark(&mut self, squad: SquadId, mark: Mark) {
        self.affairs.consequences.push(Consequence::Mark { squad, mark });
    }

    fn conclude(&mut self, n: usize, outcome: Outcome) {
        self.affairs.settled[n].outcome = Some(outcome);
        let d = self.affairs.settled[n];
        if d.overruled() && matches!(outcome, Outcome::Lived | Outcome::Taken | Outcome::Saved) {
            self.loyalty(d.squad, 0.05);
        }
        self.emit(EventKind::Concluded(d));
    }

    fn resolve_tasks(&mut self, ending: bool) {
        for n in 0..self.affairs.settled.len() {
            let d = self.affairs.settled[n];
            if d.outcome.is_some() {
                continue;
            }
            match d.situation {
                Situation::FallenMachine => self.resolve_machine(n, d, ending),
                Situation::Rearguard => self.resolve_rearguard(n, d, ending),
                Situation::Prize => self.resolve_raid(n, d, ending),
                Situation::OurSurrender => self.resolve_resistance(n, d, ending),
                _ => unreachable!("already concluded"),
            }
        }
    }

    pub(crate) fn close_decisions(&mut self) {
        self.resolve_tasks(true);
    }
}
