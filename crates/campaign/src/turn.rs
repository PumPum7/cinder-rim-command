//! Ending a turn: movement, meetings, then upkeep once every battle is settled.
use crate::campaign::{Campaign, Draw, capital};
use crate::rules::*;
use crate::types::*;
use sim::{Side, SquadId, UnitKind};

const SIDES: [Side; 2] = [Side::League, Side::Synod];

pub(crate) fn recover_wound(officer: &mut Officer, events: &mut Vec<CampaignEvent>) {
    if let OfficerStatus::Wounded { turns } = &mut officer.status {
        if *turns > 1 {
            *turns -= 1;
        } else {
            officer.status = OfficerStatus::Active;
            events.push(CampaignEvent::OfficerReturned { officer: officer.id });
        }
    }
}

impl Campaign {
    /// Plans for the automated sides, moves every fleet at once and starts battles where
    /// they meet. Without battles the turn finishes at once.
    pub fn end_turn(&mut self) -> Result<(), CommandError> {
        self.orders_phase()?;
        self.settle_stories();
        self.settle_open();
        for side in SIDES {
            if self.player != Some(side) {
                self.plan_turn(side);
            }
        }
        self.apply_feint_returns();
        self.move_fleets();
        self.fight_orbits();
        self.settle_directive();
        self.observe_front();
        self.phase = Phase::Battles;
        if self.pending.is_empty() {
            self.finish_turn();
        }
        Ok(())
    }

    fn move_fleets(&mut self) {
        let next: Vec<Option<WorldId>> = self
            .fleets
            .iter()
            .map(|f| match f.order {
                _ if f.stalled => None,
                FleetOrder::Move(to) => self.route(f.side, f.at, to)?.first().copied(),
                _ => None,
            })
            .collect();

        // Fleets crossing the same lane in opposite directions stop each other.
        let mut stopped: Vec<bool> = self.fleets.iter_mut().map(|f| std::mem::take(&mut f.stalled)).collect();
        let heading = |c: &Self, side, from, to| {
            (0..c.fleets.len())
                .filter(|&i| c.fleets[i].side == side && c.fleets[i].at == from && next[i] == Some(to))
                .collect::<Vec<_>>()
        };
        for lane in self.lanes.clone() {
            for (from, to) in [(lane.a, lane.b), (lane.b, lane.a)] {
                let league = heading(self, Side::League, from, to);
                let synod = heading(self, Side::Synod, to, from);
                if league.is_empty() || synod.is_empty() {
                    continue;
                }
                let mut fleets = vec![];
                for i in league.into_iter().chain(synod) {
                    stopped[i] = true;
                    fleets.push(self.fleets[i].id);
                }
                let league_attacks = self.draw(Draw::Meeting, fleets[0].0).chance(0.5);
                let (attacker, site) = if league_attacks {
                    (Side::League, Site::Lane { from, to })
                } else {
                    (Side::Synod, Site::Lane { from: to, to: from })
                };
                self.start_battle(site, attacker, fleets);
            }
        }
        let engaged = |c: &Self, id| c.pending.iter().any(|b| b.fleets.contains(&id));

        let mut arrived = vec![false; self.fleets.len()];
        for i in 0..self.fleets.len() {
            let Some(to) = next[i].filter(|_| !stopped[i]) else { continue };
            let f = &mut self.fleets[i];
            let from = std::mem::replace(&mut f.at, to);
            if f.order == FleetOrder::Move(to) {
                f.order = FleetOrder::Hold;
            }
            arrived[i] = true;
            self.events.push(CampaignEvent::FleetMoved { fleet: f.id, from, to });
        }

        // Patrols join the defence of a neighbour unless their own post is attacked.
        let attacked = |c: &Self, at: WorldId, side| {
            c.fleets.iter().any(|f| f.side != side && f.at == at && !engaged(c, f.id))
        };
        let calls: Vec<(usize, WorldId)> = (0..self.fleets.len())
            .filter(|&i| matches!(self.fleets[i].order, FleetOrder::Patrol | FleetOrder::Hold))
            .filter(|&i| !arrived[i] && !stopped[i])
            .filter(|&i| !attacked(self, self.fleets[i].at, self.fleets[i].side))
            .filter(|&i| self.worlds[self.fleets[i].at.0 as usize].owner == Some(self.fleets[i].side))
            .filter_map(|i| {
                let f = &self.fleets[i];
                let to = self.neighbours(f.at).into_iter().find(|&w| {
                    self.worlds[w.0 as usize].owner == Some(f.side) && attacked(self, w, f.side)
                })?;
                Some((i, to))
            })
            .collect();
        let mut responses = vec![];
        for (i, to) in calls {
            if self.answers_call(i, to) {
                responses.push((i, to));
            }
        }
        for (i, to) in responses {
            let f = &mut self.fleets[i];
            let from = std::mem::replace(&mut f.at, to);
            self.events.push(CampaignEvent::PatrolResponded { fleet: f.id, from, to });
        }

        for w in 0..self.worlds.len() {
            let at = WorldId(w as u32);
            let here: Vec<usize> = (0..self.fleets.len())
                .filter(|&i| self.fleets[i].at == at && !engaged(self, self.fleets[i].id))
                .collect();
            let present = |side| here.iter().any(|&i| self.fleets[i].side == side);
            let garrisoned = |side| self.worlds[w].owner == Some(side) && !self.worlds[w].garrison.is_empty();
            let meeting = SIDES.iter().any(|&s| present(s) && (present(enemy_of(s)) || garrisoned(enemy_of(s))));
            if !meeting {
                continue;
            }
            let attacker = match self.worlds[w].owner {
                Some(owner) => enemy_of(owner),
                None => {
                    let waiting = |side| here.iter().any(|&i| self.fleets[i].side == side && !arrived[i]);
                    match (waiting(Side::League), waiting(Side::Synod)) {
                        (true, false) => Side::Synod,
                        (false, true) => Side::League,
                        _ if self.draw(Draw::Meeting, 1000 + at.0).chance(0.5) => Side::League,
                        _ => Side::Synod,
                    }
                }
            };
            let fleets = here.iter().map(|&i| self.fleets[i].id).collect();
            self.start_battle(Site::World(at), attacker, fleets);
        }
    }

