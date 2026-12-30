//! A world's ruins refer to the obstacle slots of its original seeded field.
use crate::{Campaign, WorldId};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Theatre {
    // One bit per obstacle. Even the densest field (Old works) has at most 50.
    damage: BTreeMap<WorldId, u64>,
}

impl Theatre {
    pub(crate) fn encode(&self) -> String {
        if self.damage.is_empty() {
            return "-".into();
        }
        self.damage.iter().map(|(at, bits)| format!("{}:{bits}", at.0)).collect::<Vec<_>>().join(",")
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        let mut theatre = Self::default();
        if text != "-" {
            for record in text.split(',') {
                let error = "invalid battlefield damage";
                let (world, bits) = record.split_once(':').ok_or(error)?;
                let at = WorldId(world.parse().map_err(|_| error)?);
                let mask = bits.parse().map_err(|_| error)?;
                if mask == 0 || theatre.damage.insert(at, mask).is_some() {
                    return Err(error.into());
                }
            }
        }
        Ok(theatre)
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        for (&at, &bits) in &self.damage {
            let world = c.world(at).ok_or("unknown battlefield")?;
            let field = c.world_field(world, sim::Side::League);
            let slots = field.terrain.obstacles.len();
            if slots > 64 || bits == 0 || (64 - bits.leading_zeros()) as usize > slots {
                return Err("invalid battlefield damage slot");
            }
        }
        Ok(())
    }

    pub(crate) fn ruins(&self, at: WorldId) -> Vec<usize> {
        let bits = self.damage.get(&at).copied().unwrap_or_default();
        (0..64).filter(|i| bits & (1 << i) != 0).collect()
    }

    /// Check the whole result before writing a single bit.
    pub(crate) fn record(&mut self, at: WorldId, slots: usize, destroyed: &[usize]) -> bool {
        let mut bits = self.damage.get(&at).copied().unwrap_or_default();
        for &i in destroyed {
            if i >= slots || i >= 64 || bits & (1 << i) != 0 {
                return false;
            }
            bits |= 1 << i;
        }
        if bits != 0 {
            self.damage.insert(at, bits);
        }
        true
    }
}

impl Campaign {
    pub fn has_ruins(&self, at: WorldId) -> bool {
        self.theatre.damage.contains_key(&at)
    }

