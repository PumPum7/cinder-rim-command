//! Campaign chart, controls and battle hand-off. Rules stay in `campaign`.
mod admiralty;
mod briefing;
mod chart;
mod chronicle;
mod council;
mod desk;
mod dilemmas;
mod dispatch;
mod embassy;
mod homefront;
mod industry;
mod ink;
mod intelligence;
mod letters;
mod map;
mod mixer;
mod orbit;
mod panel;
mod quarters;
mod records;
mod slot;
mod start;
mod survey;
mod tour;
mod worlds;

use crate::Screen;
use bevy::prelude::*;
use desk::{Action, Desk, Page, verdict};

pub struct GalaxyPlugin;

#[derive(Resource, Default)]
pub(crate) struct OrbitPlayback(pub bool);

pub(crate) fn exercise(app: &mut App, seed: u64) {
    app.insert_resource(Desk::exercise(seed));
}

impl Plugin for GalaxyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OrbitPlayback>()
            .init_resource::<chart::Chart>()
            .init_resource::<mixer::Panel>()
            .init_resource::<Desk>()
            .add_systems(OnEnter(Screen::Start), chart::setup)
            .add_systems(
                OnExit(Screen::Galaxy),
                |mut playback: ResMut<OrbitPlayback>| playback.0 = false,
            )
            .add_systems(
                Update,
                (
                    chart::navigate,
                    start::menu.run_if(not(mixer::open)),
                    mixer::show,
                    chart::paint,
                )
                    .chain()
                    .run_if(in_state(Screen::Start)),
            )
            .add_systems(
                OnEnter(Screen::Galaxy),
                (chart::setup, desk::return_to_chart),
            )
            .add_systems(
                Update,
                (
                    chart::navigate,
                    (desk::tick_replay, desk::draw, desk::interact)
                        .chain()
                        .run_if(not(mixer::open)),
                    mixer::show,
                    chart::paint,
                    chart::posters,
                )
                    .chain()
                    .run_if(in_state(Screen::Galaxy)),
            );
    }
}

/// Present when a battle must return its result to the campaign.
#[derive(Resource)]
pub(crate) struct InCampaign(campaign::BattleId, campaign::WorldKind, String);

impl InCampaign {
    /// A lane battle takes place on a waystation, with no planetary profile.
    pub(crate) fn world_name(&self) -> &str {
        &self.2
    }

    pub(crate) fn ground(&self) -> campaign::WorldKind {
        self.1
    }
}

fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}
