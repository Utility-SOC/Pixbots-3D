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
