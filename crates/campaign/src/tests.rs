use crate::rules::{DRIFT_PER_BATTLE, EXCHANGE_AFTER, HUNGRY_TURNS};
use crate::*;
use sim::{BattleResult, Consequence, EndReason, OfficerFate, SettledBy, SettledDecision, Side, SquadResult, UnitKind};

fn reload(c: &mut Campaign) -> Campaign {
    c.drain_events();
    let loaded = Campaign::load(&c.save()).unwrap();
    assert_eq!(&loaded, c);
    loaded
}

#[test]
fn current_save_requires_all_systems_and_preserves_pending_battles() {
    let mut c = Campaign::new(71, Some(Side::League));
    let id = lane_battle(&mut c);
    c.worlds[6].wrecked = 3;
    c.worlds[8].unrest = 1;
    let save = c.save();
    let (version, records) = save.split_once('\n').unwrap();
    for invalid in ["campaign\t7", "campaign\t9999"] {
        let err = Campaign::load(&format!("{invalid}\n{records}")).unwrap_err();
        assert_eq!(err.line, 1);
        assert!(err.problem.contains("new campaign"));
    }
    for tag in ["industry", "intelligence", "stories", "theatre", "council", "orbit", "compact", "homefront"] {
        let record = records.lines().find(|line| line.starts_with(tag)).unwrap();
        assert!(Campaign::load(&save.replace(&format!("{record}\n"), "")).is_err());
        assert!(Campaign::load(&format!("{version}\n{record}\n{records}")).is_err());
    }
    let loaded = Campaign::load(&save).unwrap();
    assert_eq!(loaded.battle_setup(id), c.battle_setup(id));
    assert_eq!(loaded.save(), save);
    assert!(Campaign::load(&save.replace("difficulty\tStandard\n", "")).is_err());
    c.worlds[0].damage = 4;
    assert!(Campaign::load(&c.save()).is_err());
    c.worlds[0].damage = 0;
    c.worlds[0].allegiance = 101;
    assert!(Campaign::load(&c.save()).is_err());
}

#[test]
fn project_cost_and_once_per_world_limit_survive_reload() {
    let side = Side::League;
    let mut c = Campaign::new(16, Some(side));
    c.set_difficulty(Difficulty::Veteran);
    // Cover a full turn of upkeep between the two projects.
    c.materiel[side as usize] = c.upkeep(side) + Project::Fortify.cost() + Project::Rebuild.cost();
    let at = WorldId(1);
    c.worlds[1].allegiance = 45;
    let income = c.output(side);
    let funds = c.materiel(side);
    assert_eq!(
        c.project(Side::Synod, at, Project::Fortify),
        Err(CommandError::NotYours)
    );
    c.project(side, at, Project::Fortify).unwrap();
    assert_eq!(c.output(side), income - 1);
    assert_eq!(c.world_output(at), c.worlds[1].output - 1);
    assert_eq!(c.materiel(side), funds - Project::Fortify.cost());
    let mut loaded = reload(&mut c);
    assert_eq!(
        loaded.project(side, at, Project::Rebuild),
        Err(CommandError::ProjectDone)
    );
    assert_eq!(loaded, c);
    c.finish_turn();
    loaded.finish_turn();
    assert_eq!(loaded, c);
    assert!(c.worlds[1].resisting());
    c.project(side, at, Project::Rebuild).unwrap();
    assert_eq!(c.output(side), income);
    assert!(c.worlds[1].fortified);
    reload(&mut c);
}

#[test]
fn fortification_delays_conquest_and_falls_with_the_world() {
    let mut c = Campaign::new(82, Some(Side::League));
    let at = WorldId(1);
    c.project(Side::League, at, Project::Fortify).unwrap();
    c.fleets[3].at = at;
    c.finish_turn();
    assert_eq!(c.worlds[1].occupation.unwrap().turns_left, 2);
    assert_eq!(
        c.project(Side::League, at, Project::Rebuild),
        Err(CommandError::UnderOccupation)
    );
    c.finish_turn();
    assert_eq!(c.worlds[1].owner, Some(Side::League));
    c.finish_turn();
    let w = &c.worlds[1];
    assert_eq!(w.owner, Some(Side::Synod));
    assert!(w.resisting());
    assert!(!w.fortified);
}

