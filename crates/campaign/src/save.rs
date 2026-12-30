//! Saves are text: one record per line, fields separated by tabs, names last. The first line
//! holds the version, the last is `end`. Balance changes don't break saves; format changes
//! must raise `VERSION`.
use crate::campaign::{Campaign, capital};
use crate::content::{self, WORLD_COUNT};
use crate::rules::{MAX_DAMAGE, MAX_HISTORY, MAX_MARKS};
use crate::types::*;
use sim::{Mark, Pos, Side, SquadId, Traits, UnitKind};
use std::collections::BTreeSet;
use std::fmt::{Debug, Display, Write};
use std::str::FromStr;

/// Only this format is supported. Never infer defaults for missing systems.
const VERSION: u32 = 8;
const HEADER: [&str; 17] = [
    "seed", "player", "turn", "phase", "next", "people", "side League", "side Synod", "difficulty",
    "industry", "intelligence", "stories", "theatre", "council", "orbit", "compact", "homefront",
];
const SIDES: [Side; 2] = [Side::League, Side::Synod];
const KINDS: [UnitKind; 8] = UnitKind::ALL;
const WORLD_KINDS: [WorldKind; 6] = [
    WorldKind::Ocean,
    WorldKind::Furnace,
    WorldKind::Colony,
    WorldKind::Mine,
    WorldKind::Relay,
    WorldKind::Ruin,
];
const MARKS: [Mark; 6] = [
    Mark::HeldTheDoor,
    Mark::LeftBehind,
    Mark::Unbroken,
    Mark::TookTheInitiative,
    Mark::FiredOnTheirOwn,
    Mark::CameBack,
];
const DEEDS: &[Deed] = &[
    Deed::Commissioned,
    Deed::Won,
    Deed::Lost,
    Deed::Drawn,
    Deed::Decimated,
    Deed::Routed,
    Deed::HeldGround,
    Deed::Promoted,
    Deed::Wounded,
    Deed::Captured,
    Deed::Killed,
    Deed::CameHome,
    Deed::ExchangeRefused,
    Deed::ChangedSides,
    Deed::Vanished,
    Deed::FriendKilled,
    Deed::FriendCaptured,
    Deed::FriendCameHome,
    Deed::FriendAbandoned,
    Deed::RivalKilled,
    Deed::OtherSideKilled,
    Deed::MetAcross,
    Deed::GrewCloser,
    Deed::FellOut,
    Deed::WentHungry,
    Deed::Transferred,
    Deed::PutInCharge,
    Deed::PassedOver,
    Deed::HomeWrecked,
    Deed::WentToHelp,
    Deed::RefusedToHelp,
    Deed::LeftAlone,
    Deed::WonFromTheFlank,
    Deed::StrayedWell,
    Deed::StrayedBadly,
    Deed::Commended,
    Deed::Reprimanded,
    Deed::ReprimandedAnyway,
    Deed::Relieved,
    Deed::FriendRelieved,
    Deed::FiredClose,
    Deed::HitByAlly,
    Deed::HeldFire,
    Deed::MachineScuttled,
    Deed::ScuttleInterrupted,
    Deed::MachineRecovered,
    Deed::RecoveryFailed,
    Deed::GuardedMachine,
    Deed::LostMachine,
    Deed::MachineAbandoned,
    Deed::Mentored,
    Deed::LearnedFrom,
    Deed::ReliefDelivered,
    Deed::DrilledWith,
    Deed::OpenedWorks,
    Deed::KeptLedger,
    Deed::RaisedShelters,
    Deed::ReadTheRoll,
];
const CAUSES: [EndCause; 5] =
    [EndCause::CapitalHeld, EndCause::ArmyDestroyed, EndCause::Dominion, EndCause::Exhaustion, EndCause::Concord];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    /// From 1; 0 when the problem isn't in one line.
    pub line: usize,
    pub problem: String,
}

impl Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.line {
            0 => write!(f, "This save can't be used: {}", self.problem),
            n => write!(f, "This save can't be used: {} in line {n}", self.problem),
        }
    }
}
impl std::error::Error for LoadError {}

fn side(s: Option<Side>) -> String {
    s.map_or("-".into(), |s| format!("{s:?}"))
}

