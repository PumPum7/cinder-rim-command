//! Personal requests bind officers to a post for a turn before their second decision.
use crate::rules::TURN_LIMIT;
use crate::types::*;
use crate::{Campaign, Works};
use sim::{Choice, Side, SquadId};

const INTERVAL: u32 = 4;
const LATE_TURN: u32 = 9;
const SURVEY: u32 = 2;
const COOP_SUPPORT: u32 = 10;
const LEDGER_XP: u32 = 5;
const SHELTER_XP: u32 = 10;
const VIGIL_SUPPORT: u32 = 8;
const WARD_KIT: u32 = 5;
const WARD_FINISH: u32 = 4;
const WARD_OPEN: u32 = 12;
const WARD_LOCAL: u32 = 5;
const WARD_SALVAGE: u32 = 3;
const WATCH_KIT: u32 = 5;
const WATCH_FINISH: u32 = 3;
const WATCH_CERTIFIED: u32 = 12;
const WATCH_NOTES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Ward,
    Watch { junior: OfficerId, squad: SquadId },
    Cooperative,
    Shelters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Petition,
    InProgress,
    FollowUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Story {
    author: OfficerId,
    world: WorldId,
    side: Side,
    kind: Kind,
    stage: Stage,
    due: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stories {
    open: Option<Story>,
    /// A signatory only writes one personal request per campaign.
    offered: Vec<OfficerId>,
    next_offer: u32,
}

/// The player's current personal correspondence. An accepted undertaking stays visible
/// until it comes due, but only a petition or follow-up can be answered.
pub struct Letter {
    pub author: OfficerId,
    pub colleague: Option<OfficerId>,
    pub world: WorldId,
    pub subject: &'static str,
    pub state: &'static str,
    pub body: String,
    pub due: u32,
    pub options: Option<[LetterOption; 2]>,
    pub default: &'static str,
}

pub struct LetterOption {
    pub choice: Choice,
    pub label: &'static str,
    pub effect: String,
    pub cost: u32,
    pub available: bool,
}

impl Stories {
    pub(crate) fn encode(&self) -> String {
        if self.offered.is_empty() {
            return "-".into();
        }
        let offered = self.offered.iter().map(|id| id.0.to_string()).collect::<Vec<_>>().join(",");
        let open = self.open.map_or("-".into(), |s| {
            let kind = match s.kind {
                Kind::Ward => "ward".to_owned(),
                Kind::Cooperative => "works".to_owned(),
                Kind::Shelters => "shelters".to_owned(),
                Kind::Watch { junior, squad } => format!("watch,{},{}", junior.0, squad.0),
            };
            let stage = match s.stage {
                Stage::Petition => 0,
                Stage::InProgress => 1,
                Stage::FollowUp => 2,
            };
            format!("{},{},{},{},{},{kind}", s.author.0, s.world.0, s.side as u8, stage, s.due)
        });
        format!("{}:{offered}:{open}", self.next_offer)
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        const BAD: &str = "invalid personal correspondence";
        if text == "-" {
            return Ok(Self::default());
        }
        fn number(s: &str) -> Result<u32, &'static str> {
            if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0')) {
                return Err(BAD);
            }
            s.parse().map_err(|_| BAD)
        }
        let fields: Vec<_> = text.split(':').collect();
        let &[next, offered, open] = fields.as_slice() else {
            return Err(BAD.into());
        };
        let next_offer = number(next)?;
        let offered = offered.split(',').map(|s| number(s).map(OfficerId)).collect::<Result<Vec<_>, _>>()?;
        if !(2 + INTERVAL..TURN_LIMIT + INTERVAL).contains(&next_offer)
            || offered.len() > ((next_offer - 2) / INTERVAL) as usize
            || offered.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(BAD.into());
        }
        let open = if open == "-" {
            None
        } else {
            let fields: Vec<_> = open.split(',').collect();
            let &[author, world, side, stage, due, ref kind @ ..] = fields.as_slice() else {
                return Err(BAD.into());
            };
            let stage = match stage {
                "0" => Stage::Petition,
                "1" => Stage::InProgress,
                "2" => Stage::FollowUp,
                _ => return Err(BAD.into()),
            };
            let side = match side {
                "0" => Side::League,
                "1" => Side::Synod,
                _ => return Err(BAD.into()),
            };
            let kind = match kind {
                ["ward"] => Kind::Ward,
                ["works"] => Kind::Cooperative,
                ["shelters"] => Kind::Shelters,
                ["watch", a, b] => Kind::Watch { junior: OfficerId(number(a)?), squad: SquadId(number(b)?) },
                _ => return Err(BAD.into()),
            };
            let author = OfficerId(number(author)?);
            let due = number(due)?;
            if !(2..=TURN_LIMIT).contains(&due)
                || offered.binary_search(&author).is_err()
                || matches!(kind, Kind::Watch { junior, squad } if junior == author || squad.0 == 0)
            {
                return Err(BAD.into());
            }
            Some(Story { author, world: WorldId(number(world)?), side, kind, stage, due })
        };
        Ok(Self { open, offered, next_offer })
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        const BAD: &str = "invalid personal correspondence references";
        if self.offered.iter().any(|&id| c.officer(id).is_none())
            || self.next_offer > c.turn.saturating_add(INTERVAL)
            || (c.player.is_none() && !self.offered.is_empty())
        {
            return Err(BAD);
        }
        if let Some(s) = self.open {
            let timing = match s.stage {
                Stage::InProgress => s.due == c.turn.saturating_add(1),
                Stage::FollowUp | Stage::Petition => s.due == c.turn && c.phase == Phase::Orders,
            };
            let opened = match s.stage {
                Stage::Petition => s.due,
                _ => s.due - 1,
            };
            if !timing
                || !(2..TURN_LIMIT).contains(&opened)
                || (opened < LATE_TURN && matches!(s.kind, Kind::Cooperative | Kind::Shelters))
                || self.next_offer != opened + INTERVAL
                || c.player != Some(s.side)
                || c.world(s.world).is_none()
                || matches!(s.kind, Kind::Watch { junior, squad } if c.officer(junior).is_none() || squad.0 >= c.next_squad)
            {
                return Err(BAD);
            }
        }
        Ok(())
    }
}

