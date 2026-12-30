//! Plays whole campaigns without graphics, both sides automated.
//! `cargo run --release -p campaign --example autoplay -- [campaigns] [first seed] [log] [player] [cadet|standard|veteran]`
//! `log` prints every event and the officers of the first campaign. With `player` the League
//! belongs to a player who delegates the fleets and answers decisions by turns with a, b and c.
use campaign::{Campaign, CampaignEvent, Difficulty, Phase};
use sim::Side;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

struct Played {
    seed: u64,
    turns: u32,
    end: String,
    line: String,
    /// How often each kind of event came up.
    seen: BTreeMap<String, u32>,
    /// Scheduled battle operations, read from each setup before it is resolved.
    ops: Operations,
}

/// Scheduled descent effects across one campaign. Counts only; no battle is
/// run to collect them.
#[derive(Default, Clone, Copy)]
struct Operations {
    /// Battles with at least one reserve squad due to land.
    reserve_battles: u32,
    /// Scheduled landings across all battles.
    landings: u32,
    /// Battles where at least one side has orbital fire.
    orbital_battles: u32,
    /// Eligible structures targeted across all battles.
    structures: u32,
    /// Pre-existing ruins present across all battles.
    ruins: u32,
    /// Most squads any one side fielded in a single battle.
    max_squads: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(1u64);
    let (count, first) = (number(0).max(1), number(1));
    let log = args.iter().any(|a| a == "log");
    let player = args.iter().any(|a| a == "player").then_some(Side::League);

    let difficulty = if args.iter().any(|a| a == "cadet") {
        Difficulty::Cadet
    } else if args.iter().any(|a| a == "veteran") {
        Difficulty::Veteran
    } else {
        Difficulty::Standard
    };

    // Four at a time; the lines still come out in seed order.
    let next = AtomicU64::new(first);
    let mut results: Vec<Played> = std::thread::scope(|scope| {
        let work = || {
            let mut done = vec![];
            loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= first + count {
                    return done;
                }
                done.push(play(seed, player, difficulty, log && seed == first));
            }
        };
        let workers: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().expect("campaign failed")).collect()
    });
    results.sort_by_key(|r| r.seed);

    let mut ends: BTreeMap<&str, u32> = BTreeMap::new();
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    for Played { end, line, seen: events, .. } in &results {
        println!("{line}");
        *ends.entry(end).or_default() += 1;
        for (event, n) in events {
            *seen.entry(event).or_default() += n;
        }
    }
    let mut lengths: Vec<u32> = results.iter().map(|r| r.turns).collect();
    lengths.sort();
    let last = lengths.len() - 1;
    println!("\nTurns: shortest {}, median {}, longest {}", lengths[0], lengths[last / 2], lengths[last]);
    for (end, n) in ends {
        println!("{n:4} x {end}");
    }
    println!("\nPer campaign:");
    for (event, n) in seen {
        println!("{:7.1} {event}", n as f32 / count as f32);
    }
    let mut ops = Operations::default();
    for r in &results {
        ops.reserve_battles += r.ops.reserve_battles;
        ops.landings += r.ops.landings;
        ops.orbital_battles += r.ops.orbital_battles;
        ops.structures += r.ops.structures;
        ops.ruins += r.ops.ruins;
        ops.max_squads = ops.max_squads.max(r.ops.max_squads);
    }
    let per = |n: u32| n as f32 / count as f32;
    println!("\nOperations (total, per campaign):");
    println!("  battles with a reserve: {:5} {:6.1}", ops.reserve_battles, per(ops.reserve_battles));
    println!("  scheduled landings: {:5} {:6.1}", ops.landings, per(ops.landings));
    println!("  battles with orbital fire: {:5} {:6.1}", ops.orbital_battles, per(ops.orbital_battles));
    println!("  eligible structures: {:5} {:6.1}", ops.structures, per(ops.structures));
    println!("  pre-existing ruins: {:5} {:6.1}", ops.ruins, per(ops.ruins));
    println!("  max squads by one side: {:5}", ops.max_squads);
}

