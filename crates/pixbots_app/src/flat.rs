//! The flat garage screen, modelled on Pixbots-G's: part tabs along the top, the selected part's hex grid large in the middle over the bot (which keeps
//! turning behind it), an action bar underneath, the haul and the numbers in the column at the right. No GL here: `build` turns the editing session into
//! shapes and click areas for a given window size and cursor, so the layout and the clicks are testable; the HUD only draws what it is handed.

use crate::garage::{GarageAction, Session, Target};
use pixbots_build::{BodySlot, HexCoord};
use pixbots_sim::Haul;

/// The right-hand column the HUD draws (the haul panel): its width plus margin, and where its rows start (kept in step with `hud.rs`).
pub const GROUP_GAP: f32 = 12.0;
const COLUMN_W: f32 = 340.0 + 24.0;
const ROWS_TOP: f32 = 70.0 + 12.0 + 26.0;
const ROW_H: f32 = 19.0;
/// How many haul rows fit a window `h` pixels tall, leaving room under them for the summary and the key hints (which are cut to fit what is left).
pub fn rows_shown(h: f32) -> usize {
    (((h - ROWS_TOP - 330.0) / ROW_H).floor().max(0.0) as usize).clamp(6, 30)
}

#[derive(Clone, Debug)]
pub struct FlatHex {
    pub c: [f32; 2],
    pub r: f32,
    pub fill: [f32; 3],
    pub rim: [f32; 3],
    pub label: String,
    pub hover: bool,
    pub empty: bool,
    /// Directions (0..5, E SE SW W NW NE) to mark: a splitter's or core's active faces, a reflector's turn.
    pub ticks: Vec<u8>,
    /// The tile type, for the HUD to draw its icon (empty hexes have none).
    pub glyph: Option<String>,
    /// This hex has its settings popup open.
    pub picked: bool,
    /// A gun's supply stops here (`coach::breaks`): ringed in red.
    pub broken: bool,
}

#[derive(Clone, Debug)]
pub struct FlatBtn {
    pub label: String,
    pub rect: [f32; 4],
    pub on: bool,
    pub hover: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Flat {
    /// The dimmed backdrop over the 3D view: x, y, w, h.
    pub region: [f32; 4],
    pub tabs: Vec<FlatBtn>,
    pub hexes: Vec<FlatHex>,
    pub buttons: Vec<FlatBtn>,
    pub title: String,
    /// The start-the-wave button.
    pub deploy: Option<FlatBtn>,
    /// The haul controls: search box, type filter, sort order.
    pub controls: Vec<FlatBtn>,
    /// Static path arrows (from, to) in pixels.
    pub arrows: Vec<([f32; 2], [f32; 2])>,
    /// The settings popup of a tile: a ring of six direction buttons round it, and a few buttons below.
    pub popup: Option<Popup>,
    /// The open drop-up of the action bar (BUILD TOOLS, VIEW or SELL): its panel and its buttons.
    pub drawer: Option<([f32; 4], Vec<FlatBtn>)>,
    /// A tile being dragged from the haul or from a hex: its name, drawn at the cursor.
    pub drag: Option<String>,
    /// The Synergy Codex overlay is open.
    pub codex: bool,
    /// The coach's lines (what is wrong with the bot, or what to try next), drawn in a banner above the action bar.
    pub coach: Vec<String>,
    /// The banner's rectangle.
    pub coach_rect: [f32; 4],
    /// Which page of the Field Manual is showing (the pages after the last manual page are the element codex).
    pub manual_page: usize,
    /// The Field Manual's COPY THIS BUILD button (on the three build pages).
    pub manual_copy: Option<FlatBtn>,
    /// The parts browser is open: a title, a hint, and a row for each part that fits the slot.
    pub parts: Option<PartsView>,
    /// The fire groups panel is open.
    pub groups: Option<GroupsView>,
    /// The weapons screen is open.
    pub weapons: Option<WeaponsView>,
}

/// One weapon as the weapons screen shows it (built by the app from the build and the shot previews).
#[derive(Clone, Debug, Default)]
pub struct WeaponInfo {
    pub label: String,
    /// What it fires: element, damage and rate (empty when it gets no energy).
    pub info: String,
    /// Its firing pattern (None for a mount that cannot change it, such as a missile rack).
    pub pattern: Option<u8>,
    /// A Missile Rack's warhead mode (0 seeking, 1 area): it takes the pattern's place on the screen.
    pub mode: Option<u8>,
    /// The charge it fires with, and whether it may be changed (it has options: a rack always does, a mount needs Accumulators).
    pub charge: u16,
    pub charge_steps: bool,
    /// The barrel's yaw from straight ahead in degrees (None when it gets no energy, so there is no barrel to point).
    pub degrees: Option<i32>,
    pub groups: u8,
}

/// The weapons screen: the weapons (with their global index in `build`'s order), what is selected, and the buttons.
#[derive(Clone, Debug, Default)]
pub struct WeaponsUi {
    pub rows: Vec<WeaponInfo>,
    /// 0 shows every weapon; 1 to 6 shows one fire group, and its group controls.
    pub tab: u8,
    /// The aim dial, when open.
    pub dial: Option<DialUi>,
}

/// What the aim dial acts on: one weapon (its index in the weapons list) or every weapon of the selected group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialTarget {
    Weapon(usize),
    Group,
}

