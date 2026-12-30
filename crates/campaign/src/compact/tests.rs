use super::*;

const ME: Side = Side::League;

fn game() -> Campaign {
    let mut c = Campaign::new(5, Some(ME));
    c.materiel = [100; 2];
    c
}

fn befriend(c: &mut Campaign, i: usize, treaty: Treaty) {
    let pact = c.compact.pact_mut(ME, i);
    pact.standing = 70;
    pact.treaty = treaty;
    pact.signed = 1;
}

fn ready_for_peace(c: &mut Campaign) {
    for i in [ESCROW, KEEPERS, HOLDOUTS] {
        befriend(c, i, Treaty::Guarantee);
    }
    c.compact.legations[0].reputation = 40;
    c.compact.legations[0].restraint = 3;
    for w in [10, 12] {
        c.worlds[w].owner = Some(ME);
        c.compact.owners[w] = Some(ME);
    }
}

#[test]
fn every_world_between_the_sides_belongs_to_one_power_and_rivalries_are_mutual() {
    for (i, w) in content::worlds().iter().enumerate() {
        let claims = POWERS.iter().filter(|p| p.homes.contains(&WorldId(i as u32))).count();
        assert_eq!(claims, usize::from(w.owner.is_none()));
    }
    for (i, p) in POWERS.iter().enumerate() {
        assert_eq!(POWERS[p.rival].rival, i);
    }
}

#[test]
fn texts_fit_the_embassy_screen() {
    let mut c = game();
    for offer in Offer::ALL {
        assert!(offer.label().len() <= 14);
        for i in 0..ENVOYS {
            assert!(offer_effect(i, offer).len() <= 62, "{}", offer_effect(i, offer));
        }
    }
    for p in &POWERS {
        assert!(p.about.len() <= 84 && p.interest.len() <= 84 && p.speaker.len() <= 22, "{}", p.name);
    }
    c.compact.legations[0].reputation = -100;
    for owner in [None, Some(ME)] {
        c.worlds[27].owner = owner;
        for t in c.concord(ME).terms {
            assert!(t.label.len() <= 24 && t.detail.len() <= 32, "{t:?}");
        }
    }
    for i in 0..ENVOYS {
        for blocked in c.offers(ME, i).into_iter().filter_map(|v| v.blocked) {
            assert!(blocked.len() <= 62, "{blocked}");
        }
    }
}

#[test]
fn state_survives_encoding_and_bad_records_are_refused() {
    let mut c = game();
    ready_for_peace(&mut c);
    c.negotiate(ESCROW, Offer::Concord).unwrap();
    c.compact.shift(ME, BREAKERS, -50);
    let text = c.compact.encode();
    assert!(!text.contains(['\t', '\n']));
    let loaded = Compact::decode(&text).unwrap();
    assert_eq!(loaded, c.compact);
    loaded.validate(&c).unwrap();
    for bad in ["", "-", "1;2;3;4", &text[..text.len() - 1], &text.replacen('1', "7", 1)] {
        assert!(Compact::decode(bad).is_err(), "{bad}");
    }
    let mut extreme = loaded.clone();
    extreme.legations[0].reputation = i32::MIN;
    assert!(extreme.validate(&c).is_err());
    for side in SIDES {
        let pact = c.compact.pact_mut(side, 0);
        pact.treaty = Treaty::Alliance;
        pact.signed = 1;
    }
    assert!(c.compact.validate(&c).is_err());
}

#[test]
fn relief_has_a_price_a_rival_and_a_limit_per_turn() {
    let mut c = game();
    let before = c.compact.legations[0].pacts;
    c.negotiate(ESCROW, Offer::Relief).unwrap();
    assert_eq!(c.materiel(ME), 100 - Offer::Relief.cost());
    assert_eq!(c.compact.pact(ME, ESCROW).standing, before[ESCROW].standing + RELIEF);
    assert_eq!(c.compact.pact(ME, BREAKERS).standing, before[BREAKERS].standing - RELIEF_RIVAL);
    assert_eq!(c.negotiate(ESCROW, Offer::Relief), Err(CommandError::NoSuchChoice));
    c.negotiate(KEEPERS, Offer::Relief).unwrap();
    c.materiel[0] = 0;
    assert_eq!(c.negotiate(BREAKERS, Offer::Relief), Err(CommandError::NotEnoughMateriel));
}

#[test]
fn offers_and_commands_agree() {
    let mut c = game();
    befriend(&mut c, KEEPERS, Treaty::Charter);
    for i in 0..ENVOYS {
        for view in c.offers(ME, i) {
            assert_eq!(view.blocked.is_none(), c.can_negotiate(i, view.offer).is_ok());
            assert_eq!(view.blocked.is_none(), c.clone().negotiate(i, view.offer).is_ok());
        }
    }
    assert!(c.offers(ME, ENVOYS).is_empty());
    assert_eq!(c.negotiate(ENVOYS, Offer::Relief), Err(CommandError::UnknownId));
    assert_eq!(c.negotiate(KEEPERS, Offer::Concord), Err(CommandError::NoSuchChoice));
    c.phase = Phase::Battles;
    assert_eq!(c.negotiate(KEEPERS, Offer::Renounce), Err(CommandError::WrongPhase));
}

