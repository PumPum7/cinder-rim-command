//! Paired one-turn Council directive probe. No save files are read or written.
//!
//! CARGO_TARGET_DIR=target/headless cargo run -j 2 -p campaign --example council -- \
//!   [first-seed=63201] [count=2] [last-turn=16] [cadet|standard|veteran=standard]
//!
//! League delegates its orders and rotates Fleet/Wards/Yards votes. Each eligible
//! directive branches from the same post-vote save, before either side plans, and
//! only the no-directive result is carried forward. The planner is allowed to react
//! to the directive (e.g. not paying to repair a world that Salvage just repaired).
//! Support never depletes on the main path, so this measures opportunities and
//! same-turn effects, not the value of spending support across a whole campaign.

use campaign::{Campaign, Difficulty, Directive, Phase, Site, WorldId};
use sim::{Battle, Choice, EventKind, Side::League, TICKS_PER_SECOND};
use std::{cmp::Reverse, env, error::Error};

const METRICS: [&str; 20] = [
    "battles",
    "League battle wins",
    "League battle losses",
    "battle draws",
    "battles at League worlds",
    "battles with League orbit permitted",
    "League orbital impacts",
    "League reserves scheduled",
    "League reserves landed",
    "newly destroyed cover",
    "League squads destroyed in battle",
    "League worlds held at close",
    "allegiance at close (starting League worlds still held)",
    "League materiel at close",
    "unspent support of this bloc",
    "campaign wins this turn",
    "campaign losses this turn",
    "Salvage target civil damage at close",
    "Salvage target still has ruins at close",
    "Salvage target still League at close",
];

#[derive(Default)]
struct Turn {
    results: [u64; 3], // wins, losses, draws
    home_battles: u64,
    orbital: u64,
    impacts: u64,
    scheduled: u64,
    landed: u64,
    landing_ticks: u64,
    destroyed: u64,
    squads_lost: u64,
}

/// The game's normal auto-resolution loop, with observers only.
fn play(c: &mut Campaign) -> Turn {
    c.delegate_turn(League).expect("League orders phase");
    c.end_turn().expect("end the orders phase");
    let mut totals = Turn::default();
    while let Some(pending) = c.pending_battles().first().cloned() {
        if matches!(pending.site, Site::World(at) if c.world(at).unwrap().owner == Some(League)) {
            totals.home_battles += 1;
        }
        let (setup, seed) = c.battle_setup(pending.id).expect("pending battle setup");
        let relief: Vec<_> = setup
            .operations
            .arrivals
            .iter()
            .filter_map(|&(id, _)| setup.squads.iter().any(|s| s.id == id && s.side == League).then_some(id))
            .collect();
        totals.orbital += u64::from(setup.operations.orbital[League as usize]);
        totals.scheduled += relief.len() as u64;
        let mut battle = Battle::new(setup, seed);
        battle.set_history(c.battle_history(pending.id));
        let result = loop {
            if let Some(result) = battle.result() {
                break result;
            }
            battle.step();
            for e in battle.drain_events() {
                match e.kind {
                    EventKind::Reinforced { squad, .. } if relief.contains(&squad) => {
                        totals.landed += 1;
                        totals.landing_ticks += u64::from(e.tick);
                    }
                    EventKind::OrbitalImpact { side: League, .. } => totals.impacts += 1,
                    _ => {}
                }
            }
        };
        totals.destroyed += result.destroyed.len() as u64;
        let report = c.apply_result(pending.id, &result).expect("valid battle result");
        totals.results[match report.winner {
            Some(League) => 0,
            Some(_) => 1,
            None => 2,
        }] += 1;
        totals.squads_lost += report.squads.iter().filter(|s| s.side == League && s.destroyed).count() as u64;
    }
    c.drain_events();
    totals
}

fn scores(c: &Campaign, t: &Turn, held: &[WorldId], order: Directive, target: WorldId) -> [u64; METRICS.len()] {
    let [wins, losses, draws] = t.results;
    let allegiance = held
        .iter()
        .map(|&id| c.world(id).unwrap())
        .filter(|w| w.owner == Some(League))
        .map(|w| u64::from(w.allegiance))
        .sum();
    let (damage, ruins, owner) = if order == Directive::Salvage {
        let w = c.world(target).unwrap();
        (u64::from(w.damage), u64::from(c.has_ruins(target)), u64::from(w.owner == Some(League)))
    } else {
        (0, 0, 0)
    };
    [
        wins + losses + draws,
        wins,
        losses,
        draws,
        t.home_battles,
        t.orbital,
        t.impacts,
        t.scheduled,
        t.landed,
        t.destroyed,
        t.squads_lost,
        c.worlds().iter().filter(|w| w.owner == Some(League)).count() as u64,
        allegiance,
        u64::from(c.materiel(League)),
        u64::from(c.council().support[order as usize]),
        u64::from(matches!(c.phase(), Phase::Over(outcome) if outcome.winner == Some(League))),
        u64::from(matches!(c.phase(), Phase::Over(outcome) if outcome.winner.is_some_and(|s| s != League))),
        damage,
        ruins,
        owner,
    ]
}

#[derive(Default)]
struct Probe {
    eligible: u64,
    applied: u64,
    first: Option<(u64, u32, WorldId)>,
    immediate_damage: u64,
    immediate_ruin_sites: u64,
    totals: [[u64; METRICS.len()]; 2],
    times: [(u64, u64); 2], // landed waves, sum of their actual landing ticks
}

