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
