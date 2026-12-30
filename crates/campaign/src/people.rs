//! Officers grow, remember, and take sides about each other.
use crate::campaign::{Campaign, Draw};
use crate::content;
use crate::rules::*;
use crate::types::*;
use sim::{BattleResult, Choice, Consequence, Mark, OfficerFate, PrizeKind, Side, Situation, SquadResult, Traits};

/// How a deed moves (aggression, caution, loyalty, cunning).
fn drift(deed: Deed) -> [f32; 4] {
    match deed {
        Deed::Decimated => [0.0, 0.03, -0.03, 0.0],
        Deed::Routed => [-0.04, 0.03, 0.0, 0.0],
        Deed::HeldGround => [0.0, 0.0, 0.02, 0.0],
        Deed::CameHome => [0.0, 0.0, 0.05, 0.0],
        Deed::FriendKilled => [0.04, -0.03, 0.0, 0.0],
        Deed::FriendCaptured => [0.02, 0.0, 0.0, 0.0],
        Deed::FriendCameHome => [0.0, 0.0, 0.03, 0.0],
        Deed::FriendAbandoned => [0.0, 0.0, -0.05, 0.0],
        Deed::OtherSideKilled => [-0.03, 0.0, -0.03, 0.0],
        Deed::WentHungry => [0.0, 0.02, -0.05, 0.0],
        Deed::Transferred => [0.0, 0.0, -0.05, 0.0],
        Deed::PutInCharge => [0.02, 0.0, 0.03, 0.0],
        Deed::PassedOver => [0.0, 0.0, -0.05, 0.0],
        Deed::LeftAlone => [0.0, 0.02, 0.0, 0.0],
        Deed::HomeWrecked => [0.0, 0.0, -0.04, 0.0],
        Deed::ExchangeRefused => [0.0, 0.0, -0.05, 0.0],
        Deed::WonFromTheFlank => [0.0, 0.0, 0.0, 0.03],
        Deed::StrayedWell => [0.03, 0.0, -0.03, 0.0],
        Deed::StrayedBadly => [0.0, 0.03, 0.03, 0.0],
        Deed::Commended => [0.0, 0.0, 0.05, 0.0],
        Deed::Reprimanded => [0.0, 0.0, 0.03, 0.0],
        Deed::ReprimandedAnyway => [0.0, 0.0, -0.04, 0.0],
        Deed::Relieved => [0.0, 0.0, -0.05, 0.0],
        Deed::FriendRelieved => [0.0, 0.0, -0.04, 0.0],
        Deed::Marked(mark) => match mark {
            Mark::HeldTheDoor => [0.0, 0.0, 0.05, 0.0],
            Mark::LeftBehind => [0.0, 0.03, -0.05, 0.0],
            Mark::Unbroken => [0.05, 0.0, -0.03, 0.0],
            Mark::TookTheInitiative => [0.03, 0.0, -0.02, 0.03],
            Mark::FiredOnTheirOwn => [0.0, 0.0, -0.05, 0.0],
            Mark::CameBack => [0.0, 0.02, 0.03, 0.0],
        },
        _ => [0.0; 4],
    }
}

fn values(t: Traits) -> [f32; 4] {
    [t.aggression, t.caution, t.loyalty, t.cunning]
}

fn traits([aggression, caution, loyalty, cunning]: [f32; 4]) -> Traits {
    Traits { aggression, caution, loyalty, cunning }
}

/// `t` moved by `by`, staying within `range` of `anchor`.
fn moved(t: Traits, by: [f32; 4], anchor: Traits, range: f32) -> Traits {
    let (t, anchor) = (values(t), values(anchor));
    traits(std::array::from_fn(|i| {
        (t[i] + by[i]).clamp((anchor[i] - range).max(0.0), (anchor[i] + range).min(1.0))
    }))
}

fn change_loyalty(o: &mut Officer, change: f32) {
    if o.status != OfficerStatus::Dead {
        o.traits = moved(o.traits, [0.0, 0.0, change, 0.0], o.origin, DRIFT_PER_WAR);
    }
}

