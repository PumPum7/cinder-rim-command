//! Deterministic field decisions. Only perceived contacts and the current order matter.
mod roles;

use crate::rng::Rng;
use crate::types::*;

/// Heavy weapons suppress the defenders facing an assault. Don't chain
/// two heavy squads waiting for each other to move.
fn covers_assault(v: &SquadView, enemy: Contact) -> bool {
    v.me.kind == UnitKind::Heavy
        && enemy.stance != Stance::Retreat
        && v.allies.iter().any(|a| {
            matches!(
                a.kind,
                UnitKind::Line | UnitKind::Skirmisher | UnitKind::Breacher
            ) && matches!(a.stance, Stance::Advance | Stance::Flank)
                && a.pos.distance(enemy.pos) < 45.
        })
}

/// Pick the best fire mission, not necessarily the nearest enemy. The second
/// value identifies covering fire for moving or depleted allies.
fn fire_mission(v: &SquadView, marker: Pos) -> Option<(Contact, bool)> {
    let mut best = None;
    let mut high = f32::NEG_INFINITY;
    for &enemy in &v.enemies {
        let distance = enemy.pos.distance(v.me.pos);
        let threatens_ally = v.allies.iter().any(|a| {
            (a.strength < 0.6 || a.stance == Stance::Retreat)
                && a.pos.distance(enemy.pos) < 23.0
                && enemy.stance != Stance::Retreat
        });
        let mut score = -distance / v.weapon_range.max(1.0)
            + (1.0 - enemy.strength) * (0.5 + v.traits.cunning)
            - enemy.pos.distance(marker).min(50.) * (0.004 + 0.016 * v.traits.loyalty);
        if distance <= v.weapon_range {
            score += 3.;
        }
        let support = covers_assault(v, enemy);
        if support {
            score += 1.2;
        }
        if threatens_ally {
            score += (1. - v.traits.loyalty).powi(2) * 1.65;
        }
        // A transport is less urgent than the infantry fighting beside it.
        if enemy.kind == UnitKind::Carrier {
            score -= 0.75;
        }
        if enemy.stance == Stance::Retreat {
            score += 1.4 * v.traits.aggression - 1.;
        }
        if v.previous.and_then(|d| d.target) == Some(enemy.id) {
            score += 0.38;
        }
        // Strict comparison keeps the earlier (lower id) contact on ties.
        if score > high {
            high = score;
            best = Some((
                enemy,
                support || (threatens_ally && v.traits.loyalty < 0.55),
            ));
        }
    }
    best
}

/// Strength near the engagement, discounted as contacts get further away.
fn force(squad: Contact, centre: Pos) -> f32 {
    let reach = (1.5 - squad.pos.distance(centre) / 45.).clamp(0., 1.);
    let commitment = if squad.stance == Stance::Retreat {
        0.3
    } else {
        1.
    };
    squad.strength * reach * commitment
}

fn firing_cover(v: &SquadView, marker: Pos, enemy: Contact) -> Option<Pos> {
    let remaining = v.me.pos.distance(marker);
    v.cover
        .iter()
        .copied()
        .filter(|&p| {
            // Defenders can wait in shelter for a distant contact to approach.
            if !matches!(v.order, Order::Hold(_)) && p.distance(enemy.pos) > 0.95 * v.weapon_range {
                return false;
            }
            match v.order {
                Order::Hold(_) => p.distance(marker) <= 6.,
                Order::Take(_) => {
                    // Every intermediate bound gains ground. Never reselect the
                    // wall we've just reached, even if it is still the nearest.
                    let left = p.distance(marker);
                    left <= 6.
                        || (remaining > 12.
                            && left + 6. < remaining
                            && p.distance(v.me.pos) + left < remaining + 12.)
                }
                Order::Harass(_) => p.distance(marker) <= v.weapon_range,
                Order::FallBack(_) => false,
            }
        })
        .min_by(|&a, &b| {
            let cost = |p: Pos| p.distance(v.me.pos) + 0.55 * p.distance(marker);
            cost(a).total_cmp(&cost(b))
        })
}

