# Campaign

In `crates/campaign`, balance numbers are in
`src/rules.rs`; the map, starting forces and names are in `src/content.rs`.

## Turn

1. `Phase::Orders`. The player gives commands. Each returns `Result<_, CommandError>`, and
   the error's `Display` text can be shown as is.
2. `end_turn()` plans for the automated side and moves all fleets at once, one lane each.
   Meetings become battles. Where both sides bring fleets, admirals fight for
   orbit first. The replay is a record, not another player turn.
3. `Phase::Battles`, if any. For each of `pending_battles()`:
   - play it: `battle_setup(id)` gives the `BattleSetup` and seed. Set `battle_history(id)` on the simulation before its first step. When
     `battle.result()` is `Some`, call `apply_result(id, &result)`; or
   - skip it: `auto_resolve(id)`.

   - leave: `withdrawal(side, id)` says whether that is possible, where the fleets go and how
     many garrison squads would be captured; `withdraw(side, id)` does it. The enemy gets the
     field, and pursuit costs a tenth of soldiers and hull. It needs a fleet in the battle and
     an adjacent world that is not enemy-owned or enemy-occupied. After meeting on a lane it
     is always possible. The automated side never withdraws.

   `forecast(id, runs)` gives the odds by fighting the battle with other seeds. Ten runs take
   about 0.4 s in a release build, so run it on a clone in a background task.
   `ground(site)` is the kind of world to draw.
   The first two return a `BattleReport`. Settling the last battle finishes the turn.
4. The turn finishes: ship repairs, conquest, treaties, homefront, works, supply, replacements, recovery, new squads,
   prisoner exchange, end check. Then `Phase::Orders` again or `Phase::Over(outcome)`.

**Delegate** (`delegate_turn(side)`) lets staff plan a player's turn. Like automated sides,
they can rebuild one damaged productive world or invest spare funds in Works before
mustering and setting fleet courses. They do not vote or spend political support.
You can change orders but can't undo spending.
`drain_events()` returns everything that happened, in order, for animation and the log.

```rust
let mut c = Campaign::new(seed, Some(Side::League)); // None: both sides automated
c.order_fleet(Side::League, fleet, FleetOrder::Move(world))?;
c.raise_squad(Side::League, yard, UnitKind::Line)?;
c.end_turn()?;
while let Some(b) = c.pending_battles().first().map(|b| b.id) {
    c.auto_resolve(b)?;
}
```

## Rules

- **Map.** 28 worlds; world `27 - i` mirrors world `i`. Positions are in map units, x from
  -100 to 100, y from -60 to 60. Ombrel Sound and Hearthseat are the capitals.
- **Fleets** are always at a world between turns. `Move` can name any world; `route()` shows
  the path. Fleets crossing one lane in opposite directions stop and fight over its
  waystation: only the winner tries again next turn. `Patrol` joins the defence of an
  attacked neighbour, unless its own post is attacked.
- **Taking worlds.** Fleets must be alone at a world without a garrison: one turn for a
  neutral world, two for an enemy one, three for a capital (`world.occupation`). An occupied
  world is cut off, and a taken one produces nothing at first. Fortifications add one
  occupation turn and are lost on capture.
- **Battles.** Up to six squads per side start on the ground. Normally up to two
  additional infantry squads can fly in on worlds from forces present. Without extra
  infantry, a force of at least four with two infantry can hold one for the first lift.
  The ordinary flights arrive at 14 and 26 seconds. A side with at least nine
  squads brings up to twelve, including vehicle reserves. The six possible landing
  slots are 14, 26, 40, 48, 85 and 93 seconds. Priority lift advances them all by
  six seconds. One large force activates Highwater rules for both armies.
  A side can collapse before the landings: unlanded
  troops earn no combat XP or officer deeds. Lane battles have no lifts or bombardment.
- **Orbital fire.** A side needs four participants and a participating fleet with supply
  and no short rations. Enemy orbital control bars support. The sole eligible
  side goes first, otherwise the seed decides.
  Warning at 18 s, impact six seconds later, then alternating 32 s slots. Each side
  fires at most once per 64 seconds. Both sides can be hurt inside the 16 m radius.
- **Ruins.** Orbital fire can destroy low cover and tall field structures; Siege can
  breach the latter too. Each world's damage persists independently of its owner
  and civil damage counter. Rebuild or Yard detail restores the field. Wrecks of
  individual vehicles are not retained between battles.
- **The sides differ.** League squads are cheap, quick to raise and refill anywhere on the
  network. Synod squads are stronger, cost more and refill only at yards.
