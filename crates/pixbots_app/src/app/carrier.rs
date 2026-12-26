//! Commanding a carrier: the command bar, orders, launches and the set-up screen.

use crate::*;

impl App {
    fn carrier_kind_label(kind: pixbots_sim::vehicle::VehicleKind) -> (&'static str, &'static str, [f32; 3]) {
        use pixbots_sim::vehicle::VehicleKind;
        match kind {
            VehicleKind::Helicopter => ("GUNSHIP", "HELI", [0.95, 0.72, 0.25]),
            VehicleKind::Bomber => ("FIGHTER-BOMBER", "BOMB", [1.0, 0.42, 0.28]),
            VehicleKind::Tank => ("TANK", "TANK", [0.55, 0.85, 0.45]),
            VehicleKind::Frigate => ("FRIGATE", "FRIG", [0.35, 0.78, 0.98]),
            VehicleKind::Destroyer => ("DESTROYER", "DEST", [0.35, 0.65, 1.0]),
            VehicleKind::Cruiser => ("CRUISER", "CRUS", [0.45, 0.55, 1.0]),
            VehicleKind::Battleship => ("BATTLESHIP", "BB", [0.65, 0.45, 1.0]),
            VehicleKind::Carrier => ("CARRIER", "CV", [0.85, 0.85, 0.9]),
        }
    }

    pub(crate) fn carrier_setup_view(&self) -> hud::CarrierSetupView {
        use pixbots_build::vehicle_bay::{self, LAND_AIR_KINDS, NAVAL_KINDS, SQUAD_ROLES};
        let mut slots = Vec::with_capacity(5);
        let rname = self.carrier_cfg.squad_role_name().to_uppercase();
        slots.push(hud::CarrierSetupSlot {
            title: "BOT SQUAD".to_string(),
            unit_name: rname.clone(),
            unit_tag: rname.chars().take(4).collect(),
            stats_line: "LAND CAPTURE SQUAD".to_string(),
            color: [0.40, 0.88, 0.92],
            selected: self.carrier_selected_slot == 0,
            hovered: self.carrier_hover_slot == Some(0),
            configurable: false,
            dropdown_open: self.carrier_dropdown_slot == Some(0),
            options: SQUAD_ROLES.iter().map(|s| s.to_uppercase()).collect(),
        });
        for i in 0..3usize {
            let vs = &self.carrier_cfg.land_air[i];
            let (name, tag, col) = Self::carrier_kind_label(vs.kind);
            let dmg = vehicle_bay::vehicle_shot(&vs.loadout).map_or(0.0, |s| s.damage);
            slots.push(hud::CarrierSetupSlot {
                title: format!("VEHICLE {}", i + 1),
                unit_name: name.to_string(),
                unit_tag: tag.to_string(),
                stats_line: format!("{} HEXES  •  {:.0} DMG", vs.loadout.hexes.len(), dmg),
                color: col,
                selected: self.carrier_selected_slot == i + 1,
                hovered: self.carrier_hover_slot == Some(i + 1),
                configurable: true,
                dropdown_open: self.carrier_dropdown_slot == Some(i + 1),
                options: LAND_AIR_KINDS.iter().map(|k| Self::carrier_kind_label(*k).0.to_string()).collect(),
            });
        }
        let nv = &self.carrier_cfg.naval;
        let (nname, ntag, ncol) = Self::carrier_kind_label(nv.kind);
        let ndmg = vehicle_bay::vehicle_shot(&nv.loadout).map_or(0.0, |s| s.damage);
        slots.push(hud::CarrierSetupSlot {
            title: "AQUATIC UNIT".to_string(),
            unit_name: nname.to_string(),
            unit_tag: ntag.to_string(),
            stats_line: format!("{} HEXES  •  {:.0} DMG", nv.loadout.hexes.len(), ndmg),
            color: ncol,
            selected: self.carrier_selected_slot == 4,
            hovered: self.carrier_hover_slot == Some(4),
            configurable: true,
            dropdown_open: self.carrier_dropdown_slot == Some(4),
            options: NAVAL_KINDS.iter().map(|k| Self::carrier_kind_label(*k).0.to_string()).collect(),
        });
        hud::CarrierSetupView {
            slots,
            hint: "CLICK DROPDOWN TO PICK UNIT   •   B CONFIGURE HEX GRID (NO NUCLEAR/VORTEX)   •   ENTER LAUNCH".to_string(),
        }
    }