/// From 0 (alike) to 1.
fn difference(a: Traits, b: Traits) -> f32 {
    values(a).into_iter().zip(values(b)).map(|(a, b)| (a - b).abs()).sum::<f32>() / 4.0
}

/// One squad's part in a finished battle.
pub(crate) struct Part {
    pub officer: OfficerId,
    pub result: SquadResult,
    pub fate: OfficerFate,
}

impl Campaign {
    pub const MENTORSHIP_XP: u32 = 8;

    /// The current same-post pairing, ordered (mentor, junior). Rank 1+ officers
    /// take one rank 0 officer each, matching the most experienced to the least.
    pub fn mentorship(&self, id: OfficerId) -> Option<(OfficerId, OfficerId)> {
        let officer = self.officer(id)?;
        let squad = self.squads().find(|s| s.officer == Some(id))?;
        let squads = match self.station(squad.id)? {
            Station::Fleet(id) => &self.fleet(id)?.squads,
            Station::World(id) => &self.world(id)?.garrison,
        };
        let (mut mentors, mut juniors): (Vec<_>, Vec<_>) = squads
            .iter()
            .filter_map(|s| self.officer(s.officer?))
            .filter(|o| o.status == OfficerStatus::Active && o.side == officer.side)
            .partition(|o| o.rank() > 0);
        mentors.sort_by_key(|o| (std::cmp::Reverse(o.experience), o.id));
        juniors.sort_by_key(|o| (o.experience, o.id));
        mentors
            .into_iter()
            .zip(juniors)
            .find_map(|(mentor, junior)| (id == mentor.id || id == junior.id).then_some((mentor.id, junior.id)))
    }

    fn debrief_mentorships(&mut self, parts: &[Part], site: Site) {
        let returned = |p: &Part| p.result.started > 0 && matches!(p.fate, OfficerFate::Unhurt | OfficerFate::Wounded);
        // Freeze pairings before any of the lessons themselves advance a career.
        let pairs: Vec<_> = parts
            .iter()
            .filter(|p| returned(p) && self.officer(p.officer).is_some_and(|o| o.rank() == 0))
            .filter_map(|p| {
                let (mentor, junior) = self.mentorship(p.officer)?;
                parts
                    .iter()
                    .any(|m| m.officer == mentor && m.result.side == p.result.side && returned(m))
                    .then_some((mentor, junior))
            })
            .collect();
        for (mentor, junior) in pairs {
            self.remember(mentor, Deed::Mentored, Some(site), Some(junior));
            self.remember(junior, Deed::LearnedFrom, Some(site), Some(mentor));
            self.gain(junior, Self::MENTORSHIP_XP);
        }
    }

    pub fn bond(&self, a: OfficerId, b: OfficerId) -> Bond {
        let (a, b) = (a.min(b), a.max(b));
        self.relationships.iter().find(|r| (r.a, r.b) == (a, b)).map_or(Bond::Neutral, |r| r.bond)
    }

    /// Everyone this officer isn't neutral about, on either side.
    pub fn relationships(&self, officer: OfficerId) -> Vec<(OfficerId, Bond)> {
        self.relationships
            .iter()
            .filter_map(|r| match officer {
                o if o == r.a => Some((r.b, r.bond)),
                o if o == r.b => Some((r.a, r.bond)),
                _ => None,
            })
            .collect()
    }

