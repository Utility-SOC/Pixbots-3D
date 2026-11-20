# Review package (updated as work proceeds)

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

Scale: 1 table-mm = 0.4 game metres, so the ceiling is 720 m up and a 300 mm game box is 120 m long. At that scale the shelves loom over the mech, which is the point of R3.

Frame times on the HD 4000 (p95, 6 s run, 1 enemy): mat/none 4.3 ms, city/shop 5.4 ms, dust/rails 5.8 ms, gothic/corner 5.6 ms. Budget is 33 ms.

## Known rough edges (for you to react to)
- The city blocks are 150 m while buildings are 10 m wide, so it reads more "toy town" than "downtown". A denser building lattice would change the sim's pillars, so I left it.
- Posters and shelving are simple boxes and panels. Real poster art and a shop sign with text need the stroke font's lowercase work (stage 5).
- Dungeon and gothic have no walls or ceilings of their own (the room is separate). A "dungeon box" room could be an R4.

See also: `docs/DREAM_GAME.md` (complaints turned into design ideas), `docs/WISHLIST.md` (the queue).
