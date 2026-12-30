# Audio

## Where things are

| Path | What |
| --- | --- |
| `art/audio/` | The generator: a standalone Rust program with no dependencies |
| `art/audio/build.sh` | Regenerates every file and `art/audio/measurements.md` (needs cargo and ffmpeg, about 15 s) |
| `assets/audio/*.flac` | 88 files, about 22 MiB. 48 kHz, 16 bit; effects mono, music and ambience stereo |
| `crates/game/src/audio/` | The Bevy plugin: `mix.rs` (levels, limits, hearing), `effects.rs`, `music.rs` |

Everything is made from sine sums, filtered noise and a comb reverb written for this
project. There are no samples and no third-party assets. The generator is deterministic,
so the same source gives the same files. Bevy needs the `flac` feature (set in
`crates/game/Cargo.toml`). We did not use bloodshot's audio tools: a standalone generator and meter in
the project's own language was simpler than sharing a build with the model pipeline.

To render just the 20 specialist effects to an empty WAV directory without touching any
other audio, run `cargo run --manifest-path art/audio/Cargo.toml -- specialists <dir>`.
Replace `specialists` with `descent` to render only the nine Breakwater effects.
Use the FLAC encoding and decoding flags in `build.sh` and the generator's `measure`
command on the decoded WAVs. The full build also includes these effects.

## Sound identity

These rules keep us away from sounds people already know.

- **No falling tone sweeps** in the middle or high range. That is the stock ray gun.
- **Tidal League weapons are cold and pneumatic.** A click, two struck-tube tones that
  glide slightly *up* as pressure equalises, and a breath of air. Skirmishers fire a
  double tap.
- **Cinder Synod weapons are hot.** A chuff of noise that darkens, a saturated thud and
  ember crackle. Heavy weapons and walkers flutter like a flame in a draught.
- **Signals are struck bars and a hollow reed**, never brass fanfares.
- **Music uses no strings, brass or choir.** Instruments: struck bars, hollow reed, pulse
  bass, skin drums, shaker, soft pad, glass tone.

## Files and triggers

Volume is the linear gain before distance and settings. Pitch and level are the random
variation applied to each play. Gap is the shortest time before the same sound may start
again. Numbered files are variations; the same one never plays twice running.

