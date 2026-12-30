//! Exploratory campaign playtest using only the ordinary League player commands.
//! `CARGO_TARGET_DIR=target/headless cargo run --release -j 2 -p campaign --example hightide -- 63201 2 24`
use std::{collections::BTreeMap, env, error::Error};

use Side::{League, Synod};
use campaign::{
    Campaign, CampaignEvent, Choice, CommandError, Difficulty, ENVOYS, EndCause, Offer, Phase, Site, Stance, Treaty,
};
use sim::{Battle, EventKind, Side};

const USAGE: &str = "hightide [first-seed=63201] [count=2] [last-turn=24] [cadet|standard|veteran=standard]";
const CHOICES: [Choice; 3] = [Choice::A, Choice::B, Choice::C];

#[derive(Default)]
struct Operations {
    ground: u64,
    large: u64,
    highwater: u64,
    max_roster: usize,
    max_stage: usize,
    scheduled: usize,
    landed: u64,
    air_runs: u64,
    space: u64,
    space_lane: u64,
    denied: u64,
    orbital_fire: u64,
    orbital_impacts: u64,
}

#[derive(Default, Debug, PartialEq)]
struct Orders {
    choices: u64,
    relief: u64,
    returned: u64,
    stance: Stance,
    offer: Option<(String, Result<(), CommandError>)>,
    concord_available: bool,
}

#[derive(Default)]
struct Totals {
    turns: u64,
    saves: [u64; 3],
    choices: u64,
    relief: u64,
    returned: u64,
    stances: BTreeMap<&'static str, u64>,
    offers: BTreeMap<String, (u64, u64)>,
    rejections: BTreeMap<String, u64>,
    ends: BTreeMap<String, u64>,
    concord: u64,
    ops: Operations,
}

fn choose(choices: &[Choice], offset: usize) -> impl Iterator<Item = Choice> + '_ {
    (0..choices.len()).map(move |i| choices[(offset + i) % choices.len()])
}

fn negotiate(c: &mut Campaign, rotation: usize, seek_concord: bool) -> Option<(String, Result<(), CommandError>)> {
    use Offer::*;
    let first = rotation % ENVOYS;
    let mut plans = Vec::new();
    if seek_concord {
        plans.push((0, Concord));
        // These three envoys can underwrite the peace track. Raise standing with
        // actual relief when a guarantee is not yet possible.
        for at in [0, 1, 3].into_iter().cycle().skip(rotation % 3).take(3) {
            if c.envoy(League, at)
                .is_some_and(|envoy| envoy.treaty < Treaty::Guarantee)
            {
                plans.extend([(at, Guarantee), (at, Charter), (at, Relief)]);
            }
        }
    } else {
        let offers = [Relief, Charter, Guarantee, Alliance, Renounce];
        for offer in offers
            .into_iter()
            .cycle()
            .skip(rotation % offers.len())
            .take(offers.len())
        {
            for i in 0..ENVOYS {
                plans.push(((first + i) % ENVOYS, offer));
            }
        }
    }
    for (at, offer) in plans {
        if c.offers(League, at)
            .into_iter()
            .any(|entry| entry.offer == offer && entry.blocked.is_none())
        {
            return Some((format!("{offer:?}"), c.negotiate(at, offer)));
        }
    }
    None
}

fn player_orders(c: &mut Campaign, rotation: usize, seek_concord: bool) -> Result<Orders, CommandError> {
    let stance = Stance::ALL[rotation % Stance::ALL.len()];
    c.set_stance(stance)?;
    let mut acted = Orders {
        stance,
        ..Orders::default()
    };

    let council = c.council();
    if let Some(motion) = c.motion(council.index).filter(|_| council.pending)
        && let Some(vote) = choose(&CHOICES, rotation).find(|&choice| motion.responses[choice as usize].available)
    {
        c.vote(vote)?;
        acted.choices += 1;
    }
    if let Some(options) = c.letter().and_then(|letter| letter.options)
        && let Some(choice) = (0..options.len())
            .map(|i| &options[(rotation + i) % options.len()])
            .find(|option| option.available)
    {
        c.answer_letter(choice.choice)?;
        acted.choices += 1;
    }
    for dilemma in c.dilemmas() {
        if let Some(choice) = choose(&c.choices(dilemma.id), rotation + dilemma.id.0 as usize).next() {
            c.decide(League, dilemma.id, choice)?;
            acted.choices += 1;
        }
    }

    // Reserve room in the normal economy for relief on the most strained world.
    let relief = c
        .worlds()
        .iter()
        .filter(|w| w.owner == Some(League) && c.relief_blocked(w.id).is_none())
        .max_by_key(|w| {
            let civil = c.civil(w.id);
            (civil.warned, civil.pressure, civil.displaced)
        })
        .map(|w| w.id);
    if let Some(at) = relief {
        let displaced = c.civil(at).displaced;
        c.relieve(at)?;
        acted.relief = 1;
        acted.returned = u64::from(displaced.saturating_sub(c.civil(at).displaced));
    }

    acted.concord_available = c
        .offers(League, 0)
        .into_iter()
        .any(|entry| entry.offer == Offer::Concord && entry.blocked.is_none());
    acted.offer = negotiate(c, rotation, seek_concord);
    c.delegate_turn(League)?;
    c.end_turn()?;
    Ok(acted)
}

