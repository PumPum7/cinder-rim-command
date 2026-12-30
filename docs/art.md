# Art direction

Style: clean low-poly, flat-shaded facets, no textures,
neon emissive accents. Everything is original. If a shape reminds anyone of a known design, it gets redesigned.

## Palette (sRGB hex; emissive strength is a multiplier for bloom)

| Role | Tidal League | Cinder Synod | Neutral / world |
| --- | --- | --- | --- |
| `hull` (main mass) | `#1E4B57` deep-water teal | `#3E3632` soot iron | `#4A4E57` basalt |
| `plate` (armour, lighter) | `#7FB5A6` sea-glass green | `#8C4A2F` fired clay | `#8A8578` dust |
| `dark` (joints, undersuit) | `#0C1C22` abyss | `#120F0E` char | `#1B1D22` shadow |
| `glow` (emissive) | `#2EF2D0` tide cyan, ×4 | `#FF6A1A` ember, ×4 | `#E8ECFF` beacon, ×3 |
| second emissive (effects only) | `#7A5CFF` deep violet | `#FFD23F` white-hot | — |

Never pure white armour, never red-vs-blue. The read is **cyan-on-teal against
ember-on-black**; it must survive a colour-blind check through shape alone.

## Shape language

- **League: wet, rounded, tidal, modular.** Lathed domes, rings, capsules and tanks.
  Symmetrical. Parts look like they clip together and could be swapped. Signature: the
  **pressure collar**, a bell-shaped yoke over the shoulders with a low dome sunk inside it
  (no visor, no face). Glow sits in horizontal bands; from above every League unit is a
  cyan ring.
- **Synod: forged, vented, asymmetrical, kiln-like.** Tapered hexagonal and octagonal
  prisms, wedges, chimneys, grates. Never mirrored: one shoulder carries a stack, the
  other a weapon. No heads; the "face" is a furnace door in the chest. Bodies are open
  crucibles under a lid slid half off, so from above every Synod unit is an ember
  crescent. Glow sits in vertical slits and grates, as if lit from inside.

## Scale and budgets

Metres, Y up, origin on the ground at the footprint centre, facing +Z. Infantry stand
1.9 m (sim radius 0.4); walkers 5–7 m (sim radius 2.5). Heads and weapons are ~25 %
oversized so squads read from a 60–120 m camera.

| Class | Triangles | Parts |
| --- | --- | --- |
| Infantry | ≤ 2,500 | 5–9 |
| Walker, vehicle (Siege, Carrier) | ≤ 10,000 | 8–20 |
| Prop | ≤ 2,000 | 1–3 |
| Map piece | ≤ 800 | 1–2 |

Budgets are from decision 11. Spend them on layers and secondary shapes (straps, hoses,
plates, vents, antennae), never on smoothing: facets stay visible. Keep the big masses
and glow areas readable at 20–40 px first, then add detail. Add a simpler distant
version only if frame times need it.

## New unit kinds

| Kind | Tidal League | Cinder Synod |
| --- | --- | --- |
| Support | Tender: collar trooper under a tall back-mounted float with a ring of hanging lines; glow is a halo above the head | Stoker: crucible body carrying an open brazier on a yoke, bellows at one side; glow is the brazier bowl |
| Breacher | Ram: wide, low collar and a round door-shield as tall as the chest, short stubby sprayer; glow is the shield's rim | Slagman: front half is one thick mantlet plate off-centre, pick-hammer arm; glow is a slit across the plate |
| Siege | Float mortar: a squat buoy on three pad feet with a short wide tube angled up and two crew; glow rings stack up the tube | Bombard kiln: a kiln on a sledge with a long chimney barrel raked back, shell rack one side, two crew; glow is the breech door |
| Carrier | Skiff: an open oval hull on four rounded pontoon pads, rail ring around the deck; glow is the waterline band | Ore cart: a tall-sided hopper on two unequal axles of solid wheels, stack at the rear corner; glow is the firebox under the bed |

Each must differ from the first four kinds by outline alone, and from its opposite number
by shape before colour. Carriers are not walkers: no legs.

## World types (environment)