    pub(crate) fn repair_battlefield(&mut self, at: WorldId) {
        self.theatre.damage.remove(&at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BattleId, CommandError, PendingBattle, Phase, Site};
    use sim::{Battle, Side};

    #[test]
    fn archive_rejects_bad_worlds_slots_and_duplicates() {
        let c = Campaign::new(4, None);
        for bad in ["", "0:0", "0:3,0:4", "1:two", "2:5,"] {
            assert!(Theatre::decode(bad).is_err());
        }
        for bad in ["100:1", "0:9223372036854775808"] {
            assert!(Theatre::decode(bad).unwrap().validate(&c).is_err());
        }
        for world in c.worlds() {
            let a = c.world_field(world, Side::League);
            let b = c.world_field(world, Side::Synod);
            let obstacles = &a.terrain.obstacles;
            assert!(obstacles.len() <= 64 && obstacles.iter().any(|o| o.tall));
            assert_eq!(obstacles.len(), b.terrain.obstacles.len());
            for (p, q) in obstacles.iter().zip(b.terrain.obstacles) {
                assert_eq!((p.pos * -1.0, p.tall), (q.pos, q.tall));
            }
        }
    }

    #[test]
    fn armadas_commit_twelve_with_vehicle_relief_and_keep_unlanded_squads() {
        use sim::UnitKind;
        let mut c = Campaign::new(16, Some(Side::League));
        let at = c.fleets[0].at;
        c.fleets[3].at = at;
        let id = BattleId(c.next_battle);
        c.next_battle += 1;
        c.phase = Phase::Battles;
        c.pending.push(PendingBattle {
            id, attacker: Side::Synod, site: Site::World(at), fleets: vec![c.fleets[0].id, c.fleets[3].id],
        });
        let count = |c: &Campaign| {
            let (setup, _) = c.battle_setup(id).unwrap();
            (setup.squads.iter().filter(|s| s.side == Side::League).count(), setup.operations.highwater)
        };
        let garrison = |c: &mut Campaign, total: usize, kinds: &[UnitKind]| {
            let aboard = c.fleets[0].squads.len();
            c.worlds[at.0 as usize].garrison.clear();
            for i in 0..total - aboard {
                let squad = c.new_squad(Side::League, kinds[i % kinds.len()]);
                c.worlds[at.0 as usize].garrison.push(squad);
            }
        };
        let mixed = [UnitKind::Line, UnitKind::Walker, UnitKind::Siege];
        garrison(&mut c, 8, &mixed);
        let eight = count(&c);
        assert!(eight.0 <= 8 && !eight.1);
        garrison(&mut c, 9, &mixed);
        assert_eq!(count(&c), (9, true));
        garrison(&mut c, 14, &mixed);
        assert_eq!(count(&c), (12, true));

        let (mut setup, seed) = c.battle_setup(id).unwrap();
        let league = |id| setup.squads.iter().any(|s| s.id == id && s.side == Side::League);
        let flights: Vec<_> = setup.operations.arrivals.iter().copied().filter(|a| league(a.0)).collect();
        assert_eq!(flights.len(), 6);
        let mut ticks: Vec<_> = flights.iter().map(|a| a.1).collect();
        ticks.sort();
        ticks.dedup();
        assert_eq!(ticks.len(), 6);
        assert!(setup.squads.iter().any(|s| s.kind.is_vehicle() && flights.iter().any(|a| a.0 == s.id)));
        let first = setup.squads.iter().filter(|s| s.side == Side::League && !flights.iter().any(|a| a.0 == s.id));
        assert!(first.filter(|s| !s.kind.is_vehicle()).count() >= 2);

        setup.time_limit_seconds = 60;
        let mut battle = Battle::new(setup, seed);
        while battle.outcome().is_none() {
            battle.step();
        }
        let result = battle.result().unwrap();
        let late: Vec<_> = flights.iter().filter(|a| a.1 > result.seconds * sim::TICKS_PER_SECOND).collect();
        assert!(!late.is_empty() && late.iter().all(|a| result.unlanded.contains(&a.0)));
        let report = c.apply_result(id, &result).unwrap();
        for id in result.unlanded {
            let entry = report.squads.iter().find(|s| s.squad == id).unwrap();
            assert_eq!((entry.before, entry.experience_gained), (entry.after, 0));
        }
    }

    #[test]
    fn capital_relief_and_return_to_ruins() {
        let mut c = Campaign::new(16, Some(Side::League));
        let at = WorldId(0);
        c.fleets[3].at = at;
        let id = BattleId(c.next_battle);
        c.next_battle += 1;
        c.phase = Phase::Battles;
        c.pending.push(PendingBattle {
            id, attacker: Side::Synod, site: Site::World(at), fleets: vec![c.fleets[0].id, c.fleets[3].id],
        });
        let (mut setup, seed) = c.battle_setup(id).unwrap();
        assert_eq!(setup.squads.iter().filter(|s| s.side == Side::League).count(), 8);
        assert_eq!(setup.operations.orbital, [true, true]);
        assert_eq!(setup.operations.arrivals.len(), 3);
        for &(id, _) in &setup.operations.arrivals {
            let squad = setup.squads.iter().find(|s| s.id == id).unwrap();
            assert!(!squad.kind.is_vehicle());
        }
        let tower = setup.operations.structures[0];
        setup.time_limit_seconds = 1;
        let mut battle = Battle::new(setup, seed);
        while battle.outcome().is_none() {
            battle.step();
        }
        let mut result = battle.result().unwrap();
        assert_eq!(result.unlanded.len(), 3);
        let original = c.clone();
        result.destroyed = vec![tower, tower];
        assert_eq!(c.apply_result(id, &result), Err(CommandError::ResultMismatch));
        assert_eq!(c, original);
        result.destroyed = vec![0, tower];
        let report = c.apply_result(id, &result).unwrap();
        for id in result.unlanded {
            let entry = report.squads.iter().find(|s| s.squad == id).unwrap();
            assert_eq!((entry.experience_gained, entry.officer), (0, None));
            assert_eq!(entry.before, entry.after);
        }
        assert!(c.has_ruins(at));
        let mut rematch = original;
        rematch.theatre = c.theatre;
        rematch.pending[0].attacker = Side::League;
        rematch.fleets[3].supply = 0;
        let (setup, seed) = rematch.battle_setup(id).unwrap();
        assert_eq!(setup.operations.orbital, [true, false]);
        assert_eq!(setup.operations.ruins, [0, tower]);
        let mut loaded = Campaign::load(&rematch.save()).unwrap();
        assert_eq!(loaded.battle_setup(id), rematch.battle_setup(id));
        let battle = Battle::new(setup, seed);
        assert!(battle.cover_destroyed(tower) && battle.is_structure(tower));
        loaded.repair_battlefield(at);
        assert!(!loaded.has_ruins(at));
    }
}
