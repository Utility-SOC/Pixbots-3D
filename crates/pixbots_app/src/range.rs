//! The Test Range: fire the build at a dummy and count what it really does.
//!
//! A scratch world holds the bot and one stationary dummy 80 m ahead: a tall block of cubes with far more hit points than any build can chew through
//! in the test, so the number is damage dealt, not damage until it died. The bot holds the fire button for the whole run, as a player would, and the
//! report is what the dummy lost. It uses the real simulation (packets, patterns, statuses, the charge meter), so it is the honest figure the delta
//! tooltips only estimate from the energy. Deterministic: the same build always reports the same numbers.
//!
//! `run` is the quick measurement (`--range`); `Live` is the range the player stands on (the garage's TEST RANGE button, `app/range.rs`).

use crate::flat::FlatBtn;
use pixbots_build::{Build, Chassis};
use pixbots_sim::body::{BodySpec, CubeSpec, GROUP_TORSO};
use pixbots_sim::command::{PlayerCommand, BTN_FIRE_1};
use pixbots_sim::{Mobility, MountSpec, Snapshot, World, TICK_HZ};

/// What one run measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    pub seconds: f32,
    /// Hit points the dummy lost over the run.
    pub total: f32,
    /// `total` per second.
    pub dps: f32,
    /// The best single second.
    pub best_second: f32,
}

impl Report {
    pub fn say(&self) -> String {
        format!(
            "test range, {:.0} s: {} damage per second ({} in all, best second {})",
            self.seconds,
            group(self.dps),
            group(self.total),
            group(self.best_second)
        )
    }
}

/// 12345.6 -> "12,346".
fn group(v: f32) -> String {
    let n = v.round().max(0.0) as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A 5 x 7 x 5 block of cubes, each with a million hit points, the core in the middle. Seven cubes tall so shots fired level from the chest still hit it.
fn dummy() -> BodySpec {
    let mut cubes = Vec::new();
    for x in -2..=2 {
        for y in 0..7 {
            for z in -2..=2 {
                cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 1.0e6, core: x == 0 && y == 3 && z == 0, head: false });
            }
        }
    }
    BodySpec { cubes, rig: None, arms: None }
}

/// Run `build` against the dummy for `seconds` and report what it did.
pub fn run(build: &Build, chassis: &Chassis, packets: bool, seconds: f32) -> Report {
    let mut w = World::new(7, 1);
    w.set_weapon(0, pixbots_sim::WeaponSpec::DEMO);
    w.set_body(0, &pixbots_build::body_spec(build, chassis));
    let mz = pixbots_build::muzzles(build, chassis);
    if !mz.is_empty() {
        w.set_muzzles(0, mz);
    }
    if packets {
        w.set_mounts(0, pixbots_build::shots::mount_specs(build, chassis, &pixbots_build::simulate_build(build)));
    }
    w.add_bot(1, [0.0, 0.0, -80.0], 0.0, &dummy(), Vec::new(), Mobility::default(), None, 0);
    let lost = |w: &World| w.body(1).map_or(0.0, |b| b.max_hp() * (1.0 - b.integrity()));
    let (mut seq, mut last, mut best) = (0u32, 0.0f32, 0.0f32);
    for t in 0..(seconds * TICK_HZ as f32) as u32 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
        if (t + 1) % TICK_HZ == 0 {
            let now = lost(&w);
            best = best.max(now - last);
            last = now;
        }
    }
    let total = lost(&w);
    Report { seconds, total, dps: total / seconds, best_second: best }
}

/// How far ahead of the bot the dummy stands on the range the player sees (metres).
pub const DUMMY_AT: f32 = 60.0;
/// Hit points of each of the dummy's cubes: more than a second of any build's fire. It is made whole again every second.
const DUMMY_HP: f32 = 1.0e6;

/// One weapon on the range: what the sim fires, and whether it is switched on.
#[derive(Clone, Debug)]
pub struct Gun {
    pub label: String,
    pub spec: MountSpec,
    pub on: bool,
}

