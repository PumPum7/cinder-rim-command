//! Optional questions on the orders desk. The campaign owns validity and defaults.
use super::{Action, Desk, Page, chart::*, dispatch::wrap};
use crate::ui::dispatch::variant;
use bevy::prelude::*;
use campaign::{
    CampaignSituation::{self, *},
    Choice, Site,
};

impl Desk {
    pub fn decision_line(&self, issue: CampaignSituation, suffix: &str) -> String {
        let key = format!("decision.{}.{suffix}", issue.kind().id());
        let text = variant(&key, 0)
            .unwrap_or(suffix)
            .replace("{enemy}", "The Synod");
        let officer_name = |id| self.game.officer(id).map_or("the officer", |o| &o.name);
        let fleet_name = |id| self.game.fleet(id).map_or("the fleet", |f| &f.name);
        let place = |site| match site {
            Site::World(w) => self.name(w).to_owned(),
            Site::Lane { from, to } => format!("the {} / {} lane", self.name(from), self.name(to)),
        };
        match issue {
            Exchange { officer, .. } => text.replace("{officer}", officer_name(officer)),
            ShortRations { fleet, other } => text
                .replace("{fleet}", fleet_name(fleet))
                .replace("{other}", fleet_name(other)),
            HoldOrBurn { world, .. } => text.replace("{world}", self.name(world)),
            TwoCommanders {
                officer,
                other,
                site,
            } => text
                .replace("{officer}", officer_name(officer))
                .replace("{other}", officer_name(other))
                .replace("{world}", &place(site)),
            Disobedience { officer, site, .. } => text
                .replace("{officer}", officer_name(officer))
                .replace("{what}", &format!("a decisive action at {}", place(site))),
        }
    }
}

pub(super) fn draw(c: &mut Chart, d: &Desk, index: usize) {
    let game = &d.game;
    let open = game.dilemmas();
    let question = open[index];
    let issue = question.situation;
    let line = |suffix: &str| d.decision_line(issue, suffix);
    let option = |choice: Choice| line(&format!("option.{}", choice.id()));
    let prev = |i| Action::Page(Page::Decisions(i));
    let button = |x, y, width| Rect::from_center_size(vec2(x, y), vec2(width, 42.));
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1060., 632.)), NAVY);
    c.ink.line(vec2(-530., 315.), vec2(530., 315.), 3., LEAGUE);
    c.label(
        vec2(-490., 270.),
        16.,
        LEAGUE,
        format!("OPTIONAL DECISION   /   {} OF {}", index + 1, open.len()),
    );
    c.label(vec2(-490., 221.), 29., WHITE, line("title"));
    if index > 0 {
        c.button(button(249., 257., 144.), prev(index - 1), "Previous", false);
    }
    if index + 1 < open.len() {
        c.button(button(418., 257., 144.), prev(index + 1), "Next", false);
    }
    let subject = match issue {
        Exchange { officer, .. } => Some((officer, "_captured")),
        TwoCommanders { officer, .. } | Disobedience { officer, .. } => Some((officer, "")),
        _ => None,
    };
    let mut top = 146.;
    if let Some((id, suffix)) = subject
        && let Some(o) = game.officer(id)
        && c.illustrated(&o.name)
    {
        c.poster(&o.name, suffix, vec2(-437., 108.), 125., LEAGUE);
        top = 14.;
    } else if let HoldOrBurn { world, .. } = issue {
        c.ink.world(vec2(-414., 108.), 51., world);
        top = 14.;
    }
    let brief = match issue {
        Disobedience { worked: true, .. } => "brief.worked",
        Disobedience { .. } => "brief.failed",
        _ => "brief",
    };
    for (i, text) in wrap(&line(brief), 35).into_iter().enumerate() {
        c.label(vec2(-490., top - 22. * i as f32), 16., WHITE, text);
    }
    for (i, choice) in game.choices(question.id).into_iter().enumerate() {
        let y = 150. - i as f32 * 112.;
        let cost = match (issue, choice) {
            (
                Exchange {
                    prisoner: Some(id), ..
                },
                Choice::A,
            ) => format!(
                "Release {} to bring our officer home.",
                game.officer(id).map_or("their officer", |o| &o.name)
            ),
            (Exchange { price, .. }, Choice::B) => format!(
                "Pay the Synod {price} materiel to bring our officer home. We have {}.",
                game.materiel(sim::Side::League)
            ),
            (
                HoldOrBurn {
                    relief: Some(id), ..
                },
                Choice::C,
            ) => format!(
                "Send {} to fight at long odds.",
                game.fleet(id).map_or("relief", |f| &f.name)
            ),
            _ => line(&format!("cost.{}", choice.id())),
        };
        c.button(
            button(177., y, 626.),
            Action::Decide(question.id, choice),
            option(choice),
            false,
        );
        for (j, text) in wrap(&cost, 68).into_iter().enumerate() {
            c.label(vec2(-136., y - 40. - j as f32 * 18.), 15., QUIET, text);
        }
    }
    let default = match game.default_choice(question.id) {
        Some(choice) => format!("Officer's choice: {}", option(choice)),
        None if matches!(issue, Exchange { .. }) => "The offer lapses without a refusal.".into(),
        None => "No judgement is recorded.".into(),
    };
    c.label(vec2(-490., -123.), 14., LEAGUE, "IF LEFT UNANSWERED");
    for (i, text) in wrap(&default, 35).into_iter().enumerate() {
        c.label(vec2(-490., -147. - i as f32 * 20.), 15., WHITE, text);
    }
    c.button(
        button(-390., -254., 200.),
        Action::Page(Page::Inspect),
        "Back to chart",
        false,
    );
    c.center(
        vec2(-55., -254.),
        15.,
        QUIET,
        format!(
            "Defaults apply to {}",
            super::count(open.len(), "open decision")
        ),
    );
    c.button(
        button(333., -254., 314.),
        Action::Advance,
        "End turn with defaults",
        true,
    );
}
