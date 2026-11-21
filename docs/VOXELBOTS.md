# Voxelbots: primary shapes and the Lego-like look

Working name for the 3D game's bots: **Voxelbots** (G's are "Pixbots"; the 3D version's cube-and-pixel bodies earn the new word). Not final. Say if you want it kept, changed or dropped.

## The idea
A build is a set of hex grids (torso, arms, legs, head, backpack). The mech you see is those grids folded into cubes. A **primary shape** (an archetype, like "knight" or "hulk") decides the *envelope* the folded cubes sit in: leg length, stance width, shoulder size, what crowns the head, and the colours. The hex content stays the build's own. Rules:

- Tiles are never removed or moved. A shape adds or trims only free armour (cells with no tile).
- Every shape keeps the invariants set by earlier play-tests, checked by tests on every stock build and every look: the mech is one solid piece; arms never touch legs; the stance is narrower than the shoulders; it is taller than wide (squat shapes have their own floor); and a spine hit can still topple it (except the hulk, deliberately).
- Shapes are **original archetypes inspired by the genre**, never copies of a particular design (per `DESIGN_ARMATURES_MODULES.md`). The names are plain words; the "nod" column says what each one tips its hat to.

## Where it lives
- `crates/pixbots_build/src/chassis.rs`: `Style` now carries the shape knobs (`stance`, `pauldron`, `head: HeadKind`, `palette`, `look`) next to the existing ones (`hip_rise`, `leg_stretch`, `torso_core`, `chest`, ...).
- `crates/pixbots_build/src/shapes.rs`: the shape table, `Chassis::shaped(id, look)`, the invariant tests.
- `crates/pixbots_build/src/mesh.rs`: `fold_layout` applies the knobs; the emitter dresses cubes by look and palette.
- Try one: `target/release/pixbots --shape knight --look pins --garage` (shapes below, looks `plain pins clay`). Enemies still use the standard frame so they read differently from you.

## The seven shapes (plus `standard`)
| ID | Nod | Silhouette | Colours | Notes |
|---|---|---|---|---|
| knight | tall white hero mech with a V-fin | longest legs, clean chest, shoulder caps, V-fin crest | white, blue legs, red trim | aspect >= 1.4 |
| grunt | one-eyed mass-production soldier | stocky, big shoulder block, domed helm | green, dark legs, pink trim | |
| hulk | hunched heavy | thick torso, wide stance, big shoulders, blocky helm | orange, brown legs, yellow trim | **no single-hit topple**: its torso joins the hips across too many cubes. Sturdy by design. |
| titan | towering assault mech | tallest legs, broad block head | dark red, charcoal legs, bone trim | aspect >= 1.4 |
| skirmisher | light, lean scout-hunter | slim torso, long legs, two horns | yellow, black legs, white trim | the leanest; fewest cubes |
| brawler | squat close-range bruiser | low, short legs, wide helm | olive, tan legs, orange trim | wider than tall allowed |
| nova | wide-hipped command mech | wide stance, flared shoulders, crest | purple, teal legs, gold trim | |

Sizes on the five demo enemy builds and `full_auto` (cubes): standard 181-311, knight 197-331, hulk 237-377, skirmisher 129-254. Heavier shapes carry more cubes, so they weigh more and the existing mobility rule (`pixbots3d_core::mobility`) makes them slower. That is a free trade-off: shape has a gameplay cost.

## The looks (variants for you to choose: L0-L3)
| ID | Look | What it is |
|---|---|---|
| L0 | plain | The original: random greebles on exposed faces |
| L1 | (removed) | Studs were dropped on request: toy-brick feel is general guidance, not literal studs |
| L2 | pins | Smooth plates with pin-hole sockets on some exposed sides (Technic-ish) |
| L3 | clay | Wide seams, no detail, matte chunk |

"Lego-like without being explicitly Lego": blocky bricks and primary colours are general guidance only (no literal studs); there is no brand palette matching and no minifigure copy.

## How the hex grids are guided by practical shapes
Today the hex shapes come from G's generator (`valid_hexes` per slot: torsos 18-28 hexes at low rarity, limbs 10-18 as 2-3 row strips, heads 3-10, packs 9-15; `full_myth80` goes to 100-hex torsos and 72-hex limbs). The fold maps whatever shape arrives onto cubes, so every build already folds. What a shape does not yet do is *ask* for hexes that fold well into it. The plan, in order:
1. **Done:** envelope layer (this document); any build can wear any shape.
2. **Next (needs your call):** per-shape recommended grid footprints written as JSON in this repo (`config/shapes/<id>.json`), e.g. a knight's legs as 2x4 strips, a hulk's torso as a 5-wide dense block. The 3D garage would offer them as starting grids. G is not touched.
3. **Later (G change, on a branch, on your go):** feed those footprints back into G's `ProceduralShapeGen` role variants so both games grow compatible grids.

## Open questions for you
1. Keep the name "Voxelbots"?
2. Which looks to keep (L1 is my pick: it reads best at distance)?
3. Which shapes to keep, and should shape be a per-part garage choice or a whole-bot choice? (Now: whole-bot.)
4. Should enemy roles each get a shape (sniper = skirmisher, brawler = brawler, ...)? The role chassis table in the plan is the same idea.
5. Heads are the weakest part: ornaments only. A proper helmet per shape (a mono-eye visor, a skull face) needs a few more cells and a face emitter.


## Aegis Knight (2026-11-21)
`--shape aegis`: the first maker body kit. Pauldron level 3 (a second tier and a rim), a heater shield on the left arm (`Style::shield`), a closed helm with a crest and a curling plume (`HeadKind::Helm`), long legs, silver-blue, royal blue and gold. It keeps every invariant test (one solid piece, arms clear of the legs, topple by a single hit) on all six stock builds. Picture: `review/shapes/aegis_knight.png`.
