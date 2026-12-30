//! The neutral powers between the two sides: standing, treaties, broken pacts and a negotiated
//! end to the war. Only talking to an envoy sets the rival legation to work, so a campaign
//! without diplomacy plays as if there were none.
use crate::campaign::{Campaign, capital};
use crate::content::{self, WORLD_COUNT};
use crate::rules::UNREST;
use crate::types::*;
use sim::Side;

mod powers;
#[cfg(test)]
mod tests;
use powers::POWERS;

pub const ENVOYS: usize = POWERS.len();
/// Turns of talks in which every term must hold.
pub const CONCORD_TURNS: u32 = 4;
const SIDES: [Side; 2] = [Side::League, Side::Synod];
const ESCROW: usize = 0;
const KEEPERS: usize = 1;
const BREAKERS: usize = 2;
const HOLDOUTS: usize = 3;

const LIMIT: i32 = 100;
const RELIEF: i32 = 14;
const RELIEF_RIVAL: i32 = 4;
const RELIEF_ENEMY: i32 = 2;
const CHARTER_STANDING: i32 = 5;
const GUARANTEE_STANDING: i32 = 15;
const GUARANTEE_NAME: i32 = -10;
const ALLIANCE_STANDING: i32 = 55;
const ALLIANCE_NAME: i32 = 10;
/// Below these a treaty lapses, without a breach.
const ALLIANCE_LAPSES: i32 = 25;
const TREATY_LAPSES: i32 = -15;
const EMBARGO: u32 = 8;
const BREACH_NAME: i32 = 30;
const SEIZED_STORES: u32 = 4;
const CONCORD_NAME: i32 = 15;
const CONCORD_POWERS: usize = 3;
const CONCORD_WORLDS: usize = 11;
const CONCORD_RESTRAINT: u32 = 3;
/// The rival legation leaves this much for the army.
const LEGATION_RESERVE: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Offer {
    Relief,
    Charter,
    Guarantee,
    Alliance,
    /// Peace talks, through the Escrow only.
    Concord,
    Renounce,
}

impl Offer {
    pub const ALL: [Self; 6] =
        [Self::Relief, Self::Charter, Self::Guarantee, Self::Alliance, Self::Concord, Self::Renounce];

    pub fn label(self) -> &'static str {
        match self {
            Self::Relief => "Send relief",
            Self::Charter => "Trade charter",
            Self::Guarantee => "Guarantee",
            Self::Alliance => "Alliance",
            Self::Concord => "Peace talks",
            Self::Renounce => "Break treaty",
        }
    }

    /// Materiel, paid when the offer is accepted.
    pub fn cost(self) -> u32 {
        match self {
            Self::Relief | Self::Charter => 3,
            Self::Guarantee => 4,
            Self::Alliance => 8,
            Self::Concord => 10,
            Self::Renounce => 0,
        }
    }

    fn treaty(self) -> Treaty {
        match self {
            Self::Charter => Treaty::Charter,
            Self::Guarantee => Treaty::Guarantee,
            Self::Alliance => Treaty::Alliance,
            Self::Relief | Self::Concord | Self::Renounce => Treaty::None,
        }
    }
}

/// From loose to close. A power has at most one treaty with each side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Treaty {
    #[default]
    None,
    Charter,
    Guarantee,
    Alliance,
}

impl Treaty {
    const ALL: [Self; 4] = [Self::None, Self::Charter, Self::Guarantee, Self::Alliance];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No treaty",
            Self::Charter => "Trade charter",
            Self::Guarantee => "Guarantee",
            Self::Alliance => "Alliance",
        }
    }
}

