//! Decisions between battles. The player's wait until the turn ends; the rest are settled at
//! once by whoever is on the spot.
use crate::campaign::{Campaign, Draw};
use crate::people::Part;
use crate::rules::*;
use crate::types::*;
use sim::{Choice, Mark, OfficerFate, Side};

const CHOICES: [Choice; 3] = [Choice::A, Choice::B, Choice::C];

/// Materiel an automated side keeps when it buys an officer back.
const RANSOM_RESERVE: u32 = 12;

impl Campaign {
    /// Open questions that still make sense, oldest first.
    pub fn dilemmas(&self) -> Vec<Dilemma> {
        self.dilemmas.iter().copied().filter(|d| self.stands(*d)).collect()
    }

    /// The answers open to the player now.
    pub fn choices(&self, id: DilemmaId) -> Vec<Choice> {
        let Some(d) = self.dilemmas().into_iter().find(|d| d.id == id) else { return vec![] };
        CHOICES.into_iter().filter(|&c| self.possible(d, c)).collect()
    }

    /// What happens if the turn ends without an answer.
    pub fn default_choice(&self, id: DilemmaId) -> Option<Choice> {
        self.dilemmas().into_iter().find(|d| d.id == id).and_then(|d| self.leaning(d))
    }

    pub fn decide(&mut self, side: Side, id: DilemmaId, choice: Choice) -> Result<(), CommandError> {
        self.orders_phase()?;
        let d = self.dilemmas().into_iter().find(|d| d.id == id).ok_or(CommandError::UnknownId)?;
        if d.side != side {
            return Err(CommandError::NotYours);
        }
        if !self.possible(d, choice) {
            return Err(CommandError::NoSuchChoice);
        }
        self.dilemmas.retain(|o| o.id != id);
        self.settle(d, choice, false);
        Ok(())
    }

    /// Puts a fit officer in command of a squad of their branch. An officer who already leads
    /// a squad at the same world swaps with the present one.
    pub fn appoint(&mut self, side: Side, squad: sim::SquadId, officer: OfficerId) -> Result<(), CommandError> {
        self.orders_phase()?;
        let to = self.squads().find(|s| s.id == squad).ok_or(CommandError::UnknownId)?;
        let new = self.officer(officer).ok_or(CommandError::UnknownId)?;
        if to.side != side || new.side != side {
            return Err(CommandError::NotYours);
        }
        if new.status != OfficerStatus::Active || new.branch != to.kind {
            return Err(CommandError::Unfit);
        }
        let old = to.officer;
        let from = self.squads().find(|s| s.officer == Some(officer)).map(|s| s.id);
        if let Some(from) = from {
            let at = |id| self.station(id).and_then(|s| self.place(s));
            if at(from) != at(squad) {
                return Err(CommandError::NotTogether);
            }
        }
        if let Some(s) = from.and_then(|id| self.squad_mut(id)) {
            s.officer = old;
        }
        if let Some(s) = self.squad_mut(squad) {
            s.officer = Some(officer);
        }
        Ok(())
    }

    /// Settles what the player left open. Called when the turn ends.
    pub(crate) fn settle_open(&mut self) {
        for d in self.dilemmas() {
            // An unanswered offer simply lapses and may come again.
            if let Some(choice) = self.leaning(d) && self.stands(d) {
                self.settle(d, choice, true);
            }
        }
        self.dilemmas.clear();
    }

    pub(crate) fn raise(&mut self, side: Side, situation: CampaignSituation) {
        let d = Dilemma { id: DilemmaId(self.next_dilemma), side, situation };
        self.next_dilemma += 1;
        if self.player == Some(side) {
            self.dilemmas.push(d);
            self.events.push(CampaignEvent::DecisionRaised { dilemma: d.id });
        } else if let Some(choice) = self.leaning(d) {
            self.settle(d, choice, true);
        }
    }

