//! The new-game flow: a title screen, Frank's welcome at the counter, then you pick your first bot (a maker, then one of two starting builds) and land in the
//! garage. Keyboard driven like the pause menu (Up and Down choose, Enter picks, Esc goes back) and drawn with the same overlay, so it works whether or not the
//! mouse is captured. This file is the logic and the rows; `main.rs` feeds it keys, plays Frank's cutscene when it asks, and applies the pick.

use crate::menu::MenuView;
use pixbots_build::model::Build;
use winit::keyboard::KeyCode;

/// The eight makers in the shop's bay order (`pixbots_build::stock::NAMES`): the name on the sign, what they build, and the signature tile you start with.
pub struct Maker {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub tile: &'static str,
}

pub const MAKERS: [Maker; 8] = [
    Maker { id: "farsight", name: "FARSIGHT OPTICS", line: "LONG BARRELS AND SHARP EYES. YOUR BOT WEARS CAMO AND BIG LENSES.", tile: "Weapon Mount" },
    Maker { id: "aegis", name: "AEGIS DYNAMICS", line: "PLATES, SHIELDS AND PAULDRONS: THE WALL YOU BUILD YOUR BOT BEHIND.", tile: "Shield Generator" },
    Maker { id: "shadow", name: "SHADOW SYSTEMS", line: "ART DECO AND ALWAYS A STEP OUT OF SIGHT. A CLOAK TO START WITH.", tile: "Cloak Generator" },
    Maker { id: "velocity", name: "VELOCITY WORKS", line: "SLEEK, FAST AND ALL WING PAULDRONS. BUILT TO NEVER STAND STILL.", tile: "Actuator" },
    Maker { id: "keeneye", name: "KEENEYE SENSING", line: "RADAR DOMES AND DRONES: A BOT THAT SEES FOR EVERYONE.", tile: "Drone Bay" },
    Maker { id: "prime", name: "PRIME CIRCUITS", line: "YELLOW, PRACTICAL AND EFFICIENT: BANK THE ENERGY, SPEND IT ALL AT ONCE.", tile: "Accumulator" },
    Maker { id: "gridwork", name: "GRIDWORK DISTRIBUTION", line: "GLOWING AMBER CONDUITS: A LOT OF POWER AND A LOT OF STYLE.", tile: "Microcore" },
    Maker { id: "heartwood", name: "HEARTWOOD BIOLOGICS", line: "BARK PLATE AND LEAF CREST. IT HEALS AS IT GOES.", tile: "Heartwood Beacon" },
];

/// The two starting builds. Both are the same chassis; they differ in the arms.
pub struct StartBuild {
    pub name: &'static str,
    pub line: &'static str,
    /// Does the bot get the Siege's arms (false = the starter's own arms, which are the Hunter's)?
    pub siege: bool,
}

pub const BUILDS: [StartBuild; 2] = [
    StartBuild { name: "THE HUNTER", line: "A SEEKING GIANT ON THE LEFT AND A PIERCING MACHINE GUN ON THE RIGHT. IT FINDS THEM AND PUNCHES THROUGH.", siege: false },
    StartBuild { name: "THE SIEGE", line: "TWO HEAVY ARMS, EACH WITH AN ACCUMULATOR: HOLD THE LINE, BANK FOUR VOLLEYS, FIRE ONE HUGE BLAST.", siege: true },
];

/// The starting build for a pick: the starter chassis, with the Siege's arms swapped in for choice 1.
pub fn starting_build(base: &Build, build: usize) -> Build {
    if !BUILDS.get(build).is_some_and(|b| b.siege) {
        return base.clone();
    }
    let mut b = base.clone();
    for p in pixbots_build::catalog::starter_siege() {
        b = pixbots_build::share::graft(&b, &p);
    }
    b
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Title,
    /// Frank is talking (a cutscene runs; the flow waits for it).
    Intro,
    Maker,
    Build,
}

/// What a key press did that the game has to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// New game chosen: play Frank's welcome.
    PlayIntro,
    /// The last pick again, no intro: (maker, build).
    QuickStart,
    /// A pick was made: (maker, build).
    Start(usize, usize),
    /// Today's seeded run: start the game again with `--daily`.
    Daily,
    Quit,
}

#[derive(Clone, Debug)]
pub struct NewGame {
    pub stage: Stage,
    pub sel: usize,
    maker: usize,
    /// The last pick, if there was one (it makes QUICK START appear).
    pub last: Option<(usize, usize)>,
    /// The first bot, chosen on the maker screen with Tab (P1.5): index into `BUILDS`.
    pub build: usize,
    /// Today's best daily result (wave, score), shown on the title.
    pub daily_best: Option<(u32, u32)>,
}

impl NewGame {
    pub fn new(last: Option<(usize, usize)>) -> NewGame {
        NewGame { stage: Stage::Title, sel: 0, maker: 0, last, build: last.map_or(0, |l| l.1.min(BUILDS.len() - 1)), daily_best: None }
    }

