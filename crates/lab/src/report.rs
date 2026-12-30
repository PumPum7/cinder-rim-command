use sim::*;
const TPS: u32 = TICKS_PER_SECOND;
const SIDES: [Side; 2] = [Side::League, Side::Synod];
fn index(side: Side) -> usize {
    usize::from(side == Side::Synod)
}
fn ratio(n: u64, d: u64) -> f64 {
    n as f64 / d.max(1) as f64
}
fn pct(n: u64, d: u64) -> f64 {
    100. * ratio(n, d)
}
fn add<T: Eq>(counts: &mut Vec<(T, u64)>, key: T, n: u64) {
    if let Some((_, v)) = counts.iter_mut().find(|(k, _)| *k == key) {
        *v += n
    } else {
        counts.push((key, n))
    }
}
fn show<T: std::fmt::Debug>(counts: &[(T, u64)]) {
    let total = counts.iter().map(|(_, n)| n).sum();
    let mut items: Vec<_> = counts
        .iter()
        .map(|(key, n)| format!("{key:?} {:.1}%", pct(*n, total)))
        .collect();
    items.sort();
    println!("  {}", items.join("  "));
}
#[derive(Default, Clone)]
pub struct Watch {
    last: Option<Stance>,
    moving_from: Option<(Pos, u32)>,
    stuck: bool,
    outside: bool,
    retreat: u32,
}
#[derive(Default)]
struct Army {
    wins: u64,
    troops: u64,
    squads: u64,
    losses: u64,
    routs: u64,
    control: u64,
    changes: u64,
    active: u64,
    stances: Vec<(Stance, u64)>,
    reasons: Vec<(Reason, u64)>,
}
impl Army {
    fn dithering(&self) -> f64 {
        ratio(self.changes, self.active) * 60. * TPS as f64
    }
}
#[derive(Default)]
pub struct Report {
    armies: [Army; 2],
    ends: Vec<(EndReason, u64)>,
    battles: u64,
    ticks: u64,
    objectives: u64,
    settled: u64,
    concluded: u64,
    decisions: u64,
    consequences: u64,
    heals: u64,
    launches: u64,
    landings: u64,
    loads: u64,
    unloads: u64,
    reinforcements: u64,
    warnings: u64,
    impacts: u64,
    covers: u64,
    gunship_runs: u64,
    final_stages: Vec<(usize, u64)>,
    // Frequency and earliest (seed, tick, squad) for each diagnostic.
    alerts: std::collections::BTreeMap<&'static str, (u64, (u64, u32, u32))>,
}
impl Report {
    pub fn merge(&mut self, other: Self) {
        self.battles += other.battles;
        for (k, v) in other.ends {
            add(&mut self.ends, k, v);
        }
        self.ticks += other.ticks;
        self.objectives += other.objectives;
        self.settled += other.settled;
        self.concluded += other.concluded;
        self.decisions += other.decisions;
        self.consequences += other.consequences;
        self.heals += other.heals;
        self.launches += other.launches;
        self.landings += other.landings;
        self.loads += other.loads;
        self.unloads += other.unloads;
        self.reinforcements += other.reinforcements;
        self.warnings += other.warnings;
        self.impacts += other.impacts;
        self.covers += other.covers;
        self.gunship_runs += other.gunship_runs;
        for (stage, count) in other.final_stages {
            add(&mut self.final_stages, stage, count);
        }
        for (a, b) in self.armies.iter_mut().zip(other.armies) {
            a.wins += b.wins;
            a.troops += b.troops;
            a.squads += b.squads;
            a.losses += b.losses;
            a.routs += b.routs;
            a.control += b.control;
            a.changes += b.changes;
            a.active += b.active;
            for (k, v) in b.stances {
                add(&mut a.stances, k, v)
            }
            for (k, v) in b.reasons {
                add(&mut a.reasons, k, v)
            }
        }
        for (key, (n, first)) in other.alerts {
            let v = self.alerts.entry(key).or_insert((0, first));
            v.0 += n;
            v.1 = v.1.min(first);
        }
    }
    fn flag(&mut self, key: &'static str, seed: u64, tick: u32, id: u32, verbose: bool) {
        self.alerts.entry(key).or_insert((0, (seed, tick, id))).0 += 1;
        if verbose {
            println!("{:7.2}s  ! #{id} {key}", tick as f64 / TPS as f64)
        }
    }
    pub fn sample(
        &mut self,
        b: &Battle,
        watches: &mut [Watch],
        seed: u64,
        verbose: bool,
    ) -> Result<(), String> {
        for o in b.objectives() {
            self.objectives += 1;
            if let Some(side) = o.owner {
                self.armies[index(side)].control += 1
            }
        }
        let tick = b.tick();
        let bounds = b.terrain().half_size;
        for (s, w) in b.squads().iter().zip(watches) {
            let id = s.setup.id.0;
            let valid = |p: Pos| p.x.is_finite() && p.y.is_finite();
            if !(0.0..=1.).contains(&s.morale)
                || !(0.0..=1.).contains(&s.suppression)
                || s.decision
                    .and_then(|d| d.move_to)
                    .is_some_and(|p| !valid(p))
            {
                return Err(format!(
                    "tick {tick}: invalid squad #{id} morale {}, suppression {}, {:?}",
                    s.morale, s.suppression, s.decision
                ));
            }
            for unit in &s.soldiers {
                if !valid(unit.pos) || !valid(unit.facing) || !unit.health.is_finite() {
                    return Err(format!("tick {tick}: invalid soldier #{id}: {unit:?}"));
                }
                if !w.outside
                    && (unit.pos.x.abs() > bounds.x + 0.001 || unit.pos.y.abs() > bounds.y + 0.001)
                {
                    w.outside = true;
                    self.flag("outside", seed, tick, id, verbose);
                }
            }
            // Passengers are off the field. A new movement window begins on exit.
            if s.carrier.is_some() || s.exit.is_some() {
                w.last = None;
                w.retreat = 0;
                w.moving_from = None;
                continue;
            }
            // Reserves wait at their landing zone before arriving. Their real
            // movement window begins on reinforcement, not on deployment.
            if b.in_reserve(s.setup.id) {
                w.last = None;
                w.retreat = 0;
                w.moving_from = None;
                continue;
            }
            if s.alive() == 0 {
                continue;
            }
            let Some(d) = s.decision else { continue };
            let a = &mut self.armies[index(s.setup.side)];
            a.active += 1;
            add(&mut a.stances, d.stance, 1);
            add(&mut a.reasons, d.reason, 1);
            if w.last.replace(d.stance).is_some_and(|old| old != d.stance) {
                a.changes += 1
            }
            // A routed remnant may be permanently out of the fight. This is not
            // an officer choosing to keep retreating.
            if s.routed {
                w.retreat = 0;
                w.moving_from = None;
                continue;
            }
            if d.stance == Stance::Retreat {
                w.retreat += 1;
                if w.retreat == 60 * TPS {
                    self.flag("60s retreat", seed, tick, id, verbose)
                }
            } else {
                w.retreat = 0
            }
            if !w.stuck {
                let p = s.centre();
                let pinned = !s.setup.kind.is_vehicle()
                    && d.stance == Stance::Advance
                    && s.suppression >= rules::Rules::standard().pinned;
                // Infantry can deliberately settle away from their goal behind cover.
                let tolerance = if s.setup.kind.is_vehicle() { 3.0 } else { 6.0 };
                if !pinned
                    && d.move_to
                        .is_some_and(|target| target.distance(p) > tolerance)
                {
                    let (origin, start) = *w.moving_from.get_or_insert((p, tick));
                    if p.distance(origin) > 2. {
                        w.moving_from = Some((p, tick))
                    } else if tick - start >= 10 * TPS {
                        w.stuck = true;
                        self.flag("stuck", seed, tick, id, verbose);
                        if verbose {
                            println!(
                                "  at ({:.1},{:.1}), suppression {:.2}, {:?}",
                                p.x, p.y, s.suppression, d
                            );
                        }
                    }
                } else {
                    w.moving_from = None
                }
            }
        }
        Ok(())
    }
    pub fn event(&mut self, b: &Battle, e: Event, verbose: bool) {
        use EventKind::*;
        match e.kind {
            Routed { squad } => self.armies[index(b.squad(squad).unwrap().setup.side)].routs += 1,
            Settled(_) => self.settled += 1,
            Concluded(_) => self.concluded += 1,
            Healed { .. } => self.heals += 1,
            ShellLaunched { .. } => self.launches += 1,
            ShellLanded { .. } => self.landings += 1,
            Loaded { .. } => self.loads += 1,
            Unloaded { .. } => self.unloads += 1,
            Reinforced { .. } => self.reinforcements += 1,
            OrbitalWarning { .. } => self.warnings += 1,
            OrbitalImpact { .. } => self.impacts += 1,
            CoverDestroyed { .. } => self.covers += 1,
            GunshipRun { .. } => self.gunship_runs += 1,
            _ => {}
        }
        if !verbose || matches!(e.kind, Shot { .. }) {
            return;
        }
        print!("{:7.2}s  ", e.tick as f64 / TPS as f64);
        match e.kind {
            Decided { squad, decision: d } => {
                let s = b.squad(squad).unwrap();
                let p = s.centre();
                print!(
                    "#{} ({:.0},{:.0}) {:?}: {:?}",
                    squad.0, p.x, p.y, d.stance, d.reason
                );
                if let Some(t) = d.target {
                    print!(" vs #{}", t.0)
                }
                if let Some(g) = d.move_to {
                    print!(" → ({:.0},{:.0})", g.x, g.y)
                }
                println!(" [morale {:.0}%]", s.morale * 100.);
            }
            Casualty { squad, soldier, .. } => println!("#{} lost unit {soldier}", squad.0),
            Routed { squad } => println!("#{} routed", squad.0),
            Rallied { squad } => println!("#{} rallied", squad.0),
            Healed {
                squad,
                target,
                soldier,
                ..
            } => println!("#{} healed #{} unit {soldier}", squad.0, target.0),
            ShellLaunched { squad, to, .. } => {
                println!("#{} launched at ({:.0},{:.0})", squad.0, to.x, to.y)
            }
            ShellLanded { squad, pos, .. } => {
                println!("#{} shell landed at ({:.0},{:.0})", squad.0, pos.x, pos.y)
            }
            Loaded { carrier, squad } => println!("#{} boarded #{}", squad.0, carrier.0),
            Unloaded { carrier, squad, .. } => println!("#{} left #{}", squad.0, carrier.0),
            Reinforced { squad, pos } => {
                println!("#{} arrived at ({:.0},{:.0})", squad.0, pos.x, pos.y)
            }
            OrbitalWarning {
                side,
                pos,
                lands,
                radius,
            } => println!(
                "{side:?} strike warned at ({:.0},{:.0}), lands at {:.1}s, radius {:.0} m",
                pos.x,
                pos.y,
                lands as f64 / TPS as f64,
                radius
            ),
            OrbitalImpact { side, pos, radius } => println!(
                "{side:?} strike hit ({:.0},{:.0}), radius {:.0} m",
                pos.x, pos.y, radius
            ),
            CoverDestroyed { index, pos } => {
                println!("cover {index} destroyed at ({:.0},{:.0})", pos.x, pos.y)
            }
            GunshipRun { side, from, to } => println!(
                "{side:?} gunship run ({:.0},{:.0}) → ({:.0},{:.0})",
                from.x, from.y, to.x, to.y
            ),
            Asked { decision } => println!("Decision {decision} pending"),
            Settled(d) => println!(
                "#{} {:?}: {:?} by {:?}",
                d.squad.0, d.situation, d.choice, d.by
            ),
            Concluded(d) => println!("#{} {:?}: {:?}", d.squad.0, d.situation, d.outcome),
            Surrendered { squad, to } => println!("#{} surrendered to {to:?}", squad.0),
            PrizeExposed(prize) => println!("Prize exposed: {prize:?}"),
            PrizeClosed { prize, taken } => println!("Prize closed: {prize:?}, taken={taken}"),
            ObjectiveTaken { side, objective } => println!("{side:?} took objective {objective}"),
            Ended { winner } => println!(
                "{}",
                winner.map_or("Draw".into(), |s| format!("{s:?} wins"))
            ),
            Shot { .. } => unreachable!(),
        }
    }
    pub fn finish(&mut self, b: &Battle, result: BattleResult, seed: u64) -> Result<(), String> {
        self.battles = 1;
        self.decisions = result.decisions.len() as u64;
        self.consequences = result.consequences.len() as u64;
        for s in b.squads().iter().filter(|s| s.carrier.is_some()) {
            self.flag("aboard at end", seed, b.tick(), s.setup.id.0, false);
        }
        for s in b.squads().iter().filter(|s| b.in_reserve(s.setup.id)) {
            self.flag("in reserve at end", seed, b.tick(), s.setup.id.0, false);
        }
        self.ticks = b.tick() as u64;
        if b.highwater() {
            add(&mut self.final_stages, b.stage(), 1);
        }
        add(&mut self.ends, result.end, 1);
        if result.end == EndReason::TimeLimit {
            self.flag("time limit", seed, b.tick(), 0, false);
        }
        if let Some(side) = result.winner {
            self.armies[index(side)].wins = 1;
        }
        for s in result.squads {
            if !(0.0..=1.00001).contains(&s.health)
                || s.survivors.saturating_add(s.captured) > s.started
            {
                return Err(format!("invalid result {s:?}"));
            }
            let a = &mut self.armies[index(s.side)];
            a.losses += (s.started - s.survivors - s.captured) as u64;
            a.troops += s.survivors as u64;
            a.squads += u64::from(s.survivors > 0);
        }
        Ok(())
    }
    pub fn summary(&self, label: &str) {
        let [l, s] = &self.armies;
        let n = self.battles;
        println!(
            "{label} ({n}) | League {:.1}% Synod {:.1}% draw {:.1}% | mean {:.1}s",
            pct(l.wins, n),
            pct(s.wins, n),
            pct(n - l.wins - s.wins, n),
            ratio(self.ticks, n) / TPS as f64
        );
        show(&self.ends);
        println!(
            "  decisions: {} settled, {} concluded, {} in results, {} consequences",
            self.settled, self.concluded, self.decisions, self.consequences
        );
        if self.heals + self.launches + self.loads + self.unloads > 0 {
            println!(
                "  specialists: {} heals, {}/{} shells fired/landed, {}/{} rides in/out",
                self.heals, self.launches, self.landings, self.loads, self.unloads
            );
        }
        if self.reinforcements + self.warnings + self.impacts + self.covers > 0 {
            println!(
                "  operations: {} arrivals, {} strike warnings, {} impacts, {} cover destroyed",
                self.reinforcements, self.warnings, self.impacts, self.covers
            );
        }
        if !self.final_stages.is_empty() {
            println!("  Highwater: {} gunship runs | final stage:", self.gunship_runs);
            show(&self.final_stages);
        }
        for (k, (count, (seed, tick, id))) in &self.alerts {
            print!("  {k}: {count} (first seed {seed}, tick {tick}");
            if *k != "time limit" {
                print!(", #{id}")
            }
            println!(")")
        }
    }
    pub fn details(&self) {
        self.summary("total");
        for (side, a) in SIDES.iter().zip(&self.armies) {
            println!(
                "{side:?} | {:.2} casualties, {:.2} routs per battle | control {:.1}% | {:.2} changes/squad/min",
                ratio(a.losses, self.battles),
                ratio(a.routs, self.battles),
                pct(a.control, self.objectives),
                a.dithering()
            );
            show(&a.stances);
            show(&a.reasons);
        }
    }
    pub fn csv(&self) -> String {
        let [l, s] = &self.armies;
        let winner = if l.wins > 0 {
            "League"
        } else if s.wins > 0 {
            "Synod"
        } else {
            "Draw"
        };
        let end = self.ends[0].0;
        format!(
            "{winner},{end:?},{:.2},{},{},{},{},{},{}",
            self.ticks as f64 / TPS as f64,
            l.troops,
            l.squads,
            l.routs,
            s.troops,
            s.squads,
            s.routs
        )
    }
    pub fn balance_row(&self, variant: &str, seed: u64) {
        let n = self.battles;
        let [l, s] = &self.armies;
        println!(
            "{variant},{seed},{n},{},{},{},{:.2},{:.2}",
            l.wins,
            s.wins,
            n - l.wins - s.wins,
            pct(l.wins, n),
            ratio(self.ticks, n) / TPS as f64
        );
    }
    pub fn comparison(&self, name: &str) {
        let a = &self.armies[0];
        let n = self.battles;
        print!(
            "League {name:>14} | win {:5.1}% | losses {:5.1} | routs {:.2} | changes/min {:.2}",
            pct(a.wins, n),
            ratio(a.losses, n),
            ratio(a.routs, n),
            a.dithering()
        );
        show(&a.stances);
    }
}