    /// Looks for the campaign's own situations at the end of a turn.
    pub(crate) fn raise_dilemmas(&mut self, side: Side, unpaid: u32) {
        self.raise_exchanges(side);

        // Upkeep that couldn't be paid comes out of somebody's rations.
        let s = side as usize;
        if unpaid >= SHORTFALL && self.turn >= self.rations_from[s] {
            let mut fleets: Vec<&Fleet> = self.fleets.iter().filter(|f| f.side == side).collect();
            fleets.sort_by_key(|f| (std::cmp::Reverse(f.squads.len()), f.id));
            if let [fleet, other, ..] = fleets[..] {
                let situation = CampaignSituation::ShortRations { fleet: fleet.id, other: other.id };
                self.rations_from[s] = self.turn + RATIONS_PAUSE;
                self.raise(side, situation);
            }
        }

        let falling: Vec<WorldId> = self
            .worlds
            .iter()
            .filter(|w| w.owner == Some(side) && w.yard_works())
            .filter(|w| w.occupation.is_some_and(|o| o.turns_left == 1))
            .map(|w| w.id)
            .collect();
        for world in falling {
            let relief = self
                .fleets
                .iter()
                .filter(|f| f.side == side && !f.stalled && self.neighbours(world).contains(&f.at))
                .max_by(|a, b| a.strength().total_cmp(&b.strength()).then(b.id.cmp(&a.id)))
                .map(|f| f.id);
            self.raise(side, CampaignSituation::HoldOrBurn { world, relief });
        }
    }

    fn raise_exchanges(&mut self, side: Side) {
        loop {
            let Some((officer, held)) = self.longest_held(side) else { return };
            let prisoner = self.longest_held(enemy_of(side)).map(|(id, _)| id);
            let price = ransom(self.officers[officer.0 as usize].rank());
            let situation = CampaignSituation::Exchange { officer, prisoner, price };
            if self.player == Some(side) {
                // The offer is repeated now and then, not every turn.
                let due = (held - EXCHANGE_AFTER).is_multiple_of(3);
                if due && (prisoner.is_some() || self.materiel(side) >= price) {
                    self.raise(side, situation);
                }
                return;
            }
            // Don't buy back the very officer offered in a pending swap.
            if self.dilemmas.iter().any(|d| matches!(d.situation,
                CampaignSituation::Exchange { prisoner: Some(id), .. } if id == officer
            )) {
                return;
            }
            let trade = prisoner.is_some() && self.player.is_none();
            if !trade && self.materiel(side) < price + RANSOM_RESERVE {
                return;
            }
            let situation = if trade { situation } else { CampaignSituation::Exchange { officer, prisoner: None, price } };
            self.raise(side, situation);
        }
    }

    /// Own officer in captivity for longest, if long enough for an exchange, and how long.
    fn longest_held(&self, side: Side) -> Option<(OfficerId, u32)> {
        self.officers
            .iter()
            .filter_map(|o| match o.status {
                OfficerStatus::Captive { turns } if o.side == side && turns >= EXCHANGE_AFTER => Some((o.id, turns)),
                _ => None,
            })
            .max_by_key(|&(id, turns)| (turns, std::cmp::Reverse(id)))
    }

    /// Whether the situation still exists.
    pub(crate) fn stands(&self, d: Dilemma) -> bool {
        let mine = |id| self.fleet(id).is_some_and(|f| f.side == d.side);
        match d.situation {
            CampaignSituation::Exchange { officer, .. } => {
                self.officer(officer).is_some_and(|o| o.side == d.side && self.is_captive(officer))
            }
            CampaignSituation::ShortRations { fleet, other } => mine(fleet) && mine(other),
            CampaignSituation::HoldOrBurn { world, .. } => {
                self.world(world).is_some_and(|w| w.owner == Some(d.side) && w.yard_works() && w.occupation.is_some())
            }
            CampaignSituation::TwoCommanders { officer, other, .. } => {
                let fleet = |id| self.fleets.iter().position(|f| f.squads.iter().any(|s| s.officer == Some(id)));
                fleet(officer).is_some() && fleet(officer) == fleet(other)
            }
            CampaignSituation::Disobedience { officer, .. } => {
                self.officer(officer).is_some_and(|o| o.side == d.side && o.status == OfficerStatus::Active)
            }
        }
    }

