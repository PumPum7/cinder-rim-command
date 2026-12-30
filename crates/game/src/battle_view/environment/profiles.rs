//! Site names come from campaign content. Keep terrain independent of the current
//! owner, seed and battle number. Preview with CINDER_WORLD=the_bellows in dev.
use super::*;

impl Setting {
    pub fn for_world(kind: Option<WorldKind>, name: &str) -> Self {
        let slug = name.trim().to_ascii_lowercase().replace(' ', "_");
        if let Some(site) = profile(&slug) {
            return site;
        }
        // A lane has a ground type but no unique planetary landmark. Standalone
        // battles default to the Saltern Nine depot.
        let representative = match kind {
            Some(WorldKind::Ocean) => "ombrel_sound",
            Some(WorldKind::Furnace) => "hearthseat",
            Some(WorldKind::Colony) => "ledger",
            Some(WorldKind::Relay) => "parley_crossing",
            Some(WorldKind::Mine) => "korrowin",
            Some(WorldKind::Ruin) => "midden",
            None => "saltern_nine",
        };
        let mut site = profile(representative).unwrap();
        if kind.is_some() {
            site.landmark = "";
        }
        site
    }
}

fn profile(slug: &str) -> Option<Setting> {
    use Surface::*;
    use Weather::*;
    Some(match slug {
        "ombrel_sound" => Setting {
            landmark: "landmark_ombrel_sound",
            earth: [0x374353, 0x1c2938, 0xaeb8bc, 0x303746, 0x676d54],
            sky: [0x798596, 0xadb4bf, 0x485468, 0x8291b1, 0xeaf0fc],
            elevation: 165.,
            weather: Drizzle,
            surface: Flats,
            tall: "prop_sea_stack",
            low: "prop_pontoon",
        },
        "hearthseat" => Setting {
            landmark: "landmark_hearthseat",
            earth: [0x38353f, 0x211e25, 0x815d50, 0x29242c, 0x584743],
            sky: [0x57454a, 0xe7a370, 0x261c2b, 0x767799, 0xffe5c4],
            elevation: 47.,
            weather: Cinders,
            surface: Caldera,
            tall: "prop_dead_stack",
            low: "prop_clinker",
        },
        "the_bellows" => Setting {
            landmark: "landmark_the_bellows",
            earth: [0x454552, 0x292935, 0x918b88, 0x37333e, 0x5d5a5a],
            sky: [0x9c9b9d, 0xffe1b2, 0x536585, 0x7884a1, 0xfff1d9],
            elevation: 42.,
            weather: Wind,
            surface: Ribs,
            tall: "prop_ridge",
            low: "prop_boulders",
        },
        "ledger" => Setting {
            landmark: "landmark_ledger",
            earth: [0x646672, 0x464750, 0xb8b6af, 0x454654, 0x656752],
            sky: [0x9497a4, 0xe3e0dd, 0x747888, 0x959bb2, 0xf6f5f7],
            elevation: 215.,
            weather: Still,
            surface: Paving,
            tall: "prop_shed",
            low: "prop_crates",
        },
        "midden" => Setting {
            landmark: "landmark_midden",
            earth: [0x54464a, 0x2b252d, 0x8a7471, 0x37323b, 0x685855],
            sky: [0x69636b, 0x988e87, 0x343340, 0x81798c, 0xf2eded],
            elevation: 95.,
            weather: Rain,
            surface: Scrap,
            tall: "prop_fuel_tank",
            low: "prop_wreck",
        },
        "quenchwater" => Setting {
            landmark: "landmark_quenchwater",
            earth: [0x706b53, 0x827f6d, 0xbbb289, 0x504e45, 0x746f55],
            sky: [0x99916e, 0xe9d698, 0x6e6c63, 0x87849a, 0xfff6dc],
            elevation: 85.,
            weather: Mist,
            surface: Crust,
            tall: "prop_ridge",
            low: "prop_boulders",
        },
        "low_vessary" => Setting {
            landmark: "landmark_low_vessary",
            earth: [0x716e6b, 0x3c4656, 0xc6bba1, 0x555258, 0x7b775f],
            sky: [0xa4978a, 0xe4c5a5, 0x747487, 0x938ca3, 0xfff2dc],
            elevation: 143.,
            weather: Still,
            surface: Lagoon,
            tall: "prop_coral",
            low: "prop_pontoon",
        },
        "graving_reef" => Setting {
            landmark: "landmark_graving_reef",
            earth: [0x686568, 0x402e35, 0xbbb3a0, 0x574e53, 0x7c775d],
            sky: [0x828691, 0xdbd6ce, 0x56617e, 0x8791a8, 0xf4f6ff],
            elevation: 125.,
            weather: Spray,
            surface: Crust,
            tall: "prop_coral",
            low: "prop_pontoon",
        },
        "kelpmarch" => Setting {
            landmark: "landmark_kelpmarch",
            earth: [0x373c39, 0x20272b, 0x8b8859, 0x262b30, 0x737c41],
            sky: [0x747756, 0xd3bd77, 0x353e38, 0x7c827d, 0xfff1c0],
            elevation: 107.,
            weather: Rain,
            surface: Marsh,
            tall: "prop_sea_stack",
            low: "prop_pontoon",
        },
        "ullow_deep" => Setting {
            landmark: "landmark_ullow_deep",
            earth: [0x414749, 0x25282d, 0x898478, 0x262d32, 0x555b44],
            sky: [0x495655, 0x839180, 0x1c252a, 0x748488, 0xe7f1ed],
            elevation: 106.,
            weather: Rain,
            surface: Deck,
            tall: "prop_gantry",
            low: "prop_pontoon",
        },
        "drumlin_shoals" => Setting {
            landmark: "landmark_drumlin_shoals",
            earth: [0x4e5565, 0x283243, 0x9ca2a7, 0x384051, 0x565e5b],
            sky: [0x697385, 0x969dac, 0x39445a, 0x838faf, 0xe6efff],
            elevation: 90.,
            weather: Rain,
            surface: Flats,
            tall: "prop_sea_stack",
            low: "prop_rock_low",
        },
        "tessel_reach" => Setting {
            landmark: "landmark_tessel_reach",
            earth: [0x50594f, 0x353b3c, 0x8c9482, 0x383a41, 0x727856],
            sky: [0x79869a, 0xd3c6b8, 0x334566, 0x7688a7, 0xfff7ed],
            elevation: 36.,
            weather: Clear,
            surface: Heath,
            tall: "prop_gantry",
            low: "prop_boulders",
        },
        "ostrel" => Setting {
            landmark: "landmark_ostrel",
            earth: [0x686661, 0x53533f, 0xb9a78b, 0x4d4a47, 0x788547],
            sky: [0xa48a79, 0xeeb986, 0x516383, 0x9185a2, 0xffe9c8],
            elevation: 60.,
            weather: Clear,
            surface: Paving,
            tall: "prop_shed",
            low: "prop_crates",
        },
        "saltlick_moons" => Setting {
            landmark: "landmark_saltlick_moons",
            earth: [0x525767, 0x2e3548, 0xa8adbc, 0x414358, 0x656668],
            sky: [0x62657d, 0xe4a499, 0x212339, 0x777aa1, 0xf7dfe1],
            elevation: 48.,
            weather: Snow,
            surface: Flats,
            tall: "prop_sea_stack",
            low: "prop_boulders",
        },
        "farrow_light" => Setting {
            landmark: "landmark_farrow_light",
            earth: [0x61616a, 0x393942, 0x92919a, 0x393841, 0x5b5c62],
            sky: [0x171827, 0x0c0e18, 0x03040a, 0x5c6281, 0xfff9ee],
            elevation: 82.,
            weather: Vacuum,
            surface: Pit,
            tall: "prop_gantry",
            low: "prop_boulders",
        },
        "cauterhal" => Setting {
            landmark: "landmark_cauterhal",
            earth: [0x42333d, 0x2b2029, 0x765544, 0x36232b, 0x754b48],
            sky: [0x49333b, 0xbf7059, 0x231923, 0x795d77, 0xffdcc2],
            elevation: 119.,
            weather: Cinders,
            surface: Ribs,
            tall: "prop_dead_stack",
            low: "prop_clinker",
        },
        "slagmoor" => Setting {
            landmark: "landmark_slagmoor",
            earth: [0x525159, 0x2c2d39, 0x908e8f, 0x3c3b48, 0x6e665b],
            sky: [0x706f80, 0xc4b5ac, 0x303148, 0x75789c, 0xefedff],
            elevation: 88.,
            weather: Wind,
            surface: Scrap,
            tall: "prop_rock_tall",
            low: "prop_wreck",
        },
        "brazenhythe" => Setting {
            landmark: "landmark_brazenhythe",
            earth: [0x595252, 0x38383e, 0xa49771, 0x4c4340, 0x786f55],
            sky: [0x89868e, 0xd2c5b8, 0x5a5b71, 0x92879e, 0xfff6ef],
            elevation: 138.,
            weather: Drizzle,
            surface: Deck,
            tall: "prop_shed",
            low: "prop_crates",
        },
        "sootfall" => Setting {
            landmark: "landmark_sootfall",
            earth: [0x433c43, 0x2b252c, 0x7a6057, 0x352f36, 0x65544b],
            sky: [0x684c4b, 0xbc7064, 0x382730, 0x896d85, 0xffccc1],
            elevation: 72.,
            weather: Soot,
            surface: Caldera,
            tall: "prop_slag",
            low: "prop_clinker",
        },
        "long_anneal" => Setting {
            landmark: "landmark_long_anneal",
            earth: [0x605d61, 0x41404c, 0x948c86, 0x43414b, 0x73675e],
            sky: [0x908684, 0xdcc4aa, 0x65606c, 0x90879b, 0xfff0db],
            elevation: 135.,
            weather: Mist,
            surface: Pit,
            tall: "prop_dead_stack",
            low: "prop_boulders",
        },
        "korrowin" => Setting {
            landmark: "landmark_korrowin",
            earth: [0x5c5b5e, 0x42414b, 0xa9a493, 0x4a4442, 0x827759],
            sky: [0x65718a, 0xe2dcd6, 0x454962, 0x838da4, 0xfffbfa],
            elevation: 170.,
            weather: Dust,
            surface: Pit,
            tall: "prop_ridge",
            low: "prop_boulders",
        },
        "emberlow" => Setting {
            landmark: "landmark_emberlow",
            earth: [0x565969, 0x3c3c4b, 0xadb3c3, 0x373846, 0x818191],
            sky: [0x636882, 0xa49aac, 0x292947, 0x7782aa, 0xe7e9ff],
            elevation: 47.,
            weather: Snow,
            surface: Heath,
            tall: "prop_gantry",
            low: "prop_rock_low",
        },
        // Not a campaign world: the tidal works of the standalone battle.
        "highwater" => Setting {
            landmark: "",
            earth: [0x4b5560, 0x263541, 0xa3a89f, 0x363d49, 0x5e6a56],
            sky: [0x74818f, 0xd2b08e, 0x35445a, 0x8595b4, 0xf4f1ea],
            elevation: 112.,
            weather: Rain,
            surface: Flats,
            tall: "prop_sea_stack",
            low: "prop_pontoon",
        },
        "saltern_nine" => Setting {
            landmark: "landmark_saltern_nine",
            earth: [0x4c5a63, 0x1c3038, 0xa9b4b3, 0x30333b, 0x66736a],
            sky: [0x4a5878, 0xb9785a, 0x182038, 0x5a70a0, 0xfff0e2],
            elevation: 85.,
            weather: Salt,
            surface: Pans,
            tall: "prop_ridge",
            low: "prop_boulders",
        },
        "parley_crossing" => Setting {
            landmark: "landmark_parley_crossing",
            earth: [0x403c50, 0x252436, 0x9789a1, 0x333044, 0x655a72],
            sky: [0x685472, 0xc28797, 0x201c3d, 0x786d9f, 0xffe3ec],
            elevation: 35.,
            weather: Wind,
            surface: Deck,
            tall: "prop_gantry",
            low: "prop_crates",
        },
        "fen_carrow" => Setting {
            landmark: "landmark_fen_carrow",
            earth: [0x48483c, 0x27252d, 0x87805b, 0x363431, 0x77743f],
            sky: [0x807964, 0xbba276, 0x474953, 0x828190, 0xfff0cd],
            elevation: 52.,
            weather: Drizzle,
            surface: Marsh,
            tall: "prop_shed",
            low: "prop_pontoon",
        },
        "orewater_shelf" => Setting {
            landmark: "landmark_orewater_shelf",
            earth: [0x543c3c, 0x3c404d, 0x857977, 0x392d34, 0x61584f],
            sky: [0x858a99, 0xe3ddd4, 0x455572, 0x8893b4, 0xf7f7ff],
            elevation: 159.,
            weather: Rain,
            surface: Flats,
            tall: "prop_sea_stack",
            low: "prop_pontoon",
        },
        "wick" => Setting {
            landmark: "landmark_wick",
            earth: [0x353548, 0x20202d, 0x777891, 0x272633, 0x544e69],
            sky: [0x22233a, 0x252943, 0x070718, 0x65699e, 0xd8dfff],
            elevation: 67.,
            weather: Vacuum,
            surface: Caldera,
            tall: "prop_gantry",
            low: "prop_boulders",
        },
        "quietus_bar" => Setting {
            landmark: "landmark_quietus_bar",
            earth: [0x605857, 0x39363a, 0x94867e, 0x454248, 0x796a54],
            sky: [0x937975, 0xe3b28b, 0x4b405e, 0x867b95, 0xffe9ce],
            elevation: 55.,
            weather: Dust,
            surface: Scrap,
            tall: "prop_shed",
            low: "prop_wreck",
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_campaign_world_gets_its_own_landmark() {
        for world in campaign::content::worlds() {
            let site = Setting::for_world(Some(world.kind), world.name);
            let slug = world.name.to_ascii_lowercase().replace(' ', "_");
            assert_eq!(site.landmark, format!("landmark_{slug}"));
        }
    }

    #[test]
    fn lanes_have_no_landmark_and_keep_distinct_ground() {
        let mine = Setting::for_world(Some(WorldKind::Mine), "");
        let ruin = Setting::for_world(Some(WorldKind::Ruin), "");
        assert!(mine.landmark.is_empty() && ruin.landmark.is_empty());
        assert!(mine.surface != ruin.surface);
        assert_ne!(mine.low, ruin.low);
    }
}
