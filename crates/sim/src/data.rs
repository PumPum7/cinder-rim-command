//! Unit stats, officers and hand-made battles. The game designer owns this file.
//! Unit stats, officers and battlefield data.
use crate::api::*;
use crate::types::*;

/// The League fields more, lighter and quicker soldiers. The Synod fields fewer, armoured
/// ones that hit harder and reach further, around a much heavier walker.
///
/// Accuracy is low on purpose: a squad in the open should last most of a minute against
/// one enemy squad, so that there is time to manoeuvre and something to watch.
pub fn stats(side: Side, kind: UnitKind) -> UnitStats {
    match (side, kind) {
        (Side::League, UnitKind::Line) => UnitStats {
            soldiers: 12,
            health: 84.0,
            speed: 4.0,
            sight: 70.0,
            range: 42.0,
            damage: 19.0,
            accuracy: 0.084,
            fire_interval: 1.2,
            suppression: 0.012,
            armour: 0.05,
            radius: 0.4,
        },
        (Side::League, UnitKind::Skirmisher) => UnitStats {
            soldiers: 8,
            health: 75.0,
            speed: 6.2,
            sight: 80.0,
            range: 30.0,
            damage: 18.0,
            accuracy: 0.108,
            fire_interval: 0.8,
            suppression: 0.01,
            armour: 0.0,
            radius: 0.4,
        },
        (Side::League, UnitKind::Heavy) => UnitStats {
            soldiers: 6,
            health: 90.0,
            speed: 2.8,
            sight: 80.0,
            range: 68.0,
            damage: 26.0,
            accuracy: 0.072,
            fire_interval: 0.5,
            suppression: 0.045,
            armour: 0.1,
            radius: 0.4,
        },
        (Side::League, UnitKind::Walker) => UnitStats {
            soldiers: 1,
            health: 1400.0,
            speed: 3.4,
            sight: 75.0,
            range: 55.0,
            damage: 65.0,
            accuracy: 0.15,
            fire_interval: 0.7,
            suppression: 0.05,
            armour: 0.42,
            radius: 2.2,
        },
        (Side::Synod, UnitKind::Line) => UnitStats {
            soldiers: 9,
            health: 110.0,
            speed: 3.9,
            sight: 70.0,
            range: 46.0,
            damage: 26.0,
            accuracy: 0.09,
            fire_interval: 1.3,
            suppression: 0.012,
            armour: 0.2,
            radius: 0.4,
        },
        (Side::Synod, UnitKind::Skirmisher) => UnitStats {
            soldiers: 6,
            health: 85.0,
            speed: 5.6,
            sight: 80.0,
            range: 34.0,
            damage: 24.0,
            accuracy: 0.108,
            fire_interval: 0.9,
            suppression: 0.01,
            armour: 0.1,
            radius: 0.4,
        },
        (Side::Synod, UnitKind::Heavy) => UnitStats {
            soldiers: 5,
            health: 110.0,
            speed: 2.5,
            sight: 80.0,
            range: 72.0,
            damage: 34.0,
            accuracy: 0.072,
            fire_interval: 0.6,
            suppression: 0.05,
            armour: 0.2,
            radius: 0.4,
        },
        (Side::Synod, UnitKind::Walker) => UnitStats {
            soldiers: 1,
            health: 2000.0,
            speed: 2.4,
            sight: 75.0,
            range: 62.0,
            damage: 90.0,
            accuracy: 0.15,
            fire_interval: 0.8,
            suppression: 0.06,
            armour: 0.55,
            radius: 2.8,
        },
        // Specialists trade direct fire for healing, frontal protection, area fire or transport.
        (Side::League, UnitKind::Support) => UnitStats {
            soldiers: 6,
            health: 75.0,
            speed: 4.4,
            sight: 70.0,
            range: 28.0,
            damage: 14.0,
            accuracy: 0.08,
            fire_interval: 1.0,
            suppression: 0.008,
            armour: 0.0,
            radius: 0.4,
        },
        (Side::League, UnitKind::Breacher) => UnitStats {
            soldiers: 8,
            health: 110.0,
            speed: 4.2,
            sight: 65.0,
            range: 18.0,
            damage: 34.0,
            accuracy: 0.14,
            fire_interval: 1.1,
            suppression: 0.03,
            armour: 0.2,
            radius: 0.45,
        },
        (Side::League, UnitKind::Siege) => UnitStats {
            soldiers: 1,
            health: 450.0,
            speed: 2.0,
            sight: 60.0,
            range: 120.0,
            damage: 33.0,
            accuracy: 1.0,
            fire_interval: 7.0,
            suppression: 0.35,
            armour: 0.2,
            radius: 1.8,
        },
        (Side::League, UnitKind::Carrier) => UnitStats {
            soldiers: 1,
            health: 600.0,
            speed: 7.0,
            sight: 70.0,
            range: 34.0,
            damage: 14.0,
            accuracy: 0.1,
            fire_interval: 0.35,
            suppression: 0.012,
            armour: 0.25,
            radius: 2.0,
        },
        (Side::Synod, UnitKind::Support) => UnitStats {
            soldiers: 5,
            health: 90.0,
            speed: 4.0,
            sight: 70.0,
            range: 30.0,
            damage: 18.0,
            accuracy: 0.08,
            fire_interval: 1.0,
            suppression: 0.008,
            armour: 0.1,
            radius: 0.4,
        },
        (Side::Synod, UnitKind::Breacher) => UnitStats {
            soldiers: 6,
            health: 140.0,
            speed: 3.8,
            sight: 65.0,
            range: 20.0,
            damage: 46.0,
            accuracy: 0.14,
            fire_interval: 1.1,
            suppression: 0.03,
            armour: 0.35,
            radius: 0.45,
        },
        (Side::Synod, UnitKind::Siege) => UnitStats {
            soldiers: 1,
            health: 650.0,
            speed: 1.6,
            sight: 60.0,
            range: 130.0,
            damage: 40.0,
            accuracy: 1.0,
            fire_interval: 9.0,
            suppression: 0.35,
            armour: 0.3,
            radius: 1.8,
        },
        (Side::Synod, UnitKind::Carrier) => UnitStats {
            soldiers: 1,
            health: 800.0,
            speed: 6.0,
            sight: 70.0,
            range: 36.0,
            damage: 18.0,
            accuracy: 0.1,
            fire_interval: 0.35,
            suppression: 0.012,
            armour: 0.35,
            radius: 2.0,
        },
    }
}

/// What each side calls a kind of unit.
pub fn unit_name(side: Side, kind: UnitKind) -> &'static str {
    match (side, kind) {
        (Side::League, UnitKind::Line) => "Breakers",
        (Side::League, UnitKind::Skirmisher) => "Skimmers",
        (Side::League, UnitKind::Heavy) => "Anchors",
        (Side::League, UnitKind::Walker) => "Leasehold",
        (Side::Synod, UnitKind::Line) => "Levy",
        (Side::Synod, UnitKind::Skirmisher) => "Tinder",
        (Side::Synod, UnitKind::Heavy) => "Bellows",
        (Side::Synod, UnitKind::Walker) => "Votive",
        // Plain words until the writer names them.
        (_, UnitKind::Support) => "Support",
        (_, UnitKind::Breacher) => "Breachers",
        (_, UnitKind::Siege) => "Siege",
        (_, UnitKind::Carrier) => "Carrier",
    }
}

