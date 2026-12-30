# Cinder Rim Command (working title)

Outer Rim Command is the project folder's name only.

A strategy game about commanding a war you can't micromanage. You plan campaigns
on a galactic map and give orders; officers and their squads fight the battles
their own way, based on traits, morale and what they can see. The game interrupts
you only when a decision is truly yours: a sacrifice, a surrender, a risky objective.

The setting is original. It has the mood of a galaxy-wide war, but its factions,
characters, ships, worlds, art and music are our own.

Private prototype. Target platform: macOS on Apple Silicon.

## Play

**Apple Silicon:** build the app and ZIP from the workspace root with
`python3 scripts/package-macos.py`, then open `dist/Cinder Rim Command.app`.
The app bundles the assets and is signed locally, not notarized for distribution.

### Run from source

Use Rust 1.100 and Xcode Command Line Tools on macOS. Run these from the
workspace root. The first build compiles Bevy 0.20.1 and can take several minutes.
The `dev` feature enables dynamic linking; launch through Cargo so the loader can
find the libraries. Keep `assets/` in the workspace.

```sh
cargo run -p game --features dev                      # Start menu (also --screen start)
cargo run -p game --features dev -- --screen battle
cargo run -p game --features dev -- --screen galaxy
cargo run -p game --features dev -- --screen battle --scenario descent --cinematic
cargo run -p game --features dev -- --screen battle --scenario highwater --cinematic
cargo run -p game --features dev -- --screen orbit --seed 1
```

**New to commanding?** Choose **First battle** or **Highwater / 12v12**
on the main menu, then **Guide my first order**. The battle stays paused while
you try it. In Highwater, select **L3**, click **Take**, click **02** on the
battlefield and press **Space**. You only need to intervene where you want to
change the plan. To repeat the walkthrough, select **Field guide → Guide my orders**.

**Battle**: command the Tidal League at Saltern Nine. The officers fight
on their own if you just want to watch. To intervene:

- Click a League squad, tag or roster card, or press its number. Choose **T**ake,
  **H**old, **J** (harass) or **F**all back, then click the ground. Esc cancels.
- Space pauses. You can still issue orders. X cycles speed. L expands reports.
- **F1** or **Field guide** opens tactics and controls. Esc closes it and restores
  the previous pause state. A pending decision takes priority.
- WASD pans; Q/E or middle drag orbits; the wheel zooms. C focuses on your
  selection and V follows it. Pan to leave follow mode. Home restores the overview.
- A commander can pause the battle for a decision up to twice. Click an option to
  resume. The officer's preference is marked; the other choice can cost loyalty.
- **F2** follows battle highlights. Move the camera, click or press F2 again to take over.
- Enter on the result screen restarts a standalone battle or returns to the chart.

**Breakwater** (start menu, or `--scenario descent`) is a standalone 8v8 exercise.
Six squads start on each side. The League's Pathfinder and Breacher flights land at
30 and 60 seconds; Synod relief follows each ten seconds later. Avoid the marked
16 m orbital strike zone, even when your side is firing. Low walls can be destroyed.

**Highwater** is a 12v12 battle. Six squads open the attack. At 40 seconds three
more land and the centre counts double. At 85 seconds the last three arrive and
the outer points count double instead. Use **0**, **-**, **=** for squads 10–12
after landing. Your officers adapt to the new objectives unless you give them
orders. Watch for Bastion tanks, Howitzers and gunship attacks. Move the camera,
click or press F2 to skip the opening fly-in.

**Fleet engagement** goes straight to an autonomous orbital exercise. Space pauses;
change playback speed, restart or press Esc to return. In a campaign, **Admiralty**
sets your stance *before* End turn. The briefing offers a replay when fleets met.
Watching or skipping it never changes the result. Losing orbit denies bombardment.

World battles use real forces: at nine or more squads on one side, Highwater rules
apply with up to twelve per side. The briefing lists arrivals, support and existing
ruins. Siege and orbital strikes can destroy large structures; those gaps remain
until repaired.

**Guided first campaign** starts a real campaign using the selected seed and
difficulty. Follow the gold highlights to plot a route, inspect supply, try a
muster yard, compare treaty offers and see the result of your first turn.
**Keep funds** skips recruitment. Comparing flags signs nothing. **End guide**
leaves your campaign and orders intact. To use the guide in an existing war,
choose **Menu / help → Guide this turn**. Loading a save leaves the guide off.