impl Campaign {
    pub fn has_letter(&self) -> bool {
        self.phase == Phase::Orders && self.stories.open.is_some_and(|s| s.stage != Stage::InProgress)
    }

    pub fn letter(&self) -> Option<Letter> {
        let s = self.stories.open?;
        let world = self.world_name(s.world);
        let supplied = self.story_can_finish(s);
        let crew = match (s.kind, s.stage) {
            (Kind::Cooperative, Stage::FollowUp) => self.can_build_works(s.side, s.world, Works::Refinery),
            (Kind::Shelters, Stage::FollowUp) => self.can_project(s.side, s.world, Project::Fortify),
            _ => Ok(()),
        };
        let choice = |choice, label, effect, cost| LetterOption {
            choice,
            label,
            effect,
            cost,
            available: choice == Choice::B || (supplied && crew.is_ok() && self.materiel(s.side) >= cost),
        };
        let follow = |label, effect, cost, fallback, fallback_effect| {
            [choice(Choice::A, label, effect, cost), choice(Choice::B, fallback, fallback_effect, 0)]
        };
        let (subject, state, body, options, default) = match (s.kind, s.stage) {
            (Kind::Ward, Stage::Petition) => (
                "A ward at the dock",
                "REQUEST FOR STORES",
                format!(
                    "I am posted at {world}. I want to turn one of the dock sheds into a civilian ward. Give me the stores, keep me here through the next turn, and keep the supply road open. Then we can decide who runs it."
                ),
                Some(follow(
                    "Set aside the stores",
                    "Prepare a ward. The officer must still be posted here when the next turn opens.".into(),
                    WARD_KIT,
                    "Keep the stores in reserve",
                    "No stores are spent and the request closes.".into(),
                )),
                "The request closes without spending materiel.",
            ),
            (Kind::Ward, Stage::InProgress) => (
                "A ward at the dock",
                "STORES COMMITTED",
                format!(
                    "The stores are set aside for {world}. Keep the signing officer posted there and keep the world friendly and connected. If the appointment breaks, a local handover may still be possible."
                ),
                None,
                "No answer is due until the next turn opens.",
            ),
            (Kind::Ward, Stage::FollowUp) => (
                "The ward keys",
                "SECOND LETTER",
                format!(
                    "The ward is ready on {world}. I can staff and supply it myself if you release the rest of the kit. Otherwise I will give the keys and the remaining stores to the dock families. They can run a smaller ward without us."
                ),
                Some(follow(
                    "Open the full ward",
                    format!("Commit the remaining kit. Up to +{WARD_OPEN} local allegiance."),
                    WARD_FINISH,
                    "Hand the keys to locals",
                    format!("No further cost. Up to +{WARD_LOCAL} local allegiance if the post is still secure."),
                )),
                "The officer hands the ward over to local care.",
            ),
            (Kind::Watch { junior, .. }, Stage::Petition) => (
                "The second watch",
                "REQUEST FOR TRAINING KIT",
                self.watch_request(s, junior),
                Some(follow(
                    "Release practice stores",
                    "Start a joint drill. Keep both officers on the same station and the junior with their squad."
                        .into(),
                    WATCH_KIT,
                    "Keep the stores in reserve",
                    "No stores are spent and the request closes.".into(),
                )),
                "The request closes without spending materiel.",
            ),
            (Kind::Watch { junior, .. }, Stage::InProgress) => (
                "The second watch",
                "PRACTICE STORES COMMITTED",
                format!(
                    "The exercise is set for {world}. Keep {} in command of their squad and both officers on the same supplied station here until the next turn opens. Field moves and losses can interrupt the exercise.",
                    self.story_name(junior)
                ),
                None,
                "No answer is due until the next turn opens.",
            ),
            (Kind::Watch { junior, .. }, Stage::FollowUp) => (
                "The watch book",
                "SECOND LETTER",
                format!(
                    "{} has the drill notes. We can sign the same watch book and run the live handover once more, or keep it to the notes and send the crews back to their own routines.",
                    self.story_name(junior)
                ),
                Some(follow(
                    "Sign a joint watch book",
                    format!(
                        "Final live drill: +{WATCH_CERTIFIED} squad XP and the two officers grow closer if their bond can improve."
                    ),
                    WATCH_FINISH,
                    "Issue the drill notes",
                    format!("No further cost. +{WATCH_NOTES} squad XP if both officers are still in post."),
                )),
                "The junior's squad keeps the drill notes.",
            ),
            (Kind::Cooperative, Stage::Petition) => {
                let p = self.production(s.world)?;
                (
                    "A share in the mill",
                    "DOCK PETITION",
                    format!("The tally clerks have chalked up {} loads of {}. They want a refinery of their own to make {}. Give me a shift on the scales and I can put their case to you.", p.raw, p.raw_name.to_lowercase(), p.goods_name.to_lowercase()),
                    Some(follow(
                        "Fund a shift on the scales",
                        format!("Stay posted and supplied. Next turn: refinery for {} or free ledger training.", Works::Refinery.cost()),
                        SURVEY,
                        "Leave the cargo in store",
                        "Close the petition. Production continues as usual.".into(),
                    )),
                    "The cargo stays in store. Nothing is spent.",
                )
            }
            (Kind::Cooperative, Stage::InProgress) => (
                "A share in the mill",
                "COUNTING CARGO",
                format!("Keep me posted at {world} with supply open until next turn or we lose the shift. Leave the refinery unbuilt and next turn's local crew free if you want to take the clerks' offer."),
                None,
                "The shift is paid. No reply is due yet.",
            ),
            (Kind::Cooperative, Stage::FollowUp) => (
                "The clerks' seal",
                "SECOND LETTER",
                "The clerks have stamped the charter. Give them the local crew and they will open a refinery under their own seal. Or I can take one last lesson in balancing the books.".into(),
                Some(follow(
                    "Charter the refinery",
                    format!("Build a refinery with this turn's project. Up to +{COOP_SUPPORT} allegiance."),
                    Works::Refinery.cost(),
                    "Keep the shipping ledger",
                    format!("+{LEDGER_XP} officer XP if still posted and supplied. No project used."),
                )),
                "The officer keeps the ledger. No further cost.",
            ),
            (Kind::Shelters, Stage::Petition) => (
                "A light in each window",
                "SHELTER PETITION",
                "At dusk the families light one lamp for each empty chair. I want to walk the streets with them and mark out a shelter line before the next bombardment.".into(),
                Some(follow(
                    "Send out a survey party",
                    format!("Stay posted and supplied. Next turn: fortify for {} or hold a free vigil.", Project::Fortify.cost()),
                    SURVEY,
                    "Leave the lamps undisturbed",
                    "Close the petition. No survey or vigil.".into(),
                )),
                "No survey party is sent. Nothing is spent.",
            ),
            (Kind::Shelters, Stage::InProgress) => (
                "A light in each window",
                "MAPPING SHELTERS",
                format!("Keep me posted at {world} and supplied until next turn or the survey is lost. For the shelter line, leave the world unfortified and next turn's local crew free."),
                None,
                "The survey is paid. No reply is due yet.",
            ),
            (Kind::Shelters, Stage::FollowUp) => (
                "The street of lamps",
                "SECOND LETTER",
                "We can dig shelters into the hill, but the guns must go above them. Some families refuse to live under a battery. They ask me to put down the plans and read the names by lamplight.".into(),
                Some(follow(
                    "Raise the shelter line",
                    format!("Fortify with this turn's project. -10 allegiance, +{SHELTER_XP} officer XP."),
                    Project::Fortify.cost(),
                    "Read the roll at the vigil",
                    format!("Up to +{VIGIL_SUPPORT} allegiance if still posted and supplied. No project used."),
                )),
                "The officer reads the roll. No further cost.",
            ),
        };
        let body = match crew {
            _ if !supplied && matches!(s.kind, Kind::Cooperative | Kind::Shelters) =>
                "The signing officer must still be active and posted here with friendly supply. Without that, the request closes with no further cost or benefit.".into(),
            Err(CommandError::ProjectDone) => {
                "This turn's local crew is already committed. Only the free reply is still possible.".into()
            }
            Err(CommandError::NoSuchChoice) => {
                "The refinery is already built. I can still learn the trade from the clerks.".into()
            }
            Err(CommandError::AlreadyFortified) => {
                "The defences are already in place. The families still want a vigil.".into()
            }
            _ => body,
        };
        Some(Letter {
            author: s.author,
            colleague: match s.kind {
                Kind::Ward | Kind::Cooperative | Kind::Shelters => None,
                Kind::Watch { junior, .. } => Some(junior),
            },
            world: s.world,
            subject,
            state,
            body,
            due: s.due,
            options: (self.phase == Phase::Orders).then_some(options).flatten(),
            default,
        })
    }

