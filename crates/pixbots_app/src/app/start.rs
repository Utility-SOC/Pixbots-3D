//! Starting up: building the `App` from its switches and saves, and relaunching.

use crate::*;

impl App {
    /// The paint the player's bot is drawn in: the scheme worn, or the house livery when there is neither paint nor a kit.
    pub(crate) fn livery(&self) -> pixbots_build::Palette {
        let p = self.paint.palette();
        if p == pixbots_build::Palette::STEEL && self.wear.kit_pick.is_bare() {
            HOUSE_LIVERY
        } else {
            p
        }
    }

    /// The table's look: the surface and the room of the stage on the table now (`--theme` and `--room` win). A tournament is played in its
    /// stage's specialist room (the skyline, the farm or the crypt).
    pub(crate) fn look(&self) -> (scenery::Theme, scenery::Room) {
        let st = stage::of(self.world.table_family());
        let in_tournament = self.args.table.tournament_look || self.cup.run.is_some();
        (self.args.gfx.theme.unwrap_or(st.theme), self.args.gfx.room.unwrap_or(if in_tournament { st.tournament } else { st.room }))
    }

    pub(crate) fn new(args: Args) -> Self {
        let feel0 = load_feel();
        load_prefs(feel0[menu::COLOUR_BLIND], args.gfx.lang.as_deref(), args.bench.lang_collect);
        let (juice_shake, juice_numbers) = (if feel0[2] { args.gfx.shake } else { 0.0 }, args.gfx.numbers && feel0[3]);
        let (server, client) = local_pair();
        let warmup = args.bench.warmup;
        let mut build = resolve_build(args.bot.build.as_deref());
        // each --graft is a part code or a .parts.txt file holding several (the garage's save writes one)
        let codes: Vec<String> = args
            .bot
            .graft
            .iter()
            .flat_map(|g| {
                let text = if g.ends_with(".txt") { std::fs::read_to_string(g).unwrap_or_default() } else { g.clone() };
                text.split_whitespace().filter(|w| w.starts_with(pixbots_build::share::PART_PREFIX)).map(str::to_string).collect::<Vec<_>>()
            })
            .collect();
        for code in &codes {
            match (pixbots_build::share::decode_part(code), build.as_ref()) {
                (Ok(part), Some(b)) => {
                    println!("[share] grafted {:?} \"{}\" ({} hexes, {} tiles)", part.slot, part.name, part.hexes.len(), part.tiles.len());
                    build = Some(pixbots_build::share::graft(b, &part));
                }
                (Err(e), _) => eprintln!("[share] {e}"),
                (_, None) => eprintln!("[share] nothing to graft onto"),
            }
        }
        if args.rules.range {
            if let Some(b) = &build {
                let chassis = pixbots_build::Chassis::shaped(&args.bot.shape, args.bot.look);
                println!("[range] {}", range::run(b, &chassis, args.rules.packets, 10.0).say());
            }
        }
        if args.screens.share {
            if let Some(b) = &build {
                println!("[share] {}", pixbots_build::share::encode(b));
                for p in &b.parts {
                    println!("[share] part {:?} {}", p.slot, pixbots_build::share::encode_part(p));
                }
            }
        }
        // the story is on in a normal run (not in screenshots, timed runs and benches, which look at one thing); --no-story turns it off
        let interactive = args.shots.shot.is_none() && args.bench.seconds.is_none() && args.bench.report.is_none() && !args.bench.sim_bench;
        let (story_enabled, story_at) = (args.tale.on || (interactive && !args.tale.off), args.tale.at);
        let stock = {
            let mut st = pixbots_build::stock::Stock::new(1);
            if let Some(spec) = &args.bot.stock {
                if let Err(e) = st.force_from(spec) {
                    eprintln!("[stock] {e}");
                }
            }
            st
        };
        let start_garage = args.screens.start_garage;
        let mut start_paint = load_paint();
        if let Some(n) = args.bot.money {
            start_paint.money = n;
        }
        if args.screens.paint_shop {
            start_paint.open = true;
        }
        if let Some(spec) = args.bot.paint.as_deref() {
            start_paint.force(spec);
        }
        let start_kit = args.bot.kit.as_deref().map(pixbots_build::kit::KitSet::parse).unwrap_or_else(load_kit);
        let packets = args.rules.packets;
        let script = match &args.screens.garage_script {
            Some(t) => garage::parse_script(t).unwrap_or_else(|e| {
                eprintln!("[garage] bad --garage-script: {e}");
                std::process::exit(2)
            }),
            None => Vec::new(),
        };
        let audio = audio::Audio::new(args.gfx.mute || args.shots.shot.is_some() || args.bench.report.is_some() || args.bench.seconds.is_some());
        let mut start_volumes = load_volumes();
        if let Some(v) = std::env::var("PIXBOTS3D_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()) {
            start_volumes[0] = v.clamp(0.0, 1.0); // the old stopgap stays as an override
        }
        audio.set_volumes(start_volumes[0], start_volumes[1], start_volumes[2]); // what the player set on the settings page
        let warroom = if args.rules.learn {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            let w = warroom::WarRoom::new(pixbots_director::Director::default_path(), seed);
            if let Some(n) = &w.load_note {
                eprintln!("[warroom] {n}");
            }
            let mut w = w;
            w.evolve = args.rules.evolve;
            if let Some(t) = args.screens.warroom_tab {
                w.open = true;
                w.tab = t;
            }
            println!("[warroom] learning on: {} waves seen, pressure {:.2}, doctrine {}", w.director.waves_seen, w.director.model.pressure, w.director.active);
            Some(w)
        } else {
            None
        };
        // a routing puzzle (P3.3): its start part is the build, its stock goes in the haul, its lesson is the garage's first message
        let puzzle = args.screens.puzzle.and_then(|n| {
            let mut files = pixbots_build::modfs::list("config/puzzles");
            files.retain(|f| f.extension().is_some_and(|e| e == "json"));
            files.sort();
            let f = files.get(n.saturating_sub(1))?.clone();
            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| pixbots_build::puzzle::Puzzle::parse(&t)) {
                Ok(p) => {
                    let par = p.best_answer().map_or(0, |s| p.judge(&s).tiles_used);
                    println!("[puzzle] {} of {}: {} (par {par})", n, files.len(), p.name);
                    Some((p, par, false))
                }
                Err(e) => {
                    eprintln!("[puzzle] {}: {e}", f.display());
                    None
                }
            }
        });
        let build = match &puzzle {
            Some((p, _, _)) => Some(pixbots_build::Build { name: p.name.clone(), parts: vec![p.start.clone()] }),
            None => build,
        };
        let session = if args.screens.editor {
            build.clone().map(|b| {
                let mut s = garage::Session::new(b);
                s.show_flow = load_show_flow();
                s.show_shots = args.rules.packets;
                if let Some((p, par, _)) = &puzzle {
                    s.message = Some((format!("{}: {} Par {par}.", p.name.to_uppercase(), p.lesson), 0.0));
                }
                if let Some(t) = &args.screens.search {
                    s.search = t.clone();
                }
                s
            })
        } else {
            None
        };
        let start_orbit = args.shots.orbit;
        let start_sens = args.shots.sens;
        let start_zoom = args.shots.cam_zoom.or(args.shots.shot.is_some().then_some(1.0)); // pictures never depend on the player's own setting
        let start_cam = args.shots.cam;
        let start_zoomed = args.shots.zoomed;
        let start_theme = args.gfx.hud_theme;
        let start_fire = args.shots.fire;
        let start_scenario = args.shots.scenario.as_deref().and_then(|t| scenario::parse(t).ok()).map(scenario::Run::new);
        let start_jet = args.shots.jet;
        let start_optics = args.bot.optics;
        let (start_tables, map_l, enemies) = (args.table.tables, args.table.map_l, args.foes.count);
        let (start_shape, start_look) = (args.bot.shape.clone(), args.bot.look);
        let (start_terrain, start_nests) = (args.table.terrain, args.table.nests);
        let (start_diff, start_hp_cap) = (args.rules.difficulty, args.rules.hp_cap);
        let cat_enabled = args.cat.on || args.tale.on;
        let no_zones = args.rules.no_zones;
        let start_wave = args.foes.start_wave;
        let start_cursor = args.screens.garage_cursor.unwrap_or([0.0, 0.0]);
        let args_garage_3d = args.screens.garage_3d;
        let args_popup = args.screens.popup;
        let args_codex = args.screens.codex;
        let args_manual_page = args.screens.manual_page;
        let args_parts = args.screens.parts;
        let args_groups = args.screens.groups;
        let args_weapons = args.screens.weapons;
        let wave_curve = args.run.championship.is_some()
            || !args.foes.count_set && args.shots.shot.is_none() && args.bench.seconds.is_none() && args.bench.report.is_none() && !args.bench.sim_bench;
        let args_continuous = !args.run.garage_between;
        let args_dial = args.screens.dial;
        let args_new_game = args.screens.new_game;
        let args_no_telemetry = args.shots.shot.is_some() || args.bench.seconds.is_some() || args.bench.report.is_some() || args.bench.sim_bench;
        let args_build_name = args.bot.build.clone().unwrap_or_else(|| "default".to_string());
        let (args_diff, args_terrain) = (format!("{:?}", args.rules.difficulty), args.table.terrain.id());
        let args_new_game_at = if args.run.training { Some("training".to_string()) } else { args.screens.new_game_at.clone() };
        let args_lesson = args.run.lesson.clone();
        let day = daily::today();
        let run_seed = if args.run.daily { daily::seed_for(day) } else { args.run.seed.unwrap_or(1) };
        // the draft's offers: the daily run's are everyone's; any other run gets its own
        let draft_salt = if args.run.daily {
            run_seed
        } else {
            run_seed ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
        };
        let run_label =
            if args.run.daily { Some(format!("DAILY {}", daily::date_label(day))) } else { args.run.seed.filter(|s| *s != 1).map(|s| format!("SEED {s}")) };
        if let Some(l) = &run_label {
            println!("[run] {l} (seed {run_seed})");
        }
        let args_menu = args.screens.menu.clone();
        let start_frank = args.screens.frank.as_ref().and_then(|v| {
            let path = format!("config/frank_lines_{}.json", v.to_lowercase());
            match pixbots_build::modfs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::frank::parse_lines(&t)) {
                Ok(lines) => Some(pixbots_build::frank::Frank::new(lines, 0x5eed)),
                Err(e) => {
                    eprintln!("[frank] {path}: {e}");
                    None
                }
            }
        });
        let intro_path =
            if args.screens.intro { args.screens.frank.as_ref().map(|v| format!("config/cutscenes/frank_garage_{}.json", v.to_lowercase())) } else { None };
        let beat_scene = if args.tale.beat > 0 {
            pixbots_build::modfs::read_to_string("config/story/beats.json").ok().and_then(|t| pixbots_build::story::parse(&t).ok()).and_then(|d| {
                let mut st = pixbots_build::story::StoryState::new();
                st.on_wave_cleared(&d, args.tale.beat);
                let mut stock = pixbots_build::stock::Stock::new(1);
                if let Some(spec) = &args.bot.stock {
                    let _ = stock.force_from(spec);
                }
                std::iter::from_fn(|| pixbots_build::story::deliver(&mut st, &d)).find_map(|x| match x {
                    pixbots_build::story::Delivery::Cinematic(b, json) if b.wave == args.tale.beat => Some(json),
                    // a review shot shows every scene, whatever features the game has yet
                    pixbots_build::story::Delivery::Scene(b) if b.wave == args.tale.beat => resolve_scene(&b, &mut stock, &StoryFeatures::all()).ok().flatten(),
                    _ => None,
                })
            })
        } else {
            None
        };
        let start_cutscene = beat_scene
            .as_ref()
            .and_then(|json| pixbots_build::cutscene::parse_scene(json).ok())
            .map(|scene| {
                let mut p = pixbots_build::cutscene::Player::new(scene).with_clips(load_clips());
                let mut t = 0.0;
                while t < args.shots.cutscene_at && !p.done {
                    p.update(1.0 / 60.0, false);
                    t += 1.0 / 60.0;
                }
                p
            })
            .or_else(|| {
                args.shots.cutscene.as_ref().or(intro_path.as_ref()).and_then(|path| {
                    match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::cutscene::parse_scene(&t)) {
                        Ok(scene) => {
                            let mut p = pixbots_build::cutscene::Player::new(scene).with_clips(load_clips());
                            let mut t = 0.0;
                            while t < args.shots.cutscene_at && !p.done {
                                p.update(1.0 / 60.0, false); // skip ahead (for screenshots)
                                t += 1.0 / 60.0;
                            }
                            Some(p)
                        }
                        Err(e) => {
                            eprintln!("[cutscene] {path}: {e}");
                            None
                        }
                    }
                })
            });
        let start_aim_pitch = args.shots.aim_pitch;
        let start_free = args.shots.free;
        let start_enemy_wave = args.foes.enemy_wave;
        // a real run's enemies start as plain Common bots and are graded wave by wave; screenshots and timed runs keep the designs as authored
        let roster = enemies::Roster::load(
            args.enemy_bonus(),
            args.rules.packets,
            if args.rules.mythic_enemies { args.foes.enemy_wave.max(100) } else { args.foes.enemy_wave },
            wave_curve && !args.rules.mythic_enemies,
        );
        let templates = roster.templates.clone();
        // Mesh every enemy kind now, while the garage is open, so the first wave never stalls on it.
        let mut warm_cache = std::collections::HashMap::new();
        for (i, b) in roster.builds.iter().enumerate() {
            let role = roster.roles.get(i).copied().unwrap_or("");
            let kit = enemy_kit_for(args.foes.enemy_kit.as_deref(), wave_curve, role);
            warm_cache.insert(
                (i as u16 + 1, pixbots_build::MeshMode::Fold as u8),
                pixbots_build::build_meshes(
                    b,
                    &kitted(pixbots_build::Chassis::shaped(role_shape(role), pixbots_build::Look::Plain), &kit),
                    pixbots_build::MeshMode::Fold,
                ),
            );
        }
        let game_enabled = !templates.is_empty();
        let world = {
            let tables = if (args.rules.carrier_mode || args.rules.carrier_duel) && start_tables == (1, 1) { (2, 3) } else { start_tables };
            let layout = if map_l { pixbots_sim::MapLayout::l_shape() } else { pixbots_sim::MapLayout::grid(tables.0, tables.1) };
            let mut w = World::with_layout(run_seed, 1, layout.clone());
            w.enable_game_systems(pixbots_sim::GameSystems { zones: !no_zones, continuous: args_continuous }); // the same systems the benches run with
            w.set_difficulty(start_diff, start_hp_cap);
            w.set_cat_enabled(cat_enabled);
            if let Some(s) = args.rules.vent_in {
                w.set_vent_delay(s);
            }
            if let Some(s) = args.rules.extract_in {
                w.set_extraction_countdown(s);
            }
            if start_wave > 1 {
                w.set_start_wave(start_wave);
            }
            if start_terrain != pixbots_sim::recipes::Family::Mat {
                w.set_terrain_budget(args.table.terrain_budget);
                w.set_terrain(pixbots_sim::recipes::build_with(start_terrain, &layout, 1, start_nests, &args.table.terrain_budget));
            }
            // the table changes with the waves in a real run on the default table (not with --terrain, --terrain-file or the lineups)
            let plan = ((wave_curve || args.table.stage_plan)
                && start_terrain == pixbots_sim::recipes::Family::Mat
                && args.table.terrain_file.is_none()
                && args.shots.lineup.is_none())
            .then(|| pixbots_build::tables::stages().plan.clone());
            if plan.is_some() {
                w.set_terrain_budget(args.table.terrain_budget);
            }
            w.set_table_plan(plan, start_terrain, start_nests);
            if start_terrain == pixbots_sim::recipes::Family::Arena {
                w.set_table_override(Some(pixbots_sim::recipes::Family::Arena));
                // the arena comes with its larger table
            }
            if let Some(path) = &args.table.terrain_file {
                match std::fs::read_to_string(pixbots_build::modfs::resolve(path))
                    .map_err(|e| e.to_string())
                    .and_then(|t| pixbots_build::terrainfile::TerrainFile::parse(&t, layout.half_extents()))
                {
                    Ok(f) => {
                        println!("[terrain] {}: {} piece(s)", f.name, f.pieces.len());
                        w.set_terrain(f.build());
                    }
                    Err(e) => eprintln!("[terrain] {path}: {e}"),
                }
            }
            w.set_weapon(0, pixbots_sim::WeaponSpec::DEMO);
            // a normal run (not a screenshot, a timed run or a bench) with no --enemies uses the game's own wave sizes
            w.set_wave_curve(wave_curve);
            w.set_fixed_enemies(if enemies == 0 || wave_curve { None } else { Some(enemies) });
            if let Some(b) = &build {
                let chassis = pixbots_build::Chassis::shaped(&start_shape, start_look);
                let mass = pixbots_build::bot_mass(b, &chassis) as f32;
                let torso = b.part(pixbots_build::BodySlot::Torso);
                let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
                let m = pixbots3d_core::mobility(mass, cap);
                println!(
                    "[mobility] mass {mass} cubes, torso capacity {cap:.0}, load {:.2} -> speed x{:.2}, accel x{:.2}, turn x{:.2}",
                    mass / cap,
                    m.speed,
                    m.accel,
                    m.turn
                );
                w.set_mobility(0, pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn });
                let mz = pixbots_build::muzzles(b, &chassis);
                println!("[weapons] {} muzzle(s) from the build's weapon mounts: {:?}", mz.len(), mz);
                if !mz.is_empty() {
                    w.set_muzzles(0, mz);
                }
                w.set_body(0, &pixbots_build::body_spec(b, &chassis));
                w.set_resists(0, pixbots_build::guards::resists(b, &pixbots_build::simulate_build(b)));
                {
                    let f = pixbots_build::simulate_build(b);
                    w.set_heal_beacon(pixbots_build::heal::beacon(b, &f).map(|p| (p.share, p.interval)));
                    w.set_shield(pixbots_build::shield::pool_share(b, &f));
                    w.set_magnet(pixbots_build::magnet::extra_reach(b, &f));
                    let ck = pixbots_build::cloak::cloak(b, &f);
                    w.set_smoke(pixbots_build::smoke::smoke(b, &f));
                    w.set_gadgets(pixbots_build::gadgets::gadgets(b, &f));
                    w.set_utility(
                        pixbots_build::utility::agility(b, &f),
                        pixbots_build::utility::anchor(b, &f),
                        pixbots_build::utility::reactive(b),
                        pixbots_build::utility::phase(b, &f),
                    );
                    w.set_cloak(ck.map(|c| c.seconds));
                    if let Some(c) = ck {
                        w.set_cloak_power(c.recharge, c.detect);
                    }
                    w.set_jumpjets(0, Some(pixbots_build::jumpjet::spec(b, &f)));
                    if let Some(k) = args.shots.fx_demo {
                        w.set_fx_demo(k);
                    }
                    w.set_jammer(pixbots_build::jammer::jammer(b, &f).map(|j| (j.radius, j.strength)));
                }
                if packets {
                    let mounts = pixbots_build::shots::mount_specs(b, &chassis, &pixbots_build::simulate_build(b));
                    println!(
                        "[packets] {} weapon mount(s) fire from the energy flow: {}",
                        mounts.len(),
                        mounts.iter().map(|m| format!("{:.0} damage {:?} (element {})", m.damage, m.kind, m.elem)).collect::<Vec<_>>().join(", ")
                    );
                    w.set_mounts(0, mounts);
                    if args.rules.heat {
                        w.set_heat(kpi::heat_for(b));
                    }
                }
            }
            if args.rules.vehicles {
                w.set_vehicles_enabled(true);
            }
            if args.rules.carrier_duel {
                w.set_carrier_duel(true);
                if start_terrain == pixbots_sim::recipes::Family::Mat {
                    w.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                }
            } else if args.rules.carrier_mode {
                w.set_carrier_mode(true);
                if start_terrain == pixbots_sim::recipes::Family::Mat {
                    w.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                }
            }
            if args.rules.carrier_mode && w.haul().tiles.is_empty() {
                for (name, rarity, count) in [
                    ("Amplifier", 1u8, 4usize),
                    ("Reflector", 1, 4),
                    ("Splitter", 1, 3),
                    ("Weapon Mount", 1, 3),
                    ("Missile Rack", 1, 3),
                    ("Chopper", 1, 2),
                    ("Accumulator", 1, 2),
                    ("Buffer Cell", 1, 2),
                    ("Resonator", 1, 2),
                    ("Passive Tap", 1, 2),
                    ("Elemental Infuser", 1, 3),
                    ("Catalyst", 1, 2),
                    ("Prime Circuit", 1, 2),
                ] {
                    for _ in 0..count {
                        w.haul_mut().give(pixbots_sim::LootTile::new(name, rarity));
                    }
                }
            }
            if args.rules.cover {
                w.set_cover_enabled(true);
            }
            // the game's feel (the user, 2026-11-29): homing shots lead their target and seekers turn harder; the first waves' bots strafe
            // less and change side irregularly. The benches build their own worlds and keep the old behaviour.
            w.set_homing_lead(true);
            w.set_gentle_start(true);
            if args.rules.powerups {
                w.set_powerups_enabled(true);
            }
            if let Some(list) = args.bot.drones.as_deref() {
                let kinds = pixbots_sim::DroneKind::parse_list(list);
                println!("[drones] {}", kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(", "));
                w.set_drones(&kinds);
            } else if let Some(b) = build.as_ref() {
                let bays = pixbots_build::bay::bays(b, &pixbots_build::simulate_build(b));
                if !bays.is_empty() {
                    println!(
                        "[drones] {} from the build's Drone Bay tiles: {}",
                        bays.len(),
                        bays.iter().map(|y| format!("{} x{:.2}", y.kind.name(), y.power)).collect::<Vec<_>>().join(", ")
                    );
                    w.set_drone_bays(&bays.iter().map(|y| (y.kind, y.power, y.shot)).collect::<Vec<_>>());
                }
            }
            w.set_templates(templates);
            if let Some((p, _, _)) = &puzzle {
                for line in &p.stock {
                    for _ in 0..line.count {
                        w.haul_mut().give(pixbots_sim::LootTile::new(&line.tile_type, line.rarity));
                    }
                }
            }
            if args.rules.masochism > 0 {
                let lv = masochism::level(args.rules.masochism);
                w.set_modifiers(pixbots_sim::Modifiers { enemy_damage: lv.enemy_damage, enemy_speed: lv.enemy_speed });
                println!("[masochism] level {}: {}", args.rules.masochism, masochism::names(args.rules.masochism).join(", "));
            }
            if args.rules.power_scaling {
                w.set_power_scaling(kpi::power_scaling(start_diff));
            }
            w
        };
        let carrier_mode = args.rules.carrier_mode;
        let carrier_setup_open = carrier_mode && args.shots.shot.is_none() && args.bench.seconds.is_none();
        Self {
            args,
            gl: None,
            input: Input {
                bindings: load_keys(),
                held: {
                    let mut h = HeldActions::default();
                    if start_fire {
                        h.set(Action::Fire1, true);
                    }
                    if start_jet {
                        h.set(Action::Jumpjet, true);
                    }
                    h
                },
                mouse_dx: 0.0,
                mouse_dy: 0.0,
                sens: if start_sens == DEFAULT_SENS { load_sens().unwrap_or(DEFAULT_SENS) } else { start_sens },
                pad: gamepad::Pad::new(),
                pad_held: Vec::new(),
                tap_alpha: 0,
                weapon_req: 0,
                confirm_pulse: std::cell::Cell::new(0),
                shop_keys: 0,
                cruise: true,
                ctrl_down: false,
                shift_down: false,
                want_capture: !carrier_mode,
                captured: false,
                captured_at: None,
                mouse_px: [0.0, 0.0],
                cursor_inside: true,
                cursor_mode: false,
                cursor: [0.0, 0.0],
                torso_lock: false,
                pending_pitch: (start_aim_pitch * 1000.0) as i16,
            },
            volumes: load_volumes(),
            feel: feel0,
            hud: HudState {
                on: true,
                theme: start_theme,
                show_stats: true,
                toasts: if carrier_mode {
                    vec![("CARRIER: DRAG TO SELECT, RIGHT-CLICK TO ORDER, Q-T LAUNCH, V PILOT".to_string(), 3, 0.0)]
                } else {
                    Vec::new()
                },
                run_label,
                hit_t: 0.0,
                hit_kill: false,
                subtitle: None,
            },
            menu: args_menu.map(|p| {
                let mut m = menu::Menu::new();
                m.page = match p.as_str() {
                    "settings" => menu::Page::Settings,
                    "keys" => menu::Page::Keys,
                    _ => menu::Page::Pause,
                };
                m
            }),
            camera: Camera {
                mode: (0..start_cam).fold(CamMode::CenterBehind, |c, _| c.next()),
                zoom_held: start_zoomed,
                zoom: if start_zoomed { 1.0 } else { 0.0 },
                optics: start_optics,
                freecam: start_free.is_some(),
                yaw: start_free.map(|f| f[0]).unwrap_or(0.0),
                pitch: start_free.map(|f| f[1]).unwrap_or(0.35),
                dist: start_free.map(|f| f[2]).unwrap_or(85.0),
                drive_zoom: drivezoom::DriveZoom::new(start_zoom.or_else(load_zoom).unwrap_or(1.0)),
                orbit: start_orbit,
            },
            effects: Effects::default(),
            shoot: Shooting {
                burst_frame: 0,
                burst_done: 0,
                burst_next: None,
                shot_late: std::cell::Cell::new(false),
                scenario: start_scenario,
                scenario_shot: None,
                scenario_finished: false,
                fbo: None,
                fbo_size: (0, 0),
                topple_done: false,
            },
            views: Vec::new(),
            foes: Foes {
                roster,
                roster_job: None,
                enemy_band: pixbots_build::enemygen::band_of(start_enemy_wave),
                chatter: chatter::Chatter::default(),
                arch_enemy: None,
                arch_hurt: None,
                arch_lives: 0,
            },
            game_enabled,
            frank: FrankState {
                tips: start_frank,
                note: None,
                phase: None,
                phase_tag: None,
                welcomed: warroom::data_dir().is_some_and(|d| d.join(FRANK_WELCOME_FILE).exists()),
                toppled: false,
                nuke_seen: false,
                cloak_tip_seen: false,
                tip_phase: None,
                lessons_told: std::collections::HashSet::new(),
                cat_shown: false,
                cat_seen: false,
                silent_for: 0.0,
                silent_told: false,
                stuck_for: 0.0,
                stuck_told: false,
            },
            command: Commander {
                pan: [0.0, 40.0],
                zoom: if carrier_mode { 800.0 } else { 480.0 },
                selected: Vec::new(),
                squad_sel: Vec::new(),
                groups: Default::default(),
                tap: (usize::MAX, 0.0),
                attack: false,
                patrol: false,
                press: None,
                mark: None,
                pan_keys: [false; 4],
            },
            bay: CarrierBay {
                cfg: pixbots_build::vehicle_bay::CarrierConfig::default(),
                setup_open: carrier_setup_open,
                hover_slot: None,
                selected_slot: 1,
                dropdown_slot: None,
                editing_slot: None,
                stash: None,
                exhibition_active: false,
                exhibition_done: false,
            },
            build,
            garage: start_garage,
            wear: BotLook { mesh_mode: pixbots_build::MeshMode::Fold, mode_dirty: false, mesh_cache: warm_cache, kit_pick: start_kit },
            juice: feel::Feel::with(juice_shake, juice_numbers),
            menu_anim: menu::MenuAnim::default(),
            paint: start_paint,
            link: HostLink { server, client, cmd_buf: Vec::with_capacity(8), seq: 0, last_snap: None },
            world,
            time: FrameClock {
                acc: 0.0,
                last: Instant::now(),
                started: Instant::now(),
                stats: FrameStats::new(warmup),
                clock: 0.0,
                run_time: 0.0,
                last_title: Instant::now(),
            },
            flat: FlatGarage {
                on: !args_garage_3d,
                layout: None,
                popup: args_popup.map(|h| (pixbots_build::BodySlot::Torso, h)),
                element_pick: false,
                drawer: None,
                codex: args_codex,
                manual_page: args_manual_page,
                manual_after_welcome: false,
                parts: if args_parts { Some(Self::read_library(&pixbots_sim::Haul::default(), &Default::default())) } else { None },
                groups: args_groups,
                weapons: args_weapons.then_some(0),
                dial: args_dial.map(flat::DialTarget::Weapon),
                drag: None,
                cursor: start_cursor,
                unroll: 0.0,
                roll: None,
                roll_pick: None,
            },
            story: StoryProgress {
                book: load_story(story_enabled),
                wave: story_at,
                gate_wave: 0,
                told: None,
                training: false,
                cutscene: start_cutscene,
                cutscene_click: false,
            },
            market: Market { stock, owned_shop: load_owned(), ticker_wave: u32::MAX, ticker_tournament: None, ticker_table: None },
            photo: None,
            autopilot: false,
            newgame: if args_new_game && !carrier_mode {
                let mut n = newgame::NewGame::at(load_pick(), args_new_game_at.as_deref().unwrap_or("title"));
                n.daily_best = warroom::data_dir().and_then(|d| daily::best(&d, daily::today()));
                n.saved = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(r, _)| r.wave);
                n.save_count = warroom::data_dir().map_or(0, |d| runsave::list(&d).len());
                n.difficulty = load_pick_difficulty().unwrap_or(1);
                // the Training list: chapter and title, a tick when done, the teacher's name; the note is who teaches and what
                let course = training::Course::load();
                let done = warroom::data_dir().map(|d| training::Progress::load(&d)).unwrap_or_default().done;
                n.lessons = course
                    .lessons
                    .iter()
                    .map(|l| {
                        let ch = course.chapters.iter().find(|c| c.n == l.chapter).map_or(String::new(), |c| c.name.clone());
                        let tick = if done.contains(&l.id) { "DONE" } else { "" };
                        (
                            format!("{}  {}", l.chapter, l.title),
                            tick.to_string(),
                            format!(
                                "{ch}: {} TEACHES. {}",
                                course.teacher_of(l).to_uppercase(),
                                training::goal_line(&l.goal, &training::Signals::default()).split("  (").next().unwrap_or("")
                            ),
                        )
                    })
                    .collect();
                Some(n)
            } else {
                None
            },
            cup: CupState::default(),
            run_seed,
            wave_curve,
            draft: DraftState { offer: None, salt: draft_salt, taken: false },
            school: School {
                course: training::Course::load(),
                progress: warroom::data_dir().map(|d| training::Progress::load(&d)).unwrap_or_default(),
                lesson: args_lesson.as_deref().and_then(|id| training::Run::new(&training::Course::load(), id)),
                lesson_base: None,
                controls_card_hidden: false,
                controls_used: [false; 4],
            },
            studio: Studio::default(),
            net: Matches::default(),
            debug: DebugPanel::default(),
            session,
            puzzle,
            warroom,
            telemetry: if args_no_telemetry {
                None
            } else {
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let mut t = telemetry::Tracker::new(warroom::data_dir().map(|d| telemetry::Tracker::dir_for(&d)), unix);
                t.session_start(args_build_name.as_str(), &args_diff, args_terrain);
                Some(t)
            },
            audio,
            told: Told::default(),
            plan_armed: false,
            script,
            done: false,
        }
    }

    /// The feel switches into the game: the shake, the damage numbers and the post-processing (the command line can only turn them down).
    pub(crate) fn apply_feel(&mut self) {
        self.juice.shake_scale = if self.feel[2] { self.args.gfx.shake } else { 0.0 };
        self.juice.numbers_on = self.feel[3] && self.args.gfx.numbers;
        if let Some(g) = self.gl.as_ref() {
            g.scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        }
        if let Some(g) = &self.gl {
            g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.gfx.samples } else { 1 });
            g.scene.set_post(self.args.gfx.post && self.feel[4], self.args.gfx.tilt, self.args.gfx.bloom);
        }
    }

    /// Start the game again with one more switch (`--daily`, `--continue`), keeping the rest, and close this one.
    pub(crate) fn relaunch(&mut self, switch: &str, el: &ActiveEventLoop) {
        self.relaunch_with(&[switch], el);
    }

    /// The same with several words (`--load NAME`).
    pub(crate) fn relaunch_with(&mut self, extra: &[&str], el: &ActiveEventLoop) {
        let switch = extra.join(" ");
        let Ok(raw_exe) = std::env::current_exe() else { return };
        let exe = match raw_exe.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
            Some(clean) => std::path::PathBuf::from(clean),
            None => raw_exe,
        };
        let mut args: Vec<String> = Vec::new();
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            match a.as_str() {
                "--daily" | "--continue" | "--new-game" | "--training" | "--host" | "--carrier-mode" | "--carrier" | "--carrier-duel" => {}
                "--mode" | "--game-type" | "--load" | "--lesson" | "--connect" => {
                    it.next();
                }
                _ => args.push(a),
            }
        }
        args.extend(extra.iter().map(|s| s.to_string()));
        match std::process::Command::new(&exe).args(args).spawn() {
            Ok(_) => self.finish(el),
            Err(e) => {
                eprintln!("[game] could not start again with {switch} ({}): {e}", exe.display());
                self.hud.toasts.push((format!("COULD NOT RELAUNCH: {e}"), 3, 0.0));
            }
        }
    }

    /// The difficulty picked on the new-game screen (an index into `Difficulty::ALL`), for the sim and for the enemies to come.
    pub(crate) fn set_difficulty(&mut self, d: usize) {
        let d = pixbots_sim::Difficulty::ALL[d.min(pixbots_sim::Difficulty::ALL.len() - 1)];
        if d != self.args.rules.difficulty {
            self.args.rules.difficulty = d;
            self.world.set_difficulty(d, self.args.rules.hp_cap);
            self.foes.enemy_band = u32::MAX; // the roster is built again with the new difficulty's grading before the first wave
            self.plan_armed = false;
        }
        println!("[game] difficulty: {}", d.name());
    }
}
