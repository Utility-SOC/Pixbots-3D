# Pixbots: the feature table toward a Steam release

The user (2026-11-26): "a table of features, suggestions, elements, etc. to enhance this game — AAA GOTY — I eventually want something I can
sell on Steam, because if I can sell it I can work on it full time." Release plan: itch.io first (free or pay-what-you-want), then Steam;
every cosmetic earned, never sold; family-friendly; multiplayer after the first release; long life of updates (No Man's Sky) and a shared AI
for the top difficulty (`docs/VISION.md`).

Sources: `reports/AAA polish for mech arena.md` (and its notes), GOTY and BAFTA winners, admired indie and itch.io games. **Status** is the
code today: **done**, **partial**, **planned** (in `docs/EXEC_PLAN.md`), or **new** (a suggestion not yet planned). **Effort**: S (hours),
M (days), L (weeks). **Priority**: A before the itch.io release, B before Steam, C after.

## 1. The core moment (the fight feels great)
| Feature | Why it sells (reference) | Status | Effort | Pri |
|---|---|---|---|---|
| Hit flash, hit-stop on kills, trauma camera shake, sub-bass, kill sting | the target's reaction carries the hit (Vlambeer, Smash, Doom) | done (2026-11-26) | – | A |
| Damage numbers, hit marker pop, death bursts, rubble and scorch that stay | the table records the battle (Nuclear Throne debris) | done | – | A |
| Readable danger: telegraphs with 340 ms+ warning, vermillion only for danger | fair deaths (Dark Souls 3, Into the Breach) | partial: boss telegraphs done; role silhouettes and a colour language to lock | M | A |
| Fair stealth: shimmer, hum, half-second reveal | cloaks hide who, never that (League, WoW) | done | – | A |
| Weapon feel per element (sound layers, muzzle and impact per element) | each gun a toy of its own (Hades boons) | partial | M | A |
| Parts that pop off, wrecks that tumble off the table edge | "find the toy, then amplify it" (Astro Bot) | partial (detach exists) | M | A |
| Vehicles: tanks, gunships, fighter-bombers; bosses call squadrons | spectacle and variety without new mechs | done (`--vehicles`) | – | A |
| Naval tables and a fleet: a beach or island table with deep water; carrier (launches aircraft), battleship, cruiser, destroyer, frigate | a new kind of table and a sea battle on a bath-mat-blue table (the user, 2026-11-27) | done 2026-11-27: Coast table, five ships, carrier launches; next: player-side ships, waves (animated water) | M | B |
| Power-ups for a five-wave block (air strike, nuclear rounds, gunship...) | short-term choices, big moments (Vampire Survivors chests) | done (`--powerups`) | – | A |
| Heat and venting, missiles, signature tiles, all eleven elements by wave 50 | depth for the optimisers | partial / planned | L | B |

## 2. Look and sound (beautiful on an old laptop)
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Toy-diorama look: tilt-shift, bloom, grade, vignette, FXAA in ~2-3 ms | screenshots that sell themselves (Tiny Glade, Astro Bot) | done, to verify on screen | – | A |
| Painted-miniature bots: baked AO wash, drybrushed edges, rim light | reads as a real painted mini on a real table | done | – | A |
| Contact shadows; scorch; dust motes in the lamp beam | grounding and air | shadows done; motes new | S | B |
| Quality tiers and a frame-time HUD (GPU timer queries) | runs on anything; Steam Deck | partial (switches in Settings) | M | B |
| Adaptive music by situation (garage, combat, boss), stingers | mood and pacing (Hades) | partial | M | B |
| Character voices as gibberish barks (Animal Crossing, Banjo) | personality with no reading or voice actors | new | M | B |
| Signature title screen: the shop at night, camera orbiting the table | first impression and the trailer's first shot | done (2026-11-26): night lamp, low sway, logo | – | A |

## 3. Progression and reward (earned, never bought)
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Paint, kits by tier, six champion kits, Masochism prestige trims | earned status as playground currency (OsloMet, Gorilla Tag) | done / partial | – | A |
| End-of-wave tally; staged crate reveal with one sound per tier | the reward is an event (Vampire Survivors, Diablo) | done (2026-11-26) | – | A |
| Choice of three after a boss (a part, a tile, a power-up) | meaningful picks (Slay the Spire, Brotato) | new | M | B |
| Trophy cabinet in Frank's shop: a part from every rival beaten | showing off, memory of the run (Hades' house) | new | M | B |
| Codex of every part, element, enemy and vehicle met | collectors (Pokédex) | partial (codex.rs) | M | B |
| Steam achievements (first boss, each league, full Mythic bot, no-hit wave...) | Steam players expect them; long tail | new | M | B |

