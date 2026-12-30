//! Battlefield, camera, units and effects.
mod approach;
mod camera;
mod effects;
mod gunship;
mod landing;
pub(crate) use camera::Rig;
mod palette;
mod terrain;
mod units;

use crate::Screen;
use bevy::prelude::*;
use palette::{Palette, model};

pub struct BattleViewPlugin;

impl Plugin for BattleViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(Screen::Battle),
            (
                palette::load,
                (
                    terrain::spawn,
                    camera::spawn,
                    units::spawn,
                    effects::setup,
                    landing::spawn,
                ),
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                terrain::mark,
                terrain::animate,
                terrain::destroy_cover.after(terrain::animate),
                landing::fly,
                gunship::animate.before(effects::animate),
                intent,
                camera::update.in_set(crate::ui::BattleCameraInput),
                (units::update, units::animate).chain(),
                (effects::emit.after(units::update), effects::animate).chain(),
            )
                .run_if(in_state(Screen::Battle)),
        );
    }
}

use crate::session::BattleSession;

fn effect_delta(session: &BattleSession, time: &Time) -> f32 {
    if session.paused {
        0.
    } else {
        time.delta_secs().min(0.1) * session.speed
    }
}

fn world(p: sim::Pos, height: f32) -> Vec3 {
    Vec3::new(p.x, height, p.y)
}

/// Pick against both the formation centre and individual soldiers, in logical pixels.
pub fn pick_squad(
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
    session: &BattleSession,
) -> Option<sim::SquadId> {
    let distance = |pos, h| {
        camera
            .world_to_viewport(transform, world(pos, h))
            .ok()
            .map(|p| p.distance(cursor))
    };
    let mut best = None;
    let mut radius = 19.;
    for squad in session.battle.squads().iter().filter(|s| {
        s.setup.side == sim::Side::League
            && !session.battle.in_reserve(s.setup.id)
            && s.alive() > 0
            && s.exit.is_none()
            && s.carrier.is_none()
    }) {
        let h = if squad.setup.kind.is_vehicle() {
            2.
        } else {
            0.9
        };
        let soldiers = squad
            .soldiers
            .iter()
            .filter(|s| s.health > 0.)
            .map(|s| s.prev_pos + (s.pos - s.prev_pos) * session.alpha);
        for p in soldiers.chain([squad.centre()]) {
            for d in [distance(p, h), distance(p, 0.)].into_iter().flatten() {
                if d < radius {
                    radius = d;
                    best = Some(squad.setup.id);
                }
            }
        }
    }
    best
}

/// The ground marks are independent of HUD label placement. Dashes indicate intent,
/// not a path: the officer still chooses how to reach the order's destination.
fn intent(mut gizmos: Gizmos, session: Res<BattleSession>) {
    let Some(squad) = session
        .selected
        .and_then(|id| session.battle.squad(id))
        .filter(|sq| {
            !session.battle.in_reserve(sq.setup.id)
                && sq.alive() > 0
                && sq.exit.is_none()
                && sq.carrier.is_none()
        })
    else {
        return;
    };
    let colour = Color::linear_rgb(0.06, 2.1, 1.58);
    let up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    for soldier in squad.soldiers.iter().filter(|s| s.health > 0.) {
        let p = soldier.prev_pos + (soldier.pos - soldier.prev_pos) * session.alpha;
        gizmos.circle(
            Isometry3d::new(world(p, 0.07), up),
            squad.setup.stats.radius + 0.29,
            colour,
        );
    }
    let dest = match squad.order {
        sim::Order::Take(p)
        | sim::Order::Harass(p)
        | sim::Order::Hold(p)
        | sim::Order::FallBack(p) => world(p, 0.08),
    };
    gizmos.circle(Isometry3d::new(dest, up), 2.1, colour);
    let start = world(squad.centre(), 0.08);
    let heading = (dest - start).normalize_or_zero();
    let distance = dest.distance(start);
    let mut along = 4.;
    while along + 2. < distance - 6. {
        gizmos.line(
            start + heading * along,
            start + heading * (along + 2.),
            colour,
        );
        along += 3.8;
    }
    if distance > 9. {
        let lateral = heading.cross(Vec3::Y) * 1.5;
        let tip = dest - heading * 2.15;
        for side in [-1., 1.] {
            gizmos.line(tip - heading * 3. + lateral * side, tip, colour);
        }
    }
}
