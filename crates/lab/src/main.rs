//! Deterministic paired battle experiments.
mod recall;
mod report;
mod scenarios;
use report::Report;
use scenarios::scenario;
use sim::*;
use std::{env, process::ExitCode, thread};

const HELP: &str = "lab batch|traits|runs|orders [seed-count=20] [first-seed=1] [scenario=first]\nlab saltern [seed-count=20] [first-seed=1] [shipped|hold-all|hold-0|hold-2-3|support|breacher|siege|carrier]\nlab replay|transcript|recall [seed=1] [scenario=first]\nUse first-swapped to inspect the opposite deployment.\nProbes: hold-2-3, seeded-ocean-league-4, support, siege, breacher, carrier, transport, specialists (Saltern), showcase (game specialists).\nGame scenarios: descent (Breakwater) adds reserves, orbital strikes and destructible cover.\nHighwater: use highwater for 12-a-side waves, heavy armour, gunship runs, and shifting objective priorities.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn number(arg: Option<String>, default: u64) -> Result<u64, String> {
    arg.map_or(Ok(default), |a| {
        a.parse().map_err(|_| format!("Bad integer {a}\n{HELP}"))
    })
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "batch".into());
    let count = match mode.as_str() {
        "--help" | "help" | "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        "batch" | "traits" | "runs" | "orders" | "saltern" => number(args.next(), 20)?,
        "replay" | "transcript" | "recall" => 1,
        _ => return Err(HELP.into()),
    };
    let seed = number(args.next(), 1)?;
    let name = args.next();
    if args.next().is_some() || count == 0 || seed.checked_add(count - 1).is_none() {
        return Err(HELP.into());
    }
    if mode == "saltern" {
        return saltern(seed, count, name.as_deref());
    }
    let name = name.unwrap_or_else(|| "first".into());
    let setup = scenario(&name, seed)?;
    if matches!(mode.as_str(), "transcript" | "replay" | "recall") {
        play(&setup, seed, &mode)?.details();
        return Ok(());
    }
    let mut fields = vec![name.as_str()];
    if name == "first" {
        fields.push("first-swapped");
    } else if name == "mirror" {
        fields.push("mirror-swapped");
    }
    if mode == "runs" {
        println!(
            "scenario,seed,winner,end,seconds,league_troops,league_squads,league_routs,synod_troops,synod_squads,synod_routs"
        );
    } else {
        println!(
            "{} | seeds {seed}..={} | {} deployment(s)",
            setup.name,
            seed + (count - 1),
            fields.len()
        );
    }
    let batch = |change: &(dyn Fn(&mut SquadSetup) + Sync)| {
        let mut total = Report::default();
        for label in &fields {
            let r = simulate(change, seed, count, label, mode == "runs", 8)?;
            if mode == "batch" && fields.len() > 1 {
                r.summary(label);
            }
            total.merge(r);
        }
        Ok::<_, String>(total)
    };
    match mode.as_str() {
        "batch" => batch(&|_| {})?.details(),
        "runs" => {
            batch(&|_| {})?;
        }
        "orders" => {
            for (name, order) in [
                ("Take", Order::Take as fn(Pos) -> Order),
                ("Hold", Order::Hold),
                ("Harass", Order::Harass),
            ] {
                let result = batch(&|s| {
                    let (Order::Take(p) | Order::Hold(p) | Order::Harass(p) | Order::FallBack(p)) =
                        s.order;
                    s.order = order(p);
                })?;
                result.comparison(name);
            }
        }
        _ => {
            for name in ["aggression", "caution", "loyalty", "cunning"] {
                for value in [0.1, 0.9] {
                    let result = batch(&|s| {
                        let t = &mut s.officer.traits;
                        match name {
                            "aggression" => t.aggression = value,
                            "caution" => t.caution = value,
                            "loyalty" => t.loyalty = value,
                            _ => t.cunning = value,
                        }
                    })?;
                    result.comparison(&format!("{name} {value}"));
                }
            }
        }
    }
    Ok(())
}

fn saltern(seed: u64, count: u64, only: Option<&str>) -> Result<(), String> {
    let variants = [
        "shipped", "hold-all", "hold-0", "hold-2-3", "support", "breacher", "siege", "carrier",
    ];
    if let Some(name) = only
        && !variants.contains(&name)
    {
        return Err(format!(
            "Unknown Saltern variant {name}: {}",
            variants.join(", ")
        ));
    }
    println!("variant,first_seed,battles,league_wins,synod_wins,draws,league_win_pct,mean_seconds");
    for variant in variants {
        if only.is_none_or(|name| variant == name) {
            simulate(&|_| {}, seed, count, variant, false, 2)?.balance_row(variant, seed);
        }
    }
    Ok(())
}

