//! Industrial stocks stay at the world that made them, even on a change of hands.
//! Only finished cargo shipped over the supply network adds to a side's treasury.
use crate::campaign::Campaign;
use crate::content::WORLD_COUNT;
use crate::types::*;
use sim::Side;

/// In WorldId order. A unit is a shipment, not a common mass of every commodity.
const RECIPES: [(&str, &str); WORLD_COUNT as usize] = [
    ("Tide reeds", "Filter mats"),      // Ombrel Sound
    ("Sea cotton", "Field dressings"),  // Low Vessary
    ("Kelp", "Ration cakes"),           // Kelpmarch
    ("Salt flax", "Canvas"),            // Drumlin Shoals
    ("Deep gas", "Lift cells"),         // Ullow Deep
    ("Shore clay", "Firebrick"),        // Saltlick Moons
    ("Reef plate", "Hull panels"),      // Graving Reef
    ("Cable scrap", "Mooring lines"),   // Tessel Reach
    ("Shore herbs", "Field kits"),      // Ostrel
    ("Beacon glass", "Signal lenses"),  // Farrow Light
    ("Marsh grain", "Meal tins"),       // Fen Carrow
    ("Brine", "Fuel salts"),            // Saltern Nine
    ("Quartz", "Timing crystals"),      // Wick
    ("Glass fibre", "Relay coils"),     // Parley Crossing
    ("Carbon pulp", "Chart stock"),     // Ledger
    ("Wreckage", "Spare parts"),        // Midden
    ("Shelf ore", "Alloy ingots"),      // Orewater Shelf
    ("Duct scrap", "Air filters"),      // Quietus Bar
    ("Silica", "Sight glass"),          // Emberlow
    ("Billets", "Anchor chain"),        // Brazenhythe
    ("Walker scrap", "Joint housings"), // Slagmoor
    ("Furnace iron", "Armour plate"),   // Cauterhal
    ("Copper ore", "Power cable"),      // Korrowin
    ("Mineral water", "Coolant"),       // Quenchwater
    ("Steel blanks", "Walker gears"),   // Long Anneal
    ("Volcanic fibre", "Heat shields"), // Sootfall
    ("Furnace dust", "Ceramic seals"),  // The Bellows
    ("Hot steel", "Tool sets"),         // Hearthseat
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Works {
    Refinery,
    Extractor,
}

impl Works {
    pub const ALL: [Self; 2] = [Self::Refinery, Self::Extractor];

    pub fn cost(self) -> u32 {
        match self {
            Self::Refinery => 3,
            Self::Extractor => 2,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Refinery => "Turn 3 raw into 1 finished shipment",
            Self::Extractor => "Gather 2 raw per turn instead of 1",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stock {
    raw: u32,
    goods: u32,
    refinery: bool,
    extractor: bool,
    /// A reported strike stays quiet until work resumes.
    notified: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Industry {
    stocks: [Stock; WORLD_COUNT as usize],
}

impl Industry {
    // id:raw:goods:flags, in map order, omitting untouched worlds.
    pub(crate) fn encode(&self) -> String {
        let mut rows = vec![];
        for (i, &s) in self.stocks.iter().enumerate() {
            if s != Stock::default() {
                let flags = u32::from(s.refinery) | (u32::from(s.extractor) << 1) | (u32::from(s.notified) << 2);
                rows.push(format!("{i}:{}:{}:{flags}", s.raw, s.goods));
            }
        }
        if rows.is_empty() { "-".into() } else { rows.join(",") }
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        let mut industry = Self::default();
        if text == "-" {
            return Ok(industry);
        }
        for row in text.split(',') {
            let mut fields = row.split(':');
            let mut number = || {
                let field = fields.next().ok_or("missing industry field")?;
                if !field.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("invalid industry number");
                }
                field.parse::<u32>().map_err(|_| "invalid industry number")
            };
            let (id, raw, goods, flags) = (number()?, number()?, number()?, number()?);
            let stock = industry.stocks.get_mut(id as usize).ok_or("unknown industrial world")?;
            if *stock != Stock::default() || fields.next().is_some() || flags > 7 {
                return Err("invalid or duplicate industrial site".into());
            }
            *stock = Stock {
                raw,
                goods,
                refinery: flags & 1 != 0,
                extractor: flags & 2 != 0,
                notified: flags & 4 != 0,
            };
            if *stock == Stock::default() || !stock.valid() {
                return Err("invalid industrial stock".into());
            }
        }
        Ok(industry)
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        for (i, &stock) in self.stocks.iter().enumerate() {
            if !stock.valid()
                || (stock != Stock::default() && c.world(WorldId(i as u32)).and_then(|w| w.owner).is_none())
            {
                return Err("industrial stock at an invalid world");
            }
        }
        Ok(())
    }
}

impl Stock {
    fn valid(self) -> bool {
        self.raw <= Production::RAW_CAP
            && self.goods <= Production::GOODS_CAP
            && (self.goods == 0 || self.refinery)
            && (!self.notified || self.refinery || self.extractor)
    }
}

/// Current stores and the next turn's flows, assuming control and supply hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Production {
    pub raw_name: &'static str,
    pub goods_name: &'static str,
    pub status: &'static str,
    pub raw: u32,
    pub goods: u32,
    pub harvest: u32,
    /// Finished shipments made, each costing three units of local raw stock.
    pub process: u32,
    /// Finished shipments exported, each worth one materiel.
    pub ship: u32,
    pub supplied: bool,
    pub garrisoned: bool,
    pub strike: bool,
    pub refinery: bool,
    pub extractor: bool,
}

impl Production {
    pub const RAW_CAP: u32 = 6;
    pub const GOODS_CAP: u32 = 3;
    const BATCH: u32 = 3;

    pub fn built(&self, works: Works) -> bool {
        match works {
            Works::Refinery => self.refinery,
            Works::Extractor => self.extractor,
        }
    }

    fn forecast(w: &World, stock: Stock, supplied: bool) -> Self {
        let (raw_name, goods_name) = RECIPES[w.id.0 as usize];
        let mut p = Self {
            raw_name,
            goods_name,
            status: "",
            raw: stock.raw,
            goods: stock.goods,
            harvest: 0,
            process: 0,
            ship: 0,
            supplied,
            garrisoned: !w.garrison.is_empty(),
            strike: false,
            refinery: stock.refinery,
            extractor: stock.extractor,
        };
        p.status = if w.owner.is_none() {
            "Unclaimed"
        } else if w.occupation.is_some() {
            "Occupied"
        } else if w.unrest > 0 {
            "Unrest"
        } else if w.wrecked > 0 {
            "Yard wrecked"
        } else if w.on_strike() {
            p.strike = true;
            "Strike"
        } else {
            // Dispatch can free a slot for a new batch, and processing can free raw storage.
            let gathered = 1 + u32::from(stock.extractor);
            p.process = u32::from(
                stock.refinery && stock.raw + gathered >= Self::BATCH && (supplied || stock.goods < Self::GOODS_CAP),
            );
            p.harvest = gathered.min(Self::RAW_CAP - stock.raw + Self::BATCH * p.process);
            p.ship = u32::from(supplied && stock.goods + p.process > 0);
            if p.ship > 0 {
                "Exporting"
            } else if !stock.refinery && stock.raw == Self::RAW_CAP {
                "Raw storage full"
            } else if !stock.refinery {
                "No refinery"
            } else if stock.goods == Self::GOODS_CAP {
                "Goods storage full"
            } else if !supplied {
                "Cut off"
            } else {
                "Gathering"
            }
        };
        p
    }
}

impl World {
    /// A garrison keeps the route to work open, but cannot end outright resistance.
    pub(crate) fn on_strike(&self) -> bool {
        self.resisting() || (self.owner.is_some() && self.allegiance < 60 && self.garrison.is_empty())
    }
}

impl Campaign {
    /// Like `world`, this exposes the simulation state. Views must check `sees` first.
    pub fn production(&self, at: WorldId) -> Option<Production> {
        let w = self.world(at)?;
        let supplied = w.owner.is_some_and(|s| self.supply_network(s)[at.0 as usize]);
        Some(Production::forecast(w, self.industry.stocks[at.0 as usize], supplied))
    }

    pub fn can_build_works(&self, side: Side, at: WorldId, works: Works) -> Result<(), CommandError> {
        self.local_labour(side, at)?;
        if self.production(at).is_some_and(|p| p.built(works)) {
            return Err(CommandError::NoSuchChoice);
        }
        if self.materiel(side) < works.cost() {
            return Err(CommandError::NotEnoughMateriel);
        }
        Ok(())
    }

    pub fn build_works(&mut self, side: Side, at: WorldId, works: Works) -> Result<(), CommandError> {
        self.can_build_works(side, at, works)?;
        let w = &mut self.worlds[at.0 as usize];
        let stock = &mut self.industry.stocks[at.0 as usize];
        match works {
            Works::Extractor => stock.extractor = true,
            Works::Refinery => stock.refinery = true,
        }
        self.materiel[side as usize] -= works.cost();
        w.project_turn = self.turn;
        self.events.push(CampaignEvent::Bulletin {
            side,
            text: format!("{}: {works:?} built", w.name),
        });
        Ok(())
    }

    /// Staff may develop two local chains. Keep the starting war chest and cover next
    /// turn's projected upkeep shortfall before spending anything on a long-term return.
    pub(crate) fn invest_industry(&mut self, side: Side) {
        const SITE_LIMIT: usize = 2;
        let funds = self.materiel(side);
        if self.phase != Phase::Orders
            || funds < crate::rules::STARTING_MATERIEL + Works::Extractor.cost()
            || self.turn + 6 > crate::rules::TURN_LIMIT
        {
            return;
        }
        let owned = self.worlds.iter().filter(|w| w.owner == Some(side));
        // Do not compete with repairs or spend twice if staff are asked again this turn.
        if owned.clone().any(|w| w.project_turn == self.turn) {
            return;
        }
        let developed = owned
            .clone()
            .filter(|w| {
                let stock = self.industry.stocks[w.id.0 as usize];
                stock.refinery || stock.extractor
            })
            .count();
        if developed > SITE_LIMIT {
            return;
        }
        let reserve = crate::rules::STARTING_MATERIEL + self.upkeep(side).saturating_sub(self.output(side));
        let network = self.supply_network(side);
        let target = owned
            .filter_map(|w| {
                let i = w.id.0 as usize;
                if !network[i] || w.occupation.is_some() || w.unrest > 0 || w.wrecked > 0 || w.on_strike() {
                    return None;
                }
                let stock = self.industry.stocks[i];
                let works = if stock.refinery {
                    // A full pile will already keep the refinery busy for several turns.
                    if stock.extractor || stock.raw >= Production::BATCH {
                        return None;
                    }
                    Works::Extractor
                } else {
                    if (!stock.extractor && developed == SITE_LIMIT) || stock.raw < Production::BATCH {
                        return None;
                    }
                    Works::Refinery
                };
                if funds < reserve + works.cost() {
                    return None;
                }
                let priority = (
                    stock.extractor || stock.refinery,
                    !w.garrison.is_empty(),
                    w.allegiance,
                    stock.raw,
                    w.output,
                    std::cmp::Reverse(w.id),
                );
                Some((priority, w.id, works))
            })
            .max_by_key(|&(priority, _, _)| priority);
        if let Some((_, at, works)) = target {
            self.build_works(side, at, works)
                .expect("available local crew and funded works");
        }
    }

    pub(crate) fn run_industry(&mut self) {
        for side in [Side::League, Side::Synod] {
            let network = self.supply_network(side);
            for w in self.worlds.iter().filter(|w| w.owner == Some(side)) {
                let i = w.id.0 as usize;
                let stock = &mut self.industry.stocks[i];
                let p = Production::forecast(w, *stock, network[i]);
                stock.raw = p.raw + p.harvest - p.process * Production::BATCH;
                stock.goods = p.goods + p.process - p.ship;
                self.materiel[side as usize] += p.ship;
                if p.strike && (stock.refinery || stock.extractor) && !stock.notified {
                    self.events.push(CampaignEvent::Bulletin {
                        side,
                        text: format!("{}: works on strike", w.name),
                    });
                    stock.notified = true;
                } else if !p.strike {
                    stock.notified = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Side::{League, Synod};

    #[test]
    fn staff_invest_only_surplus_and_finish_two_chains_at_most() {
        for side in [League, Synod] {
            let mut c = Campaign::new(518, Some(League));
            for _ in 0..3 {
                c.run_industry();
            }
            let reserve = crate::rules::STARTING_MATERIEL + c.upkeep(side).saturating_sub(c.output(side));
            c.materiel[side as usize] = reserve + Works::Refinery.cost() - 1;
            c.invest_industry(side);
            assert!(c.drain_events().is_empty());
            c.materiel[side as usize] += 1;
            c.invest_industry(side);
            assert_eq!(c.materiel(side), reserve);
            let mut loaded = Campaign::load(&c.save()).unwrap();
            loaded.materiel[side as usize] = 100;
            loaded.invest_industry(side);
            assert_eq!(loaded.materiel(side), 100);
            for _ in 0..12 {
                loaded.run_industry();
                loaded.turn += 1;
                loaded.invest_industry(side);
            }
            let installed: Vec<_> = loaded
                .worlds
                .iter()
                .filter(|w| {
                    let p = loaded.production(w.id).unwrap();
                    p.refinery || p.extractor
                })
                .collect();
            assert_eq!(installed.len(), 2);
            for w in installed {
                assert_eq!(w.owner, Some(side));
                let p = loaded.production(w.id).unwrap();
                assert!(p.refinery && p.extractor && p.supplied);
            }
        }
    }

    #[test]
    fn staff_avoid_disrupted_sites_and_late_investments() {
        let mut c = Campaign::new(518, Some(League));
        c.materiel[League as usize] = 100;
        for _ in 0..3 {
            c.run_industry();
        }
        for w in c.worlds.iter_mut().filter(|w| w.owner == Some(League)) {
            w.allegiance = 20;
        }
        c.invest_industry(League);
        assert_eq!(c.materiel(League), 100);
        c.worlds[0].allegiance = 100;
        c.turn = crate::rules::TURN_LIMIT - 1;
        c.invest_industry(League);
        assert_eq!(c.materiel(League), 100);
    }

    #[test]
    fn investments_share_labour_and_exports_match_forecast_after_load() {
        let mut c = Campaign::new(518, Some(League));
        let at = WorldId(0);
        assert_eq!(c.build_works(Synod, at, Works::Extractor), Err(CommandError::NotYours));
        let start = c.materiel(League);
        c.build_works(League, at, Works::Refinery).unwrap();
        assert_eq!(c.project(League, at, Project::Fortify), Err(CommandError::ProjectDone));
        c.run_industry();
        c.turn += 1;
        c.build_works(League, at, Works::Extractor).unwrap();
        let p = c.production(at).unwrap();
        assert_eq!((p.raw, p.harvest, p.process, p.ship), (1, 2, 1, 1));
        let mut loaded = Campaign::load(&c.save()).unwrap();
        assert_eq!(loaded.production(at), Some(p));
        assert_eq!(
            loaded.can_build_works(League, at, Works::Extractor),
            Err(CommandError::ProjectDone)
        );
        c.run_industry();
        loaded.run_industry();
        assert_eq!(loaded.save(), c.save());
        assert_eq!(
            c.materiel(League),
            start - Works::Refinery.cost() - Works::Extractor.cost() + 1
        );
        assert_eq!(c.production(at).unwrap().raw, 0);
    }

    #[test]
    fn stores_fill_while_isolated_and_empty_only_on_a_network() {
        let mut c = Campaign::new(9, Some(League));
        let at = WorldId(4);
        c.build_works(League, at, Works::Refinery).unwrap();
        let links = std::mem::take(&mut c.lanes);
        let funds = c.materiel(League);
        for _ in 0..20 {
            c.run_industry();
        }
        let p = c.production(at).unwrap();
        assert_eq!((p.raw, p.goods), (Production::RAW_CAP, Production::GOODS_CAP));
        assert_eq!((p.harvest, p.process, p.ship), (0, 0, 0));
        assert_eq!(funds, c.materiel(League));
        c.lanes = links;
        c.run_industry();
        let p = c.production(at).unwrap();
        assert_eq!((p.raw, p.goods), (4, 3));
        assert_eq!(funds + 1, c.materiel(League));
    }

    #[test]
    fn strike_is_announced_once_and_can_be_settled_or_guarded() {
        let mut c = Campaign::new(11, Some(League));
        let at = WorldId(1);
        c.build_works(League, at, Works::Refinery).unwrap();
        c.drain_events();
        c.worlds[1].allegiance = 45;
        c.run_industry();
        assert!(c.production(at).unwrap().strike);
        assert_eq!(c.drain_events().len(), 1);
        let mut loaded = Campaign::load(&c.save()).unwrap();
        loaded.run_industry();
        assert!(loaded.drain_events().is_empty());
        loaded.turn += 1;
        loaded.project(League, at, Project::Rebuild).unwrap();
        assert!(!loaded.production(at).unwrap().strike);
        let guard = c.worlds[0].garrison.pop().unwrap();
        c.worlds[1].garrison.push(guard);
        assert!(!c.production(at).unwrap().strike);
        c.worlds[1].allegiance = 39;
        assert!(c.production(at).unwrap().strike);
    }

    #[test]
    fn rebuild_restores_ruins_even_without_civil_damage() {
        let mut c = Campaign::new(32, Some(League));
        let at = WorldId(0);
        assert_eq!(
            c.can_project(League, at, Project::Rebuild),
            Err(CommandError::NothingToRebuild)
        );
        assert!(c.theatre.record(at, 1, &[0]));
        c.project(League, at, Project::Rebuild).unwrap();
        assert!(!c.has_ruins(at));
        assert_eq!(
            c.can_build_works(League, at, Works::Extractor),
            Err(CommandError::ProjectDone)
        );
    }

    #[test]
    fn capture_transfers_stock_but_unrest_stops_exports() {
        let mut c = Campaign::new(21, Some(League));
        let at = WorldId(4);
        c.build_works(League, at, Works::Refinery).unwrap();
        c.run_industry();
        let w = &mut c.worlds[at.0 as usize];
        w.owner = Some(Synod);
        w.unrest = 1;
        let p = c.production(at).unwrap();
        assert_eq!((p.status, p.harvest, p.process, p.ship), ("Unrest", 0, 0, 0));
        c.run_industry();
        let loaded = Campaign::load(&c.save()).unwrap();
        let p = loaded.production(at).unwrap();
        assert!(p.built(Works::Refinery));
        assert_eq!(p.raw, 1);
        assert_eq!(
            loaded.can_build_works(League, at, Works::Extractor),
            Err(CommandError::NotYours)
        );
    }

    #[test]
    fn invalid_or_duplicate_stock_records_are_rejected() {
        assert_eq!(Industry::decode("-").unwrap(), Industry::default());
        for text in [
            "",
            "0:1:0:1,0:1:0:2",
            "1:7:0:0",
            "1:0:4:1",
            "1:0:1:0",
            "1:0:0:8",
            "28:1:0:0",
            "1:1:0:1:0",
        ] {
            assert!(Industry::decode(text).is_err(), "{text}");
        }
        let c = Campaign::new(1, None);
        assert!(Industry::decode("10:1:0:0").unwrap().validate(&c).is_err());
    }
}
