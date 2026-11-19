# Pixbots-3D: effects aesthetics (projectiles, jammers, shields, status, impacts)

(Supersedes the earlier whole-project plan in this file; that plan lives on in `~/pixbots/Pixbots-3D/docs/PLAN.md` and `~/pixbots/PIXBOTS-3D-PLAN.md`.)

## Context
The 3D game is now playable (wave loop, cube destruction, enemy AI) but every effect is a placeholder: yellow unlit tracers, orange flash cubes,
orange sparks. Pixbots-G has a rich, element-driven effect set (inventory below). This plan defines how effects should look and how they are built so
they are readable, on-theme (tabletop game shop, restomod, fluorescent light), cheap enough for the HD 4000, and ready for the systems still to come
(real elements, shields, jammers, heat, radiation).

User decisions this session:
- **Look:** hybrid. Bright emissive cores wrapped in chunky translucent low-poly shells (crystal shards, flame tongues, bomb casings).
- **Mixed shots:** the dominant element sets the shape and colour; each secondary element adds an orbiting mote or trail in its own colour (as G).
- **Jammers:** all four cues: a visible field, HUD interference, drained projectile colours while jammed, and a screen-space distortion near the jammer.
- Earlier notes that this plan must honour: zero kickback; vortex = gravitational distortion that spirals as it travels; kinetic = real bullets;
  radiation = tiny bombs leaving tiny mushroom clouds, subject to other synergies' rules; shield bubbles flare by the energy fed in and by the colour of
  the projectile that strikes; thermal exhaust fire trails; fluorescent lighting; weapon behaves consistently (energy scales magnitude only).

## Step 0 (bug, do first): zoom lens magnifies by less than 1x
`Renderer::draw` renders the zoom lens with a fixed `INSET_FOV = 16` while the lens window was shrunk to ~0.075-0.11 of screen width, so the lens shows
fewer pixels per degree than the main view (about 0.65x at full size): "sometimes it zooms out". Fix: derive the lens FOV from a target magnification M
(default 4x) relative to the main view and the lens size: `lens_vfov = 2*atan(tan(MAIN_FOV/2) * (ih / screen_h) / M)`. Add a unit test that the
effective magnification (lens px per degree / main px per degree) equals M for several lens sizes. Files: `crates/pixbots_app/src/renderer.rs`
(INSET_FOV, the lens block in `draw`), test in the same file.

## G's effect inventory (what to carry over), summarised
- **Projectile colours (EnergyPacket):** RAW white, FIRE (1,.4,0), ICE (0,.8,1), LIGHTNING (1,1,0), VORTEX (.6,0,1), POISON (0,1,.2), EXPLOSION (1,.2,.2),
  KINETIC (.7,.7,.8), PIERCE (.9,.9,1), VAMPIRIC (.8,0,.3); Mythic teal (.2,.9,.9). Dominant non-RAW element sets colour (x1.5, +30% by sqrt power).
  Shapes: sphere, wedge/flame, jagged crystal, zig-zag bolt, diamond+spiral+3 orbs, teardrop, spiky star, dart, needle, blood drop.
  Scale = 1 + 0.5 ln(1 + power/200), capped. Secondary: poison = toxic trail, pierce = white core, 2+ elements = helix orbiters in each colour.
  Saturation LOD past ~90 live shots; ornament throttling 1-in-N; consolidation tiers at 90/150/240/350/500.
- **Jammers (JammerField.gd):** irregular 16-point boundary that wobbles, lags, stretches along movement, bulges toward the last jammed contact; the same polygon
  is the gameplay region; radius = base x stacking x power (saturating, 3 s half-life); blue-tinted swirl distortion shader on a screen-texture quad,
  compiled once and shared; synergy-jam pulse ring (purple); jam mutes a chosen element by 90%; minimap static-swirl hides entity counts; enemies inside
  a hostile field become invisible to the player. No audio, no HUD vignette in G. Jammer bot looks: satellite dish (Warden), ring of spikes + dark red
  (Piercing), amber 3-layer ring (anti-missile), teal (support).
