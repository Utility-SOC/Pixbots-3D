//! One frame of the game: input to commands, the sim's ticks, and everything that is drawn.

use crate::*;

impl App {
    /// Enter, or the test option `--wave` which starts wave 1 by itself.
    fn confirm_bits(&self) -> u32 {
        let auto = (self.args.foes.wave && self.link.last_snap.as_ref().map(|s| s.game.phase == pixbots_sim::Phase::Ready).unwrap_or(true))
            || (self.args.rules.auto_waves
                && self.link.last_snap.as_ref().map(|s| s.game.phase != pixbots_sim::Phase::Fighting).unwrap_or(true)
                && self.time.run_time > 1.0);
        if self.input.held.held(Action::Confirm) || auto || self.input.confirm_pulse.get() > 0 {
            pixbots_sim::command::BTN_CONFIRM
        } else {
            0
        }
    }

    /// Major Tom did something audible: play it and show the subtitle.
    /// The sounds of one sim tick: shots leaving muzzles (each element its own sound; enemies a little quieter and placed by distance), hits on
    /// bots (a cube breaking clangs), shots striking the table or terrain, blasts, deaths, pickups, and the charge meter filling. The mixer
    /// rate-limits and drops what would pile up (G's rules), so this can send everything.
    fn sounds_for(&mut self, snap: &pixbots_sim::Snapshot) {
        use pixbots_audio::sfx::Sfx;
        if !self.audio.available() {
            return;
        }
        let Some(me) = snap.mechs.first() else { return };
        // the listener is the bot (or the vehicle being driven), facing the way the camera looks
        let driven = match self.world.rts_pilot() {
            Some(pixbots_sim::RtsPilot::Vehicle(id)) => snap.vehicles.iter().find(|v| v.id == id).map(|v| v.pos),
            _ => None,
        };
        let ear = driven.unwrap_or(me.pos);
        let ahead = self.gl.as_ref().map(|g| g.scene.eye()).map(|e| [ear[0] - e.x, ear[2] - e.z]).filter(|a| a[0].hypot(a[1]) > 1.0).unwrap_or([0.0, -1.0]);
        let dist = |p: [f32; 3]| (p[0] - ear[0]).hypot(p[2] - ear[2]);
        // radians from dead ahead, positive to the listener's right
        let bearing = |p: [f32; 3]| {
            let d = [p[0] - ear[0], p[2] - ear[2]];
            (-d[0] * ahead[1] + d[1] * ahead[0]).atan2(d[0] * ahead[0] + d[1] * ahead[1])
        };
        for f in &snap.fired {
            let id = if f.kind == pixbots_sim::WeaponKind::Nuclear as u8 { Sfx::Boom } else { Sfx::for_element(f.elem) };
            if f.owner == 0 {
                self.audio.sfx(id, 0.0, None);
            } else {
                self.audio.sfx_from(id, -5.0, dist(f.pos), bearing(f.pos));
            }
        }
        // the wonky exhaust: a looping bot, yours or theirs, bangs as it backfires and spits sparks for as long as it stands open
        for f in &snap.backfires {
            let mine = f.owner == 0;
            if mine {
                self.audio.sfx(Sfx::BoomSmall, -12.0, None);
            } else {
                self.audio.sfx_from(Sfx::BoomSmall, -6.0, dist(f.pos), bearing(f.pos));
            }
        }
        for &i in &snap.coughing {
            let Some(bot) = snap.mechs.get(i as usize) else { continue };
            for k in 0..2 {
                let a = (snap.tick + k * 17 + i as u32) as f32 * 2.4;
                self.effects.sparks.push(effects::Spark {
                    pos: [bot.pos[0], bot.pos[1] + 16.0, bot.pos[2]],
                    vel: [a.cos() * 11.0, 16.0 + (k * 9) as f32, a.sin() * 11.0],
                    age: 0.0,
                });
            }
        }
        for h in &snap.hits {
            if h.mech != 0 && self.feel[0] {
                self.hud.hit_t = self.hud.hit_t.max(0.2);
            }
            let id = if h.destroyed.is_some() { Sfx::Clang } else { Sfx::MechHit };
            self.audio.sfx_from(id, if h.mech == 0 { 2.0 } else { 0.0 }, dist(h.pos), bearing(h.pos));
        }
        for p in &snap.impacts {
            self.audio.sfx_from(Sfx::Hit, 0.0, dist(*p), bearing(*p));
        }
        // a main battery: each gun booms, with the sub layer under it
        for &(from, _, age, _, _) in &snap.shells {
            if (0.0..1.0 / pixbots_sim::TICK_HZ as f32).contains(&age) {
                self.audio.sfx_from(Sfx::Boom, 3.0, dist(from) * 0.4, bearing(from));
                self.audio.sfx_from(Sfx::Sub, 3.0, dist(from) * 0.4, bearing(from));
            }
        }
        for b in &snap.blasts {
            let nuclear = b.kind == pixbots_sim::WeaponKind::Nuclear;
            let id = if nuclear || b.radius >= 20.0 { Sfx::Boom } else { Sfx::BoomSmall };
            self.audio.sfx_from(id, if nuclear { 4.0 } else { 0.0 }, dist(b.pos), bearing(b.pos));
            // a heavy blast near you: the sub layer under it, felt more than heard
            if (nuclear || b.radius >= 20.0) && dist(b.pos) < b.radius * 4.0 {
                self.audio.sfx_from(Sfx::Sub, if nuclear { 3.0 } else { 0.0 }, dist(b.pos), bearing(b.pos));
            }
        }
        // deaths: a bot that was alive last tick (a new wave resizes the list: start again without sounds)
        if self.told.snd_dead.len() != snap.mechs.len() {
            self.told.snd_dead = snap.mechs.iter().map(|m| m.dead).collect();
        } else {
            for (i, m) in snap.mechs.iter().enumerate() {
                if m.dead && !self.told.snd_dead[i] {
                    if i != 0 && m.team == 1 {
                        if self.feel[0] {
                            self.hud.hit_t = 0.45;
                            self.hud.hit_kill = true;
                        }
                        if self.feel[1] {
                            self.audio.sfx(Sfx::KillSting, 0.0, None); // a kill's own sound (the report, item 16)
                        }
                    }
                    if i == 0 {
                        self.audio.sfx(Sfx::DeathBoss, 0.0, None);
                    } else {
                        self.audio.sfx_from(Sfx::Death, 0.0, dist(m.pos), bearing(m.pos));
                    }
                }
                self.told.snd_dead[i] = m.dead;
            }
        }
        if !snap.picked.is_empty() {
            self.audio.sfx(Sfx::Pickup, 0.0, None);
        }
        for e in &snap.powers.events {
            match e {
                pixbots_sim::powerup::PowerEvent::Picked(_) => self.audio.sfx(Sfx::Pickup, 2.0, None),
                pixbots_sim::powerup::PowerEvent::Used(_) => self.audio.sfx(Sfx::Charge, 2.0, None),
                _ => {}
            }
        }
        // what cannot be seen is heard from where it is: the nearest cloaked bot or vehicle hums (the report, item 11: a cloak hides who,
        // never that someone is there), and only when there is none, the nearest enemy engine
        let nearest = |it: &mut dyn Iterator<Item = [f32; 3]>| it.map(|p| (dist(p), p)).min_by(|a, b| a.0.total_cmp(&b.0));
        let foes = || snap.mechs.iter().skip(1).filter(|m| !m.dead && m.team != me.team);
        let vehicles = || snap.vehicles.iter().filter(|v| v.alive && v.team != me.team);
        let hidden = nearest(&mut foes().filter(|m| m.stealth > 0.0).map(|m| m.pos).chain(vehicles().filter(|v| v.stealth).map(|v| v.pos)));
        if let Some((d, p)) = hidden.filter(|f| f.0 < 90.0) {
            self.audio.sfx_from(Sfx::CloakHum, -3.0, d, bearing(p));
        } else if let Some((d, p)) = nearest(&mut vehicles().filter(|v| !v.stealth).map(|v| v.pos)).filter(|f| f.0 < 120.0) {
            self.audio.sfx_from(Sfx::Engine, -6.0, d, bearing(p));
        }
        // the table's stings: a wave begins, a wave is cleared (not on the very first frame)
        let phase = snap.game.phase;
        if let Some(prev) = self.told.snd_phase.filter(|p| *p != phase) {
            match (prev, phase) {
                (_, pixbots_sim::Phase::Fighting) => self.audio.sfx(Sfx::WaveStart, 0.0, None),
                (pixbots_sim::Phase::Fighting, pixbots_sim::Phase::Cleared) => {
                    self.audio.sfx(Sfx::WaveClear, 0.0, None);
                    // clear level n at the act door (wave 25) to unlock n + 1 for the maker you started with
                    if self.args.rules.masochism > 0 && snap.game.wave == 25 {
                        if let (Some(d), Some((maker, _))) = (warroom::data_dir(), load_pick()) {
                            if masochism::record_clear(&d, maker, self.args.rules.masochism) {
                                self.hud.toasts.push((
                                    format!(
                                        "MASOCHISM {} CLEARED: LEVEL {} UNLOCKED",
                                        self.args.rules.masochism,
                                        (self.args.rules.masochism + 1).min(masochism::MAX_LEVEL)
                                    ),
                                    2,
                                    0.0,
                                ));
                            }
                        }
                    }
                }
                (_, pixbots_sim::Phase::GameOver) if self.args.run.daily => {
                    if let Some(d) = warroom::data_dir() {
                        let fresh = daily::record(&d, daily::today(), snap.game.wave, snap.game.score);
                        self.hud.toasts.push((
                            format!("DAILY: WAVE {}, {} POINTS{}", snap.game.wave, snap.game.score, if fresh { " (YOUR BEST TODAY)" } else { "" }),
                            2,
                            0.0,
                        ));
                    }
                }
                _ => {}
            }
        }
        self.told.snd_phase = Some(phase);
        let tell = snap.game.boss_tell.map(|t| t.0);
        if tell.is_some() && self.told.boss.is_none() {
            if let Some(m) = tell.and_then(pixbots_sim::boss::Move::from_index) {
                self.hud.toasts.push((format!("BOSS: {}", m.name()), 1, 0.0));
                self.audio.sfx(pixbots_audio::sfx::Sfx::Charge, 3.0, None);
            }
        }
        self.told.boss = tell;
        let jammed = snap.game.jammed > 20;
        if jammed && !self.told.jam {
            self.hud.toasts.push(("JAMMED: YOUR AIM IS FOULED".to_string(), 1, 0.0));
        }
        self.told.jam = jammed;
        let vent = snap.game.venting;
        if vent & !self.told.vent != 0 {
            self.hud.toasts.push(("OVERHEAT: GUNS VENTING".to_string(), 1, 0.0));
            self.audio.sfx(pixbots_audio::sfx::Sfx::Charge, 0.0, None);
        }
        self.told.vent = vent;
    }

