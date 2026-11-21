# Forms: storing sculpted parts efficiently (greebling, fairings, body kits)

You want players to spend Scrap and use a sculpting tool to edit greebling, fairings and body-kit parts, and to make wild things. A part is therefore a **Form**: a player-editable voxel shape. Code: `crates/pixbots_build/src/form.rs` (7 tests).

## Storage
- A palette of at most 32 colours plus sparse 16-cube chunks (empty space costs nothing); a form spans at most 128 cubes in any direction and at most 6,000 cubes.
- Each chunk is 256 rows of 16 cubes; identical neighbouring rows are stored once with a repeat count and each row is run-length encoded. A boxy 15-cube block is about 160 bytes; edits only touch the chunks they land in.
- Versioned bytes (`encode`/`decode`, canonical: the same form always gives the same bytes), suitable for saves, sharing as text (base64) and a future LAN transfer.

## Safety (wild creations, hostile files)
- The decoder has hard limits on palette, chunks, runs and total cubes, returns an error for truncated or corrupt input, and never panics or allocates without bound (tested with every truncation and thousands of random corruptions).
- A shared part cannot crash a client or exhaust memory; the same rules apply to forms from G if we ever import them.

## Editing
- `set`, `clear`, `fill_box`, each returning `Edit`s for unlimited undo and redo.
- **Scrap cost:** one Scrap per cube added or recoloured; carving is free (players can freely remove). Budgets are enforced by the tool (cube count and triangle count).

## Drawing
- Greedy meshing merges coplanar faces of one colour, so a smooth fairing costs a few triangles, not six faces per cube; tested to keep total surface area exactly equal to the unmerged surface, with every triangle facing outward.
- The performance budget is triangles (`MAX_TRIANGLES` 2,500 per form), not cubes, which keeps the HD 4000 gate safe even for large creations. The mesh is built once on edit and cached.

## Where forms plug in (next steps)
Terrain art (`terrain_art.rs`) and fairings/body kits become data (`config/forms/*.form`) instead of code, so the same renderer draws a stock piece and a player's piece. Frank's suit and Major Tom could be forms too. A form attaches to a hex or a fairing slot by an anchor, and the body shop (paint, decals) recolours palette entries, not cubes.

## Gimlet notes
- Players will make huge things: the cube and triangle budgets are the guard rail; show them as a meter in the tool.
- Symmetry (mirror edits), a sphere and a line brush, and a copy-paste of regions are the first tools to add; each is just a batch of `set` calls.
- Online sharing is out of scope; LAN or file sharing only (`docs/MODES.md`).
