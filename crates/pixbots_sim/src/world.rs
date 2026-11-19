//! The authoritative world. P0 holds only player mechs with decoupled legs/torso movement so the tick, commands,
//! hashing, replay and perf harness are real from day one. Combat, enemies and the hex framework arrive in later phases.

use crate::command::{PlayerCommand, BTN_BRAKE, BTN_CONFIRM, BTN_CRUISE, BTN_CURSOR, BTN_FIRE_1, BTN_TORSO_LOCK};
use crate::game::{award_kill, award_wave, enemies_in_wave, Director, EnemyTemplate, GameView, Phase};
use crate::ai::{command_for, AiParams};
use crate::body::{Body, BodySpec, Cell, GROUP_LEGS, GROUP_TORSO};
use crate::projectile::{env_hit, pillars, ray_distance, Pillar, Shot, MAX_SHOTS, MAX_WEAPON_RANGE, SHOT_SPEED, SHOT_TTL};
use crate::hash::StateHasher;
use crate::rng::SimRng;

pub const TICK_HZ: u32 = 60;
pub const DT: f32 = 1.0 / TICK_HZ as f32;

// Units: 1 world unit = 1 metre. A mech is ~11 m tall (a 28 mm figure at 1 table-mm = 0.4 m).
pub const MAX_SPEED: f32 = 18.0; // m/s
/// Engine-power lever: how fast W/S move it (per second), and how far back it can go (fraction of top speed).
const LEVER_RATE: f32 = 0.7;
const REVERSE_MAX: f32 = 0.4;
const ACCEL: f32 = 40.0; // m/s^2, deliberately snappier than MechWarrior
const LEG_TURN_RATE: f32 = 1.6; // rad/s at full stick
/// Torso pivot: the mouse moves an aim point; the torso chases it with a top turn rate and limited angular acceleration
/// (both scaled by the bot's mobility), braking early so it settles without overshoot. Heavy bots feel heavy.
const TORSO_MAX_RATE: f32 = 3.2; // rad/s, unencumbered
const TORSO_ACCEL: f32 = 16.0; // rad/s^2, unencumbered
/// How far the aim point may lead the torso (a twist limit): the torso never falls further behind than this.
const MAX_AIM_LEAD: f32 = 0.8; // rad (about 46 degrees: the reticle can travel nearly to the screen edges, no further)
/// Vertical aim limits (radians): look down a little, up more (like a head and torso tilt).
const PITCH_MIN: f32 = -0.45;
const PITCH_MAX: f32 = 0.70;
const PITCH_RATE_SCALE: f32 = 0.8;
/// Dummy weapon: one volley (all muzzles) every FIRE_INTERVAL seconds while the fire button is held; shots converge on the aim point.
const FIRE_INTERVAL: f32 = 0.16;
/// Shots converge where the aim ray hits something (so the reticle shows where they land at any range). Closer than MIN_CONVERGE the barrels
/// would have to cross, so they converge at MIN_CONVERGE instead; with nothing hit they converge at MAX_CONVERGE = the weapon's maximum range, where the shots expire (no crossing before that).
/// Dummy damage per shot to the cube it hits (real weapon damage comes from the hex framework later).
const SHOT_DAMAGE: f32 = 22.0;
const MIN_CONVERGE: f32 = 25.0;
const MAX_CONVERGE: f32 = MAX_WEAPON_RANGE;
/// Table 8 ft x 4 ft = 2438 x 1219 mm = ~975 x 488 m.
pub const TABLE_HALF_X: f32 = 487.5;
pub const TABLE_HALF_Z: f32 = 243.8;

/// The map: `tables_x` x `tables_z` tables pushed together (1 x 1 is a single 8 ft x 4 ft table; later maps can be three or four tables).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapLayout {
    pub tables_x: u32,
    pub tables_z: u32,
}

impl MapLayout {
    pub const SINGLE: MapLayout = MapLayout { tables_x: 1, tables_z: 1 };

    pub fn new(tables_x: u32, tables_z: u32) -> MapLayout {
        MapLayout { tables_x: tables_x.clamp(1, 8), tables_z: tables_z.clamp(1, 8) }
    }

    /// Half the playable size in metres: x, z.
    pub fn half_extents(&self) -> [f32; 2] {
        [TABLE_HALF_X * self.tables_x as f32, TABLE_HALF_Z * self.tables_z as f32]
    }
}

/// Scales on the base movement constants (1.0 = unencumbered). Set once per bot from its build (weight vs torso capacity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mobility {
    pub speed: f32,
    pub accel: f32,
    pub turn: f32,
}