## 4. The AI that learns you (the game's signature)
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Lessons about how you play, saved, used from wave 1 on every replay | "it remembered me" stories (Nemesis, but our own) | done: measurable on the bench (-1.4 waves on Medium, 64 seeds) | – | A |
| Enemy radio chatter about tactics and what it noticed | learning you can hear (Bungie, F.E.A.R.) | done | – | A |
| War Room dossier with counters at levels 1-3 and each counter's weakness | fair, readable adaptation (MGS V) | levels done; weaknesses to write | S | A |
| Named rivals who remember your record | personal stakes (Hades, Shadow of Mordor) | done (rivals.rs) | – | A |
| Cruel evolution of enemy builds; a nemesis that returns | the top difficulty's promise | planned (C4) | L | B |
| Opt-in shared AI profile for "Why Are You Doing This To Yourself?" | pro-level bots learned from every player (League's bots) | vision (3 years) | L | C |

## 5. Modes and variety
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Championships every 25 waves, triple elimination, sponsors' tables and boards | structure and finish lines (Brotato's 20-wave runs) | done | – | A |
| Sixteen table families, each with its own look, ads and surface | variety between runs | done | – | A |
| Daily run with a shared seed and an honest board (modded runs marked) | a reason to come back daily (Spelunky) | partial | S | B |
| Puzzles: fixed builds, set waves | a second way to play the garage (Into the Breach) | partial | M | B |
| Endless and boss-rush modes after the Grand Championship | long tail | new | M | C |
| Local versus or co-op on one table; a helper role for a younger sibling | family play (Mario Wonder's Nabbit, LEGO Party) | planned after release | L | C |

## 6. Families, kids and accessibility
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Difficulties from gentle to masochist; assists ("Frank's spare plating"), game speed | everyone finishes, experts still sweat (Hades God Mode) | partial | M | A |
| Teach by doing, little reading: Frank shows, the garage reveals itself | kids skip text (Gorilla Tag) | partial | M | A |
| Colour-blind-safe palette, never colour alone; remappable keys; gamepad | accessibility guidelines; Steam Deck | keys done; others new | M | B |
| Subtitles and text size; screen-shake and flash switches | comfort | switches done; text size new | S | B |
| No chat with strangers, nothing to buy, nothing grim | what parents look for (Ofcom, Common Sense) | done by design | – | A |

## 7. Story and characters
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Frank and the shop, the bell people, the makers' reps, a soft dystopia | heart and a world to wonder about (Cult of the Lamb's cute-dark) | partial (scenes, ads, reps) | M | A |
| Cutscenes with comic timing: holds, pauses, voices per character | jokes land through timing (Portal, Undertale) | timing pass done | – | A |
| Reactive lines on your record and your run (Hades-style) | every run says something new | partial (rivals) | M | B |
| Secrets most players never find (Major Tom's visits, hidden tables) | stories players tell each other (Animal Well) | partial | M | B |

## 8. Sharing and community
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| Build share codes (`PXB1-`) | swap builds with friends | done | – | A |
| Photo mode with tilt-shift and poses | screenshots on social media sell games (Tiny Glade) | done (F9; PNGs to ~/Pictures/Pixbots); poses new | S | A |
| "Save the last 10 seconds" replay (the deterministic sim re-simulates it) | clips for TikTok and YouTube (Content Warning, Peak) | new | M | B |
| Modding: tables, figures, scenes, events; Steam Workshop later | long life (No Man's Sky style updates) | tools done; Workshop new | L | C |
| Devlog and roadmap page; Discord; itch.io jam builds | community before launch | new | S | A |

## 9. Shipping on Steam
| Feature | Why it sells | Status | Effort | Pri |
|---|---|---|---|---|
| itch.io build: Windows and Linux zips, a page, a short trailer | find players fast (Buckshot Roulette went itch to Steam) | new | M | A |
| Steam page early (wishlists), capsule art, 30-60 s trailer of real play | wishlists decide launch visibility | new | M | B |
| A demo (the first league) for Steam Next Fest | the biggest free marketing beat | new | M | B |
| Steam Cloud saves, achievements, controller, Deck verified | expected on Steam | new | M | B |
| Crash reports and settings that stick; saves that migrate (savever.rs) | trust; good reviews | partial | S | A |
| Localisation (the game is text-light: UI strings to a table) | wider market | new | M | C |
| Fair price, no microtransactions, "every cosmetic earned" on the page | parents and reviewers notice (OsloMet) | decided | – | A |

## The next five steps, in order
1. Check the new look and feel on screen (screenshots once the user is free) and tune the numbers.
2. The AI learns the player (C2) with the War Room dossier: the game's signature.
3. A title screen worth a trailer shot, a photo mode, and the crate reveal.
4. An itch.io build with a page and a short trailer, then a devlog.
5. Steam page and a first-league demo for Next Fest.
