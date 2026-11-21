# The shop shelves: one bay per maker, with a stock level you can see

Status: **built 2026-11-21** (steps 1 to 4 of the plan below; the counter-scene miniature bays are not done) from your idea ("shelves for each vendor in the skybox, stock level varies semi-randomly, fully stocked after a rep visit, boxes with bots and parts, guide books by vendor"). Built behind `--shelves`; the default room is unchanged until you approve it.

"Skybox" is read as the shop room round the table (the walls and shelving you look out at from the table, and the shelves behind Frank in the counter scenes).

## What you see
The shelving along the shop walls is split into **one bay per maker** (seven now, eight if Heartwood is approved), in the wall-ad order: Farsight, Aegis, Shadow, Velocity, Keeneye, Prime, Gridwork. Each bay has:
- **A header sign** in the maker's logo colour and pattern (the same colour and pattern as the rep's tie and the wall ad), so the bays read from across the room.
- **Top shelf: display bots.** Two or three tiny bots built from a few boxes in the maker's look (Aegis a knight, Farsight a camo sniper with a big eye, Prime a yellow digger, ...), standing on the shelf as shop models.
- **Middle shelves: bot boxes.** Big flat boxes in the maker's colour with the logo pattern on the lid and a picture strip (a bot silhouette).
- **Lower shelves: part boxes and guide books.** Small tile boxes (hex on the lid, rarity pip colour) and rows of **guide books** (thin standing books: maker-coloured spine, a pattern stripe, the odd fat "strategy guide").

## Stock level
Each maker has a level from 0 (bare) to 1 (full). A slot on a shelf is filled when its fixed random number is below the level, so as the level rises the shelf fills in gradually and the same boxes always appear in the same places (no flicker).
- **Drift:** between visits the level wanders semi-randomly, smoothly over waves, within 0.15 to 0.9 (a pure function of the run seed, the maker and the wave, so a save and a replay agree).
- **A rep visit sets that maker to 1.0** (fully stocked) and it decays back to its wander over about 12 waves.
- **Sold out / not stocked:** the story can force a maker to 0. An empty bay keeps its sign, its price tags and a dust-pale rectangle where the boxes were.

## The payoff in the story
The reps read the shelf. At a visit the stock state picks the scene (`config/cutscenes/`):
- **Full or healthy:** the friendly rep (gift box, smooth manner).
- **Low (under 0.25) or bare from the start:** `rep_menace_not_stocked.json` ("Where's Aegis?").
- **Sold out after being well stocked:** `rep_menace_sold_out.json` ("you didn't buy enough").
After any visit the bay is full: you watch the shelf empty, the rep arrive, and the shelf refill (Frank's "put a little extra on the shelf" line).

## Build plan
1. `pixbots_build::stock` (pure, tested): level(maker, wave, seed, last visit), `StockState` (Full, Fine, Low, SoldOut), `slot_filled`, determinism and bounds tests.
2. `pixbots_app::shelves`: the bay builder (sign, display bots, bot boxes, part boxes, guide books), tests (box budget per bay, colours per maker, filled slots rise with level, nothing outside the bay).
3. `scenery::build_room_stocked`: the wall shelving replaced by seven bays when `--shelves`; the renderer rebuilds the room mesh when the stock key changes (a wave change or a visit).
4. Rep visits set the level to 1.0 and choose the scene by state; `--stock farsight=0.2,aegis=1,...` and `--stock-wave N` to look at it.
5. The cutscene counter stage (the shelves behind Frank) gets the same bays in miniature.
6. Review sheet: one bay at 0, 0.25, 0.5, 0.75 and 1.0, then all seven at once.

Budget: the room is one static mesh; a bay is about 250 boxes at full stock, seven bays under 2000 (the wall's random boxes today are of the same order), so the frame time stays inside the room gate.

## What is built
- `pixbots_build::stock` (7 tests): `Stock` (seed, visits, forced levels), `level`, `wander`, `visit`, `state`, `rep_scene`, `deliver_rep`, `force_from`, `slot_hash`, `slot_filled`, and `rep_for_beat` (wave 90 is Aegis's rep, wave 120 Prime's).
- `pixbots_app::shelves` (5 tests): `build_bay` and the seven display bots; a full bay is about 580 boxes, a bare one about 80 (sign, planks, price tags, dust patches).
- `scenery::build_room_stocked`: the back wall (four bays: Farsight, Aegis, Shadow, Velocity) and the left wall (three: Keeneye, Prime, Gridwork) get bays; the right and front walls keep their random shelving.
- Flags: `--shelves` (with `--room shop`), `--stock farsight=0.2,aegis=1,3=0` (forces levels, implies `--shelves`), `--stock-wave N` (look at another wave).
- With `--shelves` and `--story`, a rep beat (waves 90 and 120) asks the stock: a healthy bay gets the friendly sticky note, a low bay `rep_menace_not_stocked.json`, a bare one `rep_menace_sold_out.json`; either way the visit fills the bay.
- Cost: shop-room p95 9.01 ms without the bays, 9.24 ms with every bay full (HD 4000, 12 enemies firing).
- Review pictures: `review/shop/shelves_full.png`, `shelves_mixed.png`, `stock_levels.png`.

## Not built yet
- The miniature bays behind Frank in the counter scenes; the guide books and boxes are not clickable or collectible; the stock and the visits are not saved (they restart with each run); the left wall's bays cannot yet be seen from the default camera without leaving the table; the wall ads on the two bay walls are replaced by the bay signs.