impl Gun {
    /// Damage of one shot, as the player's guns deal it.
    pub fn shot(&self) -> f32 {
        self.spec.damage * pixbots_sim::tune().player_shot
    }

    /// Shots a second.
    pub fn rate(&self) -> f32 {
        1.0 / self.spec.interval.max(1.0 / TICK_HZ as f32)
    }
}

/// Every weapon of the build that gets energy, named as the weapons screen names it ("LEFT ARM MOUNT 2"), all in one fire group so one trigger fires
/// whatever is switched on.
pub fn guns(build: &Build, chassis: &Chassis) -> Vec<Gun> {
    let flow = pixbots_build::simulate_build(build);
    pixbots_build::shots::mount_specs_at(build, chassis, &flow)
        .into_iter()
        .map(|(spec, slot, hex)| {
            let rack = |t: &str| t == "Missile Rack";
            let (mut kind, mut n) = ("MOUNT", 1);
            if let Some(p) = build.part(slot) {
                let counted = |t: &str| matches!(t, "Weapon Mount" | "Missile Rack");
                let at = p.tiles.iter().position(|t| (t.coord.q, t.coord.r) == hex);
                if let Some(t) = at.map(|i| &p.tiles[i]) {
                    kind = match t.tile_type.as_str() {
                        k if rack(k) => "MISSILES",
                        "Lance Mount" => "LANCE",
                        "Orbiting Array" => "ORBS",
                        _ => "MOUNT",
                    };
                    let same = |o: &str| if counted(&t.tile_type) { counted(o) } else { o == t.tile_type };
                    n = 1 + p.tiles[..at.unwrap_or(0)].iter().filter(|o| same(&o.tile_type)).count();
                }
            }
            Gun { label: format!("{} {kind} {n}", crate::flat::slot_label(slot)), spec: MountSpec { groups: 1, ..spec }, on: true }
        })
        .collect()
}

/// The range the player stands on: a world of its own, so nothing in it reaches the run.
pub struct Live {
    pub world: World,
    pub guns: Vec<Gun>,
    /// The trigger is held.
    pub firing: bool,
    /// Ticks fired and damage done since something was last changed, this second's damage so far, and the best whole second.
    pub ticks: u32,
    pub total: f64,
    second: f64,
    pub best: f64,
    target: BodySpec,
    seq: u32,
    /// Left-over time of the last frame (seconds).
    pub acc: f64,
    /// The camera: round the two bots, up, and away.
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub turning: bool,
    /// The first weapon shown, when there are more than fit.
    pub first: usize,
}

impl Live {
    /// `world` has the player's bot fitted already. `target` is the dummy's body and `kind` the design it is drawn as.
    pub fn new(mut world: World, guns: Vec<Gun>, mut target: BodySpec, kind: u16) -> Live {
        for c in target.cubes.iter_mut() {
            c.hp = DUMMY_HP;
        }
        world.add_bot(1, [0.0, 0.0, -DUMMY_AT], std::f32::consts::PI, &target, Vec::new(), Mobility::default(), None, kind);
        let mut live = Live {
            world,
            guns,
            firing: true,
            ticks: 0,
            total: 0.0,
            second: 0.0,
            best: 0.0,
            target,
            seq: 0,
            acc: 0.0,
            yaw: -0.95,
            pitch: 0.28,
            dist: 60.0,
            turning: false,
            first: 0,
        };
        live.fit_guns();
        live
    }

    /// Give the bot the weapons that are switched on, and count from nothing again.
    fn fit_guns(&mut self) {
        let on: Vec<MountSpec> = self.guns.iter().filter(|g| g.on).map(|g| g.spec).collect();
        // (with no mounts at all a bot falls back on the plain gun: the trigger stays up instead, see `step`)
        self.world.set_mounts(0, on);
        self.reset();
    }

    /// Count from nothing again.
    pub fn reset(&mut self) {
        (self.ticks, self.total, self.second, self.best) = (0, 0.0, 0.0, 0.0);
    }

    pub fn toggle(&mut self, i: usize) {
        if let Some(g) = self.guns.get_mut(i) {
            g.on = !g.on;
            self.fit_guns();
        }
    }

