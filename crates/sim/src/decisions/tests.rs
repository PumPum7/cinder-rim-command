use super::*;
use crate::data;

fn battle() -> Battle {
    battle_with(|_| {})
}

pub(super) fn battle_with(configure: impl FnOnce(&mut BattleSetup)) -> Battle {
    let mut setup = data::first_battle();
    setup.objectives.clear();
    setup.terrain.obstacles.clear();
    setup.squads.clear();
    for i in 0..8 {
        let side = if i < 4 { Side::League } else { Side::Synod };
        let pos = Pos::new((i % 4) as f32 * 10.0, if i < 4 { -8.0 } else { 8.0 });
        let mut stats = data::stats(side, UnitKind::Line);
        stats.damage = 0.0;
        stats.suppression = 0.0;
        setup.squads.push(SquadSetup {
            id: SquadId(i + 10),
            side,
            kind: UnitKind::Line,
            stats,
            officer: Officer {
                name: format!("leader {i}"),
                traits: Traits { aggression: 0.5, cunning: 0.5, caution: 0.5, loyalty: 0.5 },
            },
            pos,
            order: Order::Hold(pos),
        });
    }
    configure(&mut setup);
    Battle::new(setup, 1)
}

fn corner(b: &mut Battle, i: usize, routed: bool) {
    for s in &mut b.squads[i].soldiers {
        s.health *= 0.25;
    }
    b.squads[i].morale = if routed { 0.1 } else { 0.25 };
    b.squads[i].routed = routed;
}

fn retreat(b: &mut Battle) {
    for i in 0..2 {
        b.set_order(b.squads[i].setup.id, Order::FallBack(b.state[i].home));
    }
}

#[test]
fn pause_reject_bad_answers_and_enforce_question_budget() {
    let mut b = battle();
    b.set_player(Side::League);
    for i in 0..3 {
        corner(&mut b, i, false);
        b.step();
        if i < 2 {
            let p = b.pending().unwrap().clone();
            assert_eq!(p.situation, Situation::OurSurrender);
            assert!(!b.answer(p.id + 1, Choice::B));
            assert!(!b.set_order(p.squad, Order::Hold(p.pos)));
            let tick = b.tick();
            b.step();
            assert_eq!(tick, b.tick());
            assert!(b.answer(p.id, Choice::B));
            assert!(!b.answer(p.id, Choice::B));
        }
    }
    assert!(b.pending().is_none());
    assert_eq!(b.affairs.settled[2].by, SettledBy::Officer);
    assert_eq!(b.drain_events().iter().filter(|e| matches!(e.kind, EventKind::Asked { .. })).count(), 2);
}

#[test]
fn prisoners_are_inert_and_guard_returns_to_duty() {
    let mut b = battle();
    corner(&mut b, 4, true);
    b.set_player(Side::League);
    b.step();
    let p = b.pending().unwrap().clone();
    assert_eq!(p.situation, Situation::TheirSurrender);
    assert!(!b.answer(p.id, Choice::C));
    assert!(b.answer(p.id, Choice::A));
    let guard = b.index(p.squad);
    assert!(b.guarding(guard));
    assert!(!b.set_order(p.other.unwrap(), Order::Hold(p.pos)));
    let before = b.squads[4].soldiers.clone();
    b.step();
    for e in b.drain_events() {
        if let EventKind::Shot { squad, target, .. } = e.kind {
            assert_ne!(Some(squad), p.other);
            assert_ne!(Some(target), p.other);
        }
    }
    assert!(before.iter().zip(&b.squads[4].soldiers).all(|(m, n)| m.pos == n.pos && m.health == n.health));
    b.tick += 60 * SECOND;
    b.update_decisions();
    assert!(!b.guarding(guard));
    for squad in &mut b.squads[5..] {
        squad.routed = true;
    }
    b.check_end();
    let r = b.result().unwrap();
    let captive = &r.squads[4];
    assert_eq!(captive.captured, before.len() as u32);
    assert_eq!(captive.survivors, 0);
    assert_eq!(captive.officer, OfficerFate::Captured);
    assert!(r.consequences.contains(&Consequence::Prisoners {
        captor: p.side,
        squad: captive.id,
        soldiers: captive.captured
    }));
}