    /// One history entry as a sentence, without the turn.
    pub fn tell(&self, m: &Memory) -> String {
        let place = match m.site {
            Some(Site::World(w)) => format!(" at {}", self.world_name(w)),
            Some(Site::Lane { from, to }) => {
                format!(" between {} and {}", self.world_name(from), self.world_name(to))
            }
            None => String::new(),
        };
        let other = m.other.and_then(|id| self.officer(id)).map_or("someone", |o| o.name.as_str());
        match m.deed {
            Deed::Commissioned => format!("Commissioned{place}."),
            Deed::Won => format!("Won{place}."),
            Deed::Lost => format!("Lost{place}."),
            Deed::Drawn => format!("Fought to a standstill{place}."),
            Deed::Decimated => format!("Lost more than half the squad{place}."),
            Deed::Routed => format!("The squad broke{place}."),
            Deed::HeldGround => format!("Held the ground{place}."),
            Deed::Promoted => "Promoted.".into(),
            Deed::Mentored => format!("Mentored {other} after fighting together{place}."),
            Deed::ReliefDelivered => format!("Organised civilian relief{place}."),
            Deed::DrilledWith => format!("Completed the watch drills with {other}{place}."),
            Deed::OpenedWorks => format!("Opened a refinery with the dock workers{place}."),
            Deed::KeptLedger => format!("Learned the cargo trade from the tally clerks{place}."),
            Deed::RaisedShelters => format!("Built a fortified shelter line{place}."),
            Deed::ReadTheRoll => format!("Read the roll at a civilian vigil{place}."),
            Deed::LearnedFrom => {
                format!("Learned from {other} after fighting together{place} (+{} XP).", Self::MENTORSHIP_XP)
            }
            Deed::Wounded => format!("Wounded{place}."),
            Deed::Captured => format!("Taken prisoner{place}."),
            Deed::Killed => format!("Killed{place}."),
            Deed::CameHome => "Came home from captivity.".into(),
            Deed::ExchangeRefused => "Command refused an exchange.".into(),
            Deed::ChangedSides => "Changed sides in captivity.".into(),
            Deed::Vanished => "Moved to another camp. No further word.".into(),
            Deed::FriendKilled => format!("Lost {other}{place}."),
            Deed::FriendCaptured => format!("{other} was taken{place}."),
            Deed::FriendCameHome => format!("{other} came home."),
            Deed::FriendAbandoned => format!("Command left {other} in captivity."),
            Deed::RivalKilled => format!("{other} was killed{place}. They were not on good terms."),
            Deed::OtherSideKilled => format!("Our side killed {other}{place}. They had known each other."),
            Deed::MetAcross => format!("Fought against {other}{place}."),
            Deed::GrewCloser => format!("Grew closer to {other}."),
            Deed::FellOut => format!("Fell out with {other}."),
            Deed::WentHungry => "The fleet went on short rations.".into(),
            Deed::Transferred => format!("Transferred away from {other}."),
            Deed::PutInCharge => format!("Put in charge over {other}."),
            Deed::PassedOver => format!("Passed over for {other}."),
            Deed::HomeWrecked => format!("Command wrecked the yard{place}."),
            Deed::WentToHelp => format!("Left a post to help {other}{place}."),
            Deed::RefusedToHelp => format!("Did not go to help {other}{place}."),
            Deed::LeftAlone => format!("{other} did not come to help{place}."),
            Deed::WonFromTheFlank => format!("Won from the flank{place}."),
            Deed::StrayedWell => format!("Left the order{place}. It worked."),
            Deed::StrayedBadly => format!("Left the order{place}. It did not work."),
            Deed::Commended => format!("Commended for what happened{place}."),
            Deed::Reprimanded => format!("Reprimanded for what happened{place}."),
            Deed::ReprimandedAnyway => format!("Reprimanded{place}, although it had worked."),
            Deed::Relieved => format!("Relieved of command after what happened{place}."),
            Deed::FriendRelieved => format!("{other} was relieved of command."),
            Deed::FiredClose => format!("Fired into {other}'s position{place}."),
            Deed::HitByAlly => format!("Came under fire from {other}{place}."),
            Deed::HeldFire => format!("Held fire with {other} in the line of shot{place}."),
            Deed::MachineScuttled => format!("Scuttled the walker{place}."),
            Deed::ScuttleInterrupted => format!("Lost the walker before it could be scuttled{place}."),
            Deed::MachineRecovered => format!("Got the crippled walker out{place}."),
            Deed::RecoveryFailed => format!("The walker was lost before recovery{place}."),
            Deed::GuardedMachine => format!("Held the line until {other}'s walker was lifted out{place}."),
            Deed::LostMachine => format!("Tried to save {other}'s walker{place}. It was lost."),
            Deed::MachineAbandoned => format!("Left the walker for the enemy to salvage{place}."),
            Deed::Marked(mark) => match mark {
                Mark::HeldTheDoor => "Stayed so the others could leave, and lived.",
                Mark::LeftBehind => "Was ordered to stay while the rest went.",
                Mark::Unbroken => "Was refused leave to surrender and fought on.",
                Mark::TookTheInitiative => "Went for the prize unasked. It worked.",
                Mark::FiredOnTheirOwn => "Took the shot with our people inside it.",
                Mark::CameBack => "Was a prisoner. Was sent for.",
            }
            .into(),
        }
    }