    fn is_captive(&self, id: OfficerId) -> bool {
        self.officer(id).is_some_and(|o| matches!(o.status, OfficerStatus::Captive { .. }))
    }

    fn possible(&self, d: Dilemma, choice: Choice) -> bool {
        match (d.situation, choice) {
            (CampaignSituation::Exchange { prisoner, .. }, Choice::A) => prisoner.is_some_and(|p| self.is_captive(p)),
            (CampaignSituation::Exchange { price, .. }, Choice::B) => self.materiel(d.side) >= price,
            (CampaignSituation::HoldOrBurn { world, relief }, Choice::C) => relief.is_some_and(|id| {
                self.fleet(id).is_some_and(|f| f.side == d.side && !f.stalled && self.neighbours(world).contains(&f.at))
            }),
            _ => true,
        }
    }

    /// What the people on the spot do when nobody tells them.
    fn leaning(&self, d: Dilemma) -> Option<Choice> {
        match d.situation {
            CampaignSituation::Exchange { .. } => [Choice::A, Choice::B].into_iter().find(|&c| {
                self.possible(d, c) && self.player != Some(d.side)
            }),
            CampaignSituation::ShortRations { fleet, other } => {
                let contact = |id| {
                    self.fleet(id).is_some_and(|f| {
                        let near: Vec<WorldId> = std::iter::once(f.at).chain(self.neighbours(f.at)).collect();
                        self.fleets.iter().any(|e| e.side != d.side && near.contains(&e.at))
                    })
                };
                // The quartermaster feeds the fleet in contact, or else the larger one.
                Some(if contact(other) && !contact(fleet) { Choice::B } else { Choice::A })
            }
            CampaignSituation::HoldOrBurn { .. } if self.player == Some(d.side) => Some(Choice::B),
            CampaignSituation::HoldOrBurn { relief, .. } => {
                let on_the_spot = relief.and_then(|id| self.commander(self.fleet(id)?)).map(|o| o.traits);
                Some(match on_the_spot {
                    Some(t) if t.cunning >= 0.6 && t.loyalty >= 0.5 => Choice::A,
                    _ => Choice::B,
                })
            }
            CampaignSituation::TwoCommanders { .. } => Some(Choice::B),
            // Saying nothing is an answer too, and changes nothing.
            CampaignSituation::Disobedience { .. } if self.player == Some(d.side) => None,
            CampaignSituation::Disobedience { worked, .. } => Some(if worked { Choice::A } else { Choice::B }),
        }
    }

