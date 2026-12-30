//! Group the same sighted dispatches as the rail, never the unfiltered campaign events.
use super::{Action, Desk, Page, chart::*, dispatch::wrap};
use bevy::prelude::*;
use campaign::CampaignEvent;
use sim::Side::{League, Synod};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Category {
    Territory,
    Combat,
    Command,
    Logistics,
    Movement,
    Opening,
}

impl Category {
    pub fn of(event: &CampaignEvent) -> Self {
        use CampaignEvent::*;
        match event {
            TurnStarted { .. } => Self::Opening,
            WorldTaken { .. } | WorldOccupied { .. } | CapitalFallen { .. } | Ended(_) => {
                Self::Territory
            }
            BattleEnded { .. } | BattleJoined { .. } | FleetLost { .. } | SquadLost { .. } => {
                Self::Combat
            }
            FleetMoved { .. } | PatrolResponded { .. } | FleetRetreated { .. } => Self::Movement,
            ProjectCompleted { .. }
            | SquadRaised { .. }
            | FleetStarving { .. }
            | SuppliesTaken { .. }
            | FleetStalled { .. }
            | SquadDisbanded { .. } => Self::Logistics,
            _ => Self::Command,
        }
    }

    fn label(self) -> (&'static str, Color) {
        match self {
            Self::Territory => ("FRONT", SYNOD),
            Self::Combat => ("ACTION", SYNOD),
            Self::Command => ("STAFF", LEAGUE),
            Self::Logistics => ("SUPPLY", LEAGUE),
            Self::Movement => ("COURSE", QUIET),
            Self::Opening => ("ORDERS", QUIET),
        }
    }
}

struct Bulletin {
    turn: u32,
    news: Vec<(Category, String)>,
}

pub(super) struct Chronicle {
    pub turn: u32,
    issues: Vec<Bulletin>,
}

impl Chronicle {
    pub fn new(turn: u32) -> Self {
        Self {
            turn,
            issues: vec![],
        }
    }

    pub fn record(&mut self, turn: u32, kind: Category, line: &str) {
        self.turn = turn;
        if kind == Category::Opening {
            return;
        }
        if self.issues.last().is_none_or(|b| b.turn != turn) {
            self.issues.push(Bulletin { turn, news: vec![] });
        }
        let news = &mut self.issues.last_mut().unwrap().news;
        let index = news.partition_point(|(k, _)| *k <= kind);
        news.insert(index, (kind, line.to_owned()));
    }
}

fn button(x: f32, y: f32, w: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(w, 36.))
}

pub(super) fn draw(c: &mut Chart, d: &Desk, page: usize) {
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1120., 640.)), NAVY);
    c.ink.line(vec2(-560., 320.), vec2(560., 320.), 3., LEAGUE);
    let issues = &d.chronicle.issues;
    let issue = issues.iter().rev().nth(page);
    let turn = issue.map_or(d.game.turn(), |b| b.turn);
    c.label(
        vec2(-522., 280.),
        15.,
        LEAGUE,
        "TIDAL LEAGUE    /    OPERATIONS DESK",
    );
    c.label(
        vec2(-522., 228.),
        34.,
        WHITE,
        format!("Turn {turn:02} dispatches"),
    );
    if page + 1 < issues.len() {
        c.button(
            button(-58., 228., 102.),
            Action::Page(Page::Chronicle(page + 1)),
            "Earlier",
            false,
        );
    }
    if page > 0 {
        c.button(
            button(55., 228., 102.),
            Action::Page(Page::Chronicle(page - 1)),
            "Later",
            false,
        );
    }
    c.ink.line(vec2(-522., 185.), vec2(106., 185.), 2., BLUE);
    if let Some(b) = issue {
        let mut y = 154.;
        let mut shown = 0;
        for (kind, line) in &b.news {
            let lines = wrap(line, 54);
            let height = lines.len() as f32 * 21. + 13.;
            if y - height < -203. {
                break;
            }
            let (label, color) = kind.label();
            c.label(vec2(-522., y), 14., color, label);
            for text in lines {
                c.label(vec2(-425., y), 16., WHITE, text);
                y -= 21.;
            }
            y -= 13.;
            shown += 1;
        }
        if shown < b.news.len() {
            c.label(
                vec2(-522., -210.),
                15.,
                QUIET,
                format!("{} more in the full log", b.news.len() - shown),
            );
        }
    } else {
        c.label(
            vec2(-522., 143.),
            18.,
            WHITE,
            "No new dispatches this session.",
        );
        c.label(
            vec2(-522., 106.),
            16.,
            QUIET,
            "Issue orders or end the turn to receive field reports.",
        );
    }
    c.label(
        vec2(-522., -271.),
        14.,
        QUIET,
        "Reports since campaign start or last load",
    );
    c.button(
        button(28., -271., 156.),
        Action::Page(Page::Log(0)),
        "Full log",
        false,
    );
    c.ink.line(vec2(143., 287.), vec2(143., -289.), 2., BLUE);
    c.label(
        vec2(180., 280.),
        15.,
        LEAGUE,
        format!("CURRENT POSITION    /    TURN {:02}", d.game.turn()),
    );
    let worlds = d.game.worlds();
    let ours = worlds.iter().filter(|w| w.owner == Some(League)).count();
    let theirs = worlds.iter().filter(|w| w.owner == Some(Synod)).count();
    c.label(
        vec2(180., 233.),
        20.,
        WHITE,
        format!("{ours} League     /     {theirs} Synod"),
    );
    for i in 0..worlds.len() {
        let color = if i < ours {
            LEAGUE
        } else if i >= worlds.len() - theirs {
            SYNOD
        } else {
            BLUE
        };
        let p = vec2(180. + 12. * i as f32, 195.);
        c.ink.line(p, p + Vec2::X * 9., 12., color);
    }
    let network = d.game.supply_network(League);
    let mut alerts = Vec::new();
    for w in worlds.iter().filter(|w| w.owner == Some(League)) {
        let status = if w.occupation.is_some() {
            "Blockade"
        } else if !network[w.id.0 as usize] {
            "Cut off"
        } else if w.resisting() {
            "Resistance"
        } else if w.damage >= 2 || w.wrecked > 0 {
            "Damage"
        } else {
            continue;
        };
        alerts.push((w, status));
    }
    c.label(
        vec2(180., 151.),
        14.,
        QUIET,
        format!("WORLDS AT RISK    /    {}", alerts.len()),
    );
    if alerts.is_empty() {
        c.label(vec2(180., 109.), 17., WHITE, "No major disruptions.");
    }
    for (i, (w, risk)) in alerts.iter().take(3).enumerate() {
        let y = 110. - i as f32 * 43.;
        c.button(button(280., y, 200.), Action::World(w.id), &w.name, false);
        c.label(vec2(395., y), 15., SYNOD, *risk);
    }
    c.label(
        vec2(180., -30.),
        14.,
        SYNOD,
        format!("SYNOD DOCTRINE    /    {:?}", d.game.difficulty()),
    );
    c.label(vec2(180., -69.), 24., WHITE, d.game.doctrine(Synod));
    for (i, line) in wrap(d.game.doctrine_hint(Synod), 36).iter().enumerate() {
        c.label(vec2(180., -104. - 21. * i as f32), 16., QUIET, line);
    }
    c.button(
        button(350., -217., 340.),
        Action::Page(Page::Memorial(0)),
        "Honour roll",
        false,
    );
    c.button(
        button(350., -271., 340.),
        Action::Page(Page::Inspect),
        "Back to chart  /  Esc",
        true,
    );
}