impl Campaign {
    pub fn save(&self) -> String {
        let mut o = String::new();
        self.write(&mut o).expect("writing to a string can't fail");
        o
    }

    fn write(&self, o: &mut String) -> std::fmt::Result {
        writeln!(o, "campaign\t{VERSION}")?;
        writeln!(o, "seed\t{}", self.seed)?;
        writeln!(o, "player\t{}", side(self.player))?;
        writeln!(o, "difficulty\t{:?}", self.difficulty)?;
        writeln!(o, "turn\t{}", self.turn)?;
        writeln!(o, "industry\t{}", self.industry.encode())?;
        writeln!(o, "intelligence\t{}", self.intelligence.encode())?;
        writeln!(o, "stories\t{}", self.stories.encode())?;
        writeln!(o, "theatre\t{}", self.theatre.encode())?;
        writeln!(o, "council\t{}", self.council.encode())?;
        writeln!(o, "orbit\t{}", self.orbit.encode())?;
        writeln!(o, "compact\t{}", self.compact.encode())?;
        writeln!(o, "homefront\t{}", self.homefront.encode())?;
        match self.phase {
            Phase::Orders => writeln!(o, "phase\torders")?,
            Phase::Battles => writeln!(o, "phase\tbattles")?,
            Phase::Over(end) => writeln!(o, "phase\tover\t{}\t{:?}", side(end.winner), end.cause)?,
        }
        writeln!(
            o,
            "next\t{}\t{}\t{}\t{}",
            self.next_squad, self.next_fleet, self.next_battle, self.next_dilemma
        )?;
        writeln!(o, "people\t{}\t{}\t{}\t{}", self.rations_from[0], self.rations_from[1], self.mercy[0], self.mercy[1])?;
        for s in SIDES {
            let i = s as usize;
            write!(o, "side\t{s:?}\t{}\t{}", self.materiel[i], self.capital_lost[i])?;
            for n in self.raised[i] {
                write!(o, "\t{n}")?;
            }
            writeln!(o)?;
        }
        for w in &self.worlds {
            let (owner, capital_of) = (side(w.owner), side(w.capital_of));
            let (by, left) = (side(w.occupation.map(|o| o.by)), w.occupation.map_or(0, |o| o.turns_left));
            writeln!(
                o,
                "world\t{owner}\t{:?}\t{}\t{}\t{}\t{}\t{capital_of}\t{}\t{by}\t{left}\t{}\t{}\t{}\t{}\t{}\t{}",
                w.kind, w.pos.x, w.pos.y, w.output, w.yard, w.unrest, w.wrecked,
                w.damage, w.allegiance, w.fortified, w.project_turn, w.name
            )?;
        }
        for f in &self.officers {
            let (t, was) = (f.traits, f.origin);
            let home = f.raised_at.map_or("-".into(), |w| w.0.to_string());
            let (status, turns) = match f.status {
                OfficerStatus::Active => ("active", 0),
                OfficerStatus::Wounded { turns } => ("wounded", turns),
                OfficerStatus::Captive { turns } => ("captive", turns),
                OfficerStatus::Dead => ("dead", 0),
            };
            writeln!(
                o,
                "officer\t{:?}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{status}\t{turns}\t{}\t{}\t{}\t{}\t{home}\t{}\t{}\t{}",
                f.side,
                f.branch,
                t.aggression,
                t.caution,
                t.loyalty,
                t.cunning,
                f.experience,
                was.aggression,
                was.caution,
                was.loyalty,
                was.cunning,
                f.defiant,
                f.title,
                f.name
            )?;
        }
        for f in &self.officers {
            for mark in &f.marks {
                writeln!(o, "mark\t{}\t{mark:?}", f.id.0)?;
            }
            for m in &f.history {
                let (deed, mark) = match m.deed {
                    Deed::Marked(mark) => ("Marked".into(), format!("{mark:?}")),
                    deed => (format!("{deed:?}"), "-".into()),
                };
                let other = m.other.map_or("-".into(), |id| id.0.to_string());
                let site = m.site.map_or("-\t0\t0".into(), place);
                writeln!(o, "memory\t{}\t{}\t{deed}\t{mark}\t{site}\t{other}", f.id.0, m.turn)?;
            }
        }
        for r in &self.relationships {
            writeln!(o, "bond\t{}\t{}\t{:?}", r.a.0, r.b.0, r.bond)?;
        }
        for f in &self.fleets {
            let (order, to) = match f.order {
                FleetOrder::Hold => ("hold", 0),
                FleetOrder::Patrol => ("patrol", 0),
                FleetOrder::Move(to) => ("move", to.0),
            };
            let (id, at) = (f.id.0, f.at.0);
            writeln!(o, "fleet\t{id}\t{:?}\t{at}\t{order}\t{to}\t{}\t{}\t{}\t{}", f.side, f.supply, f.hungry, f.stalled, f.name)?;
            write_squads(o, "aboard", id, &f.squads)?;
        }
        for w in &self.worlds {
            write_squads(o, "garrison", w.id.0, &w.garrison)?;
            for b in &w.building {
                writeln!(o, "build\t{}\t{:?}\t{}", w.id.0, b.kind, b.turns_left)?;
            }
        }
        for b in &self.pending {
            write!(o, "battle\t{}\t{:?}\t{}", b.id.0, b.attacker, place(b.site))?;
            for f in &b.fleets {
                write!(o, "\t{}", f.0)?;
            }
            writeln!(o)?;
        }
        for d in &self.dilemmas {
            write!(o, "dilemma\t{}\t{:?}\t{}", d.id.0, d.side, d.situation.kind().id())?;
            let none = || String::from("-");
            match d.situation {
                CampaignSituation::Exchange { officer, prisoner, price } => {
                    let prisoner = prisoner.map_or_else(none, |id| id.0.to_string());
                    writeln!(o, "\t{}\t{prisoner}\t{price}", officer.0)?;
                }
                CampaignSituation::ShortRations { fleet, other } => writeln!(o, "\t{}\t{}", fleet.0, other.0)?,
                CampaignSituation::HoldOrBurn { world, relief } => {
                    writeln!(o, "\t{}\t{}", world.0, relief.map_or_else(none, |id| id.0.to_string()))?;
                }
                CampaignSituation::Disobedience { officer, worked, site } => {
                    writeln!(o, "\t{}\t{worked}\t{}", officer.0, place(site))?;
                }
                CampaignSituation::TwoCommanders { officer, other, site } => {
                    writeln!(o, "\t{}\t{}\t{}", officer.0, other.0, place(site))?;
                }
            }
        }
        writeln!(o, "end")
    }

