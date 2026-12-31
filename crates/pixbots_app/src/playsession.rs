//! `--play-session`: the game with no window, played one JSON line at a time, so a coding agent can play a run and see what happens.
//!
//! Each line on stdin is one request; each answer is one line on stdout starting `PLAY ` and then JSON (the game's own log lines go to stdout
//! too, so a reader takes only the `PLAY ` lines). The world is the KPI bench's own (`kpi::bench_world`): the game's
//! systems, enemy roster and wave curve, on a throwaway save. Requests:
//! - `{"op":"new","build":"starter","seed":7,"difficulty":"medium"}`: a fresh run of a stock build or a share code, waiting before wave 1 (difficulty: easy, medium,
//!   spicy_medium, hard, spicy_hard, why)
//! - `{"op":"next_wave"}`: start the next wave (the confirm button)
//! - `{"op":"step","ticks":60,"do":"..."}`: advance up to 3600 ticks (60 s) doing one thing, then report what happened. `do` is one of:
//!   - `hold`: stand still
//!   - `autopilot`: the benches' pilot plays (sight, cover, walking round it)
//!   - `attack` with `"target":ID`: walk at and shoot that enemy with the AI's aiming (straight at it: no route round cover)
//!   - `move_to` with `"x":X,"z":Z`: walk there without shooting
//!   - `manual` with any of `throttle`, `strafe`, `turn` (-127..127), `aim_turn`, `aim_pitch` (milliradians a tick, -50..50) and the buttons
//!     `fire1`, `fire2`, `fire3`, `jump`, `brake`, `heal`, `cloak`, `smoke`, `target`, `target_near`, `target_back` (true or false)
//! - `{"op":"state"}`: the state without stepping
//!
//! Distances and bearings here are only reported, never fed back into the sim, so the platform maths is fine (the commands come from the
//! sim's own deterministic AI code). The state names what a player could see: a cloaked or smoked enemy is listed only within its detection range, as for the autopilot.
//! Bearings are degrees from where the bot aims, negative to the left. Ticks are 1/60 s.

use pixbots_sim::{command::*, Difficulty, PlayerCommand, World};
use serde_json::{json, Value};

/// What every reply line starts with.
pub const PREFIX: &str = "PLAY ";

/// The longest single step (60 s of game time).
pub const MAX_STEP: u32 = 3600;

pub struct Session {
    pub world: World,
    pub build: String,
    pub seed: u64,
}

/// One step's events, summed over its ticks.
#[derive(Default)]
struct Events {
    dealt: f32,
    hits: u32,
    taken: f32,
    kills: u32,
    wave_over: bool,
    died: bool,
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn deg(a: f32) -> f32 {
    (a.to_degrees() * 10.0).round() / 10.0
}

fn r1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn r3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

fn difficulty(name: &str) -> Option<Difficulty> {
    match name {
        "easy" => Some(Difficulty::Easy),
        "medium" => Some(Difficulty::Medium),
        "spicy_medium" => Some(Difficulty::SpicyMedium),
        "hard" => Some(Difficulty::Hard),
        "spicy_hard" => Some(Difficulty::SpicyHard),
        "why" => Some(Difficulty::WhyAreYou),
        _ => None,
    }
}

/// What a player could see of bot `j` from bot 0: a hidden one (cloak, smoke) only within its detection range.
fn visible(w: &pixbots_sim::Snapshot, j: usize) -> bool {
    let (me, o) = (&w.mechs[0], &w.mechs[j]);
    let d = (o.pos[0] - me.pos[0]).hypot(o.pos[2] - me.pos[2]);
    !(pixbots_sim::ai::hidden(o) && d > pixbots_sim::ai::detect_range(o))
}

impl Session {
    pub fn new(build_name: &str, seed: u64, diff: Difficulty, roster: &crate::enemies::Roster) -> Result<Session, String> {
        let build = crate::resolve_build(Some(build_name)).ok_or(format!("no build {build_name:?}"))?;
        let world = crate::kpi::bench_world(seed, &build, roster, diff, false, false);
        // (every answer names the build: a share code can be thousands of letters long)
        let name = if pixbots_build::share::looks_like_code(build_name) { "share code" } else { build_name };
        Ok(Session { world, build: name.to_string(), seed })
    }

