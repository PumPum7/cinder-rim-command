//! One turn of contextual help. No campaign commands or changes to the save slot.
use super::{Action, Desk, Page, chart::*};
use bevy::prelude::*;
use campaign::{Phase, WorldId, rules};
use sim::{Side::League, UnitKind};

pub(super) const HEIGHT: f32 = 76.;
pub(super) const GOLD: Color = Color::srgb_u8(255, 218, 112);
const BORDER: WorldId = WorldId(7); // Tessel Reach, the opening dispatch's destination.

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tour {
    Off,
    Course,
    Muster,
    Embassy,
    Commit,
    Review,
}

pub(super) struct Tip {
    step: u8,
    title: &'static str,
    detail: String,
    pub focus: Option<Action>,
}

impl Tour {
    fn number(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Course => 1,
            Self::Muster => 2,
            Self::Embassy => 3,
            Self::Commit => 4,
            Self::Review => 5,
        }
    }

    pub fn skip(self) -> Self {
        match self {
            Self::Course => Self::Muster,
            Self::Muster => Self::Embassy,
            Self::Embassy => Self::Commit,
            _ => Self::Off,
        }
    }

    pub fn navigate(self, from: Page, to: Page) -> Self {
        match (self, from, to) {
            (Self::Embassy, Page::Embassy(_), Page::Inspect) => Self::Commit,
            (Self::Review, _, Page::Quarters | Page::Brief) => Self::Off,
            _ => self,
        }
    }

    pub fn on_chart(self, page: Page) -> bool {
        self != Self::Off && matches!(page, Page::Inspect | Page::Intel)
    }

    pub fn tip(self, d: &Desk) -> Option<Tip> {
        if !self.on_chart(d.page) {
            return None;
        }
        let (title, detail, focus) = match self {
            _ if d.targeting && self != Self::Course => (
                "Fleet orders",
                "Pick a world or press Esc to cancel the move.".into(),
                None,
            ),
            Self::Off => return None,
            Self::Course => course(d),
            Self::Muster => muster(d),
            Self::Embassy => (
                "Meet the independent powers",
                "Open Embassy. Compare offers without signing.".into(),
                Some(Action::Page(Page::Embassy(0))),
            ),
            Self::Commit => (
                "Send your orders",
                format!(
                    "End turn moves both sides one lane. Income {:+} after upkeep.",
                    d.game.output(League) as i32 + d.game.treaty_income(League)
                        - d.game.upkeep(League) as i32
                ),
                Some(Action::Advance),
            ),
            Self::Review if d.progress < 1. => (
                "Fleets in transit",
                "Watch the ships move. Only nearby enemy fleets are visible.".into(),
                None,
            ),
            Self::Review if d.game.phase() == Phase::Battles => (
                "First contact",
                "Open Briefing. Fighting or delegating both risk real troops.".into(),
                Some(Action::Page(Page::Brief)),
            ),
            Self::Review if d.page == Page::Intel => {
                let detail = d
                    .moves
                    .iter()
                    .find_map(|&(id, _, to)| {
                        let f = d.game.fleet(id).filter(|f| f.side == League)?;
                        Some(format!("{} reached {}. Inspect chart.", f.name, d.name(to)))
                    })
                    .unwrap_or_else(|| "Review sightings, then choose Inspect chart.".into());
                (
                    "Read the movement report",
                    detail,
                    Some(Action::Page(Page::Inspect)),
                )
            }
            Self::Review => (
                "You have command",
                "Check HQ for priorities. Use Save to keep your progress.".into(),
                Some(Action::Page(Page::Quarters)),
            ),
        };
        Some(Tip {
            step: self.number(),
            title,
            detail,
            focus,
        })
    }
}

