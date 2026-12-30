//! Generates every sound in the game and measures the finished files.
//!
//!   audio-gen tide <dir>              writes only Highwater, orbit and gunship
//!   audio-gen descent <dir>           writes only dropship, orbital and cover effects
//!   audio-gen specialists <dir>       writes only specialist effects
//!   audio-gen render <dir>            writes 16-bit 48 kHz WAV files
//!   audio-gen measure <dir>           prints a Markdown table for the WAV files in <dir>
mod dsp;
mod measure;
mod music;
mod sfx;
mod wav;

use dsp::*;
use sfx::Kind;
use std::path::Path;

/// Loops are named here so that `measure` knows where to look for a seam.
const LOOPS: [&str; 5] = ["music_battle", "music_galaxy", "music_highwater", "music_orbit", "amb_battlefield"];

/// Effects are levelled by peak. Runtime volumes in the game set the mix.
const EFFECT_PEAK_DB: f32 = -3.0;
const TRUE_PEAK_CEILING_DB: f32 = -2.0;

fn write_effect(dir: &Path, name: &str, mut buf: Vec<f32>) {
    let gain = from_db(EFFECT_PEAK_DB) / peak(&buf);
    buf.iter_mut().for_each(|s| *s *= gain);
    wav::write(&dir.join(format!("{name}.wav")), SR as u32, &[&buf]).expect("write");
}

/// Long material is levelled by loudness, then lowered if its peak passes the ceiling.
fn write_stereo(dir: &Path, name: &str, mut st: St, target_lufs: f32) {
    let as_wav = |st: &St| wav::Wav {
        rate: SR as u32,
        channels: vec![st.l.iter().map(|&s| wav::quantise(s)).collect(), st.r.iter().map(|&s| wav::quantise(s)).collect()],
    };
    // Measure at a safe level first so that quantising cannot clip.
    st.gain(0.25 / st.peak());
    let first = measure::measure(&as_wav(&st), false);
    let lufs = first.lufs.expect("long enough to measure");
    let gain = (target_lufs - lufs).min(TRUE_PEAK_CEILING_DB - first.true_peak);
    st.gain(from_db(gain));
    wav::write(&dir.join(format!("{name}.wav")), SR as u32, &[&st.l, &st.r]).expect("write");
}

fn specialists(dir: &Path) {
    std::fs::create_dir_all(dir).expect("output directory");
    for v in 1..=2 {
        for (kind, name) in [(Kind::Breacher, "breacher"), (Kind::Carrier, "carrier"), (Kind::Siege, "siege")] {
            write_effect(dir, &format!("fire_league_{name}_{v}"), sfx::fire_league(kind, v));
            write_effect(dir, &format!("fire_synod_{name}_{v}"), sfx::fire_synod(kind, v));
        }
        write_effect(dir, &format!("shell_landed_{v}"), sfx::shell_landed(v));
        write_effect(dir, &format!("heal_{v}"), sfx::heal(v));
        write_effect(dir, &format!("load_{v}"), sfx::hatch(false, v));
        write_effect(dir, &format!("unload_{v}"), sfx::hatch(true, v));
    }
}

fn descent(dir: &Path) {
    std::fs::create_dir_all(dir).expect("output directory");
    write_effect(dir, "orbital_warning", sfx::orbital_warning());
    for v in 1..=2 {
        write_effect(dir, &format!("ship_approach_{v}"), sfx::ship_approach(v));
        write_effect(dir, &format!("ship_arrival_{v}"), sfx::ship_arrival(v));
        write_effect(dir, &format!("orbital_impact_{v}"), sfx::orbital_impact(v));
        write_effect(dir, &format!("cover_collapse_{v}"), sfx::cover_collapse(v));
    }
}

fn tide(dir: &Path) {
    std::fs::create_dir_all(dir).expect("output directory");
    write_effect(dir, "gunship_run", sfx::gunship_run());
    write_stereo(dir, "music_highwater", music::highwater(), -16.0);
    write_stereo(dir, "music_orbit", music::orbit(), -18.0);
}