/// Name, usual command, aggression, caution, loyalty, cunning.
type Roster = [(&'static str, UnitKind, [f32; 4]); 8];

const LEAGUE: Roster = [
    ("Teya Slackwater", UnitKind::Line, [0.35, 0.80, 0.85, 0.55]),
    ("Dask Ninefathom", UnitKind::Line, [0.90, 0.20, 0.70, 0.40]),
    ("Ineth Varrow-Sule", UnitKind::Line, [0.50, 0.60, 0.90, 0.75]),
    ("Pell Ebbmark", UnitKind::Skirmisher, [0.60, 0.40, 0.30, 0.90]),
    ("Orsolo Maudrey", UnitKind::Heavy, [0.25, 0.75, 0.65, 0.45]),
    ("Brisa Neap", UnitKind::Line, [0.55, 0.50, 0.95, 0.30]),
    ("Hemmet Holdfast", UnitKind::Walker, [0.30, 0.70, 0.55, 0.70]),
    ("Tamsel Calloway-Ames", UnitKind::Skirmisher, [0.80, 0.15, 0.45, 0.25]),
];

const SYNOD: Roster = [
    ("Anselka Tuyere", UnitKind::Walker, [0.30, 0.80, 0.90, 0.50]),
    ("Hadrun Clinker", UnitKind::Line, [0.85, 0.30, 0.65, 0.35]),
    ("Osmer Marl-Ochre", UnitKind::Line, [0.45, 0.55, 0.95, 0.80]),
    ("Mirelle Swage", UnitKind::Walker, [0.70, 0.35, 0.50, 0.60]),
    ("Dov Fuller", UnitKind::Skirmisher, [0.55, 0.50, 0.25, 0.95]),
    ("Irsa Bloom", UnitKind::Line, [0.60, 0.40, 0.80, 0.40]),
    ("Bartolm Quench", UnitKind::Heavy, [0.20, 0.85, 0.55, 0.65]),
    ("Ketterin Aud-Marrow", UnitKind::Walker, [0.90, 0.10, 0.85, 0.30]),
];

fn roster(side: Side) -> &'static Roster {
    match side {
        Side::League => &LEAGUE,
        Side::Synod => &SYNOD,
    }
}

/// Every named officer of a side with the kind of unit they usually command.
pub fn officers(side: Side) -> Vec<(Officer, UnitKind)> {
    roster(side)
        .iter()
        .map(|&(name, kind, [aggression, caution, loyalty, cunning])| {
            (Officer { name: name.into(), traits: Traits { aggression, caution, loyalty, cunning } }, kind)
        })
        .collect()
}

/// A named officer.
pub fn officer(name: &str) -> Option<Officer> {
    [Side::League, Side::Synod].into_iter().flat_map(officers).map(|(o, _)| o).find(|o| o.name == name)
}

/// An officer with no leanings, for balance probes.
fn plain(name: &str) -> Officer {
    Officer { name: name.into(), traits: Traits { aggression: 0.5, caution: 0.5, loyalty: 0.5, cunning: 0.5 } }
}

fn low(x: f32, y: f32, radius: f32) -> Obstacle {
    Obstacle { pos: Pos::new(x, y), radius, tall: false }
}

fn tall(x: f32, y: f32, radius: f32) -> Obstacle {
    Obstacle { pos: Pos::new(x, y), radius, tall: true }
}

/// Names accepted by [`scenario`]. It also takes `field-<ground>-<league|synod|meet>-<2..6>`
/// for a campaign field with that attacker and that many squads a side, for example
/// `field-ocean-synod-4`.
pub const SCENARIOS: &[&str] = &[
    "first", "first-swapped", "mirror", "flank", "front", "cover", "specialists", "descent", "highwater",
];

pub fn scenario(name: &str) -> Option<BattleSetup> {
    Some(match name {
        "highwater" => highwater(),
        "descent" => descent(),
        "first" => depot(Side::League),
        "first-swapped" => depot(Side::Synod),
        "mirror" => mirror(),
        "flank" => flank_probe(true),
        "front" => flank_probe(false),
        "cover" => cover_probe(),
        "specialists" => specialists(),
        _ => return field_scenario(name),
    })
}

/// Saltern Nine: the League comes north across the salt pans for the fuel depot.
pub fn first_battle() -> BattleSetup {
    depot(Side::League)
}

/// The depot at Saltern Nine, drawn with the attacker coming from the south.
///
/// - The relay at (10, 40) is the defender's, behind a crescent of low walls open to the
///   north, east and west.
/// - The pump head at (-35, -15) is nobody's and close to the attacker.
/// - The gantry at (48, -2) is the defender's forward post, out on the east pan.
/// - Two of the three win on time, so the attacker has to cross open ground somewhere.
/// - A row of fuel tanks across the centre blocks the straight road and the view.
/// - West: brine stacks hide a slow way round to the relay's open side.
/// - East: flat pan, the short way, under the defender's guns.
///
/// League squads always start facing north, so with the Synod attacking the whole field
/// is turned half a circle.
fn depot(attacker: Side) -> BattleSetup {
    let defender = if attacker == Side::League { Side::Synod } else { Side::League };
    let turn = if attacker == Side::League { 1.0 } else { -1.0 };
    let at = |x: f32, y: f32| Pos::new(x, y) * turn;
    let relay = at(10.0, 40.0);
    let pump = at(-35.0, -15.0);
    // Move the whole post together: distance to the gun pit sets the difficulty.
    let gantry_y = -1.5;
    let gantry = at(48.0, gantry_y);

    use UnitKind::*;
    let attack: [(UnitKind, [&str; 2], Pos, Order); 6] = [
        (Skirmisher, ["Pell Ebbmark", "Dov Fuller"], at(-78.0, -86.0), Order::Harass(at(-22.0, 52.0))),
        (Line, ["Brisa Neap", "Irsa Bloom"], at(-40.0, -88.0), Order::Take(pump)),
        (Line, ["Dask Ninefathom", "Hadrun Clinker"], at(-12.0, -88.0), Order::Take(gantry)),
        (Line, ["Teya Slackwater", "Osmer Marl-Ochre"], at(14.0, -88.0), Order::Take(gantry)),
        (Heavy, ["Orsolo Maudrey", "Bartolm Quench"], at(34.0, -86.0), Order::Hold(at(28.0, -33.0))),
        (Walker, ["Hemmet Holdfast", "Anselka Tuyere"], at(58.0, -84.0), Order::Harass(gantry)),
    ];
    let defend: [(UnitKind, [&str; 2], Pos, Order); 5] = [
        (Line, ["Dask Ninefathom", "Hadrun Clinker"], at(10.0, 40.0), Order::Hold(relay)),
        (Line, ["Brisa Neap", "Irsa Bloom"], at(48.0, gantry_y + 2.0), Order::Hold(gantry)),
        (Skirmisher, ["Pell Ebbmark", "Dov Fuller"], at(-34.0, 50.0), Order::Harass(pump)),
        (Heavy, ["Orsolo Maudrey", "Bartolm Quench"], at(40.0, 52.0), Order::Hold(at(40.0, 52.0))),
        (Walker, ["Hemmet Holdfast", "Anselka Tuyere"], at(28.0, 22.0), Order::Hold(at(28.0, 22.0))),
    ];
    // Each post names its League officer, then its Synod one.
    let pick = |names: [&str; 2], side: Side| {
        let name = names[usize::from(side == Side::Synod)];
        officer(name).unwrap_or_else(|| plain(name))
    };
    let base = |side: Side| if side == Side::League { 0 } else { 100 };
    let mut squads = Vec::new();
    for (i, (kind, names, pos, order)) in attack.into_iter().enumerate() {
        squads.push(SquadSetup {
            id: SquadId(base(attacker) + i as u32),
            side: attacker,
            kind,
            stats: stats(attacker, kind),
            officer: pick(names, attacker),
            pos,
            order,
        });
    }
    for (i, (kind, names, pos, order)) in defend.into_iter().enumerate() {
        squads.push(SquadSetup {
            id: SquadId(base(defender) + i as u32),
            side: defender,
            kind,
            stats: stats(defender, kind),
            officer: pick(names, defender),
            pos,
            order,
        });
    }

    let mut obstacles = vec![
        // Relay crescent, open to the north.
        low(4.7, 36.3, 2.2),
        low(7.8, 33.9, 2.2),
        low(12.2, 33.9, 2.2),
        low(15.3, 36.3, 2.2),
        // Old picket by the stacks, empty today.
        low(-23.0, 30.5, 2.2),
        low(-17.5, 30.5, 2.2),
        // Gantry footings, facing south and west.
        low(45.0, gantry_y - 5.0, 2.2),
        low(50.0, gantry_y - 5.0, 2.2),
        low(42.5, gantry_y, 2.2),
        // Gun pit on the east side.
        low(37.5, 46.5, 2.2),
        low(42.5, 46.5, 2.2),
        // Pump head housings.
        low(-39.0, -9.5, 2.2),
        low(-31.0, -9.5, 2.2),
        low(-28.5, -15.0, 2.0),
        // Pan walls: stepping stones up the middle.
        low(-10.0, -45.0, 2.5),
        low(8.0, -40.0, 2.5),
        low(-2.0, -22.0, 2.5),
        low(16.0, -18.0, 2.5),
        low(28.0, -28.0, 2.5),
        // The east pan is nearly bare.
        low(72.0, 18.0, 2.5),
        low(40.0, -52.0, 2.5),
        // A dead hauler: the only thing on the pan taller than a soldier.
        tall(64.0, 14.0, 5.0),
        // Brine stacks in the west.
        tall(-62.0, -32.0, 4.0),
        tall(-76.0, -18.0, 5.0),
        tall(-58.0, -4.0, 4.0),
        tall(-82.0, 6.0, 4.0),
        tall(-66.0, 16.0, 5.0),
        tall(-54.0, 27.0, 3.5),
        tall(-80.0, 32.0, 4.0),
        tall(-64.0, 44.0, 4.0),
        tall(-46.0, 10.0, 3.5),
    ];
    // Fuel tanks across the centre.
    obstacles.extend((0..5).map(|i| tall(-28.0 + 8.0 * i as f32, 8.0, 4.0)));
    for o in &mut obstacles {
        o.pos = o.pos * turn;
    }

    BattleSetup {
        name: "Saltern Nine".into(),
        descent: false,
        operations: Operations::default(),
        terrain: Terrain { half_size: Pos::new(100.0, 110.0), obstacles },
        objectives: vec![
            Objective { pos: relay, radius: 12.0, owner: Some(defender) },
            Objective { pos: pump, radius: 12.0, owner: None },
            Objective { pos: gantry, radius: 12.0, owner: Some(defender) },
        ],
        squads,
        world: None,
        time_limit_seconds: 300,
    }
}

/// Two tidal arms feed a narrow lock. Each fleet sends a first wave down the
/// outside lanes, then lands relief on the shoulders of the breakwater.
pub fn descent() -> BattleSetup {
    use UnitKind::*;
    let west = Pos::new(-65.0, -6.0);
    let lock = Pos::default();
    let east = west * -1.0;
    let objectives = [west, lock, east].map(|pos| Objective { pos, radius: 13.0, owner: None }).to_vec();
    let arm = [
        // Piers split the approach into three lanes, leaving the shore open.
        tall(-95.0, -12.0, 5.0),
        tall(-35.0, -14.0, 5.0),
        tall(-35.0, -24.0, 5.0),
        tall(-29.0, -32.0, 4.0),
        tall(-22.0, -38.0, 4.0),
        tall(39.0, -51.0, 5.0),
        tall(49.0, -54.0, 5.0),
        tall(-90.0, -62.0, 6.0),
        // Revetments can be cleared by orbital fire.
        low(-72.0, -15.0, 2.4),
        low(-66.0, -15.0, 2.4),
        low(-57.0, -12.0, 2.4),
        low(59.0, -7.0, 2.4),
        low(65.0, -7.0, 2.4),
        low(73.0, -4.0, 2.4),
        low(-10.0, -8.0, 2.5),
        low(-5.0, -10.0, 2.5),
        low(7.0, -12.0, 2.5),
        low(14.0, -33.0, 2.8),
        low(20.0, -33.0, 2.8),
        low(-8.0, -47.0, 2.5),
        low(-57.0, -45.0, 2.5),
        low(-51.0, -45.0, 2.5),
        low(63.0, -36.0, 2.5),
    ];
    let obstacles = arm.into_iter().flat_map(|o| [o, Obstacle { pos: o.pos * -1.0, ..o }]).collect();
    let mut squads = Vec::new();
    for (side, base, turn, leaders) in
        [(Side::League, 0, 1.0, [3, 1, 4, 0, 6, 5, 2, 7]), (Side::Synod, 100, -1.0, [4, 1, 6, 2, 0, 5, 7, 3])]
    {
        let roster = officers(side);
        let at = |x, y| Pos::new(x, y) * turn;
        let slots = [
            (Skirmisher, at(-81.0, -81.0), Order::Take(west * turn)),
            // The League concentrates on the lock; the Synod pushes down the shore.
            (Line, at(-52.0, -88.0), Order::Take(if side == Side::League { lock } else { east })),
            (Heavy, at(-15.0, -86.0), Order::Hold(at(-3.0, -34.0))),
            (Line, at(4.0, -78.0), Order::Take(lock)),
            (Walker, at(57.0, -89.0), Order::Harass(east * turn)),
            (Support, at(87.0, -84.0), Order::Take(east * turn)),
            (Line, at(-76.0, -38.0), Order::Take(lock)),
            (Breacher, at(76.0, -38.0), Order::Take(east * turn)),
        ];
        for (i, (kind, pos, order)) in slots.into_iter().enumerate() {
            let officer = roster[leaders[i]].0.clone();
            let id = SquadId(base + i as u32);
            let equipment = crate::descent::loadout(id, stats(side, kind));
            squads.push(SquadSetup {
                id,
                side,
                kind,
                pos,
                order,
                officer,
                stats: equipment,
            });
        }
    }
    BattleSetup {
        name: "Breakwater".into(),
        descent: true,
        operations: Operations::default(),
        world: None,
        time_limit_seconds: 360,
        terrain: Terrain { half_size: Pos::new(120.0, 120.0), obstacles },
        objectives,
        squads,
    }
}

/// A tidal barrier with three ways across: the central Sluice Gate and the West
/// and East Spillways. Engines enter on the broad lanes, infantry use the
/// revetments, and long-range guns can open new approaches through the pump sheds.
pub fn highwater() -> BattleSetup {
    use UnitKind::*;

    let west = Pos::new(-76.0, -9.0);
    let gate = Pos::default();
    let east = west * -1.0;
    let objectives = [(west, 15.0), (gate, 17.0), (east, 15.0)]
        .into_iter()
        .map(|(pos, radius)| Objective { pos, radius, owner: None })
        .collect();

    let pump_sheds = [tall(-40.0, -19.0, 5.0), tall(-52.0, -29.0, 5.0), tall(41.0, -54.0, 5.5)];
    let shore = [
        // Bedrock piers and abutments don't give way to gunfire.
        tall(-47.0, -4.0, 7.0),
        tall(-53.0, 9.0, 6.5),
        tall(-109.0, -3.0, 8.0),
        tall(-113.0, -18.0, 7.0),
        tall(105.0, -53.0, 7.0),
        // Broken revetments make small infantry strongpoints, with room to pass.
        low(-88.0, -13.0, 3.2),
        low(-83.0, -17.0, 2.8),
        low(-65.0, -21.0, 3.2),
        low(-62.0, 2.0, 2.8),
        low(-16.0, -19.0, 3.0),
        low(-10.0, -13.0, 2.8),
        low(6.0, -11.0, 2.8),
        low(15.0, -16.0, 2.8),
        low(28.0, -35.0, 3.0),
        low(34.0, -29.0, 3.0),
        low(62.0, -35.0, 3.2),
        low(68.0, -36.0, 3.0),
        low(93.0, -29.0, 3.2),
        low(-78.0, -42.0, 2.8),
        low(-23.0, -59.0, 3.1),
    ];
    let obstacles = pump_sheds
        .into_iter()
        .chain(shore)
        .flat_map(|o| [o, Obstacle { pos: o.pos * -1.0, ..o }])
        .collect();

    let deployments = [
        [
            "Pell Ebbmark", "Orsolo Maudrey", "Dask Ninefathom", "Hemmet Holdfast", "Brisa Neap", "Nessa Ferrule",
            "Ilwen Salt", "Vey Sedge", "Corin Rill", "Iona Chart", "Teya Slackwater", "Sévrin Sound",
        ],
        [
            "Dov Fuller", "Bartolm Quench", "Hadrun Clinker", "Anselka Tuyere", "Osmer Marl-Ochre", "Varda Cullet",
            "Mirelle Swage", "Kett Vitrain", "Anka Trunnion", "Ersel Sinter", "Irsa Bloom", "Tovin Cresset",
        ],
    ];
    let mut squads = Vec::with_capacity(24);
    let mut arrivals = Vec::with_capacity(12);
    for (side, base, turn, names) in
        [(Side::League, 0, 1.0, deployments[0]), (Side::Synod, 100, -1.0, deployments[1])]
    {
        let at = |x, y| Pos::new(x, y) * turn;
        let slots = [
            // Opening line: scouts on the shore, heavy weapons in the middle.
            (0, Skirmisher, at(-93.0, -72.0), Order::Take(west * turn)),
            (0, Heavy, at(-49.0, -76.0), Order::Hold(at(-25.0, -25.0))),
            (0, Line, at(-14.0, -74.0), Order::Take(gate)),
            (0, Walker, at(21.0, -82.0), Order::Take(gate)),
            (0, Line, at(63.0, -68.0), Order::Take(east * turn)),
            (0, Siege, at(84.0, -87.0), Order::Hold(at(78.0, -72.0))),
            // Breakthrough wave: land a tank clear of the main line and send the
            // carrier and its breach team in from the shoulder of the gate.
            (40, Walker, at(-98.0, -47.0), Order::Take(west * turn)),
            (40, Breacher, at(16.0, -57.0), Order::Take(gate)),
            (40, Carrier, at(7.0, -57.0), Order::Take(gate)),
            // Relief wave: cover the flank the first gun couldn't reach.
            (85, Siege, at(-102.0, -68.0), Order::Hold(at(-95.0, -62.0))),
            (85, Line, at(90.0, -54.0), Order::Take(east * turn)),
            (85, Support, at(51.0, -58.0), Order::Take(east * turn)),
        ];
        for (i, (time, kind, pos, order)) in slots.into_iter().enumerate() {
            let id = SquadId(base + i as u32);
            let officer = officer(names[i]).unwrap_or_else(|| plain(names[i]));
            if time > 0 {
                arrivals.push((id, time * TICKS_PER_SECOND));
            }
            let mut stats = stats(side, kind);
            // The League brought heavy shells for the pump sheds in this exercise.
            if side == Side::League && kind == Siege {
                stats.damage = 48.0;
            }
            squads.push(SquadSetup { id, side, kind, pos, order, officer, stats });
        }
    }

    BattleSetup {
        name: "Highwater".into(),
        descent: false,
        operations: Operations {
            highwater: true,
            arrivals,
            structures: (0..2 * pump_sheds.len()).collect(),
            ..Operations::default()
        },
        terrain: Terrain { half_size: Pos::new(140.0, 128.0), obstacles },
        objectives,
        squads,
        world: None,
        time_limit_seconds: 300,
    }
}

#[test]
fn highwater_deployments_clear_the_works() {
    let setup = highwater();
    let operations = &setup.operations;
    assert!(operations.highwater);
    assert_eq!(setup.objectives.len(), 3);
    assert_eq!(setup.objectives[1].pos, Pos::default());
    assert_eq!(setup.objectives[0].pos, setup.objectives[2].pos * -1.0);
    for &index in &operations.structures {
        assert!(setup.terrain.obstacles[index].tall);
    }
    let mut ids = std::collections::BTreeSet::new();
    for side in [Side::League, Side::Synod] {
        let mut waves = [0; 3];
        let mut tanks = [0; 3];
        let mut guns = [0; 3];
        for squad in setup.squads.iter().filter(|s| s.side == side) {
            assert!(ids.insert(squad.id.0), "duplicate squad ID: {:?}", squad.id);
            let tick = operations.arrivals.iter().find(|(id, _)| *id == squad.id).map_or(0, |(_, tick)| *tick);
            let wave = [0, 40, 85].iter().position(|seconds| seconds * TICKS_PER_SECOND == tick).unwrap();
            waves[wave] += 1;
            tanks[wave] += usize::from(squad.kind == UnitKind::Walker);
            guns[wave] += usize::from(squad.kind == UnitKind::Siege);
            assert!(squad.pos.x.abs() < setup.terrain.half_size.x && squad.pos.y.abs() < setup.terrain.half_size.y);
            for obstacle in &setup.terrain.obstacles {
                assert!(squad.pos.distance(obstacle.pos) > obstacle.radius + squad.stats.radius);
            }
        }
        assert_eq!(waves, [6, 3, 3]);
        assert_eq!(tanks, [1, 1, 0]);
        assert_eq!(guns, [1, 0, 1]);
    }
    assert_eq!(operations.arrivals.len(), 12);
}

/// Same army, same orders and a field that looks the same from both ends. Officers have
/// no leanings, so only the two sides' numbers differ.
fn mirror() -> BattleSetup {
    use UnitKind::*;
    let slots = [
        (Skirmisher, Pos::new(-66.0, -84.0), Order::Harass(Pos::default())),
        (Line, Pos::new(-36.0, -86.0), Order::Take(Pos::default())),
        (Line, Pos::new(-10.0, -86.0), Order::Take(Pos::default())),
        (Line, Pos::new(16.0, -86.0), Order::Take(Pos::default())),
        (Heavy, Pos::new(40.0, -84.0), Order::Hold(Pos::new(30.0, -40.0))),
        (Walker, Pos::new(64.0, -84.0), Order::Harass(Pos::default())),
    ];
    let mut squads = Vec::new();
    for (side, turn, base) in [(Side::League, 1.0, 0), (Side::Synod, -1.0, 100)] {
        for (i, (kind, pos, order)) in slots.into_iter().enumerate() {
            let order = match order {
                Order::Take(p) => Order::Take(p * turn),
                Order::Hold(p) => Order::Hold(p * turn),
                Order::Harass(p) => Order::Harass(p * turn),
                Order::FallBack(p) => Order::FallBack(p * turn),
            };
            squads.push(SquadSetup {
                id: SquadId(base + i as u32),
                side,
                kind,
                stats: stats(side, kind),
                officer: plain(&format!("{} {}", unit_name(side, kind), i + 1)),
                pos: pos * turn,
                order,
            });
        }
    }
    let half = [
        low(-8.0, -12.0, 2.5),
        low(10.0, -16.0, 2.5),
        low(-30.0, -30.0, 2.5),
        low(30.0, -34.0, 2.5),
        low(-4.0, -48.0, 2.5),
        low(52.0, -20.0, 2.5),
        tall(-48.0, -8.0, 4.5),
        tall(-62.0, -40.0, 4.0),
        tall(26.0, -6.0, 3.5),
    ];
    let obstacles = half.into_iter().flat_map(|o| [o, Obstacle { pos: o.pos * -1.0, ..o }]).collect();
    BattleSetup {
        name: "Mirror".into(),
        descent: false,
        operations: Operations::default(),
        terrain: Terrain { half_size: Pos::new(100.0, 110.0), obstacles },
        objectives: vec![Objective { pos: Pos::default(), radius: 12.0, owner: None }],
        squads,
        world: None,
        time_limit_seconds: 420,
    }
}

/// League line stats on both sides so that only position differs.
fn probe_squad(id: u32, side: Side, pos: Pos) -> SquadSetup {
    SquadSetup {
        id: SquadId(id),
        side,
        kind: UnitKind::Line,
        stats: stats(Side::League, UnitKind::Line),
        officer: plain(&format!("Probe {id}")),
        pos,
        order: Order::Hold(pos),
    }
}

fn probe(name: &str, squads: Vec<SquadSetup>, obstacles: Vec<Obstacle>) -> BattleSetup {
    BattleSetup {
        name: name.into(),
        descent: false,
        operations: Operations::default(),
        terrain: Terrain { half_size: Pos::new(80.0, 80.0), obstacles },
        objectives: Vec::new(),
        squads,
        world: None,
        time_limit_seconds: 240,
    }
}

/// Two against two on bare ground, all with the same numbers and orders to hold. In
/// "front", the control, the pairs face each other. In "flank" one League squad faces both
/// Synod squads and the other stands on their east side, so the League pays for the flank
/// by leaving one squad outnumbered. Compare routs, losses and wins between the two.
fn flank_probe(flank: bool) -> BattleSetup {
    let league = if flank { [Pos::new(0.0, -13.0), Pos::new(38.0, 17.0)] } else { [Pos::new(-6.0, -13.0), Pos::new(6.0, -13.0)] };
    let squads = vec![
        probe_squad(0, Side::League, league[0]),
        probe_squad(1, Side::League, league[1]),
        probe_squad(100, Side::Synod, Pos::new(-6.0, 17.0)),
        probe_squad(101, Side::Synod, Pos::new(6.0, 17.0)),
    ];
    probe(if flank { "Flank probe" } else { "Front probe" }, squads, Vec::new())
}

/// One against one at 34 m. The League squad stands behind low walls.
fn cover_probe() -> BattleSetup {
    let squads = vec![probe_squad(0, Side::League, Pos::new(0.0, -17.0)), probe_squad(100, Side::Synod, Pos::new(0.0, 17.0))];
    let walls = vec![low(-3.3, -11.0, 2.2), low(1.1, -11.0, 2.2), low(5.5, -11.0, 2.2)];
    probe("Cover probe", squads, walls)
}

// ---------------------------------------------------------------------------------------
// Campaign fields
// ---------------------------------------------------------------------------------------

/// The kind of world a battle is fought on. Each has its own field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground {
    Ocean,
    Furnace,
    Colony,
    Mine,
    Relay,
    Ruin,
}

