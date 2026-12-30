//! One line: `stance|seen|hulls|reports`. A report holds only what the clash started from.
use super::*;
use std::str::FromStr;

const ERROR: &str = "invalid orbit record";

fn parse<T: FromStr>(text: &str) -> Result<T, String> {
    text.parse().map_err(|_| ERROR.into())
}
fn fields<const N: usize>(text: &str, sep: char) -> Result<[&str; N], String> {
    text.split(sep).collect::<Vec<_>>().try_into().map_err(|_| ERROR.into())
}
fn rows(text: &str, sep: char) -> impl Iterator<Item = &str> {
    (!text.is_empty()).then_some(text).into_iter().flat_map(move |t| t.split(sep))
}
fn stance(text: &str) -> Result<Stance, String> {
    Stance::ALL.get(parse::<usize>(text)?).copied().ok_or_else(|| ERROR.into())
}
fn side(text: &str) -> Result<Side, String> {
    match text { "0" => Ok(Side::League), "1" => Ok(Side::Synod), _ => Err(ERROR.into()) }
}

fn join<T: ToString>(values: impl IntoIterator<Item = T>, sep: &str) -> String {
    values.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(sep)
}
fn hulls(text: &str) -> Result<Hulls, String> {
    let mut out = Hulls::default();
    for (hull, text) in out.iter_mut().zip(fields::<{ ROSTER.len() }>(text, '.')?) {
        *hull = parse(text)?;
    }
    Ok(out)
}

/// Names can hold any character, so they are stored as hexadecimal bytes.
fn hex(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}
fn unhex(text: &str) -> Result<String, String> {
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return Err(ERROR.into());
    }
    let bytes: Result<Vec<u8>, _> =
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16)).collect();
    String::from_utf8(bytes.map_err(|_| ERROR)?).map_err(|_| ERROR.into())
}

fn encode_fleet(f: &OrbitFleet) -> String {
    [
        f.id.0.to_string(),
        (f.side as u8).to_string(),
        hex(&f.name),
        f.admiral.map_or("-".into(), |o| o.0.to_string()),
        hex(&f.admiral_name),
        join([f.aggression, f.caution, f.cunning, f.rank, f.supplied as u8], "."),
        join(f.hulls, "."),
    ].join(":")
}

fn decode_fleet(text: &str) -> Result<OrbitFleet, String> {
    let [id, owner, name, admiral, admiral_name, skill, ships] = fields(text, ':')?;
    let [aggression, caution, cunning, rank, supplied] = fields(skill, '.')?;
    Ok(OrbitFleet {
        id: FleetId(parse(id)?),
        side: side(owner)?,
        name: unhex(name)?,
        admiral: if admiral == "-" { None } else { Some(OfficerId(parse(admiral)?)) },
        admiral_name: unhex(admiral_name)?,
        aggression: parse(aggression)?,
        caution: parse(caution)?,
        cunning: parse(cunning)?,
        rank: parse(rank)?,
        supplied: match supplied { "0" => false, "1" => true, _ => return Err(ERROR.into()) },
        hulls: hulls(ships)?,
    })
}

fn hulls_fit(hulls: &Hulls, side: Side) -> bool {
    // Every fleet keeps its flagship.
    hulls[0] > 0 && hulls.iter().zip(ROSTER).all(|(&h, class)| h <= class.hull(side))
}
/// Within the limits the clash arithmetic relies on.
fn sound(f: &OrbitFleet) -> bool {
    [f.aggression, f.caution, f.cunning].iter().all(|&v| v <= 100) && f.rank <= 3 && hulls_fit(&f.hulls, f.side)
}

fn decode_report(text: &str) -> Result<OrbitReport, String> {
    let [battle, site, turn, seed, stances, fleets] = fields(text, ',')?;
    let site = match site.split_once('-') {
        Some((from, to)) => Site::Lane { from: WorldId(parse(from)?), to: WorldId(parse(to)?) },
        None => Site::World(WorldId(parse(site)?)),
    };
    let [league, synod] = fields(stances, '.')?;
    let stances = [stance(league)?, stance(synod)?];
    let fleets = rows(fleets, '/').map(decode_fleet).collect::<Result<Vec<_>, _>>()?;
    let count = |side| fleets.iter().filter(|f| f.side == side).count();
    if SIDES.iter().any(|&s| !(1..=LINE_FLEETS).contains(&count(s)))
        || !fleets.is_sorted_by_key(|f| f.side as u8)
        || !fleets.iter().all(sound)
    {
        return Err(ERROR.into());
    }
    Ok(clash::fight(BattleId(parse(battle)?), site, parse(turn)?, parse(seed)?, stances, fleets))
}

impl Orbit {
    pub(crate) fn encode(&self) -> String {
        let hulls = join(self.hulls.iter().map(|(id, h)| format!("{}:{}", id.0, join(*h, "."))), ";");
        let reports = self.reports.iter().map(|r| {
            let site = match r.site {
                Site::World(at) => at.0.to_string(),
                Site::Lane { from, to } => format!("{}-{}", from.0, to.0),
            };
            let fleets = join(r.fleets.iter().map(encode_fleet), "/");
            let stances = join(r.stances.map(|s| s as u8), ".");
            format!("{},{site},{},{},{stances},{fleets}", r.battle.0, r.turn, r.seed)
        });
        format!("{}|{}|{hulls}|{}", self.stance as u8, join(self.seen.iter().map(|&s| s as u8), "."), join(reports, ";"))
    }

    pub(crate) fn decode(text: &str) -> Result<Self, String> {
        let [current, seen, ships, reports] = fields(text, '|')?;
        let mut orbit = Self {
            stance: stance(current)?,
            seen: rows(seen, '.').map(stance).collect::<Result<_, _>>()?,
            hulls: BTreeMap::new(),
            reports: rows(reports, ';').map(decode_report).collect::<Result<_, _>>()?,
        };
        for row in rows(ships, ';') {
            let [id, ships] = fields(row, ':')?;
            if orbit.hulls.insert(FleetId(parse(id)?), hulls(ships)?).is_some() {
                return Err(ERROR.into());
            }
        }
        Ok(orbit)
    }

    pub(crate) fn validate(&self, c: &Campaign) -> Result<(), &'static str> {
        if self.seen.len() > MEMORY {
            return Err("invalid orbit memory");
        }
        for (&id, hulls) in &self.hulls {
            // A fleet disbanded this turn keeps its record until the turn ends.
            let fits = match c.fleet(id) {
                Some(f) => hulls_fit(hulls, f.side),
                None => id.0 < c.next_fleet,
            };
            if !fits {
                return Err("invalid ship damage");
            }
        }
        let mut battles: Vec<_> = self.reports.iter().map(|r| r.battle).collect();
        battles.sort();
        battles.dedup();
        if battles.len() != self.reports.len() {
            return Err("duplicate orbit report");
        }
        for r in &self.reports {
            let placed = match r.site {
                Site::World(at) => c.world(at).is_some(),
                Site::Lane { from, to } => c.world(from).is_some() && c.neighbours(from).contains(&to),
            };
            let mut ids: Vec<_> = r.fleets.iter().map(|f| f.id).collect();
            ids.sort();
            ids.dedup();
            let crews = r.fleets.iter().all(|f| {
                f.id.0 < c.next_fleet && f.admiral.is_none_or(|o| c.officer(o).is_some())
                    && c.fleet(f.id).is_none_or(|now| now.side == f.side)
            });
            if !placed || !crews || ids.len() != r.fleets.len() || r.battle.0 >= c.next_battle || r.turn > c.turn {
                return Err("invalid orbit report");
            }
        }
        Ok(())
    }
}
