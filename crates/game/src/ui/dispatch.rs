//! Bind the writer's decision sections to the people and targets on this field.
use super::*;
use sim::{Battle, Cost, PendingDecision, PrizeKind, SettledBy, SettledDecision, Situation};

pub(crate) fn variant(key: &str, index: usize) -> Option<&'static str> {
    let header = format!("[{key}]");
    let lines = include_str!("../../../../assets/text/decisions.txt")
        .lines()
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let count = lines.clone().count();
    lines.into_iter().nth(index % count.max(1))
}

fn officer(battle: &Battle, id: SquadId) -> &str {
    battle
        .squad(id)
        .map_or("Officer", |s| s.setup.officer.name.as_str())
}

pub(super) fn code(battle: &Battle, id: SquadId) -> String {
    let Some(squad) = battle.squad(id) else {
        return "Squad".into();
    };
    let side = squad.setup.side;
    let index = battle
        .squads()
        .iter()
        .filter(|s| s.setup.side == side)
        .take_while(|s| s.setup.id != id)
        .count()
        + 1;
    let letter = if side == Side::League { 'L' } else { 'S' };
    format!("{letter}{index}")
}

// Give the player the roster and field codes while the modal hides the tags.
pub(super) fn participants(battle: &Battle, d: &PendingDecision) -> Option<String> {
    let name = |id| format!("{}  {}", code(battle, id), officer(battle, id));
    match d.situation {
        Situation::DangerClose => Some(format!(
            "Target  {}    /    In the line of fire  {}",
            code(battle, d.other?),
            name(d.ally?)
        )),
        Situation::FallenMachine => {
            let guard = d
                .options
                .iter()
                .find(|o| o.choice == sim::Choice::B)?
                .squad
                .or(d.ally)?;
            Some(format!("Recovery guard  {}", name(guard)))
        }
        _ => None,
    }
}

pub(super) fn cost(battle: &Battle, situation: Situation, cost: Cost) -> String {
    let name = |id| code(battle, id);
    match cost {
        Cost::LikelyLost(id) if situation == Situation::FallenMachine => {
            format!("{} lost", name(id))
        }
        Cost::LikelyLost(id) => format!("{} likely lost", name(id)),
        Cost::Exposed(id) => format!("{} exposed", name(id)),
        Cost::Captured(id) => format!("{} captured", name(id)),
        Cost::Busy { squad, seconds } => format!("{} committed for {seconds:.0}s", name(squad)),
        Cost::Damage { squad, share } => {
            format!("{} loses ~{:.0}% health", name(squad), share * 100.)
        }
        Cost::Morale { side, loss } => format!("{} morale -{:.0}%", faction(side), loss * 100.),
    }
}

pub(super) struct Dispatch<'a> {
    pub battle: &'a Battle,
    pub squad: SquadId,
    pub ally: Option<SquadId>,
    pub prize: Option<PrizeKind>,
    pub situation: sim::Situation,
}

impl Dispatch<'_> {
    fn render(&self, key: &str) -> Option<String> {
        let source = variant(key, self.battle.tick() as usize + self.squad.0 as usize)?;
        let target = match self.prize {
            Some(PrizeKind::CommandPost) => 0,
            Some(PrizeKind::FuelStore) => 1,
            Some(PrizeKind::WalkerCore) => 2,
            None => 0,
        };
        let squad = code(self.battle, self.squad);
        Some(
            source
                .replace("{officer}", officer(self.battle, self.squad))
                .replace("{squad}", &squad)
                .replace("{walker}", &squad)
                .replace(
                    "{ally}",
                    self.ally.map_or("Relief", |id| officer(self.battle, id)),
                )
                .replace("{enemy}", "the Synod")
                .replace(
                    "{target}",
                    variant("decision.prize.target", target).unwrap_or("the prize"),
                ),
        )
    }

    pub fn line(&self, suffix: &str) -> String {
        self.render(&format!("decision.{}.{suffix}", self.situation.id()))
            .unwrap_or_else(|| suffix.to_owned())
    }
}

pub(super) fn report(
    battle: &Battle,
    d: SettledDecision,
    concluded: bool,
) -> Option<(SquadId, String)> {
    if d.side != Side::League {
        return None;
    }
    let volunteer = d.situation == sim::Situation::Rearguard && d.choice == sim::Choice::C;
    let squad = if volunteer {
        d.acting.unwrap_or(d.squad)
    } else {
        d.squad
    };
    let dispatch = Dispatch {
        battle,
        squad,
        ally: d.ally,
        prize: d.prize,
        situation: d.situation,
    };
    let line = if concluded {
        let result = dispatch.render(&d.result_key());
        match (d.situation, d.choice) {
            (Situation::DangerClose, sim::Choice::A) => {
                // The result arrives with Settled and replaces it in this officer's row.
                let who = if d.by == SettledBy::Player {
                    "Your order"
                } else {
                    "Officer's call"
                };
                format!("{who}: Fire on {}. {}", code(battle, d.other?), result?)
            }
            _ => result?,
        }
    } else if volunteer && d.acting.is_some() {
        dispatch.line("result.c.volunteer")
    } else {
        let choice = d.choice.id();
        let option = || dispatch.line(&format!("option.{choice}"));
        if d.by == SettledBy::Player {
            format!("Your order: {}", option())
        } else {
            dispatch
                .render(&format!("decision.{}.settled.{choice}", d.situation.id()))
                .unwrap_or_else(|| format!("Officer's call: {}", option()))
        }
    };
    Some((squad, line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Choice, Outcome};

    #[test]
    fn danger_close_reports_the_enemy_target_and_friendly_casualties() {
        let battle = Battle::new(sim::data::scenario("mirror").unwrap(), 1);
        let ally = SquadId(1);
        let d = SettledDecision {
            id: 1,
            tick: 0,
            situation: Situation::DangerClose,
            side: Side::League,
            squad: SquadId(4),
            other: Some(SquadId(102)),
            ally: Some(ally),
            prize: None,
            prefers: Choice::B,
            choice: Choice::A,
            by: SettledBy::Player,
            acting: Some(SquadId(4)),
            outcome: Some(Outcome::Done),
        };
        let (_, line) = report(&battle, d, true).unwrap();
        assert!(line.contains("S3") && line.contains(officer(&battle, ally)));
        let cost = cost(
            &battle,
            d.situation,
            Cost::Damage {
                squad: ally,
                share: 0.33,
            },
        );
        assert!(cost.contains("L2") && cost.contains("33%"));
    }

    #[test]
    fn recovery_reports_both_outcomes_against_the_walker_not_the_guard() {
        let battle = Battle::new(sim::data::scenario("mirror").unwrap(), 1);
        let walker = SquadId(5);
        let mut d = SettledDecision {
            id: 1,
            tick: 0,
            situation: Situation::FallenMachine,
            side: Side::League,
            squad: walker,
            other: None,
            ally: Some(SquadId(1)),
            prize: None,
            prefers: Choice::B,
            choice: Choice::B,
            by: SettledBy::Officer,
            acting: Some(walker),
            outcome: Some(Outcome::Saved),
        };
        let saved = report(&battle, d, true).unwrap();
        d.outcome = Some(Outcome::Failed);
        let failed = report(&battle, d, true).unwrap();
        assert_ne!(saved, failed);
        for (squad, line) in [saved, failed] {
            assert_eq!(squad, walker);
            assert!(line.contains("L6"));
        }
    }
}
