use super::*;
use crate::{Order, data};

#[test]
fn world_slots_rotate_without_reordering_when_attacker_changes() {
    for ground in data::GROUNDS {
        for seed in [3, 11, 45] {
            let a = data::world_field(ground, Side::League, seed);
            let b = data::world_field(ground, Side::Synod, seed);
            assert!(a.terrain.obstacles.len() <= 64);
            assert_eq!(a.terrain.obstacles.len(), b.terrain.obstacles.len());
            for (p, q) in a.terrain.obstacles.iter().zip(&b.terrain.obstacles) {
                assert_eq!(p.pos * -1.0, q.pos);
                assert_eq!((p.radius, p.tall), (q.radius, q.tall));
            }
            for (p, q) in a.objectives.iter().zip(&b.objectives) {
                assert_eq!(p.pos * -1.0, q.pos);
                assert_eq!(p.owner.map(|_| Side::League), q.owner);
            }
            let kinds = [UnitKind::Line, UnitKind::Heavy, UnitKind::Breacher];
            for ((p, o), (q, r)) in a.posts(Side::League, &kinds).iter().zip(b.posts(Side::Synod, &kinds)) {
                assert_eq!(*p * -1.0, q);
                assert_eq!(o.pos() * -1.0, r.pos());
            }
        }
    }
}

#[test]
fn campaign_relief_not_deployed_before_its_tick_and_early_end_protects_the_rest() {
    let mut setup = data::scenario("mirror").unwrap();
    setup.time_limit_seconds = 1;
    setup.operations.arrivals = vec![(SquadId(103), 250), (SquadId(1), 5), (SquadId(3), 200)];
    let mut b = Battle::new(setup, 1);
    assert_eq!(b.arrival_tick(SquadId(1)), Some(5));
    assert_eq!(b.variant(SquadId(4)), None);
    for _ in 0..4 {
        b.step();
    }
    assert!(b.squad(SquadId(1)).unwrap().decision.is_none());
    b.step();
    assert!(b.squad(SquadId(1)).unwrap().decision.is_some());
    for _ in 5..SECOND {
        b.step();
    }
    let r = b.result().unwrap();
    assert_eq!(r.unlanded, vec![SquadId(3), SquadId(103)]);
    for s in r.squads.iter().filter(|s| r.unlanded.contains(&s.id)) {
        assert_eq!(s.survivors, s.started);
        assert_eq!(s.health, 1.0);
        assert_eq!(s.officer, OfficerFate::Unhurt);
        assert_eq!(s.kills, 0);
    }
}

#[test]
fn orbital_initiative_and_per_side_cooldown() {
    let league = Some(Side::League);
    let synod = Some(Side::Synod);
    for (preset, seed, support, expected) in [
        (false, 2, [true, true], [league, synod]),
        (false, 3, [true, true], [synod, league]),
        (false, 2, [false, true], [synod, None]),
        (false, 3, [true, false], [league, None]),
        (false, 3, [false, false], [None, None]),
        (true, 3, [false, false], [league, synod]),
    ] {
        let mut setup = if preset { data::descent() } else { data::first_battle() };
        setup.operations.orbital = support;
        let mut b = Battle::new(setup, seed);
        assert_eq!(b.orbital_support(), if preset { [true, true] } else { support });
        for slot in 0..4 {
            b.tick = (18 + 32 * slot) * SECOND - 1;
            b.step();
            let next = expected[slot as usize % 2];
            assert_eq!(b.strike.map(|s| s.side), next);
            if let Some(strike) = b.strike {
                assert_eq!(strike.lands, b.tick() + 6 * SECOND);
                b.tick = strike.lands - 1;
                b.step();
                assert!(b.strike.is_none());
            }
        }
    }
}

#[test]
fn orbital_breach_opens_sight_and_all_hulls_without_recounting_ruins() {
    let mut setup = data::first_battle();
    setup.time_limit_seconds = 1;
    setup.operations.structures = vec![0, 1];
    setup.operations.ruins = vec![0, 3];
    let at = |x, tall| Obstacle { pos: Pos::new(x, 0.0), radius: 3.0, tall };
    setup.terrain.obstacles = vec![at(-20.0, true), at(0.0, true), at(42.0, false), at(24.0, false), at(10.0, true)];
    let mut b = Battle::new(setup, 1);
    assert!(b.cover_destroyed(0) && b.cover_destroyed(3));
    assert!(b.is_structure(0) && !b.is_structure(3));
    assert!(b.drain_events().is_empty());
    let from = Pos::new(0.0, -10.0);
    let to = Pos::new(0.0, 10.0);
    assert!(!field::can_see(b.terrain(), from, to));
    for nav in [&b.walker_nav, &b.vehicle_nav, &b.infantry_nav] {
        assert_ne!(nav.path(b.terrain(), from, to), vec![to]);
    }
    for x in [42.0, 0.0, 0.0] {
        b.impact(Strike { side: Side::League, pos: Pos::new(x, 0.0), lands: 0 });
    }
    assert!(b.is_structure(1) && b.cover_destroyed(1));
    assert!(!b.cover_destroyed(4));
    assert!(field::can_see(b.terrain(), from, to));
    for nav in [&b.walker_nav, &b.vehicle_nav, &b.infantry_nav] {
        assert_eq!(nav.path(b.terrain(), from, to), vec![to]);
    }
    let destroyed: Vec<_> = b
        .drain_events()
        .iter()
        .filter_map(|e| if let EventKind::CoverDestroyed { index, .. } = e.kind { Some(index) } else { None })
        .collect();
    assert_eq!(destroyed, vec![2, 1]);
    b.tick = SECOND;
    b.check_end();
    assert_eq!(b.result().unwrap().destroyed, vec![1, 2]);
}