fn play(seed: u64, player: Option<Side>, difficulty: Difficulty, log: bool) -> Played {
    let started = std::time::Instant::now();
    let mut c = Campaign::new(seed, player);
    c.set_difficulty(difficulty);
    if log {
        println!("Synod: {} / {difficulty:?}", c.doctrine(Side::Synod));
    }
    let (mut battles, mut attacker_wins, mut draws, mut taken, mut lost) = (0, 0, 0, 0, [0, 0]);
    let mut fates = [0; 3];
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut ops = Operations::default();
    while !matches!(c.phase(), Phase::Over(_)) {
        // Continuing from a save must be the same as never having stopped.
        let mut twin = Campaign::load(&c.save()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert!(twin == c, "seed {seed} turn {}: the save differs", c.turn());

        match c.pending_battles().first().map(|b| b.id) {
            Some(id) => {
                let setup = c.battle_setup(id);
                assert_eq!(setup, twin.battle_setup(id));
                if let Some((setup, _)) = &setup {
                    tally(&mut ops, setup);
                }
                let r = c.auto_resolve(id).expect("pending battle");
                battles += 1;
                attacker_wins += (r.winner == Some(r.attacker)) as u32;
                draws += r.winner.is_none() as u32;
            }
            None => {
                if let Some(side) = player {
                    for c in [&mut c, &mut twin] {
                        for d in c.dilemmas() {
                            let choices = c.choices(d.id);
                            let choice = choices[d.id.0 as usize % choices.len()];
                            c.decide(side, d.id, choice).expect("an offered choice");
                        }
                        c.delegate_turn(side).expect("orders phase");
                    }
                }
                c.end_turn().expect("orders phase");
                twin.end_turn().expect("orders phase");
                assert!(twin == c, "seed {seed} turn {}: the loaded game diverged", c.turn());
            }
        }
        for e in c.drain_events() {
            let name = match &e {
                CampaignEvent::DecisionSettled { situation, choice, .. } => {
                    format!("Settled {} {}", situation.kind().id(), choice.id())
                }
                CampaignEvent::BondChanged { bond, .. } => format!("Bond now {bond:?}"),
                CampaignEvent::OfficerMarked { mark, .. } => format!("Mark {}", mark.id()),
                e => format!("{e:?}").split([' ', '(']).next().unwrap_or_default().to_string(),
            };
            *seen.entry(name).or_default() += 1;
            match &e {
                CampaignEvent::WorldTaken { from: Some(_), .. } => taken += 1,
                CampaignEvent::SquadLost { side, .. } | CampaignEvent::SquadDisbanded { side, .. } => {
                    lost[*side as usize] += 1
                }
                CampaignEvent::OfficerWounded { .. } => fates[0] += 1,
                CampaignEvent::OfficerCaptured { .. } => fates[1] += 1,
                CampaignEvent::OfficerKilled { .. } => fates[2] += 1,
                _ => {}
            }
            if log {
                println!("{e:?}");
            }
        }
        if log && c.phase() == Phase::Orders {
            print_sides(&c);
        }
    }
    if log {
        print_officers(&c);
    }
    let Phase::Over(end) = c.phase() else { unreachable!() };
    let end = format!("{:?} by {:?}", end.winner, end.cause);
    let line = format!(
        "seed {seed}: {end} on turn {}; {battles} battles ({attacker_wins} won by the attacker, {draws} drawn), \
         {taken} conquests, squads lost {lost:?}, officers wounded/captured/killed {fates:?}, {:.1} s",
        c.turn(),
        started.elapsed().as_secs_f32()
    );
    Played { seed, turns: c.turn(), end, line, seen, ops }
}

/// Reads a pending battle's scheduled operations. The setup is already built for the
/// save comparison; nothing here runs the battle.
fn tally(ops: &mut Operations, setup: &sim::BattleSetup) {
    let o = &setup.operations;
    ops.reserve_battles += u32::from(!o.arrivals.is_empty());
    ops.landings += o.arrivals.len() as u32;
    ops.orbital_battles += u32::from(o.orbital.iter().any(|&flag| flag));
    ops.structures += o.structures.len() as u32;
    ops.ruins += o.ruins.len() as u32;
    for side in [Side::League, Side::Synod] {
        let n = setup.squads.iter().filter(|s| s.side == side).count() as u32;
        ops.max_squads = ops.max_squads.max(n);
    }
}

fn print_officers(c: &Campaign) {
    for o in c.officers().iter().filter(|o| o.history.len() > 4).take(12) {
        println!("\n{} {}, {:?} {:?}, rank {}, {:?}", o.title, o.name, o.side, o.branch, o.rank(), o.status);
        println!("  {:?}\n  {:?}", o.origin, o.traits);
        for (other, bond) in c.relationships(o.id) {
            println!("  {bond:?}: {}", c.officer(other).map_or("?", |o| o.name.as_str()));
        }
        for m in &o.history {
            println!("  Turn {}: {}", m.turn, c.tell(m));
        }
    }
}

fn print_sides(c: &Campaign) {
    for side in [Side::League, Side::Synod] {
        let fleets: Vec<String> = c
            .fleets()
            .iter()
            .filter(|f| f.side == side)
            .map(|f| format!("{}@{} {:.1}/{}", f.id.0, f.at.0, f.strength(), f.squads.len()))
            .collect();
        let worlds = c.worlds().iter().filter(|w| w.owner == Some(side)).count();
        let (output, upkeep, materiel) = (c.output(side), c.upkeep(side), c.materiel(side));
        println!("  {side:?}: worlds {worlds} output {output} upkeep {upkeep} materiel {materiel} fleets {fleets:?}");
    }
}