- **Supply.** Worlds connected to the capital through own worlds form the network. Only they
  produce. Fleets on the network or next to it are in supply; others use up
  `fleet.supply`, then starve.
- **Losses** are lasting. Some casualties return from hospital. Replacements arrive at
  network worlds, cost materiel and dilute experience. A beaten fleet falls back to an
  adjacent world without enemies; with none, it surrenders. A draw counts as a failed attack.
  Infantry under a quarter of full strength is merged into other squads.
- **Officers** can be wounded, captured or killed. Prisoners are exchanged one for one.
- **The end.** Hold the enemy capital for three turns, hold 22 worlds, destroy the enemy
  army, negotiate a Concord, or have a clearly stronger economy when turn 60
  ends. Military victory takes priority, then Concord, then the economic tiebreak.
- **Sight.** `sees(side, world)` covers one lane around own worlds and fleets. Hide enemy
  fleets, garrisons and their events elsewhere, and never show enemy orders. Ownership is
  public. The planner obeys the same limits.

## World projects, mentorship and doctrines

- A battle on a world adds one damage (maximum three) and costs ten points of local
  allegiance. A new owner starts at 30 allegiance after conquest, 55 after a neutral
  claim. Resistance below 40 or damage of two or more costs one point of output,
  not two if both apply. Quiet, supplied populations recover. Garrisoned mines and
  ruins repair every second turn instead of every fourth. Ocean and furnace garrisons,
  and colony and relay communities, speed allegiance recovery.
- In Orders, choose **Survey**. A League world outside occupation can run one project
  per turn. **Fortify** costs four materiel and ten allegiance for +5% defender accuracy
  and an extra occupation turn. **Rebuild** costs three to clear up to two damage,
  restore up to 20 allegiance and reduce unrest by one turn. It does not repair a
  separately wrecked muster yard.
- At each fleet or garrison, pair the most experienced active officer of rank 1+
  with the least experienced rank 0, then the next two, and so on. When both serve
  in the same battle and return free, each records it and the junior gains 8 XP.
  The honour roll distinguishes confirmed deaths from officers who disappeared.
- The Synod's seed determines a doctrine: Furnace Spear targets yards and capitals,
  Chainbreak Covenant looks for supply junctions, Iron Ring prefers defence and
  consolidation. Cadet keeps a larger muster reserve, avoids joint attacks and
  considers unseen non-capital yards within two lanes at reduced priority.
  Standard can target a charted yard within two lanes or capital within three.
  Veteran plans over longer distances, but only targets an unseen enemy capital
  from turn nine. A visible capital is always fair game. Veteran also responds to
  threats to its own capital and supply.
  The player can read the doctrine in Reports, not the actual enemy orders.

## Works, Front and Letters

- **Survey → Works.** Each world has its own recipe. Production starts at one raw
  unit per turn (cap six). An Extractor costs two materiel and doubles harvest.
  A Refinery costs three and turns three raw into one finished shipment per turn
  (cap three). A connected world ships one available batch for one materiel, even
  the turn it is made. These exports are separate from base output. Stocks and
  facilities survive conquest. Building consumes the same local project slot as
  Rebuild or Fortify. Occupation, unrest, a wrecked yard or a strike pauses work.
  Workers strike below 40 allegiance or below 60 without a garrison.
- **Front.** After movement each side records only contacts it sees. The archive
  lasts four turns. Pressure compares nearby sightings, not hidden orders; closing
  contacts can flag a League world at risk. Veteran uses uncleared contacts when
  estimating hidden forces and can send a spare patrol on a feint during an assault.
  To stage one yourself, select a supplied fleet of one to three squads with at
  least two supply on an unoccupied friendly world. Choose a friendly or neutral
  neighbour close to enemy territory with no visible hostile fleet or occupation.
  A feint is a real move with a planned return next turn, not a decoy token. A new
  order cancels the return. The four-turn cooldown applies to the whole side.
- **Letters.** From turn two, a serving officer can petition at most once and offers
  are at least four turns apart. A ward or joint watch costs five materiel to start.
  Keep the signer on the original supplied world for the next turn. Joint watches
  also require the same junior and squad at the same post. Successful follow-ups
  can improve allegiance or squad experience and the officers' relationship.
  From turn nine, two more requests can appear. A clerk at a world with three
  raw in stock can propose a cooperative; an officer on scarred ground or a veteran
  can survey shelters. Each costs two to start. Next turn, spend the local project
  on a refinery (three materiel, up to +10 allegiance) or fortification (four,
  −10 allegiance and +10 officer XP), respectively. The free alternatives are
  ledger training (+5 officer XP) and a vigil (up to +8 allegiance). Normal
  project eligibility still applies. Read the default before ending the turn.

