//! Scenario scripts: drive the real game to a moment and photograph it (`--scenario "STEPS"` or `--scenario FILE`), so a change can be seen
//! where it happens (a wave clear and the next table, an extraction, a tournament match) instead of in the first 0.6 s of a run.
//!
//! Steps are separated by `;` or new lines (`#` starts a comment):
//! - `wait S`: let S seconds of game time run (if game time stands still, it goes on after 3 S + 30 s of real time and says so)
//! - `pause S`: wait S seconds of real time (game time may stand still, as in the garage)
//! - `until fighting|cleared|ready|gameover`, `until wave N`, `until cutscene`, `until no-cutscene`, `until tournament`: wait for it
//!   (at most 120 s of real time, then the script goes on and says so)
//! - `kill`: destroy every enemy on the table (the wave is won)
//! - `confirm`: press Enter (start a wave, take a prize, move a tournament on)
//! - `hold ACTION`, `release ACTION`: hold or let go of any action by its name (`forward`, `fire1`, `jumpjet`, `strafeleft` ...)
//! - `garage`: open or close the garage; `view3d`: its 3D VIEW button; `range`: its TEST RANGE button, or back from
//!   there; `solo N`: only weapon N on the range
//! - `bots`: the garage's BOTS sheet; `bot use N`, `bot copy N`, `bot small N`, `bot empty N`: its buttons;
//!   `answer all`, `answer rest`, `answer cancel`: the question before tiles in use are given up
//! - `skip`: end the cutscene on screen
//! - `shot LABEL`: a screenshot now
//! - `burst N EVERY LABEL`: N screenshots EVERY game seconds apart
//! - `quit`: stop here (the script also stops after its last step)
//!
//! Every picture is `<--shot base>_<n>_<label>.ppm`, and one line per picture in `<base>.txt` says what it shows (game time, wave, phase,
//! table, garage or cutscene). A scenario run is a test run, so it plays on a throwaway save (`sandbox`).

use crate::actions::{Action, ALL_ACTIONS};

#[derive(Clone, Debug, PartialEq)]
pub enum Until {
    Phase(pixbots_sim::Phase),
    Wave(u32),
    Cutscene(bool),
    Tournament,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Wait(f32),
    Pause(f32),
    Until(Until),
    Kill,
    /// Cut the player's own legs off (to look at a crawling bot).
    Topple,
    Confirm,
    Hold(Action, bool),
    Garage,
    /// The garage's 3D VIEW button: the workbench or the plates in the world.
    View3d,
    /// The garage's TEST RANGE button, or back from the range.
    Range,
    /// A button of the BOTS sheet or of a question: `bot use 2`, `bot copy 2`, `bot small 3`, `bot empty 2`, `answer all|rest|cancel`.
    Sheet(crate::garage::sheet::Act),
    /// The garage's BOTS button.
    Bots,
    /// Scrap the haul's tiles up to this rarity, as the button does.
    Sell(u8),
    /// On the range: only weapon N (from 1), or all again.
    Solo(usize),
    Skip,
    /// Keep card N (1 to 3) of the draft on offer; 4 takes none.
    Draft(u8),
    /// Put the routing puzzle's solver answer on the part (lesson checks).
    Solve,
    /// Open the War Room (as V does in the garage).
    WarRoom,
    /// The DIY builder: open it on the part shown, add N blocks (a mirrored column out of the front), fit the part.
    Diy,
    DiyGrow(u32),
    DiyDone,
    Shot(String),
    Burst {
        n: u32,
        every: f32,
        label: String,
    },
    /// Photo mode: `on`, `off`, `save`, `tilt` (next strength), `orbit R` (radians round), `zoom L` (wheel lines in).
    Photo(String, f32),
    /// Count sample loot of these rarities into the wave being fought (to show the crate reveal when it is cleared).
    Loot(Vec<u8>),
    /// The HUD off or on (clean screenshots).
    Hud(bool),
    /// The AI flies the player's bot (footage that has a fight in it), or hands it back.
    Autopilot(bool),
    Quit,
}