    /// Reads a save. Damaged saves are refused rather than repaired.
    pub fn load(text: &str) -> Result<Self, LoadError> {
        let mut c = Self {
            seed: 0,
            player: None,
            difficulty: Difficulty::default(),
            turn: 1,
            phase: Phase::Orders,
            materiel: [0; 2],
            capital_lost: [0; 2],
            next_squad: 1,
            next_fleet: 1,
            next_battle: 1,
            raised: [[0; KINDS.len()]; 2],
            worlds: vec![],
            lanes: content::lanes(),
            fleets: vec![],
            officers: vec![],
            relationships: vec![],
            pending: vec![],
            dilemmas: vec![],
            next_dilemma: 1,
            mercy: [0; 2],
            rations_from: [1; 2],
            industry: Default::default(),
            intelligence: Default::default(),
            stories: Default::default(),
            council: Default::default(),
            theatre: Default::default(),
            orbit: Default::default(),
            compact: Default::default(),
            homefront: Default::default(),
            events: vec![],
        };
        let mut ended = false;
        let mut missing = HEADER.to_vec();
        for (i, line) in text.lines().enumerate() {
            let mut f = Fields(line.split('\t'));
            let tag = f.next().unwrap_or_default();
            let result = match (i, tag) {
                (0, "campaign") => match f.num() {
                    Ok(VERSION) if f.finished() => Ok(()),
                    Ok(VERSION) => Err("unexpected campaign header fields".into()),
                    Ok(v) => Err(format!("Save v{v} incompatible. Start a new campaign.")),
                    Err(e) => Err(e),
                },
                (0, _) => Err("this is not a campaign save".into()),
                (_, "end") => {
                    ended = true;
                    break;
                }
                _ => {
                    let record = if tag == "side" { line.split('\t').take(2).collect::<Vec<_>>().join(" ") } else { tag.into() };
                    if let Some(at) = missing.iter().position(|h| *h == record) {
                        missing.remove(at);
                    } else if HEADER.contains(&record.as_str()) {
                        return Err(LoadError { line: i + 1, problem: format!("a second {record:?} record") });
                    }
                    c.read(tag, &mut f)
                }
            };
            result.map_err(|problem| LoadError { line: i + 1, problem })?;
        }
        let whole = |problem: &str| LoadError { line: 0, problem: problem.into() };
        if !ended {
            return Err(whole("it is cut off"));
        }
        if let Some(record) = missing.first() {
            return Err(whole(&format!("the {record:?} record is missing")));
        }
        c.check().map_err(whole)?;
        Ok(c)
    }