    /// Only this weapon; again, and they are all back on.
    pub fn solo(&mut self, i: usize) {
        let alone = self.is_solo(i);
        for (k, g) in self.guns.iter_mut().enumerate() {
            g.on = alone || k == i;
        }
        self.fit_guns();
    }

    pub fn is_solo(&self, i: usize) -> bool {
        self.guns.len() > 1 && self.guns.iter().enumerate().all(|(k, g)| g.on == (k == i))
    }

    pub fn all_on(&mut self) {
        self.guns.iter_mut().for_each(|g| g.on = true);
        self.fit_guns();
    }

    /// One tick of the range, and what it looks like.
    pub fn step(&mut self) -> Snapshot {
        self.seq += 1;
        let fire = self.firing && self.guns.iter().any(|g| g.on);
        self.world.tick(&[PlayerCommand { player: 0, seq: self.seq, buttons: if fire { BTN_FIRE_1 } else { 0 }, ..Default::default() }]);
        let snap = self.world.snapshot();
        let hit: f64 = snap.dealt.iter().filter(|d| d.0 == 1).map(|d| d.1 as f64).sum();
        if fire {
            self.ticks += 1;
            self.total += hit;
            self.second += hit;
        }
        if fire && self.ticks.is_multiple_of(TICK_HZ) {
            self.best = self.best.max(std::mem::take(&mut self.second));
        }
        if self.seq.is_multiple_of(TICK_HZ) {
            self.world.set_body(1, &self.target); // the dummy is never worn down
        }
        snap
    }

    /// The camera, off to one side with both bots in view left of the panel.
    pub fn view(&self) -> crate::renderer::View {
        let right = [self.yaw.cos(), self.yaw.sin()];
        let aside = self.dist * 0.2;
        let mid = [right[0] * aside, 0.0, -DUMMY_AT * 0.5 + right[1] * aside];
        crate::renderer::View::Free { yaw: self.yaw, pitch: self.pitch, dist: self.dist, focus: Some(mid) }
    }

    /// The right button is held: the hand swings the camera.
    pub fn look(&mut self, [dx, dy]: [f32; 2]) {
        self.yaw += dx * 0.006;
        self.pitch = (self.pitch + dy * 0.005).clamp(0.05, 1.4);
    }

    /// Damage a second on the dummy, since the last change.
    pub fn measured(&self) -> f64 {
        if self.ticks == 0 {
            0.0
        } else {
            self.total * TICK_HZ as f64 / self.ticks as f64
        }
    }

    /// What the weapons switched on would do if every shot hit: (one shot of each, a second).
    pub fn sums(&self) -> (f32, f32) {
        self.guns.iter().filter(|g| g.on).fold((0.0, 0.0), |a, g| (a.0 + g.shot(), a.1 + g.shot() * g.rate()))
    }
}

/// What a click on the range's panel does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Toggle(usize),
    Solo(usize),
    AllOn,
    Trigger,
    Reset,
    Back,
}

/// The range's panel, laid out for a window: what the HUD draws and what a click does.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    pub rect: [f32; 4],
    /// A weapon: its name, what it does, where its text starts, and whether it is on.
    pub guns: Vec<(String, String, [f32; 2], bool)>,
    pub buttons: Vec<FlatBtn>,
    /// The results under the list (the bool: the big figure).
    pub lines: Vec<(String, [f32; 2], bool)>,
    pub hits: Vec<([f32; 4], Act)>,
}

const PANEL_W: f32 = 380.0;
const ROW_H: f32 = 38.0;

/// How many weapons fit the list in a window `h` tall.
pub fn rows_fit(h: f32) -> usize {
    (((h - 28.0 - 92.0 - 178.0) / ROW_H).floor().max(1.0)) as usize
}

