use super::*;
use crate::{SquadId, data};

#[test]
fn medics_finish_rounding_the_shed_when_patients_change_priority() {
    let mut b = Battle::new(data::highwater(), 93307);
    let i = b.squads.iter().position(|s| s.setup.id == SquadId(111)).unwrap();
    b.squads[i].arrival = None;
    b.state[i].anchor = Pos::new(35.0, 23.0);
    let follow = |p| crate::Decision {
        move_to: Some(p),
        stance: crate::Stance::Advance,
        reason: crate::Reason::SupportingAlly,
        target: None,
        board: None,
    };
    let original = Pos::new(48.0, 20.0);
    let other = Pos::new(40.0, 10.0);
    b.apply(i, follow(original), false);
    assert!(b.state[i].path.len() > 1);
    b.apply(i, follow(other), false);
    assert_eq!(b.state[i].goal, Some(original));
    // A fresh order still takes priority over the detour.
    b.apply(i, follow(other), true);
    assert_eq!(b.state[i].goal, Some(other));
}

#[test]
fn bastions_cover_objectives_instead_of_competing_for_the_capture_point() {
    let mut b = Battle::new(data::highwater(), 93303);
    for tick in [BREACH, HIGH_TIDE] {
        b.tick = tick - 1;
        b.step();
        for s in b.squads().iter().filter(|s| s.setup.kind == UnitKind::Walker) {
            let Order::Hold(at) = s.order else { panic!("expected a firing position") };
            assert!(b.objectives().iter().all(|o| at.distance(o.pos) > o.radius));
            assert!(b.objectives().iter().any(|o| at.distance(o.pos) < s.setup.stats.range));
        }
    }
}

#[test]
fn scoring_tracks_geography_not_slot_order() {
    let mut setup = data::highwater();
    setup.objectives.swap(0, 1);
    setup.objectives[0].owner = Some(Side::League);
    setup.objectives[1].owner = Some(Side::Synod);
    let mut b = Battle::new(setup, 8);
    for (tick, stage, league, synod, majority) in
        [(BREACH - 1, 1, 1, 1, 2), (BREACH, 2, 2, 1, 3), (HIGH_TIDE, 3, 1, 2, 3)]
    {
        b.tick = tick;
        assert_eq!(b.stage(), stage);
        assert_eq!(b.held(Side::League), league);
        assert_eq!(b.held(Side::Synod), synod);
        assert_eq!(b.hold_requirement().0, majority);
    }
    b.time_limit = b.tick;
    b.check_end();
    assert_eq!(b.outcome(), Some(Some(Side::Synod)));
}

#[test]
fn regroups_do_not_supersede_manual_orders_or_call_in_an_inbound_carrier() {
    let mut b = Battle::new(data::highwater(), 2);
    let id = SquadId(1);
    let order = b.squad(id).unwrap().order;
    assert!(b.set_order(id, order)); // Even confirming an existing order counts.
    let carrier = b.squads.iter().position(|s| s.setup.kind == UnitKind::Carrier).unwrap();
    assert!(b.carrier_hull(carrier).is_none());
    assert_eq!(b.ride(0, b.squads[carrier].setup.id), None);
    b.tick = BREACH - 1;
    b.step();
    assert!(b.carrier_hull(carrier).is_some());
    assert_eq!(b.squad(id).unwrap().order, order);
    assert!(b.squads.iter().any(|s| s.order != s.setup.order));
}

#[test]
fn strafing_hits_only_exposed_enemies_at_the_advertised_ticks() {
    let mut setup = data::highwater();
    setup.terrain.obstacles.clear();
    let mut b = Battle::new(setup, 2);
    let pos = Pos::new(0.0, 0.0);
    for s in &mut b.squads {
        s.soldiers[0].pos = pos;
    }
    b.gunship = Some(Run { side: Side::League, start: 0, from: Pos::new(-60., 0.), to: Pos::new(60., 0.) });
    for tick in 1..=GUNSHIP_DURATION {
        b.tick = tick;
        b.advance_highwater();
        for s in b.squads() {
            let hit = s.setup.side == Side::Synod && s.arrival.is_none() && tick >= 3 * SECOND;
            assert_eq!(s.soldiers[0].health < s.setup.stats.health, hit);
        }
    }
    assert!(b.gunship.is_none());
}

#[test]
fn highwater_fields_two_heavy_waves_and_live_air_and_artillery() {
    let mut b = Battle::new(data::highwater(), 42);
    assert_eq!(b.squads().len(), 24);
    let (mut air, mut shells, mut landed) = (Vec::new(), 0, Vec::new());
    for _ in 0..=HIGH_TIDE {
        b.step();
        for e in b.drain_events() {
            match e.kind {
                EventKind::GunshipRun { side, from, to } => {
                    assert!((from.distance(to) - 120.).abs() < 0.001);
                    air.push(side);
                }
                EventKind::ShellLanded { squad, radius, .. } => {
                    assert_eq!(b.variant(squad), Some("Howitzer"));
                    assert!(radius > Rules::standard().blast_radius);
                    shells += 1;
                }
                EventKind::Reinforced { squad, .. } => {
                    if b.variant(squad) == Some("Bastion") {
                        let s = b.squad(squad).unwrap();
                        assert!(s.setup.stats.health > data::stats(s.setup.side, UnitKind::Walker).health);
                    }
                    landed.push(e.tick);
                }
                _ => {}
            }
        }
    }
    assert_eq!(landed, [[BREACH; 6], [HIGH_TIDE; 6]].concat());
    assert!(air.contains(&Side::League) && air.contains(&Side::Synod));
    assert!(shells > 0);
}
