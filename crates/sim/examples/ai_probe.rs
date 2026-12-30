//! Compare officers with the same orders and intelligence.
//! Without arguments, print isolated scenes. With `SQUAD_ID SEED`, replay
//! the opening battle changing only one commander's profile at a time.
//! `transport SEED` follows a breacher delivery through that same battle.
use sim::{ai, rng::Rng, *};

fn contact(id: u32, x: f32, y: f32, strength: f32) -> Contact {
    Contact {
        id: SquadId(id),
        kind: UnitKind::Line,
        pos: Pos::new(x, y),
        facing: Pos::new(0.0, if id < 10 { 1.0 } else { -1.0 }),
        strength,
        stance: Stance::Advance,
    }
}

fn profiles() -> impl Iterator<Item = (&'static str, Traits)> {
    [
        ("aggressive", 0.9, 0.1, 0.5, 0.5),
        ("cautious", 0.1, 0.9, 0.5, 0.5),
        ("loyal", 0.5, 0.5, 0.9, 0.5),
        ("independent", 0.5, 0.5, 0.1, 0.5),
        ("cunning", 0.5, 0.5, 0.5, 0.9),
    ]
    .into_iter()
    .map(|(name, aggression, caution, loyalty, cunning)| {
        (
            name,
            Traits {
                aggression,
                caution,
                loyalty,
                cunning,
            },
        )
    })
}

fn compare(label: &str, view: &SquadView) {
    println!("\n{label}");
    let mut scene = view.clone();
    for (name, traits) in profiles() {
        scene.traits = traits;
        let d = ai::decide(&scene, &mut Rng::new(42));
        println!("{name:12} {d:?}");
    }
}

/// Give the officer each requested waypoint in turn, without simulating
/// travel or gunfire. This isolates what happens on arriving behind a wall.
fn bounds(mut view: SquadView) {
    println!("\nCautious officer taking ground via two walls");
    view.traits.caution = 0.9;
    view.traits.aggression = 0.1;
    view.cover.push(Pos::new(1., 19.));
    for _ in 0..6 {
        let d = ai::decide(&view, &mut Rng::new(42));
        println!(
            "from {:?}: {:?} {:?} -> {:?}",
            view.me.pos, d.stance, d.reason, d.move_to
        );
        view.me.pos = d.move_to.unwrap_or(view.me.pos);
        view.me.stance = d.stance;
        view.previous = Some(Decision { move_to: None, ..d });
    }
}

fn specialists(mut view: SquadView) {
    println!("\nSpecialists on the same advance");
    view.allies[0] = contact(2, 8., 21., 0.55);
    for kind in [UnitKind::Support, UnitKind::Breacher] {
        view.me.kind = kind;
        view.weapon_range = data::stats(view.side, kind).range;
        println!("{kind:?}: {:?}", ai::decide(&view, &mut Rng::new(42)));
    }
    view.me.kind = UnitKind::Siege;
    view.weapon_range = data::stats(view.side, view.me.kind).range;
    view.min_range = sim::rules::Rules::standard().siege_min_range;
    view.enemies.clear();
    view.spotted = vec![contact(11, 0., 80., 1.)];
    println!(
        "Siege with spotter: {:?}",
        ai::decide(&view, &mut Rng::new(42))
    );
    view.spotted.clear();
    view.enemies.push(contact(10, 0., 20., 1.));
    println!("Siege overrun: {:?}", ai::decide(&view, &mut Rng::new(42)));
}

fn replay(id: SquadId, seed: u64) {
    for (profile, traits) in profiles() {
        let mut setup = data::first_battle();
        let unit = setup
            .squads
            .iter_mut()
            .find(|s| s.id == id)
            .expect("unknown squad id");
        unit.officer.traits = traits;
        println!("\n{profile} #{} {:?}", id.0, unit.order);
        let mut battle = Battle::new(setup, seed);
        while battle.outcome().is_none() {
            battle.step();
            for event in battle.drain_events() {
                if let EventKind::Decided { squad, decision: d } = event.kind
                    && squad == id
                {
                    let me = battle.squad(id).unwrap();
                    let p = me.centre();
                    let seconds = event.tick as f32 / TICKS_PER_SECOND as f32;
                    println!(
                        "{seconds:6.1}s ({:5.1},{:5.1}) {:2} alive {:?} {:?} -> {:?}",
                        p.x,
                        p.y,
                        me.alive(),
                        d.stance,
                        d.reason,
                        d.target.map(|t| t.0)
                    );
                }
            }
        }
        println!("{} survivors", battle.squad(id).unwrap().alive());
    }
}

