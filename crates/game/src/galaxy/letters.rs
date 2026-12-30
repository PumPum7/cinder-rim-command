//! Personal correspondence, separate from the operational decision queue.
use super::{Action, Desk, Page, chart::*, dispatch::wrap};
use bevy::prelude::*;
use campaign::{Letter, LetterOption, OfficerId, OfficerStatus};
use sim::Choice;

const PAPER: Color = Color::srgb_u8(18, 38, 51);
const BRASS: Color = Color::srgb_u8(235, 203, 141);
const MARGIN: f32 = -532.;
const TEXT: f32 = -183.;
const COPY_WIDTH: f32 = 710.;
// A conservative advance for the chart's monospaced face, in em.
const GLYPH_ADVANCE: f32 = 0.63;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_center_size(vec2(x, y), vec2(width, height))
}

pub(super) fn draw(c: &mut Chart, d: &Desk) {
    c.rect(rect(0., 0., 1140., 660.), NAVY);
    c.ink.line(vec2(-570., 330.), vec2(570., 330.), 3., BRASS);
    c.label(
        vec2(MARGIN, 294.),
        14.,
        BRASS,
        "LEAGUE COMMAND  /  PERSONAL CORRESPONDENCE",
    );
    c.label(vec2(MARGIN, 252.), 34., WHITE, "Officer Letters");
    c.ink.line(vec2(MARGIN, 218.), vec2(532., 218.), 1., BLUE);
    let Some(letter) = d.game.letter() else {
        empty(c);
        footer(c, d, true);
        return;
    };
    c.rect(rect(-384., -12., 296., 412.), PAPER);
    correspondent(c, d, letter.author, vec2(-384., 95.));
    if let Some(other) = letter.colleague {
        c.center(vec2(-384., -103.), 12., BRASS, "OTHER OFFICER NAMED");
        correspondent(c, d, other, vec2(-460., -154.));
    }
    let funds = d.game.player().map_or(0, |side| d.game.materiel(side));
    c.center(
        vec2(420., 267.),
        15.,
        QUIET,
        format!("{funds} MATERIEL IN RESERVE"),
    );
    let body_end = letter_body(c, d, &letter);
    if let Some(options) = &letter.options {
        c.center(
            vec2(420., 239.),
            12.,
            BRASS,
            format!("REPLY BEFORE ENDING TURN {:02}", letter.due),
        );
        let mut y = 2_f32.min(body_end - 9.);
        for option in options {
            y = response(c, option, y, funds);
        }
        let y = y.min(-188.);
        c.label(vec2(TEXT, y), 14., BRASS, "IF LEFT UNANSWERED");
        paragraph(
            c,
            letter.default,
            vec2(TEXT, y - 23.),
            15.,
            QUIET,
            COPY_WIDTH,
        );
    } else {
        let y = 27_f32.min(body_end);
        c.ink
            .line(vec2(TEXT, y), vec2(TEXT + COPY_WIDTH, y), 1., BLUE);
        c.label(vec2(TEXT, y - 37.), 14., BRASS, "NEXT REVIEW");
        c.label(
            vec2(TEXT, y - 68.),
            19.,
            WHITE,
            format!("Turn {:02}", letter.due),
        );
        paragraph(
            c,
            letter.default,
            vec2(TEXT, y - 96.),
            15.,
            QUIET,
            COPY_WIDTH,
        );
    }
    footer(c, d, letter.options.is_none());
}

fn empty(c: &mut Chart) {
    let p = vec2(0., 83.);
    let points = [
        p + vec2(-56., 32.),
        p + vec2(56., 32.),
        p + vec2(56., -32.),
        p + vec2(-56., -32.),
    ];
    for i in 0..points.len() {
        c.ink
            .line(points[i], points[(i + 1) % points.len()], 2., BRASS);
    }
    for corner in [points[0], points[1]] {
        c.ink.line(corner, p, 2., BRASS);
    }
    c.center(vec2(0., -7.), 24., WHITE, "No letters awaiting reply");
    c.center(
        vec2(0., -48.),
        17.,
        QUIET,
        "Requests come from serving officers and reflect their active posts.",
    );
    c.center(
        vec2(0., -75.),
        17.,
        QUIET,
        "A letter does not block the war; each answer has a no-cost default.",
    );
}