/// One power as a side sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envoy {
    pub index: usize,
    pub name: &'static str,
    pub speaker: &'static str,
    pub about: &'static str,
    /// What moves its standing every turn.
    pub interest: &'static str,
    pub homes: [WorldId; 2],
    /// The power that resents help given to this one.
    pub rival: usize,
    /// From -100 to 100.
    pub standing: i32,
    pub mood: &'static str,
    /// Change in standing next turn if nothing else happens.
    pub trend: i32,
    pub treaty: Treaty,
    /// Turns since the treaty was signed.
    pub turns: u32,
    /// Treaties are public.
    pub enemy_treaty: Treaty,
    /// Turns until it talks again after a breach.
    pub embargo: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferView {
    pub offer: Offer,
    pub cost: u32,
    pub effect: String,
    /// Why it can't be made now.
    pub blocked: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConcordView {
    pub talking: bool,
    pub progress: u32,
    pub needed: u32,
    /// All must hold to open talks and in every turn of them.
    pub terms: Vec<ConcordTerm>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConcordTerm {
    pub label: &'static str,
    pub met: bool,
    pub detail: String,
}

/// How one power stands with one side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pact {
    standing: i32,
    treaty: Treaty,
    /// Turn the treaty was signed; 0 without one.
    signed: u32,
    embargo: u32,
    /// Turn of the last deal; 0 for never.
    dealt: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Legation {
    reputation: i32,
    /// Turns since this side last seized a world from the enemy.
    restraint: u32,
    /// Turns of agreement reached; `None` without talks.
    talks: Option<u32>,
    pacts: [Pact; ENVOYS],
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Compact {
    /// The player has made an offer, so the other side's legation is at work too.
    engaged: bool,
    /// League, Synod.
    legations: [Legation; 2],
    /// Owners at the end of last turn, to tell who took what.
    owners: [Option<Side>; WORLD_COUNT as usize],
}

impl Default for Compact {
    fn default() -> Self {
        let mut legation = Legation::default();
        for (pact, power) in legation.pacts.iter_mut().zip(&POWERS) {
            pact.standing = power.standing;
        }
        let mut owners = [None; WORLD_COUNT as usize];
        for (owner, world) in owners.iter_mut().zip(content::worlds()) {
            *owner = world.owner;
        }
        Self { engaged: false, legations: [legation; 2], owners }
    }
}

impl Compact {
    // engaged;side;side;owners. A side is reputation,restraint,talks and five numbers a power.
    pub(crate) fn encode(&self) -> String {
        let sides = self.legations.map(|l| {
            let talks = l.talks.map_or("-".into(), |n| n.to_string());
            let mut out = format!("{},{},{talks}", l.reputation, l.restraint);
            for p in l.pacts {
                out += &format!(",{},{},{},{},{}", p.standing, p.treaty as u32, p.signed, p.embargo, p.dealt);
            }
            out
        });
        let owners: String = self
            .owners
            .iter()
            .map(|o| match o {
                None => 'N',
                Some(Side::League) => 'L',
                Some(Side::Synod) => 'S',
            })
            .collect();
        format!("{};{};{};{owners}", u32::from(self.engaged), sides[0], sides[1])
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        let parts: Vec<&str> = text.split(';').collect();
        let &[engaged, league, synod, owners] = parts.as_slice() else {
            return Err("invalid treaty record".into());
        };
        let engaged = match engaged {
            "0" => false,
            "1" => true,
            _ => return Err("invalid legation flag".into()),
        };
        let mut compact =
            Self { engaged, legations: [decode_side(league)?, decode_side(synod)?], ..Self::default() };
        if owners.len() != compact.owners.len() {
            return Err("invalid treaty map".into());
        }
        for (owner, c) in compact.owners.iter_mut().zip(owners.chars()) {
            *owner = match c {
                'N' => None,
                'L' => Some(Side::League),
                'S' => Some(Side::Synod),
                _ => return Err("invalid treaty map".into()),
            };
        }
        Ok(compact)
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        let within = |n: i32| (-LIMIT..=LIMIT).contains(&n);
        for l in &self.legations {
            if !within(l.reputation) || l.talks.is_some_and(|n| n > CONCORD_TURNS) {
                return Err("legation out of range");
            }
            for p in &l.pacts {
                if !within(p.standing)
                    || p.embargo > EMBARGO
                    || p.dealt > c.turn
                    || p.signed > c.turn
                    || (p.treaty == Treaty::None) != (p.signed == 0)
                {
                    return Err("treaty out of range");
                }
            }
        }
        let allied = |s: usize, i: usize| self.legations[s].pacts[i].treaty == Treaty::Alliance;
        if (0..ENVOYS).any(|i| allied(0, i) && allied(1, i)) {
            return Err("a power allied to both sides");
        }
        if SIDES.iter().any(|&s| (0..ENVOYS).any(|i| allied(s as usize, i) && allied(s as usize, POWERS[i].rival))) {
            return Err("alliances with rival powers");
        }
        Ok(())
    }

    fn pact(&self, side: Side, i: usize) -> &Pact {
        &self.legations[side as usize].pacts[i]
    }
    fn pact_mut(&mut self, side: Side, i: usize) -> &mut Pact {
        &mut self.legations[side as usize].pacts[i]
    }
    fn shift(&mut self, side: Side, i: usize, by: i32) {
        let p = self.pact_mut(side, i);
        p.standing = (p.standing + by).clamp(-LIMIT, LIMIT);
    }
    fn shift_name(&mut self, side: Side, by: i32) {
        let l = &mut self.legations[side as usize];
        l.reputation = (l.reputation + by).clamp(-LIMIT, LIMIT);
    }
}

fn decode_side(text: &str) -> Result<Legation, String> {
    let fields: Vec<&str> = text.split(',').collect();
    if fields.len() != 3 + 5 * ENVOYS {
        return Err("invalid legation".into());
    }
    let signed = |i: usize| fields[i].parse::<i32>().map_err(|_| "invalid treaty number".to_string());
    let count = |i: usize| fields[i].parse::<u32>().map_err(|_| "invalid treaty number".to_string());
    let mut l = Legation {
        reputation: signed(0)?,
        restraint: count(1)?,
        talks: if fields[2] == "-" { None } else { Some(count(2)?) },
        ..Legation::default()
    };
    for (n, pact) in l.pacts.iter_mut().enumerate() {
        let at = 3 + 5 * n;
        *pact = Pact {
            standing: signed(at)?,
            treaty: *Treaty::ALL.get(count(at + 1)? as usize).ok_or("unknown treaty")?,
            signed: count(at + 2)?,
            embargo: count(at + 3)?,
            dealt: count(at + 4)?,
        };
    }
    Ok(l)
}

fn mood(standing: i32) -> &'static str {
    match standing {
        ..=-40 => "Hostile",
        -39..=-10 => "Resentful",
        -9..=14 => "Wary",
        15..=39 => "Cordial",
        40..=69 => "Friendly",
        _ => "Devoted",
    }
}

impl Campaign {
    // Views

    pub fn envoy(&self, side: Side, index: usize) -> Option<Envoy> {
        let power = POWERS.get(index)?;
        let pact = self.compact.pact(side, index);
        Some(Envoy {
            index,
            name: power.name,
            speaker: power.speaker,
            about: power.about,
            interest: power.interest,
            homes: power.homes,
            rival: power.rival,
            standing: pact.standing,
            mood: mood(pact.standing),
            trend: self.drift(side, index),
            treaty: pact.treaty,
            turns: if pact.treaty == Treaty::None { 0 } else { self.turn.saturating_sub(pact.signed) },
            enemy_treaty: self.compact.pact(enemy_of(side), index).treaty,
            embargo: pact.embargo,
        })
    }

    /// The offers that make sense for this power now, possible or not.
    pub fn offers(&self, side: Side, index: usize) -> Vec<OfferView> {
        if index >= ENVOYS {
            return vec![];
        }
        let treaty = self.compact.pact(side, index).treaty;
        Offer::ALL
            .into_iter()
            .filter(|offer| match offer {
                Offer::Relief => true,
                Offer::Charter | Offer::Guarantee | Offer::Alliance => treaty < offer.treaty(),
                Offer::Concord => index == ESCROW,
                Offer::Renounce => treaty != Treaty::None,
            })
            .map(|offer| OfferView {
                offer,
                cost: offer.cost(),
                effect: offer_effect(index, offer),
                blocked: self.assess(side, index, offer).err().map(|(_, reason)| reason),
            })
            .collect()
    }

    pub fn concord(&self, side: Side) -> ConcordView {
        let l = &self.compact.legations[side as usize];
        let guaranteed = l.pacts.iter().filter(|p| p.treaty >= Treaty::Guarantee).count();
        let escrow = l.pacts[ESCROW].treaty;
        let held = self.worlds.iter().filter(|w| w.owner == Some(side) && w.occupation.is_none()).count();
        let home = &self.worlds[capital(side).0 as usize];
        let safe = home.owner == Some(side) && home.occupation.is_none();
        let grip = self.worlds[capital(enemy_of(side)).0 as usize].owner == Some(side);
        let quiet = l.restraint.min(CONCORD_RESTRAINT);
        let term = |label, met, detail| ConcordTerm { label, met, detail };
        ConcordView {
            talking: l.talks.is_some(),
            progress: l.talks.unwrap_or(0),
            needed: CONCORD_TURNS,
            terms: vec![
                term("Escrow guaranteed", escrow >= Treaty::Guarantee, format!("Now: {}", escrow.label())),
                term(
                    "Powers guaranteed",
                    guaranteed >= CONCORD_POWERS,
                    format!("{guaranteed} of {CONCORD_POWERS}, alliances count"),
                ),
                term("Good name", l.reputation >= CONCORD_NAME, format!("Reputation {} of {CONCORD_NAME}", l.reputation)),
                term("Strength", held >= CONCORD_WORLDS, format!("{held} of {CONCORD_WORLDS} worlds held")),
                term("Secure capital", safe, if safe { "Safe" } else { "Lost or occupied" }.into()),
                term(
                    "Restraint",
                    quiet == CONCORD_RESTRAINT && !grip,
                    if grip {
                        "You hold the enemy capital".into()
                    } else {
                        format!("{quiet} of {CONCORD_RESTRAINT} turns no conquest")
                    },
                ),
            ],
        }
    }

    /// From -100 to 100: whether this side is known to keep its word.
    pub fn reputation(&self, side: Side) -> i32 {
        self.compact.legations[side as usize].reputation
    }

    /// Materiel per turn from charters, less what guaranteed worlds keep for themselves.
    /// Not part of `output`.
    pub fn treaty_income(&self, side: Side) -> i32 {
        (0..ENVOYS).map(|i| self.charter_income(side, i) as i32 - self.home_rule(side, i) as i32).sum()
    }

    /// The side the powers made peace with, once its talks are complete.
    pub fn peace_winner(&self) -> Option<Side> {
        let side = self.player?;
        (self.compact.legations[side as usize].talks == Some(CONCORD_TURNS)).then_some(side)
    }

    /// A player's fleets may pass through and guard an unclaimed world under treaty, but
    /// don't seize it. An ally's world joins of its own accord.
    pub(crate) fn honours_neutrality(&self, side: Side, at: WorldId) -> bool {
        self.world(at).is_some_and(|w| w.owner.is_none())
            && powers::at(at).is_some_and(|i| match self.compact.pact(side, i).treaty {
                Treaty::Alliance => true, // Leave accession to join_allies, even if a friendly fleet is here.
                Treaty::Charter | Treaty::Guarantee => self.player == Some(side),
                Treaty::None => false,
            })
    }

    // Commands

    pub fn can_negotiate(&self, envoy: usize, offer: Offer) -> Result<(), CommandError> {
        let side = self.player.ok_or(CommandError::NotYours)?;
        self.assess(side, envoy, offer).map_err(|(error, _)| error)
    }

    pub fn negotiate(&mut self, envoy: usize, offer: Offer) -> Result<(), CommandError> {
        self.can_negotiate(envoy, offer)?;
        let side = self.player.ok_or(CommandError::NotYours)?;
        self.compact.engaged = true;
        self.strike(side, envoy, offer);
        Ok(())
    }

    fn assess(&self, side: Side, i: usize, offer: Offer) -> Result<(), (CommandError, String)> {
        self.orders_phase().map_err(|e| (e, "Envoys only talk while you give orders".into()))?;
        self.terms_met(side, i, offer)
    }

    /// Everything but the phase, which doesn't matter to the rival legation.
    fn terms_met(&self, side: Side, i: usize, offer: Offer) -> Result<(), (CommandError, String)> {
        let no = |reason: String| Err((CommandError::NoSuchChoice, reason));
        let Some(power) = POWERS.get(i) else {
            return Err((CommandError::UnknownId, "No such power".into()));
        };
        let l = &self.compact.legations[side as usize];
        let pact = &l.pacts[i];
        if offer == Offer::Renounce {
            return if pact.treaty == Treaty::None { no("There is no treaty to break".into()) } else { Ok(()) };
        }
        if pact.embargo > 0 {
            let s = if pact.embargo == 1 { "" } else { "s" };
            return no(format!("They won't talk for {} more turn{s}", pact.embargo));
        }
        if pact.dealt == self.turn {
            return no("One deal per turn".into());
        }
        let needs = |standing: i32, name: i32| {
            if pact.standing < standing {
                no(format!("Needs standing {standing}"))
            } else if l.reputation < name {
                no(format!("Needs reputation {name}"))
            } else {
                Ok(())
            }
        };
        if offer.treaty() != Treaty::None && pact.treaty >= offer.treaty() {
            return no("Already covered by your treaty".into());
        }
        match offer {
            Offer::Charter => needs(CHARTER_STANDING, -LIMIT)?,
            Offer::Guarantee => needs(GUARANTEE_STANDING, GUARANTEE_NAME)?,
            Offer::Alliance => {
                if self.compact.pact(enemy_of(side), i).treaty == Treaty::Alliance {
                    return no("Allied with the enemy".into());
                }
                if l.pacts[power.rival].treaty == Treaty::Alliance {
                    return no(format!("You are allied with {}", POWERS[power.rival].name));
                }
                needs(ALLIANCE_STANDING, ALLIANCE_NAME)?;
            }
            Offer::Concord => {
                if i != ESCROW {
                    return no("Only the Escrow can host talks".into());
                }
                if l.talks.is_some() {
                    return no("Talks are under way".into());
                }
                if let Some(term) = self.concord(side).terms.into_iter().find(|t| !t.met) {
                    return no(format!("{}: {}", term.label, term.detail));
                }
            }
            Offer::Relief | Offer::Renounce => {}
        }
        if self.materiel(side) < offer.cost() {
            return Err((CommandError::NotEnoughMateriel, format!("Needs {} materiel", offer.cost())));
        }
        Ok(())
    }

    /// Only after `terms_met`.
    fn strike(&mut self, side: Side, i: usize, offer: Offer) {
        let (turn, power) = (self.turn, &POWERS[i]);
        self.materiel[side as usize] -= offer.cost();
        self.compact.pact_mut(side, i).dealt = turn;
        match offer {
            Offer::Relief => {
                self.compact.shift(side, i, RELIEF);
                self.compact.shift(side, power.rival, -RELIEF_RIVAL);
                self.compact.shift(enemy_of(side), i, -RELIEF_ENEMY);
                let worst = power
                    .homes
                    .into_iter()
                    .map(|w| w.0 as usize)
                    .filter(|&w| self.worlds[w].owner != Some(enemy_of(side)))
                    .max_by_key(|&w| (self.worlds[w].damage, std::cmp::Reverse(w)));
                if let Some(w) = worst {
                    self.worlds[w].damage = self.worlds[w].damage.saturating_sub(1);
                }
            }
            Offer::Charter | Offer::Guarantee | Offer::Alliance => {
                let treaty = offer.treaty();
                let pact = self.compact.pact_mut(side, i);
                pact.treaty = treaty;
                pact.signed = turn;
                self.proclaim(format!("{} and the {side:?} sign a treaty: {}.", power.name, treaty.label().to_lowercase()));
                if treaty == Treaty::Alliance {
                    self.compact.shift(side, power.rival, -10);
                }
            }
            Offer::Concord => {
                self.compact.legations[side as usize].talks = Some(0);
                self.proclaim(format!("The {side:?} opens peace talks at the Escrow."));
            }
            Offer::Renounce => {
                self.materiel[side as usize] += SEIZED_STORES;
                self.breach(side, i);
            }
        }
    }

    /// Everyone hears of a broken pact, and that power's people under this flag revolt.
    fn breach(&mut self, side: Side, i: usize) {
        let power = &POWERS[i];
        *self.compact.pact_mut(side, i) =
            Pact { standing: -60, embargo: EMBARGO, dealt: self.turn, ..Pact::default() };
        for other in (0..ENVOYS).filter(|&o| o != i) {
            self.compact.shift(side, other, if other == ESCROW { -24 } else { -12 });
        }
        self.compact.shift_name(side, -BREACH_NAME);
        for at in power.homes {
            let w = &mut self.worlds[at.0 as usize];
            if w.owner == Some(side) {
                w.allegiance = w.allegiance.saturating_sub(30);
                w.unrest = UNREST;
            }
        }
        self.proclaim(format!("The {side:?} breaks its treaty with {}. Every envoy takes note.", power.name));
        self.end_talks(side, "The treaty behind them is broken.");
    }

    fn end_talks(&mut self, side: Side, why: &str) {
        if self.compact.legations[side as usize].talks.take().is_some() {
            self.proclaim(format!("The peace talks collapse. {why}"));
        }
    }

    /// Public news, for both sides' dispatches.
    fn proclaim(&mut self, text: String) {
        for side in SIDES {
            self.events.push(CampaignEvent::Bulletin { side, text: text.clone() });
        }
    }

    // The turn

    /// After worlds changed hands, before production and upkeep.
    pub(crate) fn advance_compacts(&mut self) {
        self.judge_conquests();
        for side in SIDES {
            self.settle_treaties(side);
        }
        for side in SIDES {
            self.join_allies(side);
        }
        for side in SIDES {
            self.continue_talks(side);
        }
        if let Some(player) = self.player {
            self.rival_legation(enemy_of(player));
        }
        for (owner, w) in self.compact.owners.iter_mut().zip(&self.worlds) {
            *owner = w.owner;
        }
    }

    fn judge_conquests(&mut self) {
        for l in &mut self.compact.legations {
            l.restraint = l.restraint.saturating_add(1);
        }
        for (w, original) in content::worlds().into_iter().enumerate() {
            let at = WorldId(w as u32);
            let (before, now) = (self.compact.owners[w], self.worlds[w].owner);
            // An uprising can also change the owner, but only fleets conquer.
            let Some(by) = now
                .filter(|&by| before != now && self.fleets.iter().any(|f| f.at == at && f.side == by))
            else {
                continue;
            };
            // Taking back your own is no provocation.
            if before == Some(enemy_of(by)) && original.owner != Some(by) {
                self.compact.legations[by as usize].restraint = 0;
            }
            let Some(i) = powers::at(at) else { continue };
            match (before, self.compact.pact(by, i).treaty) {
                (None, Treaty::Alliance) => {}
                (None, Treaty::None) => {
                    self.compact.shift(by, i, -12);
                    self.compact.shift_name(by, -2);
                }
                (None, _) => self.breach(by, i),
                // Driving out the enemy is what a protector is for.
                (Some(_), Treaty::None) => self.compact.shift(by, i, -2),
                (Some(_), _) => self.compact.shift(by, i, 6),
            }
            let loser = enemy_of(by);
            if self.compact.pact(loser, i).treaty >= Treaty::Guarantee {
                self.compact.shift(loser, i, -8);
                let text = format!("{}: why was {} left undefended?", POWERS[i].name, self.world_name(at));
                self.events.push(CampaignEvent::Bulletin { side: loser, text });
            }
        }
    }

    fn settle_treaties(&mut self, side: Side) {
        let s = side as usize;
        let drift: [i32; ENVOYS] = std::array::from_fn(|i| self.drift(side, i));
        self.materiel[s] += (0..ENVOYS).map(|i| self.charter_income(side, i)).sum::<u32>();
        for (i, power) in POWERS.iter().enumerate() {
            self.compact.shift(side, i, drift[i]);
            let owed = self.home_rule(side, i);
            if self.materiel[s] >= owed {
                self.materiel[s] -= owed;
            } else {
                self.compact.shift(side, i, -3);
            }
            let turn = self.turn;
            let pact = self.compact.pact_mut(side, i);
            pact.embargo = pact.embargo.saturating_sub(1);
            if pact.treaty != Treaty::None && pact.standing < TREATY_LAPSES {
                pact.treaty = Treaty::None;
                pact.signed = 0;
                self.proclaim(format!("{} and the {side:?}: the treaty lapses.", power.name));
            } else if pact.treaty == Treaty::Alliance && pact.standing < ALLIANCE_LAPSES {
                pact.treaty = Treaty::Guarantee;
                pact.signed = turn;
                self.proclaim(format!("{} and the {side:?}: the alliance ends, a guarantee remains.", power.name));
            }
        }
        let kept = self.compact.legations[s].pacts.iter().filter(|p| p.treaty != Treaty::None).count();
        self.compact.shift_name(side, kept.min(3) as i32);
    }

    /// Worlds of an allied power: free ones join, one a turn. Those under the enemy resist and
    /// finally change sides when nobody guards them.
    fn join_allies(&mut self, side: Side) {
        let enemy = enemy_of(side);
        for (i, power) in POWERS.iter().enumerate() {
            if self.compact.pact(side, i).treaty != Treaty::Alliance {
                continue;
            }
            let mut joined = false;
            for at in power.homes {
                let watched = self.fleets.iter().any(|f| f.at == at && f.side == enemy);
                let w = &mut self.worlds[at.0 as usize];
                let from = w.owner;
                if from == Some(enemy) {
                    w.allegiance = w.allegiance.saturating_sub(8);
                }
                let free = from.is_none() || from == Some(enemy) && w.allegiance <= 15 && w.garrison.is_empty();
                if joined || watched || !free {
                    continue;
                }
                joined = true;
                w.owner = Some(side);
                self.homefront.handover(at);
                w.allegiance = 75;
                w.unrest = 1;
                w.occupation = None;
                w.fortified = false;
                w.building.clear();
                self.events.push(CampaignEvent::WorldTaken { world: at, by: side, from });
                self.proclaim(format!("{} joins the {side:?} under its alliance.", self.world_name(at)));
            }
        }
    }

    fn continue_talks(&mut self, side: Side) {
        let Some(progress) = self.compact.legations[side as usize].talks else { return };
        let failed = self.concord(side).terms.into_iter().find(|t| !t.met);
        let (next, text) = match failed {
            None => {
                let next = (progress + 1).min(CONCORD_TURNS);
                (next, format!("Peace talks advance: {next} of {CONCORD_TURNS}."))
            }
            Some(term) if progress == 0 => {
                self.compact.shift(side, ESCROW, -10);
                self.end_talks(side, &format!("{}: {}.", term.label, term.detail));
                return;
            }
            Some(term) => {
                let next = progress - 1;
                (next, format!("Peace talks slip to {next} of {CONCORD_TURNS}. {}: {}.", term.label, term.detail))
            }
        };
        self.compact.legations[side as usize].talks = Some(next);
        self.events.push(CampaignEvent::Bulletin { side, text });
    }

    /// The automated side courts whichever power is closest to the player, from the same
    /// treasury and under the same rules. Its generals don't always respect what it signs.
    fn rival_legation(&mut self, side: Side) {
        let player = enemy_of(side);
        let pressed = self.compact.legations[player as usize].talks.is_some();
        let pace = match self.difficulty {
            Difficulty::Cadet => return,
            _ if pressed => 2,
            Difficulty::Standard => 4,
            Difficulty::Veteran => 3,
        };
        if !self.compact.engaged || !self.turn.is_multiple_of(pace) {
            return;
        }
        let mut targets: Vec<usize> = (0..ENVOYS).collect();
        targets.sort_by_key(|&i| (std::cmp::Reverse(self.compact.pact(player, i).standing), i));
        for i in targets {
            if self.compact.pact(side, i).standing < -40 {
                continue;
            }
            let best = [Offer::Alliance, Offer::Charter, Offer::Relief].into_iter().find(|&offer| {
                self.materiel(side) >= LEGATION_RESERVE + offer.cost() && self.terms_met(side, i, offer).is_ok()
            });
            if let Some(offer) = best {
                self.strike(side, i, offer);
                return;
            }
        }
    }

    // Numbers

    fn holds(&self, side: Side, i: usize) -> u32 {
        POWERS[i].homes.iter().filter(|w| self.worlds[w.0 as usize].owner == Some(side)).count() as u32
    }

    /// Nothing gets through when the enemy holds both worlds.
    fn charter_income(&self, side: Side, i: usize) -> u32 {
        let open = self.compact.pact(side, i).treaty == Treaty::Charter && self.holds(enemy_of(side), i) < 2;
        if open { POWERS[i].charter } else { 0 }
    }

    fn home_rule(&self, side: Side, i: usize) -> u32 {
        if self.compact.pact(side, i).treaty == Treaty::Guarantee { self.holds(side, i) } else { 0 }
    }

    /// Each power judges by its own interests. Drift alone makes neither a friend for life nor
    /// a mortal enemy.
    fn drift(&self, side: Side, i: usize) -> i32 {
        let l = &self.compact.legations[side as usize];
        let pact = &l.pacts[i];
        if pact.embargo > 0 {
            return 0;
        }
        let homes = POWERS[i].homes;
        let fleets = self.fleets.iter().filter(|f| f.side == side && homes.contains(&f.at)).count();
        let mut by = match i {
            ESCROW => 2 * i32::from(self.mercy[side as usize].signum()) + i32::from(l.reputation >= 10),
            KEEPERS => match fleets {
                0 => 1,
                1 => 0,
                _ => -2,
            },
            BREAKERS => match self.materiel(side) {
                0..4 => -1,
                4..12 => 0,
                _ => 1,
            },
            HOLDOUTS if self.worlds.iter().any(|w| w.owner == Some(side) && w.damage >= 2) => -1,
            _ => 1,
        };
        let held = self.holds(side, i) as i32;
        by += match pact.treaty {
            Treaty::None => -held,
            Treaty::Charter => 0,
            // A fleet on guard is a promise kept in public.
            Treaty::Guarantee => 1 + held + i32::from(fleets > 0),
            Treaty::Alliance => 1,
        };
        if l.pacts[POWERS[i].rival].treaty == Treaty::Alliance {
            by -= 2;
        }
        if i == BREAKERS && l.talks.is_some() {
            by -= 4;
        }
        let ceiling = if pact.treaty == Treaty::None { 40 } else { 75 };
        if by > 0 { by.min((ceiling - pact.standing).max(0)) } else { by.max((-40 - pact.standing).min(0)) }
    }
}

/// Next to the rules so that the screen can't disagree with them.
fn offer_effect(i: usize, offer: Offer) -> String {
    let power = &POWERS[i];
    let rival = POWERS[power.rival].name;
    match offer {
        Offer::Relief => format!("+{RELIEF} standing, 1 repair. {rival} -{RELIEF_RIVAL}, enemy -{RELIEF_ENEMY}."),
        Offer::Charter => format!("+{} materiel a turn. You can't seize their free worlds.", power.charter),
        Offer::Guarantee => "Protect them. Worlds you hold cost 1 a turn. Needed for peace.".into(),
        Offer::Alliance => format!("Their free worlds join you. Angers {rival}."),
        Offer::Concord => format!("Keep all terms for {CONCORD_TURNS} turns to win. Angers {rival}."),
        Offer::Renounce => format!("+{SEIZED_STORES} materiel. Reputation -{BREACH_NAME}. Every power turns on you."),
    }
}
