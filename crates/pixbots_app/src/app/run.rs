//! A run: tournaments, bosses, arch-enemies, drafts, saves, the story gate and LAN play.

use crate::*;

impl App {
    /// Names for the enemy kinds (the stock builds carry no display name, so fall back to their file names, in the order they load).
    pub(crate) fn enemy_names(&self) -> Vec<String> {
        self.foes
            .roster
            .builds
            .iter()
            .take(self.foes.roster.base_len)
            .enumerate()
            .map(|(i, b)| if b.name.is_empty() { enemies::NAMES.get(i).map_or(String::new(), |s| s.to_string()) } else { b.name.clone() })
            .collect()
    }

    /// Start was pressed (Enter, or the garage's button); the press is used up, so it does nothing else.
    fn take_confirm(&mut self) -> bool {
        let pressed = self.input.held.held(Action::Confirm) || self.input.confirm_pulse.get() > 0;
        self.input.held.set(Action::Confirm, false);
        self.input.confirm_pulse.set(0);
        pressed
    }

    /// Championships: start one after every 25th wave, notice when the player's match ends, and show the board.
    pub(crate) fn tournament_frame(&mut self) {
        if self.args.run.championship.is_some()
            && !self.cup.cleared
            && self.world.mechs().len() > 1
            && self.world.director().phase == pixbots_sim::Phase::Fighting
        {
            self.cup.cleared = true;
            self.world.debug_kill_enemies(); // the test: the wave is cleared at once
        }
        let Some((wave, phase, in_match, won)) = self.link.last_snap.as_ref().map(|s| (s.game.wave, s.game.phase, s.game.in_match, s.game.match_won)) else {
            return;
        };
        if self.cup.run.is_none() {
            // only in a real run (not a screenshot, a timed run or a bench), after a wave cleared, once for each 25th wave
            if self.wave_curve
                && wave > 0
                && wave % 25 == 0
                && phase == pixbots_sim::Phase::Cleared
                && self.cup.wave_done != wave
                && self.frank.phase == Some(phase) // the wave's end has been seen (its pay and its draft)...
                && self.draft.offers.is_empty() // ...and the draft answered: the cards come before the tournament
                && self.story.cutscene.is_none()
            {
                // building out the loaned spares: the tournament waits until the garage is closed (Start closes it)
                if self.cup.spares_backup.is_some() && self.garage {
                    if !std::mem::take(&mut self.cup.start) {
                        return;
                    }
                    self.close_garage();
                }
                // the league's displacement budget (the user, 2026-11-29): a bot over it is asked about (`WeighIn`), never swapped unasked
                if let (Some(info), Some(b)) = (pixbots_tournament::tournament_after_wave(wave), self.build.clone()) {
                    let (have, cap) = (pixbots_build::displacement::of(&b), pixbots_build::displacement::budget(info.rarity));
                    self.cup.weight = (have, cap);
                    if have > cap && (self.autopilot || self.args.run.championship_auto) {
                        self.saddle_with_spares(info.rarity, wave); // nobody is there to choose
                        self.garage = false;
                    } else if have > cap {
                        if self.cup.weigh == WeighIn::No {
                            let league = pixbots_tournament::schedule::league_name(&info);
                            println!("[tournament] wave {wave}: displacement {have} over the {league}'s {cap}: asking");
                            self.cup.weigh = WeighIn::Ask;
                            self.draft.shown = 0.0;
                        }
                        self.world.set_wave_hold(true);
                        if self.cup.weigh == WeighIn::Fitting && std::mem::take(&mut self.cup.start) {
                            self.cup.weigh = WeighIn::Ask; // still too heavy: the cards again
                            self.draft.shown = 0.0;
                        }
                        return;
                    } else if self.cup.weigh != WeighIn::No && !std::mem::take(&mut self.cup.start) {
                        return; // it fits now: the player says when
                    }
                }
                self.cup.weigh = WeighIn::No;
                self.cup.wave_done = wave;
                if let Some(mut run) = tournament::Run::start(wave, self.run_seed ^ wave as u64, &self.cup.last_result, 0.5) {
                    println!(
                        "[tournament] {} after wave {wave}: {} entrants, sponsored by {}",
                        pixbots_tournament::schedule::league_name(&run.info),
                        run.t.entries.len(),
                        run.info.sponsor
                    );
                    self.world.set_wave_hold(true);
                    // the Mythic league (and the Grand Championship) is fought in the Mythic arena: the maze, the buildings, the stadium
                    let table = if run.info.rarity >= 4 || run.info.grand {
                        pixbots_sim::recipes::Family::Arena
                    } else {
                        pixbots_build::tables::stages().tournament_table(run.info.sponsor, run.info.grand)
                    };
                    self.world.set_table_override(Some(table));
                    self.close_garage();
                    self.hud.toasts.push((format!("TOURNAMENT: {}", pixbots_tournament::schedule::league_name(&run.info)), 4, 0.0));
                    if !self.args.run.championship_auto {
                        run.stage = tournament::Stage::Ante;
                    }
                    self.cup.run = Some(run);
                }
            }
        } else if let Some(run) = self.cup.run.as_mut() {
            if run.stage == tournament::Stage::InMatch && !in_match {
                if let Some(won) = won {
                    // remember it: what they say next time depends on how it has gone between you (rivals.rs)
                    if let (Some(o), Some(dir)) = (run.opponent, warroom::data_dir()) {
                        let id = run.t.entries[o].id.clone();
                        let r = rivals::record_match(&dir, &id, won);
                        println!("[rivals] {id}: you {} (you {} - {} them over {} matches)", if won { "won" } else { "lost" }, r.won, r.lost, r.met);
                    }
                    run.match_over(won);
                    self.hud.toasts.push((if won { "MATCH WON" } else { "MATCH LOST" }.to_string(), if won { 3 } else { 1 }, 0.0));
                }
            }
        }
        if self.args.run.championship_auto && in_match && self.time.run_time - self.cup.match_at > 6.0 {
            self.world.debug_kill_enemies(); // the test player cannot win a match: after a few seconds the opponent is cleared
        }
        if self.args.run.championship_auto && self.time.run_time - self.cup.auto_at > 0.7 {
            if let Some(stage) = self.cup.run.as_ref().map(|r| r.stage) {
                if stage != tournament::Stage::InMatch {
                    self.cup.auto_at = self.time.run_time;
                    self.tournament_confirm();
                }
            }
        }
        let board = self
            .cup
            .run
            .as_ref()
            .filter(|r| r.stage != tournament::Stage::InMatch && !self.garage && self.story.cutscene.is_none())
            .map(tournament::board_text);
        if let Some(g) = self.gl.as_ref() {
            g.scene.set_tournament_board(board);
        }
    }

