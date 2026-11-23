# Weapon mount settings (ported from G's `WeaponMountTile`)

Two settings on a Weapon Mount (garage keys, script steps `pattern HEX`, `aim HEX`):

- **Aim offset (`M`, every weapon mount, Common to Mythic).** Turns the mount's shot about the vertical axis in six 60 degree steps from the aim line, on top of the bend the packet's entry face gives. G allows this only on Mythic mounts; here every mount has it (owner ruling 2026-11-22), so a mount can sit anywhere on a part and still fire where wanted. Saved as G's `mythic_aim_direction`.
- **Firing pattern (`N`, Mythic Weapon Mount only).** Saved as G's `mythic_pattern`; a pattern on a mount below Mythic is dropped on load.
  - *Normal*: one shot.
  - *Shotgun*: five pellets in a narrow fan, 40 % of the damage each.
  - *Radial burst*: eight shots all the way round, 50 % each.
  - *Beam*: one kinetic bolt at three times the speed that passes through up to two bots, 70 % of its damage left after each (it is carried clear of the bot it hit, so one bot costs one pass).
  - *Mortar*: no bolt: a shell lands on the ground where the aim ray meets it after a flight time (range / 90 m/s, 0.8 to 3 s) and goes off as an explosion of the shot's damage; a ring marks the spot and tightens as it comes down.

State: shells in the air are hashed only when there are any, and a beam's pass count only when non-zero, so the default game's hash (9d0b1a6bfe5fcda5) is unchanged.

Not ported yet: firing quanta (how many frames of energy a mount batches into a burst; with Accumulators), the Missile Rack's Mythic modes (hunter or AOE, target preference, stored packets), the Mythic Drone Bay (class is already pickable at every rarity here). A drone's own mounts use the single-shot gun only; patterns on a drone's mount are ignored. The mortar ring has been drawn but not yet inspected in a screenshot.