    pub fn answer_letter(&mut self, choice: Choice) -> Result<(), CommandError> {
        self.orders_phase()?;
        let s = self.stories.open.filter(|s| s.stage != Stage::InProgress).ok_or(CommandError::NoSuchChoice)?;
        if choice == Choice::C {
            return Err(CommandError::NoSuchChoice);
        }
        let primary = choice == Choice::A;
        let viable = self.story_can_finish(s);
        if primary && !viable {
            return Err(CommandError::Unfit);
        }
        if primary {
            let cost = match (s.kind, s.stage) {
                (Kind::Ward, Stage::Petition) => WARD_KIT,
                (Kind::Ward, _) => WARD_FINISH,
                (Kind::Watch { .. }, Stage::Petition) => WATCH_KIT,
                (Kind::Watch { .. }, _) => WATCH_FINISH,
                (Kind::Cooperative | Kind::Shelters, Stage::Petition) => SURVEY,
                // The normal construction command pays for the work and claims the crew.
                (Kind::Cooperative, _) => {
                    self.build_works(s.side, s.world, Works::Refinery)?;
                    0
                }
                (Kind::Shelters, _) => {
                    self.project(s.side, s.world, Project::Fortify)?;
                    0
                }
            };
            self.materiel[s.side as usize] =
                self.materiel(s.side).checked_sub(cost).ok_or(CommandError::NotEnoughMateriel)?;
        }
        if s.stage == Stage::Petition && primary {
            self.stories.open = Some(Story { stage: Stage::InProgress, due: self.turn + 1, ..s });
            self.story_bulletin(
                s.side,
                format!("Stores released for {}'s request. A reply is due next turn.", self.story_name(s.author)),
            );
            return Ok(());
        }
        self.stories.open = None;
        if s.stage == Stage::Petition {
            self.story_bulletin(
                s.side,
                format!("{}'s request closed without a release of stores.", self.story_name(s.author)),
            );
        } else if viable {
            self.complete_story(s, primary);
        } else {
            self.interrupt_story(s);
        }
        Ok(())
    }