    /// Enter during a tournament: play the next round (the player's match, or a round without them), or take the prize at the end.
    pub(crate) fn tournament_confirm(&mut self) {
        let Some(run) = self.cup.run.as_mut() else { return };
        match run.stage {
            tournament::Stage::InMatch => {}
            tournament::Stage::Ante => self.hud.toasts.push(("CHOOSE FIRST: PUT UP TILES, OR PLAY WITHOUT".to_string(), 1, 0.0)),
            tournament::Stage::Results => {
                let (place, award) = run.stakes_award();
                // a stake pays in the first four places, and is gone below them
                let stake = std::mem::take(&mut run.stake);
                let won = stakes::winnings(&stake, place, run.info.rarity, self.run_seed as u32 ^ run.info.number);
                if !won.is_empty() {
                    println!("[tournament] the stake paid: {}", stakes::list(&won));
                    self.hud.toasts.push((format!("YOUR STAKE PAID: {} BACK, AND {}", stake.len(), stakes::list(&won[stake.len()..])), 3, 0.0));
                    for t in won {
                        self.world.haul_mut().give(t);
                    }
                } else if !stake.is_empty() {
                    self.hud.toasts.push((format!("STAKE LOST: {}", stakes::list(&stake)), 1, 0.0));
                }
                let (loot, trophy) = tournament::award_loot(&award, &run.info, self.run_seed as u32 ^ run.info.number);
                println!("[tournament] you placed {place}: {:?}; {} item(s) of loot", award.prize, loot.len());
                for d in loot {
                    self.hud.toasts.push((d.label(), d.rarity(), 0.0));
                    self.world.debug_grant(d);
                }
                // first place: the league's champion kit is yours to keep, and you are wearing it as you leave the podium
                if let Some(k) = tournament::champion_kit(&award, &run.info) {
                    add_champion_kit(&k);
                    self.wear.kit_pick = k;
                    save_kit(&self.wear.kit_pick);
                    for v in self.views.iter_mut().filter(|v| v.kind == 0) {
                        v.dirty = true;
                    }
                    self.hud.toasts.push(("WEARING IT NOW: CHANGE KITS IN THE GARAGE".to_string(), 4, 0.0));
                }
                if let Some(t) = trophy {
                    self.hud.toasts.push((t.clone(), 4, 0.0));
                    if let Some(dir) = warroom::data_dir() {
                        let _ = std::fs::create_dir_all(&dir);
                        use std::io::Write;
                        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("trophies.txt")) {
                            let _ = writeln!(f, "wave {} {}: {t}", run.info.wave, pixbots_tournament::schedule::league_name(&run.info));
                        }
                    }
                }
                if award.prize == pixbots_tournament::Prize::Nothing {
                    self.hud.toasts.push(("YOU LOST EVERY MATCH: NOTHING THIS TIME".to_string(), 1, 0.0));
                }
                self.cup.last_result = run.t.result_ids();
                if let Some(dir) = warroom::data_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join("tournament_last.txt"), self.cup.last_result.join("\n"));
                }
                self.cup.run = None;
                if let Some(own) = self.cup.spares_backup.take() {
                    if let Some(s) = self.session.as_mut() {
                        s.on_loan = false;
                    }
                    // the spares go back on the shelf: the tiles on them return to the haul, the copies made for them come back out (a copy
                    // sold meanwhile is paid back from the scrap), and the player's own bot is theirs again
                    let on_spares = self.tiles_on_bot();
                    for t in on_spares {
                        self.world.haul_mut().give(t);
                    }
                    for t in std::mem::take(&mut self.cup.spares_copies) {
                        let h = self.world.haul_mut();
                        if !h.take(&t) {
                            h.scrap = h.scrap.saturating_sub(pixbots_sim::scrap_value(t.rarity));
                        }
                    }
                    if let Some(s) = self.session.as_mut() {
                        s.editor = pixbots_build::editor::Editor::new(own);
                    }
                    self.refresh_player_build();
                    self.hud.toasts.push(("THE SPARES GO BACK ON THE SHELF: YOUR OWN BOT AGAIN".to_string(), 2, 0.0));
                }
                self.world.set_table_override(None); // back to the run's own table
                self.plan_armed = false;
                self.world.set_wave_hold(false); // the breather runs and the next wave (the one after the 25th) follows
                if let Some(g) = self.gl.as_ref() {
                    g.scene.set_tournament_board(None);
                }
            }
            tournament::Stage::Board => match run.advance() {
                tournament::Step::Fight { opponent } => {
                    let (id, name) = (run.t.entries[opponent].id.clone(), run.t.entries[opponent].name.clone());
                    let (wave, rarity) = (self.world.director().wave, run.info.rarity);
                    let packets = self.args.rules.packets;
                    match tournament::match_bot(&self.foes.roster, &id, rarity, wave, packets) {
                        Some((b, t, role)) => {
                            let base = enemies::NAMES.iter().position(|n| *n == role).unwrap_or(0) as u16;
                            self.foes.roster.builds.push(b);
                            self.foes.roster.templates.push(t);
                            self.foes.roster.roles.push(role);
                            self.foes.roster.base_of.push(base);
                            let k_new = self.foes.roster.templates.len() - 1;
                            self.foes.roster.looks.resize(k_new + 1, None);
                            self.foes.roster.looks[k_new] = Some(tournament::look_of(&id, role, rarity));
                            let k = (self.foes.roster.templates.len() - 1) as u16;
                            self.world.set_templates(self.foes.roster.templates.clone());
                            self.world.set_wave_plan(Some(tournament::match_plan(wave, k)));
                            self.wear.mesh_cache.clear();
                            for v in self.views.iter_mut().filter(|v| v.kind != 0) {
                                v.dirty = true;
                            }
                            if let Some(s) = self.session.as_mut() {
                                s.return_held_link();
                            }
                            self.garage = false;
                            self.world.start_match();
                            self.cup.match_at = self.time.run_time;
                            self.hud.toasts.push((format!("MATCH: YOU AGAINST {}", name.to_uppercase()), 3, 0.0));
                            // the cutout scene: they step up to the counter and say their piece (the sim waits; Esc skips it)
                            if !self.args.run.championship_auto {
                                let colour = tournament::scheme_of(&id)[0];
                                if let Ok(sc) = pixbots_build::cutscene::parse_scene(&tournament::intro_scene(&id, &name, role, colour)) {
                                    self.story.cutscene = Some(pixbots_build::cutscene::Player::new(sc).with_clips(load_clips()));
                                }
                            }
                            println!("[tournament] round {}: you against {name} ({role})", run.t.round);
                        }
                        None => {
                            // no design for that role (a broken install): count the match as won so the tournament goes on
                            eprintln!("[tournament] no enemy design for {id}");
                            run.match_over(true);
                        }
                    }
                }
                tournament::Step::Played | tournament::Step::Over => {}
            },
        }
    }

    /// Make wave `wave` a boss wave (P3.2): the boss as a template of its own and its plan a single squad of it, with support bots from wave 50 (the rest of the
    /// War Room's plan, cut down to a few).
    pub(crate) fn add_boss(&mut self, wave: u32, plan: &mut pixbots_director::WavePlan) {
        let t0 = std::time::Instant::now();
        let Some((b, t)) = enemies::boss_template(wave, self.run_seed as u32, self.args.rules.packets) else { return };
        let k = self.foes.roster.templates.len() as u16;
        self.foes.roster.builds.push(b);
        self.foes.roster.templates.push(t);
        self.foes.roster.roles.push("warden");
        self.foes.roster.base_of.push(3);
        self.foes.roster.looks.resize(k as usize + 1, None);
        let supports = if wave >= 50 { 2 + (wave - 50) / 50 } else { 0 };
        let mut kept = Vec::new();
        let mut left = supports;
        for sq in plan.squads.iter_mut() {
            if left == 0 {
                break;
            }
            let n = (sq.count as u32).min(left);
            sq.count = n as _;
            sq.per_bot.clear();
            left -= n;
            kept.push(sq.clone());
        }
        plan.squads = kept;
        plan.squads.insert(
            0,
            pixbots_director::SquadPlan {
                template: k,
                count: 1,
                tactic: pixbots_director::Tactic::Swarm,
                bearing: 0.0,
                spread: 4.0,
                per_bot: Vec::new(),
                ..Default::default()
            },
        );
        self.world.set_templates(self.foes.roster.templates.clone());
        self.wear.mesh_cache.clear();
        for v in self.views.iter_mut().filter(|v| v.kind != 0) {
            v.dirty = true;
        }
        println!(
            "[boss] wave {wave}: a boss {:.1}x tall with {} support bot(s), made in {} ms",
            pixbots_build::enemydesign::boss_scale(wave),
            supports,
            t0.elapsed().as_millis()
        );
    }

    /// The arch-enemy comes back on this wave: its design, boosted for every life it has taken, as a template of its own, one bot in the plan.
    pub(crate) fn add_arch_enemy(&mut self, wave: u32, plan: &mut pixbots_director::WavePlan) {
        let Some(n) = self.foes.arch_enemy.as_mut() else { return };
        let base = n.template as usize;
        let (Some(mut t), Some(b)) = (self.foes.roster.templates.get(base).cloned(), self.foes.roster.builds.get(base).cloned()) else { return };
        archenemy::boost(&mut t, n.level);
        let k = self.foes.roster.templates.len() as u16;
        self.foes.roster.builds.push(b);
        self.foes.roster.templates.push(t);
        let role = self.foes.roster.roles.get(base).copied().unwrap_or("warden");
        self.foes.roster.roles.push(role);
        let bo = self.foes.roster.base_of.get(base).copied().unwrap_or(base as u16);
        self.foes.roster.base_of.push(bo);
        self.foes.roster.looks.resize(k as usize + 1, None);
        plan.squads.push(pixbots_director::SquadPlan {
            template: k,
            count: 1,
            tactic: pixbots_director::Tactic::Swarm,
            bearing: std::f32::consts::PI,
            spread: 6.0,
            per_bot: Vec::new(),
            ..Default::default()
        });
        n.on_table = Some(k);
        n.due = wave;
        let msg = format!("ARCH-ENEMY: {} IS BACK. IT TOOK A LIFE ON WAVE {}", n.full_name(), n.took_wave);
        println!("[arch-enemy] wave {wave}: {msg}");
        self.hud.toasts.push((msg, 1, 0.0));
        self.world.set_templates(self.foes.roster.templates.clone());
        self.wear.mesh_cache.clear();
        for v in self.views.iter_mut().filter(|v| v.kind != 0) {
            v.dirty = true;
        }
    }

    /// Who last hurt the player; a life lost to an enemy bot makes it the arch-enemy (or a step up if it already was); the arch-enemy destroyed is
    /// gone, with a fine Splitter for the haul.
    pub(crate) fn arch_enemy_frame(&mut self) {
        if self.cup.run.is_some() || !self.game_enabled {
            return;
        }
        let Some(snap) = self.link.last_snap.as_ref() else { return };
        for (who, _, hp) in &snap.taken {
            let j = *who as usize;
            if *hp > 0.0 && j != 0 && snap.mechs.get(j).is_some_and(|m| m.team == 1 && m.kind > 0) {
                self.foes.arch_hurt = Some(j);
            }
        }
        let (lives, wave) = (snap.game.lives, snap.game.wave);
        let lost = self.foes.arch_lives > 0 && lives < self.foes.arch_lives;
        self.foes.arch_lives = lives;
        if lost {
            if let Some(j) = self.foes.arch_hurt.take() {
                let kind = snap.mechs[j].kind;
                match self.foes.arch_enemy.as_mut() {
                    Some(n) if n.on_table == Some(kind - 1) => {
                        n.struck_again(wave);
                        let msg = format!("{} GOT YOU AGAIN. IT WILL BE BACK STRONGER", n.full_name());
                        self.hud.toasts.push((msg, 1, 0.0));
                    }
                    Some(_) => {}
                    None => {
                        let base = self.foes.roster.base_of.get(kind as usize - 1).copied().unwrap_or(0);
                        let n = archenemy::ArchEnemy::new(self.run_seed as u32, wave, base);
                        self.hud.toasts.push((format!("{} TOOK A LIFE. IT WILL BE BACK", n.full_name()), 1, 0.0));
                        println!("[arch-enemy] wave {wave}: {} took a life (design {base})", n.name);
                        self.foes.arch_enemy = Some(n);
                    }
                }
            }
        }
        // destroyed on the table: gone, and a fine Splitter for the haul
        if let Some(k) = self.foes.arch_enemy.as_ref().and_then(|n| n.on_table) {
            let mine: Vec<&pixbots_sim::MechState> = snap.mechs.iter().filter(|m| m.kind == k + 1).collect();
            let down = !mine.is_empty() && mine.iter().all(|m| m.dead);
            if let Some(n) = self.foes.arch_enemy.take_if(|_| down) {
                let rarity = pixbots_sim::loot::splitter_rarity(wave, 1, 0.5, 0.5);
                self.world.haul_mut().give(pixbots_sim::LootTile::new("Splitter", rarity));
                self.hud.toasts.push((format!("ARCH-ENEMY DOWN: {}. IT LEFT A SPLITTER", n.full_name()), 3, 0.0));
                println!("[arch-enemy] {} destroyed on wave {wave}", n.name);
            }
        }
    }

    /// Runs that are saved: a player's run (not a daily, a puzzle, a tournament test, a lineup or a screenshot).
    pub(crate) fn saves_runs(&self) -> bool {
        self.game_enabled
            && self.wave_curve
            && !self.args.run.daily
            && self.args.run.lesson.is_none()
            && self.args.screens.puzzle.is_none()
            && self.args.run.championship.is_none()
            && self.args.shots.lineup.is_none()
    }

    /// Write the run (`runsave`): the wave it picks up at (the next after a clear, else this one again), the score, lives, stash, bot, difficulty,
    /// maker and story. Returns that wave.
    pub(crate) fn save_run(&mut self, cleared: bool, slot: Option<&str>) -> Result<u32, String> {
        // the loaned spares are not your bot: saving them would replace it
        if self.cup.spares_backup.is_some() {
            return Err("on the loaned spares: save again after the tournament".to_string());
        }
        let dir = warroom::data_dir().ok_or("no data folder")?;
        let build = self.session.as_ref().map(|s| s.editor.build.clone()).or_else(|| self.build.clone()).ok_or("no bot to save")?;
        let g = self.link.last_snap.as_ref().map(|sn| sn.game).ok_or("the game has not started")?;
        let wave = runsave::resume_wave(g.wave, cleared);
        let (tiles, parts, scrap) = runsave::from_haul(self.world.haul());
        let difficulty = pixbots_sim::Difficulty::ALL.iter().position(|d| *d == self.args.rules.difficulty).unwrap_or(1);
        let upgraded = runsave::upgraded_of(self.world.haul());
        let r = runsave::RunSave {
            wave,
            score: g.score,
            lives: g.lives,
            difficulty,
            maker: load_pick().map(|p| p.0),
            tiles,
            upgraded,
            parts,
            layouts: self.session.as_ref().map(|s| s.layouts_saved()).unwrap_or_default(),
            scrap,
            story_wave: self.story.wave,
            story: self.story.book.as_ref().map(|(_, st)| st.clone()),
            // (a wave that will be played again makes its own offer again)
            offers: self.draft.offers.iter().filter(|o| o.0 < wave).map(runsave::from_offer).collect(),
            ..Default::default()
        };
        let name = slot.map(str::to_string).unwrap_or_else(|| runsave::new_name(&dir));
        runsave::write_slot(&dir, &name, &r, &build)?;
        Ok(wave)
    }

    /// Every tile on the bot that can be taken off it.
    fn tiles_on_bot(&self) -> Vec<pixbots_sim::LootTile> {
        let tiles = self.build.iter().flat_map(|b| b.parts.iter()).flat_map(|p| p.tiles.iter());
        tiles
            .filter(|t| !t.is_fixed && !pixbots_sim::loot::is_plumbing(&t.tile_type) && t.tile_type != "Core Reactor")
            .map(|t| pixbots_sim::LootTile::new(&t.tile_type, t.rarity))
            .collect()
    }

    /// "Saddled with the spares" (the user, 2026-11-29): for this tournament the player's bot is a random set of components from different
    /// makers that fits the league; their own bot is kept aside and comes back when the tournament ends.
    fn saddle_with_spares(&mut self, league_rarity: u8, wave: u32) {
        let spares = pixbots_build::displacement::spares(league_rarity, (self.run_seed as u32) ^ wave);
        if self.cup.spares_backup.is_none() {
            self.cup.spares_backup = self.build.clone();
            // the player keeps their hexes: a copy of every movable tile on their bot goes into the haul to build the spares out with
            self.cup.spares_copies = self.tiles_on_bot();
            for t in self.cup.spares_copies.clone() {
                self.world.haul_mut().give(t);
            }
        } else {
            // a second loaned bot: what was fitted to the first goes back in the haul
            for t in self.tiles_on_bot() {
                self.world.haul_mut().give(t);
            }
        }
        if let Some(s) = self.session.as_mut() {
            s.on_loan = true;
            s.editor = pixbots_build::editor::Editor::new(spares);
        }
        self.refresh_player_build();
        // into the garage to build them out; the tournament starts when it is closed
        self.cup.start = false;
        self.garage = true;
        self.world.note_garage_visit();
        self.world.set_wave_hold(true);
        self.hud.toasts.push(("SADDLED WITH THE SPARES: ODD PARTS FROM EVERY MAKER FOR THIS TOURNAMENT".to_string(), 3, 0.0));
        self.hud.toasts.push(("YOUR TILES ARE IN YOUR HAUL: BUILD THE SPARES OUT, THEN LEAVE THE GARAGE. YOU GET EVERYTHING BACK AFTER".to_string(), 3, 0.0));
        println!(
            "[tournament] wave {wave}: saddled with the spares (displacement {})",
            pixbots_build::displacement::of(self.build.as_ref().unwrap_or(&pixbots_build::Build { name: String::new(), parts: Vec::new() }))
        );
    }

    /// The LAN session's frame (lan.rs): connect once (`--connect`), then act on what the server says: seats, the start of a match (the
    /// world is replaced by the match's, and the other players' bots get their own models), its end, and the connection going.
    pub(crate) fn lan_frame(&mut self) {
        if self.args.lan.host && self.net.server.is_none() && !self.net.tried {
            // host: a server inside this game (answering LAN probes), then join it like anyone else
            let settings = lan::server_settings(&std::env::args().collect::<Vec<_>>()).unwrap_or_default();
            match pixbots_net::server::spawn(settings, Some(pixbots_net::DISCOVERY_PORT), |s| println!("{s}")) {
                Ok(h) => {
                    self.args.lan.connect = Some(format!("127.0.0.1:{}", h.port));
                    self.hud.toasts.push((format!("LAN: HOSTING ON PORT {}. OTHERS FIND YOU UNDER MULTIPLAYER", h.port), 1, 0.0));
                    self.net.server = Some(h);
                }
                Err(e) => {
                    self.net.tried = true;
                    self.hud.toasts.push((format!("LAN: COULD NOT HOST: {}", e.to_string().to_uppercase()), 3, 0.0));
                }
            }
        }
        if self.net.lan.is_none() && !self.net.tried {
            if let Some(target) = self.args.lan.connect.clone() {
                self.net.tried = true;
                let name = self.args.lan.player_name.clone().unwrap_or_else(|| "Player".to_string());
                let build = self.build.as_ref().map(pixbots_build::save::to_json).unwrap_or_default();
                let p = self.livery();
                let look = pixbots_net::msg::Look { kit: self.wear.kit_pick.to_text(), paint: Some([p.primary, p.secondary, p.accent]) };
                match lan::Lan::connect(&target, &name, &build, look) {
                    Ok(l) => {
                        println!("[lan] connected to {}", l.addr);
                        self.hud.toasts.push((format!("LAN: JOINING {}", l.addr), 1, 0.0));
                        self.net.lan = Some(l);
                    }
                    Err(e) => {
                        println!("[lan] {e}");
                        self.hud.toasts.push((format!("LAN: {}", e.to_uppercase()), 3, 0.0));
                    }
                }
            }
        }
        let Some(l) = self.net.lan.as_mut() else { return };
        for h in l.poll() {
            match h {
                lan::Happening::Say(t) => {
                    println!("[lan] {t}");
                    self.hud.toasts.push((t, 1, 0.0));
                }
                lan::Happening::Start { seed, entrants, you, settings } => {
                    let map_label = if settings.map_type.is_empty() { "bare" } else { settings.map_type.as_str() };
                    println!(
                        "[lan] the match begins ({}, map: {map_label}): {} (you are bot {you}, seed {seed})",
                        settings.game_type.label(),
                        entrants.iter().map(|e| e.name.as_str()).collect::<Vec<_>>().join(", ")
                    );
                    // the others' bots: their builds join the roster's, and their view kind points at them (the remap draws you first)
                    self.foes.roster.builds.truncate(self.foes.roster.base_len);
                    self.net.looks.clear();
                    self.net.kinds = entrants
                        .iter()
                        .enumerate()
                        .map(|(j, e)| {
                            if j == you as usize {
                                0
                            } else {
                                self.foes.roster.builds.push(pixbots_build::load::parse_build(&e.build).unwrap_or_else(|_| pixbots_net::setup::starter()));
                                let kind = self.foes.roster.builds.len() as u16;
                                let paint = e.look.paint.map(|p| pixbots_build::Palette { primary: p[0], secondary: p[1], accent: p[2] });
                                self.net.looks.insert(kind, (pixbots_build::kit::KitSet::parse(&e.look.kit), paint));
                                kind
                            }
                        })
                        .collect();
                    if let Some(g) = self.gl.as_ref() {
                        for v in self.views.drain(..) {
                            if let Some(old) = v.gpu {
                                g.scene.free_bot(&g.gl, old);
                            }
                        }
                    }
                    self.close_garage();
                    let goal = match settings.game_type {
                        pixbots_net::msg::GameType::Ffa => "LAST ONE STANDING WINS",
                        pixbots_net::msg::GameType::Teams => "2-TEAM MATCH: LAST TEAM STANDING WINS",
                        pixbots_net::msg::GameType::Coop => {
                            if settings.boss_run {
                                "CO-OP BOSS RUN: SURVIVE THE WAVES"
                            } else {
                                "CO-OP: SURVIVE THE WAVES"
                            }
                        }
                        pixbots_net::msg::GameType::Carrier => "CARRIER RTS: COMMAND YOUR FLEET AND AIR WING",
                    };
                    self.hud.toasts.push((format!("LAN: FIGHT! {} BOTS, {goal}", entrants.len()), 2, 0.0));
                }
                lan::Happening::VoteContinue(wave) => {
                    self.hud.toasts.push((format!("LAN CO-OP WAVE {wave} CLEARED! PRESS Y TO CONTINUE OR N TO LEAVE"), 4, 0.0));
                }
                lan::Happening::Over(name) => {
                    println!("[lan] the match is over: {name} wins");
                    self.hud.toasts.push((format!("LAN: {} WINS. NEXT MATCH IN A MOMENT", name.to_uppercase()), 3, 0.0));
                }
                lan::Happening::Closed(r) => {
                    println!("[lan] {r}");
                    self.hud.toasts.push((format!("LAN: {r}"), 3, 0.0));
                    self.net.lan = None;
                    return;
                }
            }
        }
    }

    /// Whether the draft's cards are up: an offer waiting between waves, on the table or over the garage, with nothing else in front.
    pub(crate) fn draft_open(&self) -> bool {
        !self.draft.offers.is_empty()
            && self.cup.run.is_none()
            && self.net.range.is_none()
            && self.story.cutscene.is_none()
            && self.photo.is_none()
            && self.studio.builder.is_none()
            && self.studio.sculptor.is_none()
            && !self.studio.paint_shop_open
            && !self.in_ui_menu()
            && !self.warroom_open()
            && self.link.last_snap.as_ref().is_some_and(|s| matches!(s.game.phase, pixbots_sim::Phase::Cleared | pixbots_sim::Phase::Ready))
    }

    /// Whether the two cards before a tournament are up: put tiles up for the champion kit, or play without.
    pub(crate) fn ante_open(&self) -> bool {
        self.cup.run.as_ref().is_some_and(|r| r.stage == tournament::Stage::Ante)
            && !self.garage
            && self.story.cutscene.is_none()
            && self.photo.is_none()
            && !self.in_ui_menu()
    }

    /// Whether the two cards of a bot too heavy for its league are up.
    pub(crate) fn weigh_open(&self) -> bool {
        self.cup.weigh == WeighIn::Ask && self.net.range.is_none() && self.story.cutscene.is_none() && self.photo.is_none() && !self.in_ui_menu()
    }

    /// Answer them: 0 goes to the garage for lighter parts, 1 takes the loaned bot.
    fn weigh_pick(&mut self, k: Option<usize>) {
        if self.draft.shown < draft::FRESH_SECONDS {
            return;
        }
        self.take_confirm();
        let wave = self.world.director().wave;
        match k {
            Some(0) => {
                self.cup.weigh = WeighIn::Fitting;
                self.cup.start = false;
                self.garage = true;
                self.world.note_garage_visit();
                self.hud.toasts.push(("SWAP IN SMALLER PARTS (PARTS), THEN PRESS START".to_string(), 1, 0.0));
            }
            Some(1) => {
                if let Some(info) = pixbots_tournament::tournament_after_wave(wave) {
                    self.cup.weigh = WeighIn::No;
                    self.saddle_with_spares(info.rarity, wave);
                }
            }
            _ => {}
        }
    }

    /// Any cards at all: the draft's, the ante's or the weigh-in's.
    pub(crate) fn cards_open(&self) -> bool {
        self.draft_open() || self.ante_open() || self.weigh_open()
    }

    /// The tiles the haul would put up for the tournament that is about to start.
    fn ante_tiles(&self) -> Option<Vec<pixbots_sim::LootTile>> {
        let league = self.cup.run.as_ref()?.info.rarity;
        stakes::ante(self.world.haul(), league, load_pick().and_then(|p| newgame::MAKERS.get(p.0)).map(|m| m.tile))
    }

    /// What the cards ask, and the cards.
    pub(crate) fn cards_up(&self) -> (String, Vec<draft::Card>) {
        if self.weigh_open() {
            let (have, cap) = self.cup.weight;
            let [a, b, ..] = self.draft_keys();
            let cards = vec![
                draft::Card {
                    key: a,
                    rarity: 3,
                    rarity_name: "YOUR OWN BOT".into(),
                    kind: "FIT SMALLER PARTS".into(),
                    text: "TO THE GARAGE: SWAP A PART OR TWO FOR SMALLER ONES, THEN START".into(),
                },
                draft::Card {
                    key: b,
                    rarity: 0,
                    rarity_name: "A LOANED BOT".into(),
                    kind: "PLAY ON SPARES".into(),
                    text: "YOUR BOT IS PUT ASIDE, UNTOUCHED, AND COMES BACK AFTER".into(),
                },
            ];
            return (format!("TOO BIG FOR THIS TOURNAMENT: {have}, AND THE MOST IS {cap}"), cards);
        }
        if self.ante_open() {
            let league = self.cup.run.as_ref().map_or(0, |r| r.info.rarity.min(4));
            let need = pixbots_sim::loot::RARITY_NAMES[league as usize].to_uppercase();
            let [a, b, ..] = self.draft_keys();
            let stake = match self.ante_tiles() {
                Some(t) => stakes::card_text(&t),
                None => format!("YOUR HAUL HAS NO {} SPARE TILES OF {need} OR BETTER", stakes::ANTE),
            };
            let cards = vec![
                draft::Card { key: a, rarity: 4, rarity_name: "WIN MORE".into(), kind: format!("PUT UP {} TILES", stakes::ANTE), text: stake },
                draft::Card {
                    key: b,
                    rarity: 0,
                    rarity_name: "THE USUAL PRIZES".into(),
                    kind: "RISK NOTHING".into(),
                    text: "EVERY OTHER PRIZE IS STILL YOURS TO WIN, BUT NOT THE KIT".into(),
                },
            ];
            return ("WHAT WILL YOU PUT UP?".to_string(), cards);
        }
        let cards = self.draft.offers.first().filter(|_| self.draft_open()).map(|o| draft::cards(&o.1, self.draft_keys())).unwrap_or_default();
        ("KEEP ONE. THE NEXT WAVE WAITS FOR YOU".to_string(), cards)
    }

    /// Answer the ante: card 0 puts the tiles up, card 1 plays without.
    pub(crate) fn ante_pick(&mut self, k: Option<usize>) {
        if self.draft.shown < draft::FRESH_SECONDS {
            return;
        }
        let stake = match k {
            Some(0) => match self.ante_tiles() {
                Some(t) => t,
                None => {
                    self.hud.toasts.push(("YOUR HAUL HAS NOTHING GOOD ENOUGH TO PUT UP".to_string(), 1, 0.0));
                    return;
                }
            },
            Some(1) => Vec::new(),
            _ => return,
        };
        self.draft.shown = 0.0;
        for t in &stake {
            self.world.haul_mut().take(t);
        }
        println!("[tournament] stake: {}", if stake.is_empty() { "none".to_string() } else { stakes::list(&stake) });
        if let Some(run) = self.cup.run.as_mut() {
            run.stake = stake;
            run.stage = tournament::Stage::Board;
        }
    }

    /// Card `k` of whichever cards are up (None: none of them).
    pub(crate) fn card_pick(&mut self, k: Option<usize>) {
        if self.weigh_open() {
            self.weigh_pick(k);
        } else if self.ante_open() {
            self.ante_pick(k);
        } else {
            self.draft_pick(k);
        }
    }

    /// The draft each frame: the next wave waits while an offer is open. (Not while the game flies the bot itself: nobody is there to choose.)
    pub(crate) fn draft_frame(&mut self, dt: Duration) {
        self.draft.shown = if self.cards_open() { self.draft.shown + dt.as_secs_f32().min(0.1) } else { 0.0 };
        // (and while the bot is weighed in, or loaned parts are built out: Start goes on to the tournament there, not to the next wave)
        let weighing = self.cup.weigh != WeighIn::No || (self.cup.spares_backup.is_some() && self.cup.run.is_none());
        if weighing && self.cup.weigh != WeighIn::Ask && self.take_confirm() {
            self.cup.start = true; // read before the sim runs: its ticks use the press up
        }
        let weighing = weighing || self.cup.run.as_ref().is_some_and(|r| r.stage != tournament::Stage::InMatch); // (nor past a tournament)
        self.world.set_pick_hold(weighing || (!self.draft.offers.is_empty() && self.cup.run.is_none() && !self.autopilot));
    }

    /// The keys that take card 1, 2, 3 and pass on all of them, as they are bound now.
    pub(crate) fn draft_keys(&self) -> [String; 4] {
        [Action::Weapon1, Action::Weapon2, Action::Weapon3, Action::Weapon4].map(|a| self.input.bindings.key_for(a).map_or("-".to_string(), menu::key_name))
    }

    /// An action while the cards are up: the weapon keys choose, and Start asks for a choice first. True when the cards took it.
    pub(crate) fn draft_action(&mut self, action: Action) -> bool {
        if !self.cards_open() {
            return false;
        }
        match action {
            Action::Weapon1 => self.card_pick(Some(0)),
            Action::Weapon2 => self.card_pick(Some(1)),
            Action::Weapon3 => self.card_pick(Some(2)),
            Action::Weapon4 => self.card_pick(None),
            Action::Confirm if self.ante_open() => {
                self.input.held.set(action, false);
                self.tournament_confirm();
            }
            Action::Confirm => {
                self.input.held.set(action, false);
                self.hud.toasts.push((
                    format!("CHOOSE A CARD FIRST{}", if self.draft_open() { format!(" ({} TAKES NONE)", self.draft_keys()[3]) } else { String::new() }),
                    1,
                    0.0,
                ));
            }
            _ => return false,
        }
        true
    }

    /// The card under the pointer.
    pub(crate) fn draft_hover(&self) -> Option<usize> {
        let (w, h) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32))?;
        let s = hud::ui_scale(h);
        draft::card_at(w / s, h / s, if self.ante_open() { 2 } else { 4 }, self.garage_point())
    }

    /// Keep card `k` of the draft (the tile goes in the haul), or none of them.
    pub(crate) fn draft_pick(&mut self, k: Option<usize>) {
        let Some((wave, tile)) = self.draft.answer(k) else { return };
        if let Some(tr) = self.telemetry.as_mut() {
            let what = tile.as_ref().map_or(String::new(), |t| telemetry::Tracker::esc_str(&t.tile_type));
            tr.log_event(
                self.time.run_time,
                "draft_pick",
                &format!("\"wave\":{wave},\"choice\":{},\"tile\":\"{what}\"", k.map_or("null".to_string(), |k| k.to_string())),
            );
        }
        match tile {
            Some(t) => {
                let name = format!("{} {}", pixbots_sim::loot::RARITY_NAMES[t.rarity.min(4) as usize], t.tile_type);
                self.hud.toasts.push((format!("DRAFTED: {name}").to_uppercase(), t.rarity, 0.0));
                println!("[draft] wave {wave}: kept {} ({})", t.tile_type, t.rarity);
                self.world.haul_mut().give(t);
                self.draft.taken = true;
            }
            None => {
                self.hud.toasts.push(("NONE TAKEN".to_string(), 0, 0.0));
                println!("[draft] wave {wave}: none taken");
            }
        }
        self.audio.sfx(pixbots_audio::sfx::Sfx::WaveClear, 0.0, None);
    }

    /// Start the run with the pick: the maker's body kit and house livery on the chosen first build, and the maker's signature tile in the haul.
    /// A build named on the command line (a shortcut's testbed) is kept: the pick then brings the maker's kit, livery and tile.
    pub(crate) fn apply_pick(&mut self, maker: usize, build: usize) {
        let Some(base) = resolve_build(Some("starter")) else { return };
        // the maker's first bot has its signature tile seated and fed on it (when it found a place), so the tile only goes in the haul if it did not
        let (b, signature_seated) = if self.args.bot.build.is_some() {
            (self.build.clone().unwrap_or_else(|| newgame::first_bot(&base, build, maker).0), false)
        } else {
            newgame::first_bot(&base, build, maker)
        };
        let m = &newgame::MAKERS[maker.min(newgame::MAKERS.len() - 1)];
        if self.args.screens.editor {
            let mut s = garage::Session::new(b);
            s.show_flow = load_show_flow();
            s.show_shots = self.args.rules.packets;
            s.message = Some((
                format!(
                    "{}: your first bot is {}. Your signature tile is already on the bot, and spare tiles are in the haul: press J to auto-fill them in.",
                    m.name.to_lowercase(),
                    newgame::BUILDS[build.min(1)].name.to_lowercase()
                ),
                0.0,
            ));
            self.session = Some(s);
        }
        self.refresh_player_build();
        // the maker's body kit and house colours (the shop's first twelve liveries are the makers', in the same order)
        self.wear.kit_pick = pixbots_build::kit::KitSet::all(m.id);
        save_kit(&self.wear.kit_pick);
        if let Some(l) = pixbots_build::paint::LIVERIES.get(maker) {
            for (z, id) in l.pots.iter().enumerate() {
                let pot = pixbots_build::paint::pot_index(id).filter(|i| *i != 0);
                self.paint.scheme[z] = pot;
                if let Some(p) = pot {
                    if !self.paint.owned.contains(&p) {
                        self.paint.owned.push(p);
                    }
                }
            }
            save_paint(&self.paint);
        }
        if !signature_seated {
            self.world.haul_mut().give(pixbots_sim::LootTile::new(m.tile, 3));
        }
        // spare tiles to experiment with (the playtesters could not improve their build); auto-fill (J) lays them out
        for (name, rarity, count) in newgame::TINKER_KIT {
            for _ in 0..count {
                self.world.haul_mut().give(pixbots_sim::LootTile::new(name, rarity));
            }
        }
        for v in self.views.iter_mut().filter(|v| v.kind == 0) {
            v.dirty = true;
        }
        self.newgame = None;
        println!(
            "[newgame] {} / {}: kit, livery and a {} {}",
            m.name,
            newgame::BUILDS[build.min(1)].name,
            m.tile,
            if signature_seated { "seated on the bot" } else { "in the haul" }
        );
    }

    /// The player pressed Confirm to leave the garage (start the next wave). If a story beat waits, deliver it: a mini beat becomes a sticky
    /// note and the wave starts as normal; a full beat plays as a short cinematic and swallows the press (press again to start the wave).
    /// Returns whether the press was swallowed.
    pub(crate) fn story_gate(&mut self) -> bool {
        let phase = self.link.last_snap.as_ref().map(|s| s.game.phase);
        if !matches!(phase, Some(pixbots_sim::Phase::Cleared) | Some(pixbots_sim::Phase::Ready)) {
            return false;
        }
        let wave = self.link.last_snap.as_ref().map_or(0, |s| s.game.wave);
        if self.story.told == Some(wave) {
            return false;
        }
        let Some((data, state)) = self.story.book.as_mut() else { return false };
        let Some(delivery) = pixbots_build::story::deliver(state, data) else { return false };
        self.story.told = Some(wave);
        // the autosave was written before this beat was seen: tell it, so quitting or loading does not play it again
        if self.saves_runs() && self.cup.run.is_none() {
            if let (Some(dir), Some((_, st))) = (warroom::data_dir(), self.story.book.as_ref()) {
                if let Err(e) = runsave::mark_story(&dir, runsave::AUTO, st, self.story.wave) {
                    eprintln!("[save] could not record the story beat: {e}");
                }
            }
        }
        match delivery {
            pixbots_build::story::Delivery::Cinematic(beat, json) => {
                println!("[story] wave {}: {} (cinematic)", beat.wave, beat.title);
                match pixbots_build::cutscene::parse_scene(&json) {
                    Ok(scene) => {
                        self.story.cutscene = Some(pixbots_build::cutscene::Player::new(scene).with_clips(load_clips()));
                        true
                    }
                    Err(e) => {
                        eprintln!("[story] beat {}: {e}", beat.wave);
                        false
                    }
                }
            }
            pixbots_build::story::Delivery::Scene(beat) => {
                println!("[story] wave {}: {} ({})", beat.wave, beat.title, beat.kind);
                let mut features = StoryFeatures::from_args(self.args.screens.editor, self.args.tale.features.as_deref());
                if self.paint.open {
                    features.on.push("paint_shop".to_string());
                }
                match resolve_scene(&beat, &mut self.market.stock, &features).and_then(|t| t.map(|t| pixbots_build::cutscene::parse_scene(&t)).transpose()) {
                    Ok(Some(sc)) => {
                        self.story.cutscene = Some(pixbots_build::cutscene::Player::new(sc).with_clips(load_clips()));
                        return true;
                    }
                    Ok(None) => println!("[story] the scene waits for the feature '{}'; showing the note", beat.requires),
                    Err(e) => eprintln!("[story] beat {}: {e}", beat.wave),
                }
                let line = beat.lines.first().cloned().unwrap_or_else(|| beat.summary.clone());
                self.frank.note = Some((format!("{}: {}", beat.title, line).chars().take(150).collect(), 0.0, None));
                false
            }
            pixbots_build::story::Delivery::Note(beat, text) => {
                println!("[story] wave {}: {} ({})", beat.wave, beat.title, beat.channel);
                self.frank.note = Some((text, 0.0, None));
                false
            }
        }
    }
}
