//! Map, labels and hit areas share one coordinate system: logical pixels,
//! origin at the centre, north positive. Small displays scale down as a unit.
use super::{
    Action,
    ink::{self, Ink},
};
use crate::Screen;
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    sprite::Anchor,
    window::PrimaryWindow,
};

pub(super) const PANEL: f32 = 324.;
pub(super) const HEADER: f32 = 68.;
pub(super) const FOOT: f32 = 44.;
pub(super) const LEAGUE: Color = Color::srgb_u8(100, 235, 226);
pub(super) const SYNOD: Color = Color::srgb_u8(255, 172, 99);
pub(super) const WHITE: Color = Color::srgb_u8(232, 246, 255);
pub(super) const QUIET: Color = Color::srgb_u8(171, 198, 216);
pub(super) const NAVY: Color = Color::srgb_u8(9, 23, 36);
pub(super) const BLUE: Color = Color::srgb_u8(24, 51, 71);

#[derive(Component)]
pub(super) struct Sky;
#[derive(Component)]
pub(super) struct Layer;
#[derive(Component)]
pub(super) struct Caption(usize);

pub(super) fn setup(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut chart: ResMut<Chart>,
) {
    if chart.cast.is_empty() {
        // Index only names. The sprite owns its high-resolution image while on screen.
        for entry in std::fs::read_dir(crate::ASSETS.join("portraits"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "png")
                && let Some(key) = path.file_stem().and_then(|s| s.to_str())
            {
                chart.cast.insert(key.to_owned());
            }
        }
    }
    let scoped = DespawnOnExit(*screen.get());
    commands.spawn((Camera2d, scoped.clone()));
    let paint = MeshMaterial2d(materials.add(ColorMaterial::default()));
    commands.spawn((
        Sky,
        Mesh2d(meshes.add(ink::sky())),
        paint.clone(),
        Transform::from_xyz(0., 0., -2.),
        scoped.clone(),
    ));
    commands.spawn((
        Layer,
        Mesh2d(meshes.add(Rectangle::new(1., 1.))),
        paint,
        scoped,
    ));
}

struct Label {
    text: String,
    pos: Vec2,
    size: f32,
    color: Color,
    anchor: Anchor,
}

#[derive(Resource, Default)]
pub(super) struct Chart {
    pub ink: Ink,
    pub half: Vec2,
    pub mouse: Option<Vec2>,
    pub hover: Option<Action>,
    pub focus: Option<Action>,
    tour_bar: bool,
    pub shift: Vec2,
    pub zoom: f32,
    scale: f32,
    drag: Option<Vec2>,
    labels: Vec<Label>,
    cast: std::collections::HashSet<String>,
    portraits: Vec<Poster>,
}

impl Chart {
    pub fn reset(&mut self) {
        self.shift = Vec2::ZERO;
        self.zoom = 1.;
    }
    pub fn chart_area(&self) -> Rect {
        Rect::from_corners(-self.half + Vec2::Y * FOOT, self.half - vec2(PANEL, HEADER))
    }
    pub fn viewport(&self) -> Rect {
        let mut area = self.chart_area();
        if self.tour_bar {
            area.max.y -= super::tour::HEIGHT;
        }
        area
    }
    pub fn project(&self, pos: sim::Pos) -> Vec2 {
        let area = self.viewport();
        let fit = ((area.size() - vec2(96., 88.)) / vec2(200., 120.)).min_element();
        area.center() + self.shift + vec2(pos.x, pos.y) * fit * self.zoom
    }
    pub fn rect(&mut self, r: Rect, c: Color) {
        self.ink.line(
            vec2(r.min.x, r.center().y),
            vec2(r.max.x, r.center().y),
            r.height(),
            c,
        );
    }
    pub fn label(&mut self, pos: Vec2, size: f32, color: Color, text: impl Into<String>) {
        self.labels.push(Label {
            text: text.into(),
            pos,
            size,
            color,
            anchor: Anchor::CENTER_LEFT,
        });
    }
    pub fn center(&mut self, pos: Vec2, size: f32, color: Color, text: impl Into<String>) {
        self.labels.push(Label {
            text: text.into(),
            pos,
            size,
            color,
            anchor: Anchor::CENTER,
        });
    }
    pub fn button(&mut self, r: Rect, action: Action, text: impl Into<String>, primary: bool) {
        let hot = self.mouse.is_some_and(|p| r.contains(p));
        if hot {
            self.hover = Some(action);
        }
        let bg = match (hot, primary) {
            (true, true) => WHITE,
            (false, true) => LEAGUE,
            (true, false) => Color::srgb_u8(42, 85, 110),
            _ => BLUE,
        };
        if self.focus == Some(action) {
            self.rect(r.inflate(3.), super::tour::GOLD);
        }
        self.rect(r, bg);
        self.center(r.center(), 16., if primary { NAVY } else { WHITE }, text);
    }
}

