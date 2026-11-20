# Review package (updated as work proceeds)

## Start here (about 10 minutes)
1. `cargo build --release`, then try: `target/release/pixbots --map l --theme felt --room shop --shape knight --look studs --frank a --intro`
   (Enter starts a wave; Tab opens the garage, where the plates unroll; Y asks Frank for a tip; Esc quits.)
2. Look at the contact sheets below, then reply with your picks: **T** (terrain), **R** (room), **S** (shape), **L** (look), **F** (Frank's voice), and anything to change or drop.
3. `docs/WISHLIST.md` is the queue for what comes next; `docs/DREAM_GAME.md` is the player-complaint research turned into design ideas; `review/BLOCKERS.md` lists what I did not do and why.

| Decision | Options | Your pick |
|---|---|---|
| Terrain | T1 mat, T2 felt, T3 dungeon, T4 gothic, T5 scifi, T6 city, T7 dust | |
| Room | R0 void, R1 shop, R2 rails, R3 corner, R4 skyline, R5 farm, R6 crypt | |
| Shape | S0 standard, S1 knight, S2 grunt, S3 hulk, S4 titan, S5 skirmisher, S6 brawler, S7 nova | |
| Look | L0 plain, L1 studs, L2 pins, L3 clay | |
| Frank | F-A mentor, F-B league-night host | |
| Name | keep "Voxelbots"? | |
| UI | egui editor or the stroke-font widgets? | |

Pick by ID in your reply, e.g. "T4, R2, L1, F-A". Nothing below is the default yet; the game still starts on the plain mat in the void.
Try any of it live: `target/release/pixbots --wave --theme dust --room rails` (themes `mat felt dungeon gothic scifi city dust`, rooms `none shop rails corner`; add `--map l` for the L).

## Terrain themes (stage 2) - `review/terrain/*_none.png`, three views each
| ID | Flag | What it is | Notes |
|---|---|---|---|
| T1 | `--theme mat` | The neoprene mat with a 20 m grid (what the game has always looked like) | Default |
| T2 | `--theme felt` | Green felt, painted roads with dashed centre lines, pine trees and cottages as the pillars | Friendliest; reads as a toy train layout |
| T3 | `--theme dungeon` | Flagstones with mortar, stone columns (some broken, some with torches) | Dim grey fog |
| T4 | `--theme gothic` | Marble checker with gold inlay, spired towers with lit lancet windows | Strong chessboard look; the checker is loud |
| T5 | `--theme scifi` | Dark deck plating with glowing cyan seams and lit panels, pylons with glowing rings | Navy sky |
| T6 | `--theme city` | Asphalt road grid with pavements and skyscrapers (lit windows) | Blocks are big relative to the buildings; the pillar lattice is fixed by the sim |
| T7 | `--theme dust` | FightShovel 1920 dust bowl: sand drifts, furrowed fields, barns, silos, farmhouses, dead trees, water towers | Sandy fog |

Every theme also scatters dice, token stacks and pencils as scale cues (not obstacles). Pillars keep their footprint and height; only the look changes (a test checks this).

## Rooms (stage 2) - `review/room/*.png`
| ID | Flag | What it is |
|---|---|---|
| R0 | `--room none` | The pale void (default) |
| R1 | `--room shop` | Table in the middle of the shop: walls with the blue band, shelving of saturated game boxes, posters, a drop ceiling with fluorescent troffers, the table's legs above a wood floor (see `felt_shop.png`, `mat_shop.png`) |
| R2 | `--room rails` | R1 plus a red cardboard game-board wall round the table edge (see `felt_rails.png`, `dust_rails.png`) |
| R3 | `--room corner` | The table pushed into a corner; two walls and their shelving rise right at its edge (see `felt_corner.png`) |
| R4 | `--room skyline` | A ring of towers with lit windows on an asphalt plain, bright sky (pairs with T6 city: `city_skyline.png`) |
| R5 | `--room farm` | Barns, silos, windmills and trees on a wheat plain under a warm hazy sky (pairs with T7 dust: `dust_farm.png`) |
| R6 | `--room crypt` | Dark stone piers with torches under a vault (pairs with T3 dungeon: `dungeon_crypt.png`) |

Scale: 1 table-mm = 0.4 game metres, so the ceiling is 720 m up and a 300 mm game box is 120 m long. At that scale the shelves loom over the mech, which is the point of R3.

Frame times on the HD 4000 (p95, 6 s run, 1 enemy): mat/none 4.3 ms, city/shop 5.4 ms, dust/rails 5.8 ms, gothic/corner 5.6 ms. Budget is 33 ms.

## Known rough edges (for you to react to)
- The city blocks are 150 m while buildings are 10 m wide, so it reads more "toy town" than "downtown". A denser building lattice would change the sim's pillars, so I left it.
- Posters and shelving are simple boxes and panels. Real poster art and a shop sign with text need the stroke font's lowercase work (stage 5).
- Dungeon and gothic have no walls or ceilings of their own (the room is separate). A "dungeon box" room could be an R4.

## Garage roll (stage 3) - `review/garage/`
`roll_default_build.png` shows the plates rolling up into the mech at six points (u = 0.25 to 1); `unrolled_auto_vs_myth80.png` shows the flat layout for the small and the huge stock build. Try it: `--garage --garage-u 0.5` holds a point; without `--garage-u`, Tab and Enter play the 1.6 s animation both ways.
Inspector: once the plates lie flat the mouse is a cursor over them (A and D swing the view round); the plate under it rises and brightens and a panel at the lower left says what it is (`inspector.png`: the torso's Left Arm Link, a router, common). `--garage-cursor X,Y` places the cursor for screenshots.
Choices to react to: plates are hexagonal prisms coloured by tile category; cubes hop 7 m and make one full tumble on the way; the roll goes centre hex first, outer hexes last; parts lie in rows (arms with the torso between, then legs, then head and backpack).

## Shapes and looks (stage 4) - `review/shapes/`
| ID | Flag | Notes |
|---|---|---|
| S0 | `--shape standard` | Today's grey frame |
| S1 | `--shape knight` | Tall white hero, blue legs, red V-fin |
| S2 | `--shape grunt` | Stocky green with a big shoulder block |
| S3 | `--shape hulk` | Hunched orange heavy (cannot be toppled by one hit) |
| S4 | `--shape titan` | Towering dark red, block head |
| S5 | `--shape skirmisher` | Lean yellow and black, horns |
| S6 | `--shape brawler` | Squat olive, wide helm |
| S7 | `--shape nova` | Purple and teal, wide stance, crest |
Looks: L0 `--look plain`, L1 `studs`, L2 `pins`, L3 `clay`. Sheets: `shape_<id>.png` (three angles, studs), `looks_matrix_L0_L1_L2_L3.png` (knight, hulk, nova x the four looks). Details and open questions: `docs/VOXELBOTS.md`.

## Frank and the cinematic (stage 5) - `review/frank/`, `review/cutscene/`
| ID | What | Where |
|---|---|---|
| F-A | The mentor: warm, deadpan, small-business tired. Tips as craft advice | `review/frank/F-A.md` (14 lines, 3 scenes) |
| F-B | The league-night host: harried, affectionate, rulings and house rules | `review/frank/F-B.md` (14 lines, 3 scenes) |

Both first-garage-visit scenes play in the engine so you can judge voice and staging together:
`target/release/pixbots --cutscene config/cutscenes/frank_garage_a.json` (or `_b.json`). Click, Space or Enter advances a line (the first press finishes the typing), Esc skips, and it ends back in the garage. `review/cutscene/frank_garage_A_top_B_bottom.png` shows both. The stage is a voxel Frank behind a toy-brick shop counter with slatwall cards, shelving, a register, a dice tower, a ceiling of fluorescent panels, and the cat on the counter; slow push-in camera and named shots (`wide`, `two`, `close`, `low`) via an optional `{"cmd":"shot","name":"close"}` step.
The player also runs all 27 of G's own scene files without changes (a test parses every one and plays it to the end), so existing cutscenes can be staged in 3D by pointing at them. The diagnosis, the tip-engine design and the open questions are in `docs/FRANK.md`.
The tip engine runs too: `--frank a` (or `b`) loads `config/frank_lines_a.json` and Frank leaves sticky notes in the garage when the situation changes (first garage, wave cleared, you died, you lost your legs, your first nuke). Y asks for a tip, U is the "I know this" stamp that silences the last tip's topic for good. A line is never repeated in a session and a tag cools down for 25 s (`review/garage/frank_note.png`). It is pure and tested; the line files are the same fourteen samples as the review pages, to be swapped for the full banks after you pick a voice.
Rough edges: Frank is one figure with a colour swap; the lines are small caps because the stroke font has no true lowercase; no sound yet.

See also: `docs/DREAM_GAME.md` (complaints turned into design ideas), `docs/WISHLIST.md` (the queue).
