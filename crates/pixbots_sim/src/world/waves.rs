//! Waves: starting one, spawning its bots, clearing it, the exit, extraction and capture zones.

use super::*;

impl World {
    /// Spawn the next wave: clear the previous enemies (indices 1.. are rebuilt), repair the player, place enemies around the map edge.
    fn start_wave(&mut self) {
        self.begin_wave(true);
    }

    /// Start a wave. `advance` false starts a tournament **match**: the same table at the same wave number (the wave counter does not move), against what the
    /// app has planned, with no lives, no wave score, and an end that is a kill either way (see `match_result`).
    pub(super) fn begin_wave(&mut self, advance: bool) {
        self.match_mode = !advance;
        self.match_result = None;
        // broken pieces and nests come back for the new wave
        if self.terrain.pieces != self.terrain_pristine {
            self.terrain.pieces = self.terrain_pristine.clone();
            self.terrain.generation += 1;
            self.rebuild_terrain_boxes();
        }
        // anything still lying on the table flies into the haul as the next wave starts (no loot is ever lost to a missed pickup)
        for pk in std::mem::take(&mut self.pickups) {
            self.collect(pk.drop);
        }
        if advance {
            self.director.wave += 1;
        }
        self.apply_table();
        self.director.phase = Phase::Fighting;
        self.cat = None;
        if self.director.wave <= 1 {
            self.drone_order = crate::drone::Order::Follow;
            self.spawn = self.mechs[0].pos;
            self.lives_left = if self.lives_enabled { self.difficulty.lives() + 1 } else { 0 };
        }
        self.reboot = 0;
        self.refill_shield();
        self.status.clear();
        self.dot.clear();
        self.dot_by.clear();
        self.extraction = if self.extraction_enabled && !self.match_mode && crate::extraction::is_extraction_wave(self.director.wave) {
            Some(crate::extraction::Extraction::new().with_countdown(self.extraction_countdown))
        } else {
            None
        };
        self.extract_reinf_cd = 0.0;
        self.extract_reinf_squads = 0;
        if self.director.wave <= 1 {
            self.zone_state.buffs.clear(); // a new run starts without the last one's buffs
        }
        if self.zones_enabled {
            let w = self.director.wave;
            self.zone_state.place(&self.layout, self.rng.stream("zone"), w);
        }
        if self.vents_enabled {
            let w = self.director.wave;
            self.vent_state.place(&self.layout, self.rng.stream("vent"), w);
            if let Some(secs) = self.vent_first {
                self.vent_state.set_first(secs);
            }
        }
        if self.ground_enabled {
            let w = self.director.wave;
            self.ground.place(&self.layout, self.rng.stream("ground"), w);
        }
        if crate::cat::visits(self.cat_enabled, self.director.wave, self.difficulty, self.rng.stream("event")) {
            let r = self.rng.stream("event");
            let mut at = self.layout.random_spot(r);
            for _ in 0..10 {
                if at[0].dhypot(at[1]) > 120.0 {
                    break;
                }
                at = self.layout.random_spot(r);
            }
            self.cat = Some(crate::cat::Cat::arriving(at));
        }
        // a house rule for this wave (wave 1 is always plain); drawn from its own seeded stream so replays agree
        self.director.rule =
            if self.director.wave <= 1 { TableRule::Plain } else { TableRule::ALL[self.rng.stream("rule").below(TableRule::ALL.len() as u32) as usize] };
        // no tough paint (Heavyweights) in the first five waves (the game; the user, 2026-11-29)
        if self.gentle_start && self.director.rule == TableRule::Heavyweights && self.director.wave < HEAVYWEIGHTS_FROM {
            self.director.rule = TableRule::Plain;
        }
        let keep = self.ai.iter().take_while(|a| a.is_none()).count().max(1);
        self.mechs.truncate(keep);
        self.mobility.truncate(keep);
        self.fire_cd.truncate(keep);
        self.weapons.truncate(keep);
        self.fire_held.truncate(keep);
        self.fire.truncate(keep);
        self.minds.truncate(keep);
        self.last_fire.truncate(keep);
        self.goal_fields.clear();
        self.muzzles.truncate(keep);
        self.bodies.truncate(keep);
        self.jumpjets.truncate(keep);
        self.ai.truncate(keep);
        self.ai_seq.truncate(keep);
        self.ai_noise.truncate(keep);
        self.ai_wary.truncate(keep);
        self.squad_stance.truncate(keep);
        self.squad_anchor.truncate(keep);
        self.last_seq.truncate(keep);
        self.mounts.truncate(keep);
        self.hazard_acc.truncate(keep);
        self.mount_cd.truncate(keep);
        self.scored.truncate(keep);
        self.ecloak.truncate(keep);
        self.esys.truncate(keep);
        self.shots.clear();
        self.fields.clear();
        self.pulls.clear();
        self.boss_lanes.clear();
        if let Some(b) = self.bodies[0].as_mut() {
            b.repair();
        }
        let p = &mut self.mechs[0];
        p.dead = false;
        p.toppled = false;
        p.drop = 0.0;
        p.integrity = 1.0;
        p.revision += 1;
        let player_pos = self.mechs[0].pos;
        for d in self.drones.iter_mut() {
            d.restore(player_pos);
        }
        // a fresh page of telemetry for this wave (counted at damage events; never hashed)
        self.tel = WaveTelemetry { wave: self.director.wave, player_ehp: self.bodies[0].as_ref().map_or(0.0, |b| b.max_hp()), ..Default::default() };
        self.tel_ready = false;
        self.tel_start = self.tick;
        self.hold.clear();
        self.thrown.clear();
        self.bosses.clear();
        self.vehicles.clear();
        self.powers_new_wave();
        // a carrier battle is deployed by the start itself: the clear-out above had just sunk both fleets before they could be commanded
        if self.carrier_mode {
            self.set_carrier_mode(true);
            if self.carrier_duel {
                self.set_carrier_duel(true);
                return;
            }
        }
        let templates = self.director.templates.clone();
        if templates.is_empty() {
            self.plan = None;
            return;
        }
        let count = self.director.fixed_enemies.unwrap_or_else(|| {
            if self.wave_curve {
                self.difficulty.curve_in_wave(self.director.wave)
            } else {
                self.difficulty.enemies_in_wave(self.director.wave)
            }
        });
        // enemy hit points grow with the wave at this tier, up to the cap (until the garage editor lets the player's own power grow, the cap
        // keeps waves winnable; the default tier has the cap at 1, so the default game is unchanged)
        let hp_mult = self.difficulty.wave_hp_multiplier(self.director.wave).min(self.hp_cap) * self.power_multipliers().0;
        self.spawn_wave_vehicles(hp_mult);
        self.boss_move.clear();
        self.boss_summoned.clear();
        if let Some(plan) = self.plan.take() {
            self.boss_tune = plan.boss;
            self.spawn_plan(&plan, &templates, hp_mult, player_pos);
            return;
        }
        for _ in 0..count {
            let r = self.rng.stream("spawn");
            let k = r.below(templates.len() as u32) as usize;
            // a random spot on any table, at least 200 m from the player (retry a few times)
            let mut spot = self.layout.random_spot(r);
            for _ in 0..24 {
                let (gx, gz) = self.nav.cell_of(spot[0], spot[1]);
                // far enough from the player, and on open ground (never inside a piece or wedged in a gap too narrow to leave)
                if (spot[0] - player_pos[0]).dhypot(spot[1] - player_pos[2]) > 200.0 && !self.nav.is_solid(gx, gz) {
                    break;
                }
                spot = self.layout.random_spot(r);
            }
            let yaw = (player_pos[0] - spot[0]).datan2(spot[1] - player_pos[2]); // face the player: forward is (sin yaw, -cos yaw)
            let t = &templates[k];
            let (j, hp) = self.spawn_design(k, t, spot, yaw, hp_mult, 1.0);
            if t.boss {
                self.bosses.push((j, crate::boss::BossState::new()));
            }
            self.tel.enemies.push(EnemyRecord { template: k as u16, hp, ..Default::default() });
        }
    }

