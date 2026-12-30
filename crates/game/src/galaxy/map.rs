use super::{Action, chart::*};
use bevy::prelude::*;
use campaign::{Fleet, FleetId, Lane, PendingBattle, Site, World, WorldId};
use sim::Side;
use std::f32::consts::{PI, TAU};

/// Amber for severed supply: reads as a warning without borrowing either side's hue.
const CUT: Color = Color::srgb_u8(246, 205, 70);
/// Dull ember at the heart of a battle scar.
const EMBER: Color = Color::srgb_u8(255, 106, 61);

pub(super) fn tint(side: Option<Side>) -> Color {
    match side {
        Some(Side::League) => LEAGUE,
        Some(Side::Synod) => SYNOD,
        None => QUIET,
    }
}

pub(super) struct Atlas<'a> {
    pub battles: &'a [PendingBattle],
    pub worlds: &'a [World],
    pub lanes: &'a [Lane],
    pub fleets: &'a [&'a Fleet],
    pub supplied: Vec<bool>,
    pub visible: Vec<bool>,
    pub route: Vec<WorldId>,
    pub selected: WorldId,
    pub fleet: Option<FleetId>,
    pub moves: &'a [(FleetId, WorldId, WorldId)],
    pub progress: f32,
}

impl Atlas<'_> {
    pub fn draw(&self, c: &mut Chart, seconds: f32) {
        let points: Vec<_> = self.worlds.iter().map(|w| c.project(w.pos)).collect();
        let at = |id: WorldId| points[id.0 as usize];
        let area = c.viewport();
        let mouse = c.mouse.filter(|&p| area.contains(p));
        for lane in self.lanes {
            let a = lane.a.0 as usize;
            let b = lane.b.0 as usize;
            let p = points[a];
            let q = points[b];
            if self.supplied[a] && self.supplied[b] && self.worlds[a].owner == self.worlds[b].owner
            {
                let hue = tint(self.worlds[a].owner);
                c.ink.line(p, q, 7., hue.with_alpha(0.06));
                c.ink.line(p, q, 1.8, hue.with_alpha(0.55));
                // Paired freight lights move at a constant projected speed.
                let delta = q - p;
                let v = delta.normalize_or_zero();
                let t = (seconds * 32. / delta.length().max(1.) + a as f32 * 0.34).fract();
                let head = p.lerp(q, t);
                c.ink
                    .disk(head, 7., hue.with_alpha(0.5), hue.with_alpha(0.));
                c.ink.line(head - 5. * v, head, 2.7, WHITE);
                c.ink.line(head - 11. * v, head - 8. * v, 2., hue);
            } else {
                let n = (p.distance(q) / 11.).ceil() as i32;
                for i in 0..n {
                    c.ink.line(
                        p.lerp(q, i as f32 / n as f32),
                        p.lerp(q, (i as f32 + 0.65) / n as f32),
                        1.5,
                        QUIET.with_alpha(0.42),
                    );
                }
            }
        }
        // Preserve the last visible enemy crossing while the transit report is open.
        for &(id, from, to) in self.moves {
            if !self
                .fleets
                .iter()
                .any(|f| f.id == id && f.side == Side::Synod)
            {
                continue;
            }
            let (a, b) = (at(from), at(to));
            let v = (b - a).normalize_or_zero();
            c.ink.line(a, b, 10., SYNOD.with_alpha(0.14));
            for i in 0..3 {
                let tip = a.lerp(b, 0.5) + v * (i as f32 - 1.) * 10.;
                for sign in [-1., 1.] {
                    c.ink
                        .line(tip - v * 5. + v.perp() * sign * 5., tip, 3., SYNOD);
                }
            }
        }
        for pair in self.route.windows(2) {
            let a = at(pair[0]);
            let b = at(pair[1]);
            c.ink.line(a, b, 3., LEAGUE);
            let v = (b - a).normalize_or_zero();
            let tip = a.lerp(b, 0.54);
            c.ink.tri(
                [
                    tip + v * 6.,
                    tip - v * 6. + v.perp() * 6.,
                    tip - v * 6. - v.perp() * 6.,
                ],
                WHITE,
            );
        }
        let mut occupied = vec![];
        let radius = |w: &World| {
            if w.capital_of.is_some() {
                22.
            } else if w.yard {
                17.
            } else {
                13.
            }
        };
        for w in self.worlds {
            let p = at(w.id);
            let r = radius(w);
            let color = tint(w.owner);
            let hot = mouse.is_some_and(|m| p.distance(m) < r + 8.);
            if hot {
                c.hover = Some(Action::World(w.id));
            }
            if !area.inflate(54.).contains(p) {
                continue;
            }
            occupied.push(Rect::from_center_size(p, Vec2::splat(2. * r + 9.)));
            for (radius, alpha) in [(4.5, 0.036), (2.8, 0.085), (1.85, 0.36)] {
                c.ink
                    .disk(p, r * radius, color.with_alpha(alpha), color.with_alpha(0.));
            }
            c.ink.world(p, r, w.id);
            // Battle scars on the facing hemisphere: dark cracks with a dull ember heart.
            // Seen states stay under fog: never reveal a hidden world's condition.
            let damage = w.damage.min(3) as i32;
            if damage > 0 && self.visible[w.id.0 as usize] {
                let seed = w.id.0 as f32 * 2.399;
                for k in 0..damage {
                    let a = seed + k as f32 * 2.1;
                    let crack = [
                        p + Vec2::from_angle(a) * (r * 0.18),
                        p + Vec2::from_angle(a + 0.4) * (r * 0.58),
                        p + Vec2::from_angle(a - 0.35) * (r * 0.96),
                    ];
                    c.ink.line(crack[0], crack[1], 1.7, NAVY.with_alpha(0.9));
                    c.ink.line(crack[1], crack[2], 1.7, NAVY.with_alpha(0.75));
                    c.ink
                        .disk(crack[1], 2.1, EMBER.with_alpha(0.45), EMBER.with_alpha(0.));
                }
            }
            if !self.visible[w.id.0 as usize] {
                c.ink
                    .disk(p, r, NAVY.with_alpha(0.28), NAVY.with_alpha(0.48));
                c.ink.arc(p, r, 0., TAU, 1., QUIET);
                for j in 0..2 {
                    let at = |i| {
                        vec2((i as f32 * TAU / 24.).cos(), (i as f32 * TAU / 24.).sin())
                            * r
                            * if j == 0 {
                                vec2(0.42, 1.)
                            } else {
                                vec2(1., 0.42)
                            }
                    };
                    for i in 0..24 {
                        c.ink
                            .line(p + at(i), p + at(i + 1), 1., QUIET.with_alpha(0.42));
                    }
                }
            }
            let supplied = self.supplied[w.id.0 as usize];
            let sections = if supplied { 1 } else { 10 };
            let ring = if supplied { color } else { CUT };
            for i in 0..sections {
                let a = TAU * i as f32 / sections as f32;
                c.ink.arc(
                    p,
                    r + 3.5,
                    a,
                    a + if supplied { TAU } else { 0.33 },
                    if supplied { 2. } else { 1.5 },
                    ring,
                );
            }
            if !supplied {
                // One stroke across the dashed ring: the strand is severed.
                let a = PI * 1.25;
                let n = Vec2::from_angle(a + PI * 0.5);
                let at = |d: f32| p + Vec2::from_angle(a) * (r + 3.5) + n * d;
                c.ink.line(at(-2.6), at(2.6), 1.8, CUT);
            }
            if w.capital_of.is_some() {
                c.ink.arc(p, r + 7., 0., TAU, 1., color);
            }
            if w.fortified && self.visible[w.id.0 as usize] {
                // A white chevron standing watch over the north pole.
                let apex = p + Vec2::Y * (r + 3.5);
                c.ink.line(apex - vec2(5., 4.5), apex, 2.2, WHITE);
                c.ink.line(apex, apex + vec2(5., -4.5), 2.2, WHITE);
            }
            if let Some(occupation) = w.occupation {
                let duration = w.occupation_duration();
                let progress = 1. - occupation.turns_left as f32 / duration as f32;
                let start = PI * 0.5;
                let hue = tint(Some(occupation.by));
                c.ink.arc(
                    p,
                    r + 6.5,
                    start,
                    start + TAU * progress,
                    6.5,
                    hue.with_alpha(0.22),
                );
                c.ink
                    .arc(p, r + 6.5, start, start + TAU * progress, 3., hue);
                // The occupier's pennant, planted on the ring to the upper left,
                // clear of the fleet stacks that gather on a world's right.
                let base = p + Vec2::from_angle(PI * 0.75) * (r + 4.5);
                c.ink.line(base, base + Vec2::Y * 9., 1.8, hue);
                c.ink.tri(
                    [
                        base + Vec2::Y * 9.,
                        base + vec2(-7.5, 6.5),
                        base + vec2(-0.5, 4.),
                    ],
                    hue,
                );
            }
            if c.focus == Some(Action::World(w.id)) {
                let glow = super::tour::GOLD;
                let size = r + 10. + (seconds * 3.).sin() * 2.;
                c.ink.arc(p, size, 0., TAU, 3., glow);
                let top = p + Vec2::Y * (size + 5.);
                c.ink
                    .tri([top, top + vec2(-7., 10.), top + vec2(7., 10.)], glow);
            }
            if self.selected == w.id || hot {
                for i in 0..4 {
                    let a = i as f32 * PI * 0.5 + seconds * 0.34;
                    c.ink.arc(p, r + 10., a, a + 0.88, 2.4, WHITE);
                }
            }
        }
        for battle in self.battles {
            let (p, r) = match battle.site {
                Site::World(w) => (at(w), radius(&self.worlds[w.0 as usize]) + 10.),
                Site::Lane { from, to } => ((at(from) + at(to)) * 0.5, 12.),
            };
            let alert = Color::srgb_u8(255, 91, 117);
            let wave = (seconds * 0.73).fract();
            c.ink
                .arc(p, r + wave * 17., 0., TAU, 3., alert.with_alpha(1. - wave));
            for i in 0..4 {
                let v = Vec2::from_angle(i as f32 * PI * 0.5);
                c.ink.tri(
                    [
                        p + v * (r - 5.),
                        p + v * (r + 3.) + v.perp() * 5.,
                        p + v * (r + 3.) - v.perp() * 5.,
                    ],
                    alert,
                );
            }
            if matches!(battle.site, Site::Lane { .. }) {
                occupied.push(Rect::from_center_size(p, Vec2::splat(22.)));
            }
        }
        for (i, f) in self.fleets.iter().enumerate() {
            let stack = self.fleets[..i]
                .iter()
                .filter(|other| other.at == f.at)
                .count();
            let r = radius(&self.worlds[f.at.0 as usize]);
            let offset = vec2((stack % 3) as f32 * 27., (stack / 3) as f32 * 23.);
            let bob = vec2(r + 7., r + 5. + 1.6 * (seconds * 2. + i as f32).sin());
            let mut p = at(f.at) + bob + offset;
            let color = tint(Some(f.side));
            if let Some(&(_, from, to)) = self.moves.iter().find(|m| m.0 == f.id) {
                let t = self.progress;
                let ease = t * t * (3. - 2. * t);
                // Depart from the berthed position so the course never jumps, and bow
                // gently off the lane: a course is an arc, not a rail.
                let a = at(from) + bob + offset;
                let b = at(to) + bob + offset;
                let v = (b - a).normalize_or_zero();
                let bend = v.perp() * 14. * if f.id.0 % 2 == 0 { 1. } else { -1. };
                p = a.lerp(b, ease) + bend * (1. - (2. * t - 1.).abs());
                // Remaining course as a fine dotted line ahead of the hull.
                let rest = (p.distance(b) / 13.) as i32;
                for k in 0..rest {
                    let s0 = k as f32 / rest as f32;
                    let s1 = (k as f32 + 0.45) / rest as f32;
                    c.ink
                        .line(p.lerp(b, s0), p.lerp(b, s1), 1.6, color.with_alpha(0.4));
                }
                // Wake: three ticks fading behind the direction of travel.
                for k in 1..=3 {
                    let q = p - v * (7. + 6. * k as f32);
                    c.ink.line(
                        q,
                        q - v * 4.,
                        2.4 - 0.5 * k as f32,
                        color.with_alpha(0.55 - 0.14 * k as f32),
                    );
                }
            }
            let rect = Rect::from_center_size(p, vec2(26., 24.));
            if !area.contains(rect.min) || !area.contains(rect.max) {
                continue;
            }
            occupied.push(rect);
            let hot = mouse.is_some_and(|m| rect.contains(m));
            if hot {
                c.hover = Some(Action::Fleet(f.id));
            }
            if c.focus == Some(Action::Fleet(f.id)) {
                c.rect(rect.inflate(5.), super::tour::GOLD);
            }
            let active = self.fleet == Some(f.id);
            if active || hot {
                c.rect(rect.inflate(2.), WHITE);
            }
            c.rect(rect, NAVY);
            if f.side == Side::League {
                // A pressure drum suspended between two swept pontoons.
                c.ink.arc(p, 8.5, 0., TAU, 1.8, color);
                for sign in [-1., 1.] {
                    let anchor = p + Vec2::X * sign * 11.;
                    c.ink
                        .line(anchor - Vec2::Y * 3., anchor + Vec2::Y * 4., 3., color);
                    c.ink
                        .line(anchor + Vec2::Y * 4., p + vec2(sign * 6., 8.), 2., color);
                }
            } else {
                // Offset furnace stack with two exhaust slots.
                let hull = [
                    (-11., -8.),
                    (-11., 5.),
                    (-5., 9.),
                    (9., 9.),
                    (12., -3.),
                    (6., -8.),
                ];
                for i in 0..hull.len() {
                    c.ink.line(
                        p + Vec2::from(hull[i]),
                        p + Vec2::from(hull[(i + 1) % hull.len()]),
                        2.,
                        color,
                    );
                }
                for x in [-8., -4.] {
                    c.ink.line(p + vec2(x, -8.), p + vec2(x, -12.), 2., color);
                }
            }
            c.center(p, 14., WHITE, f.squads.len().to_string());
        }
        // Place names after symbols: a callout may move but never conceals a fleet.
        for w in self.worlds {
            let prefix = match w.owner {
                Some(Side::League) => "L ",
                Some(Side::Synod) => "S ",
                None => "",
            };
            let label = format!("{prefix}{}", w.name);
            let narrow = w
                .name
                .split_once(' ')
                .map(|(first, last)| format!("{prefix}{first}\n{last}"));
            'placement: for text in std::iter::once(label).chain(narrow) {
                let size = vec2(
                    text.lines()
                        .map(|line| line.chars().count())
                        .max()
                        .unwrap_or(0) as f32
                        * 8.5
                        + 6.,
                    19. * text.lines().count() as f32,
                );
                let p = at(w.id);
                let clearance = radius(w) + 7.5 + size.y * 0.5;
                for delta in [
                    Vec2::NEG_Y * clearance,
                    Vec2::Y * clearance,
                    vec2(-size.x * 0.23, -clearance),
                    vec2(size.x * 0.23, -clearance),
                    vec2(-size.x * 0.23, clearance),
                    vec2(size.x * 0.23, clearance),
                    vec2(-size.x * 0.39, -clearance),
                    vec2(size.x * 0.39, -clearance),
                    vec2(-size.x * 0.39, clearance),
                    vec2(size.x * 0.39, clearance),
                    Vec2::NEG_X * (clearance + size.x / 2. - 8.),
                    Vec2::X * (clearance + size.x / 2. - 8.),
                ] {
                    let rect = Rect::from_center_size(p + delta, size);
                    if !area.contains(rect.min)
                        || !area.contains(rect.max)
                        || occupied.iter().any(|r| !r.intersect(rect).is_empty())
                    {
                        continue;
                    }
                    occupied.push(rect);
                    if mouse.is_some_and(|m| rect.contains(m)) {
                        c.hover = Some(Action::World(w.id));
                    }
                    c.rect(rect, NAVY.with_alpha(0.88));
                    c.center(rect.center(), 14., tint(w.owner), text);
                    break 'placement;
                }
            }
        }
    }
}