    pub(crate) fn open_carrier_grid(&mut self, slot: usize) {
        let Some(vs) = self.carrier_cfg.vehicle_slot(slot) else { return };
        let b = pixbots_build::Build { name: vs.loadout.name.clone(), parts: vec![vs.loadout.clone()] };
        let mut s = garage::Session::new(b);
        s.show_flow = load_show_flow();
        s.tab = pixbots_build::BodySlot::Torso;
        self.carrier_stash = self.session.take();
        self.flat_popup = None;
        self.session = Some(s);
        self.carrier_editing_slot = Some(slot);
        self.carrier_dropdown_slot = None;
        self.garage = true;
        self.garage_u = 1.0;
        self.flat2d = true;
        self.want_capture = false;
        self.set_capture(false);
        self.toasts.push(("CONFIGURING VEHICLE HEX GRID — B OR DONE TO SAVE (NO NUCLEAR/VORTEX)".to_string(), 3, 0.0));
    }

    fn is_carrier_game(&self) -> bool {
        self.args.carrier_mode || self.lan.as_ref().is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier))
    }

    pub(crate) fn is_piloting_carrier(&self) -> bool {
        let Some(pixbots_sim::RtsPilot::Vehicle(vid)) = self.world.rts_pilot() else { return false };
        self.world.vehicles().iter().any(|v| v.id == vid && v.team == 0 && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier)
    }

    pub(crate) fn carrier_ui_active(&self) -> bool {
        self.is_carrier_game()
            && (self.world.rts_pilot().is_none() || self.is_piloting_carrier())
            && !self.carrier_setup_open
            && !self.in_garage()
            && self.menu.is_none()
            && self.cutscene.is_none()
            && !self.editing()
            && self.carrier_editing_slot.is_none()
    }

    pub(crate) fn carrier_command_cursor(&self) -> bool {
        self.carrier_ui_active() && (self.world.rts_pilot().is_none() || !self.want_capture)
    }

    /// A click on the command bar does that command and nothing else on the table under it.
    pub(crate) fn carrier_bar_click(&mut self) -> bool {
        use winit::keyboard::KeyCode as K;
        const CARRIER_KEYS: [K; 9] = [K::KeyQ, K::KeyW, K::KeyE, K::KeyR, K::KeyT, K::KeyF, K::KeyA, K::KeyP, K::KeyV];
        let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) else { return false };
        let s = hud::ui_scale(h);
        let (x, y) = (self.mouse_px[0] / s, self.mouse_px[1] / s);
        let rects = hud::carrier_bar_rects(w / s, h / s, CARRIER_KEYS.len());
        let Some(i) = rects.iter().position(|r| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]) else { return false };
        let k = CARRIER_KEYS[i];
        if matches!(k, K::KeyA | K::KeyP) {
            self.carrier_order_key(k);
        } else {
            self.carrier_command(k);
        }
        true
    }

    /// The left button came up over the battlefield: a drag boxes every unit of yours inside it, a click picks the one nearest.
    /// Holding Shift adds/toggles units to build a mixed group of vehicles and bots.
    pub(crate) fn carrier_select_release(&mut self) {
        let Some(from) = self.rts_press.take() else { return };
        let to = self.mouse_px;
        let Some(g) = self.gl.as_ref() else { return };
        let boxed = (to[0] - from[0]).abs().max((to[1] - from[1]).abs()) > 8.0;
        let within = |p: [f32; 2]| p[0] >= from[0].min(to[0]) && p[0] <= from[0].max(to[0]) && p[1] >= from[1].min(to[1]) && p[1] <= from[1].max(to[1]);
        let at = g.scene.screen_to_ground(to, g.size);
        let squad = self.world.mechs().iter().enumerate().skip(1).filter(|(_, m)| m.team == 0 && !m.dead);
        let mine = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.team == 0 && v.alive);
        if boxed {
            let boxed_squad: Vec<usize> = squad.filter(|(_, m)| g.scene.ground_to_screen(m.pos, g.size).is_some_and(within)).map(|(i, _)| i).collect();
            let boxed_veh: Vec<usize> = mine.filter(|(_, v)| g.scene.ground_to_screen(v.pos, g.size).is_some_and(within)).map(|(i, _)| i).collect();
            if self.shift_down {
                for i in boxed_squad {
                    if !self.rts_squad_sel.contains(&i) {
                        self.rts_squad_sel.push(i);
                    }
                }
                for i in boxed_veh {
                    if !self.rts_selected.contains(&i) {
                        self.rts_selected.push(i);
                    }
                }
            } else {
                self.rts_squad_sel = boxed_squad;
                self.rts_selected = boxed_veh;
            }
        } else if let Some(at) = at {
            let best_bot = squad
                .map(|(i, m)| (i, (m.pos[0] - at[0]).hypot(m.pos[2] - at[1])))
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let best_veh = mine
                .map(|(i, v)| (i, (v.pos[0] - at[0]).hypot(v.pos[2] - at[1])))
                .filter(|(_, d)| *d <= 45.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            enum Pick { Bot(usize), Veh(usize), None }
            let pick = match (best_bot, best_veh) {
                (Some((bi, bd)), Some((vi, vd))) => if bd <= vd { Pick::Bot(bi) } else { Pick::Veh(vi) },
                (Some((bi, _)), None) => Pick::Bot(bi),
                (None, Some((vi, _))) => Pick::Veh(vi),
                (None, None) => Pick::None,
            };
            if self.shift_down {
                match pick {
                    Pick::Bot(bi) => {
                        if let Some(p) = self.rts_squad_sel.iter().position(|&x| x == bi) {
                            self.rts_squad_sel.remove(p);
                        } else {
                            self.rts_squad_sel.push(bi);
                        }
                    }
                    Pick::Veh(vi) => {
                        if let Some(p) = self.rts_selected.iter().position(|&x| x == vi) {
                            self.rts_selected.remove(p);
                        } else {
                            self.rts_selected.push(vi);
                        }
                    }
                    Pick::None => {}
                }
            } else {
                match pick {
                    Pick::Bot(bi) => {
                        self.rts_squad_sel = vec![bi];
                        self.rts_selected.clear();
                    }
                    Pick::Veh(vi) => {
                        self.rts_selected = vec![vi];
                        self.rts_squad_sel.clear();
                    }
                    Pick::None => {
                        self.rts_squad_sel.clear();
                        self.rts_selected.clear();
                    }
                }
            }
        }
    }

    /// A click on the minimap moves the view there. True if the click was on it.
    pub(crate) fn carrier_minimap_click(&mut self) -> bool {
        let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) else { return false };
        let s = hud::ui_scale(h);
        let [x, y, bw, bh] = hud::minimap_rect(w / s);
        let p = [self.mouse_px[0] / s, self.mouse_px[1] / s];
        let Some(half) = self.last_snap.as_ref().map(|sn| sn.extents) else { return false };
        if p[0] < x || p[0] > x + bw || p[1] < y || p[1] > y + bh {
            return false;
        }
        self.rts_pan = [((p[0] - x) / bw * 2.0 - 1.0) * half[0], ((p[1] - y) / bh * 2.0 - 1.0) * half[1]];
        true
    }

    /// Send the selection to `pos` (with nothing selected, every aircraft).
    pub(crate) fn carrier_order(&mut self, pos: [f32; 2], attack: bool) {
        self.rts_mark = Some((pos, self.clock));
        if self.rts_selected.is_empty() && self.rts_squad_sel.is_empty() {
            return self.world.order_all_aircraft(pos);
        }
        for &idx in &self.rts_selected {
            if attack {
                self.world.attack_move_vehicle(idx, pos);
            } else {
                self.world.order_vehicle(idx, pos);
            }
        }
        for (k, &i) in self.rts_squad_sel.iter().enumerate() {
            // a little apart, so they do not all walk to the one spot
            self.world.order_squad(i, Some([pos[0] + (k % 3) as f32 * 14.0, pos[1] + (k / 3) as f32 * 14.0]), attack);
        }
    }

    /// Set a patrol route between each selected unit's current position and `pos`.
    pub(crate) fn carrier_patrol(&mut self, pos: [f32; 2]) {
        self.rts_mark = Some((pos, self.clock));
        if self.rts_selected.is_empty() && self.rts_squad_sel.is_empty() {
            self.toasts.push(("CARRIER: SELECT A UNIT FIRST".to_string(), 2, 0.0));
            return;
        }
        for &idx in &self.rts_selected {
            if let Some(a) = self.world.vehicles().get(idx).map(|v| [v.pos[0], v.pos[2]]) {
                self.world.patrol_vehicle(idx, a, pos);
            }
        }
        for (k, &i) in self.rts_squad_sel.iter().enumerate() {
            if let Some(a) = self.world.mechs().get(i).map(|m| [m.pos[0], m.pos[2]]) {
                let b = [pos[0] + (k % 3) as f32 * 14.0, pos[1] + (k / 3) as f32 * 14.0];
                self.world.patrol_squad(i, a, b);
            }
        }
        self.toasts.push(("CARRIER: PATROL ROUTE SET".to_string(), 2, 0.0));
    }

    /// Right-click: if an enemy is under `pos`, issue a target order; otherwise move.
    pub(crate) fn carrier_right_click(&mut self, pos: [f32; 2]) {
        let enemy_veh = self.world.vehicles().iter()
            .filter(|v| v.team != 0 && v.alive)
            .map(|v| (v.id, [v.pos[0], v.pos[2]], (v.pos[0] - pos[0]).hypot(v.pos[2] - pos[1])))
            .filter(|(_, _, d)| *d <= 50.0)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let enemy_bot = self.world.mechs().iter().enumerate()
            .filter(|(_, m)| m.team != 0 && !m.dead)
            .map(|(i, m)| (i, [m.pos[0], m.pos[2]], (m.pos[0] - pos[0]).hypot(m.pos[2] - pos[1])))
            .filter(|(_, _, d)| *d <= 35.0)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let target = match (enemy_veh, enemy_bot) {
            (Some((vid, vp, vd)), Some((mi, mp, md))) => if vd <= md {
                Some((pixbots_sim::RtsTarget::Vehicle(vid), vp))
            } else {
                Some((pixbots_sim::RtsTarget::Mech(mi), mp))
            },
            (Some((vid, vp, _)), None) => Some((pixbots_sim::RtsTarget::Vehicle(vid), vp)),
            (None, Some((mi, mp, _))) => Some((pixbots_sim::RtsTarget::Mech(mi), mp)),
            (None, None) => None,
        };
        if let Some((t, tp)) = target {
            self.rts_mark = Some((tp, self.clock));
            if self.rts_selected.is_empty() && self.rts_squad_sel.is_empty() {
                self.toasts.push(("CARRIER: SELECT A UNIT TO TARGET".to_string(), 2, 0.0));
                return;
            }
            for &idx in &self.rts_selected {
                self.world.target_vehicle(idx, t);
            }
            for &i in &self.rts_squad_sel {
                self.world.target_squad(i, t);
            }
            self.toasts.push(("CARRIER: TARGETING ENEMY".to_string(), 2, 0.0));
        } else {
            self.carrier_order(pos, false);
        }
    }

    /// The strategic view's order keys: A attack-move (Ctrl+A select all), P patrol, S hold, 1..9 control groups (Ctrl sets, a second tap looks there).
    pub(crate) fn carrier_order_key(&mut self, code: winit::keyboard::KeyCode) -> bool {
        use winit::keyboard::KeyCode as K;
        const NUMBERS: [K; 9] = [K::Digit1, K::Digit2, K::Digit3, K::Digit4, K::Digit5, K::Digit6, K::Digit7, K::Digit8, K::Digit9];
        let none = self.rts_selected.is_empty() && self.rts_squad_sel.is_empty();
        if code == K::KeyA && self.ctrl_down {
            self.rts_selected = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.team == 0 && v.alive).map(|(i, _)| i).collect();
            self.rts_squad_sel = self.world.mechs().iter().enumerate().skip(1).filter(|(_, m)| m.team == 0 && !m.dead).map(|(i, _)| i).collect();
            self.toasts.push((format!("CARRIER: SELECTED ALL ({} VEHICLES, {} BOTS)", self.rts_selected.len(), self.rts_squad_sel.len()), 2, 0.0));
        } else if code == K::KeyA {
            if none {
                self.toasts.push(("CARRIER: SELECT A UNIT FIRST".to_string(), 2, 0.0));
            } else {
                self.rts_patrol = false;
                self.rts_attack = !self.rts_attack;
            }
        } else if code == K::KeyP {
            if none {
                self.toasts.push(("CARRIER: SELECT A UNIT FIRST".to_string(), 2, 0.0));
            } else {
                self.rts_attack = false;
                self.rts_patrol = !self.rts_patrol;
            }
        } else if code == K::KeyS {
            self.rts_attack = false;
            self.rts_patrol = false;
            for &i in &self.rts_selected {
                self.world.hold_vehicle(i);
            }
            for &i in &self.rts_squad_sel {
                self.world.order_squad(i, None, false);
            }
        } else if let Some(n) = NUMBERS.iter().position(|k| *k == code) {
            if self.ctrl_down {
                let ids = self.rts_selected.iter().filter_map(|i| self.world.vehicles().get(*i).map(|v| v.id)).collect();
                self.rts_groups[n] = (ids, self.rts_squad_sel.clone());
                self.toasts.push((format!("CARRIER: GROUP {} SET", n + 1), 2, 0.0));
            } else {
                let (ids, squad) = self.rts_groups[n].clone();
                self.rts_selected = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.alive && ids.contains(&v.id)).map(|(i, _)| i).collect();
                self.rts_squad_sel = squad.into_iter().filter(|i| self.world.mechs().get(*i).is_some_and(|m| m.team == 0 && !m.dead)).collect();
                if self.world.rts_pilot().is_none() && self.rts_tap.0 == n && self.clock - self.rts_tap.1 < 0.4 {
                    let first = self.rts_selected.first().and_then(|i| self.world.vehicles().get(*i).map(|v| v.pos)).or_else(|| self.rts_squad_sel.first().map(|i| self.world.mechs()[*i].pos));
                    if let Some(p) = first {
                        self.rts_pan = [p[0], p[2]];
                    }
                }
                self.rts_tap = (n, self.clock);
            }
        } else {
            return false;
        }
        true
    }

    /// A carrier command, from its key or its button on the bar: true if `code` was one.
    pub(crate) fn carrier_command(&mut self, code: winit::keyboard::KeyCode) -> bool {
        if code == winit::keyboard::KeyCode::KeyV {
                            if self.world.rts_pilot().is_some() {
                                self.world.pilot_unit(None);
                                self.want_capture = false;
                                self.set_capture(false);
                                self.rts_pan_keys = [false; 4];
                                self.toasts.push(("CARRIER: RETURNED TO STRATEGIC VIEW".to_string(), 2, 0.0));
                            } else {
                                let pick = self.rts_selected.first().copied().or_else(|| {
                                    self.world.vehicles().iter().position(|v| v.team == 0 && v.alive && v.kind != pixbots_sim::vehicle::VehicleKind::Carrier)
                                }).or_else(|| {
                                    self.world.vehicles().iter().position(|v| v.team == 0 && v.alive)
                                });
                                if let Some(idx) = pick {
                                    if self.world.pilot_vehicle_by_index(idx) {
                                        self.rts_pan_keys = [false; 4];
                                        self.want_capture = true;
                                        self.set_capture(true);
                                        let kind = self.world.vehicles().get(idx).map(|v| v.kind);
                                        let how = match kind {
                                            Some(pixbots_sim::vehicle::VehicleKind::Battleship) => "BATTLESHIP — W/S ENGINES, A/D HELM, Q/E OR MOUSE TRAIN THE GUNS, LOOK UP FOR RANGE, L-CLICK SALVO, V EXIT",
                                            Some(pixbots_sim::vehicle::VehicleKind::Carrier) => "PILOTING CARRIER — W/S ENGINES, A/D HELM, L-CLICK FIRE, C COMMAND CURSOR, F1-F5 LAUNCH, V EXIT",
                                            _ => "PILOTING UNIT — WASD MOVE, MOUSE AIM, L-CLICK FIRE, V EXIT",
                                        };
                                        self.toasts.push((how.to_string(), 3, 0.0));
                                    }
                                } else if let Some(mi) = self.world.mechs().iter().enumerate().skip(1).find(|(_, m)| m.team == 0 && !m.dead).map(|(i, _)| i) {
                                    if self.world.pilot_mech(mi) {
                                        self.rts_pan_keys = [false; 4];
                                        self.want_capture = true;
                                        self.set_capture(true);
                                        self.toasts.push(("PILOTING SQUAD BOT — WASD MOVE, MOUSE AIM, L-CLICK FIRE, V EXIT".to_string(), 3, 0.0));
                                    }
                                } else {
                                    self.toasts.push(("CARRIER: NO UNIT TO PILOT".to_string(), 2, 0.0));
                                }
                            }
                            return true;
        }
        if self.is_piloting_carrier() {
            if code == winit::keyboard::KeyCode::KeyC {
                self.want_capture = !self.want_capture;
                let on = self.want_capture;
                self.set_capture(on);
                self.rts_attack = false;
                self.rts_patrol = false;
                self.toasts.push((if on { "CARRIER: HELM & GUNS" } else { "CARRIER: COMMAND CURSOR (C TO RETURN TO HELM)" }.to_string(), 2, 0.0));
                return true;
            }
            let mapped = match code {
                winit::keyboard::KeyCode::F1 => Some(winit::keyboard::KeyCode::KeyQ),
                winit::keyboard::KeyCode::F2 => Some(winit::keyboard::KeyCode::KeyW),
                winit::keyboard::KeyCode::F3 => Some(winit::keyboard::KeyCode::KeyE),
                winit::keyboard::KeyCode::F4 => Some(winit::keyboard::KeyCode::KeyR),
                winit::keyboard::KeyCode::F5 => Some(winit::keyboard::KeyCode::KeyT),
                _ => None,
            };
            if let Some(m) = mapped {
                return self.carrier_launch_key(m);
            }
            if self.want_capture {
                return false;
            }
        } else if self.world.rts_pilot().is_some() {
            return false;
        }
        self.carrier_launch_key(code)
    }

    fn carrier_launch_key(&mut self, code: winit::keyboard::KeyCode) -> bool {
        match code {
                                winit::keyboard::KeyCode::KeyQ => {
                                    match self.world.launch_carrier_slot(0) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.land_air[0].kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyW => {
                                    match self.world.launch_carrier_slot(1) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.land_air[1].kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyE => {
                                    match self.world.launch_carrier_slot(2) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.land_air[2].kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyR => {
                                    match self.world.launch_capture_squad() {
                                        Ok(_) => self.toasts.push((format!("CARRIER: DEPLOYED {} SQUAD", self.carrier_cfg.squad_role_name().to_uppercase()), 2, 0.0)),
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyT => {
                                    match self.world.launch_carrier_slot(3) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.naval.kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyC => {
                                    self.rts_squad_sel.clear();
                                    self.rts_selected = self.world.vehicles().iter().enumerate()
                                        .filter(|(_, v)| v.team == 0 && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier)
                                        .map(|(i, _)| i)
                                        .collect();
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyF => {
                                    self.rts_squad_sel.clear();
                                    self.rts_selected = self.world.vehicles().iter().enumerate()
                                        .filter(|(_, v)| v.team == 0 && v.alive && matches!(v.kind, pixbots_sim::vehicle::VehicleKind::Helicopter | pixbots_sim::vehicle::VehicleKind::Bomber))
                                        .map(|(i, _)| i)
                                        .collect();
                                    self.toasts.push((format!("CARRIER: SELECTED {} AIRCRAFT", self.rts_selected.len()), 2, 0.0));
                                    return true;
                                }
            _ => false,
        }
    }

    /// What the command bar offers, in the order of the keys in `carrier_bar_click`.
    pub(crate) fn carrier_bar_view(&self) -> hud::CarrierBarView {
        let supply = self.world.rts_resources()[0];
        let hp = |team: u8| self.world.vehicles().iter().find(|v| v.team == team && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier).map_or(0.0, |v| v.hp / v.max_hp * 100.0);
        let name = |k| Self::carrier_kind_label(k).1;
        let c = &self.carrier_cfg;
        // each button says its price, and is lit only when the launch would go through
        let offer = |key: &str, slot: usize, label: &str| {
            let (cost, why) = self.world.carrier_slot_offer(slot);
            let note = match why {
                Some("wing full") => " (WING FULL)".to_string(),
                Some("reloading") => " (DECK BUSY)".to_string(),
                _ => format!(" {cost:.0}"),
            };
            (format!("{key} {label}{note}"), why.is_none())
        };
        let mut buttons: Vec<(String, bool)> = (0..3).map(|i| offer(["Q", "W", "E"][i], i, &name(c.land_air[i].kind))).collect();
        let squad = pixbots_sim::world::RTS_COST_SQUAD;
        buttons.push((format!("R SQUAD {squad:.0}"), supply >= squad));
        buttons.push(offer("T", 3, &name(c.naval.kind)));
        buttons.push(("F ALL AIRCRAFT".to_string(), true));
        buttons.push(("A ATK-MOVE".to_string(), !self.rts_selected.is_empty() || !self.rts_squad_sel.is_empty()));
        buttons.push(("P PATROL".to_string(), !self.rts_selected.is_empty() || !self.rts_squad_sel.is_empty()));
        buttons.push((if self.world.rts_pilot().is_some() { "V EXIT".to_string() } else { "V PILOT".to_string() }, true));
        let result = self.last_snap.as_ref().and_then(|s| s.game.match_won);
        let top = match result {
            Some(true) => "VICTORY!  THE ENEMY CARRIER IS SUNK.  ENTER FOR ANOTHER BATTLE".to_string(),
            Some(false) => "DEFEAT.  YOUR CARRIER IS SUNK.  ENTER FOR ANOTHER BATTLE".to_string(),
            None => format!("SUPPLY {supply:.0}   YOUR CARRIER {:.0}%   ENEMY CARRIER {:.0}%   SINK THEIRS, KEEP YOURS", hp(0), hp(1)),
        };
        let scale = self.gl.as_ref().map_or(1.0, |g| hud::ui_scale(g.size.1 as f32));
        let drag = self.rts_press.filter(|p| (p[0] - self.mouse_px[0]).abs().max((p[1] - self.mouse_px[1]).abs()) > 8.0).map(|p| {
            [p[0].min(self.mouse_px[0]) / scale, p[1].min(self.mouse_px[1]) / scale, (p[0] - self.mouse_px[0]).abs() / scale, (p[1] - self.mouse_px[1]).abs() / scale]
        });
        let mark = self.rts_mark.filter(|(_, t)| self.clock - t < 1.2).and_then(|(at, _)| {
            let g = self.gl.as_ref()?;
            g.scene.ground_to_screen([at[0], 0.0, at[1]], g.size).map(|p| [p[0] / scale, p[1] / scale])
        });
        let picked = self.rts_squad_sel.iter().filter_map(|i| {
            let g = self.gl.as_ref()?;
            let m = self.world.mechs().get(*i).filter(|m| !m.dead)?;
            g.scene.ground_to_screen(m.pos, g.size).map(|p| [p[0] / scale, p[1] / scale])
        }).collect();
        let help = if self.rts_attack {
            "ATTACK-MOVE: CLICK WHERE TO GO   (RIGHT-CLICK OR A AGAIN TO CANCEL)".to_string()
        } else if self.rts_patrol {
            "PATROL: CLICK ENDPOINT TO PATROL TO   (RIGHT-CLICK OR P AGAIN TO CANCEL)".to_string()
        } else if self.is_piloting_carrier() {
            if self.want_capture {
                "CARRIER HELM: W/S ENGINES  A/D HELM  L-CLICK FIRE  C COMMAND CURSOR  F1-F5 LAUNCH  CTRL+1-9 GROUP  1-9 RECALL  V EXIT".to_string()
            } else {
                "COMMAND CURSOR: DRAG/SHIFT SELECT  R-CLICK MOVE/TARGET  A ATK-MOVE  P PATROL  S HOLD  X FREE  C HELM  V EXIT".to_string()
            }
        } else {
            "DRAG/SHIFT SELECT  CTRL+A ALL  R-CLICK MOVE/TARGET  A ATK-MOVE  P PATROL  S HOLD  X FREE  CTRL+1-9 GROUP  C CARRIER  WHEEL ZOOM".to_string()
        };
        hud::CarrierBarView {
            picked,
            lines: vec![top, help],
            buttons,
            drag,
            mark,
        }
    }

    /// Put the commander's view over the player's own carrier (the table is far wider than the screen).
    fn look_at_own_carrier(&mut self) {
        if let Some(v) = self.world.vehicles().iter().find(|v| v.team == 0 && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier) {
            self.rts_pan = [v.pos[0], v.pos[2]];
        }
    }

    pub(crate) fn apply_carrier_setup(&mut self) {
        use pixbots_build::vehicle_bay;
        let slots = [
            (self.carrier_cfg.land_air[0].kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.land_air[0].loadout)),
            (self.carrier_cfg.land_air[1].kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.land_air[1].loadout)),
            (self.carrier_cfg.land_air[2].kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.land_air[2].loadout)),
            (self.carrier_cfg.naval.kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.naval.loadout)),
        ];
        let role = self.carrier_cfg.squad_role_name();
        let squad = self.roster.roles.iter().position(|r| *r == role).and_then(|ri| {
            self.roster.templates.get(ri).map(|t| (t.spec.clone(), t.mounts.clone(), t.mobility))
        });
        self.world.set_carrier_loadouts(slots, squad);
        self.carrier_setup_open = false;
        self.carrier_dropdown_slot = None;
        self.world.set_wave_hold(false);
        self.toasts.push((format!("FLEET READY: {} SQUAD — 1/2/3 VEHICLES, 4 SQUAD, 5 SHIP, V PILOT", role.to_uppercase()), 3, 0.0));
        self.look_at_own_carrier();
    }

    pub(crate) fn carrier_setup_click(&mut self, px: f32, py: f32) {
        let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) else { return };
        let s = hud::ui_scale(h);
        let (ux, uy) = (px / s, py / s);
        let (rects, launch_rect) = hud::carrier_setup_rects(w / s, h / s, 5);
        let hit = |r: [f32; 4]| ux >= r[0] && ux <= r[0] + r[2] && uy >= r[1] && uy <= r[1] + r[3];
        if let Some(ds) = self.carrier_dropdown_slot {
            if let Some(r) = rects.get(ds) {
                let n_opts = match ds {
                    0 => pixbots_build::vehicle_bay::SQUAD_ROLES.len(),
                    1..=3 => pixbots_build::vehicle_bay::LAND_AIR_KINDS.len(),
                    _ => pixbots_build::vehicle_bay::NAVAL_KINDS.len(),
                };
                for oi in 0..n_opts {
                    let orect = hud::carrier_dropdown_option_rect(r, oi, n_opts);
                    if hit(orect) {
                        match ds {
                            0 => self.carrier_cfg.squad_role = oi,
                            1..=3 => self.carrier_cfg.land_air[ds - 1].set_kind(pixbots_build::vehicle_bay::LAND_AIR_KINDS[oi]),
                            4 => self.carrier_cfg.naval.set_kind(pixbots_build::vehicle_bay::NAVAL_KINDS[oi]),
                            _ => {}
                        }
                        self.carrier_dropdown_slot = None;
                        self.carrier_selected_slot = ds;
                        return;
                    }
                }
            }
            self.carrier_dropdown_slot = None;
        }
        if hit(launch_rect) {
            self.apply_carrier_setup();
            return;
        }
        let step_slot = |cfg: &mut pixbots_build::vehicle_bay::CarrierConfig, slot: usize, delta: isize| {
            use pixbots_build::vehicle_bay::{LAND_AIR_KINDS, NAVAL_KINDS, SQUAD_ROLES};
            match slot {
                0 => {
                    let len = SQUAD_ROLES.len() as isize;
                    cfg.squad_role = ((cfg.squad_role as isize + delta).rem_euclid(len)) as usize;
                }
                1..=3 => {
                    let cur = cfg.land_air[slot - 1].kind;
                    let idx = LAND_AIR_KINDS.iter().position(|&k| k == cur).unwrap_or(0) as isize;
                    let next = ((idx + delta).rem_euclid(LAND_AIR_KINDS.len() as isize)) as usize;
                    cfg.land_air[slot - 1].set_kind(LAND_AIR_KINDS[next]);
                }
                4 => {
                    let cur = cfg.naval.kind;
                    let idx = NAVAL_KINDS.iter().position(|&k| k == cur).unwrap_or(0) as isize;
                    let next = ((idx + delta).rem_euclid(NAVAL_KINDS.len() as isize)) as usize;
                    cfg.naval.set_kind(NAVAL_KINDS[next]);
                }
                _ => {}
            }
        };
        for (i, r) in rects.iter().enumerate() {
            if i > 0 && hit(r.config) {
                self.carrier_selected_slot = i;
                self.open_carrier_grid(i);
                return;
            }
            if hit(r.prev_btn) {
                self.carrier_selected_slot = i;
                self.carrier_dropdown_slot = None;
                step_slot(&mut self.carrier_cfg, i, -1);
                return;
            }
            if hit(r.next_btn) {
                self.carrier_selected_slot = i;
                self.carrier_dropdown_slot = None;
                step_slot(&mut self.carrier_cfg, i, 1);
                return;
            }
            if hit(r.dropdown) {
                self.carrier_selected_slot = i;
                self.carrier_dropdown_slot = if self.carrier_dropdown_slot == Some(i) { None } else { Some(i) };
                return;
            }
            if hit(r.card) {
                self.carrier_selected_slot = i;
                return;
            }
        }
    }
}
