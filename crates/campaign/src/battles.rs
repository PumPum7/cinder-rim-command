//! From fleets to `sim::BattleSetup` and back.
use crate::campaign::{Campaign, Draw};
use crate::rules::*;
use crate::types::*;
use crate::people::Part;
use sim::data::Ground;
use sim::{Battle, BattleResult, BattleSetup, Consequence, Objective, OfficerFate, Order, Pos, Side, SquadId, SquadSetup, Traits, UnitKind};

/// A side with this many squads at a world fights as an armada.
const ARMADA_SQUADS: usize = 9;
/// The most an armada commits, reserves included.
const MAX_ARMADA_SQUADS: usize = 12;

impl Campaign {
    fn pending(&self, id: BattleId) -> Option<&PendingBattle> {
        self.pending.iter().find(|b| b.id == id)
    }

    /// Strongest six per side. Worlds also get up to two infantry lifts from
    /// reserves. In smaller actions, hold a supporting squad for the second wave.
    /// From nine squads a side commits up to twelve, and its reserves may include vehicles.
    /// The ids are the reserves in landing order.
    fn fighters(&self, battle: &PendingBattle) -> (Vec<&Squad>, Vec<SquadId>) {
        let garrison = match battle.site {
            Site::World(at) => &self.worlds[at.0 as usize].garrison[..],
            Site::Lane { .. } => &[],
        };
        let all: Vec<&Squad> = self
            .fleets
            .iter()
            .filter(|f| battle.fleets.contains(&f.id))
            .flat_map(|f| &f.squads)
            .chain(garrison)
            .collect();
        let mut chosen = vec![];
        let mut relief = vec![];
        for side in [Side::League, Side::Synod] {
            let mut mine: Vec<&Squad> = all.iter().copied().filter(|s| s.side == side).collect();
            mine.sort_by(|a, b| b.strength().total_cmp(&a.strength()).then(a.id.cmp(&b.id)));
            let armada = matches!(battle.site, Site::World(_)) && mine.len() >= ARMADA_SQUADS;
            let mut reserves = mine.split_off(mine.len().min(MAX_BATTLE_SQUADS));
            if armada {
                // Vehicles are often strongest, but the first wave must be able to take ground.
                while mine.iter().filter(|s| !s.kind.is_vehicle()).count() < 2 {
                    let Some(foot) = reserves.iter().position(|s| !s.kind.is_vehicle()) else { break };
                    let Some(hull) = mine.iter().rposition(|s| s.kind.is_vehicle()) else { break };
                    std::mem::swap(&mut mine[hull], &mut reserves[foot]);
                }
                reserves.sort_by(|a, b| b.strength().total_cmp(&a.strength()).then(a.id.cmp(&b.id)));
                reserves.truncate(MAX_ARMADA_SQUADS - MAX_BATTLE_SQUADS);
                // Infantry secures the landing ground before the heavy lifts come in.
                reserves.sort_by_key(|s| s.kind.is_vehicle());
                relief.extend(reserves.iter().map(|s| s.id));
                mine.extend(reserves);
            } else if matches!(battle.site, Site::World(_)) {
                let mut lifts: Vec<_> = reserves.into_iter().filter(|s| !s.kind.is_vehicle()).take(2).collect();
                // Leave at least one squad able to take ground in the first wave.
                if lifts.is_empty() && mine.len() >= 4 {
                    let mut foot = mine.iter().enumerate().filter(|(_, s)| !s.kind.is_vehicle());
                    if let Some((i, _)) = foot.next_back() && foot.next().is_some() {
                        lifts.push(mine.remove(i));
                    }
                }
                lifts.sort_by_key(|s| s.id);
                relief.extend(lifts.iter().map(|s| s.id));
                mine.extend(lifts);
            }
            mine.sort_by_key(|s| s.id);
            chosen.extend(mine);
        }
        (chosen, relief)
    }

    pub fn battle_name(&self, site: Site) -> String {
        let name = |id: WorldId| self.world(id).map_or("nowhere", |w| w.name.as_str());
        match site {
            Site::World(at) => format!("Battle of {}", name(at)),
            Site::Lane { from, to } => format!("Waystation between {} and {}", name(from), name(to)),
        }
    }

