//! One frame of the game: input to commands, the sim's ticks, and everything that is drawn.

pub(crate) mod garage_screens;
mod hud_feed;
mod present;
mod step;
mod ticks;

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
    pub(crate) fn sounds_for(&mut self, snap: &pixbots_sim::Snapshot) {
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
        let tick = self.link.last_snap.as_ref().map_or(0, |s| s.tick);
        if self.story.training
            && self.school.lesson.as_ref().is_some_and(|l| l.done && tick.saturating_sub(l.done_tick) > training::FIGHT_AFTER)
            && self.story_lesson_after().is_none()
        {
            self.next_story_lesson(); // the last lesson was done a while ago and nobody pressed Enter
        }
        if self.school.lesson.is_none() {
            self.world.end_quiet_lesson(); // however the lessons ended: the wave they held up is fought now
        }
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
            if !self.draft.offers.is_empty() {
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
        let Some(snap) = self.link.last_snap.as_ref() else { return };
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
            run.done_tick = tick;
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
                if self.story.training {
                    // in a new game's first wave: Enter goes on through the first chapter, then the enemy comes (`next_lesson`)
                    if self.story_lesson_after().is_some() { "DONE.  ENTER: NEXT LESSON" } else { "DONE.  ENTER: START THE FIGHT" }.to_string()
                } else if last {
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
                if self.wear.mesh_mode == pixbots_build::MeshMode::Fold {
                    self.studio.sculpts.reshape_parts(&mut meshes, b, &chassis);
                }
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
        self.input.hand.steering(aim::AimState {
            free_camera: self.camera.freecam,
            torso_locked: self.input.torso_lock,
            free_cursor: self.input.cursor_mode,
            garage: self.in_garage(),
            captured: self.input.captured,
        });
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
        if h.held(Action::TargetNext) {
            buttons |= pixbots_sim::command::BTN_TARGET;
        }
        if h.held(Action::TargetNear) {
            buttons |= pixbots_sim::command::BTN_TARGET_NEAR;
        }
        if h.held(Action::TargetBack) {
            buttons |= pixbots_sim::command::BTN_TARGET_BACK;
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
        // (the free camera has already taken the movement; a locked torso turns with the legs, so the hand only tilts it)
        let across = if locked { 0.0 } else { self.input.mouse_dx };
        let [mut torso, mut pitch] = self.input.hand.turn([across, -self.input.mouse_dy], sens);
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
        } else if self.wants_the_mouse_back() {
            self.set_capture(true);
        }
        self.first_garage_welcome();
        self.scenario_frame();
        self.new_game_keys(el);
        let now = Instant::now();
        let dt = now.duration_since(self.time.last);
        // footage: every frame is the same slice of game time, however long it took to draw (a slow renderer still makes smooth video)
        let dt = self.args.gfx.fixed_fps.map_or(dt, |f| std::time::Duration::from_secs_f64(1.0 / f as f64));
        self.time.clock += dt.as_secs_f32();
        self.time.last = now;
        self.time.stats.push_frame(dt.as_secs_f32() * 1000.0);
        self.effects.update(dt.as_secs_f32().min(0.1));
        self.garage_roll(dt);
        // Frank: a tip when the situation changes (garage, wave cleared, death, losing the legs, the first nuke), and on request.
        self.time.run_time += dt.as_secs_f32().min(0.1);
        if let Some(n) = self.frank.note.as_mut() {
            n.1 += dt.as_secs_f32().min(0.1);
        }
        if self.frank.note.as_ref().is_some_and(|n| n.1 > FRANK_NOTE_SECONDS) {
            self.frank.note = None;
        }
        self.wave_events();
        self.frank_tip();
        self.control_tips();
        if let Some(z) = self.camera.drive_zoom.step(dt.as_secs_f32()) {
            save_zoom(z);
        }
        for t in self.hud.toasts.iter_mut() {
            t.2 += dt.as_secs_f32();
        }
        self.hud.toasts.retain(|t| t.2 < 4.5);
        self.ad_boards();
        self.draft_frame(dt);
        self.feed_hud(dt);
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

        if self.net.range.is_some() {
            self.run_range(dt); // the run stands still, and nothing that follows it runs
        } else {
            self.run_sim(dt);
            self.telemetry_frame();
            self.arch_enemy_frame();
            self.tournament_frame();
            self.puzzle_frame();
            self.training_frame();
        }
        self.studio_frame();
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
        self.pan_command_view(dt);
        if self.hud.subtitle.as_ref().is_some_and(|(_, a)| *a > 2.0) {
            self.hud.subtitle = None;
        }
        self.scene_settings(radio_waits);
        self.sync_views();
        self.garage_editor_frame(dt.as_secs_f32());
        self.sync_views();
        self.lay_out_flat_garage(snap.as_ref());
        if self.flat.drag == Some(FlatDrag::Dial) {
            self.dial_apply(Some(true)); // the heading follows the cursor while the button is held
        }
        self.inspect_garage(snap.as_ref(), dt);
        self.show_range();
        self.show_sheet();
        let at = self.draw_scene(snap.as_ref());
        if self.take_shot(el) {
            return;
        }
        self.show_frame(at);

        if let Some(limit) = self.args.bench.seconds {
            if self.time.started.elapsed().as_secs_f32() >= limit {
                self.finish(el);
            }
        }
    }
}