    fn settle(&mut self, d: Dilemma, choice: Choice, alone: bool) {
        let side = d.side;
        let result = match d.situation {
            CampaignSituation::Exchange { officer, prisoner, price } => match choice {
                Choice::A | Choice::B => {
                    if let (Choice::A, Some(prisoner)) = (choice, prisoner) {
                        self.bring_home(prisoner);
                        let (league, synod) = if side == Side::League { (officer, prisoner) } else { (prisoner, officer) };
                        self.events.push(CampaignEvent::PrisonersExchanged { league, synod });
                    } else {
                        self.materiel[side as usize] -= price.min(self.materiel(side));
                        self.materiel[enemy_of(side) as usize] += price;
                        self.events.push(CampaignEvent::OfficerReturned { officer });
                    }
                    self.bring_home(officer);
                    "result.returned"
                }
                Choice::C => {
                    self.abandon(officer);
                    "result.refused"
                }
            },
            CampaignSituation::ShortRations { fleet, other } => {
                match choice {
                    Choice::A => self.starve(other, Some(fleet)),
                    Choice::B => self.starve(fleet, Some(other)),
                    Choice::C => {
                        self.starve(fleet, None);
                        self.starve(other, None);
                    }
                }
                if alone { "settled" } else { "" }
            }
            CampaignSituation::HoldOrBurn { world, relief } => match choice {
                Choice::A => {
                    let w = &mut self.worlds[world.0 as usize];
                    w.wrecked = WRECKED_TURNS;
                    w.building.clear();
                    self.events.push(CampaignEvent::YardWrecked { world, by: side });
                    let raised: Vec<OfficerId> = self
                        .officers
                        .iter()
                        .filter(|o| o.side == side && o.raised_at == Some(world))
                        .map(|o| o.id)
                        .collect();
                    for id in raised {
                        self.remember(id, Deed::HomeWrecked, Some(Site::World(world)), None);
                    }
                    if side == Side::League { "result.a.league" } else { "result.a.synod" }
                }
                Choice::B if alone => "settled.b",
                Choice::B => "",
                Choice::C => {
                    for f in self.fleets.iter_mut().filter(|f| Some(f.id) == relief) {
                        f.order = FleetOrder::Move(world);
                    }
                    ""
                }
            },
            CampaignSituation::TwoCommanders { officer, other, site } => match choice {
                Choice::A => {
                    self.transfer_officer(other);
                    self.remember(other, Deed::Transferred, Some(site), Some(officer));
                    ""
                }
                Choice::B if self.draw(Draw::Quarrel, d.id.0).chance(0.5) => {
                    // Strained is as good as it gets for now.
                    self.shift_bond(officer, other, true);
                    "result.b.settled"
                }
                Choice::B => {
                    let loyalty = |id: OfficerId| self.officers[id.0 as usize].traits.loyalty;
                    let worse = if loyalty(officer) < loyalty(other) { officer } else { other };
                    self.officers[worse.0 as usize].defiant = true;
                    "result.b.worse"
                }
                Choice::C => {
                    self.gain(officer, 20);
                    self.remember(officer, Deed::PutInCharge, Some(site), Some(other));
                    self.remember(other, Deed::PassedOver, Some(site), Some(officer));
                    ""
                }
            },
            CampaignSituation::Disobedience { officer, worked, site } => {
                self.judge(officer, worked, site, choice);
                match choice {
                    Choice::A => "result.a",
                    Choice::B => "result.b",
                    Choice::C => "result.c",
                }
            }
        };
        self.events.push(CampaignEvent::DecisionSettled { side, situation: d.situation, choice, alone, result });
    }

    /// The aftermath of a departure from orders.
    fn judge(&mut self, id: OfficerId, worked: bool, site: Site, choice: Choice) {
        let site = Some(site);
        match (choice, worked) {
            (Choice::A, _) => {
                self.remember(id, Deed::Commended, site, None);
                // Everyone else reads it as licence.
                let side = self.officers[id.0 as usize].side;
                for o in self.officers.iter_mut().filter(|o| o.side == side && o.id != id) {
                    if matches!(o.status, OfficerStatus::Active | OfficerStatus::Wounded { .. }) {
                        o.traits.aggression = (o.traits.aggression + 0.01).min((o.origin.aggression + DRIFT_PER_WAR).min(1.0));
                    }
                }
            }
            (Choice::B, true) => self.remember(id, Deed::ReprimandedAnyway, site, None),
            (Choice::B, false) => self.remember(id, Deed::Reprimanded, site, None),
            (Choice::C, _) => {
                self.remember(id, Deed::Relieved, site, None);
                self.friends_hear(id, Deed::FriendRelieved);
                let Some((squad, side, kind)) = self.squad_of(id).map(|s| (s.id, s.side, s.kind)) else { return };
                let successor = self.assign_officer(side, kind);
                if let Some(s) = self.squad_mut(squad) {
                    s.officer = Some(successor);
                    s.shaken = true;
                }
            }
        }
    }

    /// The first officer of `side` whose departure decided something in this battle.
    pub(crate) fn question_departures(&mut self, battle: &PendingBattle, parts: &[Part]) {
        for side in [Side::League, Side::Synod] {
            let found = parts.iter().find_map(|p| {
                let worked = p.result.departed.filter(|_| p.result.side == side && p.fate == OfficerFate::Unhurt)?;
                Some((p.officer, worked))
            });
            if let Some((officer, worked)) = found {
                self.raise(side, CampaignSituation::Disobedience { officer, worked, site: battle.site });
            }
        }
    }