    /// The kind of ground a battle is fought on. Waystations count as relays.
    pub fn ground(&self, site: Site) -> WorldKind {
        match site {
            Site::World(at) => self.world(at).map_or(WorldKind::Relay, |w| w.kind),
            Site::Lane { .. } => WorldKind::Relay,
        }
    }

    fn place_seed(&self, terrain_id: u32) -> u64 {
        sim::rng::Rng::new(self.seed ^ (terrain_id as u64) << 20).next_u64()
    }

    pub(crate) fn world_field(&self, world: &World, attacker: Side) -> sim::data::Field {
        sim::data::world_field(ground(world.kind), attacker, self.place_seed(world.id.0))
    }

    fn has_bombardment(&self, battle: &PendingBattle, side: Side, count: usize) -> bool {
        matches!(battle.site, Site::World(_)) && count >= 4 && self.fleets.iter().any(|f| {
            f.side == side && battle.fleets.contains(&f.id) && f.supply > 0 && f.hungry == 0
        }) && !self.orbit_denied(battle.id, side)
    }

    /// Where and when a side's nth reserve lands behind friendly lines, clear of the field
    /// works, and what it is told. Later pairs back the fight for the centre, then the flanks.
    fn landing(objectives: &[Objective], side: Side, wave: usize, kind: UnitKind) -> (Pos, Order, u32) {
        // Objectives are the rear, contested and free posts. A second lift to a post
        // lands beside the first.
        const FLIGHTS: [(usize, f32, u32); MAX_ARMADA_SQUADS - MAX_BATTLE_SQUADS] =
            [(1, 0.0, 14), (2, 0.0, 26), (1, 14.0, 40), (1, -14.0, 48), (0, 0.0, 85), (2, 14.0, 93)];
        let (post, aside, seconds) = FLIGHTS[wave];
        let target = objectives[post].pos;
        let home = if side == Side::League { -1.0 } else { 1.0 };
        let order = match kind {
            // A launcher needs distance to its targets and can't take ground.
            UnitKind::Siege => {
                let y = (target.y * home + 48.0).min(68.0) * home;
                Order::Hold(Pos::new(target.x + aside, y))
            }
            UnitKind::Walker | UnitKind::Carrier => Order::Harass(target),
            _ => Order::Take(target),
        };
        (Pos::new(target.x + aside, 76.0 * home), order, seconds * sim::TICKS_PER_SECOND)
    }

    /// Check the rosters after simultaneous movement, before any withdrawal or combat.
    pub(crate) fn directive_applies(&self, order: crate::Directive) -> bool {
        use crate::Directive::*;
        use Side::League;
        self.pending.iter().any(|battle| {
            let Site::World(at) = battle.site else { return false };
            let (squads, lifts) = self.fighters(battle);
            let mut league = squads.iter().filter(|s| s.side == League);
            match order {
                SafePassage => self.worlds[at.0 as usize].owner == Some(League)
                    || self.has_bombardment(battle, League, league.count()),
                RapidLift => league.any(|s| lifts.contains(&s.id)),
                Salvage => false, // Immediate, outside combat.
            }
        })
    }