pub const GROUNDS: [Ground; 6] =
    [Ground::Ocean, Ground::Furnace, Ground::Colony, Ground::Mine, Ground::Relay, Ground::Ruin];

/// A place to fight and where everyone starts. Build the squads with [`Field::posts`].
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub terrain: Terrain,
    pub objectives: Vec<Objective>,
    pub time_limit_seconds: u32,
    attacker: Option<Side>,
    plan: Plan,
    /// Multiplies x, then y, to go from the drawing to the field.
    turn: (f32, f32),
}

/// Drawn with the attacker coming from the south.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    /// The defender's rear objective.
    deep: Pos,
    /// The defender's forward objective, where most battles are decided.
    forward: Pos,
    /// Nobody's at the start, and nearer the attacker.
    free: Pos,
    /// The defender's heavy weapons.
    pit: Pos,
    /// The defender's walker.
    walker: Pos,
    /// The attacker's heavy weapons.
    overwatch: Pos,
    /// Walls round each defended post: 3 face the attacker, 5 also cover the sides.
    walls: u32,
}

const FIELD_HALF: Pos = Pos::new(100.0, 110.0);
const START: f32 = 86.0;

fn row(out: &mut Vec<Obstacle>, from: Pos, step: Pos, count: u32, radius: f32, is_tall: bool) {
    out.extend((0..count).map(|i| Obstacle { pos: from + step * i as f32, radius, tall: is_tall }));
}