    /// The music for the moment: the garage between waves, combat while fighting, keyed by the bot's main element (G: the element picks the key),
    /// the wave tier and the table's voice.
    /// Feed the session log: which screen the player is on, and what the sim just did.
    fn telemetry_frame(&mut self) {
        if self.telemetry.is_none() {
            return;
        }
        let screen = telemetry::current_screen(telemetry::ScreenFlags {
            cutscene: self.story.cutscene.is_some(),
            menu: self.menu.is_some(),
            newgame: self.newgame.is_some() && (self.newgame_open() || self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title)),
            warroom: self.warroom_open(),
            garage: self.in_garage(),
        });
        let Some(snap) = self.link.last_snap.as_ref() else { return };
        let frame = telemetry::Frame::from_snapshot(snap);
        let t = self.time.started.elapsed().as_secs_f32();
        if let Some(tr) = self.telemetry.as_mut() {
            tr.observe(t, screen, frame);
        }
    }

    fn music_frame(&mut self) {
        if !self.audio.available() {
            return;
        }
        let Some(sn) = self.link.last_snap.as_ref() else { return };
        let fighting = sn.game.phase == pixbots_sim::Phase::Fighting && !self.garage;
        let ctx = if fighting && sn.game.boss_alive {
            pixbots_audio::music::Ctx::Boss
        } else if fighting {
            pixbots_audio::music::Ctx::Combat
        } else {
            pixbots_audio::music::Ctx::Garage
        };
        let mut count = [0u32; 11];
        for m in self.world.mounts_of(0) {
            count[(m.elem as usize).min(10)] += 1;
        }
        let synergy = (0..10).max_by_key(|e| (count[*e], *e == 7)).filter(|e| count[*e] > 0).unwrap_or(7) as u8;
        let voice = pixbots_audio::music::Voice::for_terrain(self.args.table.terrain.id());
        self.audio.music(ctx, synergy, sn.game.wave.max(1), voice);
    }

    fn on_cat_event(&mut self, e: pixbots_sim::cat::CatEvent) {
        use pixbots_sim::cat::{CatEvent, PlayMove};
        println!(
            "[cat] {}",
            match e {
                CatEvent::Meow { protest: false, .. } => "meow",
                CatEvent::Meow { protest: true, .. } => "protest meow (hit)",
                CatEvent::Hiss { .. } => "hiss: too many hits, he turns hostile",
                CatEvent::Swat { .. } => "swat: bots thrown",
                CatEvent::Calmed { .. } => "calmed",
                CatEvent::Pounce { .. } => "pounce: he leaps",
                CatEvent::Slam { .. } => "slam: he lands on a bot",
                CatEvent::TailHit { .. } => "tail whip: a bot is swept and thrown",
                CatEvent::Thump { .. } => "thump",
                CatEvent::Swipe { .. } => "swipe",
                CatEvent::Petted => "petted",
                CatEvent::Play { act: PlayMove::Bat, .. } => "play: bats the wreck",
                CatEvent::Play { act: PlayMove::Grab, .. } => "play: grabs the wreck in his mouth",
                CatEvent::Play { act: PlayMove::Toss, .. } => "play: tosses the wreck",
                CatEvent::Play { act: PlayMove::Flip, .. } => "play: flops on his back",
                CatEvent::Play { act: PlayMove::Kick, .. } => "play: kicks the wreck",
            }
        );
        let sound = match e {
            CatEvent::Meow { protest: false, .. } => Some(audio::Sound::Meow),
            CatEvent::Meow { protest: true, .. } => Some(audio::Sound::Protest),
            CatEvent::Hiss { .. } => Some(audio::Sound::Hiss),
            CatEvent::Swat { .. } => Some(audio::Sound::Yowl),
            CatEvent::Pounce { .. } => Some(audio::Sound::Hiss),
            CatEvent::Slam { .. } => Some(audio::Sound::Yowl),
            CatEvent::Play { act: PlayMove::Bat, .. } => Some(audio::Sound::Protest),
            CatEvent::Play { act: PlayMove::Grab, .. } => Some(audio::Sound::Hiss),
            CatEvent::Play { act: PlayMove::Kick, .. } => Some(audio::Sound::Yowl),
            _ => None,
        };
        if let CatEvent::Play { act, .. } = e {
            let line = match act {
                PlayMove::Bat => "[MAJOR TOM BATS IT ACROSS THE TABLE]",
                PlayMove::Grab => "[MAJOR TOM SHAKES IT IN HIS TEETH]",
                PlayMove::Toss => "[MAJOR TOM TOSSES IT]",
                PlayMove::Flip => "[MAJOR TOM FLOPS ONTO HIS BACK]",
                PlayMove::Kick => "[MAJOR TOM KICKS IT. HARD.]",
            };
            if let Some(s) = sound {
                self.audio.play(s);
            }
            self.hud.subtitle = Some((line.to_string(), 0.0));
            return;
        }
        if let Some(s) = sound {
            self.audio.play(s);
            self.hud.subtitle = Some((s.subtitle().to_string(), 0.0));
        } else if matches!(e, CatEvent::TailHit { .. }) {
            self.hud.subtitle = Some(("[MAJOR TOM'S TAIL WHIPS IT AWAY]".to_string(), 0.0));
        } else if matches!(e, CatEvent::Calmed { .. }) {
            self.hud.subtitle = Some(("[MAJOR TOM HAS HAD ENOUGH AND LEAVES]".to_string(), 0.0));
        }
    }

    /// Between waves: learn from the wave that just ended and plan the next one. Runs on the frame path only when a wave has just finished,
    /// and costs well under a millisecond (it never runs inside the tick).
    fn learn_frame(&mut self, dt: f32) {
        if let Some(wr) = self.warroom.as_mut() {
            wr.tick(dt);
        }
        if let Some(mut tel) = self.world.take_telemetry() {
            // a graded variant counts as its role for what the War Room learns
            for e in tel.enemies.iter_mut() {
                if let Some(base) = self.foes.roster.base_of.get(e.template as usize) {
                    e.template = *base;
                }
            }
            // (a Training lesson teaches the player, not the War Room: it learns nothing from it)
            if let Some(wr) = self.warroom.as_mut().filter(|_| self.school.lesson.is_none()) {
                println!("{}", wr.after_wave(&tel));
                self.hud.toasts.push((wr.director.trainer_line(&tel).to_uppercase(), 2, 0.0));
            }
            self.plan_armed = false;
        }
        // graded enemies are planned here even with no War Room (--no-learn): the plan is what says which bot has which components
        let graded = self.wave_curve && !self.args.rules.mythic_enemies; // full Mythic enemies are not graded up from Common
        if self.cup.run.is_some() {
            return; // the next wave is planned when the tournament is over, not during it
        }
        if self.warroom.is_none() && !graded {
            return;
        }
        // the world is the source of truth (the client's snapshot can lag a frame behind the tick that ended the wave)
        let (phase, wave) = (self.world.director().phase, self.world.director().wave);
        if phase == pixbots_sim::Phase::Fighting {
            self.plan_armed = false;
            // the next wave is in a new stock band: route its roster now, on another thread, so the breather is not a freeze
            let next_band = pixbots_build::enemygen::band_of((wave + 1).max(self.args.foes.enemy_wave));
            if self.args.rules.packets && next_band != self.foes.enemy_band && self.foes.roster_job.as_ref().is_none_or(|(b, _)| *b != next_band) {
                let (bonus, w, graded) = (self.args.enemy_bonus(), (wave + 1).max(self.args.foes.enemy_wave), graded);
                self.foes.roster_job = Some((next_band, std::thread::spawn(move || enemies::Roster::load(bonus, true, w, graded))));
            }
        } else if !self.plan_armed {
            let next = if phase == pixbots_sim::Phase::GameOver { 1 } else { wave + 1 };
            let band = pixbots_build::enemygen::band_of(next.max(self.args.foes.enemy_wave)); // --enemy-wave is a floor, for looking at late enemies
            if self.args.rules.packets && band != self.foes.enemy_band {
                // a new band: the roster is routed again with this band's stock (between waves; it takes well under a second a bot)
                let t0 = std::time::Instant::now();
                let roster = match self.foes.roster_job.take() {
                    Some((b, job)) if b == band => {
                        job.join().unwrap_or_else(|_| enemies::Roster::load(self.args.enemy_bonus(), true, next.max(self.args.foes.enemy_wave), graded))
                    }
                    _ => enemies::Roster::load(self.args.enemy_bonus(), true, next.max(self.args.foes.enemy_wave), graded),
                };
                if !roster.templates.is_empty() {
                    println!("[enemy] wave {next}: roster rebuilt for stock band {band} in {} ms", t0.elapsed().as_millis());
                    self.world.set_templates(roster.templates.clone());
                    self.foes.roster = roster;
                    self.wear.mesh_cache.clear();
                    for v in self.views.iter_mut().filter(|v| v.kind != 0) {
                        v.dirty = true;
                    }
                }
                self.foes.enemy_band = band;
            }
            let base = if self.wave_curve {
                ((self.args.rules.difficulty.curve_in_wave(next) as f32 * masochism::level(self.args.rules.masochism).enemy_count).round() as usize)
                    .clamp(1, pixbots_sim::MAX_ENEMIES)
            } else if self.args.foes.count > 0 {
                self.args.foes.count
            } else {
                self.args.rules.difficulty.enemies_in_wave(next)
            };
            let base_len = self.foes.roster.base_len;
            let mut plan = match self.warroom.as_mut() {
                Some(wr) => wr.plan_for(
                    next,
                    base,
                    pixbots_sim::MAX_ENEMIES,
                    &self.foes.roster.templates[..base_len],
                    pixbots_director::exploit_for(enemies::lesson_tier(self.args.rules.difficulty)),
                ),
                None => fallback_plan(next, base, base_len),
            };
            // a role that is not unlocked yet (docs/ACT1.md: one new role every second wave from 12) is played by the gunner
            for sq in plan.squads.iter_mut() {
                if let Some(role) = self.foes.roster.roles.get(sq.template as usize) {
                    if !enemies::unlocked(role, next) {
                        sq.template = 1;
                    }
                }
            }
            println!(
                "[warroom] wave {next}: {}",
                plan.squads.iter().map(|s| format!("{}x type {} {}", s.count, s.template + 1, s.tactic.name().to_lowercase())).collect::<Vec<_>>().join(", ")
            );
            if self.warroom.is_some() && self.cup.run.is_none() {
                let tactics: Vec<pixbots_director::Tactic> = plan.squads.iter().map(|s| s.tactic).collect();
                let top = self.warroom.as_ref().and_then(|w| w.director.model.top_style());
                // a role sent because it has hurt you before is said first (the composition learning, out loud)
                let proven = self.warroom.as_ref().and_then(|wr| {
                    plan.squads
                        .iter()
                        .filter_map(|sq| wr.director.pool.get(sq.template, sq.tactic).map(|e| (sq.template, e.score, e.trials)))
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                });
                let said =
                    proven.and_then(|(t, score, trials)| self.foes.roster.roles.get(t as usize).and_then(|r| self.foes.chatter.proven_role(r, score, trials)));
                // a squad on a genome that has proven itself against you says so (the evolution, out loud; every other wave at most)
                let evolved = self.warroom.as_ref().filter(|_| next % 2 == 0).and_then(|wr| {
                    plan.squads
                        .iter()
                        .filter_map(|sq| sq.genome)
                        .filter_map(|g| wr.director.genes.genomes.get(g as usize))
                        .filter(|g| g.trials >= pixbots_director::genes::PROVEN && g.fitness >= 130.0)
                        .max_by(|a, b| a.fitness.total_cmp(&b.fitness))
                        .map(evolved_line)
                });
                if let Some(line) = said {
                    self.hud.subtitle = Some((line, -2.5));
                } else if let Some(line) = evolved {
                    self.hud.subtitle = Some((line, -2.5));
                } else if let Some(line) = self.foes.chatter.wave_start(next, &tactics, top) {
                    self.hud.subtitle = Some((line, -2.5)); // a radio line stays up four and a half seconds
                }
            }
            if graded && !plan.squads.is_empty() {
                // this wave's components: which bots carry upgraded parts, as templates of their own
                let t0 = std::time::Instant::now();
                let roster = self.foes.roster.with_variants(next, &mut plan);
                let variants = roster.templates.len() - roster.base_len;
                println!(
                    "[enemy] wave {next}: {variants} graded variant(s) of grade {} in {} ms",
                    pixbots_build::enemygen::upgrade_grade(next),
                    t0.elapsed().as_millis()
                );
                self.world.set_templates(roster.templates.clone());
                self.foes.roster = roster;
                self.wear.mesh_cache.clear();
                for v in self.views.iter_mut().filter(|v| v.kind != 0) {
                    v.dirty = true;
                }
            }
            if self.args.rules.bosses && next % BOSS_EVERY == 0 && self.cup.run.is_none() {
                self.add_boss(next, &mut plan);
            }
            // it comes on its wave, and again on a later one if it lived through it (the player extracted, or the wave ended another way)
            if self.foes.arch_enemy.as_ref().is_some_and(|n| n.due <= next && (n.on_table.is_none() || next > n.due)) && self.cup.run.is_none() {
                self.add_arch_enemy(next, &mut plan);
            }
            self.field_lessons(next);
            self.world.set_wave_plan(if plan.squads.is_empty() { None } else { Some(plan) });
            self.plan_armed = true;
        }
    }

    /// The AI learns the player (docs/archive/EXEC_PLAN.md L3, L4): the lessons the War Room has learned about how you fight go to this wave's enemies
    /// (one on the first waves, more later and on harder settings), as changes to how they fight, never to their stats. The first time a lesson
    /// is used in a run, a toast says what it noticed and what they will do.
    fn field_lessons(&mut self, wave: u32) {
        let Some(wr) = self.warroom.as_mut() else { return };
        if self.cup.run.is_some() {
            return;
        }
        let lessons = wr.director.profile.field(wave, enemies::lesson_tier(self.args.rules.difficulty));
        if lessons.is_empty() {
            return;
        }
        let mut templates = self.foes.roster.templates.clone();
        enemies::apply_lessons(&mut templates, &lessons);
        self.world.set_templates(templates);
        for l in &lessons {
            println!("[learn] wave {wave}: {} -> {} ({:.0}% sure)", l.noticed, l.answer, l.confidence * 100.0);
            if self.frank.lessons_told.insert(l.id) {
                self.hud.toasts.push((format!("THEY REMEMBER: {} - {}", l.noticed, l.answer), 2, 0.0));
            }
        }
    }

    /// A routing puzzle in play (P3.3): when the part is solved with legal tiles, say so once, with how many tiles it took against par.
    fn puzzle_frame(&mut self) {
        let Some((p, par, done)) = self.puzzle.as_ref() else { return };
        let Some(part) = self.session.as_ref().and_then(|s| s.editor.build.part(pixbots_build::BodySlot::Torso).cloned()) else { return };
        let v = p.judge(&part);
        let (solved, legal) = (v.solved, p.legal(&part).is_ok());
        if solved && legal && !*done {
            let msg = format!("SOLVED: {} TILE(S), PAR {par}{}", v.tiles_used, if v.tiles_used <= *par { " (PAR OR BETTER)" } else { "" });
            self.hud.toasts.push((msg, 2, 0.0));
            if let Some(pz) = self.puzzle.as_mut() {
                pz.2 = true;
            }
        } else if !solved && *done {
            if let Some(pz) = self.puzzle.as_mut() {
                pz.2 = false;
            }
        }
    }

    /// Training: count what the lesson asks for and check its goal; in a normal run, offer each new thing's lesson once (a toast).
    fn training_frame(&mut self) {
        let Some(snap) = self.link.last_snap.as_ref() else { return };
        let Some(me) = snap.mechs.first().copied() else { return };
        if self.school.lesson.is_none() {
            // first-time offers (never in the title, a tournament or a test of nothing)
            if !self.game_enabled || self.newgame_open() || self.cup.run.is_some() {
                return;
            }
            let mut topics: Vec<&str> = Vec::new();
            if snap.vehicles.iter().any(|v| v.active() && v.team != 0) {
                topics.push("vehicle");
            }
            if !snap.statuses.is_empty() {
                topics.push("status");
            }
            if self.draft.offer.is_some() {
                topics.push("draft");
            }
            if !snap.clouds.is_empty() {
                topics.push("smoke");
            }
            if !snap.picked.is_empty() {
                topics.push("loot");
            }
            // the Lance turns up: in the haul or on the bot (Grog's lesson)
            let lance = |t: &str| t == "Lance Mount";
            if self.world.haul().tiles.iter().any(|(t, _)| lance(&t.tile_type))
                || self.session.as_ref().is_some_and(|s| s.editor.build.parts.iter().any(|p| p.tiles.iter().any(|t| lance(&t.tile_type))))
            {
                topics.push("lance");
            }
            // a DIY kit arrives (waves 100, 200 and 250): say so once, with where to find it
            if let Some(cap) = pixbots_build::diy::kit_for(snap.game.wave) {
                if cap > self.studio.diy_announced {
                    self.studio.diy_announced = cap;
                    self.hud.toasts.push((format!("{} UNLOCKED: BUILD IT YOURSELF (GARAGE, BUILD TOOLS)", pixbots_build::diy::kit_name(cap)), 1, 0.0));
                }
            }
            let mut changed = false;
            for t in topics {
                if let Some(l) = self.school.course.lesson_for_topic(t) {
                    if !self.school.progress.done.contains(&l.id) && self.school.progress.offer(t) {
                        self.hud.toasts.push((format!("NEW: {}. TRAINING HAS A LESSON ON IT (TITLE MENU)", l.title), 1, 0.0));
                        changed = true;
                    }
                }
            }
            if changed {
                if let Some(d) = warroom::data_dir() {
                    self.school.progress.save(&d);
                }
            }
            return;
        }
        let fire = self.world.fire_state(0);
        let edits = self.session.as_ref().map_or(0, |s| s.editor.edits());
        // a quiet lesson (it asked for no enemies): stand them down and keep the wave open, so nothing interrupts it; the haul lesson
        // lays three tiles on the table ahead to walk over
        if snap.game.phase == pixbots_sim::Phase::Fighting && !self.args.foes.count_set && snap.game.enemies_left > 0 {
            self.world.quiet_lesson();
        }
        if self.school.lesson_base.is_none() && self.school.lesson.as_ref().is_some_and(|l| l.lesson.goal.kind == "pickup") {
            let (s, c) = me.torso_yaw.sin_cos();
            for (k, (kind, rarity)) in [("Amplifier", 1u8), ("Reflector", 2), ("Splitter", 1)].into_iter().enumerate() {
                let d = 25.0 + 15.0 * k as f32;
                self.world.place_pickup([me.pos[0] + s * d, 0.0, me.pos[2] - c * d], pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(kind, rarity)));
            }
        }
        let snap = self.link.last_snap.as_ref().unwrap();
        let base = self.school.lesson_base.get_or_insert_with(|| LessonBase {
            kills: snap.game.kills,
            fire,
            edits,
            last: me.pos,
            build: self.session.as_ref().map(|s| s.editor.build.clone()),
        });
        if base.build.is_none() {
            base.build = self.session.as_ref().map(|s| s.editor.build.clone()); // the garage opened after the lesson began
        }
        let mut sig = self.school.lesson.as_ref().map(|l| l.signals.clone()).unwrap_or_default();
        let step = (me.pos[0] - base.last[0]).hypot(me.pos[2] - base.last[2]);
        if step < 30.0 {
            sig.walked += step;
        }
        base.last = me.pos;
        let twist = (me.torso_yaw - me.leg_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        sig.twisted |= twist.abs() > 0.9;
        sig.height = sig.height.max(me.pos[1]);
        sig.kills = snap.game.kills.saturating_sub(base.kills);
        sig.group_changed |= fire.0 != base.fire.0;
        sig.mode_changed |= fire.1 != base.fire.1;
        sig.cleared |= snap.game.phase == pixbots_sim::Phase::Cleared;
        sig.edits = edits.saturating_sub(base.edits) as u32;
        if let (Some(b0), Some(s)) = (base.build.as_ref(), self.session.as_ref()) {
            let elem = |b: &pixbots_build::model::Build| -> Vec<(u8, i32, i32, Option<u8>)> {
                b.parts.iter().flat_map(|p| p.tiles.iter().map(move |t| (p.slot as u8, t.coord.q, t.coord.r, t.syn))).collect()
            };
            let before = elem(b0);
            sig.elements_changed =
                elem(&s.editor.build).iter().filter(|t| before.iter().any(|b| b.0 == t.0 && b.1 == t.1 && b.2 == t.2 && b.3 != t.3)).count() as u32;
        }
        sig.puzzle_solved |= self.puzzle.as_ref().is_some_and(|p| p.2);
        sig.status_seen |= !snap.statuses.is_empty();
        sig.weak_hits += snap.crits.len() as u32;
        sig.smoked |= !snap.clouds.is_empty();
        sig.picked_up += snap.picked.len() as u32;
        sig.drafted |= self.draft.taken;
        sig.warroom |= self.warroom.as_ref().is_some_and(|w| w.open);
        sig.lanced |= !snap.lances.is_empty();
        let Some(run) = self.school.lesson.as_mut() else { return };
        run.signals = sig;
        if run.check() {
            let id = run.lesson.id.clone();
            println!("[training] lesson {id} done");
            self.audio.sfx(pixbots_audio::sfx::Sfx::WaveClear, 0.0, None);
            if let Some(d) = warroom::data_dir() {
                if let Some((ch, reward)) = self.school.progress.finish(&self.school.course, &id) {
                    self.paint.money = self.paint.money.saturating_add(reward);
                    save_paint(&self.paint);
                    let name = self.school.course.chapters.iter().find(|c| c.n == ch).map_or(String::new(), |c| c.name.clone());
                    self.hud.toasts.push((format!("CHAPTER {ch} DONE: {name}. +{reward} PAINT MONEY"), 3, 0.0));
                }
                self.school.progress.save(&d);
            }
        }
    }

    /// The lesson panel: who teaches, what to do, how far along, and what to press once it is done.
    fn lesson_hud(&self) -> Option<hud::LessonHud> {
        let run = self.school.lesson.as_ref()?;
        let key = |name: &str| scenario::action_named(name).and_then(|a| self.input.bindings.key_for(a)).map(menu::key_name);
        let lines: Vec<String> =
            if run.done { vec![training::with_keys(&run.lesson.done, &key)] } else { run.lesson.say.iter().map(|l| training::with_keys(l, &key)).collect() };
        let last = self.school.course.next_after(&run.lesson.id).is_none();
        let goal = if self.story.training && !run.done {
            format!("{}   (I: I KNOW THIS — SKIP)", training::goal_line(&run.lesson.goal, &run.signals))
        } else {
            training::goal_line(&run.lesson.goal, &run.signals)
        };
        Some(hud::LessonHud {
            teacher: run.teacher.to_uppercase(),
            title: run.lesson.title.clone(),
            lines,
            goal,
            progress: training::progress(&run.lesson.goal, &run.signals),
            done: run.done.then(|| {
                if last {
                    "DONE.  ENTER: BACK TO TRAINING".to_string()
                } else {
                    "DONE.  ENTER: NEXT LESSON    ESC, QUIT: BACK TO TRAINING".to_string()
                }
            }),
        })
    }

    /// Fire held two seconds in a fight and nothing of ours went out: log why (the sim's view and the app's), once until a shot goes out,
    /// and say it on screen. A bug report that cannot be reproduced gets its evidence here (2026-11-29).
    fn guns_silent_frame(&mut self, dt: f32) {
        let Some(sn) = self.link.last_snap.as_ref() else { return };
        let fighting = sn.game.phase == pixbots_sim::Phase::Fighting && !sn.mechs.first().is_some_and(|m| m.dead);
        let held = self.input.held.held(Action::Fire1) || self.input.held.held(Action::Fire2);
        if sn.fired.iter().any(|f| f.owner == 0) || !fighting || !held || self.menu.is_some() {
            if sn.fired.iter().any(|f| f.owner == 0) {
                self.frank.silent_told = false;
            }
            self.frank.silent_for = 0.0;
            return;
        }
        self.frank.silent_for += dt.min(0.1);
        if self.frank.silent_for >= 2.0 && !self.frank.silent_told {
            self.frank.silent_told = true;
            let app = format!(
                "in garage {}, cutscene {}, photo {}, freecam {}, cursor {}, lesson {}",
                self.in_garage(),
                self.story.cutscene.is_some(),
                self.photo.is_some(),
                self.camera.freecam,
                self.input.cursor_mode,
                self.school.lesson.is_some()
            );
            let sim = self.world.guns_report();
            println!("[guns] fire held 2 s and nothing went out. sim: {sim}. app: {app}");
            let toast = self.world.guns_silent_hint().unwrap_or_else(|| "YOUR GUNS ARE NOT FIRING — PRESS TAB TO CHECK ENERGY ROUTING".to_string());
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.time.run_time, "silent_gun_toast", &format!("\"msg\":\"{}\"", telemetry::Tracker::esc_str(&toast)));
            }
            self.hud.toasts.push((toast, 1, 0.0));
        }
    }

    fn window_sky(&self) -> scenery::WindowSky {
        match &self.story.book {
            Some((d, _)) => {
                let l = d.window_at(self.story.wave.max(1));
                scenery::WindowSky { sky: l.sky, haze: l.haze, shutter: l.shutter, figure: l.figure, banner: l.banner }
            }
            None => scenery::WindowSky::DAY,
        }
    }

    fn sync_views(&mut self) {
        let Some(snap) = self.link.last_snap.clone() else { return };
        while self.views.len() < snap.mechs.len() {
            let m = &snap.mechs[self.views.len()];
            self.views.push(BotView { kind: m.kind, revision: m.revision, dead: HashSet::new(), gpu: None, dirty: true });
        }
        if self.views.len() > snap.mechs.len() {
            let extra: Vec<BotView> = self.views.drain(snap.mechs.len()..).collect();
            if let Some(g) = self.gl.as_ref() {
                for v in extra {
                    if let Some(old) = v.gpu {
                        g.scene.free_bot(&g.gl, old);
                    }
                }
            }
        }
        for (i, m) in snap.mechs.iter().enumerate() {
            let v = &mut self.views[i];
            if v.kind != m.kind || v.revision != m.revision {
                v.kind = m.kind;
                v.revision = m.revision;
                v.dead.clear();
                v.dirty = true;
            }
        }
        if self.wear.mode_dirty {
            self.wear.mode_dirty = false;
            for v in &mut self.views {
                v.dirty = true;
            }
        }
        let player_chassis = kitted(pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look), &self.wear.kit_pick).with_palette(self.livery());
        let Some(g) = self.gl.as_ref() else { return };
        for v in self.views.iter_mut().filter(|v| v.dirty) {
            // an enemy wears the body kit of its role (a real run), or the --enemy-kit if one was given
            let chassis = if v.kind == 0 {
                player_chassis.clone()
            } else if let Some((kit, paint)) = self.net.looks.get(&v.kind) {
                // another LAN player: their own kit and paint
                let c = kitted(pixbots_build::Chassis::standard(), kit);
                match paint {
                    Some(p) => c.with_palette(*p),
                    None => c,
                }
            } else if let Some(l) = self.foes.roster.look_of(v.kind as usize - 1) {
                // a named character: their own kit, its tier and their paint
                let p = pixbots_build::Palette { primary: l.scheme[0], secondary: l.scheme[1], accent: l.scheme[2] };
                kitted(pixbots_build::Chassis::standard(), &l.kit).with_palette(p)
            } else {
                let role = self.foes.roster.roles.get(v.kind as usize - 1).copied().unwrap_or("");
                kitted(
                    pixbots_build::Chassis::shaped(role_shape(role), pixbots_build::Look::Plain),
                    &enemy_kit_for(self.args.foes.enemy_kit.as_deref(), self.wave_curve, role),
                )
            };
            let build = if v.kind == 0 { self.build.as_ref() } else { self.foes.roster.builds.get(v.kind as usize - 1) };
            let Some(b) = build else {
                v.dirty = false;
                continue;
            };
            let mut meshes = if v.dead.is_empty() || self.wear.mesh_mode == pixbots_build::MeshMode::Slab {
                if v.kind != 0 {
                    self.wear
                        .mesh_cache
                        .entry((v.kind, self.wear.mesh_mode as u8))
                        .or_insert_with(|| pixbots_build::build_meshes(b, &chassis, self.wear.mesh_mode))
                        .clone()
                } else {
                    pixbots_build::build_meshes(b, &chassis, self.wear.mesh_mode)
                }
            } else {
                pixbots_build::build_meshes_masked(b, &chassis, &v.dead)
            };
            if v.kind == 0 {
                self.studio.sculpts.append_to_parts(&mut meshes);
            }
            if let Ok(mut new_bot) = g.scene.upload_bot(&g.gl, &meshes) {
                if v.kind == 0 {
                    // the player's bot rolls: its cubes and the flat plates they unroll into
                    let roll = pixbots_build::build_roll(b, &chassis);
                    let _ = g.scene.upload_roll(&g.gl, &mut new_bot, &roll);
                    self.flat.roll = Some(roll);
                }
                if let Some(old) = v.gpu.replace(new_bot) {
                    g.scene.free_bot(&g.gl, old);
                }
            }
            v.dirty = false;
        }
    }

    /// The controls nobody finds by themselves, one after each wave won, each shown once ever.
    fn control_tips(&mut self) {
        let Some(phase) = self.link.last_snap.as_ref().map(|s| s.game.phase) else { return };
        if self.frank.tip_phase.replace(phase) == Some(phase) || phase != pixbots_sim::Phase::Cleared || self.args.shots.shot.is_some() {
            return;
        }
        let Some(dir) = warroom::data_dir() else { return };
        let path = dir.join("tips.txt");
        let seen = std::fs::read_to_string(&path).unwrap_or_default();
        let key = |a: Action| self.input.bindings.key_for(a).map(menu::key_name);
        let next = CONTROL_TIPS.iter().filter(|t| !seen.lines().any(|l| l == t.0)).find_map(|t| match t.1 {
            None => Some((t.0, t.2.to_string())),
            Some(a) => key(a).map(|k| (t.0, format!("{k}: {}", t.2))),
        });
        let Some((id, text)) = next else { return };
        self.hud.toasts.push((text, 0, 0.0));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, format!("{seen}{id}\n"));
    }

    fn make_command(&mut self) -> PlayerCommand {
        self.link.seq += 1;
        if self.in_garage() {
            // Garage view: the bot stands still and the mouse orbits the camera.
            if self.input.confirm_pulse.get() > 0 {
                self.input.confirm_pulse.set(self.input.confirm_pulse.get() - 1);
            }
            // (the mouse in the garage is read every frame, in `garage_input`: the game is paused there and does not tick)
            return PlayerCommand { player: 0, seq: self.link.seq, buttons: self.confirm_bits(), ..Default::default() };
        }
        let h = self.input.held;
        if self.camera.freecam {
            // Mouse swings the camera; the torso keeps its heading. Movement keys still drive the bot.
            self.camera.yaw += self.input.mouse_dx * 0.005;
            self.camera.pitch = (self.camera.pitch - self.input.mouse_dy * 0.004).clamp(-0.2, 1.45);
            self.input.mouse_dx = 0.0;
            self.input.mouse_dy = 0.0;
        }
        let mut buttons = 0;
        if h.held(Action::Fire1) {
            buttons |= BTN_FIRE_1;
        }
        if h.held(Action::Fire2) || self.input.tap_alpha > 0 {
            buttons |= BTN_FIRE_2;
        }
        self.input.tap_alpha = self.input.tap_alpha.saturating_sub(1);
        if h.held(Action::GroupPrev) {
            buttons |= BTN_GROUP_PREV;
        }
        if h.held(Action::GroupNext) {
            buttons |= BTN_GROUP_NEXT;
        }
        if h.held(Action::FireMode) {
            buttons |= BTN_FIRE_MODE;
        }
        if h.held(Action::Jumpjet) {
            buttons |= BTN_JUMPJET;
        }
        if h.held(Action::Brake) {
            buttons |= BTN_BRAKE;
        }
        if h.held(Action::HealPulse) {
            buttons |= pixbots_sim::command::BTN_HEAL;
        }
        if h.held(Action::Cloak) {
            buttons |= pixbots_sim::command::BTN_CLOAK;
        }
        if h.held(Action::Smoke) {
            buttons |= pixbots_sim::command::BTN_SMOKE;
        }
        if h.held(Action::DroneOrders) {
            buttons |= pixbots_sim::command::BTN_ORDERS;
        }
        if h.held(Action::UsePower) {
            buttons |= pixbots_sim::command::BTN_POWER;
        }
        buttons |= std::mem::take(&mut self.input.shop_keys);
        if h.held(Action::NextPower) {
            buttons |= pixbots_sim::command::BTN_POWER_NEXT;
        }
        if self.input.cruise {
            buttons |= pixbots_sim::command::BTN_CRUISE;
        }
        buttons |= self.confirm_bits();
        let locked = self.input.torso_lock;
        if locked {
            buttons |= pixbots_sim::command::BTN_TORSO_LOCK;
        }
        let sens = self.input.sens * (1.0 - ZOOM_SENS_DROP * self.camera.zoom);
        let (mut torso, mut pitch) = (
            if self.camera.freecam || locked { 0 } else { mouse_to_torso(self.input.mouse_dx, sens) },
            if self.camera.freecam { 0 } else { mouse_to_torso(-self.input.mouse_dy, sens) },
        );
        if self.input.pending_pitch != 0 {
            pitch = pitch.saturating_add(self.input.pending_pitch);
            self.input.pending_pitch = 0;
        }
        if self.input.cursor_mode && !self.camera.freecam && !self.in_garage() {
            // Free cursor: the world ray under the cursor gives the aim. Yaw is sent as an offset from the torso heading, pitch absolute.
            if let (Some(g), Some(snap)) = (self.gl.as_ref(), self.link.last_snap.as_ref()) {
                let c = [g.size.0 as f32 * 0.5 + self.input.cursor[0], g.size.1 as f32 * 0.5 + self.input.cursor[1]];
                let d = g.scene.cursor_dir(c, g.size);
                if d != glam_zero() {
                    let torso_yaw = snap.mechs.first().map(|m| m.torso_yaw).unwrap_or(0.0);
                    let mut off = d.x.atan2(-d.z) - torso_yaw;
                    while off > std::f32::consts::PI {
                        off -= std::f32::consts::TAU;
                    }
                    while off < -std::f32::consts::PI {
                        off += std::f32::consts::TAU;
                    }
                    torso = (off * 1000.0).clamp(-3000.0, 3000.0) as i16;
                    pitch = (d.y.clamp(-1.0, 1.0).asin() * 1000.0) as i16;
                    buttons |= pixbots_sim::command::BTN_CURSOR;
                }
            }
        }
        // The camera's position relative to the bot (cm): aim rays start there, so the on-screen reticle and the shots agree.
        let eye = match (self.gl.as_ref(), self.link.last_snap.as_ref().and_then(|s| s.mechs.first())) {
            (Some(g), Some(m)) if !self.camera.freecam && !self.in_garage() => {
                let e = g.scene.eye();
                let cm = |v: f32| (v * 100.0).clamp(-32_000.0, 32_000.0) as i16;
                [cm(e.x - m.pos[0]), cm(e.y - m.pos[1]), cm(e.z - m.pos[2])]
            }
            _ => [0; 3],
        };
        self.input.mouse_dx = 0.0;
        self.input.mouse_dy = 0.0;
        PlayerCommand {
            player: 0,
            seq: self.link.seq,
            throttle: h.axis(Action::Back, Action::Forward),
            // Torso lock swaps the pairs: A/D turn the whole bot and Q/E strafe (tank layout).
            strafe: if locked { h.axis(Action::TurnLegsLeft, Action::TurnLegsRight) } else { h.axis(Action::StrafeLeft, Action::StrafeRight) },
            leg_turn: if locked { h.axis(Action::StrafeLeft, Action::StrafeRight) } else { h.axis(Action::TurnLegsLeft, Action::TurnLegsRight) },
            torso_turn: torso,
            torso_pitch: pitch,
            buttons,
            weapon: std::mem::take(&mut self.input.weapon_req),
            eye,
        }
    }

    pub(crate) fn finish(&mut self, el: &ActiveEventLoop) {
        let secs = self.time.started.elapsed().as_secs_f32();
        if let Some(t) = self.telemetry.as_mut() {
            t.session_end(secs);
        }
        let renderer = self.gl.as_ref().map(|g| g.renderer.clone()).unwrap_or_default();
        let json = self.time.stats.summary_json(&renderer, secs);
        println!("ROOM_SUMMARY {json}");
        if let Some(path) = &self.args.bench.report {
            if let Err(e) = std::fs::write(path, &json) {
                eprintln!("could not write report {path}: {e}");
            }
        }
        self.done = true;
        el.exit();
    }

    pub(crate) fn frame(&mut self, el: &ActiveEventLoop) {
        if self.needs_free_cursor() && self.input.captured {
            self.set_capture(false);
        }
        self.first_garage_welcome();
        self.scenario_frame();
        if let Some(keys) = self.args.screens.new_game_keys.take() {
            for tok in keys.split(',').map(str::trim) {
                use winit::keyboard::KeyCode;
                let code = match tok {
                    "enter" => KeyCode::Enter,
                    "esc" => KeyCode::Escape,
                    "up" => KeyCode::ArrowUp,
                    "down" => KeyCode::ArrowDown,
                    "tab" => KeyCode::Tab,
                    "skip" => {
                        self.story.cutscene = None;
                        if let Some(n) = self.newgame.as_mut() {
                            n.intro_done();
                        }
                        continue;
                    }
                    _ => continue,
                };
                if self.newgame_open() || self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title) {
                    let o = self.newgame.as_mut().map(|n| n.key(code)).unwrap_or(newgame::Outcome::Nothing);
                    self.newgame_outcome(el, o);
                }
            }
        }
        let now = Instant::now();
        let dt = now.duration_since(self.time.last);
        // footage: every frame is the same slice of game time, however long it took to draw (a slow renderer still makes smooth video)
        let dt = self.args.gfx.fixed_fps.map_or(dt, |f| std::time::Duration::from_secs_f64(1.0 / f as f64));
        self.time.clock += dt.as_secs_f32();
        self.time.last = now;
        self.time.stats.push_frame(dt.as_secs_f32() * 1000.0);
        self.effects.update(dt.as_secs_f32().min(0.1));
        // masochism's ON A BUDGET: the garage keeps the bot within the coming wave's point budget
        if masochism::level(self.args.rules.masochism).budget {
            let next = self.world.director().wave + 1;
            if let Some(s) = self.session.as_mut() {
                s.editor.budget = Some(pixbots_build::budget::budget(next));
            }
        }
        // The garage roll: plates roll up into the mech when the garage closes, and unroll when it opens (about 1.6 s).
        let (open, step) = (self.in_garage(), dt.as_secs_f32().min(0.1) / GARAGE_ROLL_SECONDS);
        self.flat.unroll = match self.args.shots.garage_u {
            Some(u) => u,
            None if self.flat.on => {
                if open {
                    1.0
                } else {
                    0.0
                }
            } // the flat screen needs no roll: it is up at once
            None if open => (self.flat.unroll + step).min(1.0),
            None => (self.flat.unroll - step).max(0.0),
        };
        // Frank: a tip when the situation changes (garage, wave cleared, death, losing the legs, the first nuke), and on request.
        self.time.run_time += dt.as_secs_f32().min(0.1);
        if let Some(n) = self.frank.note.as_mut() {
            n.1 += dt.as_secs_f32().min(0.1);
        }
        if self.frank.note.as_ref().is_some_and(|n| n.1 > FRANK_NOTE_SECONDS) {
            self.frank.note = None;
        }
        // each time a wave ends: queue its story beat and pay the paint money (whether or not Frank is talking)
        if let Some((phase, wave, auto)) = self.link.last_snap.as_ref().map(|sn| (sn.game.phase, sn.game.wave, sn.game.auto_next.is_some())) {
            if self.frank.phase != Some(phase) {
                if phase == pixbots_sim::Phase::Cleared {
                    // the draft: three tiles to choose from (an unpicked one waits for this breather instead of being replaced)
                    if self.args.rules.draft && self.game_enabled && self.cup.run.is_none() && self.draft.offer.is_none() && wave > 0 {
                        self.draft.offer = Some((wave, draft::offer(self.draft.salt, wave)));
                        if let Some(tr) = self.telemetry.as_mut() {
                            tr.log_event(self.time.run_time, "draft_offer", &format!("\"wave\":{wave}"));
                        }
                        self.world.set_wave_hold(true);
                    }
                    if let Some((data, state)) = self.story.book.as_mut() {
                        state.on_wave_cleared(data, wave);
                        self.story.wave = self.story.wave.max(wave);
                    }
                    // (a Training lesson's waves pay nothing: the lessons pay by chapter)
                    let (was_open, earned) = (self.paint.open, if self.school.lesson.is_none() { self.paint.on_wave_cleared(wave) } else { 0 });
                    save_paint(&self.paint);
                    println!(
                        "[paint] wave {} cleared: +{earned} money ({} in the wallet){}",
                        wave,
                        self.paint.money,
                        if self.paint.open && !was_open { ", the paint shop is open" } else { "" }
                    );
                    // the run is saved at every wave cleared (not during a tournament: its matches are not waves of the run)
                    if self.saves_runs() && self.cup.run.is_none() {
                        match self.save_run(true, Some(runsave::AUTO)) {
                            Ok(w) => println!("[save] autosaved: LOAD picks up at wave {w}"),
                            Err(e) => eprintln!("[save] could not save the run: {e}"),
                        }
                    }
                }
                self.frank.phase_tag = Some(match phase {
                    pixbots_sim::Phase::Ready => "first_garage",
                    pixbots_sim::Phase::Cleared if !auto => "garage_return",
                    pixbots_sim::Phase::GameOver => "after_death_core",
                    _ => "",
                });
                self.frank.phase = Some(phase);
            }
        }
        // continuous waves: the story beat that would have played as the garage was left plays in the breather instead (a note, or a short scene that
        // holds the next wave back until it is over or skipped with Esc)
        if let Some((wave, true)) =
            self.link.last_snap.as_ref().map(|s| (s.game.wave, s.game.phase == pixbots_sim::Phase::Cleared && s.game.auto_next.is_some()))
        {
            if self.story.gate_wave != wave && self.story.cutscene.is_none() {
                self.story.gate_wave = wave;
                self.story_gate();
            }
        }
        if let (Some(frank), Some(sn)) = (self.frank.tips.as_mut(), self.link.last_snap.as_ref()) {
            let mut tag: Option<&str> = self.frank.phase_tag.take().filter(|t| !t.is_empty());
            let m = &sn.mechs[0];
            if m.toppled && !self.frank.toppled {
                tag = Some("after_topple");
            }
            self.frank.toppled = m.toppled;
            if m.weapon == 3 && !self.frank.nuke_seen {
                self.frank.nuke_seen = true;
                tag = Some("first_nuke");
            }
            if let Some(tag) = tag {
                if let Some(line) = frank.say(tag, self.time.run_time) {
                    self.frank.note = Some((line.text, 0.0, line.topic));
                }
            }
        }
        self.control_tips();
        if let Some(z) = self.camera.drive_zoom.step(dt.as_secs_f32()) {
            save_zoom(z);
        }
        for t in self.hud.toasts.iter_mut() {
            t.2 += dt.as_secs_f32();
        }
        self.hud.toasts.retain(|t| t.2 < 4.5);
        // the table wall's scrolling ad boards come on in the later waves of the story
        // (a tournament always has them, led by its league and sponsor)
        let tour = self.cup.run.as_ref().map(|r| r.info.number);
        let table = self.world.table_family();
        // (the wave on the table counts too: a run started at a later wave has its boards before its first clear)
        let ad_wave = self.story.wave.max(self.link.last_snap.as_ref().map_or(0, |s| s.game.wave));
        if ad_wave != self.market.ticker_wave
            || self.market.ticker_wave == u32::MAX
            || tour != self.market.ticker_tournament
            || Some(table) != self.market.ticker_table
        {
            self.market.ticker_wave = ad_wave;
            self.market.ticker_tournament = tour;
            self.market.ticker_table = Some(table);
            let stages = pixbots_build::tables::stages();
            let table_ads = stages.look(table).and_then(|l| l.ads.clone()).unwrap_or_default();
            let mut lines = self.story.book.as_ref().and_then(|(d, _)| d.ticker_lines_with(ad_wave, &table_ads));
            if let Some(run) = &self.cup.run {
                // a tournament's boards are its sponsor's alone: the league, then the sponsor's name between each of its slogans
                lines = Some(sponsor_boards(&pixbots_tournament::schedule::league_name(&run.info), run.info.sponsor, stages.sponsor_ads(run.info.sponsor)));
            }
            let text = lines.map(|l| l.join("\n"));
            if let Some(g) = self.gl.as_ref() {
                g.scene.set_ticker(text);
            }
        }
        if let Some(g) = self.gl.as_ref() {
            let (tiles, parts) = self.link.last_snap.as_ref().map_or((0, 0), |s| s.haul);
            let mut debug = Vec::new();
            if self.debug.open {
                use pixbots_sim::loot::{RARITY_NAMES, TILE_TYPES};
                debug.push((format!("DEBUG LOOT   RARITY: {}", RARITY_NAMES[self.debug.sel.1 as usize].to_uppercase()), false));
                debug.push(("UP DOWN TILE   LEFT RIGHT RARITY".to_string(), false));
                debug.push(("INSERT GRANT TILE   BACKSPACE GRANT PART".to_string(), false));
                let maker = self.debug.part.0.map_or("ANY", |m| pixbots_build::partgen::MAKER_NAMES[m]).to_uppercase();
                let slot = self.debug.part.1.map_or("ANY", |s| pixbots_sim::loot::slot_name(DEBUG_SLOTS[s % DEBUG_SLOTS.len()])).to_uppercase();
                debug.push((format!("PAGE UP DOWN MAKER: {maker}   HOME END SLOT: {slot}"), false));
                let n = TILE_TYPES.len();
                for k in 0..9usize {
                    let i = (self.debug.sel.0 + n + k - 4) % n;
                    debug.push((TILE_TYPES[i].to_string(), k == 4));
                }
            }
            // the weapons list (top right): the active group and its mode, every group's own mode, then each weapon with the groups it is in;
            // the weapons of the active group are bright
            let groups: Vec<(String, bool)> = {
                let mounts = self.world.mounts_of(0);
                if mounts.is_empty() {
                    Vec::new()
                } else {
                    let (active, mode) = self.world.fire_state(0);
                    let modes = self.world.group_modes(0);
                    let counts = self.world.group_counts(0);
                    let key = |a: Action| self.input.bindings.key_for(a).map_or("-".to_string(), menu::key_name);
                    let mut v = vec![
                        (format!("GROUP {}  {}", active + 1, mode.name()), true),
                        (format!("{} {} GROUP   {} MODE", key(Action::GroupPrev), key(Action::GroupNext), key(Action::FireMode)), false),
                    ];
                    let used: Vec<String> =
                        (0..pixbots_sim::GROUP_COUNT).filter(|k| counts[*k] > 0).map(|k| format!("{} {}", k + 1, modes[k].name())).collect();
                    if used.len() > 1 {
                        v.push((used.join("  "), false));
                    }
                    for mt in mounts {
                        let gs: String =
                            (0..pixbots_sim::GROUP_COUNT).filter(|g| mt.groups >> g & 1 != 0).map(|g| (g + 1).to_string()).collect::<Vec<_>>().join(" ");
                        let elem = pixbots_build::flow::SYN_NAMES[mt.elem as usize % pixbots_build::flow::SYN_NAMES.len()].to_uppercase();
                        let how = if mt.seek {
                            " SEEKING".to_string()
                        } else if mt.pattern != pixbots_sim::FirePattern::Normal {
                            format!(" {}", mt.pattern.name())
                        } else {
                            String::new()
                        };
                        v.push((format!("{} {:.0}{}   G {}", elem, mt.damage * pixbots_sim::tune().player_shot, how, gs), mt.groups >> active & 1 != 0));
                    }
                    v
                }
            };
            g.scene.set_fire_groups(groups);
            self.hud.hit_t = (self.hud.hit_t - dt.as_secs_f32()).max(0.0);
            if self.hud.hit_t <= 0.0 {
                self.hud.hit_kill = false;
            }
            g.scene.set_hit_marker(if self.hud.hit_kill { (self.hud.hit_t / 0.45).min(1.0) } else { (self.hud.hit_t / 0.2).min(1.0) }, self.hud.hit_kill);
            self.juice.frame(dt.as_secs_f32().min(0.1));
            // the crate reveal: each card's sound as it turns over, one per rarity tier
            for r in std::mem::take(&mut self.juice.reveal_sounds) {
                self.audio.sfx(pixbots_audio::sfx::Sfx::reveal(r), 0.0, None);
            }
            g.scene.set_feel(renderer::FeelView {
                shake: self.juice.shake(),
                scorches: self.juice.scorches.clone(),
                numbers: self
                    .juice
                    .numbers
                    .iter()
                    .map(|d| {
                        let (rise, scale, alpha) = feel::Feel::number_look(d);
                        ([d.pos[0], d.pos[1] + 6.0 + rise, d.pos[2]], feel::short(d.amount), scale, alpha, d.kill)
                    })
                    .collect(),
                hurt: self.juice.hurt.iter().map(|(b, age)| (*b, 1.0 - age / feel::HURT_LIFE)).collect(),
                hurt_flash: self.juice.hurt_flash,
                low_pulse: self.juice.low_pulse(),
                tally: self.juice.tally.as_ref().map(|t| ("HOW IT WENT".to_string(), t.lines())),
                reveal: self.juice.tally.as_ref().map_or(Vec::new(), |t| t.shown_cards()),
                bob: self.juice.bob(),
                down: self
                    .link
                    .last_snap
                    .as_ref()
                    .filter(|s| s.mechs.first().is_some_and(|m| m.dead))
                    .map(|_| self.juice.hurt_report())
                    .filter(|r| !r.is_empty()),
                boss: self.juice.boss.as_ref().map(|b| {
                    let card = if b.age < 0.3 {
                        b.age / 0.3
                    } else if b.age < feel::BOSS_CARD_SECONDS - 0.5 {
                        1.0
                    } else {
                        ((feel::BOSS_CARD_SECONDS - b.age) / 0.5).max(0.0)
                    };
                    (b.name.to_string(), b.hp, b.chip, card)
                }),
            });
            let controls_card = {
                let fighting_w1 = self.link.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting && s.game.wave == 1);
                if fighting_w1 {
                    if self.input.held.held(Action::Forward)
                        || self.input.held.held(Action::Back)
                        || self.input.held.held(Action::StrafeLeft)
                        || self.input.held.held(Action::StrafeRight)
                    {
                        self.school.controls_used[0] = true;
                    }
                    if self.input.captured && (self.input.mouse_dx.abs() > 0.5 || self.input.mouse_dy.abs() > 0.5) {
                        self.school.controls_used[1] = true;
                    }
                    if self.input.held.held(Action::Fire1) || self.input.held.held(Action::Fire2) {
                        self.school.controls_used[2] = true;
                    }
                    if self.in_garage() {
                        self.school.controls_used[3] = true;
                    }
                }
                if fighting_w1 && !self.school.controls_card_hidden && !self.school.controls_used.iter().all(|&u| u) {
                    let k = |a| self.input.bindings.key_for(a).map(menu::key_name).unwrap_or_else(|| "?".to_string());
                    vec![
                        format!("MOVE: {}/{}  STRAFE: {}/{}", k(Action::Forward), k(Action::Back), k(Action::StrafeLeft), k(Action::StrafeRight)),
                        format!("TURN: {}/{}  AIM: MOUSE", k(Action::TurnLegsLeft), k(Action::TurnLegsRight)),
                        format!("FIRE: L-CLICK / {}  ZOOM: R-CLICK", k(Action::Fire1)),
                        format!("GARAGE: {}  JETS: {}", k(Action::ToggleGarage), k(Action::Jumpjet)),
                    ]
                } else {
                    Vec::new()
                }
            };
            g.scene.set_loot_ui(hud::LootHud {
                haul: if tiles + parts > 0 || self.game_enabled { Some((tiles, parts)) } else { None },
                toasts: self.hud.toasts.clone(),
                debug,
                lesson: self.lesson_hud(),
                draft: if self.draft_open() { self.draft.offer.as_ref().map(|d| draft::lines(&d.1)).unwrap_or_default() } else { Vec::new() },
                controls_card,
            });
            let alpha = self.frank.note.as_ref().map(|n| (((FRANK_NOTE_SECONDS - n.1) / 1.5).clamp(0.0, 1.0), n.0.clone()));
            g.scene.set_note(alpha.map(|(a, t)| (t, a)));
        }
        // A cutscene runs on its own clock; a click advances it, and it ends back in the garage.
        let click = std::mem::take(&mut self.story.cutscene_click);
        if let Some(cs) = self.story.cutscene.as_mut() {
            cs.update(dt.as_secs_f32().min(0.1), click);
            if cs.done {
                self.story.cutscene = None;
                if let Some(n) = self.newgame.as_mut() {
                    n.intro_done(); // Frank has had his say: on to the pick
                }
            }
        }
        // Smooth zoom toward the target (about 0.1 s).
        let target = if self.camera.zoom_held { 1.0 } else { 0.0 };
        self.camera.zoom += (target - self.camera.zoom) * (dt.as_secs_f32() * 14.0).min(1.0);
        self.time.stats.maybe_canary();

        // Fixed-step sim, driven through the local transport (same path a network host would use).
        // the garage open (Tab) stops the game: in the middle of a wave nothing shoots at you while you look at the build, and in the 5 s breather the countdown to
        // the next wave waits, so a wave never starts under an open garage
        let story_pause =
            self.link.last_snap.as_ref().is_some_and(|s| sim_paused(self.garage, self.story.cutscene.is_some(), s.game.phase, s.game.auto_next.is_some()));
        self.pad_frame();
        // any garage stops the game, the one between waves too (the user, 2026-11-27: "if the simulation could just pause while I'm in the garage"):
        // only a press of Start (Enter, or the garage's button) runs it, so that press reaches the table and the next wave begins
        let starting = self.input.held.held(Action::Confirm) || self.input.confirm_pulse.get() > 0;
        let garage_pause = self.in_garage() && self.cup.run.is_none() && !starting;
        if (self.menu.is_none() && !self.newgame_open() && !story_pause && !garage_pause && self.photo.is_none()) || self.link.last_snap.is_none() {
            self.time.acc += dt.as_secs_f64().min(0.25);
        } else {
            self.time.acc = 0.0; // the pause menu: the game stands still
        }
        // debug grants (F4 panel) land at once, paused or not: they used to wait for a sim tick, and the garage now stops the sim, so a tile or
        // part granted in the garage never arrived (2026-11-28)
        for d in std::mem::take(&mut self.debug.grants) {
            self.world.debug_grant(d);
        }
        let step = 1.0 / TICK_HZ as f64;
        if self.net.game_mode.is_none() && self.args.run.mode.is_some() && !self.args.lan.host && self.args.lan.connect.is_none() {
            if let Some(build) = self.build.clone() {
                let slug = self.args.run.mode.clone().unwrap_or_default();
                let seed = self.args.run.seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs()));
                match modes::ModePlay::new(&slug, build, seed) {
                    Some(m) => self.net.game_mode = Some(m),
                    None => {
                        self.hud.toasts.push((format!("THERE IS NO GAME MODE CALLED {}", slug.to_uppercase()), 3, 0.0));
                        self.args.run.mode = None;
                    }
                }
                self.foes.roster.builds.truncate(self.foes.roster.base_len);
                self.close_garage();
            }
        }
        // a LAN match: the server keeps time, so every tick that has arrived runs now (no pause, garage or hit-stop: the world is shared)
        self.lan_frame();
        let lan_you = self.net.lan.as_ref().and_then(|l| l.you);
        if lan_you.is_some() {
            self.time.acc = self.net.lan.as_ref().map_or(0, |l| l.waiting_ticks()) as f64 * step + step * 0.5;
        }
        while self.time.acc >= step {
            // hit-stop (feel.rs): the world holds still for a few frames after a kill; it runs on after, nothing is lost
            if self.juice.hitstop > 0 && lan_you.is_none() && self.net.game_mode.is_none() {
                self.juice.hitstop -= 1;
                self.time.acc -= step;
                continue;
            }
            let c = self.make_command();
            self.link.client.send_command(c);
            self.link.cmd_buf.clear();
            self.link.server.drain_commands(&mut self.link.cmd_buf);
            if self.autopilot {
                // the AI flies the player's bot (scripted footage): its commands must not be overridden by an idle keyboard's
                self.link.cmd_buf.retain(|c| c.player != 0 || c.buttons & pixbots_sim::command::BTN_CONFIRM != 0);
            }
            let t0 = Instant::now();
            // a LAN match runs its own world (lan.rs); the game's own stands still meanwhile
            let lan_snap =
                if lan_you.is_some() { self.net.lan.as_mut().and_then(|l| l.run_tick(c, &mut self.net.kinds, &mut self.foes.roster.builds)) } else { None };
            if lan_you.is_some() && lan_snap.is_none() {
                self.time.acc -= step;
                continue;
            }
            let lan_snap = match self.net.game_mode.as_mut() {
                Some(m) => {
                    let told = m.step(c, &mut self.foes.roster.builds);
                    self.hud.toasts.extend(told.toasts.into_iter().map(|t| (t, 2, 0.0)));
                    if let Some(g) = self.gl.as_ref() {
                        *g.scene.banner.borrow_mut() = told.banner;
                    }
                    Some(told.snap)
                }
                None => {
                    if let (Some(l), Some(g)) = (self.net.lan.as_ref(), self.gl.as_ref()) {
                        *g.scene.banner.borrow_mut() = l.banner();
                    }
                    lan_snap
                }
            };
            if lan_snap.is_none() {
                self.world.set_damage_cap(self.feel[menu::DAMAGE_CAP]);
                self.world.tick(&self.link.cmd_buf);
            }
            for e in self.world.cat_events().to_vec() {
                self.on_cat_event(e);
            }
            if let Some(r) = self.world.take_rescue() {
                // the safety net lifted a pinned player out: say so, and log what the bot and its surroundings were (so the cause can be found)
                println!("[stuck] held {:.0} s trying to move at ({:.0}, {:.0}); lifted to ({:.0}, {:.0}). toppled={} frozen={} legs={:.2}/{:.2} enemies within 20 m={} pillar within 12 m={}", pixbots_sim::world::STUCK_SECONDS, r.from[0], r.from[2], r.to[0], r.to[2], r.toppled, r.frozen, r.regions[4], r.regions[5], r.enemies_within_20, r.pillar_within_12);
                self.hud.toasts.push(("STUCK: LIFTED OUT".to_string(), 2, 0.0));
            }
            self.time.stats.push_tick(t0.elapsed().as_secs_f32() * 1000.0);
            if self.args.cat.now && !self.frank.cat_shown && self.world.mechs().len() > 1 {
                self.frank.cat_shown = true;
                let p = self.world.mechs()[0].pos;
                self.world.debug_cat_visit([p[0] + 60.0, p[2] - 80.0], self.args.cat.skip);
                if self.args.cat.angry {
                    self.world.debug_cat_hostile();
                }
                if let Some(secs) = self.args.cat.play {
                    self.world.debug_cat_play(1, secs);
                }
            }
            if self.args.bot.loot_demo && !self.shoot.topple_done && self.world.mechs().len() > 3 {
                // debug: destroy the wave at once to show the drops, and open the grant panel with a few items already granted
                self.world.debug_kill_enemies();
                self.debug.open = true;
                for (t, r) in [("Amplifier", 3u8), ("Splitter", 1), ("Shield Generator", 4)] {
                    self.world.debug_grant(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(t, r)));
                }
                self.shoot.topple_done = true;
            }
            if self.args.shots.topple && !self.shoot.topple_done && self.world.mechs().len() > 3 {
                // debug: cut the spine of every enemy once the wave has spawned
                for j in 1..self.world.mechs().len() {
                    self.world.debug_cut_spine(j);
                }
                self.shoot.topple_done = true;
            }
            let snap = lan_snap.unwrap_or_else(|| self.world.snapshot());
            for d in &snap.picked {
                match d {
                    pixbots_sim::LootDrop::Tile(t) if pixbots_sim::loot::is_plumbing(&t.tile_type) => {
                        self.hud.toasts.push((
                            format!("+{} SCRAP ({})", pixbots_sim::world::scrap_value(t.rarity), t.tile_type.to_uppercase()),
                            d.rarity(),
                            0.0,
                        ));
                    }
                    _ => self.hud.toasts.push((d.label(), d.rarity(), 0.0)),
                }
            }
            for e in &snap.powers.events {
                use pixbots_sim::powerup::PowerEvent as P;
                let (text, tier) = match e {
                    P::Picked(k) => (format!("POWER-UP: {}  ({})", k.name(), k.blurb().to_uppercase()), 3),
                    P::Used(k) => (format!("{}!", k.name()), 4),
                    P::Full(k) => (format!("POWER-UP SLOTS FULL: USE ONE (G) TO TAKE THE {}", k.name()), 1),
                    P::Expired(n) => (format!("{n} POWER-UP{} UNUSED: GONE WITH THE BLOCK", if *n == 1 { "" } else { "S" }), 1),
                };
                self.hud.toasts.push((text, tier, 0.0));
            }
            if self.hud.toasts.len() > 6 {
                let n = self.hud.toasts.len() - 6;
                self.hud.toasts.drain(..n);
            }
            if snap.cat.is_some() && !self.frank.cat_seen {
                self.hud.toasts.push(("MAJOR TOM IS ON THE TABLE".to_string(), 3, 0.0));
            }
            if let Some(c) = &snap.cat {
                if std::env::var("CATDBG").is_ok() && snap.tick % 30 == 0 {
                    println!("[cat] tick {} phase {:?} t {:.2}", snap.tick, c.phase, c.t);
                }
            }
            self.frank.cat_seen = snap.cat.is_some();
            if snap.cat_events.iter().any(|e| matches!(e, pixbots_sim::cat::CatEvent::Petted)) {
                self.hud.toasts.push(("MAJOR TOM APPROVES. LUCKY FIND.".to_string(), 3, 0.0));
            }
            self.effects.ingest(&snap);
            let bosses: Vec<bool> =
                snap.mechs.iter().map(|m| self.world.director().templates.get((m.kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss)).collect();
            self.juice.ingest(&snap, &bosses);
            self.sounds_for(&snap);
            for h in &snap.hits {
                if let (Some((_, cell)), Some(v)) = (h.destroyed, self.views.get_mut(h.mech as usize)) {
                    v.dead.insert(cell);
                    v.dirty = true;
                }
            }
            for d in &snap.detached {
                if let Some(v) = self.views.get_mut(d.mech as usize) {
                    v.dead.insert(d.cell); // cubes cut off from the core fall away: gone from the mesh, thrown as debris
                    v.dirty = true;
                }
            }
            self.link.server.send_snapshot(snap);
            self.time.acc -= step;
        }
        // Keep the newest snapshot: frames that run between sim ticks must still draw the scene.
        if let Some(n) = self.link.client.latest_snapshot() {
            self.link.last_snap = Some(n);
        }
        self.telemetry_frame();
        self.arch_enemy_frame();
        self.tournament_frame();
        self.puzzle_frame();
        self.training_frame();
        if let Some(g) = &self.gl {
            let px = [g.size.0 as f32 * 0.5 + self.flat.cursor[0], g.size.1 as f32 * 0.5 + self.flat.cursor[1]];
            if let Some(b) = self.studio.builder.as_mut() {
                b.pick(px, g.size);
                g.scene.set_builder(Some(b.frame()));
            }
            let (ctrl_down, shift_down) = (self.input.ctrl_down, self.input.shift_down);
            if let Some(sc) = self.studio.sculptor.as_mut() {
                if self.studio.dragging {
                    sc.stroke(self.input.mouse_px, g.size, ctrl_down, shift_down);
                } else {
                    sc.pick(self.input.mouse_px, g.size);
                }
                g.scene.set_sculpt(Some(sc.frame()));
            }
            g.scene.set_paint_bench(self.studio.paint_shop_open.then(|| self.paint_shop_lines()));
        }
        self.guns_silent_frame(dt.as_secs_f32());
        self.music_frame();

        let snap = self.link.last_snap.clone();

        self.learn_frame(dt.as_secs_f32());
        // the enemy radio is planned with the wave, while you are still in the garage: it keys up when the fight starts, not over the toolbar
        let fighting = snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting);
        let radio_waits = !fighting && self.hud.subtitle.as_ref().is_some_and(|(t, _)| t.starts_with("ENEMY RADIO"));
        if let Some((_, age)) = self.hud.subtitle.as_mut().filter(|_| !radio_waits) {
            *age += dt.as_secs_f32();
        }
        self.foes.chatter.frame(dt.as_secs_f32());
        if self.in_garage() && self.photo.is_none() {
            self.garage_input((dt.as_secs_f32() * 60.0).min(6.0));
        }
        if let Some(p) = self.photo.as_mut() {
            // only a captured mouse swings it (raw motion arrives even when the window is not in front); A D Q E work either way
            if self.input.captured {
                p.mouse(self.input.mouse_dx, self.input.mouse_dy);
            }
            p.frame(dt.as_secs_f32());
            self.input.mouse_dx = 0.0;
            self.input.mouse_dy = 0.0;
        }
        if self.args.rules.carrier_mode && self.world.rts_pilot().is_none() {
            let spd = self.command.zoom * 0.75 * dt.as_secs_f32();
            if self.command.pan_keys[0] {
                self.command.pan[1] -= spd;
            }
            if self.command.pan_keys[1] {
                self.command.pan[1] += spd;
            }
            if self.command.pan_keys[2] {
                self.command.pan[0] -= spd;
            }
            if self.command.pan_keys[3] {
                self.command.pan[0] += spd;
            }
            if let Some(size) =
                self.gl.as_ref().map(|g| g.size).filter(|_| self.input.cursor_inside && !self.in_garage() && self.menu.is_none() && !self.bay.setup_open)
            {
                let [x, y] = edge_scroll(self.input.mouse_px, size);
                self.command.pan = [self.command.pan[0] + x * spd, self.command.pan[1] + y * spd];
            }
            if let Some(half) = self.link.last_snap.as_ref().map(|s| s.extents) {
                self.command.pan = [self.command.pan[0].clamp(-half[0], half[0]), self.command.pan[1].clamp(-half[1], half[1])];
            }
        }
        if self.hud.subtitle.as_ref().is_some_and(|(_, a)| *a > 2.0) {
            self.hud.subtitle = None;
        }
        if let Some(g) = &self.gl {
            g.scene.set_packet_mode(self.args.rules.packets);
            g.scene.set_hint_keys(
                [Action::UsePower, Action::NextPower, Action::DroneOrders, Action::Cloak, Action::Smoke, Action::HealPulse]
                    .map(|a| self.input.bindings.key_for(a).map_or("-".to_string(), menu::key_name)),
            );
            let (theme, room) = self.look();
            g.scene.set_look(theme, room); // the table changes with the waves and for tournaments
            g.scene.set_shelves(self.shop_levels());
            g.scene.set_lineup(self.args.shots.lineup, self.args.shots.orbit);
            let hostile = self.link.last_snap.as_ref().and_then(|s| s.cat).is_some_and(|c| c.phase == pixbots_sim::cat::Phase::Hostile);
            g.scene.set_subtitle(match (&self.hud.subtitle, hostile) {
                _ if self.photo.is_some() => self.photo.as_ref().filter(|p| !p.want).map(|p| p.hint()),
                (Some(_), _) if radio_waits => None,
                (Some((t, _)), _) => Some(t.clone()),
                (None, true) => Some("MAJOR TOM IS NOT HAPPY".to_string()),
                _ => None,
            });
        }
        self.sync_views();
        self.garage_editor_frame(dt.as_secs_f32());
        self.sync_views();
        // The flat garage screen: laid out for this window and cursor, the hex under the cursor described.
        self.flat.layout = None;
        if let (true, Some(g), Some(s)) = (self.flat.on && self.editing(), self.gl.as_ref(), self.session.as_ref()) {
            // laid out where the HUD draws it: in the scaled-down HUD space (hud::logical_size), the cursor too
            let (lw, lh, _) = hud::logical_size(g.size.0 as f32, g.size.1 as f32);
            let size = (lw, lh);
            let cursor = self.garage_point();
            // the next wave's house rule is told here too (the banner is hidden on this screen)
            let told = snap
                .as_ref()
                .map(|sn| {
                    let mut parts: Vec<String> = Vec::new();
                    if sn.game.next_rule != pixbots_sim::TableRule::Plain {
                        parts.push(sn.game.next_rule.name().to_string());
                    }
                    if sn.game.next_extraction {
                        parts.push("EXTRACTION".to_string());
                    }
                    parts
                })
                .filter(|p| !p.is_empty())
                .map(|p| format!("  ({})", p.join(", ")));
            let start = match snap.as_ref().map(|sn| (sn.game.phase, sn.game.wave)) {
                Some((pixbots_sim::Phase::Fighting, _)) => "BACK TO THE FIGHT".to_string(),
                Some((pixbots_sim::Phase::Cleared, wv)) => format!("START WAVE {}{}", wv + 1, told.unwrap_or_default()),
                Some((pixbots_sim::Phase::GameOver, _)) => "RESTART".to_string(),
                // ready: the next wave (wave 1 on a new run, a later one on a loaded run or --start-wave)
                Some((pixbots_sim::Phase::Ready, wv)) => format!("START WAVE {}", wv + 1),
                _ => "START WAVE 1".to_string(),
            };
            let start = if self.bay.editing_slot.is_some() { "SAVE & BACK".to_string() } else { start };
            let weapon_list: Vec<(String, u8)> = Self::weapon_rows(s);
            let drag = match self.flat.drag {
                Some(FlatDrag::Row(_)) => s.selected(self.world.haul()).map(|t| t.tile_type.to_uppercase()),
                Some(FlatDrag::Hex(t)) => s.tile_at(t).map(|t| t.tile_type.to_uppercase()),
                Some(FlatDrag::Weapon(i)) => weapon_list.get(i).map(|w| w.0.clone()),
                Some(FlatDrag::Dial) => None,
                None => s.held_link.as_ref().map(|(_, _, t)| t.tile_type.to_uppercase()),
            };
            let mut parts_sell: Vec<Option<String>> = Vec::new();
            let parts = self.flat.parts.as_ref().map(|lib| {
                let fits: Vec<&PartChoice> = lib.iter().filter(|c| c.part.slot == s.tab).collect();
                let title = format!("PARTS FOR {}   WALLET {} MONEY", flat::slot_label(s.tab), self.paint.money);
                let rows: Vec<String> = fits.iter().take(11).map(|c| c.label.clone()).collect();
                let worn = s.editor.build.part(s.tab).cloned();
                // found parts sell by rarity; a bought shop part sells back for half what it cost (2026-11-28); never the one worn
                parts_sell = fits
                    .iter()
                    .take(11)
                    .map(|c| {
                        let wearing = worn.as_ref().is_some_and(|w| same_part(w, &c.part));
                        match (&c.found, &c.shop) {
                            (Some(d), _) => Some(if wearing { "WEARING IT".to_string() } else { format!("SELL {}", d.sell_value()) }),
                            (None, Some(b)) if b.owned || self.market.owned_shop.contains(b.id) => {
                                Some(if wearing { "WEARING IT".to_string() } else { format!("SELL BACK {}", b.cost / 2) })
                            }
                            _ => None,
                        }
                    })
                    .collect();
                let note = if fits.len() > 11 {
                    format!("{} MORE NOT SHOWN", fits.len() - 11)
                } else if fits.is_empty() {
                    "NO SAVED OR STOCK PART FITS THIS SLOT YET: SAVE A BUILD (S) TO ADD ITS PARTS".to_string()
                } else {
                    "THE OLD PART'S LOOSE TILES GO BACK TO THE HAUL".to_string()
                };
                (title, rows, note)
            });
            let groups = if self.flat.groups { Some(weapon_list.clone()) } else { None };
            let weapons = self.flat.weapons.map(|tab| {
                let dial = self.flat.dial.and_then(|t| {
                    let (idxs, title) = match t {
                        flat::DialTarget::Weapon(i) => (vec![i], weapon_list.get(i).map(|w| w.0.clone()).unwrap_or_default()),
                        flat::DialTarget::Group => (garage::group_members(s, tab), format!("GROUP {tab}")),
                    };
                    garage::dial_ui(s, &idxs, title)
                });
                flat::WeaponsUi { rows: Self::weapon_infos(s), tab, dial }
            });
            let ui = flat::Ui {
                popup: self.flat.popup,
                element_pick: self.flat.element_pick && self.flat.popup.is_some(),
                drag,
                codex: self.flat.codex,
                manual_page: self.flat.manual_page,
                parts,
                parts_sell,
                groups,
                weapons,
                drawer: self.flat.drawer,
                locked_below: (!self.feel[menu::ALL_BUTTONS] && self.school.lesson.is_none()).then(|| self.world.director().wave),
            };
            self.flat.layout = Some(flat::build(s, self.world.haul(), size, cursor, &start, &ui));
        }
        if self.flat.drag == Some(FlatDrag::Dial) {
            self.dial_apply(Some(true)); // the heading follows the cursor while the button is held
        }
        // Garage inspector: with the plates laid flat, whatever the crosshair is over is raised and described.
        self.flat.roll_pick = None;
        if let (Some(g), Some(roll), Some(sn)) = (self.gl.as_ref(), self.flat.roll.as_ref(), snap.as_ref()) {
            let mut text = None;
            if self.flat.unroll >= 0.98 && self.story.cutscene.is_none() && !self.flat.on {
                let (eye, dir) =
                    (g.scene.eye(), g.scene.cursor_dir([g.size.0 as f32 * 0.5 + self.flat.cursor[0], g.size.1 as f32 * 0.5 + self.flat.cursor[1]], g.size));
                let p = sn.mechs[0].pos;
                self.flat.roll_pick = pixbots_build::pick_plate(roll, [eye.x - p[0], eye.y, eye.z - p[2]], [dir.x, dir.y, dir.z]);
                if let Some(info) = self.flat.roll_pick.and_then(|i| roll.cells[i].info.as_ref()) {
                    text = self.session.as_ref().and_then(|s| s.describe((info.slot, info.hex), self.world.haul())).or_else(|| Some(plate_text(info)));
                }
            }
            let flat = self.flat.unroll >= 0.98 && self.story.cutscene.is_none();
            if self.flat.on && flat {
                if let (Some(Some(flat::Hit::Hex(t))), Some(s)) = (self.flat.layout.as_ref().map(|l| l.at(self.garage_point())), self.session.as_ref()) {
                    text = s.describe(t, self.world.haul());
                }
            }
            g.scene.set_flat(self.flat.layout.as_ref().map(|l| l.flat.clone()));
            g.scene.set_run_label(self.hud.run_label.clone());
            let mut mv = self.menu.as_ref().map(|m| m.view(&self.input.bindings, self.input.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
            match mv.as_mut() {
                Some(v) => self.menu_anim.stamp(v, dt.as_secs_f32()),
                None => self.menu_anim.reset(),
            }
            g.scene.set_menu(mv);
            let names = self.enemy_names();
            g.scene.set_warroom(self.warroom.as_ref().filter(|w| w.open && flat).map(|w| w.hud(&names)));
            match self.session.as_ref() {
                Some(s) if flat => g.scene.set_garage_editor(s.tints(roll), Some(s.panel(self.world.haul()))),
                _ => g.scene.set_garage_editor(Vec::new(), None),
            }
            g.scene.set_inspector(
                text,
                if self.flat.unroll >= 0.98 && self.story.cutscene.is_none() {
                    Some([g.size.0 as f32 * 0.5 + self.flat.cursor[0], g.size.1 as f32 * 0.5 + self.flat.cursor[1]])
                } else {
                    None
                },
            );
        }
        let carrier_bar = self.carrier_ui_active().then(|| self.carrier_bar_view());
        if let Some(g) = &self.gl {
            let (x, z) = match &snap {
                Some(sn) => {
                    if let Some(cs) = &self.story.cutscene {
                        g.scene.set_cutscene(Some(cutscene_frame(cs, self.window_sky())));
                    }
                    let title = self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title) && self.menu.is_none();
                    if !title {
                        g.scene.set_night([0.0, 0.0], 1.0, 0.0);
                    }
                    g.scene.set_photo(self.photo.is_some() || !self.hud.on); // a clean screen: photo mode, or the HUD switched off (H)
                    if let Some(p) = &self.photo {
                        g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.gfx.samples } else { 1 });
                        g.scene.set_post(self.args.gfx.post && self.feel[4], p.tilt_strength(), self.args.gfx.bloom);
                    }
                    let view = if self.story.cutscene.is_some() {
                        View::Cutscene
                    } else if let Some(p) = &self.photo {
                        View::Free { yaw: p.yaw, pitch: p.pitch, dist: p.dist, focus: None }
                    } else if title {
                        // the title screen: a low camera swaying slowly round the bot's front three-quarter view, with the bot held in the right
                        // third so the menu has the left of the screen
                        let t = self.time.clock;
                        let m0 = sn.mechs[0];
                        let yaw = m0.leg_yaw + 0.55 + 0.45 * (t * 0.11).sin();
                        let (right, dist) = ([yaw.cos(), yaw.sin()], 19.0);
                        let side = 6.0;
                        g.scene.set_night([m0.pos[0], m0.pos[2]], 45.0, 1.0);
                        View::Free { yaw, pitch: 0.06, dist, focus: Some([m0.pos[0] - right[0] * side, m0.pos[1], m0.pos[2] - right[1] * side]) }
                    } else if self.in_garage() || self.flat.unroll > 0.001 {
                        View::Garage {
                            orbit: self.camera.orbit,
                            unroll: if self.flat.on { 0.0 } else { self.flat.unroll },
                            fit: self.views.first().and_then(|v| v.gpu.as_ref()).map_or(0.0, Renderer::roll_radius),
                            flat: self.flat.on,
                        }
                    } else if let Some(c) = sn.cat.filter(|c| c.toy > 0) {
                        // a murder scene: the camera swings round Major Tom and his toy (and gives the view back when he is bored)
                        let mid = [(c.pos[0] + c.toy_p[0]) * 0.5, 0.0, (c.pos[1] + c.toy_p[2]) * 0.5];
                        View::Free { yaw: 0.6 + sn.tick as f32 * 0.011, pitch: 0.38, dist: 115.0, focus: Some(mid) }
                    } else if self.args.rules.carrier_mode
                        || self
                            .net
                            .lan
                            .as_ref()
                            .is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier))
                    {
                        match self.world.rts_pilot() {
                            Some(pixbots_sim::RtsPilot::Vehicle(vid)) => {
                                if self.is_piloting_carrier() {
                                    g.scene.set_rts_selected(&self.command.selected);
                                }
                                let focus = sn.vehicles.iter().find(|v| v.id == vid).map(|v| v.pos).unwrap_or(sn.mechs[0].pos);
                                // a battleship is seen from further off and higher, so the fall of shot is in view
                                let big = sn.vehicles.iter().any(|v| v.id == vid && v.kind == pixbots_sim::vehicle::VehicleKind::Battleship);
                                let (pitch, dist) = if big {
                                    ((-sn.mechs[0].aim_pitch * 0.4 + 0.42).clamp(0.2, 0.8), 140.0)
                                } else {
                                    ((-sn.mechs[0].aim_pitch + 0.25).clamp(-0.2, 1.35), 50.0)
                                };
                                View::Free { yaw: sn.mechs[0].aim_yaw, pitch, dist, focus: Some(focus) }
                            }
                            Some(pixbots_sim::RtsPilot::Mech(idx)) => {
                                let focus = sn.mechs.get(idx).map(|b| b.pos).unwrap_or(sn.mechs[0].pos);
                                View::Free {
                                    yaw: sn.mechs[0].aim_yaw,
                                    pitch: (-sn.mechs[0].aim_pitch + 0.25).clamp(-0.2, 1.35),
                                    dist: 45.0,
                                    focus: Some(focus),
                                }
                            }
                            None => {
                                g.scene.set_rts_selected(&self.command.selected);
                                View::Strategic { pan: self.command.pan, zoom: self.command.zoom }
                            }
                        }
                    } else if self.camera.freecam {
                        View::Free {
                            yaw: self.camera.yaw,
                            pitch: self.camera.pitch,
                            dist: self.camera.dist,
                            focus: if self.args.shots.look_enemy { sn.mechs.get(1).map(|m| m.pos) } else { None },
                        }
                    } else {
                        View::Drive { cam: self.camera.mode, zoom: self.camera.drive_zoom.now }
                    };
                    if self.args.shots.shot.is_some() {
                        if self.shoot.fbo.is_none() || self.shoot.fbo_size != g.size {
                            // Offscreen target so screenshots do not depend on the window being visible or uncovered.
                            unsafe {
                                let (w, h) = (g.size.0 as i32, g.size.1 as i32);
                                let tex = g.gl.create_texture().ok();
                                g.gl.bind_texture(glow::TEXTURE_2D, tex);
                                g.gl.tex_image_2d(
                                    glow::TEXTURE_2D,
                                    0,
                                    glow::RGBA8 as i32,
                                    w,
                                    h,
                                    0,
                                    glow::RGBA,
                                    glow::UNSIGNED_BYTE,
                                    glow::PixelUnpackData::Slice(None),
                                );
                                g.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
                                let depth = g.gl.create_renderbuffer().ok();
                                g.gl.bind_renderbuffer(glow::RENDERBUFFER, depth);
                                g.gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
                                let fbo = g.gl.create_framebuffer().ok();
                                g.gl.bind_framebuffer(glow::FRAMEBUFFER, fbo);
                                g.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, tex, 0);
                                g.gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, depth);
                                self.shoot.fbo = fbo;
                                self.shoot.fbo_size = g.size;
                            }
                        }
                        unsafe { g.gl.bind_framebuffer(glow::FRAMEBUFFER, self.shoot.fbo) };
                    }
                    // in the carrier game your own bot only marks where the camera is (on the carrier, or inside what you pilot): never drawn
                    let carrier_view = self.args.rules.carrier_mode
                        || self
                            .net
                            .lan
                            .as_ref()
                            .is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier));
                    let mut bots: Vec<BotDraw> = sn
                        .mechs
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !(*i == 0 && (self.args.shots.lineup.is_some() || carrier_view)))
                        .filter_map(|(i, m)| {
                            self.views.get(i).and_then(|v| {
                                v.gpu.as_ref().map(|gpu| BotDraw {
                                    gpu,
                                    pos: m.pos,
                                    torso_yaw: m.torso_yaw,
                                    leg_yaw: m.leg_yaw,
                                    dead: m.dead,
                                    drop: m.drop,
                                    is_player: i == 0,
                                    roll: if i == 0 && !self.flat.on { self.flat.unroll } else { 0.0 },
                                    roll_pick: if i == 0 && !self.flat.on { self.flat.roll_pick } else { None },
                                    gait: (m.gait_phase, m.gait_amp),
                                    toppled: m.toppled,
                                    scale: m.s(),
                                    flash: self.juice.flash_of(i),
                                    ghost: if i != 0 && hidden_by_cloak(m, sn.mechs.first()) {
                                        1.0
                                    } else if m.stealth > 0.0 && !m.dead {
                                        0.6
                                    } else {
                                        0.0
                                    },
                                    recoil: self.juice.weight.get(i).map_or(0.0, |w| w.recoil),
                                    lean: self.juice.weight.get(i).map_or((0.0, 0.0), |w| w.lean),
                                })
                            })
                        })
                        .collect();
                    // the Decoy Projector's holograms: the player's bot, ghostly, walking opposite
                    if let (Some(me), Some(gpu)) = (sn.mechs.first(), self.views.first().and_then(|v| v.gpu.as_ref())) {
                        for &(at, dyaw) in &sn.decoys {
                            bots.push(BotDraw {
                                gpu,
                                pos: at,
                                torso_yaw: dyaw,
                                leg_yaw: dyaw,
                                dead: false,
                                drop: 0.0,
                                is_player: false,
                                roll: 0.0,
                                roll_pick: None,
                                gait: (sn.tick as f32 * 0.2, 0.9),
                                toppled: false,
                                scale: me.s(),
                                flash: 0.0,
                                ghost: 0.5,
                                recoil: 0.0,
                                lean: (0.0, 0.0),
                            });
                        }
                    }
                    g.scene.set_carrier_bar(carrier_bar);
                    g.scene.set_carrier_setup(if self.bay.setup_open && self.bay.editing_slot.is_none() && self.menu.is_none() {
                        Some(self.carrier_setup_view())
                    } else {
                        None
                    });
                    g.scene.draw(
                        &g.gl,
                        g.size,
                        sn,
                        &bots,
                        view,
                        self.hud.on && !self.newgame_open() && self.photo.is_none(),
                        self.camera.zoom,
                        self.camera.optics.magnification(),
                        self.hud.theme,
                        self.input.cruise,
                        &self.effects,
                        if self.input.cursor_mode && !self.camera.freecam && !self.in_garage() {
                            Some([g.size.0 as f32 * 0.5 + self.input.cursor[0], g.size.1 as f32 * 0.5 + self.input.cursor[1]])
                        } else {
                            None
                        },
                    );
                    (sn.mechs[0].pos[0], sn.mechs[0].pos[2])
                }
                None => (0.0, 0.0),
            };
            if let Some(path) = self.args.shots.shot.clone() {
                // Wait until the scene has really been drawn into the offscreen buffer (the first frames can precede the first sim snapshot).
                // Burst mode: capture `burst` frames spread across `span` consecutive frames, as PPM files PATH_0.. (then exit).
                if self.shoot.scenario.is_some() || self.shoot.scenario_finished {
                    if let (Some((file, append)), Some(fbo)) = (self.shoot.scenario_shot.take(), self.shoot.fbo) {
                        let _ = std::fs::write(&file, shots::read_ppm(&g.gl, Some(fbo), g.size));
                        self.stamp_shot(&file, &format!("{}.txt", path.trim_end_matches(".ppm")), append);
                    }
                    if self.shoot.scenario_finished && self.shoot.scenario_shot.is_none() {
                        println!("[scenario] done");
                        self.done = true;
                        el.exit();
                        return;
                    }
                }
                let ready = self.shoot.scenario.is_none() && !self.shoot.scenario_finished && self.shoot.fbo.is_some() && self.shot_ready();
                let burst_active = self.args.shots.burst > 0 && ready;
                if burst_active {
                    let step = (self.args.shots.span / self.args.shots.burst.max(1)).max(1);
                    let due = match self.args.shots.burst_every {
                        Some(_) => self.sim_seconds() >= *self.shoot.burst_next.get_or_insert(self.sim_seconds()),
                        None => self.shoot.burst_frame.is_multiple_of(step),
                    };
                    if due && self.shoot.burst_done < self.args.shots.burst {
                        let (w, h) = (g.size.0 as usize, g.size.1 as usize);
                        let mut px = vec![0u8; w * h * 4];
                        unsafe {
                            g.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                            g.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.shoot.fbo);
                            g.gl.read_buffer(glow::COLOR_ATTACHMENT0);
                            g.gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
                        }
                        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
                        for y in (0..h).rev() {
                            for x in 0..w {
                                let i = (y * w + x) * 4;
                                out.extend_from_slice(&px[i..i + 3]);
                            }
                        }
                        if std::env::var_os("PB_DEBUG_FX").is_some() {
                            println!(
                                "[fx] frame {}: flashes {:?}",
                                self.shoot.burst_done,
                                self.effects.flashes.iter().map(|f| (f.pos, f.size)).collect::<Vec<_>>()
                            );
                            if let Some(sn) = &self.link.last_snap {
                                println!("[fx]   shots {:?}", sn.shots.iter().map(|s| (s.pos, s.vel)).take(6).collect::<Vec<_>>());
                            }
                        }
                        let base = path.trim_end_matches(".ppm");
                        let file = format!("{base}_{}.ppm", self.shoot.burst_done);
                        let _ = std::fs::write(&file, out);
                        self.stamp_shot(&file, &format!("{base}.txt"), self.shoot.burst_done > 0);
                        if let Some(e) = self.args.shots.burst_every {
                            self.shoot.burst_next = Some(self.sim_seconds() + e.max(0.0));
                        }
                        self.shoot.burst_done += 1;
                    }
                    self.shoot.burst_frame += 1;
                    if self.shoot.burst_done >= self.args.shots.burst {
                        self.done = true;
                        el.exit();
                        return;
                    }
                } else if self.args.shots.burst == 0 && ready {
                    // Save the back buffer as a binary PPM (convert with ImageMagick), then exit. Used for visual checks.
                    let (w, h) = (g.size.0 as usize, g.size.1 as usize);
                    let mut px = vec![0u8; w * h * 4];
                    unsafe {
                        g.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                        g.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.shoot.fbo);
                        g.gl.read_buffer(glow::COLOR_ATTACHMENT0);
                        g.gl.finish();
                    }
                    unsafe { g.gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px))) };
                    println!(
                        "[shot] fbo_status=0x{:x} fbo_size={:?} win={:?}",
                        unsafe { g.gl.check_framebuffer_status(glow::READ_FRAMEBUFFER) },
                        self.shoot.fbo_size,
                        g.size
                    );
                    println!("[shot] {}x{} sum={} err={}", w, h, px.iter().map(|b| *b as u64).sum::<u64>(), unsafe { g.gl.get_error() });
                    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
                    for y in (0..h).rev() {
                        for x in 0..w {
                            let i = (y * w + x) * 4;
                            out.extend_from_slice(&px[i..i + 3]);
                        }
                    }
                    let _ = std::fs::write(&path, out);
                    self.stamp_shot(&path, &format!("{}.txt", path.trim_end_matches(".ppm")), false);
                    self.done = true;
                    el.exit();
                    return;
                }
            }
            unsafe { g.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            if self.photo.as_ref().is_some_and(|p| p.want) {
                let fbo = if self.args.shots.shot.is_some() { self.shoot.fbo } else { None };
                let rgba = shots::read_rgba(&g.gl, fbo, g.size);
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let note = match photo::photo_dir()
                    .ok_or_else(|| "NO HOME FOLDER".to_string())
                    .and_then(|d| photo::encode_png(g.size.0, g.size.1, &rgba).and_then(|png| photo::save(&d, unix, &png)))
                {
                    Ok(path) => {
                        println!("[photo] saved {}", path.display());
                        format!("SAVED {}", path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_uppercase()))
                    }
                    Err(e) => {
                        eprintln!("[photo] could not save: {e}");
                        format!("COULD NOT SAVE: {}", e.to_uppercase())
                    }
                };
                if let Some(p) = self.photo.as_mut() {
                    p.want = false;
                    p.note = Some((note, 0.0));
                }
            }
            if let Some(surface) = &g.surface {
                let _ = surface.swap_buffers(&g.ctx);
            }
            if self.hud.show_stats && self.time.last_title.elapsed() > Duration::from_millis(500) {
                let ms = self.time.stats.frame_ms.last().copied().unwrap_or(0.0);
                let (px, pz) = (x, z);
                let fps = 1000.0 / ms.max(0.001);
                let msg = match self.link.last_snap.as_ref().map(|s| s.game).filter(|_| self.game_enabled) {
                    Some(gv) => match gv.phase {
                        pixbots_sim::Phase::Ready => "GARAGE - press Enter to start wave 1 (Tab views, mouse orbits)".to_string(),
                        pixbots_sim::Phase::Fighting => format!("WAVE {} | enemies {} | score {}", gv.wave, gv.enemies_left, gv.score),
                        pixbots_sim::Phase::Cleared => format!("WAVE {} CLEARED | score {} | Enter: wave {}", gv.wave, gv.score, gv.wave + 1),
                        pixbots_sim::Phase::GameOver => format!("CORE DESTROYED on wave {} | score {} | Enter: restart", gv.wave, gv.score),
                    },
                    None => String::new(),
                };
                if let Some(win) = &g.window {
                    win.set_title(&format!("Pixbots-3D | {msg} | {:.0} fps | pos {:.0},{:.0}", fps, px, pz));
                }
                self.time.last_title = Instant::now();
            }
        }

        if let Some(limit) = self.args.bench.seconds {
            if self.time.started.elapsed().as_secs_f32() >= limit {
                self.finish(el);
            }
        }
    }
}
