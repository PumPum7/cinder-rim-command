//! Timed insertion and the commander camera's event-driven coverage.
use super::{
    BattleSession,
    camera::{Pose, on_field, overview},
    terrain::FieldKit,
    world,
};
use crate::session::SimEvent;
use bevy::prelude::*;

const DESCENT: f32 = 3.8;
const DURATION: f32 = 6.4;

pub(super) struct Approach {
    start: Pose,
    sweep: Pose,
    end: Pose,
    elapsed: f32,
}

impl Approach {
    pub(super) fn new(battle: &sim::Battle, end: Pose) -> Self {
        let size = battle.terrain().half_size;
        let reach = size.x.max(size.y);
        let focus = battle
            .objectives()
            .iter()
            .min_by(|a, b| a.pos.length().total_cmp(&b.pos.length()))
            .map_or(Vec3::ZERO, |o| world(o.pos, 0.));
        let (sum, count) = battle
            .squads()
            .iter()
            .filter(|s| s.setup.side == sim::Side::League && !battle.in_reserve(s.setup.id))
            .fold((Vec3::ZERO, 0_u32), |(sum, count), s| {
                (sum + world(s.centre(), 0.), count + 1)
            });
        let line = sum / count.max(1) as f32;
        let rear = (line - focus).normalize_or(Vec3::NEG_Z);
        let yaw = rear.x.atan2(rear.z);
        Self {
            start: Pose {
                centre: focus.lerp(line, 0.13) + Vec3::Y * 7.,
                yaw: yaw + 0.70,
                elevation: 0.45,
                distance: (reach * 2.26).max(85.),
            },
            sweep: Pose {
                centre: line.lerp(focus, 0.31) + Vec3::Y * 2.,
                yaw: yaw - 0.36,
                elevation: 0.47,
                distance: (reach * 0.53).max(36.),
            },
            end,
            elapsed: 0.,
        }
    }

    pub(super) fn advance(&mut self, dt: f32) -> bool {
        self.elapsed = (self.elapsed + dt).min(DURATION);
        self.elapsed >= DURATION
    }

    pub(super) fn pose(&self) -> Pose {
        let (from, to, phase) = if self.elapsed < DESCENT {
            (self.start, self.sweep, self.elapsed / DESCENT)
        } else {
            (
                self.sweep,
                self.end,
                (self.elapsed - DESCENT) / (DURATION - DESCENT),
            )
        };
        // Settle briefly over the deployed troops before lifting to command view.
        from.blend(to, phase * phase * (3. - 2. * phase))
    }
}

const MIN_SHOT: f32 = 3.5;
const FIGHT_SHOT: f32 = 7.;
const ARRIVAL_LEAD: u32 = super::landing::APPROACH_SECONDS * sim::TICKS_PER_SECOND;
const AFTERMATH: u32 = 2 * sim::TICKS_PER_SECOND;
const ARTILLERY_COOLDOWN: u32 = 14 * sim::TICKS_PER_SECOND;

#[derive(Clone, Copy, PartialEq)]
enum Highlight {
    Landing {
        id: sim::SquadId,
        side: sim::Side,
        pos: sim::Pos,
        lands: u32,
    },
    Strike {
        side: sim::Side,
        pos: sim::Pos,
        lands: u32,
        radius: f32,
    },
    Gunship {
        from: sim::Pos,
        to: sim::Pos,
        started: u32,
    },
    Artillery {
        from: sim::Pos,
        to: sim::Pos,
        started: u32,
        lands: u32,
    },
    ObjectiveShift {
        centre: sim::Pos,
        radius: f32,
        started: u32,
    },
}

impl Highlight {
    fn priority(self) -> u8 {
        match self {
            Self::Artillery { .. } => 1,
            Self::ObjectiveShift { .. } => 2,
            Self::Landing { .. } => 3,
            Self::Gunship { .. } => 4,
            Self::Strike { .. } => 5,
        }
    }

    fn until(self) -> u32 {
        match self {
            Self::Landing { lands, .. }
            | Self::Strike { lands, .. }
            | Self::Artillery { lands, .. } => lands.saturating_add(AFTERMATH),
            Self::Gunship { started, .. } => started.saturating_add(sim::GUNSHIP_DURATION),
            Self::ObjectiveShift { started, .. } => {
                started.saturating_add(5 * sim::TICKS_PER_SECOND)
            }
        }
    }

    fn same_shot(self, other: Self) -> bool {
        match (self, other) {
            (Self::Landing { id: a, .. }, Self::Landing { id: b, .. }) => a == b,
            (
                Self::Strike {
                    side: a, lands: ta, ..
                },
                Self::Strike {
                    side: b, lands: tb, ..
                },
            ) => a == b && ta == tb,
            _ => self == other,
        }
    }