    fn read(&mut self, tag: &str, f: &mut Fields) -> Result<(), String> {
        match tag {
            "seed" => self.seed = f.value()?,
            "industry" => self.industry = crate::industry::Industry::decode(f.single()?)?,
            "intelligence" => self.intelligence = crate::intelligence::Intelligence::decode(f.single()?)?,
            "stories" => self.stories = crate::stories::Stories::decode(f.single()?)?,
            "council" => self.council = crate::council::Council::decode(f.single()?)?,
            "theatre" => self.theatre = crate::theatre::Theatre::decode(f.single()?)?,
            "orbit" => self.orbit = crate::orbit::Orbit::decode(f.single()?)?,
            "compact" => self.compact = crate::compact::Compact::decode(f.single()?)?,
            "homefront" => self.homefront = crate::homefront::Homefront::decode(f.single()?)?,
            "player" => self.player = f.side()?,
            "difficulty" => self.difficulty = f.pick(&[Difficulty::Cadet, Difficulty::Standard, Difficulty::Veteran])?,
            "turn" => self.turn = f.num()?,
            "phase" => {
                self.phase = match f.next()? {
                    "orders" => Phase::Orders,
                    "battles" => Phase::Battles,
                    "over" => Phase::Over(Outcome { winner: f.side()?, cause: f.pick(&CAUSES)? }),
                    other => return Err(format!("unknown phase {other:?}")),
                }
            }
            "next" => {
                (self.next_squad, self.next_fleet, self.next_battle) = (f.num()?, f.num()?, f.num()?);
                self.next_dilemma = f.num()?;
            }
            "people" => {
                self.rations_from = [f.num()?, f.num()?];
                self.mercy = [f.value()?, f.value()?];
                if self.mercy.iter().any(|m| !(-2..=2).contains(m)) {
                    return Err("a bad record of mercy".into());
                }
            }
            "side" => {
                let i = f.pick(&SIDES)? as usize;
                self.materiel[i] = f.num()?;
                self.capital_lost[i] = f.num()?;
                for n in &mut self.raised[i] {
                    *n = f.num()?;
                }
            }
            "world" => {
                let owner = f.side()?;
                self.worlds.push(World {
                    id: WorldId(self.worlds.len() as u32),
                    owner,
                    kind: f.pick(&WORLD_KINDS)?,
                    pos: Pos::new(f.real()?, f.real()?),
                    output: f.num()?,
                    yard: f.value()?,
                    capital_of: f.side()?,
                    unrest: f.num()?,
                    occupation: match (f.side()?, f.num()?) {
                        (Some(by), turns_left) => Some(Occupation { by, turns_left }),
                        (None, _) => None,
                    },
                    wrecked: f.num()?,
                    damage: f.num()?,
                    allegiance: f.num()?,
                    fortified: f.value()?,
                    project_turn: f.num()?,
                    name: f.next()?.into(),
                    garrison: vec![],
                    building: vec![],
                });
                if !f.finished() {
                    return Err("unexpected world fields".into());
                }
            }
            "officer" => self.officers.push(Officer {
                id: OfficerId(self.officers.len() as u32),
                side: f.pick(&SIDES)?,
                branch: f.pick(&KINDS)?,
                traits: f.traits()?,
                experience: f.num()?,
                status: match (f.next()?, f.num()?) {
                    ("active", _) => OfficerStatus::Active,
                    ("wounded", turns) => OfficerStatus::Wounded { turns },
                    ("captive", turns) => OfficerStatus::Captive { turns },
                    ("dead", _) => OfficerStatus::Dead,
                    (other, _) => return Err(format!("unknown status {other:?}")),
                },
                origin: f.traits()?,
                raised_at: f.maybe()?.map(|id| self.known_world(id)).transpose()?,
                defiant: f.value()?,
                marks: vec![],
                history: vec![],
                title: f.next()?.into(),
                name: f.next()?.into(),
            }),
            "mark" => {
                let id = self.officer_id(f)?;
                let mark = f.pick(&MARKS)?;
                let marks = &mut self.officers[id.0 as usize].marks;
                if marks.contains(&mark) || marks.len() >= MAX_MARKS {
                    return Err("one mark too many".into());
                }
                marks.push(mark);
            }
            "memory" => {
                let id = self.officer_id(f)?;
                let turn = f.num()?;
                let deed = if f.peek() == Some("Marked") {
                    f.next()?;
                    Deed::Marked(f.pick(&MARKS)?)
                } else {
                    let deed = f.pick(DEEDS)?;
                    f.next()?;
                    deed
                };
                let site = self.site(f)?;
                let other = f.maybe()?.map(|id| self.known_officer(id)).transpose()?;
                let history = &mut self.officers[id.0 as usize].history;
                if history.len() >= MAX_HISTORY {
                    return Err("one memory too many".into());
                }
                history.push(Memory { turn, deed, site, other });
            }
            "bond" => {
                let (a, b) = (self.officer_id(f)?, self.officer_id(f)?);
                let bond = f.pick(&Bond::ALL)?;
                if a >= b || self.relationships.last().is_some_and(|r| (r.a, r.b) >= (a, b)) {
                    return Err("a bond out of order".into());
                }
                self.relationships.push(Relationship { a, b, bond });
            }
            "dilemma" => {
                let id = DilemmaId(f.num()?);
                let side = f.pick(&SIDES)?;
                let situation = match f.next()? {
                    "exchange" => CampaignSituation::Exchange {
                        officer: self.officer_id(f)?,
                        prisoner: f.maybe()?.map(|id| self.known_officer(id)).transpose()?,
                        price: f.num()?,
                    },
                    "short_rations" => CampaignSituation::ShortRations {
                        fleet: self.fleet_id(f)?,
                        other: self.fleet_id(f)?,
                    },
                    "hold_or_burn" => CampaignSituation::HoldOrBurn {
                        world: self.world_id(f)?,
                        relief: f.maybe()?.map(FleetId),
                    },
                    "two_commanders" => CampaignSituation::TwoCommanders {
                        officer: self.officer_id(f)?,
                        other: self.officer_id(f)?,
                        site: self.site(f)?.ok_or("a missing place")?,
                    },
                    "disobedience" => CampaignSituation::Disobedience {
                        officer: self.officer_id(f)?,
                        worked: f.value()?,
                        site: self.site(f)?.ok_or("a missing place")?,
                    },
                    other => return Err(format!("unknown decision {other:?}")),
                };
                self.dilemmas.push(Dilemma { id, side, situation });
            }
            "fleet" => {
                let id = FleetId(f.num()?);
                if self.fleets.last().is_some_and(|last| last.id >= id) {
                    return Err("a fleet out of order".into());
                }
                let side = f.pick(&SIDES)?;
                let at = self.world_id(f)?;
                let (order, to) = (f.next()?, self.world_id(f)?);
                let order = match order {
                    "hold" => FleetOrder::Hold,
                    "patrol" => FleetOrder::Patrol,
                    "move" => FleetOrder::Move(to),
                    other => return Err(format!("unknown order {other:?}")),
                };
                let (supply, hungry, stalled) = (f.num()?, f.num()?, f.value()?);
                self.fleets.push(Fleet { id, side, name: f.next()?.into(), at, order, squads: vec![], supply, hungry, stalled });
            }
            "aboard" => {
                let id = FleetId(f.num()?);
                let squad = f.squad()?;
                let fleet = self.fleets.iter_mut().find(|f| f.id == id).ok_or("an unknown fleet")?;
                fleet.squads.push(squad);
            }
            "garrison" => {
                let at = self.world_id(f)?;
                self.worlds[at.0 as usize].garrison.push(f.squad()?);
            }
            "build" => {
                let at = self.world_id(f)?;
                let build = Build { kind: f.pick(&KINDS)?, turns_left: f.num()? };
                self.worlds[at.0 as usize].building.push(build);
            }
            "battle" => {
                let id = BattleId(f.num()?);
                let attacker = f.pick(&SIDES)?;
                let site = self.site(f)?.ok_or("a missing place")?;
                let mut fleets = vec![];
                while !f.finished() {
                    fleets.push(self.fleet_id(f)?);
                }
                self.pending.push(PendingBattle { id, site, attacker, fleets });
            }
            other => return Err(format!("unknown record {other:?}")),
        }
        Ok(())
    }