    pub(crate) fn world_name(&self, id: WorldId) -> &str {
        self.world(id).map_or("nowhere", |w| w.name.as_str())
    }

    /// Adds to the history and moves the traits. The dead only remember dying.
    pub(crate) fn remember(&mut self, id: OfficerId, deed: Deed, site: Option<Site>, other: Option<OfficerId>) {
        let turn = self.turn;
        let o = &mut self.officers[id.0 as usize];
        if o.status == OfficerStatus::Dead && !matches!(deed, Deed::Killed | Deed::Vanished) {
            return;
        }
        if o.history.len() >= MAX_HISTORY {
            // The commission always stays.
            o.history.remove(1);
        }
        o.history.push(Memory { turn, deed, site, other });
        o.traits = moved(o.traits, drift(deed), o.origin, DRIFT_PER_WAR);
    }

    /// Gives a mark once. A full card keeps its old marks.
    pub(crate) fn mark(&mut self, id: OfficerId, mark: Mark, site: Option<Site>) {
        let o = &mut self.officers[id.0 as usize];
        if o.marks.contains(&mark) || o.marks.len() >= MAX_MARKS {
            return;
        }
        o.marks.push(mark);
        self.events.push(CampaignEvent::OfficerMarked { officer: id, mark });
        self.remember(id, Deed::Marked(mark), site, None);
    }

    /// Experience and the promotions it brings.
    pub(crate) fn gain(&mut self, id: OfficerId, experience: u32) {
        let o = &mut self.officers[id.0 as usize];
        let before = o.rank();
        o.experience += experience;
        let rank = o.rank();
        if rank > before && o.status != OfficerStatus::Dead {
            self.events.push(CampaignEvent::OfficerPromoted { officer: id, rank });
            self.remember(id, Deed::Promoted, None, None);
        }
    }

    pub(crate) fn set_bond(&mut self, x: OfficerId, y: OfficerId, bond: Bond) {
        let (a, b) = (x.min(y), x.max(y));
        if a == b {
            return;
        }
        self.relationships.retain(|r| (r.a, r.b) != (a, b));
        if bond != Bond::Neutral {
            let at = self.relationships.partition_point(|r| (r.a, r.b) < (a, b));
            self.relationships.insert(at, Relationship { a, b, bond });
        }
    }

    /// Moves a pair one step closer or further apart.
    pub(crate) fn shift_bond(&mut self, x: OfficerId, y: OfficerId, closer: bool) {
        let before = self.bond(x, y);
        let step = if closer { 1 } else { -1 };
        let at = (before as i32 + step).clamp(0, Bond::ALL.len() as i32 - 1);
        let bond = Bond::ALL[at as usize];
        if bond == before || x == y {
            return;
        }
        self.set_bond(x, y, bond);
        self.events.push(CampaignEvent::BondChanged { a: x.min(y), b: x.max(y), bond });
        let deed = if closer { Deed::GrewCloser } else { Deed::FellOut };
        self.remember(x, deed, None, Some(y));
        self.remember(y, deed, None, Some(x));
    }

    /// Ties from before the war, once both officers are in it.
    pub(crate) fn tie_to_past(&mut self, id: OfficerId) {
        let name = self.officers[id.0 as usize].name.clone();
        for (a, b, bond) in content::ties() {
            let other = match name.as_str() {
                n if n == a => b,
                n if n == b => a,
                _ => continue,
            };
            if let Some(other) = self.officers.iter().find(|o| o.name == other).map(|o| o.id) {
                self.set_bond(id, other, bond);
            }
        }
    }

