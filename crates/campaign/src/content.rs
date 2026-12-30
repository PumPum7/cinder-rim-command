//! The starting map and rosters.
use crate::types::{Bond, Lane, WorldId, WorldKind};
use sim::{Pos, Side, Traits, UnitKind};

pub struct WorldSpec {
    pub name: &'static str,
    pub kind: WorldKind,
    pub pos: Pos,
    pub owner: Option<Side>,
    pub output: u32,
    pub yard: bool,
    /// One line for the map screen.
    pub about: &'static str,
}

/// Worlds 0 to 13 are the League half. World `27 - i` is its Synod counterpart with the same
/// lanes and output, so neither side starts ahead. Positions differ slightly to look natural.
pub const WORLD_COUNT: u32 = 28;
pub const LEAGUE_CAPITAL: WorldId = WorldId(0);
pub const SYNOD_CAPITAL: WorldId = WorldId(27);

pub fn worlds() -> Vec<WorldSpec> {
    use WorldKind::*;
    const L: Option<Side> = Some(Side::League);
    const S: Option<Side> = Some(Side::Synod);
    const N: Option<Side> = None;
    let w = |name, kind, x, y, owner, output, yard, about| WorldSpec {
        name, kind, pos: Pos::new(x, y), owner, output, yard, about,
    };
    vec![
        w("Ombrel Sound", Ocean, -92.0, 0.0, L, 3, true,
            "Capital. Council chambers on stilts; debates pause for the tide."),
        w("Low Vessary", Ocean, -78.0, 27.0, L, 2, false,
            "Largest crèche world. Quiet, well lit, guarded like a mint."),
        w("Kelpmarch", Ocean, -77.0, -28.0, L, 2, false,
            "Food world. Feeds four others and reminds them."),
        w("Drumlin Shoals", Ocean, -67.0, 2.0, L, 1, false,
            "Training grounds. Mud, surf, mud."),
        w("Ullow Deep", Ocean, -60.0, 50.0, L, 1, false,
            "One city on the seabed. Skimmers recruit here; nobody knows why."),
        w("Saltlick Moons", Ocean, -58.0, -52.0, L, 1, false,
            "Fishing moons. Source of all brick; refuses visitors."),
        w("Graving Reef", Ocean, -53.0, 25.0, L, 2, true,
            "Shipyards grown from reef; hulls take a year and smell of it."),
        w("Tessel Reach", Relay, -50.0, -20.0, L, 1, false,
            "Fleet anchorage and the League's largest military cemetery."),
        w("Ostrel", Colony, -41.0, 3.0, L, 1, false,
            "Shore-born resort world, now a hospital with good views."),
        w("Farrow Light", Relay, -38.0, 46.0, L, 1, false,
            "Border beacon and customs post with nothing left to tax."),
        w("Fen Carrow", Colony, -30.0, -46.0, N, 2, false,
            "Marsh world farmed by both sides before the war, by neither since."),
        w("Saltern Nine", Mine, -24.0, 23.0, N, 2, false,
            "Salt flats and a fuel depot. Changed hands five times; the depot staff stayed."),
        w("Wick", Relay, -20.0, -16.0, N, 1, false,
            "Beacon moon with a staff of eleven and no garrison worth the name."),
        w("Parley Crossing", Relay, -9.0, 5.0, N, 2, false,
            "Jump junction between the two capitals. Whoever holds it sets the tempo."),
        w("Ledger", Colony, 10.0, -7.0, N, 2, false,
            "Neutral arbitration world. Holds the Compact, the escrow and everyone's debts."),
        w("Midden", Ruin, 18.0, 17.0, N, 1, false,
            "Scrapyard world. Sells each side the other's wreckage."),
        w("Orewater Shelf", Ocean, 25.0, -22.0, N, 2, false,
            "Shallow sea over ore beds. Both sides call it obviously theirs."),
        w("Quietus Bar", Ruin, 31.0, 45.0, N, 2, false,
            "Old Compact hiring station. The lease offices are still furnished."),
        w("Emberlow", Relay, 37.0, -47.0, S, 1, false,
            "Auditors' college. Excellent library, no laughter on record."),
        w("Brazenhythe", Colony, 42.0, -3.0, S, 1, false,
            "Port and foundry; once the League's biggest customer."),
        w("Slagmoor", Ruin, 49.0, 21.0, S, 1, false,
            "Spent world. Walker proving grounds among the tailings."),
        w("Cauterhal", Furnace, 54.0, -24.0, S, 2, true,
            "Oldest furnace. Home of the 26,000; nobody outside has seen them in three years."),
        w("Korrowin", Mine, 59.0, 51.0, S, 1, false,
            "Ore belt and prison. The Synod does not use the second word."),
        w("Quenchwater", Ocean, 60.0, -51.0, S, 1, false,
            "The only Synod world with a sea. It is poisonous and they are proud of it."),
        w("Long Anneal", Furnace, 67.0, -1.0, S, 1, false,
            "Where walkers cool for their ninth year. Visitors whisper."),
        w("Sootfall", Furnace, 76.0, 29.0, S, 2, false,
            "Volcanic levy world. Sends the most soldiers and gets the fewest back."),
        w("The Bellows", Furnace, 78.0, -26.0, S, 2, false,
            "Constant wind. Powers nine furnaces and one bad temper."),
        w("Hearthseat", Furnace, 92.0, 1.0, S, 3, true,
            "Synod seat. The council meets beside a furnace that has never been let cool."),
    ]
}

