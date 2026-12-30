//! Levels, limits and the hearing model. No ECS in here.
use super::UiSound;
use bevy::prelude::*;
use sim::{Pos, Side, UnitKind};

/// Distance between the fixed listener's ears, in Bevy units.
pub const EAR_GAP: f32 = 2.0;
/// With this many effects already playing, a new one starts 3 dB quieter.
pub const CROWD: f32 = 24.0;
/// Sounds quieter than this are not started.
pub const AUDIBLE: f32 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Fire(Side, UnitKind),
    ImpactGround,
    ImpactBody,
    ImpactHull,
    ImpactBlast,
    ShellLanded,
    ShipApproach,
    ShipArrival,
    Gunship,
    OrbitalWarning,
    OrbitalImpact,
    CoverCollapse,
    Heal,
    Load,
    Unload,
    Explosion,
    Step,
    Rout,
    Rally,
    ObjectiveWon,
    ObjectiveLost,
    Ui(UiSound),
}

/// Sounds in one group share a limit on simultaneous voices.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Fire,
    Impact,
    Blast,
    Descent,
    Collapse,
    Utility,
    Step,
    Signal,
    Interface,
}

impl Group {
    pub fn voices(self) -> usize {
        match self {
            Group::Fire => 10,
            Group::Impact => 6,
            Group::Blast => 3,
            Group::Descent => 4,
            Group::Collapse => 1,
            Group::Utility => 2,
            Group::Step => 3,
            Group::Signal => 3,
            Group::Interface => 4,
        }
    }
}

pub struct Spec {
    /// File name without the variation number and extension.
    pub stem: String,
    /// Files `stem_1` to `stem_n`; 0 means a single file without a number.
    pub variants: u32,
    /// Linear gain before distance and settings.
    pub volume: f32,
    /// Playback speed varies by up to this share either way.
    pub pitch: f32,
    /// Volume varies by up to this many decibels either way.
    pub level_db: f32,
    pub group: Group,
    /// Seconds before the same sound may start again.
    pub gap: f32,
}

impl Sfx {
    pub fn all() -> Vec<Sfx> {
        let mut all = Vec::new();
        for side in [Side::League, Side::Synod] {
            for kind in UnitKind::ALL {
                all.push(Sfx::Fire(side, kind));
            }
        }
        all.extend([
            Sfx::ImpactGround,
            Sfx::ImpactBody,
            Sfx::ImpactHull,
            Sfx::ImpactBlast,
            Sfx::ShellLanded,
            Sfx::ShipApproach,
            Sfx::ShipArrival,
            Sfx::Gunship,
            Sfx::OrbitalWarning,
            Sfx::OrbitalImpact,
            Sfx::CoverCollapse,
            Sfx::Heal,
            Sfx::Load,
            Sfx::Unload,
            Sfx::Explosion,
            Sfx::Step,
            Sfx::Rout,
            Sfx::Rally,
            Sfx::ObjectiveWon,
            Sfx::ObjectiveLost,
        ]);
        use UiSound::*;
        all.extend([Click, Hover, Select, Order, Deny, Pause, Resume, Open, Decision].map(Sfx::Ui));
        all
    }