- **Cloak/shield/heal:** cloak = fade + screen-texture shimmer bubble (sine ripple, cool tint); pulse rings (heal green, shield blue, jam purple); no persistent shield bubble.
- **Status auras (additive soft quads, analytic motion, global cap 28):** burning embers, poison bubbles, frozen blue shift + crystals, paralyzed jolts. Eight other statuses have no visual.
- **Others:** death explosion (shockwave + debris + fireball + crater, LOD by concurrency), smoke cloud, scorch decals (192 ring buffer), fire trail (heat ramp
  white->orange->red->smoke), lightning chain (3-layer jagged line), telegraph rings, biome weather, puddles, mines, hitstop on kills (target-side only for us),
  floating text with per-window budget, FxTier safe mode.

## Style guide (the rules every effect follows)
1. **Core + shell.** Every projectile and big effect is an unlit emissive core (small, very bright) plus a translucent low-poly shell (larger, additive, lower
   alpha) with a distinct silhouette per element. No effect is a flat sprite. Shapes are chunky and faceted to match the cube bots.
2. **Colour is the primary identifier, shape the second** (colour-blind safe; each element also differs in silhouette and motion).
3. **Light, not shadow:** under fluorescent light effects read as bright additive over a bright floor, so every effect needs a dark-ish rim or a saturated hue
   to stay visible (tune against the table floor, not black).
4. **Power scaling:** size grows with log(power) (G's formula, capped), brightness grows with sqrt(power); a capped shot gains a power ring. Mythic = teal glow disc.
5. **Zero kickback:** feedback is on the target and HUD only; the shooter's body and camera never move on firing. Camera shake only for big hits you take (setting).
6. **Tabletop details:** impact debris is chunky cubes/flakes, scorch marks are painted-on dark patches on the mat, smoke is cotton-wool-like soft cubes.

## Per-element projectile spec (3D)
| Element | Core | Shell | Motion / trail | Impact |
|---|---|---|---|---|
| Kinetic | small hot-white slug | none; stretched tracer streak | straight, backtrail line; Gauss = longer streak | sparks + dust puff + cube chips |
| Fire | white-yellow core | flame tongue shell, flicker | fire trail (G's heat ramp), decelerates | flame burst, ember sparks, scorch |
| Ice | pale cyan core | jagged crystal shards (6-point) | slow, sparkle motes | shard shatter, frost ring |
| Lightning | white core | zig-zag bolt shell, re-rolled jag | instant-ish, hop arcs to nearby targets | arc flash, chain bolts (3-layer line) |
| Vortex | dark core | gravitational distortion sphere (screen-space lens) | motes spiral outward with growing helix radius as it travels | lens collapse + pull ripple |
| Poison | green core | teardrop | drip trail, bubbles | green splat, gas puff |
| Explosion | red-orange core | 8-point spiky star | short fuse trail | fireball + shockwave ring + debris |
| Pierce | white-blue needle | none | needle with long thin trail | pinprick flash, exit spark |
| Vampiric | crimson core | blood-drop shell | homing wobble, drip motes | red splash, drain motes back to shooter |
| Radiation | tiny bomb (casing + glowing fin) | hazard-green glow | arcing lob, ticking pulse | **tiny mushroom cloud**: stem + cap puff in sickly green/yellow, brief ground glow, lingering sparks |
| RAW | white sphere | soft halo | plain | white pop |
Mixed shots: dominant sets core + shell; each secondary adds an orbiting mote (max 3, colour-coded, radius by ratio) or its signature trail
(poison toxic trail, pierce white core). Saturation LOD: past ~90 live shots drop shells/orbiters on a rotating 1-in-N basis; consolidate past G's tiers.

## Shields, jammers and the other effects
- **Shield bubble:** low-poly dome/sphere around the bot (additive, fresnel-style rim from vertex normals; no sorting needed). Idle glow = power fed in, tinted by
  the feeding synergy mix. On hit: a ripple ring spreads over the bubble from the strike point in the projectile's colour, plus brightening; overload burst when it breaks (G's deflector burst). Shield strength is sim state fed by the hex Shield/ShieldGenerator sinks; the bubble absorbs damage before cubes are hit.
- **Jammer field (visible):** translucent irregular dome built from G's wobbling 16-point boundary (same polygon the sim uses for "inside"), drawn as rings/lat-long lines
  plus a faint fill; wobble, lag, movement stretch, power growth with the G formula; field colour by owner (blue friendly, red hostile) with pulses
  (rings expand from the jammer: purple for synergy-jam, amber anti-missile, red pierce-immunity aura). Jammer bot looks: dish / spike ring / amber ring.
- **Jammed player experience (all four cues):**
  1. HUD interference while inside: reticle jitter, radar static that hides enemy counts (G's minimap swirl), readout glitch on the gauge digits.
  2. Projectile colours drain: a jammed element's shots lose saturation/glow (mirror G's 90% mute as a ~90% desaturation + flatter core), so you can see which synergies are suppressed.
  3. Visible field (above) plus HUD tint on entry.
  4. Screen-space distortion: swirl/refraction pass sampling a copy of the scene colour, limited by scissor to a screen rect around the field's projection and to close range;
     one shared compiled shader; falls back to the HUD cues when the frame budget is tight (render-scale or off in FxTier safe mode).
  Enemies inside a hostile field are hidden from the player's view/radar (G's blind rule), shown as static.
