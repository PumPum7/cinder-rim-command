//! Weather and daylight as pure functions of battle time. Pausing, restarting
//! and changing the game speed therefore need no state of their own.
use super::Weather;
use bevy::prelude::Vec3;
use std::f32::consts::TAU;

const CYCLE: f32 = 260.;
const SLOT: f32 = 11.;

#[derive(Clone, Copy)]
pub(super) struct Climate {
    pub weather: Weather,
    pub seed: f32,
    /// When the first bank appears, in seconds.
    pub first: f32,
    /// Seconds from the authored light to dusk, or back from it at dawn.
    pub length: f32,
    pub fixed_sun: bool,
    /// How much this sky can darken before units stop reading against it.
    pub depth: f32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Front {
    pub looming: f32,
    pub storm: f32,
    pub leaving: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Strike {
    pub shape: usize,
    pub bearing: f32,
    pub power: f32,
}

pub(super) fn ramp(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Climate {
    fn hash(&self, n: f32) -> f32 {
        ((n * 12.9898 + self.seed * 78.233).sin() * 4375.85).rem_euclid(1.)
    }

    /// 1 is the world's authored light and 0 is dusk.
    pub fn light(&self, time: f32) -> f32 {
        if self.fixed_sun {
            return 1.;
        }
        let day = ramp(0., self.length, time);
        if self.seed > 0.5 { day } else { 1. - day }
    }

    pub fn front(&self, time: f32) -> Front {
        let age = time - self.first;
        if !self.weather.has_front() || age < 0. {
            return Front::default();
        }
        let t = age % CYCLE;
        Front {
            looming: ramp(0., 45., t) * (1. - ramp(66., 92., t)),
            storm: ramp(28., 68., t) * (1. - ramp(118., 155., t)),
            leaving: ramp(115., 140., t) * (1. - ramp(165., 215., t)),
        }
    }

    /// Azimuth of the approaching bank. Always upwind of the drifting rain.
    pub fn bearing(&self) -> f32 {
        -0.53 + (self.seed - 0.5) * 0.5
    }

    /// Gusts stretch time but never run it backwards.
    pub fn wind(&self, time: f32) -> f32 {
        time + 3. * (time * 0.11).sin()
    }

    /// One pulse per strike and at least six seconds between strikes: no strobe.
    pub fn strike(&self, time: f32) -> Option<Strike> {
        if !self.weather.thunders() {
            return None;
        }
        let slot = (time / SLOT).floor();
        let start = slot * SLOT + self.hash(slot) * 4.;
        let age = time - start;
        if !(0. ..=0.9).contains(&age) {
            return None;
        }
        let front = self.front(start);
        let energy = front.looming.max(front.storm).max(front.leaving);
        if energy < 0.55 {
            return None;
        }
        let roll = self.hash(slot + 0.37);
        let bearing = if front.storm > 0.8 {
            roll * TAU
        } else {
            let away = if front.leaving > front.looming {
                TAU / 2.
            } else {
                0.
            };
            self.bearing() + away + (roll - 0.5) * 1.5
        };
        Some(Strike {
            shape: (self.hash(slot + 0.71) * 3.) as usize % 3,
            bearing,
            power: energy * (age / 0.06).min(1.) * (-age * 5.5).exp(),
        })
    }

    /// Multiplies the sky and the distance fog alike, so the horizon has no seam.
    pub fn tint(&self, light: f32, storm: f32, flash: f32) -> Vec3 {
        let dusk = Vec3::new(0.68, 0.57, 0.69).lerp(Vec3::ONE, light);
        let shade = Vec3::ONE.lerp(self.weather.cast(), storm);
        let tint = Vec3::ONE
            .lerp(dusk * shade, self.depth)
            .max(Vec3::splat(0.42));
        tint + Vec3::new(0.3, 0.34, 0.42) * flash
    }

    /// Relative strength of sunlight and ambient fill. The fill rises as the sun
    /// goes, so squads stay readable through the worst of a storm.
    pub fn exposure(&self, light: f32, storm: f32, flash: f32) -> (f32, f32) {
        (
            (0.7 + 0.3 * light) * (1. - 0.42 * storm),
            1. + 0.2 * (1. - light) + 0.42 * storm + 0.3 * flash,
        )
    }
}

impl Weather {
    pub(super) fn has_front(self) -> bool {
        !matches!(self, Self::Still | Self::Clear | Self::Vacuum)
    }

    fn thunders(self) -> bool {
        matches!(
            self,
            Self::Rain | Self::Cinders | Self::Soot | Self::Dust | Self::Wind
        )
    }

    fn cast(self) -> Vec3 {
        match self {
            Self::Rain | Self::Drizzle | Self::Spray => Vec3::new(0.6, 0.66, 0.74),
            Self::Dust => Vec3::new(0.98, 0.76, 0.54),
            Self::Wind => Vec3::new(0.84, 0.75, 0.66),
            Self::Salt => Vec3::new(0.9, 0.87, 0.82),
            Self::Cinders | Self::Soot => Vec3::new(0.72, 0.58, 0.54),
            Self::Snow => Vec3::new(0.95, 1., 1.06),
            Self::Mist => Vec3::splat(0.95),
            Self::Still | Self::Clear | Self::Vacuum => Vec3::ONE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn climate(weather: Weather, seed: f32) -> Climate {
        Climate {
            weather,
            seed,
            first: 45. + 30. * seed,
            length: 300.,
            fixed_sun: false,
            depth: 1.,
        }
    }

    #[test]
    fn bank_looms_before_the_storm_and_the_sky_clears() {
        for seed in [0., 0.4, 1.] {
            let c = climate(Weather::Rain, seed);
            assert_eq!(c.front(40.), Front::default());
            let first = |f: fn(Front) -> f32| (0..300).find(|t| f(c.front(*t as f32)) > 0.5);
            let (bank, storm) = (first(|f| f.looming).unwrap(), first(|f| f.storm).unwrap());
            assert!((15..40).contains(&(storm - bank)), "{bank} {storm}");
            assert_eq!(c.front(45. + 30. * seed + 220.), Front::default());
            // One bank mesh serves both directions, so it must vanish before it turns.
            for t in 0..2400 {
                let f = c.front(t as f32 / 4.);
                assert!(f.looming.min(f.leaving) == 0.);
            }
        }
        assert_eq!(climate(Weather::Vacuum, 0.2).front(130.), Front::default());
    }

    #[test]
    fn changes_are_gradual_and_the_field_stays_lit() {
        for weather in [Weather::Rain, Weather::Dust, Weather::Snow, Weather::Soot] {
            for seed in [0.1, 0.9] {
                let c = climate(weather, seed);
                let at = |t: f32| {
                    let (light, storm) = (c.light(t), c.front(t).storm);
                    (c.tint(light, storm, 0.), c.exposure(light, storm, 0.))
                };
                for i in 0..6000 {
                    let t = i as f32 / 10.;
                    let (tint, (sun, fill)) = at(t);
                    let (next, (next_sun, _)) = at(t + 0.1);
                    assert!((next - tint).abs().max_element() < 0.004);
                    assert!((next_sun - sun).abs() < 0.004);
                    assert!(tint.min_element() >= 0.42 && sun >= 0.4 && fill >= 1.);
                    assert!(c.wind(t + 0.1) > c.wind(t));
                }
            }
        }
    }

    #[test]
    fn lightning_never_strobes() {
        for seed in [0.05, 0.35, 0.65, 0.95] {
            let c = climate(Weather::Rain, seed);
            let mut starts: Vec<f32> = Vec::new();
            let mut lit = false;
            for i in 0..60_000 {
                let t = i as f32 / 100.;
                let now = c.strike(t);
                if now.is_some() && !lit {
                    starts.push(t);
                }
                assert!(now.is_none_or(|s| s.power <= 1. && s.shape < 3));
                lit = now.is_some();
            }
            assert!(starts.len() > 8, "{}", starts.len());
            assert!(starts.windows(2).all(|w| w[1] - w[0] >= 6.));
        }
        assert!((0..600).all(|t| climate(Weather::Snow, 0.3).strike(t as f32).is_none()));
    }
}
