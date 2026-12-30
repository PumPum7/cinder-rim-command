//! Strategic stops. Forecasts run on a snapshot, never advancing the real war.
use super::{Action, Desk, Page, chart::*, count, map::tint, verdict};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use campaign::{BattleReport, Campaign, EndCause, Forecast, Phase, Site, rules};
use sim::Side::{self, League, Synod};

const TRIALS: u32 = 10;
#[derive(Default)]
pub(super) struct Briefing {
    computation: Option<Task<Option<Forecast>>>,
    prediction: Option<Forecast>,
    deployment: Vec<sim::SquadSetup>,
    operations: sim::Operations,
    pub report: Option<BattleReport>,
    pub losses: Vec<(Side, String, &'static str)>,
    /// A side can attempt one walker recovery per battle. Evacuation follows field losses.
    pub evacuation: Option<(campaign::BattleId, String)>,
    pub withdrawal: Option<(Site, usize)>,
}

impl Briefing {
    pub fn prepare(&mut self, game: &Campaign) {
        let Some(id) = game.pending_battles().first().map(|b| b.id) else {
            return;
        };
        let (setup, _) = game.battle_setup(id).expect("pending battle");
        self.operations = setup.operations;
        self.deployment = setup.squads;
        // Match Battle::squads() and the roster numbers used for orders.
        self.deployment.sort_by_key(|s| s.id);
        let copy = game.clone();
        self.computation =
            Some(AsyncComputeTaskPool::get().spawn(async move { copy.forecast(id, TRIALS) }));
    }
}

impl Desk {
    pub fn aftermath(&mut self, report: BattleReport) {
        self.collect();
        self.report(format!(
            "{} / Field losses L {} S {}",
            verdict(report.winner),
            lost(&report, League),
            lost(&report, Synod)
        ));
        self.brief.report = Some(report);
        self.page = Page::Debrief;
    }
    pub fn withdraw(&mut self) -> Result<(), campaign::CommandError> {
        let battle = self
            .game
            .pending_battles()
            .first()
            .ok_or(campaign::CommandError::UnknownId)?;
        let w = self.game.withdrawal(League, battle.id)?;
        let site = battle.site;
        self.game.withdraw(League, battle.id)?;
        self.collect();
        self.brief.withdrawal = Some((site, w.garrison_lost));
        self.page = Page::Debrief;
        Ok(())
    }
}

fn lost(report: &BattleReport, side: Side) -> u32 {
    report
        .squads
        .iter()
        .filter(|s| s.side == side)
        .map(|s| s.before.saturating_sub(s.after))
        .sum()
}

fn choice(c: &mut Chart, x: f32, a: Action, label: &str, primary: bool) {
    c.button(
        Rect::from_center_size(vec2(x, -248.), vec2(218., 46.)),
        a,
        label,
        primary,
    );
}
const COLUMNS: [(Side, f32, &str); 2] = [
    (League, -464., "TIDAL LEAGUE"),
    (Synod, 24., "CINDER SYNOD"),
];

/// The destination is the backdrop to a lane encounter, not its battlefield.
fn hero(c: &mut Chart, d: &Desk, site: Site, caption: &str, title: &str) {
    let at = match site {
        Site::World(w) => w,
        Site::Lane { to, .. } => to,
    };
    let w = &d.game.worlds()[at.0 as usize];
    let accent = tint(w.owner);
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1020., 632.)), NAVY);
    c.ink.line(vec2(-510., 315.), vec2(510., 315.), 3., accent);
    let p = vec2(-438., 239.);
    c.ink
        .disk(p, 72., accent.with_alpha(0.52), accent.with_alpha(0.));
    c.ink.world(p, 43., at);
    c.label(vec2(-356., 284.), 15., accent, caption);
    let size = if title.chars().count() > 49 { 22. } else { 26. };
    c.label(vec2(-356., 248.), size, WHITE, title);
    let key = format!("world.{}.arrival", super::dispatch::slug(&w.name));
    let arrival = super::dispatch::voice(include_str!("../../../../assets/text/worlds.txt"), &key)
        .unwrap_or_else(|| campaign::content::worlds()[at.0 as usize].about);
    for (i, line) in super::dispatch::wrap(arrival, 89).iter().enumerate() {
        c.label(vec2(-356., 209. - i as f32 * 19.), 15., QUIET, line);
    }
}

