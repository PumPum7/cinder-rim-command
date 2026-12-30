//! The orbital record is read-only. Derive every trail, hit, flash and
//! caption from the playback clock so no simulation step is needed on rewind.
mod hull;
mod sky;
mod weapons;

use super::{Action, Desk, chart::*, ink::Ink};
use bevy::prelude::*;
use campaign::{Impact, OrbitReport, ShipClass, ShipFate, ShipPose, StrikeKind};
use sim::Side::{self, League, Synod};

fn report(d: &Desk) -> Option<&OrbitReport> {
    match d.orbit_target {
        Some(id) => d.game.orbit_for(id),
        None => d.game.orbit_report(),
    }
}

pub(super) fn audio_cues(d: &Desk, old: f32, new: f32) -> Vec<(crate::audio::OrbitCue, f32)> {
    use crate::audio::OrbitCue::{Bolt, Explosion, Launch};
    let mut cues = Vec::new();
    let Some(r) = report(d) else { return cues };
    let crossed = |at: u32| old * 1000. < at as f32 && at as f32 <= new * 1000.;
    for s in &r.strikes {
        if crossed(s.at) {
            let sound = match s.kind {
                StrikeKind::Boarding | StrikeKind::Torpedo => Launch,
                _ => Bolt,
            };
            cues.push((sound, (r.pose(s.from, s.at as f32).x / 100.).clamp(-1., 1.)));
        }
        if crossed(s.impact) {
            let sound = match s.result {
                Impact::Miss => continue,
                Impact::Destroyed | Impact::Crippled => Explosion,
                _ => crate::audio::OrbitCue::Impact,
            };
            cues.push((
                sound,
                (r.pose(s.to, s.impact as f32).x / 100.).clamp(-1., 1.),
            ));
        }
    }
    cues
}

fn color(side: Side) -> Color {
    if side == League { LEAGUE } else { SYNOD }
}
fn glow(ink: &mut Ink, p: Vec2, radius: f32, c: Color) {
    ink.disk(p, radius, c, c.with_alpha(0.));
}
fn smooth(t: f32) -> f32 {
    let f = t.clamp(0., 1.);
    f * f * (3. - 2. * f)
}

struct Lens {
    centre: Vec2,
    scale: Vec2,
    size: f32,
}
impl Lens {
    fn new(half: Vec2, r: &OrbitReport, ms: f32) -> Self {
        let t = ms * 0.001;
        let shake = r
            .strikes
            .iter()
            .filter(|s| matches!(s.result, Impact::Destroyed | Impact::Crippled))
            .map(|s| ms - s.impact as f32)
            .filter(|age| (0.0..450.).contains(age))
            .map(|age| 1. - age / 450.)
            .fold(0., f32::max);
        let sway = vec2((t * 0.33).sin(), (t * 0.29).cos());
        let centre =
            vec2(0., 13.) + sway * 10. + vec2((t * 79.).cos(), (t * 111.).sin()) * shake * 5.;
        let size = (half.x / 650.).min(half.y / 370.).clamp(0.92, 1.35);
        let scale = (half - vec2(70., 144.)) / vec2(100., 45.) * (0.94 + 0.07 * smooth(t / 5.));
        Self {
            centre,
            scale,
            size,
        }
    }
    fn project(&self, pose: &ShipPose) -> Vec2 {
        self.centre + vec2(pose.x, pose.y) * self.scale * (1. + pose.depth * 0.035)
            - Vec2::Y * pose.depth * 9.
    }
    fn radius(&self, pose: &ShipPose, class: ShipClass) -> f32 {
        let size = match class {
            ShipClass::Flagship => 69.,
            ShipClass::Frigate => 42.,
            ShipClass::Escort => 30.,
            ShipClass::Fighters => 11.,
            ShipClass::Bombers => 15.,
        };
        self.size * size * (1. + pose.depth * 0.21)
    }
}

