//! Pressure KPIs (P2.1): the headless bench that lets the AI fly the player's bot through the game's own waves and says how hard they really are. It measures,
//! it never tunes: `--kpi-bench --build NAME --kpi-waves N --difficulty D` prints one `KPI_SUMMARY {...}` line. The maths is pure and tested on a toy; the run is a
//! deterministic sim (a seed, the game's systems on, the real roster).

use pixbots_sim::{Difficulty, World};

/// Whether the KPI bench uses the game's smart AI (`true` by default, `false` with `--kpi-plain`).
pub static SMART_AI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// What one wave looked like.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveKpi {
    pub wave: u32,
    pub enemies: u32,
    /// Seconds from the wave's start to its last enemy's death (or to the timeout or the player's death).
    pub seconds: f32,
    /// Seconds from the wave's start to first combat contact (first shot fired or hit landed), if any.
    pub first_contact_s: Option<f32>,
    /// Seconds from first contact to wave end (or `seconds` if no contact).
    pub time_to_kill_s: f32,
    /// The lowest the player's body integrity got (1 untouched, 0 dead): damage taken is `1 - this`.
    pub min_integrity: f32,
    /// The lowest the shield pool got, as a share of full (1 untouched; 1 too with no shield).
    pub min_shield: f32,
    pub player_died: bool,
    pub timed_out: bool,
    /// How long each enemy lived, in seconds from the wave's start.
    pub lifetimes: Vec<f32>,
}

pub fn median(v: &[f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[s.len() / 2]
}

/// The summary line's numbers: median wave length, median enemy lifetime, the share of enemies that lived under 5 seconds ("died before doing anything", G's
/// finding), the damage taken per wave, and how many waves ended with the player dead or timed out.
pub fn summary_json(name: &str, difficulty: &str, waves: &[WaveKpi]) -> String {
    let lengths: Vec<f32> = waves.iter().map(|w| w.seconds).collect();
    let contacts: Vec<f32> = waves.iter().filter_map(|w| w.first_contact_s).collect();
    let ttks: Vec<f32> = waves.iter().map(|w| w.time_to_kill_s).collect();
    let lives: Vec<f32> = waves.iter().flat_map(|w| w.lifetimes.iter().copied()).collect();
    let quick = if lives.is_empty() { 0.0 } else { lives.iter().filter(|l| **l < 5.0).count() as f32 / lives.len() as f32 };
    let taken: Vec<String> = waves.iter().map(|w| format!("{:.2}", 1.0 - w.min_integrity)).collect();
    let shield: Vec<String> = waves.iter().map(|w| format!("{:.2}", 1.0 - w.min_shield)).collect();
    format!(
        "{{\"build\":\"{name}\",\"difficulty\":\"{difficulty}\",\"waves\":{},\"wave_seconds_median\":{:.1},\"first_contact_median\":{:.1},\"time_to_kill_median\":{:.1},\"enemy_lifetime_median\":{:.1},\"share_dead_under_5s\":{:.2},\"damage_taken_per_wave\":[{}],\"shield_lost_per_wave\":[{}],\"player_deaths\":{},\"timeouts\":{}}}",
        waves.len(),
        median(&lengths),
        median(&contacts),
        median(&ttks),
        median(&lives),
        quick,
        taken.join(","),
        shield.join(","),
        waves.iter().filter(|w| w.player_died).count(),
        waves.iter().filter(|w| w.timed_out).count()
    )
}

/// The heat settings of a build (P3.6): each part's budget and which part each mount (in `mount_specs` order) sits on.
pub fn heat_for(build: &pixbots_build::Build) -> Option<pixbots_sim::HeatSpec> {
    let chassis = pixbots_build::Chassis::standard();
    let flow = pixbots_build::simulate_build(build);
    let specs = pixbots_build::shots::mount_specs_with_slots(build, &chassis, &flow);
    if specs.is_empty() {
        return None;
    }
    let index = |slot: pixbots_build::BodySlot| build.parts.iter().position(|p| p.slot == slot).unwrap_or(0) as u8;
    Some(pixbots_sim::HeatSpec {
        part_of_mount: specs.iter().map(|(_, s)| index(*s)).collect(),
        budgets: build.parts.iter().map(pixbots_build::shots::heat_budget).collect(),
        k: pixbots_build::shots::shot_tuning().heat_k,
    })
}

/// The reference power a starter bot makes (damage per second of its mounts, body health): the 1.0 enemy power scaling is measured against.
pub fn starter_reference() -> Option<(f32, f32)> {
    let b = pixbots_build::load_build("config/builds/starter.json").ok()?;
    let chassis = pixbots_build::Chassis::standard();
    let flow = pixbots_build::simulate_build(&b);
    let dps: f32 = pixbots_build::shots::mount_specs(&b, &chassis, &flow).iter().map(|m| m.damage / m.interval.max(0.01)).sum();
    let ehp: f32 = pixbots_build::body_spec(&b, &chassis).cubes.iter().map(|c| c.hp).sum();
    Some((dps, ehp))
}

/// P2.3's difficulty factor: Easy 0.4, Medium 0.7, Hard 1.0, the top tier 1.3 (the spicy tiers sit between).
pub fn power_factor(d: Difficulty) -> f32 {
    match d {
        Difficulty::Easy => 0.4,
        Difficulty::Medium | Difficulty::SpicyMedium => 0.7,
        Difficulty::Hard | Difficulty::SpicyHard => 1.0,
        _ => 1.3,
    }
}

pub fn power_scaling(d: Difficulty) -> Option<pixbots_sim::PowerScaling> {
    let (ref_dps, ref_ehp) = starter_reference()?;
    Some(pixbots_sim::PowerScaling {
        factor: power_factor(d),
        ref_dps,
        ref_ehp,
        ceiling: std::env::var("PIXBOTS_POWER_CEILING").ok().and_then(|v| v.parse().ok()).unwrap_or(20.0),
    })
}

/// Fly `build` through `waves` waves with the AI at the controls. A wave that has not ended in `limit_s` seconds counts as timed out and the bench goes on.
pub fn run(
    seed: u64,
    build: &pixbots_build::Build,
    roster: &crate::enemies::Roster,
    waves: u32,
    difficulty: Difficulty,
    limit_s: f32,
    power: bool,
    heat: bool,
) -> Vec<WaveKpi> {
    run_with(seed, build, roster, waves, difficulty, limit_s, power, heat, None)
}

/// The benches' player (`--kpi-style`): 0 a brawler (the default), 1 a kiter, 2 a sniper. Bench-only state, set once from the command line.
pub static STYLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub const STYLES: [&str; 3] = ["brawler", "kiter", "sniper"];

/// The autopilot that plays the benches, in the chosen style: a brawler closes to 30 m; a kiter holds 150 m and strafes hard; a sniper holds
/// 250 m and barely moves.
pub fn autopilot() -> pixbots_sim::AiParams {
    let base = pixbots_sim::AiParams {
        preferred_range: 30.0,
        strafe: 0.4,
        aim_noise: 0.02,
        burst_on: 1000,
        burst_off: 0,
        lead: 0.0,
        chase_below: 0.0,
        mirror: 0.0,
        focus: 0.0,
        irregular: false,
        wariness: 0.5,
    };
    match STYLE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => pixbots_sim::AiParams { preferred_range: 150.0, strafe: 0.9, ..base },
        2 => pixbots_sim::AiParams { preferred_range: 250.0, strafe: 0.05, aim_noise: 0.01, ..base },
        _ => base,
    }
}