| Type | Ground | Features | Sky and fog | Key light |
| --- | --- | --- | --- | --- |
| Ocean | wet slate `#33474F`, tidal pools `#16303A`, pale shell grit `#B7C4BE` | tube coral, kelp stalks, rounded sea stacks, stranded pontoons | sea-fog `#5E7A86`, low and heavy | soft, high, `#EAF4F2` |
| Furnace | cinder `#2B2624`, cooled slag `#4A3A34`, cracks lit `#FF6A1A` sparingly | slag spires, clinker heaps, pipe runs, dead stacks | smoke `#3C3238`, ash drifting upward | hard, low-ish, `#FFE2C4`; keep fill cool so ground does not go brown |
| Barren | dust `#6B665C`, scree `#4A4E57`, bone-pale ridges `#A9A493` | basalt columns, boulder fields, wind-cut arches | thin and clear `#55617A`, long sight lines | hard, high, `#FFF4E6`; sharp shadows |
| Settled | paved `#4F555C`, turned earth `#3D3A34`, painted lines `#C9C2A8` | low walls, crates, pylons, gantries, sheds with one lit window | haze `#5A6680` | overcast, soft, `#F1F0F4` |

Saltern Nine below is a barren world with a depot, with its own values. On every world
the ground stays darker than both glow colours and no terrain uses cyan or ember except
furnace cracks, which stay small and away from objectives.


## Lighting and effects (engine side)

- Battle: one low directional key (warm-white `#FFE9D0`, ~35° elevation), cool ambient
  `#22304A`, distance fog to the horizon colour. Ground is dark and desaturated so glow
  and tracers carry the picture. HDR + bloom on; emissive is the only thing that blooms.
- Fire: League shots are short cyan-violet **pulses** that arc slightly and splash;
  Synod shots are straight ember **slugs** with a spark trail and a smoke puff at the
  muzzle. No beams that hold, no blades. Walker shots are bigger versions of the same.
- Hits flash the target's `glow` material; a rout dims it; death drops glow to zero and
  the parts fall apart (Synod) or slump and leak cyan (League).
- Selection and orders: thin neon ground rings and arrows in the side colour.

## Saltern Nine (salt pans at dusk)

The field must not be one grey, and must not go brown: warm light turns the ground the
colour of Synod clay and hides them. Cool, dark ground; near-neutral key; both glow
colours stay the brightest things on screen.

| Element | sRGB | Notes |
| --- | --- | --- |
| Salt crust (ground base) | `#4C5A63` | roughness 0.9; about 60 % of facets |
| Brine pans (low facets) | `#1C3038` | roughness 0.35 so they catch the sky; 25 % |
| Salt ridges (high facets, pan rims) | `#A9B4B3` | thin pale lines, 15 %; never under units' feet as large areas |
| Basalt rock, cliffs | `#30333B` | top-facing facets `#585D68`; no brown or tan on terrain |
| Depot metal (tanks, gantry) | models as exported | `neutral_plate` `#8A8578`, `neutral_hull` `#4A4E57` |
| Sky zenith / clear colour | `#182038` | |
| Fog and clear colour | `#4A5878` | slate blue; fog linear, start 140 m, end 520 m. A warm `#B9785A` band is allowed only as a sky strip, never as fog |
| Sun (key) | `#FFF0E2`, 9,500 lx | elevation 40–45°; cliff and rock shadows must not cover objectives or deployment lanes |
| Ambient | `#5A70A0`, about 500 | cool fill; shadowed ground stays readable (no darker than `#1C2530` on screen) |

Vary ground facets by height, not at random: low is brine, high is ridge. If the clear
colour cannot be a gradient, use the fog colour for clear and keep the zenith for ambient.

## Officer portraits (two-tone posters)

Files: `assets/portraits/<key>.png`, `<key>_wounded.png`, `<key>_captured.png`, 1024×1280,
opaque for all 16 officers. Scale the 4:5 image to the frame rather than relying on pixel size.
`<key>` is the writer's key, lower case with the hyphen kept
(`ineth_varrow-sule`). Source: `art/portraits/` (`build.py` renders everything with
Pillow; `build.py --sheet out.jpg` makes a review sheet with a 64 px column;
`art/portraits/sheet.jpg` is the current one).

- **Face:** two flat tones split by one hard vertical light edge with a notch for the
  nose. Features are flat marks: shadow tone on the lit side, a deeper mark on the dark
  side. No gradients, no outlines.
- **Background:** League officers stand before tide rings, Synod officers before a
  furnace door behind a grate. Centre, spacing, door shape and bar direction differ per
  officer.
- **One glow accent each**, in the side colour: usually the collar rim (League) or the
  breast slits (Synod), otherwise the personal object.
- **Told apart by outline:** head shape, age, build, hair or headgear, posture, and one
  personal object: Slackwater's knot cord, Ninefathom's sounding lead,
  Varrow-Sule's statute folio, Ebbmark's goggles, Maudrey's loupe and clamps, Neap's
  order chit, Holdfast's spanner, Calloway-Ames's sash and crest, Tuyere's book and
  braid, Clinker's respirator and burn, Marl-Ochre's stylus, Swage's listening horn,
  Fuller's hook earring and scarf, Bloom's broken League collar, Quench's ledger plate,
  Aud-Marrow's kiln cap and lamp.
