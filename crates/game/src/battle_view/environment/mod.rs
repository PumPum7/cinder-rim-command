//! Cosmetic only. Nothing here participates in picking, sight or pathfinding.
mod climate;
mod front;
mod ground;
mod horizon;
mod profiles;
mod sky;
mod weather;
use crate::{
    Screen,
    session::{BattleSession, SimEvent},
};
use bevy::{
    asset::RenderAssetUsages, ecs::system::SystemParam, light::NotShadowCaster, prelude::*,
    render::render_resource::PrimitiveTopology,
};
use campaign::WorldKind;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Weather {
    Salt,
    Rain,
    Drizzle,
    Cinders,
    Dust,
    Wind,
    Mist,
    Still,
    Clear,
    Vacuum,
    Snow,
    Spray,
    Soot,
}

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Flats,
    Caldera,
    Ribs,
    Paving,
    Scrap,
    Crust,
    Lagoon,
    Marsh,
    Deck,
    Heath,
    Pit,
    Pans,
}

pub(super) struct Setting {
    // sRGB: floor, depression, edge, cliff, vegetation
    earth: [u32; 5],
    // fog, dusk band, zenith, ambient fill, sun
    pub sky: [u32; 5],
    pub elevation: f32,
    weather: Weather,
    surface: Surface,
    landmark: &'static str,
    pub tall: &'static str,
    pub low: &'static str,
}

impl Setting {
    fn fog_range(&self) -> (f32, f32) {
        match self.weather {
            Weather::Vacuum => (450., 800.),
            Weather::Clear | Weather::Wind => (165., 640.),
            Weather::Mist | Weather::Soot | Weather::Cinders => (90., 425.),
            Weather::Drizzle | Weather::Rain | Weather::Snow => (95., 475.),
            _ => (140., 520.),
        }
    }

    pub fn casts_shadows(&self) -> bool {
        self.weather != Weather::Still
    }
}

impl Weather {
    fn falling(self) -> bool {
        matches!(self, Self::Drizzle | Self::Rain | Self::Snow | Self::Soot)
    }
}

// Preview art direction without changing the map, orders or simulation.
#[cfg(feature = "dev")]
pub(super) fn preview() -> Option<WorldKind> {
    use WorldKind::*;
    Some(match std::env::var("CINDER_BIOME").ok()?.as_str() {
        "ocean" => Ocean,
        "furnace" => Furnace,
        "colony" => Colony,
        "relay" => Relay,
        "mine" => Mine,
        "ruin" => Ruin,
        _ => return None,
    })
}

pub(super) fn color(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn linear(hex: u32) -> Vec3 {
    LinearRgba::from(color(hex)).to_vec3()
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f32 / u32::MAX as f32
    }
}

#[derive(Default)]
struct Batch {
    vertices: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}
impl Batch {
    fn tri(&mut self, p: [Vec3; 3], c: Vec3) {
        self.vertices.extend(p.map(|v| v.to_array()));
        self.colors.extend([c.extend(1.).to_array(); 3]);
    }
    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.compute_flat_normals();
        mesh
    }
}

pub(super) struct Scene<'a, 'w, 's> {
    pub assets: &'a AssetServer,
    pub commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    pub mats: &'a mut Assets<StandardMaterial>,
    pub half: sim::Pos,
    pub objectives: &'a [sim::Objective],
    pub low: bool,
    /// Expected battle length in seconds; daylight moves over it.
    pub length: f32,
    pub highwater: bool,
    pub setting: &'a Setting,
}
impl Scene<'_, '_, '_> {
    fn instance(
        &mut self,
        mesh: &Handle<Mesh>,
        mat: &Handle<StandardMaterial>,
        transform: Transform,
    ) -> EntityCommands<'_> {
        self.commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            transform,
            NotShadowCaster,
            DespawnOnExit(Screen::Battle),
        ))
    }
    pub fn spawn(&mut self) {
        ground::spawn(self);
        let (sky, clouds) = sky::spawn(self);
        front::spawn(self, sky, clouds);
        horizon::spawn(self);
        if !self.low {
            horizon::accents(self);
            weather::spawn(self);
        }
    }
}