type Prompt = (&'static str, String, Option<Action>);

fn course(d: &Desk) -> Prompt {
    let Some(f) = d
        .fleet
        .and_then(|id| d.game.fleet(id))
        .filter(|f| f.side == League)
    else {
        return (
            "Choose a League fleet",
            "Click the highlighted teal ship beside a world.".into(),
            d.game
                .fleets()
                .iter()
                .find(|f| f.side == League)
                .map(|f| Action::Fleet(f.id)),
        );
    };
    if !d.targeting {
        return (
            "Guard the border",
            format!("{} selected. Click Move.", f.name),
            Some(Action::Target),
        );
    }
    let network = d.game.supply_network(League);
    let friendly = |&id: &WorldId| {
        id != f.at
            && d.game.world(id).is_some_and(|w| w.owner == Some(League))
            && network[id.0 as usize]
    };
    let to = std::iter::once(BORDER)
        .chain(d.game.neighbours(f.at))
        .find(friendly);
    let detail = match to {
        Some(id) => format!("Click {}. Solid rings show supplied worlds.", d.name(id)),
        None => "Click a world. Fleets draw supply up to one lane away.".to_owned(),
    };
    ("Pick a destination", detail, to.map(Action::World))
}

fn muster(d: &Desk) -> Prompt {
    let yard = d
        .game
        .worlds()
        .iter()
        .filter(|w| {
            w.owner == Some(League)
                && w.yard_works()
                && w.building.len() < rules::MAX_BUILDS
                && w.building.len() + w.garrison.len() < rules::MAX_GARRISON
        })
        .min_by_key(|w| w.id != d.at);
    let Some(yard) = yard else {
        return (
            "All yards busy or offline",
            "Skip this step. Squads can only train at a free yard.".into(),
            None,
        );
    };
    if d.fleet.is_some() || d.at != yard.id {
        let detail = if d.at == yard.id {
            "Click Inspect world to see the local muster yard.".into()
        } else {
            format!("Click {} to see its muster yard.", yard.name)
        };
        return ("Find a muster yard", detail, Some(Action::World(yard.id)));
    }
    let (price, _) = rules::build_cost(League, UnitKind::Line);
    let funds = d.game.materiel(League);
    if funds < price {
        return (
            "Save your materiel",
            format!("Line costs {price}. You have {funds}. Skip for now."),
            None,
        );
    }
    (
        "Reinforce the garrison?",
        format!("Line costs {price} and stays here. Or save for upkeep."),
        Some(Action::Raise(UnitKind::Line)),
    )
}

impl Tip {
    pub fn draw(&self, c: &mut Chart) {
        let area = c.chart_area();
        let base = vec2(area.min.x, area.max.y - HEIGHT);
        c.rect(Rect::from_corners(base, area.max), NAVY);
        c.ink.line(base, base + Vec2::X * area.width(), 2., BLUE);
        let at = |x, y| base + vec2(x, y);
        c.label(at(21., 50.), 15., GOLD, format!("GUIDE  {}/5", self.step));
        for n in 0..5 {
            let p = at(21. + n as f32 * 19., 25.);
            c.ink.line(
                p,
                p + Vec2::X * 15.,
                4.,
                if n < self.step { GOLD } else { BLUE },
            );
        }
        c.label(at(135., 51.), 19., WHITE, self.title);
        let mut right = area.max.x - 12.;
        let mut button = |c: &mut Chart, action, label, width| {
            let pos = vec2(right - width * 0.5, base.y + HEIGHT * 0.5);
            c.button(
                Rect::from_center_size(pos, vec2(width, 32.)),
                action,
                label,
                false,
            );
            right -= width + 8.;
        };
        button(
            c,
            Action::EndGuide,
            if self.step == 5 { "Done" } else { "End guide" },
            106.,
        );
        if self.step <= 3 {
            let save = matches!(self.focus, Some(Action::Raise(_)));
            button(
                c,
                Action::SkipStep,
                if save { "Keep funds" } else { "Skip step" },
                116.,
            );
        }
        if c.zoom != 1. || c.shift != Vec2::ZERO {
            button(c, Action::Recenter, "Reset", 74.);
        }
        let width = right - base.x - 135.;
        let font = (width / (self.detail.chars().count() as f32 * 0.61)).min(15.);
        c.label(at(135., 24.), font, QUIET, &self.detail);
    }
}