    fn start_battle(&mut self, site: Site, attacker: Side, mut fleets: Vec<FleetId>) {
        let id = BattleId(self.next_battle);
        self.next_battle += 1;
        fleets.sort();
        self.pending.push(PendingBattle { id, site, attacker, fleets });
        self.events.push(CampaignEvent::BattleJoined { battle: id, site, attacker });
    }

    /// Runs after the last battle of the turn.
    pub(crate) fn finish_turn(&mut self) {
        self.council.active = None;
        self.repair_ships();
        self.take_worlds();
        self.advance_compacts();
        self.settle_homefront();
        self.run_industry();
        if self.turn.is_multiple_of(MERCY_FADES) {
            for m in &mut self.mercy {
                *m -= m.signum();
            }
        }
        let unpaid = SIDES.map(|side| self.supply_side(side));
        // The last wrecked turn still costs production and repairs.
        for w in &mut self.worlds {
            w.wrecked = w.wrecked.saturating_sub(1);
        }
        self.break_up_remnants();
        self.heal_officers();
        self.finish_builds();
        self.fill_commands();
        if let Some(outcome) = self.check_end() {
            self.phase = Phase::Over(outcome);
            self.events.push(CampaignEvent::Ended(outcome));
            return;
        }
        // Reserve any proposed prisoner swap before the other side pays ransoms.
        let first = self.player.unwrap_or(Side::League);
        for side in [first, enemy_of(first)] {
            self.raise_dilemmas(side, unpaid[side as usize]);
        }
        // Officers who came home or lost a post may be needed at once.
        self.fill_commands();
        self.turn += 1;
        self.phase = Phase::Orders;
        self.events.push(CampaignEvent::TurnStarted { turn: self.turn });
        self.open_stories();
    }