/// Choose a wing with room to manoeuvre. A flank is one diagonal leg, not
/// an orbit: it must close the distance and finish inside firing range.
fn open_wing(v: &SquadView, marker: Pos, enemy: Contact) -> Option<Pos> {
    let forward = (enemy.pos - v.me.pos).normalized();
    let side = Pos::new(-forward.y, forward.x);
    let radius = (v.weapon_range * 0.6).min(25.);
    let base = enemy.pos - forward * (0.42 * radius);
    let mut best = None;
    let mut high = f32::NEG_INFINITY;
    for wing in [base + side * radius, base - side * radius] {
        let clearance = v
            .enemies
            .iter()
            .map(|e| e.pos.distance(wing))
            .fold(30., f32::min);
        let gain = v.me.pos.distance(marker) - wing.distance(marker);
        let required = if matches!(v.order, Order::Take(_)) {
            5.
        } else {
            -5.
        };
        if clearance < 14. || gain < required {
            continue;
        }
        let approach = (wing - enemy.pos).normalized();
        let exposure = approach.x * enemy.facing.x + approach.y * enemy.facing.y;
        let score = clearance - wing.distance(marker) * 0.35 - exposure * 10.;
        if score > high {
            high = score;
            best = Some(wing);
        }
    }
    best
}

/// Regroup behind the line. Avoiding another threatened position matters
/// more than finding a nearby one. In open ground withdraw one bound.
fn rally_point(v: &SquadView) -> Pos {
    let pos = v.me.pos;
    let rear = v.home - pos;
    let guards = v
        .allies
        .iter()
        .filter(|a| a.stance != Stance::Retreat && a.strength >= 0.5)
        .map(|a| a.pos + rear.normalized() * 4.);
    v.cover
        .iter()
        .copied()
        .chain(guards)
        .filter(|&p| {
            p.distance(v.home) + 5. < rear.length()
                && v.enemies.iter().all(|e| p.distance(e.pos) > 20.)
        })
        .min_by(|&a, &b| pos.distance(a).total_cmp(&pos.distance(b)))
        .unwrap_or(pos + rear.normalized() * rear.length().min(14.))
}

/// Morale recovery is capped by remaining strength. An isolated survivor
/// can rally at about half morale; a full squad should expect much more.
fn readiness(v: &SquadView) -> f32 {
    v.morale / (0.5 + 0.5 * v.me.strength)
}

fn previous_waypoint(v: &SquadView) -> Option<Pos> {
    v.previous?.move_to.filter(|&p| v.me.pos.distance(p) > 2.5)
}

/// Take ends on capture; Hold is the order to garrison. Only press on
/// when the captured ground isn't itself under immediate threat.
fn next_objective(v: &SquadView, marker: Pos) -> Option<Pos> {
    if !matches!(v.order, Order::Take(_)) {
        return None;
    }
    let ours = v
        .objectives
        .iter()
        .find(|o| o.pos.distance(marker) <= o.radius && o.owner == Some(v.side))?;
    if v.enemies
        .iter()
        .any(|e| e.stance != Stance::Retreat && e.pos.distance(ours.pos) <= ours.radius + 6.)
    {
        return None;
    }
    // Use known ownership, not unseen garrison strengths. Starting from the
    // original order keeps the choice stable even when taking a roundabout route.
    v.objectives
        .iter()
        .filter(|o| o.owner != Some(v.side))
        .map(|o| o.pos)
        .min_by(|&a, &b| a.distance(marker).total_cmp(&b.distance(marker)))
}