pub fn panel(l: &Live, (w, h): (f32, f32), cursor: [f32; 2]) -> Panel {
    let rect = [w - 14.0 - PANEL_W, 14.0, PANEL_W, h - 28.0];
    let (x, right, foot) = (rect[0] + 14.0, rect[0] + PANEL_W - 14.0, rect[1] + rect[3]);
    let mut p = Panel { rect, ..Default::default() };
    let mut button = |label: &str, r: [f32; 4], on: bool, act: Act| {
        let hover = cursor[0] >= r[0] && cursor[0] <= r[0] + r[2] && cursor[1] >= r[1] && cursor[1] <= r[1] + r[3];
        p.buttons.push(FlatBtn { label: label.to_string(), rect: r, on, hover });
        p.hits.push((r, act));
    };
    let (rows, top) = (rows_fit(h), rect[1] + 92.0);
    let first = l.first.min(l.guns.len().saturating_sub(rows));
    button("ALL ON", [x, rect[1] + 50.0, 84.0, 26.0], l.guns.iter().all(|g| g.on), Act::AllOn);
    button(if l.firing { "HOLD FIRE" } else { "FIRE" }, [x + 92.0, rect[1] + 50.0, 104.0, 26.0], l.firing, Act::Trigger);
    button("COUNT AGAIN", [x + 204.0, rect[1] + 50.0, 124.0, 26.0], false, Act::Reset);
    for (k, (i, g)) in l.guns.iter().enumerate().skip(first).take(rows).enumerate() {
        let y = top + k as f32 * ROW_H;
        button(if g.on { "ON" } else { "OFF" }, [x, y, 42.0, 28.0], g.on, Act::Toggle(i));
        button("SOLO", [right - 52.0, y, 52.0, 28.0], l.is_solo(i), Act::Solo(i));
    }
    button("BACK TO THE GARAGE (ESC)", [x, foot - 46.0, PANEL_W - 28.0, 32.0], true, Act::Back);
    for (k, (_, g)) in l.guns.iter().enumerate().skip(first).take(rows).enumerate() {
        let elem = pixbots_build::flow::SYN_NAMES[g.spec.elem as usize % pixbots_build::flow::SYN_NAMES.len()].to_uppercase();
        let info = format!("{} A SHOT  {} A SECOND  {elem}", group(g.shot()), group(g.shot() * g.rate()));
        p.guns.push((g.label.clone(), info, [x + 52.0, top + k as f32 * ROW_H], g.on));
    }
    let y = foot - 172.0;
    let (shot, second) = l.sums();
    let list = if l.guns.is_empty() {
        "NO WEAPON GETS ENERGY: NOTHING FIRES".to_string()
    } else if l.guns.len() > rows {
        format!("WEAPONS {} TO {} OF {}: THE WHEEL SCROLLS", first + 1, first + rows, l.guns.len())
    } else {
        "WHEEL: ZOOM   RIGHT BUTTON: LOOK ROUND   SPACE: TRIGGER".to_string()
    };
    for (text, dy, big) in [
        (list, 0.0, false),
        (format!("TOGETHER {} A VOLLEY, {} A SECOND", group(shot), group(second)), 22.0, false),
        (format!("ON THE DUMMY {} A SECOND", group(l.measured() as f32)), 44.0, true),
        (format!("{} IN {:.0} S   BEST SECOND {}", group(l.total as f32), l.ticks as f32 / TICK_HZ as f32, group(l.best as f32)), 72.0, false),
        ("STRAY SHOTS MISS, BURNS AND BLASTS ADD".to_string(), 92.0, false),
    ] {
        p.lines.push((text, [x, y + dy], big));
    }
    p
}