    /// Leaving a letter unanswered always takes the no-cost response.
    pub(crate) fn settle_stories(&mut self) {
        if self.has_letter() {
            self.answer_letter(Choice::B).expect("an open letter always has a no-cost response");
        }
    }

    pub(crate) fn open_stories(&mut self) {
        let Some(side) = self.player else { return };
        if let Some(s) = self.stories.open {
            if s.stage == Stage::InProgress && s.due == self.turn {
                if self.story_can_finish(s) {
                    self.stories.open = Some(Story { stage: Stage::FollowUp, ..s });
                    self.story_bulletin(
                        side,
                        format!("A second letter has arrived from {}.", self.story_name(s.author)),
                    );
                } else {
                    self.stories.open = None;
                    self.interrupt_story(s);
                }
            }
            return;
        }
        if self.turn < self.stories.next_offer.max(2) || self.turn >= TURN_LIMIT {
            return;
        }
        let available = |o: &&Officer| {
            o.side == side && o.status == OfficerStatus::Active && self.stories.offered.binary_search(&o.id).is_err()
        };
        let candidates = || {
            self.officers.iter().filter(available).filter_map(|o| {
                let at = self.place(self.story_station(o.id)?.0)?;
                self.story_world_open(side, at).then_some((o.id, at))
            })
        };
        let watch = || {
            candidates().find_map(|(author, at)| {
                let (mentor, junior) = self.mentorship(author)?;
                (author == mentor).then_some((author, at, Kind::Watch { junior, squad: self.story_station(junior)?.1 }))
            })
        };
        let ward = || {
            candidates()
                .filter_map(|(id, at)| Some((id, at, self.world(at)?.allegiance)))
                .filter(|&(_, _, allegiance)| allegiance < 96)
                .min_by_key(|&(id, _, allegiance)| (allegiance, id))
                .map(|(author, at, _)| (author, at, Kind::Ward))
        };
        // First letter is a request that does not require existing veterans. Later requests
        // prefer schooling on alternating windows, with relief as the non-veteran fallback.
        let early = || {
            if self.stories.offered.len().is_multiple_of(2) { ward().or_else(watch) } else { watch().or_else(ward) }
        };
        let cooperative = || {
            candidates()
                .filter_map(|(id, at)| {
                    let p = self.production(at)?;
                    (!p.refinery && p.raw >= 3 && !p.strike && self.world(at)?.wrecked == 0).then_some((id, at, p.raw))
                })
                .max_by_key(|&(id, _, raw)| (raw, std::cmp::Reverse(id)))
                .map(|(id, at, _)| (id, at, Kind::Cooperative))
        };
        let shelters = || {
            candidates()
                .filter_map(|(id, at)| {
                    let w = self.world(at)?;
                    let scars = w.damage > 0 || self.has_ruins(at);
                    let veteran = self
                        .officer(id)?
                        .history
                        .iter()
                        .any(|m| matches!(m.deed, Deed::Won | Deed::Lost | Deed::Drawn));
                    (!w.fortified && (scars || veteran)).then_some((id, at, scars, w.allegiance))
                })
                .min_by_key(|&(id, _, scars, support)| (!scars, support, id))
                .map(|(id, at, _, _)| (id, at, Kind::Shelters))
        };
        // Reserve two of every four late windows for the new requests. A missing
        // candidate never displaces a viable request, or an unfinished second letter.
        let selected = match self.turn.checked_sub(LATE_TURN).map(|t| t / INTERVAL % 4) {
            None => early(),
            Some(0) => cooperative().or_else(shelters).or_else(early),
            Some(1) => shelters().or_else(cooperative).or_else(early),
            Some(_) => early().or_else(cooperative).or_else(shelters),
        };
        let Some((author, world, kind)) = selected else { return };
        let pos = self.stories.offered.partition_point(|&id| id < author);
        self.stories.offered.insert(pos, author);
        self.stories.next_offer = self.turn + INTERVAL;
        self.stories.open = Some(Story { author, world, side, kind, stage: Stage::Petition, due: self.turn });
        self.story_bulletin(
            side,
            format!("Personal correspondence from {}. Reply before ending the turn.", self.story_name(author)),
        );
    }