#[test]
fn a_charter_pays_and_keeps_fleets_from_seizing_the_world() {
    let mut c = game();
    c.negotiate(BREAKERS, Offer::Charter).unwrap();
    assert_eq!(c.treaty_income(ME), 2);
    assert!(c.honours_neutrality(ME, WorldId(11)));
    assert!(!c.honours_neutrality(ME, WorldId(12)));
    c.advance_compacts();
    assert_eq!(c.materiel(ME), 100 - Offer::Charter.cost() + 2);
    c.worlds[11].owner = Some(Side::Synod);
    assert!(!c.honours_neutrality(ME, WorldId(11)));
}

#[test]
fn breaking_a_treaty_costs_trust_everywhere_and_ends_talks() {
    let mut c = game();
    c.set_difficulty(Difficulty::Cadet);
    ready_for_peace(&mut c);
    c.negotiate(ESCROW, Offer::Concord).unwrap();
    c.negotiate(KEEPERS, Offer::Renounce).unwrap();
    assert!(!c.concord(ME).talking);
    assert_eq!(c.reputation(ME), 40 - BREACH_NAME);
    assert_eq!(c.compact.pact(ME, ESCROW).standing, 70 - 24);
    assert_eq!(c.worlds[12].unrest, UNREST);
    for _ in 0..EMBARGO {
        assert_eq!(c.negotiate(KEEPERS, Offer::Relief), Err(CommandError::NoSuchChoice));
        c.turn += 1;
        c.advance_compacts();
    }
    c.negotiate(KEEPERS, Offer::Relief).unwrap();
}

#[test]
fn an_allys_free_worlds_join_one_at_a_time_unless_the_enemy_is_there() {
    let mut c = game();
    befriend(&mut c, HOLDOUTS, Treaty::Alliance);
    c.advance_compacts();
    assert_eq!((c.worlds[10].owner, c.worlds[16].owner), (Some(ME), None));
    let raider = c.fleets.iter().position(|f| f.side == Side::Synod).unwrap();
    c.fleets[raider].at = WorldId(16);
    c.advance_compacts();
    assert_eq!(c.worlds[16].owner, None);
    c.fleets[raider].at = WorldId(27);
    c.advance_compacts();
    assert_eq!(c.worlds[16].owner, Some(ME));
}

#[test]
fn conquest_offends_and_enemy_worlds_reset_restraint_once() {
    let mut c = game();
    let fleet = c.fleets.iter().position(|f| f.side == ME).unwrap();
    c.fleets[fleet].at = WorldId(14);
    c.worlds[14].owner = Some(ME);
    let before = c.compact.pact(ME, ESCROW).standing;
    c.advance_compacts();
    assert!(c.compact.pact(ME, ESCROW).standing <= before - 12);
    assert_eq!(c.compact.legations[0].restraint, 1);
    c.fleets[fleet].at = WorldId(18);
    c.worlds[18].owner = Some(ME);
    c.advance_compacts();
    assert_eq!(c.compact.legations[0].restraint, 0);
    c.advance_compacts();
    assert_eq!(c.compact.legations[0].restraint, 1);
}

#[test]
fn peace_needs_every_term_in_every_turn() {
    let mut c = game();
    assert_eq!(c.negotiate(ESCROW, Offer::Concord), Err(CommandError::NoSuchChoice));
    ready_for_peace(&mut c);
    c.set_difficulty(Difficulty::Cadet);
    c.negotiate(ESCROW, Offer::Concord).unwrap();
    c.advance_compacts();
    c.advance_compacts();
    assert_eq!(c.concord(ME).progress, 2);
    // Lose just enough worlds, never the capital, to fall one short.
    let held: Vec<usize> = (1..c.worlds.len()).filter(|&w| c.worlds[w].owner == Some(ME)).collect();
    let lost = &held[CONCORD_WORLDS - 2..];
    for &w in lost {
        c.worlds[w].owner = None;
    }
    assert_eq!(c.worlds.iter().filter(|w| w.owner == Some(ME)).count(), CONCORD_WORLDS - 1);
    c.advance_compacts();
    assert_eq!(c.concord(ME).progress, 1);
    for &w in lost {
        c.worlds[w].owner = Some(ME);
    }
    for _ in 1..CONCORD_TURNS {
        assert_eq!(c.peace_winner(), None);
        c.advance_compacts();
    }
    assert_eq!(c.peace_winner(), Some(ME));
}

#[test]
fn the_rival_legation_only_answers_diplomacy() {
    let mut c = game();
    c.turn = 4;
    c.advance_compacts();
    assert_eq!(c.materiel(Side::Synod), 100);
    c.negotiate(ESCROW, Offer::Relief).unwrap();
    c.advance_compacts();
    assert!(c.materiel(Side::Synod) < 100);
}
