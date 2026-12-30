# Architecture

## Layout

| Path | Purpose |
| --- | --- |
| `crates/sim` | Battle rules. No Bevy, clock, threads or files |
| `crates/sim/src/ai/` | Squad and officer decisions |
| `crates/sim/src/data.rs`, `rules.rs` | Unit stats, officers, battles; combat constants |
| `crates/campaign` | Galaxy, fleets, supply, officers, saves. No Bevy |
| `crates/lab` | Headless batch battles and reports |
| `crates/game/src/main.rs`, `session.rs`, `battle_view/` | App, scene, camera, units, effects |
| `crates/game/src/ui/` | Battle interface |
| `crates/game/src/galaxy/` | Galaxy map screen |
| `crates/game/src/audio/`, `assets/audio/`, `art/audio/` | Sound and music |
| `art/models/`, `art/build.sh`, `art/glb_pack.py`, `art/stills/`, `assets/models/` | Bloodshot sources and GLB files |
| `art/portraits/`, `art/concepts/`, `assets/portraits/`, `docs/art.md` | Portraits and art direction |
| `crates/game/src/battle_view/terrain.rs`, `battle_view/environment/` | Ground, sky, weather, scenery |
| `assets/text/` | World, names, in-game text |

Builds: work without Bevy uses `CARGO_TARGET_DIR=target/headless`, so it never waits for
the engine. Work on `crates/game` uses the default target with `--features dev`.

## Flow

1. The game or lab creates `Battle::new(setup, seed)`.
2. `battle.step()` advances one tick of 1/20 s. The game renders between ticks by
   interpolating; it never changes simulation state.
3. Each squad decides about twice a second, staggered by id. The simulation builds a
   `SquadView` and calls `ai::decide`. The view holds only what the squad can perceive.
4. The simulation applies the decision and emits events. The game and lab read them with
   `battle.drain_events()` for effects, sound and the log.
5. The player changes intent with `battle.set_order(squad, order)`. The squad decides again
   on the next tick.
6. When `battle.outcome()` is set, `battle.result()` gives the winner, how it ended, and
   survivors, health, kills and officer fate per squad. The campaign applies it.

## Battle operations

`BattleSetup.descent` selects Breakwater's exercise preset only. In campaign play
`Campaign::battle_setup` fills `BattleSetup.operations` from the actual roster, supplies,
council directive and world's ruin mask. The same setup drives forecasting, manual
play and auto-resolution. Squads in reserve have a
formation but cannot be targeted, picked, ordered or used to hold points. Check
`Battle::in_reserve` and `arrival_tick`, not just `alive`. A `Reinforced` event makes
the squad available. Flight animation uses the simulation clock, and the camera and
flight model share the same approach path. The Strider and Pathfinder are alternate
Walker and Line loadouts, not new campaign save discriminants.

`OrbitalWarning` locks a location for six seconds. `OrbitalImpact` can wound either
army. `CoverDestroyed` identifies a stable obstacle slot. Eligible tall structures
can fall to Siege or orbital strikes; Breakwater's tall piers are not eligible.
The simulation zeros the radius and updates navigation. The view reads the original
footprint from the session to draw rubble. `BattleResult.destroyed` contains only new
damage. A world's seeded field rotates when the attack changes sides without
renumbering slots. `BattleResult.unlanded` keeps unused relief out of service awards
and casualty rolls. Vehicles and individual craters are not stored across battles.

Highwater is an independent operations flag. The sim equips Walker and Siege
variants from existing squad stats, retasks autonomous squads as objective weights
change, and emits gunship tracks. The renderer and simulation use the same timed
impact fractions. The insertion camera uses elapsed view time; daylight, weather
fronts, attacks and landings use battle time. Presentation cannot affect a result.

## Campaign extensions

The campaign crate owns the industrial stocks, four-turn sight archive, personal
correspondence, battle scars and council. Chart panels consume campaign views;
they never apply the effects themselves. Feint returns run before movement and
new observations follow it. Stocks update after changes of control, before upkeep.
After movement, combat directives with no eligible contact return one support
and clear. Otherwise the directive applies through all pending battles, then
clears. Votes have fixed turn windows, so no wall clock, UI visit or save/load
advances a sitting. Only the player's side sees its private bulletins.