    fn watch_request(&self, s: Story, junior: OfficerId) -> String {
        let colleague = self.story_name(junior);
        let world = self.world_name(s.world);
        let fought_together = self
            .officer(s.author)
            .is_some_and(|o| o.history.iter().any(|m| m.deed == Deed::Mentored && m.other == Some(junior)));
        let opening = if fought_together {
            format!(
                "{colleague} and I have already fought together. Here at {world}, we can practice a handover without taking fire."
            )
        } else {
            format!(
                "{colleague} and I are paired at {world}. I want our crews to rehearse a handover before a battle forces one."
            )
        };
        format!("{opening} Keep us on the same station through the next turn and I will report back.")
    }

    fn story_name(&self, officer: OfficerId) -> &str {
        self.officer(officer).map_or("the officer", |o| o.name.as_str())
    }

    fn story_station(&self, officer: OfficerId) -> Option<(Station, SquadId)> {
        let squad = self.squads().find(|s| s.officer == Some(officer) && s.soldiers > 0)?;
        Some((self.station(squad.id)?, squad.id))
    }

    fn story_world_open(&self, side: Side, at: WorldId) -> bool {
        self.world(at).is_some_and(|w| w.owner == Some(side) && w.occupation.is_none())
            && self.supply_network(side)[at.0 as usize]
    }