/// One run of the learning test: damage is the body lost plus the shield lost (each 0..1, so 0..2), seconds the time spent fighting.
#[derive(Clone, Debug, Default)]
pub struct LearnRun {
    pub wave1: f32,
    pub mean: f32,
    pub seconds: f32,
    pub waves: usize,
    pub lessons: Vec<String>,
}

fn damage(k: &WaveKpi) -> f32 {
    (1.0 - k.min_integrity) + (1.0 - k.min_shield)
}

fn learn_run(ws: &[WaveKpi], lessons: Vec<String>) -> LearnRun {
    LearnRun {
        wave1: ws.first().map_or(0.0, damage),
        mean: ws.iter().map(damage).sum::<f32>() / ws.len().max(1) as f32,
        seconds: ws.iter().map(|k| k.seconds).sum(),
        waves: ws.len(),
        lessons,
    }
}

/// The learning acceptance test (`docs/archive/EXEC_PLAN.md` L5): the same autopilot plays `runs` runs of `waves` waves against one director that learns
/// from every wave and hands its lessons and its wave plans to every wave, wave 1 of each new run too. Run n is played on seed n, and so is
/// a control run of that seed by a fresh director (one that has never met the player), so each run measures what remembering the player
/// across runs adds. Returns (control, learned) pairs.
/// The learning bench fields evolving genomes too (`--kpi-learn N --evolve`); off by default so its numbers stay comparable.
pub static EVOLVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn run_learning(build: &pixbots_build::Build, roster: &crate::enemies::Roster, runs: u32, waves: u32, difficulty: Difficulty) -> Vec<(LearnRun, LearnRun)> {
    let mut director = pixbots_director::Director::default();
    let mut out = Vec::new();
    for n in 0..runs as u64 {
        let seed = 7 + n;
        // the control is a director that has never met this player: it plans and learns within the run, as a fresh install would
        let mut fresh = pixbots_director::Director::default();
        let mut cfirst: Vec<String> = Vec::new();
        let control = learn_run(&run_with(seed, build, roster, waves, difficulty, 120.0, false, false, Some((&mut fresh, &mut cfirst))), cfirst);
        let mut first: Vec<String> = Vec::new();
        let ws = run_with(seed, build, roster, waves, difficulty, 120.0, false, false, Some((&mut director, &mut first)));
        let mut ranked = String::new();
        for l in director.profile.ranked() {
            let w = director.profile.worth.get(l.id).copied().unwrap_or_default();
            ranked += &format!(" {}({:.0}% sure, tried {:.1}, adds {:+.3})", l.id, l.confidence * 100.0, w.tries, w.mean());
        }
        let mut pool: Vec<String> = director
            .pool
            .entries
            .iter()
            .filter(|e| e.trials > 0)
            .map(|e| format!("{}/{}:{:.0}x{}", roster.roles.get(e.template as usize).copied().unwrap_or("?"), e.tactic, e.score, e.trials))
            .collect();
        pool.sort();
        if let Some(b) = director.genes.best() {
            eprintln!(
                "[learn]   genes: generation {}, best {} {} (fitness {:.0}, bearing {:.2}, range {:.2})",
                director.genes.generation,
                b.approach(),
                b.distance(),
                b.fitness,
                b.bearing,
                b.range
            );
        }
        eprintln!(
            "[learn]   after seed {seed}: knows{ranked}; usual {:?}; pool {}",
            director.profile.usual.map(|u| (u * 100.0).round() / 100.0),
            pool.join(" ")
        );
        out.push((control, learn_run(&ws, first)));
    }
    out
}