/// The aim dial: where the barrel points now (degrees clockwise from straight ahead, 0 to 359), whether that is the old automatic aim, and where each
/// shot of the pattern goes relative to the barrel (radians, from `FirePattern::offset`).
#[derive(Clone, Debug, Default)]
pub struct DialUi {
    pub title: String,
    pub degrees: u16,
    pub auto: bool,
    pub offsets: Vec<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct DialView {
    pub panel: [f32; 4],
    pub center: [f32; 2],
    pub radius: f32,
    pub title: String,
    pub readout: String,
    /// One line per projectile, from the centre to the rim, and which is the central one.
    pub lines: Vec<([f32; 2], [f32; 2])>,
    pub centre_line: usize,
    pub buttons: Vec<FlatBtn>,
}

/// The heading (a 15 degree step, 0 to 23, clockwise from straight ahead = up the screen) that points from `center` at the cursor `p`.
pub fn dial_heading(center: [f32; 2], p: [f32; 2]) -> u8 {
    let deg = (p[0] - center[0]).atan2(center[1] - p[1]).to_degrees().rem_euclid(360.0);
    ((deg / 15.0).round() as i32).rem_euclid(24) as u8
}

#[derive(Clone, Debug, Default)]
pub struct WeaponsView {
    pub dial: Option<DialView>,
    pub tabs: Vec<FlatBtn>,
    /// Buttons that act on the whole selected group.
    pub group_ctl: Vec<FlatBtn>,
    pub rows: Vec<WeaponRowView>,
    pub note: String,
}

#[derive(Clone, Debug, Default)]
pub struct WeaponRowView {
    pub label: String,
    pub info: String,
    pub pos: [f32; 2],
    /// Pattern prev, pattern, pattern next, aim prev, aim, aim next, then one chip per fire group.
    pub btns: Vec<FlatBtn>,
}

/// The aim offset as words: how far the barrel points from straight ahead. Positive turns right (the sim's yaw turns clockwise seen from above).
pub fn aim_text(deg: i32) -> String {
    match deg {
        0 => "AHEAD".to_string(),
        180 | -180 => "BACKWARD".to_string(),
        d if d > 0 => format!("RIGHT {d} DEG"),
        d => format!("LEFT {} DEG", -d),
    }
}

/// The fire groups panel: the weapons to drag from, and a box per group to drop them in.
#[derive(Clone, Debug, Default)]
pub struct GroupsView {
    pub weapons: Vec<FlatBtn>,
    pub boxes: Vec<GroupBox>,
}

#[derive(Clone, Debug)]
pub struct GroupBox {
    pub rect: [f32; 4],
    pub title: String,
    pub hover: bool,
    pub members: Vec<FlatBtn>,
}

#[derive(Clone, Debug, Default)]
pub struct PartsView {
    pub title: String,
    pub rows: Vec<FlatBtn>,
    pub sells: Vec<FlatBtn>,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Popup {
    /// The tile's name, the panel's heading (`POPUP_HEAD` tall).
    pub title: String,
    /// (centre, radius, label, on) for E, SE, SW, W, NW, NE.
    pub faces: Vec<([f32; 2], f32, String, bool)>,
    /// The solid panel the buttons and the picker sit on: mid-width of the grid, at the top or bottom, away from the tile.
    pub panel: [f32; 4],
    pub buttons: Vec<FlatBtn>,
    /// The element button, if the tile has an element setting: its index among `buttons` and the element (it is drawn in that element's colour).
    pub element: Option<(usize, u8)>,
    /// The element picker, while open: every element the tile can be set to, as a button each (the element index is the second value).
    pub picker: Vec<(FlatBtn, u8)>,
}

/// What the flat screen needs to know beyond the session: the open popup, a drag in progress.
#[derive(Clone, Debug, Default)]
pub struct Ui {
    pub popup: Option<Target>,
    /// The popup's element picker is open.
    pub element_pick: bool,
    pub drag: Option<String>,
    /// The Synergy Codex is open over the grid.
    pub codex: bool,
    /// The Field Manual page shown while it is open (`manual::count()` = the element codex).
    pub manual_page: usize,
    /// The parts browser: (title, row labels, note) for the selected slot.
    pub parts: Option<(String, Vec<String>, String)>,
    /// Beside each parts row: its sell button's label (a found part: "SELL 120", or "WEARING IT"), none for others.
    pub parts_sell: Vec<Option<String>>,
    /// The fire groups panel: each weapon's label and its groups, when open.
    pub groups: Option<Vec<(String, u8)>>,
    /// The weapons screen, when open.
    pub weapons: Option<WeaponsUi>,
    /// Which of the action bar's drop-ups is open (`DRAWERS`).
    pub drawer: Option<u8>,
    /// The button that opens the BOTS sheet: the bot's name and its size against the next tournament's limit. None: no such button.
    pub bots: Option<String>,
    /// The wave reached, while buttons still unlock as they become useful; `None` shows every button.
    pub locked_below: Option<u32>,
}

/// The action bar's three drop-ups: the things a player reaches for rarely, grouped by what they act on (research 2026-12-12: one level of
/// grouping, never deeper).
pub const DRAWERS: [&str; 4] = ["BUILD TOOLS ^", "VIEW ^", "SELL ^", "CUSTOMIZE ^"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Tab(BodySlot),
    Row(usize),
    Button(GarageAction),
    /// Open or shut one of the action bar's drop-ups.
    Drawer(u8),
    Deploy,
    Hex(Target),
    /// A free cell along the edge of a raised part, for one of its new hexes.
    NewHex((i32, i32)),
    Search,
    Face(u8),
    PopTurn,
    PopElement,
    /// An element chosen in the picker.
    PickElement(u8),
    /// A decoy sync target chosen in the picker (`None` = even spread).
    PickDecoySync(Option<(BodySlot, i32, i32)>),
    PopLift,
    PopUpgrade,
    PopPromote,
    PopClose,
    /// The popup's panel itself: a click on it does nothing (and reaches nothing under it).
    PopPanel,
    /// Copy the Field Manual recipe (0 Hunter, 1 Siege, 2 Frost and Flame) onto the bot.
    ManualCopy(usize),
    /// Any click while the manual is open turns to the next page; after the element codex it closes.
    CodexClose,
    /// A row of the parts browser (an index into the rows shown).
    PartRow(usize),
    /// Sell the found part on this row of the parts browser.
    PartSell(usize),
    /// Any click outside the rows closes the browser.
    PartsClose,
    /// A weapon in the fire groups panel's list (drag it to a group).
    GroupWeapon(usize),
    /// A group box (drop a weapon on it).
    GroupBox(u8),
    /// A weapon listed in a group (click to take it out): (group, weapon).
    GroupMember(u8, usize),
    GroupsClose,
    /// The weapons screen: a weapon's pattern or aim stepped (weapon index, -1 or +1), a fire group chip toggled (weapon, group).
    WeaponPattern(usize, i8),
    WeaponAim(usize, i8),
    /// The aim value was clicked: open the dial for this weapon.
    WeaponDial(usize),
    WeaponCharge(usize, i8),
    WeaponGroup(usize, u8),
    /// A tab: 0 all weapons, 1 to 6 a fire group. The group's own buttons step its members' pattern or aim together.
    WeaponTab(u8),
    GroupPattern(i8),
    GroupAim(i8),
    GroupDial,
    GroupCharge(i8),
    /// The dial: press or drag anywhere on its panel to aim, AUTO restores the entry face's aim, a step turns 15 degrees, any other click closes it.
    DialDrag,
    DialAuto,
    DialStep(i8),
    DialClose,
    WeaponsClose,
}

#[derive(Clone, Debug)]
pub struct Area {
    pub rect: [f32; 4],
    pub hit: Hit,
    /// A circle inscribed in the rect (the hexes) rather than the whole rect.
    pub round: bool,
}

pub struct Layout {
    pub flat: Flat,
    pub hits: Vec<Area>,
}

impl Layout {
    /// What is under the pixel `p`: the last area drawn wins.
    pub fn at(&self, p: [f32; 2]) -> Option<Hit> {
        self.hits.iter().rev().find(|a| a.contains(p)).map(|a| a.hit)
    }
}

impl Area {
    fn contains(&self, p: [f32; 2]) -> bool {
        let [x, y, w, h] = self.rect;
        if self.round {
            let (cx, cy, r) = (x + w * 0.5, y + h * 0.5, w.min(h) * 0.5);
            (p[0] - cx).powi(2) + (p[1] - cy).powi(2) <= r * r
        } else {
            p[0] >= x && p[0] <= x + w && p[1] >= y && p[1] <= y + h
        }
    }
}

fn inside(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]
}

pub fn slot_label(s: BodySlot) -> &'static str {
    match s {
        BodySlot::Torso => "MAIN CHASSIS",
        BodySlot::LeftArm => "LEFT ARM",
        BodySlot::RightArm => "RIGHT ARM",
        BodySlot::LeftLeg => "LEFT LEG",
        BodySlot::RightLeg => "RIGHT LEG",
        BodySlot::Head => "SENSOR HEAD",
        BodySlot::Backpack => "BACKPACK",
        BodySlot::Drone => "DRONE",
    }
}

/// A short label that fits inside a hex.
pub fn short_name(tile_type: &str) -> String {
    match tile_type {
        "Core Reactor" => "CORE",
        "Amplifier" => "AMP",
        "Reflector" => "REF",
        "Weapon Mount" => "GUN",
        "Structural Strut" => "STRUT",
        "Energy Intake" => "IN",
        "Torso Return" | "Accessory Return" => "RET",
        "Splitter" => "SPLIT",
        "Directional Conduit" => "CNDT",
        "Drone Bay" => "BAY",
        "Missile Rack" => "MSL",
        "Microcore" => "MICRO",
        other => {
            let w: Vec<&str> = other.split_whitespace().collect();
            return if w.len() > 1 {
                w.iter().filter_map(|x| x.chars().next()).collect::<String>().to_uppercase()
            } else {
                other.chars().take(4).collect::<String>().to_uppercase()
            };
        }
    }
    .to_string()
}

/// Axial hex to the plane, pointy-top, in units of the hex radius.
fn unit_xy(q: i32, r: i32) -> (f32, f32) {
    (3f32.sqrt() * (q as f32 + r as f32 * 0.5), 1.5 * r as f32)
}

