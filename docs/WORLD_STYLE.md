# World style guide: the suits, the shop, the window

Short version: everyone is in a rectangular protective suit (a diving bell), they keep it on indoors, and the built world is made for it. Robots have arms. People do not show any.

## Figures (3D)
- **Frank (done):** blue bell, wide window, two eyes behind the glass, side clamps, roof lamp, back hose, name plate, constant hum, hop and squash when talking. About a dozen boxes. `build_figure` in `crates/pixbots_app/src/scenery.rs`.
- **Everyone is a bell.** Civilians and regulars differ by colour and a few add-ons (stripe, tag, antenna), not by body plan. Kids are smaller bells with larger windows.
- **The Quiet Detail:** taller, dark charcoal, narrow visor slit instead of a window, a tie plate on the chest (the only decoration), no lamp, no hum. They do not hop. They are very still.
- **Silhouette rules:** a bell is a box; the window shape is the character. Round window: friendly. Wide visor: official. Cracked glass: old. No arms visible, ever. No hands, no pointing, no waving.

- **Major Tom (cat):** an orange cat in a tiny spacesuit with a round fishbowl helmet. Not a bell: the suit is a deliberate oddity. See `docs/DIFFICULTY_AND_CAT.md`.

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


## The makers' reps (built 2026-11-21): men in black, coded like trainer classes
Each maker sends a rep: the Quiet Detail's body (a tall charcoal bell, a visor slit, a chest plate, no arms, no hum, no hop) coded to the maker the way a Pokemon trainer class or a Yu-Gi-Oh duelist is coded to a type. Three rules: **a headgear silhouette readable in black and white; a three-colour scheme (the maker's wall-ad colour, a second colour, and an accessory colour that goes on the shoes, belt, tie plate and pins); a visor that matches.** With no hands, the props float or hang (a familiar orb, dice, rune shards, a radar dish).

| Maker | Class | Silhouette tell | Colours (maker / second / accessory) | Props |
|---|---|---|---|---|
| Farsight Optics | Spotter | a monocle lens ring, a red head fin | cyan / white / red | a long scope tube on the back, concentric rings on the chest, a red bar tie plate |
| Aegis Dynamics | Operator | a low olive helmet with rails and a night-vision mount, shoulder plates | steel blue / olive / hazard amber | plate carrier with hex plates and pouches, hazard stencil on the belt, radio antenna |
| Shadow Systems | Warlock | a tall pointed violet hat | violet / moss / bone | a black-green cloak with violet and moss stripes, rune eyes instead of a slit, a floating orb with a bone ring, a rune tie plate |
| Velocity Works | Marshal | a wide-brim hat with an orange band | orange / leather tan / silver | bolo tie, star badge, fringe, spurs |
| Keeneye Sensing | Croupier | a stepped deco hat with a radar dish | green / brass / ivory (a die) | brass stepped shoulders, a die for a tie pin, a green dot array, dice floating at the sides |
| Prime Circuits | Foreman | a gold hard hat with a lamp, goggles pushed up | gold / charcoal / reflective white | hi-vis vest with reflective stripes, hazard belt, tool belt, rivets, circuit traces |
| Gridwork Distribution | Conductor | a gold crest with a cyan gem | red / white / gold, cyan rune glow | rune lines down the suit, a white and red cape, three orbiting shards |

Brand numbers are `scenery::BRANDS`, so a rep's colour is the colour of that maker's advert on the shop wall. Code: `crates/pixbots_app/src/reps.rs` (`build_rep`, `style`, `parse`; 6 tests: seven distinct classes, clean cheap meshes on the floor, at least 30 percent black by surface, a glowing visor, each carries its own maker's colour, no two share two of three colours, no two share a silhouette). In a cutscene give an actor `"figure": "rep:aegis"` (a name or 0 to 6); reps do not hum or hop. Look at them: `config/cutscenes/reps_lineup.json` (behind the counter), or one at a time on a plain stage with `target/release/pixbots --lineup 1 --orbit 0.35 --shot out.ppm` (0 Frank, 1 to 7 the reps in wall-ad order, 8 Major Tom, 9 Tom provoked). Sheet of every character so far: `review/characters/character_sheet.png`. Not done: the reps are not in any story beat yet (the plan is waves 90 and 120 per `STORY_BIBLE.md`), and they have no lines.
