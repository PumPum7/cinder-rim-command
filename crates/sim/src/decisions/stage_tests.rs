use super::tests::battle_with;
use super::*;
use crate::data;
fn melee() -> Battle {
    let mut b = battle_with(|setup| {
        let s = &mut setup.squads[0];
        s.kind = UnitKind::Heavy;
        s.stats = data::stats(s.side, s.kind);
        s.stats.damage = 0.0;
        s.stats.suppression = 0.0;
        let pos = setup.squads[5].pos;
        setup.objectives.push(Objective { pos, radius: 5.0, owner: None });
    });
    b.rules.capture_time = 0.01;
    b.step();
    assert_eq!(b.countdown().unwrap().0, Side::Synod);
    for m in &mut b.squads[1].soldiers {
        m.pos.y += 5.0;
    }
    for (i, k) in [(1, 5), (5, 1)] {
        b.state[i].victim[0] = Some((k, 0));
        b.state[i].fired = Some(b.tick);
    }
    b.squads[1].suppression = b.rules.pinned;
    b.state[0].moving = false;
    b.state[0].seen = vec![5];
    b.state[0].reload.fill(0.0);
    b
}

#[test]
fn danger_close_fire_costs_health_trust_and_loyalty() {
    let mut b = melee();
    b.set_player(Side::League);
    let hp = Battle::strength(&b.squads[1]);
    let kills = b.squads[5].alive();
    assert!(b.try_danger_close(Side::League));
    let p = b.pending().unwrap().clone();
    assert_eq!(p.other, Some(SquadId(15)));
    assert_eq!(p.ally, Some(SquadId(11)));
    assert!(b.answer(p.id, Choice::A));
    assert_eq!(b.squads[5].alive(), 0);
    assert_eq!(b.state[0].kills, kills as u32);
    assert!((Battle::strength(&b.squads[1]) - hp * 2.0 / 3.0).abs() < 0.001);
    let c = &b.affairs.consequences;
    assert!(c.contains(&Consequence::Mark { squad: p.squad, mark: Mark::FiredOnTheirOwn }));
    assert!(c.contains(&Consequence::Bond { a: p.squad, b: p.ally.unwrap(), steps: -1 }));
    assert!(c.contains(&Consequence::Loyalty { squad: p.ally.unwrap(), change: -0.08 }));
}

#[test]
fn danger_close_needs_clear_ready_gun_and_real_crossfire() {
    let mut b = melee();
    b.state[0].reload.fill(1.0);
    assert!(!b.try_danger_close(Side::League));
    b.state[0].reload.fill(0.0);
    b.state[5].victim.fill(None);
    assert!(!b.try_danger_close(Side::League));
    b.state[5].victim[0] = Some((1, 0));
    let pos = b.squads[5].centre();
    b.terrain.obstacles.push(Obstacle { pos, radius: 3.0, tall: true });
    assert!(!b.try_danger_close(Side::League));
}

#[test]
fn caution_holds_fire_until_clear_but_rival_fires() {
    for cautious in [false, true] {
        let mut b = melee();
        b.set_history(History { bonds: vec![(SquadId(11), SquadId(10), -2)], ..History::default() });
        let t = &mut b.squads[0].setup.officer.traits;
        t.aggression = 0.85;
        if cautious {
            t.caution = 0.6;
        }
        b.set_player(Side::League);
        assert!(b.try_danger_close(Side::League));
        assert!(b.pending().is_none());
        assert_eq!(b.affairs.settled[0].by, SettledBy::Officer);
        assert_eq!(b.withholding(0, 5), cautious);
        assert_eq!(b.squads[5].alive() == 0, !cautious);
        if cautious {
            b.drain_events();
            b.fire_all();
            assert!(
                !b.drain_events()
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::Shot { squad: SquadId(10), target: SquadId(15), .. }))
            );
            for m in &mut b.squads[1].soldiers {
                m.pos.y -= 20.0;
            }
            b.update_decisions();
            assert!(!b.withholding(0, 5));
        }
    }
}
fn machine(side: Side) -> (Battle, usize) {
    let i = if side == Side::League { 0 } else { 4 };
    let mut b = battle_with(|setup| {
        let s = &mut setup.squads[i];
        s.kind = UnitKind::Walker;
        s.stats = data::stats(side, s.kind);
        s.stats.damage = 0.0;
        s.stats.suppression = 0.0;
        let pos = setup.squads[7 - i].pos;
        setup.objectives.push(Objective { pos, radius: 5.0, owner: None });
    });
    b.rules.capture_time = 0.01;
    b.step();
    b.squads[i].soldiers[0].health *= 0.24;
    (b, i)
}

