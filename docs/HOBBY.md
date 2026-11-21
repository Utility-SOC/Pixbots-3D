# Tabletop hobby, borrowed for the game

Goal: make the game feel like the hobby, so tabletop players recognise their own habits in it. The hobby is often described as three hobbies in one: the game, building, and painting, with display, dioramas, contests and a social scene on top ([Wikipedia: figure painting](https://en.wikipedia.org/wiki/Figure_painting_(hobby)), [Wikipedia: miniature wargaming](https://en.wikipedia.org/wiki/Miniature_wargaming)). Barriers named in the same sources are time, skill and cost: the game can offer all the craft with no drying time and no cost shock. Search results covered painting, conversions and community well; they did not cover dice, cards, tokens or mats, so those items below come from general knowledge and are marked **BK**.

Each idea says what it is, where it lands, and cost. Currencies: **money** buys paint, kits and shop goods; **Scrap** pays for upgrades and sculpting.

## Tier 1: do these (core to the pitch, cheap or already planned)
1. **Paint, as a craft.** The starter bot comes primed grey. Paint pots cost money. Layers a painter would recognise: base coat, wash (dark in the crevices), drybrush (light on the edges), highlight, glaze, then decals and freehand. In 3D this is a cheap shader on the voxel faces (ambient occlusion-style darkening between cubes, edge-lightening from face normals), no extra textures. A Quick Paint option applies a scheme in one click for people who want to skip the brushwork.
2. **Kitbashing and conversions.** Body kits, fairings and swappable heads, arms and weapon mounts from any maker (`docs/CORPS.md`). The sculpting tool (Scrap) is greenstuff: edit greeble, fairings and kit parts. Part forms are stored compactly (`docs/FORMS.md`).
3. **Sprues.** Loot arrives as plastic sprue frames you clip parts from (a short clip animation). Offcuts are **Scrap**. A leftover bare sprue is the thing the junk bin takes.
4. **Booster packs and a collection binder (BK).** Tiles drop as cards in sealed packs with a rarity frame and a foil for Mythic; a binder page per maker shows which tiles you own and which slots are empty (discovery bonus in `loot.rs` already exists). Cards are earned, never sold for real money.
5. **Dice, made visible (BK), and a whole dice-bot style** (`docs/DICE_BOTS.md`: dice fall into the battlefield and grant bounded bonuses; slot reels). Luck is a real die you can see and choose faces for (the G `DREAM_GAME` idea). Dice towers for shop rolls; crit rolls rattle. Custom dice are a cosmetic you buy with money.
6. **Trophy shelf and the display cabinet.** Finished bots stand on scenic bases on a shelf in the shop. Bases are small dioramas matching the biome they won on (tuft, rock, rubble). A photo mode poses a bot on its base for a screenshot.
7. **Battle mat, rulers and templates (BK).** Range ruler overlay in the garage and tape-measure shots; blast templates (circles) drawn before impact for explosives; the mat grid already exists as the floor.

## Tier 2: strong, needs the garage editor first
8. **League night and painting contest.** Scheduled events in the shop: a painting contest scored on neatness, colour discipline and theme (the player picks a scheme, kids judge), a tournament bracket against regulars. Prize money buys paint. Rewards the craft, not just the fight.
9. **Terrain building.** The terrain classes (`docs/TERRAIN.md`) become a build-your-own-table tool: place pieces, paint them, save and share layouts. This is the second half of the hobby (making the world the miniatures live in).
10. **Campaign tracking and battle scars.** Persistent veteran bots with kill-tally decals on the barrel, chipped paint where they were hit, a repair-and-touch-up task after hard fights, a campaign map of the shop's league standings.
11. **Magnetised arms.** Weapon mounts swap on magnets: quick-swap modules with a satisfying click, "loadout presets" by role.
12. **Army lists and points (BK).** A points limit on a build for league nights; the table rules (house rules) already exist as `TableRule`.

## Tier 3: nice, later
13. **Missions deck.** Objective markers and mission cards give each wave a goal (hold the throne, escort, destroy the nest).
14. **Rulebook and quick-reference card.** An in-shop rulebook with errata notes and a version stamp, so balance changes are never silent (the Legacy Shelf idea).
15. **Trading with regulars.** Swap duplicate tiles with the shop's regulars.
16. **Hobby desk.** The garage is a workbench: lamp, magnifier, clippers, glue, with sounds to match (sound system not built yet).
17. **Sealed lunch-box minis (BK).** A "five-minute lunch break" mode of three short waves (G idea).

## Gimlet review
- Painting must be the lead feature: it is what the cited sources say pulls tabletop people in, and 3D voxel form is a good canvas for it. Do not let it become a chore: Quick Paint and an undo for every step.
- Money and Scrap must stay separate (decided): money buys things for looks and shop goods; Scrap makes things better. Do not let sculpting cost money or paint cost Scrap.
- Anything that looks like a gacha (packs) must be earned by play and show its odds on a sticky note. No real-money sales, ever.
- Physical gimmicks cost screen space and attention. Each must replace a menu, not add one (the sprue replaces a loot-pickup toast; the binder replaces the inventory list).
- Dice only if they remain readable on the HD 4000: keep them low-poly, show only a few at once.