/// The screen as the flat garage lays it out, for a window of `size` pixels with the cursor at `cursor` (pixels from the top left).
pub fn build(s: &Session, haul: &Haul, size: (f32, f32), cursor: [f32; 2], start_label: &str, ui: &Ui) -> Layout {
    let (w, h) = size;
    let left = (w - COLUMN_W).max(300.0);
    let mut flat = Flat { region: [0.0, 0.0, left, h], ..Default::default() };
    flat.coach = s.coach(haul);
    let coach_rows: usize = flat
        .coach
        .iter()
        .map(|line| {
            let max_w = (left - 52.0).max(200.0);
            let (mut cur, mut count) = (String::new(), 1usize);
            for word in line.split_whitespace() {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if crate::hud::Batch::text_width(&cand, 10.0) > max_w && !cur.is_empty() {
                    count += 1;
                    cur = word.to_string();
                } else {
                    cur = cand;
                }
            }
            count
        })
        .sum();
    let coach_h = if flat.coach.is_empty() { 0.0 } else { (34.0 + coach_rows as f32 * 12.0).max(80.0) };
    let mut hits: Vec<Area> = Vec::new();
    let mut top: Vec<Area> = Vec::new();

    // tabs
    let mut x = 14.0;
    for p in &s.editor.build.parts {
        let label = slot_label(p.slot);
        let bw = crate::hud::Batch::text_width(label, 12.0) + 26.0;
        let rect = [x, 14.0, bw, 30.0];
        flat.tabs.push(FlatBtn { label: label.to_string(), rect, on: p.slot == s.tab, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit: Hit::Tab(p.slot), round: false });
        x += bw + 6.0;
    }

    // the grid of the selected part, scaled to fill the room between the tabs and the action bar
    let tab = s.editor.build.part(s.tab).or_else(|| s.editor.build.parts.first());
    let scrap = format!("SCRAP {}", haul.scrap);
    let bots = ui.bots.as_deref().unwrap_or_default();
    // the bar: what every visit needs, in groups (build, see, fight, parts, help); the rest is one press away in a drop-up
    // while the run is young a button shows once there is a use for it (the user, 2026-12-13); Settings has a switch for all of them
    let from = |wave: u32| ui.locked_below.is_none_or(|w| w >= wave);
    // (label, what it does, lit, starts a group, shown)
    let all: [(&str, Hit, bool, bool, bool); 16] = [
        ("FIX ROUTING", Hit::Button(GarageAction::FixRouting), false, false, true),
        ("ENERGY FLOW", Hit::Button(GarageAction::Flow), s.show_flow, true, true),
        ("AUTO-FILL", Hit::Button(GarageAction::AutoFill), false, true, true),
        ("UNDO", Hit::Button(GarageAction::Undo), false, false, true),
        ("REDO", Hit::Button(GarageAction::Redo), false, false, true),
        ("SAVE", Hit::Button(GarageAction::Save), s.unsaved, false, true),
        (DRAWERS[0], Hit::Drawer(0), ui.drawer == Some(0), false, from(5)),
        (DRAWERS[3], Hit::Drawer(3), ui.drawer == Some(3), false, true),
        ("WEAPONS", Hit::Button(GarageAction::Weapons), ui.weapons.is_some(), true, true),
        ("TEST RANGE", Hit::Button(GarageAction::TestRange), false, false, true),
        ("PARTS", Hit::Button(GarageAction::Parts), ui.parts.is_some(), true, from(5) || !haul.parts.is_empty()),
        (DRAWERS[2], Hit::Drawer(2), ui.drawer == Some(2), false, from(5)),
        (bots, Hit::Button(GarageAction::Bots), false, false, ui.bots.is_some()),
        (&scrap, Hit::Button(GarageAction::ShowScrap), haul.scrap > 0, false, from(5) || haul.scrap > 0),
        (DRAWERS[1], Hit::Drawer(1), ui.drawer == Some(1), true, from(3)),
        ("MANUAL", Hit::Button(GarageAction::Codex), ui.codex, false, true),
    ];
    let acts: Vec<(&str, Hit, bool, bool)> = all.into_iter().filter(|a| a.4).map(|(l, h, on, gap, _)| (l, h, on, gap)).collect();
    let action_rows = {
        let (mut bx, mut rows) = (14.0f32, 1usize);
        for (label, _, _, gap) in acts.iter() {
            let bw = crate::hud::Batch::text_width(label, 11.0) + 24.0;
            bx += if *gap && bx > 14.0 { GROUP_GAP } else { 0.0 };
            if bx + bw > left - 14.0 {
                bx = 14.0;
                rows += 1;
            }
            bx += bw + 6.0;
        }
        rows
    };
    let bar_h = 20.0 + action_rows as f32 * 38.0;
    flat.coach_rect = [14.0, h - bar_h - coach_h + 4.0, left - 28.0, coach_h - 8.0];
    if let Some(part) = tab {
        lay_grid(s, part, ui.popup, (left, h, bar_h, coach_h), cursor, &mut flat, &mut hits);
    }

    // the static path arrows and the settings popup of the picked tile
    if let Some(part) = s.editor.build.part(s.tab) {
        if s.show_paths {
            let by_hex: std::collections::HashMap<(i32, i32), [f32; 2]> = part.hexes.iter().zip(flat.hexes.iter()).map(|(c, h)| ((c.q, c.r), h.c)).collect();
            let unit = flat.hexes.first().map_or(0.0, |h| h.r / 0.93);
            for (coord, dir) in s.paths(part.slot) {
                let Some(c) = by_hex.get(&coord) else { continue };
                let a = (60.0 * dir as f32).to_radians();
                let reach = unit * 3f32.sqrt();
                flat.arrows.push(([c[0] + a.cos() * unit * 0.3, c[1] + a.sin() * unit * 0.3], [c[0] + a.cos() * reach * 0.82, c[1] + a.sin() * reach * 0.82]));
            }
        }
        if let Some(t) = ui.popup.filter(|t| t.0 == part.slot) {
            if let Some(fh) = flat.hexes.iter().zip(part.hexes.iter()).find(|(_, c)| (c.q, c.r) == t.1).map(|(h, _)| h.clone()) {
                flat.popup = Some(popup(s, haul, part, t, &fh, ui.element_pick, (left, h - bar_h - coach_h, flat.region[3]), cursor, &mut hits, &mut top));
            }
        }
    }
    flat.drag = ui.drag.clone();

    // the action bar
    let (mut bx, mut by) = (14.0, h - bar_h);
    let mut openers = [[0.0f32; 4]; 4];
    for (label, hit, on, gap) in acts {
        let bw = crate::hud::Batch::text_width(label, 11.0) + 24.0;
        bx += if gap && bx > 14.0 { GROUP_GAP } else { 0.0 };
        if bx + bw > left - 14.0 {
            bx = 14.0;
            by += 38.0;
        }
        let rect = [bx, by, bw, 32.0];
        if let Hit::Drawer(d) = hit {
            openers[d as usize] = rect;
        }
        flat.buttons.push(FlatBtn { label: label.to_string(), rect, on, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit, round: false });
        bx += bw + 6.0;
    }
    // the open drop-up stands over its button, above everything on the grid
    if let Some(d) = ui.drawer.filter(|d| (*d as usize) < DRAWERS.len()) {
        flat.drawer = Some(drawer(d, openers[d as usize], left, s.show_paths, cursor, &mut top));
    }
    let dw = crate::hud::Batch::text_width(start_label, 14.0) + 30.0;
    let drect = [left - dw - 14.0, 14.0 + 0.0, dw, 30.0];
    // placed top right of the grid area, beside the tabs' row end, so it never hides the grid
    let drect = if x + dw < left - 14.0 { drect } else { [left - dw - 14.0, 50.0, dw, 30.0] };
    flat.deploy = Some(FlatBtn { label: start_label.to_string(), rect: drect, on: true, hover: inside(drect, cursor) });
    hits.push(Area { rect: drect, hit: Hit::Deploy, round: false });

    // the part's own rarity: raise it for scrap, then lay the hexes that gives
    if let Some((label, on)) = tab.filter(|p| from(3) || p.to_lay() > 0).and_then(|p| s.raise_label(p)) {
        let bw = crate::hud::Batch::text_width(&label, 11.0) + 22.0;
        let rect = [14.0, 86.0, bw, 28.0];
        flat.controls.push(FlatBtn { label, rect, on, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit: Hit::Button(GarageAction::RaisePart), round: false });
    }

    // the haul controls above the right column's list: search, type filter, sort
    {
        let mut x = left - 14.0;
        let items: [(String, Hit, bool); 3] = [
            (format!("SORT {}", s.sort.label()), Hit::Button(GarageAction::SortNext), false),
            (format!("SHOW {}", crate::garage::kind_label(s.kind)), Hit::Button(GarageAction::FilterNext), s.kind.is_some()),
            (format!("SEARCH {}{}", s.search.to_uppercase(), if s.typing { "_" } else { "" }), Hit::Search, s.typing || !s.search.is_empty()),
        ];
        let y = if drect[1] > 40.0 { 86.0 } else { 50.0 };
        for (label, hit, on) in items {
            let bw = (crate::hud::Batch::text_width(&label, 11.0) + 22.0).max(if matches!(hit, Hit::Search) { 190.0 } else { 0.0 });
            x -= bw;
            let rect = [x, y, bw, 28.0];
            flat.controls.push(FlatBtn { label, rect, on, hover: inside(rect, cursor) });
            hits.push(Area { rect, hit, round: false });
            x -= 6.0;
        }
    }
    // the haul rows in the column on the right (the HUD draws the same twelve rows from the selected one on)
    let inv = s.view(haul);
    let sel = s.inv_sel.min(inv.len().saturating_sub(1));
    let shown = rows_shown(h);
    let first = sel.saturating_sub(shown - 1).min(inv.len().saturating_sub(shown));
    for (k, i) in (first..inv.len().min(first + shown)).enumerate() {
        hits.push(Area { rect: [w - COLUMN_W + 12.0, ROWS_TOP + k as f32 * ROW_H - 2.0, COLUMN_W - 36.0, ROW_H], hit: Hit::Row(i), round: false });
    }
    hits.append(&mut top);
    if ui.codex {
        flat.codex = true;
        flat.manual_page = ui.manual_page;
        hits.push(Area { rect: [0.0, 0.0, w, h], hit: Hit::CodexClose, round: false });
        if (1..=3).contains(&ui.manual_page) {
            let [rx, ry, _, rh] = flat.region;
            let rect = [rx + 30.0, ry + rh - 64.0, 330.0, 36.0];
            hits.push(Area { rect, hit: Hit::ManualCopy(ui.manual_page - 1), round: false });
            flat.manual_copy = Some(FlatBtn { label: "COPY THIS BUILD ONTO MY BOT".into(), rect, on: true, hover: false });
        }
    }
    if let Some(parts) = &ui.parts {
        flat.parts = Some(parts_view(parts, &ui.parts_sell, flat.region, size, cursor, &mut hits));
    }
    if let Some(list) = &ui.groups {
        flat.groups = Some(groups_view(list, flat.region, size, cursor, &mut hits));
    }
    if let Some(wu) = &ui.weapons {
        flat.weapons = Some(weapons_view(wu, flat.region, size, cursor, &mut hits));
    }
    Layout { flat, hits }
}