fn simulate(
    change: &(dyn Fn(&mut SquadSetup) + Sync),
    seed: u64,
    count: u64,
    label: &str,
    csv: bool,
    max_jobs: u64,
) -> Result<Report, String> {
    let jobs = (thread::available_parallelism().map_or(1, usize::from) as u64)
        .min(count)
        .min(max_jobs);
    thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs)
            .map(|start| {
                scope.spawn(move || {
                    let mut report = Report::default();
                    let mut rows = Vec::new();
                    for i in (start..count).step_by(jobs as usize) {
                        let mut setup = scenario(label, seed + i)?;
                        for s in &mut setup.squads {
                            if s.side == Side::League {
                                change(s)
                            }
                        }
                        let r = play(&setup, seed + i, "batch")
                            .map_err(|e| format!("seed {} {label}: {e}", seed + i))?;
                        if csv {
                            rows.push((seed + i, r.csv()));
                        }
                        report.merge(r);
                    }
                    Ok::<_, String>((report, rows))
                })
            })
            .collect();
        let mut total = Report::default();
        let mut rows = Vec::new();
        for w in workers {
            let (report, chunk) = w.join().expect("battle worker panicked")?;
            total.merge(report);
            rows.extend(chunk);
        }
        rows.sort_unstable_by_key(|r| r.0);
        for (seed, row) in rows {
            println!("{label},{seed},{row}");
        }
        Ok(total)
    })
}
fn play(setup: &BattleSetup, seed: u64, mode: &str) -> Result<Report, String> {
    let mut battle = Battle::new(setup.clone(), seed);
    let mut replay = (mode == "replay").then(|| Battle::new(setup.clone(), seed));
    let verbose = mode == "transcript";
    if verbose {
        println!("{} | seed {seed}", battle.name());
        for s in battle.squads() {
            let u = &s.setup;
            let reserve = battle.arrival_tick(u.id).map_or_else(String::new, |tick| {
                format!(" (reserve at {:.1}s)", tick as f64 / TICKS_PER_SECOND as f64)
            });
            let unit = battle.variant(u.id).map_or_else(|| format!("{:?}", u.kind), str::to_owned);
            println!(
                "#{:<3} {:?} {unit} ×{} — {}: {:?}{reserve}",
                u.id.0,
                u.side,
                s.alive(),
                u.officer.name,
                s.order
            );
        }
    }
    let mut report = Report::default();
    let mut watches = vec![report::Watch::default(); battle.squads().len()];
    let mut event_count = 0;
    let mut stage = 0;
    for _ in 0..=setup.time_limit_seconds * TICKS_PER_SECOND {
        if verbose && battle.highwater() && battle.stage() != stage {
            stage = battle.stage();
            let weights: Vec<_> = (0..battle.objectives().len())
                .map(|index| battle.objective_weight(index))
                .collect();
            println!(
                "{:7.2}s  Highwater stage {stage}, objective weights {weights:?}",
                battle.tick() as f64 / TICKS_PER_SECOND as f64
            );
        }
        let events = battle.drain_events();
        if let Some(other) = &mut replay {
            let copy = other.drain_events();
            if events != copy {
                let i = events.iter().zip(&copy).take_while(|(a, b)| a == b).count();
                return Err(format!(
                    "tick {} event {}: {:?} != {:?}",
                    battle.tick(),
                    event_count + i,
                    events.get(i),
                    copy.get(i)
                ));
            }
            if battle.result() != other.result()
                || battle.tick() != other.tick()
                || battle.stage() != other.stage()
            {
                return Err(format!(
                    "tick {}: clock, stage, or outcome differs",
                    battle.tick()
                ));
            }
        }
        event_count += events.len();
        for event in events {
            report.event(&battle, event, verbose);
        }
        if battle.tick() > 0 {
            report.sample(&battle, &mut watches, seed, verbose)?;
        }
        if let Some(result) = battle.result() {
            if replay.is_some() {
                println!(
                    "Replay OK: seed {seed}, {} ticks, {event_count} matching events",
                    battle.tick()
                );
            }
            report.finish(&battle, result, seed)?;
            return Ok(report);
        }
        if mode == "recall" {
            recall::probe(&mut battle)?;
        }
        battle.step();
        if let Some(other) = &mut replay {
            other.step();
        }
    }
    Err("no outcome by time limit".into())
}