impl Default for Mobility {
    fn default() -> Self {
        Mobility { speed: 1.0, accel: 1.0, turn: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct MechState {
    pub pos: [f32; 3],
    pub vel: [f32; 2],
    pub leg_yaw: f32,
    pub torso_yaw: f32,
    /// Where the player is pointing (mouse). The torso chases this; renderers can draw it as an aim marker.
    pub aim_yaw: f32,
    pub torso_vel: f32,
    /// Vertical aim point and the torso's tilt chasing it (radians, positive = up).
    pub aim_pitch: f32,
    pub torso_pitch: f32,
    pub pitch_vel: f32,
    /// Engine-power lever (-REVERSE_MAX..1): the speed setting the bot holds in cruise mode.
    pub lever: f32,
    /// Distance along the aim ray to what it hits (clamped to MIN_CONVERGE..MAX_CONVERGE): where shots converge and the reticle sits.
    pub aim_range: f32,
    /// 0 = player side, 1 = enemies. Shots never hurt their own team.
    pub team: u8,
    /// The bot's core was destroyed (or too little is left): it stops moving and firing and stays as a wreck.
    pub dead: bool,
    /// Remaining hit points of the body as a fraction (1 = untouched).
    pub integrity: f32,
    /// Which enemy template this bot was built from (0 = the player's own build, n = template n-1); clients pick the mesh from it.
    pub kind: u16,
    /// Bumped when the body is repaired, so clients clear their record of destroyed cubes.
    pub revision: u32,
}

/// A shot that hit a bot's cube this tick (for sparks, and for destroyed cubes: debris and a mesh update).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyHit {
    pub mech: u8,
    pub pos: [f32; 3],
    /// The cube that broke, as (group, cell), if this hit destroyed it.
    pub destroyed: Option<(u8, Cell)>,
}

/// What a client needs to draw a frame. Plain data, cloneable, sendable.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub tick: u32,
    pub mechs: Vec<MechState>,
    /// Live shots, plus this tick's one-off events (muzzle flashes and impacts) for cosmetic effects.
    pub shots: Vec<Shot>,
    pub flashes: Vec<[f32; 3]>,
    pub impacts: Vec<[f32; 3]>,
    pub hits: Vec<BodyHit>,
    pub game: GameView,
    /// Half the playable size (x, z) in metres, for the renderer's floor, culling and far plane.
    pub extents: [f32; 2],
}

pub struct World {
    tick: u32,
    rng: SimRng,
    mechs: Vec<MechState>,
    mobility: Vec<Mobility>,
    shots: Vec<Shot>,
    fire_cd: Vec<f32>,
    fire_held: Vec<bool>,
    /// Muzzle positions per mech in bot-local metres (set from the build's weapon mounts).
    muzzles: Vec<Vec<[f32; 3]>>,
    pillars: Vec<Pillar>,
    layout: MapLayout,
    bodies: Vec<Option<Body>>,
    director: Director,
    confirm_prev: bool,
    scored: Vec<bool>,
    ai: Vec<Option<AiParams>>,
    ai_seq: Vec<u32>,
    ai_noise: Vec<(f32, f32)>,
    hits: Vec<BodyHit>,
    flashes: Vec<[f32; 3]>,
    impacts: Vec<[f32; 3]>,
    /// Last sequence number applied per player, for ordering checks.
    last_seq: Vec<u32>,
}

/// Weighted chase of `angle` toward `aim`: velocity-limited, acceleration-limited, braking early so it settles without overshoot.
fn chase(angle: &mut f32, vel: &mut f32, aim: f32, max_rate: f32, acc: f32) {
    let err = aim - *angle;
    let want = err.signum() * max_rate.min((2.0 * 0.6 * acc * err.abs()).sqrt());
    *vel += (want - *vel).clamp(-acc * DT, acc * DT);
    *angle += *vel * DT;
    if err.abs() < 1e-3 && vel.abs() < 0.05 {
        *angle = aim;
        *vel = 0.0;
    }
}

/// Horizontal (x, z) distance from a point to the segment p0 -> p1.
fn seg_distance_xz(p0: [f32; 3], p1: [f32; 3], q: [f32; 3]) -> f32 {
    let (dx, dz) = (p1[0] - p0[0], p1[2] - p0[2]);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 1e-9 { (((q[0] - p0[0]) * dx + (q[2] - p0[2]) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cz) = (p0[0] + dx * t, p0[2] + dz * t);
    ((q[0] - cx).powi(2) + (q[2] - cz).powi(2)).sqrt()
}

impl World {
    pub fn new(seed: u64, players: usize) -> Self {
        Self::with_layout(seed, players, MapLayout::SINGLE)
    }

    pub fn with_layout(seed: u64, players: usize, layout: MapLayout) -> Self {
        let mut mechs = Vec::with_capacity(players);
        for i in 0..players {
            mechs.push(MechState { pos: [i as f32 * 20.0, 0.0, 0.0], aim_range: 150.0, integrity: 1.0, ..Default::default() });
        }
        Self { tick: 0, rng: SimRng::new(seed), mechs, mobility: vec![Mobility::default(); players], shots: Vec::with_capacity(MAX_SHOTS), fire_cd: vec![0.0; players], fire_held: vec![false; players], muzzles: vec![vec![[-6.0, 14.0, -6.0], [6.0, 14.0, -6.0]]; players], pillars: pillars(layout.tables_x, layout.tables_z), layout, bodies: vec![None; players], director: Director::default(), confirm_prev: false, scored: vec![false; players], ai: vec![None; players], ai_seq: vec![0; players], ai_noise: vec![(0.0, 0.0); players], hits: Vec::new(), flashes: Vec::new(), impacts: Vec::new(), last_seq: vec![0; players] }
    }

    pub fn tick_number(&self) -> u32 {
        self.tick
    }

    pub fn mechs(&self) -> &[MechState] {
        &self.mechs
    }

    /// Give an existing mech a body (cubes with hit points), e.g. the player's.
    pub fn set_body(&mut self, player: usize, spec: &BodySpec) {
        if let Some(slot) = self.bodies.get_mut(player) {
            *slot = Some(Body::from_spec(spec));
        }
    }

    /// Add another bot (an enemy, say) and return its index.
    pub fn add_bot(&mut self, team: u8, pos: [f32; 3], yaw: f32, spec: &BodySpec, muzzles: Vec<[f32; 3]>, mobility: Mobility, ai: Option<AiParams>, kind: u16) -> usize {
        self.mechs.push(MechState { pos, leg_yaw: yaw, torso_yaw: yaw, aim_yaw: yaw, aim_range: 150.0, integrity: 1.0, team, kind, ..Default::default() });
        self.scored.push(false);
        self.mobility.push(mobility);
        self.fire_cd.push(0.0);
        self.fire_held.push(false);
        self.muzzles.push(muzzles);
        self.bodies.push(Some(Body::from_spec(spec)));
        self.ai.push(ai);
        self.ai_seq.push(0);
        self.ai_noise.push((0.0, 0.0));
        self.last_seq.push(0);
        self.mechs.len() - 1
    }

    pub fn set_templates(&mut self, templates: Vec<EnemyTemplate>) {
        self.director.templates = templates;
    }

    pub fn director(&self) -> &Director {
        &self.director
    }

    fn enemies_left(&self) -> u32 {
        self.mechs.iter().skip(1).filter(|m| m.team != self.mechs[0].team && !m.dead).count() as u32
    }

    /// Spawn the next wave: clear the previous enemies (indices 1.. are rebuilt), repair the player, place enemies around the map edge.
    fn start_wave(&mut self) {
        self.director.wave += 1;
        self.director.phase = Phase::Fighting;
        self.mechs.truncate(1);
        self.mobility.truncate(1);
        self.fire_cd.truncate(1);
        self.fire_held.truncate(1);
        self.muzzles.truncate(1);
        self.bodies.truncate(1);
        self.ai.truncate(1);
        self.ai_seq.truncate(1);
        self.ai_noise.truncate(1);
        self.last_seq.truncate(1);
        self.scored.truncate(1);
        self.shots.clear();
        if let Some(b) = self.bodies[0].as_mut() {
            b.repair();
        }
        let p = &mut self.mechs[0];
        p.dead = false;
        p.integrity = 1.0;
        p.revision += 1;
        let player_pos = self.mechs[0].pos;
        let half = self.layout.half_extents();
        let templates = self.director.templates.clone();
        if templates.is_empty() {
            return;
        }
        let count = enemies_in_wave(self.director.wave);
        for _ in 0..count {
            let r = self.rng.stream("spawn");
            let k = r.below(templates.len() as u32) as usize;
            // a random spot on a ring at 80% of the map, at least 200 m from the player (retry a few times)
            let mut spot = [0.0f32, 0.0];
            for _ in 0..8 {
                let a = r.next_f32() * std::f32::consts::TAU;
                spot = [a.cos() * half[0] * 0.8, a.sin() * half[1] * 0.8];
                if (spot[0] - player_pos[0]).hypot(spot[1] - player_pos[2]) > 200.0 {
                    break;
                }
            }
            let yaw = (-spot[0]).atan2(spot[1]); // face the map centre: forward is (sin yaw, -cos yaw)
            let t = &templates[k];
            self.add_bot(1, [spot[0], 0.0, spot[1]], yaw, &t.spec, t.muzzles.clone(), t.mobility, Some(t.ai), (k + 1) as u16);
        }
    }

    fn update_director(&mut self, confirm_pressed: bool) {
        match self.director.phase {
            Phase::Ready | Phase::Cleared => {
                if confirm_pressed {
                    self.start_wave();
                }
            }
            Phase::GameOver => {
                if confirm_pressed {
                    self.director.wave = 0;
                    self.director.score = 0;
                    self.director.kills = 0;
                    self.start_wave();
                }
            }
            Phase::Fighting => {
                // award each newly destroyed enemy once
                for j in 1..self.mechs.len() {
                    if self.mechs[j].dead && !self.scored[j] && self.mechs[j].team != self.mechs[0].team {
                        self.scored[j] = true;
                        self.director.kills += 1;
                        self.director.score = award_kill(self.director.score, self.director.wave);
                    }
                }
                if self.mechs[0].dead {
                    self.director.phase = Phase::GameOver;
                } else if self.mechs.len() > 1 && self.enemies_left() == 0 {
                    self.director.score = award_wave(self.director.score, self.director.wave);
                    self.director.phase = Phase::Cleared;
                }
            }
        }
    }

    pub fn body(&self, i: usize) -> Option<&Body> {
        self.bodies.get(i).and_then(|b| b.as_ref())
    }

    pub fn set_muzzles(&mut self, player: usize, m: Vec<[f32; 3]>) {
        if let Some(slot) = self.muzzles.get_mut(player) {
            *slot = m;
        }
    }

    pub fn set_mobility(&mut self, player: usize, m: Mobility) {
        if let Some(slot) = self.mobility.get_mut(player) {
            *slot = m;
        }
    }

    pub fn rng_mut(&mut self) -> &mut SimRng {
        &mut self.rng
    }

    /// Advance one fixed step. `commands` are this tick's inputs, applied in slice order.
    pub fn tick(&mut self, commands: &[PlayerCommand]) {
        // Players that sent nothing this tick coast to a stop with zeroed input.
        let n = self.mechs.len();
        self.flashes.clear();
        self.impacts.clear();
        self.hits.clear();
        for h in self.fire_held.iter_mut() {
            *h = false;
        }
        // AI-controlled bots emit their commands first, then the external (player) commands; all go through the same step.
        let mut ai_cmds: Vec<PlayerCommand> = Vec::new();
        for i in 0..n {
            if let Some(p) = self.ai[i] {
                if self.mechs[i].dead {
                    continue;
                }
                if self.tick % 20 == (i as u32 * 7) % 20 {
                    let r = self.rng.stream("ai");
                    self.ai_noise[i] = ((r.next_f32() - 0.5) * 2.0 * p.aim_noise, (r.next_f32() - 0.5) * p.aim_noise);
                }
                self.ai_seq[i] += 1;
                ai_cmds.push(command_for(&self.mechs, i, &p, self.tick, self.ai_noise[i], self.ai_seq[i]));
            }
        }
        let mut used = [false; 64];
        for c in ai_cmds.iter().chain(commands.iter()) {
            let i = c.player as usize;
            if i >= n || i >= 64 {
                continue;
            }
            if c.seq != 0 && c.seq <= self.last_seq[i] {
                continue; // stale or duplicate command
            }
            self.last_seq[i] = c.seq;
            used[i] = true;
            self.step_mech(i, *c);
        }
        for i in 0..n.min(64) {
            if !used[i] {
                self.step_mech(i, PlayerCommand { player: i as u8, ..Default::default() });
            }
        }
        self.update_aim_ranges();
        self.fire_and_step_shots();
        let confirm_now = commands.iter().any(|c| c.player == 0 && c.buttons & BTN_CONFIRM != 0);
        let confirm_pressed = confirm_now && !self.confirm_prev;
        self.confirm_prev = confirm_now;
        self.update_director(confirm_pressed);
        self.tick += 1;
    }

    fn update_aim_ranges(&mut self) {
        for i in 0..self.mechs.len() {
            let m = self.mechs[i];
            let chest = [m.pos[0], m.pos[1] + 12.0, m.pos[2]];
            let (sy, cy) = m.aim_yaw.sin_cos();
            let (sp, cp) = m.aim_pitch.sin_cos();
            let dir = [sy * cp, sp, -cy * cp];
            let hit = ray_distance(chest, dir, MAX_CONVERGE, &self.pillars).unwrap_or(MAX_CONVERGE);
            self.mechs[i].aim_range = hit.clamp(MIN_CONVERGE, MAX_CONVERGE);
        }
    }

    /// Dummy weapons: volleys while fire is held (no recoil on the shooter), then advance every shot with swept hit tests.
    fn fire_and_step_shots(&mut self) {
        for i in 0..self.mechs.len() {
            self.fire_cd[i] = (self.fire_cd[i] - DT).max(0.0);
            if self.fire_held[i] && !self.mechs[i].dead && self.fire_cd[i] <= 0.0 {
                self.fire_cd[i] = FIRE_INTERVAL;
                let m = self.mechs[i];
                let chest = [m.pos[0], m.pos[1] + 12.0, m.pos[2]];
                let (sy, cy) = m.aim_yaw.sin_cos();
                let (sp, cp) = m.aim_pitch.sin_cos();
                let aim = [sy * cp, sp, -cy * cp];
                let r = m.aim_range;
                let target = [chest[0] + aim[0] * r, chest[1] + aim[1] * r, chest[2] + aim[2] * r];
                let (st, ct) = m.torso_yaw.sin_cos();
                for local in self.muzzles[i].clone() {
                    // arms ride with the torso: rotate the bot-local muzzle by the torso yaw
                    let pos = [m.pos[0] + local[0] * ct - local[2] * st, m.pos[1] + local[1], m.pos[2] + local[0] * st + local[2] * ct];
                    let d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
                    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
                    if self.shots.len() >= MAX_SHOTS {
                        self.shots.remove(0);
                    }
                    self.shots.push(Shot { pos, vel: [d[0] / len * SHOT_SPEED, d[1] / len * SHOT_SPEED, d[2] / len * SHOT_SPEED], ttl: SHOT_TTL, owner: i as u8 });
                    self.flashes.push(pos);
                }
            }
        }
        let mut k = 0;
        while k < self.shots.len() {
            let sh = self.shots[k];
            let p0 = sh.pos;
            let p1 = [p0[0] + sh.vel[0] * DT, p0[1] + sh.vel[1] * DT, p0[2] + sh.vel[2] * DT];
            self.shots[k].ttl -= DT;
            let env_t = env_hit(p0, p1, &self.pillars);
            // earliest hit on a living enemy bot's cubes
            let mut body_hit: Option<(usize, usize, f32)> = None; // (mech, cube, t)
            let team = self.mechs.get(sh.owner as usize).map(|m| m.team).unwrap_or(0);
            for j in 0..self.mechs.len() {
                if j == sh.owner as usize || self.mechs[j].dead || self.mechs[j].team == team {
                    continue;
                }
                let Some(body) = &self.bodies[j] else { continue };
                let m = self.mechs[j];
                // reject shots whose segment stays well away from this bot
                if seg_distance_xz(p0, p1, m.pos) > 24.0 || p0[1].min(p1[1]) > 40.0 {
                    continue;
                }
                for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
                    let (st, ct) = yaw.sin_cos();
                    let to_local = |p: [f32; 3]| {
                        let (dx, dz) = (p[0] - m.pos[0], p[2] - m.pos[2]);
                        [dx * ct + dz * st, p[1] - m.pos[1], -dx * st + dz * ct]
                    };
                    if let Some((ci, t)) = body.sweep(group, to_local(p0), to_local(p1)) {
                        if body_hit.map_or(true, |b| t < b.2) {
                            body_hit = Some((j, ci, t));
                        }
                    }
                }
            }
            let mut consumed = false;
            let lerp = |t: f32| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t, p0[2] + (p1[2] - p0[2]) * t];
            match (body_hit, env_t) {
                (Some((j, ci, t)), e) if e.map_or(true, |et| t <= et) => {
                    let pos = lerp(t);
                    let destroyed = self.bodies[j].as_mut().and_then(|b| b.damage(ci, SHOT_DAMAGE));
                    self.hits.push(BodyHit { mech: j as u8, pos, destroyed });
                    if let Some(b) = &self.bodies[j] {
                        self.mechs[j].integrity = b.integrity();
                        if b.is_dead() {
                            self.mechs[j].dead = true;
                        }
                    }
                    consumed = true;
                }
                (_, Some(et)) => {
                    self.impacts.push(lerp(et));
                    consumed = true;
                }
                _ => {}
            }
            if consumed || self.shots[k].ttl <= 0.0 {
                self.shots.swap_remove(k);
            } else {
                self.shots[k].pos = p1;
                k += 1;
            }
        }
    }

    fn step_mech(&mut self, i: usize, c: PlayerCommand) {
        // A destroyed bot ignores all input: it coasts to a stop and stays as a wreck.
        let c = if self.mechs[i].dead { PlayerCommand { player: c.player, seq: c.seq, ..Default::default() } } else { c };
        let mob = self.mobility[i];
        self.fire_held[i] = c.buttons & BTN_FIRE_1 != 0;
        let m = &mut self.mechs[i];
        // Legs steer and throttle; the torso aims independently (decoupled torso).
        m.leg_yaw += (c.leg_turn as f32 / 127.0) * LEG_TURN_RATE * mob.turn * DT;
        // Torso: mouse input moves the aim point; the torso chases it with acceleration and a rate cap.
        if c.buttons & BTN_TORSO_LOCK != 0 {
            m.aim_yaw = m.leg_yaw; // locked: the torso follows the legs (with its usual weight)
        } else if c.buttons & BTN_CURSOR != 0 {
            // Cursor aim: the client sends where the cursor points as a yaw offset from the torso heading; the torso chases it, so the
            // further the cursor is from the centre, the harder (and longer) the torso turns. Centre the cursor to stop.
            m.aim_yaw = m.torso_yaw + c.torso_turn as f32 * 0.001;
        } else {
            m.aim_yaw += c.torso_turn as f32 * 0.001;
        }
        let err = (m.aim_yaw - m.torso_yaw).clamp(-MAX_AIM_LEAD, MAX_AIM_LEAD);
        m.aim_yaw = m.torso_yaw + err;
        let (max_rate, acc) = (TORSO_MAX_RATE * mob.turn, TORSO_ACCEL * mob.turn);
        let want = err.signum() * max_rate.min((2.0 * 0.6 * acc * err.abs()).sqrt()); // plan braking at 60% of the available deceleration: no overshoot
        let dv = (want - m.torso_vel).clamp(-acc * DT, acc * DT);
        m.torso_vel += dv;
        m.torso_yaw += m.torso_vel * DT;
        if err.abs() < 1e-3 && m.torso_vel.abs() < 0.05 {
            m.torso_yaw = m.aim_yaw;
            m.torso_vel = 0.0;
        }
        // Vertical aim: the mouse moves the pitch aim point (clamped); the torso tilts after it with the same weight.
        m.aim_pitch = if c.buttons & BTN_CURSOR != 0 {
            // cursor aim: the client sends the absolute pitch of the world direction under the cursor
            (c.torso_pitch as f32 * 0.001).clamp(PITCH_MIN, PITCH_MAX)
        } else {
            (m.aim_pitch + c.torso_pitch as f32 * 0.001).clamp(PITCH_MIN, PITCH_MAX)
        };
        chase(&mut m.torso_pitch, &mut m.pitch_vel, m.aim_pitch, TORSO_MAX_RATE * PITCH_RATE_SCALE * mob.turn, TORSO_ACCEL * mob.turn);
        let (s, co) = m.leg_yaw.sin_cos();
        // OpenGL convention: +X right, +Y up, -Z forward. Positive yaw turns clockwise seen from above.
        let fwd = [s, -co];
        let right = [co, s];
        let stick = c.throttle as f32 / 127.0;
        let t = if c.buttons & BTN_CRUISE != 0 {
            // Engine power: W/S move the lever; the bot holds that speed. Brake = all stop.
            m.lever = (m.lever + stick * LEVER_RATE * DT).clamp(-REVERSE_MAX, 1.0);
            if c.buttons & BTN_BRAKE != 0 {
                m.lever = 0.0;
            }
            m.lever
        } else {
            m.lever = 0.0;
            stick
        };
        let st = c.strafe as f32 / 127.0;
        let top = MAX_SPEED * mob.speed;
        let want = [(fwd[0] * t + right[0] * st) * top, (fwd[1] * t + right[1] * st) * top];
        for k in 0..2 {
            let d = want[k] - m.vel[k];
            let max = ACCEL * mob.accel * DT;
            m.vel[k] += d.clamp(-max, max);
        }
        let half = self.layout.half_extents();
        m.pos[0] = (m.pos[0] + m.vel[0] * DT).clamp(-half[0], half[0]);
        m.pos[2] = (m.pos[2] + m.vel[1] * DT).clamp(-half[1], half[1]);
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { tick: self.tick, mechs: self.mechs.clone(), shots: self.shots.clone(), flashes: self.flashes.clone(), impacts: self.impacts.clone(), hits: self.hits.clone(), game: GameView { wave: self.director.wave, phase: self.director.phase, score: self.director.score, enemies_left: self.enemies_left(), kills: self.director.kills }, extents: self.layout.half_extents() }
    }

    /// Hash of every piece of sim state (stable order).
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.u32(self.tick);
        for m in &self.mechs {
            for p in m.pos {
                h.f32(p);
            }
            h.f32(m.vel[0]);
            h.f32(m.vel[1]);
            h.f32(m.leg_yaw);
            h.f32(m.torso_yaw);
            h.f32(m.aim_yaw);
            h.f32(m.torso_vel);
            h.f32(m.aim_pitch);
            h.f32(m.torso_pitch);
            h.f32(m.lever);
            h.f32(m.aim_range);
            h.u32(m.dead as u32);
            h.f32(m.integrity);
        }
        for m in &self.mobility {
            h.f32(m.speed);
            h.f32(m.accel);
            h.f32(m.turn);
        }
        h.u32(self.director.wave);
        h.u32(self.director.score);
        h.u32(self.director.phase as u32);
        h.u32(self.shots.len() as u32);
        for sh in &self.shots {
            for c in sh.pos {
                h.f32(c);
            }
        }
        for s in &self.last_seq {
            h.u32(*s);
        }
        for (name, st) in self.rng.states() {
            h.str(name);
            h.u64(st);
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(seq: u32, throttle: i8, turn: i8) -> PlayerCommand {
        PlayerCommand { player: 0, seq, throttle, leg_turn: turn, ..Default::default() }
    }

    #[test]
    fn throttle_moves_the_mech_forward() {
        let mut w = World::new(1, 1);
        for s in 1..=120 {
            w.tick(&[cmd(s, 127, 0)]);
        }
        assert!(w.mechs()[0].pos[2] < -10.0);
    }

    #[test]
    fn stays_on_the_table() {
        let mut w = World::new(1, 1);
        for s in 1..=60 * 120 {
            w.tick(&[cmd(s, 127, 0)]);
        }
        assert!(w.mechs()[0].pos[2] >= -TABLE_HALF_Z - 0.01);
    }

    #[test]
    fn stale_commands_are_ignored() {
        let mut a = World::new(1, 1);
        let mut b = World::new(1, 1);
        a.tick(&[cmd(5, 127, 0)]);
        b.tick(&[cmd(5, 127, 0)]);
        a.tick(&[cmd(3, -127, 0)]); // older seq: dropped, so the mech just coasts
        b.tick(&[]);
        assert_eq!(a.mechs()[0].pos, b.mechs()[0].pos);
    }

    #[test]
    fn a_heavier_bot_is_slower_and_turns_slower() {
        let run = |mob: Mobility| {
            let mut w = World::new(1, 1);
            w.set_mobility(0, mob);
            for s in 1..=120 {
                w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, leg_turn: 127, torso_turn: 20, ..Default::default() }]);
            }
            (w.mechs()[0].leg_yaw, w.mechs()[0].torso_yaw, w.mechs()[0].vel[0].hypot(w.mechs()[0].vel[1]))
        };
        let full = run(Mobility::default());
        let heavy = run(Mobility { speed: 0.6, accel: 0.5, turn: 0.4 });
        assert!(heavy.0 < full.0 && heavy.1 < full.1 && heavy.2 < full.2, "{full:?} vs {heavy:?}");
    }

    /// Torso weight: a mouse flick moves the aim point at once but the torso follows with lag, settles without overshoot,
    /// and a heavy bot lags more.
    #[test]
    fn torso_lags_the_aim_settles_without_overshoot_and_heavy_lags_more() {
        let run = |turn: f32, ticks: u32| {
            let mut w = World::new(1, 1);
            w.set_mobility(0, Mobility { speed: 1.0, accel: 1.0, turn });
            let mut peak = 0.0f32;
            let mut seq = 0;
            for t in 0..ticks {
                seq += 1;
                let flick = if t == 0 { 700 } else { 0 }; // 0.7 rad of mouse, once (within the aim lead limit)
                w.tick(&[PlayerCommand { player: 0, seq, torso_turn: flick, ..Default::default() }]);
                peak = peak.max(w.mechs()[0].torso_yaw);
            }
            (w.mechs()[0].torso_yaw, w.mechs()[0].aim_yaw, peak)
        };
        let (early, aim, _) = run(1.0, 6); // 0.1 s after the flick
        assert!((aim - 0.7).abs() < 1e-3, "aim jumps at once: {aim}");
        assert!(early < 0.3, "torso should lag the aim, got {early}");
        let (late, aim, peak) = run(1.0, 300);
        assert!((late - aim).abs() < 0.01 && peak < 0.72, "settles on the aim without overshoot: late {late} peak {peak}");
        let (light, _, _) = run(1.0, 20);
        let (heavy, _, _) = run(0.4, 20);
        assert!(heavy < light, "heavy bot turns slower: {heavy} vs {light}");
    }

    #[test]
    fn locked_torso_follows_the_legs_and_ignores_the_mouse() {
        let mut w = World::new(1, 1);
        for s in 1..=240u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, leg_turn: 127, torso_turn: 500, buttons: crate::command::BTN_TORSO_LOCK, ..Default::default() }]);
        }
        let m = w.mechs()[0];
        assert!(m.leg_yaw > 1.0, "legs turned: {}", m.leg_yaw);
        assert!((m.aim_yaw - m.leg_yaw).abs() < 1e-3, "aim sticks to the legs, not the mouse");
        assert!((m.torso_yaw - m.leg_yaw).abs() < 0.5, "torso keeps up with the legs");
    }

    #[test]
    fn can_aim_up_and_down_within_limits_with_weight() {
        let run = |dy: i16, ticks: u32| {
            let mut w = World::new(1, 1);
            for s in 1..=ticks {
                w.tick(&[PlayerCommand { player: 0, seq: s, torso_pitch: if s == 1 { dy } else { 0 }, ..Default::default() }]);
            }
            (w.mechs()[0].torso_pitch, w.mechs()[0].aim_pitch)
        };
        let (early, aim) = run(300, 5);
        assert!((aim - 0.3).abs() < 1e-3 && early < aim, "aim jumps, torso tilts after it: {early} {aim}");
        let (late, aim) = run(300, 240);
        assert!((late - aim).abs() < 0.01);
        let (down, aim_down) = run(-300, 240);
        assert!(down < -0.2 && aim_down < 0.0, "can aim down: {down}");
        let (top, aim_top) = run(30_000, 240);
        let (bot, aim_bot) = run(-30_000, 240);
        assert!(aim_top <= PITCH_MAX + 1e-4 && top <= PITCH_MAX + 0.05, "limited up: {top}");
        assert!(aim_bot >= PITCH_MIN - 1e-4 && bot >= PITCH_MIN - 0.05, "limited down: {bot}");
    }

    #[test]
    fn engine_power_lever_holds_speed_after_the_key_is_released() {
        let mut w = World::new(1, 1);
        let cruise = |seq: u32, throttle: i8, brake: bool| PlayerCommand { player: 0, seq, throttle, buttons: BTN_CRUISE | if brake { BTN_BRAKE } else { 0 }, ..Default::default() };
        let mut seq = 0;
        for _ in 0..42 {
            seq += 1;
            w.tick(&[cruise(seq, 127, false)]); // hold W for 0.7 s: lever about 0.49
        }
        let lever = w.mechs()[0].lever;
        assert!((lever - 0.49).abs() < 0.03, "lever {lever}");
        for _ in 0..180 {
            seq += 1;
            w.tick(&[cruise(seq, 0, false)]); // no keys: still holding the setting
        }
        let m = w.mechs()[0];
        assert!((m.lever - lever).abs() < 1e-5, "lever holds with no input");
        let speed = m.vel[0].hypot(m.vel[1]);
        assert!((speed - MAX_SPEED * lever).abs() < 0.5, "cruising at the set speed: {speed}");
        for _ in 0..10 {
            seq += 1;
            w.tick(&[cruise(seq, 0, true)]); // all stop
        }
        assert_eq!(w.mechs()[0].lever, 0.0);
    }

    #[test]
    fn lever_is_clamped_and_reverse_is_slower() {
        let mut w = World::new(1, 1);
        let mut seq = 0;
        for _ in 0..300 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, buttons: BTN_CRUISE, ..Default::default() }]);
        }
        assert!((w.mechs()[0].lever - 1.0).abs() < 1e-5, "full power caps at 1");
        for _ in 0..600 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, throttle: -127, buttons: BTN_CRUISE, ..Default::default() }]);
        }
        assert!((w.mechs()[0].lever + REVERSE_MAX).abs() < 1e-5, "reverse caps at -0.4");
    }

    #[test]
    fn holding_fire_spawns_volleys_that_travel_and_hit_the_ground_with_no_recoil() {
        let mut w = World::new(1, 1);
        // aim down a little so shots reach the ground within the test
        let fire = |seq: u32| PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: -250, ..Default::default() };
        let before = w.mechs()[0];
        let (mut flashes, mut impacts) = (0, 0);
        for s in 1..=120u32 {
            w.tick(&[fire(s)]);
            let snap = w.snapshot();
            flashes += snap.flashes.len();
            impacts += snap.impacts.len();
        }
        assert!(flashes >= 2 * 10, "about 6 volleys per second of two muzzles each: {flashes}");
        assert!(impacts > 0, "shots hit the ground");
        let after = w.mechs()[0];
        assert_eq!((after.pos, after.vel, after.leg_yaw), (before.pos, before.vel, before.leg_yaw), "zero kickback: firing does not move the shooter");
        for s in 121..=240u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]); // stop firing
        }
        assert!(w.snapshot().shots.is_empty(), "shots expire or hit");
    }

    #[test]
    fn cursor_aim_turns_the_torso_toward_the_offset_and_stops_when_centred() {
        let mut w = World::new(1, 1);
        let mut seq = 0;
        for _ in 0..60 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, torso_turn: 400, buttons: BTN_CURSOR, ..Default::default() }]); // cursor held right
        }
        let turned = w.mechs()[0].torso_yaw;
        assert!(turned > 0.5, "torso keeps turning while the cursor is off centre: {turned}");
        for _ in 0..240 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, torso_turn: 0, buttons: BTN_CURSOR, ..Default::default() }]); // cursor centred
        }
        let m = w.mechs()[0];
        assert!(m.torso_vel.abs() < 0.05, "stops once centred");
        assert!((m.torso_yaw - m.aim_yaw).abs() < 0.01);
    }

    /// The reticle is where shots land at any range: both streams converge on the aimed point and never cross before or after it.
    #[test]
    fn shots_converge_on_the_aimed_point_at_any_range_and_streams_never_cross() {
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[-6.0, 8.5, -5.4], [8.0, 11.0, -3.4]]);
        // Aim down at the ground ahead: both impacts land on (nearly) the same spot.
        let mut impacts: Vec<[f32; 3]> = Vec::new();
        for s in 1..=40u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: -120, ..Default::default() }]);
            impacts.extend(w.snapshot().impacts);
        }
        assert!(impacts.len() >= 2, "{impacts:?}");
        let aim_hit = w.mechs()[0].aim_range;
        let gap = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        assert!(gap(impacts[0], impacts[1]) < 3.0, "left and right shots land together: {:?} vs {:?} (aim range {aim_hit})", impacts[0], impacts[1]);
        // Aim at the sky: nothing to hit, so the streams stay apart (left muzzle stays left of the right) for the whole flight.
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[-6.0, 8.5, -5.4], [8.0, 11.0, -3.4]]);
        for s in 1..=60u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: 250, ..Default::default() }]);
            let shots = w.snapshot().shots;
            let left: Vec<_> = shots.iter().filter(|sh| sh.vel[0] > 0.0).collect(); // left muzzle aims right
            let right: Vec<_> = shots.iter().filter(|sh| sh.vel[0] < 0.0).collect();
            if let (Some(l), Some(r)) = (left.first(), right.first()) {
                let _ = (l, r);
            }
            for l in &left {
                for r in &right {
                    // compare shots fired on the same tick (same distance from the barrels' z)
                    if (l.pos[2] - r.pos[2]).abs() < 4.0 {
                        assert!(l.pos[0] <= r.pos[0] + 0.5, "streams crossed: left at x={} right at x={}", l.pos[0], r.pos[0]);
                    }
                }
            }
        }
        assert!((w.mechs()[0].aim_range - MAX_WEAPON_RANGE).abs() < 1.0, "no hit converges at the weapon's maximum range");
    }

    #[test]
    fn a_bigger_map_has_bigger_extents_and_the_bot_can_roam_it() {
        let mut w = World::with_layout(1, 1, MapLayout::new(2, 2));
        assert_eq!(w.snapshot().extents, [TABLE_HALF_X * 2.0, TABLE_HALF_Z * 2.0]);
        for s in 1..=60 * 60u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]); // a minute at full throttle
        }
        assert!(w.mechs()[0].pos[2] < -TABLE_HALF_Z - 10.0, "can drive past a single table's edge: {}", w.mechs()[0].pos[2]);
        assert_eq!(MapLayout::new(0, 99), MapLayout { tables_x: 1, tables_z: 8 });
    }

    #[test]
    fn very_close_aim_converges_no_closer_than_the_minimum() {
        let mut w = World::new(1, 1);
        // aim steeply at the ground next to the feet
        for s in 1..=5u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_CURSOR, torso_pitch: -440, ..Default::default() }]);
        }
        assert!(w.mechs()[0].aim_range >= 25.0 - 1e-3);
    }

    /// A 1-wide column of cubes at y index 5 (world y 10..12, level with the test muzzle): armour at z = +1 and 0, the core at z = -1.
    fn column_spec() -> BodySpec {
        use crate::body::CubeSpec;
        BodySpec {
            cubes: vec![
                CubeSpec { cell: [0, 5, 1], group: GROUP_TORSO, hp: 44.0, core: false },
                CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 44.0, core: false },
                CubeSpec { cell: [0, 5, -1], group: GROUP_TORSO, hp: 66.0, core: true },
                // padding so the bot is not "under a quarter left" after losing the column
                CubeSpec { cell: [4, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false },
                CubeSpec { cell: [6, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false },
                CubeSpec { cell: [8, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false },
            ],
        }
    }

    fn arena() -> World {
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[0.0, 10.0, -3.0]]);
        w
    }

    fn fire_for(w: &mut World, ticks: u32, seq0: u32) -> Vec<BodyHit> {
        let mut hits = Vec::new();
        for s in 0..ticks {
            w.tick(&[PlayerCommand { player: 0, seq: seq0 + s, buttons: BTN_FIRE_1, ..Default::default() }]);
            hits.extend(w.snapshot().hits);
        }
        hits
    }

    #[test]
    fn shots_break_the_exposed_cubes_first_then_the_core_and_the_bot_dies() {
        let mut w = arena();
        let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
        let hits = fire_for(&mut w, 240, 1);
        let destroyed: Vec<_> = hits.iter().filter_map(|h| h.destroyed).collect();
        assert_eq!(destroyed.first().map(|d| d.1), Some([0, 5, 1]), "front armour breaks first: {destroyed:?}");
        assert_eq!(destroyed.get(1).map(|d| d.1), Some([0, 5, 0]), "then the next one");
        assert_eq!(destroyed.get(2).map(|d| d.1), Some([0, 5, -1]), "the core behind the armour breaks last");
        assert!(w.mechs()[e].dead && w.mechs()[e].integrity < 1.0);
        assert!(hits.iter().all(|h| h.mech as usize == e));
    }

    #[test]
    fn no_friendly_fire_and_a_dead_bot_stops() {
        let mut w = arena();
        let friend = w.add_bot(0, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
        let hits = fire_for(&mut w, 120, 1);
        assert!(hits.is_empty() && !w.mechs()[friend].dead, "shots pass through teammates");
        // an enemy that is dead ignores input and stays put
        let mut w = arena();
        let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![[0.0, 10.0, -3.0]], Mobility::default(), None, 1);
        fire_for(&mut w, 240, 1);
        assert!(w.mechs()[e].dead);
        let at = w.mechs()[e].pos;
        for s in 1..=60u32 {
            w.tick(&[PlayerCommand { player: 0, seq: 1000 + s, ..Default::default() }, PlayerCommand { player: e as u8, seq: s, throttle: 127, buttons: BTN_FIRE_1, ..Default::default() }]);
        }
        assert_eq!(w.mechs()[e].pos, at, "dead bots do not move");
        assert!(w.snapshot().flashes.is_empty(), "and do not fire");
    }

    /// A solid 3 x 6 x 3 block of cubes: a target-sized body.
    fn block_spec() -> BodySpec {
        use crate::body::CubeSpec;
        let mut cubes = Vec::new();
        for x in -1..=1 {
            for y in 0..6 {
                for z in -1..=1 {
                    cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 45.0, core: x == 0 && y == 2 && z == 0 });
                }
            }
        }
        BodySpec { cubes }
    }

    fn duel(seconds: u32) -> (World, usize) {
        let mut w = World::new(7, 1);
        w.set_body(0, &block_spec());
        let e = w.add_bot(1, [0.0, 0.0, -300.0], 0.0, &block_spec(), vec![[0.0, 10.0, -4.0]], Mobility::default(), Some(AiParams::default()), 1);
        for s in 1..=(60 * seconds) {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        (w, e)
    }

    #[test]
    fn an_enemy_closes_to_its_range_and_damages_a_standing_player_deterministically() {
        let (w, e) = duel(25);
        let dist = (w.mechs()[e].pos[0] - w.mechs()[0].pos[0]).hypot(w.mechs()[e].pos[2] - w.mechs()[0].pos[2]);
        assert!(dist > 90.0 && dist < 160.0, "enemy holds around its 120 m range, got {dist}");
        assert!(w.mechs()[0].integrity < 1.0, "the enemy shot the player: integrity {}", w.mechs()[0].integrity);
        let (w2, _) = duel(25);
        assert_eq!(w.state_hash(), w2.state_hash(), "same seed and inputs give the same world");
    }

    fn game_world() -> World {
        let mut w = World::new(3, 1);
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0]], mobility: Mobility::default(), ai: AiParams::default() }]);
        w
    }

    fn press_confirm(w: &mut World, seq: &mut u32) {
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons: BTN_CONFIRM, ..Default::default() }]);
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]); // release
    }

    #[test]
    fn a_run_goes_ready_fight_cleared_next_wave_game_over_restart() {
        let mut w = game_world();
        let mut seq = 0;
        assert_eq!(w.snapshot().game.phase, Phase::Ready);
        assert_eq!(w.mechs().len(), 1, "no enemies in the garage before wave 1");
        press_confirm(&mut w, &mut seq);
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase, g.enemies_left), (1, Phase::Fighting, 3), "wave 1 has three enemies");
        assert!(w.mechs()[1..].iter().all(|m| m.team == 1 && (m.pos[0].hypot(m.pos[2]) > 100.0)), "enemies spawn out toward the map edge");
        // holding confirm through the fight does nothing (acts on the press)
        // kill the enemies: wave cleared, score awarded
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        let g = w.snapshot().game;
        assert_eq!(g.phase, Phase::Cleared);
        assert!(g.score >= 3 * 100 + 50, "kills and the wave bonus score: {}", g.score);
        // damage the player a bit, then the next wave repairs them and bumps the body revision
        w.mechs[0].integrity = 0.4;
        let rev = w.mechs()[0].revision;
        press_confirm(&mut w, &mut seq);
        let g2 = w.snapshot().game;
        assert_eq!((g2.wave, g2.phase, g2.enemies_left), (2, Phase::Fighting, 4));
        assert_eq!(w.mechs()[0].integrity, 1.0);
        assert!(w.mechs()[0].revision > rev);
        // player dies: game over; confirm restarts from wave 1 with a zero score
        w.mechs[0].dead = true;
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        assert_eq!(w.snapshot().game.phase, Phase::GameOver);
        press_confirm(&mut w, &mut seq);
        let g3 = w.snapshot().game;
        assert_eq!((g3.wave, g3.phase, g3.score, g3.kills), (1, Phase::Fighting, 0, 0));
        assert!(!w.mechs()[0].dead);
    }

    #[test]
    fn waves_are_deterministic() {
        let run = || {
            let mut w = game_world();
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            for _ in 0..600 {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            w.state_hash()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn identical_runs_hash_identically() {
        let run = |seed| {
            let mut w = World::new(seed, 2);
            for s in 1..=300u32 {
                w.tick(&[cmd(s, 100, (s % 7) as i8 - 3), PlayerCommand { player: 1, seq: s, strafe: 60, ..Default::default() }]);
                w.rng_mut().stream("combat").next_u32();
            }
            w.state_hash()
        };
        assert_eq!(run(9), run(9));
        assert_ne!(run(9), run(10));
    }
}
