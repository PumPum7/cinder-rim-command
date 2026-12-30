//! Battle interface. Commits League orders and answers to the battle.
mod board;
mod coach;
mod dialog;
pub(crate) mod dispatch;
mod guide;
pub(crate) mod icons;
mod markers;
mod orders;
mod portraits;
mod strike;
mod traffic;

use crate::{
    Screen,
    session::{BattleSession, SimEvent},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use board::{Field, control, label, panel};
use orders::{Intent, selected};
use sim::{Order, Pos, Side, Squad, SquadId};

pub struct UiPlugin;

// Check the gate after opening and before dismissing a modal, so neither
// frame can pass a key or wheel movement to the battlefield camera.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BattleCameraInput;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Battle), board::spawn)
            .configure_sets(
                Update,
                BattleCameraInput
                    .after(dialog::show)
                    .before(dialog::respond)
                    .run_if(|hud: Option<Res<Hud>>| hud.is_some_and(|h| h.modal.is_none())),
            )
            .add_systems(
                Update,
                (
                    fit,
                    dialog::show,
                    orders::input,
                    dialog::respond,
                    traffic::update,
                    strike::update,
                    board::update,
                    coach::update,
                    board::highlight,
                    portraits::update,
                )
                    .chain()
                    .run_if(in_state(Screen::Battle)),
            )
            .add_systems(
                PostUpdate,
                markers::project
                    .after(TransformSystems::Propagate)
                    .before(bevy::ui::UiSystems::Layout)
                    .run_if(in_state(Screen::Battle)),
            )
            .add_systems(OnExit(Screen::Battle), cleanup);
    }
}

#[derive(Resource, Default)]
struct Hud {
    armed: Option<Intent>,
    coach: coach::Coach,
    suggested: Option<Hit>,
    // New orders are processed on the next simulation tick, which can be delayed by pause.
    issued_at: std::collections::HashMap<SquadId, u32>,
    log: traffic::Traffic,
    modal: Option<dialog::Modal>,
    original_scale: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Hit {
    Panel,
    Select(SquadId),
    Tag(SquadId),
    Arm(Intent),
    Cancel,
    Pause,
    Speed,
    Traffic,
    Guide,
    HideTips,
    Overview,
    Objective(usize),
    Modal,
}

fn fit(window: Single<&Window, With<bevy::window::PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let target = (window.width() / 1280.)
        .min(window.height() / 800.)
        .clamp(0.35, 1.);
    if scale.0 != target {
        scale.0 = target;
    }
}

fn cleanup(mut commands: Commands, hud: Res<Hud>, mut scale: ResMut<UiScale>) {
    scale.0 = hud.original_scale;
    commands.remove_resource::<Hud>();
}

const NAVY: Color = Color::srgba_u8(9, 23, 36, 236);
const SLATE: Color = Color::srgb_u8(24, 51, 71);
const RULE: Color = Color::srgb_u8(54, 91, 112);
const INK: Color = Color::srgb_u8(232, 246, 255);
const MUTED: Color = Color::srgb_u8(171, 198, 216);
const CYAN: Color = Color::srgb_u8(100, 235, 226);
const AMBER: Color = Color::srgb_u8(255, 172, 99);

fn tint(side: Side) -> Color {
    match side {
        Side::League => CYAN,
        Side::Synod => AMBER,
    }
}
fn faction(side: Side) -> &'static str {
    match side {
        Side::League => "Tidal League",
        Side::Synod => "Cinder Synod",
    }
}
/// Public battlefield conditions, not scheduled enemy movements or targets.
fn operations(battle: &sim::Battle) -> Option<String> {
    let mut obstacles = 0..battle.terrain().obstacles.len();
    let ruins = obstacles
        .clone()
        .filter(|&i| battle.cover_destroyed(i))
        .count();
    let fire = match battle.orbital_support() {
        [true, true] => "both sides",
        [true, false] => "League",
        [false, true] => "Synod",
        [false, false] if ruins == 0 && !obstacles.any(|i| battle.is_structure(i)) => return None,
        [false, false] => "none",
    };
    Some(format!("Orbital: {fire}   Ruins: {ruins}"))
}

fn formation_name(battle: &sim::Battle, squad: &Squad) -> String {
    battle
        .variant(squad.setup.id)
        .map_or_else(|| format!("{:?}", squad.setup.kind), str::to_owned)
}

// Use the nearest numbered point as a landmark, independent of camera angle.
fn near(battle: &sim::Battle, pos: Pos) -> String {
    battle
        .objectives()
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| pos.distance(a.pos).total_cmp(&pos.distance(b.pos)))
        .map_or_else(String::new, |(i, _)| format!(" near {:02}", i + 1))
}

fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