    /// Put one bot of design `k` on the table as this wave's own: its hit points by `hp_mult`, its speed and aim by the difficulty, its guns, cloak, shield
    /// and size. `range` scales how far it likes to fight from. Every enemy that is built from a design comes through here. Returns its index and hit points.
    pub(super) fn spawn_design(&mut self, k: usize, t: &EnemyTemplate, spot: [f32; 2], yaw: f32, hp_mult: f32, range: f32) -> (usize, f32) {
        let hp = t.spec.cubes.iter().map(|c| c.hp).sum::<f32>() * if self.power.is_some() { hp_mult } else { hp_mult.max(1.0) };
        let mut spec = t.spec.clone();
        if (hp_mult - 1.0).abs() > 0.001 && (hp_mult > 1.001 || self.power.is_some()) {
            for c in spec.cubes.iter_mut() {
                c.hp *= hp_mult;
            }
        }
        let mut ai = self.gentle_ai(t.ai, self.director.wave);
        if range != 1.0 {
            ai.preferred_range *= range;
        }
        let j = self.add_bot(1, [spot[0], 0.0, spot[1]], yaw, &spec, t.muzzles.clone(), self.faster(t.mobility), Some(ai), (k + 1) as u16);
        self.set_mounts(j, t.mounts.clone());
        self.ecloak[j] = EnemyCloak { has: t.cloak, ..Default::default() };
        self.esys[j] = Self::enemy_sys(t, hp);
        if t.scale != 1.0 {
            self.mechs[j].scale *= t.scale;
        }
        (j, hp)
    }