#[test]
fn fortification_benefits_only_defenders_and_battle_damage_persists() {
    let (mut c, id) = before_upkeep();
    let at = c.fleets[0].at;
    c.pending[0].site = Site::World(at);
    c.pending[0].attacker = Side::Synod;
    c.fleets[3].at = at;
    let (plain, _) = c.battle_setup(id).unwrap();
    c.worlds[0].fortified = true;
    let (fort, _) = c.battle_setup(id).unwrap();
    for (a, b) in plain.squads.iter().zip(&fort.squads) {
        let factor = if a.side == Side::League {
            rules::FORT_ACCURACY
        } else {
            1.0
        };
        assert_eq!(b.stats.accuracy, a.stats.accuracy * factor);
    }
    let result = intact_result(&c, id);
    c.apply_result(id, &result).unwrap();
    assert_eq!(c.worlds[0].damage, 1);
    assert_eq!(c.worlds[0].allegiance, rules::STARTING_ALLEGIANCE - 10);
    reload(&mut c);
}

#[test]
fn local_specialties_depend_on_supply_and_garrison() {
    let c = Campaign::new(56, None);
    let mut w = c.worlds[0].clone();
    w.damage = 2;
    w.allegiance = 50;
    w.settle_population(2, true);
    assert_eq!((w.damage, w.allegiance), (2, 57));
    w.kind = WorldKind::Ruin;
    w.settle_population(2, true);
    assert_eq!((w.damage, w.allegiance), (1, 62));
    w.settle_population(4, false);
    assert_eq!((w.damage, w.allegiance), (1, 62));
    w.garrison.clear();
    w.settle_population(5, false);
    assert_eq!(w.allegiance, 60);
    w.kind = WorldKind::Relay;
    w.settle_population(6, true);
    assert_eq!((w.damage, w.allegiance), (1, 65));
}

#[test]
fn automated_repairs_restore_income_and_keep_a_muster_reserve() {
    let side = Side::Synod;
    let mut c = Campaign::new(64, Some(Side::League));
    let income = c.output(side);
    c.worlds[27].damage = 3;
    c.worlds[27].allegiance = 30;
    assert_eq!(c.output(side), income - 1);
    let reserve = rules::build_cost(side, UnitKind::Line).0;
    c.materiel[side as usize] = reserve;
    c.maintain_worlds(side);
    assert_eq!(c.worlds[27].damage, 3);
    c.materiel[side as usize] += Project::Rebuild.cost();
    c.maintain_worlds(side);
    assert_eq!(c.worlds[27].damage, 1);
    assert_eq!(c.materiel(side), reserve);
    assert_eq!(c.output(side), income);
    reload(&mut c);
}

#[test]
fn unanswered_dilemmas_survive_reload_and_settle_once() {
    let side = Side::League;
    let mut c = Campaign::new(72, Some(side));
    let (fleet, other) = (c.fleets[0].id, c.fleets[1].id);
    let officer = c.fleets[0].squads[0].officer.unwrap();
    let rival = c.fleets[0].squads[1].officer.unwrap();
    let world = c.fleets[0].at;
    let site = Site::World(world);
    c.worlds[world.0 as usize].occupation = Some(Occupation {
        by: Side::Synod,
        turns_left: 1,
    });
    c.set_bond(officer, rival, Bond::Rival);
    c.raise(
        side,
        CampaignSituation::Disobedience {
            officer,
            worked: true,
            site,
        },
    );
    c.raise(side, CampaignSituation::HoldOrBurn { world, relief: None });
    c.raise(
        side,
        CampaignSituation::TwoCommanders {
            officer,
            other: rival,
            site,
        },
    );
    c.raise(side, CampaignSituation::ShortRations { fleet, other });
    let open = c.dilemmas();
    assert_eq!(open.len(), 4);
    assert_eq!(c.default_choice(open[0].id), None);
    assert_eq!(c.default_choice(open[1].id), Some(Choice::B));
    assert_eq!(c.default_choice(open[2].id), Some(Choice::B));
    assert_eq!(c.default_choice(open[3].id), Some(Choice::A));
    assert_eq!(c.decide(side, open[1].id, Choice::C), Err(CommandError::NoSuchChoice));
    let mut duplicate = c.clone();
    duplicate.dilemmas.insert(0, open[0]);
    assert!(Campaign::load(&duplicate.save()).is_err());
    let mut loaded = reload(&mut c);
    loaded.end_turn().unwrap();
    c.end_turn().unwrap();
    assert_eq!(loaded, c);
    assert_eq!(c.fleet(other).unwrap().hungry, HUNGRY_TURNS - 1);
    let settled: Vec<_> = c
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            CampaignEvent::DecisionSettled {
                choice,
                alone: true,
                side: Side::League,
                ..
            } => Some(choice),
            _ => None,
        })
        .collect();
    assert_eq!(settled, [Choice::B, Choice::B, Choice::A]);
    assert!(c.dilemmas().is_empty());
}