- **Status auras:** reuse G's four (burn embers, poison bubbles, frozen crystals, paralysis jolts) as additive instanced quads/shards around cubes; add cheap cues for the
  eight unvisualised ones (rent = red cracks flicker, drenched = blue drip, vortexed = swirl, bleeding/scalded etc. as small tinted motes); global cap like G (28).
- **Impacts/damage:** cube chips and debris already exist; add per-element impact variants (table), scorch decals as painted patches (192 ring buffer), smoke clouds,
  puddles (fire/ice/poison/radiation ground glows), mines; death explosion = cube debris burst + shockwave ring + short fireball + crater/scorch (LOD by concurrency).
- **Lightning chain:** 3-layer jagged line (wide faint, narrow bright, white core), re-jagged every frame for 0.35 s.
- **Telegraph rings:** boss/ability rings drawn as thin flat rings on the mat.
- **Thermal layer (later):** exhaust vents emit trails; fire-fed exhausts leave fire trails; heat glow on hot cubes.
- **Weather/ambience (later):** dust motes, tabletop-appropriate (dust in the sun shaft), per-map-theme.
- **Feedback:** hitstop on kills only on the target side (no player hitch), HUD hit markers, floating damage digits via the seven-segment font with G's per-window budget.

## Technical design (reuse and extend what exists)
- **Pipeline:** sim emits events (shots, flashes, impacts, hits already in `Snapshot`); client `Effects` (`crates/pixbots_app/src/effects.rs`) turns them into cosmetic
  state; renderer draws it. Extend, do not fork.
- **Instanced effect renderer** (new `crates/pixbots_app/src/fx_renderer.rs`): one dynamic vertex buffer of per-instance data (position, orientation, scale, colour,
  kind, age) drawn with a few instanced calls; analytic motion in the vertex shader from age (no per-particle CPU state), like G's StatusAura. Passes in order:
  opaque scene -> additive effects (cores/shells, no sorting needed) -> distortion pass -> HUD.
- **Shells without sorting:** use additive blending for translucent shells so no depth sorting is required; backface culling on, depth write off.
- **Distortion pass (vortex, jammer, cloak):** copy the colour buffer once per frame (only if any distortion is active), draw the distorting meshes sampling it with a
  per-effect offset; scissored to the effect's screen rect; budgeted with timer queries (research: timer_query available on this GPU).