    /// Spawn a wave from a director's plan. Each tactic is spawn geometry and arrival timing; the bots' own AI does the rest.
    /// Bearings in the plan are relative to the way the player's torso faces now. A spot must be open ground and far from the player, else it falls
    /// back to a random open spot (the same rule the classic spawn uses), so a plan can never wedge a bot into a piece of terrain.
    fn spawn_plan(&mut self, plan: &WavePlan, templates: &[EnemyTemplate], hp_mult: f32, player_pos: [f32; 3]) {
        let yaw0 = self.mechs[0].torso_yaw;
        // (mech index, distance to the player, top speed) of the bots of each synchronized strike, to time their arrival
        let mut sync: Vec<(usize, f32, f32)> = Vec::new();
        for (si, sq) in plan.squads.iter().enumerate() {
            let n = sq.count.max(1) as usize;
            for m in 0..n {
                // a squad's bots may be graded variants of its design: each has its own template
                let k = (sq.per_bot.get(m).copied().unwrap_or(sq.template) as usize).min(templates.len() - 1);
                let t = &templates[k];
                let r = self.rng.stream("spawn");
                let jitter = (r.next_f32() - 0.5) * sq.spread / 160.0;
                let rel = match sq.tactic {
                    Tactic::Swarm => sq.bearing + jitter,
                    Tactic::Pincer => sq.bearing + if m % 2 == 0 { 0.0 } else { std::f32::consts::PI } + jitter,
                    Tactic::SyncStrike => sq.bearing + std::f32::consts::TAU * m as f32 / n as f32,
                };
                let a = yaw0 + rel;
                let dist = 250.0 + r.next_f32() * 60.0;
                let c = self.layout.clamp_inset(player_pos[0] + a.dsin() * dist, player_pos[2] - a.dcos() * dist, self.edge_margin);
                let mut spot =
                    self.layout.clamp_inset(c[0] + (r.next_f32() - 0.5) * sq.spread * 2.0, c[1] + (r.next_f32() - 0.5) * sq.spread * 2.0, self.edge_margin);
                for _ in 0..24 {
                    let (gx, gz) = self.nav.cell_of(spot[0], spot[1]);
                    if (spot[0] - player_pos[0]).dhypot(spot[1] - player_pos[2]) > 200.0 && !self.nav.is_solid(gx, gz) {
                        break;
                    }
                    spot = self.layout.random_spot(r);
                }
                let yaw = (player_pos[0] - spot[0]).datan2(spot[1] - player_pos[2]);
                // an evolved squad fights at its genome's range
                let (j, hp) = self.spawn_design(k, t, spot, yaw, hp_mult, sq.range);
                if t.boss {
                    self.bosses.push((j, crate::boss::BossState::new()));
                }
                self.tel.enemies.push(EnemyRecord { template: k as u16, squad: si as u8, tactic: sq.tactic as u8, hp, ..Default::default() });
                if self.squad_of.len() <= j {
                    self.squad_of.resize(j + 1, None);
                }
                self.squad_of[j] = Some((si as u8, m as u8));
                if let Some(st) = sq.stance {
                    self.set_squad_tactic(j, st, [spot[0], spot[1]]);
                }
                if sq.tactic == Tactic::SyncStrike {
                    sync.push((j, (spot[0] - player_pos[0]).dhypot(spot[1] - player_pos[2]), (MAX_SPEED * t.mobility.speed).max(1.0)));
                }
            }
        }
        // a synchronized strike arrives together: the nearer bots wait for the farthest one (at most 8 seconds)
        if let Some(latest) = sync.iter().map(|(_, d, v)| d / v).fold(None, |a: Option<f32>, x| Some(a.map_or(x, |b| b.max(x)))) {
            self.hold.resize(self.mechs.len(), 0);
            for (j, d, v) in sync {
                self.hold[j] = (((latest - d / v) * 60.0).max(0.0) as u32).min(480);
            }
        }
    }