/// The weapons screen: tabs, a group's own controls and one row for each weapon.
fn weapons_view(w: &WeaponsUi, region: [f32; 4], size: (f32, f32), cursor: [f32; 2], hits: &mut Vec<Area>) -> WeaponsView {
    let [rx, ry, rw, _] = region;
    hits.push(Area { rect: [0.0, 0.0, size.0, size.1], hit: Hit::WeaponsClose, round: false });
    let mut view = WeaponsView::default();
    // tabs: ALL, then the six groups
    for t in 0..7u8 {
        let rect = [rx + 20.0 + t as f32 * 74.0, ry + 70.0, 68.0, 26.0];
        view.tabs.push(FlatBtn { label: if t == 0 { "ALL".to_string() } else { format!("GROUP {t}") }, rect, on: w.tab == t, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit: Hit::WeaponTab(t), round: false });
    }
    // a group's own controls: they move every weapon in it together
    if w.tab > 0 {
        let y = ry + 104.0;
        for (k, (label, hit)) in [
            ("MODE/PATTERN <", Hit::GroupPattern(-1)),
            ("MODE/PATTERN >", Hit::GroupPattern(1)),
            ("AIM <", Hit::GroupAim(-1)),
            ("AIM >", Hit::GroupAim(1)),
            ("AIM DIAL", Hit::GroupDial),
            ("CHARGE <", Hit::GroupCharge(-1)),
            ("CHARGE >", Hit::GroupCharge(1)),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = [rx + 20.0 + k as f32 * 108.0 + (k / 2) as f32 * 10.0, y, 100.0, 24.0];
            view.group_ctl.push(FlatBtn { label: label.to_string(), rect, on: false, hover: inside(rect, cursor) });
            hits.push(Area { rect, hit, round: false });
        }
    }
    let shown: Vec<(usize, &WeaponInfo)> = w.rows.iter().enumerate().filter(|(_, r)| w.tab == 0 || r.groups >> (w.tab - 1) & 1 != 0).collect();
    let (lw, row_h, top) = (230.0, 38.0, ry + 146.0);
    let chip = ((rw - lw - 40.0 - 22.0 * 6.0 - 190.0 - 70.0) / 6.0).clamp(18.0, 30.0);
    for (n, (i, r)) in shown.into_iter().enumerate() {
        let y = top + n as f32 * row_h;
        let mut row = WeaponRowView { label: r.label.clone(), info: r.info.clone(), pos: [rx + 20.0, y + 2.0], btns: Vec::new() };
        let mut x = rx + 20.0 + lw;
        let add = |x: &mut f32, row: &mut WeaponRowView, hits: &mut Vec<Area>, label: String, wd: f32, hit: Option<Hit>, on: bool| {
            let rect = [*x, y, wd, 28.0];
            row.btns.push(FlatBtn { label, rect, on, hover: hit.is_some() && inside(rect, cursor) });
            if let Some(h) = hit {
                hits.push(Area { rect, hit: h, round: false });
            }
            *x += wd + 4.0;
        };
        // the pattern (or, on a missile rack, its warhead mode)
        let can = r.pattern.is_some() || r.mode.is_some();
        add(&mut x, &mut row, hits, "<".into(), 22.0, can.then_some(Hit::WeaponPattern(i, -1)), false);
        let name = match (r.mode, r.pattern) {
            (Some(m), _) => {
                if m == 0 {
                    "SEEKING".to_string()
                } else {
                    "AREA".to_string()
                }
            }
            (None, Some(p)) => pixbots_sim::FirePattern::from_index(p as usize).name().to_uppercase(),
            _ => "NO PATTERN".to_string(),
        };
        add(&mut x, &mut row, hits, name, 100.0, None, false);
        add(&mut x, &mut row, hits, ">".into(), 22.0, can.then_some(Hit::WeaponPattern(i, 1)), false);
        x += 10.0;
        add(&mut x, &mut row, hits, "<".into(), 22.0, Some(Hit::WeaponAim(i, -1)), false);
        add(&mut x, &mut row, hits, r.degrees.map_or("AUTO".to_string(), aim_text), 110.0, Some(Hit::WeaponDial(i)), false);
        add(&mut x, &mut row, hits, ">".into(), 22.0, Some(Hit::WeaponAim(i, 1)), false);
        x += 10.0;
        add(&mut x, &mut row, hits, "<".into(), 22.0, r.charge_steps.then_some(Hit::WeaponCharge(i, -1)), false);
        add(&mut x, &mut row, hits, format!("X{}", r.charge), 40.0, None, r.charge > 1);
        add(&mut x, &mut row, hits, ">".into(), 22.0, r.charge_steps.then_some(Hit::WeaponCharge(i, 1)), false);
        x += 10.0;
        for g in 0..6u8 {
            add(&mut x, &mut row, hits, (g + 1).to_string(), chip, Some(Hit::WeaponGroup(i, g)), r.groups >> g & 1 != 0);
        }
        view.rows.push(row);
    }
    view.note = if view.rows.is_empty() {
        "NO WEAPONS HERE YET".to_string()
    } else {
        "PATTERN (MISSILES: SEEKING OR AREA), AIM AND CHARGE STEP BOTH WAYS   AIM IS DEGREES FROM STRAIGHT AHEAD   CHARGE PACKS N TIMES THE DAMAGE INTO A SLOWER VOLLEY   THE NUMBERS ARE FIRE GROUPS".to_string()
    };
    view.dial = w.dial.as_ref().map(|d| dial_view(d, region, size, cursor, hits));
    view
}

/// The aim dial over the weapons screen: one line for each projectile, the central one following the cursor.
fn dial_view(d: &DialUi, [rx, ry, rw, _]: [f32; 4], size: (f32, f32), cursor: [f32; 2], hits: &mut Vec<Area>) -> DialView {
    // a modal panel over the screen: a dial with one line per projectile, the central one following the cursor
    let (pw, ph) = (340.0, 440.0);
    let panel = [rx + (rw - pw) * 0.5, ry + 90.0, pw, ph];
    let center = [panel[0] + pw * 0.5, panel[1] + 210.0];
    let radius = 125.0;
    let theta = |deg: f32| deg.to_radians();
    let mut lines = Vec::new();
    for o in &d.offsets {
        let a = theta(d.degrees as f32) + o;
        lines.push((center, [center[0] + a.sin() * radius * 0.96, center[1] - a.cos() * radius * 0.96]));
    }
    let centre_line = d.offsets.iter().position(|o| *o == 0.0).unwrap_or(0);
    let readout = format!(
        "{}   {} DEG",
        if d.auto { "AUTO (BY ENERGY ENTRY)".to_string() } else { aim_text(((d.degrees as i32 + 180).rem_euclid(360)) - 180) },
        d.degrees
    );
    let by = panel[1] + ph - 44.0;
    let mut buttons = Vec::new();
    hits.push(Area { rect: [0.0, 0.0, size.0, size.1], hit: Hit::DialClose, round: false });
    hits.push(Area { rect: panel, hit: Hit::DialDrag, round: false });
    for (k, (label, hit, on, bw)) in [
        ("AUTO", Hit::DialAuto, d.auto, 70.0),
        ("- 15", Hit::DialStep(-1), false, 60.0),
        ("+ 15", Hit::DialStep(1), false, 60.0),
        ("DONE", Hit::DialClose, false, 70.0),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = [panel[0] + 14.0 + k as f32 * 80.0 + if k >= 3 { 20.0 } else { 0.0 }, by, bw, 30.0];
        buttons.push(FlatBtn { label: label.to_string(), rect, on, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit, round: false });
    }
    DialView { panel, center, radius, title: d.title.clone(), readout, lines, centre_line, buttons }
}

/// The fire groups: the weapons down the left, six boxes on the right.
fn groups_view(list: &[(String, u8)], [rx, ry, rw, rh]: [f32; 4], (w, h): (f32, f32), cursor: [f32; 2], hits: &mut Vec<Area>) -> GroupsView {
    hits.push(Area { rect: [0.0, 0.0, w, h], hit: Hit::GroupsClose, round: false });
    let mut view = GroupsView::default();
    // the weapons down the left, one row each
    let lw = (rw * 0.28).clamp(150.0, 260.0);
    for (k, (label, _)) in list.iter().enumerate() {
        let rect = [rx + 20.0, ry + 80.0 + k as f32 * 28.0, lw, 24.0];
        view.weapons.push(FlatBtn { label: label.clone(), rect, on: false, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit: Hit::GroupWeapon(k), round: false });
    }
    // six group boxes in two rows of three on the right
    let (bx0, bw) = (rx + lw + 44.0, ((rw - lw - 44.0 - 20.0) / 3.0 - 10.0).max(90.0));
    let bh = ((rh - 80.0 - 150.0) / 2.0 - 10.0).clamp(90.0, 240.0);
    for g in 0..6u8 {
        let (col, row) = ((g % 3) as f32, (g / 3) as f32);
        let rect = [bx0 + col * (bw + 10.0), ry + 80.0 + row * (bh + 10.0), bw, bh];
        hits.push(Area { rect, hit: Hit::GroupBox(g), round: false });
        let mut members = Vec::new();
        for (k, (label, mask)) in list.iter().enumerate().filter(|(_, (_, m))| m >> g & 1 != 0) {
            let _ = mask;
            let r = [rect[0] + 6.0, rect[1] + 28.0 + members.len() as f32 * 24.0, bw - 12.0, 21.0];
            if r[1] + r[3] > rect[1] + rect[3] {
                break;
            }
            members.push(FlatBtn { label: label.clone(), rect: r, on: false, hover: inside(r, cursor) });
            hits.push(Area { rect: r, hit: Hit::GroupMember(g, k), round: false });
        }
        view.boxes.push(GroupBox { rect, title: format!("GROUP {}", g + 1), hover: inside(rect, cursor), members });
    }
    view
}

/// The parts list, with a selling button where one can be sold.
fn parts_view(
    (title, rows, note): &(String, Vec<String>, String),
    prices: &[Option<String>],
    [rx, ry, rw, _]: [f32; 4],
    (w, h): (f32, f32),
    cursor: [f32; 2],
    hits: &mut Vec<Area>,
) -> PartsView {
    hits.push(Area { rect: [0.0, 0.0, w, h], hit: Hit::PartsClose, round: false });
    let mut view = PartsView { title: title.clone(), note: note.clone(), rows: Vec::new(), sells: Vec::new() };
    const SELL_W: f32 = 190.0;
    for (k, label) in rows.iter().enumerate() {
        let y = ry + 86.0 + k as f32 * 40.0;
        let sell = prices.get(k).cloned().flatten();
        let rect = [rx + 30.0, y, rw - 60.0 - if sell.is_some() { SELL_W + 10.0 } else { 0.0 }, 34.0];
        view.rows.push(FlatBtn { label: label.clone(), rect, on: false, hover: inside(rect, cursor) });
        hits.push(Area { rect, hit: Hit::PartRow(k), round: false });
        if let Some(sl) = sell {
            let r = [rx + rw - 30.0 - SELL_W, y, SELL_W, 34.0];
            view.sells.push(FlatBtn { label: sl, rect: r, on: false, hover: inside(r, cursor) });
            hits.push(Area { rect: r, hit: Hit::PartSell(k), round: false });
        }
    }
    view
}

