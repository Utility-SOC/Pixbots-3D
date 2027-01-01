//! What the HUD is told each frame, worked out from the sim's snapshot. No graphics, so it can be tested.

use super::*;

/// The power-ups held, and the line under them.
pub(super) fn powers(snap: &Snapshot, keys: &[String; 6]) -> Option<(Vec<(String, [f32; 3], bool)>, String)> {
    snap.powers.on.then(|| {
        let p = &snap.powers;
        let slots = p.held.iter().enumerate().map(|(i, k)| (k.name().to_string(), k.colour(), i == p.sel.min(p.held.len().saturating_sub(1)))).collect();
        let note = if p.held.is_empty() {
            format!("POWER-UPS: NONE  (THEY LAST TO WAVE {})", pixbots_sim::powerup::block_end(snap.game.wave))
        } else {
            format!("{} USE  {} NEXT  -  USE BY WAVE {}", keys[0], keys[1], pixbots_sim::powerup::block_end(snap.game.wave))
        };
        (slots, note)
    })
}

/// Everything running on the player's bot, good or bad, with the time left.
pub(super) fn chips(snap: &Snapshot, keys: &[String; 6]) -> Vec<(String, [f32; 3], f32, f32)> {
    {
        let mut c: Vec<(String, [f32; 3], f32, f32)> =
            snap.buffs.iter().map(|b| (b.kind.label().to_string(), zone_rgb(b.kind), b.left, pixbots_sim::zones::BUFF_SECONDS)).collect();
        // power-ups running
        for (k, left) in &snap.powers.active {
            c.push((k.name().to_string(), k.colour(), *left, k.seconds()));
        }
        if let Some(o) = snap.game.orders {
            let (label, col) =
                [("DRONES: FOLLOW", [0.5, 0.7, 0.9]), ("DRONES: GUARD", [0.9, 0.8, 0.3]), ("DRONES: ATTACK", [1.0, 0.45, 0.35])][o.min(2) as usize];
            c.push((format!("{label}  {}", keys[2]), col, 1.0, 1.0));
        }
        if let Some((on, ms, full)) = snap.game.cloak {
            let (left, full) = (ms as f32 / 1000.0, (full as f32 / 1000.0).max(0.1));
            if on {
                c.push(("CLOAKED".to_string(), [0.6, 0.55, 1.0], left, full));
            } else if left >= 1.0 {
                c.push((format!("CLOAK READY  {}", keys[3]), [0.5, 0.45, 0.9], left, full));
            } else {
                c.push(("CLOAK CHARGING".to_string(), [0.35, 0.32, 0.6], left, full));
            }
        }
        if let Some(charge) = snap.game.smoke {
            let k = charge as f32 / 1000.0;
            if k >= 1.0 {
                c.push((format!("SMOKE READY  {}", keys[4]), [0.75, 0.75, 0.7], 1.0, 1.0));
            } else {
                c.push(("SMOKE REFILLING".to_string(), [0.45, 0.45, 0.42], k, 1.0));
            }
        }
        if let Some((left, total)) = snap.game.heal {
            let total = total.max(1) as f32 / 60.0;
            if left == 0 {
                c.push((format!("HEAL READY  {}", keys[5]), [0.3, 1.0, 0.5], total, total));
            } else {
                c.push(("HEAL".to_string(), [0.2, 0.6, 0.35], left as f32 / 60.0, total));
            }
        }
        if let Some(st) = snap.statuses.first() {
            use pixbots_sim::status as s;
            for (on, label, col, full, left) in [
                (st.burning > 0.0, "BURNING", [1.0, 0.45, 0.15], s::BURN_SECONDS, st.burning),
                (st.poisoned > 0.0, "POISONED", [0.55, 0.9, 0.2], s::POISON_SECONDS, st.poisoned),
                (st.frozen > 0.0, "FROZEN", [0.5, 0.85, 1.0], s::FREEZE_SECONDS, st.frozen),
                (st.paralysed > 0.0, "PARALYSED", [1.0, 0.95, 0.3], s::PARALYSE_SECONDS, st.paralysed),
            ] {
                if on {
                    c.push((label.to_string(), col, left, full));
                }
            }
        }
        c
    }
}

