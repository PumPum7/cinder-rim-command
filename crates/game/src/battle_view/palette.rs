use super::world;
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use sim::Side;

/// Shared mesh/material handles keep solids in Bevy's opaque instancing path.
#[derive(Resource)]
pub(super) struct Palette {
    pub cube: Handle<Mesh>,
    pub crystal: Handle<Mesh>,
    pub spark: Handle<Mesh>,
    sea_flash: Handle<StandardMaterial>,
    ember_flash: Handle<StandardMaterial>,
    pub ring: Handle<Mesh>,
    pub drum: Handle<Mesh>,
    pub neutral: Handle<StandardMaterial>,
    pub dark: Handle<StandardMaterial>,
    pub smoke: Handle<StandardMaterial>,
    pub flame: Handle<StandardMaterial>,
    pub charred: Handle<StandardMaterial>,
    pub hot: Handle<StandardMaterial>,
    pub violet: Handle<StandardMaterial>,
    cyan: Handle<StandardMaterial>,
    orange: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    clay: Handle<StandardMaterial>,
    gunships: [Option<WorldAssetRoot>; 2],
}

impl Palette {
    pub fn gunship(&self, side: Side) -> Option<WorldAssetRoot> {
        self.gunships[usize::from(side == Side::Synod)].clone()
    }
    pub fn flash(&self, side: Side) -> &Handle<StandardMaterial> {
        match side {
            Side::League => &self.sea_flash,
            Side::Synod => &self.ember_flash,
        }
    }
    pub fn glow(&self, side: Side) -> &Handle<StandardMaterial> {
        match side {
            Side::League => &self.cyan,
            Side::Synod => &self.orange,
        }
    }
    pub fn plate(&self, side: Side) -> &Handle<StandardMaterial> {
        match side {
            Side::League => &self.glass,
            Side::Synod => &self.clay,
        }
    }
    pub fn ring_at(&self, pos: sim::Pos, radius: f32) -> Transform {
        Transform::from_translation(world(pos, 0.038))
            .with_scale(Vec3::splat(radius))
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
    }
}

// One camera-facing fan per muzzle, with four long rays and four shorter ones.
fn spark() -> Mesh {
    let edge = |i: usize| {
        let radius = [1., 0.17, 0.58, 0.17][i % 4];
        let angle = std::f32::consts::TAU * i as f32 / 16.;
        [radius * angle.cos(), radius * angle.sin(), 0.]
    };
    let mut positions = Vec::with_capacity(48);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(48);
    for i in 0..16 {
        positions.extend([[0.; 3], edge(i), edge(i + 1)]);
        colors.extend([[1.; 4], [1., 1., 1., 0.], [1., 1., 1., 0.]]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.compute_flat_normals();
    mesh
}

fn flash(base_color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color,
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    }
}

pub(super) fn load(
    mut commands: Commands,
    session: Res<super::BattleSession>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut glow = |r, g, b| {
        mats.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(r, g, b),
            ..default()
        })
    };
    commands.insert_resource(Palette {
        // Preload before the first short camera pass; keep both roots between runs.
        gunships: if session.battle.highwater() {
            ["league_gunship", "synod_gunship"].map(|file| model(&assets, file))
        } else {
            [None, None]
        },
        cube: meshes.add(Cuboid::default()),
        crystal: meshes.add(Sphere::new(1.).mesh().ico(0).unwrap()),
        drum: meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(8)),
        ring: meshes.add(Annulus::new(0.973, 1.).mesh().resolution(72)),
        neutral: glow(1.45, 1.68, 2.),
        cyan: glow(0.15, 6., 4.),
        orange: glow(7., 1.35, 0.13),
        violet: glow(2.2, 0.9, 8.),
        hot: glow(18., 10., 2.),
        spark: meshes.add(spark()),
        sea_flash: mats.add(flash(Color::linear_rgb(0.13, 5., 3.2))),
        ember_flash: mats.add(flash(Color::linear_rgb(6., 1.15, 0.08))),
        flame: mats.add(flash(Color::linear_rgba(2.6, 0.46, 0.035, 0.42))),
        charred: mats.add(StandardMaterial {
            base_color: Color::srgb(0.11, 0.08, 0.065),
            metallic: 0.46,
            perceptual_roughness: 0.64,
            ..default()
        }),
        dark: mats.add(Color::srgb(0.048, 0.08, 0.1)),
        smoke: mats.add(StandardMaterial {
            base_color: Color::srgba(0.23, 0.25, 0.29, 0.51),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.,
            ..default()
        }),
        glass: mats.add(Color::srgb(0.49, 0.71, 0.65)),
        clay: mats.add(Color::srgb(0.55, 0.29, 0.18)),
    });
}

pub(super) fn model(server: &AssetServer, name: &str) -> Option<WorldAssetRoot> {
    let path = format!("models/{name}.glb");
    crate::ASSETS
        .join(&path)
        .is_file()
        .then(|| WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path))))
}