    /// What a battle did to everyone who led a squad in it.
    pub(crate) fn live_through(&mut self, battle: &PendingBattle, result: &BattleResult, parts: &[Part]) {
        let before: Vec<Traits> = self.officers.iter().map(|o| o.traits).collect();
        let site = Some(battle.site);
        let holds = matches!(battle.site, Site::World(_));

        for p in parts {
            let side = p.result.side;
            let outcome = match result.winner {
                Some(w) if w == side => Deed::Won,
                Some(_) => Deed::Lost,
                None => Deed::Drawn,
            };
            self.officers[p.officer.0 as usize].defiant = false;
            if outcome == Deed::Won && holds && side != battle.attacker {
                self.remember(p.officer, Deed::HeldGround, site, None);
            } else {
                self.remember(p.officer, outcome, site, None);
            }
            if p.result.flanked && outcome == Deed::Won {
                self.remember(p.officer, Deed::WonFromTheFlank, site, None);
            }
            match p.result.departed {
                Some(true) => self.remember(p.officer, Deed::StrayedWell, site, None),
                Some(false) => self.remember(p.officer, Deed::StrayedBadly, site, None),
                None => {}
            }
            if p.result.routed {
                self.remember(p.officer, Deed::Routed, site, None);
            } else if p.result.started > 1 && p.result.survivors * 2 < p.result.started {
                self.remember(p.officer, Deed::Decimated, site, None);
            }
        }

        self.record_decisions(battle.site, result, parts);
        self.apply_consequences(battle, result, parts);
        let mut rng = self.draw(Draw::Bond, battle.id.0);
        for (i, x) in parts.iter().enumerate() {
            for y in &parts[i + 1..] {
                let unlucky = |f| matches!(f, OfficerFate::Killed | OfficerFate::Captured);
                let apart = difference(self.officers[x.officer.0 as usize].traits, self.officers[y.officer.0 as usize].traits);
                let roll = rng.unit();
                if x.result.side != y.result.side {
                    if self.bond(x.officer, y.officer).is_friend() {
                        let (league, synod) =
                            if x.result.side == Side::League { (x.officer, y.officer) } else { (y.officer, x.officer) };
                        self.events.push(CampaignEvent::MetAcross { league, synod });
                        self.remember(league, Deed::MetAcross, site, Some(synod));
                        self.remember(synod, Deed::MetAcross, site, Some(league));
                    }
                } else if unlucky(x.fate) || unlucky(y.fate) || result.consequences.iter().any(|c| {
                    // A specific decision takes precedence over chance camaraderie or blame.
                    matches!(*c, Consequence::Bond { a, b, .. }
                        if (a, b) == (x.result.id, y.result.id) || (a, b) == (y.result.id, x.result.id))
                }) {
                    continue;
                } else if result.winner == Some(x.result.side) {
                    // Winning together brings like minds closer.
                    if roll < 0.1 * (1.0 - 2.0 * apart).max(0.1) {
                        self.shift_bond(x.officer, y.officer, true);
                    }
                } else if roll < 0.04 + 0.5 * apart {
                    // Losing together starts arguments.
                    self.shift_bond(x.officer, y.officer, false);
                }
            }
        }

        self.debrief_mentorships(parts, battle.site);
        for p in parts {
            self.officer_fate(p.officer, p.fate, site);
        }
        for (o, before) in self.officers.iter_mut().zip(before) {
            o.traits = moved(o.traits, [0.0; 4], before, DRIFT_PER_BATTLE);
        }
    }

    /// Decisions supply the story, not a second set of trait or bond changes.
    fn record_decisions(&mut self, site: Site, result: &BattleResult, parts: &[Part]) {
        let leader = |squad| parts.iter().find(|p| p.result.id == squad).map(|p| p.officer);
        for d in &result.decisions {
            let Some(id) = leader(d.squad) else { continue };
            let ally = d.ally.and_then(leader);
            let (deed, witnessed) = match (d.situation, d.choice, d.outcome) {
                (Situation::DangerClose, Choice::A, _) => (Deed::FiredClose, Some(Deed::HitByAlly)),
                (Situation::DangerClose, Choice::B, _) => (Deed::HeldFire, None),
                (Situation::FallenMachine, Choice::A, Some(sim::Outcome::Done)) => (Deed::MachineScuttled, None),
                (Situation::FallenMachine, Choice::A, Some(sim::Outcome::Failed)) => (Deed::ScuttleInterrupted, None),
                (Situation::FallenMachine, Choice::B, Some(sim::Outcome::Saved)) => {
                    (Deed::MachineRecovered, Some(Deed::GuardedMachine))
                }
                (Situation::FallenMachine, Choice::B, Some(sim::Outcome::Failed)) => {
                    (Deed::RecoveryFailed, Some(Deed::LostMachine))
                }
                (Situation::FallenMachine, Choice::C, _) => (Deed::MachineAbandoned, None),
                _ => continue,
            };
            self.remember(id, deed, Some(site), ally);
            if let (Some(other), Some(deed)) = (ally, witnessed) {
                self.remember(other, deed, Some(site), Some(id));
            }
        }
    }