fn ships(c: &mut Chart, r: &OrbitReport, ms: f32, lens: &Lens) -> Option<usize> {
    let t = ms * 0.001;
    let mut contacts: Vec<_> = (0..r.ships.len())
        .map(|i| (i, r.pose(i, ms)))
        .filter(|(_, pose)| pose.present)
        .collect();
    contacts.sort_by(|a, b| a.1.depth.total_cmp(&b.1.depth));
    let mut hover = None;
    for (i, pose) in contacts {
        let ship = &r.ships[i];
        let p = lens.project(&pose);
        let size = lens.radius(&pose, ship.class);
        let dir = Vec2::from_angle(pose.heading);
        let tint = color(ship.side);
        let fraction = pose.hull as f32 / ship.max as f32;
        let running = ship.left.is_none_or(|at| ms < at as f32) || ship.fate == ShipFate::Withdrew;
        let small = matches!(ship.class, ShipClass::Fighters | ShipClass::Bombers);
        let ink = &mut c.ink;
        if running && small {
            let mut last = p;
            for k in 1..=12 {
                let prev = lens.project(&r.pose(i, (ms - k as f32 * 58.).max(0.)));
                ink.line(last, prev, 2., tint.with_alpha((13 - k) as f32 * 0.035));
                last = prev;
            }
        }
        glow(ink, p, size * 1.35, Color::BLACK.with_alpha(0.62));
        let body = hull::Keel {
            p,
            x: dir * size,
            league: ship.side == League,
            running,
        };
        if small {
            let bomber = ship.class == ShipClass::Bombers;
            for sign in [-1., 1.] {
                if fraction > if sign > 0. { 0.33 } else { 0.66 } {
                    let wing = hull::Keel {
                        p: p - dir * size * 1.58 + dir.perp() * sign * size * 1.24,
                        x: dir * size * 0.76,
                        ..body
                    };
                    wing.strike_craft(ink, t, bomber);
                }
            }
            body.strike_craft(ink, t, bomber);
        } else {
            if ship.class == ShipClass::Escort {
                let aim = r
                    .strikes
                    .iter()
                    .find(|s| s.from == i && s.impact as f32 >= ms)
                    .map(|s| (lens.project(&r.pose(s.to, ms)) - p).normalize_or_zero())
                    .unwrap_or(dir);
                body.escort(ink, t, aim);
            } else {
                body.capital(ink, t, ship.class == ShipClass::Flagship);
            }
            let a = p - vec2(size * 0.43, size * 0.49 + 5.);
            let span = Vec2::X * size * 0.86;
            ink.line(a, a + span, 5., NAVY);
            ink.line(a, a + span * fraction, 2.5, tint);
        }
        if fraction < 0.44 {
            for j in 0..10 {
                let age = (t + j as f32 * 0.1).fract();
                let v = Vec2::from_angle(j as f32 * 2.39);
                let q = p + size * (-dir * (0.4 + age) + v * age * 0.49);
                glow(
                    ink,
                    q,
                    3. + size * 0.11,
                    SYNOD.with_alpha(0.84 * (1. - age)),
                );
            }
        }
        if let Some(mouse) = c.mouse {
            let delta = mouse - p;
            if delta.dot(dir).abs() < size + 8. && delta.perp_dot(dir).abs() < size * 0.42 + 12. {
                hover = Some(i);
            }
        }
    }
    if let Some(i) = hover {
        let pose = r.pose(i, ms);
        let ship = &r.ships[i];
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + t * 0.25;
            c.ink.arc(
                lens.project(&pose),
                lens.radius(&pose, ship.class) + 10.,
                a,
                a + 0.67,
                1.8,
                color(ship.side),
            );
        }
    }
    hover
}

pub(super) fn draw(c: &mut Chart, d: &Desk, elapsed: f32) {
    let Some(r) = report(d) else {
        c.center(Vec2::ZERO, 20., QUIET, "No engagement recorded");
        c.button(
            Rect::from_center_size(vec2(0., -56.), vec2(150., 42.)),
            Action::CloseOrbit,
            "Return",
            true,
        );
        return;
    };
    let ms = (elapsed * 1000.).clamp(0., r.duration as f32);
    let lens = Lens::new(c.half, r, ms);
    let world = match r.site {
        campaign::Site::World(id) | campaign::Site::Lane { to: id, .. } => id,
    };
    sky::draw(&mut c.ink, c.half, ms * 0.001, world.0 as usize);
    let focus = ships(c, r, ms, &lens);
    weapons::draw(&mut c.ink, r, ms, &lens);
    hud(c, d, r, ms, focus);
}