#[test]
fn league_scuttle_and_abandonment_differ_only_in_salvage() {
    for choice in [Choice::A, Choice::C] {
        let side = Side::League;
        let (mut b, i) = machine(side);
        b.set_player(side);
        b.tick = SECOND;
        b.update_decisions();
        let p = b.pending().unwrap().clone();
        assert_eq!(p.situation, Situation::FallenMachine);
        assert!(b.answer(p.id, choice));
        assert_eq!(b.squads[i].alive(), 0);
        for s in &mut b.squads[1..4] {
            s.routed = true;
        }
        b.check_end();
        let result = b.result().unwrap();
        assert_eq!(result.squads[i].survivors, 0);
        assert_eq!(result.squads[i].officer, OfficerFate::Wounded);
        assert_eq!(result.consequences.contains(&Consequence::Salvaged { squad: p.squad }), choice == Choice::C);
    }
}

#[test]
fn synod_rite_disables_walker_for_twenty_seconds() {
    let (mut b, i) = machine(Side::Synod);
    assert!(b.try_machine(Side::Synod));
    let pos = b.squads[i].centre();
    for _ in 1..20 * SECOND {
        b.step();
    }
    assert!(b.disabled(i));
    assert_eq!(b.squads[i].centre(), pos);
    assert_eq!(b.affairs.settled[0].outcome, None);
    b.step();
    assert_eq!(b.squads[i].alive(), 0);
    assert_eq!(b.affairs.settled[0].outcome, Some(Outcome::Done));
    assert_eq!(b.affairs.settled[0].by, SettledBy::Default);
}

#[test]
fn recovery_needs_live_escort_and_full_ninety_seconds() {
    for success in [true, false] {
        let (mut b, i) = machine(Side::Synod);
        b.squads[i].setup.officer.traits.loyalty = 0.7;
        b.set_player(Side::Synod);
        assert!(b.try_machine(Side::Synod));
        let d = b.affairs.settled[0];
        let j = b.index(d.ally.unwrap());
        assert_eq!(d.by, SettledBy::Officer);
        assert_eq!(d.choice, Choice::B);
        b.rules.hold_time = 200.0;
        for _ in 1..90 * SECOND {
            b.step();
            if let Some(p) = b.pending() {
                assert!(b.answer(p.id, p.prefers));
            }
        }
        assert_eq!(b.tick(), d.tick + 90 * SECOND - 1);
        assert_eq!(b.affairs.settled[0].outcome, None);
        b.squads[j].routed = !success;
        b.tick += 1;
        b.resolve_tasks(false);
        assert!(b.state[j].duty.is_none());
        assert_eq!(b.squads[i].exit, success.then_some(Exit::Recovered));
        assert_eq!(b.affairs.consequences.contains(&Consequence::Recovered { squad: d.squad }), success);
        assert_eq!(b.affairs.settled[0].outcome, Some(if success { Outcome::Saved } else { Outcome::Failed }));
        for s in &mut b.squads[5..] {
            s.routed = true;
        }
        b.check_end();
        let r = b.result().unwrap();
        assert_eq!(r.squads[i].survivors, u32::from(success));
        assert_eq!(r.squads[i].officer, OfficerFate::Wounded);
    }
}

#[test]
fn machine_needs_full_lift_time_on_absolute_clock_only() {
    let (mut b, _) = machine(Side::League);
    b.set_player(Side::League);
    b.rules.hold_time = 40.0;
    b.time_limit = b.tick + 90 * SECOND - 1;
    assert!(!b.try_machine(Side::League));
    assert!(b.pending().is_none());
    b.time_limit += 1;
    assert!(b.try_machine(Side::League));
    assert!(b.answer(b.pending().unwrap().id, Choice::B));
    b.tick = b.time_limit;
    b.resolve_tasks(false);
    b.check_end();
    assert_eq!(b.result().unwrap().decisions[0].outcome, Some(Outcome::Saved));
}

#[test]
fn lethal_hit_on_lift_tick_cancels_recovery_and_releases_escort() {
    let (mut b, i) = machine(Side::Synod);
    b.squads[i].setup.officer.traits.loyalty = 0.8;
    assert!(b.try_machine(Side::Synod));
    let d = b.affairs.settled[0];
    let j = b.index(d.ally.unwrap());
    assert!(b.disabled(i));
    b.tick += 90 * SECOND;
    b.wound(Some(0), i, 0, b.squads[i].soldiers[0].health, 1.0);
    b.resolve_tasks(false);
    b.close_decisions();
    assert_eq!(b.affairs.settled[0].outcome, Some(Outcome::Failed));
    assert!(!b.disabled(i));
    assert!(b.state[j].duty.is_none());
    assert!(!b.state[i].evacuated);
    assert_eq!(b.squads[i].alive(), 0);
    assert_eq!(b.squads[i].exit, None);
    assert!(b.affairs.consequences.is_empty());
}

#[test]
fn battle_ending_during_rite_does_not_award_salvage() {
    let (mut b, _) = machine(Side::Synod);
    assert!(b.try_machine(Side::Synod));
    b.close_decisions();
    assert_eq!(b.affairs.settled[0].outcome, Some(Outcome::Failed));
    assert!(b.affairs.consequences.is_empty());
}