    fn story_can_finish(&self, s: Story) -> bool {
        let ready = |id| self.officer(id).is_some_and(|o| o.status == OfficerStatus::Active && o.side == s.side);
        let Some((station, _)) = self.story_station(s.author) else {
            return false;
        };
        ready(s.author)
            && self.place(station) == Some(s.world)
            && self.story_world_open(s.side, s.world)
            && match s.kind {
                Kind::Ward | Kind::Cooperative | Kind::Shelters => true,
                Kind::Watch { junior, squad } => ready(junior) && self.story_station(junior) == Some((station, squad)),
            }
    }

    fn complete_story(&mut self, s: Story, primary: bool) {
        let site = Some(Site::World(s.world));
        let message = match s.kind {
            Kind::Cooperative if primary => {
                let gain = self.local_support(s.world, COOP_SUPPORT);
                self.remember(s.author, Deed::OpenedWorks, site, None);
                format!("{}: the clerks opened a refinery (+{gain} allegiance).", self.world_name(s.world))
            }
            Kind::Cooperative => {
                self.gain(s.author, LEDGER_XP);
                self.remember(s.author, Deed::KeptLedger, site, None);
                format!("{} kept the shipping ledger (+{LEDGER_XP} officer XP).", self.story_name(s.author))
            }
            Kind::Shelters if primary => {
                self.gain(s.author, SHELTER_XP);
                self.remember(s.author, Deed::RaisedShelters, site, None);
                format!("{}: the shelter line is fortified (+{SHELTER_XP} officer XP).", self.world_name(s.world))
            }
            Kind::Shelters => {
                let gain = self.local_support(s.world, VIGIL_SUPPORT);
                self.remember(s.author, Deed::ReadTheRoll, site, None);
                format!("{}: the vigil ended at dawn (+{gain} allegiance).", self.world_name(s.world))
            }
            Kind::Ward => {
                let gain = self.local_support(s.world, if primary { WARD_OPEN } else { WARD_LOCAL });
                self.remember(s.author, Deed::ReliefDelivered, Some(Site::World(s.world)), None);
                format!(
                    "{}: the ward {} (+{gain} local allegiance).",
                    self.world_name(s.world),
                    if primary { "opened in full" } else { "passed to local care" }
                )
            }
            Kind::Watch { junior, squad } => {
                let xp = if primary { WATCH_CERTIFIED } else { WATCH_NOTES };
                if let Some(unit) = self.squad_mut(squad) {
                    unit.experience = unit.experience.saturating_add(xp);
                }
                let at = Some(Site::World(s.world));
                self.remember(s.author, Deed::DrilledWith, at, Some(junior));
                self.remember(junior, Deed::DrilledWith, at, Some(s.author));
                if primary {
                    self.shift_bond(s.author, junior, true);
                }
                format!(
                    "{}'s squad {} (+{xp} squad XP).",
                    self.story_name(junior),
                    if primary { "signed the joint watch book" } else { "kept the drill notes" }
                )
            }
        };
        self.story_bulletin(s.side, message);
    }

    fn interrupt_story(&mut self, s: Story) {
        let message = if s.kind == Kind::Ward && self.story_world_open(s.side, s.world) {
            let gain = self.local_support(s.world, WARD_SALVAGE);
            format!(
                "{}: the planned ward fell through. Locals took the stores (+{gain} local allegiance).",
                self.world_name(s.world)
            )
        } else {
            format!("{}: the undertaking was interrupted. No further stores were sent.", self.world_name(s.world))
        };
        self.story_bulletin(s.side, message);
    }

    fn local_support(&mut self, world: WorldId, amount: u32) -> u32 {
        let support = &mut self.worlds[world.0 as usize].allegiance;
        let before = *support;
        *support = (*support + amount).min(100);
        *support - before
    }

