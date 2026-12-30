//! Mid-battle intervention: a new order must reach a healthy squad's decision loop.
use sim::*;

pub fn probe(battle: &mut Battle) -> Result<(), String> {
    let t = battle.tick();
    if t == 10 * TICKS_PER_SECOND || t == 30 * TICKS_PER_SECOND {
        let orders: Vec<_> = battle
            .squads()
            .iter()
            .filter(|s| {
                s.setup.side == Side::League
                    && s.alive() > 0
                    && !s.routed
                    && !battle.in_reserve(s.setup.id)
            })
            .map(|s| {
                let order = if t == 10 * TICKS_PER_SECOND {
                    Order::FallBack(s.setup.pos)
                } else {
                    s.setup.order
                };
                (s.setup.id, order)
            })
            .collect();
        for (id, order) in orders {
            let accepted = battle.set_order(id, order);
            println!(
                "{}s #{} {order:?} accepted={accepted}",
                t / TICKS_PER_SECOND,
                id.0
            );
            if !accepted {
                return Err(format!("rejected order for live squad #{}", id.0));
            }
        }
    }
    if t == 11 * TICKS_PER_SECOND || t == 29 * TICKS_PER_SECOND || t == 31 * TICKS_PER_SECOND {
        for s in battle.squads().iter().filter(|s| {
            s.setup.side == Side::League && s.alive() > 0 && !battle.in_reserve(s.setup.id)
        }) {
            let distance = s.centre().distance(s.setup.pos);
            let status = if s.routed {
                "routed"
            } else if let Order::FallBack(_) = s.order
                && distance > 4.
                && s.decision.is_none_or(|d| d.stance != Stance::Retreat)
            {
                "check response"
            } else {
                ""
            };
            println!(
                "{}s #{} {distance:.1}m from spawn: {:?} {status}",
                t / TICKS_PER_SECOND,
                s.setup.id.0,
                s.decision.map(|d| (d.stance, d.reason))
            );
        }
    }
    Ok(())
}
