//! The world's side of vehicles and power-ups (`vehicle.rs`, `powerup.rs`, the user 2026-11-26): who spawns them, their step, the shots and blasts
//! that hit them, power-up drops and the power-up keys. A child module of `world.rs` (it reads the world's own state) kept in its own file so
//! that file does not grow.
//!
//! Both layers are off by default (`set_vehicles_enabled`, `set_powerups_enabled`): without them nothing here runs or is hashed, so the
//! plain game replays exactly as before. A vehicle's shot carries the owner `ENEMY_VEHICLE` or `FRIENDLY_VEHICLE` instead of a bot's index;
//! `team_of` turns either into a side.

use super::*;
use crate::powerup::{PowerDrop, PowerEvent, PowerKind, Powers, NUKE_EVERY, NUKE_SHARE, PITY, SLOTS};
use crate::vehicle::{forward, heading, Vehicle, VehicleKind};
use crate::weapons::NavalShell;

/// Carrier command: the economy, the capture circles, and who flies what.
pub(super) struct CarrierCommand {
    pub(super) mode: bool,
    pub(super) duel: bool,
    pub(super) resources: [f32; 2],
    pub(super) circles: Vec<RtsCircle>,
    pub(super) pilot: Option<RtsPilot>,
    pub(super) pilot_cmd: Option<PlayerCommand>,
    pub(super) vehicle_loadouts: [(crate::vehicle::VehicleKind, Option<crate::drone::DroneShot>); 4],
    pub(super) squad_spec: Option<(BodySpec, Vec<MountSpec>, Mobility)>,
    /// Where the player has sent squad bots.
    pub(super) squad_orders: Vec<RtsSquadOrder>,
}

impl Default for CarrierCommand {
    fn default() -> Self {
        Self {
            mode: false,
            duel: false,
            resources: [120.0, 120.0],
            circles: Vec::new(),
            pilot: None,
            pilot_cmd: None,
            vehicle_loadouts: [
                (crate::vehicle::VehicleKind::Helicopter, None),
                (crate::vehicle::VehicleKind::Bomber, None),
                (crate::vehicle::VehicleKind::Tank, None),
                (crate::vehicle::VehicleKind::Frigate, None),
            ],
            squad_spec: None,
            squad_orders: Vec::new(),
        }
    }
}

/// The bosses before the first tournament (wave 25) call one gunship at a time, and never have more than this many in the air (the owner, 2026-12-31).
const EARLY_BOSS_GUNSHIPS: usize = 2;
/// They call on every this many moves, about half a minute apart (the later bosses: every second move).
const EARLY_BOSS_CALLS_EVERY: u32 = 6;

/// Hostile vehicles on the table at once, at most: a boss's squadrons stop here.
const MAX_HOSTILE: usize = 24;
/// Carrier RTS economy constants.
pub const RTS_RESOURCE_CAP: f32 = 300.0;
pub const RTS_COST_HELI: f32 = 60.0;
pub const RTS_COST_BOMBER: f32 = 90.0;
pub const RTS_COST_FRIGATE: f32 = 50.0;
pub const RTS_COST_SQUAD: f32 = 45.0;
pub const RTS_CIRCLE_REWARD: f32 = 60.0;
pub const RTS_CIRCLE_HOLD: f32 = 6.0;
pub const RTS_CIRCLE_RADIUS: f32 = 30.0;
/// How near the bot's centre a power-up is picked up (the magnet adds to it).
const POWER_REACH: f32 = 18.0;
/// The chance an enemy bot drops a power-up when destroyed (a boss always drops two).
pub const POWER_DROP_CHANCE: f32 = 0.06;
/// The nuclear synergy's index (the style the nuclear bursts of Nuclear Rounds are counted under).
const NUCLEAR_STYLE: u8 = 10;
/// The explosion synergy's index (vehicle shells, rockets and bombs).
const EXPLOSION_STYLE: u8 = 6;

/// The supply a carrier pays to put one of `kind` on the table.
pub fn carrier_cost(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::Helicopter | VehicleKind::Tank => RTS_COST_HELI,
        VehicleKind::Bomber => RTS_COST_BOMBER,
        _ => RTS_COST_FRIGATE,
    }
}

/// The vehicles of a wave: (tanks, gunships, fighter-bombers). None before wave 6; tanks on even waves from 6, gunships on odd waves from 9,
/// fighter-bombers on every third wave from 13 (weakest first), a few more of each as the waves go on.
pub fn wave_vehicles(wave: u32) -> [u32; 3] {
    let tanks = if wave >= 6 && wave.is_multiple_of(2) { (1 + (wave - 6) / 15).min(5) } else { 0 };
    let gunships = if wave >= 9 && wave % 2 == 1 { (1 + (wave - 9) / 18).min(4) } else { 0 };
    let bombers = if wave >= 13 && wave % 3 == 1 { (1 + (wave - 13) / 30).min(3) } else { 0 };
    [tanks, gunships, bombers]
}

/// Whether the `k`th enemy vehicle of a kind this wave comes as its low-observable build (seekers cannot lock it): every other gunship from
/// wave 40, the first tank of a group from wave 60, a fleet's first frigate (a stealth hull) from wave 50. Bombers always are.
pub fn stealth_build(kind: VehicleKind, wave: u32, k: u32) -> bool {
    match kind {
        VehicleKind::Helicopter => wave >= 40 && k.is_multiple_of(2),
        VehicleKind::Tank => wave >= 60 && k == 0,
        VehicleKind::Frigate => wave >= 50 && k == 0,
        _ => false,
    }
}

/// What a destroyed enemy vehicle may leave: (power-up chance, Splitter chance, Splitter rarity steps above the wave's).
pub fn vehicle_drops(kind: VehicleKind) -> (f32, f32, u8) {
    match kind {
        VehicleKind::Tank => (0.22, 0.25, 0),
        VehicleKind::Helicopter => (0.22, 0.25, 0),
        VehicleKind::Bomber => (0.30, 0.20, 0),
        VehicleKind::Frigate => (0.30, 0.50, 0),
        VehicleKind::Destroyer => (0.35, 0.60, 0),
        VehicleKind::Cruiser => (0.40, 0.75, 1),
        VehicleKind::Battleship => (0.50, 1.0, 1),
        VehicleKind::Carrier => (0.50, 1.0, 2),
    }
}

/// A coast table's fleet for `wave` (the table changes every five waves, so each wave of a coast's five brings the next flotilla): two frigates,
/// a frigate and a destroyer, a destroyer and a cruiser, a cruiser and a battleship, and last a carrier group; a frigate more every 25 waves.
pub fn wave_fleet(wave: u32) -> Vec<VehicleKind> {
    use VehicleKind::*;
    let mut f = match (wave.max(1) - 1) % 5 {
        0 => vec![Frigate, Frigate],
        1 => vec![Frigate, Destroyer],
        2 => vec![Destroyer, Cruiser],
        3 => vec![Cruiser, Battleship],
        _ => vec![Carrier, Destroyer, Frigate],
    };
    for _ in 0..(wave / 25).min(4) {
        f.push(Frigate);
    }
    f
}