#[test]
fn breakwater_waves_land_once_and_only_then_accept_orders() {
    let setup = data::scenario("descent").unwrap();
    assert_eq!(setup.name, "Breakwater");
    assert_eq!(setup.squads.len(), 16);
    let mut b = Battle::new(setup, 5);
    let mut arrivals = Vec::new();
    for (id, seconds) in [(6, 30), (106, 40), (7, 60), (107, 70)] {
        let id = SquadId(id);
        let before = b.squad(id).unwrap().clone();
        assert_eq!(b.arrival_tick(id), Some(seconds * SECOND));
        while b.tick() + 1 < seconds * SECOND {
            b.step();
            assert!(b.outcome().is_none() && b.pending().is_none());
        }
        assert_eq!(&before, b.squad(id).unwrap());
        assert!(!b.set_order(id, Order::Hold(before.setup.pos)));
        b.step();
        assert!(!b.in_reserve(id));
        assert!(b.squad(id).unwrap().decision.is_some());
        assert!(b.set_order(id, before.order));
        for e in b.drain_events() {
            if let EventKind::Reinforced { squad, pos } = e.kind {
                arrivals.push((e.tick, squad, pos));
            }
        }
        assert_eq!(arrivals.last(), Some(&(b.tick(), id, before.setup.pos)));
    }
    assert_eq!(arrivals.len(), 4);
}

#[test]
fn staged_squads_neither_see_nor_receive_orbital_damage() {
    let mut b = Battle::new(data::descent(), 1);
    let pos = b.squads[6].setup.pos;
    let before = b.squads[6].clone();
    assert!(!b.on_field(6));
    assert_eq!(b.fighting(Side::League).count(), 6);
    b.impact(Strike { side: Side::Synod, pos, lands: 0 });
    assert_eq!(before, b.squads[6]);
    b.step();
    assert!(b.state.iter().all(|s| !s.seen.contains(&6)));
    assert!(b.state[6].seen.is_empty());
}

#[test]
fn impact_opens_path_and_strips_cover_but_pier_still_blocks() {
    let mut setup = data::descent();
    let pos = Pos::default();
    setup.terrain.obstacles =
        vec![Obstacle { pos, radius: 3.0, tall: false }, Obstacle { pos: Pos::new(0.0, 9.0), radius: 2.5, tall: true }];
    let mut b = Battle::new(setup, 1);
    let from = Pos::new(-8.0, 0.0);
    let to = Pos::new(4.0, 0.0);
    assert!(field::has_cover(b.terrain(), &[], from, to, 3.0));
    assert_ne!(b.infantry_nav.path(b.terrain(), from, to), vec![to]);
    let strike = Strike { side: Side::League, pos, lands: 0 };
    b.impact(strike);
    b.impact(strike);
    assert!(b.cover_destroyed(0));
    assert!(!b.cover_destroyed(1));
    assert!(!b.cover_destroyed(2));
    assert!(!field::has_cover(b.terrain(), &[], from, to, 3.0));
    assert_eq!(b.infantry_nav.path(b.terrain(), from, to), vec![to]);
    assert!(!field::can_see(b.terrain(), pos, Pos::new(0.0, 14.0)));
    assert_eq!(
        b.drain_events().iter().filter(|e| matches!(e.kind, EventKind::CoverDestroyed { index: 0, .. })).count(),
        1
    );
}

#[test]
fn strike_lands_at_advertised_tick_and_position() {
    let mut b = Battle::new(data::descent(), 4);
    let mut warnings = Vec::new();
    let mut hits = Vec::new();
    let mut destroyed = 0;
    for _ in 0..56 * SECOND {
        b.step();
        for e in b.drain_events() {
            match e.kind {
                EventKind::OrbitalWarning { side, pos, lands, radius } => {
                    assert_eq!(e.tick + 6 * SECOND, lands);
                    warnings.push((side, pos, lands, radius));
                }
                EventKind::OrbitalImpact { side, pos, radius } => hits.push((side, pos, e.tick, radius)),
                EventKind::CoverDestroyed { .. } => destroyed += 1,
                _ => {}
            }
        }
    }
    assert_eq!(warnings.len(), 2);
    assert_eq!(warnings[0].0, Side::League);
    assert_eq!(warnings[1].0, Side::Synod);
    assert_eq!(hits, warnings);
    assert!(destroyed > 0);
}

#[test]
fn scenario_rules_do_not_follow_display_name_or_squad_numbers() {
    let mut setup = data::descent();
    setup.descent = false;
    let mut b = Battle::new(setup, 1);
    assert!(b.squads().iter().all(|s| !b.in_reserve(s.setup.id)));
    b.tick = FIRST - 1;
    b.step();
    assert!(b.strike.is_none());
}