- **Wounded:** skin and background go grey; a pale dressing is added. **Captured:** the
  captor's background, darkened; the officer's glow is out; the head is a little bowed.
- **Use:** show at 64 px or larger. On squad cards crop nothing; the head is centred in
  the upper two thirds. Every face and outfit is invented; none is drawn from a person
  or an existing character. A new officer needs one function in `officers.py`.

## Galaxy map

A tabletop star chart: indigo void (`#070A14`), a faint hex-free dot grid, worlds as
faceted spheres on thin stems above the plane, supply lanes as thin lines that pulse in
the owner's glow colour, contested lanes dashed. Fleets are small tokens that hover
beside a world and tilt when moving. Stars are emissive octahedra. Fog of war dims to
wireframe grey rather than hiding.

## Highwater and the bridge

The last eight entries in `art/models/models.txt` pair League and Synod Bastions,
Howitzers, gunships and outposts. Source: `heavy.blood` and `post.blood`. The two
new outposts stand on matching one-unit circular footprints with base-centred
origins. Home-world architecture follows the original builders, not the current
flag. Rubble still uses the simulated footprint. Line troops and officers retain
their joint pivots under the new kit.

The fleet action and HQ are layered chart drawings, not extra 3D scenes.
`galaxy/orbit/` draws faction hulls, weapons and sky from a recorded clash;
`galaxy/quarters/` draws bridge machinery, watch crew, dispatch boards and a
selectable map. Ground weather and daylight are functions of battle time.
Use `CINDER_LOW=1` for the cheaper battle profile.

## Model contract

Files live in `assets/models/` as GLB (glTF 2.0, no textures). Sources are
`art/models/*.blood`; `art/build.sh` rebuilds them (see [bloodshot.md](bloodshot.md)).

- Every rigid part is a **named node**; its origin is its **pivot**; the rest pose has
  translation only. Animate by setting the node's local rotation. Children follow.
- Empty nodes (no mesh) mark points: `muzzle` (+Z out of the barrel), `vent` (smoke).
- Materials are named `<set>_hull|plate|dark|glow` with set `league`, `synod` or
  `neutral`. Added for fittings: `league_metal` (`#60808E`, metallic 0.9, roughness
  0.28: clasps, valves, rails, sights), `synod_metal` (`#96703E` dull brass, metallic
  0.9, roughness 0.4: rivets, hoops, pistons, shells) and `world_bone` (`#B2AC98`, pale
  strata and painted bands on scenery). Metal stays under a tenth of a model's surface. The engine may tint or swap any `*_glow` material (owner colour, hit flash).
- Find nodes and materials by name, never by index.