    fn world_id(&self, f: &mut Fields) -> Result<WorldId, String> {
        let id = f.num()?;
        self.known_world(id)
    }
    fn known_world(&self, id: u32) -> Result<WorldId, String> {
        self.world(WorldId(id)).map(|w| w.id).ok_or_else(|| format!("unknown world {id}"))
    }
    fn officer_id(&self, f: &mut Fields) -> Result<OfficerId, String> {
        let id = f.num()?;
        self.known_officer(id)
    }
    fn known_officer(&self, id: u32) -> Result<OfficerId, String> {
        self.officer(OfficerId(id)).map(|o| o.id).ok_or_else(|| format!("unknown officer {id}"))
    }
    fn fleet_id(&self, f: &mut Fields) -> Result<FleetId, String> {
        let id = f.num()?;
        self.fleet(FleetId(id)).map(|f| f.id).ok_or_else(|| format!("unknown fleet {id}"))
    }
    /// Written by `place`; `-` means none.
    fn site(&self, f: &mut Fields) -> Result<Option<Site>, String> {
        let kind = f.next()?;
        let (from, to) = (self.world_id(f)?, self.world_id(f)?);
        match kind {
            "world" => Ok(Some(Site::World(from))),
            "lane" => Ok(Some(Site::Lane { from, to })),
            "-" => Ok(None),
            other => Err(format!("unknown place {other:?}")),
        }
    }