    fn spot(self) -> sim::Pos {
        match self {
            Self::Landing { pos, .. } | Self::Strike { pos, .. } => pos,
            Self::Artillery { to, .. } => to,
            Self::Gunship { from, to, .. } => (from + to) * 0.5,
            Self::ObjectiveShift { centre, .. } => centre,
        }
    }

    fn pose(self, session: &BattleSession) -> Pose {
        let tick = session.battle.tick();
        let phase = |start: u32, length: u32| {
            ((tick.saturating_sub(start) as f32 + session.alpha) / length.max(1) as f32)
                .clamp(0., 1.)
        };
        match self {
            Self::Landing {
                side, pos, lands, ..
            } => {
                let remaining = lands as f32 - tick as f32 + 1. - session.alpha;
                let approach = (remaining / ARRIVAL_LEAD as f32).clamp(0., 1.);
                let (heading, yaw) = match side {
                    sim::Side::League => (1., 1.13),
                    sim::Side::Synod => (-1., std::f32::consts::PI - 1.13),
                };
                // Look in from the front quarter, keeping both hull and LZ in frame.
                let hull_offset =
                    super::landing::inbound(approach) * vec3(heading, 1., heading) + Vec3::Y * 3.;
                Pose {
                    centre: world(pos, 0.) + hull_offset * 0.5,
                    yaw,
                    elevation: 0.54,
                    distance: 48. + 76. * approach,
                }
            }
            Self::Strike { pos, radius, .. } => Pose {
                centre: world(pos, 3.5),
                yaw: 3.54,
                elevation: 0.90,
                distance: (radius * 2.9).max(43.),
            },
            Self::Gunship { from, to, started } => {
                let u = phase(started, sim::GUNSHIP_DURATION);
                let ship = super::gunship::pose(from, to, u).translation;
                // Keep the strafing line in the lower half of the frame.
                let track = world(from + (to - from) * u.clamp(0.33, 0.67), 0.);
                Pose {
                    centre: ship.lerp(track, 0.54),
                    yaw: broadside(from, to) - 0.32 + u * 0.54,
                    elevation: 0.46,
                    distance: 61. + ship.distance(track) * 0.45,
                }
            }
            Self::Artillery {
                from,
                to,
                started,
                lands,
            } => {
                let u = phase(started, lands.saturating_sub(started));
                let progress = 0.18 + u * 0.82;
                let rise = (from.distance(to) * 0.32).clamp(9., 36.);
                Pose {
                    centre: world(
                        from + (to - from) * progress,
                        3. + 1.9 * rise * u * (1. - u),
                    ),
                    yaw: broadside(from, to) + 0.25 - u * 0.4,
                    elevation: 0.49 + u * 0.24,
                    distance: 45. + (1. - u) * 20.,
                }
            }
            Self::ObjectiveShift {
                centre,
                radius,
                started,
            } => {
                let u = phase(started, 5 * sim::TICKS_PER_SECOND);
                Pose {
                    centre: world(centre, 2.),
                    yaw: 3.53 - u * 0.39,
                    elevation: 0.82,
                    distance: (radius * 2.1 + 16.).max(60.),
                }
            }
        }
    }
}

fn broadside(from: sim::Pos, to: sim::Pos) -> f32 {
    let line = to - from;
    (-line.y).atan2(line.x)
}

fn objective_shift(battle: &sim::Battle) -> Option<Highlight> {
    let objectives = battle.objectives();
    let strongest = (0..objectives.len())
        .map(|i| battle.objective_weight(i))
        .max()?;
    let active = || {
        objectives
            .iter()
            .enumerate()
            .filter_map(|(i, o)| (battle.objective_weight(i) == strongest).then_some(o))
    };
    let (sum, count) = active().fold((sim::Pos::default(), 0_u32), |(sum, n), o| {
        (sum + o.pos, n + 1)
    });
    let centre = sum * (1. / count.max(1) as f32);
    let radius = active()
        .map(|o| centre.distance(o.pos) + o.radius)
        .fold(0., f32::max);
    Some(Highlight::ObjectiveShift {
        centre,
        radius,
        started: battle.tick(),
    })
}

#[derive(Clone, Copy)]
enum Shot {
    Wide,
    Front,
    Highlight(Highlight),
    Fight { ids: [sim::SquadId; 2], yaw: f32 },
}

#[derive(Default)]
pub(super) struct Director {
    shot: Option<Shot>,
    held: f32,
    recent: Vec<Highlight>,
    stage: usize,
    last_shell: Option<u32>,
    front_shown: bool,
}

impl Director {
    pub(super) fn release(&mut self) {
        self.shot = None;
    }