    /// Give the next wave a plan (from the director). It is used once, when the wave starts; with none, waves are the classic random ones.
    pub fn set_wave_plan(&mut self, plan: Option<WavePlan>) {
        self.plan = plan;
    }

    pub fn pending_plan(&self) -> Option<&WavePlan> {
        self.plan.as_ref()
    }

    /// Shorten the next extraction countdown (screenshots and tests).
    pub fn set_extraction_countdown(&mut self, secs: f32) {
        self.extraction_countdown = Some(secs);
    }

    /// Set the interval (seconds) between reinforcement squads while the extraction marker is open (P2.9).
    pub fn set_extraction_reinforcement_interval(&mut self, secs: f32) {
        self.extract_reinf_interval = secs.max(0.1);
    }

    /// Use the game's wave sizes (1 up to wave 5, 2 to wave 10, 3 rising to 10 at wave 20, 10 after) when no fixed count is set. The game turns it on; benches and tests leave it off.
    pub fn set_wave_curve(&mut self, on: bool) {
        self.wave_curve = on;
    }

    /// Start a tournament match (the app has set the templates and the plan): the wave counter does not move, there are no lives, and it ends on a kill.
    pub fn start_match(&mut self) {
        self.begin_wave(false);
    }

    /// How the last match ended (`Some(true)` the player won) and whether one is being fought.
    pub fn match_state(&self) -> (bool, Option<bool>) {
        (self.match_mode && self.match_result.is_none() && self.director.phase == Phase::Fighting, self.match_result)
    }

    /// Hold the breather open (a tournament runs in it) or let the next wave come on after the usual breather. The match ends hold it by itself.
    pub fn set_wave_hold(&mut self, hold: bool) {
        self.garage_hold = hold;
        if !hold {
            self.match_mode = false;
            self.match_result = None;
            self.wave_gap_ticks = (WAVE_GAP_SECONDS * TICK_HZ as f32) as u32;
        }
    }

    /// Continuous waves (the game turns them on; benches and tests leave them off). Extraction waves are not used while they are on: the optional exit replaces them.
    pub fn set_continuous(&mut self, on: bool) {
        self.continuous = on;
        if !on {
            self.exit_marker = None;
            self.garage_hold = false;
            self.wave_gap_ticks = 0;
        }
    }

    /// Turn extraction waves on (the game does).
    pub fn set_extraction_enabled(&mut self, on: bool) {
        self.extraction_enabled = on;
        if !on {
            self.extraction = None;
        }
    }

    pub fn set_zones_enabled(&mut self, on: bool) {
        self.zones_enabled = on;
        if !on {
            self.zone_state = crate::zones::Zones::default();
        }
    }

    /// Begin the run at `wave` (the next wave started is `wave`): for tests and screenshots.
    pub fn set_start_wave(&mut self, wave: u32) {
        self.director.wave = wave.saturating_sub(1);
    }

    /// A saved run picks up where it was: its score and the lives it had left (`--continue`; before the first wave starts).
    pub fn restore_progress(&mut self, score: u32, lives: u32) {
        self.director.score = score;
        if self.lives_enabled {
            self.lives_left = lives.max(1);
        }
    }

    pub fn zones(&self) -> &crate::zones::Zones {
        &self.zone_state
    }

    /// Debug aid: destroy every enemy now (their loot drops on the next tick).
    pub fn debug_kill_enemies(&mut self) {
        for m in self.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        for v in self.vehicles.iter_mut().filter(|v| v.team != 0) {
            v.alive = false;
        }
    }