/// The mean of several runs (waves survived and seconds averaged too).
pub fn mean_run(rs: &[LearnRun]) -> (f32, f32, f32) {
    let n = rs.len().max(1) as f32;
    (rs.iter().map(|r| r.waves as f32).sum::<f32>() / n, rs.iter().map(|r| r.mean).sum::<f32>() / n, rs.iter().map(|r| r.seconds).sum::<f32>() / n)
}

/// Each counter on its own (`--kpi-counters`): every enemy of every wave gets just that tweak, the same autopilot plays, and each run can be
/// read against the first (no counter). Which counters actually trouble this player, before trusting the director to pick them.
pub fn run_counters(
    build: &pixbots_build::Build,
    roster: &crate::enemies::Roster,
    waves: u32,
    difficulty: Difficulty,
    seeds: u32,
) -> Vec<(&'static str, Vec<LearnRun>)> {
    use pixbots_director::Tweak;
    let counters: [(&str, Option<Tweak>); 10] = [
        ("none", None),
        ("range 55 (close in)", Some(Tweak::Range(55.0))),
        ("range 90 (arm's length)", Some(Tweak::Range(90.0))),
        ("lead 0.85", Some(Tweak::Lead(0.85))),
        ("lead 1.0", Some(Tweak::Lead(1.0))),
        ("chase below 0.5", Some(Tweak::Chase(0.5))),
        ("mirror 0.3", Some(Tweak::Mirror(0.3))),
        ("mirror 0.6", Some(Tweak::Mirror(0.6))),
        ("mirror 1.0", Some(Tweak::Mirror(1.0))),
        ("focus 70 m", Some(Tweak::Focus(70.0))),
    ];
    counters
        .iter()
        .map(|(name, tweak)| {
            let mut r = roster.clone();
            if let Some(tw) = tweak {
                let l = pixbots_director::Lesson { id: "forced", noticed: String::new(), answer: String::new(), confidence: 1.0, tweak: *tw };
                crate::enemies::apply_lessons(&mut r.templates, &[l]);
            }
            (*name, (0..seeds as u64).map(|n| learn_run(&run_with(7 + n, build, &r, waves, difficulty, 120.0, false, false, None), Vec::new())).collect())
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn run_with(
    seed: u64,
    build: &pixbots_build::Build,
    roster: &crate::enemies::Roster,
    waves: u32,
    difficulty: Difficulty,
    limit_s: f32,
    power: bool,
    heat: bool,
    mut learner: Option<(&mut pixbots_director::Director, &mut Vec<String>)>,
) -> Vec<WaveKpi> {
    let mut w = bench_world(seed, build, roster, difficulty, power, heat);
    w.set_autopilot(Some(autopilot()));
    run_waves(&mut w, roster, waves, difficulty, limit_s, seed, &mut learner)
}

/// The benches' world: `build` as player 0 against `roster`, with the game's own systems on (the KPI bench and the play session share it, so
/// what an agent plays is what the bench measures). No autopilot: the caller decides who flies.
pub fn bench_world(seed: u64, build: &pixbots_build::Build, roster: &crate::enemies::Roster, difficulty: Difficulty, power: bool, heat: bool) -> World {
    let chassis = pixbots_build::Chassis::standard();
    let mut w = World::new(seed, 1);
    w.enable_game_systems(pixbots_sim::GameSystems { zones: true, continuous: false });
    let smart = SMART_AI.load(std::sync::atomic::Ordering::Relaxed);
    w.set_ai_smart(smart);
    w.set_cover_enabled(smart);
    w.set_homing_lead(smart);
    w.set_difficulty(difficulty, 10_000.0);
    w.set_templates(roster.templates.clone());
    w.set_wave_curve(true);
    if power {
        w.set_power_scaling(power_scaling(difficulty));
    }
    let mass = pixbots_build::bot_mass(build, &chassis) as f32;
    let torso = build.part(pixbots_build::BodySlot::Torso);
    let cap = pixbots3d_core::torso_capacity(torso.map_or(1, |t| t.hexes.len()), torso.map_or(0, |t| t.rarity));
    let m = pixbots3d_core::mobility(mass, cap);
    w.set_mobility(0, pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn });
    let mz = pixbots_build::muzzles(build, &chassis);
    if !mz.is_empty() {
        w.set_muzzles(0, mz);
    }
    w.set_body(0, &pixbots_build::body_spec(build, &chassis));
    let flow = pixbots_build::simulate_build(build);
    w.set_shield(pixbots_build::shield::pool_share(build, &flow));
    w.set_mounts(0, pixbots_build::shots::mount_specs(build, &chassis, &flow));
    w.set_pilot_is_player(true);
    if heat {
        w.set_heat(heat_for(build));
    }
    w
}

#[allow(clippy::too_many_arguments)]
fn run_waves(
    w: &mut World,
    roster: &crate::enemies::Roster,
    waves: u32,
    difficulty: Difficulty,
    limit_s: f32,
    seed: u64,
    learner: &mut Option<(&mut pixbots_director::Director, &mut Vec<String>)>,
) -> Vec<WaveKpi> {
    let mut out = Vec::new();
    let mut seq = 0u32;
    let confirm = |w: &mut World, seq: &mut u32| {
        for b in [pixbots_sim::command::BTN_CONFIRM, 0] {
            *seq += 1;
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq: *seq, buttons: b, ..Default::default() }]);
        }
    };
    for _ in 0..waves {
        // the learning test: this wave's lessons go to the enemies before it starts
        if let Some((d, first)) = learner.as_mut() {
            let next = w.director().wave + 1;
            let lessons = d.profile.field(next, crate::enemies::lesson_tier(difficulty));
            if next == 1 {
                **first = lessons.iter().map(|l| l.id.to_string()).collect();
            }
            let mut t = roster.templates.clone();
            crate::enemies::apply_lessons(&mut t, &lessons);
            w.set_templates(t);
            // and the director composes the wave as the game's War Room does: which roles, how many, which tactic (the pool learns what hurt
            // this player); a role not unlocked yet is played by the gunner, as in the game
            let base_len = roster.base_len.min(roster.templates.len());
            let infos: Vec<pixbots_director::TemplateInfo> =
                roster.templates[..base_len].iter().map(|t| pixbots_director::TemplateInfo { boss: t.boss }).collect();
            let mut plan = d.next_wave(&pixbots_director::WaveContext {
                wave: next,
                base_count: difficulty.curve_in_wave(next),
                max_count: pixbots_sim::MAX_ENEMIES,
                templates: &infos,
                seed,
                exploit: pixbots_director::exploit_for(crate::enemies::lesson_tier(difficulty)),
                evolve: EVOLVE.load(std::sync::atomic::Ordering::Relaxed),
            });
            for sq in plan.squads.iter_mut() {
                if roster.roles.get(sq.template as usize).is_some_and(|r| !crate::enemies::unlocked(r, next)) {
                    sq.template = 1;
                }
            }
            if std::env::var("KPI_DEBUG").is_ok() {
                eprintln!(
                    "[kpi] plan wave {next}: {}",
                    plan.squads
                        .iter()
                        .map(|q| format!("{}x {} {}", q.count, roster.roles.get(q.template as usize).copied().unwrap_or("?"), q.tactic.name()))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            w.set_wave_plan(if plan.squads.is_empty() { None } else { Some(plan) });
        }
        // start the next wave
        confirm(w, &mut seq);
        let mut k = WaveKpi { wave: w.director().wave, min_integrity: 1.0, min_shield: 1.0, ..Default::default() };
        let start = w.snapshot().tick;
        let mut born: Vec<Option<u32>> = Vec::new();
        let mut lifetime: Vec<Option<u32>> = Vec::new();
        let limit = (limit_s * pixbots_sim::TICK_HZ as f32) as u32;
        let mut t = 0u32;
        let (mut dbg_hits, mut dbg_dealt) = ([0u32; 2], [0f32; 2]);
        loop {
            seq += 1;
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, ..Default::default() }]);
            t += 1;
            let snap = w.snapshot();
            if let Some(me) = snap.mechs.first() {
                k.min_integrity = k.min_integrity.min(me.integrity);
                if let Some((now, full)) = snap.game.shield.filter(|(_, f)| *f > 0) {
                    k.min_shield = k.min_shield.min(now as f32 / full as f32);
                }
                if me.dead {
                    k.player_died = true;
                }
            }
            for (i, m) in snap.mechs.iter().enumerate().skip(1).filter(|(_, m)| m.team == 1) {
                if born.len() <= i {
                    born.resize(i + 1, None);
                    lifetime.resize(i + 1, None);
                }
                born[i].get_or_insert(t);
                if m.dead && lifetime[i].is_none() {
                    lifetime[i] = Some(t);
                }
            }
            for h in &snap.hits {
                dbg_hits[(h.mech != 0) as usize] += 1;
            }
            for (b, hp, _) in &snap.dealt {
                dbg_dealt[(*b != 0) as usize] += hp;
            }
            if k.first_contact_s.is_none() && (!snap.shots.is_empty() || !snap.hits.is_empty() || !snap.dealt.is_empty()) {
                k.first_contact_s = Some(t as f32 / pixbots_sim::TICK_HZ as f32);
            }
            if std::env::var("KPI_DEBUG").is_ok() {
                if let Some(me) = snap.mechs.first() {
                    if me.integrity < k.min_integrity + 1e-6 && me.integrity < 0.999 && (k.min_integrity - me.integrity).abs() < 1e-6 {
                        let blasts: Vec<_> =
                            snap.blasts.iter().map(|b| (((b.pos[0] - me.pos[0]).hypot(b.pos[2] - me.pos[2])) as i32, b.radius as i32, b.kind as u8)).collect();
                        eprintln!(
                            "[kpi]   t={t} integrity {:.3} blasts(dist,r,kind) {:?} vents {} cat {:?} fields {} mortars {} zones {} hits {} statuses {}",
                            me.integrity,
                            blasts,
                            snap.vents.len(),
                            snap.cat.map(|c| c.phase),
                            snap.fields.len(),
                            snap.mortars.len(),
                            snap.zones.len(),
                            snap.hits.len(),
                            snap.statuses.first().is_some_and(|s| s.any())
                        );
                    }
                }
            }
            if std::env::var("KPI_DEBUG").is_ok() && t.is_multiple_of(60) {
                if let Some(st) = snap.statuses.first() {
                    eprintln!("[kpi]   status t={t}: {st:?} integrity {:.2}", snap.mechs[0].integrity);
                }
            }
            if std::env::var("KPI_DEBUG").is_ok() {
                for (who, style, hp) in &snap.taken {
                    if *hp > 50.0 {
                        eprintln!("[kpi]   took {hp:.0} from {who} style {style} at t={t}");
                    }
                }
            }
            if std::env::var("KPI_DEBUG").is_ok() && t == 2 {
                let kinds: Vec<(u16, f32)> = snap.mechs.iter().filter(|m| m.team == 1 && !m.dead).map(|m| (m.kind, m.scale)).collect();
                eprintln!("[kpi] wave {} starts: enemies (kind, scale) {:?}", w.director().wave, kinds);
            }
            if std::env::var("KPI_DEBUG").is_ok() && t.is_multiple_of(300) {
                eprintln!("[kpi]   last 5 s: hits on me {} ({:.0} hp), on them {} ({:.0} hp)", dbg_hits[0], dbg_dealt[0], dbg_hits[1], dbg_dealt[1]);
                for sh in snap.shots.iter().take(4) {
                    eprintln!("[kpi]   shot owner {} pos {:?} vel {:?} ttl {:.2}", sh.owner, sh.pos, sh.vel, sh.ttl);
                }
                dbg_hits = [0; 2];
                dbg_dealt = [0.0; 2];
                let e = snap.mechs.iter().skip(1).find(|m| m.team == 1 && !m.dead);
                eprintln!(
                    "[kpi] t={t} me={:?} integrity {:.2} enemy={:?} shots={}",
                    snap.mechs.first().map(|m| m.pos),
                    snap.mechs.first().map_or(0.0, |m| m.integrity),
                    e.map(|m| (m.pos, m.integrity)),
                    snap.shots.len()
                );
                let ei = snap.mechs.iter().position(|m| m.team == 1 && !m.dead);
                eprintln!("[kpi]   aim rays: me {:?} enemy {:?}", w.aim_debug(0), ei.map(|j| w.aim_debug(j)));
                eprintln!("[kpi]   minds: me {:?} enemy {:?}", w.mind_of(0), ei.map(|j| w.mind_of(j)));
                eprintln!("[kpi]   pitches that hit: me {:?} enemy {:?}", w.aim_scan(0), ei.map(|j| w.aim_scan(j)));
                eprintln!(
                    "[kpi]   blocked {:?} me pitch {:.2}/{:.2} range {:.0} y {:.1} | enemy pitch {:.2}/{:.2} range {:.0} y {:.1} shield {:?}",
                    ei.map(|j| w.sight_blocked(0, j)),
                    snap.mechs[0].aim_pitch,
                    snap.mechs[0].torso_pitch,
                    snap.mechs[0].aim_range,
                    snap.mechs[0].pos[1],
                    ei.map_or(0.0, |j| snap.mechs[j].aim_pitch),
                    ei.map_or(0.0, |j| snap.mechs[j].torso_pitch),
                    ei.map_or(0.0, |j| snap.mechs[j].aim_range),
                    ei.map_or(0.0, |j| snap.mechs[j].pos[1]),
                    snap.game.shield
                );
                if let (Some(me), Some(e)) = (snap.mechs.first(), e) {
                    let bearing = |a: &pixbots_sim::MechState, b: &pixbots_sim::MechState| (b.pos[0] - a.pos[0]).atan2(-(b.pos[2] - a.pos[2]));
                    eprintln!(
                        "[kpi]   me legs {:.2} torso {:.2} aim {:.2} to-enemy {:.2} vel {:?} | enemy legs {:.2} torso {:.2} aim {:.2} to-me {:.2} vel {:?}",
                        me.leg_yaw,
                        me.torso_yaw,
                        me.aim_yaw,
                        bearing(me, e),
                        me.vel,
                        e.leg_yaw,
                        e.torso_yaw,
                        e.aim_yaw,
                        bearing(e, me),
                        e.vel
                    );
                }
            }
            let over = snap.game.phase != pixbots_sim::Phase::Fighting && t > 5;
            if over || k.player_died || t >= limit {
                k.timed_out = t >= limit && !over;
                break;
            }
        }
        let _ = start;
        k.seconds = t as f32 / pixbots_sim::TICK_HZ as f32;
        k.time_to_kill_s = (k.seconds - k.first_contact_s.unwrap_or(0.0)).max(0.0);
        k.enemies = born.iter().flatten().count() as u32;
        k.lifetimes = born.iter().zip(&lifetime).filter_map(|(b, l)| b.map(|b| (l.unwrap_or(t) - b.min(t)) as f32 / pixbots_sim::TICK_HZ as f32)).collect();
        let dead = k.player_died;
        out.push(k);
        // a few ticks for the wave's telemetry to close, then the director learns from it
        if let Some((d, _)) = learner.as_mut() {
            for _ in 0..3 {
                seq += 1;
                w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            if let Some(tel) = w.take_telemetry() {
                d.end_wave(&tel);
            }
        }
        if dead {
            break; // the run is over: lives are not the bench's business
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user, 2026-11-27: "I got all my weapons blown off ... my limbs respawned but my weapons still weren't firing" (wave 3, medium,
    /// every system on). The player's starter bot, game systems on, both arms blown off (and the cubes its guns hang on): do the guns fire?
    /// Not reproduced here: the starter's guns hang on the torso and keep firing, heat or not. (This wave has no enemies, so it ends at once
    /// and the limbs do not regrow: regrowth is not what this checks.)
    fn guns_after_arms_regrow(heat: bool, shoulders: bool) -> (usize, (usize, usize), [f32; 6]) {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok();
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let chassis = pixbots_build::Chassis::standard();
        let mut w = World::new(7, 1);
        w.enable_game_systems(pixbots_sim::GameSystems { zones: false, continuous: false });
        w.set_body(0, &pixbots_build::body_spec(&b, &chassis));
        let mz = pixbots_build::muzzles(&b, &chassis);
        if !mz.is_empty() {
            w.set_muzzles(0, mz);
        }
        let flow = pixbots_build::simulate_build(&b);
        w.set_mounts(0, pixbots_build::shots::mount_specs(&b, &chassis, &flow));
        if heat {
            w.set_heat(heat_for(&b));
        }
        let mut seq = 0u32;
        for bt in [pixbots_sim::command::BTN_CONFIRM, 0] {
            seq += 1;
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, buttons: bt, ..Default::default() }]);
        }
        w.debug_break_region(0, 2);
        w.debug_break_region(0, 3);
        if shoulders {
            w.debug_break_mount_anchors(0);
        }
        // as long as the limbs used to take to come back (they no longer do)
        for _ in 0..pixbots_sim::game::LIMB_REBOOT_TICKS + 60 {
            seq += 1;
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        let regions = w.snapshot().mechs[0].regions;
        let mut shots = 0;
        for _ in 0..240 {
            seq += 1;
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, buttons: pixbots_sim::command::BTN_FIRE_1, ..Default::default() }]);
            shots += w.snapshot().fired.iter().filter(|f| f.owner == 0).count();
        }
        (shots, w.debug_mounts_attached(0), regions)
    }

    /// The user, 2026-11-29: wave 9, destroyed twice in a few seconds by the arch-enemy, then the guns would not fire although they looked
    /// intact (a repair kit did not help). PROBE_BUILD names the build to try (default: the starter).
    #[test]
    fn the_guns_fire_after_every_reboot() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok();
        let path = std::env::var("PROBE_BUILD").unwrap_or_else(|_| "config/builds/starter.json".into());
        let b = pixbots_build::load_build(&path).unwrap();
        let chassis = pixbots_build::Chassis::standard();
        let roster = crate::enemies::Roster::load_with(7, 0, true, 9, true);
        let mut w = World::new(11, 1);
        w.enable_game_systems(pixbots_sim::GameSystems { zones: true, continuous: true });
        w.set_difficulty(Difficulty::Easy, 1.0);
        w.set_templates(roster.templates.clone());
        w.set_wave_curve(true);
        w.set_lives_enabled(true);
        w.set_homing_lead(true);
        w.set_gentle_start(true);
        w.set_body(0, &pixbots_build::body_spec(&b, &chassis));
        let mz = pixbots_build::muzzles(&b, &chassis);
        if !mz.is_empty() {
            w.set_muzzles(0, mz);
        }
        let flow = pixbots_build::simulate_build(&b);
        w.set_shield(pixbots_build::shield::pool_share(&b, &flow));
        w.set_mounts(0, pixbots_build::shots::mount_specs(&b, &chassis, &flow));
        w.set_start_wave(9);
        if std::env::var("PROBE_HEAT").is_ok() {
            w.set_heat(heat_for(&b));
        }
        let mut seq = 0u32;
        let mut tick = |w: &mut World, buttons: u32| {
            seq += 1;
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
        };
        let shots = |w: &mut World, tick: &mut dyn FnMut(&mut World, u32)| {
            // 240 ticks of a living bot: one that is destroyed again under fire waits for its next reboot and goes on
            let (mut n, mut alive) = (0, 0);
            for _ in 0..240 * 20 {
                tick(w, pixbots_sim::command::BTN_FIRE_1);
                let sn = w.snapshot();
                n += sn.fired.iter().filter(|f| f.owner == 0).count();
                alive += !sn.mechs[0].dead as u32;
                if alive == 240 {
                    break;
                }
            }
            assert_eq!(alive, 240, "it lived long enough to count");
            n
        };
        for bt in [pixbots_sim::command::BTN_CONFIRM, 0] {
            tick(&mut w, bt);
        }
        let first = shots(&mut w, &mut tick);
        assert!(first > 0, "the guns fire to start with");
        // (PROBE_HEAT: hold fire for 40 s and print the shots every 4 s, heat on)
        if std::env::var("PROBE_HEAT").is_ok() {
            for k in 0..10 {
                let n = shots(&mut w, &mut tick);
                eprintln!("PROBE held fire {}-{} s: {n} shots, venting {:?}", k * 4, k * 4 + 4, w.snapshot().game.venting);
            }
        }
        // stand still and let them kill it, twice
        for life in 0..2 {
            let mut t = 0;
            while !w.snapshot().mechs[0].dead && t < 60 * 300 {
                tick(&mut w, 0);
                t += 1;
            }
            assert!(w.snapshot().mechs[0].dead, "it is destroyed to begin with");
            eprintln!("PROBE death {life} after {:.1} s, wave {}, phase {:?}", t as f32 / 60.0, w.director().wave, w.director().phase);
            for _ in 0..(pixbots_sim::game::REBOOT_TICKS + pixbots_sim::game::GRACE_TICKS + 30) {
                tick(&mut w, 0);
            }
            let sn = w.snapshot();
            eprintln!(
                "PROBE after reboot {life}: dead {}, regions {:?}, mounts attached {:?}, fire state {:?}, phase {:?}",
                sn.mechs[0].dead,
                sn.mechs[0].regions,
                w.debug_mounts_attached(0),
                w.fire_state(0),
                w.director().phase
            );
            let n = shots(&mut w, &mut tick);
            assert!(n * 2 >= first, "after reboot {life}: {n} shots against {first} at the start; {}", w.guns_report());
        }
    }

    #[test]
    fn the_starters_arms_stay_lost_and_its_guns_with_them() {
        // limbs no longer grow back mid-wave (2026-11-28, the user); a disarmed bot shoves instead (`World::melee`, tested in the sim)
        for heat in [false, true] {
            for shoulders in [false, true] {
                let (shots, attached, regions) = guns_after_arms_regrow(heat, shoulders);
                assert!(
                    shots == 0 && regions[2] == 0.0 && regions[3] == 0.0,
                    "heat {heat}, shoulders hit {shoulders}: {shots} shots; mounts attached {attached:?}, regions {regions:?}"
                );
            }
        }
    }

    #[test]
    fn the_summary_maths_on_a_toy_run() {
        let waves = vec![
            WaveKpi { wave: 1, enemies: 2, seconds: 20.0, min_integrity: 1.0, lifetimes: vec![3.0, 15.0], ..Default::default() },
            WaveKpi { wave: 2, enemies: 2, seconds: 60.0, min_integrity: 0.4, min_shield: 0.5, lifetimes: vec![4.0, 50.0], ..Default::default() },
            WaveKpi { wave: 3, enemies: 1, seconds: 40.0, min_integrity: 0.0, player_died: true, lifetimes: vec![40.0], ..Default::default() },
        ];
        let j = summary_json("toy", "medium", &waves);
        assert!(j.contains("\"wave_seconds_median\":40.0"), "{j}");
        assert!(j.contains("\"share_dead_under_5s\":0.40"), "{j}");
        assert!(j.contains("\"damage_taken_per_wave\":[0.00,0.60,1.00]"), "{j}");
        assert!(j.contains("\"shield_lost_per_wave\":[0.00,0.50,0.00]") || j.contains("\"shield_lost_per_wave\":[1.00,0.50,1.00]"), "{j}");
        assert!(j.contains("\"player_deaths\":1"), "{j}");
        assert_eq!(median(&[]), 0.0);
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    }

    #[test]
    fn a_short_bench_run_is_deterministic() {
        let Ok(b) = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")) else { return };
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok();
        let roster = crate::enemies::Roster::load(0, true, 1, true);
        if roster.templates.is_empty() {
            return;
        }
        let a = run(7, &b, &roster, 2, Difficulty::Medium, 40.0, false, false);
        let c = run(7, &b, &roster, 2, Difficulty::Medium, 40.0, false, false);
        assert_eq!(a, c, "the same bench twice");
        assert!(!a.is_empty() && a[0].seconds > 0.0 && a[0].enemies >= 1);
    }

    #[test]
    fn the_power_factors_and_the_starter_reference_are_sane() {
        assert!(power_factor(Difficulty::Easy) < power_factor(Difficulty::Medium) && power_factor(Difficulty::Medium) < power_factor(Difficulty::Hard));
        if let Some((dps, ehp)) = starter_reference() {
            assert!(dps > 50.0 && ehp > 100.0, "{dps} {ehp}");
        }
    }

    #[test]
    fn the_starter_never_vents_and_the_testbed_does() {
        let chassis = pixbots_build::Chassis::standard();
        for (name, vents) in [("starter", false), ("heartwood_testbed", true)] {
            let Ok(b) = pixbots_build::load_build(&format!("{}/../../config/builds/{name}.json", env!("CARGO_MANIFEST_DIR"))) else { return };
            let h = heat_for(&b).expect("it has guns");
            let flow = pixbots_build::simulate_build(&b);
            let specs = pixbots_build::shots::mount_specs_with_slots(&b, &chassis, &flow);
            // the worst part: its guns firing flat out for a second, in units of its budget
            let mut per_part = vec![0.0f32; h.budgets.len()];
            for (m, slot) in &specs {
                let p = b.parts.iter().position(|x| x.slot == *slot).unwrap();
                per_part[p] += m.damage / m.interval.max(0.01) / (h.k * h.budgets[p]);
            }
            let worst = per_part.iter().cloned().fold(0.0, f32::max);
            assert_eq!(worst > 1.0, vents, "{name}: heat per second against budget is {worst:.2}");
        }
    }
}