#[test]
fn wrecked_yard_loses_six_full_turns_of_income() {
    let side = Side::League;
    let mut c = Campaign::new(54, Some(side));
    let world = c.fleets[0].at;
    let w = &mut c.worlds[world.0 as usize];
    let output = w.output;
    w.occupation = Some(Occupation {
        by: Side::Synod,
        turns_left: 1,
    });
    c.materiel = [500, 500];
    c.raise(side, CampaignSituation::HoldOrBurn { world, relief: None });
    let id = c.dilemmas()[0].id;
    let mut intact = c.clone();
    intact.decide(side, id, Choice::B).unwrap();
    c.decide(side, id, Choice::A).unwrap();
    // Friendly forces hold the yard. Compare income through the first repaired turn.
    for turn in 1..=7 {
        c.finish_turn();
        intact.finish_turn();
        assert_eq!(intact.materiel(side) - c.materiel(side), output * turn.min(6));
    }
}

#[test]
fn disbanding_a_fleet_cancels_its_rations_offer_before_saving() {
    let side = Side::League;
    let mut c = Campaign::new(53, Some(side));
    let (fleet, other) = (c.fleets[0].id, c.fleets[1].id);
    let to = Station::World(c.fleets[0].at);
    c.raise(side, CampaignSituation::ShortRations { fleet, other });
    while let Some(f) = c.fleet(fleet) {
        c.transfer(side, f.squads[0].id, to).unwrap();
    }
    assert!(c.dilemmas().is_empty());
    reload(&mut c);
}

#[test]
fn either_player_can_trade_or_let_the_offer_lapse_without_refusing() {
    for side in [Side::League, Side::Synod] {
        let mut c = Campaign::new(7, Some(side));
        c.materiel = [100, 100];
        let ids = [side, enemy_of(side)].map(|s| {
            let id = c.squads().find(|q| q.side == s).unwrap().officer.unwrap();
            c.officer_fate(id, OfficerFate::Captured, None);
            c.officers[id.0 as usize].status = OfficerStatus::Captive {
                turns: EXCHANGE_AFTER - 1,
            };
            id
        });
        c.finish_turn();
        let offer = c
            .dilemmas()
            .into_iter()
            .find(|d| d.situation.kind() == Situation::Exchange)
            .unwrap();
        assert_eq!(c.default_choice(offer.id), None);
        let mut lapse = reload(&mut c);
        lapse.settle_open();
        assert_eq!(lapse.officers(), c.officers());
        assert_eq!(lapse.materiel, c.materiel);
        c.decide(side, offer.id, Choice::A).unwrap();
        for id in ids {
            let o = c.officer(id).unwrap();
            assert_eq!(o.status, OfficerStatus::Active);
            assert!(o.marks.contains(&Mark::CameBack));
        }
        assert_eq!(c.decide(side, offer.id, Choice::A), Err(CommandError::UnknownId));
        reload(&mut c);
    }
}

fn lane_battle(c: &mut Campaign) -> BattleId {
    let id = BattleId(c.next_battle);
    c.next_battle += 1;
    c.pending.push(PendingBattle {
        id,
        attacker: Side::League,
        site: Site::Lane {
            from: c.fleets[0].at,
            to: c.fleets[3].at,
        },
        fleets: vec![c.fleets[0].id, c.fleets[3].id],
    });
    c.phase = Phase::Battles;
    id
}