    /// The battle to run and its seed. The League always deploys at negative y.
    pub fn battle_setup(&self, id: BattleId) -> Option<(BattleSetup, u64)> {
        let battle = self.pending(id)?;
        let (fighters, relief) = self.fighters(battle);
        let mut operations = sim::Operations::default();
        let (field, fortified) = match battle.site {
            Site::World(at) => {
                let world = self.world(at)?;
                let field = self.world_field(world, battle.attacker);
                operations.structures = field.terrain.obstacles.iter().enumerate()
                    .filter_map(|(i, o)| o.tall.then_some(i)).collect();
                operations.ruins = self.theatre.ruins(at);
                (field, world.owner.filter(|_| world.fortified))
            }
            Site::Lane { from, to } => {
                let place = self.place_seed(1000 + from.0.min(to.0) * 100 + from.0.max(to.0));
                (sim::data::field(Ground::Relay, None, place), None)
            }
        };
        let mut squads = vec![];
        for side in [Side::League, Side::Synod] {
            let mine: Vec<&Squad> = fighters.iter().copied().filter(|s| s.side == side).collect();
            operations.orbital[side as usize] = self.has_bombardment(battle, side, mine.len());
            let kinds: Vec<UnitKind> = mine.iter().filter(|s| !relief.contains(&s.id)).map(|s| s.kind).collect();
            let mut posts = match battle.site {
                Site::World(_) => field.safe_posts(side, &kinds),
                Site::Lane { .. } => field.posts(side, &kinds),
            }.into_iter();
            operations.highwater |= matches!(battle.site, Site::World(_)) && mine.len() >= ARMADA_SQUADS;
            let flights: Vec<SquadId> =
                relief.iter().copied().filter(|id| mine.iter().any(|s| s.id == *id)).collect();
            for squad in mine {
                let (pos, order) = if let Some(wave) = flights.iter().position(|&id| id == squad.id) {
                    let (pos, order, tick) = Self::landing(&field.objectives, side, wave, squad.kind);
                    operations.arrivals.push((squad.id, tick));
                    (pos, order)
                } else {
                    posts.next()?
                };
                let mut setup = self.squad_setup(squad, &fighters, pos, order);
                if fortified == Some(side) {
                    setup.stats.accuracy *= FORT_ACCURACY;
                }
                squads.push(setup);
            }
        }
        match self.council.active {
            Some(crate::Directive::SafePassage) => operations.orbital[Side::League as usize] = false,
            Some(crate::Directive::RapidLift) => {
                for (id, tick) in &mut operations.arrivals {
                    if squads.iter().any(|s| s.id == *id && s.side == Side::League) {
                        *tick -= 6 * sim::TICKS_PER_SECOND;
                    }
                }
            }
            _ => {}
        }
        let setup = BattleSetup {
            descent: false,
            operations,
            name: self.battle_name(battle.site),
            world: match battle.site {
                Site::World(id) => Some(self.world_name(id).to_string()),
                Site::Lane { .. } => None,
            },
            terrain: field.terrain,
            objectives: field.objectives,
            squads,
            time_limit_seconds: field.time_limit_seconds,
        };
        Some((setup, self.draw(Draw::Battle, id.0).next_u64()))
    }

    fn squad_setup(&self, squad: &Squad, there: &[&Squad], pos: Pos, order: Order) -> SquadSetup {
        let mut stats = sim::data::stats(squad.side, squad.kind);
        let officer = squad.officer.and_then(|id| self.officer(id));
        let starving = self.fleets.iter().any(|f| (f.supply == 0 || f.hungry > 0) && f.squads.iter().any(|s| s.id == squad.id));
        stats.soldiers = squad.soldiers;
        stats.health *= squad.condition;
        let mood = officer.map(|o| self.mood(o, there));
        stats.accuracy *= SQUAD_RANK_ACCURACY * squad.rank() as f32 + mood.map_or(1.0, |m| m.1);
        if squad.shaken {
            stats.accuracy *= SHAKEN_ACCURACY;
        }
        if starving {
            stats.accuracy *= STARVING_ACCURACY;
        }
        let officer = match officer {
            Some(o) => sim::Officer { name: o.name.clone(), traits: mood.map_or(o.traits, |m| m.0) },
            None => sim::Officer {
                name: "Senior sergeant".into(),
                traits: Traits { aggression: 0.4, caution: 0.6, loyalty: 0.6, cunning: 0.3 },
            },
        };
        SquadSetup { id: squad.id, side: squad.side, kind: squad.kind, stats, officer, pos, order }
    }

