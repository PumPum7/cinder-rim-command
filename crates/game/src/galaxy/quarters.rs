//! Command headquarters: the state of the war, seen from the bridge.
//! Painted back to front in chart coordinates; every live figure is player knowledge.
mod boards;
mod bridge;
mod hologram;
mod orders;

use super::{Action, Desk, Page, chart::*, ink::Ink};
use bevy::prelude::*;
use sim::Side::League;
use std::f32::consts::TAU;

const CORAL: Color = Color::srgb_u8(255, 104, 106);
const AMBER: Color = Color::srgb_u8(246, 205, 96);
const STEEL: Color = Color::srgb_u8(13, 28, 41);
const DARK: Color = Color::srgb_u8(4, 9, 16);
/// War exhaustion starts to feed unrest here.
const WEARY: u32 = 50;

/// Shared frame state. `gaze` runs from -1 to 1 on both axes.
#[derive(Clone, Copy)]
struct View {
    half: Vec2,
    gaze: Vec2,
    time: f32,
    alarm: bool,
}

pub(super) fn draw(c: &mut Chart, d: &Desk, elapsed: f32) {
    let orders = orders::collect(d);
    let sway = vec2((elapsed * 0.11).sin(), (elapsed * 0.083).cos()) * 0.18;
    let view = View {
        half: c.half,
        gaze: (c.mouse.unwrap_or_default() / c.half).clamp(Vec2::NEG_ONE, Vec2::ONE) + sway,
        time: elapsed,
        alarm: orders.iter().any(|o| o.level == orders::Level::Alarm),
    };
    bridge::space(&mut c.ink, &d.game, view);
    bridge::hull(&mut c.ink, view);
    hologram::draw(c, d, view);
    bridge::watch(&mut c.ink, view);
    header(c, d, view);
    boards::orders(c, &orders, view);
    boards::war(c, d);
    boards::dispatch(c, d);
    boards::stations(c, d, view);
}

fn header(c: &mut Chart, d: &Desk, v: View) {
    let state = if v.alarm {
        "ALERT WATCH"
    } else {
        "STANDING WATCH"
    };
    c.label(
        vec2(-584., 349.),
        14.,
        if v.alarm { AMBER } else { LEAGUE },
        format!("LEAGUE COMMAND  /  TURN {:02}  /  {state}", d.game.turn()),
    );
    c.label(vec2(-584., 319.), 30., WHITE, "Headquarters");
    c.button(
        Rect::from_center_size(vec2(495., 334.), vec2(178., 40.)),
        Action::Page(Page::Inspect),
        "Back to Chart",
        false,
    );
}

fn quad(ink: &mut Ink, p: [Vec2; 4], c: [Color; 4]) {
    let c = c.map(|c| c.to_linear());
    ink.gradient([p[0], p[1], p[2]], [c[0], c[1], c[2]]);
    ink.gradient([p[0], p[2], p[3]], [c[0], c[2], c[3]]);
}

fn slab(ink: &mut Ink, p: [Vec2; 4], c: Color) {
    quad(ink, p, [c; 4]);
}

/// A soft or solid ellipse, depending on the edge colour.
fn pool(ink: &mut Ink, p: Vec2, size: Vec2, center: Color, edge: Color) {
    let at = |i| p + Vec2::from_angle(TAU * i as f32 / 48.) * size;
    let (center, edge) = (center.to_linear(), edge.to_linear());
    for i in 0..48 {
        ink.gradient([p, at(i), at(i + 1)], [center, edge, edge]);
    }
}

/// A beam between two horizontal spans, soft along both sides and at the far end.
fn beam(ink: &mut Ink, from: (Vec2, f32), to: (Vec2, f32), color: Color) {
    let clear = color.with_alpha(0.);
    for side in [-1., 1.] {
        let near = from.0 + Vec2::X * from.1 * side;
        let far = to.0 + Vec2::X * to.1 * side;
        quad(ink, [from.0, near, far, to.0], [color, clear, clear, clear]);
    }
}

fn hoop(ink: &mut Ink, p: Vec2, size: Vec2, width: f32, color: Color) {
    let at = |i| p + Vec2::from_angle(TAU * i as f32 / 48.) * size;
    for i in 0..48 {
        ink.line(at(i), at(i + 1), width, color);
    }
}

/// Stable scatter in 0..1 for scenery.
fn scatter(n: usize, salt: f32) -> f32 {
    ((n as f32 * 12.9898 + salt * 78.233).sin() * 4375.85).rem_euclid(1.)
}

/// A slow swell in 0..1. Nothing on this page strobes.
fn swell(time: f32, rate: f32) -> f32 {
    0.5 + 0.5 * (time * rate).sin()
}

/// Shrink monospaced text to its slot.
fn fit(size: f32, width: f32, text: &str) -> f32 {
    size.min(width / (0.61 * text.chars().count().max(1) as f32))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Materiel per turn after upkeep. Treaties pay outside the supply network.
fn net_income(game: &campaign::Campaign) -> i64 {
    i64::from(game.output(League)) + i64::from(game.treaty_income(League))
        - i64::from(game.upkeep(League))
}
