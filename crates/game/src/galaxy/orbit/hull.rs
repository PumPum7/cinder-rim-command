//! Local coordinates: the bow is +X, deck is +Z. Each section tapers in
//! plan and elevation independently; cut the side into a light and dark face.
use super::{Ink, WHITE, glow};
use bevy::prelude::*;

pub(super) struct Keel {
    pub p: Vec2,
    pub x: Vec2,
    pub league: bool,
    pub running: bool,
}

impl Keel {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec2 {
        let across = self.x.perp() * if self.league { 1. } else { -1. };
        self.p + self.x * x + across * (0.65 * y + 0.87 * z)
    }

    fn lamp(&self) -> Color {
        if !self.running {
            Color::srgb_u8(62, 47, 45)
        } else if self.league {
            Color::srgb_u8(46, 242, 208)
        } else {
            Color::srgb_u8(255, 106, 26)
        }
    }

    fn palette(&self) -> [Color; 4] {
        let paints = if !self.running {
            [0x10121a, 0x211c23, 0x42353a, 0x744337]
        } else if self.league {
            [0x091721, 0x1e4b57, 0x45868b, 0x9bcec1]
        } else {
            [0x120f0e, 0x53392f, 0xa05637, 0xe29d6e]
        };
        paints.map(|v| Color::srgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }

    /// Each frame: station, half beam, height. Work from stern to bow.
    fn shell(&self, ink: &mut Ink, y: f32, z: f32, frames: &[[f32; 3]]) {
        let [dark, hull, plate, light] = self.palette();
        let frame = |[x, w, h]: [f32; 3]| {
            [
                self.at(x, y - w, z - h * 0.68),
                self.at(x, y - w, z),
                self.at(x, y - w * 0.58, z + h),
                self.at(x, y + w, z + h * 0.54),
            ]
        };
        for pair in frames.windows(2) {
            let a = frame(pair[0]);
            let b = frame(pair[1]);
            for (i, col) in [dark, hull, plate].into_iter().enumerate() {
                ink.tri([a[i], b[i], b[i + 1]], col);
                ink.tri([a[i], a[i + 1], b[i + 1]], if i == 2 { light } else { col });
            }
            ink.line(a[3], b[3], self.x.length() * 0.011, light);
        }
    }

    fn jet(&self, ink: &mut Ink, y: f32, t: f32, length: f32) {
        if !self.running {
            return;
        }
        let lamp = self.lamp();
        let pulse = 0.95 + 0.13 * (t * 41. + y * 18.).sin();
        let origin = self.at(-0.88, y, 0.);
        let tail = origin - self.x * pulse * length;
        let width = self.x.perp() * 0.09;
        glow(ink, origin, self.x.length() * 0.42, lamp.with_alpha(0.7));
        ink.gradient(
            [origin - width, origin + width, tail],
            [
                lamp.to_linear(),
                lamp.to_linear(),
                lamp.with_alpha(0.).to_linear(),
            ],
        );
        ink.tri(
            [
                origin - width * 0.49,
                origin + width * 0.49,
                origin.lerp(tail, 0.49),
            ],
            WHITE,
        );
    }

    pub fn strike_craft(&self, ink: &mut Ink, t: f32, bomber: bool) {
        self.jet(ink, 0., t, 1.9);
        let [dark, _, plate, light] = self.palette();
        for sign in [1., -1.] {
            let spread = if bomber { 0.91 } else { 0.6 };
            let tip = self.at(if self.league { -0.77 } else { 0.37 }, spread * sign, 0.);
            let root = self.at(-0.48, 0., 0.);
            ink.tri(
                [root, tip, self.at(0.62, 0., 0.)],
                if sign > 0. { light } else { plate },
            );
            ink.line(root, tip, 1.5, self.lamp());
            if bomber {
                ink.line(tip - self.x * 0.28, tip + self.x * 0.52, 3.8, dark);
                ink.line(tip, tip + self.x * 0.52, 1.7, self.lamp());
            }
        }
        self.shell(
            ink,
            0.,
            0.,
            &[[-0.88, 0.18, 0.13], [0.06, 0.25, 0.21], [1., 0.01, 0.02]],
        );
        ink.line(self.p, self.p + self.x * 0.49, 1.8, self.lamp());
    }

    /// Short picket hull with two tracking flak mounts on outriggers. Unlike
    /// the frigate, its silhouette should read across the direction of travel.
    pub fn escort(&self, ink: &mut Ink, t: f32, aim: Vec2) {
        let [dark, hull, plate, light] = self.palette();
        let unit = self.x.length();
        self.jet(ink, 0., t, 1.3);
        for side in [-1., 1.] {
            let mount = self.at(if self.league { 0. } else { side * 0.2 }, side * 0.65, 0.);
            let aft = self.p - self.x * 0.63;
            ink.tri([mount, aft, self.p + self.x * 0.6], hull);
            ink.line(mount, aft, unit * 0.08, plate);
            for k in [-1., 1.] {
                let a = mount + aim.perp() * unit * k * 0.054;
                ink.line(a, a + aim * unit * 0.46, unit * 0.058, light);
            }
            ink.disk(mount, unit * 0.2, plate, dark);
            ink.arc(
                mount,
                unit * 0.14,
                0.,
                std::f32::consts::TAU,
                unit * 0.046,
                self.lamp(),
            );
        }
        self.shell(
            ink,
            0.,
            0.,
            &[
                [-0.93, 0.19, 0.13],
                [-0.38, 0.25, 0.22],
                [0.42, 0.22, 0.2],
                [0.88, 0.07, 0.06],
            ],
        );
        ink.line(
            self.at(-0.61, -0.23, 0.),
            self.at(0.52, -0.23, 0.),
            unit * 0.05,
            self.lamp(),
        );
    }

    pub fn capital(&self, ink: &mut Ink, t: f32, flagship: bool) {
        let [dark, hull, plate, light] = self.palette();
        let lamp = self.lamp();
        let unit = self.x.length();
        let beam = if flagship { 0.35 } else { 0.25 };
        let pod = |ink: &mut Ink, sign: f32| {
            let y = beam * sign;
            self.jet(ink, y, t, 0.86);
            let end = if self.league { 0.12 } else { 0.35 * sign };
            self.shell(
                ink,
                y,
                0.,
                &[
                    [-0.96, 0.1, 0.09],
                    [-0.76, 0.148, 0.14],
                    [end - 0.09, 0.13, 0.09],
                    [end + 0.12, 0.03, 0.04],
                ],
            );
            ink.line(
                self.at(-0.91, y - 0.122, 0.),
                self.at(end - 0.06, y - 0.122, 0.),
                unit * 0.032,
                lamp,
            );
        };
        pod(ink, 1.);
        self.jet(ink, 0., t, 1.12);
        if self.league {
            self.shell(
                ink,
                0.,
                0.,
                &[
                    [-0.89, 0.15, 0.15],
                    [-0.56, beam, 0.19],
                    [0.54, beam, 0.15],
                    [0.86, 0.19, 0.11],
                    [0.99, 0.065, 0.045],
                ],
            );
            // Pressurised deck modules and sunken observation ring.
            for x in [-0.46, -0.16, 0.14, 0.44] {
                self.shell(
                    ink,
                    0.,
                    0.14,
                    &[
                        [x - 0.12, 0.19, 0.03],
                        [x - 0.07, 0.2, 0.11],
                        [x + 0.08, 0.2, 0.11],
                        [x + 0.13, 0.15, 0.035],
                    ],
                );
            }
            let dome = self.at(-0.19, 0., 0.255);
            ink.disk(dome, unit * 0.137, plate, dark);
            ink.arc(
                dome,
                unit * 0.124,
                0.,
                std::f32::consts::TAU,
                unit * 0.034,
                lamp,
            );
            ink.line(
                self.at(0.25, -beam, 0.),
                self.at(0.81, -0.22, 0.),
                unit * 0.032,
                lamp,
            );
        } else {
            self.shell(
                ink,
                0.,
                0.,
                &[
                    [-0.87, beam, 0.21],
                    [-0.43, beam, 0.23],
                    [0.73, 0.22, 0.13],
                    [1.04, 0.05, 0.05],
                ],
            );
            for i in 0..7 {
                let x = 0.03 + i as f32 * 0.083;
                ink.line(
                    self.at(x, -0.33, -0.03),
                    self.at(x + 0.07, -0.28, 0.17),
                    unit * 0.036,
                    lamp,
                );
            }
            for (x, h) in [(-0.66, 0.49), (-0.46, 0.62), (-0.26, 0.36)] {
                let a = self.at(x, 0., 0.18);
                let b = self.at(x - 0.1, 0., h);
                ink.line(a, b, unit * 0.158, hull);
                ink.line(a + self.x * 0.05, b + self.x * 0.05, unit * 0.044, plate);
                ink.line(b - self.x * 0.08, b + self.x * 0.08, unit * 0.04, lamp);
            }
        }
        pod(ink, -1.);
        if flagship {
            for y in [-0.18, 0.18] {
                let gun = self.at(0.67, y, 0.15);
                ink.line(gun, gun + self.x * 0.45, unit * 0.068, dark);
                ink.line(gun, gun + self.x * 0.43, unit * 0.024, light);
                ink.disk(gun, unit * 0.085, light, hull);
            }
            let mast = self.at(-0.58, 0., 0.67);
            ink.line(self.at(-0.58, 0., 0.24), mast, 1.6, light);
            if self.running && (t * 6.).sin() > 0. {
                glow(ink, mast, 6., lamp);
            }
        }
    }
}