    /// What the battle's decisions left behind. The battle has already worked out who and how
    /// much; every entry counts once.
    fn apply_consequences(&mut self, battle: &PendingBattle, result: &BattleResult, parts: &[Part]) {
        let site = Some(battle.site);
        let leader = |squad| parts.iter().find(|p| p.result.id == squad).map(|p| p.officer);
        let mut supplies = [0; 2];
        for c in &result.consequences {
            match *c {
                Consequence::Mark { squad, mark } => {
                    if let Some(id) = leader(squad) {
                        self.mark(id, mark, site);
                    }
                }
                Consequence::Loyalty { squad, change } => {
                    if let Some(id) = leader(squad) {
                        change_loyalty(&mut self.officers[id.0 as usize], change);
                    }
                }
                Consequence::FriendsLoyalty { squad, change } => {
                    let Some(id) = leader(squad) else { continue };
                    let side = self.officers[id.0 as usize].side;
                    for (friend, bond) in self.relationships(id) {
                        if bond.is_friend() && self.officers[friend.0 as usize].side == side {
                            change_loyalty(&mut self.officers[friend.0 as usize], change);
                        }
                    }
                }
                Consequence::Bond { a, b, steps } => {
                    if let (Some(a), Some(b)) = (leader(a), leader(b)) {
                        for _ in 0..steps.unsigned_abs().min(4) {
                            self.shift_bond(a, b, steps > 0);
                        }
                    }
                }
                Consequence::Prisoners { captor, soldiers, .. } => {
                    supplies[captor as usize] += soldiers.min(1000).div_ceil(PRISONERS_PER_MATERIEL);
                }
                Consequence::Mercy { side, change } => {
                    let m = &mut self.mercy[side as usize];
                    *m = m.saturating_add(change).clamp(-2, 2);
                }
                Consequence::Prize { side, kind } => match kind {
                    PrizeKind::FuelStore => supplies[side as usize] += FUEL_STORE,
                    PrizeKind::WalkerCore => supplies[side as usize] += WALKER_CORE,
                    PrizeKind::CommandPost => {
                        for f in &mut self.fleets {
                            if f.side != side && battle.fleets.contains(&f.id) {
                                f.stalled = true;
                                self.events.push(CampaignEvent::FleetStalled { fleet: f.id });
                            }
                        }
                    }
                },
                Consequence::Salvaged { squad } => {
                    let Some((side, kind)) = self.squads().find(|s| s.id == squad).map(|s| (s.side, s.kind)) else {
                        continue;
                    };
                    supplies[enemy_of(side) as usize] += build_cost(side, kind).0 / SALVAGE;
                    if side == Side::Synod {
                        // The Synod's prohibition applies even to officers away from the field.
                        for o in self.officers.iter_mut().filter(|o| o.side == side) {
                            change_loyalty(o, -ABANDONMENT_LOYALTY);
                        }
                    }
                }
                // Already counted among the survivors when the losses were applied.
                Consequence::Recovered { .. } => {}
            }
        }
        for side in [Side::League, Side::Synod] {
            let amount = supplies[side as usize];
            if amount > 0 {
                self.materiel[side as usize] += amount;
                self.events.push(CampaignEvent::SuppliesTaken { side, amount });
            }
        }
    }

