# Body kits: smooth, decorative, one per maker (built 2026-11-21)

**What they are.** A body kit is a set of smooth shells (rounded boxes, cylinders, domes) that dresses a voxel bot. It is not part of the hex build and changes nothing about hit boxes, mass, energy or play: it is how a player gives a bot a look, and how each maker's drama shows. (Agents are the opposite: understated; see `WORLD_STYLE.md`.) Kits are not cubes and not voxels, by decision.

**Use it.** `pixbots --kit aegis|farsight|velocity|keeneye|prime|shadow|gridwork|heartwood` dresses your bot; `--enemy-kit NAME` dresses every enemy. Pictures: `review/kits/kits_front.png`, `review/kits/kits_back.png`.

## The eight looks (your brief, plus Heartwood)
| Maker | Look | Pieces |
|---|---|---|
| Aegis Dynamics | heavy armour panels, shields, heavy pauldrons | thick breastplate and side panels with gold trim and a crest boss, layered dome pauldrons, vambraces, a kite shield on the left arm, a bucket helm with a gold crest and plume, cuisses, knee cops, greaves, sabatons. Silver, royal blue, gold |
| Farsight Optics | lithe, big optics, sleek limbs, MARPAT-style camouflage | slim camouflage sleeves on every limb, a camouflage vest, white boots, one huge red-rimmed cyan optic on the head, a sensor fin, a long scope on the back |
| Velocity Works | a sleek anime mecha | a faired, tapering chest with orange chevrons, a blade-crest V-fin helm with a glowing visor, swept wing pauldrons, back thrusters with glowing nozzles, forearm and shin fins |
| Keeneye Sensing | AWACS parts | a rotodome on a pylon with a lit rim, a radar nose with brass rings, round sensor pods, swept wing fairings, a fuselage chest with panel lines, whip antennas. Ivory, brass, green |
| Prime Circuits | construction equipment: yellow, utilitarian, safety rails | yellow shell plates, a hazard-striped belt, safety rails round the shoulders, a roll cage and amber beacon over the cab, hydraulic rams, a bucket with teeth on the right forearm, tracked feet |
| Shadow Systems | **art deco** (was fantasy; see below) | a black lacquer chest with gold fluting and violet chevrons, stepped ziggurat shoulders, a sunburst fan of blades behind the head, gold-ringed fluted sleeves, a tiered crown. Black, violet, gold |
| Gridwork Distribution | the wall of a TNG holodeck, very sleek lines | glossy black panels with a glowing amber grid (the holodeck wall), smooth round shoulders with amber rings, long red accent lines on every limb, long swept blades on the back |
| Heartwood Biologics (**approved 2026-11-21**) | elves and ents: bark, moss and leaf | ridged bark plates with dark grooves, a living amber knot in the chest, bark pauldrons with a fan of leaves, a moss back with ferns and pale blossoms, bark bracers with leaf cuffs, moss at the knee, root-splayed feet, a brow-ridged head with two warm amber eyes under a leaf crest |

## The picker (2026-11-21)
In the garage press **K** to cycle your bot's kit: none, then Aegis, Farsight, Velocity, Keeneye, Prime, Shadow, Gridwork, Heartwood, then none again. The garage panel shows "BODY KIT: <maker>", the choice is saved to `<data>/kit.txt` (`~/.local/share/pixbots3d/kit.txt`) and worn on the next run; `--kit NAME` overrides it. This unlocks the wave-45 "Dress Code" tutorial scene. Still a first picker: a keyboard cycle, no preview list, one kit at a time, no earning or buying yet.

## How it works (so the next kit is quick)
`crates/pixbots_build/src/kit.rs`: smooth primitives (`Rb` rounded, optionally tapered and turned box with a painted-cell callback for camouflage and grid lines; `cyl`; `ell` ellipsoid or dome), the camouflage generator `marpat`, and one function per maker. A kit is fitted to the bot by its measured parts (`KitCtx`: bounds of torso, head, arms, legs and the leg joint heights) so it works on any build. Pieces are appended to each slot's mesh, so they ride the torso, swing with an arm in a crawl and hinge with the leg segments; **a leg piece must sit wholly inside one segment** (a test enforces it, and it already caught a boot that touched the ankle). Kits keep clear of the back plane's middle so the module grid stays readable from the chase camera. Tests (9): all seven kits exist; finite meshes with unit normals and a sane size; triangles wind outward; pieces stay near the bot and on the right slot; no leg triangle straddles a joint; each kit carries its maker's colours; deterministic and adapts to a bot with missing parts; the camouflage is four colours and stable.

## Not done yet
- Kits are not worn by the shop's stock bots, and are not earned or bought (the body shop and paint shop are roadmap items); only one kit at a time, no per-piece mixing.
- Destroyed cubes do not take their kit pieces with them (the shell stays until the bot is gone).
- The kit is not drawn during the garage roll-up animation (the plates and cubes roll; the kit is on the assembled bot only).
- Proportions are a first pass tuned on the stock `full_auto` bot, a stubby one; tall shapes (Knight, Titan) will want the pieces re-proportioned.
- The earlier voxel `--shape aegis` stays as an underlying silhouette; the kit is the stylisation.

## The elves-and-ents question (your open one)
Shadow moved from fantasy to art deco, so the wizards, elves and treants lost their maker. **Decided 2026-11-21: yes, a new eighth maker (now built)** for fantasy nature (working name "Heartwood Biologics", elves, ents, bark and leaf kits) rather than loading Keeneye, because: Keeneye's AWACS look is now specific and fun; "trees with regen on their hexes" is a real gameplay identity (a tile specialism: **Regrowth tiles that heal their neighbours**), which a maker needs and Keeneye (sensors, and the dice line) already has; and a fantasy maker fits the tabletop hobby (elf and ent armies). It costs: an eighth wall ad, an eighth rep, an eighth kit (bark plates, leaf crests, root legs, glowing amber eyes), and the story's seven-brand count (`BRANDS`, the ticker and the beats mention seven). Built: the wall ad, the rep (the Warden), the kit, the shelf bay and the stock model all have it. Not yet: Regrowth tiles in the garage editor (the tile itself comes with the hex game in 3D), and the rep's story visit (see CORPS.md).