    fn bring_home(&mut self, id: OfficerId) {
        self.officers[id.0 as usize].status = OfficerStatus::Active;
        self.remember(id, Deed::CameHome, None, None);
        self.mark(id, Mark::CameBack, None);
        self.friends_hear(id, Deed::FriendCameHome);
    }

    /// A refused officer waits on, disappears, or listens to the other side.
    fn abandon(&mut self, id: OfficerId) {
        self.remember(id, Deed::ExchangeRefused, None, None);
        self.friends_hear(id, Deed::FriendAbandoned);
        let roll = self.draw(Draw::Captivity, id.0).unit();
        let o = &mut self.officers[id.0 as usize];
        if roll < 0.35 && o.traits.loyalty < 0.5 {
            let from = o.side;
            o.side = enemy_of(from);
            o.status = OfficerStatus::Active;
            self.events.push(CampaignEvent::OfficerTurned { officer: id, from });
            self.remember(id, Deed::ChangedSides, None, None);
        } else if roll > 0.8 {
            o.status = OfficerStatus::Dead;
            self.events.push(CampaignEvent::OfficerVanished { officer: id });
            self.remember(id, Deed::Vanished, None, None);
        } else {
            o.status = OfficerStatus::Captive { turns: 0 };
        }
    }

    fn starve(&mut self, id: FleetId, fed: Option<FleetId>) {
        let commander = |c: &Self, id| c.fleet(id).and_then(|f| c.commander(f)).map(|o| o.id);
        let (hungry, full) = (commander(self, id), fed.and_then(|f| commander(self, f)));
        for f in self.fleets.iter_mut().filter(|f| f.id == id) {
            f.hungry = if fed.is_some() { HUNGRY_TURNS } else { 1 };
        }
        if let (Some(hungry), true) = (hungry, fed.is_some()) {
            self.remember(hungry, Deed::WentHungry, None, full);
            if let Some(full) = full {
                self.shift_bond(hungry, full, false);
            }
        }
    }

    /// Swaps with a colleague of the same branch in another fleet, or goes to the reserve.
    fn transfer_officer(&mut self, id: OfficerId) {
        let Some(home) = self.squad_of(id).map(|s| (s.id, s.side, s.kind)) else { return };
        let away = self
            .fleets
            .iter()
            .filter(|f| f.side == home.1 && !f.squads.iter().any(|s| s.id == home.0))
            .flat_map(|f| &f.squads)
            .find(|s| s.kind == home.2 && s.officer.is_some())
            .map(|s| (s.id, s.officer));
        let successor = away.and_then(|a| a.1).unwrap_or_else(|| {
            let new = self.assign_officer(home.1, home.2);
            // Nobody spare: the assignment must not hand the squad back.
            debug_assert_ne!(new, id);
            new
        });
        if let Some(s) = self.squad_mut(home.0) {
            s.officer = Some(successor);
            s.shaken = away.is_none();
        }
        if let Some(s) = away.and_then(|a| self.squad_mut(a.0)) {
            s.officer = Some(id);
        }
    }

    /// After a defeat: the first pair of rivals who now sit in the same fleet.
    pub(crate) fn blame(&mut self, battle: &PendingBattle, loser: Side) {
        let leads = |f: &Fleet| -> Vec<OfficerId> { f.squads.iter().filter_map(|s| s.officer).collect() };
        let quarrels = |id: OfficerId| self.officers[id.0 as usize].traits.loyalty < DUTIFUL;
        let pair = self.fleets.iter().filter(|f| f.side == loser && battle.fleets.contains(&f.id)).find_map(|f| {
            let there = leads(f);
            let r = self.relationships.iter().find(|r| {
                r.bond == Bond::Rival && there.contains(&r.a) && there.contains(&r.b) && quarrels(r.a) && quarrels(r.b)
            })?;
            let rank = |id: OfficerId| self.officers[id.0 as usize].experience;
            Some(if rank(r.b) > rank(r.a) { (r.b, r.a) } else { (r.a, r.b) })
        });
        if let Some((officer, other)) = pair {
            self.raise(loser, CampaignSituation::TwoCommanders { officer, other, site: battle.site });
        }
    }
}