- **Bloom:** half-res downsample chain (research recommendation), used sparingly; toggled in FxTier.
- **Budgets (HD 4000):** effects add <= 4 ms p95 at wave 10 (12 enemies, ~300 shots); draw calls from effects <= 40; live instanced items <= 3000; shells/orbiters
  dropped by saturation LOD; every effect has a cap and an FxTier safe mode.
- **Sim hooks needed later (not part of this plan's first phases):** element/synergy vector incl. radiation in `pixbots3d_core`; jam fields as sim state (polygon, power,
  owner) with the "inside" test shared with the renderer; shield strength state; status flags per bot. The visual phases below only need events and read-only state.
- **Determinism:** all cosmetic randomness stays client-side and hash-seeded from event positions (as `effects.rs` does); never touches the sim RNG.

## Phases (each ends with a contact-sheet capture, tests, and a play-test card)
- **V0:** Step 0 lens fix; `fx_renderer` skeleton (instanced additive kind drawing the existing tracers/flashes/sparks through it); perf harness flags
  (`--fx-stress N` spawns N effects) and an effects budget in `perf/baseline.json`.
- **V1 projectiles:** kinetic (streak + slug), fire, ice, lightning, vortex (distortion), poison, explosion, pierce, vampiric as core+shell with the colour/size rules;
  mixed-shot orbiters; saturation LOD. (Uses a temporary test element mix per weapon until real packets drive it.)
- **V2 impacts and trails:** per-element impacts, scorch decals, smoke, puddles, fire trail, lightning chain, death explosion polish.
- **V3 shields and jammers:** shield bubble + ripple; jammer field dome, pulses, jammer bot looks; HUD interference; colour drain; distortion pass; enemies hidden inside fields.
- **V4 status and ambience:** status auras (+ cues for the unvisualised statuses), telegraph rings, weather, mines.
- **V5 radiation:** tiny-bomb projectile, mushroom-cloud impact, ground glow, mixing rules with other synergies once the synergy model exists.

## Critical files
- `crates/pixbots_app/src/renderer.rs` (lens fix, effect draw ordering, distortion pass), `effects.rs` (event -> effect state), new `fx_renderer.rs`,
  `hud.rs` (jam interference, hit markers, digits for damage), `crates/pixbots_sim/src/{world,projectile,game}.rs` (jam fields, shield state, element tags on shots later),
  `crates/pixbots3d_core` (element enum incl. radiation, jam field polygon), `docs/DESIGN_ARMATURES_MODULES.md` (record decisions), `tools/` (fx stress bench).
- Reuse: G's colours/shapes (`scripts/core/EnergyPacket.gd:322-334`, `entities/Projectile.gd:629-1120`), JammerField rules (`visuals/JammerField.gd`),
  StatusAura technique (`visuals/StatusAura.gd`), DeathExplosion LOD (`visuals/DeathExplosion.gd`), our existing `Effects`, `--burst` capture and `perf_gate.py`.

## Verification
- Unit tests: lens magnification equals M for several sizes; jam field polygon/inside test and growth curve match G's formula; saturation LOD thresholds; colour drain
  factor; effect caps never exceeded; effects deterministic given the same events.
- Visual: `--burst` contact sheets per element (alone and mixed), impacts, shield ripple, jammer field from several camera angles (via `--free`), before/after for LOD.
- Perf: `--fx-stress` and a wave-10 bench keep effects <= 4 ms p95 and the full `tools/check.sh` green; soak 30 min.
- Play-test cards after V1, V3 and V5 (the user judges readability and feel).

## Open questions for the user (can be settled during the phases)
- Exact feel of the vortex distortion (how strong the lens, how far the motes spiral) and whether the jammer distortion should also tint (G tints blue).
- Whether hostile jammer fields should hide enemies from the radar only, or fully from the view (G hides them entirely).
- Whether sound is part of the effect pass (jam static, shield hum, per-element shot/impact sounds): recommend yes, as its own phase right after V1.
