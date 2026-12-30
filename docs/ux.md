# Battle UX • the tide board

Read the field through the clear centre. Narrow navy strips at the edges carry the instruments, with thin coloured rules like depth marks. Top left: operation, objective ownership and capture progress; when the required number are held, the objective victory countdown. Top right: countdown, pause and speed. Left: League roster in fixed formation order, **never** resorted on losses. Each card and floating tag repeats a monochrome formation icon. Cards carry a two-tone officer poster (wounded below half officer health, final fate from the result); use a neutral tide-gauge emblem if no portrait is available. Each compact card names the officer and formation, gives living / initial strength, a labelled Morale percentage with a bar and actual stance. The selected card opens to show order and suppression; wiped squads stay in place. Lower left: a hint until selection, then intent keys and a changing instruction. Lower right: officer traffic.

## Orders and camera

1. Select one living League squad by card, floating tag, model, or number (1–9, then 0, minus and equals). A bright edge and a `>` mark selection. Tags float over living squads, L + roster number for League and S + number for Synod; keep them compact and separate clustered tags where possible. Synod tags are informational.
2. Click **Take** (T), **Hold** (H), **Harass** (J), or **Fall back** (F). This arms an intent, not an instant command. Left-click terrain inside the field to send it, even while paused. The selected squad's order and destination remain visible; officers still choose their own approach. Esc disarms first, then clears selection. Changing selection cancels targeting. Panels capture clicks; orders never pass through them.
3. Space pauses/resumes; X cycles 1×, 2×, 0.5×. Highwater and cinematic mode open with a skippable fly-in. Otherwise the opening camera tracks a Line squad until selection or camera input. Home returns to overview. WASD pan, Q/E or middle drag orbit, wheel zoom, C focus, V follow. M mutes or unmutes sound globally. Keep time controls available while giving orders.

## Guided first order

First battle, Breakwater and Highwater from the menu start with a paused briefing.
Enter or **Guide my first order** switches to the overview and keeps time stopped.
Esc or **Start without guide** plays the usual opening. Restarts, command-line
previews and campaign battles don't open the briefing.

The optional tips follow normal controls: pick a deployed League infantry card,
choose **Take**, then click a numbered circle or its projected label. A label
targets the centre of its circle. The guide never issues an order for the player.
Space resumes the battle. Tips then describe the current stage or victory timer.
**Overview** returns to the wide camera without needing a Home key.
**Hide tips** dismisses the prompts without changing pause. **F1 → Guide my orders**
starts the lesson again in the current battle.

## Field guide

Click **F1 Field guide** at the lower left or press **F1** during battle. This is a reference sheet, not a tutorial: it never opens on its own. The two columns cover intent, objectives and officer choices alongside flanking, suppression, specialists and camera controls. The victory timer uses this field's actual requirements. No scrolling is needed at 1280×720.

Opening the guide pauses the battle and blocks orders, selection, time controls and camera input. **Esc** or **Close guide** restores the prior pause state without clearing the selected squad or armed intent. Decisions and battle results take precedence: F1 cannot cover them, and Esc cannot answer or dismiss them.

## Attention budget

L expands the two most recent reports to the latest report per officer. Group reports by officer, collapse target churn with the same stance and reason, and pace new lines in simulation time. Give routs, rallies and captures priority. Read as plain language, e.g. officer → action → reason, not the internal enum. Show healing, shell launch and landing, boarding and unloading in reports and briefly on cards. Keep passenger and carrier states visible throughout a ride. No small-arms shot or individual casualty spam. Use `assets/text/log.txt`: one `key=phrase` per line, keys match stance, reason and reported event names. Add a short quote from `[reason.<Reason>.<voice>]` in `voices.txt` using the strongest trait.

Only lasting decisions interrupt play. A shaded modal names the situation and pairs each option with its consequence **before** the click. No default, dismissal or timeout. Suspend orders and time controls; restore the prior pause state after a choice. Read `Battle::pending()` directly. Show the officer poster, brief and preference, then the available options and costs from `assets/text/decisions.txt` with any concrete squad risks from `ChoiceOption`. Answer with the decision id and option **letter**, never a button index. Report officers acting alone and decision outcomes in traffic. Keep these reports above routine traffic for four seconds of simulation time. Surrendered and recovered formations keep a card but cannot receive orders.

At battle end show winner, elapsed time, losses and prisoners separately for both forces; offer **Restart battle** (Enter) and **Main menu** side by side for standalone play. Campaign battles get only **Return to map** (Enter), to apply the result.

## Accessibility

Use cyan #64EBE2 (League) and apricot #FFAC63 (Synod) on navy #091724, not red/green. The tag rules and stems use the brighter field colours from docs/art.md. Always repeat ownership in text or L/S codes. Pair strength with numbers and selection with a glyph; never encode critical information only in hue. Ink #E8F6FF, secondary #ABC6D8. Default Bevy type: 14 logical px minimum at 1440×900, 16 body, 20 headings, 28+ result. Scale down together below the layout minimum. Review stills at 1440×900 and 1920×1080.