// Give the League an undecided officer for a prize, and Synod a cautious one.
// Passing up a prize costs these aggressive officers loyalty.
fn prize_campaign() -> Campaign {
    let mut c = Campaign::new(9, Some(Side::League));
    for o in &mut c.officers {
        o.traits.aggression = 0.75;
        o.traits.caution = if o.side == Side::League { 0.5 } else { 0.8 };
        o.traits.loyalty = 0.65;
        o.origin = o.traits;
    }
    c
}

#[test]
fn auto_resolve_matches_headless_sim_after_reload() {
    let mut c = prize_campaign();
    let id = lane_battle(&mut c);
    c.mercy = [2, -1];
    let mut loaded = reload(&mut c);
    let (setup, seed) = c.battle_setup(id).unwrap();
    let mut sim = sim::Battle::new(setup, seed);
    sim.set_history(c.battle_history(id));
    while sim.outcome().is_none() {
        assert!(sim.pending().is_none());
        sim.step();
        sim.drain_events();
    }
    let result = sim.result().unwrap();
    assert!(!result.consequences.is_empty());
    let expected = c.apply_result(id, &result).unwrap();
    assert_eq!(loaded.auto_resolve(id).unwrap(), expected);
    assert_eq!(loaded, c);
    reload(&mut loaded);
}

#[test]
fn manual_answers_persist_through_save() {
    let mut c = prize_campaign();
    let id = lane_battle(&mut c);
    let (setup, seed) = c.battle_setup(id).unwrap();
    let mut battle = sim::Battle::new(setup, seed);
    battle.set_player(Side::League);
    battle.set_history(c.battle_history(id));
    let mut answered = false;
    while battle.outcome().is_none() {
        if let Some(p) = battle.pending() {
            let choice = if p.situation == Situation::Prize {
                Choice::B
            } else {
                p.prefers
            };
            assert!(battle.answer(p.id, choice));
            answered = true;
        } else {
            battle.step();
        }
        battle.drain_events();
    }
    let result = battle.result().unwrap();
    assert!(answered, "expected a player decision: {:?}", result.decisions);
    assert!(!result.consequences.is_empty());
    c.apply_result(id, &result).unwrap();
    reload(&mut c);
}

fn intact_result(c: &Campaign, id: BattleId) -> BattleResult {
    let (setup, _) = c.battle_setup(id).unwrap();
    let squads = setup
        .squads
        .iter()
        .map(|s| SquadResult {
            id: s.id,
            side: s.side,
            started: s.stats.soldiers,
            survivors: s.stats.soldiers,
            captured: 0,
            health: 1.0,
            kills: 0,
            routed: false,
            officer: OfficerFate::Unhurt,
            departed: None,
            flanked: false,
        })
        .collect();
    BattleResult {
        unlanded: vec![],
        destroyed: vec![],
        winner: Some(Side::League),
        end: EndReason::Objectives,
        seconds: 120,
        squads,
        decisions: vec![],
        consequences: vec![],
    }
}

// Leave a second battle pending so upkeep, repairs and command replacements have not run yet.
fn before_upkeep() -> (Campaign, BattleId) {
    let mut c = Campaign::new(12, Some(Side::League));
    let id = lane_battle(&mut c);
    c.pending.push(PendingBattle {
        id: BattleId(c.next_battle),
        attacker: Side::League,
        site: Site::Lane {
            from: c.fleets[1].at,
            to: c.fleets[4].at,
        },
        fleets: vec![c.fleets[1].id, c.fleets[4].id],
    });
    c.next_battle += 1;
    (c, id)
}

