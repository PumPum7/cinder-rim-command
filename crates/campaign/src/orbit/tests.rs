use super::*;

const AT: WorldId = WorldId(1);

/// League and Synod fleets meeting at one world.
fn meeting(seed: u64, league: usize, synod: usize) -> (Campaign, BattleId) {
    let mut c = Campaign::new(seed, Some(Side::League));
    let fleets: Vec<FleetId> = [(Side::League, league), (Side::Synod, synod)].into_iter()
        .flat_map(|(s, n)| c.fleets.iter().filter(move |f| f.side == s).take(n)).map(|f| f.id).collect();
    for f in c.fleets.iter_mut().filter(|f| fleets.contains(&f.id)) {
        f.at = AT;
    }
    let id = BattleId(c.next_battle);
    c.next_battle += 1;
    c.phase = Phase::Battles;
    c.pending.push(PendingBattle { id, site: Site::World(AT), attacker: Side::Synod, fleets });
    (c, id)
}

#[test]
fn clash_is_deterministic_and_rebuilt_from_its_record() {
    for seed in 0..40 {
        let (mut a, id) = meeting(seed, 1 + seed as usize % 3, 1 + seed as usize / 3 % 3);
        let mut b = a.clone();
        a.fight_orbits();
        b.fight_orbits();
        assert_eq!(a, b);
        let text = a.orbit.encode();
        assert!(!text.contains(['\t', '\n']));
        assert_eq!(Orbit::decode(&text).unwrap(), a.orbit);
        a.orbit.validate(&a).unwrap();
        assert!(a.orbit_for(id).is_some());
    }
}

#[test]
fn timeline_agrees_with_the_outcome() {
    for seed in 0..60 {
        let (mut c, _) = meeting(seed, 1 + seed as usize % 3, 2);
        c.fight_orbits();
        let r = c.orbit_report().unwrap();
        assert!(r.strikes.is_sorted_by_key(|s| s.at) && r.moments.is_sorted_by_key(|m| m.at));
        for s in &r.strikes {
            assert!(s.at <= s.impact && s.impact <= r.duration);
            let (from, to) = (&r.ships[s.from], &r.ships[s.to]);
            assert_ne!(from.side, to.side);
            assert!(from.left.is_none_or(|left| s.at <= left));
            assert!(s.damage == 0 || to.left.is_none_or(|left| s.impact <= left));
        }
        for (i, s) in r.ships.iter().enumerate() {
            let end = r.hull_at(i, r.duration as f32);
            assert!(end <= s.after && s.after <= s.max);
            assert_eq!(s.after == 0, matches!(s.fate, ShipFate::Destroyed | ShipFate::Captured));
            assert!(s.class != ShipClass::Flagship || s.after > 0);
            for ms in (0..r.duration).step_by(500) {
                let p = r.pose(i, ms as f32);
                assert!([p.x, p.y, p.depth, p.heading].iter().all(|v| v.is_finite()));
            }
        }
    }
}

#[test]
fn losing_the_orbit_denies_fire_supply_and_repairs() {
    let seed = (0..100).find(|&seed| {
        let (mut c, id) = meeting(seed, 3, 1);
        c.fight_orbits();
        c.orbit_denied(id, Side::Synod)
    }).expect("three fleets beat one");
    let (mut c, id) = meeting(seed, 3, 1);
    let squads: Vec<Squad> = c.squads().cloned().collect();
    c.fight_orbits();
    assert!(!c.orbit_denied(id, Side::League) && !c.orbit_denied(BattleId(999), Side::Synod));
    assert_eq!(squads, c.squads().cloned().collect::<Vec<_>>());
    let beaten = c.orbit_report().unwrap().fleets.iter().find(|f| f.side == Side::Synod).unwrap().id;
    assert_eq!(c.fleet(beaten).unwrap().supply, rules::MAX_SUPPLY - 1);
    // Even its own yard can't help a fleet that is blockaded this turn.
    c.fleets.iter_mut().filter(|f| f.id == beaten).for_each(|f| f.at = content::SYNOD_CAPITAL);
    let hurt = c.readiness(beaten);
    assert!(hurt < 100);
    c.repair_ships();
    assert_eq!(c.readiness(beaten), hurt);
    c.turn += 1;
    assert_eq!(c.ship_repair(beaten), ShipRepair::Yard);
    for _ in 0..4 {
        c.repair_ships();
    }
    assert_eq!(c.readiness(beaten), 100);
}

#[test]
fn field_repairs_do_not_replace_lost_ships() {
    let mut c = Campaign::new(3, Some(Side::League));
    let id = c.fleets[0].id;
    let network = c.supply_network(Side::League);
    let at = c.worlds.iter().find(|w| network[w.id.0 as usize] && !w.yard).unwrap().id;
    c.fleets[0].at = at;
    c.orbit.hulls.insert(id, [100, 0, 50, 50, 0, 10]);
    assert_eq!(c.ship_repair(id), ShipRepair::Field);
    c.repair_ships();
    let ships = c.ships(id);
    assert!(ships[0].hull > 100 && ships[1].hull == 0 && ships[4].hull == 0);
}