    /// What earlier battles left between the people in this one. Pass it to
    /// `Battle::set_history` before the first step.
    pub fn battle_history(&self, id: BattleId) -> sim::History {
        let Some(battle) = self.pending(id) else { return Default::default() };
        let led: Vec<(SquadId, Side, OfficerId)> =
            self.fighters(battle).0.iter().filter_map(|s| Some((s.id, s.side, s.officer?))).collect();
        let mut bonds = vec![];
        for (i, &(a, side, x)) in led.iter().enumerate() {
            for &(b, _, y) in led[i + 1..].iter().filter(|o| o.1 == side) {
                let bond = self.bond(x, y);
                if bond != Bond::Neutral {
                    bonds.push((a, b, bond as i8 - Bond::Neutral as i8));
                }
            }
        }
        sim::History { bonds, mercy: self.mercy }
    }

    /// Runs the battle without showing it and applies the result.
    pub fn auto_resolve(&mut self, id: BattleId) -> Result<BattleReport, CommandError> {
        let (setup, seed) = self.battle_setup(id).ok_or(CommandError::UnknownId)?;
        let mut battle = Battle::new(setup, seed);
        battle.set_history(self.battle_history(id));
        let result = loop {
            if let Some(result) = battle.result() {
                break result;
            }
            battle.step();
            battle.drain_events();
        };
        self.apply_result(id, &result)
    }

    /// Applies losses, moves the beaten away, and finishes the turn after the last battle.
    pub fn apply_result(&mut self, id: BattleId, result: &BattleResult) -> Result<BattleReport, CommandError> {
        let battle = self.pending(id).ok_or(CommandError::UnknownId)?.clone();
        let (fighters, relief) = self.fighters(&battle);
        let mut expected: Vec<SquadId> = fighters.iter().map(|s| s.id).collect();
        expected.sort();
        let mut listed: Vec<SquadId> = result.squads.iter().map(|s| s.id).collect();
        listed.sort();
        if expected != listed
            || result.unlanded.iter().any(|id| !relief.contains(id))
            || result.unlanded.windows(2).any(|p| p[0] >= p[1])
        {
            return Err(CommandError::ResultMismatch);
        }
        if let Site::World(at) = battle.site {
            let world = &self.worlds[at.0 as usize];
            let slots = self.world_field(world, battle.attacker).terrain.obstacles.len();
            if !self.theatre.record(at, slots, &result.destroyed) {
                return Err(CommandError::ResultMismatch);
            }
            self.civilian_harm(at);
            let world = &mut self.worlds[at.0 as usize];
            let allegiance = world.allegiance;
            world.fought_over();
            if world.owner == Some(Side::League) && self.council.active == Some(crate::Directive::SafePassage) {
                world.allegiance = allegiance;
            }
        } else if !result.destroyed.is_empty() {
            return Err(CommandError::ResultMismatch);
        }
        let winner = result.winner;
        let mut report = BattleReport {
            battle: id,
            name: self.battle_name(battle.site),
            site: battle.site,
            attacker: battle.attacker,
            winner,
            squads: vec![],
        };
        for r in &result.squads {
            if result.unlanded.contains(&r.id) {
                // Report every lift, but keep the squad, officer and service record untouched.
                if let Some(s) = self.squad_mut(r.id) {
                    report.squads.push(SquadReport {
                        squad: s.id, side: s.side, name: s.name.clone(), before: s.soldiers, after: s.soldiers,
                        destroyed: false, experience_gained: 0, officer: None,
                    });
                }
                continue;
            }
            let recovered = result.consequences.contains(&Consequence::Recovered { squad: r.id });
            if let Some(entry) = self.apply_squad(r, winner, recovered) {
                report.squads.push(entry);
            }
        }
        report.squads.sort_by_key(|s| s.squad);
        let parts: Vec<Part> = result
            .squads
            .iter()
            .filter_map(|r| {
                let entry = report.squads.iter().find(|s| s.squad == r.id)?;
                entry.officer.map(|(officer, fate)| Part { officer, result: *r, fate })
            })
            .collect();
        self.live_through(&battle, result, &parts);
        for s in &report.squads {
            if let Some((id, fate)) = s.officer && fate != OfficerFate::Killed {
                self.gain(id, s.experience_gained);
            }
        }
        for f in &mut self.fleets {
            f.squads.retain(|s| s.soldiers > 0);
        }
        for w in &mut self.worlds {
            w.garrison.retain(|s| s.soldiers > 0);
        }
        self.pending.retain(|b| b.id != id);
        self.events.push(CampaignEvent::BattleEnded { battle: id, site: battle.site, winner });
        self.fall_back(&battle, winner, &result.consequences, &result.unlanded);
        if let Some(winner) = winner {
            self.blame(&battle, enemy_of(winner));
        }
        self.question_departures(&battle, &parts);
        if self.pending.is_empty() {
            self.finish_turn();
        }
        Ok(report)
    }