fn hud(c: &mut Chart, d: &Desk, r: &OrbitReport, ms: f32, focus: Option<usize>) {
    let h = c.half;
    let bottom = -h.y;
    let done = ms >= r.duration as f32;
    let end = r.duration.max(1) as f32;
    let matte = Color::srgba(0.018, 0.043, 0.082, 0.94);
    c.rect(Rect::from_corners(vec2(-h.x, h.y - 84.), h), matte);
    c.rect(Rect::from_corners(-h, vec2(h.x, bottom + 108.)), matte);
    for (side, sign, name) in [(League, -1., "TIDAL LEAGUE"), (Synod, 1., "CINDER SYNOD")] {
        let x = sign * (h.x - 165.);
        let strength = r.strength(side, ms);
        let tint = color(side);
        c.center(
            vec2(x, h.y - 23.),
            19.,
            tint,
            format!("{name}    {strength}%"),
        );
        let stance = r.stances[side as usize].label();
        let info = if done {
            format!("{stance}    /    {} lost", r.losses(side))
        } else {
            format!("{stance}    /    Combat strength")
        };
        c.center(vec2(x, h.y - 48.), 14., QUIET, info);
        let a = vec2(x + sign * 135., h.y - 69.);
        let span = Vec2::X * (-sign * 270.);
        c.ink.line(a, a + span, 4., BLUE);
        c.ink.line(a, a + span * strength as f32 / 100., 4., tint);
    }
    let title = match r.site {
        campaign::Site::World(_) => d.game.battle_name(r.site),
        campaign::Site::Lane { from, to } => format!("{}  /  {} lane", d.name(from), d.name(to)),
    };
    let title_size = ((h.x - 315.) * 3. / title.chars().count().max(1) as f32).clamp(16., 22.);
    c.center(vec2(0., h.y - 25.), title_size, WHITE, title);
    let stage = if done {
        "Record complete"
    } else {
        r.stage(ms).label()
    };
    c.center(
        vec2(0., h.y - 57.),
        16.,
        QUIET,
        format!("ORBITAL RECORD     /     TURN {}     /     {stage}", r.turn),
    );
    let (caption, tint) = if let Some(i) = focus {
        let ship = &r.ships[i];
        let fleet = r.fleets.iter().find(|f| f.id == ship.fleet);
        let origin = fleet.map(|f| f.name.as_str()).unwrap_or_default();
        (
            format!(
                "{}    /    {}    /    {}    /    Hull {} of {}",
                origin,
                ship.name,
                ship.class.label(),
                r.hull_at(i, ms),
                ship.max
            ),
            color(ship.side),
        )
    } else if done {
        (r.effects(), WHITE)
    } else {
        let latest = r.moments.iter().rev().find(|m| m.at as f32 <= ms);
        (
            latest.map(|m| m.text.clone()).unwrap_or_else(|| {
                "Contact established. Hover over a ship for hull telemetry.".into()
            }),
            WHITE,
        )
    };
    let size = (h.x * 3.1 / caption.chars().count().max(1) as f32).clamp(13., 17.);
    c.center(vec2(0., bottom + 87.), size, tint, caption);
    if done {
        let p = vec2(0., 0.);
        let color = r.control.map(color).unwrap_or(QUIET);
        c.rect(Rect::from_center_size(p, vec2(h.x * 2., 84.)), matte);
        c.center(p, 25., color, r.headline());
    }
    let a = vec2(-h.x + 26., bottom + 64.);
    let span = Vec2::X * (2. * h.x - 52.);
    c.ink.line(a, a + span, 3., BLUE);
    c.ink.line(a, a + span * (ms / end), 3., LEAGUE);
    for moment in &r.moments {
        let p = a + span * (moment.at as f32 / end);
        c.ink.line(p - Vec2::Y * 3., p + Vec2::Y * 3., 1., QUIET);
    }
    c.ink.disk(a + span * (ms / end), 4., WHITE, LEAGUE);
    let y = bottom + 31.;
    c.label(
        vec2(a.x, y),
        17.,
        WHITE,
        format!("{:05.2}   /   {:05.2} s", ms * 0.001, end * 0.001),
    );
    let button = |x| Rect::from_center_size(vec2(x, y), vec2(134., 38.));
    c.button(button(-147.), Action::RestartOrbit, "Restart", done);
    if done {
        c.center(vec2(0., y), 15., QUIET, "End of record");
    } else {
        c.button(
            button(0.),
            Action::PauseOrbit,
            if d.orbit_paused { "Resume" } else { "Pause" },
            true,
        );
    }
    c.button(
        button(147.),
        Action::SpeedOrbit,
        format!("Speed   {}x", d.orbit_speed),
        false,
    );
    c.center(
        vec2(h.x - 268., y),
        14.,
        QUIET,
        if done || d.orbit_paused {
            "Hover to inspect"
        } else {
            "Space to pause"
        },
    );
    c.button(
        button(h.x - 93.),
        Action::CloseOrbit,
        "Return  [Esc]",
        false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_windows_do_not_repeat_or_lose_events() {
        let d = Desk::exercise(1);
        let r = report(&d).unwrap();
        let end = r.duration as f32 / 1000. + 1.;
        let boundary = r.strikes[0].impact as f32 / 1000.;
        let all = audio_cues(&d, 0., end);
        let first = audio_cues(&d, 0., boundary);
        let rest = audio_cues(&d, boundary, end);
        assert_eq!(all.len(), first.len() + rest.len());
        assert!(!first.is_empty());
        assert!(all.iter().all(|(_, pan)| (-1.0..=1.0).contains(pan)));
        assert!(audio_cues(&d, boundary, boundary).is_empty());
        assert!(audio_cues(&d, end, 0.).is_empty());
    }
}
