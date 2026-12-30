//! Both fleets share a single orbital firing schedule. The ring marks the impact
//! point; this panel names nearby League squads even when they are off camera.
use super::*;

struct Strike {
    side: Side,
    pos: Pos,
    radius: f32,
    lands: u32,
}

#[derive(Component, Default)]
pub(super) struct Alert {
    orbital: Option<Strike>,
    // A strafing run can overlap an orbital countdown.
    pass: Option<Pass>,
}

struct Pass {
    side: Side,
    from: Pos,
    to: Pos,
    start: u32,
}

impl Pass {
    fn warning(&self, battle: &sim::Battle) -> Option<String> {
        let age = battle.tick().saturating_sub(self.start);
        let remaining = sim::GUNSHIP_IMPACTS
            .into_iter()
            .filter(|&(tick, _)| tick > age);
        let (next, _) = remaining.clone().next()?;
        let location = near(battle, (self.from + self.to) * 0.5);
        if self.side == Side::League {
            return Some(format!("League gunship attacking{location}"));
        }
        let seconds = (next - age) as f32 / sim::TICKS_PER_SECOND as f32;
        let mut line = format!("Synod gunship{location} in {seconds:.1}s! Scatter");
        threatened(&mut line, battle, |pos, radius| {
            remaining.clone().any(|(_, fraction)| {
                let hit = self.from + (self.to - self.from) * fraction;
                pos.distance(hit) < sim::GUNSHIP_RADIUS + radius
            })
        });
        Some(line)
    }
}

pub(super) fn spawn(p: &mut ChildSpawnerCommands) {
    p.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(84),
        left: px(336),
        right: px(438),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|p| {
        p.spawn((
            Alert::default(),
            Hit::Panel,
            RelativeCursorPosition::default(),
            Node {
                display: Display::None,
                padding: UiRect::axes(px(12), px(7)),
                border: UiRect::top(px(3)),
                ..default()
            },
            BackgroundColor(NAVY),
            BorderColor::all(AMBER),
            label("", 16., INK),
        ));
    });
}

impl Strike {
    fn warning(&self, battle: &sim::Battle) -> String {
        let seconds = self
            .lands
            .saturating_sub(battle.tick())
            .div_ceil(sim::TICKS_PER_SECOND);
        let mut line = format!(
            "{} orbital fire{} in {seconds}s\nClear the {:.0} m ring",
            faction(self.side),
            near(battle, self.pos),
            self.radius
        );
        threatened(&mut line, battle, |pos, radius| {
            self.pos.distance(pos) < self.radius + radius
        });
        line
    }
}

fn threatened(line: &mut String, battle: &sim::Battle, danger: impl Fn(Pos, f32) -> bool) {
    let mut first = true;
    for (i, squad) in battle
        .squads()
        .iter()
        .filter(|s| s.setup.side == Side::League)
        .enumerate()
    {
        if battle.in_reserve(squad.setup.id) || squad.carrier.is_some() || squad.exit.is_some() {
            continue;
        }
        // Deliberately conservative: don't assume a wall will still shield a soldier at impact.
        if squad
            .soldiers
            .iter()
            .any(|m| m.health > 0. && danger(m.pos, squad.setup.stats.radius))
        {
            line.push_str(if first { ": " } else { " " });
            line.push_str(&format!("L{}", i + 1));
            first = false;
        }
    }
}

pub(super) fn update(
    mut events: MessageReader<SimEvent>,
    session: Res<BattleSession>,
    hud: Res<Hud>,
    mut panel: Single<(&mut Alert, &mut Text, &mut Node)>,
) {
    let (alert, text, node) = &mut *panel;
    for SimEvent(event) in events.read() {
        match event.kind {
            sim::EventKind::OrbitalWarning {
                side,
                pos,
                lands,
                radius,
            } => {
                alert.orbital = Some(Strike {
                    side,
                    pos,
                    lands,
                    radius,
                });
            }
            sim::EventKind::OrbitalImpact { .. } => alert.orbital = None,
            sim::EventKind::GunshipRun { side, from, to } => {
                alert.pass = Some(Pass {
                    side,
                    from,
                    to,
                    start: event.tick,
                });
            }
            _ => {}
        }
    }
    let battle = &session.battle;
    let mut warning = alert
        .orbital
        .as_ref()
        .map(|s| s.warning(battle))
        .unwrap_or_default();
    if let Some(pass) = &alert.pass {
        if let Some(line) = pass.warning(battle) {
            if !warning.is_empty() {
                warning.push('\n');
            }
            warning.push_str(&line);
        } else {
            alert.pass = None;
        }
    }
    if !warning.is_empty() && hud.modal.is_none() {
        text.set_if_neq(Text::new(warning));
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
    } else if node.display != Display::None {
        node.display = Display::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operations_show_returning_damage_and_only_assigned_fire_support() {
        let mut setup = sim::data::first_battle();
        setup.operations.orbital = [false, true];
        setup.operations.ruins.push(0);
        let battle = sim::Battle::new(setup, 1);
        assert_eq!(
            operations(&battle).as_deref(),
            Some("Orbital: Synod   Ruins: 1")
        );
    }

    #[test]
    fn only_enemy_gunships_warn_league_squads_in_the_firing_lane() {
        let battle = sim::Battle::new(sim::data::highwater(), 1);
        let centre = battle.squads()[0].centre();
        let delta = Pos::new(60., 0.);
        let mut pass = Pass {
            side: Side::Synod,
            from: centre - delta,
            to: centre + delta,
            start: 0,
        };
        assert!(pass.warning(&battle).unwrap().contains("L1"));
        pass.side = Side::League;
        assert!(!pass.warning(&battle).unwrap().contains("L1"));
    }

    #[test]
    fn warning_counts_friendly_fire_but_not_staged_reserves() {
        let battle = sim::Battle::new(sim::data::scenario("descent").unwrap(), 1);
        let strike = Strike {
            side: Side::League,
            pos: Pos::default(),
            radius: 300.,
            lands: sim::TICKS_PER_SECOND + 1,
        };
        let line = strike.warning(&battle);
        assert!(line.contains("in 2s"));
        assert!(line.ends_with("L1 L2 L3 L4 L5 L6"));
    }
}
