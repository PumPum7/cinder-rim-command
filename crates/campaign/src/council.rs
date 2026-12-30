//! The Slack Bell. A vote changes the war immediately; support can be spent later.
use crate::{Campaign, CampaignEvent, CommandError, Phase, WorldId, debates, rules};
use sim::{Choice, Side::League};

#[cfg(test)]
mod tests;

const ACTS: usize = 6;
const SESSION: u32 = 4;
const SUPPORT_CAP: u32 = 5;
const ORDER_COST: u32 = 2;
const CHOICES: [Choice; 3] = [Choice::A, Choice::B, Choice::C];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Directive {
    SafePassage,
    Salvage,
    RapidLift,
}

impl Directive {
    pub const ALL: [Self; 3] = [Self::SafePassage, Self::Salvage, Self::RapidLift];

    pub fn title(self) -> &'static str {
        match self {
            Self::SafePassage => "Quiet skies",
            Self::Salvage => "Yard detail",
            Self::RapidLift => "Priority lift",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::SafePassage => "Hold League orbital fire. No battle allegiance loss on League worlds.",
            Self::Salvage => "Repair 1 damage and all ruins on the selected League world now.",
            Self::RapidLift => "All League relief flights land six seconds earlier this turn.",
        }
    }
}

pub struct Response {
    pub choice: Choice,
    pub label: &'static str,
    pub effect: &'static str,
    pub available: bool,
}

pub struct Motion {
    pub title: &'static str,
    pub body: &'static str,
    pub responses: [Response; 3],
    pub vote: Option<Choice>,
    pub open: bool,
    pub closes: u32,
}

pub struct CouncilView {
    pub index: usize,
    pub support: [u32; 3],
    pub active: Option<Directive>,
    pub legacy: &'static str,
    pub pending: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Council {
    votes: [Option<Choice>; ACTS],
    support: [u32; 3],
    pub(crate) active: Option<Directive>,
}

impl Default for Council {
    fn default() -> Self {
        Self {
            votes: [None; ACTS],
            support: [1; 3],
            active: None,
        }
    }
}

impl Council {
    fn index(turn: u32) -> usize {
        ((turn.saturating_sub(1) / SESSION) as usize).min(ACTS - 1)
    }

    fn record(&mut self, index: usize, vote: Choice) {
        let bloc = vote as usize;
        let rival = (bloc + 2) % 3;
        self.support[bloc] = (self.support[bloc] + 2).min(SUPPORT_CAP);
        self.support[rival] = self.support[rival].saturating_sub(1);
        self.votes[index] = Some(vote);
    }

    fn legacy(&self) -> &'static str {
        use Choice::*;
        match self.votes {
            [Some(A), Some(A), _, _, _, Some(A)] => "The Compact now bears the signatures of the former wards.",
            [_, _, _, _, _, Some(A)] => "The crews have seats at the peace table.",
            [_, _, _, _, _, Some(B)] => "The yards will write the terms of reconstruction.",
            [_, _, _, _, _, Some(C)] => "The fleet keeps custody of the settlement.",
            [Some(A), Some(A), ..] => "Wards have a vote and the contracts are public.",
            [Some(A), ..] => "Wards carry their own votes into the chamber.",
            [_, Some(A), ..] => "The contracts are public. The wards still have no vote.",
            _ if self.votes.iter().all(Option::is_none) => "The old charter stands. No motion has passed.",
            _ if self.votes.iter().filter(|v| **v == Some(C)).count() >= 2 => {
                "Fleet officers speak for a generation still under orders."
            }
            _ if self.votes.iter().filter(|v| **v == Some(B)).count() >= 2 => {
                "The yards hold the purse. The wards still have no vote."
            }
            _ => "The old charter stands. The ward galleries have no vote.",
        }
    }