pub(super) fn navigate(
    mut chart: ResMut<Chart>,
    panel: Res<super::mixer::Panel>,
    desk: Res<super::Desk>,
    window: Single<&Window, With<PrimaryWindow>>,
    (keys, buttons): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    wheel: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
) {
    let c = &mut *chart;
    c.scale = (window.size() / vec2(1200., 740.))
        .min_element()
        .clamp(0.01, 1.);
    c.half = window.size() / (2. * c.scale);
    c.mouse = window
        .cursor_position()
        .map(|pos| (pos / c.scale - c.half) * vec2(1., -1.));
    c.hover = None;
    c.focus = None;
    c.tour_bar = desk.tour.on_chart(desk.page);
    c.labels.clear();
    c.portraits.clear();
    if c.half.min_element() <= 0. {
        c.half = vec2(600., 370.);
    }
    if super::mixer::open(panel) || !desk.page.shows_map() {
        c.drag = None;
        return;
    }
    let area = c.viewport();
    if c.zoom == 0. || keys.just_pressed(KeyCode::Home) {
        c.reset();
    }
    if let Some(mouse) = c.mouse.filter(|&p| area.contains(p)) {
        let delta = wheel.delta.y
            * match wheel.unit {
                MouseScrollUnit::Line => 0.12,
                MouseScrollUnit::Pixel => 0.003,
            };
        let new_zoom = (c.zoom * delta.exp()).clamp(1., 3.2);
        let offset = mouse - area.center();
        c.shift = offset + (c.shift - offset) * (new_zoom / c.zoom);
        c.zoom = new_zoom;
        if buttons.pressed(MouseButton::Middle) {
            if let Some(last) = c.drag.replace(mouse) {
                c.shift += mouse - last;
            }
        } else {
            c.drag = None;
        }
    } else {
        c.drag = None;
    }
    let held = |k| u8::from(keys.pressed(k)) as f32;
    c.shift += vec2(
        held(KeyCode::KeyA) - held(KeyCode::KeyD),
        held(KeyCode::KeyS) - held(KeyCode::KeyW),
    ) * time.delta_secs()
        * 540.;
    let limit = area.size() * (c.zoom * 0.5 - 0.18);
    c.shift = c.shift.clamp(-limit.abs(), limit.abs());
}

type Captions<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Caption,
        &'static mut Text2d,
        &'static mut TextFont,
        &'static mut TextColor,
        &'static mut Transform,
        &'static mut Anchor,
    ),
    (Without<Layer>, Without<Sky>),
>;

pub(super) fn paint(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    mut chart: ResMut<Chart>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut layer: Single<(&Mesh2d, &mut Transform), With<Layer>>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<Layer>)>,
    mut labels: Captions,
) {
    let c = &mut *chart;
    let scale = (c.half / vec2(930., 550.)).max_element() * c.scale;
    sky.scale = Vec3::splat(scale);
    sky.translation = (c.shift * 0.048 * c.scale).extend(-2.);
    layer.1.scale = Vec3::splat(c.scale);
    *meshes.get_mut(&layer.0.0).unwrap() = std::mem::take(&mut c.ink).finish();
    let transform = |l: &Label| {
        Transform::from_translation((l.pos * c.scale).round().extend(2.))
            .with_scale(Vec3::splat(c.scale))
    };
    let mut count = 0;
    for (entity, index, mut text, mut font, mut color, mut pose, mut anchor) in &mut labels {
        let Some(l) = c.labels.get(index.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        if text.0 != l.text {
            text.0.clone_from(&l.text);
        }
        if font.font_size != FontSize::Px(l.size) {
            font.font_size = FontSize::Px(l.size);
        }
        color.set_if_neq(TextColor(l.color));
        pose.set_if_neq(transform(l));
        anchor.set_if_neq(l.anchor);
        count += 1;
    }
    for (i, l) in c.labels.iter().enumerate().skip(count) {
        commands.spawn((
            Caption(i),
            Text2d::new(&l.text),
            TextFont {
                font_size: FontSize::Px(l.size),
                ..default()
            },
            TextColor(l.color),
            transform(l),
            l.anchor,
            DespawnOnExit(*screen.get()),
        ));
    }
}

#[derive(Component, Clone, PartialEq)]
pub(super) struct Poster {
    image: String,
    pos: Vec2,
    size: Vec2,
}

impl Chart {
    pub fn illustrated(&self, name: &str) -> bool {
        self.cast.contains(&super::dispatch::slug(name))
    }

    pub fn poster(&mut self, name: &str, suffix: &str, p: Vec2, height: f32, color: Color) {
        let key = super::dispatch::slug(name);
        let Some(image) = self
            .cast
            .get(&format!("{key}{suffix}"))
            .or_else(|| self.cast.get(&key))
            .cloned()
        else {
            return;
        };
        let size = vec2(0.8, 1.) * height;
        self.rect(Rect::from_center_size(p, size + Vec2::splat(4.)), color);
        self.portraits.push(Poster {
            image,
            pos: (p * self.scale).round(),
            size: size * self.scale,
        });
    }
}

pub(super) fn posters(
    mut commands: Commands,
    chart: Res<Chart>,
    current: Query<(Entity, &Poster)>,
    assets: Res<AssetServer>,
) {
    let mut desired = chart.portraits.clone();
    for (entity, existing) in &current {
        if let Some(i) = desired.iter().position(|p| p == existing) {
            desired.swap_remove(i);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for poster in desired {
        commands.spawn((
            Sprite {
                image: assets.load(format!("portraits/{}.png", poster.image)),
                custom_size: Some(poster.size),
                ..default()
            },
            Transform::from_translation(poster.pos.extend(1.)),
            poster,
            DespawnOnExit(Screen::Galaxy),
        ));
    }
}
