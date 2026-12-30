//! One clash from first contact to break-off. Integer arithmetic throughout, so the same
//! initial conditions rebuild the same clash on every machine.
use super::*;

/// Start of each stage, in milliseconds.
pub(super) const EXCHANGE: u32 = 11_000;
pub(super) const MELEE: u32 = 34_000;
const CEASEFIRE: u32 = 56_000;
/// Length of the last stage.
pub(super) const BREAKOFF: u32 = 8_000;
const STEP: u32 = 250;
/// Percent of the enemy's remaining hull needed to control the orbit.
const CONTROL: u32 = 120;
/// Percent of full hull below which a ship can be boarded.
const BOARDABLE: i32 = 40;

struct Gun {
    kind: StrikeKind,
    shots: u8,
    damage: i32,
    reload: u32,
    flight: u32,
    /// Preference for each class, in the order of `ShipClass`.
    targets: [u32; 5],
}

fn gun(class: ShipClass) -> Gun {
    let (kind, shots, damage, reload, flight, targets) = match class {
        ShipClass::Flagship => (StrikeKind::Broadside, 6, 6, 4000, 900, [5, 5, 3, 1, 1]),
        ShipClass::Frigate => (StrikeKind::Lance, 2, 13, 3500, 350, [3, 5, 3, 1, 1]),
        ShipClass::Escort => (StrikeKind::Flak, 4, 3, 2500, 500, [1, 2, 2, 6, 6]),
        ShipClass::Fighters => (StrikeKind::Guns, 4, 3, 2000, 400, [1, 1, 2, 5, 7]),
        ShipClass::Bombers => (StrikeKind::Torpedo, 2, 27, 7000, 2600, [7, 4, 2, 0, 0]),
    };
    Gun { kind, shots, damage, reload, flight, targets }
}

/// Percent of normal damage dealt.
fn attack(stance: Stance, against: Stance, melee: bool) -> i32 {
    let base = match (stance, melee) {
        (Stance::Line, _) => 104,
        (Stance::Press, false) => 105,
        (Stance::Press, true) => 122,
        (Stance::Screen, _) => 90,
        (Stance::Standoff, false) => 122,
        (Stance::Standoff, true) => 90,
    };
    base + if stance.beats() == Some(against) { 14 } else { 0 }
}

/// Percent of normal damage taken.
fn exposure(stance: Stance) -> i32 {
    match stance {
        Stance::Line => 100,
        Stance::Press => 113,
        Stance::Screen => 87,
        Stance::Standoff => 103,
    }
}

/// The highest rank commands a side.
pub(super) fn leader(fleets: &[OrbitFleet], side: Side) -> Option<&OrbitFleet> {
    fleets.iter().filter(|f| f.side == side).max_by_key(|f| (f.rank, std::cmp::Reverse(f.id)))
}

struct Clash {
    stances: [Stance; 2],
    fleets: Vec<OrbitFleet>,
    ships: Vec<OrbitShip>,
    hull: Vec<i32>,
    /// When each ship can fire again.
    ready: Vec<u32>,
    strikes: Vec<Strike>,
    /// Strikes still in flight, as (impact, index).
    flying: Vec<(u32, usize)>,
    moments: Vec<Moment>,
    rng: Rng,
}

pub(super) fn fight(
    battle: BattleId, site: Site, turn: u32, seed: u64, stances: [Stance; 2], fleets: Vec<OrbitFleet>,
) -> OrbitReport {
    let mut ships = vec![];
    for f in &fleets {
        for (slot, class) in ROSTER.into_iter().enumerate() {
            let before = f.hulls[slot];
            ships.push(OrbitShip {
                fleet: f.id,
                side: f.side,
                class,
                name: ship_name(f.side, f.id, slot),
                max: class.hull(f.side),
                before,
                after: before,
                fate: if before == 0 { ShipFate::Absent } else { ShipFate::Fighting },
                left: (before == 0).then_some(0),
            });
        }
    }
    let mut c = Clash {
        stances,
        hull: ships.iter().map(|s| s.before as i32).collect(),
        ready: vec![0; ships.len()],
        ships,
        fleets,
        strikes: vec![],
        flying: vec![],
        moments: vec![],
        rng: Rng::new(seed),
    };
    c.open();
    let mut t = EXCHANGE - 2 * STEP;
    let mut melee = false;
    while t < CEASEFIRE {
        c.land(t);
        c.withdraw(t);
        if SIDES.iter().any(|&s| c.remaining(s) == 0) {
            break;
        }
        if t >= MELEE && !melee {
            melee = true;
            c.say(t, "The lines meet. Boarding craft stand ready.".into());
        }
        c.fire(t);
        t += STEP;
    }
    c.land(u32::MAX);
    c.strikes.sort_by_key(|s| s.at);
    let last = c.strikes.iter().map(|s| s.impact).max().unwrap_or(0).max(t);
    let [league, synod] = SIDES.map(|s| c.remaining(s));
    let control = if league > 0 && league * 100 >= synod * CONTROL {
        Some(Side::League)
    } else if synod > 0 && synod * 100 >= league * CONTROL {
        Some(Side::Synod)
    } else {
        None
    };
    for (ship, hull) in c.ships.iter_mut().zip(&c.hull) {
        ship.after = *hull as u16;
    }
    // Prize crews strip captured ships for spares.
    for s in c.strikes.iter().filter(|s| s.result == Impact::Captured) {
        let prize = c.ships[s.to].max / 6;
        let captor = &mut c.ships[s.from];
        if captor.after > 0 {
            captor.after = (captor.after + prize).min(captor.max);
        }
    }
    let mut report = OrbitReport {
        battle, site, turn, stances, seed, control,
        fleets: c.fleets,
        ships: c.ships,
        strikes: c.strikes,
        moments: c.moments,
        duration: last + BREAKOFF,
    };
    report.moments.push(Moment { at: last, text: report.headline() });
    report.moments.sort_by_key(|m| m.at);
    report
}

