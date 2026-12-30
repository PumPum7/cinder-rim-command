mod audio;
mod battle_view;
mod galaxy;
mod paths;
mod session;
mod ui;

use bevy::prelude::*;

/// Which screen is active.
#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    Start,
    Battle,
    Galaxy,
}

use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use std::{collections::VecDeque, path::PathBuf};

use paths::ASSETS;

#[derive(Resource, Default)]
struct Capture {
    times: VecDeque<f32>,
    out: PathBuf,
    frames: Vec<f32>,
    pending: bool,
    start: Option<std::time::Instant>,
    update: Vec<f32>,
}

#[derive(Resource)]
struct CinematicStart;

#[derive(Resource)]
struct OpeningDistance(f32);

fn main() -> Result<(), String> {
    let mut scenario = None;
    let mut battle_seed = None;
    let mut cinematic = false;
    let mut present_mode = bevy::window::PresentMode::default();
    let mut distance = None;
    let mut follow = None;
    let mut resolution = bevy::window::WindowResolution::default();
    let mut screen = Screen::Start;
    let mut exercise = false;
    let mut capture = Capture::default();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        // Older Launch Services launches can include a process serial number.
        if cfg!(target_os = "macos") && flag.starts_with("-psn_") {
            continue;
        }
        if flag == "--cinematic" {
            cinematic = true;
            continue;
        }
        let value = args
            .next()
            .ok_or_else(|| format!("Missing value after {flag}"))?;
        match flag.as_str() {
            "--screen" => {
                exercise = value == "orbit";
                screen = match value.as_str() {
                    "start" => Screen::Start,
                    "galaxy" | "orbit" => Screen::Galaxy,
                    "battle" => Screen::Battle,
                    _ => return Err(format!("Unknown screen {value}")),
                }
            }
            "--scenario" => scenario = Some(value),
            "--seed" => {
                battle_seed = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "Expected a non-negative battle seed")?,
                );
            }
            "--vsync" if value == "off" => present_mode = bevy::window::PresentMode::AutoNoVsync,
            "--vsync" if value == "on" => present_mode = bevy::window::PresentMode::AutoVsync,
            "--distance" => {
                distance = Some(
                    value
                        .parse::<f32>()
                        .ok()
                        .filter(|n| (6.0..=210.).contains(n))
                        .ok_or("Expected a camera distance between 6 and 210 metres")?,
                )
            }
            "--follow" => {
                follow = Some(
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("Expected a League roster number")?,
                );
            }
            "--size" => {
                let pixels = |n: &str| {
                    n.parse::<u32>()
                        .ok()
                        .filter(|v| *v > 0)
                        .ok_or_else(|| format!("Invalid size {value}"))
                };
                let (w, h) = value.split_once('x').ok_or("Expected WIDTHxHEIGHT")?;
                resolution = bevy::window::WindowResolution::new(pixels(w)?, pixels(h)?)
                    .with_scale_factor_override(1.0);
            }
            "--out" => capture.out = value.into(),
            "--shots" => {
                for t in value.split(',') {
                    let time = t
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite() && *v >= 0.)
                        .ok_or_else(|| format!("Invalid shot time {t}"))?;
                    capture.times.push_back(time);
                }
            }
            _ => {
                return Err("Usage: game [--screen start|galaxy|battle|orbit] [--scenario specialists|descent|highwater] [--cinematic] [--seed 1] [--follow 2] [--distance 52] [--vsync on|off] [--shots 3,8] [--size WIDTHxHEIGHT] [--out DIR]".into());
            }
        }
    }
    if cinematic && (screen != Screen::Battle || follow.is_some()) {
        return Err(
            "--cinematic requires --screen battle and cannot be combined with --follow".into(),
        );
    }
    if exercise && (scenario.is_some() || follow.is_some() || distance.is_some()) {
        return Err("Ground battle options cannot be used with --screen orbit".into());
    }
    if battle_seed.is_some() && screen != Screen::Battle && !exercise {
        return Err(
            "--seed requires --screen battle or orbit; choose campaign seeds in the start menu"
                .into(),
        );
    }
    let title = include_str!("../../../assets/text/game.txt")
        .lines()
        .skip_while(|line| *line != "[game.title]")
        .skip(1)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or("League / Synod");
    if !ASSETS.join("models").is_dir()
        || !ASSETS.join("portraits").is_dir()
        || !ASSETS.join("audio").is_dir()
    {
        return Err(format!("Missing game assets in {}", ASSETS.display()));
    }
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: ASSETS.to_str().ok_or("Invalid asset path")?.into(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    resolution,
                    present_mode,
                    title: title.into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_state(screen)
    .add_plugins((
        session::SessionPlugin,
        battle_view::BattleViewPlugin,
        galaxy::GalaxyPlugin,
        ui::UiPlugin,
        audio::GameAudioPlugin,
    ));
    if exercise {
        galaxy::exercise(&mut app, battle_seed.unwrap_or(1));
    } else if scenario.is_some() || battle_seed.is_some() {
        let name = scenario.as_deref().unwrap_or("first");
        let setup = sim::data::scenario(name).ok_or_else(|| format!("Unknown scenario {name}"))?;
        app.insert_resource(session::BattleSession::new(setup, battle_seed.unwrap_or(1)));
    }
    if cinematic {
        app.insert_resource(CinematicStart);
    }
    if let Some(d) = distance {
        app.insert_resource(OpeningDistance(d));
    }
    if let Some(slot) = follow {
        let mut session = app.world_mut().resource_mut::<session::BattleSession>();
        let squad = session
            .battle
            .squads()
            .iter()
            .filter(|s| s.setup.side == sim::Side::League)
            .nth(slot - 1)
            .ok_or("No League squad at that slot")?;
        if session.battle.in_reserve(squad.setup.id) {
            return Err("Cannot follow a squad before its dropship arrives".into());
        }
        session.selected = Some(squad.setup.id);
    }
    if !capture.times.is_empty() {
        if capture.out.as_os_str().is_empty() {
            capture.out = paths::data_dir()
                .map_err(|e| e.to_string())?
                .join("screenshots");
        }
        std::fs::create_dir_all(&capture.out).map_err(|e| e.to_string())?;
        capture.times.make_contiguous().sort_by(f32::total_cmp);
        app.insert_resource(capture)
            .add_systems(First, |mut job: ResMut<Capture>| {
                job.start = Some(std::time::Instant::now())
            })
            .add_systems(Last, capture_frame);
    }
    // The last window reference must drop on the AppKit thread, after Bevy
    // joins its renderer. Otherwise closing during a render can deadlock.
    #[cfg(target_os = "macos")]
    let _window_lifetime = {
        let world = app.world_mut();
        world
            .query_filtered::<&bevy::window::RawHandleWrapperHolder, With<bevy::window::PrimaryWindow>>()
            .single(world)
            .ok()
            .cloned()
    };
    app.run();
    Ok(())
}