/// The drop-up `d` over its button `o`.
fn drawer(d: u8, o: [f32; 4], left: f32, show_paths: bool, cursor: [f32; 2], top: &mut Vec<Area>) -> ([f32; 4], Vec<FlatBtn>) {
    let items: Vec<(&str, GarageAction, bool)> = match d {
        0 => vec![
            ("FILL ALL PARTS", GarageAction::AutoFillAll, false),
            ("REBUILD ROUTES", GarageAction::Rebuild, false),
            ("AUTO-UPGRADE", GarageAction::AutoUpgrade, false),
            ("CLEAR GRID", GarageAction::ClearGrid, false),
        ],
        1 => vec![
            ("SHOW PATHS", GarageAction::TogglePaths, show_paths),
            ("< STEP", GarageAction::ScrubPrev, false),
            ("STEP >", GarageAction::ScrubNext, false),
            ("3D VIEW", GarageAction::ToggleFlat, false),
        ],
        2 => vec![
            ("SELL ONE", GarageAction::SellOne, false),
            ("SELL <=COMMON", GarageAction::SellUpTo(0), false),
            ("SELL <=UNCOMMON", GarageAction::SellUpTo(1), false),
            ("SELL <=RARE", GarageAction::SellUpTo(2), false),
        ],
        _ => vec![
            ("KIT SCULPTING", GarageAction::Sculpt, false),
            ("BUILD IT YOURSELF", GarageAction::Diy, false),
            ("PAINT SHOP", GarageAction::PaintShop, false),
            ("CYCLE KIT", GarageAction::Kit, false),
            ("ALL KITS", GarageAction::KitAll, false),
        ],
    };
    let wide = items.iter().map(|i| crate::hud::Batch::text_width(i.0, 11.0) + 24.0).fold(o[2], f32::max);
    let x = o[0].min(left - 14.0 - wide - 8.0).max(14.0);
    let tall = items.len() as f32 * 38.0 + 10.0;
    let panel = [x - 4.0, o[1] - tall - 4.0, wide + 8.0, tall];
    top.push(Area { rect: panel, hit: Hit::PopPanel, round: false });
    let mut list = Vec::new();
    for (k, (label, a, on)) in items.into_iter().enumerate() {
        let rect = [x, panel[1] + 8.0 + k as f32 * 38.0, wide, 32.0];
        list.push(FlatBtn { label: label.to_string(), rect, on, hover: inside(rect, cursor) });
        top.push(Area { rect, hit: Hit::Button(a), round: false });
    }
    (panel, list)
}

/// The selected part's hexes, scaled to fill the room between the tabs and the action bar.
fn lay_grid(
    s: &Session,
    part: &pixbots_build::Part,
    picked: Option<Target>,
    (left, h, bar_h, coach_h): (f32, f32, f32, f32),
    cursor: [f32; 2],
    flat: &mut Flat,
    hits: &mut Vec<Area>,
) {
    flat.title = format!("{}   {} TILES  {} HEXES", slot_label(part.slot), part.tiles.len(), part.hexes.len());
    let pts: Vec<(HexCoord, f32, f32)> = part
        .hexes
        .iter()
        .map(|c| {
            let (ux, uy) = unit_xy(c.q, c.r);
            (*c, ux, uy)
        })
        .collect();
    // a raised part with hexes still to lay shows where they may go
    let edge: Vec<(HexCoord, f32, f32)> =
        if part.to_lay() > 0 { part.edge().into_iter().map(|c| (c, unit_xy(c.q, c.r).0, unit_xy(c.q, c.r).1)).collect() } else { Vec::new() };
    let all = || pts.iter().chain(&edge);
    let (minx, maxx) = all().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let (miny, maxy) = all().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.2), a.1.max(p.2)));
    let (ext_x, ext_y) = ((maxx - minx) + 3f32.sqrt(), (maxy - miny) + 2.0);
    let (avail_w, avail_h) = (left - 80.0, h - 60.0 - bar_h - 70.0 - coach_h);
    let r = (avail_w / ext_x).min(avail_h / ext_y).clamp(14.0, 58.0);
    let (cx, cy) = (left * 0.5 - (minx + maxx) * 0.5 * r, 60.0 + (h - 60.0 - bar_h - coach_h) * 0.5 - (miny + maxy) * 0.5 * r);
    for (c, ux, uy) in pts {
        let (px, py) = (cx + ux * r, cy + uy * r);
        let target: Target = (part.slot, (c.q, c.r));
        let tile = part.tile_index_at(c).map(|i| &part.tiles[i]); // a three-hex tile shows on all its hexes
        let sink = part.fixed_sinks.contains(&c);
        let tint = s.tint_for(part.slot, (c.q, c.r));
        let hover = (cursor[0] - px).powi(2) + (cursor[1] - py).powi(2) <= (r * 0.866).powi(2);
        let (mut fill, rim, label, empty, mut ticks) = match tile {
            Some(t) => {
                let mut ticks: Vec<u8> = t.faces.clone();
                if ticks.is_empty() && (t.tile_type == "Reflector" || (t.tile_type == "Directional Conduit" && t.mode == 1)) {
                    ticks.push(t.rotation % 6); // a gathering conduit's exit
                }
                if t.tile_type == "Dichroic Filter" {
                    ticks.push(t.rotation % 6); // its input, beside its output face
                }
                ([0.07, 0.08, 0.11], crate::hud::rarity_rgb(t.rarity), String::new(), false, ticks)
            }
            None => (
                [0.10, 0.12, 0.18],
                if sink { [0.30, 0.85, 0.95] } else { [0.34, 0.38, 0.48] },
                if sink { "SINK".to_string() } else { String::new() },
                true,
                Vec::new(),
            ),
        };
        if let Some(t) = tint {
            fill = if tile.is_some() { [t[0] * 0.55 + 0.05, t[1] * 0.55 + 0.05, t[2] * 0.55 + 0.05] } else { [t[0] * 0.5, t[1] * 0.5, t[2] * 0.5] };
        }
        ticks.dedup();
        let picked = picked == Some(target);
        flat.hexes.push(FlatHex {
            c: [px, py],
            r: r * 0.93,
            fill,
            rim,
            label,
            hover,
            empty,
            ticks,
            glyph: tile.map(|t| t.tile_type.clone()),
            picked,
            broken: s.breaks().contains(&target),
        });
        hits.push(Area { rect: [px - r * 0.866, py - r * 0.866, r * 1.732, r * 1.732], hit: Hit::Hex(target), round: true });
    }
    // (after the part's own, which are matched to its hexes one by one)
    for (c, ux, uy) in edge {
        let (px, py) = (cx + ux * r, cy + uy * r);
        let hover = (cursor[0] - px).powi(2) + (cursor[1] - py).powi(2) <= (r * 0.866).powi(2);
        flat.hexes.push(FlatHex {
            c: [px, py],
            r: r * 0.80,
            fill: if hover { [0.12, 0.42, 0.50] } else { [0.05, 0.13, 0.17] },
            rim: [0.30, 0.90, 1.00],
            label: "+".into(),
            hover,
            empty: true,
            ticks: Vec::new(),
            glyph: None,
            picked: false,
            broken: false,
        });
        hits.push(Area { rect: [px - r * 0.866, py - r * 0.866, r * 1.732, r * 1.732], hit: Hit::NewHex((c.q, c.r)), round: true });
    }
}

/// Height of the popup's heading, and the size of its letters.
const POPUP_HEAD: f32 = 20.0;
pub(crate) const POPUP_TITLE: f32 = 12.0;

