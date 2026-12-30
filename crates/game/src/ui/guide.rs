//! A single reference sheet. The modal owns the pause and the input gate.
use super::*;

fn section(p: &mut ChildSpawnerCommands, title: &str, body: impl Into<String>) {
    p.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(5),
        ..default()
    })
    .with_children(|p| {
        p.spawn(label(title, 20., CYAN));
        p.spawn(label(body, 18., INK));
    });
}

pub(super) fn spawn(p: &mut ChildSpawnerCommands, battle: &sim::Battle) {
    p.spawn(Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        padding: UiRect::bottom(px(12)),
        border: UiRect::bottom(px(1)),
        ..default()
    })
    .insert(BorderColor::all(RULE))
    .with_children(|p| {
        p.spawn(label("Field guide", 28., INK));
        let status = operations(battle).map_or_else(
            || "TIME SUSPENDED".to_owned(),
            |line| format!("PAUSED   /   {line}"),
        );
        p.spawn(label(status, 16., MUTED));
        if !battle.objectives().is_empty() {
            p.spawn((
                control(Hit::Modal),
                dialog::Choice::Coach,
                children![label("Guide my orders", 18., CYAN)],
            ));
        }
        p.spawn((
            control(Hit::Modal),
            dialog::Choice::CloseGuide,
            children![label("Esc   Close guide", 18., CYAN)],
        ));
    });

    let breakwater = battle
        .squads()
        .iter()
        .any(|s| battle.variant(s.setup.id).is_some());
    let relief = battle
        .squads()
        .iter()
        .any(|s| s.setup.side == Side::League && battle.in_reserve(s.setup.id));
    let structures = (0..battle.terrain().obstacles.len()).any(|i| battle.is_structure(i));
    let column = || Node {
        flex_direction: FlexDirection::Column,
        flex_basis: px(0),
        flex_grow: 1.,
        min_width: px(0),
        row_gap: px(18),
        ..default()
    };
    p.spawn(Node {
        column_gap: px(40),
        ..default()
    })
    .with_children(|p| {
        p.spawn(column()).with_children(|p| {
            let mut orders = if battle.highwater() {
                String::from("Choose an L card or tag. Keys 1-9, 0, -, = select L1-L12. Pick an order, then click terrain or a circle label. Esc cancels.")
            } else {
                String::from("Choose a League card, number or L tag. Pick an intent and click the ground, even while paused. Esc cancels targeting.")
            };
            if relief {
                orders.push_str(" Reserve cards unlock on landing.");
            }
            if battle.orbital_support().contains(&true) {
                orders.push_str(" Leave strike rings. Both sides take damage.");
            }
            if structures && !battle.highwater() {
                orders.push_str(" Siege can bring down structures. Ruins no longer block fire.");
            }
            section(p, "Give an order", orders);
            section(p, "Choose the intent", "T   Take ground with infantry.\nH   Hold a position facing the threat.\nJ   Harass from a distance or a flank.\nF   Fall back toward a safer position.");
            let (count, seconds) = battle.hold_requirement();
            if battle.highwater() {
                section(p, "Highwater   /   elapsed time", format!("Only infantry on foot capture. Hold {count} points now for {seconds:.0}s. Fighting over a held site pauses its owner's timer. Losing the majority resets it.\n0:00   2/3   Any two sites.\n0:40   3/4   Centre x2 plus one flank.\n1:25   3/5   Flanks x2. Any two sites."));
            } else {
                section(p, "Start the victory timer", format!("Capture at least one point with infantry. Hold {count} of {} for {seconds:.0} seconds. Contesting a held point pauses the timer. Losing the majority resets it. When time runs out, the side with more points wins.", battle.objectives().len()));
            }
            section(p, "Read the officer", "Cautious officers seek cover. Bold ones press on. L expands reports. When play stops for a decision, read the costs and officer's preference, then click an option.");
        });
        p.spawn(column()).with_children(|p| {
            section(p, "Break a line", "Pin enemies with a Heavy. Flank them to halve armour and shake morale. Clear their cover first. Aim for a walker's rear.");
            section(p, "Watch suppression", "Even misses suppress infantry. Pinned squads cannot advance. Break line of sight to recover. Nearby allies help, especially Support.");
            let roles = if battle.highwater() {
                "Lead with the Bastion's heavy front armour. Halt Howitzers behind the line to shell structures. Keep allies clear of the blast. When a gunship warning lists your squads, move them off its path. For a lift, give infantry and a nearby Carrier the same distant Take order."
            } else if breakwater {
                "Pathfinders are lighter, faster Line infantry with shorter range. Striders are lighter, faster Walkers. Use both to flank.\nSupport heals nearby wounded infantry.\nBreachers punch through cover up close."
            } else {
                "Support heals nearby wounded infantry.\nBreachers punch through cover up close.\nStop Siege to fire at visible targets 35 m or more away. Keep allies clear. For a lift, give infantry and a nearby Carrier the same distant Take order."
            };
            section(p, "Use specialists", roles);
            section(p, "Camera, time and sound", "WASD   Pan     Q / E or middle drag   Orbit\nWheel   Zoom     Home   Overview\nC   Focus selection     V   Toggle follow\nF2   Cinematic view. Click or pan to exit.\nSpace   Pause or resume     X   Cycle speed\nM   Mute or unmute");
        });
    });
}
