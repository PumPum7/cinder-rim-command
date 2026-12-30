use super::*;
use crate::{Build, Occupation, Phase};
use sim::Side::{League, Synod};

const HOME: WorldId = WorldId(0);
const WICK: WorldId = WorldId(12);

#[test]
fn fighting_but_not_withdrawing_displaces_civilians() {
    use crate::{BattleId, PendingBattle, Site};
    let mut battle = Campaign::new(4, Some(League));
    let id = BattleId(battle.next_battle);
    battle.next_battle += 1;
    battle.fleets[3].at = HOME;
    battle.pending.push(PendingBattle {
        id,
        site: Site::World(HOME),
        attacker: Synod,
        fleets: vec![battle.fleets[0].id, battle.fleets[3].id],
    });
    battle.phase = Phase::Battles;
    let mut retreat = battle.clone();
    retreat.withdraw(League, id).unwrap();
    assert_eq!(retreat.civil(HOME), Civil::default());
    let population = retreat.population(HOME);
    battle.auto_resolve(id).unwrap();
    let civil = battle.civil(HOME);
    assert_eq!(civil.losses, 32);
    assert!(civil.displaced > 0);
    assert_eq!(battle.population(HOME), population - civil.losses);
    let loaded = Campaign::load(&battle.save()).unwrap();
    assert_eq!(loaded.civil(HOME), civil);
    assert_eq!(loaded.population(HOME), battle.population(HOME));
}

#[test]
fn quiet_skies_halves_losses_even_when_damage_is_capped() {
    let mut normal = Campaign::new(1, Some(League));
    normal.worlds[0].damage = 3;
    let mut quiet = normal.clone();
    quiet.council.active = Some(Directive::SafePassage);
    normal.civilian_harm(HOME);
    quiet.civilian_harm(HOME);
    assert_eq!(normal.civil(HOME).losses, 80);
    assert_eq!(normal.civil(HOME).displaced, 1600);
    assert_eq!(quiet.civil(HOME).losses, 40);
    assert_eq!(quiet.civil(HOME).displaced, 800);
    assert!(normal.exhaustion(Synod) > quiet.exhaustion(Synod));
    normal.settle_homefront();
    assert!(normal.civil(HOME).displaced < 1600);
    assert_eq!(normal.civil(HOME).losses, 80);
    assert_eq!(normal.exhaustion(League), 4);
}

#[test]
fn a_small_outpost_can_run_out_of_survivors() {
    let mut c = Campaign::new(1, Some(League));
    assert_eq!(c.world(WICK).unwrap().name, "Wick");
    assert_eq!(c.population(WICK), 11);
    assert_eq!(c.population(WorldId(WORLD_COUNT)), 0);
    assert_eq!(c.world(WorldId(21)).unwrap().name, "Cauterhal");
    assert!(c.population(WorldId(21)) > 26_000);

    c.civilian_harm(WICK);
    assert_eq!(c.civil(WICK).losses, 8);
    assert_eq!(c.population(WICK), 3);
    assert_eq!(c.civil(WICK).displaced, 3);
    let loaded = Campaign::load(&c.save()).unwrap();
    assert_eq!(loaded.population(WICK), 3);
    assert_eq!(loaded.civil(WICK).displaced, 3);

    let i = WICK.0 as usize;
    c.worlds[i].owner = Some(League);
    c.worlds[i].allegiance = 20;
    c.homefront.worlds[i].pressure = 100;
    c.homefront.worlds[i].warned = true;
    c.turn += 1;
    c.civilian_harm(WICK);
    assert_eq!(c.population(WICK), 0);
    assert_eq!(c.civil(WICK), Civil { losses: 11, ..Civil::default() });
    assert_eq!(c.relief_blocked(WICK), Some("No surviving civilians"));
    c.settle_homefront();
    assert_eq!(c.worlds[i].unrest, 0);
    assert_eq!(c.civil(WICK).pressure, 0);

    c.turn += 1;
    c.civilian_harm(WICK);
    let loaded = Campaign::load(&c.save()).unwrap();
    assert_eq!(loaded.population(WICK), 0);
    assert_eq!(loaded.civil(WICK), Civil { losses: 11, ..Civil::default() });
}

#[test]
fn repeated_combat_does_not_displace_people_already_in_shelters() {
    let mut c = Campaign::new(1, Some(League));
    let saltern = WorldId(11);
    assert_eq!(c.world(saltern).unwrap().name, "Saltern Nine");
    c.civilian_harm(saltern);
    assert_eq!(c.civil(saltern).displaced, 320);
    c.drain_events();

    c.turn += 1;
    c.civilian_harm(saltern);
    assert_eq!(c.civil(saltern).displaced, c.population(saltern));
    assert!(c.drain_events().iter().any(|e| matches!(
        e,
        CampaignEvent::Bulletin { text, .. } if text.contains("16 civilians lost, 28 displaced")
    )));
}