fn in_boxes(boxes: &[crate::projectile::Pillar], x: f32, z: f32) -> bool {
    boxes.iter().any(|b| (x - b.center[0]).abs() <= b.half[0] && (z - b.center[2]).abs() <= b.half[2])
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

impl World {
    /// Vehicles join the waves and bosses call in squadrons. Off by default.
    pub fn set_vehicles_enabled(&mut self, on: bool) {
        self.vehicles_enabled = on;
        if !on {
            self.vehicles.retain(|v| v.team == 0);
        }
    }

    /// Carrier RTS mode: the player commands a Carrier in top-down strategic view, launching and directing Helicopters, Fighter-Bombers, and Capture Frigates/Squads.
    pub fn set_carrier_mode(&mut self, on: bool) {
        let was = self.rts.mode;
        self.rts.mode = on;
        if !on {
            self.rts.pilot = None;
            self.rts.squad_orders.clear();
            if was {
                // a match fought from mid-run hands the campaign back as it found it, won or lost: the wave is done and the bot is whole
                if self.waves.match_mode {
                    self.director.phase = crate::game::Phase::Cleared;
                    self.mechs[0].dead = false;
                    self.mechs[0].integrity = 1.0;
                    self.lives.reboot = 0;
                    if let Some(b) = self.bodies[0].as_mut() {
                        b.repair();
                    }
                }
                // the carrier battle's fleet and squads leave the table with it
                self.vehicles.clear();
                for m in self.mechs.iter_mut().skip(1) {
                    m.dead = true;
                    m.integrity = 0.0;
                }
            }
            return;
        }
        // the carriers are placed by the size of the table, so lay the big one first (switched on in mid-run it was still the small one)
        self.apply_table();
        if on {
            self.set_vehicles_enabled(true);
            self.rts.resources = [120.0, 120.0];
            if self.rts.circles.is_empty() {
                self.init_rts_circles();
            }
            let has_carrier = self.vehicles.iter().any(|v| v.team == 0 && v.alive && v.kind == VehicleKind::Carrier);
            if !has_carrier {
                let half = self.table.layout.half_extents();
                let spot = self.table.water.first().map(|w| [w.center[0], w.center[2]]).unwrap_or([0.0, (half[1] * 0.72).max(220.0)]);
                let c = self.spawn_vehicle(VehicleKind::Carrier, 0, spot, 0.0);
                self.vehicles[c].cool = 0.0;
                // Start with 2 escort gunships ready to command
                for dx in [-24.0f32, 24.0] {
                    let h = self.spawn_vehicle(VehicleKind::Helicopter, 0, [spot[0] + dx, spot[1] - 20.0], 0.0);
                    self.vehicles[h].escort = true;
                }
            }
        }
    }

    /// Story / tournament Carrier Duel: both the player and an opponent have a Carrier, resource economy, and small bot squad.
    pub fn set_carrier_duel(&mut self, on: bool) {
        self.rts.duel = on;
        if on {
            self.set_carrier_mode(true);
            let half = self.table.layout.half_extents();
            let z_far = (half[1] * 0.72).max(220.0);
            if !self.vehicles.iter().any(|v| v.team == 1 && v.alive && v.kind == VehicleKind::Carrier) {
                let c = self.spawn_vehicle(VehicleKind::Carrier, 1, [0.0, -z_far], std::f32::consts::PI);
                self.vehicles[c].cool = 2.0;
            }
            // Small bot squad on each side to contest land resource circles
            let spec = crate::body::BodySpec {
                cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 120.0, core: true, head: true }],
                ..Default::default()
            };
            let ai = AiParams { preferred_range: 60.0, ..Default::default() };
            let sq_z = (half[1] * 0.55).max(160.0);
            for dx in [-30.0f32, 30.0] {
                self.add_bot(0, [dx, 0.0, sq_z], 0.0, &spec, vec![], Mobility::default(), Some(ai), 0);
                self.add_bot(1, [dx, 0.0, -sq_z], std::f32::consts::PI, &spec, vec![], Mobility::default(), Some(ai), 1);
            }
        }
    }

    pub fn carrier_mode(&self) -> bool {
        self.rts.mode
    }

    pub fn rts_resources(&self) -> [f32; 2] {
        self.rts.resources
    }

    pub fn rts_circles(&self) -> &[RtsCircle] {
        &self.rts.circles
    }

    pub fn rts_pilot(&self) -> Option<RtsPilot> {
        self.rts.pilot
    }

    /// Hop into or out of a unit in Carrier RTS mode (`None` returns to strategic command view).
    pub fn pilot_unit(&mut self, unit: Option<RtsPilot>) {
        self.rts.pilot = match unit {
            Some(RtsPilot::Vehicle(vid)) if self.vehicles.iter().any(|v| v.id == vid && v.team == 0 && v.alive) => {
                if let Some(v) = self.vehicles.iter().find(|v| v.id == vid) {
                    if let Some(m) = self.mechs.first_mut() {
                        m.aim_yaw = v.aim;
                        m.aim_pitch = 0.0;
                    }
                }
                Some(RtsPilot::Vehicle(vid))
            }
            Some(RtsPilot::Mech(idx)) if idx > 0 && idx < self.mechs.len() && !self.mechs[idx].dead && self.mechs[idx].team == 0 => Some(RtsPilot::Mech(idx)),
            _ => None,
        };
    }

    /// Hop into the friendly vehicle at `idx` in `vehicles()`.
    pub fn pilot_vehicle_by_index(&mut self, idx: usize) -> bool {
        let Some(v) = self.vehicles.get(idx).filter(|v| v.team == 0 && v.alive) else {
            return false;
        };
        let vid = v.id;
        self.pilot_unit(Some(RtsPilot::Vehicle(vid)));
        self.rts.pilot == Some(RtsPilot::Vehicle(vid))
    }

    /// Hop into the friendly squad bot at `idx` in `mechs()`.
    pub fn pilot_mech(&mut self, idx: usize) -> bool {
        self.pilot_unit(Some(RtsPilot::Mech(idx)));
        self.rts.pilot == Some(RtsPilot::Mech(idx))
    }

    fn init_rts_circles(&mut self) {
        self.rts.circles.clear();
        for k in 0..3usize {
            let water = k == 2 && !self.table.water.is_empty();
            let pos = self.pick_rts_circle_spot(water);
            self.rts.circles.push(RtsCircle { pos, water, progress: [0.0, 0.0] });
        }
    }

    fn pick_rts_circle_spot(&mut self, water: bool) -> [f32; 2] {
        if water {
            if let Some(w) = self.table.water.first() {
                let r = self.rng.stream("rts_circle");
                return [w.center[0] + (r.next_f32() - 0.5) * w.half[0], w.center[2] + (r.next_f32() - 0.5) * w.half[2]];
            }
        }
        self.table.layout.random_spot(self.rng.stream("rts_circle"))
    }

    /// Configure the 4 Carrier vehicle slots (3 land/air + 1 naval) and optional squad bot spec.
    pub fn set_carrier_loadouts(
        &mut self,
        slots: [(VehicleKind, Option<crate::drone::DroneShot>); 4],
        squad: Option<(crate::body::BodySpec, Vec<crate::weapons::MountSpec>, Mobility)>,
    ) {
        self.rts.vehicle_loadouts = slots;
        self.rts.squad_spec = squad;
    }

    /// Launch a unit from Carrier vehicle slot `slot` (0..=2 land/air, 3 naval).
    pub fn launch_carrier_slot(&mut self, slot: usize) -> Result<usize, &'static str> {
        let Some((kind, shot)) = self.rts.vehicle_loadouts.get(slot).copied() else {
            return Err("invalid carrier slot");
        };
        let idx = self.launch_carrier_aircraft(kind)?;
        if let Some(v) = self.vehicles.get_mut(idx) {
            v.loadout = shot;
        }
        Ok(idx)
    }

    /// Launch a Helicopter, Fighter-Bomber, Tank, or naval ship from the player's Carrier (spending resources).
    pub fn launch_carrier_aircraft(&mut self, kind: VehicleKind) -> Result<usize, &'static str> {
        if kind == VehicleKind::Carrier {
            return Err("cannot launch another carrier");
        }
        let cost = carrier_cost(kind);
        let Some(ci) = self.vehicles.iter().position(|v| v.team == 0 && v.alive && v.kind == VehicleKind::Carrier) else {
            return Err("no active friendly carrier");
        };
        if matches!(kind, VehicleKind::Helicopter | VehicleKind::Bomber) {
            let active_air = self.vehicles.iter().filter(|v| v.team == 0 && v.alive && matches!(v.kind, VehicleKind::Helicopter | VehicleKind::Bomber)).count();
            if active_air >= 6 {
                return Err("air wing full (6/6)");
            }
        }
        if self.rts.resources[0] < cost {
            return Err("not enough resources");
        }
        if self.vehicles[ci].cool > 0.0 {
            return Err("launch deck reloading");
        }
        self.rts.resources[0] -= cost;
        let (pos, yaw, power, ref_hp, passes) = {
            let c = &mut self.vehicles[ci];
            c.cool = 3.0;
            c.passes = c.passes.wrapping_add(1);
            (c.pos, c.yaw, c.power, c.max_hp / c.kind.stats().hp, c.passes)
        };
        let mut a = match kind {
            VehicleKind::Bomber => Vehicle::bomber_waiting(0, power, ref_hp, 1.2, passes),
            VehicleKind::Frigate | VehicleKind::Destroyer | VehicleKind::Cruiser | VehicleKind::Battleship => {
                Vehicle::new(kind, 0, [pos[0] + 24.0, pos[2]], yaw, power, ref_hp)
            }
            VehicleKind::Tank => {
                let c = self.table.layout.clamp_inset(pos[0], pos[2], 24.0);
                Vehicle::new(VehicleKind::Tank, 0, c, yaw, power, ref_hp)
            }
            _ => Vehicle::new(VehicleKind::Helicopter, 0, [pos[0], pos[2]], yaw, power, ref_hp),
        };
        a.escort = true;
        a.id = self.next_vehicle_id;
        self.next_vehicle_id += 1;
        self.vehicles.push(a);
        Ok(self.vehicles.len() - 1)
    }

    /// Deploy a small friendly bot squad on land to capture resource circles (spending `RTS_COST_SQUAD`).
    pub fn launch_capture_squad(&mut self) -> Result<usize, &'static str> {
        if self.rts.resources[0] < RTS_COST_SQUAD {
            return Err("not enough resources");
        }
        let Some(ci) = self.vehicles.iter().position(|v| v.team == 0 && v.alive && v.kind == VehicleKind::Carrier) else {
            return Err("no active friendly carrier");
        };
        self.rts.resources[0] -= RTS_COST_SQUAD;
        let cpos = self.vehicles[ci].pos;
        let clamped = self.table.layout.clamp_inset(cpos[0], cpos[2], 24.0);
        let ai = AiParams { preferred_range: 60.0, ..Default::default() };
        if let Some((spec, mounts, mob)) = self.rts.squad_spec.clone() {
            let muzzles: Vec<crate::body::Muzzle> = mounts.iter().map(|m| m.muzzle).collect();
            let j = self.add_bot(0, [clamped[0], 0.0, clamped[1]], 0.0, &spec, muzzles, mob, Some(ai), 0);
            if !mounts.is_empty() {
                self.set_mounts(j, mounts);
            }
            return Ok(j);
        }
        let spec = crate::body::BodySpec {
            cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 120.0, core: true, head: true }],
            ..Default::default()
        };
        let j = self.add_bot(0, [clamped[0], 0.0, clamped[1]], 0.0, &spec, vec![], Mobility::default(), Some(ai), 0);
        Ok(j)
    }

    /// Issue an RTS waypoint/target order `[x, z]` to friendly vehicle `idx`.
    pub fn order_vehicle(&mut self, idx: usize, target: [f32; 2]) -> bool {
        if let Some(v) = self.vehicles.get_mut(idx).filter(|v| v.team == 0 && v.alive) {
            v.order_pos = Some(target);
            (v.attack_move, v.hold, v.order_target, v.patrol) = (false, false, None, None);
            true
        } else {
            false
        }
    }

    /// Go to `target`, fighting whatever comes into range on the way.
    pub fn attack_move_vehicle(&mut self, idx: usize, target: [f32; 2]) -> bool {
        let ok = self.order_vehicle(idx, target);
        if let Some(v) = self.vehicles.get_mut(idx).filter(|_| ok) {
            v.attack_move = true;
        }
        ok
    }

    /// Pursue and focus fire on a specific enemy vehicle or squad bot.
    pub fn target_vehicle(&mut self, idx: usize, target: crate::vehicle::RtsTarget) -> bool {
        if let Some(v) = self.vehicles.get_mut(idx).filter(|v| v.team == 0 && v.alive) {
            v.order_pos = None;
            (v.attack_move, v.hold, v.order_target, v.patrol) = (false, false, Some(target), None);
            true
        } else {
            false
        }
    }

    /// Patrol back and forth between `a` and `b`, engaging enemies along the way.
    pub fn patrol_vehicle(&mut self, idx: usize, a: [f32; 2], b: [f32; 2]) -> bool {
        if let Some(v) = self.vehicles.get_mut(idx).filter(|v| v.team == 0 && v.alive) {
            v.order_pos = Some(b);
            (v.attack_move, v.hold, v.order_target, v.patrol) = (true, false, None, Some((a, b)));
            true
        } else {
            false
        }
    }

    /// Stop and hold: tanks and ships stay put and fire from there, aircraft circle where they are.
    pub fn hold_vehicle(&mut self, idx: usize) {
        if let Some(v) = self.vehicles.get_mut(idx).filter(|v| v.team == 0 && v.alive) {
            let air = matches!(v.kind, VehicleKind::Helicopter | VehicleKind::Bomber);
            v.order_pos = air.then(|| [v.pos[0], v.pos[2]]);
            (v.attack_move, v.hold, v.order_target, v.patrol) = (false, true, None, None);
        }
    }

    /// An order for the friendly squad bot at `mechs()[i]`: walk to `target` (`attack`: stop and fight what comes near on the way).
    /// `None` holds it where it stands.
    pub fn order_squad(&mut self, i: usize, target: Option<[f32; 2]>, attack: bool) {
        let Some(m) = self.mechs.get(i).filter(|m| i > 0 && m.team == 0 && !m.dead) else { return };
        let at = target.unwrap_or([m.pos[0], m.pos[2]]);
        self.rts.squad_orders.retain(|o| o.mech != i);
        self.rts.squad_orders.push(crate::world::RtsSquadOrder { mech: i, pos: at, attack, patrol: None, target: None });
    }

    /// Focus a friendly squad bot on a specific enemy vehicle or mech.
    pub fn target_squad(&mut self, i: usize, target: crate::vehicle::RtsTarget) {
        let Some(m) = self.mechs.get(i).filter(|m| i > 0 && m.team == 0 && !m.dead) else { return };
        self.rts.squad_orders.retain(|o| o.mech != i);
        self.rts.squad_orders.push(crate::world::RtsSquadOrder { mech: i, pos: [m.pos[0], m.pos[2]], attack: true, patrol: None, target: Some(target) });
    }

    /// Patrol a friendly squad bot back and forth between `a` and `b`.
    pub fn patrol_squad(&mut self, i: usize, a: [f32; 2], b: [f32; 2]) {
        if self.mechs.get(i).is_none_or(|m| i == 0 || m.team != 0 || m.dead) {
            return;
        }
        self.rts.squad_orders.retain(|o| o.mech != i);
        self.rts.squad_orders.push(crate::world::RtsSquadOrder { mech: i, pos: b, attack: true, patrol: Some((a, b)), target: None });
    }

    /// Send these squad bots back to taking capture circles on their own.
    pub fn clear_squad_orders(&mut self, idx: &[usize]) {
        self.rts.squad_orders.retain(|o| !idx.contains(&o.mech));
    }

    /// Issue an RTS waypoint/target order `[x, z]` to all friendly aircraft.
    pub fn order_all_aircraft(&mut self, target: [f32; 2]) {
        for v in self.vehicles.iter_mut() {
            if v.team == 0 && v.alive && matches!(v.kind, VehicleKind::Helicopter | VehicleKind::Bomber) {
                v.order_pos = Some(target);
                (v.attack_move, v.hold, v.order_target, v.patrol) = (false, false, None, None);
            }
        }
    }

    /// Drop the orders of these vehicles: they go back to choosing for themselves.
    pub fn clear_orders(&mut self, idx: &[usize]) {
        for &i in idx {
            if let Some(v) = self.vehicles.get_mut(i).filter(|v| v.team == 0) {
                v.order_pos = None;
                (v.attack_move, v.hold, v.order_target, v.patrol) = (false, false, None, None);
            }
        }
    }

    /// What launching from carrier slot `slot` costs (0..=2 land and air, 3 naval), and why it cannot be done now (None: it can).
    pub fn carrier_slot_offer(&self, slot: usize) -> (f32, Option<&'static str>) {
        let Some((kind, _)) = self.rts.vehicle_loadouts.get(slot).copied() else { return (0.0, Some("no slot")) };
        let cost = carrier_cost(kind);
        let carrier = self.vehicles.iter().find(|v| v.team == 0 && v.alive && v.kind == VehicleKind::Carrier);
        let air = self.vehicles.iter().filter(|v| v.team == 0 && v.alive && matches!(v.kind, VehicleKind::Helicopter | VehicleKind::Bomber)).count();
        let why = match carrier {
            None => Some("no carrier"),
            Some(_) if matches!(kind, VehicleKind::Helicopter | VehicleKind::Bomber) && air >= 6 => Some("wing full"),
            Some(_) if self.rts.resources[0] < cost => Some("short"),
            Some(c) if c.cool > 0.0 => Some("reloading"),
            _ => None,
        };
        (cost, why)
    }

    /// Enemies drop power-ups and the power-up keys work. Off by default.
    pub fn set_powerups_enabled(&mut self, on: bool) {
        self.powers = Powers { on, block: crate::powerup::block_of(self.director.wave), ..Default::default() };
    }

    pub fn vehicles(&self) -> &[Vehicle] {
        &self.vehicles
    }

    pub fn powers(&self) -> &Powers {
        &self.powers
    }

    /// Put a vehicle on the table (tests, scenarios and `--vehicle`). An enemy fighter-bomber waits off the table for its first pass.
    pub fn spawn_vehicle(&mut self, kind: VehicleKind, team: u8, at: [f32; 2], yaw: f32) -> usize {
        let power = if team == 0 { self.player_ref_damage() } else { self.enemy_ref_damage() };
        let hp = self.enemy_ref_hp(1.0);
        let mut v = if kind == VehicleKind::Bomber && team != 0 {
            Vehicle::bomber_waiting(team, power, hp, 2.0, self.vehicles.len() as u16)
        } else {
            Vehicle::new(kind, team, at, yaw, power, hp)
        };
        v.id = self.next_vehicle_id;
        self.next_vehicle_id += 1;
        self.vehicles.push(v);
        self.vehicles.len() - 1
    }

    /// Put a vehicle on the table under a number of its own. Every vehicle comes in here: a wave's and a boss's used to keep number 0, all of them, so the
    /// target lock and the missiles took two gunships for one.
    fn add_vehicle(&mut self, mut v: Vehicle) {
        if v.id == 0 {
            v.id = self.next_vehicle_id;
            self.next_vehicle_id += 1;
        }
        self.vehicles.push(v);
    }

    /// Hand the player a power-up (tests and the debug key). False if the slots are full.
    pub fn grant_power(&mut self, k: PowerKind) -> bool {
        self.powers.take(k)
    }

    /// The side a shot's owner is on: a bot's team, or a vehicle's.
    pub(super) fn team_of(&self, owner: usize) -> u8 {
        if owner == ENEMY_VEHICLE as usize {
            1
        } else if owner == FRIENDLY_VEHICLE as usize {
            0
        } else {
            self.mechs.get(owner).map_or(0, |m| m.team)
        }
    }

    /// The enemy side's typical gun this wave (what a vehicle's shot is a share of): the average damage of the enemies' weapon mounts, else of the
    /// templates', else the classic shot.
    fn enemy_ref_damage(&self) -> f32 {
        let (mut sum, mut n) = (0.0f32, 0u32);
        let boss = |m: &MechState| self.director.templates.get((m.kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss);
        for j in 1..self.mechs.len().min(self.mounts.len()) {
            // a boss's guns are not the side's typical gun (they would make every gunship hit like a boss)
            if self.mechs[j].team != 0 && !boss(&self.mechs[j]) {
                for m in &self.mounts[j] {
                    sum += m.damage;
                    n += 1;
                }
            }
        }
        if n == 0 {
            for t in self.director.templates.iter().filter(|t| !t.boss) {
                for m in &t.mounts {
                    sum += m.damage;
                    n += 1;
                }
            }
        }
        if n > 0 && sum > 0.0 {
            sum / n as f32
        } else {
            SHOT_DAMAGE
        }
    }

    /// The player's typical gun (a friendly vehicle's shots and bombs are a share of it).
    fn player_ref_damage(&self) -> f32 {
        match self.mounts.first().filter(|m| !m.is_empty()) {
            Some(m) => (m.iter().map(|x| x.damage).sum::<f32>() / m.len() as f32).max(SHOT_DAMAGE * 0.5),
            None => self.weapons.first().map_or(SHOT_DAMAGE, |w| w.damage),
        }
    }

    /// An ordinary enemy bot's hit points this wave (vehicle hit points are a share of it).
    fn enemy_ref_hp(&self, hp_mult: f32) -> f32 {
        let t: Vec<f32> = self.director.templates.iter().filter(|t| !t.boss).map(|t| t.spec.cubes.iter().map(|c| c.hp).sum::<f32>()).collect();
        let avg = if t.is_empty() { 400.0 } else { t.iter().sum::<f32>() / t.len() as f32 };
        avg * hp_mult.max(0.05)
    }

    fn open_near(&self, at: [f32; 2]) -> [f32; 2] {
        self.table.nav.nearest_open(at[0], at[1], 12).unwrap_or(at)
    }

    /// A new wave's vehicles (none in a tournament match).
    pub(super) fn spawn_wave_vehicles(&mut self, hp_mult: f32) {
        if !self.vehicles_enabled || self.waves.match_mode {
            return;
        }
        // a coast: the wave's fleet comes in on the water farthest from the player
        if !self.table.water.is_empty() {
            let power = self.enemy_ref_damage();
            let hp = self.enemy_ref_hp(hp_mult);
            let p = self.mechs[0].pos;
            let mut tiles: Vec<[f32; 2]> = self.table.water.iter().map(|b| [b.center[0], b.center[2]]).collect();
            tiles.sort_by(|a, b| ((b[0] - p[0]).dhypot(b[1] - p[2])).total_cmp(&(a[0] - p[0]).dhypot(a[1] - p[2])));
            let fleet = wave_fleet(self.director.wave);
            let room = MAX_HOSTILE.saturating_sub(self.vehicles.iter().filter(|v| v.alive && v.team != 0).count());
            for (k, kind) in fleet.into_iter().take(room).enumerate() {
                // every other tile down the far list, so the ships do not start on top of each other
                if let Some(at) = tiles.get(k * 2).or(tiles.last()).copied() {
                    let mut v = Vehicle::new(kind, 1, at, heading(p[0] - at[0], p[2] - at[1]), power, hp);
                    v.stealth = stealth_build(kind, self.director.wave, k as u32);
                    v.yaw += std::f32::consts::FRAC_PI_2; // broadside to the beach as it arrives
                    self.add_vehicle(v);
                }
            }
        }
        let [tanks, gunships, bombers] = wave_vehicles(self.director.wave);
        if tanks + gunships + bombers == 0 {
            return;
        }
        let power = self.enemy_ref_damage();
        let hp = self.enemy_ref_hp(hp_mult);
        let half = self.table.layout.half_extents();
        let p = self.mechs[0].pos;
        // tanks roll in along the far end of the table from the player
        let far = if p[0] > 0.0 { -1.0 } else { 1.0 };
        for k in 0..tanks {
            let z = ((k as f32 + 0.5) / tanks as f32 * 2.0 - 1.0) * (half[1] - 60.0);
            let at = self.open_near([far * (half[0] - 50.0), z]);
            let mut v = Vehicle::new(VehicleKind::Tank, 1, at, heading(p[0] - at[0], p[2] - at[1]), power, hp);
            v.stealth = stealth_build(VehicleKind::Tank, self.director.wave, k);
            self.add_vehicle(v);
        }
        // gunships come in over the corners
        for k in 0..gunships {
            let c = [if k % 2 == 0 { far } else { -far }, if (k / 2) % 2 == 0 { -1.0 } else { 1.0 }];
            let at = [c[0] * (half[0] - 30.0), c[1] * (half[1] - 30.0)];
            let mut v = Vehicle::new(VehicleKind::Helicopter, 1, at, heading(p[0] - at[0], p[2] - at[1]), power, hp);
            v.stealth = stealth_build(VehicleKind::Helicopter, self.director.wave, k);
            self.add_vehicle(v);
        }
        // fighter-bombers wait off the table and make their first passes a few seconds in, one after another
        for k in 0..bombers {
            self.add_vehicle(Vehicle::bomber_waiting(1, power, hp, 6.0 + k as f32 * 1.8, k as u16));
        }
    }

    /// Whether a boss calls its squadron on its move number `n` (from 1) of this fight.
    pub(super) fn boss_calls_on(&self, n: u32) -> bool {
        n % if self.director.wave < 25 { EARLY_BOSS_CALLS_EVERY } else { 2 } == 1
    }

    /// A boss calls in a squadron: gunships at first, a wing of fighter-bombers from the first tournament, everything at once from wave 50.
    pub(super) fn boss_squadron(&mut self, at: [f32; 3]) {
        let hostile = self.vehicles.iter().filter(|v| v.alive && v.team != 0).count();
        if !self.vehicles_enabled || hostile >= MAX_HOSTILE {
            return;
        }
        let wave = self.director.wave;
        let power = self.enemy_ref_damage();
        let hp = self.enemy_ref_hp(self.difficulty.wave_hp_multiplier(wave).min(self.hp_cap));
        let (gunships, bombers, tanks) = if wave >= 50 {
            (3, 3, 2)
        } else if wave >= 25 {
            (0, 3, 0)
        } else {
            let up = self.vehicles.iter().filter(|v| v.alive && v.team != 0 && v.kind == VehicleKind::Helicopter).count();
            if up >= EARLY_BOSS_GUNSHIPS {
                return;
            }
            (1, 0, 0) // an early boss calls one gunship (two killed a starter bot in seconds: 2026-11-27, every system on by default)
        };
        let mut add = Vec::new();
        let n = self.vehicles.len() as u16;
        for k in 0..gunships {
            add.push(Vehicle::new(VehicleKind::Helicopter, 1, [at[0] + (k as f32 - 1.0) * 30.0, at[2] + 25.0], 0.0, power, hp));
        }
        for k in 0..bombers {
            add.push(Vehicle::bomber_waiting(1, power, hp, 2.0 + k as f32 * 0.3, n + k as u16));
        }
        for k in 0..tanks {
            let spot = self.open_near([at[0] + (k as f32 * 2.0 - 1.0) * 40.0, at[2] - 30.0]);
            add.push(Vehicle::new(VehicleKind::Tank, 1, spot, 0.0, power, hp));
        }
        add.truncate(MAX_HOSTILE - hostile);
        for v in add {
            self.add_vehicle(v);
        }
    }

    fn push_shot(&mut self, s: Shot) {
        if self.flying.shots.len() >= MAX_SHOTS {
            self.flying.shots.remove(0);
        }
        self.flying.shots.push(s);
    }

    /// A tank does not drive through a pillar: push it out to the side it is nearest.
    fn tank_clear(&self, v: &mut Vehicle) {
        let r = v.kind.stats().radius * 0.8;
        for b in &self.table.pillars {
            if b.center[1] + b.half[1] < 3.0 {
                continue;
            }
            let q = [v.pos[0].clamp(b.center[0] - b.half[0], b.center[0] + b.half[0]), v.pos[2].clamp(b.center[2] - b.half[2], b.center[2] + b.half[2])];
            let (dx, dz) = (v.pos[0] - q[0], v.pos[2] - q[1]);
            let d = dx.dhypot(dz);
            if d >= r {
                continue;
            }
            if d > 1e-3 {
                v.pos[0] += dx / d * (r - d);
                v.pos[2] += dz / d * (r - d);
            } else {
                // its centre is inside: out along the shallower side
                let px = b.half[0] - (v.pos[0] - b.center[0]).abs();
                let pz = b.half[2] - (v.pos[2] - b.center[2]).abs();
                if px < pz {
                    v.pos[0] += (px + r) * (v.pos[0] - b.center[0]).signum();
                } else {
                    v.pos[2] += (pz + r) * (v.pos[2] - b.center[2]).signum();
                }
            }
        }
    }

    /// Every vehicle, one step: it moves, aims and fires; a friendly one fights the enemy nearest the player (it guards you).
    pub(super) fn step_vehicles(&mut self) {
        if self.vehicles.is_empty() {
            return;
        }
        let half = self.table.layout.half_extents();
        let player_mech = self.mechs.first().filter(|m| !m.dead).copied();
        let player = player_mech.map(|m| m.pos);
        let mut foes: Vec<([f32; 3], Option<f32>)> = self
            .mechs
            .iter()
            .filter(|m| m.team != 0 && !m.dead && m.kind != SWARM_KIND)
            .map(|m| (m.pos, crate::ai::hidden(m).then(|| crate::ai::detect_range(m).powi(2))))
            .collect();
        foes.extend(self.vehicles.iter().filter(|v| v.team != 0 && v.active() && v.kind != VehicleKind::Bomber).map(|v| (v.pos, None)));
        let enemy_vpos: Vec<(u32, [f32; 3])> = self.vehicles.iter().filter(|v| v.team != 0 && v.alive).map(|v| (v.id, v.pos)).collect();
        let mut vs = std::mem::take(&mut self.vehicles);
        let water = self.table.water.clone();
        let sea = |x: f32, z: f32| water.is_empty() || in_boxes(&water, x, z);
        let mut escorts = vs.iter().filter(|v| v.alive && v.escort).count();
        let carriers = vs.iter().filter(|v| v.alive && v.kind == VehicleKind::Carrier).count();
        let mut launched: Vec<Vehicle> = Vec::new();
        let piloted_vid = match self.rts.pilot {
            Some(RtsPilot::Vehicle(vid)) => Some(vid),
            _ => None,
        };
        let pilot_cmd = self.rts.pilot_cmd.unwrap_or_default();
        // a plane cannot sidestep: left and right swing the look instead, and it banks round after it
        if vs.iter().any(|v| Some(v.id) == piloted_vid && v.kind == VehicleKind::Bomber) {
            if let Some(m) = self.mechs.first_mut() {
                let swing = pilot_cmd.strafe as f32 / 127.0 * crate::vehicle::BOMBER_TURN * DT;
                m.aim_yaw += swing;
                m.torso_yaw += swing;
            }
        }
        // Q and E (the leg turn; with the torso locked they come in as strafe) train a battleship's turrets
        if vs.iter().any(|v| Some(v.id) == piloted_vid && v.kind == VehicleKind::Battleship) {
            if let Some(m) = self.mechs.first_mut() {
                let train = pilot_cmd.leg_turn as f32 / 127.0 * crate::vehicle::BATTERY_TRAIN * DT;
                m.aim_yaw += train;
                m.torso_yaw += train;
            }
        }
        let (pilot_aim_yaw, pilot_aim_pitch) = self.mechs.first().map_or((0.0, 0.0), |m| (m.aim_yaw, m.aim_pitch));
        for v in vs.iter_mut() {
            let act = if piloted_vid == Some(v.id) && v.team == 0 && v.alive {
                let fire = pilot_cmd.buttons & crate::command::BTN_FIRE_1 != 0;
                let alt_fire = pilot_cmd.buttons & crate::command::BTN_FIRE_2 != 0;
                v.step_manual(pilot_cmd.throttle, pilot_cmd.strafe, pilot_aim_yaw, pilot_aim_pitch, fire, alt_fire, half, &sea)
            } else {
                let target = if self.rts.mode && v.kind == VehicleKind::Frigate && v.order_pos.is_none() {
                    self.rts
                        .circles
                        .iter()
                        .filter(|c| c.water)
                        .min_by(|a, b| {
                            let da = (a.pos[0] - v.pos[0]).dhypot(a.pos[1] - v.pos[2]);
                            let db = (b.pos[0] - v.pos[0]).dhypot(b.pos[1] - v.pos[2]);
                            da.total_cmp(&db)
                        })
                        .map(|c| [c.pos[0], 0.0, c.pos[1]])
                } else if v.team == 0 {
                    let forced = v.order_target.and_then(|t| match t {
                        crate::vehicle::RtsTarget::Vehicle(id) => enemy_vpos.iter().find(|(vid, _)| *vid == id).map(|(_, p)| *p),
                        crate::vehicle::RtsTarget::Mech(mi) => {
                            self.mechs.get(mi).filter(|m| !m.dead && m.team != 0).map(|m| [m.pos[0], m.pos[1] - m.drop, m.pos[2]])
                        }
                    });
                    if v.order_target.is_some() && forced.is_none() {
                        v.order_target = None;
                    }
                    forced.or_else(|| {
                        let from = v.order_pos.map(|o| [o[0], 0.0, o[1]]).or(player).unwrap_or(v.pos);
                        foes.iter()
                            .filter(|(p, lim)| lim.is_none_or(|r2| d2(*p, v.pos) <= r2))
                            .map(|(p, _)| *p)
                            .min_by(|a, b| d2(*a, from).total_cmp(&d2(*b, from)))
                    })
                } else if let Some((at, _)) = self.gadgets.decoy.filter(|_| v.decoy_fooled && player_mech.is_some()) {
                    Some(at)
                } else {
                    player_mech
                        .filter(|m| !crate::ai::hidden(m) || d2(m.pos, v.pos) <= crate::ai::detect_range(m).powi(2))
                        .map(|m| [m.pos[0], m.pos[1] - m.drop, m.pos[2]])
                };
                if v.kind.naval() {
                    v.step_sea(target, half, &sea)
                } else {
                    v.step(target, half)
                }
            };
            // the player launches their own carrier's aircraft: its own launch timer must not keep taking the deck
            if act.launch && self.rts.mode && v.team == 0 {
                v.cool = 0.0;
            }
            let auto_launch = act.launch && !(self.rts.mode && v.team == 0);
            if auto_launch && escorts < carriers * crate::vehicle::CARRIER_MAX_AIRCRAFT as usize {
                // off the deck: gunships, and a fighter-bomber every third launch
                v.passes = v.passes.wrapping_add(1);
                let mut a = if v.passes % 3 == 0 {
                    Vehicle::bomber_waiting(v.team, v.power, v.max_hp / v.kind.stats().hp, 1.8, v.passes)
                } else {
                    Vehicle::new(VehicleKind::Helicopter, v.team, [v.pos[0], v.pos[2]], v.yaw, v.power, v.max_hp / v.kind.stats().hp)
                };
                a.escort = true;
                a.id = self.next_vehicle_id;
                self.next_vehicle_id += 1;
                launched.push(a);
                escorts += 1;
            }
            if v.kind == VehicleKind::Tank && v.alive {
                self.tank_clear(v);
            }
            let owner = if v.team == 0 { FRIENDLY_VEHICLE } else { ENEMY_VEHICLE };
            let st = v.kind.stats();
            let (shot_kind, shot_dmg, shot_elem, shot_mix) = match v.loadout {
                Some(lo) if lo.damage > 0.0 => (lo.kind, lo.damage, lo.elem, lo.mix),
                _ => (WeaponKind::Explosive, v.power * st.damage, EXPLOSION_STYLE, [0; crate::projectile::SYNERGIES]),
            };
            let shot = |pos: [f32; 3], vel: [f32; 3], ttl: f32| Shot {
                pos,
                vel,
                ttl,
                owner,
                kind: shot_kind as u8,
                dmg: shot_dmg,
                elem: shot_elem,
                mix: shot_mix,
                pierce: 0,
                seek: false,
                stray: 0.0,
                prey: None,
                area: 0.0,
                straight: true,
                procs: 0,
            };
            if let Some((from, dir)) = act.fire {
                self.push_shot(shot(from, dir.map(|c| c * st.shot_speed), 3.0));
                self.events.flashes.push(from);
                self.events.fired.push(Fired { pos: from, owner, elem: shot_elem, kind: shot_kind as u8 });
            }
            if let Some(at) = act.salvo {
                let share = if v.team == 0 { crate::vehicle::BATTERY_DAMAGE } else { st.damage };
                let [hl, _] = v.kind.hull();
                let a = forward(v.aim);
                for (k, z) in crate::vehicle::BATTERY_TURRETS.iter().enumerate() {
                    let turret = v.to_world([0.0, 6.0, z * hl]);
                    let from = [turret[0] + a[0] * 16.0, turret[1], turret[2] + a[1] * 16.0];
                    // the three fall close together, not on one point
                    let off = [(v.phase * 3.7 + k as f32 * 2.1).dsin() * 11.0, (v.phase * 2.3 + k as f32 * 4.4).dsin() * 11.0];
                    let target = [at[0] + off[0], 0.0, at[1] + off[1]];
                    let total = 1.2 + (target[0] - from[0]).dhypot(target[2] - from[2]) / 320.0;
                    self.flying.naval_shells.push(NavalShell { from, target, left: total + k as f32 * 0.14, total, owner, dmg: v.power * share });
                }
            }
            if let Some(b) = act.bomb {
                let f = forward(v.yaw);
                self.push_shot(shot(b, [f[0] * st.speed * 0.3, -55.0, f[1] * st.speed * 0.3], 4.0));
            }
        }
        vs.retain(|v| v.alive);
        vs.extend(launched);
        self.vehicles = vs;
        if let Some(RtsPilot::Vehicle(vid)) = self.rts.pilot {
            if !self.vehicles.iter().any(|v| v.id == vid && v.alive) {
                self.rts.pilot = None;
            }
        }
        if self.rts.mode {
            self.step_carrier_rts();
            if let Some(RtsPilot::Vehicle(vid)) = self.rts.pilot {
                if let Some(v) = self.vehicles.iter().find(|v| v.id == vid) {
                    if let Some(m) = self.mechs.first_mut() {
                        m.pos = v.pos;
                        m.integrity = (v.hp / v.max_hp).clamp(0.0, 1.0);
                    }
                }
            } else if let Some(RtsPilot::Mech(idx)) = self.rts.pilot {
                if let Some(pos) = self.mechs.get(idx).map(|b| b.pos) {
                    if let Some(m) = self.mechs.first_mut() {
                        m.pos = pos;
                    }
                }
            } else if let Some(c) = self.vehicles.iter().find(|v| v.team == 0 && v.alive && v.kind == VehicleKind::Carrier) {
                if let Some(m) = self.mechs.first_mut() {
                    m.pos = [c.pos[0], c.pos[1] + 5.0, c.pos[2]];
                    m.integrity = (c.hp / c.max_hp).clamp(0.0, 1.0);
                }
            } else if let Some(m) = self.mechs.first_mut() {
                m.dead = true;
                m.integrity = 0.0;
            }
            if self.rts.duel {
                if !self.vehicles.iter().any(|v| v.team == 1 && v.alive && v.kind == VehicleKind::Carrier) {
                    self.waves.match_result = Some(true);
                } else if !self.vehicles.iter().any(|v| v.team == 0 && v.alive && v.kind == VehicleKind::Carrier) {
                    self.waves.match_result = Some(false);
                }
            }
        }
    }

    /// Battleship shells fly their arcs and burst where they come down.
    pub(super) fn step_naval_shells(&mut self) {
        if self.flying.naval_shells.is_empty() {
            return;
        }
        let mut landed = Vec::new();
        for s in self.flying.naval_shells.iter_mut() {
            s.left -= DT;
            if s.left <= 0.0 {
                landed.push(*s);
            }
        }
        self.flying.naval_shells.retain(|s| s.left > 0.0);
        for s in landed {
            self.explode_sized(s.owner as usize, WeaponKind::Explosive, s.target, s.dmg, EXPLOSION_STYLE, 2.2);
        }
    }

    /// Where a piloted battleship's guns are laid right now: the middle of the salvo it would fire.
    pub(super) fn gun_mark(&self) -> Option<[f32; 2]> {
        let RtsPilot::Vehicle(vid) = self.rts.pilot? else { return None };
        let v = self.vehicles.iter().find(|v| v.id == vid && v.alive && v.kind == VehicleKind::Battleship)?;
        let r = crate::vehicle::battery_range(self.mechs.first()?.aim_pitch);
        Some(crate::vehicle::battery_target(v.pos, v.aim, r, self.table.layout.half_extents()))
    }

    fn step_carrier_rts(&mut self) {
        // the battle is decided: the economy and the rival stop
        if self.waves.match_result.is_some() {
            return;
        }
        for r in &mut self.rts.resources {
            *r = (*r + 2.0 * DT).min(RTS_RESOURCE_CAP);
        }
        let mut moved = Vec::new();
        for (ci, c) in self.rts.circles.iter_mut().enumerate() {
            let mut in_team = [false; 2];
            if c.water {
                for v in &self.vehicles {
                    if v.alive && v.kind == VehicleKind::Frigate && (v.pos[0] - c.pos[0]).dhypot(v.pos[2] - c.pos[1]) <= RTS_CIRCLE_RADIUS + 4.0 {
                        in_team[(v.team != 0) as usize] = true;
                    }
                }
            } else {
                for (j, m) in self.mechs.iter().enumerate() {
                    if j > 0 && !m.dead && (m.pos[0] - c.pos[0]).dhypot(m.pos[2] - c.pos[1]) <= RTS_CIRCLE_RADIUS {
                        in_team[(m.team != 0) as usize] = true;
                    }
                }
            }
            for t in 0..2usize {
                if in_team[t] && !in_team[1 - t] {
                    c.progress[t] = (c.progress[t] + DT / RTS_CIRCLE_HOLD).min(1.0);
                    if c.progress[t] >= 1.0 {
                        self.rts.resources[t] = (self.rts.resources[t] + RTS_CIRCLE_REWARD).min(RTS_RESOURCE_CAP);
                        moved.push((ci, c.water));
                    }
                } else {
                    c.progress[t] = (c.progress[t] - DT / RTS_CIRCLE_HOLD * 0.5).max(0.0);
                }
            }
        }
        for (ci, water) in moved {
            let spot = self.pick_rts_circle_spot(water);
            if let Some(c) = self.rts.circles.get_mut(ci) {
                c.pos = spot;
                c.progress = [0.0, 0.0];
            }
        }
        if self.rts.duel {
            // Point defense on both Carriers: intercepts incoming enemy shots within 60m.
            self.gadgets.pd_cd = (self.gadgets.pd_cd - DT).max(0.0);
            if self.gadgets.pd_cd <= 0.0 {
                self.gadgets.pd_cd = 0.45;
                let carriers: Vec<(u8, [f32; 3])> = self
                    .vehicles
                    .iter()
                    .filter(|v| v.alive && v.kind == VehicleKind::Carrier)
                    .map(|v| (v.team, [v.pos[0], v.pos[1] + 10.0, v.pos[2]]))
                    .collect();
                for (team, cpos) in carriers {
                    if let Some(si) = self.flying.shots.iter().position(|sh| {
                        self.team_of(sh.owner as usize) != team
                            && ((sh.pos[0] - cpos[0]).powi(2) + (sh.pos[1] - cpos[1]).powi(2) + (sh.pos[2] - cpos[2]).powi(2)).sqrt() <= 60.0
                    }) {
                        let sh = self.flying.shots.swap_remove(si);
                        self.events.arcs.push((cpos, sh.pos));
                        self.events.impacts.push(sh.pos);
                    }
                }
            }
            // Rival Carrier spends its resources on helicopters, fighter-bombers, capture frigates, and land capture squads.
            let enemy_air = self.vehicles.iter().filter(|v| v.team == 1 && v.alive && matches!(v.kind, VehicleKind::Helicopter | VehicleKind::Bomber)).count();
            let enemy_frigates = self.vehicles.iter().filter(|v| v.team == 1 && v.alive && v.kind == VehicleKind::Frigate).count();
            let enemy_squad = self.mechs.iter().enumerate().filter(|(i, m)| *i > 0 && m.team == 1 && !m.dead).count();
            let has_water_circle = self.rts.circles.iter().any(|c| c.water);
            if let Some(ci) = self.vehicles.iter().position(|v| v.team == 1 && v.alive && v.kind == VehicleKind::Carrier) {
                if enemy_squad < 2 && self.rts.resources[1] >= RTS_COST_SQUAD {
                    self.rts.resources[1] -= RTS_COST_SQUAD;
                    let cpos = self.vehicles[ci].pos;
                    let clamped = self.table.layout.clamp_inset(cpos[0], cpos[2], 24.0);
                    let spec = crate::body::BodySpec {
                        cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 120.0, core: true, head: true }],
                        ..Default::default()
                    };
                    let ai = AiParams { preferred_range: 60.0, ..Default::default() };
                    self.add_bot(1, [clamped[0], 0.0, clamped[1]], std::f32::consts::PI, &spec, vec![], Mobility::default(), Some(ai), 1);
                } else if has_water_circle && enemy_frigates == 0 && self.rts.resources[1] >= RTS_COST_FRIGATE {
                    self.rts.resources[1] -= RTS_COST_FRIGATE;
                    let c = self.vehicles[ci];
                    let mut f = Vehicle::new(VehicleKind::Frigate, 1, [c.pos[0] - 24.0, c.pos[2]], c.yaw, c.power, c.max_hp / c.kind.stats().hp);
                    f.escort = true;
                    f.id = self.next_vehicle_id;
                    self.next_vehicle_id += 1;
                    self.add_vehicle(f);
                } else if enemy_air < 4 && self.rts.resources[1] >= RTS_COST_BOMBER {
                    self.vehicles[ci].passes = self.vehicles[ci].passes.wrapping_add(1);
                    let c = self.vehicles[ci];
                    let launch_bomber = c.passes.is_multiple_of(2);
                    let cost = if launch_bomber { RTS_COST_BOMBER } else { RTS_COST_HELI };
                    self.rts.resources[1] -= cost;
                    let mut a = if launch_bomber {
                        Vehicle::bomber_waiting(1, c.power, c.max_hp / c.kind.stats().hp, 1.5, c.passes)
                    } else {
                        Vehicle::new(VehicleKind::Helicopter, 1, [c.pos[0], c.pos[2]], c.yaw, c.power, c.max_hp / c.kind.stats().hp)
                    };
                    a.escort = true;
                    a.id = self.next_vehicle_id;
                    self.next_vehicle_id += 1;
                    self.add_vehicle(a);
                }
            }
        }
    }

    /// The first vehicle in the fight, not of `team`, that the segment crosses: (index, fraction).
    pub(super) fn vehicle_hit_by(&self, p0: [f32; 3], p1: [f32; 3], team: u8) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (i, v) in self.vehicles.iter().enumerate().filter(|(_, v)| v.active() && v.team != team) {
            for (c, r) in v.hit_spheres().into_iter().chain(v.weak_points()) {
                if let Some(t) = crate::vehicle::segment_sphere(p0, p1, c, r) {
                    if best.is_none_or(|b| t < b.1) {
                        best = Some((i, t));
                    }
                }
            }
        }
        best
    }

    /// Where the segment p0 -> p1 crosses one of vehicle `i`'s weak spots, if it does (the spot's centre: the hit lands on it).
    pub(super) fn vehicle_weak_hit(&self, i: usize, p0: [f32; 3], p1: [f32; 3]) -> Option<[f32; 3]> {
        let v = self.vehicles.get(i)?;
        v.weak_points().into_iter().find(|(c, r)| crate::vehicle::segment_sphere(p0, p1, *c, *r).is_some()).map(|(c, _)| c)
    }

    /// A vehicle takes `damage`; destroyed, it bursts, scores like a bot and may drop a power-up.
    pub(super) fn vehicle_struck(&mut self, i: usize, damage: f32, at: [f32; 3]) {
        self.events.impacts.push(at);
        // a hit on a weak spot is critical
        let crit =
            self.vehicles[i].weak_points().iter().any(|(c, r)| ((at[0] - c[0]).powi(2) + (at[1] - c[1]).powi(2) + (at[2] - c[2]).powi(2)).sqrt() <= r * 1.05);
        let damage = if crit {
            self.events.crits.push(at);
            damage * crate::vehicle::CRIT
        } else {
            damage
        };
        if self.vehicles[i].hurt(damage) {
            let v = self.vehicles[i];
            self.flying.blasts.push(Blast { pos: v.pos, radius: v.kind.stats().radius * 2.2, kind: WeaponKind::Explosive });
            if v.team != 0 {
                self.director.kills += 1;
                self.director.score = award_kill(self.director.score, self.director.wave);
                // (a lookup by kind that only knew the first three: sinking a ship indexed past it and stopped the game)
                let (power, splitter, bonus) = vehicle_drops(v.kind);
                self.roll_power_drop([v.pos[0], 0.0, v.pos[2]], power);
                // vehicles carry Splitters too (the user, 2026-11-27); the big ships always do, and finer ones
                let wave = self.director.wave;
                let r = self.rng.stream("loot");
                let (roll, r1, r2) = (r.next_f32(), r.next_f32(), r.next_f32());
                if roll < splitter && !self.waves.match_mode {
                    let rarity = crate::loot::splitter_rarity(wave, bonus, r1, r2);
                    self.loot.pickups.push(Pickup { pos: [v.pos[0], 0.0, v.pos[2]], drop: LootDrop::Tile(LootTile::new("Splitter", rarity)), age: 0.0 });
                }
            }
        }
    }

    /// A blast reaches the vehicles of the other side: full at the centre, `edge` of it at the radius (a gunship high over a ground burst is
    /// out of it: aircraft are brought down by direct hits).
    pub(super) fn blast_vehicles(&mut self, owner: usize, pos: [f32; 3], radius: f32, damage: f32, edge: f32) {
        if self.vehicles.is_empty() || radius <= 0.0 {
            return;
        }
        let team = self.team_of(owner);
        let mult = self.rule_mult(owner);
        for i in 0..self.vehicles.len() {
            let v = self.vehicles[i];
            if !v.active() || v.team == team {
                continue;
            }
            let d = (d2(v.pos, pos).sqrt() - v.kind.stats().radius).max(0.0);
            if d > radius {
                continue;
            }
            let dmg = damage * (1.0 - (1.0 - edge) * (d / radius).clamp(0.0, 1.0)) * mult;
            self.vehicle_struck(i, dmg, v.pos);
        }
    }

    /// Nuclear Rounds: a share of every hit the player lands is banked, and goes off as a nuclear burst where the last one landed.
    pub(super) fn bank_nuke(&mut self, owner: usize, damage: f32, at: [f32; 3]) {
        if owner == 0 && self.powers.on && self.powers.running(PowerKind::NukeRounds) && damage > 0.0 {
            self.powers.nuke_bank += damage * NUKE_SHARE;
            self.powers.nuke_at = at;
        }
    }

    /// A destroyed enemy may leave a power-up (`chance`, or certainly after `PITY` kills without one).
    pub(super) fn roll_power_drop(&mut self, at: [f32; 3], chance: f32) {
        if !self.powers.on || self.waves.match_mode {
            return;
        }
        let wave = self.director.wave;
        let r = self.rng.stream("power");
        let (roll, pick) = (r.next_f32(), r.next_f32());
        self.powers.dry += 1;
        if roll < chance || self.powers.dry >= PITY {
            self.powers.dry = 0;
            self.powers.drops.push(PowerDrop { kind: crate::powerup::pick(wave, pick), pos: [at[0], 0.0, at[2]], age: 0.0, told: false });
        }
    }

    /// A new wave: a new block clears what was held, and power-ups left on the table fly to the player if there is room.
    pub(super) fn powers_new_wave(&mut self) {
        if !self.powers.on {
            return;
        }
        self.powers.new_wave(self.director.wave);
        for d in std::mem::take(&mut self.powers.drops) {
            if self.powers.held.len() < SLOTS {
                self.powers.take(d.kind);
            }
        }
        self.powers.active.clear();
        self.powers.nuke_bank = 0.0;
    }

    /// The power-up keys, the timers, Nuclear Rounds' bursts and picking up drops; one tick.
    pub(super) fn step_powers(&mut self, use_pressed: bool, next_pressed: bool) {
        if !self.powers.on {
            return;
        }
        self.powers.tick(DT);
        if next_pressed {
            self.powers.select_next();
        }
        if use_pressed && !self.mechs[0].dead && self.director.phase == Phase::Fighting {
            if let Some(k) = self.powers.use_selected() {
                self.apply_power(k);
            }
        }
        if self.powers.nuke_bank > 0.0 && self.powers.nuke_cd <= 0.0 {
            let (d, at) = (self.powers.nuke_bank, self.powers.nuke_at);
            self.powers.nuke_bank = 0.0;
            self.powers.nuke_cd = NUKE_EVERY;
            self.explode_nuclear(0, at, d, NUCLEAR_STYLE, 1.0);
        }
        if self.mechs[0].dead {
            return;
        }
        let p = self.mechs[0].pos;
        let reach = POWER_REACH + self.tiles.magnet;
        let mut k = 0;
        while k < self.powers.drops.len() {
            let d = self.powers.drops[k];
            if (d.pos[0] - p[0]).dhypot(d.pos[2] - p[2]) <= reach {
                if self.powers.held.len() < SLOTS {
                    self.powers.drops.remove(k);
                    self.powers.take(d.kind);
                    continue;
                }
                if !d.told {
                    self.powers.drops[k].told = true;
                    self.powers.events.push(PowerEvent::Full(d.kind));
                }
            }
            k += 1;
        }
    }

    /// Three bombers in a V come in from behind bot `i` along its aim and carpet the whole line, on its side.
    pub(super) fn air_strike(&mut self, i: usize) {
        let m = self.mechs[i];
        let (p, yaw) = (m.pos, m.aim_yaw);
        let f = forward(yaw);
        let side = [-f[1], f[0]];
        let half = self.table.layout.half_extents();
        let back = half[0].max(half[1]) + 100.0;
        let power = self.player_ref_damage() * 2.0;
        let hp = self.enemy_ref_hp(1.0);
        for n in 0..3 {
            let lat = (n as f32 - 1.0) * 34.0;
            let behind = back + (n as f32 - 1.0).abs() * 30.0;
            let at = [p[0] - f[0] * behind + side[0] * lat, p[2] - f[1] * behind + side[1] * lat];
            let mut v = Vehicle::new(VehicleKind::Bomber, m.team, at, yaw, power, hp);
            v.one_pass = true;
            v.cool = 0.0;
            self.add_vehicle(v);
        }
    }

    fn apply_power(&mut self, k: PowerKind) {
        let p = self.mechs[0].pos;
        match k {
            PowerKind::Repair => {
                if let Some(b) = self.bodies[0].as_mut() {
                    let amount = b.max_hp() * 0.5;
                    b.heal(amount);
                    self.mechs[0].integrity = b.integrity();
                    self.mechs[0].regions = b.regions();
                }
            }
            PowerKind::AirStrike => self.air_strike(0),
            PowerKind::Gunship => {
                let mut v = Vehicle::new(
                    VehicleKind::Helicopter,
                    0,
                    [p[0] + 30.0, p[2] + 30.0],
                    self.mechs[0].torso_yaw,
                    self.player_ref_damage() * 1.5,
                    self.enemy_ref_hp(1.0) * 2.0,
                );
                v.life = k.seconds();
                self.add_vehicle(v);
                // on a coast an escort comes too: a friendly frigate on the water nearest the player (from the road map: escort ships)
                if !self.table.water.is_empty() {
                    let near = self
                        .table
                        .water
                        .iter()
                        .map(|b| [b.center[0], b.center[2]])
                        .min_by(|a, b| (a[0] - p[0]).dhypot(a[1] - p[2]).total_cmp(&(b[0] - p[0]).dhypot(b[1] - p[2])));
                    if let Some(at) = near {
                        let mut f = Vehicle::new(VehicleKind::Frigate, 0, at, self.mechs[0].torso_yaw, self.player_ref_damage(), self.enemy_ref_hp(1.0) * 3.0);
                        f.life = k.seconds();
                        self.add_vehicle(f);
                    }
                }
            }
            // timed: `Powers::active` carries them, and `rule_mult`, `armor_for` and `bank_nuke` read it
            PowerKind::Overdrive | PowerKind::Bubble | PowerKind::NukeRounds => {}
        }
    }

    /// Fold the two layers into the state hash, only when on.
    pub(super) fn hash_vehicles_and_powers(&self, h: &mut StateHasher) {
        if !self.vehicles.is_empty() {
            h.u32(self.vehicles.len() as u32);
            for v in &self.vehicles {
                h.u32(v.kind as u32 | (v.team as u32) << 8 | (v.alive as u32) << 16 | (v.stealth as u32) << 17);
                for c in v.pos {
                    h.f32(c);
                }
                h.f32(v.yaw);
                h.f32(v.aim);
                h.f32(v.hp);
                h.f32(v.wait);
                h.f32(v.cool);
            }
        }
        if self.powers.on {
            h.u32(self.powers.held.len() as u32);
            for k in &self.powers.held {
                h.u32(*k as u32);
            }
            for (k, t) in &self.powers.active {
                h.u32(*k as u32);
                h.f32(*t);
            }
            h.u32(self.powers.drops.len() as u32);
            h.f32(self.powers.nuke_bank);
            h.u32(self.powers.dry);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_players_deck_is_free_again_after_a_launch() {
        let mut w = World::new(5, 1);
        w.set_carrier_mode(true);
        w.set_carrier_duel(true);
        for _ in 0..600 {
            w.tick(&[]);
        }
        assert_eq!(w.carrier_slot_offer(0).1, None, "nothing was launched: the deck is free");
        w.launch_carrier_slot(0).expect("a helicopter");
        for _ in 0..240 {
            w.tick(&[]);
        }
        assert_ne!(w.carrier_slot_offer(0).1, Some("reloading"));
    }

    #[test]
    fn an_ordered_tank_drives_to_its_mark_even_with_a_foe_the_other_way() {
        let mut v = crate::vehicle::Vehicle::new(crate::vehicle::VehicleKind::Tank, 0, [0.0, 0.0], 0.0, 1.0, 1.0);
        v.order_pos = Some([150.0, 0.0]);
        for _ in 0..1800 {
            v.step(Some([-200.0, 0.0, 0.0]), [400.0, 400.0]);
            if v.order_pos.is_none() {
                break;
            }
        }
        assert!(v.order_pos.is_none(), "it arrived: {:?}", v.pos);
        assert!((v.pos[0] - 150.0).abs() <= 25.0, "{:?}", v.pos);
    }

    use super::*;

    fn world() -> World {
        let mut w = World::new(7, 1);
        w.set_bot_scale(1.0);
        w
    }

    #[test]
    fn a_vehicle_shell_deals_its_damage_once_however_many_cubes_its_blast_covers() {
        // a 6 x 6 x 6 block of sturdy cubes: a blast at its middle reaches dozens of them
        let block = |w: &mut World| {
            let mut cubes = Vec::new();
            for x in -3..3 {
                for y in 0..6 {
                    for z in -3..3 {
                        cubes.push(crate::body::CubeSpec {
                            cell: [x, y, z],
                            group: crate::body::GROUP_TORSO,
                            hp: 1.0e6,
                            core: x == 0 && y == 0 && z == 0,
                            head: false,
                        });
                    }
                }
            }
            w.set_body(0, &crate::body::BodySpec { cubes, rig: None, arms: None });
        };
        let dealt = |owner: usize| {
            let mut w = world();
            block(&mut w);
            let at = [w.mechs[0].pos[0], w.mechs[0].pos[1] + 6.0, w.mechs[0].pos[2]];
            let before = w.waves.tel.taken;
            w.explode(owner, WeaponKind::Explosive, at, 500.0, EXPLOSION_STYLE);
            w.waves.tel.taken - before
        };
        let shell = dealt(ENEMY_VEHICLE as usize);
        assert!(shell > 400.0 && shell <= 500.0 * 1.001, "a 500-damage shell deals 500 in all, not 500 a cube: {shell}");
    }

    fn coast_world() -> World {
        let mut w = world();
        w.set_terrain(crate::recipes::build(crate::recipes::Family::Coast, &w.table.layout.clone(), 3, 0));
        w.set_vehicles_enabled(true);
        assert!(!w.table.water.is_empty(), "a coast has a sea");
        w
    }

    #[test]
    fn weak_spots_take_triple_damage_ships_are_hit_end_to_end_and_wear_slows_a_vehicle() {
        let mut w = world();
        let i = w.spawn_vehicle(VehicleKind::Tank, 1, [0.0, -200.0], 0.0);
        w.vehicles[i].wait = 0.0;
        let v = w.vehicles[i];
        let hp = v.hp;
        // an ordinary hit on the hull, then one on the engine deck
        w.vehicle_struck(i, 10.0, [v.pos[0], v.pos[1], v.pos[2] - 8.0]);
        let plain = hp - w.vehicles[i].hp;
        let (spot, _) = v.weak_points()[0];
        w.vehicle_struck(i, 10.0, spot);
        let crit = hp - plain - w.vehicles[i].hp;
        assert!((crit - plain * crate::vehicle::CRIT).abs() < 1e-3, "a weak spot takes {} times: {plain} then {crit}", crate::vehicle::CRIT);
        assert_eq!(w.events.crits.len(), 1, "and the crit is shown");
        // a shot through the engine deck lands on it
        let (p0, p1) = ([spot[0], spot[1] + 30.0, spot[2]], [spot[0], spot[1] - 30.0, spot[2]]);
        assert_eq!(w.vehicle_weak_hit(i, p0, p1), Some(spot));
        // a battleship's bow is a target, not a ghost
        let b = w.spawn_vehicle(VehicleKind::Battleship, 1, [0.0, -400.0], 0.0);
        w.vehicles[b].wait = 0.0;
        let bow = w.vehicles[b].to_world([0.0, 0.0, -VehicleKind::Battleship.hull()[0] * 0.9]);
        assert!(
            w.vehicle_hit_by([bow[0] - 40.0, bow[1], bow[2]], [bow[0] + 40.0, bow[1], bow[2]], 0).is_some_and(|(k, _)| k == b),
            "a shot across the bow hits it"
        );
        // hurt, it is slower to move and turn
        let whole = w.vehicles[i].kind.stats().speed;
        w.vehicles[i].hp = w.vehicles[i].max_hp * 0.1;
        assert!(w.vehicles[i].stats_now().speed < whole * 0.7, "worn down, it slows");
    }

    #[test]
    fn every_vehicle_can_be_destroyed_and_the_big_ships_always_leave_a_splitter() {
        for kind in VehicleKind::ALL {
            let mut w = world();
            let i = w.spawn_vehicle(kind, 1, [0.0, -200.0], 0.0);
            w.vehicles[i].wait = 0.0;
            let at = w.vehicles[i].pos;
            let hp = w.vehicles[i].hp;
            w.vehicle_struck(i, hp + 1.0, at); // a ship's sinking used to index past a three-entry table and stop the game
            assert!(!w.vehicles[i].alive, "{kind:?} went down");
            let splitters = w.loot.pickups.iter().filter(|p| matches!(&p.drop, LootDrop::Tile(t) if t.tile_type == "Splitter")).count();
            if matches!(kind, VehicleKind::Battleship | VehicleKind::Carrier) {
                assert_eq!(splitters, 1, "{kind:?} always leaves a Splitter");
            }
        }
    }

    #[test]
    fn a_coast_brings_every_ship_in_turn_ending_with_a_carrier_group() {
        let all: Vec<VehicleKind> = (11..=15).flat_map(wave_fleet).collect();
        for k in [VehicleKind::Frigate, VehicleKind::Destroyer, VehicleKind::Cruiser, VehicleKind::Battleship, VehicleKind::Carrier] {
            assert!(all.contains(&k), "{k:?} sails in waves 11-15");
        }
        assert_eq!(wave_fleet(15)[0], VehicleKind::Carrier, "the last coast wave is the carrier group");
        assert!(wave_fleet(76).len() > wave_fleet(1).len(), "later fleets are bigger");
    }

    #[test]
    fn on_a_coast_the_gunship_power_brings_an_escort_frigate_that_leaves_with_it() {
        let mut w = coast_world();
        w.apply_power(PowerKind::Gunship);
        let escort = w.vehicles.iter().position(|v| v.kind == VehicleKind::Frigate && v.team == 0).expect("a friendly frigate");
        assert!(w.table.terrain.water_at(w.vehicles[escort].pos[0], w.vehicles[escort].pos[2]), "on the water");
        for _ in 0..((PowerKind::Gunship.seconds() + 1.0) * 60.0) as u32 {
            w.tick(&[]);
        }
        assert!(!w.vehicles.iter().any(|v| v.kind == VehicleKind::Frigate && v.team == 0 && v.alive), "and it leaves when the power-up ends");
        // inland, no escort
        let mut w = world();
        w.apply_power(PowerKind::Gunship);
        assert!(w.vehicles.iter().all(|v| v.kind != VehicleKind::Frigate));
    }

    #[test]
    fn low_observable_builds_turn_up_only_in_later_waves() {
        assert!(
            !stealth_build(VehicleKind::Helicopter, 39, 0) && stealth_build(VehicleKind::Helicopter, 40, 0) && !stealth_build(VehicleKind::Helicopter, 40, 1)
        );
        assert!(!stealth_build(VehicleKind::Tank, 59, 0) && stealth_build(VehicleKind::Tank, 60, 0) && !stealth_build(VehicleKind::Tank, 60, 1));
        assert!(stealth_build(VehicleKind::Frigate, 50, 0) && !stealth_build(VehicleKind::Destroyer, 99, 0));
    }

    #[test]
    fn ships_never_leave_the_water_and_shell_the_beach() {
        let mut w = coast_world();
        let tiles: Vec<[f32; 2]> = w.table.water.iter().map(|b| [b.center[0], b.center[2]]).collect();
        for (k, kind) in [VehicleKind::Frigate, VehicleKind::Destroyer, VehicleKind::Cruiser, VehicleKind::Battleship].into_iter().enumerate() {
            let at = tiles[(k * 5) % tiles.len()];
            w.spawn_vehicle(kind, 1, at, 0.0);
        }
        let mut shells = 0;
        for _ in 0..60 * 40 {
            w.tick(&[]);
            shells += w.events.fired.iter().filter(|f| f.owner == ENEMY_VEHICLE).count();
            for v in w.vehicles().iter().filter(|v| v.kind.naval()) {
                assert!(in_boxes(&w.table.water, v.pos[0], v.pos[2]), "{:?} ran aground at ({:.0}, {:.0})", v.kind, v.pos[0], v.pos[2]);
            }
        }
        assert!(w.vehicles().iter().filter(|v| v.kind.naval()).count() == 4, "all four still afloat");
        assert!(shells >= 4, "the fleet shells the beach: {shells}");
    }

    #[test]
    fn a_carrier_launches_its_wing_until_it_is_sunk() {
        let mut w = coast_world();
        let at = [w.table.water[0].center[0], w.table.water[0].center[2]];
        let c = w.spawn_vehicle(VehicleKind::Carrier, 1, at, 0.0);
        for _ in 0..60 * 30 {
            w.tick(&[]);
        }
        let wing = w.vehicles().iter().filter(|v| v.escort && v.alive).count();
        assert!(wing >= 2 && wing <= crate::vehicle::CARRIER_MAX_AIRCRAFT as usize, "aircraft off the deck: {wing}");
        let i = w.vehicles().iter().position(|v| v.kind == VehicleKind::Carrier).expect("the carrier");
        let _ = c;
        w.vehicles[i].hp = 1.0;
        w.vehicles[i].hurt(10.0);
        let before = w.vehicles().iter().filter(|v| v.escort).count();
        for _ in 0..60 * 30 {
            w.tick(&[]);
        }
        assert!(w.vehicles().iter().all(|v| v.kind != VehicleKind::Carrier), "the carrier is gone");
        assert!(w.vehicles().iter().filter(|v| v.escort).count() <= before, "no launches after it sinks");
    }

    #[test]
    fn vehicles_come_in_from_weakest_to_strongest() {
        assert_eq!(wave_vehicles(5), [0, 0, 0]);
        assert_eq!(wave_vehicles(6)[0], 1, "tanks first");
        assert!((1..9).all(|w| wave_vehicles(w)[1] == 0), "then gunships from 9");
        assert!((1..13).all(|w| wave_vehicles(w)[2] == 0), "then fighter-bombers from 13");
        assert!(wave_vehicles(13)[2] >= 1);
        assert!(wave_vehicles(200).iter().all(|n| *n <= 5), "capped");
    }

    #[test]
    fn the_layers_are_off_by_default_and_the_hash_does_not_change() {
        let mut a = world();
        let mut b = world();
        b.set_vehicles_enabled(false);
        for _ in 0..120 {
            a.tick(&[]);
            b.tick(&[]);
        }
        assert_eq!(a.state_hash(), b.state_hash());
        assert!(a.vehicles().is_empty() && !a.powers().on);
    }

    #[test]
    fn every_vehicle_of_a_wave_and_of_a_boss_can_be_locked_by_itself() {
        // the owner, 2027-01-01: "I can't target either helicopter": they all had number 0
        use crate::command::BTN_TARGET_NEAR;
        let mut w = world();
        w.set_vehicles_enabled(true);
        w.set_powerups_enabled(true);
        w.apply_power(PowerKind::Gunship); // a friendly one first: it shared the number too
        w.director.wave = 40;
        w.spawn_wave_vehicles(1.0);
        w.director.wave = 60;
        w.boss_squadron([0.0, 0.0, -200.0]);
        let mut ids: Vec<u32> = w.vehicles.iter().map(|v| v.id).collect();
        assert!(ids.len() >= 6, "{}", ids.len());
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), w.vehicles.len(), "a number each");
        let foes: Vec<u32> = w.vehicles.iter().filter(|v| v.team != 0 && v.active()).map(|v| v.id).collect();
        let mut locked = Vec::new();
        for _ in 0..foes.len() + 2 {
            w.step_targeting(BTN_TARGET_NEAR);
            w.step_targeting(0);
            if let Some(crate::projectile::Prey::Vehicle(id)) = w.locked().map(|l| l.prey) {
                locked.push(id);
            }
        }
        assert!(foes.iter().all(|id| locked.contains(id)), "{foes:?} but locked {locked:?}");
    }

    #[test]
    fn drones_go_after_vehicles_and_hit_them() {
        use crate::drone::DroneKind;
        for target in [VehicleKind::Helicopter, VehicleKind::Tank] {
            for kind in [DroneKind::QuadRotor, DroneKind::HoverOrb, DroneKind::Spider, DroneKind::Flyer, DroneKind::Recon] {
                let mut w = world();
                w.mechs.truncate(1);
                w.bodies.truncate(1);
                let p = w.mechs[0].pos;
                let i = w.spawn_vehicle(target, 1, [p[0] + 90.0, p[2] - 60.0], 0.0);
                w.vehicles[i].hp = 1e6;
                w.vehicles[i].max_hp = 1e6;
                w.vehicles[i].power = 0.0;
                w.set_drones(&[kind]);
                let (mut fired, mut hits, mut hp) = (0, 0, 1e6);
                for _ in 0..1200 {
                    w.tick(&[]);
                    fired += w.events.fired.iter().filter(|f| f.owner == 0).count();
                    hits += (w.vehicles[i].hp < hp) as usize;
                    hp = w.vehicles[i].hp;
                }
                println!("{kind:?} at a {target:?}: {fired} fired, {hits} hit");
                assert!(fired > 3 && hits * 4 >= fired, "{kind:?} at a {target:?}: {fired} fired, {hits} hit");
            }
        }
    }

    #[test]
    fn a_player_shot_brings_down_an_enemy_gunship_and_a_tank_shell_hurts_the_player() {
        let mut w = world();
        w.set_powerups_enabled(true);
        let i = w.spawn_vehicle(VehicleKind::Helicopter, 1, [0.0, -120.0], 0.0);
        let v = w.vehicles()[i];
        // a kinetic shot from the player straight at it
        let from = [0.0, v.pos[1], -20.0];
        let dir = [0.0, 0.0, -1.0];
        let before = w.vehicles()[i].hp;
        w.flying.shots.push(Shot {
            pos: from,
            vel: dir.map(|c| c * crate::projectile::SHOT_SPEED),
            ttl: 2.0,
            owner: 0,
            kind: 0,
            dmg: before * 2.0,
            elem: 0,
            mix: [0; crate::projectile::SYNERGIES],
            pierce: 0,
            seek: false,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: true,
            procs: 0,
        });
        for _ in 0..30 {
            w.tick(&[]);
        }
        assert!(w.vehicles().iter().all(|v| v.kind != VehicleKind::Helicopter || !v.alive), "the gunship came down");
        // a tank near the player shells it
        let mut w = world();
        let p = w.mechs[0].pos;
        w.spawn_vehicle(VehicleKind::Tank, 1, [p[0], p[2] - 140.0], 0.0);
        let mut shells = 0;
        for _ in 0..60 * 12 {
            w.tick(&[]);
            shells += w.events.fired.iter().filter(|f| f.owner == ENEMY_VEHICLE).count();
        }
        assert!(shells >= 2, "the tank fires on the player: {shells}");
    }

    #[test]
    fn power_ups_are_picked_up_used_and_last_only_their_block() {
        let mut w = world();
        w.set_powerups_enabled(true);
        let p = w.mechs[0].pos;
        w.powers.drops.push(PowerDrop { kind: PowerKind::Overdrive, pos: p, age: 0.0, told: false });
        w.tick(&[]);
        assert_eq!(w.powers().held, vec![PowerKind::Overdrive]);
        assert!(w.powers().events.contains(&PowerEvent::Picked(PowerKind::Overdrive)));
        let base = w.rule_mult(0);
        w.director.phase = Phase::Fighting;
        let press = PlayerCommand { player: 0, seq: 1, buttons: crate::command::BTN_POWER, ..Default::default() };
        w.tick(&[press]);
        assert!(w.powers().running(PowerKind::Overdrive));
        assert!((w.rule_mult(0) / base - crate::powerup::OVERDRIVE).abs() < 1e-3);
        // a friendly air strike: three bombers, on the player's side
        w.grant_power(PowerKind::AirStrike);
        w.tick(&[PlayerCommand { seq: 2, ..Default::default() }]);
        w.tick(&[PlayerCommand { seq: 3, buttons: crate::command::BTN_POWER, ..Default::default() }]);
        assert_eq!(w.vehicles().iter().filter(|v| v.team == 0 && v.kind == VehicleKind::Bomber).count(), 3);
        // what is held is gone when the block ends
        w.grant_power(PowerKind::Repair);
        w.director.wave = 5;
        w.begin_wave(true);
        assert!(w.powers().held.is_empty(), "wave 6 starts a new block");
    }

    #[test]
    fn nuclear_rounds_add_a_nuclear_burst_on_top_of_a_hit() {
        let mut w = world();
        w.set_powerups_enabled(true);
        w.powers.active.push((PowerKind::NukeRounds, 5.0));
        w.bank_nuke(0, 100.0, [10.0, 0.0, 10.0]);
        assert!((w.powers().nuke_bank - 100.0 * NUKE_SHARE).abs() < 1e-3);
        w.tick(&[]);
        assert_eq!(w.powers().nuke_bank, 0.0, "it went off");
        assert!(w.flying.blasts.iter().any(|b| b.kind == WeaponKind::Nuclear) || w.snapshot().blasts.iter().any(|b| b.kind == WeaponKind::Nuclear));
        // not for anyone else's hits
        w.bank_nuke(3, 100.0, [0.0; 3]);
        assert_eq!(w.powers().nuke_bank, 0.0);
    }

    #[test]
    fn vehicles_cannot_see_a_cloaked_player_beyond_detect_range() {
        let mut w = world();
        w.set_cloak(Some(20.0));
        w.cloak.charge = 20.0;
        let p = w.mechs[0].pos;
        // tank well outside CLOAK_DETECT (30m)
        w.spawn_vehicle(VehicleKind::Tank, 1, [p[0], p[2] - 140.0], 0.0);
        let mut shells = 0;
        for seq in 1..=60 * 6 {
            w.tick(&[PlayerCommand { seq, buttons: crate::command::BTN_CLOAK, ..Default::default() }]);
            shells += w.events.fired.iter().filter(|f| f.owner == ENEMY_VEHICLE).count();
        }
        assert_eq!(shells, 0, "a tank beyond detect_range must not fire at a cloaked player");
    }

    #[test]
    fn decoy_fools_about_three_quarters_of_vehicles_when_spawned() {
        let mut w = world();
        let enemy_body = crate::body::BodySpec {
            cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: false }],
            rig: None,
            arms: None,
        };
        w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &enemy_body, vec![], Mobility::default(), None, 1);
        w.set_gadgets(crate::weapons::Gadgets { decoy: Some((10.0, 5.0)), ..Default::default() });
        let p = w.mechs[0].pos;
        for k in 0..80 {
            w.spawn_vehicle(VehicleKind::Tank, 1, [p[0] + (k as f32 - 40.0) * 5.0, p[2] - 120.0], 0.0);
        }
        w.tick(&[]);
        assert!(w.gadgets.decoy.is_some(), "decoy spawned");
        let fooled: Vec<bool> = w.vehicles().iter().map(|v| v.decoy_fooled).collect();
        let count = fooled.iter().filter(|&&f| f).count();
        assert!((45..=75).contains(&count), "expected ~75% of 80 vehicles fooled, got {count}");
        // the one-time roll stays fixed on subsequent ticks while the decoy is active
        w.tick(&[]);
        let fooled_after: Vec<bool> = w.vehicles().iter().map(|v| v.decoy_fooled).collect();
        assert_eq!(fooled, fooled_after);
    }

    #[test]
    fn carrier_rts_mode_launches_and_orders_aircraft() {
        let mut w = world();
        w.set_carrier_mode(true);
        assert!(w.carrier_mode());
        assert_eq!(w.vehicles().len(), 3, "carrier + 2 initial escort helicopters");
        assert_eq!(w.vehicles()[0].kind, VehicleKind::Carrier);

        // Launch a bomber; immediate second launch hits deck reload cooldown
        let b = w.launch_carrier_aircraft(VehicleKind::Bomber).expect("launch bomber");
        assert_eq!(w.vehicles()[b].kind, VehicleKind::Bomber);
        assert!(w.launch_carrier_aircraft(VehicleKind::Helicopter).is_err(), "deck reloading");

        // Order all aircraft to [120, -140] and the carrier to [-60, 100]
        w.order_all_aircraft([120.0, -140.0]);
        assert!(w.order_vehicle(0, [-60.0, 100.0]));
        assert_eq!(w.vehicles()[1].order_pos, Some([120.0, -140.0]));
        assert_eq!(w.vehicles()[b].order_pos, Some([120.0, -140.0]));
        assert_eq!(w.vehicles()[0].order_pos, Some([-60.0, 100.0]));

        let h_start = w.vehicles()[1].pos;
        for _ in 0..120 {
            w.tick(&[]);
        }
        assert!(w.vehicles()[1].pos[0] > h_start[0] + 10.0, "helicopter flew toward RTS order");
        assert!(w.vehicles()[0].pos[0] < 0.0, "carrier sailed toward RTS order");
    }

    #[test]
    fn a_lost_carrier_duel_costs_no_life() {
        let mut w = World::new(4, 1);
        w.set_lives_enabled(true);
        w.set_carrier_duel(true);
        w.start_match();
        let lives = w.lives.left;
        for v in w.vehicles.iter_mut().filter(|v| v.team == 0 && v.kind == VehicleKind::Carrier) {
            v.alive = false;
        }
        for _ in 0..(10 * crate::TICK_HZ) {
            w.tick(&[]);
        }
        assert_eq!(w.match_state().1, Some(false), "lost");
        w.set_carrier_duel(false);
        w.set_carrier_mode(false);
        w.set_wave_hold(false);
        w.tick(&[]);
        assert_eq!((w.director.phase, w.lives.left, w.mechs[0].dead), (crate::game::Phase::Cleared, lives, false));
    }

    #[test]
    fn a_carrier_duel_started_in_mid_run_has_a_table_both_carriers_stand_on() {
        let mut w = World::new(4, 1);
        w.set_table_override(Some(crate::recipes::Family::Coast));
        w.set_carrier_duel(true);
        assert_eq!(w.table.layout, crate::map::MapLayout::grid(2, 3), "the big table, though the mode came on after the table was picked");
        let half = w.table.layout.half_extents();
        let carriers: Vec<_> = w.vehicles.iter().filter(|v| v.kind == VehicleKind::Carrier).collect();
        assert_eq!(carriers.len(), 2);
        assert!(carriers.iter().all(|c| c.pos[0].abs() <= half[0] && c.pos[2].abs() <= half[1]), "{half:?}");
        w.start_match();
        assert_eq!(w.launch_carrier_slot(0).err(), None, "a gunship can be launched");
        // half a minute with no orders: the battle is still being fought, not over or frozen
        for _ in 0..(30 * crate::TICK_HZ) {
            w.tick(&[]);
        }
        assert_eq!(w.match_state(), (true, None));
        assert!(w.vehicles.iter().filter(|v| v.alive && v.kind == VehicleKind::Carrier).count() == 2);
        w.set_carrier_duel(false);
        w.set_carrier_mode(false);
        assert!(w.vehicles.is_empty(), "the fleet leaves with the mode");
    }

    #[test]
    fn carrier_rts_economy_capture_circles_and_duel() {
        let mut w = world();
        w.set_carrier_duel(true);
        assert_eq!(w.rts_circles().len(), 3);
        let r0 = w.rts_resources()[0];
        assert!(r0 >= 120.0);

        // Deploy a land capture squad (45) and place it on the first land circle
        let bot = w.launch_capture_squad().expect("deploy capture squad");
        let c0_pos = w.rts_circles()[0].pos;
        w.mechs[bot].pos = [c0_pos[0], 0.0, c0_pos[1]];
        let r_after_deploy = w.rts_resources()[0];
        assert!((r_after_deploy - (r0 - RTS_COST_SQUAD)).abs() < 1e-3);

        // Hold circle uncontested for RTS_CIRCLE_HOLD (6s = 360 ticks) -> resource reward + circle moves
        for m in w.mechs.iter_mut().filter(|m| m.team == 1) {
            m.dead = true;
        }
        for _ in 0..370 {
            w.rts.resources[1] = 0.0;
            w.mechs[bot].pos = [c0_pos[0], 0.0, c0_pos[1]];
            w.tick(&[]);
        }
        assert!(w.rts_resources()[0] > r_after_deploy + 40.0, "capture circle granted resource reward");
        assert!(w.rts_resources()[0] <= RTS_RESOURCE_CAP, "resource cap enforced");
        assert_ne!(w.rts_circles()[0].pos, c0_pos, "captured circle regenerated at a new spot");

        // Destroying opponent carrier wins the duel
        for v in w.vehicles.iter_mut() {
            if v.team == 1 && v.kind == VehicleKind::Carrier {
                v.alive = false;
            }
        }
        w.tick(&[]);
        assert_eq!(w.waves.match_result, Some(true));
    }

    #[test]
    fn carrier_rts_pilot_unit_controls_vehicle_and_exits() {
        let mut w = world();
        w.set_carrier_mode(true);
        assert!(w.pilot_vehicle_by_index(1), "hop into escort helicopter");
        assert!(matches!(w.rts_pilot(), Some(RtsPilot::Vehicle(_))));
        let p0 = w.vehicles()[1].pos;
        let mut fired_any = false;
        for seq in 1..=180u32 {
            w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, buttons: crate::command::BTN_FIRE_1, ..Default::default() }]);
            if w.events.fired.iter().any(|f| f.owner == FRIENDLY_VEHICLE) {
                fired_any = true;
            }
        }
        assert!(w.vehicles()[1].pos[2] < p0[2] - 5.0, "piloted helicopter moved forward");
        assert!(fired_any, "piloted helicopter fired under player trigger");
        w.pilot_unit(None);
        assert_eq!(w.rts_pilot(), None, "exiting returns to strategic view");
    }

    #[test]
    fn carrier_duel_point_defense_intercepts_shots_and_resolves_loss() {
        let mut w = world();
        w.set_carrier_duel(true);
        let cpos = w.vehicles().iter().find(|v| v.team == 0 && v.kind == VehicleKind::Carrier).unwrap().pos;
        w.flying.shots.push(Shot {
            pos: [cpos[0] + 20.0, cpos[1] + 10.0, cpos[2]],
            vel: [-10.0, 0.0, 0.0],
            ttl: 2.0,
            owner: ENEMY_VEHICLE,
            kind: 0,
            dmg: 100.0,
            elem: 0,
            mix: [0; crate::projectile::SYNERGIES],
            pierce: 0,
            seek: false,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: true,
            procs: 0,
        });
        w.tick(&[]);
        assert!(w.flying.shots.iter().all(|s| s.owner != ENEMY_VEHICLE), "carrier point defense intercepted incoming shot");
        for v in w.vehicles.iter_mut() {
            if v.team == 0 && v.kind == VehicleKind::Carrier {
                v.alive = false;
            }
        }
        w.tick(&[]);
        assert_eq!(w.waves.match_result, Some(false), "losing player carrier resolves duel as loss");
    }

    #[test]
    fn carrier_duel_uses_six_tables_and_rival_launches_bombers_and_captures_circles() {
        let mut w = world();
        w.set_carrier_duel(true);
        w.set_table_override(Some(crate::recipes::Family::Coast));
        assert_eq!(w.table.layout.rects.len(), 6, "carrier duel uses a 6-table (2x3) map");
        let enemy_bot_start = w.mechs().iter().enumerate().find(|(i, m)| *i > 0 && m.team == 1).map(|(i, m)| (i, m.pos)).unwrap();
        // Give rival carrier resources and run ticks so it launches bombers & its squad moves toward a land circle
        w.rts.resources[1] = RTS_RESOURCE_CAP;
        for _ in 0..120 {
            w.tick(&[]);
        }
        assert!(w.vehicles().iter().any(|v| v.team == 1 && v.kind == VehicleKind::Bomber), "rival carrier launches fighter-bombers");
        let enemy_bot_now = w.mechs()[enemy_bot_start.0].pos;
        let moved = (enemy_bot_now[0] - enemy_bot_start.1[0]).dhypot(enemy_bot_now[2] - enemy_bot_start.1[2]);
        assert!(moved > 5.0, "rival squad bot moves toward land resource circle (moved {moved:.1}m)");
    }

    #[test]
    fn an_attack_move_stops_to_fight_and_a_held_tank_stays_put() {
        let tank = |attack: bool, hold: bool| {
            let mut v = crate::vehicle::Vehicle::new(VehicleKind::Tank, 0, [0.0, 0.0], 0.0, 1.0, 1.0);
            v.order_pos = (!hold).then_some([300.0, 0.0]);
            (v.attack_move, v.hold) = (attack, hold);
            for _ in 0..600 {
                v.step(Some([0.0, 0.0, -100.0]), [500.0, 500.0]);
            }
            v.pos[0].dhypot(v.pos[2])
        };
        assert!(tank(false, false) > 20.0, "a move goes past the foe");
        assert!(tank(true, false) < 1.0, "an attack-move stands and fights it");
        assert!(tank(false, true) < 1.0, "a held tank stays where it is");
    }

    #[test]
    fn carrier_can_be_piloted_and_target_and_patrol_orders_work() {
        let mut w = world();
        w.set_carrier_mode(true);
        // Pilot the Carrier itself (index 0)
        assert!(w.pilot_vehicle_by_index(0), "hop into own carrier");
        let c0 = w.vehicles()[0].pos;
        let mut fired_any = false;
        for seq in 1..=120u32 {
            w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, buttons: crate::command::BTN_FIRE_1, ..Default::default() }]);
            if w.events.fired.iter().any(|f| f.owner == FRIENDLY_VEHICLE) {
                fired_any = true;
            }
        }
        assert!((w.vehicles()[0].pos[2] - c0[2]).abs() > 2.0, "piloted carrier moves under helm");
        assert!(fired_any, "piloted carrier fires under player trigger");
        w.pilot_unit(None);

        // Patrol order: vehicle flips endpoints on arrival
        let mut tank = crate::vehicle::Vehicle::new(VehicleKind::Tank, 0, [0.0, 0.0], 0.0, 1.0, 1.0);
        tank.id = 999;
        w.vehicles.push(tank);
        let tidx = w.vehicles.len() - 1;
        assert!(w.patrol_vehicle(tidx, [0.0, 0.0], [50.0, 0.0]));
        for _ in 0..300 {
            w.tick(&[]);
        }
        let tv = &w.vehicles[tidx];
        assert!(tv.patrol.is_some(), "patrol stays active after reaching first endpoint");
        assert_eq!(tv.order_pos, Some([0.0, 0.0]), "patrol flipped back to origin endpoint");

        // Target order: focuses specific enemy vehicle and clears once destroyed
        let enemy_id = w.spawn_vehicle(VehicleKind::Tank, 1, [200.0, 0.0], 0.0);
        let eid = w.vehicles[enemy_id].id;
        assert!(w.target_vehicle(tidx, crate::vehicle::RtsTarget::Vehicle(eid)));
        assert_eq!(w.vehicles[tidx].order_target, Some(crate::vehicle::RtsTarget::Vehicle(eid)));
        w.vehicles[enemy_id].alive = false;
        w.tick(&[]);
        assert_eq!(w.vehicles.iter().find(|v| v.id == 999).unwrap().order_target, None, "target clears when enemy dies");
    }
}
