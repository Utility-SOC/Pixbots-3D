# Tracks as an alternative to legs (design note; not built)

Asked 2026-11-20: tracks should be an alternative to legs, with the track shape either wider at the top or at the bottom, and an animated surface (a scrolling tread). Today the build model has only leg slots (`BodySlot::LeftLeg` and `RightLeg`) and the fold, the rig and the gait all assume legs.

## Proposal
- **Locomotion is a property of the shape (or armature), not a new slot.** `Style` gains `locomotion: Legs | Tracks`. The two leg parts of a build become the two *track pods*: the same two hex grids, folded differently. Nothing in G changes, and a build can wear either.
- **Track pod envelope** (cube cells): a long box along z (length from the leg grid's depth, 2-3x the leg's), height 3-4 cubes, with the profile choice from your note:
  - *Wide at the bottom* (a wedge, like a tank track): bottom row longer than the top row, so the pod looks planted.
  - *Wide at the top* (a drive sprocket over small road wheels): top row longer, bottom narrower, like an AT-style walker's foot pad.
  Both are `Style` knobs (`track_taper: Bottom | Top | None`, `track_length`).
- **Free armour does the shaping**: the leg hexes' tiles stay as modules on the pod's outer face; the rest of the pod is free armour in the secondary palette, with a tread skirt of accent cubes along the bottom row.
- **The pelvis becomes a chassis plate** joining the two pods under the torso (the existing pelvis rows, widened).

## The animated tread
A scrolling surface on the outer face of each pod. Two cheap options, both CPU-side per frame like the garage roll (no new shader):
1. **Colour-stripe scroll**: the tread is a row of N small boxes along the lower face (cleats) drawn in an alternating palette, and their phase advances with the distance travelled (the same distance-based phase the gait uses). The cleats loop around the pod's profile (along the bottom, up the back, back along the top), so the belt visibly circulates.
2. **Vertex colour band**: the tread face carries a stripe pattern in its vertex colours, and the renderer shifts the stripe's phase (a uniform) without rebuilding anything. Cheaper, but less 3D.
Pick 1 for the look; it reuses the pod's per-cell records.

## Sim consequences
- Tracks do not step: no gait, no knee, no leg-swing hit boxes (the rig is `None`). The pod is a single rigid group, so a topple happens when the *pod* is destroyed (the legs-group rule already covers it).
- Movement feel: slower top speed, better acceleration and turn-on-the-spot, immune to the strafe penalty (a tracked bot cannot strafe at all; Q/E steer instead). That is a real trade and belongs to the garage choice.
- Crawl: a bot whose pods die still crawls, as legs do.

## Open questions
1. Which taper first (wide-at-bottom or wide-at-top)? Or both as two shapes?
2. Should a tracked bot be able to strafe at all?
3. Do tracks need their own hex grid shape (long and thin), or reuse the leg grids as they are?

Size: M (one shape knob set, a pod emitter, a cleat animation, a locomotion flag in the sim).