impl Panel {
    pub fn at(&self, p: [f32; 2]) -> Option<Act> {
        self.hits.iter().find(|(r, _)| p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]).map(|h| h.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter() -> Build {
        pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap()
    }

    #[test]
    fn numbers_read_with_thousands_separators() {
        assert_eq!([0.0, 999.4, 1234.6, 1_000_000.0].map(group), ["0", "999", "1,235", "1,000,000"]);
    }

    #[test]
    fn the_starter_does_damage_and_the_same_build_always_reports_the_same_numbers() {
        let (b, chassis) = (starter(), Chassis::standard());
        let a = run(&b, &chassis, true, 4.0);
        assert!(a.dps > 0.0, "{a:?}");
        assert_eq!(a, run(&b, &chassis, true, 4.0), "same build, same numbers");
    }

    fn on_range(build: &Build) -> Live {
        let chassis = Chassis::standard();
        let mut w = World::new(7, 1);
        w.set_bot_scale(pixbots_sim::STANDARD_BOT_SCALE);
        w.set_body(0, &pixbots_build::body_spec(build, &chassis));
        Live::new(w, guns(build, &chassis), pixbots_build::body_spec(&starter(), &chassis), 1)
    }

    fn seconds(l: &mut Live, n: u32) {
        for _ in 0..n * TICK_HZ {
            l.step();
        }
    }

    #[test]
    fn the_players_range_fires_what_is_switched_on_and_nothing_else() {
        let mut l = on_range(&starter());
        assert_eq!(l.guns.len(), 2, "both arms");
        assert!(l.guns[0].label.contains("ARM MOUNT 1"), "{}", l.guns[0].label);
        seconds(&mut l, 6);
        let (both, sums) = (l.measured(), l.sums().1 as f64);
        assert!(both > sums * 0.6 && both < sums * 1.5, "measured {both}, by the numbers {sums}");
        l.solo(0);
        assert!(l.is_solo(0) && l.total == 0.0, "a change counts from nothing");
        seconds(&mut l, 6);
        let one = l.measured();
        assert!(one > 0.0 && one < both * 0.95, "one gun does less than two: {one} of {both}");
        l.solo(0);
        assert!(l.guns.iter().all(|g| g.on), "solo again brings them all back");
        l.toggle(0);
        l.toggle(1);
        seconds(&mut l, 5); // (what was in the air lands)
        l.reset();
        assert!(l.world.snapshot().shots.is_empty());
        seconds(&mut l, 2);
        assert!(l.world.snapshot().shots.is_empty() && l.total == 0.0 && l.ticks == 0, "nothing on: nothing fires, not even the plain gun");
        l.all_on();
        l.firing = false;
        seconds(&mut l, 2);
        assert_eq!(l.ticks, 0, "the trigger is up");
    }

    #[test]
    fn the_dummy_stands_through_any_fire_and_stays_where_it_is() {
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/mythic.json")).unwrap();
        let mut l = on_range(&b);
        seconds(&mut l, 20);
        let (left, d) = (l.world.body(1).unwrap().integrity(), l.world.mechs()[1]);
        assert!(left > 0.5 && !d.dead && !d.toppled && l.total > 0.0, "{left}");
        assert!((d.pos[2] + DUMMY_AT).abs() < 25.0 && d.pos[0].abs() < 25.0, "{:?}", d.pos);
        assert!(l.best >= l.measured() * 0.9, "the best second is no worse than the average");
    }

    #[test]
    fn the_panel_fits_every_window_and_every_button_answers() {
        let mut l = on_range(&starter());
        let g = l.guns[0].clone();
        l.guns = (0..40).map(|_| g.clone()).collect();
        for (w, h) in [(1280.0, 720.0), (960.0, 720.0), (1700.0, 720.0), (800.0, 600.0)] {
            for first in [0, 7, 39] {
                l.first = first;
                let p = panel(&l, (w, h), [0.0, 0.0]);
                assert_eq!(p.guns.len(), rows_fit(h));
                for b in &p.buttons {
                    let [x, y, bw, bh] = b.rect;
                    assert!(x >= 0.0 && y >= 0.0 && x + bw <= w && y + bh <= h, "{}", b.label);
                    let over = |r: &[f32; 4]| x < r[0] + r[2] && r[0] < x + bw && y < r[1] + r[3] && r[1] < y + bh;
                    assert_eq!(p.hits.iter().filter(|(r, _)| over(r)).count(), 1, "{w}x{h} {}: buttons do not overlap", b.label);
                }
                assert!(p.guns.last().is_some_and(|g| g.2[1] + 30.0 <= p.lines[0].1[1]), "the list ends above the results");
            }
        }
    }
}
