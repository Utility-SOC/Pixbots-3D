//! Headless simulation runner that hosts a [`ModePlugin`] on top of [`pixbots_sim::World`] and
//! drives any [`SeatKind::CpuBot`] seats via [`CpuBotBrain`].
//!
//! Because this uses only the public API of `pixbots_sim::World`, it runs identically for solo
//! offline play (with CPU allies/opponents) or as the server-side mode driver.

use pixbots_dmath::Det as _;
use crate::cpu_bots::{ai_params_for, CpuBotBrain};
use crate::{
    BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModePlugin,
    SpawnBotSpec,
};
use pixbots_build::Build;
use pixbots_sim::command::PlayerCommand;
use pixbots_sim::{MapLayout, Mobility, World};

/// Runs a [`ModePlugin`] on a deterministic [`World`] with CPU-bot support.
pub struct ModeRunner {
    pub plugin: Box<dyn ModePlugin>,
    pub world: World,
    pub seats: Vec<BotSeat>,
    /// The build of every bot in the world, by its index (seats first, then what the mode spawns): for whoever draws them.
    pub builds: Vec<Build>,
    /// Each seat's class and shop, in the modes that have them (empty in those that test your build as it is).
    pub heroes: Vec<crate::classes::Hero>,
    pub seed: u64,
    pub seat_kills: Vec<u32>,
    pub seat_deaths: Vec<u32>,
    pub announcements: Vec<(u32, String)>,
    pub outcome: Option<MatchOutcome>,
    bounty_gold: u32,
    vehicles_allowed: bool,
    brains: Vec<Option<CpuBotBrain>>,
    autopilot: Option<CpuBotBrain>,
    prev_alive: Vec<bool>,
}

impl ModeRunner {
    /// Construct a new match from `plugin`, `seats`, and `seed`.
    pub fn new(plugin: Box<dyn ModePlugin>, seats: Vec<BotSeat>, seed: u64) -> Self {
        let rules = pixbots_build::moderules::Rules::defaults(plugin.meta().id.slug());
        Self::with_rules(plugin, seats, seed, rules)
    }

    /// `new`, played by `rules` (`pixbots_build::moderules::load` for the player's or a mod's, or a host's).
    pub fn with_rules(mut plugin: Box<dyn ModePlugin>, seats: Vec<BotSeat>, seed: u64, rules: pixbots_build::moderules::Rules) -> Self {
        plugin.apply_rules(&rules);
        let setup = plugin.world_setup();
        let n = seats.len().max(1);
        let layout = if setup.double_table {
            MapLayout::grid(1, 2)
        } else {
            MapLayout::single()
        };
        let mut world = World::with_layout(seed, n, layout);
        world.set_homing_lead(true);
        world.set_vehicles_enabled(setup.vehicles_enabled && rules.get("vehicles") != 0);
        world.set_powerups_enabled(setup.powerups_enabled);
        world.set_cover_enabled(setup.cover_enabled && rules.get("cover") != 0);
        world.set_zones_enabled(setup.zones_enabled);
        world.set_wave_hold(setup.wave_hold);
        if let Some(fam) = setup.table_family {
            world.set_table_override(Some(fam));
        }

        let extents = world.snapshot().extents;
        let spawns = plugin.seat_spawns(&seats, extents);
        for (i, seat) in seats.iter().enumerate() {
            let (pos, yaw, team) = spawns.get(i).copied().unwrap_or(([0.0, 0.0, 0.0], 0.0, seat.team));
            apply_build_to_seat(&mut world, i, &seat.build, pos, yaw, team);
        }

        let brains: Vec<Option<CpuBotBrain>> = seats
            .iter()
            .map(|s| match s.kind {
                crate::SeatKind::CpuBot { skill, .. } => Some(CpuBotBrain::new(s.slot, skill, seed)),
                crate::SeatKind::Human { .. } => None,
            })
            .collect();
        let autopilot = Some(CpuBotBrain::new(0, BotSkill::Normal, seed ^ 0xA110_C87E));
        let prev_alive = world.mechs().iter().map(|m| !m.dead).collect();
        let seat_kills = vec![0; seats.len()];
        let seat_deaths = vec![0; seats.len()];

        let builds = seats.iter().map(|s| s.build.clone()).collect();
        // the modes that are about your build as it is stay without classes
        let plain = !plugin.classes();
        let mut hero = crate::classes::Hero::default();
        (hero.gold, hero.income) = (rules.get("start_gold") as u32, rules.get("gold_per_second") as u32);
        (hero.price_percent, hero.cooldown_percent) = (rules.get("upgrade_price_percent") as u32, rules.get("cooldown_percent") as u32);
        let heroes = if plain { Vec::new() } else { vec![hero; seats.len()] };
        if !plain {
            world.set_powerups_enabled(false); // the class ability takes the power-up key
        }
        let mut runner = Self {
            heroes,
            builds,
            bounty_gold: rules.get("kill_bounty") as u32,
            vehicles_allowed: rules.get("vehicles") != 0,
            plugin,
            world,
            seats,
            seed,
            seat_kills,
            seat_deaths,
            announcements: Vec::new(),
            outcome: None,
            brains,
            autopilot,
            prev_alive,
        };

        let start_actions = {
            let snap = runner.world.snapshot();
            let ctx = ModeContext {
                tick: 0,
                seed: runner.seed,
                seats: &runner.seats,
                mechs: runner.world.mechs(),
                extents: snap.extents,
                seat_kills: &runner.seat_kills,
                seat_deaths: &runner.seat_deaths,
                rule: snap.game.rule,
            };
            runner.plugin.on_start(&ctx)
        };
        runner.apply_actions(start_actions);
        runner
    }