Movement queues contacts. Before settling directives, `orbit` resolves every
fleet-on-fleet contact once. The seed and fleet snapshots in the v8 save rebuild
each report; applying its losses is **not** part of decoding or playback. The
UI samples the report at its own clock, keyed by pending battle ID or most recent
record. `compact` tracks prior owners, enforces neutral passage and runs legations
and Concord; `homefront` tracks each world's losses, displacement and pressure.
Census totals derive from opening population minus cumulative deaths. These
records are required even when the player never opens the corresponding screens.

The game resolves both Bevy assets and direct file probes in `paths.rs`. A macOS
bundle uses its own Resources and writes under the user's Application Support;
Cargo runs use the workspace assets and working-directory saves. The campaign
crate handles text only and accepts one version. See [packaging](../README.md#play).

## Battle rules

Values live in `rules.rs`.

- Each tick: squads that are due look and decide, everyone moves, everyone fires on the
  same state, damage lands, then morale, objectives and victory update. Squad order gives
  no advantage.
- A squad is a formation around an anchor that follows a path. Soldiers steer to their
  places, close ranks after losses and line up behind a low obstacle when they stop near it.
- `Decision.move_to` may be any point. The simulation moves it to reachable ground, keeps
  squads with the same goal 8 m apart and stores the result.
- Sight, cover and flanking use the actual positions. A squad sees only with its own eyes.
- Soldier 0 is the officer.
- The simulation owns rout and rally. A routed squad doesn't ask the AI. Walkers don't
  rout; they withdraw while shooting.
- Holding more than half of the objectives for long enough wins, but only for a side that
  captured one during the battle. A side collapses when all its squads are routed or spent.
  Carriers don't count: alone, they can't keep a side in the battle.
- Home, first facing and retreat come from where the armies start, not from the side.

### Unit kinds

`UnitKind::ALL` lists all kinds. Walker, Siege and Carrier are vehicles (`is_vehicle()`): one
body, slow to turn, never routed, not suppressed, and unable to take objectives, use cover or
ride. Only walkers step over low obstacles. The rest are infantry. Rules for a single kind are in
`kinds.rs`; `cargo run --release -p sim --example kinds` shows what they change.

| Kind | Rule | Events | What the AI sees |
| --- | --- | --- | --- |
| Support | Heals the worst-hit infantry in reach up to a limit. Nearby squads lose suppression and regain morale faster. Stops while routed or pinned | `Healed` | Allies in `allies`; reach is `Rules::support_range` |
| Breacher | Ignores the target's cover. Less damage and suppression from the front | `Shot` | `kind` in `Contact` |
| Siege | Fires from a standstill, beyond a minimum range, at anything its side sees. Shells land later, hurt both sides and are stopped by tall obstacles. Holds fire near friends | `ShellLaunched`, `ShellLanded`; never `Shot` | `spotted`, `min_range` |
| Carrier | Holds one infantry squad. Covers infantry behind it, on both sides. When destroyed, it throws its passengers out hurt | `Loaded`, `Unloaded` | `rides`, `carrier`, `passenger` |

An infantry squad boards by returning `Decision.board`. It keeps the value to stay aboard and
returns `None` to get out. The carrier halts while boarders are close. A squad aboard has
`Squad.carrier` set: it is off the field, so it can't shoot, be hit or take objectives, and views
hide it.

## Lasting decisions

The types are in `crates/sim/src/situations.rs`. `Situation::id()`, `Choice::id()` and `Mark::id()` give the
names used in `assets/text/decisions.txt`. The battle raises the first six situations. The last five
belong to the campaign, which shares `Situation` and `Choice`.

**Setup, before the first step.** `battle.set_player(side)` lets the player answer for that side.
`battle.set_history(history)` passes the campaign's bonds and each side's record of mercy. Both
are optional.

**Asking.** When a situation comes up and nothing settles it, the battle emits
`Asked { decision }` and waits: `battle.pending()` returns the `PendingDecision`, and `step()` does
nothing until `battle.answer(id, choice)` returns true. Orders are locked while waiting so the
options and their costs can't change. There is no timeout.

| Field | Meaning |
| --- | --- |
| `squad` | The officer who asks: `{officer}`, `{squad}` |
| `other`, `ally`, `prize`, `pos` | The other squads, the target and the place |
| `prefers` | What the officer would do. Pick the `ask.<x>` line with it |
| `options` | Two or three; an option that isn't possible now is missing. `costs` lists the known costs with squads and figures |

**Settling alone.** The officer acts on `prefers` without asking when traits decide it, the
squad is pinned, or the player was already asked twice (`SettledBy::Officer`). A side without a
player never asks (`SettledBy::Default`), so headless runs, forecasts and the enemy need no extra
code and never wait.

**Timing.** After morale and objectives, resolve ongoing commitments, then offer at most one
new decision per tick before checking victory. Answering completes the same tick. The two sides
use the same triggers whether or not a player is present. A routed, cornered squad under 30%
offers terms to a nearby guard; otherwise a cut-off squad under 35% and below 0.3 morale may
request permission. A squad can't surrender twice. A refusal rules out further offers to that
side. Rearguard and Prize are each offered at most once per side. A prize opens in contact
after 30 s, for up to 120 s. A guard can't shoot, heal or take objectives for 60 s;
rearguards hold and screen their retreating allies for 20 s. Temporary duties override ordinary
orders, which resume afterwards.
For a breakthrough, both `other` and `ally` identify the rescuer; for a volunteer,
`SettledDecision.acting` identifies the volunteer, if any.

**Danger close.** Once per side, checked each second when the sides are within one fighting
squad of each other and fighting for a point on the opponent's victory countdown. A stationary
heavy (`squad`) needs a clear shot and a weapon ready next tick. The enemy (`other`) and friendly
infantry (`ally`) must be firing on each other within 15 m; the ally must be pinned but not spent.
Fire destroys the target and costs the ally one third of remaining health. Hold fire excludes
that target while it remains locked with the ally.

**Fallen machine.** Once per side, a walker (`squad`) below quarter strength while behind on
objectives needs an available infantry squad (`ally`) within 18 m. The battle must still be
close (within one fighting squad), with at least 20 s left on the enemy's victory countdown
and 90 s left before the absolute time limit. Contesting objectives can delay only the former.
The machine is immobilised and silent during the Synod rite (20 s) or recovery (90 s). The
escort has 20 s to get within 12 m and must hold there until the lift. Losing the escort,
losing the walker or running out of battle time fails the recovery.
Only a completed recovery yields `Recovered`. Only explicitly leaving the machine
yields `Salvaged`; the campaign applies the Synod roster loyalty loss with that consequence.
A crew evacuated on scuttle or abandonment is wounded. No eligibility check consumes randomness.

**Events.** `Settled` carries the choice, who made it and the acting squad. `Concluded` follows
once the outcome is known; `result_key()` gives its text key. `Surrendered`, `PrizeExposed` and
`PrizeClosed` report changes on the field; `battle.prizes()` lists the targets open now.

**On the field.** `Squad.exit` is set when a living squad has left the battle: `Surrendered` stays
where it stands, `Recovered` is gone. A scuttled walker is simply dead. Such a squad can't act, be hit or take
orders.

**After the battle.** `BattleResult.decisions` lists every settled decision with its outcome.
`BattleResult.consequences` lists what outlasts the battle: marks, loyalty, bonds, prisoners,
mercy, prizes and salvage. Apply each consequence once; don't derive a second one from
`decisions`. `SquadResult` adds `captured`, `departed` (left its order and that decided an
objective or a squad: whether it worked) and `flanked`. Prisoners aren't counted in `survivors`.

## Determinism

- The battle owns the only `Rng`. No other randomness, time or thread order.
- Iterate squads by id. Don't iterate hash maps.
- The same build, setup, seed, orders and answers must give the same events. Check with
  `CARGO_TARGET_DIR=target/headless cargo run --release -p sim --example check -- 20 mirror`,
  which also looks for bodies or hits inside walls and reports step cost.

## Units and axes

Metres, seconds, Y up. Models face +Z with the origin on the ground. Simulation `x, y`
maps to Bevy `x, z`.