| Files | Trigger | Volume | Pitch | Level | Gap | Group |
| --- | --- | --- | --- | --- | --- | --- |
| `fire_<side>_line_1..3` | `Shot` by a line squad, at `from` | 0.42 | ±6% | ±2 dB | 70 ms | Fire |
| `fire_<side>_skirmisher_1..3` | `Shot` by skirmishers or support | 0.36 | ±6% | ±2 dB | 60 ms | Fire |
| `fire_<side>_heavy_1..3` | `Shot` by a heavy squad | 0.50 | ±6% | ±2 dB | 120 ms | Fire |
| `fire_<side>_walker_1..2` | `Shot` by a walker | 0.70 | ±6% | ±2 dB | 300 ms | Fire |
| `fire_<side>_breacher_1..2` | `Shot` by breachers, broad short blast | 0.48 | ±6% | ±2 dB | 110 ms | Fire |
| `fire_<side>_carrier_1..2` | `Shot` by a carrier, pulsed burst | 0.38 | ±6% | ±2 dB | 160 ms | Fire |
| `fire_<side>_siege_1..2` | `ShellLaunched` at `from` | 0.68 | ±6% | ±2 dB | 350 ms | Fire |
| `shell_landed_1..2` | `ShellLanded` at `pos`, pressure wave then debris | 0.78 | ±5% | ±1 dB | 300 ms | Blast |
| `heal_1..2` | `Healed` at `pos`, pressure injector | 0.26 | ±4% | ±1 dB | 650 ms | Utility |
| `load_1..2` | `Loaded` at carrier centre, hatch slams shut | 0.44 | ±4% | ±1 dB | 100 ms | Utility |
| `unload_1..2` | `Unloaded` at `pos`, hatch releases | 0.38 | ±4% | ±1 dB | 100 ms | Utility |
| `ship_approach_1..2` | `arrival_tick` within two real seconds at current speed, at landing zone | 0.42 | none | none | 1 s | Descent |
| `ship_arrival_1..2` | `Reinforced` at `pos`, minimum 45% gain | 0.56 | ±3% | ±1 dB | 600 ms | Descent |
| `orbital_warning` | `OrbitalWarning` at target, minimum 75% gain | 0.44 | none | none | 1 s | Descent |
| `orbital_impact_1..2` | `OrbitalImpact` at `pos`, minimum 35% gain | 0.68 | ±3% | none | 1 s | Descent |
| `cover_collapse_1..2` | `CoverDestroyed` at loudest destroyed obstacle | 0.31 | ±7% | ±1 dB | 500 ms | Collapse |
| `impact_ground_1..3` | `Shot` with `hit: false`, at `to` | 0.22 | ±10% | ±3 dB | 90 ms | Impact |
| `impact_body_1..3` | `Shot` that hits infantry, at `to` | 0.28 | ±8% | ±3 dB | 90 ms | Impact |
| `impact_hull_1..2` | `Shot` that hits a vehicle | 0.40 | ±6% | ±2 dB | 150 ms | Impact |
| `impact_blast_1..2` | Any `Shot` fired by a walker, at `to` | 0.55 | ±6% | ±2 dB | 250 ms | Blast |
| `explosion_1..2` | `Casualty` of a vehicle | 0.90 | ±5% | ±1 dB | 400 ms | Blast |
| `step_walker_1..4` | Every 2.6 m a living walker moves | 0.34 | ±5% | ±2 dB | 200 ms | Step |
| `rout` | `Routed`, at the squad's centre, never below half volume | 0.40 | ±3% | none | 1.5 s | Signal |
| `rally` | `Rallied`, same rule | 0.32 | ±3% | none | 1.5 s | Signal |
| `objective_won` | `ObjectiveTaken` by the League, not positioned | 0.55 | none | none | 1 s | Signal |
| `objective_lost` | `ObjectiveTaken` by the Synod, not positioned | 0.55 | none | none | 1 s | Signal |
| `ui_select` | `BattleSession::selected` changes to a squad | 0.35 | none | none | 50 ms | Interface |
| `ui_order` | A League squad's order changes | 0.40 | none | none | 50 ms | Interface |
| `ui_pause`, `ui_resume` | `BattleSession::paused` changes | 0.35 | none | none | 100 ms | Interface |
| `ui_click`, `ui_hover` | `UiSound::Click`, `UiSound::Hover` | 0.35, 0.15 | none | none | 30, 50 ms | Interface |
| `ui_deny` | `UiSound::Deny`: the action is not available | 0.15 | none | none | 150 ms | Interface |
| `ui_open` | `UiSound::Open`: a panel opens | 0.30 | none | none | 100 ms | Interface |
| `ui_decision` | `UiSound::Decision`: a lasting decision is waiting | 0.50 | none | none | 1 s | Interface |

`<side>` is `league` or `synod`. Infantry casualties have no sound of their own: the hit
that caused them has already played. `Decided` is silent; the event log covers it.
Breakwater uses a twin-fan approach followed by a separate landing gear thump and air
release. The approach plays once per inbound squad; a pause or speed change after
it starts does not retime it. Touchdown follows the simulation event regardless.
The strike warning is a pair of fluttering radio bursts, not a rising or falling siren.
The strike combines electrical noise and rolling thunder; crumbling cover adds a
shorter, brittle scatter. They have separate voice budgets from ordinary explosions.

Siege impacts follow the landing event; other impacts play at the moment of the shot. If the battle view gives
projectiles a visible flight, the impact should be delayed to match.

| File | Plays when | Volume | Fade in, out |
| --- | --- | --- | --- |
| `music_battle` (loop, 50.9 s) | Battle screen, battle not over | 0.32 | 1.5 s, 1.2 s |
| `amb_battlefield` (loop, 32 s) | Battle screen | 0.50 | 2 s, 1.5 s |
| `sting_victory` (6 s) | Battle over, League won | 0.80 | none, 0.8 s |
| `sting_defeat` (7 s) | Battle over, Synod won or a draw | 0.80 | none, 0.8 s |
| `music_galaxy` (loop, 60 s) | Galaxy screen and any other screen without a battle, such as the start menu | 0.55 | 2.5 s, 1.5 s |

