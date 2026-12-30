//! Sight reports are snapshots taken after movement, not a view of orders or hidden units.
use crate::campaign::Campaign;
use crate::rules::MAX_FLEETS;
use crate::types::*;
use sim::Side;

const MEMORY_TURNS: u32 = 4;
const FEINT_INTERVAL: u32 = 4;
const FEINT_CAP: usize = 3;
const SIDES: [Side; 2] = [Side::League, Side::Synod];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressureTrend {
    Rising,
    Steady,
    Fading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontContact {
    pub fleet: FleetId,
    pub at: WorldId,
    /// A different location from the immediately preceding observation, if any.
    pub previous: Option<WorldId>,
    pub last_seen: u32,
    /// The last known position was later checked and found empty of this fleet.
    pub cleared: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontPressure {
    pub at: WorldId,
    pub last_seen: u32,
    /// Observed enemy fleets on this world or one lane away in the latest sample.
    pub contacts: u32,
    pub trend: PressureTrend,
}

/// Nearby reported fleets may threaten this world. Closing contacts were seen to enter
/// the world's immediate vicinity, not seen receiving an order to attack it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontForecast {
    pub at: WorldId,
    pub last_seen: u32,
    pub contacts: u32,
    pub closing: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontFeint {
    pub fleet: FleetId,
    pub from: WorldId,
    pub toward: WorldId,
    pub turn: u32,
}

/// The observer's active feint and historical reports. Positions may have changed; nothing
/// here is a report of what an enemy has ordered for the next turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontIntel {
    pub contacts: Vec<FrontContact>,
    pub pressure: Vec<FrontPressure>,
    pub forecast: Vec<FrontForecast>,
    pub feint: Option<FrontFeint>,
    pub next_feint_turn: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Feint {
    flight: FrontFeint,
    returning: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reports {
    contacts: Vec<FrontContact>,
    pressure: Vec<FrontPressure>,
    feint: Option<Feint>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Intelligence([Reports; 2]);

impl Reports {
    fn next_feint_turn(&self) -> u32 {
        self.feint.map_or(1, |f| f.flight.turn.saturating_add(FEINT_INTERVAL))
    }
}

impl Campaign {
    pub fn front_intel(&self, observer: Side) -> FrontIntel {
        let reports = &self.intelligence.0[observer as usize];
        let mut contacts = reports.contacts.clone();
        let mut pressure = reports.pressure.clone();
        contacts.sort_by_key(|r| (std::cmp::Reverse(r.last_seen), r.fleet));
        pressure.sort_by_key(|r| (std::cmp::Reverse(r.last_seen), std::cmp::Reverse(r.contacts), r.at));
        let forecast = self.forecast_front(observer, &contacts);
        let feint = reports.feint.map(|f| f.flight).filter(|f| self.has_feint_order(observer, f.fleet));
        FrontIntel { contacts, pressure, forecast, feint, next_feint_turn: reports.next_feint_turn() }
    }

    fn forecast_front(&self, observer: Side, contacts: &[FrontContact]) -> Vec<FrontForecast> {
        let mut forecast: Vec<_> = self.worlds.iter().filter(|w| w.owner == Some(observer)).filter_map(|w| {
            let neighbors = self.neighbours(w.id);
            let near = |at| at == w.id || neighbors.contains(&at);
            let mut estimate = FrontForecast { at: w.id, last_seen: 0, contacts: 0, closing: 0 };
            for report in contacts.iter().filter(|r| !r.cleared && self.turn.saturating_sub(r.last_seen) <= 1 && near(r.at)) {
                estimate.last_seen = estimate.last_seen.max(report.last_seen);
                estimate.contacts += 1;
                estimate.closing += u32::from(report.previous.is_some_and(|from| !near(from)));
            }
            (estimate.contacts > 0).then_some(estimate)
        }).collect();
        forecast.sort_by_key(|r| (std::cmp::Reverse(r.closing), std::cmp::Reverse(r.contacts), r.at));
        forecast
    }

    pub fn can_order_feint(&self, side: Side, fleet: FleetId, toward: WorldId) -> Result<(), CommandError> {
        self.orders_phase()?;
        let f = self.fleet(fleet).ok_or(CommandError::UnknownId)?;
        let target = self.world(toward).ok_or(CommandError::UnknownId)?;
        if f.side != side {
            return Err(CommandError::NotYours);
        }
        if self.turn < self.intelligence.0[side as usize].next_feint_turn() {
            return Err(CommandError::NoSuchChoice);
        }
        if f.stalled || !(1..=FEINT_CAP).contains(&f.squads.len()) || f.supply < 2 {
            return Err(CommandError::Unfit);
        }
        let next = self.neighbours(f.at);
        if !next.contains(&toward) {
            return Err(CommandError::NoRoute);
        }
        let origin = &self.worlds[f.at.0 as usize];
        let enemy = enemy_of(side);
        if origin.owner != Some(side) || origin.occupation.is_some() || !self.in_supply(side, f.at)
            || target.owner == Some(enemy) || target.occupation.is_some()
            || !self.neighbours(toward).into_iter().any(|id| self.worlds[id.0 as usize].owner == Some(enemy))
            // `toward` is adjacent to the acting fleet, so all forces here are visible to it.
            || self.fleets.iter().any(|other| other.at == toward && other.side == enemy)
        {
            return Err(CommandError::NoEscape);
        }
        Ok(())
    }

    /// Advance one real lane. If the fleet gets there, it attempts to return next turn,
    /// unless given another order. Either leg can still be stopped or fought over normally.
    pub fn order_feint(&mut self, side: Side, fleet: FleetId, toward: WorldId) -> Result<(), CommandError> {
        self.can_order_feint(side, fleet, toward)?;
        let from = self.fleet(fleet).ok_or(CommandError::UnknownId)?.at;
        self.order_fleet(side, fleet, FleetOrder::Move(toward))?;
        self.intelligence.0[side as usize].feint = Some(Feint {
            flight: FrontFeint { fleet, from, toward, turn: self.turn },
            returning: true,
        });
        let text = format!("Feint launched toward {}. Return planned next turn unless new orders are given.", self.world_name(toward));
        self.events.push(CampaignEvent::Bulletin { side, text });
        Ok(())
    }

    /// Called only when a new fleet command has been accepted.
    pub(crate) fn cancel_feint(&mut self, side: Side, fleet: FleetId) {
        if let Some(feint) = &mut self.intelligence.0[side as usize].feint
            && feint.flight.fleet == fleet
        {
            feint.returning = false;
        }
    }

    /// A returning fleet should not also be committed to a new offensive by the planner.
    pub(crate) fn has_feint_order(&self, side: Side, fleet: FleetId) -> bool {
        let Some(feint) = self.intelligence.0[side as usize].feint else { return false };
        let flight = feint.flight;
        if !feint.returning || flight.fleet != fleet || matches!(self.phase, Phase::Over(_)) {
            return false;
        }
        if self.turn == flight.turn {
            return self.fleet(fleet).is_some_and(|f| f.side == side && (
                f.at == flight.toward || self.phase == Phase::Orders && f.order == FleetOrder::Move(flight.toward)
            ));
        }
        self.can_return_feint(side, flight)
    }

    fn can_return_feint(&self, side: Side, feint: FrontFeint) -> bool {
        self.turn == feint.turn.saturating_add(1)
            && self.fleet(feint.fleet).is_some_and(|f| f.side == side && f.at == feint.toward && f.order == FleetOrder::Hold && !f.stalled)
            && self.world(feint.from).is_some_and(|w| w.owner == Some(side) && w.occupation.is_none())
    }

    pub(crate) fn apply_feint_returns(&mut self) {
        for side in SIDES {
            let Some(feint) = self.intelligence.0[side as usize].feint else { continue };
            if !feint.returning || self.turn <= feint.flight.turn {
                continue;
            }
            self.cancel_feint(side, feint.flight.fleet);
            if self.can_return_feint(side, feint.flight) {
                // The normal command is validated again; the move has no special protection.
                let _ = self.order_fleet(side, feint.flight.fleet, FleetOrder::Move(feint.flight.from));
            }
        }
    }

    /// A planning estimate from recent uncleared contacts only. Never query the true hidden fleet.
    pub(crate) fn remembered_fleets(&self, observer: Side, at: WorldId) -> usize {
        self.intelligence.0[observer as usize].contacts.iter().filter(|r| {
            r.at == at && !r.cleared && self.turn.saturating_sub(r.last_seen) <= 2
        }).count()
    }

    pub(crate) fn observe_front(&mut self) {
        for side in SIDES {
            let visible: Vec<_> = self.worlds.iter().map(|w| self.sees(side, w.id)).collect();
            let sightings: Vec<_> = self.fleets.iter().filter(|f| f.side != side && visible[f.at.0 as usize])
                .map(|f| (f.id, f.at)).collect();
            let prior = &self.intelligence.0[side as usize];
            let turn = self.turn;
            let mut contacts: Vec<_> = sightings.iter().map(|&(fleet, at)| {
                let previous = prior.contacts.iter().find(|r| r.fleet == fleet && !r.cleared
                    && r.last_seen.saturating_add(1) == turn && r.at != at).map(|r| r.at);
                FrontContact { fleet, at, previous, last_seen: turn, cleared: false }
            }).collect();
            contacts.extend(prior.contacts.iter().copied().filter(|r| {
                turn.saturating_sub(r.last_seen) < MEMORY_TURNS && !sightings.iter().any(|&(fleet, _)| fleet == r.fleet)
            }).map(|mut r| {
                r.cleared |= visible[r.at.0 as usize];
                r
            }));
            contacts.sort_by_key(|r| r.fleet);

            let mut pressure = vec![];
            for w in &self.worlds {
                let previous = prior.pressure.iter().find(|r| r.at == w.id);
                if !visible[w.id.0 as usize] {
                    pressure.extend(previous.copied().filter(|r| turn.saturating_sub(r.last_seen) < MEMORY_TURNS));
                    continue;
                }
                let neighbors = self.neighbours(w.id);
                let count = sightings.iter().filter(|&&(_, at)| at == w.id || neighbors.contains(&at)).count() as u32;
                let last = previous.filter(|r| r.last_seen.saturating_add(1) == turn).map_or(0, |r| r.contacts);
                if last > 0 || count > 0 {
                    let trend = match count.cmp(&last) {
                        std::cmp::Ordering::Greater => PressureTrend::Rising,
                        std::cmp::Ordering::Equal => PressureTrend::Steady,
                        std::cmp::Ordering::Less => PressureTrend::Fading,
                    };
                    pressure.push(FrontPressure { at: w.id, last_seen: turn, contacts: count, trend });
                }
            }
            let alert = pressure.iter().filter(|r| r.last_seen == turn && r.contacts >= 2 && r.trend == PressureTrend::Rising)
                .filter(|r| self.world(r.at).is_some_and(|w| w.owner == Some(side) && (w.yard || w.capital_of == Some(side))))
                .max_by_key(|r| (r.contacts, std::cmp::Reverse(r.at))).map(|r| r.at);
            let reports = &mut self.intelligence.0[side as usize];
            reports.contacts = contacts;
            reports.pressure = pressure;
            if let Some(at) = alert {
                let text = format!("Scouts report increased fleet pressure near {}.", self.world_name(at));
                self.events.push(CampaignEvent::Bulletin { side, text });
            }
        }
    }
}

impl Intelligence {
    pub(crate) fn encode(&self) -> String {
        if *self == Self::default() {
            return "-".into();
        }
        self.0.iter().map(|r| {
            let contacts = r.contacts.iter().map(|c| format!("{},{},{},{},{}", c.fleet.0, c.at.0,
                c.previous.map_or_else(|| "-".into(), |w| w.0.to_string()), c.last_seen, u8::from(c.cleared)))
                .collect::<Vec<_>>().join(";");
            let pressure = r.pressure.iter().map(|p| {
                let trend = match p.trend { PressureTrend::Rising => 0, PressureTrend::Steady => 1, PressureTrend::Fading => 2 };
                format!("{},{},{},{}", p.at.0, p.last_seen, p.contacts, trend)
            }).collect::<Vec<_>>().join(";");
            let feint = r.feint.map_or_else(String::new, |f| {
                let FrontFeint { fleet, from, toward, turn } = f.flight;
                format!("{},{},{},{},{}", fleet.0, from.0, toward.0, turn, u8::from(f.returning))
            });
            format!("{contacts}/{pressure}/{feint}")
        }).collect::<Vec<_>>().join("|")
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        if text == "-" {
            return Ok(Self::default());
        }
        let [a, b] = fields::<2>(text, '|')?;
        Ok(Self([decode_reports(a)?, decode_reports(b)?]))
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        let past = |turn| turn > 0 && turn <= c.turn;
        let recent = |turn| past(turn) && c.turn - turn <= MEMORY_TURNS;
        for side in SIDES {
            let r = &self.0[side as usize];
            let fleet_seen = |id: FleetId, owner| id.0 < c.next_fleet && c.fleet(id).is_none_or(|f| f.side == owner);
            if r.contacts.len() > MAX_FLEETS * MEMORY_TURNS as usize
                || r.contacts.iter().any(|r| !fleet_seen(r.fleet, enemy_of(side)) || c.world(r.at).is_none()
                    || r.previous.is_some_and(|w| w == r.at || c.world(w).is_none()) || !recent(r.last_seen))
            {
                return Err("invalid intelligence contact");
            }
            if r.pressure.iter().any(|r| c.world(r.at).is_none() || !recent(r.last_seen) || r.contacts > MAX_FLEETS as u32
                || r.contacts == 0 && r.trend != PressureTrend::Fading)
            {
                return Err("invalid front pressure");
            }
            if let Some(f) = r.feint {
                let f = f.flight;
                if !fleet_seen(f.fleet, side) || !past(f.turn) || c.world(f.from).is_none() || c.world(f.toward).is_none()
                    || !c.neighbours(f.from).contains(&f.toward)
                {
                    return Err("invalid fleet feint");
                }
            }
        }
        Ok(())
    }
}

fn fields<const N: usize>(text: &str, sep: char) -> Result<[&str; N], String> {
    text.split(sep).collect::<Vec<_>>().try_into().map_err(|_| "invalid intelligence field count".into())
}

fn number(text: &str) -> Result<u32, String> {
    text.parse().map_err(|_| "invalid intelligence number".into())
}

fn flag(text: &str) -> Result<bool, String> {
    match text { "0" => Ok(false), "1" => Ok(true), _ => Err("invalid intelligence flag".into()) }
}

fn rows(text: &str) -> impl Iterator<Item = &str> {
    (!text.is_empty()).then_some(text).into_iter().flat_map(|text| text.split(';'))
}

fn decode_reports(text: &str) -> Result<Reports, String> {
    let [contacts, pressure, feint] = fields::<3>(text, '/')?;
    let mut contacts: Vec<_> = rows(contacts).map(|row| {
        let [fleet, at, prev, last_seen, cleared] = fields::<5>(row, ',')?;
        Ok::<_, String>(FrontContact {
            fleet: FleetId(number(fleet)?), at: WorldId(number(at)?),
            previous: if prev == "-" { None } else { Some(WorldId(number(prev)?)) },
            last_seen: number(last_seen)?, cleared: flag(cleared)?,
        })
    }).collect::<Result<_, _>>()?;
    let mut pressure: Vec<_> = rows(pressure).map(|row| {
        let [at, last_seen, contacts, trend] = fields::<4>(row, ',')?;
        let trend = match trend {
            "0" => PressureTrend::Rising, "1" => PressureTrend::Steady, "2" => PressureTrend::Fading,
            _ => return Err("invalid pressure trend".into()),
        };
        Ok::<_, String>(FrontPressure { at: WorldId(number(at)?), last_seen: number(last_seen)?, contacts: number(contacts)?, trend })
    }).collect::<Result<_, _>>()?;
    let feint = if feint.is_empty() { None } else {
        let [fleet, from, toward, turn, returning] = fields::<5>(feint, ',')?;
        Some(Feint {
            flight: FrontFeint { fleet: FleetId(number(fleet)?), from: WorldId(number(from)?), toward: WorldId(number(toward)?), turn: number(turn)? },
            returning: flag(returning)?,
        })
    };
    contacts.sort_by_key(|r| r.fleet);
    pressure.sort_by_key(|r| r.at);
    if contacts.windows(2).any(|p| p[0].fleet == p[1].fleet) || pressure.windows(2).any(|p| p[0].at == p[1].at) {
        return Err("duplicate front report".into());
    }
    Ok(Reports { contacts, pressure, feint })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: Side = Side::League;
    const ENEMY: Side = Side::Synod;
    const ORIGIN: WorldId = WorldId(9);
    const TARGET: WorldId = WorldId(17);

    fn light_fleet() -> (Campaign, FleetId) {
        let mut c = Campaign::new(72, Some(PLAYER));
        let fleet = c.fleets.iter_mut().find(|f| f.side == PLAYER).unwrap();
        fleet.at = ORIGIN;
        let id = fleet.id;
        let extras: Vec<_> = fleet.squads.iter().skip(FEINT_CAP).map(|s| s.id).collect();
        for squad in extras {
            c.transfer(PLAYER, squad, Station::World(ORIGIN)).unwrap();
        }
        (c, id)
    }

    #[test]
    fn feint_uses_real_orders_and_persists_through_reload() {
        let (mut c, fleet) = light_fleet();
        c.order_feint(PLAYER, fleet, TARGET).unwrap();
        assert_eq!(c.fleet(fleet).unwrap().order, FleetOrder::Move(TARGET));
        assert!(c.has_feint_order(PLAYER, fleet));
        assert_eq!(c.can_order_feint(PLAYER, fleet, TARGET), Err(CommandError::NoSuchChoice));
        assert_eq!(c.front_intel(PLAYER).next_feint_turn, c.turn + FEINT_INTERVAL);
        assert!(c.front_intel(ENEMY).feint.is_none());
        c.drain_events();
        assert_eq!(Campaign::load(&c.save()).unwrap(), c);

        let arrived = c.fleets.iter_mut().find(|f| f.id == fleet).unwrap();
        arrived.at = TARGET;
        arrived.order = FleetOrder::Hold;
        c.turn += 1;
        let mut overridden = c.clone();
        overridden.order_fleet(PLAYER, fleet, FleetOrder::Patrol).unwrap();
        overridden.apply_feint_returns();
        assert_eq!(overridden.fleet(fleet).unwrap().order, FleetOrder::Patrol);
        assert_eq!(overridden.front_intel(PLAYER).next_feint_turn, c.front_intel(PLAYER).next_feint_turn);
        assert!(overridden.front_intel(PLAYER).feint.is_none());
        c.apply_feint_returns();
        assert_eq!(c.fleet(fleet).unwrap().order, FleetOrder::Move(ORIGIN));
        assert!(c.front_intel(PLAYER).feint.is_none());
    }

    #[test]
    fn reports_track_observed_motion_and_fading_pressure_not_orders() {
        let mut c = Campaign::new(72, Some(PLAYER));
        let enemy = c.fleets.iter().position(|f| f.side == ENEMY).unwrap();
        let fleet = c.fleets[enemy].id;
        c.fleets[enemy].at = TARGET;
        c.observe_front();
        let initial = c.front_intel(PLAYER);
        assert!(initial.contacts.iter().any(|r| r.fleet == fleet && r.at == TARGET));
        assert!(initial.pressure.iter().any(|r| r.at == ORIGIN && r.contacts == 1 && r.trend == PressureTrend::Rising));
        c.fleets[enemy].order = FleetOrder::Move(ORIGIN);
        assert_eq!(c.front_intel(PLAYER), initial);

        c.turn += 1;
        c.fleets[enemy].at = ORIGIN;
        c.observe_front();
        let next = c.front_intel(PLAYER);
        assert!(next.contacts.iter().any(|r| r.fleet == fleet && r.at == ORIGIN && r.previous == Some(TARGET)));
        assert!(next.pressure.iter().any(|r| r.at == ORIGIN && r.trend == PressureTrend::Steady));
        assert!(next.forecast.iter().any(|r| r.at == ORIGIN && r.contacts == 1 && r.closing == 0));
        assert!(next.forecast.iter().any(|r| r.at == WorldId(4) && r.contacts == 1 && r.closing == 1));

        c.turn += 1;
        c.fleets[enemy].at = WorldId(27);
        c.observe_front();
        let next = c.front_intel(PLAYER);
        assert!(next.contacts.iter().any(|r| r.fleet == fleet && r.at == ORIGIN && r.cleared));
        assert!(next.pressure.iter().any(|r| r.at == ORIGIN && r.contacts == 0 && r.trend == PressureTrend::Fading));
        assert_eq!(c.remembered_fleets(PLAYER, ORIGIN), 0);
        assert_eq!(Intelligence::decode(&c.intelligence.encode()).unwrap(), c.intelligence);
        assert_eq!(c.intelligence.validate(&c), Ok(()));
    }

    #[test]
    fn an_unobserved_world_retains_only_recent_last_known_contacts() {
        let mut c = Campaign::new(72, Some(PLAYER));
        let scout = c.fleets.iter().position(|f| f.side == PLAYER).unwrap();
        let enemy = c.fleets.iter().position(|f| f.side == ENEMY).unwrap();
        let fog = WorldId(15);
        c.fleets[scout].at = WorldId(14);
        c.fleets[enemy].at = fog;
        assert!(c.sees(PLAYER, fog));
        c.observe_front();
        c.fleets[scout].at = WorldId(0);
        assert!(!c.sees(PLAYER, fog));
        c.fleets[enemy].at = WorldId(27);
        c.turn += 1;
        c.observe_front();
        assert_eq!(c.remembered_fleets(PLAYER, fog), 1);
        for _ in 1..MEMORY_TURNS {
            c.turn += 1;
            c.observe_front();
        }
        assert!(c.front_intel(PLAYER).contacts.is_empty());
    }

    #[test]
    fn malformed_or_duplicated_reports_are_not_loaded() {
        assert!(Intelligence::decode("1,9,-,1,0;1,9,-,1,0//|//").is_err());
        assert!(Intelligence::decode("/9,1,1,0;9,1,1,1/|//").is_err());
        assert!(Intelligence::decode("//1,9,17,1,2|//").is_err());
        let invalid = Intelligence::decode("/100,1,1,0/|//").unwrap();
        assert!(invalid.validate(&Campaign::new(72, None)).is_err());
    }
}