pub fn decide(v: &SquadView, _rng: &mut Rng) -> Decision {
    let pos = v.me.pos;
    let marker = v.order.pos();
    let next = next_objective(v, marker);
    if next.is_none()
        && let Some(carrier) = roles::ride(v)
    {
        return Decision {
            stance: Stance::Advance,
            move_to: Some(marker),
            target: None,
            board: Some(carrier),
            reason: Reason::FollowingOrder,
        };
    }
    let marker = next.unwrap_or(marker);
    let mission = if v.me.kind == UnitKind::Siege {
        roles::bombardment(v, marker)
    } else {
        fire_mission(v, marker)
    };
    let (stance, goal, mut reason) = manoeuvre(v, marker, mission);
    if next.is_some() && reason == Reason::FollowingOrder && stance != Stance::Retreat {
        reason = Reason::PressingAdvantage;
    }
    Decision {
        stance,
        move_to: (pos.distance(goal) > 1.).then_some(goal),
        target: mission.map(|(enemy, _)| enemy.id),
        board: None,
        reason,
    }
}

type Manoeuvre = (Stance, Pos, Reason);

fn manoeuvre(v: &SquadView, marker: Pos, mission: Option<(Contact, bool)>) -> Manoeuvre {
    use Reason::*;
    use Stance::*;
    let t = v.traits;
    let pos = v.me.pos;
    let previous = v.previous.map(|d| d.reason);
    let holding = matches!(v.order, Order::Hold(_));
    let arrived = pos.distance(marker) <= if holding { 6. } else { 3. };
    let follow = if arrived { Hold } else { Advance };
    if matches!(v.order, Order::FallBack(_)) {
        // A loyal rear guard gives a withdrawing ally a brief covering halt.
        if v.previous.is_none()
            && !arrived
            && t.loyalty >= 0.8
            && v.morale > 0.6
            && let Some((enemy, _)) = mission
            && pos.distance(enemy.pos) < v.weapon_range
            && v.allies
                .iter()
                .any(|a| a.stance == Retreat && a.pos.distance(enemy.pos) < 23.)
        {
            return (Hold, pos, SupportingAlly);
        }
        return (if arrived { Hold } else { Retreat }, marker, FollowingOrder);
    }

    // Allow even a depleted unit to regroup and rejoin after morale recovers.
    // Require more nerve to leave reserve than it takes to stay in combat.
    let break_strength =
        0.25 + 0.35 * t.caution - 0.25 * t.loyalty - if holding { 0.1 } else { 0. };
    let required = if previous == Some(HeavyLosses) {
        0.96
    } else {
        0.86
    };
    if v.me.strength < break_strength && readiness(v) < required {
        if previous == Some(HeavyLosses) {
            if let Some(p) = previous_waypoint(v) {
                return (Retreat, p, HeavyLosses);
            }
            return (Hold, pos, HeavyLosses);
        }
        if mission.is_some() {
            return (Retreat, rally_point(v), HeavyLosses);
        }
    }
    let nerve = 0.23 + 0.1 * (t.caution - t.aggression) + 0.08 * v.suppression;
    if v.morale < nerve.max(0.2) || (previous == Some(MoraleBroken) && v.morale < 0.5) {
        return (Retreat, v.home, MoraleBroken);
    }
    // A fresh Hold marker on an enemy post isn't permission to storm it.
    // Guard our ground until allies take the post. Don't cancel a garrison's
    // return after a retreat or rally just because the post changed hands.
    let standing_guard = v.previous.map_or(v.me.stance != Retreat, |d| {
        d.stance == Hold && d.reason == FollowingOrder && d.move_to.is_none()
    });
    if holding
        && standing_guard
        && v.objectives.iter().any(|o| {
            o.owner.is_some_and(|side| side != v.side)
                && o.pos.distance(marker) <= o.radius
                && o.pos.distance(pos) > o.radius
        })
    {
        return (Hold, pos, FollowingOrder);
    }
    // Finish a withdrawal bound even if we momentarily lose sight of the enemy.
    if previous == Some(Outnumbered)
        && let Some(p) = previous_waypoint(v)
    {
        return (Retreat, p, Outnumbered);
    }
    // Advance stops under pinning fire. Get behind a nearby wall at the
    // reduced movement speed instead of trying to push on through open ground.
    let in_shelter = previous == Some(BetterCover) && v.me.stance == Hold;
    if v.suppression >= if in_shelter { 0.5 } else { 0.7 } {
        let cover = v.cover.iter().copied().find(|&p| {
            p.distance(pos) < 18.
                && (!holding || p.distance(marker) <= 6.)
                && mission.is_none_or(|(e, _)| p.distance(e.pos) + 4. >= pos.distance(e.pos))
        });
        if let Some(p) = cover {
            return (Hold, p, BetterCover);
        }
        if !holding && mission.is_some() {
            let support = v
                .allies
                .iter()
                .filter(|a| a.stance != Retreat && a.pos.distance(pos) < 30.)
                .count();
            if v.enemies.len() > support + 1 {
                return (Retreat, rally_point(v), Outnumbered);
            }
        }
        // Return fire from here if there is no reachable shelter.
        return (Hold, pos, FollowingOrder);
    }
    if v.me.kind == UnitKind::Carrier {
        return roles::transport(v, marker);
    }
    if v.me.kind == UnitKind::Siege {
        return roles::siege(v, marker, mission);
    }
    if v.me.kind == UnitKind::Support
        && let Some(plan) = roles::support(v, marker)
    {
        return plan;
    }
    let Some((enemy, support)) = mission else {
        // Finish a committed approach when line of sight briefly closes. Drop
        // the unseen target immediately; the waypoint is from our last sighting.
        if matches!(v.order, Order::Harass(_))
            && v.me.stance == Advance
            && let Some(p) = previous_waypoint(v)
        {
            return (Advance, p, previous.unwrap_or(FollowingOrder));
        }
        // A contact crossing the edge of vision should not draw a defender
        // back and forth between the marker and an adjacent wall.
        if holding && previous == Some(BetterCover) {
            return (Hold, previous_waypoint(v).unwrap_or(pos), BetterCover);
        }
        // A sight blocker along the route should not cancel a flank.
        if previous == Some(OpenFlank)
            && let Some(p) = previous_waypoint(v)
        {
            return (Flank, p, OpenFlank);
        }
        return (follow, marker, FollowingOrder);
    };
    engage(v, marker, enemy, support)
}