    fn make_ctx<'a>(
        world: &'a World,
        seed: u64,
        seats: &'a [BotSeat],
        seat_kills: &'a [u32],
        seat_deaths: &'a [u32],
        tick: u32,
        extents: [f32; 2],
        rule: pixbots_sim::TableRule,
    ) -> ModeContext<'a> {
        ModeContext {
            tick,
            seed,
            seats,
            mechs: world.mechs(),
            extents,
            seat_kills,
            seat_deaths,
            rule,
        }
    }

    /// Advance one tick (`1/60s`). Human seats read from `human_cmds`; CPU seats are driven automatically.
    pub fn step(&mut self, human_cmds: &[PlayerCommand]) {
        if self.outcome.is_some() {
            return;
        }
        let snap = self.world.snapshot();
        let tick = snap.tick;
        let objectives = {
            let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, tick, snap.extents, snap.game.rule);
            self.plugin.objectives(&ctx)
        };

        let mut cmds: Vec<PlayerCommand> = Vec::with_capacity(self.seats.len());
        for (i, seat) in self.seats.iter().enumerate() {
            if let Some(brain) = self.brains.get_mut(i).and_then(|b| b.as_mut()) {
                cmds.push(brain.next_command(self.world.mechs(), &objectives, tick));
            } else if let Some(h) = human_cmds.iter().find(|c| c.player as usize == seat.slot) {
                cmds.push(*h);
            } else {
                cmds.push(PlayerCommand {
                    player: seat.slot as u8,
                    seq: tick + 1,
                    ..Default::default()
                });
            }
        }

        self.shop(&cmds, tick);
        self.world.tick(&cmds);
        self.process_post_tick(tick + 1);
    }

    /// Advance one tick with Seat 0 (the solo player) also driven by a CPU autopilot.
    /// Useful for headless smoke runs, balance testing, and spectator demos.
    pub fn step_solo_autopilot(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        let snap = self.world.snapshot();
        let tick = snap.tick;
        let objectives = {
            let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, tick, snap.extents, snap.game.rule);
            self.plugin.objectives(&ctx)
        };
        let cmd0 = self
            .autopilot
            .as_mut()
            .map(|b| b.next_command(self.world.mechs(), &objectives, tick))
            .unwrap_or_default();
        self.step(&[cmd0]);
    }

    /// Deliver a player spend/action event (e.g. buy turret in X-Hero Siege, send wave in PvP Defense).
    pub fn send_event(&mut self, event: ModeEvent) {
        let snap = self.world.snapshot();
        let actions = {
            let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, snap.tick, snap.extents, snap.game.rule);
            self.plugin.on_event(event, &ctx)
        };
        self.apply_actions(actions);
    }

    /// The classes' tick: picks, buys and abilities from the players' keys (CPU seats choose for themselves).
    fn shop(&mut self, cmds: &[PlayerCommand], tick: u32) {
        let mut spends = Vec::new();
        for i in 0..self.heroes.len() {
            let Some(seat) = self.seats.get(i) else { continue };
            let asked = if seat.kind.is_cpu() {
                let close = self.world.mechs().get(i).is_some_and(|me| self.world.mechs().iter().any(|o| !o.dead && o.team != me.team && (o.pos[0] - me.pos[0]).dhypot(o.pos[2] - me.pos[2]) < 60.0));
                if tick % pixbots_sim::TICK_HZ == 0 {
                    self.heroes[i].gold += self.heroes[i].income;
                }
                self.heroes[i].wait = self.heroes[i].wait.saturating_sub(1);
                self.heroes[i].cpu(i, close)
            } else {
                let buttons = cmds.iter().find(|c| c.player as usize == seat.slot).map_or(0, |c| c.buttons);
                self.heroes[i].tick(tick, i, buttons)
            };
            if asked.changed {
                self.fit(i);
            }
            if let Some(a) = asked.ability {
                if self.world.use_ability(i, a) {
                    self.heroes[i].used();
                }
            }
            if let Some(option) = asked.spend {
                spends.push((i, option));
            }
        }
        // the modes without classes still sell their own things
        if self.heroes.is_empty() {
            for c in cmds {
                let b = c.buttons & (pixbots_sim::command::BTN_SHOP_5 | pixbots_sim::command::BTN_SHOP_6);
                if b != 0 {
                    spends.push((c.player as usize, u8::from(b & pixbots_sim::command::BTN_SHOP_6 != 0)));
                }
            }
        }
        for (slot, option) in spends {
            self.send_event(ModeEvent::PlayerSpend { slot, option });
        }
    }

    /// Put seat `i`'s upgrades on its bot.
    fn fit(&mut self, i: usize) {
        let Some(hero) = self.heroes.get(i) else { return };
        let (boost, speed) = hero.boost(self.world.body_max_hp(i));
        self.world.set_boost(i, boost);
        if let Some(seat) = self.seats.get(i) {
            let mut m = mobility_of(&seat.build);
            m.speed *= speed;
            self.world.set_mobility(i, m);
        }
    }

    /// A bot went down: everyone on the other side is paid.
    fn bounty(&mut self, victim_team: u8) {
        for (i, hero) in self.heroes.iter_mut().enumerate() {
            if self.world.mechs().get(i).is_some_and(|m| m.team != victim_team) {
                hero.gold += self.bounty_gold;
            }
        }
    }

    /// The status lines for seat `you`: the mode's own, whether you are down, and your shop.
    pub fn status(&self, you: usize) -> String {
        let down = self.outcome.is_none() && self.world.mechs().get(you).is_some_and(|m| m.dead);
        let back = down.then(|| match self.plugin.respawn_in(you) {
            Some(ticks) => format!("YOU ARE DOWN - BACK IN {}", ticks / pixbots_sim::TICK_HZ + 1),
            None => "YOU ARE DOWN - OUT UNTIL THIS IS OVER".to_string(),
        });
        [self.hud().banner, back, self.heroes.get(you).map(|h| h.lines())].into_iter().flatten().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
    }

    /// The mode's objective markers.
    pub fn objectives(&self) -> Vec<crate::ModeObjective> {
        let snap = self.world.snapshot();
        let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, snap.tick, snap.extents, snap.game.rule);
        self.plugin.objectives(&ctx)
    }

    /// Current HUD state for UI/logging.
    pub fn hud(&self) -> ModeHudState {
        let snap = self.world.snapshot();
        let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, snap.tick, snap.extents, snap.game.rule);
        self.plugin.hud(&ctx)
    }

    fn process_post_tick(&mut self, tick: u32) {
        let mechs = self.world.mechs();
        if self.prev_alive.len() < mechs.len() {
            self.prev_alive.resize(mechs.len(), true);
        }
        let mut events: Vec<ModeEvent> = Vec::new();
        let mut dead_teams = Vec::new();
        for (idx, m) in mechs.iter().enumerate() {
            let was = self.prev_alive[idx];
            let now = !m.dead;
            if was && !now {
                let is_seat = idx < self.seats.len();
                if is_seat {
                    self.seat_deaths[idx] += 1;
                }
                dead_teams.push(m.team);
                events.push(ModeEvent::BotKilled {
                    victim: idx,
                    victim_team: m.team,
                    is_seat,
                });
            }
            self.prev_alive[idx] = now;
        }

        for team in dead_teams {
            self.bounty(team);
        }
        let snap = self.world.snapshot();
        for ev in events {
            let actions = {
                let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, tick, snap.extents, snap.game.rule);
                self.plugin.on_event(ev, &ctx)
            };
            self.apply_actions(actions);
        }

        let snap = self.world.snapshot();
        let tick_actions = {
            let ctx = Self::make_ctx(&self.world, self.seed, &self.seats, &self.seat_kills, &self.seat_deaths, tick, snap.extents, snap.game.rule);
            self.plugin.on_tick(&ctx)
        };
        self.apply_actions(tick_actions);
        if self.outcome.is_none() {
            self.outcome = self.plugin.outcome();
        }
    }

    fn apply_actions(&mut self, actions: Vec<ModeAction>) {
        let tick = self.world.snapshot().tick;
        for action in actions {
            match action {
                ModeAction::SpawnBot(spec) => self.spawn_ai_bot(spec),
                ModeAction::SpawnVehicle { kind, team, at, yaw } => {
                    if self.vehicles_allowed {
                        self.world.spawn_vehicle(kind, team, at, yaw);
                    }
                }
                ModeAction::RespawnSeat { slot, pos, yaw } => {
                    if let Some(seat) = self.seats.get(slot) {
                        let team = self
                            .world
                            .mechs()
                            .get(slot)
                            .map_or(seat.team, |m| m.team);
                        apply_build_to_seat(&mut self.world, slot, &seat.build, pos, yaw, team);
                        self.world.revive_bot(slot);
                        self.fit(slot);
                        if slot < self.prev_alive.len() {
                            self.prev_alive[slot] = true;
                        }
                    }
                }
                ModeAction::GrantPowerup { slot, kind } => {
                    if slot == 0 {
                        self.world.grant_power(kind);
                    }
                }
                ModeAction::SetWorldFlags {
                    vehicles,
                    powerups,
                    cover,
                } => {
                    if let Some(v) = vehicles {
                        self.world.set_vehicles_enabled(v);
                    }
                    if let Some(p) = powerups {
                        self.world.set_powerups_enabled(p);
                    }
                    if let Some(c) = cover {
                        self.world.set_cover_enabled(c);
                    }
                }
                ModeAction::Announce(msg) => {
                    self.announcements.push((tick, msg));
                }
                ModeAction::EndMatch(outcome) => {
                    self.outcome = Some(outcome);
                }
            }
        }
    }

    fn spawn_ai_bot(&mut self, spec: SpawnBotSpec) {
        let chassis = pixbots_build::Chassis::standard();
        let flow = pixbots_build::simulate_build(&spec.build);
        let mass = pixbots_build::bot_mass(&spec.build, &chassis) as f32;
        let torso = spec.build.part(pixbots_build::BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(
            torso.map(|t| t.hexes.len()).unwrap_or(1),
            torso.map(|t| t.rarity).unwrap_or(0),
        );
        let m = pixbots3d_core::mobility(mass, cap);
        let mobility = Mobility {
            speed: m.speed * spec.scale,
            accel: m.accel,
            turn: m.turn,
        };
        let mz = pixbots_build::muzzles(&spec.build, &chassis);
        let body = pixbots_build::body_spec(&spec.build, &chassis);
        // a wave bot that has fallen gives up its place to the next
        let free = self.world.mechs().iter().enumerate().skip(self.seats.len()).find(|(_, m)| m.dead).map(|(i, _)| i);
        let ai = Some(ai_params_for(spec.skill));
        let idx = match free {
            Some(i) => {
                self.world.reuse_bot(i, spec.team, spec.pos, spec.yaw, &body, mz, mobility, ai, spec.kind_id);
                i
            }
            // the commands can name 64 bots: past that the table is full
            None if self.world.mechs().len() >= 64 => return,
            None => self.world.add_bot(spec.team, spec.pos, spec.yaw, &body, mz, mobility, ai, spec.kind_id),
        };
        if self.builds.len() <= idx {
            self.builds.resize(idx + 1, spec.build.clone());
        }
        self.builds[idx] = spec.build.clone();
        self.world.set_resists(idx, pixbots_build::guards::resists(&spec.build, &flow));
        self.world.set_mounts(idx, pixbots_build::shots::mount_specs(&spec.build, &chassis, &flow));
        if self.prev_alive.len() <= idx {
            self.prev_alive.resize(idx + 1, true);
        } else {
            self.prev_alive[idx] = true;
        }
    }
}

