# Destruction budget: audit (2026-11-23)

What the research asked for (Noita, Brick Rigs, Teardown: body ids, connected-piece split on kill, a debris cap, a support rule) against what Pixbots-3D already does.

| Piece | State |
|---|---|
| Support rule (a cube with no face-connected path to the core falls) | Done: `Body::settle` floods from the core after each broken cube; `detached` is reported to the app. |
| Connected-piece split | Done as "cut off means gone": detached cubes leave the body and are thrown as debris; they do not become new live bodies (a design choice: keeps the sim cheap and deterministic). |
| Debris cap, oldest first | Done in the app (`effects.rs`): 14 detached cubes per snapshot, 300 pieces live, oldest dropped first. Render-only, outside the sim hash. |
| Cost of a kill | **Fixed today.** Every kill flooded the whole body: a 3072-cube body killed cube by cube took 647 ms. A kill now skips the flood when the removed cube's living neighbours are still joined through the 3x3x3 block around it (exact, tested against a full flood on 60 random shapes), which took the same test to 6 ms. |
| Body ids | Bodies are indexed by mech; terrain pieces by index. No per-fragment ids are needed while fragments are not bodies. |

Still open: terrain `Destructible` and `Spawner` pieces have no budget of their own (a cap on live pieces per map and on simultaneous collapses); big AoE (nuke, mortar) kill storms are not stress-tested in the full world, only in `Body`; if cut-off chunks ever become physical bodies they need the id, cap and despawn rules above.

## Terrain budget (2026-11-23): scalable
`terrain::Budget { scale }` (quarters, 0.25 to 4): `low` 0.5, `medium` 1 (today's numbers: 56 pieces a table, swarm of 12, 3 near a nest), `high` 1.5, `ultra` 2.5, or any number. It sets pieces per table (14 to 224), a whole-map ceiling (140 to 1400), the swarm cap (at least 4) and the per-nest cap (at least 2). `recipes::build_with` builds a map to a budget; at the default budget the map is exactly what `build` always made, and the sim hash is unchanged (a non-default budget folds its scale into the hash). `Budget::fit(p95_ms, target_ms)` suggests the next budget from a measured frame time (damped, at most half a step either way) for a calibrate-then-choose flow; the budget is chosen when a map is built, never mid-wave. `--terrain-budget low|medium|high|ultra|N` sets it. Tests: parse/clamp/fit, and for every family on the L map: the default changes nothing, every tier is under its ceiling, deterministic, and stays connected. Quick look on this HD 4000 (city, L map, idle garage phase, so not a fight measurement): p95 2.4 ms at low and 2.5 at medium, 3.4 at ultra, no crash.
Not done: picking the budget automatically at startup from the calibration run, per-collapse limits for terrain destructibles, and a full-world nuke stress test.