/// The plan and the scenery of each ground. `forward` moves north, towards the defender's
/// guns, to make the attack harder; that is the balance dial and it differs by attacker.
fn layout(ground: Ground, attacker: Side) -> (&'static str, Plan, Vec<Obstacle>) {
    let mut o = Vec::new();
    let (name, forward, free) = match ground {
        // Sluice towers cut the view into short pieces. Good ground for numbers.
        Ground::Ocean => {
            for (x, y) in [
                (-62.0, 18.0), (-34.0, 24.0), (-8.0, 14.0), (52.0, 30.0), (70.0, 4.0),
                (8.0, -30.0), (-20.0, -44.0), (48.0, -40.0), (-70.0, -38.0), (60.0, -18.0),
            ] {
                o.push(tall(x, y, 4.0));
            }
            row(&mut o, Pos::new(-80.0, -6.0), Pos::new(9.0, 0.0), 6, 2.2, false);
            o.extend([low(20.0, -22.0, 2.5), low(40.0, -16.0, 2.5), low(-5.0, -12.0, 2.5)]);
            let forward = Pos::new(28.0, 6.0);
            ("Tide gate", forward, Pos::new(-38.0, -22.0))
        }
        // Stacks in ranks with long open avenues between them. Good ground for guns.
        Ground::Furnace => {
            for x in [-60.0, -20.0, 20.0, 60.0] {
                o.extend([tall(x, -30.0, 5.0), tall(x, 20.0, 5.0)]);
            }
            for (x, y) in [(0.0, -40.0), (-40.0, -50.0), (40.0, -52.0), (-40.0, -5.0), (40.0, -8.0), (0.0, -14.0)] {
                o.push(low(x, y, 3.0));
            }
            let forward = Pos::new(-30.0, 4.0);
            ("Slag terraces", forward, Pos::new(40.0, -24.0))
        }
        // Blocks and streets.
        Ground::Colony => {
            for (x, y) in [(-50.0, -35.0), (0.0, -38.0), (50.0, -35.0), (-65.0, 5.0), (-25.0, 22.0), (60.0, 22.0), (-45.0, 48.0)] {
                o.push(tall(x, y, 7.0));
            }
            for (x, y) in [(-25.0, -30.0), (25.0, -30.0), (-10.0, -10.0), (35.0, -12.0), (-45.0, -12.0), (10.0, 22.0)] {
                o.push(low(x, y, 2.5));
            }
            let forward = Pos::new(-18.0, 2.0);
            ("Market grid", forward, Pos::new(30.0, -24.0))
        }
        // A bare pit with spoil heaps round the rim.
        Ground::Mine => {
            o.extend([tall(-70.0, 0.0, 5.0), tall(72.0, -10.0, 5.0)]);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0 + 0.4;
                o.push(low(a.cos() * 36.0, a.sin() * 30.0 - 10.0, 3.0));
            }
            o.extend([low(-20.0, -55.0, 3.0), low(25.0, -58.0, 3.0)]);
            let forward = Pos::new(0.0, 2.0);
            ("Open cut", forward, Pos::new(-45.0, -20.0))
        }
        // Thin masts and their anchor blocks on open ground.
        Ground::Relay => {
            for x in [-60.0, -30.0, 0.0, 30.0, 60.0] {
                for y in [-38.0, 12.0] {
                    o.extend([tall(x, y, 2.0), low(x + 6.0, y - 5.0, 2.0)]);
                }
            }
            let forward = Pos::new(22.0, 4.0);
            ("Mast field", forward, Pos::new(-30.0, -24.0))
        }
        // Rubble everywhere: cover for everyone, a clear shot for nobody.
        Ground::Ruin => {
            for i in 0..6 {
                for j in 0..5 {
                    let shift = if j % 2 == 0 { 0.0 } else { 11.0 };
                    o.push(low(-62.0 + 24.0 * i as f32 + shift, -58.0 + 18.0 * j as f32, 2.5));
                }
            }
            o.extend([tall(-50.0, -28.0, 3.5), tall(10.0, -20.0, 3.5), tall(55.0, 5.0, 3.5), tall(-30.0, 20.0, 3.5)]);
            let forward = Pos::new(-25.0, 6.0);
            ("Old works", forward, Pos::new(25.0, -22.0))
        }
    };
    // The defender's guns stand behind the forward post, on the side towards the centre.
    let inward = if forward.x > 0.0 { -1.0 } else { 1.0 };
    // The rear objective is close enough to shoot across to the forward one.
    let (ease, reach) = dials(ground, attacker);
    let deep = forward + Pos::new(26.0 * inward, 24.0 + 20.0 * ease);
    let pit = forward + Pos::new(4.0 * inward, 22.0);
    let walker = forward + Pos::new(-14.0 * inward, 16.0);
    let overwatch = forward + Pos::new(14.0 * inward, -reach);
    // League defenders dig in on three sides. They need it against a walker.
    let walls = if attacker == Side::Synod { 5 } else { 3 };
    (name, Plan { deep, forward, free, pit, walker, overwatch, walls }, o)
}