    /// Fights the battle `runs` times with other seeds than the real one. Takes a full
    /// headless battle per run, so call it once per battle and keep the answer.
    pub fn forecast(&self, id: BattleId, runs: u32) -> Option<Forecast> {
        let (setup, _) = self.battle_setup(id)?;
        let history = self.battle_history(id);
        let mut seeds = self.draw(Draw::Forecast, id.0);
        let mut forecast = Forecast { league: 0, synod: 0, draws: 0 };
        for _ in 0..runs {
            let mut battle = Battle::new(setup.clone(), seeds.next_u64());
            battle.set_history(history.clone());
            while battle.outcome().is_none() {
                battle.step();
                battle.drain_events();
            }
            match battle.outcome().flatten() {
                Some(Side::League) => forecast.league += 1,
                Some(Side::Synod) => forecast.synod += 1,
                None => forecast.draws += 1,
            }
        }
        Some(forecast)
    }

    /// What `withdraw` would do, or why it isn't possible.
    pub fn withdrawal(&self, side: Side, id: BattleId) -> Result<Withdrawal, CommandError> {
        let battle = self.pending(id).ok_or(CommandError::UnknownId)?;
        let mine = || self.fleets.iter().filter(|f| f.side == side && battle.fleets.contains(&f.id));
        if mine().next().is_none() {
            return Err(CommandError::GarrisonOnly);
        }
        let Site::World(at) = battle.site else {
            return Ok(Withdrawal { to: None, garrison_lost: 0 });
        };
        let to = self.refuge(side, at).ok_or(CommandError::NoEscape)?;
        let world = &self.worlds[at.0 as usize];
        let garrison = if world.owner == Some(side) { world.garrison.len() } else { 0 };
        let room = mine().map(|f| MAX_FLEET_SQUADS.saturating_sub(f.squads.len())).sum();
        Ok(Withdrawal { to: Some(to), garrison_lost: garrison.saturating_sub(room) })
    }

    /// Gives up a pending battle before it starts. The enemy has the field, and pursuit
    /// costs every squad aboard a few soldiers. Finishes the turn after the last battle.
    pub fn withdraw(&mut self, side: Side, id: BattleId) -> Result<(), CommandError> {
        self.withdrawal(side, id)?;
        let battle = self.pending(id).ok_or(CommandError::UnknownId)?.clone();
        for f in self.fleets.iter_mut().filter(|f| f.side == side && battle.fleets.contains(&f.id)) {
            for squad in &mut f.squads {
                if squad.kind.is_vehicle() {
                    squad.condition = (squad.condition - PURSUIT_LOSS).max(squad.condition.min(0.05));
                } else {
                    let lost = (squad.soldiers as f32 * PURSUIT_LOSS).round() as u32;
                    squad.soldiers = squad.soldiers.saturating_sub(lost).max(1);
                }
            }
        }
        let winner = Some(enemy_of(side));
        self.pending.retain(|b| b.id != id);
        self.events.push(CampaignEvent::BattleEnded { battle: id, site: battle.site, winner });
        self.fall_back(&battle, winner, &[], &[]);
        if self.pending.is_empty() {
            self.finish_turn();
        }
        Ok(())
    }