    pub(super) fn observe(&mut self, events: &mut MessageReader<SimEvent>, battle: &sim::Battle) {
        let tick = battle.tick();
        self.recent.retain(|cue| tick <= cue.until());
        if battle.highwater() && battle.stage() != self.stage {
            if self.stage != 0
                && let Some(shift) = objective_shift(battle)
            {
                self.recent.push(shift);
            }
            self.stage = battle.stage();
        }
        for SimEvent(event) in events.read() {
            let cue = match event.kind {
                sim::EventKind::Reinforced { squad, pos } => {
                    let Some(arrived) = battle.squad(squad) else {
                        continue;
                    };
                    Highlight::Landing {
                        id: squad,
                        side: arrived.setup.side,
                        pos,
                        lands: event.tick,
                    }
                }
                sim::EventKind::OrbitalWarning {
                    side,
                    pos,
                    lands,
                    radius,
                } => Highlight::Strike {
                    side,
                    pos,
                    lands,
                    radius,
                },
                sim::EventKind::OrbitalImpact { side, pos, radius } => Highlight::Strike {
                    side,
                    pos,
                    lands: event.tick,
                    radius,
                },
                sim::EventKind::GunshipRun { from, to, .. } => Highlight::Gunship {
                    from,
                    to,
                    started: event.tick,
                },
                sim::EventKind::ShellLaunched {
                    squad,
                    from,
                    to,
                    lands,
                    ..
                } if battle.highwater() && battle.variant(squad) == Some("Howitzer") => {
                    if self
                        .last_shell
                        .is_some_and(|last| event.tick.saturating_sub(last) < ARTILLERY_COOLDOWN)
                        || tick > lands.saturating_add(AFTERMATH)
                    {
                        continue;
                    }
                    self.last_shell = Some(event.tick);
                    Highlight::Artillery {
                        from,
                        to,
                        started: event.tick,
                        lands,
                    }
                }
                _ => continue,
            };
            if tick > cue.until() {
                continue;
            }
            if let Some(previous) = self.recent.iter_mut().find(|h| h.same_shot(cue)) {
                *previous = cue;
            } else {
                self.recent.push(cue);
            }
        }
    }

    fn best_highlight(&self, battle: &sim::Battle, centre: Vec3) -> Option<Highlight> {
        let incoming = battle.squads().iter().filter_map(|s| {
            let lands = battle.arrival_tick(s.setup.id)?;
            (lands.saturating_sub(battle.tick()) <= ARRIVAL_LEAD).then_some(Highlight::Landing {
                id: s.setup.id,
                side: s.setup.side,
                pos: s.setup.pos,
                lands,
            })
        });
        self.recent.iter().copied().chain(incoming).max_by(|a, b| {
            let distance = |h: &Highlight| centre.distance_squared(world(h.spot(), centre.y));
            a.priority()
                .cmp(&b.priority())
                .then_with(|| distance(b).total_cmp(&distance(a)))
        })
    }

    pub(super) fn pose(
        &mut self,
        session: &BattleSession,
        field: &FieldKit,
        current: Pose,
        dt: f32,
    ) -> Pose {
        let battle = &session.battle;
        let size = battle.terrain().half_size;
        self.held += dt;
        if field.looming < 0.35 && field.storm < 0.3 {
            self.front_shown = false;
        }
        let highlight = self.best_highlight(battle, current.centre);
        let previous_fight = match self.shot {
            Some(Shot::Highlight(previous)) => {
                if let Some(next) = highlight.filter(|h| h.same_shot(previous)) {
                    self.shot = Some(Shot::Highlight(next));
                    return next.pose(session);
                }
                let urgent = highlight.is_some_and(|h| h.priority() > previous.priority());
                let live = battle.tick() <= previous.until() && !urgent;
                let settling = highlight.is_none() && self.held < MIN_SHOT;
                if live || settling {
                    return previous.pose(session);
                }
                None
            }
            Some(Shot::Fight { ids, yaw }) if highlight.is_none() && self.held < FIGHT_SHOT => {
                if let Some(pose) = fight_pose(battle, ids, yaw, field.storm) {
                    return pose;
                }
                Some(ids)
            }
            Some(Shot::Fight { ids, .. }) => Some(ids),
            Some(Shot::Wide) if highlight.is_none() && self.held < MIN_SHOT => {
                return commander_wide(size, field.storm);
            }
            Some(Shot::Front) if highlight.is_none() && self.held < 5. && field.storm < 0.65 => {
                return front_pose(size, field.front, self.held);
            }
            _ => None,
        };
        let next = if let Some(highlight) = highlight {
            Shot::Highlight(highlight)
        } else if !self.front_shown && field.looming > 0.5 && field.storm < 0.6 {
            self.front_shown = true;
            Shot::Front
        } else if let Some(ids) = contested_fight(battle, previous_fight, field.storm) {
            let yaw = fight_bearing(battle, ids, current.yaw);
            Shot::Fight { ids, yaw }
        } else {
            Shot::Wide
        };
        self.shot = Some(next);
        self.held = 0.;
        match next {
            Shot::Wide => commander_wide(size, field.storm),
            Shot::Front => front_pose(size, field.front, 0.),
            Shot::Highlight(highlight) => highlight.pose(session),
            Shot::Fight { ids, yaw } => fight_pose(battle, ids, yaw, field.storm)
                .unwrap_or_else(|| commander_wide(size, field.storm)),
        }
    }
}

