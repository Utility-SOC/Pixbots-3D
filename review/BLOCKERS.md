# Blockers, skipped items and things I would check first

Nothing was blocked by tooling. Everything below is either not attempted or deliberately left for a decision.

## Not attempted (and why)
- **Per-shape recommended hex footprints** (`config/shapes/*.json`, `docs/VOXELBOTS.md` step 2): needs your call on which shapes survive and whether shape is per part or per bot.
- **Real garage editing** (place, move, rotate, inventory, shop): blocked on the UI choice (egui or the stroke font). The egui dependency check passed (`docs/EGUI_SPIKE.md`).
- **Sound:** no audio exists in the engine; several ideas in `DREAM_GAME.md` wait on it.
- **Tracks:** a design note only (`docs/TRACKS.md`).
- **Arms' hit boxes while crawling:** only the legs' hit boxes follow their animation. Arms swing visually when the bot crawls but their hit cubes stay at rest.
- **A dungeon-style room** (walls and ceiling of stone for the dungeon and gothic themes): the shop is the only room.
- **Black Market banter and Frank's telemetry tips:** designed in `docs/FRANK.md`, not built.

## Things I would check first when you play
- **The garage roll**: the timing (1.6 s), the hop height and whether the plate colours read. Tab in and out.
- **Collisions**: enemies now slide around pillars. I tested a pillar dead between an enemy and a standing player, but a real wave in the lattice is the real test; tell me if any enemy gets stuck.
- **Table Rules**: waves 2+ draw a house rule. Glass Cannons doubles everyone's damage, so the demo gets harsher.
- **The matte enemy tracers**: dark red, lit and fatter; check they are readable against the felt and the dust themes.

## Judgment calls I made without asking
- Local commits on `autonomy/garage-2026-11`, merged to `main` and pushed hourly, as you asked. G was not touched.
- The sim perf baseline was re-set deliberately (see `docs/MILESTONE1.md`).
- The terrain and room variants, shapes, looks and Frank voices are all opt-in flags; the default look is unchanged.