/// The table from above, while fighting (or `always`): hidden bots stay off it.
pub(super) fn minimap(snap: &Snapshot, m: &pixbots_sim::MechState, always: bool) -> Option<crate::hud::Minimap> {
    if matches!(snap.game.phase, pixbots_sim::Phase::Fighting) || always {
        Some(crate::hud::Minimap {
            half: snap.extents,
            player: [m.pos[0], m.pos[2], m.torso_yaw],
            enemies: snap
                .mechs
                .iter()
                .filter(|e| {
                    e.team != m.team && !e.dead && !(e.stealth > 0.0 && (e.pos[0] - m.pos[0]).hypot(e.pos[2] - m.pos[2]) > pixbots_sim::ai::CLOAK_DETECT)
                })
                .map(|e| [e.pos[0], e.pos[2]])
                .chain(snap.vehicles.iter().filter(|v| v.team != 0 && v.alive).map(|v| [v.pos[0], v.pos[2]]))
                .collect(),
            friends: snap
                .vehicles
                .iter()
                .filter(|v| v.team == 0 && v.alive)
                .map(|v| [v.pos[0], v.pos[2]])
                .chain(snap.mechs.iter().skip(1).filter(|e| e.team == m.team && !e.dead).map(|e| [e.pos[0], e.pos[2]]))
                .collect(),
            zones: snap
                .zones
                .iter()
                .map(|z| {
                    let enemy = z.owner == pixbots_sim::zones::ZoneOwner::Enemy;
                    let col = if enemy { [1.0, 0.2, 0.18] } else { zone_rgb(z.buff) };
                    (z.centre, z.radius, col, if enemy { 1.0 } else { z.progress })
                })
                .collect(),
            target: None,
            marker: snap.extraction.and_then(|e| e.marker),
            vents: snap.vents.iter().map(|v| (v.pos, v.kind == pixbots_sim::vents::VentKind::Lava, v.phase != pixbots_sim::vents::Phase::Idle)).collect(),
        })
    } else {
        None
    }
}

/// Where the point `p` is on the screen (pixels), or a place near the edge toward it; the direction there from the middle; and whether it is in view.
fn way_to(vp: &Mat4, p: [f32; 3], (w, h): (f32, f32)) -> ([f32; 2], f32, bool) {
    let c = *vp * glam::Vec4::new(p[0], p[1], p[2], 1.0);
    // right of the eye is right on the screen, behind it too (it was mirrored: the arrow to a thing behind sent the player the long way round);
    // what is behind points down
    let (dx, dy) = (c.x, if c.w < 0.0 { -c.y.abs() } else { c.y });
    let on = c.w > 0.01 && dx.abs() < c.w * 0.92 && dy.abs() < c.w * 0.85;
    let len = dx.hypot(dy).max(1e-4);
    let (ux, uy) = (dx / len, dy / len);
    let at =
        if on { [(dx / c.w * 0.5 + 0.5) * w, (1.0 - (dy / c.w * 0.5 + 0.5)) * h] } else { [w * 0.5 + ux * (w * 0.5 - 60.0), h * 0.5 - uy * (h * 0.5 - 60.0)] };
    (at, (-uy).atan2(ux), on)
}

