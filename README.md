# Cinder Rim Command

Command the Tidal League in a war against the Cinder Synod. Plan your next move across 28 worlds, watch your admirals fight in orbit, and lead ground assaults in real time.

**Single player · Turn-based campaign · Real-time battles with pause · Apple Silicon Mac**

<a href="docs/media/cinder-rim-command.mp4?raw=true">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/quietus-bar.jpg">
    <img src="docs/images/trailer.webp" alt="Watch the Cinder Rim Command gameplay trailer: fleet combat, a dropship landing and a gunship run over Highwater.">
  </picture>
</a>

[**Watch the gameplay trailer**](docs/media/cinder-rim-command.mp4?raw=true) · 24 seconds · 1080p with sound

> “Someone has to hold the door. Name them. If it's me, say so plainly.”

Your officers can fight a battle without you. Then a retreat goes wrong, and one of them asks who should stay behind. You can name a squad, ask for a volunteer, or pull everyone out under fire. The officer you send might make it back. Their friends can still lose faith in you.

[Start playing](#start-playing) · [Your first campaign](#your-first-campaign) · [Your first battle](#your-first-battle)

## Start playing

This is a source build. On an Apple Silicon Mac with [Rust and Cargo](https://rustup.rs/) and the Xcode Command Line Tools installed, run this from the repository root:

```sh
cargo run --locked -p game --features dev
```

The first build can take several minutes. When the main menu opens, choose where to start:

| Choose | What you'll play |
| --- | --- |
| **Guided first campaign** | A real campaign with short prompts for your opening turn. Pick **New campaign** to go straight to the map without help. |
| **First battle** | A 6v6 assault across the salt pans of Saltern Nine. Learn to give orders while the battle is paused. |
| **Breakwater / 8v8** | Reinforcements arrive by dropship. Get clear of orbital strikes, even when your own fleet is firing. |
| **Highwater / 12v12** | Two waves of reinforcements, gunship runs, and a fight that shifts from the centre to the flanks. |
| **Fleet engagement** | Watch an orbital battle play out. Pause, change speed, or replay it to see where the line broke. |

## Your first campaign

![The opening campaign chart with Tessel Reach highlighted as a destination for the Ombrel Home Fleet](docs/images/campaign.jpg)

**Try this opening:** select **Move** for the Ombrel Home Fleet, then click **Tessel Reach**. It's two lanes away. Fleets travel one lane per turn, so you have time to change course if the Synod makes a move elsewhere.

Before you end the turn, decide whether to spend four materiel on a Line squad at Ombrel Sound. The squad joins the local garrison, not the departing fleet. You can choose **Keep funds** instead. The guide also lets you compare trade offers without signing a treaty.

When fleets meet, your admirals fight according to the stance you set in **Admiralty**. If a ground battle follows, choose **Fight battle** to give orders yourself or **Let officers fight** to trust their judgment. Either way, casualties, damaged ships, and ruined buildings carry forward.

**How to win:** control 22 worlds, hold the Synod capital of Hearthseat for three consecutive turns, or eliminate the last Synod squad and take all their yards. For a peaceful victory, open the **Embassy** and check the Escrow's terms for a Concord. If the war lasts 60 turns, a 30% lead in production wins. Otherwise it's a draw.

You can end the guide without losing your orders and bring it back with **Menu / help → Guide this turn**. Remember to **Save** before quitting. **Continue** loads your last manual save.

## Your first battle

![A League gunship passes over infantry fighting for the centre objective in Highwater](docs/images/highwater.jpg)

Choose **First battle → Guide my first order**. Select the highlighted infantry squad, choose **Take**, click the **02** label, then press **Space**. Your officer chooses how to get there. Watch the other squads carry out their own orders while you decide where to push next.

Only infantry on foot can capture a circle. At Saltern Nine, hold two of the three circles for 110 seconds to win. Enemy infantry contesting a circle you hold can pause the clock. Losing the majority resets it.

**Playing Highwater?** Start with **02** and one outer circle. At 0:40 the centre counts double. At 1:25 the two outer circles count double instead. Watch the score as reinforcements land: the ground you need can change while you're holding it.

| Battle control | Action |
| --- | --- |
| Space | Pause or resume. You can issue orders while paused. |
| T / H / J / F | Take, hold, harass, or fall back. Click the destination after choosing an order. |
| WASD / Q and E / wheel | Pan, orbit, or zoom. |
| F1 | Open the field guide or repeat the order tutorial. |
| F2 | Let the camera follow the action. Press again to take over. |

<details>
<summary>Build the Mac app, find your saves, or explore the source</summary>

The game uses Rust and Bevy. The development build was tested with Rust 1.100 and Bevy 0.20.1. Start from the main menu for the guided introductions. Direct launches such as `--screen battle` and `--screen galaxy` skip them.

To build a standalone app and ZIP on Apple Silicon, run:

```sh
python3 scripts/package-macos.py
open "dist/Cinder Rim Command.app"
```

The app bundles the assets and is signed locally, not notarized. The two ways of running the game use **separate saves**:

- **Cargo:** `saves/` in the working directory.
- **Mac app:** `~/Library/Application Support/local.cinder-rim-command/saves/`.

Each has one manual campaign slot (`campaign.txt`) and separate sound settings (`volume.txt`). The current build reads version 8 campaigns only.

[Architecture](docs/architecture.md) · [Campaign rules](docs/campaign.md) · [Battle interface](docs/ux.md) · [Art](docs/art.md) · [Model pipeline](docs/bloodshot.md) · [Audio](docs/audio.md)

</details>