    /// What the rules rely on beyond single records.
    fn check(&self) -> Result<(), &'static str> {
        let capitals =
            SIDES.iter().all(|&s| self.world(capital(s)).is_some_and(|w| w.capital_of == Some(s)));
        if self.worlds.len() != WORLD_COUNT as usize || !capitals {
            return Err("its map is incomplete");
        }
        if self.worlds.iter().any(|w| {
            w.damage > MAX_DAMAGE || w.allegiance > 100 || w.project_turn > self.turn
                || (w.owner.is_none() && (w.allegiance != 0 || w.fortified || w.project_turn != 0))
        }) {
            return Err("a world's local conditions are invalid");
        }
        let fleet_ok = |f: &Fleet| {
            f.id.0 < self.next_fleet && !f.squads.is_empty() && f.squads.iter().all(|s| s.side == f.side)
        };
        if !self.fleets.iter().all(fleet_ok) {
            return Err("a fleet is invalid");
        }
        if self.worlds.iter().any(|w| w.garrison.iter().any(|s| Some(s.side) != w.owner)) {
            return Err("a garrison is on the wrong side");
        }
        let (mut ids, mut leading) = (BTreeSet::new(), BTreeSet::new());
        for s in self.squads() {
            if !ids.insert(s.id) || s.id.0 >= self.next_squad || s.soldiers == 0 || s.condition <= 0.0 {
                return Err("a squad is invalid");
            }
            let Some(id) = s.officer else { continue };
            let fits = self
                .officer(id)
                .is_some_and(|o| o.side == s.side && o.status == OfficerStatus::Active);
            if !fits || !leading.insert(id) {
                return Err("an officer is in the wrong place");
            }
        }
        if (self.phase == Phase::Battles) == self.pending.is_empty()
            || self.pending.iter().any(|b| b.id.0 >= self.next_battle)
        {
            return Err("its battles don't add up");
        }
        if self.dilemmas.windows(2).any(|pair| pair[0].id >= pair[1].id)
            || self.dilemmas.iter().any(|d| d.id.0 >= self.next_dilemma || self.player != Some(d.side))
        {
            return Err("its decisions don't add up");
        }
        self.industry.validate(self)?;
        self.intelligence.validate(self)?;
        self.stories.validate(self)?;
        self.council.validate(self)?;
        self.theatre.validate(self)?;
        self.orbit.validate(self)?;
        self.compact.validate(self)?;
        self.homefront.validate(self)?;
        if self.officers.iter().any(|o| o.history.is_empty()) {
            return Err("an officer has no past");
        }
        Ok(())
    }
}