    pub(crate) fn encode(&self) -> String {
        let mut text = String::new();
        for vote in self.votes {
            text.push(vote.map_or('-', |v| (b'A' + v as u8) as char));
        }
        for support in self.support {
            text.push((b'0' + support as u8) as char);
        }
        text.push(self.active.map_or('-', |d| (b'A' + d as u8) as char));
        text
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        let bytes = text.as_bytes();
        if bytes.len() != ACTS + 4 {
            return Err("invalid council record length".into());
        }
        let mut state = Self::default();
        for (i, &v) in bytes[..ACTS].iter().enumerate() {
            match v {
                b'-' => (),
                b'A'..=b'C' => state.record(i, CHOICES[(v - b'A') as usize]),
                _ => return Err("invalid council vote".into()),
            }
        }
        state.active = match bytes[ACTS + 3] {
            b'-' => None,
            v @ b'A'..=b'C' => Some(Directive::ALL[(v - b'A') as usize]),
            _ => return Err("invalid directive".into()),
        };
        // Replaying the votes without spending gives an upper bound on remaining support.
        for (i, limit) in state.support.iter_mut().enumerate() {
            let n = bytes[ACTS + i].checked_sub(b'0').ok_or("invalid support")? as u32;
            // A vote can follow an order and replenish a capped bloc in the same turn.
            if n > *limit || (state.active == Some(Directive::ALL[i]) && !state.votes.contains(&Some(CHOICES[i]))) {
                return Err("impossible council support".into());
            }
            *limit = n;
        }
        Ok(state)
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        if c.turn == 0
            || c.turn > rules::TURN_LIMIT
            || (matches!(c.phase, Phase::Over(_)) && self.active.is_some())
            || (c.player != Some(League) && *self != Self::default())
            || self.votes[Self::index(c.turn) + 1..].iter().any(Option::is_some)
        {
            return Err("invalid council history");
        }
        Ok(())
    }
}

impl Campaign {
    pub fn council(&self) -> CouncilView {
        let index = Council::index(self.turn);
        CouncilView {
            index,
            support: self.council.support,
            active: self.council.active,
            legacy: self.council.legacy(),
            pending: self.player == Some(League)
                && self.phase == Phase::Orders
                && self.turn <= ACTS as u32 * SESSION
                && self.council.votes[index].is_none(),
        }
    }

    pub fn motion(&self, index: usize) -> Option<Motion> {
        let view = self.council();
        if self.player != Some(League) || index > view.index {
            return None;
        }
        let votes = self.council.votes;
        let (title, body, labels) = debates::debate(index, votes[0] == Some(Choice::A), votes[1] == Some(Choice::A));
        let open = view.pending && index == view.index;
        let effects = [
            match index {
                0 => "Pay 2. New League conquests start at 35 allegiance.",
                1 => "Pay 2. Restore 8 allegiance on the least loyal world.",
                2 => "Pay 2. Wounded League officers recover 1 turn sooner.",
                3 => "Pay 2. Cut unrest on all League worlds by 1 turn.",
                4 => "Pay 2. End short rations on all League fleets.",
                _ => "Pay 2. Restore 5 allegiance on every League world.",
            },
            match index {
                1 => "+5 materiel. Each League yard loses 5 allegiance.",
                2 => "Cut all League yard queues by 1 turn (minimum 1).",
                4 => "Repair 1 damage at every League muster yard.",
                5 => "+6 materiel. League yards lose 10 allegiance.",
                _ => "+3 materiel. Most loyal League world loses 5 allegiance.",
            },
            match index {
                1 => "+1 supply. Cut Fleet short rations by 1 turn.",
                2 => "Restock every League fleet to 3 supply.",
                3 => "+1 supply. Rally shaken League fleet squads.",
                4 => "Unstall League fleets and rally their shaken squads.",
                5 => "Full fleet supply and an end to short rations.",
                _ => "+1 supply to all League fleets, up to 3.",
            },
        ];
        let responses = CHOICES.map(|choice| Response {
            choice,
            label: labels[choice as usize],
            effect: effects[choice as usize],
            available: open && (choice != Choice::A || self.materiel(League) >= 2),
        });
        Some(Motion {
            title,
            body,
            responses,
            vote: votes[index],
            open,
            closes: (index as u32 + 1) * SESSION,
        })
    }

    pub fn vote(&mut self, choice: Choice) -> Result<(), CommandError> {
        self.orders_phase()?;
        if self.player != Some(League) {
            return Err(CommandError::NotYours);
        }
        let index = self.council().index;
        let motion = self
            .motion(index)
            .filter(|m| m.open)
            .ok_or(CommandError::NoSuchChoice)?;
        let response = &motion.responses[choice as usize];
        if !response.available {
            return Err(CommandError::NotEnoughMateriel);
        }
        self.council.record(index, choice);
        match choice {
            Choice::A => {
                self.materiel[League as usize] -= 2;
                self.ward_motion(index);
            }
            Choice::B => self.yard_motion(index),
            Choice::C => self.fleet_motion(index),
        }
        self.events.push(CampaignEvent::Bulletin {
            side: League,
            text: format!("Council: {}", response.label),
        });
        Ok(())
    }