/// How a build moves.
fn mobility_of(build: &Build) -> Mobility {
    let mass = pixbots_build::bot_mass(build, &pixbots_build::Chassis::standard()) as f32;
    let torso = build.part(pixbots_build::BodySlot::Torso);
    let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
    let m = pixbots3d_core::mobility(mass, cap);
    Mobility { speed: m.speed, accel: m.accel, turn: m.turn }
}

/// Apply a [`Build`] to seated bot `slot` at `(pos, yaw, team)` — mirrors `pixbots_net::setup::world_of`.
pub fn apply_build_to_seat(
    world: &mut World,
    slot: usize,
    build: &Build,
    pos: [f32; 3],
    yaw: f32,
    team: u8,
) {
    let chassis = pixbots_build::Chassis::standard();
    world.place_bot(slot, pos, yaw, team);
    let flow = pixbots_build::simulate_build(build);
    let mass = pixbots_build::bot_mass(build, &chassis) as f32;
    let torso = build.part(pixbots_build::BodySlot::Torso);
    let cap = pixbots3d_core::torso_capacity(
        torso.map(|t| t.hexes.len()).unwrap_or(1),
        torso.map(|t| t.rarity).unwrap_or(0),
    );
    let m = pixbots3d_core::mobility(mass, cap);
    world.set_mobility(
        slot,
        Mobility {
            speed: m.speed,
            accel: m.accel,
            turn: m.turn,
        },
    );
    let mz = pixbots_build::muzzles(build, &chassis);
    if !mz.is_empty() {
        world.set_muzzles(slot, mz);
    }
    world.set_body(slot, &pixbots_build::body_spec(build, &chassis));
    world.set_resists(slot, pixbots_build::guards::resists(build, &flow));
    world.set_jumpjets(slot, Some(pixbots_build::jumpjet::spec(build, &flow)));
    world.set_mounts(slot, pixbots_build::shots::mount_specs(build, &chassis, &flow));
}

/// Helper: even ring spawns around `(0, 0, 0)` facing inward.
pub fn ring_spawns(seats: &[BotSeat], extents: [f32; 2], radius_frac: f32) -> Vec<([f32; 3], f32, u8)> {
    let n = seats.len().max(1);
    let r = radius_frac * extents[0].min(extents[1]);
    seats
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let pos = [r * a.dsin(), 0.0, r * a.dcos()];
            let yaw = (-pos[0]).datan2(pos[2]);
            (pos, yaw, s.team)
        })
        .collect()
}

/// Helper: two-sided spawns (Team 0 on `-z`, Team 1 on `+z`, facing each other).
pub fn two_team_spawns(seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
    let z = extents[1] * 0.65;
    let mut t0 = 0usize;
    let mut t1 = 0usize;
    seats
        .iter()
        .map(|s| {
            if s.team == 0 {
                let x = (t0 as f32 - 0.5) * 35.0;
                t0 += 1;
                ([x, 0.0, -z], std::f32::consts::PI, 0)
            } else {
                let x = (t1 as f32 - 0.5) * 35.0;
                t1 += 1;
                ([x, 0.0, z], 0.0, 1)
            }
        })
        .collect()
}
