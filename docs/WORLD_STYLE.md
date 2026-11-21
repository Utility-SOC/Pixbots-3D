# World style guide: the suits, the shop, the window

Short version: everyone is in a rectangular protective suit (a diving bell), they keep it on indoors, and the built world is made for it. Robots have arms. People do not show any.

## Figures (3D)
- **Frank (done):** blue bell, wide window, two eyes behind the glass, side clamps, roof lamp, back hose, name plate, constant hum, hop and squash when talking. About a dozen boxes. `build_figure` in `crates/pixbots_app/src/scenery.rs`.
- **Everyone is a bell.** Civilians and regulars differ by colour and a few add-ons (stripe, tag, antenna), not by body plan. Kids are smaller bells with larger windows.
- **The Quiet Detail:** taller, dark charcoal, narrow visor slit instead of a window, a tie plate on the chest (the only decoration), no lamp, no hum. They do not hop. They are very still.
- **Silhouette rules:** a bell is a box; the window shape is the character. Round window: friendly. Wide visor: official. Cracked glass: old. No arms visible, ever. No hands, no pointing, no waving.

- **Major Tom (cat):** a cream **Siamese** (dark seal-brown face mask, ears, paws and tail; blue eyes) in a tiny spacesuit with a round fishbowl helmet. Not a bell: the suit is a deliberate oddity. See `docs/DIFFICULTY_AND_CAT.md`.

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
- **Table wall:** a game-box board wall (34 m, about three bots tall, cardboard colour with the seven makers' colours printed along the top) runs round every table edge, open only across a seam where two tables join. Bots cannot leave the table by any means (the map clamp holds them, so no jump clears it) and shots below the wall's height stop at it. Above it the player sees over to the room.
- **Camera:** below the wall's top the camera is held on the table, so it never ends up inside the wall.
- **Floor:** industrial carpet tiles (seams every 120 m, alternating tones) with a linoleum walkway all round the walls: the shop has several game rooms with hard-wearing floors.
- **Ads:** each of the seven makers has a lit wall ad (block letter, pattern and name band): four on the back wall, three on the left wall (`scenery::BRANDS`, colours and patterns from G's `BrandRegistry`).


## The makers' reps (built 2026-11-21, reworked the same day): friendly salespeople
**Design rule (yours): agents are understated, bots are dramatic.** The drama in a maker's look lives on the bots (body kits, below); a rep is a polite, tidy salesperson. The first version was black bells with a visor slit and big hats and read as mobsters, which was wrong: in this world's grammar a narrow slit is the Quiet Detail's menace and a wide window is friendly. So a rep is now: **a suit in a deep shade of the maker's colour (never black), a wide window with two eyes and a smile in a frame of the maker's colour, a name tag with the maker's letter, a sample case at the feet** (no arms: they carry a case, not a handshake), and **one small, tidy piece of headgear plus a tie pin** that code the maker the way a trainer class codes a type. Slightly taller than Frank (about 50 against 42), no hum, no hop.

| Maker | Class | Headgear | Colours (maker / second / accessory) | Tie pin |
|---|---|---|---|---|
| Farsight Optics | Spotter | a white visor cap with a lens badge and a small red fin | cyan / white / red | a red lens |
| Aegis Dynamics | Knight-errant | a steel skullcap with a gold rim and a small gold plume (the bots wear the full armour) | steel blue / silver / gold | a gold shield |
| Shadow Systems | Warlock | a short pointed violet cap with a bone band | violet / moss / bone | a rune square |
| Velocity Works | Marshal | a modest-brim tan hat with an orange band | orange / leather tan / silver | a silver bolo |
| Keeneye Sensing | Croupier | a brass-rimmed pillbox cap with a green gem | green / brass / ivory | a die |
| Prime Circuits | Foreman | a low yellow hard hat with a small lamp | gold / charcoal / reflective white | a reflective bar |
| Gridwork Distribution | Conductor | a red cap with a small pale-cyan crystal crest | red / white / pale rune cyan | a pale-cyan pin (and a rune line at the belt) |

Brand numbers are `scenery::BRANDS`, so a rep's colour is the colour of that maker's advert on the shop wall. Code: `crates/pixbots_app/src/reps.rs` (`build_rep`, `style`, `parse`). Tests: seven distinct classes; clean cheap meshes standing on the floor and between 46 and 58 tall; the friendliness test (the suit is not near-black and at least 30 percent of the surface, under 12 percent near-black overall, a window wider than 13 with at least seven eye and smile boxes, a name tag with the letter, a case in the maker's colour); each carries its own maker's colour as the most present; no two share two of three colours; the headgear silhouettes differ. In a cutscene give an actor `"figure": "rep:aegis"` (a name or 0 to 6). Look: `pixbots --lineup 1` (0 Frank, 1 to 7 the reps, 8 Major Tom, 9 provoked, `all` for everyone in a row on a plain stage with no counter): `review/characters/group_no_counter.png`; the sheet of every character: `review/characters/character_sheet.png`. Not done: the reps are in no story beat yet (planned for waves 90 and 120) and have no lines.

## Body kits are where the drama goes
A body kit very much restyles a bot: silhouette, armour, headgear, colours. The kits are `pixbots_build::shapes` (hex content never changes; a kit only adds or trims free armour). **Aegis Dynamics now has its kit, `--shape aegis` ("Aegis Knight")**: heroic storybook knight armour in the spirit of the old Knights of Justice cartoon (an inspiration, not a copy): layered gold-trimmed pauldrons (a cap, a flange, a second tier and a rim), a closed helm with a gold crest and a plume that curls up at the back, a heater shield on the left arm (accent rim and boss), long royal-blue legs, silver-blue armour, gold trim. Picture: `review/shapes/aegis_knight.png`. New style knobs for the other makers' kits: `Style::pauldron` level 3, `Style::shield`, `HeadKind::Helm`. The other six makers' kits are the next ones to build (the CORPS table has their looks), each as dramatic as this one.