    /// A world falls to fleets that are alone there for long enough. A garrison keeps it.
    fn take_worlds(&mut self) {
        let conquest = SIDES.map(|s| self.conquest_allegiance(s));
        let protected: Vec<_> = self.worlds.iter()
            .map(|w| SIDES.map(|s| self.honours_neutrality(s, w.id)))
            .collect();
        for w in &mut self.worlds {
            let side_here = |side| self.fleets.iter().any(|f| f.at == w.id && f.side == side);
            let alone = match (side_here(Side::League), side_here(Side::Synod)) {
                (true, false) => Some(Side::League),
                (false, true) => Some(Side::Synod),
                _ => None,
            };
            let Some(by) = alone.filter(|&by| {
                w.owner != Some(by) && w.garrison.is_empty() && !protected[w.id.0 as usize][by as usize]
            }) else {
                w.occupation = None;
                continue;
            };
            let turns = match w.occupation {
                Some(o) if o.by == by => o.turns_left,
                _ => w.occupation_duration(),
            };
            if turns > 1 {
                w.occupation = Some(Occupation { by, turns_left: turns - 1 });
                self.events.push(CampaignEvent::WorldOccupied { world: w.id, by, turns_left: turns - 1 });
                continue;
            }
            let from = w.owner.replace(by);
            self.homefront.handover(w.id);
            w.allegiance = if from.is_some() { conquest[by as usize] } else { 55 };
            w.fortified = false;
            w.occupation = None;
            w.building.clear();
            w.unrest = UNREST;
            self.events.push(CampaignEvent::WorldTaken { world: w.id, by, from });
        }
    }

    /// Income, upkeep, replacements and starvation. Returns the upkeep nobody could pay.
    fn supply_side(&mut self, side: Side) -> u32 {
        let s = side as usize;
        let (income, upkeep) = (self.materiel[s] + self.output(side), self.upkeep(side));
        let mut funds = income.saturating_sub(upkeep);
        let network = self.supply_network(side);
        for w in self.worlds.iter_mut().filter(|w| w.owner == Some(side)) {
            w.settle_population(self.turn, network[w.id.0 as usize]);
            w.unrest = w.unrest.saturating_sub(1);
        }
        for i in 0..self.fleets.len() {
            let f = &self.fleets[i];
            if f.side != side {
                continue;
            }
            if self.in_supply(side, f.at) {
                // A blockade has already cost stores. Don't immediately refill them.
                if !self.blockaded(f) {
                    self.fleets[i].supply = MAX_SUPPLY;
                }
                continue;
            }
            let f = &mut self.fleets[i];
            if f.supply > 0 {
                f.supply -= 1;
            } else {
                self.events.push(CampaignEvent::FleetStarving { fleet: f.id });
                for squad in &mut f.squads {
                    if squad.kind.is_vehicle() {
                        squad.condition = (squad.condition - STARVATION).max(squad.condition.min(0.1));
                    } else {
                        let lost = (squad.soldiers as f32 * STARVATION).ceil() as u32;
                        squad.soldiers = squad.soldiers.saturating_sub(lost);
                    }
                }
            }
        }

        // Fleets at the front and at home draw replacements before garrisons do.
        let yards: Vec<bool> = self.worlds.iter().map(|w| w.yard_works()).collect();
        for f in self.fleets.iter_mut().filter(|f| f.side == side) {
            if f.hungry > 0 {
                f.hungry -= 1;
                continue;
            }
            if !network[f.at.0 as usize] {
                continue;
            }
            for squad in &mut f.squads {
                repair(squad, yards[f.at.0 as usize], &mut funds);
            }
        }
        for w in self.worlds.iter_mut().filter(|w| w.owner == Some(side) && network[w.id.0 as usize]) {
            let works = w.yard_works();
            for squad in &mut w.garrison {
                repair(squad, works, &mut funds);
            }
        }
        self.materiel[s] = funds;
        upkeep.saturating_sub(income)
    }

    /// Squads too small to fight join another of their kind; their officers go to the reserve.
    fn break_up_remnants(&mut self) {
        let lists = self
            .fleets
            .iter_mut()
            .map(|f| &mut f.squads)
            .chain(self.worlds.iter_mut().map(|w| &mut w.garrison));
        for list in lists {
            let small = |s: &mut Squad| !s.kind.is_vehicle() && s.strength() < DISBAND_BELOW;
            for mut gone in list.extract_if(.., small).collect::<Vec<_>>() {
                for squad in list.iter_mut().filter(|s| s.kind == gone.kind) {
                    let room = squad.full_soldiers().saturating_sub(squad.soldiers).min(gone.soldiers);
                    squad.soldiers += room;
                    gone.soldiers -= room;
                }
                self.events.push(CampaignEvent::SquadDisbanded { side: gone.side, name: gone.name });
            }
        }
        self.drop_empty_fleets();
    }

    fn heal_officers(&mut self) {
        for o in &mut self.officers {
            match &mut o.status {
                OfficerStatus::Wounded { .. } => recover_wound(o, &mut self.events),
                OfficerStatus::Captive { turns } => *turns += 1,
                OfficerStatus::Active | OfficerStatus::Dead => {}
            }
        }
    }