The plugin works out what should play from the screen and `battle.outcome()` on every
frame, so a restart or a screen change needs no message. A draw gets the defeat sting on
purpose: it is not a win.

## Hearing model

The player hears the battle from the point on the ground the camera looks at, not from
the camera, which may be far overhead.

- `range` is the distance from the camera to that point.
- Gain is `1 / (1 + (d / half)²)`, where `d` is the distance from that point to the sound
  and `half = 30 m + 0.6 × range`. It is then multiplied by `sqrt(120 / range)`, limited to
  between 0.5 and 1, so zooming out hears a wider area more quietly.
- Pan is the offset to the camera's right divided by `20 m + 0.7 × range`, limited to
  ±0.8, with constant power.
- A sound whose gain is below 0.03 is not started.

Panning uses Bevy's spatial sink with one fixed listener that the plugin spawns. **The
camera must not carry a `SpatialListener`.** A sound is placed when it starts and does not
follow the camera afterwards; the longest positioned effect is 2.5 s.

## Limits

| Group | Voices | Contents |
| --- | --- | --- |
| Fire | 10 | Weapon fire |
| Impact | 6 | Ground, body and hull impacts |
| Blast | 3 | Walker rounds and siege shells landing, vehicles destroyed |
| Descent | 4 | Dropship approaches and touchdowns, orbital warnings and strikes |
| Collapse | 1 | Breaking cover |
| Utility | 2 | Healing and hatch movements |
| Step | 3 | Walker footfalls |
| Signal | 3 | Rout, rally, objective |
| Interface | 4 | Interface feedback |

At most 36 effects, plus at most 4 music and ambience voices during a cross-fade.

- A full group drops the new sound. Nothing is cut off once it has started.
- Of all shots from one weapon type in a frame, only the loudest plays. With the per-sound
  gap this caps a full firefight at about 14 weapon sounds a second per weapon type.
- Signals are started before weapons, and weapons loudest first, so the quiet ones are
  the ones dropped.
- Each new effect is turned down by `1 / sqrt(1 + playing / 24)`: 1 dB with eight effects
  already playing, 3 dB with 24. There is no limiter on the output. If every voice peaked
  at once at full gain the sum would clip. The output of the running game has not been measured.

## Balance

Levels were set by arithmetic, not by ear. From the default overview a sound in the middle
of the field is heard at about 0.75 of its volume. Eight overlapping rifle shots at that
gain sum to roughly -26 dBFS RMS, level with the battle track at 0.32 (-26 LUFS); impacts,
walker fire and blasts sit above that. In a 20-second run of the first battle the plugin
started 413 effects and never had more than 16 playing at once.

## Volume settings

`audio::AudioSettings` has `master`, `music`, `effects` and `interface`, each 0 to 1.
Open **Sound settings** from the start screen or the chart's Guide. Levels save to
`saves/volume.txt` as four percentages, independent of the campaign. **M** toggles
mute on any screen without changing saved levels. Effects read the levels when
they start. Silencing a bus also removes any playing or queued one-shots. Music
and ambience follow changes continuously; ambience uses the effects level.

## The music

Both tracks are our own compositions. Scores are in `art/audio/src/music.rs`.

**Battle** is in 7/8 grouped 2+2+3 at 264 quavers a minute, 32 bars. The key is D with a
flat second and a raised sixth (D E♭ F G A B C). Harmony is stacked fourths, not triads.
A bar ostinato spells root, fourth, seventh; drums mark the 2+2+3; a pulse bass drives.
The root moves every four bars: D, D, F, E♭, D, G, E♭, A. A hollow reed carries the tune
from bar 9. Bars 25 to 28 drop to pad, bass and one drum, and bars 29 to 32 build back on
A so the loop returns to D.