    fn apply_squad(&mut self, r: &sim::SquadResult, winner: Option<Side>, recovered: bool) -> Option<SquadReport> {
        let recovery = match winner {
            Some(side) if side == r.side => RECOVERY_WIN,
            Some(_) => RECOVERY_LOSS,
            None => RECOVERY_DRAW,
        };
        let squad = self.squad_mut(r.id)?;
        let before = squad.soldiers;
        let survivors = r.survivors.max(recovered as u32).min(before);
        let destroyed = survivors == 0;
        let returned = ((before - survivors).saturating_sub(r.captured) as f32 * recovery) as u32;
        squad.soldiers = if destroyed { 0 } else { survivors + returned };
        if squad.kind.is_vehicle() {
            // Keep the remaining share of the hull that entered this fight.
            let hull = squad.condition * r.health;
            squad.condition = if hull > 0.0 { hull.min(1.0) } else { 0.05 };
        }
        let gained = 8 + r.kills * 2 + if winner == Some(r.side) { 8 } else { 0 };
        squad.experience += gained;
        squad.shaken = false;
        let mut entry = SquadReport {
            squad: r.id,
            side: r.side,
            name: squad.name.clone(),
            before,
            after: squad.soldiers,
            destroyed,
            experience_gained: gained,
            officer: None,
        };
        let officer = squad.officer;
        if destroyed {
            self.events.push(CampaignEvent::SquadLost { side: r.side, name: entry.name.clone() });
        }
        // A squad can surrender even when its side ultimately wins the battle.
        entry.officer = officer.map(|id| (id, r.officer));
        Some(entry)
    }

    /// The loser leaves; in a draw the attacker does. A garrison leaves with its fleets if
    /// they have room. Machines already lifted out can also land elsewhere.
    fn fall_back(&mut self, battle: &PendingBattle, winner: Option<Side>, consequences: &[Consequence], unlanded: &[SquadId]) {
        // Fleets that lost their last squad.
        self.drop_empty_fleets();
        let Site::World(at) = battle.site else {
            // Both turn back; only a winner presses on next turn.
            for f in self.fleets.iter_mut().filter(|f| battle.fleets.contains(&f.id)) {
                if winner != Some(f.side) {
                    f.order = FleetOrder::Hold;
                }
            }
            return;
        };
        let loser = winner.map_or(battle.attacker, enemy_of);
        let refuge = self.refuge(loser, at);
        let owner_lost = self.worlds[at.0 as usize].owner == Some(loser);
        let mut stranded = if owner_lost {
            std::mem::take(&mut self.worlds[at.0 as usize].garrison)
        } else {
            vec![]
        };
        for i in 0..self.fleets.len() {
            let f = &mut self.fleets[i];
            if f.side != loser || !battle.fleets.contains(&f.id) {
                continue;
            }
            f.order = FleetOrder::Hold;
            match refuge {
                Some(to) => {
                    while f.squads.len() < MAX_FLEET_SQUADS && let Some(squad) = stranded.pop() {
                        f.squads.push(squad);
                    }
                    f.at = to;
                    self.events.push(CampaignEvent::FleetRetreated { fleet: f.id, from: at, to });
                }
                None => stranded.append(&mut f.squads),
            }
        }
        // Surrendered fleets no longer take up a fleet slot.
        self.drop_empty_fleets();
        for squad in stranded {
            // A lift still airborne is not part of a surrender on the ground.
            // If there is no berth, disband it but leave its officer in reserve.
            if unlanded.contains(&squad.id) {
                if let Some((_, _, roster)) = self.recovery_roster(loser, at, refuge) {
                    roster.push(squad);
                } else {
                    self.events.push(CampaignEvent::SquadLost { side: squad.side, name: squad.name });
                }
                continue;
            }
            if consequences.contains(&Consequence::Recovered { squad: squad.id }) {
                let (id, name) = (squad.id, squad.name.clone());
                if let Some((to, fleet, roster)) = self.recovery_roster(loser, at, refuge) {
                    roster.push(squad);
                    self.events.push(CampaignEvent::WalkerRerouted {
                        battle: battle.id, squad: id, side: loser, name, from: at, to, fleet,
                    });
                    continue;
                }
                self.events.push(CampaignEvent::WalkerUnberthed {
                    battle: battle.id, squad: id, side: loser, name, from: at,
                });
            }
            self.events.push(CampaignEvent::SquadLost { side: squad.side, name: squad.name });
            if let Some(id) = squad.officer {
                self.officer_fate(id, OfficerFate::Captured, Some(battle.site));
            }
        }
    }

