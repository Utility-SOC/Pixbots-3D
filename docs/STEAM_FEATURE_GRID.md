# Pixbots on Steam: the feature grid

What Steam's store page lists for a game (the features box, Steam Deck, the requirements and the store assets) and where Pixbots stands on each.
Written 2026-11-27 for the user's release plan: itch.io first, then Steam; every cosmetic earned, never sold; family-friendly; multiplayer after the
first release. The fuller table of game features is `docs/FEATURE_TABLE.md`.

**Status:**
- **have**: in the game today;
- **build**: needed before the Steam page or the demo;
- **later**: after launch;
- **no**: not planned.

**Effort:** S is hours, M is days, L is weeks.

## The features box (Steamworks "categories")
| Steam feature | Pixbots | Status | What it takes | Effort |
|---|---|---|---|---|
| Single-player | the whole game | have | – | – |
| Steam Achievements | none yet | build | Steamworks SDK (the `steamworks` crate). 30-50 achievements: first boss, each league, a full Mythic bot, a no-hit wave, every element, Major Tom... | M |
| Steam Cloud | the save is a plain folder (`~/.local/share/pixbots3d`, `%APPDATA%\Pixbots`) | build | Steam Auto-Cloud on that folder: no code, a Steamworks setting. Keep learned.json in it so the War Room follows you. | S |
| Full controller support | keyboard and mouse only | build | Gamepad input (the `gilrs` crate). The bindings table is ready for buttons. Garage and menus need a cursor-free path. Needed for Deck Verified. | M-L |
| Partial controller support | – | build | The step before full: fight with a pad, garage with the mouse. | M |
| Steam Trading Cards | – | later | Art for 5-15 cards, badges, emoticons and backgrounds. Valve allows it only after the game has sold enough. | M |
| Steam Leaderboards | the daily run keeps your own best | later | A daily-run board per date seed. Modded runs are marked, as on the in-game board. | S-M |
| Steam Workshop | modding tools exist (`tools/modtools.sh`, `config/` and `mods/`) | later | Upload and subscribe for tables, figures, scenes and events. | L |
| Remote Play on TV / Phone / Tablet | should work as is | have (to test) | Test with Steam Link: readable HUD at TV distance (see the UI scale note below). | S |
| Remote Play Together | – | later | Needs local co-op or versus first (after release). | L |
| Shared/Split Screen PvP or Co-op | – | later | Local versus or co-op on one table, with a helper role for a younger sibling (FEATURE_TABLE §5). | L |
| Online PvP / Co-op | – | later | After the first release (decided 2026-11-26). The deterministic sim already suits lockstep netcode. | L |
| Steam Timeline / game recording markers | – | later | Mark boss kills, deaths and Mythic drops on Steam's timeline. A few calls. | S |
| Family Sharing | on by default | have | Nothing: there is nothing to buy in-game. | – |
| In-App Purchases | none, ever | no | "Every cosmetic earned, never sold": say so on the page. | – |
| Captions available | Frank, the reps and the radio are all text | have | Note that there is no voiced line without text. | – |
| Includes level editor | table, figure and scene tools | later | Ship the mod tools with the game once they are friendly. | M |
| Stats | – | later | Steam Stats (waves, kills, bots built) behind the achievements. | S |
| VR | – | no | – | – |
| Anti-cheat | – | no | Single-player and deterministic. Boards check the seed and mark modded runs. | – |

## Steam Deck
| Check | Pixbots | Status |
|---|---|---|
| Runs | native Linux build (glibc 2.35); Proton for the Windows build | have (to test on a Deck) |
| Default controller config | needs gamepad support | build |
| Text legible at 1280x800 | the HUD is laid out for 720p and scales with the screen (`--ui-scale` for more) | have (2026-11-27) |
| No launcher, no keyboard needed | starts at the title screen; the garage needs the mouse | build |
| Performance | made on an Intel HD 4000; the Deck has far more | have |
| Target rating | "Playable" with partial controller support, "Verified" with full | – |

## Store page settings
| Field | Pixbots |
|---|---|
| Genres | Action, Indie, Strategy (light), Simulation (garage) |
| Tags (up to 20) | Mechs, Robots, Building, Roguelite, Wave Shooter, Third-Person Shooter, Voxel, Colorful, Cute, Family Friendly, Customization, Arena Shooter, Procedural Generation, Singleplayer, Tactical, Indie, Action, Toys, Replay Value, Difficult (top difficulty) |
| Content rating | Everyone: toy bots, no blood, no grim themes. Fill in the questionnaire honestly (cartoon robot violence). |
| Languages | English, interface and subtitles. The game is text-light, so localisation is a later table (FEATURE_TABLE §9). |
| Price | to decide. itch.io first as free or pay-what-you-want; Steam at a fair indie price; no microtransactions. |
| Operating systems | Linux and Windows at launch; macOS later (it builds with Rust; needs a Mac to sign). |

**Minimum requirements (draft):**
- Linux: x86-64, glibc 2.35 or newer, OpenGL 3.3, 4 GB RAM, Intel HD 4000 or better, 100 MB disk.
- Windows: Windows 10 64-bit, OpenGL 3.3, 4 GB RAM, Intel HD 4000 or better, 100 MB disk.

## Store assets
| Asset | Size | Status | Where |
|---|---|---|---|
| Header capsule | 920x430 | draft made | `store/capsules/steam_header_capsule.png` |
| Small capsule | 462x174 | draft made | `steam_small_capsule.png` |
| Main capsule | 1232x706 | draft made | `steam_main_capsule.png` |
| Vertical capsule | 748x896 | draft made | `steam_vertical_capsule.png` |
| Library capsule | 600x900 | draft made | `steam_library_capsule.png` |
| Library hero | 3840x1240, no text | draft (upscaled from 1080p; re-render at 4K) | `steam_library_hero.png` |
| Library logo | transparent | draft made | `steam_library_logo.png` |
| Screenshots | 1920x1080, at least 5 | 9 made from the real game | `store/screenshots/` |
| Trailer | 1080p, 30-60 s, real play in the first seconds | first cut: see the handoff | `store/trailer/` |
| itch.io cover | 630x500 | draft made | `itch_cover.png` |

The capsules are honest drafts from the game's own render: good enough for an itch.io page and a "coming soon" Steam page. Capsule art is the
biggest single driver of clicks on Steam, though, so before Next Fest it is worth commissioning a painted key art: the bot under the desk lamp,
the shop dark behind it.

## Before the Steam page goes up (in order)
1. ~~UI scale~~ done 2026-11-27: the HUD scales with the screen; `--ui-scale X` on top (a Settings slider is still to add). (S)
2. **Windows build:** `sudo apt install mingw-w64` and `rustup target add x86_64-pc-windows-gnu`, then `tools/package_release.sh`. Or a GitHub
   Actions Windows runner. Then test on Windows. (S)
3. **Steamworks:** app ID (the $100 fee), the SDK through the `steamworks` crate, Cloud on the save folder. (S-M)
4. **Achievements and stats.** (M)
5. **Gamepad, partial at first.** (M)
6. **Painted key art and a 1080p trailer;** the first-league demo for Next Fest. (M)