#[test]
fn danger_close_records_both_officers_and_changes_the_bond_once() {
    for choice in [Choice::A, Choice::B] {
        let (mut c, id) = before_upkeep();
        let squad = c.fleets[0].squads.iter().find(|s| s.kind == UnitKind::Heavy).unwrap();
        let (heavy, gunner) = (squad.id, squad.officer.unwrap());
        let ally = c.fleets[0].squads[0].id;
        let friend = c.fleets[0].squads[0].officer.unwrap();
        let target = c.fleets[3].squads[0].id;
        c.set_bond(gunner, friend, Bond::Trusted);
        c.officers[gunner.0 as usize].experience = 39;
        let loyalty = c.officer(friend).unwrap().traits.loyalty;
        let mut r = intact_result(&c, id);
        r.decisions.push(SettledDecision {
            id: 1,
            tick: 10,
            situation: Situation::DangerClose,
            side: Side::League,
            squad: heavy,
            other: Some(target),
            ally: Some(ally),
            prize: None,
            prefers: choice,
            choice,
            by: SettledBy::Player,
            acting: Some(heavy),
            outcome: Some(sim::Outcome::Done),
        });
        if choice == Choice::A {
            r.consequences = vec![
                Consequence::Mark {
                    squad: heavy,
                    mark: Mark::FiredOnTheirOwn,
                },
                Consequence::Loyalty {
                    squad: ally,
                    change: -0.08,
                },
                Consequence::Bond {
                    a: heavy,
                    b: ally,
                    steps: -1,
                },
            ];
        }
        c.apply_result(id, &r).unwrap();
        let loaded = reload(&mut c);
        let o = loaded.officer(gunner).unwrap();
        assert_eq!(o.rank(), 1);
        let ally = loaded.officer(friend).unwrap();
        if choice == Choice::A {
            assert_eq!(o.marks, [Mark::FiredOnTheirOwn]);
            assert_eq!(loaded.bond(friend, gunner), Bond::Neutral);
            assert_eq!(ally.traits.loyalty, loyalty - DRIFT_PER_BATTLE);
            assert!(
                ally.history
                    .iter()
                    .any(|m| m.deed == Deed::HitByAlly && m.other == Some(gunner))
            );
            assert!(
                o.history
                    .iter()
                    .any(|m| m.deed == Deed::FiredClose && loaded.tell(m).contains(&ally.name))
            );
        } else {
            assert!(o.marks.is_empty());
            assert!(o.history.iter().any(|m| m.deed == Deed::HeldFire));
            assert_eq!(ally.traits.loyalty, loyalty);
        }
    }
}

#[test]
fn fallen_machine_preserves_damage_and_only_abandonment_yields_salvage() {
    use sim::Outcome::{Done, Failed, Saved};
    for (choice, outcome, deed) in [
        (Choice::A, Done, Deed::MachineScuttled),
        (Choice::A, Failed, Deed::ScuttleInterrupted),
        (Choice::B, Saved, Deed::MachineRecovered),
        (Choice::B, Failed, Deed::RecoveryFailed),
        (Choice::C, Done, Deed::MachineAbandoned),
    ] {
        let (mut c, id) = before_upkeep();
        let walker = c.fleets[3]
            .squads
            .iter_mut()
            .find(|s| s.kind == UnitKind::Walker)
            .unwrap();
        walker.condition = 0.4;
        let (machine, keeper) = (walker.id, walker.officer.unwrap());
        let ally = c.fleets[3].squads[0].id;
        let guard = c.fleets[3].squads[0].officer.unwrap();
        let away = c.fleets[4].squads[0].officer.unwrap();
        let loyalty = c.officer(away).unwrap().traits.loyalty;
        let funds = c.materiel(Side::League);
        let mut r = intact_result(&c, id);
        let s = r.squads.iter_mut().find(|s| s.id == machine).unwrap();
        s.officer = OfficerFate::Wounded;
        s.survivors = u32::from(outcome == Saved);
        s.health = if outcome == Saved { 0.1 } else { 0.0 };
        r.decisions.push(SettledDecision {
            id: 1,
            tick: 10,
            situation: Situation::FallenMachine,
            side: Side::Synod,
            squad: machine,
            other: None,
            ally: Some(ally),
            prize: None,
            prefers: choice,
            choice,
            by: SettledBy::Default,
            acting: Some(machine),
            outcome: Some(outcome),
        });
        if choice == Choice::C {
            r.consequences.push(Consequence::Salvaged { squad: machine });
        } else if outcome == Saved {
            r.consequences.push(Consequence::Recovered { squad: machine });
        }
        c.apply_result(id, &r).unwrap();
        let loaded = reload(&mut c);
        let o = loaded.officer(keeper).unwrap();
        assert!(o.history.iter().any(|m| m.deed == deed));
        assert!(matches!(o.status, OfficerStatus::Wounded { .. }));
        let machine = loaded.squads().find(|s| s.id == machine);
        if outcome == Saved {
            let squad = machine.unwrap();
            assert_eq!(squad.soldiers, 1);
            assert_eq!(squad.condition, 0.4 * 0.1);
            assert!(
                loaded
                    .officer(guard)
                    .unwrap()
                    .history
                    .iter()
                    .any(|m| m.deed == Deed::GuardedMachine)
            );
        } else {
            assert!(machine.is_none());
        }
        let (salvage, penalty) = if choice == Choice::C {
            (
                rules::build_cost(Side::Synod, UnitKind::Walker).0 / rules::SALVAGE,
                rules::ABANDONMENT_LOYALTY,
            )
        } else {
            (0, 0.0)
        };
        assert_eq!(loaded.materiel(Side::League), funds + salvage);
        assert_eq!(loaded.officer(away).unwrap().traits.loyalty, loyalty - penalty);
    }
}

