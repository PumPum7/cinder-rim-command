//! Timed relief, supporting fire and battlefield damage. Breakwater adds its own kits.
use crate::api::*;
use crate::battle::Battle;
use crate::field;
use crate::types::*;

#[cfg(test)]
mod tests;

const SECOND: u32 = TICKS_PER_SECOND;
const FIRST: u32 = 18 * SECOND;
const PERIOD: u32 = 32 * SECOND;
const WARNING: u32 = 6 * SECOND;
const RADIUS: f32 = 16.0;

pub(crate) fn arrival(id: SquadId) -> Option<u32> {
    let seconds = match id.0 {
        6 => 30,
        106 => 40,
        7 => 60,
        107 => 70,
        _ => return None,
    };
    Some(seconds * SECOND)
}

#[derive(Clone, Copy)]
pub(crate) struct Strike {
    side: Side,
    pos: Pos,
    lands: u32,
}

enum Kit {
    Strider,
    Pathfinder,
}

fn kit(id: SquadId) -> Option<Kit> {
    match id.0 {
        4 | 104 => Some(Kit::Strider),
        6 | 106 => Some(Kit::Pathfinder),
        _ => None,
    }
}

/// Breakwater deploys lighter equipment, without changing how either unit takes orders.
pub(crate) fn loadout(id: SquadId, mut stats: UnitStats) -> UnitStats {
    match kit(id) {
        Some(Kit::Strider) => {
            stats.speed *= 1.55;
            stats.health *= 0.75;
            stats.armour *= 0.7;
            stats.sight += 12.0;
            stats.range -= 5.0;
        }
        Some(Kit::Pathfinder) => {
            stats.speed *= 1.35;
            stats.health *= 0.9;
            stats.armour *= 0.5;
            stats.sight += 15.0;
            stats.range -= 6.0;
        }
        None => {}
    }
    stats
}

