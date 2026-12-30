//! Shows what each specialist kind changes: the same small fight with and without its rule.
//! `cargo run --release -p sim --example kinds -- [seeds]`
use sim::rules::Rules;
use sim::*;

fn squad(id: u32, side: Side, kind: UnitKind, pos: Pos, order: Order) -> SquadSetup {
    let traits = Traits { aggression: 0.5, caution: 0.5, loyalty: 0.5, cunning: 0.5 };
    let stats = data::stats(side, kind);
    SquadSetup { id: SquadId(id), side, kind, stats, officer: Officer { name: format!("{id}"), traits }, pos, order }
}

fn field(squads: Vec<SquadSetup>, obstacles: Vec<Obstacle>) -> BattleSetup {
    let terrain = Terrain { half_size: Pos::new(90.0, 90.0), obstacles };
    BattleSetup { name: "Kinds".into(), terrain, objectives: Vec::new(), squads, time_limit_seconds: 180, world: None, descent: false, operations: Default::default() }
}

/// Runs the fight and prints League wins, mean survivors and event counts.
fn compare(label: &str, setup: &BattleSetup, rules: Rules, seeds: u64) {
    let (mut wins, mut losses, mut seconds) = (0, 0, 0);
    let mut left = [0u32; 2];
    let mut counts = [0usize; 6];
    for seed in 0..seeds {
        let mut battle = Battle::with_rules(setup.clone(), seed, rules);
        while battle.outcome().is_none() {
            battle.step();
            for e in battle.drain_events() {
                let slot = match e.kind {
                    EventKind::Healed { .. } => 0,
                    EventKind::ShellLaunched { .. } => 1,
                    EventKind::ShellLanded { .. } => 2,
                    EventKind::Loaded { .. } => 3,
                    EventKind::Unloaded { .. } => 4,
                    EventKind::Casualty { .. } => 5,
                    _ => continue,
                };
                counts[slot] += 1;
            }
        }
        let result = battle.result().expect("the battle ended");
        wins += u32::from(result.winner == Some(Side::League));
        losses += u32::from(result.winner == Some(Side::Synod));
        seconds += result.seconds;
        for s in result.squads {
            left[usize::from(s.side == Side::Synod)] += s.survivors;
        }
    }
    let n = seeds as f32;
    println!(
        "  {label:26} League {wins:3} Synod {losses:3} of {seeds} | left {:4.1} v {:4.1} | {:3.0} s | healed {} shells {}/{} rides {}/{} dead {}",
        left[0] as f32 / n,
        left[1] as f32 / n,
        seconds as f32 / n,
        counts[0], counts[1], counts[2], counts[3], counts[4], counts[5]
    );
}

fn main() {
    use UnitKind::*;
    let seeds = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(100);
    let hold = |p: Pos| Order::Hold(p);
    let at = Pos::new;
    let rules = Rules::standard();

    println!("Support behind a line squad, against a line squad at 34 m");
    let (a, m, b) = (at(0.0, -17.0), at(0.0, -26.0), at(0.0, 17.0));
    let fight = field(vec![squad(1, Side::League, Line, a, hold(a)), squad(2, Side::League, Support, m, hold(m)), squad(9, Side::Synod, Line, b, hold(b))], vec![]);
    compare("as is", &fight, rules, seeds);
    compare("no healing or calm", &fight, Rules { heal_amount: 0.0, support_calm: 1.0, support_recovery: 0.0, ..rules }, seeds);

    println!("Breachers storm a line squad behind low walls");
    let walls = [-5.0, 0.0, 5.0].map(|x| Obstacle { pos: at(x, 13.0), radius: 2.2, tall: false }).to_vec();
    let storm = |kind| {
        let start = at(0.0, -35.0);
        field(vec![squad(1, Side::League, kind, start, Order::Take(at(0.0, 10.0))), squad(9, Side::Synod, Line, b, hold(b))], walls.clone())
    };
    compare("breachers", &storm(Breacher), rules, seeds);
    compare("breachers without plates", &storm(Breacher), Rules { breacher_front_damage: 1.0, breacher_front_suppression: 1.0, ..rules }, seeds);
    compare("a line squad instead", &storm(Line), rules, seeds);

    println!("Siege behind a wall, with a skirmish squad spotting, against a line squad in cover");
    let wall: Vec<Obstacle> = (-6..=6).map(|i| Obstacle { pos: at(i as f32 * 4.0, -30.0), radius: 2.5, tall: true }).collect();
    let ground = [walls.clone(), wall].concat();
    let (s, g, far) = (at(38.0, -20.0), at(0.0, -50.0), at(80.0, -80.0));
    let battery = |spotter: Pos| {
        field(vec![squad(1, Side::League, Skirmisher, spotter, hold(spotter)), squad(2, Side::League, Siege, g, hold(g)), squad(9, Side::Synod, Line, b, hold(b))], ground.clone())
    };
    compare("with a spotter", &battery(s), rules, seeds);
    compare("spotter out of sight", &battery(far), rules, seeds);
    compare("target inside minimum range", &battery(s), Rules { siege_min_range: 90.0, ..rules }, seeds);

    println!("A line squad crosses open ground to storm a line squad, on foot or by carrier");
    let (start, park, goal, stop) = (at(0.0, -75.0), at(4.0, -68.0), at(0.0, 30.0), at(0.0, 20.0));
    let post = at(0.0, 60.0);
    let mut squads = vec![squad(1, Side::League, Line, start, Order::Take(goal)), squad(9, Side::Synod, Line, post, hold(post))];
    compare("on foot", &field(squads.clone(), vec![]), rules, seeds);
    squads.push(squad(2, Side::League, Carrier, park, Order::Take(stop)));
    compare("by carrier", &field(squads, vec![]), rules, seeds);
}
