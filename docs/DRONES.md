# Companion drones

Built 2026-11-22. The six drone silhouettes of Pixbots-G (its `DroneRenderer` classes) as companions that fly with the player. `crates/pixbots_sim/src/drone.rs` (logic), `crates/pixbots_app/src/dronemodels.rs` (models), glue in `world.rs`.

| kind | job | numbers |
|---|---|---|
| quad-rotor | all-rounder: circles its target, steady shots | 90 hp, 120 m/s, 30 dmg every 0.5 s, reach 300 m |
| hover orb | slow, tough, heavy slow shots from close in | 160 hp, 70 m/s, 55 dmg every 1 s, reach 220 m |
| spider | walks on the ground, a rapid stream of small shots | 110 hp, 150 m/s, 14 dmg every 0.22 s, reach 170 m |
| flyer | fast, wide strafing circles | 70 hp, 210 m/s, 22 dmg every 0.35 s, reach 320 m |
| recon plane | loiters high in a figure eight over the owner, weak long shots | 60 hp, 90 m/s, 18 dmg every 1.4 s, reach 560 m |
| Chinook | never fires; mends the player's bot (14 hp, most hurt cube first, once a second) | 240 hp, 60 m/s |

- **How to try:** `pixbots --drones all` (or `--drones quad,recon,chinook`). `--lineup drones` shows the six models; the picture is `review/drones/lineup.png`.
- **Off by default and out of the hash:** with no drones nothing runs, is hashed or is sent in a snapshot, so the plain game's perf hash (9d0b1a6bfe5fcda5) is unchanged. With drones the positions, hit points and timers are state (deterministic: no random numbers, the orbit comes from each drone's own phase).
- **Behaviour:** a drone picks the nearest enemy within its reach of the player, circles it at its own distance (never past its leash from the player), faces it and fires. Without a target it keeps company with the player. A dead player leaves them hovering.
- **Damage both ways:** drone shots are the player's team (they never hurt the player or each other). Enemy shots that reach a drone first strike it (explosive shots also go off there); at zero hit points it is downed, lies out 20 s, then returns whole beside the player; a new wave restores every drone at once.
- **Tests:** `drone.rs` (10: stats, leash and height, nearest target, range, recon figure eight, Chinook mends and never fires, down and respawn, determinism, segment-sphere), `dronemodels.rs` (3), `world.rs` (drones fight, a Chinook mends, the hash only changes when drones are on), `validate.sh` step 12 (lineup and a fight with all six).
- **Drone Bay tiles (the real way):** every Drone Bay tile in a build flies one drone (up to 6, `pixbots_build::bay`). The tile's **drone** setting (cycled in the garage like an element) picks the class from G's six; it saves as G's `visual_class`. Rarity sets the base strength (x1, 1.25, 1.5, 2, 2.75) and the **energy link** adds up to half as much again (what the flow carries into the bay, cut by G's link efficiency 10/25/50/75/90 %). Strength scales the drone's hit points, shot damage and healing. An unlinked bay still flies its drone, as in G. The drone is rebuilt whenever the garage applies a build. `--drones LIST` still overrides it (a debug flag). `config/builds/baytest.json` is the starter plus two bays (a mythic chinook, an uncommon quad).
- **Not built yet:** megaswarm clones; drones fed by their own mini hex grid (G gives each drone its own loadout); drone kits and paint; enemy drones; the vehicles in `VEHICLES.md` (a player-flown helicopter or hover craft needs its own flight model); hit effects and sound for drones.