fn card(c: &mut Chart, x: f32, side: Side, bottom: f32) {
    let color = tint(Some(side));
    c.rect(
        Rect::from_corners(vec2(x - 14., bottom), vec2(x + 456., 162.)),
        color.with_alpha(0.064),
    );
    c.ink
        .line(vec2(x - 14., 162.), vec2(x + 456., 162.), 3., color);
}

fn units(c: &mut Chart, start: Vec2, color: Color, kinds: impl Iterator<Item = sim::UnitKind>) {
    let mut tally = [0; sim::UnitKind::ALL.len()];
    for k in kinds {
        tally[k as usize] += 1;
    }
    let mut x = start.x;
    for kind in sim::UnitKind::ALL {
        let n = tally[kind as usize];
        if n > 0 {
            c.ink.icon(vec2(x + 8., start.y), kind, 16., color);
            c.label(vec2(x + 30., start.y), 15., WHITE, n.to_string());
            x += 55.;
        }
    }
}

fn contact(c: &mut Chart, d: &Desk) {
    let g = &d.game;
    let b = &g.pending_battles()[0];
    hero(
        c,
        d,
        b.site,
        "CONTACT   /   ORDERS REQUESTED",
        &g.battle_name(b.site),
    );
    if let Some(report) = g.orbit_for(b.id) {
        let control = match report.control {
            Some(League) => "League control",
            Some(Synod) => "Synod control",
            None => "Contested",
        };
        c.label(
            vec2(-70., 284.),
            15.,
            tint(report.control),
            format!(
                "Orbit: {control} / Lost L{} S{}",
                report.losses(League),
                report.losses(Synod)
            ),
        );
        c.button(
            Rect::from_center_size(vec2(385., 284.), vec2(186., 36.)),
            Action::Replay,
            "Replay fleet battle",
            false,
        );
    }
    for (side, x, label) in COLUMNS {
        let color = tint(Some(side));
        let role = if b.attacker == side {
            "Attacking"
        } else {
            "Defending"
        };
        card(c, x, side, -40.);
        let squads = d.brief.deployment.iter().filter(|s| s.side == side);
        let first = squads
            .clone()
            .find(|s| c.illustrated(&s.officer.name))
            .or_else(|| squads.clone().next());
        if let Some(s) = first {
            if c.illustrated(&s.officer.name) {
                c.poster(&s.officer.name, "", vec2(x + 44., 90.), 108., color);
            } else {
                c.ink.icon(vec2(x + 44., 90.), s.kind, 64., color);
            }
            c.label(vec2(x + 104., 79.), 15., WHITE, &s.officer.name);
        }
        let text = x + 104.;
        c.label(vec2(text, 135.), 18., color, format!("{label} / {role}"));
        let mut names: Vec<_> = g
            .fleets()
            .iter()
            .filter(|f| f.side == side && b.fleets.contains(&f.id))
            .map(|f| f.name.as_str())
            .collect();
        if let Site::World(w) = b.site
            && g.world(w)
                .is_some_and(|w| w.owner == Some(side) && !w.garrison.is_empty())
        {
            names.push("Garrison");
        }
        let mut who = names.join(" + ");
        if who.chars().count() > 36 {
            who = format!("{} + {} more", names[0], names.len() - 1);
        }
        c.label(vec2(text, 106.), 15., WHITE, who);
        let soldiers = squads
            .clone()
            .filter(|s| !s.kind.is_vehicle())
            .map(|s| s.stats.soldiers as usize)
            .sum::<usize>();
        let vehicles = squads.clone().filter(|s| s.kind.is_vehicle()).count();
        c.label(
            vec2(text, 49.),
            14.,
            QUIET,
            format!(
                "{} / {} / {}",
                count(squads.clone().count(), "squad"),
                count(soldiers, "soldier"),
                count(vehicles, "vehicle")
            ),
        );
        let ops = &d.brief.operations;
        let prefix = if side == League { 'L' } else { 'S' };
        let fire = ops.orbital[side as usize];
        let support = if fire {
            "Orbital fire: yes"
        } else if g.orbit_denied(b.id, side) {
            "Orbital: denied"
        } else {
            "Orbital fire: no"
        };
        c.label(
            vec2(x + 299., 79.),
            14.,
            if fire { color } else { QUIET },
            support,
        );
        // Keep the codes in roster order even when arrivals are interleaved.
        let two_rows = squads.clone().count() > 6;
        for (i, squad) in squads.enumerate() {
            let code = format!("{prefix}{}", i + 1);
            let left = x + 74. * (i % 6) as f32;
            let y = if two_rows {
                19. - (i / 6) as f32 * 33.
            } else {
                4.
            };
            c.ink.icon(vec2(left + 8., y), squad.kind, 16., color);
            c.label(vec2(left + 19., y), 14., WHITE, code);
            // Enemy flight times and destinations are not public at contact.
            if side == League
                && let Some((_, tick)) = ops.arrivals.iter().find(|(id, _)| *id == squad.id)
            {
                let eta = tick.div_ceil(sim::TICKS_PER_SECOND);
                c.label(vec2(left + 46., y), 13., LEAGUE, format!("{eta}s"));
            }
        }
    }
    let ops = &d.brief.operations;
    let intact = ops
        .structures
        .iter()
        .filter(|i| !ops.ruins.contains(i))
        .count();
    let relief = d
        .brief
        .deployment
        .iter()
        .any(|s| s.side == League && ops.arrivals.iter().any(|(id, _)| *id == s.id));
    if relief {
        c.label(vec2(-464., -64.), 15., LEAGUE, "Times show relief arrivals");
    }
    if !ops.ruins.is_empty() || intact > 0 {
        c.label(
            vec2(if relief { -218. } else { -464. }, -64.),
            15.,
            WHITE,
            format!(
                "Ruins: {}   /   Destructible structures: {intact}",
                ops.ruins.len()
            ),
        );
    }
    if let Some(order) = g
        .council()
        .active
        .filter(|o| *o != campaign::Directive::Salvage)
        && matches!(b.site, Site::World(_))
    {
        c.label(
            vec2(235., -64.),
            15.,
            LEAGUE,
            format!("Order: {}", order.title()),
        );
    }
    let forecast_y =
        if ops.ruins.is_empty() && intact == 0 && !relief && g.council().active.is_none() {
            -72.
        } else {
            -94.
        };
    if let Some(pred) = d.brief.prediction {
        let margin = pred.league as i32 - pred.synod as i32;
        let (words, color) = match margin {
            ..=-7 => ("Very unfavourable", SYNOD),
            -6..=-3 => ("Unfavourable", SYNOD),
            -2..=2 => ("Evenly matched", WHITE),
            3..=6 => ("Favourable", LEAGUE),
            _ => ("Very favourable", LEAGUE),
        };
        c.label(
            vec2(-464., forecast_y),
            19.,
            color,
            format!("League outlook: {words}"),
        );
        c.label(
            vec2(24., forecast_y),
            15.,
            QUIET,
            format!("Rough estimate from {TRIALS} trial battles"),
        );
    } else {
        c.center(
            vec2(0., forecast_y),
            16.,
            QUIET,
            "Staff running trial battles...",
        );
    }
    c.label(
        vec2(-464., -128.),
        16.,
        WHITE,
        if ops.highwater {
            "Highwater   /   Centre scores double at 0:40, then flanks at 1:25. Watch for gunships."
        } else {
            "Fight in person or let your officers run the battle. Both cost real troops."
        },
    );
    match g.withdrawal(League, b.id) {
        Ok(w) => {
            let dest =
                w.to.map(|id| format!("to {}", d.name(id)))
                    .unwrap_or_else(|| "to your side of the lane".into());
            c.label(
                vec2(-464., -162.),
                16.,
                QUIET,
                format!(
                    "Withdraw {dest}: yield the field and lose about {:.0}% of troops and hull.",
                    rules::PURSUIT_LOSS * 100.
                ),
            );
            if w.garrison_lost > 0 {
                c.label(
                    vec2(-464., -193.),
                    16.,
                    SYNOD,
                    format!(
                        "{} cannot board and will be captured.",
                        count(w.garrison_lost, "garrison squad")
                    ),
                );
            }
            choice(c, -116., Action::Withdraw, "Withdraw", false);
        }
        Err(e) => c.label(
            vec2(-464., -162.),
            16.,
            QUIET,
            format!("Cannot withdraw: {e}."),
        ),
    }
    choice(
        c,
        -355.,
        Action::Page(Page::Inspect),
        "Back to chart",
        false,
    );
    choice(c, 116., Action::Resolve, "Let officers fight", false);
    choice(c, 355., Action::Battle, "Fight battle", true);
}