fn place(site: Site) -> String {
    match site {
        Site::World(at) => format!("world\t{0}\t{0}", at.0),
        Site::Lane { from, to } => format!("lane\t{}\t{}", from.0, to.0),
    }
}

fn write_squads(o: &mut String, tag: &str, place: u32, squads: &[Squad]) -> std::fmt::Result {
    for s in squads {
        let officer = s.officer.map_or("-".into(), |id| id.0.to_string());
        writeln!(
            o,
            "{tag}\t{place}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{officer}\t{}\t{}",
            s.id.0, s.side, s.kind, s.soldiers, s.condition, s.experience, s.shaken, s.name
        )?;
    }
    Ok(())
}

struct Fields<'a>(std::str::Split<'a, char>);

impl<'a> Fields<'a> {
    fn next(&mut self) -> Result<&'a str, String> {
        self.0.next().ok_or_else(|| "a missing field".into())
    }
    fn single(&mut self) -> Result<&'a str, String> {
        let field = self.next()?;
        if field.is_empty() || !self.finished() {
            return Err("expected one nonempty field".into());
        }
        Ok(field)
    }
    fn finished(&self) -> bool {
        self.0.clone().next().is_none()
    }
    fn value<T: FromStr>(&mut self) -> Result<T, String> {
        let field = self.next()?;
        field.parse().map_err(|_| format!("bad value {field:?}"))
    }
    /// No honest number comes near the limit, and it keeps sums from overflowing.
    fn num(&mut self) -> Result<u32, String> {
        self.value().and_then(|n| if n <= 1_000_000 { Ok(n) } else { Err(format!("bad number {n}")) })
    }
    fn real(&mut self) -> Result<f32, String> {
        self.value().and_then(|x: f32| if x.is_finite() { Ok(x) } else { Err("bad number".into()) })
    }
    /// From 0 to 1.
    fn share(&mut self) -> Result<f32, String> {
        self.real().and_then(|x| if (0.0..=1.0).contains(&x) { Ok(x) } else { Err(format!("bad share {x}")) })
    }
    /// The value whose `Debug` name is in the field.
    fn pick<T: Copy + Debug>(&mut self, all: &[T]) -> Result<T, String> {
        let field = self.next()?;
        all.iter().copied().find(|x| format!("{x:?}") == field).ok_or_else(|| format!("bad value {field:?}"))
    }
    fn peek(&self) -> Option<&'a str> {
        self.0.clone().next()
    }
    /// `-` means none.
    fn maybe(&mut self) -> Result<Option<u32>, String> {
        if self.peek() == Some("-") {
            self.next()?;
            return Ok(None);
        }
        self.num().map(Some)
    }
    fn traits(&mut self) -> Result<Traits, String> {
        Ok(Traits {
            aggression: self.share()?,
            caution: self.share()?,
            loyalty: self.share()?,
            cunning: self.share()?,
        })
    }
    /// `-` means none.
    fn side(&mut self) -> Result<Option<Side>, String> {
        if self.peek() == Some("-") {
            self.next()?;
            return Ok(None);
        }
        self.pick(&SIDES).map(Some)
    }
    fn squad(&mut self) -> Result<Squad, String> {
        let mut squad = Squad {
            id: SquadId(self.num()?),
            side: self.pick(&SIDES)?,
            kind: self.pick(&KINDS)?,
            soldiers: self.num()?,
            condition: self.share()?,
            experience: self.num()?,
            officer: match self.next()? {
                "-" => None,
                id => Some(OfficerId(id.parse().map_err(|_| "bad officer")?)),
            },
            shaken: self.value()?,
            name: self.next()?.into(),
        };
        // Unit sizes may have been rebalanced since.
        squad.soldiers = squad.soldiers.min(squad.full_soldiers());
        Ok(squad)
    }
}