#[test]
fn refusal_suppresses_further_offers_and_marks_disobedience() {
    let mut b = battle();
    let traits = &mut b.squads[0].setup.officer.traits;
    traits.aggression = 0.8;
    traits.loyalty = 0.2;
    b.set_player(Side::League);
    corner(&mut b, 4, true);
    b.step();
    assert!(b.stands_fast(4));
    assert_eq!(b.state[0].departed, Some(false));
    corner(&mut b, 5, true);
    b.step();
    assert_eq!(b.affairs.settled.len(), 1);
    assert!(b.mercy_pressure(5) < 0.0);
}

#[test]
fn trusted_neighbour_breaks_through() {
    let mut b = battle();
    b.set_history(History { bonds: vec![(SquadId(11), SquadId(10), 1)], ..History::default() });
    corner(&mut b, 0, false);
    b.step();
    b.step();
    let d = b.affairs.settled[0];
    assert_eq!(d.by, SettledBy::Default);
    assert_eq!(d.outcome, Some(Outcome::Saved));
    assert!(b.affairs.consequences.contains(&Consequence::Bond { a: d.squad, b: d.other.unwrap(), steps: 1 }));
}

#[test]
fn asking_without_a_volunteer_exposes_everyone() {
    let mut b = battle();
    retreat(&mut b);
    b.set_player(Side::League);
    b.step();
    assert!(b.answer(b.pending().unwrap().id, Choice::C));
    let d = b.affairs.settled[0];
    assert_eq!(d.result_key(), "decision.rearguard.result.c.none");
    assert!(b.exposure(0) > 1.0 && b.exposure(1) > 1.0);
}

#[test]
fn pinned_and_strong_officers_spend_no_questions() {
    for pinned in [false, true] {
        let mut b = battle();
        b.set_player(Side::League);
        retreat(&mut b);
        for s in &mut b.squads[..2] {
            if pinned {
                s.suppression = 1.0;
            } else {
                s.setup.officer.traits.loyalty = 0.8;
            }
        }
        b.step();
        assert_eq!(b.affairs.settled[0].by, SettledBy::Officer);
        assert_eq!(b.affairs.asked, 0);
    }
}

#[test]
fn volunteer_holds_then_resumes_orders() {
    let mut b = battle();
    retreat(&mut b);
    b.squads[0].setup.officer.traits.loyalty = 0.65;
    b.set_player(Side::League);
    b.step();
    assert!(b.answer(b.pending().unwrap().id, Choice::C));
    assert_eq!(b.affairs.settled[0].acting, Some(SquadId(10)));
    assert!(b.screened(1));
    for _ in 0..20 * SECOND {
        b.step();
    }
    assert!(b.state[0].duty.is_none());
    assert!(!b.screened(1));
    assert!(b.affairs.consequences.contains(&Consequence::Mark { squad: SquadId(10), mark: Mark::HeldTheDoor }));
}

#[test]
fn raid_closes_once_on_arrival_or_battle_end() {
    for taken in [true, false] {
        let mut b = battle();
        b.set_player(Side::League);
        b.tick = 30 * SECOND - 1;
        b.step();
        let p = b.pending().unwrap().clone();
        assert_eq!(p.situation, Situation::Prize);
        assert!(b.answer(p.id, Choice::A));
        if taken {
            let i = b.index(p.squad);
            for s in &mut b.squads[i].soldiers {
                s.pos = p.pos;
            }
            b.resolve_tasks(false);
        }
        b.close_decisions();
        assert_eq!(b.prizes().len(), 0);
        assert_eq!(
            b.affairs.consequences.contains(&Consequence::Prize { side: p.side, kind: p.prize.unwrap() }),
            taken
        );
        assert_eq!(b.drain_events().iter().filter(|e| matches!(e.kind, EventKind::Concluded(_))).count(), 1);
    }
}