fn debrief(c: &mut Chart, d: &Desk) {
    let info = &d.brief;
    if let Some(r) = &info.report {
        hero(
            c,
            d,
            r.site,
            &format!(
                "AFTER ACTION   /   {}   /   FIELD HOSPITAL RETURNS INCLUDED",
                verdict(r.winner)
            ),
            &r.name,
        );
    } else if let Some((site, n)) = info.withdrawal {
        hero(
            c,
            d,
            site,
            &format!(
                "WITHDRAWAL   /   {} left behind",
                count(n, "garrison squad")
            ),
            &d.game.battle_name(site),
        );
    }
    for (side, x, label) in COLUMNS {
        let color = tint(Some(side));
        let entries: Vec<_> = info.losses.iter().filter(|(s, ..)| *s == side).collect();
        card(c, x, side, -197.);
        c.label(vec2(x, 132.), 18., color, label);
        if let Some(r) = &info.report {
            let destroyed = r
                .squads
                .iter()
                .filter(|s| s.side == side && s.destroyed)
                .count();
            c.label(
                vec2(x, 100.),
                16.,
                WHITE,
                format!(
                    "Field losses: {} / {} destroyed",
                    lost(r, side),
                    count(destroyed, "squad")
                ),
            );
        } else {
            c.label(
                vec2(x, 100.),
                16.,
                WHITE,
                if side == League {
                    format!(
                        "Pursuit cost about {:.0}% of troops and hull",
                        rules::PURSUIT_LOSS * 100.
                    )
                } else {
                    "Field conceded to the Synod".into()
                },
            );
        }
        let pictured = entries.iter().find(|(_, name, _)| c.illustrated(name));
        if let Some((_, name, fate)) = pictured {
            let variant = match *fate {
                "wounded" => "_wounded",
                "captured" => "_captured",
                _ => "",
            };
            c.poster(name, variant, vec2(x + 58., -3.), 144., color);
        }
        if entries.is_empty() {
            c.label(vec2(x, 45.), 16., QUIET, "No officers lost.");
        }
        let offset = if pictured.is_some() { 132. } else { 0. };
        let step = if entries.len() > 8 { 20. } else { 27. };
        for (i, (_, name, fate)) in entries.iter().take(12).enumerate() {
            let y = 53. - i as f32 * step;
            if let Some(o) = d.game.officers().iter().find(|o| o.name == *name) {
                c.ink.icon(vec2(x + offset + 8., y), o.branch, 16., color);
            }
            c.label(
                vec2(x + offset + 27., y),
                15.,
                WHITE,
                format!("{name}: {fate}"),
            );
        }
        if entries.len() > 12 {
            c.label(
                vec2(x + offset, -186.),
                14.,
                QUIET,
                format!("+{}", count(entries.len() - 12, "other officer")),
            );
        }
    }
    if let Some((id, notice)) = &info.evacuation
        && info.report.as_ref().is_some_and(|r| r.battle == *id)
    {
        c.ink
            .icon(vec2(-451., -245.), sim::UnitKind::Walker, 24., LEAGUE);
        for (i, line) in super::dispatch::wrap(notice, 66).iter().enumerate() {
            c.label(vec2(-421., -235. - i as f32 * 21.), 16., WHITE, line);
        }
    }
    let end = matches!(d.game.phase(), Phase::Over(_));
    choice(
        c,
        355.,
        Action::Page(if end { Page::Final } else { Page::Inspect }),
        if end {
            "Campaign result"
        } else {
            "Back to chart"
        },
        true,
    );
}