fn contested_fight(
    battle: &sim::Battle,
    previous: Option<[sim::SquadId; 2]>,
    storm: f32,
) -> Option<[sim::SquadId; 2]> {
    let mut best = None;
    let mut best_score = 92. - 30. * storm;
    let active = |s: &&sim::Squad| on_field(battle, s) && !s.routed;
    for a in battle
        .squads()
        .iter()
        .filter(active)
        .filter(|s| s.setup.side == sim::Side::League)
    {
        for b in battle
            .squads()
            .iter()
            .filter(active)
            .filter(|s| s.setup.side == sim::Side::Synod)
        {
            let ids = [a.setup.id, b.setup.id];
            let (a_pos, b_pos) = (a.centre(), b.centre());
            let distance = (b_pos - a_pos).length();
            // Favor battles over a nearby objective and squads actually taking fire.
            let contested = battle.objectives().iter().any(|o| {
                let reach = o.radius + 22.;
                (a_pos - o.pos).length() < reach && (b_pos - o.pos).length() < reach
            });
            let objective_bonus = if contested { 14. } else { 0. };
            let repeat_penalty = if previous == Some(ids) { 16. } else { 0. };
            let armour_bonus = if battle.highwater()
                && ids.iter().any(|&id| battle.variant(id) == Some("Bastion"))
            {
                9.
            } else {
                0.
            };
            let score =
                distance - objective_bonus - armour_bonus - 7. * (a.suppression + b.suppression)
                    + repeat_penalty;
            if score < best_score {
                best = Some(ids);
                best_score = score;
            }
        }
    }
    best
}

fn fight_bearing(battle: &sim::Battle, [a, b]: [sim::SquadId; 2], current_yaw: f32) -> f32 {
    if battle.highwater()
        && let (Some(a), Some(b)) = (battle.squad(a), battle.squad(b))
    {
        let yaw = broadside(a.centre(), b.centre());
        // Stay on the same side of the front line for the duration of a shot.
        if (yaw - current_yaw).cos() >= 0. {
            yaw
        } else {
            yaw + std::f32::consts::PI
        }
    } else {
        3.18
    }
}

fn fight_pose(
    battle: &sim::Battle,
    [a, b]: [sim::SquadId; 2],
    yaw: f32,
    storm: f32,
) -> Option<Pose> {
    let centre = |id| {
        let squad = battle.squad(id)?;
        (on_field(battle, squad) && !squad.routed).then(|| squad.centre())
    };
    let (a, b) = (centre(a)?, centre(b)?);
    let separation = (b - a).length();
    Some(Pose {
        centre: world((a + b) * 0.5, 1.5),
        yaw,
        elevation: 0.66,
        distance: (separation * 1.13 + 19.).clamp(34., 115. - 48. * storm),
    })
}

fn commander_wide(size: sim::Pos, storm: f32) -> Pose {
    let mut pose = overview(size);
    let tight = ((storm - 0.30) / 0.70).clamp(0., 1.);
    pose.distance += (pose.distance.min(66.) - pose.distance) * tight;
    pose
}

fn front_pose(size: sim::Pos, front: Vec3, held: f32) -> Pose {
    let span = size.x.min(size.y);
    Pose {
        centre: front * (span * 0.16) + Vec3::Y * 7.,
        yaw: (-front.x).atan2(-front.z) - 0.18 + held * 0.066,
        elevation: 0.33,
        distance: span * 0.97,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insertion_descends_then_hands_off_to_command_view() {
        let battle = sim::Battle::new(sim::data::highwater(), 1);
        let end = overview(battle.terrain().half_size);
        let mut path = Approach::new(&battle, end);
        let start = path.pose();
        assert!(!path.advance(DESCENT));
        let low = path.pose();
        assert!(low.distance < start.distance && low.distance < end.distance);
        assert!(path.advance(DURATION));
        let final_pose = path.pose();
        assert!(final_pose.centre.distance(end.centre) < 0.001);
        assert!((final_pose.yaw - end.yaw).cos() > 0.999);
        assert!((final_pose.elevation - end.elevation).abs() < 0.001);
        assert!((final_pose.distance - end.distance).abs() < 0.001);
    }
}