impl Clash {
    fn say(&mut self, at: u32, text: String) {
        self.moments.push(Moment { at, text });
    }

    fn open(&mut self) {
        for (side, at) in SIDES.into_iter().zip([600, 4600]) {
            if let Some(f) = leader(&self.fleets, side) {
                let stance = self.stances[side as usize].label();
                self.moments.push(Moment { at, text: format!("{}, {}. Stance: {stance}.", f.admiral_name, f.name) });
            }
        }
        for i in 0..self.ships.len() {
            let range = match self.ships[i].class {
                ShipClass::Flagship | ShipClass::Frigate => 0,
                ShipClass::Bombers => 1500,
                ShipClass::Fighters => 2500,
                ShipClass::Escort => 3500,
            };
            // A cunning admiral opens fire first.
            let slow = (100 - self.lead(i).cunning as u32) * 10;
            self.ready[i] = EXCHANGE + range + slow + self.roll(1500);
        }
    }

    fn roll(&mut self, below: u32) -> u32 {
        (self.rng.next_u64() % below as u64) as u32
    }
    fn chance(&mut self, percent: i32) -> bool {
        (self.roll(100) as i32) < percent
    }

    fn lead(&self, ship: usize) -> &OrbitFleet {
        &self.fleets[ship / ROSTER.len()]
    }
    fn stance(&self, ship: usize) -> Stance {
        self.stances[self.ships[ship].side as usize]
    }
    fn fighting(&self, ship: usize) -> bool {
        self.ships[ship].left.is_none()
    }
    fn condition(&self, ship: usize) -> i32 {
        self.hull[ship] * 100 / self.ships[ship].max as i32
    }
    fn remaining(&self, side: Side) -> u32 {
        (0..self.ships.len()).filter(|&i| self.ships[i].side == side && self.fighting(i)).map(|i| self.hull[i] as u32).sum()
    }

    /// Damaged ships turn for home before they are lost, the earlier the more careful
    /// their admiral.
    fn withdraw(&mut self, t: u32) {
        for i in 0..self.ships.len() {
            let limit = 12 + self.lead(i).caution as i32 / 8 + match self.stance(i) {
                Stance::Line => 0,
                Stance::Press => -8,
                Stance::Screen => 3,
                Stance::Standoff => 8,
            };
            if self.fighting(i) && self.condition(i) < limit {
                self.ships[i].left = Some(t);
                self.ships[i].fate = ShipFate::Withdrew;
                if !self.ships[i].class.is_wing() {
                    let text = format!("{} breaks off, badly damaged.", self.ships[i].name);
                    self.say(t, text);
                }
            }
        }
    }

    fn fire(&mut self, t: u32) {
        for i in 0..self.ships.len() {
            if !self.fighting(i) || self.ready[i] > t {
                continue;
            }
            let (class, side) = (self.ships[i].class, self.ships[i].side);
            let gun = gun(class);
            let slower = if side == Side::Synod { 118 } else { 100 };
            self.ready[i] = t + gun.reload * slower / 100 + self.roll(500);
            if t >= MELEE && matches!(class, ShipClass::Flagship | ShipClass::Frigate) && let Some(to) = self.prey(i) {
                self.launch(t, i, to, StrikeKind::Boarding, 2, 2200);
            } else if let Some(to) = self.target(i, &gun.targets) {
                self.launch(t, i, to, gun.kind, gun.shots, gun.flight);
            }
        }
    }

    fn launch(&mut self, at: u32, from: usize, to: usize, kind: StrikeKind, shots: u8, flight: u32) {
        let impact = at + flight;
        self.flying.push((impact, self.strikes.len()));
        self.strikes.push(Strike { at, impact, kind, from, to, shots, damage: 0, result: Impact::Miss });
    }

    /// A crippled ship worth boarding instead of shooting.
    fn prey(&mut self, from: usize) -> Option<usize> {
        let to = (0..self.ships.len()).find(|&i| {
            self.ships[i].side != self.ships[from].side
                && self.fighting(i)
                && !self.ships[i].class.is_wing()
                && self.condition(i) < BOARDABLE
        })?;
        let eager = if self.stance(from) == Stance::Press { 45 } else { 12 };
        self.chance(eager).then_some(to)
    }