#[derive(Component)]
pub(crate) struct FieldKit {
    /// Follows the weather. The camera widens it further when zoomed out.
    pub(crate) fog_range: (f32, f32),
    /// Horizontal unit vector towards the approaching storm bank.
    pub(crate) front: Vec3,
    /// 0 is clear and 1 is directly overhead.
    pub(crate) storm: f32,
    /// How far the approaching bank has risen. Leads `storm`.
    pub(crate) looming: f32,
    sky: [u32; 5],
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}
#[derive(Component)]
pub(crate) struct Scar(f32);
#[derive(Component)]
pub(crate) enum Motion {
    Wave(f32),
    Vault(Vec3),
    Cloud,
    Drift { phase: f32, weather: Weather },
    Mist { origin: Vec3, hot: bool },
    Turn(f32),
    Blink(f32),
    Sun,
    Twilight,
    Canopy,
    Bank,
    Bolt(usize),
    Gale { phase: f32, weather: Weather },
}

#[derive(SystemParam)]
pub(crate) struct Skies<'w, 's> {
    heavens: Single<'w, 's, &'static mut front::Heavens>,
    mats: ResMut<'w, Assets<StandardMaterial>>,
    lights: Query<'w, 's, &'static mut DirectionalLight, With<Motion>>,
}

type SkyCamera<'w, 's> = Single<
    'w,
    's,
    (
        Ref<'static, Transform>,
        &'static mut DistanceFog,
        &'static mut AmbientLight,
    ),
    (With<Camera3d>, Without<Motion>),
>;