impl Battle {
    /// Alternate equipment shown on the roster and by the model loader.
    pub fn variant(&self, id: SquadId) -> Option<&'static str> {
        if self.highwater() {
            return match self.squad(id)?.setup.kind {
                UnitKind::Walker => Some("Bastion"),
                UnitKind::Siege => Some("Howitzer"),
                _ => None,
            };
        }
        if !self.descent {
            return None;
        }
        Some(match kit(id)? {
            Kit::Strider => "Strider",
            Kit::Pathfinder => "Pathfinder",
        })
    }

    pub fn in_reserve(&self, id: SquadId) -> bool {
        self.arrival_tick(id).is_some()
    }

    /// Absolute tick of the landing, only while the flight is still inbound.
    pub fn arrival_tick(&self, id: SquadId) -> Option<u32> {
        self.squad(id)?.arrival
    }

    /// The original obstacle slot stays in the terrain after the wall is lost.
    pub fn cover_destroyed(&self, index: usize) -> bool {
        self.terrain.obstacles.get(index).is_some_and(|o| o.radius == 0.0)
    }

    /// A designated tall structure remains identifiable even in ruins.
    pub fn is_structure(&self, index: usize) -> bool {
        self.terrain.obstacles.get(index).is_some_and(|o| o.tall) && self.operations.structures.contains(&index)
    }

    pub fn orbital_support(&self) -> [bool; 2] {
        self.operations.orbital
    }

    /// Run before perception so all squads see the arrival and new terrain together.
    pub(crate) fn advance_descent(&mut self) {
        for i in 0..self.squads.len() {
            if self.squads[i].arrival == Some(self.tick) {
                let s = &mut self.squads[i];
                s.arrival = None;
                let (squad, pos) = (s.setup.id, s.setup.pos);
                self.emit(EventKind::Reinforced { squad, pos });
            }
        }
        if let Some(strike) = self.strike.take_if(|strike| strike.lands == self.tick) {
            self.impact(strike);
        }
        if self.tick < FIRST || !(self.tick - FIRST).is_multiple_of(PERIOD) || self.tick + WARNING > self.time_limit {
            return;
        }
        let volley = (self.tick - FIRST) / PERIOD;
        let side = self.orbital_order[(volley % 2) as usize];
        if self.operations.orbital[side as usize]
            && let Some(pos) = self.orbital_target(side)
        {
            let lands = self.tick + WARNING;
            self.strike = Some(Strike { side, pos, lands });
            self.emit(EventKind::OrbitalWarning { side, pos, lands, radius: RADIUS });
        }
    }

    /// Pick the most crowded enemy position, preferring intact emplacements. Lock
    /// the location, not the unit: both armies can leave before the round arrives.
    fn orbital_target(&self, side: Side) -> Option<Pos> {
        let targets: Vec<_> = self
            .squads
            .iter()
            .enumerate()
            .filter(|(i, s)| self.on_field(*i) && s.setup.side != side && !s.routed)
            .map(|(_, s)| s.centre())
            .collect();
        targets.iter().copied().max_by_key(|&pos| {
            let squads = targets.iter().filter(|&&p| p.distance(pos) < RADIUS).count();
            let walls = self
                .terrain
                .obstacles
                .iter()
                .filter(|o| !o.tall && o.radius > 0.0 && o.pos.distance(pos) < RADIUS)
                .count();
            2 * squads + walls
        })
    }

    fn impact(&mut self, strike: Strike) {
        let Strike { side, pos, .. } = strike;
        self.emit(EventKind::OrbitalImpact { side, pos, radius: RADIUS });
        self.destroy_cover(pos, RADIUS, true);
        self.air_blast(pos, RADIUS, 54.0, 0.8, None);
    }

    /// Both kinds of air support are blocked by intact piers, but only
    /// close-support pilots can withhold fire on friendlies in the lane.
    pub(crate) fn air_blast(&mut self, pos: Pos, radius: f32, damage: f32, pressure: f32, protected: Option<Side>) {
        for i in 0..self.squads.len() {
            if !self.on_field(i) || self.screened(i) || protected == Some(self.squads[i].setup.side) {
                continue;
            }
            let stats = self.squads[i].setup.stats;
            let mut exposure = 0.0_f32;
            for k in 0..self.squads[i].soldiers.len() {
                let m = &self.squads[i].soldiers[k];
                let distance = (pos.distance(m.pos) - stats.radius).max(0.0);
                if m.health <= 0.0 || distance >= radius || !field::can_see(&self.terrain, pos, m.pos) {
                    continue;
                }
                let scale = 1.0 - 0.8 * distance / radius;
                exposure = exposure.max(scale);
                self.wound(None, i, k, damage * scale * (1.0 - stats.armour), 1.0);
            }
            if exposure > 0.0 {
                self.state[i].shot_at = Some(self.tick);
                if !self.is_vehicle(i) {
                    let s = &mut self.squads[i];
                    s.suppression = (s.suppression + exposure * pressure).min(1.0);
                }
            }
        }
    }

    /// Remove cover before calculating splash so only intact structures block damage.
    /// Orbital fire also clears low walls; siege blasts breach designated structures only.
    pub(crate) fn destroy_cover(&mut self, pos: Pos, radius: f32, orbital: bool) {
        if !orbital && self.operations.structures.is_empty() {
            return;
        }
        let mut changed = false;
        let mut breached = false;
        for index in 0..self.terrain.obstacles.len() {
            let o = self.terrain.obstacles[index];
            if o.radius == 0.0 {
                continue;
            }
            let hit = if o.tall {
                self.is_structure(index) && o.pos.distance(pos) <= radius + o.radius
            } else {
                orbital && o.pos.distance(pos) <= radius
            };
            if hit {
                self.terrain.obstacles[index].radius = 0.0;
                self.destroyed.push(index);
                self.emit(EventKind::CoverDestroyed { index: index as u32, pos: o.pos });
                changed = true;
                breached |= o.tall;
            }
        }
        if changed {
            self.reopen_paths(breached);
        }
    }

    fn reopen_paths(&mut self, breached: bool) {
        // Only a tall breach changes the walker grid. Even routed squads need
        // their cached route refreshed.
        if breached {
            self.walker_nav.rebuild(&self.terrain);
        }
        self.infantry_nav.rebuild(&self.terrain);
        self.vehicle_nav.rebuild(&self.terrain);
        for i in 0..self.state.len() {
            if !self.on_field(i) || (!breached && self.kind(i) == UnitKind::Walker) {
                continue;
            }
            let st = &self.state[i];
            let path = st.goal.map(|goal| self.nav(i).path(&self.terrain, st.anchor, goal));
            let st = &mut self.state[i];
            if let Some(path) = path {
                st.path = path;
            }
            st.detour.fill(None);
            st.shelter = None;
            st.fresh = true;
        }
    }
}