#[test]
fn recovery_lifts_a_stranded_garrison_walker_out_of_a_lost_world() {
    let (mut c, id) = before_upkeep();
    let at = c.fleets[3].at;
    let position = c.fleets[3]
        .squads
        .iter()
        .position(|s| s.kind == UnitKind::Walker)
        .unwrap();
    let walker = c.fleets[3].squads.remove(position);
    let squad = walker.id;
    c.worlds[at.0 as usize].garrison.push(walker);
    c.fleets[3].at = c.fleets[5].at;
    c.fleets[0].at = at;
    c.pending[0].site = Site::World(at);
    c.pending[0].fleets = vec![c.fleets[0].id];
    let mut r = intact_result(&c, id);
    let machine = r.squads.iter_mut().find(|s| s.id == squad).unwrap();
    machine.health = 0.18;
    machine.officer = OfficerFate::Wounded;
    r.consequences.push(Consequence::Recovered { squad });
    c.apply_result(id, &r).unwrap();
    let loaded = reload(&mut c);
    let Some(Station::World(to)) = loaded.station(squad) else {
        panic!("lost a recovered walker")
    };
    assert_ne!(at, to);
    assert!(loaded.world(to).unwrap().yard_works());
    assert_eq!(loaded.squads().find(|s| s.id == squad).unwrap().condition, 0.18);
}

#[test]
fn battle_history_and_surrender_survive_a_win() {
    let side = Side::League;
    let mut c = Campaign::new(12, Some(side));
    let id = lane_battle(&mut c);
    let (a, b) = (&c.fleets[0].squads[0], &c.fleets[0].squads[1]);
    let (x, y, squad) = (a.officer.unwrap(), b.officer.unwrap(), a.id);
    let before = c.officer(x).unwrap().traits;
    c.set_bond(x, y, Bond::Trusted);
    let history = c.battle_history(id);
    assert!(history.bonds.contains(&(squad, c.fleets[0].squads[1].id, 1)));
    let mut result = intact_result(&c, id);
    let surrendered = result.squads.iter_mut().find(|s| s.id == squad).unwrap();
    surrendered.survivors = 0;
    surrendered.captured = surrendered.started;
    surrendered.officer = OfficerFate::Captured;
    result.consequences = vec![
        Consequence::Mercy { side, change: 1 },
        Consequence::Mark {
            squad,
            mark: Mark::LeftBehind,
        },
        Consequence::Loyalty { squad, change: -0.5 },
        Consequence::Bond {
            a: squad,
            b: c.fleets[0].squads[1].id,
            steps: -1,
        },
    ];
    let mut loaded = reload(&mut c);
    for state in [&mut c, &mut loaded] {
        state.apply_result(id, &result).unwrap();
        assert_eq!(state.apply_result(id, &result), Err(CommandError::UnknownId));
    }
    assert_eq!(c, loaded);
    let o = c.officer(x).unwrap();
    assert!(matches!(o.status, OfficerStatus::Captive { .. }));
    assert_eq!(o.marks, [Mark::LeftBehind]);
    assert_eq!(o.traits.loyalty, (before.loyalty - DRIFT_PER_BATTLE).max(0.0));
    assert_eq!(c.bond(y, x), Bond::Neutral);
    assert_eq!(c.mercy[side as usize], 1);
    reload(&mut c);
}