/// The settings of the picked tile: its faces round it, and a panel of buttons on the half of the screen it is not on.
fn popup(
    s: &Session,
    haul: &Haul,
    part: &pixbots_build::Part,
    t: Target,
    fh: &FlatHex,
    element_pick: bool,
    (left, floor, tall): (f32, f32, f32),
    cursor: [f32; 2],
    hits: &mut Vec<Area>,
    top: &mut Vec<Area>,
) -> Popup {
    let tile = part.tiles.iter().find(|x| (x.coord.q, x.coord.r) == t.1);
    let unit = fh.r / 0.93;
    let mut faces = Vec::new();
    let can_face = tile.is_some_and(|x| pixbots_build::flow::max_faces(&x.tile_type, x.rarity) > 0 || pixbots_build::flow::is_link(&x.tile_type));
    for (d, name) in crate::garage::DIR_NAMES.iter().enumerate() {
        let a = (60.0 * d as f32).to_radians();
        let c = [fh.c[0] + a.cos() * unit * 2.1, fh.c[1] + a.sin() * unit * 2.1];
        let on = tile.is_some_and(|x| x.faces.contains(&(d as u8)) || (x.faces.is_empty() && d == 0 && can_face));
        if can_face {
            faces.push((c, unit * 0.55, name.to_string(), on));
            hits.push(Area { rect: [c[0] - unit * 0.55, c[1] - unit * 0.55, unit * 1.1, unit * 1.1], hit: Hit::Face(d as u8), round: true });
        }
    }
    let mut buttons = Vec::new();
    let mut wanted: Vec<Hit> = Vec::new();
    let add = |label: &str, hit: Hit, on: bool, buttons: &mut Vec<FlatBtn>, wanted: &mut Vec<Hit>| {
        let bw = crate::hud::Batch::text_width(label, 11.0) + 22.0;
        buttons.push(FlatBtn { label: label.to_string(), rect: [0.0, 0.0, bw, 30.0], on, hover: false });
        wanted.push(hit);
    };
    if tile.is_some_and(|x| pixbots_build::flow::takes_rotation(&x.tile_type) || x.tile_type == "Weapon Mount") {
        add("TURN", Hit::PopTurn, false, &mut buttons, &mut wanted);
    }
    // the element button is only on tiles with an element setting; it names the element (drawn in its colour) and opens the picker
    let mut element = None;
    if let Some(x) = tile.filter(|x| pixbots_build::flow::element_label(&x.tile_type).is_some()) {
        let cur = x.syn.unwrap_or(0);
        let label = format!(
            "{}: {}",
            pixbots_build::flow::element_label(&x.tile_type).unwrap_or("ELEMENT").to_uppercase(),
            pixbots_build::flow::element_name(&x.tile_type, cur).to_uppercase()
        );
        element = Some((buttons.len(), cur));
        add(&label, Hit::PopElement, element_pick, &mut buttons, &mut wanted);
    }
    if let Some(x) = tile.filter(|x| x.tile_type == "Decoy Projector") {
        let label = match x.decoy_sync {
            None => "SYNC: EVEN SPREAD".to_string(),
            Some((sl, _, _)) => format!("SYNC: {}", crate::garage::slot_short(sl)),
        };
        add(&label, Hit::PopElement, element_pick, &mut buttons, &mut wanted);
    }
    if let Some(t) = tile {
        let cost = pixbots_sim::upgrade_cost(t.rarity, t.level);
        let label = if t.level.max(1) >= pixbots_sim::MAX_TILE_LEVEL { format!("LEVEL {} TOP", t.level) } else { format!("UPGRADE {cost}") };
        add(&label, Hit::PopUpgrade, haul.scrap >= cost, &mut buttons, &mut wanted);
        if let Some(cost) = pixbots_sim::promote_cost(t.rarity).filter(|_| !t.is_fixed) {
            let next = pixbots_sim::loot::RARITY_NAMES[t.rarity as usize + 1].to_uppercase();
            add(&format!("MAKE {next} {cost}"), Hit::PopPromote, haul.scrap >= cost, &mut buttons, &mut wanted);
        }
    }
    add("LIFT", Hit::PopLift, false, &mut buttons, &mut wanted);
    add("CLOSE", Hit::PopClose, false, &mut buttons, &mut wanted);
    // the picker: every setting as a button, laid out from (0, 0) and moved under the panel's buttons
    let mut picker: Vec<(FlatBtn, u8)> = Vec::new();
    let mut picks: Vec<Hit> = Vec::new();
    if let (true, Some(x)) = (element_pick, tile.filter(|x| pixbots_build::flow::element_label(&x.tile_type).is_some())) {
        let n = pixbots_build::flow::element_count(&x.tile_type) as usize;
        let (cols, cw, ch) = (4usize, 96.0f32, 26.0f32);
        for i in 0..n {
            let rect = [(i % cols) as f32 * (cw + 4.0), (i / cols) as f32 * (ch + 4.0), cw, ch];
            picker.push((
                FlatBtn {
                    label: pixbots_build::flow::element_name(&x.tile_type, i as u8).to_uppercase(),
                    rect,
                    on: x.syn.unwrap_or(0) as usize == i,
                    hover: false,
                },
                i as u8,
            ));
            picks.push(Hit::PickElement(i as u8));
        }
    } else if let (true, Some(x)) = (element_pick, tile.filter(|x| x.tile_type == "Decoy Projector")) {
        let mut opts: Vec<(String, Option<(BodySlot, i32, i32)>)> = vec![("EVEN SPREAD".to_string(), None)];
        for p in &s.editor.build.parts {
            for t2 in p.tiles.iter().filter(|t2| t2.tile_type == "Decoy Projector") {
                if (p.slot, t2.coord.q, t2.coord.r) == (part.slot, (t.1).0, (t.1).1) {
                    continue;
                }
                let e: f64 = s.flow.outputs.iter().filter(|o| o.part == p.slot && o.coord == (t2.coord.q, t2.coord.r)).map(|o| o.magnitude).sum();
                opts.push((format!("{} ({:.0}E)", crate::garage::slot_short(p.slot), e), Some((p.slot, t2.coord.q, t2.coord.r))));
            }
        }
        let (cw, ch) = (156.0f32, 26.0f32);
        for (i, (label, target)) in opts.into_iter().enumerate() {
            let rect = [0.0, i as f32 * (ch + 4.0), cw, ch];
            picker.push((FlatBtn { label, rect, on: x.decoy_sync == target, hover: false }, 0));
            picks.push(Hit::PickDecoySync(target));
        }
    }
    // lay the panel out: the buttons in rows no wider than the grid, the picker under them, all centred on the grid's width
    let room = left - 40.0;
    let mut rows: Vec<(Vec<usize>, f32)> = Vec::new();
    for (i, b) in buttons.iter().enumerate() {
        match rows.last_mut() {
            Some((r, width)) if *width + 6.0 + b.rect[2] <= room => {
                r.push(i);
                *width += 6.0 + b.rect[2];
            }
            _ => rows.push((vec![i], b.rect[2])),
        }
    }
    let pick_w = picker.iter().map(|(b, _)| b.rect[0] + b.rect[2]).fold(0.0f32, f32::max);
    let pick_h = picker.iter().map(|(b, _)| b.rect[1] + b.rect[3]).fold(0.0f32, f32::max);
    let title = tile.map_or("EMPTY HEX".to_string(), |x| x.tile_type.to_uppercase());
    let inner = rows.iter().map(|r| r.1).fold(pick_w.max(crate::hud::Batch::text_width(&title, POPUP_TITLE)), f32::max);
    let panel_h = POPUP_HEAD + rows.len() as f32 * 36.0 + if picker.is_empty() { 0.0 } else { pick_h + 6.0 } + 6.0;
    let low = fh.c[1] > tall * 0.5; // a tile low on the screen puts the panel up top, and the other way round
    let y0 = if low { 92.0 } else { (floor - panel_h - 6.0).max(92.0) };
    let panel = [(left - inner) * 0.5 - 8.0, y0, inner + 16.0, panel_h];
    top.push(Area { rect: panel, hit: Hit::PopPanel, round: false });
    let mut y = y0 + 6.0 + POPUP_HEAD;
    for (row, width) in &rows {
        let mut x = (left - width) * 0.5;
        for i in row {
            let rect = [x, y, buttons[*i].rect[2], 30.0];
            buttons[*i].rect = rect;
            buttons[*i].hover = inside(rect, cursor);
            top.push(Area { rect, hit: wanted[*i], round: false });
            x += rect[2] + 6.0;
        }
        y += 36.0;
    }
    for ((b, _), hit) in picker.iter_mut().zip(picks) {
        b.rect[0] += (left - pick_w) * 0.5;
        b.rect[1] += y;
        b.hover = inside(b.rect, cursor);
        top.push(Area { rect: b.rect, hit, round: false });
    }
    Popup { title, faces, panel, buttons, element, picker }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_sim::LootTile;

    fn session() -> (Session, Haul) {
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut h = Haul::default();
        h.give(LootTile::new("Amplifier", 1));
        h.give(LootTile::new("Reflector", 0));
        (Session::new(b), h)
    }

    #[test]
    fn a_build_page_of_the_manual_has_a_copy_button_and_the_rest_only_turn_the_page() {
        let (s, h) = session();
        for page in 0..=crate::manual::count() {
            let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { codex: true, manual_page: page, ..Default::default() });
            match (1..=3).contains(&page) {
                true => {
                    let b = l.flat.manual_copy.as_ref().expect("a build page has the button");
                    let mid = [b.rect[0] + b.rect[2] / 2.0, b.rect[1] + b.rect[3] / 2.0];
                    assert_eq!(l.at(mid), Some(Hit::ManualCopy(page - 1)));
                    assert_eq!(l.at([20.0, 300.0]), Some(Hit::CodexClose));
                }
                false => assert!(l.flat.manual_copy.is_none(), "page {page}"),
            }
        }
    }

    #[test]
    fn while_the_codex_is_open_every_click_closes_it() {
        let (s, h) = session();
        let open = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { codex: true, ..Default::default() });
        assert!(open.flat.codex);
        for p in [[20.0, 20.0], [500.0, 300.0], [1300.0, 600.0]] {
            assert_eq!(open.at(p), Some(Hit::CodexClose), "{p:?}");
        }
        let shut = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui::default());
        assert!(!shut.flat.codex && shut.at([20.0, 20.0]) != Some(Hit::CodexClose));
    }

    #[test]
    fn the_layout_has_a_tab_per_part_and_a_hex_per_hex_inside_the_window() {
        let (s, h) = session();
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui::default());
        assert_eq!(l.flat.tabs.len(), 7);
        assert_eq!(l.flat.hexes.len(), s.editor.build.part(BodySlot::Torso).unwrap().hexes.len());
        for hx in &l.flat.hexes {
            assert!(hx.c[0] > hx.r && hx.c[0] < 1366.0 - COLUMN_W && hx.c[1] > 50.0 && hx.c[1] < 699.0 - 96.0 + hx.r, "{:?}", hx.c);
        }
    }

    #[test]
    fn a_click_on_a_hex_a_tab_a_button_or_a_row_finds_what_was_drawn_there() {
        let (mut s, h) = session();
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui::default());
        let hx = &l.flat.hexes[3];
        assert!(matches!(l.at(hx.c), Some(Hit::Hex(_))));
        let t = &l.flat.tabs[2];
        assert_eq!(l.at([t.rect[0] + 3.0, t.rect[1] + 3.0]), Some(Hit::Tab(BodySlot::RightArm)));
        let b = &l.flat.buttons[2];
        assert_eq!(l.at([b.rect[0] + 3.0, b.rect[1] + 3.0]), Some(Hit::Button(GarageAction::AutoFill)));
        // the drop-ups: shut, they hold nothing; open, each entry answers over whatever it covers, and nothing is left out of the bar
        assert!(l.flat.drawer.is_none());
        let mut reachable: Vec<String> = l.flat.buttons.iter().map(|b| b.label.clone()).collect();
        for d in 0..DRAWERS.len() as u8 {
            let open = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { drawer: Some(d), ..Ui::default() });
            let (panel, items) = open.flat.drawer.clone().expect("open");
            assert!(panel[0] >= 0.0 && panel[1] >= 0.0 && panel[0] + panel[2] <= 1366.0 - COLUMN_W, "{panel:?}");
            for i in &items {
                assert!(matches!(open.at([i.rect[0] + i.rect[2] * 0.5, i.rect[1] + 16.0]), Some(Hit::Button(_))), "{}", i.label);
                reachable.push(i.label.clone());
            }
        }
        assert_eq!(reachable.len(), 32, "{reachable:?}");
        // early in a run only what has a use is on the bar
        let young = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { locked_below: Some(1), ..Ui::default() });
        assert!(young.flat.buttons.len() < l.flat.buttons.len());
        assert!(young.flat.buttons.iter().all(|b| b.label != DRAWERS[0]), "not yet");
        assert!(young.flat.buttons.iter().any(|b| b.label == "WEAPONS"), "a bot has weapons to set up from the first garage on (the owner, 2026-12-31)");
        let fix = &l.flat.buttons[0];
        assert_eq!(l.at([fix.rect[0] + 3.0, fix.rect[1] + 3.0]), Some(Hit::Button(GarageAction::FixRouting)), "FIX ROUTING leads the bar");
        assert_eq!(l.at([1366.0 - COLUMN_W + 40.0, ROWS_TOP + 3.0]), Some(Hit::Row(0)));
        assert_eq!(l.at([2.0, 300.0]), None);
        // tabbing changes the grid shown
        s.tab = BodySlot::Head;
        let l2 = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui::default());
        assert_eq!(l2.flat.hexes.len(), 3);
        assert!(l2.flat.hexes.iter().all(|x| x.r >= 14.0));
    }

    #[test]
    fn a_reactors_outputs_can_be_set_in_a_drones_field_and_on_a_vehicles_grid() {
        let faces_shown = |s: &Session, haul: &Haul| {
            let part = &s.editor.build.parts[0];
            let core = part.tiles.iter().find(|t| t.tile_type == "Core Reactor").unwrap();
            let ui = Ui { popup: Some((part.slot, (core.coord.q, core.coord.r))), ..Ui::default() };
            let l = build(s, haul, (1366.0, 768.0), [0.0, 0.0], "GO", &ui);
            l.flat.popup.map_or(0, |p| p.faces.len())
        };
        // a drone bay on an arm: its field is a torso-shaped grid
        let (mut s, mut haul) = session();
        let mut bay = pixbots_build::model::Tile::fresh("Drone Bay", 3);
        bay.coord = pixbots_build::HexCoord::new(0, 0);
        bay.loadout = Some(Box::new(pixbots_build::bay::starter_loadout(3)));
        let arm = s.editor.build.parts.iter_mut().find(|p| p.slot == BodySlot::LeftArm).unwrap();
        arm.tiles.retain(|t| t.coord != bay.coord);
        arm.tiles.push(bay);
        s.tab = BodySlot::LeftArm;
        s.apply(GarageAction::Drone, Some((BodySlot::LeftArm, (0, 0))), &mut haul);
        assert!(s.in_drone());
        assert_eq!(faces_shown(&s, &haul), 6, "the drone core's six faces");
        s.apply(GarageAction::Drone, None, &mut haul);
        assert_eq!(s.tab, BodySlot::LeftArm, "back on the tab it was opened from");
        let field = pixbots_build::vehicle_bay::default_loadout(pixbots_sim::vehicle::VehicleKind::Tank);
        let v = Session::new(pixbots_build::Build { name: "v".into(), parts: vec![field] });
        assert_eq!(faces_shown(&v, &haul), 6, "a vehicle core's six faces");
    }

    #[test]
    fn a_tile_popups_buttons_never_cover_each_other_and_a_bays_drone_can_be_picked() {
        let (mut s, haul) = session();
        s.tab = BodySlot::Torso;
        let hexes = s.editor.build.part(s.tab).unwrap().hexes.clone();
        for size in [(1100.0, 640.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            for h in &hexes {
                let torso = s.editor.build.parts.iter_mut().find(|p| p.slot == BodySlot::Torso).unwrap();
                torso.tiles.retain(|t| t.coord != *h);
                let mut bay = pixbots_build::model::Tile::fresh("Drone Bay", 2);
                bay.coord = *h;
                torso.tiles.push(bay);
                let ui = Ui { popup: Some((BodySlot::Torso, (h.q, h.r))), ..Ui::default() };
                let l = build(&s, &haul, size, [0.0, 0.0], "GO", &ui);
                let p = l.flat.popup.as_ref().unwrap();
                assert_eq!(p.title, "DRONE BAY");
                let head = (p.panel[1] + POPUP_HEAD, crate::hud::Batch::text_width(&p.title, POPUP_TITLE));
                assert!(p.buttons.iter().all(|b| b.rect[1] >= head.0) && head.1 <= p.panel[2], "the heading has its own place at {h:?} {size:?}");
                for b in &p.buttons {
                    // the click in the middle of a button is that button's, whatever lies under it
                    let want = l.at([b.rect[0] + b.rect[2] * 0.5, b.rect[1] + b.rect[3] * 0.5]);
                    assert!(
                        !matches!(want, None | Some(Hit::PopPanel) | Some(Hit::Hex(_)) | Some(Hit::Button(_)) | Some(Hit::Face(_)) | Some(Hit::Deploy)),
                        "{} at {h:?} {size:?}: {want:?}",
                        b.label
                    );
                    let n =
                        p.buttons.iter().filter(|o| o.rect[0] < b.rect[0] + b.rect[2] && b.rect[0] < o.rect[0] + o.rect[2] && o.rect[1] == b.rect[1]).count();
                    assert_eq!(n, 1, "{} is covered at {h:?} {size:?}", b.label);
                    assert!(b.rect[0] >= 0.0 && b.rect[0] + b.rect[2] <= size.0, "{} is off the screen", b.label);
                    if b.label.starts_with("DRONE") {
                        assert_eq!(want, Some(Hit::PopElement), "{h:?} {size:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_hex_of_every_part_is_reachable_and_the_hexes_do_not_overlap() {
        let (mut s, h) = session();
        for slot in s.editor.build.parts.iter().map(|p| p.slot).collect::<Vec<_>>() {
            s.tab = slot;
            let l = build(&s, &h, (1100.0, 640.0), [0.0, 0.0], "GO", &Ui::default());
            for (i, a) in l.flat.hexes.iter().enumerate() {
                assert!(matches!(l.at(a.c), Some(Hit::Hex(_))), "{slot:?} hex {i}");
                for b in l.flat.hexes.iter().skip(i + 1) {
                    let d = ((a.c[0] - b.c[0]).powi(2) + (a.c[1] - b.c[1]).powi(2)).sqrt();
                    assert!(d >= a.r * 1.7, "{slot:?}: hexes too close ({d} for radius {})", a.r);
                }
            }
        }
    }

    #[test]
    fn the_dial_points_the_central_shot_at_the_cursor_in_15_degree_steps() {
        let c = [500.0, 400.0];
        assert_eq!(dial_heading(c, [500.0, 300.0]), 0, "straight up is straight ahead");
        assert_eq!(dial_heading(c, [600.0, 400.0]), 6, "right is 90 degrees");
        assert_eq!(dial_heading(c, [500.0, 500.0]), 12, "down is behind");
        assert_eq!(dial_heading(c, [400.0, 400.0]), 18, "left is 270");
        assert_eq!(dial_heading(c, [500.1, 300.0]), 0, "and it snaps");
        assert_eq!(dial_heading(c, [499.0, 300.0]), 0, "to the nearest step, wrapping at the top");
        assert_eq!(dial_heading(c, [570.0, 330.0]), 3, "45 degrees up and right is step 3");
    }

    #[test]
    fn an_open_dial_is_modal_has_a_line_per_projectile_and_a_press_anywhere_on_the_panel_drags() {
        let (s, h) = session();
        let mut w = weapons(&[1]);
        w.dial = Some(DialUi { title: "T".into(), degrees: 90, auto: false, offsets: (0..5).map(|n| (n as f32 - 2.0) * 0.1).collect() });
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { weapons: Some(w), ..Default::default() });
        let d = l.flat.weapons.as_ref().unwrap().dial.as_ref().expect("open");
        assert_eq!(d.lines.len(), 5, "a shotgun shows its five lines");
        assert_eq!(d.centre_line, 2);
        // the central line points right (90 degrees) from the centre
        let (a, b) = d.lines[2];
        assert!(b[0] > a[0] + 100.0 && (b[1] - a[1]).abs() < 1.0, "{a:?} {b:?}");
        // inside and outside the circle, on the panel, a press drags; the weapons row behind is out of reach; outside the panel closes
        assert_eq!(l.at([d.center[0] + d.radius + 8.0, d.center[1]]), Some(Hit::DialDrag));
        assert_eq!(l.at(d.center), Some(Hit::DialDrag));
        assert_eq!(l.at([2.0, 2.0]), Some(Hit::DialClose));
        let mid = |b: &FlatBtn| [b.rect[0] + b.rect[2] * 0.5, b.rect[1] + b.rect[3] * 0.5];
        assert_eq!(l.at(mid(&d.buttons[0])), Some(Hit::DialAuto));
        assert_eq!(l.at(mid(&d.buttons[2])), Some(Hit::DialStep(1)));
        // the panel and its buttons sit inside the window
        assert!(d.panel[1] + d.panel[3] < 699.0);
    }

    #[test]
    fn aim_is_told_in_words_from_straight_ahead() {
        assert_eq!(aim_text(0), "AHEAD");
        assert_eq!(aim_text(35), "RIGHT 35 DEG");
        assert_eq!(aim_text(-60), "LEFT 60 DEG");
        assert_eq!(aim_text(180), "BACKWARD");
    }

    fn weapons(groups: &[u8]) -> WeaponsUi {
        WeaponsUi {
            rows: groups
                .iter()
                .enumerate()
                .map(|(i, g)| WeaponInfo {
                    label: format!("W{i}"),
                    info: String::new(),
                    pattern: if i == 1 { None } else { Some(0) },
                    degrees: Some(0),
                    groups: *g,
                    charge: 1,
                    charge_steps: i == 0,
                    ..Default::default()
                })
                .collect(),
            tab: 0,
            dial: None,
        }
    }

    #[test]
    fn the_weapons_screen_has_a_row_per_weapon_with_pattern_aim_and_six_group_chips() {
        let (s, h) = session();
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { weapons: Some(weapons(&[1, 1, 2])), ..Default::default() });
        let v = l.flat.weapons.as_ref().expect("open");
        assert_eq!(v.rows.len(), 3);
        assert_eq!(v.tabs.len(), 7, "ALL and six groups");
        assert!(v.group_ctl.is_empty(), "no group selected: no group buttons");
        let r = &v.rows[0];
        assert_eq!(r.btns.len(), 15, "pattern <, name, >, aim <, value, >, charge <, value, >, six chips");
        // every control finds its own hit, and the row stays inside the window
        let mid = |b: &FlatBtn| [b.rect[0] + b.rect[2] * 0.5, b.rect[1] + b.rect[3] * 0.5];
        assert_eq!(l.at(mid(&r.btns[0])), Some(Hit::WeaponPattern(0, -1)));
        assert_eq!(l.at(mid(&r.btns[2])), Some(Hit::WeaponPattern(0, 1)));
        assert_eq!(l.at(mid(&r.btns[3])), Some(Hit::WeaponAim(0, -1)));
        assert_eq!(l.at(mid(&r.btns[5])), Some(Hit::WeaponAim(0, 1)));
        assert_eq!(l.at(mid(&r.btns[6])), Some(Hit::WeaponCharge(0, -1)));
        assert_eq!(l.at(mid(&r.btns[8])), Some(Hit::WeaponCharge(0, 1)));
        assert_eq!(l.at(mid(&r.btns[9 + 2])), Some(Hit::WeaponGroup(0, 2)));
        assert!(r.btns.iter().all(|b| b.rect[0] + b.rect[2] <= 1366.0 - COLUMN_W), "a row spills into the haul column");
        // a weapon that cannot change its pattern (a missile rack) has no pattern buttons
        assert_eq!(l.at(mid(&v.rows[1].btns[0])), Some(Hit::WeaponsClose));
        // a charge that cannot change (a mount with no Accumulator) has no buttons, and a rack shows its mode where the pattern goes
        let l2 = build(
            &s,
            &h,
            (1366.0, 699.0),
            [0.0, 0.0],
            "START WAVE 1",
            &Ui {
                weapons: Some(WeaponsUi {
                    rows: vec![
                        WeaponInfo { label: "R".into(), mode: Some(1), charge: 4, charge_steps: true, degrees: Some(60), groups: 1, ..Default::default() },
                        WeaponInfo { label: "M".into(), pattern: Some(0), charge: 1, groups: 1, ..Default::default() },
                    ],
                    tab: 0,
                    dial: None,
                }),
                ..Default::default()
            },
        );
        let v2 = l2.flat.weapons.as_ref().unwrap();
        assert_eq!(v2.rows[0].btns[1].label, "AREA");
        assert_eq!(v2.rows[0].btns[7].label, "X4");
        assert_eq!(l2.at(mid(&v2.rows[0].btns[0])), Some(Hit::WeaponPattern(0, -1)), "a rack's mode steps through the same buttons");
        assert_eq!(l2.at(mid(&v2.rows[1].btns[6])), Some(Hit::WeaponsClose), "no Accumulator, no charge buttons");
        // the screen shuts on a click anywhere else
        assert_eq!(l.at([700.0, 600.0]), Some(Hit::WeaponsClose));
    }

    #[test]
    fn picking_a_group_shows_only_its_weapons_and_the_group_buttons() {
        let (s, h) = session();
        let mut w = weapons(&[1, 1, 2]);
        w.tab = 2;
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { weapons: Some(w), ..Default::default() });
        let v = l.flat.weapons.as_ref().unwrap();
        assert_eq!(v.rows.len(), 1, "only the weapon in group 2");
        assert_eq!(v.rows[0].label, "W2");
        assert_eq!(v.group_ctl.len(), 7, "mode/pattern, aim and charge each both ways, and the group dial");
        let b = &v.group_ctl[1];
        assert_eq!(l.at([b.rect[0] + 3.0, b.rect[1] + 3.0]), Some(Hit::GroupPattern(1)));
        // the row's buttons keep the weapon's index in the whole list, not its place on screen
        assert_eq!(l.at([v.rows[0].btns[0].rect[0] + 3.0, v.rows[0].btns[0].rect[1] + 3.0]), Some(Hit::WeaponPattern(2, -1)));
    }

    #[test]
    fn a_long_haul_keeps_every_visible_row_inside_the_window_and_follows_the_selection() {
        let (mut s, mut h) = session();
        for (i, t) in pixbots_sim::loot::TILE_TYPES.iter().enumerate() {
            for r in 0..3u8 {
                h.give(LootTile::new(t, (i as u8 + r) % 5)); // a long stash: over a hundred different stacks
            }
        }
        for (win_h, want_min) in [(699.0f32, 12usize), (900.0, 16)] {
            let n = rows_shown(win_h);
            assert!(n >= want_min, "a {win_h} px window shows at least {want_min} rows ({n})");
            s.inv_sel = 70;
            assert!(s.view(&h).len() > 70, "the stash is long enough");
            let l = build(&s, &h, (1366.0, win_h), [0.0, 0.0], "START WAVE 1", &Ui::default());
            let rows: Vec<&Area> = l.hits.iter().filter(|a| matches!(a.hit, Hit::Row(_))).collect();
            assert_eq!(rows.len(), n);
            assert!(rows.iter().all(|a| a.rect[1] + a.rect[3] < win_h - 330.0 + 40.0), "the rows end well above the bottom");
            assert!(rows.iter().any(|a| a.hit == Hit::Row(70)), "the selected row is one of those shown");
        }
        assert!(rows_shown(300.0) >= 6, "never fewer than six");
    }

    #[test]
    fn an_element_tiles_popup_names_its_element_and_opens_a_picker_of_every_element() {
        let (s, h) = session();
        let part = s.editor.build.part(BodySlot::Torso).unwrap();
        let reactor = part.tiles.iter().find(|t| t.tile_type == "Core Reactor").expect("the starter has a reactor");
        let at = (BodySlot::Torso, (reactor.coord.q, reactor.coord.r));
        let shut = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { popup: Some(at), ..Default::default() });
        let po = shut.flat.popup.as_ref().expect("open");
        let (k, e) = po.element.expect("a reactor has an element setting");
        assert!(po.buttons[k].label.contains(&pixbots_build::flow::element_name("Core Reactor", e).to_uppercase()), "{}", po.buttons[k].label);
        assert!(po.picker.is_empty(), "the picker is closed until the button is pressed");
        let open = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { popup: Some(at), element_pick: true, ..Default::default() });
        let po = open.flat.popup.as_ref().unwrap();
        assert_eq!(po.picker.len(), pixbots_build::flow::element_count("Core Reactor") as usize);
        for (b, el) in &po.picker {
            assert_eq!(open.at([b.rect[0] + 3.0, b.rect[1] + 3.0]), Some(Hit::PickElement(*el)));
            assert!(b.rect[1] + b.rect[3] < 699.0 - 134.0, "the picker clears the action bar");
        }
        // a tile with no element setting has no element button at all
        let other = part.tiles.iter().find(|t| pixbots_build::flow::element_label(&t.tile_type).is_none()).map(|t| (BodySlot::Torso, (t.coord.q, t.coord.r)));
        if let Some(o) = other {
            let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { popup: Some(o), ..Default::default() });
            assert!(l.flat.popup.as_ref().unwrap().element.is_none());
        }
    }

    #[test]
    fn the_fire_groups_panel_has_a_row_per_weapon_and_six_boxes_to_drop_them_on() {
        let (s, h) = session();
        let list = vec![("LEFT ARM MOUNT 1".to_string(), 0b1u8), ("RIGHT ARM MOUNT 1".to_string(), 0b11u8)];
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui { groups: Some(list), ..Default::default() });
        let g = l.flat.groups.as_ref().expect("open");
        assert_eq!(g.weapons.len(), 2);
        assert_eq!(g.boxes.len(), 6);
        let mid = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        assert_eq!(l.at(mid(g.weapons[1].rect)), Some(Hit::GroupWeapon(1)));
        assert_eq!(g.boxes[0].members.len(), 2, "both weapons are in group 1");
        assert_eq!(g.boxes[1].members.len(), 1, "one is in group 2");
        assert_eq!(l.at(mid(g.boxes[0].members[1].rect)), Some(Hit::GroupMember(0, 1)));
        assert_eq!(l.at([g.boxes[4].rect[0] + g.boxes[4].rect[2] - 4.0, g.boxes[4].rect[1] + g.boxes[4].rect[3] - 4.0]), Some(Hit::GroupBox(4)));
        assert_eq!(l.at([20.0, 690.0]), Some(Hit::GroupsClose), "any other click closes it");
    }

    #[test]
    fn the_parts_browser_lists_rows_and_any_other_click_closes_it() {
        let (s, h) = session();
        let ui = Ui {
            parts: Some(("PARTS FOR MAIN CHASSIS".into(), vec!["A".into(), "B".into()], String::new())),
            parts_sell: vec![None, Some("SELL 120".into())],
            ..Default::default()
        };
        let l = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &ui);
        let parts = l.flat.parts.as_ref().expect("open");
        assert_eq!(parts.rows.len(), 2);
        let mid = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        assert_eq!(l.at(mid(parts.rows[1].rect)), Some(Hit::PartRow(1)));
        assert_eq!(parts.sells.len(), 1, "only the found part has a sell button");
        assert_eq!(l.at(mid(parts.sells[0].rect)), Some(Hit::PartSell(1)));
        assert_eq!(l.at([20.0, 690.0]), Some(Hit::PartsClose), "even over the action bar");
        let shut = build(&s, &h, (1366.0, 699.0), [0.0, 0.0], "START WAVE 1", &Ui::default());
        assert!(shut.flat.parts.is_none());
    }
}
