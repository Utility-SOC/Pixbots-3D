# World style guide: the suits, the shop, the window

Short version: everyone is in a rectangular protective suit (a diving bell), they keep it on indoors, and the built world is made for it. Robots have arms. People do not show any.

## Figures (3D)
- **Frank (done):** blue bell, wide window, two eyes behind the glass, side clamps, roof lamp, back hose, name plate, constant hum, hop and squash when talking. About a dozen boxes. `build_figure` in `crates/pixbots_app/src/scenery.rs`.
- **Everyone is a bell.** Civilians and regulars differ by colour and a few add-ons (stripe, tag, antenna), not by body plan. Kids are smaller bells with larger windows.
- **The Quiet Detail:** taller, dark charcoal, narrow visor slit instead of a window, a tie plate on the chest (the only decoration), no lamp, no hum. They do not hop. They are very still.
- **Silhouette rules:** a bell is a box; the window shape is the character. Round window: friendly. Wide visor: official. Cracked glass: old. No arms visible, ever. No hands, no pointing, no waving.

- **Major Tom (cat):** a cream **Siamese** (dark seal-brown face mask, ears, paws and tail; blue eyes) in a tiny spacesuit with a round fishbowl helmet. Happy he is round and tall with a swaying tail; provoked he crouches with his ears back and his tail twitching, and he can pounce (`DIFFICULTY_AND_CAT.md`). Not a bell: the suit is a deliberate oddity. See `docs/DIFFICULTY_AND_CAT.md`.

## The shop (arms-free affordances)
Door foot pedal; trays and a conveyor ledge instead of handing things; tongs on stands; paint pots with long lids on a rack; a pneumatic tube for orders; stools with a back rest, not arm rests; a jar of "Fresh Air Mints" (cartridges); a poster: STAY INSIDE, STAY CHEERFUL.

## The window and sky, by act (wave ranges; `config/story/beats.json`)
1. 1-25: pale blue-grey, light haze.
2. 26-50: yellow-brown smog creeping up the glass.
3. 51-75: orange, drone shadows.
4. 76-100: red-brown with neon smear and a flicker.
5. 101-125: dark teal glow, shutters half down.
6. 126-150: shuttered; only the league banner is lit; a billboard "sky" at 140.
The arena sky (the table room) stays friendly; only the shop window carries the world.

## Palette rules
Sky and haze colours come from the beats file, so the art can be retuned without code. Keep the shop warm and saturated against a cold, desaturating window: the shop is the safe colour.

## Tone guard
Nothing grim on screen. Kids never see harm. Collapse is a smudge, a sound or a line of text. A prop or a line carries one hint and no more.

## The shop room (3D, `--room shop`)
- **Table wall:** a game-box board wall (34 m, about three bots tall, cardboard colour with the eight makers' colours printed along the top) runs round every table edge, open only across a seam where two tables join. Bots cannot leave the table by any means (the map clamp holds them, so no jump clears it) and shots below the wall's height stop at it. Above it the player sees over to the room.
- **Camera:** below the wall's top the camera is held on the table, so it never ends up inside the wall.
- **Floor:** industrial carpet tiles (seams every 120 m, alternating tones) with a linoleum walkway all round the walls: the shop has several game rooms with hard-wearing floors.
- **Ads:** each of the eight makers has a lit wall ad (block letter, pattern and name band): four on the back wall, four on the left wall (`scenery::BRANDS`, colours and patterns from G's `BrandRegistry` for the first seven; Heartwood's is a leaf-green vine). With the vendors' bays on (the default in the shop room) the bay header signs stand in for the ads on those two walls, and the other two walls keep plain generic shelving (see `SHOP_SHELVES.md`).


## The makers' reps (built 2026-11-21, third pass): understated salespeople
**Design rules (yours): agents are understated and bots are dramatic; reps are friendly by default (a cold mood exists for the menace scenes, below); no hats; they never smile and no mouth is ever shown, only a pair of eyes; the tie matches the logo; embellishments (a pocket square, fun glasses, asymmetrical hair); only subtle nods to the maker's aesthetic.** The first version (black bells, a visor slit, big hats) read as mobsters; the second smiled; this one shows eyes only. Each rep is a tidy charcoal suited bell (with a faint tint of the maker's colour), a wide window with a pair of eyes, a sample case at the feet. **No letters or name tags anywhere on a rep** (the tie, glasses and hair say who they are). No arms, no hum, no hop, a little taller than Frank (about 50 against 42).