**Galaxy** is in 5/4 at 60 beats a minute, 12 bars, in E Lydian. Pads hold root, fifth and
ninth for two bars each over a sine drone: E, C♯, F♯, B, G♯, E with a raised fourth. A
glass tone plays three slow notes per phrase, and a high bar echoes across the stereo
field.

**Victory** climbs the battle key's fourths and settles on D, A, E with no third, so it
resolves without cheering. **Defeat** falls and stops on the flat second over a low
semitone that beats.

### Highwater and orbital playback

The Rust score generator's `tide` command renders two original loops and a
gunship pass. `music_highwater` opens Highwater, gives way to the battle cue
at the breach, then returns a whole tone higher and faster for the final phase.
`music_orbit` replaces chart music during a fleet replay. Music loops crossfade
over 1.5 seconds. Weapon and impact cues follow the replay clock; the ground
gunship's flyby follows simulation speed, position and pause. The new loops
target −16 and −18 LUFS respectively. Meter readings do not assess the mix by ear.

## Measurements

The checked-in `art/audio/measurements.md` covers all 88 decoded files. The 20
specialist files were measured separately after FLAC decoding: sample peak -3.0 dBFS,
maximum true peak -2.8 dBTP, no clipped samples, DC at most 0.00020 in magnitude and
silent endpoints. The nine Breakwater files likewise round-tripped losslessly through
FLAC, with -3.0 dBFS sample peaks, at most -2.9 dBTP, zero clipped samples, DC at most
0.00002 in magnitude and silent endpoints. In isolation, across all variant pairs at
nominal pitch and maximum gain variation, overlapping impact and collapse stayed below
-1.9 dBFS and touchdown two seconds into approach below -1.7 dBFS (sample peaks with
a conservative √2 per-ear gain). This is not a measurement of the full game mix.

Summary across all sets:

| Check | Result |
| --- | --- |
| Clipped samples | 0 in all 88 files |
| Effects | Sample peak -3.0 dBFS each; true peak at most -2.4 dBTP |
| `music_battle` | -16.0 LUFS, true peak -3.7 dBTP |
| `music_galaxy` | -18.0 LUFS, true peak -6.0 dBTP |
| `music_highwater` | -16.0 LUFS, true peak -3.4 dBTP |
| `music_orbit` | -18.0 LUFS, true peak -5.1 dBTP |
| `amb_battlefield` | -26.0 LUFS, true peak -9.4 dBTP |
| Stings | -16.0 LUFS, true peak -3.8 dBTP |
| One-shots | First and last sample are digital silence in every file |
| Offset | Below 0.002 of full scale in every file |

Integrated loudness matches ffmpeg's `ebur128` filter to 0.1 LU on the four files
compared. Files shorter than 0.4 s have no loudness figure; the table gives their RMS.

Loop seams, measured across the join from the last sample to the first:

| Loop | Step at the seam | Step compared with ordinary steps | Bend compared with ordinary bends | Level, start minus end |
| --- | --- | --- | --- | --- |
| `amb_battlefield` | -40.1 dBFS | 0.29 | 0.59 | +0.2 dB |
| `music_battle` | -40.3 dBFS | 0.19 | 0.44 | +2.1 dB |
| `music_galaxy` | -44.7 dBFS | 0.19 | 1.02 | +0.6 dB |
| `music_highwater` | -62.7 dBFS | 0.01 | 0.01 | -0.8 dB |
| `music_orbit` | -59.7 dBFS | 0.04 | 0.16 | +1.0 dB |

"Ordinary" is the 99.9th percentile of the same quantity inside the file. A value at or
below 1 means the join is no rougher than the loudest moments of the material itself, so
there is no click. The 2.1 dB level change in the battle track is the music: the last bar
ends on a drum fill and the first opens on a downbeat. Loops are built so that every note
and reverb tail that runs past the end continues at the start.

Band balance of the music (mean level below 200 Hz, 200 Hz to 2 kHz, above 2 kHz):
battle -23, -20, -37 dB; galaxy -24, -23, -35 dB. Both are dark. Whether that is moody or
dull is a listening question.