#[test]
fn saves_reject_casualties_and_displacement_beyond_the_census() {
    let mut c = Campaign::new(1, Some(League));
    for (losses, displaced, pressure) in [(12, 0, 0), (8, 4, 0), (11, 1, 0), (11, 0, 1)] {
        c.homefront.worlds[WICK.0 as usize] = Civil { losses, displaced, pressure, ..Civil::default() };
        assert!(Campaign::load(&c.save()).is_err());
    }
}

fn warning() -> Campaign {
    let mut c = Campaign::new(2, Some(League));
    c.worlds[0].damage = 3;
    c.worlds[0].allegiance = 20;
    c.worlds[0].fortified = true;
    c.civilian_harm(HOME);
    c.homefront.worlds[0].pressure = 95;
    c.settle_homefront();
    c.turn += 1;
    assert!(c.civil(HOME).warned);
    assert!(c.worlds[0].fortified);
    assert!(c.drain_events().iter().any(
        |e| matches!(e, CampaignEvent::Bulletin { side: League, text } if text.contains("uprising next turn"))
    ));
    Campaign::load(&c.save()).unwrap()
}

#[test]
fn ignored_warning_disrupts_works_and_delays_a_paid_build() {
    let mut c = warning();
    c.worlds[0].building.push(Build { kind: sim::UnitKind::Line, turns_left: 1 });
    c.settle_homefront();
    assert!(!c.worlds[0].fortified);
    assert_eq!(c.worlds[0].unrest, 3);
    assert_eq!(c.world_output(HOME), 0);
    assert_eq!(c.worlds[0].building[0].turns_left, 2);
    assert_eq!(c.civil(HOME).pressure, 0);
    assert!(
        c.drain_events().iter().any(
            |e| matches!(e, CampaignEvent::Bulletin { side: League, text } if text.contains("Uprising"))
        )
    );
}

#[test]
fn relief_is_atomic_once_per_turn_and_prevents_an_uprising() {
    let mut c = warning();
    let before = c.civil(HOME);
    let population = c.population(HOME);
    let funds = c.materiel(League);
    assert_eq!(c.relief_blocked(HOME), None);
    c.relieve(HOME).unwrap();
    assert_eq!(c.materiel(League), funds - RELIEF_COST);
    assert_eq!(c.civil(HOME).displaced, before.displaced - 600);
    assert_eq!(c.population(HOME), population);
    assert_eq!(c.civil(HOME).pressure, 55);
    assert_eq!(c.worlds[0].allegiance, 32);
    assert_eq!(c.exhaustion(League), 0);
    let mut loaded = Campaign::load(&c.save()).unwrap();
    assert!(loaded.relief_blocked(HOME).is_some());
    assert!(loaded.relieve(HOME).is_err());
    assert_eq!(loaded.save(), c.save());
    loaded.settle_homefront();
    assert!(loaded.worlds[0].fortified);
    assert_eq!(loaded.worlds[0].unrest, 0);
    loaded.turn += 1;
    assert!(loaded.relief_blocked(HOME).is_none());
}

#[test]
fn occupation_pauses_warning_and_ai_pays_for_relief() {
    let mut c = warning();
    c.worlds[0].occupation = Some(Occupation { by: Synod, turns_left: 1 });
    assert_eq!(c.relieve(HOME), Err(CommandError::UnderOccupation));
    c.settle_homefront();
    assert!(!c.civil(HOME).warned);
    assert!(c.worlds[0].fortified);
    c.worlds[0].occupation = None;
    c.settle_homefront();
    assert!(c.civil(HOME).warned);
    c.player = None;
    let funds = c.materiel(League);
    c.settle_homefront();
    assert_eq!(c.materiel(League), funds - RELIEF_COST);
    assert!(c.worlds[0].fortified);
}

#[test]
fn eligibility_and_corrupt_state_are_rejected() {
    let mut c = Campaign::new(3, Some(League));
    assert_eq!(c.relieve(WorldId(90)), Err(CommandError::UnknownId));
    assert_eq!(c.relieve(WorldId(27)), Err(CommandError::NotYours));
    assert_eq!(c.relieve(HOME), Err(CommandError::NothingToRebuild));
    c.phase = Phase::Battles;
    assert_eq!(c.relieve(HOME), Err(CommandError::WrongPhase));
    c.phase = Phase::Orders;
    c.materiel[0] = 0;
    c.worlds[0].allegiance = 10;
    assert_eq!(c.relieve(HOME), Err(CommandError::NotEnoughMateriel));
    assert!(Homefront::decode("0,0,0,0").is_err());
    let baseline = c.homefront.clone();
    for corrupt in [0, 1, 2, 3] {
        c.homefront = baseline.clone();
        match corrupt {
            0 => c.homefront.exhaustion[0] = 101,
            1 => c.homefront.relief_turn[1] = 2,
            2 => c.homefront.worlds[0].pressure = 101,
            _ => c.homefront.worlds[0].displaced = 1,
        }
        assert!(Campaign::load(&c.save()).is_err());
    }
}
