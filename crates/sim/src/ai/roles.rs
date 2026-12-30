//! Specialist manoeuvres. Shared safety, order and perception checks live in `decide`.
use super::{Manoeuvre, previous_waypoint};
use crate::types::*;

/// Follow the infantry who most need treatment. Travel cost keeps us with
/// nearby patients rather than chasing small changes across the field.
pub(super) fn support(v: &SquadView, marker: Pos) -> Option<Manoeuvre> {
    let pos = v.me.pos;
    let holding = matches!(v.order, Order::Hold(_));
    let cost = |a: &Contact| {
        a.pos.distance(pos)
            + a.pos.distance(marker) * (0.25 + 0.4 * v.traits.loyalty)
            + 35. * a.strength
    };
    let patient = v
        .allies
        .iter()
        .filter(|a| {
            !a.kind.is_vehicle()
                && a.kind != UnitKind::Support
                && a.stance != Stance::Retreat
                && (!holding || a.pos.distance(marker) <= 15.)
        })
        .min_by(|a, b| cost(a).total_cmp(&cost(b)))?;
    let at = patient.pos;
    let nearest = v
        .enemies
        .iter()
        .min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
    let rear = nearest
        .map_or(v.home - at, |enemy| at - enemy.pos)
        .normalized();
    // Stay behind the patient's front rank and within the 16 m treatment radius.
    let ideal = at + rear * (8. + 3. * v.traits.caution);
    let station = v
        .cover
        .iter()
        .copied()
        .find(|&p| p.distance(ideal) < 4.)
        .unwrap_or(ideal);
    if holding && station.distance(marker) > 6. {
        return None;
    }
    let settled = pos.distance(station) < if v.me.stance == Stance::Hold { 4. } else { 2. };
    let (stance, goal) = if settled {
        (Stance::Hold, pos)
    } else {
        (Stance::Advance, station)
    };
    Some((stance, goal, Reason::SupportingAlly))
}

/// Short weapons and frontal armour reward facing the enemy directly during
/// the final assault. Use intermediate cover even outside firing range.
pub(super) fn breach(v: &SquadView, marker: Pos, enemy: Contact, press: bool) -> Manoeuvre {
    let pos = v.me.pos;
    let raid = matches!(v.order, Order::Harass(_));
    let goal = if raid { enemy.pos } else { marker };
    let remaining = pos.distance(goal);
    if remaining > v.weapon_range && pos.distance(enemy.pos) > v.weapon_range {
        let progress = |p: Pos| remaining - p.distance(goal);
        if let Some(d) = v.previous.filter(|d| d.reason == Reason::BetterCover) {
            if let Some(p) = previous_waypoint(v)
                && progress(p) > 0.
            {
                return (Stance::Advance, p, Reason::BetterCover);
            }
            if d.stance == Stance::Advance {
                return (Stance::Hold, pos, Reason::BetterCover);
            }
        }
        let detour = 6. + 10. * v.traits.caution;
        if let Some(p) = v
            .cover
            .iter()
            .copied()
            .find(|&p| progress(p) > 6. && pos.distance(p) < progress(p) + detour)
        {
            return (Stance::Advance, p, Reason::BetterCover);
        }
    }
    let reach = if raid {
        v.weapon_range * (0.7 - 0.35 * v.traits.aggression)
    } else {
        3.
    };
    if remaining <= reach {
        return (Stance::Hold, pos, Reason::FollowingOrder);
    }
    (
        Stance::Advance,
        goal,
        if press {
            Reason::PressingAdvantage
        } else {
            Reason::FollowingOrder
        },
    )
}

/// Siege crews can use a spotter's contact, but prefer stationary, grouped
/// targets clear of friendly infantry. Combat checks the actual blast area.
pub(super) fn bombardment(v: &SquadView, marker: Pos) -> Option<(Contact, bool)> {
    let contacts = || v.enemies.iter().chain(&v.spotted);
    let mut best = None;
    let mut high = f32::NEG_INFINITY;
    for &enemy in contacts() {
        let distance = v.me.pos.distance(enemy.pos);
        if distance < v.min_range || v.allies.iter().any(|a| a.pos.distance(enemy.pos) < 12.) {
            continue;
        }
        let grouped = contacts()
            .filter(|e| e.id != enemy.id && e.pos.distance(enemy.pos) < 10.)
            .count();
        let mut score =
            grouped as f32 * v.traits.cunning - enemy.pos.distance(marker).min(100.) * 0.01;
        if distance <= v.weapon_range {
            score += 4.;
        }
        if enemy.stance == Stance::Hold {
            score += 1.;
        }
        if enemy.stance == Stance::Retreat {
            score -= 1.;
        }
        if v.previous.and_then(|d| d.target) == Some(enemy.id) {
            score += 0.5;
        }
        if score > high {
            high = score;
            best = Some((enemy, v.spotted.iter().any(|e| e.id == enemy.id)));
        }
    }
    best
}