fn engage(v: &SquadView, marker: Pos, enemy: Contact, support: bool) -> Manoeuvre {
    use Reason::*;
    use Stance::*;
    let t = v.traits;
    let pos = v.me.pos;
    let previous = v.previous.map(|d| d.reason);
    let holding = matches!(v.order, Order::Hold(_));
    let harass = matches!(v.order, Order::Harass(_));
    let arrived = pos.distance(marker) <= if holding { 6. } else { 3. };
    let follow = if arrived { Hold } else { Advance };
    let distance = pos.distance(enemy.pos);
    let centre = (pos + enemy.pos) * 0.5;
    let nearby = |squads: &[Contact]| squads.iter().map(|&s| force(s, centre)).sum::<f32>();
    let friends = v.me.strength + nearby(&v.allies);
    let opponents = nearby(&v.enemies);
    let odds = friends / opponents.max(0.1);
    let drive = t.aggression - t.caution + 0.5 * (v.morale - 0.7) - v.suppression;
    let danger = (0.42 - 0.24 * drive).min(0.95);
    // Backing away improves the distance-weighted odds by itself. Wait for a
    // real opening before returning, rather than shuttling between positions.
    if previous == Some(Outnumbered) && odds < 0.95 && distance >= 20. && readiness(v) < 0.96 {
        return (Hold, pos, Outnumbered);
    }
    if odds < danger
        && (!holding || t.loyalty < 0.5)
        && distance < v.weapon_range.max(45.)
        && (readiness(v) < 0.86 || v.suppression > 0.2)
    {
        return (Retreat, rally_point(v), Outnumbered);
    }

    // A wing is a fixed waypoint. Finish the leg even as the target turns to face us.
    if previous == Some(OpenFlank)
        && v.suppression < 0.8
        && let Some(p) = previous_waypoint(v)
    {
        return (Flank, p, OpenFlank);
    }
    let firing = distance <= v.weapon_range * 0.95;
    let advantage = odds > 1.25 || enemy.strength < 0.55 || enemy.stance == Retreat;
    let press_threshold = if previous == Some(PressingAdvantage) {
        -0.1
    } else {
        0.05
    };
    let press = advantage && drive > press_threshold;
    let reach = v.weapon_range * (0.83 - 0.38 * t.aggression);
    let standoff = enemy.pos + (pos - enemy.pos).normalized() * reach;
    if holding
        && press
        && t.aggression > t.loyalty + 0.15
        && enemy.pos.distance(marker) < 30.
        && standoff.distance(marker) <= 14.
        && (distance > reach + 2. || previous == Some(PressingAdvantage))
    {
        return if distance > reach + 2. {
            (Advance, standoff, PressingAdvantage)
        } else {
            (Hold, pos, PressingAdvantage)
        };
    }
    if holding {
        if let Some(p) = firing_cover(v, marker, enemy) {
            let covering = support && firing && pos.distance(p) < 3.;
            return (
                Hold,
                p,
                if covering {
                    SupportingAlly
                } else {
                    BetterCover
                },
            );
        }
        return (
            follow,
            marker,
            if support && firing {
                SupportingAlly
            } else {
                FollowingOrder
            },
        );
    }
    if v.me.kind == UnitKind::Breacher {
        return roles::breach(v, marker, enemy, press);
    }
    let taking = matches!(v.order, Order::Take(_));
    // Pause for one decision at each wall. A completed bound never renews
    // itself; on the next decision either pick the next wall or go direct.
    if taking && previous == Some(BetterCover) {
        if let Some(p) = previous_waypoint(v)
            && p.distance(marker) < pos.distance(marker)
        {
            return (Advance, p, BetterCover);
        }
        if v.me.stance == Advance {
            return (Hold, pos, BetterCover);
        }
    }
    if firing && covers_assault(v, enemy) {
        return (Hold, pos, SupportingAlly);
    }
    let mobile = matches!(v.me.kind, UnitKind::Line | UnitKind::Skirmisher);
    let defended = taking && enemy.pos.distance(marker) < 18. && enemy.stance == Hold;
    let flank = t.cunning
        + if defended {
            0.4
        } else if harass {
            0.25
        } else {
            0.
        }
        + if v.me.kind == UnitKind::Skirmisher {
            0.4
        } else {
            0.
        };
    if mobile
        && !arrived
        && flank > 0.72
        && distance > 0.76 * v.weapon_range
        && v.suppression < 0.55
        && enemy.stance != Retreat
        && let Some(p) = open_wing(v, marker, enemy)
    {
        return (Flank, p, OpenFlank);
    }
    if !press
        && (t.caution + v.suppression > 0.78 || harass)
        && let Some(p) = firing_cover(v, marker, enemy)
    {
        let stance = if taking && p.distance(marker) > 6. {
            Advance
        } else {
            Hold
        };
        return (stance, p, BetterCover);
    }
    if firing && support && !arrived && !press {
        return (
            if taking { Advance } else { Hold },
            if taking { marker } else { pos },
            SupportingAlly,
        );
    }
    if harass {
        // Open a full seven metres before giving ground. Once withdrawing,
        // recover the stand-off distance before stopping, not just the first metre.
        let backing = v.me.stance == Retreat && previous == Some(FollowingOrder);
        if distance < reach - if backing { 1.5 } else { 7. } {
            return (Retreat, standoff, FollowingOrder);
        }
        let closing = v.me.stance == Advance && v.previous.is_some();
        if distance <= reach + if closing { 1.5 } else { 5. } {
            return (Hold, pos, FollowingOrder);
        }
        return (
            Advance,
            standoff,
            if press {
                PressingAdvantage
            } else {
                FollowingOrder
            },
        );
    }
    (
        follow,
        marker,
        if press && !arrived {
            PressingAdvantage
        } else {
            FollowingOrder
        },
    )
}