    pub fn spec(self) -> Spec {
        let spec = |stem: &str, variants, volume, pitch, level_db, group, gap| Spec {
            stem: stem.to_string(),
            variants,
            volume,
            pitch,
            level_db,
            group,
            gap,
        };
        match self {
            Sfx::Fire(side, kind) => {
                let side = match side {
                    Side::League => "league",
                    Side::Synod => "synod",
                };
                let (kind, variants, volume, gap) = match kind {
                    UnitKind::Line => ("line", 3, 0.42, 0.07),
                    UnitKind::Skirmisher | UnitKind::Support => ("skirmisher", 3, 0.36, 0.06),
                    UnitKind::Heavy => ("heavy", 3, 0.50, 0.12),
                    UnitKind::Walker => ("walker", 2, 0.70, 0.30),
                    UnitKind::Carrier => ("carrier", 2, 0.38, 0.16),
                    UnitKind::Breacher => ("breacher", 2, 0.48, 0.11),
                    UnitKind::Siege => ("siege", 2, 0.68, 0.35),
                };
                spec(&format!("fire_{side}_{kind}"), variants, volume, 0.06, 2.0, Group::Fire, gap)
            }
            Sfx::ImpactGround => spec("impact_ground", 3, 0.22, 0.10, 3.0, Group::Impact, 0.09),
            Sfx::ImpactBody => spec("impact_body", 3, 0.28, 0.08, 3.0, Group::Impact, 0.09),
            Sfx::ImpactHull => spec("impact_hull", 2, 0.40, 0.06, 2.0, Group::Impact, 0.15),
            Sfx::ImpactBlast => spec("impact_blast", 2, 0.55, 0.06, 2.0, Group::Blast, 0.25),
            Sfx::ShellLanded => spec("shell_landed", 2, 0.78, 0.05, 1.0, Group::Blast, 0.30),
            Sfx::Gunship => spec("gunship_run", 0, 0.48, 0.0, 0.0, Group::Descent, 1.0),
            Sfx::ShipApproach => spec("ship_approach", 2, 0.42, 0.0, 0.0, Group::Descent, 1.0),
            Sfx::ShipArrival => spec("ship_arrival", 2, 0.56, 0.03, 1.0, Group::Descent, 0.60),
            Sfx::OrbitalWarning => spec("orbital_warning", 0, 0.44, 0.0, 0.0, Group::Descent, 1.0),
            Sfx::OrbitalImpact => spec("orbital_impact", 2, 0.68, 0.03, 0.0, Group::Descent, 1.0),
            Sfx::CoverCollapse => spec("cover_collapse", 2, 0.31, 0.07, 1.0, Group::Collapse, 0.50),
            Sfx::Heal => spec("heal", 2, 0.26, 0.04, 1.0, Group::Utility, 0.65),
            Sfx::Load => spec("load", 2, 0.44, 0.04, 1.0, Group::Utility, 0.10),
            Sfx::Unload => spec("unload", 2, 0.38, 0.04, 1.0, Group::Utility, 0.10),
            Sfx::Explosion => spec("explosion", 2, 0.90, 0.05, 1.0, Group::Blast, 0.40),
            Sfx::Step => spec("step_walker", 4, 0.34, 0.05, 2.0, Group::Step, 0.20),
            Sfx::Rout => spec("rout", 0, 0.40, 0.03, 0.0, Group::Signal, 1.5),
            Sfx::Rally => spec("rally", 0, 0.32, 0.03, 0.0, Group::Signal, 1.5),
            Sfx::ObjectiveWon => spec("objective_won", 0, 0.55, 0.0, 0.0, Group::Signal, 1.0),
            Sfx::ObjectiveLost => spec("objective_lost", 0, 0.55, 0.0, 0.0, Group::Signal, 1.0),
            Sfx::Ui(sound) => {
                let (name, volume, gap) = match sound {
                    UiSound::Click => ("click", 0.35, 0.03),
                    UiSound::Hover => ("hover", 0.15, 0.05),
                    UiSound::Select => ("select", 0.35, 0.05),
                    UiSound::Order => ("order", 0.40, 0.05),
                    UiSound::Deny => ("deny", 0.15, 0.15),
                    UiSound::Pause => ("pause", 0.35, 0.10),
                    UiSound::Resume => ("resume", 0.35, 0.10),
                    UiSound::Open => ("open", 0.30, 0.10),
                    UiSound::Decision => ("decision", 0.50, 1.0),
                };
                spec(&format!("ui_{name}"), 0, volume, 0.0, 0.0, Group::Interface, gap)
            }
        }
    }
}

/// How loud and where in the stereo field a battlefield position is heard.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    /// 0 to 1.
    pub gain: f32,
    /// -1 (left) to 1 (right).
    pub pan: f32,
}

impl Heard {
    pub const CENTRE: Heard = Heard { gain: 1.0, pan: 0.0 };
}

/// The player hears the battle from the point on the ground the camera looks at, not
/// from the camera itself, which may be a long way up.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    /// Simulation coordinates.
    pub focus: Pos,
    /// Unit vector to the camera's right, in simulation coordinates.
    pub right: Pos,
    /// Distance from the camera to the focus, in metres.
    pub range: f32,
}

impl Default for Listener {
    fn default() -> Self {
        Self { focus: Pos::default(), right: Pos::new(1.0, 0.0), range: 60.0 }
    }
}

impl Listener {
    pub fn from_camera(camera: &GlobalTransform) -> Self {
        let eye = camera.translation();
        let forward = camera.forward();
        // Looking level or upwards has no ground point; listen from below the camera.
        let reach = if forward.y < -0.05 && eye.y > 0.0 { eye.y / -forward.y } else { 0.0 };
        let focus = eye + forward * reach;
        let right = Pos::new(camera.right().x, camera.right().z).normalized();
        Self {
            focus: Pos::new(focus.x, focus.z),
            right: if right == Pos::default() { Pos::new(1.0, 0.0) } else { right },
            range: if reach > 0.0 { reach } else { eye.y.abs().max(20.0) },
        }
    }

    pub fn hear(&self, pos: Pos) -> Heard {
        let offset = pos - self.focus;
        // Half volume at this distance. A wider view hears a wider area, more quietly.
        let half = 30.0 + 0.6 * self.range;
        let falloff = 1.0 / (1.0 + (offset.length() / half).powi(2));
        let zoom = (120.0 / self.range).sqrt().clamp(0.5, 1.0);
        let across = offset.x * self.right.x + offset.y * self.right.y;
        Heard { gain: falloff * zoom, pan: (across / (20.0 + 0.7 * self.range)).clamp(-1.0, 1.0) * 0.8 }
    }
}

/// Where to put a sound relative to the fixed listener, and the gain that undoes the
/// distance loss this causes, so that a pan changes the balance but not the power.
///
/// rodio's spatial source gives each ear `min(1, 1/d²) · min(1, (d − d_other)/(4·gap) + 0.75)`
/// for ear distance `d`; this mirrors that formula (rodio 0.22, `source/spatial.rs`).
pub fn place(pan: f32) -> (Vec3, f32) {
    let x = pan.clamp(-1.0, 1.0) * EAR_GAP;
    let (left, right) = ((x + EAR_GAP / 2.0).abs(), (x - EAR_GAP / 2.0).abs());
    let ear = |own: f32, other: f32| (1.0 / (own * own)).min(1.0) * ((own - other) / (4.0 * EAR_GAP) + 0.75).min(1.0);
    let (gl, gr) = (ear(left, right), ear(right, left));
    (Vec3::new(x, 0.0, 0.0), (2.0 / (gl * gl + gr * gr)).sqrt())
}