fn correspondent(c: &mut Chart, d: &Desk, id: OfficerId, p: Vec2) {
    let Some(o) = d.game.officer(id) else { return };
    let main = p.y > 0.;
    let height = if main { 143. } else { 58. };
    if c.illustrated(&o.name) {
        let suffix = match o.status {
            OfficerStatus::Wounded { .. } => "_wounded",
            OfficerStatus::Captive { .. } => "_captured",
            _ => "",
        };
        c.poster(&o.name, suffix, p, height, BRASS);
    } else {
        c.rect(rect(p.x, p.y, height * 0.8, height), BLUE);
        c.ink.icon(p, o.branch, height * 0.5, BRASS);
    }
    if main {
        c.center(vec2(p.x, -2.), fit_font(20., 272., &o.name), WHITE, &o.name);
        c.center(
            vec2(p.x, -30.),
            fit_font(15., 272., &o.title),
            QUIET,
            &o.title,
        );
        c.center(vec2(p.x, -60.), 12., BRASS, "SIGNED BY");
    } else {
        c.label(
            vec2(p.x + 37., p.y + 7.),
            fit_font(16., 175., &o.name),
            WHITE,
            &o.name,
        );
        c.label(
            vec2(p.x + 37., p.y - 16.),
            fit_font(13., 175., &o.title),
            QUIET,
            &o.title,
        );
    }
}

fn fit_font(font: f32, width: f32, text: &str) -> f32 {
    font.min(width / (GLYPH_ADVANCE * text.chars().count().max(1) as f32))
}

fn letter_body(c: &mut Chart, d: &Desk, letter: &Letter) -> f32 {
    c.label(
        vec2(TEXT, 191.),
        14.,
        BRASS,
        format!("{}   /   {}", letter.state, d.name(letter.world)),
    );
    c.label(vec2(TEXT, 154.), 26., WHITE, letter.subject);
    paragraph(c, &letter.body, vec2(TEXT, 119.), 17., WHITE, COPY_WIDTH)
}

fn response(c: &mut Chart, option: &LetterOption, y: f32, funds: u32) -> f32 {
    let area = rect(TEXT + COPY_WIDTH / 2., y, COPY_WIDTH, 39.);
    if option.available {
        c.button(
            area,
            Action::Letter(option.choice),
            option.label,
            option.choice == Choice::A,
        );
    } else {
        c.rect(area, PAPER);
        c.center(area.center(), 16., QUIET, option.label);
    }
    let tag = match (option.cost, option.available) {
        (0, _) => "NO COST".to_owned(),
        (cost, false) if funds < cost => format!("NEED {cost} MATERIEL"),
        (cost, false) => format!("{cost} MATERIEL / REQUIREMENTS NOT MET"),
        (cost, true) => format!("{cost} MATERIEL"),
    };
    let text = format!("{tag}   /   {}", option.effect);
    let end = paragraph(c, &text, vec2(TEXT, y - 34.), 14., QUIET, COPY_WIDTH);
    (y - 94.).min(end - 24.)
}

/// Returns the baseline for the next line, so the controls can leave room for wraps.
fn paragraph(c: &mut Chart, text: &str, at: Vec2, font: f32, color: Color, width: f32) -> f32 {
    let columns = (width / (font * GLYPH_ADVANCE)).floor() as usize;
    let lines = wrap(text, columns);
    let step = font + 4.;
    for (i, line) in lines.iter().enumerate() {
        c.label(at - Vec2::Y * step * i as f32, font, color, line);
    }
    at.y - step * lines.len() as f32
}

fn footer(c: &mut Chart, d: &Desk, show_feedback: bool) {
    c.ink.line(vec2(MARGIN, -250.), vec2(532., -250.), 1., BLUE);
    c.button(
        rect(-426., -291., 212., 39.),
        Action::Page(Page::Inspect),
        "Back to chart / Esc",
        false,
    );
    if show_feedback && is_letter_feedback(&d.last_report) {
        c.label(vec2(-290., -271.), 12., BRASS, "CORRESPONDENCE UPDATE");
        paragraph(c, &d.last_report, vec2(-290., -294.), 14., QUIET, 822.);
    }
}

fn is_letter_feedback(line: &str) -> bool {
    line.starts_with("Stores released for ")
        || line.ends_with("request closed without a release of stores.")
        || line.ends_with("the undertaking was interrupted. No further stores were sent.")
        || [
            ": the clerks opened a refinery (",
            " kept the shipping ledger (",
            ": the shelter line is fortified (",
            ": the vigil ended at dawn (",
            ": the planned ward fell through.",
            ": the ward opened in full (",
            ": the ward passed to local care (",
            "'s squad signed the joint watch book (",
            "'s squad kept the drill notes (",
        ]
        .into_iter()
        .any(|phrase| line.contains(phrase))
}