**Galaxy**: inspect a world or fleet with left click; right-click a world to send
an available fleet. Pan with WASD or middle drag, zoom with the wheel and reset
with Home. **Officers** opens service records: select a name for rank, changes in
traits, marks, bonds and recent service. **Delegate** sets orders you can still edit.
Campaign decisions are optional; the dialog explains what happens if left unanswered.
Use **Survey** to inspect a planet, fortify it or repair war damage. **Reports**
shows turn summaries, worlds at risk, the enemy doctrine and the officer honour roll.
Select Cadet, Standard or Veteran on the start screen before starting a new campaign.
The difficulty affects Synod planning, not combat stats.

- **HQ** shows urgent orders and lets you pick a world on the bridge map.
- **Embassy** lets you trade, guarantee neutral worlds or seek alliances.
  For a peaceful victory, open the Escrow's talks and keep the terms on track.
  A charter or guarantee protects unclaimed worlds from your own landings.
- **Homefront** tracks displaced people and uprising warnings. Send a relief
  convoy for three materiel before local pressure stays at 100 for a second turn.
- **Survey → Works** builds local extractors and refineries. Keep the world
  supplied to ship its goods and garrison it to help prevent strikes.
- **Front** shows the last four turns of sightings, likely pressure points and
  available feints for a selected light fleet. **Letters** offers personal requests
  with follow-ups. From turn 9 look for a workers' refinery charter or a shelter
  survey. Keep the signer supplied and in place until the reply. Unanswered
  requests have a free default.
- **Vote / Council** opens the Slack Bell. A new motion comes up every four turns
  through turn 21. Choose a constituency or let the vote lapse. Spend support on
  **Quiet skies**, **Yard detail** or **Priority lift** before ending a turn.
  The two combat orders return one support if no battle qualifies.

**Campaign saves are v8 only.** Start a new campaign if you have an earlier save.
Loading an incompatible save won't replace it; a manual save overwrites the slot.
The app keeps `saves/campaign.txt` and `saves/volume.txt` under
`~/Library/Application Support/local.outer-rim-command/`. Cargo runs keep their
own `saves/` under the working directory. Dispatch history starts fresh after loading;
intelligence, works, ruins, letters, votes, ship damage, the latest orbital records,
agreements and civilian conditions persist.

**Sound settings** is on the start screen and in the chart's **Guide**. Click
a bar or use its −/+ buttons. Levels save separately in `saves/volume.txt`.
**M** toggles mute on any screen for this session.

## Capture and measure

```sh
cargo run -p game --features dev -- --screen battle --follow 2 --size 1440x900 --shots 3,17 --out /tmp/league
cargo run -p game --features dev -- --screen galaxy --size 1920x1080 --shots 4 --out /tmp/chart
```

`--screen battle --scenario specialists` deploys a Carrier, Line, Breacher, Support,
Siege and Walker on both sides for model and animation inspection. `--scenario`
also accepts the simulator's named fields. `--seed` sets a standalone battle's
simulation seed (default 1), including restarts. For example, try `--screen battle
--scenario mirror --seed 5`, keep the starting orders and decline the prize to see
**Danger close**. `--follow` tracks a League roster slot;
for example, `--screen battle --scenario specialists --follow 5` follows a launcher.
Use `--follow 1` to watch a carrier pick up and deliver infantry. For **The fallen
machine**, try `--screen battle --scenario field-ocean-league-6 --seed 38`, keep
starting orders and leave the prize alone.
`--distance 52` opens a mid-distance view of the advancing line. `--vsync off`
requests unsynchronised presentation for benchmarking only (subject to display and
backend support). `--size` requests physical pixels with a 1:1 UI scale factor. `--shots` takes a
comma-separated list of elapsed app times in seconds, not simulation ticks. It
writes PNGs such as `Battle-3.000.png` under `--out`, logs median and p95 frame
intervals after the first second, then exits. Without `--out`, `screenshots/`
sits beside `saves/` in Application Support for the app or the working directory
for Cargo. Allow
time for shaders and models to load; the first frame is rarely representative.

## Technical documentation

- [Architecture and simulation contracts](docs/architecture.md)
- [Campaign rules and save format](docs/campaign.md)
- [Battle interface and controls](docs/ux.md)
- [Art and model contracts](docs/art.md)
- [Bloodshot build pipeline](docs/bloodshot.md)
- [Audio and mixing](docs/audio.md)