#[test]
fn a_new_fleet_is_no_substitute_for_repairs() {
    let mut c = Campaign::new(5, Some(Side::League));
    assert!(c.fleets.iter().all(|f| c.readiness(f.id) == 100));
    let id = c.add_fleet(Side::League, AT, vec![]);
    assert!(c.readiness(id) < 65);
}

#[test]
fn stance_is_the_players_order_and_the_synod_only_knows_the_past() {
    let mut c = Campaign::new(9, Some(Side::League));
    c.set_stance(Stance::Press).unwrap();
    assert_eq!(c.stance_habit(), None);
    c.phase = Phase::Battles;
    assert_eq!(c.set_stance(Stance::Line), Err(CommandError::WrongPhase));
    let mut synod = Campaign::new(9, Some(Side::Synod));
    assert_eq!(synod.set_stance(Stance::Press), Err(CommandError::NotYours));
    for seed in 0..20 {
        let (mut a, _) = meeting(seed, 1, 1);
        let mut b = a.clone();
        a.orbit.stance = Stance::Press;
        b.orbit.stance = Stance::Screen;
        a.fight_orbits();
        b.fight_orbits();
        assert_eq!(a.orbit_report().unwrap().stances[1], b.orbit_report().unwrap().stances[1]);
    }
}

#[test]
fn corrupt_records_are_rejected() {
    let (mut c, _) = meeting(2, 1, 1);
    c.fight_orbits();
    let good = c.orbit.encode();
    for bad in ["", "9|||", "0||0:1|", "0|||1,2", "0||0:1.1.1.1.1.1;0:1.1.1.1.1.1|"] {
        assert!(Orbit::decode(bad).is_err(), "{bad}");
    }
    for bad in ["0||1:0.1.1.1.1.1|", "0||77:1.1.1.1.1.1|", "0|1.1.1.1.1||"] {
        assert!(Orbit::decode(bad).unwrap().validate(&c).is_err(), "{bad}");
    }
    c.next_battle = 0;
    assert!(Orbit::decode(&good).unwrap().validate(&c).is_err());
}

#[test]
fn exercise_has_a_report_and_leaves_the_campaign_alone() {
    for seed in 0..12 {
        let c = Campaign::orbit_exercise(seed);
        let r = c.orbit_report().unwrap();
        assert!(r.fleets.len() == 4 && r.strikes.len() > 50);
        assert_eq!(c.fleets, Campaign::new(seed, Some(Side::League)).fleets);
        assert!(c.pending.is_empty() && c.phase == Phase::Orders);
    }
}

/// Counters should matter without deciding a clash. `--nocapture` shows the table.
#[test]
fn stances_are_balanced() {
    const RUNS: u64 = 300;
    let mut net = [[0i32; 4]; 4];
    let mut losses = [0; 2];
    let mut contested = 0;
    let (c, id) = meeting(1, 1, 1);
    let fleets: Vec<OrbitFleet> = SIDES.iter().map(|&side| OrbitFleet {
        aggression: 50, caution: 50, cunning: 50, rank: 0,
        ..c.orbit_fleet(c.fleets.iter().find(|f| f.side == side).unwrap())
    }).collect();
    for a in Stance::ALL {
        for b in Stance::ALL {
            for seed in 0..RUNS {
                let r = clash::fight(id, Site::World(AT), 1, seed * 7919 + 13, [a, b], fleets.clone());
                match r.control {
                    Some(Side::League) => net[a as usize][b as usize] += 1,
                    Some(Side::Synod) => net[a as usize][b as usize] -= 1,
                    None => contested += 1,
                }
                for side in SIDES {
                    losses[side as usize] += r.losses(side);
                }
            }
        }
    }
    let net = net.map(|row| row.map(|n| n * 100 / RUNS as i32));
    println!("League minus Synod control %, by League stance: {net:?}");
    println!("losses per 100 clashes {:?}, contested {}%", losses.map(|l| l * 100 / (16 * RUNS as usize)), contested * 100 / (16 * RUNS));
    for s in Stance::ALL {
        let Some(prey) = s.beats() else { continue };
        let edge = (net[s as usize][prey as usize] - net[prey as usize][s as usize]) / 2;
        assert!((12..=75).contains(&edge), "{s:?} against {prey:?}: {edge}");
    }
}

/// Whole automatic campaigns, with every ground battle conceded by one side in turn.
#[test]
fn campaigns_with_clashes_survive_a_reload_every_turn() {
    let (mut clashes, mut won) = (0, [0; 2]);
    for seed in 0..6 {
        let mut c = Campaign::new(seed, None);
        for turn in 0..25 {
            if c.phase != Phase::Orders {
                break;
            }
            c.end_turn().unwrap();
            c.drain_events();
            let loaded = Campaign::load(&c.save()).unwrap();
            assert_eq!(loaded, c);
            for b in c.pending.clone() {
                if let Some(r) = c.orbit_for(b.id) {
                    clashes += 1;
                    if let Some(side) = r.control {
                        won[side as usize] += 1;
                    }
                }
                let order = if turn % 2 == 0 { SIDES } else { [Side::Synod, Side::League] };
                if order.into_iter().all(|side| c.withdraw(side, b.id).is_err()) {
                    break;
                }
            }
        }
    }
    println!("{clashes} clashes, control won {won:?}");
    assert!(clashes > 5);
}
