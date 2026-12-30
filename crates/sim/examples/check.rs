//! Plays every seed twice, compares all events, looks for broken invariants and times steps.
//! `cargo run --release -p sim --example check -- [seeds] [scenario]`
use sim::*;
use std::time::{Duration, Instant};

fn crosses_wall(terrain: &Terrain, a: Pos, b: Pos) -> bool {
    (0..=200).any(|i| {
        let p = a + (b - a) * (i as f32 / 200.0);
        terrain.obstacles.iter().any(|o| o.tall && o.pos.distance(p) < o.radius - 0.05)
    })
}

fn play(setup: BattleSetup, seed: u64, times: &mut Vec<Duration>) -> (Vec<Event>, Battle, usize) {
    let mut battle = Battle::new(setup, seed);
    let mut events = Vec::new();
    let mut faults = 0;
    while battle.outcome().is_none() {
        let start = Instant::now();
        battle.step();
        times.push(start.elapsed());
        let terrain = battle.terrain();
        for s in battle.squads() {
            for m in s.soldiers.iter().filter(|m| m.health > 0.0) {
                let inside = terrain.obstacles.iter().any(|o| o.tall && o.pos.distance(m.pos) < o.radius);
                let outside = m.pos.x.abs() > terrain.half_size.x || m.pos.y.abs() > terrain.half_size.y;
                faults += usize::from(inside || outside || !m.pos.length().is_finite() || !m.facing.length().is_finite());
            }
        }
        let new = battle.drain_events();
        for e in &new {
            if let EventKind::Shot { from, to, hit: true, .. } = e.kind {
                faults += usize::from(crosses_wall(battle.terrain(), from, to));
            }
        }
        events.extend(new);
    }
    (events, battle, faults)
}

fn main() {
    let seeds = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20);
    let name = std::env::args().nth(2);
    let setup = name.map_or_else(data::first_battle, |n| data::scenario(&n).expect("unknown scenario"));
    let mut times = Vec::new();
    let (mut differ, mut faults) = (0, 0);
    for seed in 0..seeds {
        let (a, battle, f) = play(setup.clone(), seed, &mut times);
        let (b, _, _) = play(setup.clone(), seed, &mut times);
        differ += usize::from(a != b);
        faults += f;
        let count = |f: fn(&EventKind) -> bool| a.iter().filter(|e| f(&e.kind)).count();
        let r = battle.result().expect("the battle ended");
        let left = |side| r.squads.iter().filter(|s| s.side == side).map(|s| s.survivors).sum::<u32>();
        println!(
            "{seed:3} {:?} {:?} {}s left {}/{} shots {} dead {} routs {} rallies {} taken {} decided {}",
            r.winner,
            r.end,
            r.seconds,
            left(Side::League),
            left(Side::Synod),
            count(|e| matches!(e, EventKind::Shot { .. })),
            count(|e| matches!(e, EventKind::Casualty { .. })),
            count(|e| matches!(e, EventKind::Routed { .. })),
            count(|e| matches!(e, EventKind::Rallied { .. })),
            count(|e| matches!(e, EventKind::ObjectiveTaken { .. })),
            count(|e| matches!(e, EventKind::Decided { .. })),
        );
    }
    times.sort();
    let mean = times.iter().sum::<Duration>() / times.len() as u32;
    println!(
        "{} squads, {} steps: mean {mean:?}, p99 {:?}, max {:?}",
        setup.squads.len(),
        times.len(),
        times[times.len() * 99 / 100],
        times[times.len() - 1]
    );
    println!("{differ} seeds with differing events, {faults} faults");
    std::process::exit(i32::from(differ + faults > 0));
}