fn render(dir: &Path) {
    tide(dir);
    specialists(dir);
    descent(dir);
    std::fs::create_dir_all(dir).expect("output directory");
    let kinds = [(Kind::Line, "line", 3), (Kind::Skirmisher, "skirmisher", 3), (Kind::Heavy, "heavy", 3), (Kind::Walker, "walker", 2)];
    for (kind, name, variants) in kinds {
        for v in 1..=variants {
            write_effect(dir, &format!("fire_league_{name}_{v}"), sfx::fire_league(kind, v));
            write_effect(dir, &format!("fire_synod_{name}_{v}"), sfx::fire_synod(kind, v));
        }
    }
    for v in 1..=3 {
        write_effect(dir, &format!("impact_ground_{v}"), sfx::impact_ground(v));
        write_effect(dir, &format!("impact_body_{v}"), sfx::impact_body(v));
    }
    for v in 1..=2 {
        write_effect(dir, &format!("impact_hull_{v}"), sfx::impact_hull(v));
        write_effect(dir, &format!("impact_blast_{v}"), sfx::impact_blast(v));
        write_effect(dir, &format!("explosion_{v}"), sfx::explosion(v));
    }
    for v in 1..=4 {
        write_effect(dir, &format!("step_walker_{v}"), sfx::step_walker(v));
    }
    write_effect(dir, "rout", sfx::rout());
    write_effect(dir, "rally", sfx::rally());
    write_effect(dir, "objective_won", sfx::objective_won());
    write_effect(dir, "objective_lost", sfx::objective_lost());
    for name in ["click", "hover", "select", "order", "deny", "pause", "resume", "open", "decision"] {
        write_effect(dir, &format!("ui_{name}"), sfx::ui(name));
    }
    write_stereo(dir, "amb_battlefield", music::ambience(), -26.0);
    write_stereo(dir, "music_battle", music::battle(), -16.0);
    write_stereo(dir, "music_galaxy", music::galaxy(), -18.0);
    write_stereo(dir, "sting_victory", music::victory(), -16.0);
    write_stereo(dir, "sting_defeat", music::defeat(), -16.0);
}

fn report(dir: &Path) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("directory")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    paths.sort();
    println!("| File | s | ch | Peak dBFS | True peak dBTP | Clipped | LUFS | Max 400 ms LUFS | RMS dB | DC | First dBFS | Last dBFS |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    let mut seams = Vec::new();
    for path in &paths {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let looped = LOOPS.contains(&name.as_str());
        let r = measure::measure(&wav::read(path).expect("readable WAV"), looped);
        let lufs = r.lufs.map_or("too short".to_string(), |l| format!("{l:.1}"));
        println!(
            "| {name} | {:.2} | {} | {:.1} | {:.1} | {} | {lufs} | {:.1} | {:.1} | {:.5} | {:.0} | {:.0} |",
            r.seconds, r.channels, r.sample_peak, r.true_peak, r.clipped, r.momentary_max, r.rms, r.dc, r.first, r.last
        );
        if let Some(s) = r.seam {
            seams.push((name, s));
        }
    }
    println!();
    println!("| Loop | Seam step dBFS | Step / 99.9th percentile step | Bend / 99.9th percentile bend | Level, first 100 ms minus last 100 ms, dB |");
    println!("| --- | --- | --- | --- | --- |");
    for (name, s) in seams {
        println!("| {name} | {:.1} | {:.2} | {:.2} | {:+.2} |", s.step, s.step_ratio, s.bend_ratio, s.level_jump);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("tide"), Some(dir)) => tide(Path::new(dir)),
        (Some("descent"), Some(dir)) => descent(Path::new(dir)),
        (Some("specialists"), Some(dir)) => specialists(Path::new(dir)),
        (Some("render"), Some(dir)) => render(Path::new(dir)),
        (Some("measure"), Some(dir)) => report(Path::new(dir)),
        _ => {
            eprintln!("usage: audio-gen <tide|descent|specialists|render|measure> <dir>");
            std::process::exit(2);
        }
    }
}