    fn yard_motion(&mut self, index: usize) {
        let worlds = self.worlds.iter_mut().filter(|w| w.owner == Some(League));
        match index {
            1 | 5 => {
                let (credit, resentment) = if index == 1 { (5, 5) } else { (6, 10) };
                self.materiel[League as usize] += credit;
                for w in worlds.filter(|w| w.yard) {
                    w.allegiance = w.allegiance.saturating_sub(resentment);
                }
            }
            2 => {
                for w in worlds {
                    for build in &mut w.building {
                        build.turns_left = build.turns_left.saturating_sub(1).max(1);
                    }
                }
            }
            4 => {
                for w in worlds.filter(|w| w.yard) {
                    w.damage = w.damage.saturating_sub(1);
                }
            }
            _ => {
                self.materiel[League as usize] += 3;
                if let Some(w) = worlds.max_by_key(|w| w.allegiance) {
                    w.allegiance = w.allegiance.saturating_sub(5);
                }
            }
        }
    }

    fn fleet_motion(&mut self, index: usize) {
        for f in self.fleets.iter_mut().filter(|f| f.side == League) {
            f.supply = match index {
                2 | 5 => rules::MAX_SUPPLY,
                4 => f.supply,
                _ => (f.supply + 1).min(rules::MAX_SUPPLY),
            };
            match index {
                1 => f.hungry = f.hungry.saturating_sub(1),
                3 | 4 => {
                    if index == 4 {
                        f.stalled = false;
                    }
                    for squad in &mut f.squads {
                        squad.shaken = false;
                    }
                }
                5 => f.hungry = 0,
                _ => {}
            }
        }
    }

    fn ward_motion(&mut self, index: usize) {
        let owned = self.worlds.iter_mut().filter(|w| w.owner == Some(League));
        match index {
            0 => (), // The charter applies at each conquest, not to existing worlds.
            1 => {
                if let Some(w) = owned.min_by_key(|w| w.allegiance) {
                    w.allegiance = (w.allegiance + 8).min(100);
                }
            }
            2 => {
                for o in self.officers.iter_mut().filter(|o| o.side == League) {
                    crate::turn::recover_wound(o, &mut self.events);
                }
            }
            3 => {
                for w in owned {
                    w.unrest = w.unrest.saturating_sub(1);
                }
            }
            4 => {
                for f in self.fleets.iter_mut().filter(|f| f.side == League) {
                    f.hungry = 0;
                }
            }
            _ => {
                for w in owned {
                    w.allegiance = (w.allegiance + 5).min(100);
                }
            }
        }
    }

    pub(crate) fn conquest_allegiance(&self, by: sim::Side) -> u32 {
        if by == League && self.council.votes[0] == Some(Choice::A) {
            35
        } else {
            30
        }
    }

    pub fn can_direct(&self, order: Directive, at: WorldId) -> Result<(), CommandError> {
        self.orders_phase()?;
        if self.player != Some(League) {
            return Err(CommandError::NotYours);
        }
        if self.council.active.is_some() || self.council.support[order as usize] < ORDER_COST {
            return Err(CommandError::NoSuchChoice);
        }
        if order == Directive::Salvage {
            let w = self.world(at).ok_or(CommandError::UnknownId)?;
            if w.owner != Some(League) {
                return Err(CommandError::NotYours);
            }
            if w.occupation.is_some() {
                return Err(CommandError::UnderOccupation);
            }
            if w.damage == 0 && !self.has_ruins(at) {
                return Err(CommandError::NothingToRebuild);
            }
        }
        Ok(())
    }

    /// Mobilisation costs one even on a quiet turn. A single refund also respects
    /// the support floor if a later vote took a point from the same bloc.
    pub(crate) fn settle_directive(&mut self) {
        let Some(order) = self.council.active else { return };
        if order == Directive::Salvage || self.directive_applies(order) {
            return;
        }
        let support = &mut self.council.support[order as usize];
        *support = (*support + 1).min(SUPPORT_CAP);
        self.council.active = None;
        self.events.push(CampaignEvent::Bulletin {
            side: League,
            text: format!("{}: no matching battle. One support returned (cap 5).", order.title()),
        });
    }

    pub fn direct(&mut self, order: Directive, at: WorldId) -> Result<(), CommandError> {
        self.can_direct(order, at)?;
        self.council.support[order as usize] -= ORDER_COST;
        self.council.active = Some(order);
        let text = if order == Directive::Salvage {
            self.repair_battlefield(at);
            let w = &mut self.worlds[at.0 as usize];
            w.damage = w.damage.saturating_sub(1);
            format!("Order: yard detail cleared {}.", w.name)
        } else {
            format!("Order: {} for turn {}.", order.title(), self.turn)
        };
        self.events.push(CampaignEvent::Bulletin { side: League, text });
        Ok(())
    }
}