/// The locked enemy's marker.
pub(super) fn target(t: &pixbots_sim::Locked, name: &str, m: &pixbots_sim::MechState, vp: &Mat4, size: (f32, f32)) -> crate::hud::TargetHud {
    let (mut at, angle, on) = way_to(vp, t.pos, size);
    if !on {
        at[0] = at[0].clamp(size.0 * 0.13, size.0 * 0.87); // clear of the damage figure and the weapons list
    }
    // how large it looks: a point its own size above the middle, on the same screen
    let top = *vp * glam::Vec4::new(t.pos[0], t.pos[1] + t.size, t.pos[2], 1.0);
    let half = if top.w > 0.01 { (at[1] - (0.5 - top.y / top.w * 0.5) * size.1).abs() } else { 0.0 };
    crate::hud::TargetHud {
        at,
        half,
        arrow: (!on).then_some(angle),
        name: name.to_string(),
        dist: (t.pos[0] - m.pos[0]).hypot(t.pos[2] - m.pos[2]),
        left: t.left,
        missiles: t.missiles,
        doing: Vec::new(),
    }
}

/// The way to the extraction marker or the garage exit.
pub(super) fn extraction(snap: &Snapshot, m: &pixbots_sim::MechState, vp: &Mat4, (w, h): (f32, f32)) -> Option<crate::hud::ExtractHud> {
    match (snap.game.phase, snap.extraction) {
        (pixbots_sim::Phase::Fighting, Some(e)) | (pixbots_sim::Phase::Cleared, Some(e))
            if snap.game.phase == pixbots_sim::Phase::Fighting || snap.game.auto_next.is_some() =>
        {
            Some(crate::hud::ExtractHud {
                left: e.left,
                optional: snap.game.exit_open,
                arrow: e.marker.map(|mk| {
                    let (pos_px, angle, on) = way_to(vp, [mk[0], 0.0, mk[1]], (w, h));
                    (pos_px, angle, (m.pos[0] - mk[0]).hypot(m.pos[2] - mk[1]), on)
                }),
            })
        }
        _ => None,
    }
}

/// The capture ring the player is standing in.
pub(super) fn capture(snap: &Snapshot, m: &pixbots_sim::MechState) -> Option<(String, [f32; 3], f32)> {
    snap.zones.iter().find(|z| (m.pos[0] - z.centre[0]).hypot(m.pos[2] - z.centre[1]) <= z.radius).map(|z| {
        let verb = if z.owner == pixbots_sim::zones::ZoneOwner::Enemy { "RECAPTURING" } else { "CAPTURING" };
        let col = if z.owner == pixbots_sim::zones::ZoneOwner::Enemy { [1.0, 0.2, 0.18] } else { zone_rgb(z.buff) };
        (format!("{verb} {}", z.buff.label()), col, z.progress)
    })
}

/// The run while fighting: the wave, the score, the bot's health.
pub(super) fn run_status(snap: &Snapshot, m: &pixbots_sim::MechState) -> Option<GameHud> {
    if matches!(snap.game.phase, pixbots_sim::Phase::Fighting) {
        Some(GameHud {
            wave: snap.game.wave,
            enemies: snap.game.enemies_left,
            score: snap.game.score,
            integrity: m.integrity,
            regions: m.regions,
            lives: snap.game.lives,
            reboot: snap.game.reboot as f32 / 60.0,
            shield: snap.game.shield.map(|(l, f)| l as f32 / f.max(1) as f32),
            rule: if snap.game.rule == pixbots_sim::TableRule::Plain { None } else { Some((snap.game.rule.name(), snap.game.rule.blurb())) },
        })
    } else {
        None
    }
}