    fn story_bulletin(&mut self, side: Side, text: String) {
        self.events.push(CampaignEvent::Bulletin { side, text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_letter() -> (Campaign, Story) {
        let mut c = Campaign::new(1, Some(Side::League));
        c.turn = 2;
        c.open_stories();
        let story = c.stories.open.expect("initial ward at a supplied post");
        assert_eq!(story.kind, Kind::Ward);
        (c, story)
    }

    fn next_letter(c: &mut Campaign) {
        c.turn += 1;
        c.open_stories();
    }

    #[test]
    fn ward_round_trip_and_default_handover() {
        let (mut c, story) = first_letter();
        let funds = c.materiel(story.side);
        let support = c.world(story.world).unwrap().allegiance;
        assert!(c.has_letter());
        assert_eq!(c.answer_letter(Choice::C), Err(CommandError::NoSuchChoice));
        c.answer_letter(Choice::A).unwrap();
        assert!(!c.has_letter());
        assert_eq!(c.materiel(story.side), funds - WARD_KIT);
        let mut loaded = Campaign::load(&c.save()).unwrap();
        assert_eq!(loaded.stories, c.stories);
        next_letter(&mut loaded);
        assert!(loaded.has_letter());
        loaded.settle_stories();
        assert!(!loaded.has_letter());
        assert_eq!(loaded.materiel(story.side), funds - WARD_KIT);
        assert_eq!(loaded.world(story.world).unwrap().allegiance, support + WARD_LOCAL);
        assert_eq!(loaded.officer(story.author).unwrap().history.last().unwrap().deed, Deed::ReliefDelivered);
    }

    #[test]
    fn interrupted_ward_salvages_stores_only_on_friendly_supply() {
        for connected in [true, false] {
            let (mut c, story) = first_letter();
            c.answer_letter(Choice::A).unwrap();
            let w = &mut c.worlds[story.world.0 as usize];
            let support = w.allegiance;
            if !connected {
                w.occupation = Some(Occupation { by: Side::Synod, turns_left: 1 });
            }
            c.officers[story.author.0 as usize].status = OfficerStatus::Wounded { turns: 2 };
            next_letter(&mut c);
            assert!(c.letter().is_none());
            let actual = c.world(story.world).unwrap().allegiance;
            assert_eq!(actual, support + if connected { WARD_SALVAGE } else { 0 });
            assert!(!c.officer(story.author).unwrap().history.iter().any(|m| m.deed == Deed::ReliefDelivered));
        }
    }

    #[test]
    fn watch_school_trains_the_squad_and_brings_officers_closer() {
        let (mut c, old) = first_letter();
        c.settle_stories();
        let stationed = c.fleets[0].squads.iter().filter_map(|s| s.officer).collect::<Vec<_>>();
        let mentor = stationed.into_iter().find(|&id| id != old.author).unwrap();
        c.gain(mentor, 40);
        c.turn = c.stories.next_offer;
        c.open_stories();
        let story = c.stories.open.unwrap();
        assert_eq!(story.author, mentor);
        let Kind::Watch { junior, squad } = story.kind else { panic!("expected a real mentorship pair") };
        let unit_xp = c.squads().find(|s| s.id == squad).unwrap().experience;
        let officer_xp = c.officer(junior).unwrap().experience;
        let before = c.bond(mentor, junior);
        c.answer_letter(Choice::A).unwrap();
        next_letter(&mut c);
        c.answer_letter(Choice::A).unwrap();
        assert_eq!(c.squads().find(|s| s.id == squad).unwrap().experience, unit_xp + WATCH_CERTIFIED);
        assert_eq!(c.officer(junior).unwrap().experience, officer_xp);
        assert!(c.bond(mentor, junior) > before || before == Bond::Sworn);
        assert_eq!(
            c.officer(junior).unwrap().history.last().unwrap().deed,
            if before == Bond::Sworn { Deed::DrilledWith } else { Deed::GrewCloser }
        );
    }

    fn late_letter(kind: Kind) -> (Campaign, Story) {
        let mut c = Campaign::new(1, Some(Side::League));
        c.turn = LATE_TURN;
        for _ in 0..3 {
            c.run_industry();
        }
        if kind == Kind::Shelters {
            c.turn += INTERVAL;
            c.worlds[0].damage = 1;
        }
        c.open_stories();
        let s = c.stories.open.unwrap();
        assert_eq!(s.kind, kind);
        c.worlds[s.world.0 as usize].allegiance = 72;
        (Campaign::load(&c.save()).unwrap(), s)
    }

    #[test]
    fn late_petitions_pay_normal_project_costs_and_leave_a_record() {
        for (kind, deed, cost) in [
            (Kind::Cooperative, Deed::OpenedWorks, Works::Refinery.cost()),
            (Kind::Shelters, Deed::RaisedShelters, Project::Fortify.cost()),
        ] {
            let (mut c, s) = late_letter(kind);
            let funds = c.materiel(s.side);
            let xp = c.officer(s.author).unwrap().experience;
            c.answer_letter(Choice::A).unwrap();
            let mut c = Campaign::load(&c.save()).unwrap();
            let progress = c.letter().unwrap();
            assert_eq!(progress.due, c.turn + 1);
            assert!(progress.options.is_none());
            next_letter(&mut c);
            let mut c = Campaign::load(&c.save()).unwrap();
            let letter = c.letter().unwrap();
            assert_eq!(letter.due, c.turn);
            assert_eq!(letter.options.unwrap()[0].cost, cost);
            c.answer_letter(Choice::A).unwrap();
            let c = Campaign::load(&c.save()).unwrap();
            assert_eq!(c.materiel(s.side), funds - SURVEY - cost);
            let w = c.world(s.world).unwrap();
            assert_eq!(w.project_turn, c.turn);
            let officer = c.officer(s.author).unwrap();
            assert_eq!(officer.history.last().unwrap().deed, deed);
            if kind == Kind::Cooperative {
                assert!(c.production(s.world).unwrap().refinery);
                assert_eq!(w.allegiance, 72 + COOP_SUPPORT);
            } else {
                assert!(w.fortified);
                assert_eq!(w.allegiance, 62);
                assert_eq!(officer.experience, xp + SHELTER_XP);
            }
        }
    }

    #[test]
    fn late_petitions_expire_for_free_and_never_steal_another_projects_crew() {
        for kind in [Kind::Cooperative, Kind::Shelters] {
            let (mut c, s) = late_letter(kind);
            let funds = c.materiel(s.side);
            let mut declined = c.clone();
            declined.settle_stories();
            assert!(declined.letter().is_none());
            assert_eq!(declined.materiel(s.side), funds);
            c.answer_letter(Choice::A).unwrap();
            next_letter(&mut c);
            c.build_works(s.side, s.world, Works::Extractor).unwrap();
            let funds = c.materiel(s.side);
            let xp = c.officer(s.author).unwrap().experience;
            let options = c.letter().unwrap().options.unwrap();
            assert!(!options[0].available && options[1].available);
            assert_eq!(c.answer_letter(Choice::A), Err(CommandError::ProjectDone));
            assert!(c.has_letter());
            c.settle_stories();
            let c = Campaign::load(&c.save()).unwrap();
            assert_eq!(c.materiel(s.side), funds);
            let officer = c.officer(s.author).unwrap();
            if kind == Kind::Cooperative {
                assert_eq!(officer.experience, xp + LEDGER_XP);
                assert_eq!(officer.history.last().unwrap().deed, Deed::KeptLedger);
            } else {
                assert_eq!(c.world(s.world).unwrap().allegiance, 72 + VIGIL_SUPPORT);
                assert_eq!(officer.history.last().unwrap().deed, Deed::ReadTheRoll);
            }
        }
    }

    #[test]
    fn late_petitions_cannot_be_forged_early_or_completed_after_a_lost_post() {
        let (early, _) = first_letter();
        for (kind, tag) in [(Kind::Cooperative, "works"), (Kind::Shelters, "shelters")] {
            let forged = early.save().replace(",ward\n", &format!(",{tag}\n"));
            assert!(Campaign::load(&forged).is_err());
            let (mut c, s) = late_letter(kind);
            c.answer_letter(Choice::A).unwrap();
            c.officers[s.author.0 as usize].status = OfficerStatus::Wounded { turns: 2 };
            let before = c.materiel(s.side);
            c.drain_events();
            next_letter(&mut c);
            assert!(c.letter().is_none());
            assert_eq!(before, c.materiel(s.side));
            assert!(
                c.drain_events()
                    .iter()
                    .any(|e| { matches!(e, CampaignEvent::Bulletin { text, .. } if text.contains("interrupted")) })
            );
        }
    }

    #[test]
    fn late_petitions_appear_in_a_delegated_campaign() {
        let mut c = Campaign::new(1, Some(Side::League));
        let mut seen = Vec::new();
        while c.turn <= 14 && !matches!(c.phase, Phase::Over(_)) {
            if let Some(battle) = c.pending_battles().first() {
                c.auto_resolve(battle.id).unwrap();
            } else {
                if let Some(s) = c.stories.open {
                    seen.push((c.turn, s.kind));
                    let pending = c.dilemmas();
                    c.settle_stories();
                    assert_eq!(c.dilemmas(), pending);
                }
                c.delegate_turn(Side::League).unwrap();
                c.end_turn().unwrap();
            }
        }
        assert!(seen.contains(&(10, Kind::Cooperative)), "{seen:?}");
        assert!(seen.contains(&(14, Kind::Shelters)), "{seen:?}");
    }

    #[test]
    fn stories_decode_rejects_duplicate_authors_and_bad_stage() {
        for malformed in [
            "6:0,0:-",
            "6:0:0,0,0,7,2,ward",
            "6:0:0,0,0,0,2,watch,0,1",
            "6:0:0,0,0,0,2,works,0",
            "6:0:0,0,0,0,2,unknown",
        ] {
            assert!(Stories::decode(malformed).is_err(), "allowed {malformed}");
        }
    }
}
