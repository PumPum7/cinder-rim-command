# In-game text

This folder contains game text, dialogue and world profiles.

## Formats

**`log.txt`** is `Key=phrase`, one per line, agreed with ui. Keys match the sim's
`Stance` and `Reason` variants plus `Routed`, `Rallied`, `ObjectiveTaken`. A log line
is `{name} {stance} {reason}.`

**Every other file** uses sections:

```
# comment
[section.key]
One variant per line.
Another variant of the same line.
```

- Blank lines and lines starting with `#` are ignored.
- A section holds one or more variants. Pick one with a deterministic index (for
  example tick + squad id). Do not use the battle `Rng`; text must not change a battle.
- Placeholders are `{name}` and may be absent from a variant:
  `{officer}` `{ally}` `{other}` (officer names; `{other}` may be a second fleet),
  `{squad}`, `{world}` `{site}` `{from}`, `{fleet}`, `{walker}`, `{objective}`,
  `{side}` `{enemy}` (faction as "the League" / "the Synod"), `{target}` `{what}`
  (decisions), `{n}` `{m}` `{turn}` `{turns}` (numbers).
- Keys are lowercase with dots, except where they embed a sim enum name
  (`reason.OpenFlank.sly`), which keeps the enum's spelling.
- If a key is missing, fall back to the parent without its last part, then to `log.txt`.

## Voices

Lines spoken by an officer come in five voices. Choose by the officer's strongest
trait at or above 0.7, ties in this order; otherwise `plain`.

| Voice | Trait |
| --- | --- |
| `dutiful` | loyalty |
| `bold` | aggression |
| `careful` | caution |
| `sly` | cunning |
| `plain` | none at 0.7 |

## Files

| File | Holds |
| --- | --- |
| `game.txt` | The working title, in the single key `game.title` |
| `log.txt` | Stance and reason phrases for the battle log |
| `voices.txt` | What the officer says for each decision reason, by voice |
| `battle.txt` | Battle start and end, objectives, routs, walkers |
| `campaign.txt` | Campaign events, keyed as `campaign::CampaignEvent` in snake_case |
| `officers.txt` | Officer events (same key scheme), named officers, and lines for named pairs |
| `worlds.txt` | One arrival line per world for the battle briefing: `world.<id>.arrival` |
| `decisions.txt` | Decision situations 1 to 11 |

## Rules for new lines

- Officer speech in `voices.txt` at most 49 characters (the HUD limit), narration under 110, decision costs under 125;
  log phrases under 30.
- No joke in a line about a death, or in the line after it.
- No exclamation marks.
