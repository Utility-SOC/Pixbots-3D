# Learning and the War Room: what G does, and a lightweight 3D port (design, not built)

Source read (read-only): `Pixbots-G/docs/ENEMY_AI_DESIGN.md`, `scripts/ai/` (about 7,000 lines: `SquadDirector` 1,987, `TacticGenome` 428, `StockBuildEvolution` 372, `ProfileEvolution` 199, `PlayerModel` 174, `GenePool` 204, `SquadProfileManager` 216, `SquadTemplate` 126) and `scripts/ui/WarRoomMenu.gd` (1,074).

## How G's learning works (short)
- **Goal:** keep escalating whatever the player does, with smarter builds and tactics, not bigger numbers. Scores are par-normalised (`FitnessPar`: 100 = typical for a bucket such as `role:rarity` or `squad:wave-band`).
- **Player model:** two exponentially decayed memories of damage and kills by element: recent (half-life about 2.4 waves) and slow (about 23). When they diverge, the player changed style: old counters are retired and **pressure** (0..4) eases. Pressure ratchets up when the player is barely scratched, and only feeds exploration, counter-commit chance and tactic complexity, never raw stats.
- **Evolving pools:** squad templates (role counts, size at most 10, tactic bias, formation spread), solver profiles (per role loadout doctrine), boss profiles, tactic genomes (six founding plans: swarm, synchronized strike, pincer, hammer and anvil, encircle, bait and flank, with evolving parameters), and stock builds per (template, role, rarity). Each has trials, cull thresholds, graduation and "probation" for imports.
- **Why it is a mark of success:** the escalation is the game's measure. The War Room shows what the opponent has learned about you, with evidence tiers ("safe until N trials", "at risk of culling"), threat-board rows, family trees, doctrine and boss lists. Surprising the director (a style shift) is the visible win. In the story this is the Trainer learning from the kids (beats 85, 100 and 135).
- **Sharing:** an AI profile exports as clipboard JSON or a Style Card PNG (`pixbots-aigenes-v1`). Imports are untrusted: sanitised, capped, and put on probation (`GenePool.gd`).

## Requirements from you
Players can still swap **AI profiles**, their own **unit composition**, and the **enemy unit composition**; learning stays lightweight; loading screens are fine.

## Port design: lightweight
**Rule 1: learn between waves, never inside the tick.** During a fight the sim only follows a fixed *wave plan* (data). All evolution runs at wave end (during the clear banner or the load) on a small telemetry record. Budget: under 5 ms of work per wave, state file under 200 KB, no learning on the frame path.

**Rule 2: plan as data.** A new crate `pixbots_director` (pure, no GL, no sim dependency beyond types):
`Director::next_wave(learned, wave, difficulty, seed) -> WavePlan` where a `WavePlan` is a list of squads (template ids, tactic genome id, formation spread, stock-build ids). The sim's `start_wave` takes a plan (`World::set_wave_plan`), so replays record the plan in the header and stay deterministic. No plan means today's random spawn (current default).

**Rule 3: tiny telemetry.** The sim counts per squad: damage dealt by weapon kind (4 counters), damage taken by group, time alive, kills, hits landed. Plain integers added at impact events, nothing per bot per frame.

**Rule 4: execute tactics cheaply.** A tactic is goal points around the player, replanned at 4 Hz per squad (at most 12 bots in a wave), steering through the terrain flow field that already exists (`NavGrid`). No per-bot search.

**Rule 5: learned state is local and versioned.** `learned.json` (`version`, pools, `PlayerModel`, pressure, par table). Never uploaded: the learning is local, only fiction says "the makers collect telemetry".

## War Room in 3D (stroke-font panels, garage style)
Tabs: **Threat Board** (top squads with efficacy sparkline and evidence tier), **Doctrines** (AI profiles: list, activate, import and export JSON and G's Style Card format, probation and cap rules from `GenePool`), **Compositions** (your own subunit and drone composition, and an enemy composition editor that pins or bans roles within size caps), **Pressure** (the player model: recent versus slow, shift count, "times you surprised it", next-wave forecast). Swapping a profile or composition takes effect at the next wave plan.

## Stages
A. Telemetry counters, `PlayerModel`, pressure, `WavePlan` data and `set_wave_plan`, three tactics (swarm, pincer, synchronized strike), `learned.json` save and load, with tests (determinism, caps, shift detection, budget bench).
B. War Room v1 (Threat Board, Pressure, Doctrine list with swap and import and export).
C. Composition editors (player and enemy) with size caps and the near-peer difficulty tier.
D. Tactic breeding and stock-build evolution (needs the hex solver and garage editor; the heavy part of G).

## Gimlet review
- G's system is about 7k lines of GDScript: port the core (fitness par, player model, templates, three tactics) first, roughly 1.5k lines of Rust, and leave stock-build evolution for when the solver exists.
- Near-peer scaling can feel punitive. Keep pressure visible and always show how to relieve it (change style). Tier names stay G's four (`docs/DIFFICULTY_AND_CAT.md`).
- Imported profiles are untrusted: reuse G's sanitiser and probation caps, never execute anything from them.
- The fiction (the makers collect telemetry) must stay separate from reality: nothing leaves the machine.
- Perf: add a `learn_bench` (one wave of learning on a full pool) and a wave-plan time to `tools/perf_gate.py`.