    /// Player 0's commands go in with sequence 0, which the world never drops as stale, so they and the autopilot's can take turns.
    fn tick(&mut self, cmd: Option<PlayerCommand>, ev: &mut Events) {
        let before: Vec<bool> = self.world.snapshot().mechs.iter().map(|m| m.dead).collect();
        match cmd {
            Some(c) => self.world.tick(&[PlayerCommand { player: 0, seq: 0, ..c }]),
            None => self.world.tick(&[]),
        }
        let s = self.world.snapshot();
        for (b, hp, _) in &s.dealt {
            if *b != 0 {
                ev.dealt += hp;
                ev.hits += 1;
            }
        }
        ev.taken += s.taken.iter().map(|t| t.2).sum::<f32>();
        ev.kills +=
            s.mechs.iter().enumerate().skip(1).filter(|(j, m)| m.team != s.mechs[0].team && m.dead && !before.get(*j).copied().unwrap_or(true)).count() as u32;
        ev.died |= s.mechs[0].dead;
    }

    pub fn next_wave(&mut self) {
        let mut ev = Events::default();
        for b in [BTN_CONFIRM, 0] {
            self.tick(Some(PlayerCommand { buttons: b, ..Default::default() }), &mut ev);
        }
    }

    /// Advance `ticks` doing `what`. Errors are for bad requests; nothing has stepped then.
    pub fn step(&mut self, ticks: u32, req: &Value) -> Result<Value, String> {
        let ticks = ticks.clamp(1, MAX_STEP);
        let what = req.get("do").and_then(|v| v.as_str()).unwrap_or("hold");
        let int = |k: &str, lo: i64, hi: i64| req.get(k).and_then(|v| v.as_i64()).unwrap_or(0).clamp(lo, hi);
        let flag = |k: &str| req.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        let target = match what {
            "attack" => {
                let t = req.get("target").and_then(|v| v.as_u64()).ok_or("attack needs \"target\": an enemy id from the state")? as usize;
                let s = self.world.snapshot();
                if t == 0 || t >= s.mechs.len() || s.mechs[t].team == s.mechs[0].team {
                    return Err(format!("no enemy {t}"));
                }
                Some(t)
            }
            _ => None,
        };
        let goal = match what {
            "move_to" => {
                let x = req.get("x").and_then(|v| v.as_f64()).ok_or("move_to needs \"x\" and \"z\"")? as f32;
                let z = req.get("z").and_then(|v| v.as_f64()).ok_or("move_to needs \"x\" and \"z\"")? as f32;
                if !(x.is_finite() && z.is_finite()) {
                    return Err("x and z must be numbers".into());
                }
                Some([x, z])
            }
            _ => None,
        };
        let mut buttons = 0;
        for (k, b) in [
            ("fire1", BTN_FIRE_1),
            ("fire2", BTN_FIRE_2),
            ("fire3", BTN_FIRE_3),
            ("jump", BTN_JUMPJET),
            ("brake", BTN_BRAKE),
            ("heal", BTN_HEAL),
            ("cloak", BTN_CLOAK),
            ("smoke", BTN_SMOKE),
            ("target", BTN_TARGET),
            ("target_near", BTN_TARGET_NEAR),
            ("target_back", BTN_TARGET_BACK),
        ] {
            if flag(k) {
                buttons |= b;
            }
        }
        let manual = PlayerCommand {
            throttle: int("throttle", -127, 127) as i8,
            strafe: int("strafe", -127, 127) as i8,
            leg_turn: int("turn", -127, 127) as i8,
            torso_turn: int("aim_turn", -50, 50) as i16,
            torso_pitch: int("aim_pitch", -50, 50) as i16,
            buttons,
            ..Default::default()
        };
        if !matches!(what, "hold" | "autopilot" | "attack" | "move_to" | "manual") {
            return Err(format!("do: hold, autopilot, attack, move_to or manual, not {what:?}"));
        }
        let mut ev = Events::default();
        if what == "autopilot" {
            self.world.set_autopilot(Some(crate::kpi::autopilot()));
        }
        let mut done = 0;
        for _ in 0..ticks {
            let cmd = match what {
                "autopilot" => None,
                "hold" => Some(PlayerCommand::default()),
                "manual" => Some(manual),
                "attack" => {
                    let s = self.world.snapshot();
                    let Some(t) = target else { break };
                    if s.mechs[t].dead {
                        break;
                    }
                    Some(pixbots_sim::ai::command_vs(&s.mechs, 0, t, &crate::kpi::autopilot(), s.tick, (0.0, 0.0), 0, None))
                }
                _ => {
                    let s = self.world.snapshot();
                    let Some(g) = goal else { break };
                    if (s.mechs[0].pos[0] - g[0]).hypot(s.mechs[0].pos[2] - g[1]) < 5.0 {
                        break;
                    }
                    Some(pixbots_sim::ai::command_walk(&s.mechs, 0, g, 127, 0, None))
                }
            };
            self.tick(cmd, &mut ev);
            done += 1;
            let phase = self.world.snapshot().game.phase;
            if ev.died || (phase != pixbots_sim::Phase::Fighting && done > 5) {
                ev.wave_over = phase != pixbots_sim::Phase::Fighting;
                break;
            }
        }
        if what == "autopilot" {
            self.world.set_autopilot(None);
        }
        Ok(json!({
            "stepped_ticks": done,
            "events": { "damage_dealt": r1(ev.dealt), "hits_landed": ev.hits, "damage_taken": r1(ev.taken), "kills": ev.kills, "wave_over": ev.wave_over, "died": ev.died },
            "state": self.state(),
        }))
    }