fn transport(seed: u64) {
    let mut setup = data::first_battle();
    let pair = [SquadId(2), SquadId(3)];
    let start = setup.squads.iter().find(|s| s.id == pair[0]).unwrap().pos;
    for (id, kind, offset) in [
        (pair[0], UnitKind::Breacher, 0.),
        (pair[1], UnitKind::Carrier, 9.),
    ] {
        let squad = setup.squads.iter_mut().find(|s| s.id == id).unwrap();
        squad.kind = kind;
        squad.stats = data::stats(squad.side, kind);
        squad.pos = start + Pos::new(offset, 0.);
    }
    let mut battle = Battle::new(setup, seed);
    while battle.outcome().is_none() {
        battle.step();
        for event in battle.drain_events() {
            match event.kind {
                EventKind::Loaded { .. } | EventKind::Unloaded { .. } => (),
                EventKind::Decided { squad, .. } if pair.contains(&squad) => (),
                _ => continue,
            }
            println!(
                "{:5.1}s {:?}",
                event.tick as f32 / TICKS_PER_SECOND as f32,
                event.kind
            );
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(id) = args.next() {
        let seed = args
            .next()
            .expect("missing seed")
            .parse()
            .expect("expected numeric seed");
        if id == "transport" {
            return transport(seed);
        }
        return replay(
            SquadId(id.parse().expect("expected numeric squad id")),
            seed,
        );
    }
    let mut view = SquadView {
        me: contact(1, 0., 0., 1.),
        previous: None,
        home: Pos::new(0., -90.),
        objectives: vec![],
        side: Side::League,
        traits: Traits {
            aggression: 0.5,
            caution: 0.5,
            loyalty: 0.5,
            cunning: 0.5,
        },
        order: Order::Take(Pos::new(0., 32.)),
        morale: 0.85,
        suppression: 0.1,
        min_range: 0.,
        carrier: None,
        passenger: None,
        rides: vec![],
        spotted: vec![],
        weapon_range: 45.,
        allies: vec![contact(2, 20., 12., 1.)],
        enemies: vec![contact(10, 0., 36., 0.75)],
        cover: vec![Pos::new(-5., 8.)],
    };
    compare("Push past cover against a depleted line", &view);
    bounds(view.clone());
    specialists(view.clone());
    let mut heavy = view.clone();
    heavy.me.kind = UnitKind::Heavy;
    heavy.allies[0].stance = Stance::Flank;
    compare("Heavy screens a flanking ally", &heavy);
    heavy.allies[0].stance = Stance::Hold;
    compare("Heavy resumes the advance after the flank", &heavy);
    let mut counter = view.clone();
    counter.order = Order::Hold(view.me.pos);
    counter.enemies[0].pos.y = 28.;
    counter.enemies[0].strength = 0.3;
    compare("Counterattack from a hold marker", &counter);
    counter.order = Order::Harass(counter.enemies[0].pos);
    counter.cover.clear();
    counter.enemies[0].pos.y = 26.;
    compare("Harass at close range", &counter);
    counter.order = Order::Take(counter.enemies[0].pos);
    counter.me.strength = 0.31;
    counter.morale = 0.46;
    counter.cover.push(Pos::new(0., -10.));
    compare("Heavy losses with shelter to the rear", &counter);
    view.allies[0].strength = 0.35;
    view.enemies.push(contact(11, 24., 26., 1.));
    compare("An ally needs help on the right", &view);
    view.allies.clear();
    view.suppression = 0.55;
    compare("Outnumbered under fire", &view);
    view.morale = 0.08;
    compare("Morale collapse", &view);
}
