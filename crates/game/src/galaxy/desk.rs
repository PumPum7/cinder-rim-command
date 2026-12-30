//! Player selections and the campaign commands that change them.
use super::{chart::Chart, map::Atlas, panel, tour::Tour};
use crate::audio::UiSound;
use bevy::prelude::*;
use campaign::{Campaign, FleetId, FleetOrder, Station, WorldId};
use sim::{Side, Side::League, SquadId, UnitKind};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Page {
    Inspect,
    Quarters,
    Admiralty,
    Embassy(usize),
    Homefront(usize),
    Orbit,
    Brief,
    Debrief,
    Final,
    Guide,
    Survey,
    Industry,
    Intelligence,
    Letters,
    Council(usize),
    Chronicle(usize),
    Memorial(usize),
    Intel,
    Roster,
    Send(SquadId),
    Log(usize),
    Decisions(usize),
    Record(campaign::OfficerId, usize),
}

impl Page {
    pub(super) fn shows_map(self) -> bool {
        matches!(
            self,
            Self::Inspect | Self::Intel | Self::Log(_) | Self::Roster | Self::Send(_)
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    World(WorldId),
    Fleet(FleetId),
    Order(FleetOrder),
    Target,
    Page(Page),
    Raise(UnitKind),
    Transfer(SquadId, Station),
    Form(SquadId),
    Advance,
    Decide(campaign::DilemmaId, sim::Choice),
    Battle,
    New,
    GuideCampaign,
    SkipStep,
    EndGuide,
    Recenter,
    Quit,
    Practice,
    Descent,
    Highwater,
    Exercise,
    Replay,
    CloseOrbit,
    RestartOrbit,
    PauseOrbit,
    SpeedOrbit,
    Stance(campaign::Stance),
    Negotiate(usize, campaign::Offer),
    Relieve(WorldId),
    Difficulty,
    Project(campaign::Project),
    Works(campaign::Works),
    Letter(sim::Choice),
    Vote(sim::Choice),
    Directive(campaign::Directive),
    Feint(FleetId, WorldId),
    Sound,
    Volume(usize, i8),
    Mute,
    Restore,
    Done,
    Seed(i32),
    Save,
    Load,
    Resolve,
    Withdraw,
    Delegate,
    Menu,
    SaveMenu,
}

#[derive(Resource)]
pub(super) struct Desk {
    pub tour: Tour,
    pub exercise: bool,
    pub orbit_target: Option<campaign::BattleId>,
    pub orbit_elapsed: f32,
    pub orbit_paused: bool,
    pub orbit_speed: f32,
    orbit_source: Page,
    pub brief: super::briefing::Briefing,
    pub game: Campaign,
    pub at: WorldId,
    pub fleet: Option<FleetId>,
    pub page: Page,
    pub targeting: bool,
    pub log: Vec<String>,
    pub last_report: String,
    pub chronicle: super::chronicle::Chronicle,
    pub moves: Vec<(FleetId, WorldId, WorldId)>,
    pub progress: f32,
    pub reviewed_turn: Option<u32>,
}
impl Default for Desk {
    fn default() -> Self {
        Self::new(1)
    }
}
impl Desk {
    pub fn new(seed: u64) -> Self {
        let game = Campaign::new(seed, Some(League));
        let f = game.fleets().iter().find(|f| f.side == League).unwrap();
        Self {
            at: f.at,
            fleet: Some(f.id),
            game,
            tour: Tour::Off,
            exercise: false,
            orbit_target: None,
            orbit_elapsed: 0.,
            orbit_paused: false,
            orbit_speed: 1.,
            orbit_source: Page::Admiralty,
            brief: default(),
            page: Page::Inspect,
            targeting: false,
            log: super::dispatch::opening(false),
            last_report: String::new(),
            chronicle: super::chronicle::Chronicle::new(1),
            moves: vec![],
            progress: 1.,
            reviewed_turn: None,
        }
    }

    pub fn exercise(seed: u64) -> Self {
        Self {
            game: Campaign::orbit_exercise(seed),
            page: Page::Orbit,
            exercise: true,
            ..Self::new(seed)
        }
    }

    fn replay(&mut self) {
        self.orbit_source = self.page;
        self.orbit_target = if self.page == Page::Brief {
            self.game.pending_battles().first().map(|b| b.id)
        } else {
            None
        };
        self.orbit_elapsed = 0.;
        self.orbit_speed = 1.;
        self.orbit_paused = false;
        self.page = Page::Orbit;
    }

    pub fn supplied(&self) -> Vec<bool> {
        let mut network = self.game.supply_network(League);
        for (a, b) in network
            .iter_mut()
            .zip(self.game.supply_network(Side::Synod))
        {
            *a |= b;
        }
        network
    }
    pub fn name(&self, id: WorldId) -> &str {
        &self.game.worlds()[id.0 as usize].name
    }
    fn select(&mut self, at: WorldId, fleet: Option<FleetId>) {
        self.at = at;
        self.fleet = fleet;
        self.page = Page::Inspect;
        self.targeting = false;
    }
    fn choose(&mut self, id: FleetId) {
        if let Some(f) = self.game.fleet(id) {
            self.select(f.at, Some(id));
        }
    }
    fn refresh_page(&mut self) {
        let page = self.page;
        self.collect();
        self.page = page;
    }

    pub(super) fn begin_tour(&mut self) {
        self.page = Page::Inspect;
        self.targeting = false;
        self.tour = if self.game.phase() == campaign::Phase::Battles {
            Tour::Review
        } else {
            Tour::Course
        };
        // Replace the unguided opening hint before it can conflict with the next step.
        if self
            .log
            .last()
            .is_some_and(|s| s == super::dispatch::FIRST_ORDER)
        {
            self.log = super::dispatch::opening(true);
        }
    }

    fn command(&mut self, action: Action) -> Result<(), campaign::CommandError> {
        use Action::*;
        match action {
            GuideCampaign => self.begin_tour(),
            SkipStep => {
                self.targeting = false;
                self.tour = self.tour.skip();
            }
            EndGuide => self.tour = Tour::Off,
            Page(page) => {
                self.tour = self.tour.navigate(self.page, page);
                self.page = page;
                self.targeting = false;
            }
            Replay => self.replay(),
            RestartOrbit => {
                self.orbit_elapsed = 0.;
                self.orbit_paused = false;
            }
            PauseOrbit => self.orbit_paused = !self.orbit_paused,
            SpeedOrbit => {
                self.orbit_speed = if self.orbit_speed >= 4. {
                    1.
                } else {
                    self.orbit_speed * 2.
                };
            }
            Stance(stance) => {
                self.game.set_stance(stance)?;
                self.refresh_page();
            }
            Negotiate(index, offer) => {
                self.game.negotiate(index, offer)?;
                self.refresh_page();
            }
            Relieve(at) => {
                self.game.relieve(at)?;
                self.refresh_page();
            }
            Fleet(id) => self.choose(id),
            World(at) => self.select(at, None),
            Target => self.targeting = true,
            Order(order) => {
                self.targeting = false;
                if let Some(id) = self.fleet {
                    self.game.order_fleet(League, id, order)?;
                    if self.tour == Tour::Course
                        && let Some(fleet) = self.game.fleet(id)
                        && let FleetOrder::Move(to) = fleet.order
                    {
                        let hops = self
                            .game
                            .route(League, fleet.at, to)
                            .unwrap_or_default()
                            .len();
                        self.report(format!(
                            "Course: {} / {}. Fleets draw supply on or one lane from your network.",
                            self.name(to),
                            super::count(hops, "lane")
                        ));
                        self.tour = Tour::Muster;
                    }
                }
            }
            Resolve => {
                let id = self
                    .game
                    .pending_battles()
                    .first()
                    .ok_or(campaign::CommandError::UnknownId)?
                    .id;
                let report = self.game.auto_resolve(id)?;
                self.aftermath(report);
            }
            Withdraw => self.withdraw()?,
            Delegate => {
                self.game.delegate_turn(League)?;
                self.collect();
                self.report("Staff set courses and musters. Review before End turn.");
            }
            Project(project) => {
                self.game.project(League, self.at, project)?;
                self.collect();
                self.page = super::Page::Survey;
            }
            Works(works) => {
                self.game.build_works(League, self.at, works)?;
                self.collect();
                self.page = super::Page::Industry;
            }
            Vote(choice) => {
                self.game.vote(choice)?;
                self.collect();
                self.page = super::Page::Council(self.game.council().index);
            }
            Directive(order) => {
                self.game.direct(order, self.at)?;
                self.refresh_page();
            }
            Letter(choice) => {
                self.game.answer_letter(choice)?;
                self.collect();
                self.page = super::Page::Letters;
            }
            Feint(fleet, at) => {
                self.game.order_feint(League, fleet, at)?;
                self.collect();
                self.page = super::Page::Intelligence;
            }
            Decide(id, choice) => {
                self.game.decide(League, id, choice)?;
                let page = self.page;
                self.collect();
                let left = self.game.dilemmas().len();
                if let super::Page::Decisions(i) = page
                    && left > 0
                {
                    self.page = super::Page::Decisions(i.min(left - 1));
                }
            }
            Advance => {
                if !matches!(self.page, super::Page::Decisions(_))
                    && self.reviewed_turn != Some(self.game.turn())
                    && !self.game.dilemmas().is_empty()
                {
                    self.reviewed_turn = Some(self.game.turn());
                    self.targeting = false;
                    self.page = super::Page::Decisions(0);
                } else {
                    self.game.end_turn()?;
                    if self.tour != Tour::Off {
                        self.tour = Tour::Review;
                    }
                    self.collect();
                }
            }
            Raise(kind) => {
                self.game.raise_squad(League, self.at, kind)?;
                if self.tour == Tour::Muster {
                    self.tour = Tour::Embassy;
                }
                self.report(format!("Raising {kind:?} at {}", self.name(self.at)));
            }
            Transfer(squad, to) => {
                self.game.transfer(League, squad, to)?;
                match to {
                    Station::World(w) => self.select(w, None),
                    Station::Fleet(f) => self.choose(f),
                }
            }
            Form(squad) => {
                let f = self.game.form_fleet(League, self.at, &[squad])?;
                self.choose(f);
            }
            _ => unreachable!("screen actions are handled by the view"),
        }
        Ok(())
    }
}

pub(super) fn verdict(winner: Option<Side>) -> &'static str {
    match winner {
        Some(League) => "League victory",
        Some(Side::Synod) => "Synod victory",
        None => "Stalemate",
    }
}

pub(super) fn tick_replay(
    mut desk: ResMut<Desk>,
    time: Res<Time>,
    mut playback: ResMut<super::OrbitPlayback>,
    mut cues: MessageWriter<crate::audio::OrbitSound>,
) {
    let d = &mut *desk;
    playback.0 = d.page == Page::Orbit;
    if playback.0 && !d.orbit_paused {
        let old = d.orbit_elapsed;
        d.orbit_elapsed += time.delta_secs() * d.orbit_speed;
        for (cue, pan) in super::orbit::audio_cues(d, old, d.orbit_elapsed) {
            cues.write(crate::audio::OrbitSound(cue, pan));
        }
    }
}

pub(super) fn draw(mut chart: ResMut<Chart>, mut desk: ResMut<Desk>, time: Res<Time>) {
    let d = &mut *desk;
    if d.progress < 1. {
        d.progress = (d.progress + time.delta_secs() * 0.8).min(1.);
    }
    match d.page {
        Page::Orbit => return super::orbit::draw(&mut chart, d, d.orbit_elapsed),
        Page::Quarters => return super::quarters::draw(&mut chart, d, time.elapsed_secs()),
        Page::Admiralty => return super::admiralty::draw(&mut chart, d),
        Page::Homefront(i) => return super::homefront::draw(&mut chart, d, i),
        Page::Embassy(i) => return super::embassy::draw(&mut chart, d, i),
        Page::Council(i) => return super::council::draw(&mut chart, d, i),
        Page::Industry => return super::industry::draw(&mut chart, d),
        Page::Intelligence => return super::intelligence::draw(&mut chart, d),
        Page::Letters => return super::letters::draw(&mut chart, d),
        Page::Survey => return super::survey::draw(&mut chart, d, time.elapsed_secs()),
        Page::Chronicle(page) => return super::chronicle::draw(&mut chart, d, page),
        Page::Memorial(page) => return super::records::memorial(&mut chart, d, page),
        _ => {}
    }
    if super::briefing::draw(&mut chart, d) {
        return;
    }
    let tip = d.tour.tip(d);
    chart.focus = tip.as_ref().and_then(|tip| tip.focus);
    let g = &d.game;
    let fleet = d.fleet.and_then(|id| g.fleet(id));
    let mut route = vec![];
    if let Some(f) = fleet
        && f.side == League
        && let FleetOrder::Move(to) = f.order
    {
        route.push(f.at);
        route.extend(g.route(League, f.at, to).unwrap_or_default());
    }
    let fleets: Vec<_> = g
        .fleets()
        .iter()
        .filter(|f| f.side == League || g.sees(League, f.at))
        .collect();
    Atlas {
        battles: g.pending_battles(),
        worlds: g.worlds(),
        lanes: g.lanes(),
        fleets: &fleets,
        supplied: d.supplied(),
        visible: g.worlds().iter().map(|w| g.sees(League, w.id)).collect(),
        route,
        selected: d.at,
        fleet: d.fleet,
        moves: if d.page == Page::Intel || d.progress < 1. {
            &d.moves
        } else {
            &[]
        },
        progress: d.progress,
    }
    .draw(&mut chart, time.elapsed_secs());
    panel::draw(&mut chart, d);
    if let Some(tip) = tip {
        tip.draw(&mut chart);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn interact(
    mut commands: Commands,
    mut desk: ResMut<Desk>,
    mut chart: ResMut<Chart>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<crate::session::BattleSession>,
    mut screen: ResMut<NextState<crate::Screen>>,
    mut sounds: MessageWriter<UiSound>,
) {
    let d = &mut *desk;
    if d.page == Page::Orbit {
        if keys.just_pressed(KeyCode::Escape)
            || (buttons.just_pressed(MouseButton::Left)
                && matches!(chart.hover, Some(Action::CloseOrbit)))
        {
            if d.exercise {
                *d = Desk::default();
                screen.set(crate::Screen::Start);
            } else {
                d.page = d.orbit_source;
            }
            sounds.write(UiSound::Click);
            return;
        }
        if keys.just_pressed(KeyCode::Space) {
            d.orbit_paused = !d.orbit_paused;
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        let previous = d.page;
        d.page = if d.page == Page::Industry {
            Page::Survey
        } else if d.page == Page::Inspect && !d.targeting {
            Page::Guide
        } else {
            Page::Inspect
        };
        d.tour = d.tour.navigate(previous, d.page);
        d.targeting = false;
        return;
    }
    let right = buttons.just_pressed(MouseButton::Right);
    if !right && !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(mut action) = chart.hover else {
        return;
    };
    if (right || d.targeting)
        && d.page.shows_map()
        && chart.mouse.is_some_and(|p| chart.viewport().contains(p))
    {
        let destination = match action {
            Action::World(id) => Some(id),
            Action::Fleet(id) => d.game.fleet(id).map(|f| f.at),
            _ => None,
        };
        if let Some(to) = destination {
            if d.fleet.is_none() {
                sounds.write(UiSound::Deny);
                d.report("Select a fleet first.");
                return;
            }
            action = Action::Order(FleetOrder::Move(to));
        } else if right {
            return;
        }
    } else if right {
        return;
    }
    if matches!(action, Action::Sound) {
        return;
    }
    if d.progress < 1.
        && !matches!(
            action,
            Action::Page(_) | Action::Menu | Action::SaveMenu | Action::EndGuide | Action::Recenter
        )
    {
        return;
    }
    match action {
        Action::Recenter => chart.reset(),
        Action::Save => {
            if !d.save() {
                sounds.write(UiSound::Deny);
                return;
            }
        }
        Action::Load => {
            if !d.load() {
                sounds.write(UiSound::Deny);
                return;
            }
            chart.reset();
        }
        Action::Menu => screen.set(crate::Screen::Start),
        Action::SaveMenu => {
            if d.save() {
                screen.set(crate::Screen::Start)
            }
        }
        Action::New => {
            *d = Desk::default();
            chart.reset();
        }
        Action::Battle => {
            if let Some(b) = d.game.pending_battles().first()
                && let Some((setup, seed)) = d.game.battle_setup(b.id)
            {
                let name = setup.world.clone().unwrap_or_default();
                *session = crate::session::BattleSession::with_history(
                    setup,
                    seed,
                    d.game.battle_history(b.id),
                );
                commands.insert_resource(super::InCampaign(b.id, d.game.ground(b.site), name));
                screen.set(crate::Screen::Battle);
            }
        }
        a => {
            if a == Action::GuideCampaign {
                chart.reset();
            }
            if let Err(error) = d.command(a) {
                sounds.write(UiSound::Deny);
                d.report(error.to_string());
                if !matches!(
                    d.page,
                    Page::Survey
                        | Page::Industry
                        | Page::Letters
                        | Page::Intelligence
                        | Page::Admiralty
                        | Page::Embassy(_)
                        | Page::Homefront(_)
                        | Page::Council(_)
                ) {
                    d.page = Page::Inspect;
                }
                return;
            }
        }
    }
    sounds.write(match action {
        Action::Fleet(_) | Action::World(_) => UiSound::Select,
        Action::Order(_) | Action::Transfer(..) | Action::Form(_) | Action::Raise(_) => {
            UiSound::Order
        }
        Action::Page(_) => UiSound::Open,
        _ => UiSound::Click,
    });
}

pub(super) fn return_to_chart(
    mut commands: Commands,
    mut desk: ResMut<Desk>,
    campaign: Option<Res<super::InCampaign>>,
    session: Res<crate::session::BattleSession>,
) {
    let Some(marker) = campaign else {
        return;
    };
    commands.remove_resource::<super::InCampaign>();
    if let Some(result) = session.battle.result() {
        match desk.game.apply_result(marker.0, &result) {
            Ok(report) => desk.aftermath(report),
            Err(e) => desk.report(e.to_string()),
        }
    }
}