/// The two balance dials for a ground and an attacker.
///
/// `ease`, from -1 (hard to attack) to 1, moves the rear objective away from the forward
/// one so that the two posts cover each other less. At 0 they are 35 m apart; at 1 they
/// are out of rifle range.
///
/// `reach` is how far the attacker's heavy weapons set up from the forward post, and it
/// is the dial for Synod attacks, which `ease` hardly moves. Synod guns get no cover.
/// Nearer is worse for the attacker, because the defender can shoot back; past about
/// 54 m the guns stop reaching the posts and the attack stalls.
fn dials(ground: Ground, attacker: Side) -> (f32, f32) {
    if attacker == Side::League {
        let ease = match ground {
            Ground::Ocean => 0.0,
            Ground::Furnace => 0.0,
            Ground::Colony => -0.2,
            Ground::Mine => -0.4,
            Ground::Relay => -0.1,
            Ground::Ruin => -0.6,
        };
        (ease, 38.0)
    } else {
        let reach = match ground {
            Ground::Ocean => 34.0,
            Ground::Furnace => 38.0,
            Ground::Colony => 40.0,
            Ground::Mine => 42.0,
            Ground::Relay => 38.0,
            Ground::Ruin => 42.0,
        };
        (-1.0, reach)
    }
}

/// Low walls on the attacker's side of a post.
fn works(out: &mut Vec<Obstacle>, post: Pos, count: u32) {
    let radius = 6.5;
    for i in 0..count {
        let a = (270.0 + (i as f32 - (count as f32 - 1.0) / 2.0) * 38.0).to_radians();
        out.push(Obstacle { pos: post + Pos::new(a.cos(), a.sin()) * radius, radius: 2.2, tall: false });
    }
}