    /// Start at a later screen (screenshots: `--new-game-at maker` or `build`).
    pub fn at(last: Option<(usize, usize)>, stage: &str) -> NewGame {
        let mut g = NewGame::new(last);
        match stage {
            "maker" => {
                g.stage = Stage::Maker;
                g.sel = 1;
            }
            "build" => {
                g.stage = Stage::Build;
                g.maker = 1;
            }
            _ => {}
        }
        g
    }

    fn title_rows(&self) -> Vec<&'static str> {
        let mut r = vec!["NEW GAME"];
        if self.last.is_some() {
            r.push("QUICK START");
        }
        r.push("DAILY RUN");
        r.push("QUIT GAME");
        r
    }

    fn rows(&self) -> usize {
        match self.stage {
            Stage::Title => self.title_rows().len(),
            Stage::Intro => 0,
            Stage::Maker => MAKERS.len(),
            Stage::Build => BUILDS.len(),
        }
    }

    /// Frank has finished: on to the pick.
    pub fn intro_done(&mut self) {
        if self.stage == Stage::Intro {
            self.stage = Stage::Maker;
            self.sel = self.last.map_or(1, |l| l.0);
        }
    }

    /// What to draw now.
    pub fn view(&self) -> Option<MenuView> {
        let mut v = MenuView::default();
        match self.stage {
            Stage::Title => {
                v.title = "PIXBOTS".into();
                for (i, l) in self.title_rows().iter().enumerate() {
                    v.rows.push((l.to_string(), String::new(), i == self.sel));
                }
                v.note = match (self.daily_best, self.title_rows().get(self.sel).copied()) {
                    (Some((w, sc)), Some("DAILY RUN")) => format!("TODAY'S TABLE FOR EVERYONE. YOUR BEST TODAY: WAVE {w}, {sc} POINTS"),
                    (None, Some("DAILY RUN")) => "TODAY'S TABLE FOR EVERYONE: THE DATE PICKS THE SEED. NO RUN YET TODAY".to_string(),
                    _ => "A TOY-TABLE WAR IN THE BACK OF A GAME SHOP".to_string(),
                };
                v.hint = "UP DOWN CHOOSE   ENTER PICK".into();
            }
            Stage::Intro => return None,
            Stage::Maker => {
                v.title = "PICK YOUR MAKER".into();
                for (i, m) in MAKERS.iter().enumerate() {
                    v.rows.push((m.name.into(), m.tile.to_uppercase(), i == self.sel));
                }
                let b = &BUILDS[self.build.min(BUILDS.len() - 1)];
                v.rows.push((format!("FIRST BOT (TAB):  {}", b.name), String::new(), false));
                v.note = MAKERS[self.sel.min(MAKERS.len() - 1)].line.into();
                v.hint = "UP DOWN MAKER   TAB OTHER BOT   ENTER START   ESC BACK".into();
            }
            Stage::Build => {
                v.title = format!("{}: PICK YOUR FIRST BOT", MAKERS[self.maker].name);
                for (i, b) in BUILDS.iter().enumerate() {
                    v.rows.push((b.name.into(), String::new(), i == self.sel));
                }
                v.note = BUILDS[self.sel.min(BUILDS.len() - 1)].line.into();
                v.hint = "UP DOWN CHOOSE   ENTER PICK   ESC BACK".into();
            }
        }
        Some(v)
    }

    pub fn key(&mut self, code: KeyCode) -> Outcome {
        use KeyCode::*;
        let n = self.rows();
        if n == 0 {
            return Outcome::Nothing;
        }
        match code {
            ArrowUp => self.sel = (self.sel + n - 1) % n,
            ArrowDown => self.sel = (self.sel + 1) % n,
            Tab | ArrowLeft | ArrowRight if self.stage == Stage::Maker => self.build = (self.build + 1) % BUILDS.len(),
            Escape => match self.stage {
                Stage::Build => {
                    self.stage = Stage::Maker;
                    self.sel = self.maker;
                }
                Stage::Maker => {
                    self.stage = Stage::Title;
                    self.sel = 0;
                }
                _ => {}
            },
            Enter | Space => match self.stage {
                Stage::Title => match self.title_rows()[self.sel] {
                    "NEW GAME" => {
                        // one maker screen with the build as a toggle (P1.5): no intro scene in the way; Frank's welcome is the garage's message
                        self.stage = Stage::Maker;
                        self.sel = self.last.map_or(1, |l| l.0);
                    }
                    "QUICK START" => return Outcome::QuickStart,
                    "DAILY RUN" => return Outcome::Daily,
                    _ => return Outcome::Quit,
                },
                Stage::Maker => {
                    self.maker = self.sel;
                    return Outcome::Start(self.maker, self.build);
                }
                Stage::Build => return Outcome::Start(self.maker, self.sel),
                Stage::Intro => {}
            },
            _ => {}
        }
        Outcome::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    fn press(g: &mut NewGame, keys: &[KeyCode]) -> Outcome {
        let mut last = Outcome::Nothing;
        for k in keys {
            last = g.key(*k);
        }
        last
    }

    #[test]
    fn the_flow_runs_title_intro_maker_build_and_esc_steps_back() {
        let mut g = NewGame::new(None);
        assert_eq!(g.title_rows(), vec!["NEW GAME", "DAILY RUN", "QUIT GAME"]);
        assert_eq!(press(&mut g, &[Enter]), Outcome::Nothing, "NEW GAME goes straight to the one maker screen");
        assert_eq!(g.stage, Stage::Maker);
        assert_eq!(press(&mut g, &[Escape]), Outcome::Nothing);
        assert_eq!(g.stage, Stage::Title, "Esc steps back");
        press(&mut g, &[Enter]);
        // two presses to a maker, Tab to the other bot, Enter: a started game in five key presses from the title
        assert_eq!(press(&mut g, &[ArrowDown, ArrowDown, Tab, Enter]), Outcome::Start(3, 1));
    }

    #[test]
    fn quit_wraps_and_quick_start_only_appears_after_a_first_pick() {
        let mut g = NewGame::new(None);
        assert_eq!(press(&mut g, &[ArrowUp, Enter]), Outcome::Quit, "up from the top wraps to quit");
        let mut g = NewGame::new(Some((4, 1)));
        assert_eq!(g.title_rows(), vec!["NEW GAME", "QUICK START", "DAILY RUN", "QUIT GAME"]);
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::QuickStart);
        // a new game remembers the last pick and starts the cursor there
        let mut g = NewGame::new(Some((4, 1)));
        press(&mut g, &[Enter]);
        assert_eq!((g.sel, g.build), (4, 1), "the cursor starts on the last maker and the toggle on the last build");
        assert_eq!(press(&mut g, &[Enter]), Outcome::Start(4, 1), "Enter again is the same start");
    }

    #[test]
    fn every_maker_has_a_signature_tile_the_game_knows_and_the_builds_are_real() {
        for m in &MAKERS {
            // a tile the game has: one that drops, or one of the function tiles the garage builds that loot does not drop
            let known = pixbots_sim::loot::TILE_TYPES.contains(&m.tile) || ["Cloak Generator", "Heal Beacon", "Heartwood Beacon", "Jammer Module"].contains(&m.tile);
            assert!(known, "{} starts with {}, which is not a tile", m.name, m.tile);
            assert!(pixbots_build::kit::by_id(m.id).is_some(), "{} has a body kit", m.id);
        }
        let ids: Vec<&str> = MAKERS.iter().map(|m| m.id).collect();
        assert_eq!(ids, pixbots_build::stock::NAMES.to_vec(), "same order as the shop's bays");
        let base = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let hunter = starting_build(&base, 0);
        let siege = starting_build(&base, 1);
        assert_eq!(hunter, base);
        assert_ne!(siege, base);
        for b in [&hunter, &siege] {
            let f = pixbots_build::simulate_build(b);
            for slot in [pixbots_build::BodySlot::LeftArm, pixbots_build::BodySlot::RightArm] {
                let got: f64 = f.outputs.iter().filter(|o| o.part == slot && o.kind == pixbots_build::flow::OutputKind::Weapon).map(|o| o.magnitude).sum();
                assert!(got > 0.0, "{slot:?} is fed");
            }
        }
        assert!(siege.parts.iter().any(|p| p.tiles.iter().any(|t| t.charge > 1)), "the Siege's mounts are charged");
        // neither first bot starts at the shot cap: a new game is wave 1
        for b in [&hunter, &siege] {
            let f = pixbots_build::simulate_build(b);
            for s in pixbots_build::shots::previews(b, &f) {
                assert!(s.damage < 3000.0, "a first bot's shot is {} damage", s.damage);
            }
        }
    }

    /// P1.3: every weapon the player starts with fires. Every Weapon Mount and Missile Rack of the starter and the Siege has a shot (the energy reaches it).
    #[test]
    fn every_starting_build_powers_every_mount() {
        let base = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        for pick in 0..BUILDS.len() {
            let b = starting_build(&base, pick);
            let flow = pixbots_build::simulate_build(&b);
            let mounts = b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).count();
            let specs = pixbots_build::shots::mount_specs(&b, &pixbots_build::Chassis::standard(), &flow);
            assert!(mounts >= 2, "{}: {mounts} mounts", BUILDS[pick].name);
            assert_eq!(specs.len(), mounts, "{}: every mount fires ({} of {mounts})", BUILDS[pick].name, specs.len());
            assert!(specs.iter().all(|m| m.damage > 0.0));
        }
    }
}