fn checkpoint(c: &Campaign, seed: u64, label: &str) -> Campaign {
    let text = c.save();
    let loaded = Campaign::load(&text).unwrap_or_else(|err| panic!("seed {seed}, turn {}, {label}: {err}", c.turn()));
    assert!(
        loaded == *c,
        "seed {seed}, turn {}, {label}: state changed in save/load",
        c.turn()
    );
    assert!(
        loaded.save() == text,
        "seed {seed}, turn {}, {label}: save is not canonical",
        c.turn()
    );
    loaded
}

fn compare(mut loaded: Campaign, live: &Campaign, events: &[CampaignEvent], seed: u64, label: &str) {
    assert!(
        loaded.drain_events() == events,
        "seed {seed}, turn {}, {label}: events diverged",
        live.turn()
    );
    assert!(
        loaded == *live,
        "seed {seed}, turn {}, {label}: continued state diverged",
        live.turn()
    );
}

fn fight(c: &mut Campaign, seed: u64, totals: &mut Totals) {
    let mut loaded = checkpoint(c, seed, "pending battle");
    totals.saves[1] += 1;
    let id = c.pending_battles()[0].id;
    let setup = loaded.battle_setup(id);
    assert_eq!(c.battle_setup(id), setup, "seed {seed}, battle {id:?}: setup changed");
    let (setup, battle_seed) = setup.expect("pending battle has setup");
    let history = loaded.battle_history(id);
    assert_eq!(
        c.battle_history(id),
        history,
        "seed {seed}, battle {id:?}: history changed"
    );
    let ops = &mut totals.ops;
    ops.ground += 1;
    let roster = [League, Synod].map(|side| setup.squads.iter().filter(|s| s.side == side).count());
    let largest = roster[0].max(roster[1]);
    ops.max_roster = ops.max_roster.max(largest);
    ops.large += u64::from(largest >= 9);
    ops.highwater += u64::from(setup.operations.highwater);
    ops.scheduled += setup.operations.arrivals.len();
    ops.orbital_fire += u64::from(setup.operations.orbital.iter().any(|&active| active));

    // Simulate once from the reloaded setup and apply its genuine result to both campaigns.
    let mut battle = Battle::new(setup, battle_seed);
    battle.set_history(history);
    let result = loop {
        if let Some(result) = battle.result() {
            break result;
        }
        battle.step();
        for event in battle.drain_events() {
            match event.kind {
                EventKind::Reinforced { .. } => ops.landed += 1,
                EventKind::GunshipRun { .. } => ops.air_runs += 1,
                EventKind::OrbitalImpact { .. } => ops.orbital_impacts += 1,
                _ => {}
            }
        }
    };
    if battle.highwater() {
        ops.max_stage = ops.max_stage.max(battle.stage());
    }
    let report = c.apply_result(id, &result).expect("apply real battle result");
    assert_eq!(
        loaded.apply_result(id, &result),
        Ok(report),
        "seed {seed}, battle {id:?}: report diverged"
    );
    let events = c.drain_events();
    compare(loaded, c, &events, seed, "after battle");
}

fn tally_orbits(c: &Campaign, ops: &mut Operations) {
    for battle in c.pending_battles() {
        if c.orbit_for(battle.id).is_some() {
            ops.space += 1;
            ops.space_lane += u64::from(matches!(battle.site, Site::Lane { .. }));
            ops.denied += [League, Synod]
                .into_iter()
                .filter(|&side| c.orbit_denied(battle.id, side))
                .count() as u64;
        }
    }
}

