# Pixbots

**A toy-table war in the back of a game shop.** Build a boxy little war machine hex by hex in Frank's garage, then fight it out on a tabletop
against waves of bots that learn how you play. Every paint and kit is earned, never sold. Family-friendly.

A Rust game on a custom OpenGL stack (winit, glutin, glow), built to run on an Intel HD 4000 laptop. A deterministic fixed-tick sim, so
co-op can come later. Sibling of the Godot prototype [Pixbots-G](https://github.com/Utility-SOC/Pixbots-G), whose rules core was copied in
on 2026-11-24. This repo builds on its own.

Status: **early alpha** (0.1.0-alpha). itch.io first, then Steam.

- [How a run goes](#how-a-run-goes)
- [The garage: energy and tiles](#the-garage-energy-and-tiles)
- [Every tile](#every-tile)
- [Elements](#elements)
- [The fight](#the-fight)
- [Controls](#controls)
- [Play it](#play-it) / [Build it](#build-it) / [Release it](#release-it) / [For development](#for-development)

## How a run goes

1. **New game.** Pick one of the eight makers (Farsight, Aegis, Shadow, Velocity, Keeneye, Prime, Gridwork, Heartwood) and a starter build.
   The maker sets your kit's look and a signature tile in your haul.
2. **The garage.** Your bot is a set of parts (main chassis, two arms, two legs, a sensor head and a backpack), each a grid of hexes. Lay
   tiles on the hexes to route energy from your reactor to your weapons and gadgets. The game stands still while you are in the garage.
3. **The table.** Press Enter and a wave of enemy bots drops onto the tabletop. Kill them, pick up what they drop, and the next wave
   comes after a short breather. Every fifth wave, a garage exit is offered: walk to the marker to go back and rebuild.
4. **The haul.** Enemies drop the tiles they were built from, whole parts (chassis, arms, legs...) and power-ups. Splitters drop on their
   own, more often and finer as the waves climb; vehicles drop them too, and the big ships always do.
5. **Growing stronger.** Spend scrap to raise tiles a level, swap in better parts, and fit what you have found. Sell the found parts you do
   not need for money, and turn tiles into scrap: one at a time (SELL ONE, or Delete on the selected haul tile) or a whole rarity at once.
   **Build it yourself (from wave 100):** BUILD IT YOURSELF in the garage opens a 3D block builder on the part shown. Every block is a hex; the part's plumbing (reactor and links, or the energy intake) sits on starting blocks you cannot remove. Left click places a block, right click removes one (never one that would split the part), M mirrors left and right, A D W S or the arrows turn, the wheel zooms, Enter fits the part (its old tiles go to the haul) and Esc cancels. A built part's rarity comes from its size, capped by your kit: Expert (Rare) at wave 100, Master (Legendary) at 200, Grandmaster (Mythic) at 250. You then route it on its hex grid like any other part. From wave 100, the tournament regulars bring one hand-built part of their own.
   Loose links, returns and energy intakes are scrap the moment you pick them up (your bot's own come with its parts). Earn paint and kits
   along the way.
6. **The story.** Every fifth wave is a short scene in the shop: Frank, the kids at the counter, the makers' reps, Major Tom the cat, and a
   world outside the window that is slowly not quite right. Every 25 waves a championship bracket is fought against named rivals.

Runs save at every cleared wave; LOAD picks up from the start of a wave. Difficulty runs from easy to masochism levels (the sixth, ON A BUDGET, is a point buy: each tile costs points by rarity and the garage keeps the bot within a budget that grows with the waves); a daily run gives
everyone the same seed.

## The garage: energy and tiles

**Energy flows as packets.** A Core Reactor (or a Microcore) makes energy and sends it out of the faces you switch on. Each packet travels
hex to hex in a straight line until a tile turns, changes, splits, stores or uses it. A packet crossing an empty hex loses a little. Links
carry energy between parts (the chassis feeds the arms, legs, head and backpack); returns bring it back.

**What decides how good a tile is:** its **rarity** (common, uncommon, rare, legendary, mythic), its **level** (raised with scrap), and
for weapons and accessories, **how much energy reaches it**. Every accessory gets better with more power: six amplifiers between your
reactor and a cloak make a far better cloak than the reactor alone.

**Weapons fire what their packet is made of.** A Weapon Mount turns the packet into a shot: its size is the damage, its element the
effect, and the face the packet came in by turns the barrel (head-on fires straight). Mounts belong to fire groups (up to six); the weapons
screen sets each one's aim, pattern (normal, shotgun, radial burst, beam, mortar) and charge.

**Garage tools:** click to place, right-click to lift, R to turn, 1 to 6 for faces, T for a tile's element. The energy view is on when
the garage opens (the F key or the ENERGY FLOW button turns it off) and the step buttons replay how the packets moved. The green box above
the buttons is the coach: it names guns that get no energy, spare tiles in your haul, energy lost on empty hexes, loops and overloads,
and gives a next step when the build is healthy. FIX ROUTING lays your tiles back along the energy paths and says what it bought. MANUAL opens
the Field Manual (the tiles, three builds worth copying with a COPY THIS BUILD button, and each maker's signature tile). In
the key list, the zero key (fire group for a mount) is the digit 0; the letter O paints. Auto-fill lays out a part for you, the inspector (hover a hex) tells you what a tile is doing and
what it needs, Z and X undo and redo, S saves the build. The parts browser fits found parts, saved parts and shop parts, and sells found
parts.

## Every tile

**Power**

| Tile | What it does |
|---|---|
| Core Reactor | Makes energy and sends it out of the faces you switch on. Its element setting tints what it makes. |
| Microcore | A small reactor: less power, fits anywhere. |

**Routing**

| Tile | What it does |
|---|---|
| Reflector | Turns a packet (R sets the angle). |
| Dichroic Filter | One input face (R) and one output face (1-6): energy that comes in on the input leaves by the output; every other stream passes straight through, untouched. |
| Directional Conduit | GATHER: energy from every side goes out its one exit face (R turns it). N switches it to PIPE, where energy passes straight through (conduits in bots built before 29 Nov load as pipes). |
| Structural Strut | Plain conduit: energy passes straight through. |
| Splitter | Splits a packet across its faces. Critical for strong builds, and it drops on its own. |
| Passive Tap | Passes energy straight on and sends a full copy out a second face (R turns it): a second branch for free. |
| Buffer Cell | Holds energy one step, then passes it straight on (stack them for longer). No power of its own: it sets which stream reaches a Resonator first. |
| Component Link, Head Link, arm, leg and backpack links | Carry energy from the chassis to another part. |
| Energy Intake, Accessory Return, Torso Return | Where energy enters a part, and where it comes back. |

**Changing the packet**

| Tile | What it does |
|---|---|
| Amplifier | Makes the packet bigger. |
| Elemental Infuser | Turns part of the packet's raw energy into its element and adds a little more of it (T picks which). At Mythic, N picks a setting: 1 to 5 turn 20, 40, 60, 80 or 100% of the raw into its element, and settings 3 to 5 also turn 20, 40 or 60% of every other element into it. |
| Catalyst | Converts part of the packet to its target element, and boosts it. |
| Filter | Lets one element through. |
| Resonator | Shares effects between streams. Streams take their turn in the order they arrive (use a Buffer Cell to choose it): each leaves its elements' effects behind (burn, chain, pull, poison...) and the streams after it carry them on their shots, while keeping their own element. Every stream pays 15%, and the third stream empties the tile for the next round. At Mythic, you choose the order by face pair (N cycles the six orders). |
| Prime Circuit | A maker's circuit: amplifies and converts in one. |
| Overclock | A hot amplifier: half again an Amplifier's push. With heat on, each one runs your guns hotter. |

**Weapons**

| Tile | What it does |
|---|---|
| Weapon Mount | Fires the packet that reaches it, on your fire groups. |
| Missile Rack | Fires missiles: SEEKING (they steer onto an enemy, vehicles included unless stealthy) or AREA (a shell that bursts). |
| Accumulator | Beside a mount, lets it charge: it banks several volleys and fires them as one big blast. |
| Chopper | Beside a mount, makes it fire faster. At Mythic, N splits the mount's shot into 2, 4, 8 or 16 smaller ones. |
| Lance Mount | Three hexes in a line. Armed once energy comes in on three of its faces: an instant beam through everything in its line, every 10 s, whose line keeps burning for a few seconds. A giant beam weapon on your bot. |
| Orbiting Array | Three hexes in a cluster. Armed at three fed faces, it builds a dome of small orbs round your bot, one at a time, faster than ordinary fire. Each orb stops an enemy shot (a shell bursts out there, not on you), or strikes an enemy you touch. A sphere on your bot. |
| Spotter Uplink | Your seeking missiles and homing shots go for a vehicle's weak spots. |
| Drone Bay | Launches a drone built on the bay's own little hex field (B in the garage opens it). N gives orders: follow, guard, attack. |

**Defence and gadgets** (all of them better with more energy)

| Tile | What it does |
|---|---|
| Shield Generator | A shield that soaks hits first and refills after a pause. |
| Heal Beacon | Z heals a share of your bot, on a cooldown. |
| Cloak Generator | B cloaks you once charged: foes only see you close up. Firing or a hit breaks it, and your first shots out hit 2.5x. Power makes it last longer, refill faster and hide you closer in. |
| Smoke Grenade | Ctrl drops a smoke cloud when full: inside it foes only see you close up, and hits do half (not blasts). |
| Jammer Module | A field round you that spoils enemy aim. |
| Magnet | Pulls loot to you from further away. |
| Jumpjet | Hold Shift to fly. Every bot has basic jets; Jumpjet tiles make them last longer, refill faster and push harder. |
| Maneuvering Thruster | Quicker to start, stop and turn. |
| Actuator | A higher top speed. At Mythic, you can ram, and N picks the style: velocity (faster, softer rams), ember (slower, rams burn) or balanced (a big knock back). |
| Anchor | Holds you against an enemy vortex's pull, and softens its wringing. |
| Reactive Plating | A hit from close by is answered with a share of its damage. Needs no energy. |
| Freeze Guard, Shock Guard, Stun Guard | Cut how long ice slows you, or lightning locks you. |
| Status Resist | Cuts burning and poison, and the others a little. |
| Remediation Matrix | Mythic: guards against every status, but needs a lot of energy. |
| Ram Plate | Run into an enemy to hit it: harder the faster you go. Land on one to crush it: a well powered plate destroys most enemies in one landing. |
| Capacitor | Charges between waves; the first volley of each wave hits several times as hard. |
| Decoy Projector | Now and then leaves a hologram of you behind; enemies chase and shoot it while it lasts. |
| Point-Defence Turret | Shoots down enemy shots that come near you, one at a time. |
| Tractor Beam | Mythic only: pulls the enemy you aim at toward you. (The Magnet pulls loot.) |
| Phase Shifter | Mythic, and only with energy: walk through the table's pieces (not water). Inside them it drains all your power (weapons, jets, shield, cloak, heals) until you are clear. |

## Elements

Every packet is a mix of elements; the biggest share decides what a shot does.

| Element | Effect |
|---|---|
| Raw | Plain damage. |
| Fire | Burns for 3 s; lights oil slicks it lands near. |
| Ice | Slows the target 60% for 2.5 s. |
| Lightning | Locks the target for 0.4 s; bends onto a bot (or vehicle) in front of it and arcs on through every cube of the bot it strikes. |
| Vortex | A black hole that drags enemies (and vehicles) in, wrings every cube at once, and smashes what it pulls together. |
| Poison | Damage over 7 s and a slow. |
| Explosion | A shell that bursts in an area. |
| Kinetic | Heavy plain damage. |
| Pierce | Passes through bots. |
| Vampiric | Homes onto enemies, stealthy vehicles included. |
| Nuclear | A warhead in three shells of blast, the outer one through cover. Needs a lot of energy. |

## The fight

- **Enemies learn you.** The War Room remembers how you play across runs and builds waves to counter it, from wave 1. The bots are
  generated from the same tiles you use, and get tougher and better kitted as the waves climb; some carry cloaks, jammers or shields.
- **Squads evolve.** Each squad carries a genome: where it comes in from relative to where you face, how far back it fights and how
  loosely it moves. Genomes that hurt you breed, the rest are replaced, so over time the squads drift toward what you cannot answer.
  The War Room's pressure tab shows the generation and what its best squads do. Squads pin you from cover while the rest flank.
  Bosses learn too: each move (ring of fire, charge, summons) is scored by what it did to you, later bosses lean on the one that hurt,
  and a boss that did little comes back quicker between moves. The one-second warning before a move never gets shorter.
  `--no-evolve` turns the evolution off.
- **Tables.** The table changes with the waves: the plain shop mat, dioramas, a city, a dungeon, a desert, the beach with its sea, and more.
  Pieces block bots and shots and can be broken.
- **Bosses** come with their own moves, told before they strike.
- **Vehicles.** Tanks, gunships, fighter-bombers, and on the beach a fleet: frigates, destroyers, cruisers, battleships and carriers that
  launch their own aircraft. A hurt vehicle shows a health bar, smokes, then burns, and works worse as it goes. Its amber weak spots
  (engine decks, rotors, bridges, a carrier's island) take triple damage. The bomber is stealthy: seeking missiles cannot lock on. Later waves bring stealth builds of the others too (every other gunship from wave 40, a fleet's first frigate from 50, a tank from 60), shimmering like the bomber.
- **Training.** TRAINING on the title menu: 23 short lessons in seven chapters (driving, shooting, the garage, routing, elements, the
  battlefield, the run). Frank teaches the first three chapters, then the regulars take over: Beatrice the routing puzzles, Professor P.
  the elements, Maya the battlefield, Grog the Lance, Silas loot and the draft. Each lesson checks its goal; a finished chapter pays
  paint money. In a run, the first time something new shows up (a vehicle, a status effect, a Lance in your haul), a toast says
  Training has a lesson on it, once, and nothing pauses. Lessons are data in `config/training/lessons.json`.
- **The draft.** After each wave cleared, three tiles are offered on the table: 1, 2 or 3 keeps one (it goes in the haul; auto-wave countdown pauses until you pick). They get rarer with the waves (Uncommon from 20, Rare from 50, Legendary from 100, Mythic from 150). Unpicked, the offer waits for the next breather. `--no-draft` turns it off.
- **Carrier RTS & Carrier Duel (`CARRIER RTS` / `CARRIER DUEL` under `MULTIPLAYER`, or `--carrier-mode` / `--carrier-duel`).** Unfinished, with known faults, and not part of the campaign. Command an aircraft carrier on a 6-table coastal map in top-down strategic view, capture regenerating land/water resource circles, and defend against rival carriers (both equipped with automated point defense, escort helicopters, fighter-bombers, frigates, and capture squads).
  - **5-slot Carrier Setup Garage:** Pick your **Bot Squad** role (Scout, Ranger, Pyro, etc.), **3 vehicle slots** (any mix of Gunship, Fighter-Bomber, or Tank), and **1 aquatic unit slot** (Frigate, Destroyer, Cruiser, or Battleship). Press **B** on any vehicle slot to customize its hex grid (Nuclear and Vortex are disallowed on vehicles).
  - **Direct Unit Piloting:** Press **V** to hop into your selected vehicle or squad bot (`WASD` move, mouse aim, Left Click fire), **Tab** to cycle between friendly units, and **V** again to return to strategic view.
- **Power-ups** drop from kills: G uses the selected one, 5 picks the next.
- **Lives.** You have three; losing your core costs one and the bot reboots. Lost arms and legs stay lost until then (no repairs
  mid-match); with every gun shot off, the fire key shoves the enemy in front of you instead.
- **Arch-enemy.** An enemy that takes a life gets a name and comes back three waves later, stronger; destroy it for a fine Splitter.
- **Frank** gives tips when asked (Y); U stamps a topic "I know this" so he stops. Major Tom the cat sometimes wanders onto the table.
- **Money and paint.** Every cleared wave pays (more as the waves climb), and found parts sell for more by rarity. The paint shop opens
  at wave 20; the game shop sells backpacks and arm packs.

Systems on by default: procedural enemies, bosses (one every fifth wave), power scaling, vehicles, power-ups, cover, the draft and evolved
bosses. Weapon damage is uncapped: past 50,000 a shot grows with the square root of its energy. Power scaling matches enemy hit points
and damage to the square root of your damage output and your health against the starter's (so a build ten times stronger meets enemies about
3.2 times tougher), and enemy health also grows with the wave number. Heat is experimental and off
(`--heat`). `--no-NAME` turns one off; `--classic` (or `play-classic.sh` / `.bat`) turns them all off.

## Controls
All rebindable in Settings (Esc).

| Key | Does |
|---|---|
| W / S | Engine power (throttle) |
| A / D | Strafe |
| Q / E | Turn the legs |
| Mouse | Aim the torso |
| Space or left click | Fire the active group |
| F | Alpha strike: every weapon |
| [ / ] | Previous / next fire group |
| \ | Single, chain or group fire |
| Right click | Zoom |
| Shift | Jumpjets |
| X | Brake |
| V | Lock the enemy at the crosshair, again for the next one (seeking missiles go for it) |
| T | Lock the closest enemy, again for the next one out |
| R | Back to the previous target (none: the furthest) |
| J | Torso lock |
| L | Throttle mode: engine power that stays set, or direct |
| Z | Heal pulse |
| B | Cloak |
| Ctrl | Drop smoke |
| N | Drone orders |
| G / 5 | Use / pick a power-up |
| Tab | Garage |
| Enter | Start the next wave |
| K | Next camera |
| F1 | Free camera |
| F2 | Capture / release the mouse |
| F11 | Fullscreen on and off (remembered next launch; `--fullscreen` starts that way) |
| H | Hide the HUD |
| C | HUD colour |
| F3 | Stats |
| F9 | Photo mode |
| Y | Ask Frank for a tip |
| U | "I know this" stamp |
| F4 | Debug loot panel: arrows pick a tile and rarity, Insert grants it; Page Up/Down and Home/End pick a maker and slot, Backspace grants a part |
| F10 | Hide or show the controls card (shown in wave 1 until you have moved, aimed, fired and opened the garage) |
| I | In the forced first-chapter lessons of a story run: "I know this", skip the lesson |
| Esc | Closes the manual and garage overlays; otherwise the pause menu (which has SAVE SESSION FOR FEEDBACK, copying the session log to a `feedback` folder to send to us) |
| V / Tab (Carrier RTS) | Hop into/out of selected unit (`V`), or cycle friendly units (`Tab`); `1`-`5` launch configured vehicle slots, squad, and ship |

**Gamepad:** left stick throttle and strafe, right stick aims, right trigger fires, left trigger is the alpha strike, bumpers switch fire
groups, A jumpjets, B brakes, X heals, Y cloaks, clicking the left stick drops smoke and the right uses a power-up, the d-pad turns the legs
(left, right), picks a power-up (up) and gives drone orders (down), Start starts the wave and Back opens the garage.

## Play it
**Download** a build from the [Releases](../../releases) page (Linux and Windows zips, made by CI from each version tag), or from the newest
run's artifacts under [Actions](../../actions). Unzip and start `pixbots` (Linux) or `pixbots.exe` (Windows). The zip's README.txt has the
controls and where the save lives.

**Linux needs** glibc 2.35 or newer (Ubuntu 22.04, Mint 21, Fedora 36), OpenGL 3.3 and ALSA. **Windows needs** Windows 10 64-bit and
OpenGL 3.3.

## The Mythic arena

The Mythic league's tournaments (from wave 125) and the Grand Championship are fought in the Mythic arena: a stadium at night round a
table twice the usual length. Each end is a closed maze (two ways in, from the middle); between them stand buildings you can climb by
their stairs or reach with a jumpjet hop and fight from (roofs at 14 m, some with a second tier at 26 m), and a few large shield walls.
Walk off a roof and you drop. `--terrain arena` plays it outside a tournament.

## Play on a LAN

A free-for-all between players' own bots, last bot standing (at the time limit, the one with the most of itself left). Everyone runs the
same world in lockstep; only the commands cross the network, and the server checks every client's world against its own.

- **Run a server** (no window): `pixbots --server --name "Back room" --league rare --budget 400`. Options: `--port` (47810),
  `--league common|uncommon|rare|legendary|mythic` (the rarest part allowed, as in the tournaments), `--budget N` (the displacement
  budget; 0 or left out: the league's own), `--tile-cap RARITY` (cap tiles too; plumbing never counts), `--min-players` (2: a match
  starts when this many are seated and ready), `--max-players` (8), `--time-limit SECONDS` (300; 0 for none), `--lobby HOST:PORT`
  (register with a lobby server), `--no-discovery` (do not answer LAN probes).
- **From the title screen**: MULTIPLAYER lists the games found on this network (join one with your newest saved bot), TYPE AN ADDRESS
  (a game the search does not find, as `host` or `host;port` for `host:port`; an address on port 47800 is a lobby, and its games join
  the list) and HOST A GAME HERE (the game runs a server inside itself, answering LAN probes, and you join it; `pixbots --host` does the same, with the
  server options below).
- **Join**: `pixbots --connect lan` (the first server found on the LAN) or `pixbots --connect HOST[:PORT]`, with `--player-name NAME`.
  Your current bot goes in, in your paint and body kit; a bot over the league or the budget is turned away with the reason. You are ready as you sit down, and the
  next match starts by itself after each one ends.
- **Lobby server** (the server browser's list; meant for a small VPS, and any group can run their own): `pixbots --lobby-server
  [--port 47800]`. `pixbots --lan-list [--lobby HOST:PORT]` prints the servers on the LAN and on a lobby.
- Both sides need the same version of the game and the same tables and mods: the server compares the sim's fingerprint
  (`pixbots --lan-fingerprint` prints it) and turns a different one away.
- In a match there is no garage, no pause and no hit-stop (the world is shared). Ports: TCP 47810 (game), TCP 47800 (lobby), UDP 47811
  (LAN discovery).

## Build it
    cargo build --release -p pixbots_app
    target/release/pixbots                 # a player's launch: the title screen
    tools/play.sh                          # the same, rebuilding first if the source changed (the desktop shortcuts use it)
    tools/modtools.sh                      # the modtools: scenes, characters, figures, kits, terrain, cameras, tables, builds, mods

Linux packages: `clang mold libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev`. `.cargo/config.toml` links with mold.
Delete that file if you don't have mold. Windows: a stable Rust toolchain is enough (MSVC).

## Release it
- **Locally:** `tools/package_release.sh [VERSION]` makes `target/dist/pixbots-VERSION-linux-x86_64.zip`, and the Windows zip as well when
  `x86_64-pc-windows-gnu` and MinGW (`sudo apt install mingw-w64`) are installed.
- **On GitHub:** every push to `main` runs the tests and builds both zips as artifacts
  ([.github/workflows/ci.yml](.github/workflows/ci.yml)). Push a tag to publish a release with both zips attached:

      git tag v0.1.0-alpha.1 && git push origin v0.1.0-alpha.1

  This works on a private repo too: GitHub's free plan includes Actions minutes (Windows minutes count double).
- **Store art:** `tools/store/make_capsules.py` (Steam capsules and the itch.io cover from the game's key art), `tools/trailer/capture.sh` (trailer
  footage from scripted runs), `cargo run --release -p pixbots_audio --example export_wav -- OUT` (every sound and three music loops as WAV).

## For development
    tools/check.sh                         # unit tests and the determinism / perf gate
    python3 -I tools/perf_gate.py 0 --hash-only
    target/release/pixbots --scenario "until fighting; kill; until cleared; shot cleared" --shot /tmp/s.ppm   # drive the real game and photograph it
    target/release/pixbots --fx-demo vortex                                          # stage one effect: vortex, lightning, jammer, cloak, smoke, dome, vehicles
    target/release/pixbots --kpi-learn 64 --kpi-waves 20                           # does the AI that learns you actually bite? (paired seeds)

Test switches (`--shot`, `--scenario`, the benches) always play on a throwaway save. What is decided, built and open is in
the project status page (kept locally); older plans and the feature table are kept as history in a local archive.

- `crates/pixbots_sim`: the pure, deterministic simulation (waves, bots, vehicles, power-ups, the AI).
- `crates/pixbots_director`: the War Room, which learns the player across runs.
- `crates/pixbots_build`: builds, the hex garage, energy flow, meshes and tables.
- `crates/pixbots_audio`: procedural sound effects and music (no audio files).
- `crates/pixbots_app`: window, input, renderer, HUD, menus.
- `crates/pixbots_tools`: the modtools and the data checker.
- `config/`: the game's data, moddable.

Everything here is the author's; no licence is granted yet (all rights reserved).