fn capture_frame(
    mut commands: Commands,
    mut job: ResMut<Capture>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    mut exit: MessageWriter<AppExit>,
) {
    if job.pending {
        return;
    }
    if time.elapsed_secs() > 1. {
        job.frames.push(real.delta_secs() * 1000.);
        let update = job.start.unwrap().elapsed().as_secs_f32() * 1000.;
        job.update.push(update);
    }
    let Some(&next) = job.times.front() else {
        if !job.frames.is_empty() {
            job.frames.sort_by(f32::total_cmp);
            job.update.sort_by(f32::total_cmp);
            let n = job.frames.len();
            info!(
                "CPU First to Last: median {:.2} ms, p95 {:.2} ms",
                job.update[n / 2],
                job.update[n * 95 / 100]
            );
            info!(
                "{n} frames: median {:.2} ms, p95 {:.2} ms",
                job.frames[n / 2],
                job.frames[n * 95 / 100]
            );
        }
        exit.write(AppExit::Success);
        return;
    };
    if time.elapsed_secs() >= next {
        job.times.pop_front();
        job.pending = true;
        let path = job.out.join(format!("{:?}-{next:.3}.png", screen.get()));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path))
            .observe(|_: On<ScreenshotCaptured>, mut job: ResMut<Capture>| job.pending = false);
    }
}