/// The field for a battle on `ground`.
///
/// With an attacker, the other side defends two objectives from prepared posts and a third
/// lies free near the attacker. With `None` the fleets met on a lane: `ground` is ignored
/// and both sides race for three free objectives at a waystation.
///
/// The League always starts in the south. The same arguments always give the same field;
/// the seed mirrors it left to right and moves a few rocks.
pub fn field(ground: Ground, attacker: Option<Side>, seed: u64) -> Field {
    let mut rng = crate::rng::Rng::new(seed ^ 0x51A7_E44F);
    let flip = if rng.chance(0.5) { -1.0 } else { 1.0 };
    let Some(side) = attacker else {
        return waystation(flip, &mut rng);
    };
    let defender = if side == Side::League { Side::Synod } else { Side::League };
    let (name, plan, scenery) = layout(ground, side);
    let mut obstacles = Vec::new();
    works(&mut obstacles, plan.deep, plan.walls);
    works(&mut obstacles, plan.forward + Pos::new(0.0, 2.0), plan.walls);
    works(&mut obstacles, plan.pit, 2);
    works(&mut obstacles, plan.forward + Pos::new(if plan.forward.x > 0.0 { -17.0 } else { 17.0 }, 5.0), 2);
    if side == Side::League {
        obstacles.push(Obstacle { pos: plan.overwatch + Pos::new(0.0, 5.5), radius: 2.5, tall: false });
    }
    obstacles.extend([
        Obstacle { pos: plan.free + Pos::new(-4.0, 5.5), radius: 2.2, tall: false },
        Obstacle { pos: plan.free + Pos::new(4.0, 5.5), radius: 2.2, tall: false },
    ]);
    let posts = [plan.deep, plan.forward, plan.free, plan.pit, plan.walker, plan.overwatch];
    let fits = |made: &[Obstacle], o: &Obstacle| {
        posts.iter().all(|p| p.distance(o.pos) > o.radius + if o.tall { 10.0 } else { 9.0 })
            && made.iter().all(|m| m.pos.distance(o.pos) > m.radius + o.radius + 1.5)
    };
    for o in scenery {
        if fits(&obstacles, &o) {
            obstacles.push(o);
        }
    }
    // A few loose rocks on the approach.
    for _ in 0..3 {
        let o = low(rng.unit() * 140.0 - 70.0, -62.0 + rng.unit() * 26.0, 2.5);
        if fits(&obstacles, &o) {
            obstacles.push(o);
        }
    }
    let turn = (flip * if side == Side::League { 1.0 } else { -1.0 }, if side == Side::League { 1.0 } else { -1.0 });
    let at = |p: Pos| Pos::new(p.x * turn.0, p.y * turn.1);
    for o in &mut obstacles {
        o.pos = at(o.pos);
    }
    Field {
        name,
        terrain: Terrain { half_size: FIELD_HALF, obstacles },
        objectives: vec![
            Objective { pos: at(plan.deep), radius: 12.0, owner: Some(defender) },
            Objective { pos: at(plan.forward), radius: 12.0, owner: Some(defender) },
            Objective { pos: at(plan.free), radius: 12.0, owner: None },
        ],
        time_limit_seconds: 300,
        attacker,
        plan,
        turn,
    }
}

/// A persistent world's obstacle indices must survive a change of attacker.
/// Use the same drawing and rotate the entire site, including deployment.
pub fn world_field(ground: Ground, attacker: Side, seed: u64) -> Field {
    let mut site = field(ground, Some(Side::League), seed);
    if attacker == Side::Synod {
        site.attacker = Some(attacker);
        site.turn = (-site.turn.0, -site.turn.1);
        for obstacle in &mut site.terrain.obstacles {
            obstacle.pos = obstacle.pos * -1.0;
        }
        for objective in &mut site.objectives {
            objective.pos = objective.pos * -1.0;
            objective.owner = objective.owner.map(|_| Side::League);
        }
    }
    site
}

const WAYSTATION_LEAN: f32 = -3.0;

/// Three free objectives in a row and the same ground from both ends.
fn waystation(flip: f32, rng: &mut crate::rng::Rng) -> Field {
    let mut half = vec![
        low(-45.0, -8.0, 2.2),
        low(-6.0, -8.0, 2.2),
        low(6.0, -8.0, 2.2),
        low(45.0, -8.0, 2.2),
        low(-22.0, -30.0, 2.5),
        low(24.0, -34.0, 2.5),
        low(-60.0, -40.0, 2.5),
        low(30.0, -44.0, 2.5),
        tall(-22.0, -6.0, 4.0),
        tall(66.0, -26.0, 4.5),
        tall(-78.0, -22.0, 4.0),
    ];
    for _ in 0..2 {
        half.push(low(rng.unit() * 140.0 - 70.0, -64.0 + rng.unit() * 14.0, 2.5));
    }
    let obstacles = half
        .into_iter()
        .flat_map(|o| [o, Obstacle { pos: o.pos * -1.0, ..o }])
        .map(|o| Obstacle { pos: Pos::new(o.pos.x * flip, o.pos.y), ..o })
        .collect();
    let centre = Pos::default();
    Field {
        name: "Waystation",
        terrain: Terrain { half_size: FIELD_HALF, obstacles },
        // The row lies a little nearer the League, which is the weaker side in a race.
        objectives: [-45.0, 0.0, 45.0].map(|x| Objective { pos: Pos::new(x, WAYSTATION_LEAN), radius: 12.0, owner: None }).to_vec(),
        time_limit_seconds: 300,
        attacker: None,
        plan: Plan { deep: centre, forward: centre, free: centre, pit: centre, walker: centre, overwatch: Pos::new(20.0, -40.0), walls: 0 },
        turn: (flip, 1.0),
    }
}