pub fn lanes() -> Vec<Lane> {
    let half = [
        (0, 1), (0, 2), (0, 3), (1, 4), (1, 6), (2, 5), (2, 7), (3, 6), (3, 7), (4, 9), (5, 10), (6, 8), (6, 9),
        (7, 8), (7, 10), (7, 12), (8, 11), (9, 11), (9, 17), (10, 12), (11, 13), (11, 15), (12, 13), (12, 14), (13, 14),
    ];
    let last = WORLD_COUNT - 1;
    let all: std::collections::BTreeSet<(u32, u32)> =
        half.into_iter().flat_map(|(a, b)| [(a, b), (last - b, last - a)]).collect();
    all.into_iter().map(|(a, b)| Lane { a: WorldId(a), b: WorldId(b) }).collect()
}

/// Starting fleets as (League world, squads); the Synod starts at the counterpart worlds,
/// with fewer but stronger squads.
pub fn fleets(side: Side) -> [(u32, &'static [UnitKind]); 3] {
    use UnitKind::*;
    match side {
        Side::League => [
            (0, &[Line, Line, Line, Heavy, Walker]),
            (6, &[Line, Line, Line, Skirmisher, Heavy]),
            (8, &[Line, Line, Skirmisher, Skirmisher, Walker]),
        ],
        Side::Synod => [
            (0, &[Line, Line, Heavy, Walker]),
            (6, &[Line, Skirmisher, Heavy, Walker]),
            (8, &[Line, Line, Skirmisher, Walker]),
        ],
    }
}

/// Starting garrisons, as (League world, squad): the capital and the forward yard.
pub fn garrisons() -> [(u32, UnitKind); 4] {
    [(0, UnitKind::Line), (0, UnitKind::Line), (0, UnitKind::Heavy), (6, UnitKind::Line)]
}

pub struct OfficerSpec {
    pub title: &'static str,
    pub name: String,
    /// Leads squads of this kind.
    pub branch: UnitKind,
    pub traits: Traits,
}

/// Named officers in order of seniority: the cast from `sim::data`, then the campaign roster.
/// When none is left for a kind of squad, `replacement` takes over.
pub fn officers(side: Side) -> Vec<OfficerSpec> {
    use UnitKind::*;
    type Row = (&'static str, &'static str, UnitKind, [f32; 4]);
    let (titles, more): ([&'static str; 8], [Row; 12]) = match side {
        Side::League => (
            [
                "Colonel", "Captain", "Marshal's adjutant", "Captain", "Major", "Lieutenant", "Captain",
                "Captain",
            ],
            [
                ("Captain", "Orrin Leeshore", Line, [0.55, 0.45, 0.70, 0.40]),
                ("Lieutenant", "Maelis Highspring", Line, [0.70, 0.30, 0.60, 0.35]),
                ("Captain", "Corro Kedge", Line, [0.40, 0.65, 0.80, 0.30]),
                ("Lieutenant", "Wenna Lowspring", Line, [0.50, 0.55, 0.50, 0.60]),
                ("Major", "Halden Varn-Ostry", Line, [0.60, 0.50, 0.75, 0.50]),
                ("Lieutenant", "Issa Fetch", Line, [0.65, 0.35, 0.90, 0.25]),
                ("Lieutenant", "Sorrel Eddy", Skirmisher, [0.70, 0.30, 0.40, 0.75]),
                ("Captain", "Keff Longfetch", Skirmisher, [0.50, 0.50, 0.55, 0.80]),
                ("Captain", "Bram Deadwater", Heavy, [0.30, 0.80, 0.70, 0.40]),
                ("Major", "Ilse Merran-Tighe", Heavy, [0.35, 0.60, 0.85, 0.55]),
                ("Lieutenant", "Tolly Springtide", Walker, [0.60, 0.45, 0.50, 0.60]),
                ("Captain", "Marit Soundings", Walker, [0.40, 0.70, 0.65, 0.60]),
            ],
        ),
        Side::Synod => (
            [
                "Senior Keeper", "Stoker-Captain", "Auditor", "Keeper", "Captain", "Lieutenant", "Captain",
                "Keeper",
            ],
            [
                ("Stoker-Captain", "Garran Tongs", Line, [0.70, 0.35, 0.70, 0.30]),
                ("Lieutenant", "Edda Crucible", Line, [0.50, 0.50, 0.85, 0.35]),
                ("Stoker-Captain", "Lodric Ingot", Line, [0.60, 0.45, 0.60, 0.45]),
                ("Auditor", "Selda Marl-Corrow", Line, [0.40, 0.60, 0.95, 0.60]),
                ("Lieutenant", "Tobin Slagg", Line, [0.80, 0.20, 0.50, 0.30]),
                ("Lieutenant", "Merrit Flux", Line, [0.45, 0.60, 0.40, 0.70]),
                ("Captain", "Annik Spall", Skirmisher, [0.60, 0.40, 0.35, 0.85]),
                ("Lieutenant", "Rusk Drift", Skirmisher, [0.70, 0.30, 0.45, 0.70]),
                ("Captain", "Olwen Mandrel", Heavy, [0.30, 0.75, 0.75, 0.50]),
                ("Captain", "Corbin Bloomery", Heavy, [0.35, 0.70, 0.60, 0.55]),
                ("Keeper", "Isaur Dross-Hale", Walker, [0.55, 0.50, 0.90, 0.40]),
                ("Keeper", "Venn Trivet", Walker, [0.45, 0.65, 0.70, 0.65]),
            ],
        ),
    };
    let cast = sim::data::officers(side)
        .into_iter()
        .zip(titles)
        .map(|((o, branch), title)| OfficerSpec { title, name: o.name, branch, traits: o.traits });
    let more = more.into_iter().map(|(title, name, branch, [aggression, caution, loyalty, cunning])| OfficerSpec {
        title,
        name: name.into(),
        branch,
        traits: Traits { aggression, caution, loyalty, cunning },
    });
    cast.chain(more).collect()
}

/// Who knew whom before the war.
pub fn ties() -> [(&'static str, &'static str, Bond); 10] {
    [
        ("Brisa Neap", "Irsa Bloom", Bond::Sworn),
        ("Hemmet Holdfast", "Bartolm Quench", Bond::Trusted),
        ("Pell Ebbmark", "Dov Fuller", Bond::Trusted),
        ("Teya Slackwater", "Dask Ninefathom", Bond::Strained),
        ("Ineth Varrow-Sule", "Pell Ebbmark", Bond::Strained),
        ("Orsolo Maudrey", "Tamsel Calloway-Ames", Bond::Strained),
        ("Anselka Tuyere", "Mirelle Swage", Bond::Trusted),
        ("Osmer Marl-Ochre", "Bartolm Quench", Bond::Rival),
        ("Hadrun Clinker", "Ketterin Aud-Marrow", Bond::Rival),
        ("Osmer Marl-Ochre", "Irsa Bloom", Bond::Strained),
    ]
}

/// Title and name of an officer promoted from the ranks. Different for the first 600 `n`.
pub fn replacement(side: Side, n: u32) -> (&'static str, String) {
    let (given, surnames, titles): ([&str; 20], [&str; 30], [&'static str; 2]) = match side {
        Side::League => (
            [
                "Adra", "Benno", "Calla", "Deven", "Esk", "Fenna", "Gorran", "Hale", "Ivo", "Jessa", "Kai",
                "Lorne", "Mira", "Nevet", "Oda", "Perrol", "Quoll", "Renna", "Sil", "Tor",
            ],
            [
                "Halfebb", "Flood", "Shoalmark", "Lowwater", "Highwater", "Tidefall", "Backwash",
                "Crosscurrent", "Overfall", "Lagan", "Fairlead", "Bight", "Leadline", "Dogwatch",
                "Landfall", "Offing", "Windrow", "Saltmarsh", "Breakwater", "Seamark", "Narrows",
                "Floodmark", "Arden-Voss", "Merrow-Lyle", "Tennick-Hale", "Ostry-Vane", "Quillon-Marsh",
                "Hale-Corrow", "Wyke-Sorrel", "Lund-Averay",
            ],
            ["Lieutenant", "Captain"],
        ),
        Side::Synod => (
            [
                "Aldis", "Berrin", "Cass", "Dunn", "Elke", "Fen", "Gisla", "Hark", "Ilka", "Joss", "Kell",
                "Lutte", "Marn", "Nell", "Osk", "Pria", "Rask", "Saska", "Thed", "Ulla",
            ],
            [
                "Hearth", "Stoke", "Grate", "Poker", "Rivet", "Hasp", "Billet", "Sprue", "Ladle", "Runner",
                "Coke", "Char", "Scale", "Burr", "Peen", "Hardy", "Punch", "Chisel", "Fettle", "Dross",
                "Kiln", "Sinter", "Marl-Kessin", "Aud-Sable", "Orm-Verain", "Teld-Morrow", "Cray-Ustin",
                "Brand-Ochre", "Hask-Dellar", "Ochre-Lathe",
            ],
            ["Lieutenant", "Stoker-Captain"],
        ),
    };
    // 7 and 11 only shuffle the lists; the offset moves on after every full round.
    let surname = surnames[(n * 11 % 30) as usize];
    let given = given[((n * 7 + n / 60) % 20) as usize];
    (titles[surname.contains('-') as usize], format!("{given} {surname}"))
}

pub fn fleet_names(side: Side) -> [&'static str; 8] {
    match side {
        Side::League => [
            "Ombrel Home Fleet", "Graving Fleet", "Leeward Fleet", "Windward Fleet", "Neap Fleet",
            "Longshore Fleet", "Deepwater Fleet", "Farrow Watch",
        ],
        Side::Synod => [
            "Hearthseat Fleet", "First Procession", "Second Procession", "Third Procession",
            "Bellows Fleet", "Tempering Fleet", "Sanctuary Fleet", "Slagmoor Proving Fleet",
        ],
    }
}

/// `n` counts the squads of this side and kind, from 1.
pub fn squad_name(side: Side, kind: UnitKind, n: u32) -> String {
    let i = n as usize - 1;
    let unit = sim::data::unit_name(side, kind);
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    match (side, kind) {
        (Side::League, UnitKind::Walker) => hull(&LEASEHOLDS, i),
        (Side::Synod, UnitKind::Walker) => hull(&VOTIVES, i),
        (Side::League, _) => format!("{n}{suffix} {} {unit}", LEAGUE_LEVIES[i % LEAGUE_LEVIES.len()]),
        (Side::Synod, _) => format!("{} {n}{suffix} {unit}", SYNOD_LEVIES[i % SYNOD_LEVIES.len()]),
    }
}

/// A name is only used again with a number, for the hull that inherits it.
fn hull(names: &[&str], i: usize) -> String {
    match i / names.len() {
        0 => names[i].into(),
        round => format!("{} {}", names[i % names.len()], round + 1),
    }
}

const LEAGUE_LEVIES: [&str; 8] = [
    "Kelpmarch", "Graving Reef", "Ullow Deep", "Drumlin", "Low Vessary", "Saltlick", "Tessel", "Ombrel",
];
const SYNOD_LEVIES: [&str; 8] = [
    "Sootfall", "Brazenhythe", "Korrowin", "Slagmoor", "Hearthseat", "Quenchwater", "Cauterhal",
    "Emberlow",
];
const LEASEHOLDS: [&str; 16] = [
    "Fair Wear", "Security Deposit", "Fixed Term", "Sublet", "Quiet Enjoyment", "Notice Period",
    "Break Clause", "Peppercorn", "Final Demand", "Second Owner", "Good Standing", "Arrears", "Inventory",
    "Ground Rent", "Holding Over", "Dilapidations",
];
const VOTIVES: [&str; 18] = [
    "Long Patience", "Unpaid Debt", "Third Kindness", "Plain Speaking", "Second Opinion", "Steady Hand",
    "Long Memory", "Honest Weight", "Banked Fire", "Slow Anger", "Hearthseat Remembers", "Ninth Year",
    "Kept Promise", "True Measure", "Late Forgiveness", "Even Temper", "Sootfall's Grief", "Quiet Bellows",
];
