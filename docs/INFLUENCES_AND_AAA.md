# Influences, and what AAA would take (2026-11-23)

## 1. Two influences you named (what I could verify, and what I could not)

Sourcing is thin: two of the pages that would explain the mechanics were blocked (HTTP 402 and 403) or reset the connection, so **I do not have the mechanics of either game**. Treat the rest as leads. Retry the sources at the end of this section, or tell me what you remember and I will map it.

**PixelShips** by Kris Asick (the name is Kris, not Chris), a 2001 freeware Windows side-scrolling shooter. What a review page ([Home of the Underdogs](https://homeoftheunderdogs.net/game.php?id=3837)) says:
- You collect **160 small spaceships ("PixelShips")** as you play; each has its own stats and weapons.
- Some ships can only be had **by upgrading an existing ship**, and some are so rare you only find them by flying into every nook.
- Missions are **randomized across 10,000 campaigns (100,000 potential levels)**.
- The reviewer praises the variety of ships and weapons, says the game "expands in complexity the more you play it" and is "deceptively simple".
- An aggregator search snippet (not a page I could read) adds that ships can be captured by collecting the pixels a defeated enemy ship breaks into, and that the first digit of a campaign number sets difficulty. Unconfirmed.
- Not found: how capture and the pixel parts change stats, the upgrade tree, the unlock rules. The author's site, http://www.pixelships.com/games.html, is the likely source and was not fetched.

**Miner Gun Builder** by GermapurApps ([Steam](https://store.steampowered.com/app/1757680), released Nov 2021, "Very Positive", about 82% of 91 reviews). What the page says:
- A light arcade space shooter with "substantial depth regarding the mechanics", aimed at players who "tinker around and optimize stuff".
- You fly short missions to earn money, buy parts, and build a weapon; bigger ships "can fit more parts"; very strong weapons come "if you use the available space wisely" (so the layout of parts in limited space is the puzzle).
- Counts listed: 52 weapon components, 41 ships, 8 Captains with skills, 73 skills, 100 handmade missions plus procedural worlds, 12 challenges, a level editor.
- Not found: the grid or slot rules, how parts combine, part costs, the upgrade curve.

**What both share with Pixbots (my reading, not sourced):** a collection-and-build loop where the fun is fitting parts into a limited space and watching the result, short sessions, a huge variety of part combinations from a small rule set, and the garage as the real game. Both back ideas already queued: part variety as aesthetics and stats (your varied-grids note), capturing or upgrading ships (a loot-part route), randomized campaigns by seed (the daily-run idea), and a level editor (share codes for maps as well as builds).

Leads to retry: PixelShips official site, the Allegro depot reviews page (connection reset, may work later), the Miner Gun Builder Steam community hub and the developer's site.

### Miner Gun Builder, from the progression guide you sent (EZ's "New Save to First Faction", Nov 2023)
Now I can read how it works. Each ship is a **flat grid of cells**. A red source cell sits at the bottom and red **X sinks** along the edges are the muzzles. The player lays **conveyor pieces** between them: straight runs, **Turn Left/Right**, **2-way and 3-way Split**, **Redirect**, and **modifier pieces** that act on the shot as it passes: **Add Dmg**, **+1 Projectile**, **Circle AOE / Rectangle AOE**, **Pierce**, **2x**, **Risky 4x**, **Charger**, **Arc Left/Right**, **Damage Cross**, **Money Cross**. The guide's pictures show routes snaking through the grid to pass as many modifiers as possible, which is exactly the garage you built (source, reflectors, amplifiers, infusers, mounts), on a square grid in 2D.
Things the guide shows that Pixbots does not yet have, ranked by how well they fit:
1. **Splitters** (one packet to several mounts): already on the auto-fill list; MGB shows how central they are (2-way and 3-way split are bought at each ship stage).
2. **Count-based skill bonuses**: "the 2nd Add Dmg skill gives +20 damage for each Add Dmg item in the ship", so a build that packs one tile type is rewarded. This is a cheap, deep build-archetype lever (a Mythic-tile perk, a corp tile bonus, or a tree node).
3. **Risk/reward pieces** (Risky 4x), and an **economy tile on the route** (Money Cross): a tile that trades safety or damage for money is a new decision inside the routing puzzle.
4. **Projectile count and area shapes** as routed modifiers (+1 Projectile, circle versus rectangle AOE): these map onto our Mythic patterns (shotgun, radial, mortar) but as pieces you place, not a setting on the mount.
5. **A long, steep price ladder** (a ship every 10x the last, prices in K, M, G): a clear sense of scale for 150 waves of loot.
6. **Factions as late goals** (Hyperion temple, joined by donating resources) fit your corporations and the wave-125 sponsorship.
What yours has that it does not (your note, and visible in the guide): 3D cubes, crossover parts that interact in more ways, a body that can be shot apart, hex rather than square cells, elements, and the drone and vehicle layers.

**Mix and match across bots.** The guide's whole progression is "same layout, bigger ship", so mixing is only at the item level. Pixbots can do it better, and it can come back in four cheap steps: (a) a **single-part share code** (`PXP1-`, the same packer) so a head or a limb travels between bots and players; (b) **whole-part loot** (enemy parts drop; G has this and it is on the TODO); (c) the garage already lets **kits mix per part**, so a bot library where a saved part drops into any bot's slot is a small extension; (d) varied part shapes (your spidery drops) make the parts actually different, which is what gives mixing a reason to exist. I would do (a) next: it is a day of work on the share code and revives the original goal.

## 2. What it would take to make this AAA, in some distant future

This is my judgment, not researched; costs are order-of-magnitude. "AAA" here means a console and PC release with a large team and a marketing budget, not just good.

**What already points the right way:** a deterministic 60 Hz sim with a state hash (the foundation of replays, rollback or lockstep netcode, and anti-cheat by re-simulation), data-driven content (builds, waves, stories, terrain recipes as data), a tested core (hundreds of tests, a perf gate), and a design identity that is not a clone (the energy-routing garage).

**The gaps, in rough order of cost**
1. **Art and animation.** The look today is voxel cubes and primitive scenery. AAA needs a real art direction, authored high-poly or stylised assets with LODs, PBR materials, animation (walk, hit, death), VFX, character and cutscene performance. This is the biggest line item (the largest share of a team) and the one a solo project cannot fake.
2. **Rendering.** OpenGL on an old integrated GPU is fine for now; a console or modern PC release wants Vulkan/DX12 (or an engine), a frame budget with shadows, post-processing and lighting, and a settings menu with scalability. The "must run on an HD 4000" constraint would be dropped.
3. **Engine and tools.** Either a lot more in-house tooling (level, wave, story and build editors, an asset pipeline, a profiler) or a move to a commercial engine with the sim kept as a deterministic library. Godot is already in the family (Pixbots-G).
4. **Audio.** Full sound design, adaptive music, voice for Frank and the cast, mixing, localisation of voice. Currently none (TODO section 5).
5. **Content volume.** 150 waves, the story acts, 24 mini-beats, six cinematics, terrain families, enemy roster, loot parts, drones and vehicles, all to a polish level. The design is ready for it; the production is the cost.
6. **Multiplayer.** LAN first (already planned), then online: dedicated or relay servers, matchmaking, NAT traversal, anti-cheat, reconnect, region latency, and moderation if there is chat. Online and accounts are currently marked "not doing"; AAA reverses that decision. The deterministic sim helps a lot.
7. **UX and onboarding.** Menus, a real tutorial, accessibility (colour-blind modes, remappable controls, text scaling, subtitles), a controller-first UI for consoles, a garage that works with a gamepad. The garage is the hard one: a hex editor with a stick needs a dedicated design.
8. **Platform and compliance.** Console certification (Sony, Microsoft, Nintendo), age ratings, save and cloud systems, achievements and trophies, store pages, localisation to many languages (the UI uses a custom bitmap font today).
9. **QA and live operation.** A QA team and a test matrix, crash reporting and telemetry (with a privacy policy; the current "no player-data uploads" rule would need revisiting), patches, seasons or content drops if it is a live game.
10. **Business and legal.** A publisher or a budget, marketing, a clean-IP check (the game builds on Pixbots-G: the corporate names, the premise and any borrowed terms should be cleared; the eight makers and Frank are original), trademark, EULA, store terms.

**A realistic ladder (not a promise)**
- *Polished indie* (small team or solo with contractors): a real art pass on bots and terrain, sound and music, menus and tutorial, LAN co-op, Steam release. Roughly what the current TODO describes.
- *AA*: add a small art and audio team, controller support, online co-op with a relay, localisation, a console port.
- *AAA*: the whole list above at scale. The sim and garage would be the part that survives; most else would be rebuilt by a team.

**Where to put effort now so the door stays open (cheap, no commitment):** keep the sim deterministic and engine-independent; keep content as data; keep cosmetics out of the hash; keep input an abstract action layer (it is), keep UI text and fonts replaceable, and keep the audio calls behind one interface. All of these are current habits.
