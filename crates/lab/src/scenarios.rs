//! Reproducible variations, shared by replay, transcript and batch commands.
use sim::*;

pub fn scenario(name: &str, seed: u64) -> Result<BattleSetup, String> {
    if let Some(spec) = name.strip_prefix("seeded-") {
        return campaign(spec, seed)
            .ok_or_else(|| format!("Invalid campaign field {spec}; try seeded-ocean-league-4"));
    }
    if name == "shipped" || name == "hold-all" {
        let mut setup = data::first_battle();
        if name == "hold-all" {
            for s in &mut setup.squads {
                if s.side == Side::League {
                    s.order = Order::Hold(s.order.pos());
                }
            }
        }
        return Ok(setup);
    }
    if let Some(ids) = name.strip_prefix("hold-") {
        let mut setup = data::first_battle();
        for id in ids.split('-') {
            let id = id
                .parse::<u32>()
                .map_err(|_| format!("Invalid squad id {id}"))?;
            let s = setup
                .squads
                .iter_mut()
                .find(|s| s.id == SquadId(id) && s.side == Side::League)
                .ok_or_else(|| format!("Unknown League squad #{id}"))?;
            s.order = Order::Hold(s.order.pos());
        }
        return Ok(setup);
    }
    if name == "mirror-swapped" {
        let mut setup = scenario("mirror", seed)?;
        for s in &mut setup.squads {
            s.pos = s.pos * -1.;
            s.order = match s.order {
                Order::Hold(p) => Order::Hold(p * -1.),
                Order::Take(p) => Order::Take(p * -1.),
                Order::Harass(p) => Order::Harass(p * -1.),
                Order::FallBack(p) => Order::FallBack(p * -1.),
            };
        }
        return Ok(setup);
    }
    // Preserve the Saltern probe even when the game has a scenario of the same name.
    if let Some(setup) = specialists(name) {
        return Ok(setup);
    }
    let game_name = match name {
        "showcase" => "specialists",
        _ => name,
    };
    data::scenario(game_name).ok_or_else(|| {
        format!(
            "Unknown scenario {name}: choose {}, mirror-swapped, or a probe listed in --help",
            data::SCENARIOS.join(", ")
        )
    })
}

fn campaign(spec: &str, seed: u64) -> Option<BattleSetup> {
    let mut parts = spec.split('-');
    let name = parts.next()?;
    let ground = data::GROUNDS
        .into_iter()
        .find(|g| format!("{g:?}").eq_ignore_ascii_case(name))?;
    let attacker = match parts.next()? {
        "league" => Some(Side::League),
        "synod" => Some(Side::Synod),
        "meet" => None,
        _ => return None,
    };
    let count = parts.next()?.parse().ok()?;
    (parts.next().is_none() && (2..=6).contains(&count))
        .then(|| data::field_battle(ground, attacker, count, seed))
}

#[test]
fn saltern_controls_preserve_deployment_and_markers() {
    let mut expected = data::first_battle();
    assert_eq!(scenario("shipped", 1).unwrap(), expected);
    for squad in &mut expected.squads {
        if squad.side == Side::League {
            squad.order = Order::Hold(squad.order.pos());
        }
    }
    assert_eq!(scenario("hold-all", 1).unwrap(), expected);
}

#[test]
fn specialist_probe_and_game_showcase_stay_distinct() {
    let probe = scenario("specialists", 1000).unwrap();
    let showcase = scenario("showcase", 1000).unwrap();
    assert_eq!(probe.name, data::first_battle().name);
    assert_eq!(showcase, data::scenario("specialists").unwrap());
    assert_ne!(probe, showcase);
}

// Keep officers and orders constant. A carrier starts nine metres beside its
// passenger as in ai_probe; Saltern Nine's normal slots are too far apart.
fn specialists(name: &str) -> Option<BattleSetup> {
    use UnitKind::*;
    let slots: &[(u32, UnitKind)] = match name {
        "support" => &[(4, Support)],
        "siege" => &[(4, Siege)],
        "breacher" => &[(2, Breacher)],
        "carrier" => &[(3, Carrier)],
        "transport" => &[(2, Breacher), (3, Carrier)],
        "specialists" => &[(0, Support), (2, Breacher), (3, Carrier), (4, Siege)],
        _ => return None,
    };
    let mut setup = data::first_battle();
    let start = setup.squads.iter().find(|s| s.id == SquadId(2))?.pos;
    for &(id, kind) in slots {
        let s = setup.squads.iter_mut().find(|s| s.id == SquadId(id))?;
        s.kind = kind;
        s.stats = data::stats(s.side, kind);
        if kind == Carrier {
            s.pos = start + Pos::new(9., 0.);
        }
    }
    Some(setup)
}