| File | Tris | Nodes (› = child; pivot in brackets) |
| --- | --- | --- |
| `league_line.glb`, `league_skirmisher.glb`, `league_heavy.glb` | 1,800 / 1,234 / 2,064 | `body` [hips] › `leg_l`, `leg_r` [hip, swing X], `arms` [shoulders, pitch X] › `muzzle` |
| `league_walker.glb` | 4,664 | `hull` [ring centre] › `leg_fl`, `leg_fr`, `leg_bl`, `leg_br` [ring socket] › `shin_*` [knee, above the ring]; `turret` [yaw Y] › `gun` [pitch X] › `muzzle` |
| `league_support.glb` | 1,990 | `body` › `leg_l`, `leg_r`, `arms` [wand] › `muzzle`, `float` [mast socket; sways] |
| `league_breacher.glb` | 1,813 | `body` › `leg_l`, `leg_r`, `arms` [shoulders; arms, hatch door and sprayer as one] › `muzzle` |
| `league_siege.glb` | 3,346 | `hull` › `leg_f`, `leg_bl`, `leg_br` [belt socket]; `turret` [yaw Y, carries crew] › `gun` [pitch X; modelled raised 55°] › `muzzle` |
| `league_carrier.glb` | 2,936 | `hull` › `pad_fl`, `pad_fr`, `pad_bl`, `pad_br` [strut joint; bob] |
| `synod_line.glb` | 1,156 | `body` [hips] › `leg_l`, `leg_r` [hip], `arms` [right shoulder; the arm is the gun, pitch X] › `muzzle`; `vent` |
| `synod_skirmisher.glb` | 668 | `body` [centre] › `leg_fl`, `leg_fr`, `leg_bl`, `leg_br` [hip, swing X], `gun` [pitch X] › `muzzle` |
| `synod_heavy.glb` | 1,052 | `body` [hips] › `leg_l`, `leg_r` [hip], `gun` [trunnion, pitch X; barrel is modelled raised 14°] › `muzzle`; `vent` |
| `synod_walker.glb` | 2,072 | `hull` [base] › `leg_fl`, `leg_fr`, `leg_bl`, `leg_br` [hip, one piece]; `turret` [waist, yaw Y] › `gun` [right shoulder, pitch X] › `muzzle`; `vent` |
| `synod_support.glb` | 1,040 | `body` › `leg_l`, `leg_r`, `arms` [bellows, right shoulder] › `muzzle`, `yoke` [0.36, 2.1, −0.05; rocks] › `vent` |
| `synod_breacher.glb` | 756 | `body` › `leg_l`, `leg_r`, `arms` [right shoulder; pick-hammer, swing X] › `muzzle`; `vent` |
| `synod_siege.glb` | 1,500 | `hull` (sledge) › `gun` [pitch X; modelled raised 50°] › `muzzle`; `vent` |
| `synod_carrier.glb` | 1,444 | `hull` › `wheel_fl`, `wheel_fr` [radius 0.62], `wheel_bl`, `wheel_br` [radius 0.95; spin X]; `vent` |
| `<side>_<kind>_officer.glb` (line, skirmisher, heavy, support, breacher) | +180 | same nodes as the plain kind. League mark: a tide-gauge staff with glow beads on the back and a second collar tier. Synod mark: a crooked staff with a hanging ember lantern |
| `objective_marker.glb` | 164 | `base`; `ring` [4 m up; spin Y, bob]. All glow is `neutral_glow`: tint by owner |
| `prop_rock_low.glb`, `prop_crates.glb`, `prop_wreck.glb` | ≤ 96 | one node; low cover, footprint radius 1 m, scale to the obstacle |
| `prop_rock_tall.glb`, `prop_coral.glb`, `prop_slag.glb` | ≤ 224 | one node; 4 m tall blockers, radius 1 m; basalt anywhere, coral on ocean worlds, slag on furnace worlds |
| `prop_fuel_tank.glb`, `prop_gantry.glb` | 236 / 256 | one node; depot tank (4 m tall, radius 1 m, blocks sight) and loading tower (7.5 m tall, legs inside radius 2.5 m, jib toward +Z) |
| `prop_barrier_league.glb`, `prop_barrier_synod.glb` | 360 / 84 | one node; low cover, 3 m along X, 1.1 m high |
| `prop_kelp.glb`, `prop_sea_stack.glb`, `prop_pontoon.glb` | 796 / 624 / 328 | one node; ocean worlds. Kelp: decoration, 0.6 m high, radius 1 m. Sea stack: blocker, radius 1 m, 4.1 m. Pontoon: low cover, radius 1 m, 1.2 m |
| `prop_clinker.glb`, `prop_pipe_run.glb`, `prop_dead_stack.glb` | 108 / 448 / 336 | one node; furnace worlds. Clinker: low cover, radius 1 m, 1.3 m, one small `world_lava_glow` seam. Pipe run: low cover, 3 m along X, 1.1 m. Dead stack: blocker, radius 1 m, 5 m |
| `prop_boulders.glb`, `prop_ridge.glb`, `prop_arch.glb` | 220 / 192 / 192 | one node; barren worlds. Boulders: low cover, radius 1 m, 1 m. Ridge: blocker, radius 1 m, 4.2 m. Arch: set piece, radius 2.6 m, 4.8 m, opening along Z |
| `prop_wall.glb`, `prop_pylon.glb`, `prop_shed.glb` | 180 / 520 / 364 | one node; settled worlds. Wall: low cover, 3 m along X, 1.1 m. Pylon: decoration, radius 0.6 m, arm ±1 m, 6.1 m, `neutral_glow` lamp. Shed: blocker, 4.3 × 3 m, roof at 2.9 m, one `neutral_glow` window on +Z |
| `map_world_ocean.glb`, `map_world_cinder.glb`, `map_world_barren.glb` | 180 | one node; radius 1, origin at centre |
| `map_fleet_league.glb`, `map_fleet_synod.glb` | 300 / 144 | one node; ~1.7 long, origin at centre, nose +Z |
| `map_star.glb`, `map_depot.glb` | 8 / 176 | one node; radius 1 / 0.6, origin at centre |

Left is +X (the model faces +Z). Siege and Carrier are true scale, like walkers. Stills of every model are in `art/stills/` (`<name>.jpg`
three angles, `<name>_far.jpg` a squad from about 35 m). Changes get announced to
battle-view and galaxy-view before a file changes.