impl Field {
    /// Campaign detachments can repeat a role enough to overrun its prepared spots.
    /// Keep the authored posts where they fit and relocate only those that do not.
    pub fn safe_posts(&self, side: Side, kinds: &[UnitKind]) -> Vec<(Pos, Order)> {
        let mut occupied: Vec<(Pos, f32)> = Vec::with_capacity(kinds.len());
        let half = self.terrain.half_size;
        let end = if side == Side::League { -1.0 } else { 1.0 };
        let across = if self.attacker.is_none() { -end * self.turn.0 } else { self.turn.0 };
        self.posts(side, kinds)
            .into_iter()
            .zip(kinds)
            .map(|((post, order), &kind)| {
                let hull = stats(side, kind).radius;
                let room = match kind {
                    UnitKind::Heavy => 7.0,
                    kind if kind.is_vehicle() => hull + 0.5,
                    _ => 5.0,
                };
                let limit = half - Pos::new(room, room);
                let origin = Pos::new(post.x.clamp(-limit.x, limit.x), (end * post.y).clamp(hull, limit.y) * end);
                let fits = |p: Pos| {
                    p.x.abs() <= limit.x && (hull..=limit.y).contains(&(p.y * end))
                        && self.terrain.obstacles.iter().all(|o| {
                            o.radius <= 0.0 || (!o.tall && kind == UnitKind::Walker)
                                || p.distance(o.pos) >= o.radius + hull + 0.25
                        })
                        && occupied.iter().all(|&(other, clearance)| p.distance(other) >= room + clearance)
                };
                let pos = if fits(origin) {
                    origin
                } else {
                    // Search progressively farther from the post, preserving the
                    // assigned flank whenever there is room on this side of the field.
                    let steps = half.x.max(half.y).ceil() as i32;
                    (1..=steps)
                        .find_map(|r| {
                            (-r..=r)
                                .flat_map(|x| (-r..=r).map(move |y| (x, y)))
                                .filter(|&(x, y)| x.abs().max(y.abs()) == r)
                                .map(|(x, y)| origin + Pos::new(x as f32 * 2.0 * across, y as f32 * 2.0 * end))
                                .filter(|&p| fits(p))
                                .min_by(|a, b| a.distance(origin).total_cmp(&b.distance(origin)))
                        })
                        .unwrap_or(origin)
                };
                occupied.push((pos, room));
                let order = if order == Order::Hold(post) {
                    Order::Hold(pos)
                } else {
                    turned(order, &|p| Pos::new(p.x.clamp(-half.x, half.x), p.y.clamp(-half.y, half.y)))
                };
                (pos, order)
            })
            .collect()
    }

    /// Where each squad of `side` starts and what it is told, in the order of `kinds`.
    /// Meant for up to six squads; more still get a place.
    pub fn posts(&self, side: Side, kinds: &[UnitKind]) -> Vec<(Pos, Order)> {
        let at = |p: Pos| Pos::new(p.x * self.turn.0, p.y * self.turn.1);
        // With no line squad, the first other infantry does a line squad's job.
        let stand_in = if kinds.contains(&UnitKind::Line) {
            None
        } else {
            kinds.iter().position(|&k| !k.is_vehicle())
        };
        let job = |i: usize| match kinds[i] {
            _ if stand_in == Some(i) => UnitKind::Line,
            UnitKind::Breacher => UnitKind::Line,
            UnitKind::Support if self.attacker != Some(side) => UnitKind::Heavy,
            UnitKind::Siege => UnitKind::Heavy,
            UnitKind::Carrier if self.attacker.is_some_and(|s| s != side) => UnitKind::Skirmisher,
            kind => kind,
        };
        let mut seen = [0usize; UnitKind::ALL.len()];
        let mut count = |kind: UnitKind| {
            let slot = &mut seen[kind as usize];
            *slot += 1;
            *slot - 1
        };
        let plan = self.plan;

        let Some(attacker) = self.attacker else {
            // Both ends do the same thing. The Synod's is the League's turned half a circle.
            let end = if side == Side::League { 1.0 } else { -1.0 };
            let place = |p: Pos| Pos::new(p.x * self.turn.0 * end, p.y * end);
            // `place` turns the Synod's plan round, so its marks are written turned too.
            let lean = WAYSTATION_LEAN * end;
            let marks = [Pos::new(0.0, lean), Pos::new(-45.0, lean), Pos::new(45.0, lean)];
            let goals: Vec<Order> = (0..kinds.len())
                .map(|i| match job(i) {
                    UnitKind::Line => Order::Take(marks[count(UnitKind::Line) % 3]),
                    UnitKind::Skirmisher => Order::Harass(marks[2 - count(UnitKind::Skirmisher) % 2]),
                    UnitKind::Heavy => Order::Hold(plan.overwatch + Pos::new(-40.0, 0.0) * count(UnitKind::Heavy) as f32),
                    UnitKind::Walker | UnitKind::Carrier => Order::Harass(marks[0]),
                    _ => unreachable!("unexpected meeting role"),
                })
                .collect();
            return line_up(&goals, kinds).into_iter().map(|(start, order)| (place(start), turned(order, &place))).collect();
        };

        if side == attacker {
            let scout_takes_free = (0..kinds.len()).any(|i| job(i) == UnitKind::Skirmisher);
            let goals: Vec<Order> = (0..kinds.len())
                .map(|i| match job(i) {
                    // Keep the third line squad in the assault if scouts can take the free post.
                    UnitKind::Line => match count(UnitKind::Line) {
                        2 if !scout_takes_free => Order::Take(plan.free),
                        _ => Order::Take(plan.forward),
                    },
                    UnitKind::Skirmisher => match count(UnitKind::Skirmisher) {
                        0 => Order::Take(plan.free),
                        _ => Order::Harass(plan.deep),
                    },
                    // Follow patients into the rear of the capture circle without taking a gun post.
                    UnitKind::Support => Order::Take(plan.forward + Pos::new(0.0, -9.0)),
                    UnitKind::Heavy => Order::Hold(plan.overwatch + Pos::new(16.0, 0.0) * count(UnitKind::Heavy) as f32),
                    UnitKind::Walker | UnitKind::Carrier => Order::Harass(plan.forward),
                    _ => unreachable!("unexpected assault role"),
                })
                .collect();
            let mut formation = line_up(&goals, kinds);
            // In a full assault the lighter League walker screens the infantry,
            // rather than skirting the objective and leaving them to cross alone.
            if side == Side::League && kinds.len() >= 6 && kinds.contains(&UnitKind::Line) {
                for ((pos, order), kind) in formation.iter_mut().zip(kinds) {
                    if *kind == UnitKind::Walker {
                        pos.y += 6.0;
                        *order = Order::Take(plan.forward);
                    }
                }
            }
            return formation.into_iter().map(|(start, order)| (at(start), turned(order, &at))).collect();
        }

        (0..kinds.len())
            .map(|i| {
                let (pos, order) = match job(i) {
                    UnitKind::Line => match count(UnitKind::Line) {
                        0 => (plan.forward + Pos::new(0.0, 2.0), Order::Hold(plan.forward)),
                        // A League garrison of two cannot outshoot the attack from its
                        // walls, so its second squad goes out for the free objective.
                        1 if kinds.len() <= 2 && side == Side::League => (plan.deep, Order::Take(plan.free)),
                        1 => (plan.deep, Order::Hold(plan.deep)),
                        2 => {
                            let p = plan.forward + Pos::new(if plan.forward.x > 0.0 { -17.0 } else { 17.0 }, 5.0);
                            (p, Order::Hold(p))
                        }
                        n => {
                            let p = plan.deep + Pos::new(16.0 * (n as f32 - 2.0), -14.0);
                            (p, Order::Hold(p))
                        }
                    },
                    UnitKind::Skirmisher => {
                        let n = count(UnitKind::Skirmisher) as f32;
                        (plan.walker + Pos::new(-14.0 - 12.0 * n, 6.0), Order::Harass(plan.forward))
                    }
                    UnitKind::Heavy => {
                        let p = plan.pit + Pos::new(-18.0, 0.0) * count(UnitKind::Heavy) as f32;
                        (p, Order::Hold(p))
                    }
                    UnitKind::Walker => {
                        let p = plan.walker + Pos::new(18.0, 0.0) * count(UnitKind::Walker) as f32;
                        (p, Order::Hold(p))
                    }
                    _ => unreachable!("job() only gives the four older kinds"),
                };
                (at(pos), turned(order, &at))
            })
            .collect()
    }
}