/// The big message between waves and at the end, and what to press.
pub(super) fn banner(snap: &Snapshot, garage_open: bool, commanding: bool) -> Option<(String, String)> {
    match snap.game.phase {
        pixbots_sim::Phase::Ready if !garage_open && !commanding => Some(("GARAGE".to_string(), "PRESS ENTER TO START WAVE 1".to_string())),
        pixbots_sim::Phase::Cleared if snap.game.auto_next.is_some() && garage_open => None, // (it lay over the grid of a garage opened in the breather)
        pixbots_sim::Phase::Cleared if snap.game.auto_next.is_some() => Some((
            format!("WAVE {} CLEARED", snap.game.wave),
            format!(
                "{}{}",
                if snap.game.pick_held {
                    "THE NEXT WAVE WAITS FOR YOUR CHOICE".to_string()
                } else {
                    format!("NEXT WAVE IN {}", snap.game.auto_next.unwrap_or(0).div_ceil(60))
                },
                if snap.game.exit_open { "   THE GARAGE EXIT IS OPEN (OPTIONAL)" } else { "" }
            ),
        )),
        pixbots_sim::Phase::Cleared if !garage_open => Some((
            format!("WAVE {} CLEARED", snap.game.wave),
            format!(
                "PRESS ENTER FOR WAVE {}{}{}",
                snap.game.wave + 1,
                if snap.game.next_rule == pixbots_sim::TableRule::Plain {
                    String::new()
                } else {
                    format!("   NEXT HOUSE RULE: {}", snap.game.next_rule.name())
                },
                if snap.game.next_extraction { "   EXTRACTION WAVE" } else { "" }
            ),
        )),
        pixbots_sim::Phase::GameOver => {
            Some(("CORE DESTROYED".to_string(), format!("WAVE {}  SCORE {}   PRESS ENTER TO RESTART", snap.game.wave, snap.game.score)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use pixbots_sim::Phase;

    fn keys() -> [String; 6] {
        ["G", "5", "N", "B", "CTRL", "Z"].map(String::from)
    }

    #[test]
    fn the_arrow_points_the_short_way_to_a_thing_behind() {
        // the eye at the origin looking north (-z), as the drive camera does
        let view = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let vp = glam::camera::rh::proj::opengl::perspective(1.0, 16.0 / 9.0, 1.0, 1000.0) * view;
        let at = |x: f32, z: f32| way_to(&vp, [x, 0.0, z], (1280.0, 720.0));
        assert!(at(0.0, -100.0).2, "straight ahead is in view");
        for z in [-20.0, 20.0, 100.0] {
            let ((r, _, on_r), (l, _, on_l)) = (at(90.0, z), at(-90.0, z));
            assert!(!on_r && !on_l && r[0] > 640.0 && l[0] < 640.0, "z {z}: right {r:?} left {l:?}");
        }
    }

    #[test]
    fn the_banner_says_what_to_press_between_waves() {
        let mut snap = pixbots_sim::World::new(1, 1).snapshot();
        assert_eq!(snap.game.phase, Phase::Ready);
        assert_eq!(banner(&snap, false, false).unwrap().0, "GARAGE");
        assert_eq!(banner(&snap, true, false), None, "the open garage has its own button");
        snap.game.phase = Phase::Cleared;
        snap.game.wave = 3;
        assert!(banner(&snap, false, false).unwrap().1.contains("WAVE 4"));
        snap.game.auto_next = Some(300);
        assert!(banner(&snap, false, false).unwrap().1.contains("NEXT WAVE IN 5"));
        assert_eq!(banner(&snap, true, false), None, "nothing over the grid of a garage opened in the breather");
        snap.game.pick_held = true;
        assert!(!banner(&snap, false, false).unwrap().1.contains("IN 5"), "no countdown while the draft waits");
        snap.game.auto_next = None;
        snap.game.phase = Phase::Fighting;
        assert_eq!(banner(&snap, false, false), None);
    }

    #[test]
    fn the_chips_name_the_players_own_keys() {
        let mut snap = pixbots_sim::World::new(1, 1).snapshot();
        assert!(chips(&snap, &keys()).is_empty());
        snap.game.cloak = Some((false, 5000, 5000));
        snap.game.heal = Some((0, 600));
        let c = chips(&snap, &keys());
        assert_eq!((c[0].0.as_str(), c[1].0.as_str()), ("CLOAK READY  B", "HEAL READY  Z"));
    }

    #[test]
    fn the_minimap_is_up_while_fighting_or_for_the_commander() {
        let snap = pixbots_sim::World::new(1, 1).snapshot();
        assert!(minimap(&snap, &snap.mechs[0], false).is_none());
        assert!(minimap(&snap, &snap.mechs[0], true).is_some());
    }
}
