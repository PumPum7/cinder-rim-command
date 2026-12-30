//! Keep one current dispatch per officer, even when the strip only shows two.
use super::*;
use sim::{EventKind, Reason, Stance};
use std::collections::HashMap;

fn phrase(key: &str) -> &str {
    include_str!("../../../../assets/text/log.txt")
        .lines()
        .filter(|s| !s.starts_with('#'))
        .filter_map(|s| s.split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
        .unwrap_or(key)
}

pub(super) fn decision(decision: sim::Decision) -> String {
    format!(
        "{} {}",
        phrase(&format!("{:?}", decision.stance)),
        phrase(&format!("{:?}", decision.reason))
    )
}

fn spoken(squad: &Squad, reason: Reason, tick: u32) -> Option<&'static str> {
    let t = squad.setup.officer.traits;
    let mut voice = "plain";
    let mut best = 0.;
    for (score, name) in [
        (t.loyalty, "dutiful"),
        (t.aggression, "bold"),
        (t.caution, "careful"),
        (t.cunning, "sly"),
    ] {
        if score >= 0.7 && score > best {
            best = score;
            voice = name;
        }
    }
    let section = format!("[reason.{reason:?}.{voice}]");
    let lines = include_str!("../../../../assets/text/voices.txt")
        .lines()
        .skip_while(|line| *line != section)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.is_empty() && !line.starts_with('#') && line.chars().count() <= 49);
    let count = lines.clone().count();
    lines
        .into_iter()
        .nth((tick as usize + squad.setup.id.0 as usize) % count.max(1))
}

struct Report {
    officer: Option<SquadId>,
    orbital: bool,
    body: String,
    summary: String,
    voice: Option<&'static str>,
    side: Side,
    priority_until: u32,
}

