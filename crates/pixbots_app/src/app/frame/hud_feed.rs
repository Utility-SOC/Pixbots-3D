//! What the HUD is told each frame.

use crate::*;

impl App {
    /// The debug loot panel, when it is open.
    pub(super) fn debug_lines(&self) -> Vec<(String, bool)> {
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
        debug
    }

    /// The weapons list, top right.
    pub(super) fn weapon_lines(&self) -> Vec<(String, bool)> {
        // the weapons list (top right): the active group and its mode, every group's own mode, then each weapon with the groups it is in;
        // the weapons of the active group are bright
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
            let used: Vec<String> = (0..pixbots_sim::GROUP_COUNT).filter(|k| counts[*k] > 0).map(|k| format!("{} {}", k + 1, modes[k].name())).collect();
            if used.len() > 1 {
                v.push((used.join("  "), false));
            }
            for mt in mounts {
                let gs: String = (0..pixbots_sim::GROUP_COUNT).filter(|g| mt.groups >> g & 1 != 0).map(|g| (g + 1).to_string()).collect::<Vec<_>>().join(" ");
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
    }

    /// What the locked enemy is called on the screen.
    fn target_name(&self, t: &pixbots_sim::Locked) -> String {
        use pixbots_sim::vehicle::VehicleKind as V;
        match t.vehicle {
            Some(V::Tank) => "TANK".into(),
            Some(V::Helicopter) => "GUNSHIP".into(),
            Some(V::Bomber) => "BOMBER".into(),
            Some(V::Frigate) => "FRIGATE".into(),
            Some(V::Destroyer) => "DESTROYER".into(),
            Some(V::Cruiser) => "CRUISER".into(),
            Some(V::Battleship) => "BATTLESHIP".into(),
            Some(V::Carrier) => "CARRIER".into(),
            None => {
                let n = (t.kind as usize).wrapping_sub(1);
                let name = self.foes.roster.builds.get(n).map(|b| b.name.clone()).filter(|s| !s.is_empty());
                name.or_else(|| enemies::NAMES.get(n).map(|s| s.to_string())).unwrap_or_else(|| "ENEMY BOT".into()).to_uppercase()
            }
        }
    }

    /// What the hits felt like this frame.
    pub(super) fn feel_view(&self) -> renderer::FeelView {
        renderer::FeelView {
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
            target: self.world.locked().map(|t| (t, self.target_name(&t))),
            down: self.link.last_snap.as_ref().filter(|s| s.mechs.first().is_some_and(|m| m.dead)).map(|_| self.juice.hurt_report()).filter(|r| !r.is_empty()),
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
        }
    }

    /// The first wave's card of keys, until each has been used.
    pub(super) fn controls_card(&mut self) -> Vec<String> {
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
    }

    /// Tell the HUD what is new since the last frame.
    pub(super) fn feed_hud(&mut self, dt: Duration) {
        let controls_card = self.controls_card();
        let draft_cards = self.draft.offers.first().filter(|_| self.draft_open()).map(|o| draft::cards(&o.1, self.draft_keys())).unwrap_or_default();
        let draft_hover = self.draft_hover().filter(|_| !self.input.captured);
        if let Some(g) = self.gl.as_ref() {
            let (tiles, parts) = self.link.last_snap.as_ref().map_or((0, 0), |s| s.haul);
            let debug = self.debug_lines();
            g.scene.set_fire_groups(self.weapon_lines());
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
            g.scene.set_feel(self.feel_view());
            g.scene.set_loot_ui(hud::LootHud {
                haul: if tiles + parts > 0 || self.game_enabled { Some((tiles, parts)) } else { None },
                toasts: self.hud.toasts.clone(),
                debug,
                lesson: self.lesson_hud(),
                draft: draft_cards,
                draft_hover,
                controls_card,
            });
            let alpha = self.frank.note.as_ref().map(|n| (((FRANK_NOTE_SECONDS - n.1) / 1.5).clamp(0.0, 1.0), n.0.clone()));
            g.scene.set_note(alpha.map(|(a, t)| (t, a)));
        }
    }
}