    pub(crate) fn officer_fate(&mut self, id: OfficerId, fate: OfficerFate, site: Option<Site>) {
        let turns = 2 + (self.draw(Draw::Wounds, id.0).unit() * 3.0) as u32;
        let (status, event, deed) = match fate {
            OfficerFate::Unhurt => return,
            OfficerFate::Wounded => (
                OfficerStatus::Wounded { turns },
                CampaignEvent::OfficerWounded { officer: id },
                Deed::Wounded,
            ),
            OfficerFate::Captured => (
                OfficerStatus::Captive { turns: 0 },
                CampaignEvent::OfficerCaptured { officer: id },
                Deed::Captured,
            ),
            OfficerFate::Killed => {
                (OfficerStatus::Dead, CampaignEvent::OfficerKilled { officer: id }, Deed::Killed)
            }
        };
        self.officers[id.0 as usize].status = status;
        self.events.push(event);
        self.remember(id, deed, site, None);
        if let Some(squad) = self.squad_of(id) {
            squad.officer = None;
        }
        self.mourn(id, deed, site);
    }

    /// How those who know an officer take the news.
    fn mourn(&mut self, id: OfficerId, deed: Deed, site: Option<Site>) {
        let side = self.officers[id.0 as usize].side;
        for (other, bond) in self.relationships(id) {
            let same = self.officers[other.0 as usize].side == side;
            let news = match (deed, bond) {
                (Deed::Killed, b) if b.is_friend() && same => Deed::FriendKilled,
                (Deed::Captured, b) if b.is_friend() && same => Deed::FriendCaptured,
                (Deed::Killed, b) if b.is_friend() => Deed::OtherSideKilled,
                (Deed::Killed, Bond::Rival) if same => Deed::RivalKilled,
                _ => continue,
            };
            self.remember(other, news, site, Some(id));
        }
    }

    /// Everyone on the same side who counts `id` as a friend remembers `deed`.
    pub(crate) fn friends_hear(&mut self, id: OfficerId, deed: Deed) {
        let side = self.officers[id.0 as usize].side;
        for (other, bond) in self.relationships(id) {
            if bond.is_friend() && self.officers[other.0 as usize].side == side {
                self.remember(other, deed, None, Some(id));
            }
        }
    }

    /// Traits and accuracy an officer brings to a battle, given who else is there.
    pub(crate) fn mood(&self, officer: &Officer, there: &[&Squad]) -> (Traits, f32) {
        let mut by = [0.0; 4];
        let mut accuracy = 1.0 + OFFICER_RANK_ACCURACY * officer.rank() as f32;
        if officer.defiant {
            by[2] -= DEFIANCE;
        }
        let present = |id| there.iter().find(|s| s.officer == Some(id));
        let (mut friend, mut rival, mut across) = (0.0_f32, false, false);
        for (other, bond) in self.relationships(officer.id) {
            let Some(squad) = present(other) else { continue };
            match (squad.side == officer.side, bond) {
                (true, Bond::Sworn) => friend = friend.max(2.0),
                (true, Bond::Trusted) => friend = friend.max(1.0),
                (true, Bond::Rival) => rival = true,
                (false, b) if b.is_friend() => across = true,
                _ => {}
            }
        }
        accuracy += FRIEND_ACCURACY * friend;
        if rival {
            by[0] += RIVAL_AGGRESSION;
        }
        if across {
            by[0] -= ACROSS_HESITATION;
            by[1] += ACROSS_HESITATION;
        }
        (moved(officer.traits, by, officer.traits, 1.0), accuracy)
    }