    fn target(&mut self, from: usize, wanted: &[u32; 5]) -> Option<usize> {
        // Weakened ships draw more fire.
        let enemies: Vec<(usize, u32)> = (0..self.ships.len())
            .filter(|&i| self.ships[i].side != self.ships[from].side && self.fighting(i))
            .map(|i| (i, wanted[self.ships[i].class as usize] * (200 - self.condition(i) as u32)))
            .collect();
        let total: u32 = enemies.iter().map(|e| e.1).sum();
        if total == 0 {
            return enemies.first().map(|e| e.0);
        }
        let mut pick = self.roll(total);
        enemies.into_iter().find_map(|(i, weight)| {
            if pick < weight {
                return Some(i);
            }
            pick -= weight;
            None
        })
    }

    /// Applies every strike that has arrived by `t`, in order of arrival.
    fn land(&mut self, t: u32) {
        self.flying.sort_unstable();
        let due = self.flying.partition_point(|f| f.0 <= t);
        for (_, i) in self.flying.drain(..due).collect::<Vec<_>>() {
            let strike = self.strikes[i];
            // Someone else finished it, or it got away.
            if !self.fighting(strike.to) {
                continue;
            }
            let (damage, result) = if strike.kind == StrikeKind::Boarding {
                self.board(&strike)
            } else {
                self.hit(&strike)
            };
            self.wound(i, damage, result);
        }
    }

    fn hit(&mut self, s: &Strike) -> (i32, Impact) {
        let small = self.ships[s.to].class.is_wing();
        if s.kind == StrikeKind::Torpedo {
            let side = self.ships[s.to].side;
            let guarded = (0..self.ships.len())
                .any(|i| self.ships[i].side == side && self.ships[i].class == ShipClass::Escort && self.fighting(i));
            let stop = if self.stance(s.to) == Stance::Screen { 45 } else { 25 };
            if guarded && self.chance(stop) {
                return (0, Impact::Intercepted);
            }
        }
        let lead = self.lead(s.from);
        let aim = 46 + lead.cunning as i32 / 10 + 3 * lead.rank as i32
            - if lead.supplied { 0 } else { 12 }
            - if small && !matches!(s.kind, StrikeKind::Flak | StrikeKind::Guns) { 14 } else { 0 };
        let drive = 88 + lead.aggression as i32 / 4;
        let guard = 106 - self.lead(s.to).caution as i32 / 8;
        let hits = (0..s.shots).filter(|_| self.chance(aim)).count() as i32;
        if hits == 0 {
            return (0, Impact::Miss);
        }
        let mut damage = gun(self.ships[s.from].class).damage * hits;
        if small && s.kind == StrikeKind::Flak {
            damage *= 2;
        }
        let power = attack(self.stance(s.from), self.stance(s.to), s.at >= MELEE);
        damage = damage * power * drive / 10_000 * guard * exposure(self.stance(s.to)) / 10_000;
        (damage.max(1), Impact::Hit)
    }

    fn board(&mut self, s: &Strike) -> (i32, Impact) {
        let odds = 45 + (self.condition(s.from) - self.condition(s.to)) / 3
            + if self.stance(s.from) == Stance::Press { 10 } else { 0 };
        if self.chance(odds.clamp(15, 80)) {
            return (self.hull[s.to], Impact::Captured);
        }
        self.say(s.impact, format!("Boarders are thrown back from {}.", self.ships[s.to].name));
        // The defenders answer, unless the boarders' ship has already gone.
        if self.fighting(s.from) {
            let at = s.impact;
            self.strikes.push(Strike {
                at, impact: at, kind: StrikeKind::Flak, from: s.to, to: s.from, shots: 4, damage: 0, result: Impact::Miss,
            });
            self.wound(self.strikes.len() - 1, 14, Impact::Hit);
        }
        (0, Impact::Repelled)
    }

    fn wound(&mut self, strike: usize, mut damage: i32, mut result: Impact) {
        let Strike { from, to, impact, .. } = self.strikes[strike];
        if damage > 0 && damage >= self.hull[to] {
            let (class, name) = (self.ships[to].class, self.ships[to].name.clone());
            damage = self.hull[to];
            let (fate, text) = if class == ShipClass::Flagship {
                // Always towed clear, so no fleet is ever without its flagship.
                damage -= 1;
                result = Impact::Crippled;
                (ShipFate::Crippled, format!("Flagship {name} is crippled and towed clear."))
            } else if result == Impact::Captured {
                (ShipFate::Captured, format!("{} takes {name} by boarding.", self.ships[from].name))
            } else {
                result = Impact::Destroyed;
                let end = if class.is_wing() { "are scattered" } else { "is destroyed" };
                (ShipFate::Destroyed, format!("{name} {end}."))
            };
            self.ships[to].fate = fate;
            self.ships[to].left = Some(impact);
            self.say(impact, text);
        }
        self.hull[to] -= damage;
        self.strikes[strike].damage = damage as u16;
        self.strikes[strike].result = result;
    }
}
