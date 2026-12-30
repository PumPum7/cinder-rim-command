//! Where each ship is at any moment of a replay. For display only: no rule reads this.
use super::*;
use std::f32::consts::{PI, TAU};

/// How long a ship stays in view after it leaves the fight.
const RETIRING: f32 = 6000.0;
const ADRIFT: f32 = 3500.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipPose {
    /// The field runs from -100 to 100; retiring ships leave it. The League starts left.
    pub x: f32,
    /// From -45 to 45.
    pub y: f32,
    /// From -1, far, to 1, near.
    pub depth: f32,
    /// Radians; 0 points to positive x.
    pub heading: f32,
    pub hull: u16,
    pub present: bool,
}

fn ease(from: f32, to: f32, t: f32) -> f32 {
    let t = ((t - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl OrbitReport {
    /// Pure: any ship, at any time, in any order.
    pub fn pose(&self, ship: usize, ms: f32) -> ShipPose {
        let Some(s) = self.ships.get(ship) else {
            return ShipPose { x: 0.0, y: 0.0, depth: 0.0, heading: 0.0, hull: 0, present: false };
        };
        let ms = ms.clamp(0.0, self.duration as f32);
        let [x, y, depth] = self.place(ship, ms);
        let heading = if s.class.is_wing() {
            let (a, b) = (self.place(ship, ms - 60.0), self.place(ship, ms + 60.0));
            (b[1] - a[1]).atan2(b[0] - a[0])
        } else {
            let ahead = if s.side == Side::League { 0.0 } else { PI };
            let turned = self.retiring_since(ship).map_or(0.0, |since| ease(since, since + 3000.0, ms));
            ahead + 0.12 * (ms / 5200.0 + ship as f32 * 1.7).sin() + PI * turned
        };
        let present = match (s.fate, s.left) {
            (ShipFate::Absent, _) => false,
            (_, None) => true,
            (ShipFate::Destroyed, Some(left)) => ms < left as f32,
            (ShipFate::Captured, Some(left)) => ms < left as f32 + ADRIFT,
            (_, Some(left)) => ms < left as f32 + RETIRING,
        };
        ShipPose { x, y, depth, heading, hull: self.hull_at(ship, ms), present }
    }

    /// When a ship turned for home: hurt, or because its side did not win the orbit.
    fn retiring_since(&self, ship: usize) -> Option<f32> {
        let s = &self.ships[ship];
        match (s.fate, s.left) {
            (ShipFate::Withdrew | ShipFate::Crippled, Some(left)) => Some(left as f32),
            (ShipFate::Fighting, _) if self.control != Some(s.side) => {
                Some(self.duration.saturating_sub(clash::BREAKOFF) as f32)
            }
            _ => None,
        }
    }

    fn place(&self, ship: usize, ms: f32) -> [f32; 3] {
        let s = &self.ships[ship];
        let side = if s.side == Side::League { -1.0 } else { 1.0 };
        let mine = self.fleets.iter().filter(|f| f.side == s.side);
        let row = mine.clone().position(|f| f.id == s.fleet).unwrap_or(0) as f32;
        let lane = (row - (mine.count() as f32 - 1.0) / 2.0) * 27.0;
        // Distance behind the front, offset across it, depth.
        let (back, across, layer) = [
            (12.0, 0.0, 0.1), (2.0, -8.5, -0.35), (1.0, 8.5, 0.45), (-3.0, 1.5, 0.7), (4.0, -4.0, 0.9), (16.0, 5.0, -0.7),
        ][ship % ROSTER.len()];
        let reach = match self.stances[s.side as usize] {
            Stance::Line | Stance::Screen => 1.0,
            Stance::Press => 0.72,
            Stance::Standoff => 1.25,
        };
        let (exchange, melee) = (clash::EXCHANGE as f32, clash::MELEE as f32);
        let front = 82.0
            - (82.0 - 42.0 * reach) * ease(0.0, exchange + 2500.0, ms)
            - 20.0 * reach * ease(melee - 5000.0, melee + 7000.0, ms);
        let phase = ship as f32 * 2.399;
        let mut x = side * (front + back) + 1.6 * (ms / 3900.0 + phase).sin();
        let mut y = lane + across + 2.4 * (ms / 4700.0 + phase).cos();
        let mut depth = layer + 0.1 * (ms / 6100.0 + phase).sin();
        if s.class.is_wing() {
            // Wings leave the formation and run loops through the space between the lines.
            let out = ease(exchange - 3000.0, exchange + 3000.0, ms);
            let (period, hold) = if s.class == ShipClass::Fighters { (7300.0, 0.3) } else { (11500.0, 0.7) };
            let turn = ms / period * TAU * -side + phase;
            let centre = side * (front - 14.0).max(4.0) * hold;
            x += (centre + 24.0 * turn.cos() - x) * out;
            y += (lane * 0.8 + 7.8 * (turn * 2.0).sin() + 7.0 * turn.sin() - y) * out;
            depth += (0.8 * turn.sin() - depth) * out;
        }
        if let Some(since) = self.retiring_since(ship) {
            let run = ((ms - since) / 1000.0).max(0.0);
            x += side * run * run * 1.3;
        }
        [x.clamp(-125.0, 125.0), y.clamp(-45.0, 45.0), depth.clamp(-1.0, 1.0)]
    }
}