#[allow(clippy::too_many_arguments)]
pub(crate) fn animate(
    mut commands: Commands,
    session: Res<BattleSession>,
    mut events: MessageReader<SimEvent>,
    mut pool: Single<&mut FieldKit>,
    skies: Skies,
    camera: SkyCamera,
    marks: Query<(Entity, &Scar)>,
    mut moving: Query<(&Motion, &mut Transform, &mut Visibility)>,
) {
    let time = (session.battle.tick() as f32 + session.alpha) / sim::TICKS_PER_SECOND as f32;
    let (eye, mut fog, mut ambient) = camera.into_inner();
    // A paused field still needs its sky repositioned when the camera moves.
    if !session.is_changed() && !eye.is_changed() && !pool.is_added() && events.is_empty() {
        return;
    }
    let Skies {
        mut heavens,
        mut mats,
        mut lights,
    } = skies;
    let climate = heavens.climate;
    let now = time + heavens.offset;
    let wind = climate.wind(now);
    let light = climate.light(now);
    let front = climate.front(now);
    let strike = climate.strike(now);
    // Fast-forward shortens every pulse, so soften it. Never freeze on a flash.
    let flash = if session.paused {
        0.
    } else {
        strike.map_or(0., |s| s.power) / session.speed.max(1.)
    };
    let tint = climate.tint(light, front.storm, flash);
    let (sun, fill) = climate.exposure(light, front.storm, flash);
    let bearing = climate.bearing();
    // The sun sinks and swings round, but never low enough to bury the lanes.
    let high = heavens.sun_height.atan2(95.2);
    let sun_height = (high * (0.62 + 0.38 * light)).max(high.min(0.42));
    let sun_bearing = 90f32.atan2(-31.) - 0.55 * (1. - light);
    let dusk = (1. - light) * (1. - 0.85 * front.storm);
    let bank = front.looming.max(front.leaving);

    let (near, far) = heavens.fog_range;
    pool.fog_range = (
        near * (1. - 0.3 * front.storm),
        far * (1. - 0.28 * front.storm),
    );
    pool.front = Quat::from_rotation_y(bearing) * Vec3::Z;
    pool.storm = front.storm;
    pool.looming = front.looming;
    let haze = linear(pool.sky[0]) * tint;
    fog.color = Color::linear_rgb(haze.x, haze.y, haze.z);
    ambient.color = color(pool.sky[3]);
    ambient.brightness = 500. * fill;
    let warmth = Vec3::new(1., 0.72, 0.5).lerp(Vec3::ONE, light);
    let beam = linear(pool.sky[4]) * warmth;
    for mut lamp in &mut lights {
        lamp.color = Color::linear_rgb(beam.x, beam.y, beam.z);
        lamp.illuminance = 9500. * sun;
    }
    heavens.paint(
        &mut mats,
        tint,
        [
            dusk * 0.8,
            front.storm * 0.86,
            bank * 0.95,
            front.storm * 0.38,
            flash,
        ],
    );
    for (motion, mut transform, mut visibility) in &mut moving {
        let mut show = |on| {
            visibility.set_if_neq(if on {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        };
        match *motion {
            Motion::Turn(phase) => transform.rotation = Quat::from_rotation_y(phase + time * 0.66),
            Motion::Blink(phase) => {
                transform.scale = Vec3::splat(if (time * 2.7 + phase).cos() > 0.68 {
                    1.5
                } else {
                    0.12
                })
            }
            Motion::Drift { phase, weather } => {
                let time = wind;
                let a = phase + time * (0.78 + phase * 0.06);
                transform.translation = if weather.falling() {
                    let speed = match weather {
                        Weather::Rain => 12.,
                        Weather::Drizzle => 6.,
                        _ => 1.6,
                    };
                    let fall = (time * speed + phase * 3.1) % 18.;
                    Vec3::new(fall * 0.24, -fall, 0.)
                } else if weather == Weather::Wind {
                    Vec3::new((time * 10. + phase * 3.1) % 18., 0., 0.)
                } else if weather == Weather::Cinders {
                    Vec3::new(a.sin(), (time * 1.3 + phase) % 6., 0.)
                } else {
                    Vec3::new(a.sin() * 2.2, a.cos() * 0.6, 0.24 * a.cos())
                };
            }
            Motion::Mist { origin, hot } => {
                let a = origin.z + time * if hot { 2.1 } else { 0.15 };
                transform.translation =
                    origin + Vec3::new(a.sin() * if hot { 0.23 } else { 14. }, a.cos() * 0.45, 0.);
                if hot {
                    transform.scale.x = 3. + (a * 1.35).sin();
                }
            }
            Motion::Sun => {
                let flat = Quat::from_rotation_y(sun_bearing) * Vec3::Z;
                let towards = flat * sun_height.cos() + Vec3::Y * sun_height.sin();
                *transform =
                    Transform::from_translation(towards * 180.).looking_at(Vec3::ZERO, Vec3::Y);
            }
            Motion::Twilight => {
                show(dusk > 0.01);
                transform.translation = eye.translation;
                transform.rotation = Quat::from_rotation_y(sun_bearing);
            }
            Motion::Canopy => {
                show(front.storm > 0.01);
                transform.translation = eye.translation;
                transform.rotation = Quat::from_rotation_y(wind * 0.006);
            }
            Motion::Bank => {
                show(bank > 0.01);
                let turn = if front.leaving > 0. { TAU / 2. } else { 0. };
                transform.translation = eye.translation;
                transform.rotation = Quat::from_rotation_y(bearing + turn);
                transform.scale.y = 0.22 + 0.78 * bank;
            }
            Motion::Bolt(shape) => {
                let hit = strike.filter(|s| s.shape == shape && flash > 0.01);
                show(hit.is_some());
                if let Some(hit) = hit {
                    transform.translation = eye.translation;
                    transform.rotation = Quat::from_rotation_y(hit.bearing);
                }
            }
            Motion::Gale { phase, weather } => {
                show(front.storm > 0.01);
                transform.translation = front::gale(weather, phase, wind);
            }
            Motion::Vault(offset) => transform.translation = eye.translation + offset,
            Motion::Cloud => {
                transform.translation = eye.translation;
                transform.rotation = Quat::from_rotation_y(time * 0.003);
            }
            Motion::Wave(phase) => {
                let a = phase + time * 1.3;
                transform.translation.z = 0.36 * a.sin();
                transform.translation.y = 0.012 * a.cos();
            }
        }
    }
    for (e, scar) in &marks {
        if scar.0 < time {
            commands.entity(e).despawn();
        }
    }
    for SimEvent(event) in events.read() {
        let machine = |id| {
            session
                .battle
                .squad(id)
                .is_some_and(|s| s.setup.stats.radius > 1.)
        };
        let (p, r) = match event.kind {
            sim::EventKind::ShellLanded { pos, radius, .. } => (pos, radius * 0.54),
            sim::EventKind::Casualty { pos, squad, .. } if machine(squad) => (pos, 2.4),
            sim::EventKind::Shot { to, squad, .. } if machine(squad) => (to, 0.84),
            _ => continue,
        };
        commands.spawn((
            Mesh3d(pool.mesh.clone()),
            MeshMaterial3d(pool.mat.clone()),
            Transform::from_xyz(p.x, 0.004, p.y)
                .with_scale(Vec3::splat(r))
                .with_rotation(Quat::from_rotation_y(time)),
            Scar(time + 65.),
            NotShadowCaster,
            DespawnOnExit(Screen::Battle),
        ));
    }
}
