use super::*;
use crate::{BattleId, PendingBattle, Site};
use sim::Side::Synod;

const HOME: WorldId = WorldId(0);

#[test]
fn a_sitting_can_lapse_and_later_motions_remember_the_charter() {
    let mut c = Campaign::new(4, Some(League));
    c.turn = 4;
    c.vote(Choice::A).unwrap();
    assert_eq!(c.conquest_allegiance(League), 35);
    assert_eq!(c.conquest_allegiance(Synod), 30);
    let voted = c.save();
    assert!(c.vote(Choice::B).is_err());
    assert_eq!(c.save(), voted);
    c.turn = 5;
    let later = c.motion(1).unwrap();
    assert!(!c.motion(0).unwrap().open);
    assert!(later.open);
    assert!(c.motion(2).is_none());
    let mut other = Campaign::new(4, Some(League));
    other.turn = 5;
    assert_ne!(other.motion(1).unwrap().body, later.body);
    assert_eq!(other.motion(0).unwrap().vote, None);
    assert_eq!(other.council().support, [1; 3]);
    c.turn = 24;
    assert!(c.motion(5).unwrap().open);
    c.turn = 25;
    assert!(!c.council().pending);
    assert!(c.vote(Choice::C).is_err());
    assert!(Campaign::new(7, None).vote(Choice::A).is_err());
}

#[test]
fn yard_detail_is_atomic_and_can_precede_the_vote() {
    let mut c = Campaign::new(1, Some(League));
    c.vote(Choice::B).unwrap();
    let before = c.save();
    assert_eq!(c.direct(Directive::Salvage, HOME), Err(CommandError::NothingToRebuild));
    assert_eq!(c.save(), before);
    c.turn = 5;
    c.worlds[0].damage = 2;
    assert!(c.theatre.record(HOME, 10, &[3, 5]));
    c.direct(Directive::Salvage, HOME).unwrap();
    assert_eq!(c.worlds[0].damage, 1);
    assert!(!c.has_ruins(HOME));
    c.vote(Choice::C).unwrap();
    let mut restored = Campaign::load(&c.save()).unwrap();
    assert_eq!(restored.council().support, [0, 0, 3]);
    assert!(restored.direct(Directive::RapidLift, HOME).is_err());
    assert_eq!(restored.save(), c.save());
}

#[test]
fn unused_combat_orders_charge_only_for_mobilisation() {
    for (vote, order) in [(Choice::A, Directive::SafePassage), (Choice::C, Directive::RapidLift)] {
        let mut c = Campaign::new(1, Some(League));
        c.vote(vote).unwrap();
        c.direct(order, HOME).unwrap();
        assert_eq!(c.council().support[order as usize], 1);
        let mut c = Campaign::load(&c.save()).unwrap();
        c.end_turn().unwrap();
        assert_eq!(c.council().support[order as usize], 2);
        assert!(c.council().active.is_none());
        assert_eq!(Campaign::load(&c.save()).unwrap().council().support, c.council().support);
    }
}

#[test]
fn orders_apply_to_live_and_auto_battles_and_expire_at_upkeep() {
    for (vote, order) in [(Choice::A, Directive::SafePassage), (Choice::C, Directive::RapidLift)] {
        let mut c = Campaign::new(12, Some(League));
        c.vote(vote).unwrap();
        c.direct(order, HOME).unwrap();
        let enemy = c.fleets.iter_mut().find(|f| f.side == Synod).unwrap();
        enemy.at = HOME;
        let enemy_id = enemy.id;
        let id = BattleId(c.next_battle);
        c.next_battle += 1;
        c.pending.push(PendingBattle {
            id,
            attacker: Synod,
            site: Site::World(HOME),
            fleets: vec![c.fleets[0].id, enemy_id],
        });
        c.phase = Phase::Battles;
        c.settle_directive();
        assert_eq!(c.council().support[order as usize], 1);
        let mut restored = Campaign::load(&c.save()).unwrap();
        assert_eq!(c.battle_setup(id), restored.battle_setup(id));
        let (setup, seed) = c.battle_setup(id).unwrap();
        assert_eq!(setup.operations.orbital, [order != Directive::SafePassage, true]);
        let mut times = Vec::new();
        for (squad, tick) in &setup.operations.arrivals {
            if setup.squads.iter().any(|s| s.id == *squad && s.side == League) {
                times.push(tick / sim::TICKS_PER_SECOND);
            }
        }
        assert_eq!(
            times,
            if order == Directive::RapidLift {
                [8, 20]
            } else {
                [14, 26]
            }
        );
        let mut live = sim::Battle::new(setup, seed);
        live.set_history(c.battle_history(id));
        while live.outcome().is_none() {
            live.step();
            live.drain_events();
        }
        c.apply_result(id, &live.result().unwrap()).unwrap();
        restored.auto_resolve(id).unwrap();
        assert_eq!(c.save(), restored.save());
        assert_eq!(c.council().active, None);
        assert_eq!(c.turn(), 2);
    }
}