/// Stay stationary to fire. With no contact, approach only far enough for
/// an observer at the objective to call in shells; never lead the assault.
pub(super) fn siege(v: &SquadView, marker: Pos, mission: Option<(Contact, bool)>) -> Manoeuvre {
    let pos = v.me.pos;
    if let Some(threat) = v
        .enemies
        .iter()
        .min_by(|a, b| pos.distance(a.pos).total_cmp(&pos.distance(b.pos)))
    {
        let margin = if v.me.stance == Stance::Retreat {
            12.
        } else {
            4.
        };
        if pos.distance(threat.pos) < v.min_range + margin {
            let away = (pos - threat.pos).normalized();
            let rear = threat.pos + away * (v.min_range + 18.);
            return (Stance::Retreat, rear, Reason::FollowingOrder);
        }
    }
    // Do not shuttle back into the minimum range of the same threat.
    if matches!(v.order, Order::Hold(_))
        && pos.distance(marker) > 5.
        && v.enemies
            .iter()
            .all(|e| marker.distance(e.pos) > v.min_range + 4.)
    {
        return (Stance::Advance, marker, Reason::FollowingOrder);
    }
    let (aim, reason) = match mission {
        Some((enemy, spotted)) => (
            enemy.pos,
            if spotted {
                Reason::SupportingAlly
            } else {
                Reason::FollowingOrder
            },
        ),
        None => (marker, Reason::FollowingOrder),
    };
    if pos.distance(aim) <= v.weapon_range || matches!(v.order, Order::Hold(_)) {
        return (Stance::Hold, pos, reason);
    }
    let range = v.weapon_range * (0.72 + 0.15 * v.traits.caution);
    (
        Stance::Advance,
        aim + (pos - aim).normalized() * range,
        reason,
    )
}

/// The passenger, not the driver, decides when to get out. Don't chase a
/// transport: it can only wait for squads close enough to signal it.
pub(super) fn ride(v: &SquadView) -> Option<SquadId> {
    if v.me.kind.is_vehicle() || !matches!(v.order, Order::Take(_) | Order::Harass(_)) {
        return None;
    }
    let pos = v.me.pos;
    let goal = v.order.pos();
    let remaining = pos.distance(goal);
    let contact = v.enemies.iter().any(|e| {
        e.stance != Stance::Retreat && pos.distance(e.pos) < (v.weapon_range * 0.8).min(28.)
    });
    let available = |id| {
        v.allies
            .iter()
            .any(|a| a.id == id && a.stance != Stance::Retreat && a.strength > 0.35)
    };
    if let Some(carrier) = v.carrier {
        let drop = 9. + 8. * v.traits.caution;
        return (remaining > drop && !contact && available(carrier)).then_some(carrier);
    }
    if contact || v.suppression >= 0.7 || remaining < 35. {
        return None;
    }
    // Keep an accepted pickup while the formation gathers around the hull.
    if let Some(id) = v.previous.and_then(|d| d.board)
        && v.rides.iter().any(|r| r.carrier == id)
        && available(id)
    {
        return Some(id);
    }
    v.rides
        .iter()
        .find(|r| {
            pos.distance(r.pos) <= 14.
                && r.goal.distance(goal) + 30. < remaining
                && available(r.carrier)
        })
        .map(|r| r.carrier)
}

/// After unloading, pull back once and cover the passengers from the rear.
/// A fresh order clears the previous decision and releases the carrier.
pub(super) fn transport(v: &SquadView, marker: Pos) -> Manoeuvre {
    use Reason::{FollowingOrder, SupportingAlly};
    use Stance::{Advance, Hold, Retreat};
    let pos = v.me.pos;
    if let Some((_, order)) = v.passenger {
        return (Advance, order.pos(), SupportingAlly);
    }
    if let Some(last) = v.previous.filter(|d| d.reason == SupportingAlly) {
        if last.stance == Advance {
            let rear = v.home - pos;
            return (
                Retreat,
                pos + rear.normalized() * rear.length().min(24.),
                SupportingAlly,
            );
        }
        if let Some(p) = previous_waypoint(v) {
            return (Retreat, p, SupportingAlly);
        }
        return (Hold, pos, SupportingAlly);
    }
    // Empty carriers stage behind the assault instead of racing it into the guns.
    let station = if matches!(v.order, Order::Hold(_)) {
        marker
    } else {
        marker + (v.home - marker).normalized() * 28.
    };
    if pos.distance(station) <= 4. {
        (Hold, pos, FollowingOrder)
    } else {
        (Advance, station, FollowingOrder)
    }
}