    pub fn state(&self) -> Value {
        let s = self.world.snapshot();
        let me = &s.mechs[0];
        let mut enemies: Vec<(f32, Value)> = s
            .mechs
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(j, m)| !m.dead && m.team != me.team && visible(&s, *j))
            .map(|(j, m)| {
                let (dx, dz) = (m.pos[0] - me.pos[0], m.pos[2] - me.pos[2]);
                let d = dx.hypot(dz);
                let bearing = wrap(dx.atan2(-dz) - me.aim_yaw);
                (d, json!({ "id": j, "kind": m.kind, "x": r1(m.pos[0]), "z": r1(m.pos[2]), "distance": r1(d), "bearing_deg": deg(bearing), "integrity": r3(m.integrity), "hidden": pixbots_sim::ai::hidden(m) }))
            })
            .collect();
        enemies.sort_by(|a, b| a.0.total_cmp(&b.0));
        let g = &s.game;
        json!({
            "tick": s.tick,
            "seconds": r1(s.tick as f32 / pixbots_sim::TICK_HZ as f32),
            "wave": g.wave,
            "phase": format!("{:?}", g.phase),
            "lives": g.lives,
            "score": g.score,
            "kills": g.kills,
            "enemies_left": g.enemies_left,
            "table_half_extents": [r1(s.extents[0]), r1(s.extents[1])],
            "me": {
                "x": r1(me.pos[0]), "z": r1(me.pos[2]),
                "aim_deg": deg(wrap(me.aim_yaw)), "legs_deg": deg(wrap(me.leg_yaw)),
                "integrity": r3(me.integrity),
                "regions": me.regions.iter().map(|r| r3(*r)).collect::<Vec<_>>(),
                "shield": g.shield.map(|(now, full)| json!([now, full])),
                "dead": me.dead, "fuel": r3(me.fuel), "weapon": me.weapon,
            },
            "enemies": enemies.into_iter().take(16).map(|e| e.1).collect::<Vec<_>>(),
            "build": self.build,
            "seed": self.seed,
        })
    }
}

/// Answer one request line. Returns the reply and whether to stop.
pub fn handle(session: &mut Option<Session>, line: &str, roster: &crate::enemies::Roster) -> (Value, bool) {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return (json!({ "ok": false, "error": format!("not JSON: {e}") }), false),
    };
    let op = req.get("op").and_then(|v| v.as_str()).unwrap_or("");
    let out = match op {
        "new" => {
            let build = req.get("build").and_then(|v| v.as_str()).unwrap_or("starter");
            let seed = req.get("seed").and_then(|v| v.as_u64()).unwrap_or(7);
            let diff = req.get("difficulty").and_then(|v| v.as_str()).unwrap_or("medium");
            match difficulty(diff) {
                None => Err(format!("difficulty: easy, medium, spicy_medium, hard, spicy_hard or why, not {diff:?}")),
                Some(d) => Session::new(build, seed, d, roster).map(|s| {
                    let st = s.state();
                    *session = Some(s);
                    st
                }),
            }
        }
        "quit" => return (json!({ "ok": true }), true),
        _ => match session.as_mut() {
            None => Err("no run: send {\"op\":\"new\"} first".into()),
            Some(s) => match op {
                "state" => Ok(s.state()),
                "next_wave" => {
                    s.next_wave();
                    Ok(s.state())
                }
                "step" => s.step(req.get("ticks").and_then(|v| v.as_u64()).unwrap_or(60).min(MAX_STEP as u64) as u32, &req),
                _ => Err(format!("op: new, next_wave, step, state or quit, not {op:?}")),
            },
        },
    };
    match out {
        Ok(v) => (json!({ "ok": true, "result": v }), false),
        Err(e) => (json!({ "ok": false, "error": e }), false),
    }
}