| Maker | Class | Tie (logo colour and pattern) | Glasses | Hair | Pocket square |
|---|---|---|---|---|---|
| Farsight | Spotter | cyan, concentric squares | big round optics with cyan lenses | long side-swept bob with a cyan streak | camo squares on red |
| Aegis | Knight-errant | steel blue, hex lattice | heavy gold square frames | neat blond, a side fringe | gold |
| Shadow | Warlock | violet, gold stripes | **sunglasses** | slicked deco waves with a violet streak | bone |
| Velocity | Marshal | orange, chevrons | a sleek wraparound visor | a swept spike swoosh with orange tips | silver |
| Keeneye | Croupier | green, dot array | brass aviators | a side-swept pompadour | ivory |
| Prime | Foreman | gold, circuit lines | clear safety glasses with yellow side shields | short tousled | reflective white |
| Gridwork | Conductor | red, cross-hatch | a glowing amber visor band (a holodeck visor) | sleek swept-back with one long bang | pale rune cyan |
| Heartwood | Warden | leaf green, a vine with paired leaves | thin round wire spectacles in bark brown, faintly green lenses | long silver, swept back, one braid on the right, a leaf pin, ear-tips just pointed | cream |

Brand numbers are `scenery::BRANDS`, so a rep's tie is the colour and pattern of that maker's advert on the shop wall. Code: `crates/pixbots_app/src/reps.rs`. Tests: eight distinct classes; clean cheap meshes between 44 and 56 tall; exactly two eye boxes (no smile, no mouth), a window over 13 wide, a charcoal suit that is not near-black, nothing rising 12 above the shoulders (no hats), a name tag, a case; a tie in the logo colour carrying a pattern in the second colour, seven different glasses with Shadow in sunglasses, a pocket square, hair swept off-centre; each carries its own maker's colour as the most present; no two share two of three colours; the hair silhouettes differ. In a cutscene give an actor `"figure": "rep:aegis"` (a name or 0 to 6). Look: `pixbots --lineup 1` (0 Frank, 1 to 7 the reps, 8 Major Tom, 9 provoked, `all`): `review/characters/group_no_counter.png`, `review/characters/character_sheet.png`. Not done: the reps are in no story beat yet (planned for waves 90 and 120) and have no lines.

## Body kits are where the drama goes
Kits are smooth, rounded, decorative shells (not voxels) that very much stylise a bot; one per maker is built: **`docs/BODYKITS.md`**, `pixbots --kit aegis|farsight|velocity|keeneye|prime|shadow|gridwork|heartwood`, pictures in `review/kits/`. The older voxel `--shape aegis` knight silhouette stays as an underlying shape (`VOXELBOTS.md`).

### Reps turn cold (2026-11-21)
Reps are cutthroat, though not dark and not a protection racket. If a rep's maker is **not on Frank's shelves** (Frank is not buying), or the stock **sold out** ("you didn't buy enough"), the rep turns **cold**: the same figure and costume, but the eyes go flat slits with no spark behind a slightly colder window (`reps::Mood::Cold`; scene figure `"rep:<maker>:cold"`). The menace is only politeness, patience and implication ("a shelf is a promise", "we keep a list of who sits where", "we'll be listening for the box"), never a weapon, a shout or anything violent on screen. It is **one of the darkest elements that clearly shows up in the cinematics**, and Frank's answer is always to quietly order more. Scenes: `config/cutscenes/rep_<maker>_not_stocked.json` (Aegis) and `rep_<maker>_sold_out.json` (Prime); the beats at waves 90 and 120 carry the same lines. Play one with `--cutscene config/cutscenes/rep_<maker>_sold_out.json`.

## The wall's LED ad boards (the soft reveal)
The table wall's scrolling boards carry the eight makers' names with slogans between them, like a stadium. The slogans are cheerful copy that is a little more wrong each act: act one "FEEL GOOD!", then "IF THERE ISN'T A SUN TODAY, YOU SHOULD PLAY!" (the user's line), bad air sold as good news, "OUTSIDE IS CLOSED FOR MAINTENANCE", "WE LOVE WATCHING YOU PLAY!", and at 140 "TODAY'S SKY IS SPONSORED. ENJOY IT!". Never grim, never explained; the newest two channels are on the boards at once (`config/story/beats.json` `wall_ads`). The board font has A-Z, 0-9, space and `. , ! - : '` only.