fn guide(c: &mut Chart, d: &Desk) {
    let capital = d.name(campaign::content::SYNOD_CAPITAL);
    let home = d.name(campaign::content::LEAGUE_CAPITAL);
    let held = d
        .game
        .worlds()
        .iter()
        .filter(|w| w.owner == Some(League))
        .count();
    c.rect(Rect::from_center_size(Vec2::ZERO, vec2(1020., 618.)), NAVY);
    c.ink.line(vec2(-510., 309.), vec2(510., 309.), 3., LEAGUE);
    c.label(
        vec2(-464., 270.),
        16.,
        LEAGUE,
        "TIDAL LEAGUE    /    CAMPAIGN GUIDE",
    );
    if !matches!(d.game.phase(), Phase::Over(_)) {
        c.button(
            Rect::from_center_size(vec2(336., 270.), vec2(256., 34.)),
            Action::GuideCampaign,
            if d.tour == super::tour::Tour::Off {
                "Guide this turn"
            } else {
                "Restart turn guide"
            },
            false,
        );
    }
    c.label(
        vec2(-464., 226.),
        24.,
        WHITE,
        format!(
            "Hold {capital} for {} turns or control {} worlds.",
            rules::CAPITAL_HOLD_TURNS,
            rules::DOMINION
        ),
    );
    c.label(
        vec2(-464., 188.),
        16.,
        QUIET,
        format!(
            "You control {}. Defend {home}. The Synod can win the same way.",
            count(held, "world")
        ),
    );
    c.ink.line(vec2(-464., 162.), vec2(464., 162.), 2., BLUE);
    let sections = [
        (
            -464.,
            131.,
            "01   /   Give orders",
            [
                "Select a fleet. Right-click its destination.",
                "End turn moves both sides one lane at a time.",
                "Hold to occupy. Patrol helps nearby worlds.",
                "Front shows sightings and offers feints.",
                "Admiralty: set stance before ending turn.",
                "Return there to replay the fleet battle.",
            ],
        ),
        (
            24.,
            131.,
            "02   /   Supply and Delegate",
            [
                "Solid rings: supplied. Amber dashes: cut.",
                "Muster at yards. Survey to rebuild, fortify",
                "or open Works to make goods for export.",
                "Delegate spends materiel and sets orders.",
                "You can revise orders but not spending.",
                "Homefront: send relief to troubled worlds.",
            ],
        ),
        (
            -464.,
            -23.,
            "03   /   Know your officers",
            [
                "Officers shows service and bonds. Friends",
                "aim better. Rivals take risks. Veterans",
                "mentor juniors who fight and return with",
                "them. Answer Letters to back personal",
                "requests. Keep the signer at their post.",
                "Check Reports for new dispatches.",
            ],
        ),
        (
            24.,
            -23.,
            "04   /   Pass or decide",
            [
                "Staff handle skipped Decisions at turn end.",
                "Letters use their listed default. Vote in",
                "Council every four turns or abstain for",
                "no change. Spend political support there",
                "to issue one directive per turn.",
                "Embassy: negotiate treaties to win peace.",
            ],
        ),
    ];
    for (x, y, title, lines) in sections {
        c.label(vec2(x, y), 17., LEAGUE, title);
        for (i, line) in lines.iter().enumerate() {
            c.label(vec2(x, y - 25. - i as f32 * 18.), 15., WHITE, *line);
        }
    }
    c.ink.line(vec2(-464., -157.), vec2(464., -157.), 2., BLUE);
    c.label(
        vec2(-464., -185.),
        15.,
        QUIET,
        "WASD or middle drag: pan  /  Wheel: zoom  /  Home: reset  /  M: mute",
    );
    c.label(
        vec2(166., -185.),
        15.,
        QUIET,
        "Continue loads your manual save.",
    );
    choice(c, -355., Action::Menu, "Leave without saving", false);
    choice(c, -116., Action::Sound, "Sound settings", false);
    choice(c, 116., Action::SaveMenu, "Save and leave", false);
    choice(c, 355., Action::Page(Page::Inspect), "Back to chart", true);
}

