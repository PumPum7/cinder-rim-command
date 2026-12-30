//! Prints every squad at intervals: `trace -- [seed] [seconds between lines] [scenario]`.
use sim::*;

fn main() {
    let mut args = std::env::args().skip(1).filter_map(|a| a.parse::<u64>().ok());
    let setup = std::env::args().nth(3).map_or_else(data::first_battle, |n| data::scenario(&n).expect("unknown scenario"));
    let mut battle = Battle::new(setup, args.next().unwrap_or(1));
    let every = args.next().unwrap_or(20).max(1) as u32 * TICKS_PER_SECOND;
    while battle.outcome().is_none() {
        battle.step();
        if !battle.tick().is_multiple_of(every) && battle.outcome().is_none() {
            continue;
        }
        println!("-- {}s {:?}", battle.tick() / TICKS_PER_SECOND, battle.objectives().iter().map(|o| o.owner).collect::<Vec<_>>());
        for s in battle.squads().iter().filter(|s| s.alive() > 0) {
            let (c, d) = (s.centre(), s.decision.expect("squads decide on the first tick"));
            println!(
                "{:4} {:?} {:?} n{} at {:.0},{:.0} morale {:.2} supp {:.2} {:?} {:?} to {:?} target {:?}{}",
                s.setup.id.0, s.setup.side, s.setup.kind, s.alive(), c.x, c.y, s.morale, s.suppression,
                d.stance, d.reason, d.move_to.map(|p| (p.x.round(), p.y.round())), d.target.map(|t| t.0),
                if s.routed { " ROUTED" } else { "" }
            );
        }
    }
    println!("{:#?}", battle.result());
}