#[cfg(test)]
mod missile_tests {
    use pixbots_sim::{command, weapons, Mobility, PlayerCommand, WeaponKind, World, STANDARD_BOT_SCALE};

    /// The owner, 2026-12-31: "missile seeking broke - they are flying up and shooting above enemy heads"; "they should for the most part hit the
    /// enemy but some proportion should be close misses", more of them from lesser racks. The Hunter's own rack against real enemy bodies.
    #[test]
    fn seeking_missiles_mostly_hit_and_a_lesser_rack_misses_more() {
        let chassis = pixbots_build::Chassis::standard();
        let base = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let hunter = crate::newgame::starting_build(&base, 0);
        let specs = pixbots_build::shots::mount_specs(&hunter, &chassis, &pixbots_build::simulate_build(&hunter));
        let mut gun = *specs.iter().find(|m| m.seek).unwrap();
        assert!(gun.miss == weapons::SEEK_MISS[0], "a Common rack, and it seeks");
        // (a bursting shell is a blast, not a hit: a plain one is easier to count and flies the same way)
        (gun.kind, gun.interval, gun.damage) = (WeaponKind::Kinetic, 0.5, 1.0);
        let run = |rarity: usize, role: &str| {
            let mut w = World::new(3, 1);
            w.set_bot_scale(STANDARD_BOT_SCALE);
            w.set_terrain(Vec::new());
            w.set_homing_lead(true);
            w.set_body(0, &pixbots_build::body_spec(&hunter, &chassis));
            w.set_mounts(0, vec![weapons::MountSpec { miss: weapons::SEEK_MISS[rarity], ..gun }]);
            let foe = pixbots_build::body_spec(&pixbots_build::enemydesign::design_for(role, 1).unwrap(), &chassis);
            let id = w.add_bot(1, [70.0, 0.0, -130.0], 0.0, &foe, vec![], Mobility::default(), None, 1);
            let (mut fired, mut hits) = (0, 0);
            for seq in 1..=2100u32 {
                let buttons = if seq < 1800 { command::BTN_FIRE_1 } else { 0 };
                w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
                let sn = w.snapshot();
                fired += sn.fired.iter().filter(|f| f.owner == 0).count();
                hits += sn.hits.iter().filter(|h| h.mech as usize == id).count().min(1);
            }
            (fired, hits)
        };
        for role in ["scout", "brute"] {
            let ((n, common), (_, mythic)) = (run(0, role), run(4, role));
            assert!(common * 10 >= n * 7 && common < n, "{role}: most of a Common rack's missiles hit, not all: {common} of {n}");
            assert!(mythic > common && mythic * 10 >= n * 9, "{role}: a Mythic rack misses less: {mythic} of {n}, a Common one hit {common}");
        }
    }
}