#[derive(Default)]
pub(super) struct Traffic {
    decisions: HashMap<SquadId, (Stance, Reason)>,
    activity: HashMap<SquadId, (&'static str, u32)>,
    rows: Vec<Report>,
    refresh_at: u32,
    pub expanded: bool,
}

#[derive(Component)]
pub(super) struct Row(usize);

pub(super) fn spawn(p: &mut ChildSpawnerCommands, count: usize) {
    p.spawn((
        Node {
            right: px(18),
            bottom: px(18),
            width: px(if count > 12 { 416 } else { 340 }),
            row_gap: px(if count > 16 { 2 } else { 4 }),
            ..panel()
        },
        BackgroundColor(NAVY),
        Hit::Panel,
        RelativeCursorPosition::default(),
    ))
    .with_children(|p| {
        p.spawn((
            control(Hit::Traffic),
            children![(
                label("OFFICER TRAFFIC   L Expand", 14., CYAN),
                Field::Traffic
            )],
        ));
        // One slot per officer plus the latest objective and orbital reports.
        for i in 0..count + 2 {
            p.spawn((label("", 14., INK), Row(i)));
        }
    });
}

pub(super) fn update(
    mut events: MessageReader<SimEvent>,
    session: Res<BattleSession>,
    mut hud: ResMut<Hud>,
    mut rows: Query<(&Row, &mut Text, &mut TextColor, &mut Node)>,
) {
    let log = &mut hud.log;
    let mut urgent = log.rows.is_empty();
    for SimEvent(event) in events.read() {
        let (officer, action) = match event.kind {
            EventKind::Decided { squad, decision } => {
                // The simulation also reports the forced retreat after Routed.
                if decision.reason == Reason::MoraleBroken
                    && session.battle.squad(squad).is_some_and(|s| s.routed)
                {
                    continue;
                }
                // Keep a disembarkation visible even if a new order follows it immediately.
                if log
                    .activity
                    .get(&squad)
                    .is_some_and(|(_, tick)| event.tick < tick + sim::TICKS_PER_SECOND)
                {
                    continue;
                }
                let key = (decision.stance, decision.reason);
                if log.decisions.insert(squad, key) == Some(key) {
                    continue;
                }
                (Some(squad), self::decision(decision))
            }
            EventKind::Settled(d) | EventKind::Concluded(d) => {
                let concluded = matches!(event.kind, EventKind::Concluded(_));
                let Some((squad, line)) = dispatch::report(&session.battle, d, concluded) else {
                    continue;
                };
                urgent = true;
                (Some(squad), line)
            }
            EventKind::Reinforced { squad, pos } => {
                urgent = true;
                let Some(s) = session.battle.squad(squad) else {
                    continue;
                };
                let order = if s.setup.side == Side::League {
                    "Ready for orders"
                } else {
                    "Enemy reinforcement"
                };
                (
                    Some(squad),
                    format!(
                        "{} landed{}. {order}",
                        formation_name(&session.battle, s),
                        near(&session.battle, pos)
                    ),
                )
            }
            EventKind::OrbitalImpact { pos, .. } => {
                urgent = true;
                (
                    None,
                    format!("Orbital strike hit{}", near(&session.battle, pos)),
                )
            }
            EventKind::Routed { squad } | EventKind::Rallied { squad } => {
                urgent = true;
                log.decisions.remove(&squad);
                let broken = matches!(event.kind, EventKind::Routed { .. });
                (
                    Some(squad),
                    phrase(if broken { "Routed" } else { "Rallied" }).to_owned(),
                )
            }
            EventKind::ObjectiveTaken { objective, .. } => {
                urgent = true;
                (
                    None,
                    format!("{} {:02}", phrase("ObjectiveTaken"), objective + 1),
                )
            }
            kind => {
                let (squad, key, card) = match kind {
                    EventKind::Healed { squad, .. } => (squad, "Healed", "CardHealed"),
                    EventKind::ShellLaunched { squad, .. } => {
                        (squad, "ShellLaunched", "CardShellLaunched")
                    }
                    EventKind::ShellLanded { squad, .. } => {
                        (squad, "ShellLanded", "CardShellLanded")
                    }
                    EventKind::Loaded { squad, .. } => (squad, "Loaded", "CardLoaded"),
                    EventKind::Unloaded { squad, .. } => (squad, "Unloaded", "CardUnloaded"),
                    _ => continue,
                };
                // Support heals in bursts. Extend the card without flooding the log.
                let prev = log.activity.insert(squad, (card, event.tick));
                if matches!(kind, EventKind::Healed { .. })
                    && prev.is_some_and(|(last, tick)| {
                        last == card && event.tick < tick + 2 * sim::TICKS_PER_SECOND
                    })
                {
                    continue;
                }
                urgent = true;
                (Some(squad), phrase(key).to_owned())
            }
        };
        let (side, name) = if let Some(squad) = officer.and_then(|id| session.battle.squad(id)) {
            (squad.setup.side, squad.setup.officer.name.as_str())
        } else if let EventKind::ObjectiveTaken { side, .. }
        | EventKind::OrbitalImpact { side, .. } = event.kind
        {
            (side, faction(side))
        } else {
            continue;
        };
        // A fresh AI stance or support event must not erase a decision in the same tick.
        let lasting = matches!(
            event.kind,
            EventKind::Settled(_)
                | EventKind::Concluded(_)
                | EventKind::Reinforced { .. }
                | EventKind::OrbitalImpact { .. }
        );
        let orbital = matches!(event.kind, EventKind::OrbitalImpact { .. });
        let same_source = |r: &Report| r.officer == officer && r.orbital == orbital;
        let mut index = 0;
        if !lasting {
            index = log.rows.partition_point(|r| r.priority_until > event.tick);
            if log.rows[..index].iter().any(same_source) {
                continue;
            }
        }
        log.rows.retain(|r| !same_source(r));
        let code = officer.map_or_else(String::new, |id| dispatch::code(&session.battle, id));
        let stop = if action.ends_with(['.', '!', '?']) {
            ""
        } else {
            "."
        };
        let body = format!(
            "{}   {code}   {name}\n{action}{stop}",
            clock(event.tick / sim::TICKS_PER_SECOND),
        );
        // One line per older dispatch keeps all 24 officers visible in expanded view.
        let source = if officer.is_some() { &code } else { name };
        let mut summary = format!("{source}  {action}{stop}");
        if summary.chars().count() > 43 {
            summary = format!("{}...", summary.chars().take(40).collect::<String>());
        }
        let voice = match event.kind {
            EventKind::Decided { squad, decision } => session
                .battle
                .squad(squad)
                .and_then(|s| spoken(s, decision.reason, event.tick)),
            _ => None,
        };
        log.rows.insert(
            index,
            Report {
                priority_until: if lasting {
                    event.tick + 4 * sim::TICKS_PER_SECOND
                } else {
                    0
                },
                officer,
                orbital,
                body,
                summary,
                voice,
                side,
            },
        );
    }
    let tick = session.battle.tick();
    if !urgent && tick < log.refresh_at {
        return;
    }
    log.refresh_at = tick + sim::TICKS_PER_SECOND * 2;
    for (Row(i), mut text, mut color, mut node) in &mut rows {
        if let Some(report) = log.rows.get(*i).filter(|_| *i < 2 || log.expanded) {
            node.display = Display::Flex;
            let count = session.battle.squads().len();
            let detailed = if count > 16 && log.expanded { 1 } else { 2 };
            let body = match report.voice {
                Some(line) if *i == 0 => format!("{}\n\"{line}\"", report.body),
                _ if *i >= detailed && count > 12 => report.summary.clone(),
                _ => report.body.clone(),
            };
            text.set_if_neq(Text::new(body));
            color.0 = tint(report.side);
        } else {
            node.display = Display::None;
        }
    }
}

impl Traffic {
    pub fn status(&self, squad: &Squad, battle: &sim::Battle) -> Option<&'static str> {
        if let Some(&(key, tick)) = self.activity.get(&squad.setup.id)
            && battle.tick() < tick + sim::TICKS_PER_SECOND * 2
        {
            return Some(phrase(key));
        }
        if squad.carrier.is_some() {
            return Some(phrase("CardPassenger"));
        }
        if squad.setup.kind == sim::UnitKind::Carrier
            && battle
                .squads()
                .iter()
                .any(|s| s.carrier == Some(squad.setup.id))
        {
            return Some(phrase("CardCarrying"));
        }
        None
    }

    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
        self.refresh_at = 0;
    }
}