impl Probe {
    fn add(&mut self, arm: usize, scores: [u64; METRICS.len()], turn: &Turn) {
        for (sum, n) in self.totals[arm].iter_mut().zip(scores) {
            *sum += n;
        }
        self.times[arm].0 += turn.landed;
        self.times[arm].1 += turn.landing_ticks;
    }

    fn print(&self, order: Directive, turns: u64) {
        println!(
            "\n{order:?}: eligible {}/{turns}; applied {}/{} eligible",
            self.eligible, self.applied, self.eligible
        );
        if let Some((seed, turn, at)) = self.first {
            print!("First application: seed {seed}, turn {turn}");
            if order == Directive::Salvage {
                print!(", world {}", at.0);
            }
            println!();
        }
        if self.eligible == 0 {
            return;
        }
        if order == Directive::Salvage {
            println!(
                "Immediate: {} civil damage removed, {} ruin sites cleared",
                self.immediate_damage, self.immediate_ruin_sites
            );
        }
        println!("Metric\tControl total\tDirective total\tDelta / eligible turn");
        for (i, label) in METRICS.iter().enumerate() {
            if i >= METRICS.len() - 3 && order != Directive::Salvage {
                continue;
            }
            let (a, b) = (self.totals[0][i], self.totals[1][i]);
            println!("{label}\t{a}\t{b}\t{:+.3}", (b as f64 - a as f64) / self.eligible as f64);
        }
        let mean = self.times.map(|(landings, ticks)| {
            if landings == 0 {
                "n/a".to_owned()
            } else {
                format!("{:.2}", ticks as f64 / landings as f64 / f64::from(TICKS_PER_SECOND))
            }
        });
        println!("Mean League landing second (landed flights only)\t{}\t{}", mean[0], mean[1]);
    }
}

fn target(c: &Campaign, order: Directive) -> Option<WorldId> {
    if order != Directive::Salvage {
        return c.can_direct(order, WorldId(0)).is_ok().then_some(WorldId(0));
    }
    c.worlds()
        .iter()
        .filter(|w| c.can_direct(order, w.id).is_ok())
        .max_by_key(|w| (w.damage, c.has_ruins(w.id), Reverse(w.id)))
        .map(|w| w.id)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let usage = "council [first-seed=63201] [count=2] [last-turn=16] [cadet|standard|veteran=standard]";
    if args.iter().any(|s| matches!(s.as_str(), "-h" | "--help")) {
        println!("{usage}");
        return Ok(());
    }
    if args.len() > 4 {
        return Err(usage.into());
    }
    let first = args.first().map_or("63201", String::as_str).parse::<u64>()?;
    let count = args.get(1).map_or("2", String::as_str).parse::<u64>()?;
    let until = args.get(2).map_or("16", String::as_str).parse::<u32>()?;
    let difficulty = match args.get(3).map_or("standard", String::as_str) {
        "cadet" => Difficulty::Cadet,
        "standard" => Difficulty::Standard,
        "veteran" => Difficulty::Veteran,
        _ => return Err(usage.into()),
    };
    let end = first.checked_add(count).filter(|_| count > 0 && until > 0).ok_or(usage)?;
    let mut probes: [Probe; 3] = Default::default();
    let mut turns = 0;
    for seed in first..end {
        let mut main = Campaign::new(seed, Some(League));
        main.set_difficulty(difficulty);
        while main.phase() == Phase::Orders && main.turn() <= until {
            let turn = main.turn();
            turns += 1;
            if main.council().pending {
                let act = main.council().index;
                let choice = [Choice::C, Choice::A, Choice::B][act % 3];
                // A ward vote costs materiel. If unaffordable, wait and retry until expiry.
                if main.motion(act).unwrap().responses[choice as usize].available {
                    main.vote(choice)?;
                }
            }
            let targets = Directive::ALL.map(|order| target(&main, order));
            let held: Vec<_> = main.worlds().iter().filter(|w| w.owner == Some(League)).map(|w| w.id).collect();
            let save = main.save();
            // Every arm, including control, starts from this exact serialized state.
            main = Campaign::load(&save)?;
            let control = play(&mut main);
            for ((order, at), probe) in Directive::ALL.into_iter().zip(targets).zip(&mut probes) {
                let Some(at) = at else { continue };
                let mut treated = Campaign::load(&save)?;
                let damage = treated.world(at).unwrap().damage;
                let ruins = treated.has_ruins(at);
                treated.direct(order, at)?;
                let repaired = u64::from(damage - treated.world(at).unwrap().damage);
                let cleared = u64::from(ruins && !treated.has_ruins(at));
                let directed = play(&mut treated);
                let applied = match order {
                    Directive::SafePassage => control.orbital > 0 || directed.home_battles > 0,
                    Directive::Salvage => repaired > 0 || cleared > 0,
                    Directive::RapidLift => directed.scheduled > 0,
                };
                probe.eligible += 1;
                probe.applied += u64::from(applied);
                if applied {
                    probe.first.get_or_insert((seed, turn, at));
                }
                probe.immediate_damage += repaired;
                probe.immediate_ruin_sites += cleared;
                probe.add(0, scores(&main, &control, &held, order, at), &control);
                probe.add(1, scores(&treated, &directed, &held, order, at), &directed);
            }
        }
    }
    println!(
        "League vs {difficulty:?}: seeds {first}..{end} (exclusive), through turn {until}, {turns} Orders checkpoints"
    );
    println!(
        "Applied = protected world battle or suppressed orbital permission, immediate repair, or scheduled League relief, respectively."
    );
    println!(
        "Control and directive totals are paired within each directive only; do not compare raw totals across directives."
    );
    for (order, probe) in Directive::ALL.into_iter().zip(&probes) {
        probe.print(order, turns);
    }
    Ok(())
}