    /// Whether the commander of `fleet` goes to a neighbour's defence: by order, for a
    /// friend, or not at all for a rival. Reports what the order alone doesn't explain.
    pub(crate) fn answers_call(&mut self, fleet: usize, to: WorldId) -> bool {
        let f = &self.fleets[fleet];
        let (id, from, patrol) = (f.id, f.at, f.order == FleetOrder::Patrol);
        let Some(me) = self.commander(f).map(|o| (o.id, o.traits.loyalty)) else { return patrol };
        let fleets = self.fleets.iter().filter(|o| o.side == f.side && o.at == to);
        let there: Vec<(OfficerId, Bond)> = fleets
            .flat_map(|o| &o.squads)
            .chain(&self.worlds[to.0 as usize].garrison)
            .filter_map(|s| s.officer.map(|id| (id, self.bond(me.0, id))))
            .collect();
        let friend = there.iter().filter(|t| t.1.is_friend()).max_by_key(|t| (t.1, std::cmp::Reverse(t.0)));
        let rival = there.iter().find(|t| t.1 == Bond::Rival);
        match (patrol, friend, rival) {
            (true, None, Some(&(rival, _))) if me.1 < DUTIFUL => {
                self.events.push(CampaignEvent::HelpRefused { fleet: id, officer: me.0, rival });
                self.remember(me.0, Deed::RefusedToHelp, Some(Site::World(to)), Some(rival));
                self.remember(rival, Deed::LeftAlone, Some(Site::World(to)), Some(me.0));
                false
            }
            (true, ..) => true,
            // Sworn friends come anyway; trusted ones if they think little of the order.
            (false, Some(&(friend, bond)), _) if bond == Bond::Sworn || me.1 < 0.5 => {
                self.events.push(CampaignEvent::LeftToHelp { fleet: id, from, to, officer: me.0, friend });
                self.remember(me.0, Deed::WentToHelp, Some(Site::World(to)), Some(friend));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod mentorship_tests {
    use super::*;

    fn deployed_pair() -> (Campaign, Site, [Part; 2]) {
        let mut c = Campaign::new(1, Some(Side::League));
        let fleet = &c.fleets[0];
        let mut parts = fleet.squads.iter().filter_map(|s| {
            Some(Part {
                officer: s.officer?,
                fate: OfficerFate::Unhurt,
                result: SquadResult {
                    id: s.id,
                    side: s.side,
                    started: s.soldiers,
                    survivors: s.soldiers,
                    health: 1.0,
                    kills: 0,
                    routed: false,
                    officer: OfficerFate::Unhurt,
                    captured: 0,
                    departed: None,
                    flanked: false,
                },
            })
        });
        let pair = [parts.next().unwrap(), parts.next().unwrap()];
        let site = Site::World(fleet.at);
        c.gain(pair[0].officer, 40);
        (c, site, pair)
    }

    #[test]
    fn mentorship_requires_shared_service_and_return() {
        let (mut c, site, mut parts) = deployed_pair();
        let [mentor, junior] = parts.each_ref().map(|p| p.officer);
        assert_eq!(c.mentorship(junior), Some((mentor, junior)));
        c.debrief_mentorships(&parts[1..], site);
        parts[0].fate = OfficerFate::Captured;
        c.debrief_mentorships(&parts, site);
        assert_eq!(c.officer(junior).unwrap().experience, 0);
        assert!(!c.officer(junior).unwrap().history.iter().any(|m| m.deed == Deed::LearnedFrom));

        parts[0].fate = OfficerFate::Wounded;
        c.debrief_mentorships(&parts, site);
        assert_eq!(c.officer(junior).unwrap().experience, Campaign::MENTORSHIP_XP);
        assert_eq!(c.officer(mentor).unwrap().experience, 40);
        let restored = Campaign::load(&c.save()).unwrap();
        for (officer, other, deed) in [(mentor, junior, Deed::Mentored), (junior, mentor, Deed::LearnedFrom)] {
            let memory = restored.officer(officer).unwrap().history.last().unwrap();
            assert_eq!((memory.deed, memory.site, memory.other), (deed, Some(site), Some(other)));
        }
    }

    #[test]
    fn mentorship_stops_at_promotion() {
        let (mut c, site, parts) = deployed_pair();
        let junior = parts[1].officer;
        let colleagues: Vec<_> = c.fleets[0].squads.iter().skip(2).filter_map(|s| s.officer).collect();
        for id in colleagues {
            c.gain(id, 39);
        }
        c.gain(junior, 33);
        c.debrief_mentorships(&parts, site);
        let promoted = c.officer(junior).unwrap();
        assert_eq!(promoted.rank(), 1);
        assert_eq!(promoted.history.last().unwrap().deed, Deed::Promoted);
        c.debrief_mentorships(&parts, site);
        assert_eq!(c.officer(junior).unwrap().experience, 33 + Campaign::MENTORSHIP_XP);
    }
}