/// An action by its name, in any case (`Fire1`, `fire1`, `StrafeLeft`, `strafeleft`).
pub fn action_named(name: &str) -> Option<Action> {
    ALL_ACTIONS.into_iter().find(|a| format!("{a:?}").eq_ignore_ascii_case(name))
}

/// Parse a script (the text of `--scenario`, or a file's contents). An error names the step and what is wrong with it.
pub fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    for raw in text.split([';', '\n']) {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| -> Result<f32, String> {
            w.get(i)
                .and_then(|x| x.parse::<f32>().ok())
                .filter(|x| x.is_finite() && *x >= 0.0)
                .ok_or_else(|| format!("\"{line}\": a number of 0 or more is missing"))
        };
        let label = |i: usize| -> String {
            w.get(i)
                .map(|s| s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "shot".into())
        };
        let step = match w[0].to_ascii_lowercase().as_str() {
            "wait" => Step::Wait(num(1)?),
            "pause" => Step::Pause(num(1)?),
            "until" => Step::Until(match w.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("fighting") => Until::Phase(pixbots_sim::Phase::Fighting),
                Some("cleared") => Until::Phase(pixbots_sim::Phase::Cleared),
                Some("ready") => Until::Phase(pixbots_sim::Phase::Ready),
                Some("gameover") => Until::Phase(pixbots_sim::Phase::GameOver),
                Some("wave") => Until::Wave(num(2)? as u32),
                Some("cutscene") => Until::Cutscene(true),
                Some("no-cutscene") => Until::Cutscene(false),
                Some("tournament") => Until::Tournament,
                _ => return Err(format!("\"{line}\": until fighting, cleared, ready, gameover, wave N, cutscene, no-cutscene or tournament")),
            }),
            "kill" => Step::Kill,
            "topple" => Step::Topple,
            "confirm" => Step::Confirm,
            "hold" | "release" => {
                let name = w.get(1).ok_or_else(|| format!("\"{line}\": which action"))?;
                Step::Hold(action_named(name).ok_or_else(|| format!("\"{line}\": no action called {name}"))?, w[0].eq_ignore_ascii_case("hold"))
            }
            "garage" => Step::Garage,
            "view3d" => Step::View3d,
            "range" => Step::Range,
            "bots" => Step::Bots,
            "sell" => Step::Sell((num(1)? as u8).min(4)),
            "bot" => {
                use crate::garage::sheet::Act;
                let i = (num(2)? as usize).clamp(1, crate::garage::bots::PLACES) - 1;
                Step::Sheet(match w.get(1).copied().unwrap_or_default() {
                    "use" => Act::Use(i),
                    "copy" => Act::Copy(i),
                    "small" => Act::Small(i),
                    "empty" => Act::Empty(i),
                    other => return Err(format!("bot {other}? (use, copy, small, empty)")),
                })
            }
            "answer" => Step::Sheet(match w.get(1).copied() {
                Some("all") => crate::garage::sheet::Act::All,
                Some("rest") => crate::garage::sheet::Act::Rest,
                _ => crate::garage::sheet::Act::Cancel,
            }),
            "solo" => Step::Solo((num(1)? as usize).max(1)),
            "draft" => Step::Draft((num(1)? as u8).clamp(1, 4)),
            "solve" => Step::Solve,
            "warroom" => Step::WarRoom,
            "diy" => Step::Diy,
            "diygrow" => Step::DiyGrow(num(1)? as u32),
            "diydone" => Step::DiyDone,
            "skip" => Step::Skip,
            "shot" => Step::Shot(label(1)),
            "burst" => Step::Burst { n: (num(1)? as u32).max(1), every: num(2)?, label: label(3) },
            "quit" => Step::Quit,
            "autopilot" => Step::Autopilot(!matches!(w.get(1).map(|s| s.to_ascii_lowercase()).as_deref(), Some("off"))),
            "hud" => Step::Hud(!matches!(w.get(1).map(|s| s.to_ascii_lowercase()).as_deref(), Some("off"))),
            "loot" => Step::Loot(w[1..].iter().filter_map(|x| x.parse::<u8>().ok()).map(|r| r.min(4)).collect()),
            "photo" => {
                let what = w.get(1).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
                let v = match what.as_str() {
                    "on" | "off" | "save" | "tilt" => 0.0,
                    "orbit" | "zoom" => {
                        w.get(2).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).ok_or_else(|| format!("\"{line}\": a number is missing"))?
                    }
                    _ => return Err(format!("\"{line}\": photo on, off, save, tilt, orbit R or zoom L")),
                };
                Step::Photo(what, v)
            }
            other => return Err(format!("\"{line}\": no step called {other}")),
        };
        out.push(step);
    }
    if out.is_empty() {
        return Err("the scenario has no steps".into());
    }
    Ok(out)
}