fn end(c: &mut Chart, d: &Desk) {
    let Phase::Over(outcome) = d.game.phase() else {
        return;
    };
    let reason = match outcome.cause {
        EndCause::CapitalHeld => "Capital held",
        EndCause::ArmyDestroyed => "Opposing army destroyed",
        EndCause::Dominion => "Dominion",
        EndCause::Exhaustion => "War exhaustion",
        EndCause::Concord => "Peace concord",
    };
    let site = if outcome.winner == Some(Synod) {
        campaign::content::LEAGUE_CAPITAL
    } else {
        campaign::content::SYNOD_CAPITAL
    };
    hero(
        c,
        d,
        Site::World(site),
        &format!("CAMPAIGN ENDED  /  TURN {}  /  {reason}", d.game.turn()),
        verdict(outcome.winner),
    );
    for (side, x, label) in COLUMNS {
        let color = tint(Some(side));
        card(c, x, side, -175.);
        let worlds = d
            .game
            .worlds()
            .iter()
            .filter(|w| w.owner == Some(side))
            .count();
        let squads: Vec<_> = d.game.squads().filter(|s| s.side == side).collect();
        c.label(vec2(x, 130.), 20., color, label);
        if let Some(o) = d
            .game
            .officers()
            .iter()
            .filter(|o| o.side == side && c.illustrated(&o.name))
            .max_by_key(|o| o.experience)
        {
            use campaign::OfficerStatus::*;
            let (variant, state) = match o.status {
                Active => ("", "On duty"),
                Wounded { .. } => ("_wounded", "Wounded"),
                Captive { .. } => ("_captured", "Captured"),
                Dead => ("", "Killed in action"),
            };
            c.poster(&o.name, variant, vec2(x + 65., 21.), 160., color);
            c.label(vec2(x + 150., 83.), 17., WHITE, &o.name);
            c.label(vec2(x + 150., 51.), 15., QUIET, state);
        }
        c.label(vec2(x + 150., 10.), 17., WHITE, count(worlds, "world"));
        c.label(
            vec2(x + 150., -20.),
            17.,
            WHITE,
            format!("{} materiel per turn", d.game.output(side)),
        );
        c.label(
            vec2(x, -101.),
            17.,
            color,
            format!("{} standing", count(squads.len(), "squad")),
        );
        units(c, vec2(x, -147.), color, squads.iter().map(|s| s.kind));
    }
    choice(
        c,
        -355.,
        Action::Page(Page::Inspect),
        "View final chart",
        false,
    );
    let council = d.game.council();
    c.center(vec2(0., -198.), 15., LEAGUE, council.legacy);
    choice(
        c,
        -116.,
        Action::Page(Page::Council(council.index)),
        "Council record",
        false,
    );
    choice(c, 116., Action::Menu, "Main menu", false);
    choice(c, 355., Action::New, "New campaign", true);
}

pub(super) fn draw(c: &mut Chart, d: &mut Desk) -> bool {
    if let Some(task) = d.brief.computation.as_mut()
        && let Some(result) = check_ready(task)
    {
        d.brief.prediction = result;
        d.brief.computation = None;
    }
    match d.page {
        Page::Decisions(i) => super::dilemmas::draw(c, d, i),
        Page::Record(id, bonds) => super::records::draw(c, d, id, bonds),
        Page::Brief => contact(c, d),
        Page::Debrief => debrief(c, d),
        Page::Guide => guide(c, d),
        Page::Final => end(c, d),
        _ => return false,
    }
    true
}