    /// The core comes back at the spawn point with the body repaired; the wave carries on.
    fn reboot_player(&mut self) {
        if let Some(b) = self.bodies[0].as_mut() {
            b.repair();
        }
        let spawn = self.spawn;
        self.shots.retain(|s| s.owner == 0); // enemy shots already in the air do not greet the new core
        let p = &mut self.mechs[0];
        p.pos = spawn;
        p.vel = [0.0, 0.0];
        p.vel_y = 0.0;
        p.dead = false;
        p.toppled = false;
        p.drop = 0.0;
        p.integrity = 1.0;
        p.fuel = 1.0;
        p.revision += 1;
        self.grace = GRACE_TICKS;
        if let Some(s) = self.status.get_mut(0) {
            *s = crate::status::Status::default();
        }
        self.limb_gone = [0; 4];
        let at = p.pos;
        self.refill_shield();
        for d in self.drones.iter_mut() {
            d.restore(at);
        }
    }

    pub(super) fn update_director(&mut self, confirm_pressed: bool) {
        match self.director.phase {
            Phase::Ready | Phase::Cleared => {
                if confirm_pressed {
                    self.garage_hold = false;
                    self.start_wave();
                } else if self.continuous && self.director.phase == Phase::Cleared && !self.garage_hold {
                    // continuous waves: the breather runs out and the next wave starts by itself
                    self.wave_gap_ticks = self.wave_gap_ticks.saturating_sub(1);
                    if self.wave_gap_ticks == 0 {
                        self.start_wave();
                    }
                }
            }
            Phase::GameOver => {
                if confirm_pressed {
                    self.exit_marker = None;
                    self.garage_hold = false;
                    self.director.wave = 0;
                    self.director.score = 0;
                    self.director.kills = 0;
                    self.start_wave();
                }
            }
            Phase::Fighting => {
                // award each newly destroyed enemy once
                for j in 1..self.mechs.len() {
                    if self.mechs[j].dead && !self.scored[j] && self.mechs[j].team != self.mechs[0].team && self.mechs[j].kind != SWARM_KIND {
                        self.scored[j] = true;
                        if let Some(r) = self.tel.enemies.get_mut(j - 1) {
                            r.killed = true;
                            self.tel.kills_by_weapon[r.last_hit as usize] += 1;
                        }
                        self.director.kills += 1;
                        self.director.score = award_kill(self.director.score, self.director.wave);
                        self.shed_loot(j);
                        // a power-up, sometimes (a boss: two, always)
                        let at = self.mechs[j].pos;
                        if self.director.templates.get((self.mechs[j].kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss) {
                            self.roll_power_drop(at, 1.0);
                            self.roll_power_drop([at[0] + 12.0, at[1], at[2]], 1.0);
                        } else {
                            self.roll_power_drop(at, world_vehicles::POWER_DROP_CHANCE);
                        }
                    }
                }
                for j in 1..self.mechs.len() {
                    if !self.mechs[j].dead {
                        if let Some(r) = self.tel.enemies.get_mut(j - 1) {
                            r.alive_ticks += 1;
                        }
                    }
                }
                if self.match_mode && self.mechs[0].dead {
                    // a tournament match is decided by a kill: the player's core going is the match lost, with no lives and no reboot
                    self.match_result = Some(false);
                    self.director.phase = Phase::Cleared;
                    self.garage_hold = true;
                    self.stand_down_enemies();
                    self.tel.died = true;
                    self.tel.ticks = self.tick - self.tel_start;
                    self.tel_ready = true;
                } else if self.match_mode && self.mechs.len() > 1 && self.enemies_left() == 0 {
                    self.match_result = Some(true);
                    self.director.phase = Phase::Cleared;
                    self.garage_hold = true;
                    self.tel.ticks = self.tick - self.tel_start;
                    self.tel_ready = true;
                } else if self.reboot > 0 {
                    self.reboot -= 1;
                    if self.reboot == 0 {
                        self.reboot_player();
                    }
                } else if self.mechs[0].dead && self.lives_enabled && self.lives_left > 1 {
                    self.lives_left -= 1;
                    self.reboot = REBOOT_TICKS;
                    self.tel.died = true;
                } else if self.mechs[0].dead {
                    self.lives_left = 0;
                    self.director.phase = Phase::GameOver;
                    self.tel.died = true;
                    self.tel.ticks = self.tick - self.tel_start;
                    self.tel_ready = true;
                } else if self.mechs.len() > 1 && self.enemies_left() == 0 && !self.hold_open && self.cat.is_none_or(|c| c.toy == 0) {
                    // (the wave is not over while Major Tom is still playing with his kill)
                    self.wave_cleared();
                }
            }
        }
    }

    /// Grace after a reboot. (Lost arms and legs no longer grow back mid-wave, 2026-11-28, the user: "the tabletop game is not going to let you
    /// repair your mech mid match"; a disarmed bot shoves instead, `melee`. They come back with a new life or in the garage.)
    pub(super) fn step_reboots(&mut self) {
        self.grace = self.grace.saturating_sub(1);
    }

    /// A wave ended with enemies still standing (the player took the exit, or lost a tournament match): they stop. Every enemy is gone and every shot, shell and
    /// vortex of theirs with it, so nothing shoots at the player in the garage or on the board that follows. (No score and no loot: they were not killed.)
    pub(super) fn stand_down_enemies(&mut self) {
        for j in 1..self.mechs.len() {
            self.mechs[j].dead = true;
            self.scored[j] = true; // already settled: the kill loop must not count them or drop their loot
        }
        self.shots.retain(|s| s.owner == 0);
        self.mortars.retain(|m| m.owner == 0);
        self.naval_shells.retain(|s| s.owner as usize == FRIENDLY_VEHICLE as usize);
        self.fields.retain(|f| f.owner == 0);
    }

    /// Continuous waves: the optional exit. Reaching it (in a wave or in the breather) opens the garage and holds it open until Confirm.
    pub(super) fn step_exit(&mut self) {
        let Some(m) = self.exit_marker else { return };
        if !self.continuous || !matches!(self.director.phase, Phase::Fighting | Phase::Cleared) {
            return;
        }
        let p = &self.mechs[0];
        if p.dead || (p.pos[0] - m[0]).dhypot(p.pos[2] - m[1]) > crate::extraction::MARKER_RADIUS {
            return;
        }
        self.exit_marker = None;
        if self.director.phase == Phase::Fighting {
            // out of a wave in progress: the way out was the objective, as on an extraction wave
            self.director.score = award_wave(self.director.score, self.director.wave);
            self.director.phase = Phase::Cleared;
            self.tel.ticks = self.tick - self.tel_start;
            self.tel_ready = true;
            self.stand_down_enemies();
        }
        self.garage_hold = true;
    }

    /// A way-out marker stands where the bot can walk to it: off the water and out of the pieces (2026-11-27: one landed in the sea and the
    /// player could not get out). The nav grid already counts both as closed.
    pub(super) fn marker_on_ground(&self, m: [f32; 2]) -> [f32; 2] {
        let closed = self.terrain.water_at(m[0], m[1])
            || self.terrain.pieces.iter().any(|p| p.class.solid() && p.covers(m[0], m[1], crate::extraction::MARKER_RADIUS * 0.5));
        if !closed {
            return m;
        }
        self.nav.nearest_open(m[0], m[1], 40).unwrap_or(m)
    }

    pub(super) fn step_extraction(&mut self) {
        if self.director.phase != Phase::Fighting {
            return;
        }
        let Some(mut e) = self.extraction else { return };
        let p = self.mechs[0];
        let at = [p.pos[0], p.pos[2]];
        let had = e.marker.is_some();
        e.step(DT, &self.layout, self.rng.stream("extract"), at);
        if !had {
            e.marker = e.marker.map(|m| self.marker_on_ground(m));
        }
        let done = !p.dead && e.reached(at);
        self.extraction = Some(e);
        if done {
            // the wave ends with the enemies still standing: the way out was the objective
            self.extraction = None;
            self.stand_down_enemies();
            self.wave_cleared();
            return;
        }
        if let Some(marker) = e.marker {
            if self.extract_reinf_squads < crate::extraction::MAX_REINFORCEMENT_SQUADS && !self.director.templates.is_empty() && !self.match_mode {
                self.extract_reinf_cd += DT;
                if self.extract_reinf_cd >= self.extract_reinf_interval {
                    self.extract_reinf_cd -= self.extract_reinf_interval;
                    self.extract_reinf_squads += 1;
                    self.spawn_extraction_reinforcements(marker);
                }
            }
        }
    }

    /// Spawn a replacement squad of up to 2 non-boss bots at the table edge farthest from `marker` (P2.9).
    fn spawn_extraction_reinforcements(&mut self, marker: [f32; 2]) {
        let templates = self.director.templates.clone();
        if templates.is_empty() {
            return;
        }
        let non_boss: Vec<usize> = templates.iter().enumerate().filter(|(_, t)| !t.boss).map(|(i, _)| i).collect();
        let pool = if non_boss.is_empty() { (0..templates.len()).collect::<Vec<_>>() } else { non_boss };
        let [hx, hz] = self.layout.half_extents();
        let inset = self.edge_margin.max(24.0);
        let fx = if marker[0] >= 0.0 { -hx + inset } else { hx - inset };
        let fz = if marker[1] >= 0.0 { -hz + inset } else { hz - inset };
        let base = self.layout.clamp_inset(fx, fz, self.edge_margin);
        let player_pos = self.mechs[0].pos;
        let hp_mult = self.difficulty.wave_hp_multiplier(self.director.wave).min(self.hp_cap) * self.power_multipliers().0;
        for m in 0..2usize {
            let r = self.rng.stream("extract_reinf");
            let idx = pool[(r.next_u64() as usize) % pool.len()];
            let t = &templates[idx];
            let raw = self.layout.clamp_inset(
                base[0] + (m as f32 - 0.5) * 24.0 + (r.next_f32() - 0.5) * 16.0,
                base[1] + (r.next_f32() - 0.5) * 16.0,
                self.edge_margin,
            );
            let spot = self.nav.nearest_open(raw[0], raw[1], 40).unwrap_or(raw);
            let yaw = (player_pos[0] - spot[0]).datan2(spot[1] - player_pos[2]);
            self.spawn_design(idx, t, spot, yaw, hp_mult, 1.0);
        }
    }

    /// A wave won (every enemy down, or the extraction marker reached): score it, end the telemetry, and with continuous waves start the
    /// breather and offer the garage exit every `GARAGE_EVERY` waves. Every way of winning a wave comes through here.
    fn wave_cleared(&mut self) {
        self.vehicles.retain(|v| v.team == 0); // the enemy's aircraft go home
        self.director.score = award_wave(self.director.score, self.director.wave);
        self.director.phase = Phase::Cleared;
        self.tel.ticks = self.tick - self.tel_start;
        self.tel_ready = true;
        if self.continuous {
            self.garage_hold = false;
            self.wave_gap_ticks = (WAVE_GAP_SECONDS * TICK_HZ as f32) as u32;
            let wave = self.director.wave;
            if self.exit_marker.is_some() && wave >= self.exit_expires {
                self.exit_marker = None; // the offer lasted until this wave was cleared
            }
            if wave.is_multiple_of(GARAGE_EVERY) {
                let from = [self.mechs[0].pos[0], self.mechs[0].pos[2]];
                let m = crate::extraction::pick_marker(&self.layout, self.rng.stream("extract"), from);
                self.exit_marker = Some(self.marker_on_ground(m));
                self.exit_expires = wave + 1;
            }
        }
    }

    /// Capture rings and their buffs, one tick: progress, grants, expiry, and the regeneration buff mending the player's body.
    pub(super) fn step_zones(&mut self) {
        if self.zone_state.is_empty() {
            return;
        }
        if self.director.phase != Phase::Fighting {
            self.zone_state.zones.clear(); // the rings go when the wave does; the buffs keep running out
        }
        let alive = !self.mechs[0].dead;
        let at = alive.then_some(self.mechs[0].pos);
        let enemy_pos: Vec<[f32; 3]> =
            self.mechs.iter().enumerate().filter(|(j, m)| !m.dead && self.ai.get(*j).and_then(|a| a.as_ref()).is_some()).map(|(_, m)| m.pos).collect();
        self.zone_state.step_with_enemies(at, &enemy_pos, DT);
        let regen = self.zone_state.regen_per_second();
        if regen > 0.0 && alive {
            if let Some(b) = self.bodies[0].as_mut() {
                let amount = b.max_hp() * regen * DT;
                self.heal_body(0, amount);
            }
        }
        if self.zones_enabled && self.zone_state.zones.iter().any(|z| z.owner == crate::zones::ZoneOwner::Enemy) {
            for j in 1..self.mechs.len() {
                if !self.mechs[j].dead && self.ai.get(j).and_then(|a| a.as_ref()).is_some() && self.zone_state.enemy_buff_at(self.mechs[j].pos) {
                    if let Some(b) = self.bodies.get_mut(j).and_then(|b| b.as_mut()) {
                        let amount = b.max_hp() * crate::zones::ENEMY_REGEN_PER_SEC * DT;
                        self.heal_body(j, amount);
                    }
                }
            }
        }
    }
}