/// A script being played: which step, and when it began.
#[derive(Clone, Debug)]
pub struct Run {
    pub steps: Vec<Step>,
    pub at: usize,
    /// Game and real seconds when the current step began.
    pub since: Option<(f32, f32)>,
    /// Pictures taken so far (numbers the files in order).
    pub shots: u32,
    /// Frames still owed by the `burst` being played (None when it has not started), and the game time the next is due.
    pub burst_left: Option<u32>,
    pub burst_next: f32,
}

impl Run {
    pub fn new(steps: Vec<Step>) -> Run {
        Run { steps, at: 0, since: None, shots: 0, burst_left: None, burst_next: 0.0 }
    }
}

impl crate::App {
    /// Play the scenario: run its steps in order, as many as are ready this frame (at most one picture a frame).
    pub(crate) fn scenario_frame(&mut self) {
        use crate::scenario::{Step, Until};
        let Some(mut run) = self.shoot.scenario.take() else { return };
        if self.shoot.fbo.is_none() || self.since_start() < 0.6 {
            self.shoot.scenario = Some(run); // the first frames come before the first picture can be taken
            return;
        }
        let (game, real) = (self.sim_seconds(), self.since_start());
        let base = self.args.shots.shot.clone().unwrap_or_default().trim_end_matches(".ppm").to_string();
        loop {
            let Some(step) = run.steps.get(run.at).cloned() else {
                self.shoot.scenario_finished = true;
                break;
            };
            let since = *run.since.get_or_insert((game, real));
            let late = |what: &str| println!("[scenario] step {} ({what}) gave up waiting after {:.0} s of real time", run.at + 1, real - since.1);
            let mut picture = false;
            let next = match &step {
                Step::Wait(s) => {
                    if game - since.0 >= *s {
                        true
                    } else if real - since.1 > s * 3.0 + 30.0 {
                        late("wait: game time stood still");
                        true
                    } else {
                        false
                    }
                }
                Step::Pause(s) => real - since.1 >= *s,
                Step::Until(u) => {
                    let g = self.link.last_snap.as_ref().map(|s| s.game);
                    let ok = match u {
                        Until::Phase(p) => g.is_some_and(|g| g.phase == *p),
                        Until::Wave(n) => g.is_some_and(|g| g.wave >= *n),
                        Until::Cutscene(on) => self.story.cutscene.is_some() == *on,
                        Until::Tournament => self.cup.run.is_some(),
                    };
                    if !ok && real - since.1 > 120.0 {
                        late(&format!("{u:?}"));
                        true
                    } else {
                        ok
                    }
                }
                Step::Kill => {
                    self.world.debug_kill_enemies();
                    true
                }
                Step::Topple => {
                    self.world.debug_cut_spine(0);
                    true
                }
                Step::Autopilot(on) => {
                    self.autopilot = *on;
                    // a brawler that closes in and keeps firing: the camera follows its aim, so the enemies are in the picture
                    self.world.set_autopilot(on.then_some(pixbots_sim::AiParams {
                        preferred_range: 45.0,
                        strafe: 0.6,
                        aim_noise: 0.02,
                        burst_on: 1000,
                        burst_off: 0,
                        ..Default::default()
                    }));
                    true
                }
                Step::Hud(on) => {
                    self.hud.on = *on;
                    true
                }
                Step::Loot(rs) => {
                    const NAMES: [&str; 5] = ["Common Directional Conduit", "Uncommon Splitter", "Rare Reflector", "Legendary Amplifier", "Mythic Microcore"];
                    for r in rs {
                        self.juice.note_item(NAMES[*r as usize], *r);
                    }
                    true
                }
                Step::Photo(what, v) => {
                    match what.as_str() {
                        "on" if self.photo.is_none() => {
                            let yaw = self.link.last_snap.as_ref().and_then(|s| s.mechs.first()).map_or(0.0, |m| m.leg_yaw);
                            self.photo = Some(crate::photo::Photo::new(yaw, self.args.gfx.tilt));
                        }
                        "off" if self.photo.is_some() => self.leave_photo(),
                        "save" => {
                            if let Some(p) = self.photo.as_mut() {
                                p.want = true;
                            }
                        }
                        "tilt" => {
                            if let Some(p) = self.photo.as_mut() {
                                p.key(winit::keyboard::KeyCode::KeyT);
                            }
                        }
                        "orbit" => {
                            if let Some(p) = self.photo.as_mut() {
                                p.yaw += *v;
                            }
                        }
                        "zoom" => {
                            if let Some(p) = self.photo.as_mut() {
                                p.wheel(*v);
                            }
                        }
                        _ => {}
                    }
                    true
                }
                Step::Confirm => {
                    if self.draft_open() {
                        // the next wave waits for the cards: a script that does not name one takes none
                        self.draft.shown = self.draft.shown.max(crate::draft::FRESH_SECONDS);
                        self.draft_pick(None);
                        self.world.set_pick_hold(!self.draft.offers.is_empty());
                    }
                    // Enter on a new game's finished lesson belongs to the lesson, as it does for a player
                    if self.story.training && self.school.lesson.as_ref().is_some_and(|l| l.done) {
                        self.next_story_lesson();
                    } else if self.cup.run.is_some() {
                        self.tournament_confirm(); // Enter on the tournament's board
                    } else {
                        self.input.confirm_pulse.set(4);
                    }
                    true
                }
                Step::Hold(a, on) => {
                    self.input.held.set(*a, *on);
                    true
                }
                Step::Draft(k) => {
                    self.draft.shown = self.draft.shown.max(crate::draft::FRESH_SECONDS); // (a script has no fingers still on the keys)
                    self.card_pick((*k < 4).then_some(*k as usize - 1));
                    true
                }
                Step::Solve => {
                    let answer = self.puzzle.as_ref().and_then(|p| p.0.best_answer());
                    match (answer, self.session.as_mut()) {
                        (Some(part), Some(s)) => {
                            let _ = s.editor.replace_part(part);
                            s.flow = s.editor.flow();
                        }
                        _ => eprintln!("[scenario] solve: no puzzle or no garage"),
                    }
                    true
                }
                Step::Diy => {
                    self.garage_do(crate::garage::GarageAction::Diy);
                    true
                }
                Step::DiyGrow(n) => {
                    if let Some(b) = self.studio.builder.as_mut() {
                        for _ in 0..*n {
                            // out of the front of the front-most block, then its mirror image
                            let (i, _) = b
                                .blocks
                                .iter()
                                .enumerate()
                                .max_by_key(|(_, c)| (c[2], -(c[0] - b.blocks[0][0]).abs(), c[1]))
                                .map(|(i, c)| (i, *c))
                                .unwrap_or((0, [0; 3]));
                            b.hover = Some((i, [0, 0, 1]));
                            b.place();
                        }
                    }
                    true
                }
                Step::DiyDone => {
                    self.builder_finish();
                    true
                }
                Step::WarRoom => {
                    if let Some(w) = self.warroom.as_mut() {
                        w.open = true;
                    }
                    true
                }
                Step::View3d => {
                    self.garage_do(crate::garage::GarageAction::ToggleFlat);
                    true
                }
                Step::Range => {
                    if self.net.range.is_some() {
                        self.range_act(crate::range::Act::Back);
                    } else {
                        self.garage_do(crate::garage::GarageAction::TestRange);
                    }
                    true
                }
                Step::Bots => {
                    self.garage_do(crate::garage::GarageAction::Bots);
                    true
                }
                Step::Sell(up_to) => {
                    self.garage_do(crate::garage::GarageAction::SellUpTo(*up_to));
                    true
                }
                Step::Sheet(a) => {
                    self.sheet_act(*a);
                    true
                }
                Step::Solo(n) => {
                    self.range_act(crate::range::Act::Solo(n - 1));
                    true
                }
                Step::Garage => {
                    self.garage = !self.garage;
                    if self.garage {
                        self.world.note_garage_visit();
                    }
                    true
                }
                Step::Skip => {
                    self.story.cutscene = None;
                    if let Some(n) = self.newgame.as_mut() {
                        n.intro_done();
                    }
                    true
                }
                Step::Shot(label) => {
                    self.shoot.scenario_shot = Some((format!("{base}_{:02}_{label}.ppm", run.shots), run.shots > 0));
                    run.shots += 1;
                    picture = true;
                    true
                }
                Step::Burst { n, every, label } => {
                    let left = *run.burst_left.get_or_insert_with(|| {
                        run.burst_next = game;
                        *n
                    });
                    if left > 0 && game >= run.burst_next {
                        self.shoot.scenario_shot = Some((format!("{base}_{:02}_{label}.ppm", run.shots), run.shots > 0));
                        run.shots += 1;
                        run.burst_next = game + every;
                        run.burst_left = Some(left - 1);
                        picture = true;
                    } else if left > 0 && real - since.1 > (*n as f32 * every) * 3.0 + 30.0 {
                        late("burst: game time stood still");
                        run.burst_left = Some(0);
                    }
                    if run.burst_left == Some(0) {
                        run.burst_left = None;
                        true
                    } else {
                        false
                    }
                }
                Step::Quit => {
                    self.shoot.scenario_finished = true;
                    break;
                }
            };
            if next {
                run.at += 1;
                run.since = None;
            }
            if !next || picture {
                break; // a step is waiting, or a picture is wanted this frame
            }
        }
        if !self.shoot.scenario_finished {
            self.shoot.scenario = Some(run);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_parses_into_its_steps_and_a_bad_one_says_where() {
        let s = parse("until fighting; wait 2.5\nkill # win it\nuntil wave 6; burst 4 0.5 next-table\nhold Fire1; release fire1; shot after; quit").unwrap();
        assert_eq!(s[0], Step::Until(Until::Phase(pixbots_sim::Phase::Fighting)));
        assert_eq!(s[1], Step::Wait(2.5));
        assert_eq!(s[2], Step::Kill);
        assert_eq!(s[3], Step::Until(Until::Wave(6)));
        assert_eq!(s[4], Step::Burst { n: 4, every: 0.5, label: "next-table".into() });
        assert_eq!(s[5], Step::Hold(Action::Fire1, true));
        assert_eq!(s[6], Step::Hold(Action::Fire1, false));
        assert_eq!(s[7], Step::Shot("after".into()));
        assert_eq!(s.len(), 9);
        assert!(parse("wait").unwrap_err().contains("wait"));
        assert!(parse("hold teleport").unwrap_err().contains("teleport"));
        assert!(parse("dance").unwrap_err().contains("dance"));
        assert!(parse("# nothing").is_err());
        assert_eq!(parse("shot ../../etc").unwrap()[0], Step::Shot("etc".into()), "a label cannot leave the shot folder");
    }

    #[test]
    fn every_action_can_be_named() {
        for a in ALL_ACTIONS {
            assert_eq!(action_named(&format!("{a:?}").to_lowercase()), Some(a));
        }
    }
}