fn play(seed: u64, salt: usize, until: u32, difficulty: Difficulty, totals: &mut Totals) -> Result<(), CommandError> {
    let mut c = Campaign::new(seed, Some(League));
    c.set_difficulty(difficulty);
    let seek_concord = salt.is_multiple_of(2);
    let mut first_concord = None;
    let mut best_progress = 0;
    let Operations {
        ground,
        highwater,
        space,
        ..
    } = totals.ops;
    while c.phase() == Phase::Orders && c.turn() <= until {
        let turn = c.turn();
        let mut loaded = checkpoint(&c, seed, "before commands");
        totals.saves[0] += 1;
        let rotation = salt + turn as usize - 1;
        let orders = player_orders(&mut c, rotation, seek_concord)?;
        assert_eq!(
            player_orders(&mut loaded, rotation, seek_concord)?,
            orders,
            "seed {seed}, turn {turn}: orders diverged"
        );
        if orders.concord_available {
            first_concord.get_or_insert(turn);
        }
        let events = c.drain_events();
        compare(loaded, &c, &events, seed, "after orders");
        totals.turns += 1;
        totals.choices += orders.choices;
        totals.relief += orders.relief;
        totals.returned += orders.returned;
        *totals.stances.entry(orders.stance.label()).or_default() += 1;
        if let Some((offer, result)) = orders.offer {
            let (attempts, accepted) = totals.offers.entry(offer.clone()).or_default();
            *attempts += 1;
            match result {
                Ok(()) => *accepted += 1,
                Err(err) => *totals.rejections.entry(format!("{offer}: {err}")).or_default() += 1,
            }
        }
        tally_orbits(&c, &mut totals.ops);
        while c.phase() == Phase::Battles {
            fight(&mut c, seed, totals);
        }
        best_progress = best_progress.max(c.concord(League).progress);
        checkpoint(&c, seed, "post-upkeep");
        totals.saves[2] += 1;
    }
    let end = match c.phase() {
        Phase::Over(outcome) => {
            totals.concord += u64::from(outcome.cause == EndCause::Concord);
            format!("{:?} by {:?}", outcome.winner, outcome.cause)
        }
        _ => "turn cap (ongoing)".to_owned(),
    };
    let losses: u64 = c.worlds().iter().map(|world| u64::from(c.civil(world.id).losses)).sum();
    let displaced: u64 = c
        .worlds()
        .iter()
        .map(|world| u64::from(c.civil(world.id).displaced))
        .sum();
    let policy = if seek_concord { "peace track" } else { "mixed pacts" };
    let concord_turn = first_concord.map_or_else(|| "never".to_owned(), |turn| turn.to_string());
    let concord = c.concord(League);
    println!(
        "seed {seed} ({policy}), turn {}: {end}; Concord first available: {concord_turn}, peak {best_progress}/{}",
        c.turn(),
        concord.needed
    );
    println!(
        "  ground {} (Highwater {}), space {}; civilian losses {losses}, displaced {displaced}; exhaustion L/S {}/{}",
        totals.ops.ground - ground,
        totals.ops.highwater - highwater,
        totals.ops.space - space,
        c.exhaustion(League),
        c.exhaustion(Synod)
    );
    let treaties: Vec<_> = (0..ENVOYS)
        .filter_map(|at| c.envoy(League, at).map(|view| view.treaty))
        .collect();
    println!(
        "  League reputation {}; final treaties by envoy: {treaties:?}",
        c.reputation(League)
    );
    *totals.ends.entry(end).or_default() += 1;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.iter().any(|arg| matches!(arg.as_str(), "-h" | "--help")) {
        println!("{USAGE}");
        return Ok(());
    }
    if args.len() > 4 {
        return Err(USAGE.into());
    }
    let arg = |i, default| args.get(i).map_or(default, String::as_str);
    let first = arg(0, "63201").parse::<u64>()?;
    let count = arg(1, "2").parse::<usize>()?;
    let until = arg(2, "24").parse::<u32>()?;
    let difficulty = match arg(3, "standard") {
        "cadet" => Difficulty::Cadet,
        "standard" => Difficulty::Standard,
        "veteran" => Difficulty::Veteran,
        _ => return Err(USAGE.into()),
    };
    if count == 0 || until == 0 || first.checked_add((count - 1) as u64).is_none() {
        return Err(USAGE.into());
    }
    let mut totals = Totals::default();
    println!("League vs {difficulty:?}: {count} seeds from {first}, through turn {until}");
    for offset in 0..count {
        let seed = first + offset as u64;
        play(seed, offset, until, difficulty, &mut totals).map_err(|err| format!("seed {seed}: {err}"))?;
    }
    let o = &totals.ops;
    println!(
        "\nGround battles: {}; 9+ on one side: {}; Highwater: {}; largest side: {}; deepest Highwater stage: {}",
        o.ground, o.large, o.highwater, o.max_roster, o.max_stage
    );
    println!(
        "Reinforcements landed/scheduled: {}/{}; gunship passes: {}",
        o.landed, o.scheduled, o.air_runs
    );
    println!(
        "Space clashes: {} ({} lane); orbital denials (side-battles): {}; ground orbital enabled: {} ({} actual strikes)",
        o.space, o.space_lane, o.denied, o.orbital_fire, o.orbital_impacts
    );
    println!(
        "Delegated turns: {}; player choices: {}; relief orders: {} ({} people returned)",
        totals.turns, totals.choices, totals.relief, totals.returned
    );
    println!(
        "Save checks before orders / pending battle / post-upkeep: {:?}",
        totals.saves
    );
    let offer_turns: u64 = totals.offers.values().map(|&(attempts, _)| attempts).sum();
    println!("Stance turns: {:?}", totals.stances);
    println!(
        "Negotiation offers (attempts, accepted commands): {:?}; no legal policy offer on {} turns",
        totals.offers,
        totals.turns - offer_turns
    );
    println!("Rejected offers: {:?}", totals.rejections);
    println!("Outcomes: {:?}; Concords: {}", totals.ends, totals.concord);
    Ok(())
}
