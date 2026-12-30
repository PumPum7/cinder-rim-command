use super::{Desk, Page, verdict};
use campaign::{CampaignEvent::*, Phase, Site};
use sim::Side;

const CAMPAIGN: &str = include_str!("../../../../assets/text/campaign.txt");
const OFFICERS: &str = include_str!("../../../../assets/text/officers.txt");

pub(super) fn voice(source: &'static str, key: &str) -> Option<&'static str> {
    let section = format!("[{key}]");
    source
        .lines()
        .skip_while(|line| *line != section)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find(|line| !line.is_empty() && !line.starts_with('#'))
}

pub(super) fn slug(s: &str) -> String {
    s.to_lowercase().replace(' ', "_")
}

pub(super) const FIRST_ORDER: &str = "the border. Then click End turn.";

pub(super) fn opening(guided: bool) -> Vec<String> {
    let mut log = wrap(
        voice(CAMPAIGN, "campaign.intro.league").unwrap_or("League campaign"),
        33,
    );
    log.extend(if guided {
        [
            format!("Control {} worlds, hold", campaign::rules::DOMINION),
            format!(
                "Hearthseat for {} turns or",
                campaign::rules::CAPITAL_HOLD_TURNS
            ),
            "win peace through the Embassy.".to_owned(),
        ]
    } else {
        [
            format!("Hold Hearthseat or {} worlds.", campaign::rules::DOMINION),
            "Right-click Tessel Reach to guard".into(),
            FIRST_ORDER.into(),
        ]
    });
    log
}

impl Desk {
    pub fn report(&mut self, text: impl Into<String>) {
        self.last_report = text.into();
        self.log.extend(wrap(&self.last_report, 33));
    }

    pub fn collect(&mut self) {
        use Side::League;
        self.page = Page::Inspect;
        self.targeting = false;
        self.moves.clear();
        self.progress = 1.;
        self.brief = Default::default();
        let mut events = self.game.drain_events().into_iter().peekable();
        let mut turn = self.chronicle.turn;
        while let Some(event) = events.next() {
            if let TurnStarted { turn: next } = event {
                turn = next;
            }
            let officer = |id| {
                self.game
                    .officer(id)
                    .filter(|o| o.side == League)
                    .map(|o| o.name.as_str())
            };
            let fleet = |id| {
                self.game
                    .fleet(id)
                    .filter(|f| f.side == League || self.game.sees(League, f.at))
                    .map(|f| f.name.as_str())
            };
            let site = |s| match s {
                Site::World(w) => self.name(w).to_owned(),
                Site::Lane { from, to } => format!("{} / {}", self.name(from), self.name(to)),
            };
            let category = super::chronicle::Category::of(&event);
            let line = match event {
                Bulletin { side: League, text } => text,
                TurnStarted { turn } => format!("Turn {turn:02}   /   Orders open"),
                FleetMoved {
                    fleet: id,
                    from,
                    to,
                }
                | PatrolResponded {
                    fleet: id,
                    from,
                    to,
                } => {
                    let Some(name) = fleet(id) else { continue };
                    let line = format!("{name} to {}", self.name(to));
                    self.moves.push((id, from, to));
                    line
                }
                BattleJoined { site: s, .. } => format!("Contact: {}", site(s)),
                BattleEnded {
                    site: s, winner, ..
                } => format!("{}: {}", site(s), verdict(winner)),
                WorldOccupied {
                    world,
                    by,
                    turns_left,
                } => format!("{} falls to {by:?} in {turns_left}t", self.name(world)),
                WorldTaken {
                    world, by: League, ..
                } => {
                    let name = self.name(world);
                    voice(CAMPAIGN, &format!("world_taken.{}", slug(name)))
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("League took {name}"))
                }
                WorldTaken { world, by, .. } => format!("{by:?} took {}", self.name(world)),
                FleetRetreated {
                    fleet: id,
                    from,
                    to,
                } => {
                    let Some(name) = fleet(id) else { continue };
                    let line = format!("{name} withdrew to {}", self.name(to));
                    self.moves.push((id, from, to));
                    line
                }
                ProjectCompleted {
                    side: League,
                    world,
                    project,
                } => {
                    let action = match project {
                        campaign::Project::Fortify => "Fortified",
                        campaign::Project::Rebuild => "Rebuilt",
                    };
                    format!("{action} {}", self.name(world))
                }
                FleetLost { side: League, name } => format!("Fleet lost: {name}"),
                FleetStarving { fleet: id } => {
                    let Some(name) = fleet(id) else { continue };
                    format!("{name} out of supply")
                }
                SquadDisbanded { side: League, name } => format!("Disbanded: {name}"),
                WalkerRerouted {
                    battle,
                    side: League,
                    name,
                    from,
                    to,
                    fleet,
                    ..
                } => {
                    let berth = match fleet {
                        None => "garrison",
                        Some(id) => self
                            .game
                            .fleet(id)
                            .filter(|f| f.side == League)
                            .map_or("League fleet", |f| f.name.as_str()),
                    };
                    let line = format!(
                        "Walker {name} recovered from {}. Rerouted to {} / {berth}.",
                        self.name(from),
                        self.name(to)
                    );
                    self.brief.evacuation = Some((battle, line.clone()));
                    line
                }
                WalkerUnberthed {
                    battle,
                    side: League,
                    name,
                    from,
                    ..
                } => {
                    // The campaign also reports this same hull as a generic squad loss.
                    events.next_if(
                        |e| matches!(e, SquadLost { side: League, name: lost } if lost == &name),
                    );
                    let line = format!(
                        "Walker {name} lost after recovery at {}. No safe berth.",
                        self.name(from)
                    );
                    self.brief.evacuation = Some((battle, line.clone()));
                    line
                }
                SquadLost { side: League, name } => format!("Lost: {name}"),
                SquadRaised { world, .. }
                    if self
                        .game
                        .world(world)
                        .is_some_and(|w| w.owner == Some(League)) =>
                {
                    format!("{} raised a squad", self.name(world))
                }
                OfficerWounded { officer: id }
                | OfficerCaptured { officer: id }
                | OfficerKilled { officer: id }
                | OfficerReturned { officer: id }
                | OfficerCommissioned { officer: id } => {
                    let fate = match event {
                        OfficerWounded { .. } => "wounded",
                        OfficerCaptured { .. } => "captured",
                        OfficerKilled { .. } => "killed",
                        OfficerReturned { .. } => "back on duty",
                        _ => "commissioned",
                    };
                    if matches!(
                        event,
                        OfficerKilled { .. } | OfficerCaptured { .. } | OfficerWounded { .. }
                    ) && let Some(o) = self.game.officer(id)
                    {
                        self.brief.losses.push((o.side, o.name.clone(), fate));
                    }
                    let Some(name) = officer(id) else { continue };
                    if matches!(event, OfficerKilled { .. }) {
                        voice(OFFICERS, &format!("officer_killed.{}", slug(name)))
                            .or_else(|| voice(OFFICERS, "officer_killed.league"))
                            .unwrap_or("{officer} was killed.")
                            .replace("{officer}", name)
                    } else {
                        format!("{name} {fate}")
                    }
                }
                DecisionSettled {
                    side: League,
                    situation,
                    choice,
                    alone,
                    result,
                } => {
                    let who = if alone { "Officers" } else { "Orders" };
                    let option = self.decision_line(situation, &format!("option.{}", choice.id()));
                    let mut line = format!("{who}: {option}.");
                    // The quartermaster may have fed either fleet; the option names the right one.
                    if !result.is_empty() && result != "settled" {
                        line.push(' ');
                        line.push_str(&self.decision_line(situation, result));
                    }
                    line
                }
                OfficerPromoted { officer: id, rank } => {
                    let Some(name) = officer(id) else { continue };
                    format!("{name} promoted to rank {rank}")
                }
                OfficerMarked { officer: id, mark } => {
                    let Some(name) = officer(id) else { continue };
                    let title = crate::ui::dispatch::variant(&format!("mark.{}", mark.id()), 0)
                        .unwrap_or(mark.id());
                    format!("{name}: {title}")
                }
                OfficerTurned {
                    officer: id,
                    from: League,
                } => {
                    let Some(o) = self.game.officer(id) else {
                        continue;
                    };
                    format!("{} joined the Synod", o.name)
                }
                OfficerVanished { officer: id } => {
                    let Some(name) = officer(id) else { continue };
                    format!("{name} disappeared in captivity")
                }
                SuppliesTaken {
                    side: League,
                    amount,
                } => format!("Recovered {amount} materiel"),
                FleetStalled { fleet: id } => {
                    let Some(name) = fleet(id) else { continue };
                    format!("{name} cannot move next turn")
                }
                PrisonersExchanged { .. } => "Prisoners exchanged".into(),
                CapitalFallen { side, turns_left } => {
                    format!("{side:?} capital lost: {turns_left} turns left")
                }
                Ended(outcome) => {
                    use campaign::EndCause;
                    let reason = match outcome.cause {
                        EndCause::ArmyDestroyed => "army_destroyed",
                        EndCause::CapitalHeld => "capital_held.league",
                        EndCause::Exhaustion => "exhaustion",
                        EndCause::Dominion => "dominion",
                        EndCause::Concord => "concord",
                    };
                    let key = match outcome.winner {
                        Some(League) => format!("victory_{reason}"),
                        Some(Side::Synod) => format!("defeat_{reason}"),
                        None => "stalemate".into(),
                    };
                    voice(CAMPAIGN, &key)
                        .unwrap_or_else(|| verdict(outcome.winner))
                        .into()
                }
                _ => continue,
            };
            self.chronicle.record(turn, category, &line);
            self.report(line);
        }
        if !self.moves.is_empty() {
            self.progress = 0.;
            self.page = Page::Intel;
        }
        if let Some(b) = self.game.pending_battles().first() {
            self.at = match b.site {
                Site::World(w) => w,
                Site::Lane { to, .. } => to,
            };
            self.fleet = None;
            self.report(self.game.battle_name(b.site));
            self.brief.prepare(&self.game);
        } else if let Some(f) = self
            .fleet
            .and_then(|id| self.game.fleet(id))
            .filter(|f| f.side == League || self.game.sees(League, f.at))
        {
            self.at = f.at;
        } else {
            self.fleet = None;
        }
        if matches!(self.game.phase(), Phase::Over(_)) {
            self.progress = 1.;
            self.page = Page::Final;
        }
    }
}

/// The rail has a fixed width across window sizes. Preserve long dispatches in
/// the paged log even when only their last lines fit on the chart.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.len() + 1 + word.len() > width {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}