## Slack Bell Council

League players can vote once per four-turn sitting, from turns 1–4 through 21–24.
Abstention is free. Each bloc starts with one support, holds at most five and
gains two when backed. Wards displace Fleet, Yards displace Wards, Fleet displaces
Yards: the displaced bloc loses one, down to zero. Effects are printed before the
vote. Seat the wards in Act I and subsequent conquests start at 35 allegiance
instead of 30. The roll and contract decisions affect later testimony.

Spend two support of the matching bloc on **one directive per turn** during Orders:
Wards' **Quiet skies** withholds League bombardment and prevents battle allegiance
loss on League worlds. Yards' **Yard detail** immediately repairs one civil damage
and all terrain scars at the selected unoccupied League world. Fleet's **Priority
lift** advances League landings to 8 and 20 seconds. Check once after movement:
if no world engagement qualifies for Quiet skies (League world or eligible League
bombardment) or Priority lift (League relief), return one of the two support,
up to the cap. The other pays for mobilisation. Withdrawing after contact does
not refund the order. Yard detail is immediate and never refunded. Support
carries over; orders do not.
The final chart includes the political record irrespective of the military winner.

## Admiralty

A fleet has a flagship, two frigates, escort, fighters and bombers. Up to the
three readiest fleets per side fight. The highest-ranked commander leads.
Hold the line is steady. Press beats Stand off, Stand off beats Screen, Screen
beats Press. Damaged ships may withdraw. Boarding targets hulls below 40%;
captured ships are losses, not reinforcements for the victor. A crippled flagship
is towed out. The Synod can learn repeated stances from four past clashes; it
doesn't read the current order. Veteran planners also respond to sustained
concentrations in frontier reports.

The defeated side loses bombardment for this ground battle. Its participating
fleets lose a supply point if above one, cannot restock and get no hull repair
that turn. Otherwise a working friendly yard restores 25% of maximum hull,
including replacements. Supply range alone gives 10%, survivors only.
Space damage never directly removes ground squads.

## Embassy and Homefront

Each of four powers speaks for two border worlds. Charters earn 1–2 materiel
unless the enemy holds both. A guarantee instead costs one per home you rule.
Both keep your fleets from automatically annexing unclaimed homes. Alliances
are exclusive, including between rival powers. An unguarded neutral home can
join directly; enemy-held homes lose 8 allegiance per turn and need allegiance
15 or less and no defending force. At most one home per ally joins each turn.
Breaking a pact yields four materiel but costs 30 reputation and an eight-turn
embargo. On Standard and Veteran the Synod can compete once you enter diplomacy.

**Concord:** guarantee the Escrow and two other powers (alliances count), earn
15 reputation, hold 11 worlds, secure your capital, avoid holding the enemy's
capital and keep three turns of restraint. Opening talks costs 10 materiel.
All terms met earns a point each turn; four wins the war. A miss costs one point
or ends talks at zero. Breaking a treaty collapses talks.

World battles, not withdrawals or lanes, cause deaths and displacement. The
census includes survivors in shelters. Quiet skies halves civilian losses and
reduces the exhaustion cost from five to three. Exhaustion starts increasing
pressure in troubled settlements at 50. At 100 pressure a government gets a
warning turn. Staying there triggers an uprising: output stops for three
upkeeps, forts fall and queued builds slip by a turn. A relief convoy costs
three materiel once per turn, returns up to 600 people, reduces pressure by 45
and exhaustion by six, and restores 12 allegiance. Keep supplied, garrisoned
and out of unrest for faster resettlement.

## Determinism

Random draws depend only on the seed, turn, purpose and id. The same seed, commands and
battle results give the same campaign, also after loading.

## Saves

`save()` returns text and `Campaign::load(&str)` reads it; the game chooses the file. Saving
works in every phase, also between battles, but not inside one. Undrained events are not
saved. Only v8 is accepted; no migration is attempted. Industry, intelligence,
stories, theatre, council, orbit, compact and homefront records are mandatory even when empty. A rejected
load leaves the current campaign and the file intact. Raise `VERSION` in
`src/save.rs` when the format changes.

## Trying it

```sh
CARGO_TARGET_DIR=target/headless cargo run --release -p campaign --example autoplay -- 80 1
```

plays 80 campaigns from seed 1 with both sides automated and prints lengths and winners. Add
`log` for every event of the first one. It also saves and reloads at every step and stops if
the loaded campaign differs or plays out differently. Add `player` for a delegated
League that cycles through decision answers. Add `cadet`, `standard` (default)
or `veteran` to select the Synod planning level.