    fn finish_builds(&mut self) {
        for w in 0..self.worlds.len() {
            let Some(side) = self.worlds[w].owner else { continue };
            for b in &mut self.worlds[w].building {
                b.turns_left = b.turns_left.saturating_sub(1);
            }
            let ready: Vec<UnitKind> =
                self.worlds[w].building.extract_if(.., |b| b.turns_left == 0).map(|b| b.kind).collect();
            for kind in ready {
                let known = self.officers.len();
                let squad = self.new_squad(side, kind);
                for o in &mut self.officers[known..] {
                    o.raised_at = Some(WorldId(w as u32));
                    o.history.iter_mut().for_each(|m| m.site = Some(Site::World(WorldId(w as u32))));
                }
                self.events.push(CampaignEvent::SquadRaised { squad: squad.id, world: WorldId(w as u32) });
                self.worlds[w].garrison.push(squad);
            }
        }
    }

    /// Every squad without an officer gets one.
    fn fill_commands(&mut self) {
        let vacant: Vec<(SquadId, Side, UnitKind)> =
            self.squads().filter(|s| s.officer.is_none()).map(|s| (s.id, s.side, s.kind)).collect();
        for (id, side, kind) in vacant {
            let officer = self.assign_officer(side, kind);
            if let Some(squad) = self.squad_mut(id) {
                squad.officer = Some(officer);
            }
        }
    }

    fn check_end(&mut self) -> Option<Outcome> {
        let mut beaten = [None; 2];
        for side in SIDES {
            let s = side as usize;
            let held = self.worlds[capital(side).0 as usize].owner == Some(enemy_of(side));
            self.capital_lost[s] = if held { self.capital_lost[s] + 1 } else { 0 };
            if self.capital_lost[s] >= CAPITAL_HOLD_TURNS {
                beaten[s] = Some(EndCause::CapitalHeld);
            } else if held {
                let turns_left = CAPITAL_HOLD_TURNS - self.capital_lost[s];
                self.events.push(CampaignEvent::CapitalFallen { side, turns_left });
            }
            let taken = self.worlds.iter().filter(|w| w.owner == Some(enemy_of(side))).count();
            if taken >= DOMINION {
                beaten[s] = Some(EndCause::Dominion);
            }
            let has_yard = self.worlds.iter().any(|w| w.owner == Some(side) && w.yard);
            if !has_yard && !self.squads().any(|q| q.side == side) {
                beaten[s] = Some(EndCause::ArmyDestroyed);
            }
        }
        match beaten {
            [Some(cause), None] => Some(Outcome { winner: Some(Side::Synod), cause }),
            [None, Some(cause)] => Some(Outcome { winner: Some(Side::League), cause }),
            [Some(cause), Some(_)] => Some(Outcome { winner: None, cause }),
            // Completing talks on the last turn counts before the economic tiebreak.
            [None, None] if self.peace_winner().is_some() => {
                Some(Outcome { winner: self.peace_winner(), cause: EndCause::Concord })
            }
            [None, None] if self.turn >= TURN_LIMIT => {
                let [league, synod] = SIDES.map(|s| self.output(s) as f32);
                let winner = if league >= synod * EXHAUSTION_LEAD {
                    Some(Side::League)
                } else if synod >= league * EXHAUSTION_LEAD {
                    Some(Side::Synod)
                } else {
                    None
                };
                Some(Outcome { winner, cause: EndCause::Exhaustion })
            }
            [None, None] => None,
        }
    }
}

/// Spends `funds` on one turn of replacements for one squad.
fn repair(squad: &mut Squad, yard: bool, funds: &mut u32) {
    let refit = refit(squad.side);
    if squad.kind.is_vehicle() {
        if yard && squad.condition < 1.0 && refit.hull_cost <= *funds {
            *funds -= refit.hull_cost;
            squad.condition = (squad.condition + refit.hull).min(1.0);
        }
        return;
    }
    if !yard && !refit.anywhere {
        return;
    }
    let missing = squad.full_soldiers().saturating_sub(squad.soldiers);
    let gain = missing.min(refit.soldiers).min(*funds * refit.soldiers_per_materiel);
    *funds -= gain.div_ceil(refit.soldiers_per_materiel);
    // Replacements are green, so experience is diluted.
    squad.experience = squad.experience * squad.soldiers / (squad.soldiers + gain / 2).max(1);
    squad.soldiers += gain;
}