/// Serve requests on stdin until it closes or `quit`.
pub fn serve(roster: &crate::enemies::Roster) {
    use std::io::{BufRead, Write};
    let mut session = None;
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{PREFIX}{}", json!({ "ok": true, "ready": "pixbots play session: send {\"op\":\"new\",\"build\":\"starter\"}" }));
    let _ = out.flush();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let (reply, stop) = handle(&mut session, &line, roster);
        let _ = writeln!(out, "{PREFIX}{reply}");
        let _ = out.flush();
        if stop {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The roster and the stock builds load from `config/`, so the tests run from the repo root (as the KPI bench's tests do).
    fn roster() -> crate::enemies::Roster {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok();
        let r = crate::enemies::Roster::load(1, true, 1, true);
        assert!(!r.templates.is_empty(), "the enemy designs load");
        r
    }

    #[test]
    fn a_share_code_plays_like_the_same_build_by_name_and_is_not_repeated() {
        let r = roster();
        let play = |build: &str| {
            let mut s = None;
            let (v, _) = handle(&mut s, &json!({ "op": "new", "build": build, "seed": 7 }).to_string(), &r);
            assert_eq!(v["ok"], true, "{v}");
            handle(&mut s, r#"{"op":"next_wave"}"#, &r);
            let (mut v, _) = handle(&mut s, r#"{"op":"step","ticks":600,"do":"autopilot"}"#, &r);
            let name = v["result"]["state"]["build"].take();
            (name, v)
        };
        let code = pixbots_build::share::encode(&crate::resolve_build(Some("starter")).unwrap());
        let (by_name, by_code) = (play("starter"), play(&code));
        assert_eq!((by_name.0, by_code.0), (json!("starter"), json!("share code")));
        assert_eq!(by_name.1, by_code.1, "the same fight");
        let (v, _) = handle(&mut None, r#"{"op":"new","build":"PXB1-nonsense"}"#, &r);
        assert_eq!(v["ok"], false, "{v}");
    }

    #[test]
    fn a_session_starts_a_wave_fights_it_and_reports_what_happened() {
        let r = roster();
        let mut s = None;
        let (v, _) = handle(&mut s, r#"{"op":"new","build":"starter","seed":7}"#, &r);
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(v["result"]["wave"], 0);
        handle(&mut s, r#"{"op":"next_wave"}"#, &r);
        let (v, _) = handle(&mut s, r#"{"op":"step","ticks":1800,"do":"autopilot"}"#, &r);
        assert_eq!(v["ok"], true, "{v}");
        let res = &v["result"];
        assert_eq!(res["state"]["wave"], 1);
        assert!(res["events"]["damage_dealt"].as_f64().unwrap() > 0.0, "the autopilot hurt something in 30 s: {res}");
        // and a manual step after the autopilot still moves the bot (its commands are not dropped as stale)
        let before = res["state"]["me"].clone();
        let (v, _) = handle(&mut s, r#"{"op":"step","ticks":120,"do":"manual","throttle":127,"turn":60}"#, &r);
        let after = &v["result"]["state"]["me"];
        let moved = (after["x"].as_f64().unwrap() - before["x"].as_f64().unwrap()).hypot(after["z"].as_f64().unwrap() - before["z"].as_f64().unwrap());
        assert!(
            moved > 5.0 || v["result"]["events"]["died"] == true || v["result"]["events"]["wave_over"] == true,
            "manual throttle moved the bot {moved:.1} m: {v}"
        );
    }

    #[test]
    fn the_same_requests_give_the_same_run() {
        let r = roster();
        let play = || {
            let mut s = None;
            for l in [r#"{"op":"new","build":"starter","seed":3}"#, r#"{"op":"next_wave"}"#, r#"{"op":"step","ticks":600,"do":"autopilot"}"#] {
                handle(&mut s, l, &r);
            }
            let (v, _) = handle(&mut s, r#"{"op":"step","ticks":300,"do":"hold"}"#, &r);
            v.to_string()
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn bad_requests_are_refused_without_stepping() {
        let r = roster();
        let mut s = None;
        assert_eq!(handle(&mut s, r#"{"op":"step"}"#, &r).0["ok"], false, "no run yet");
        handle(&mut s, r#"{"op":"new","build":"starter"}"#, &r);
        for bad in [
            r#"{"op":"step","do":"dance"}"#,
            r#"{"op":"step","do":"attack","target":0}"#,
            r#"{"op":"step","do":"attack","target":99}"#,
            r#"{"op":"step","do":"move_to","x":1}"#,
            r#"{"op":"new","difficulty":"brutal"}"#,
            "nope",
            r#"{"op":"fly"}"#,
        ] {
            let (v, _) = handle(&mut s, bad, &r);
            assert_eq!(v["ok"], false, "{bad} -> {v}");
        }
        assert_eq!(handle(&mut s, r#"{"op":"state"}"#, &r).0["result"]["tick"], 0, "nothing stepped");
        assert!(handle(&mut s, r#"{"op":"quit"}"#, &r).1);
    }
}