#[test]
fn safe_campaign_posts_handle_six_of_any_role() {
    use UnitKind::*;

    let mixes = UnitKind::ALL.map(|kind| [kind; 6]).into_iter().chain([
        [Line, Carrier, Line, Carrier, Breacher, Carrier],
        [Line, Skirmisher, Carrier, Siege, Support, Heavy],
        [Line, Line, Line, Skirmisher, Heavy, Walker],
        [Walker, Walker, Heavy, Heavy, Breacher, Line],
    ]);
    for ground in GROUNDS {
        for attacker in [Some(Side::League), Some(Side::Synod), None] {
            for seed in 1..=4 {
                let field = match attacker {
                    Some(attacker) => world_field(ground, attacker, seed),
                    None => field(ground, None, seed),
                };
                for side in [Side::League, Side::Synod] {
                    let half = field.terrain.half_size;
                    for kinds in mixes.clone() {
                        let posts = field.safe_posts(side, &kinds);
                        assert_eq!(posts.len(), kinds.len());
                        for (i, &(p, order)) in posts.iter().enumerate() {
                            let kind = kinds[i];
                            let radius = stats(side, kind).radius;
                            assert!(p.x.abs() + radius <= half.x && p.y.abs() + radius <= half.y);
                            assert_eq!(p.y > 0.0, side == Side::Synod);
                            assert!(order.pos().x.abs() <= half.x && order.pos().y.abs() <= half.y);
                            for &(other, _) in &posts[..i] {
                                assert!(p.distance(other) >= 4.0, "{ground:?} {side:?} {kinds:?}: {posts:?}");
                            }
                            for o in &field.terrain.obstacles {
                                if o.tall || kind != Walker {
                                    assert!(p.distance(o.pos) > o.radius + radius);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn turned(order: Order, at: &impl Fn(Pos) -> Pos) -> Order {
    match order {
        Order::Take(p) => Order::Take(at(p)),
        Order::Hold(p) => Order::Hold(at(p)),
        Order::Harass(p) => Order::Harass(at(p)),
        Order::FallBack(p) => Order::FallBack(at(p)),
    }
}

fn goal(order: Order) -> Pos {
    match order {
        Order::Take(p) | Order::Hold(p) | Order::Harass(p) | Order::FallBack(p) => p,
    }
}

/// Start places along the southern edge, arranged so that paths to the goals don't cross.
fn line_up(orders: &[Order], kinds: &[UnitKind]) -> Vec<(Pos, Order)> {
    let n = orders.len();
    let mut by_goal: Vec<usize> = (0..n).collect();
    by_goal.sort_by(|&a, &b| goal(orders[a]).x.total_cmp(&goal(orders[b]).x).then(a.cmp(&b)));
    let gap = (150.0 / n.max(1) as f32).min(24.0);
    let mut out = vec![(Pos::default(), Order::Hold(Pos::default())); n];
    for (place, &i) in by_goal.iter().enumerate() {
        let x = (place as f32 - (n as f32 - 1.0) / 2.0) * gap;
        out[i] = (Pos::new(x, -START), orders[i]);
    }
    // Normal slots are 24 m apart. Stage each transport inside its passenger's
    // 14 m signalling range, on the same route. Boarding is still the officer's call.
    let carriers = (0..n).filter(|&i| kinds[i] == UnitKind::Carrier);
    let riders = [UnitKind::Breacher, UnitKind::Line].into_iter().flat_map(|k| (0..n).filter(move |&i| kinds[i] == k));
    for (carrier, rider) in carriers.zip(riders) {
        out[carrier] = (out[rider].0 + Pos::new(0.0, 9.0), orders[rider]);
    }
    out
}

/// The standard army of a given size, used to measure fields.
pub fn standard_force(squads: usize) -> Vec<UnitKind> {
    use UnitKind::*;
    [Line, Line, Heavy, Skirmisher, Line, Walker].into_iter().take(squads.clamp(1, 6)).collect()
}

/// A campaign field with the same standard army on each side and officers without leanings.
pub fn field_battle(ground: Ground, attacker: Option<Side>, squads: usize, seed: u64) -> BattleSetup {
    deploy(field(ground, attacker, seed), &standard_force(squads), |side, kind, i| {
        plain(&format!("{} {}", unit_name(side, kind), i + 1))
    })
}

/// Ocean meeting engagement for inspecting all four specialists alongside regulars.
pub fn specialists() -> BattleSetup {
    use UnitKind::*;
    let kinds = [Carrier, Line, Breacher, Support, Siege, Walker];
    let league = ["Pell Ebbmark", "Brisa Neap", "Dask Ninefathom", "Teya Slackwater", "Orsolo Maudrey", "Hemmet Holdfast"];
    let synod = ["Dov Fuller", "Irsa Bloom", "Hadrun Clinker", "Osmer Marl-Ochre", "Bartolm Quench", "Anselka Tuyere"];
    deploy(field(Ground::Ocean, None, 1), &kinds, |side, _, i| {
        officer(if side == Side::League { league[i] } else { synod[i] }).expect("showcase officer in roster")
    })
}

fn deploy(field: Field, kinds: &[UnitKind], command: impl Fn(Side, UnitKind, usize) -> Officer) -> BattleSetup {
    let mut setups = Vec::new();
    for (side, base) in [(Side::League, 0), (Side::Synod, 100)] {
        for (i, (pos, order)) in field.posts(side, kinds).into_iter().enumerate() {
            let kind = kinds[i];
            setups.push(SquadSetup {
                id: SquadId(base + i as u32),
                side,
                kind,
                stats: stats(side, kind),
                officer: command(side, kind, i),
                pos,
                order,
            });
        }
    }
    BattleSetup {
        name: field.name.into(),
        descent: false,
        operations: Operations::default(),
        terrain: field.terrain,
        objectives: field.objectives,
        squads: setups,
        world: None,
        time_limit_seconds: field.time_limit_seconds,
    }
}

fn field_scenario(name: &str) -> Option<BattleSetup> {
    let mut parts = name.strip_prefix("field-")?.split('-');
    let ground = match parts.next()? {
        "ocean" => Ground::Ocean,
        "furnace" => Ground::Furnace,
        "colony" => Ground::Colony,
        "mine" => Ground::Mine,
        "relay" => Ground::Relay,
        "ruin" => Ground::Ruin,
        _ => return None,
    };
    let attacker = match parts.next()? {
        "league" => Some(Side::League),
        "synod" => Some(Side::Synod),
        "meet" => None,
        _ => return None,
    };
    let squads: usize = parts.next()?.parse().ok()?;
    (parts.next().is_none() && (2..=6).contains(&squads)).then(|| field_battle(ground, attacker, squads, 0))
}
