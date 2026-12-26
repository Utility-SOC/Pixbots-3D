//! Starting up: building the `App` from its switches and saves, and relaunching.

use crate::*;

impl App {
    /// The paint the player's bot is drawn in: the scheme worn, or the house livery when there is neither paint nor a kit.
    pub(crate) fn livery(&self) -> pixbots_build::Palette {
        let p = self.paint.palette();
        if p == pixbots_build::Palette::STEEL && self.kit_pick.is_bare() {
            HOUSE_LIVERY
        } else {
            p
        }
    }

    /// The table's look: the surface and the room of the stage on the table now (`--theme` and `--room` win). A tournament is played in its
    /// stage's specialist room (the skyline, the farm or the crypt).
    pub(crate) fn look(&self) -> (scenery::Theme, scenery::Room) {
        let st = stage::of(self.world.table_family());
        let in_tournament = self.args.tournament || self.tournament.is_some();
        (self.args.theme.unwrap_or(st.theme), self.args.room.unwrap_or(if in_tournament { st.tournament } else { st.room }))
    }

    pub(crate) fn new(args: Args) -> Self {
        let feel0 = load_feel();
        load_prefs(feel0[menu::COLOUR_BLIND], args.lang.as_deref(), args.lang_collect);
        let (juice_shake, juice_numbers) = (if feel0[2] { args.shake } else { 0.0 }, args.numbers && feel0[3]);
        let (server, client) = local_pair();
        let warmup = args.warmup;
        let mut build = resolve_build(args.build.as_deref());
        // each --graft is a part code or a .parts.txt file holding several (the garage's save writes one)
        let codes: Vec<String> = args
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
        if args.range {
            if let Some(b) = &build {
                let chassis = pixbots_build::Chassis::shaped(&args.shape, args.look);
                println!("[range] {}", range::run(b, &chassis, args.packets, 10.0).say());
            }
        }
        if args.share {
            if let Some(b) = &build {
                println!("[share] {}", pixbots_build::share::encode(b));
                for p in &b.parts {
                    println!("[share] part {:?} {}", p.slot, pixbots_build::share::encode_part(p));
                }
            }
        }
        // the story is on in a normal run (not in screenshots, timed runs and benches, which look at one thing); --no-story turns it off
        let interactive = args.shot.is_none() && args.seconds.is_none() && args.report.is_none() && !args.sim_bench;
        let (story_enabled, story_at) = (args.story || (interactive && !args.no_story), args.story_at);
        let stock = {
            let mut st = pixbots_build::stock::Stock::new(1);
            if let Some(spec) = &args.stock {
                if let Err(e) = st.force_from(spec) {
                    eprintln!("[stock] {e}");
                }
            }
            st
        };
        let start_garage = args.start_garage;
        let mut start_paint = load_paint();
        if let Some(n) = args.money {
            start_paint.money = n;
        }
        if args.paint_shop {
            start_paint.open = true;
        }
        if let Some(spec) = args.paint.as_deref() {
            start_paint.force(spec);
        }
        let start_kit = args.kit.as_deref().map(pixbots_build::kit::KitSet::parse).unwrap_or_else(load_kit);
        let packets = args.packets;
        let script = match &args.garage_script {
            Some(t) => garage::parse_script(t).unwrap_or_else(|e| {
                eprintln!("[garage] bad --garage-script: {e}");
                std::process::exit(2)
            }),
            None => Vec::new(),
        };
        let audio = audio::Audio::new(args.mute || args.shot.is_some() || args.report.is_some() || args.seconds.is_some());
        let mut start_volumes = load_volumes();
        if let Some(v) = std::env::var("PIXBOTS3D_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()) {
            start_volumes[0] = v.clamp(0.0, 1.0); // the old stopgap stays as an override
        }
        audio.set_volumes(start_volumes[0], start_volumes[1], start_volumes[2]); // what the player set on the settings page
        let warroom = if args.learn {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            let w = warroom::WarRoom::new(pixbots_director::Director::default_path(), seed);
            if let Some(n) = &w.load_note {
                eprintln!("[warroom] {n}");
            }
            let mut w = w;
            w.evolve = args.evolve;
            if let Some(t) = args.warroom_tab {
                w.open = true;
                w.tab = t;
            }
            println!("[warroom] learning on: {} waves seen, pressure {:.2}, doctrine {}", w.director.waves_seen, w.director.model.pressure, w.director.active);
            Some(w)
        } else {
            None
        };
        // a routing puzzle (P3.3): its start part is the build, its stock goes in the haul, its lesson is the garage's first message
        let puzzle = args.puzzle.and_then(|n| {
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
        let session = if args.editor {
            build.clone().map(|b| {
                let mut s = garage::Session::new(b);
                s.show_flow = load_show_flow();
                s.show_shots = args.packets;
                if let Some((p, par, _)) = &puzzle {
                    s.message = Some((format!("{}: {} Par {par}.", p.name.to_uppercase(), p.lesson), 0.0));
                }
                if let Some(t) = &args.search {
                    s.search = t.clone();
                }
                s
            })
        } else {
            None
        };
        let start_orbit = args.orbit;
        let start_sens = args.sens;
        let start_zoom = args.cam_zoom.or(args.shot.is_some().then_some(1.0)); // pictures never depend on the player's own setting
        let start_cam = args.cam;
        let start_zoomed = args.zoomed;
        let start_theme = args.hud_theme;
        let start_fire = args.fire;
        let start_scenario = args.scenario.as_deref().and_then(|t| scenario::parse(t).ok()).map(scenario::Run::new);
        let start_jet = args.jet;
        let start_optics = args.optics;
        let (start_tables, map_l, enemies) = (args.tables, args.map_l, args.enemies);
        let (start_shape, start_look) = (args.shape.clone(), args.look);
        let (start_terrain, start_nests) = (args.terrain, args.nests);
        let (start_diff, start_hp_cap) = (args.difficulty, args.hp_cap);
        let cat_enabled = args.cat || args.story;
        let no_zones = args.no_zones;
        let start_wave = args.start_wave;
        let start_cursor = args.garage_cursor.unwrap_or([0.0, 0.0]);
        let args_garage_3d = args.garage_3d;
        let args_popup = args.popup;
        let args_codex = args.codex;
        let args_manual_page = args.manual_page;
        let args_parts = args.parts;
        let args_groups = args.groups;
        let args_weapons = args.weapons;
        let wave_curve =
            args.championship.is_some() || !args.enemies_set && args.shot.is_none() && args.seconds.is_none() && args.report.is_none() && !args.sim_bench;
        let args_continuous = !args.garage_between;
        let args_dial = args.dial;
        let args_new_game = args.new_game;
        let args_no_telemetry = args.shot.is_some() || args.seconds.is_some() || args.report.is_some() || args.sim_bench;
        let args_build_name = args.build.clone().unwrap_or_else(|| "default".to_string());
        let (args_diff, args_terrain) = (format!("{:?}", args.difficulty), args.terrain.id());
        let args_new_game_at = if args.training { Some("training".to_string()) } else { args.new_game_at.clone() };
        let args_lesson = args.lesson.clone();
        let day = daily::today();
        let run_seed = if args.daily { daily::seed_for(day) } else { args.seed.unwrap_or(1) };
        // the draft's offers: the daily run's are everyone's; any other run gets its own
        let draft_salt = if args.daily {
            run_seed
        } else {
            run_seed ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
        };
        let run_label = if args.daily { Some(format!("DAILY {}", daily::date_label(day))) } else { args.seed.filter(|s| *s != 1).map(|s| format!("SEED {s}")) };
        if let Some(l) = &run_label {
            println!("[run] {l} (seed {run_seed})");
        }
        let args_menu = args.menu.clone();
        let start_frank = args.frank.as_ref().and_then(|v| {
            let path = format!("config/frank_lines_{}.json", v.to_lowercase());
            match pixbots_build::modfs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::frank::parse_lines(&t)) {
                Ok(lines) => Some(pixbots_build::frank::Frank::new(lines, 0x5eed)),
                Err(e) => {
                    eprintln!("[frank] {path}: {e}");
                    None
                }
            }
        });
        let intro_path = if args.intro { args.frank.as_ref().map(|v| format!("config/cutscenes/frank_garage_{}.json", v.to_lowercase())) } else { None };
        let beat_scene = if args.story_beat > 0 {
            pixbots_build::modfs::read_to_string("config/story/beats.json").ok().and_then(|t| pixbots_build::story::parse(&t).ok()).and_then(|d| {
                let mut st = pixbots_build::story::StoryState::new();
                st.on_wave_cleared(&d, args.story_beat);
                let mut stock = pixbots_build::stock::Stock::new(1);
                if let Some(spec) = &args.stock {
                    let _ = stock.force_from(spec);
                }
                std::iter::from_fn(|| pixbots_build::story::deliver(&mut st, &d)).find_map(|x| match x {
                    pixbots_build::story::Delivery::Cinematic(b, json) if b.wave == args.story_beat => Some(json),
                    // a review shot shows every scene, whatever features the game has yet
                    pixbots_build::story::Delivery::Scene(b) if b.wave == args.story_beat => {
                        resolve_scene(&b, &mut stock, &StoryFeatures::all()).ok().flatten()
                    }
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
                while t < args.cutscene_at && !p.done {
                    p.update(1.0 / 60.0, false);
                    t += 1.0 / 60.0;
                }
                p
            })
            .or_else(|| {
                args.cutscene.as_ref().or(intro_path.as_ref()).and_then(|path| {
                    match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::cutscene::parse_scene(&t)) {
                        Ok(scene) => {
                            let mut p = pixbots_build::cutscene::Player::new(scene).with_clips(load_clips());
                            let mut t = 0.0;
                            while t < args.cutscene_at && !p.done {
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
        let start_aim_pitch = args.aim_pitch;
        let start_free = args.free;
        let start_enemy_wave = args.enemy_wave;
        // a real run's enemies start as plain Common bots and are graded wave by wave; screenshots and timed runs keep the designs as authored
        let roster = enemies::Roster::load(
            args.enemy_bonus(),
            args.packets,
            if args.mythic_enemies { args.enemy_wave.max(100) } else { args.enemy_wave },
            wave_curve && !args.mythic_enemies,
        );
        let templates = roster.templates.clone();
        // Mesh every enemy kind now, while the garage is open, so the first wave never stalls on it.
        let mut warm_cache = std::collections::HashMap::new();
        for (i, b) in roster.builds.iter().enumerate() {
            let role = roster.roles.get(i).copied().unwrap_or("");
            let kit = enemy_kit_for(args.enemy_kit.as_deref(), wave_curve, role);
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
            let tables = if (args.carrier_mode || args.carrier_duel) && start_tables == (1, 1) { (2, 3) } else { start_tables };
            let layout = if map_l { pixbots_sim::MapLayout::l_shape() } else { pixbots_sim::MapLayout::grid(tables.0, tables.1) };
            let mut w = World::with_layout(run_seed, 1, layout.clone());
            w.enable_game_systems(pixbots_sim::GameSystems { zones: !no_zones, continuous: args_continuous }); // the same systems the benches run with
            w.set_difficulty(start_diff, start_hp_cap);
            w.set_cat_enabled(cat_enabled);
            if let Some(s) = args.vent_in {
                w.set_vent_delay(s);
            }
            if let Some(s) = args.extract_in {
                w.set_extraction_countdown(s);
            }
            if start_wave > 1 {
                w.set_start_wave(start_wave);
            }
            if start_terrain != pixbots_sim::recipes::Family::Mat {
                w.set_terrain_budget(args.terrain_budget);
                w.set_terrain(pixbots_sim::recipes::build_with(start_terrain, &layout, 1, start_nests, &args.terrain_budget));
            }
            // the table changes with the waves in a real run on the default table (not with --terrain, --terrain-file or the lineups)
            let plan =
                ((wave_curve || args.stage_plan) && start_terrain == pixbots_sim::recipes::Family::Mat && args.terrain_file.is_none() && args.lineup.is_none())
                    .then(|| pixbots_build::tables::stages().plan.clone());
            if plan.is_some() {
                w.set_terrain_budget(args.terrain_budget);
            }
            w.set_table_plan(plan, start_terrain, start_nests);
            if start_terrain == pixbots_sim::recipes::Family::Arena {
                w.set_table_override(Some(pixbots_sim::recipes::Family::Arena));
                // the arena comes with its larger table
            }
            if let Some(path) = &args.terrain_file {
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
                    if let Some(k) = args.fx_demo {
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
                    if args.heat {
                        w.set_heat(kpi::heat_for(b));
                    }
                }
            }
            if args.vehicles {
                w.set_vehicles_enabled(true);
            }
            if args.carrier_duel {
                w.set_carrier_duel(true);
                if start_terrain == pixbots_sim::recipes::Family::Mat {
                    w.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                }
            } else if args.carrier_mode {
                w.set_carrier_mode(true);
                if start_terrain == pixbots_sim::recipes::Family::Mat {
                    w.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                }
            }
            if args.carrier_mode && w.haul().tiles.is_empty() {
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
            if args.cover {
                w.set_cover_enabled(true);
            }
            // the game's feel (the user, 2026-11-29): homing shots lead their target and seekers turn harder; the first waves' bots strafe
            // less and change side irregularly. The benches build their own worlds and keep the old behaviour.
            w.set_homing_lead(true);
            w.set_gentle_start(true);
            if args.powerups {
                w.set_powerups_enabled(true);
            }
            if let Some(list) = args.drones.as_deref() {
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
            if args.masochism > 0 {
                let lv = masochism::level(args.masochism);
                w.set_modifiers(pixbots_sim::Modifiers { enemy_damage: lv.enemy_damage, enemy_speed: lv.enemy_speed });
                println!("[masochism] level {}: {}", args.masochism, masochism::names(args.masochism).join(", "));
            }
            if args.power_scaling {
                w.set_power_scaling(kpi::power_scaling(start_diff));
            }
            w
        };
        let carrier_mode = args.carrier_mode;
        let carrier_setup_open = carrier_mode && args.shot.is_none() && args.seconds.is_none();
        Self {
            args,
            gl: None,
            bindings: load_keys(),
            volumes: load_volumes(),
            feel: feel0,
            hit_t: 0.0,
            hit_kill: false,
            run_label,
            menu: args_menu.map(|p| {
                let mut m = menu::Menu::new();
                m.page = match p.as_str() {
                    "settings" => menu::Page::Settings,
                    "keys" => menu::Page::Keys,
                    _ => menu::Page::Pause,
                };
                m
            }),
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
            cam: (0..start_cam).fold(CamMode::CenterBehind, |c, _| c.next()),
            zoom_held: start_zoomed,
            zoom: if start_zoomed { 1.0 } else { 0.0 },
            hud_on: true,
            hud_theme: start_theme,
            cruise: true,
            effects: Effects::default(),
            topple_done: false,
            optics: start_optics,
            views: Vec::new(),
            roster,
            game_enabled,
            want_capture: !carrier_mode,
            mouse_px: [0.0, 0.0],
            captured: false,
            captured_at: None,
            burst_frame: 0,
            burst_done: 0,
            burst_next: None,
            shot_late: std::cell::Cell::new(false),
            scenario: start_scenario,
            scenario_shot: None,
            scenario_finished: false,
            pending_pitch: (start_aim_pitch * 1000.0) as i16,
            cursor_mode: false,
            cursor: [0.0, 0.0],
            torso_lock: false,
            freecam: start_free.is_some(),
            cam_yaw: start_free.map(|f| f[0]).unwrap_or(0.0),
            cam_pitch: start_free.map(|f| f[1]).unwrap_or(0.35),
            drive_zoom: drivezoom::DriveZoom::new(start_zoom.or_else(load_zoom).unwrap_or(1.0)),
            tap_alpha: 0,
            tip_phase: None,
            cam_dist: start_free.map(|f| f[2]).unwrap_or(85.0),
            rts_pan: [0.0, 40.0],
            rts_zoom: if carrier_mode { 800.0 } else { 480.0 },
            rts_selected: Vec::new(),
            rts_squad_sel: Vec::new(),
            rts_groups: Default::default(),
            rts_tap: (usize::MAX, 0.0),
            rts_attack: false,
            rts_patrol: false,
            ctrl_down: false,
            shift_down: false,
            cursor_inside: true,
            rts_press: None,
            rts_mark: None,
            rts_pan_keys: [false; 4],
            carrier_cfg: pixbots_build::vehicle_bay::CarrierConfig::default(),
            carrier_setup_open,
            carrier_hover_slot: None,
            carrier_selected_slot: 1,
            carrier_dropdown_slot: None,
            carrier_editing_slot: None,
            carrier_stash: None,
            carrier_exhibition_active: false,
            carrier_exhibition_done: false,
            build,
            garage: start_garage,
            orbit: start_orbit,
            mode: pixbots_build::MeshMode::Fold,
            mode_dirty: false,
            mesh_cache: warm_cache,
            kit_pick: start_kit,
            juice: feel::Feel::with(juice_shake, juice_numbers),
            chatter: chatter::Chatter::default(),
            menu_anim: menu::MenuAnim::default(),
            lessons_told: std::collections::HashSet::new(),
            arch_enemy: None,
            pad: gamepad::Pad::new(),
            pad_held: Vec::new(),
            arch_hurt: None,
            arch_lives: 0,
            paint: start_paint,
            show_stats: true,
            server,
            client,
            world,
            cmd_buf: Vec::with_capacity(8),
            seq: 0,
            acc: 0.0,
            last: Instant::now(),
            started: Instant::now(),
            stats: FrameStats::new(warmup),
            last_snap: None,
            weapon_req: 0,
            garage_u: 0.0,
            cutscene: start_cutscene,
            cutscene_click: false,
            player_roll: None,
            roll_pick: None,
            garage_cursor: start_cursor,
            flat2d: !args_garage_3d,
            flat_layout: None,
            flat_codex: args_codex,
            flat_manual_page: args_manual_page,
            manual_after_welcome: false,
            owned_shop: load_owned(),
            photo: None,
            autopilot: false,
            clock: 0.0,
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
            flat_groups: args_groups,
            flat_weapons: args_weapons.then_some(0),
            weapons_dial: args_dial.map(flat::DialTarget::Weapon),
            flat_parts: if args_parts { Some(Self::read_library(&pixbots_sim::Haul::default(), &Default::default())) } else { None },
            flat_popup: args_popup.map(|h| (pixbots_build::BodySlot::Torso, h)),
            flat_element_pick: false,
            flat_drawer: None,
            flat_drag: None,
            confirm_pulse: std::cell::Cell::new(0),
            frank: start_frank,
            frank_note: None,
            frank_phase: None,
            frank_phase_tag: None,
            story: load_story(story_enabled),
            story_wave: story_at,
            story_gate_wave: 0,
            story_told: None,
            tournament: None,
            tournament_wave_done: 0,
            tournament_cleared: false,
            roster_job: None,
            tournament_auto_at: 0.0,
            tournament_match_at: 0.0,
            last_result: warroom::data_dir()
                .and_then(|d| std::fs::read_to_string(d.join("tournament_last.txt")).ok())
                .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                .unwrap_or_default(),
            run_seed,
            wave_curve,
            stock,
            ticker_wave: u32::MAX,
            frank_welcomed: warroom::data_dir().is_some_and(|d| d.join(FRANK_WELCOME_FILE).exists()),
            ticker_tournament: None,
            ticker_table: None,
            cat_shown: false,
            cat_seen: false,
            frank_toppled: false,
            frank_nuke_seen: false,
            cloak_tip_seen: false,
            toasts: if carrier_mode { vec![("CARRIER: DRAG TO SELECT, RIGHT-CLICK TO ORDER, Q-T LAUNCH, V PILOT".to_string(), 3, 0.0)] } else { Vec::new() },
            draft_offer: None,
            draft_salt,
            course: training::Course::load(),
            train_progress: warroom::data_dir().map(|d| training::Progress::load(&d)).unwrap_or_default(),
            lesson: args_lesson.as_deref().and_then(|id| training::Run::new(&training::Course::load(), id)),
            lesson_base: None,
            story_training: false,
            controls_card_hidden: false,
            controls_used: [false; 4],
            drafted: false,
            builder: None,
            sculpts: pixbots_build::sculpt::SculptSet::load_default(),
            sculptor: None,
            sculpt_dragging: false,
            sculpt_orbiting: false,
            paint_shop_open: false,
            lan: None,
            game_mode: None,
            lan_kinds: Vec::new(),
            lan_looks: HashMap::new(),
            lan_tried: false,
            lan_server: None,
            diy_announced: 0,
            displacement_told: 0,
            spares_backup: None,
            spares_copies: Vec::new(),
            silent_for: 0.0,
            silent_told: false,
            stuck_for: 0.0,
            stuck_told: false,
            shop_keys: 0,
            debug_open: false,
            debug_sel: (0, 2),
            debug_part: (None, None),
            debug_grants: Vec::new(),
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
            snd_dead: Vec::new(),
            snd_phase: None,
            boss_told: None,
            jam_told: false,
            vent_told: 0,
            subtitle: None,
            plan_armed: false,
            enemy_band: pixbots_build::enemygen::band_of(start_enemy_wave),
            script,
            run_time: 0.0,
            shot_fbo: None,
            shot_fbo_size: (0, 0),
            last_title: Instant::now(),
            done: false,
        }
    }

    /// The feel switches into the game: the shake, the damage numbers and the post-processing (the command line can only turn them down).
    pub(crate) fn apply_feel(&mut self) {
        self.juice.shake_scale = if self.feel[2] { self.args.shake } else { 0.0 };
        self.juice.numbers_on = self.feel[3] && self.args.numbers;
        if let Some(g) = self.gl.as_ref() {
            g.scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        }
        if let Some(g) = &self.gl {
            g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.samples } else { 1 });
            g.scene.set_post(self.args.post && self.feel[4], self.args.tilt, self.args.bloom);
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
                self.toasts.push((format!("COULD NOT RELAUNCH: {e}"), 3, 0.0));
            }
        }
    }

    /// The difficulty picked on the new-game screen (an index into `Difficulty::ALL`), for the sim and for the enemies to come.
    pub(crate) fn set_difficulty(&mut self, d: usize) {
        let d = pixbots_sim::Difficulty::ALL[d.min(pixbots_sim::Difficulty::ALL.len() - 1)];
        if d != self.args.difficulty {
            self.args.difficulty = d;
            self.world.set_difficulty(d, self.args.hp_cap);
            self.enemy_band = u32::MAX; // the roster is built again with the new difficulty's grading before the first wave
            self.plan_armed = false;
        }
        println!("[game] difficulty: {}", d.name());
    }
}