    /// Find a safe berth without changing the lineup of another pending battle. Prefer a
    /// friendly garrison, then an existing fleet, and only then form a fleet at home.
    fn recovery_roster(
        &mut self,
        side: Side,
        lost: WorldId,
        refuge: Option<WorldId>,
    ) -> Option<(WorldId, Option<FleetId>, &mut Vec<Squad>)> {
        let safe = |at| {
            at != lost
                && !self.pending.iter().any(|b| b.site == Site::World(at))
                && !self.fleets.iter().any(|f| f.at == at && f.side != side)
        };
        let home = self.worlds.iter()
            .filter(|w| w.owner == Some(side) && w.occupation.is_none() && safe(w.id))
            .map(|w| (w.garrison.len() + w.building.len() >= MAX_GARRISON, !w.yard_works(), w.id))
            .min();
        if let Some((false, _, at)) = home {
            return Some((at, None, &mut self.worlds[at.0 as usize].garrison));
        }
        let fleet = self.fleets.iter().enumerate()
            .filter(|(_, f)| f.side == side && f.squads.len() < MAX_FLEET_SQUADS && safe(f.at))
            .filter(|(_, f)| !self.pending.iter().any(|b| b.fleets.contains(&f.id)))
            .filter(|(_, f)| self.worlds[f.at.0 as usize].owner != Some(enemy_of(side)))
            .min_by_key(|(_, f)| (Some(f.at) != refuge, f.id));
        if let Some((i, _)) = fleet {
            let f = &mut self.fleets[i];
            return Some((f.at, Some(f.id), &mut f.squads));
        }
        if self.fleets.iter().filter(|f| f.side == side).count() >= MAX_FLEETS {
            return None;
        }
        let (_, _, at) = home?;
        self.add_fleet(side, at, vec![]);
        self.fleets.last_mut().map(|f| (at, Some(f.id), &mut f.squads))
    }

    /// An adjacent world without enemies: own before neutral, supplied before cut off.
    fn refuge(&self, side: Side, from: WorldId) -> Option<WorldId> {
        let network = self.supply_network(side);
        self.neighbours(from)
            .into_iter()
            .filter(|&w| self.worlds[w.0 as usize].owner != Some(enemy_of(side)))
            .filter(|&w| !self.fleets.iter().any(|f| f.at == w && f.side != side))
            .min_by_key(|&w| {
                let i = w.0 as usize;
                (!network[i], self.worlds[i].owner != Some(side), !self.worlds[i].yard_works(), w)
            })
    }

    pub(crate) fn drop_empty_fleets(&mut self) {
        for f in self.fleets.extract_if(.., |f| f.squads.is_empty()) {
            self.events.push(CampaignEvent::FleetLost { side: f.side, name: f.name });
        }
    }

    pub(crate) fn squad_mut(&mut self, id: SquadId) -> Option<&mut Squad> {
        self.all_squads_mut().find(|s| s.id == id)
    }
    pub(crate) fn squad_of(&mut self, officer: OfficerId) -> Option<&mut Squad> {
        self.all_squads_mut().find(|s| s.officer == Some(officer))
    }
    fn all_squads_mut(&mut self) -> impl Iterator<Item = &mut Squad> {
        self.fleets
            .iter_mut()
            .flat_map(|f| &mut f.squads)
            .chain(self.worlds.iter_mut().flat_map(|w| &mut w.garrison))
    }
}

fn ground(kind: WorldKind) -> Ground {
    match kind {
        WorldKind::Ocean => Ground::Ocean,
        WorldKind::Furnace => Ground::Furnace,
        WorldKind::Colony => Ground::Colony,
        WorldKind::Mine => Ground::Mine,
        WorldKind::Relay => Ground::Relay,
        WorldKind::Ruin => Ground::Ruin,
    }
}
