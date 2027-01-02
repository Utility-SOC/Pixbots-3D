//! The garage editor session: the layer between the editing rules (`pixbots_build::Editor`), the haul (`pixbots_sim::Haul`) and the screen. No GL here,
//! so everything is testable: what a click does, what the panel says, which plate glows which colour in the energy view, and a small script
//! language (`--garage-script`) that drives the same actions headlessly for screenshots and tests.
//!
//! Keys work only while the plates lie flat (the app asks `key_action` first and swallows the key), so none of the drive keys need rebinding:
//! left click place, right click lift, R turn, T element, 1-6 face, wheel or [ ] choose from the haul, F energy view, Z undo, X redo, S save.

use pixbots_build::flow::{BuildFlow, OutputKind, SYN_NAMES};
use pixbots_build::vitals::{Stat, Vitals};
use pixbots_build::{BodySlot, Build, Editor, HexCoord, RollMesh, Tile};
use pixbots_sim::{Haul, LootTile};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GarageAction {
    Place,
    Remove,
    Rotate,
    Element,
    Face(u8),
    InvPrev,
    InvNext,
    Undo,
    Redo,
    Flow,
    Save,
    /// Cycle the body kit of the part under the cursor (handled by the app: the choice is saved and the bot's meshes are rebuilt).
    Kit,
    /// Cycle one body kit for every part at once.
    KitAll,
    /// Step one paint zone (0 main, 1 limbs, 2 trim) to its next pot, buying it if needed (handled by the app: it owns the wallet).
    Paint(usize),
    /// Quick Paint: the next whole livery.
    QuickPaint,
    /// Step the weapon mount under the cursor's firing pattern (Mythic mounts only: shotgun, radial burst, beam, mortar).
    Pattern,
    /// Step its aim offset (every weapon mount: six 60 degree steps from the aim line).
    Aim,
    /// Step a mount's charge (2x, 4x ... 64x) as far as its Accumulators allow.
    Charge,
    /// Open or close the parts browser (the app handles it).
    Parts,
    /// Open the sheet of built bots (the app handles it).
    Bots,
    /// Open or close the fire groups panel (the app handles it).
    Groups,
    /// Open or close the weapons screen: pattern, aim and fire groups per weapon or per group (the app handles it).
    Weapons,
    /// Open the 3D Kit Sculpting studio on the current part (the app handles it).
    Sculpt,
    /// Open the 3D Paint Shop workbench (the app handles it).
    PaintShop,
    /// Step a weapon mount's fire group (1 to 4).
    Group,
    /// Put every weapon mount of this mount's part in the same fire group as it.
    GroupPart,
    /// Lay the connecting tiles of the part under the cursor from the haul (reflectors, amplifiers, a mount if there is none), one undo step.
    AutoFill,
    /// The same for every part of the bot at once.
    AutoFillAll,
    /// Lift the routing pieces off the part under the cursor and lay them again from scratch with the haul's stock (never worse than before).
    Rebuild,
    /// The same for every part of the bot at once.
    RebuildAll,
    /// The coach's one-click repair: re-lay the routing of every part, and say what it fixed.
    FixRouting,
    /// Step the energy view forward one move of the packets (the part under the cursor, or the torso): the first press starts the replay.
    ScrubNext,
    /// Step it back one move.
    ScrubPrev,
    /// Leave the replay and go back to the whole-run view.
    ScrubOff,
    /// Open the Drone Bay under the cursor's own hex field for editing, or close it again and write it back to the bay.
    Drone,
    /// The flat garage screen: the next / previous part tab.
    TabNext,
    TabPrev,
    /// The haul list: next sort order (name, rarity, count) / next type filter / the static path arrows on or off.
    SortNext,
    FilterNext,
    TogglePaths,
    /// Sell every tile of rarity up to this (0 common, 1 uncommon, 2 rare) for scrap.
    SellUpTo(u8),
    /// Sell the one haul tile that is selected for scrap.
    SellOne,
    /// Open the DIY builder on the part shown (from wave 100).
    Diy,
    /// Spend scrap to raise the tile under the cursor one level.
    Upgrade,
    Promote,
    /// Spend scrap to raise the part shown one rarity, for good: it gives hexes to lay by hand (`layouts.rs`).
    RaisePart,
    /// Open or close the Synergy Codex (handled by the app: it owns the overlay).
    Codex,
    /// Run the Test Range: fire the build at a dummy and report the damage per second (handled by the app: it knows the chassis).
    TestRange,
    /// Lift every loose tile off the part into the haul (the chassis' own plumbing stays), one undo step.
    ClearGrid,
    /// Spend scrap on the part's tiles that carry the most energy, a level each round, until the scrap or the levels run out.
    AutoUpgrade,
    /// The scrap readout button: says how much scrap there is and what it buys.
    ShowScrap,
    /// Switch between the flat 2D garage screen (the default) and the plates laid out in the world.
    ToggleFlat,
}

/// The garage's own key layer (checked before the drive bindings while the plates are flat).
pub fn key_action(code: KeyCode) -> Option<GarageAction> {
    Some(match code {
        KeyCode::KeyR => GarageAction::Rotate,
        KeyCode::KeyT => GarageAction::Element,
        KeyCode::Digit1 => GarageAction::Face(0),
        KeyCode::Digit2 => GarageAction::Face(1),
        KeyCode::Digit3 => GarageAction::Face(2),
        KeyCode::Digit4 => GarageAction::Face(3),
        KeyCode::Digit5 => GarageAction::Face(4),
        KeyCode::Digit6 => GarageAction::Face(5),
        KeyCode::BracketLeft => GarageAction::InvPrev,
        KeyCode::BracketRight => GarageAction::InvNext,
        KeyCode::KeyF => GarageAction::Flow,
        KeyCode::KeyZ => GarageAction::Undo,
        KeyCode::KeyX => GarageAction::Redo,
        KeyCode::KeyS => GarageAction::Save,
        KeyCode::KeyK => GarageAction::Kit,
        KeyCode::KeyL => GarageAction::KitAll,
        KeyCode::KeyP => GarageAction::Paint(0),
        KeyCode::KeyO => GarageAction::Paint(1),
        KeyCode::KeyI => GarageAction::Paint(2),
        KeyCode::KeyY => GarageAction::QuickPaint,
        KeyCode::KeyB => GarageAction::Drone,
        KeyCode::KeyN => GarageAction::Pattern,
        KeyCode::KeyM => GarageAction::Aim,
        KeyCode::KeyC => GarageAction::Charge,
        KeyCode::Digit0 => GarageAction::Group,
        KeyCode::Digit9 => GarageAction::GroupPart,
        KeyCode::KeyU => GarageAction::AutoFill,
        KeyCode::KeyJ => GarageAction::AutoFillAll,
        KeyCode::KeyG => GarageAction::Rebuild,
        KeyCode::KeyH => GarageAction::RebuildAll,
        KeyCode::Period => GarageAction::ScrubNext,
        KeyCode::Comma => GarageAction::ScrubPrev,
        KeyCode::Slash => GarageAction::ScrubOff,
        KeyCode::KeyE => GarageAction::TabNext,
        KeyCode::KeyQ => GarageAction::TabPrev,
        KeyCode::Backquote => GarageAction::ToggleFlat,
        KeyCode::Delete => GarageAction::SellOne,
        _ => return None,
    })
}

pub(crate) fn slot_short(s: BodySlot) -> &'static str {
    match s {
        BodySlot::Torso => "TORSO",
        BodySlot::LeftArm => "L ARM",
        BodySlot::RightArm => "R ARM",
        BodySlot::LeftLeg => "L LEG",
        BodySlot::RightLeg => "R LEG",
        BodySlot::Head => "HEAD",
        BodySlot::Backpack => "PACK",
        BodySlot::Drone => "DRONE",
    }
}

/// The six face directions in G's order.
pub const DIR_NAMES: [&str; 6] = ["E", "SE", "SW", "W", "NW", "NE"];
const RARITY: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"];

/// A hex of a part: where a click or a script line points.
pub type Target = (BodySlot, (i32, i32));

/// A replay of one part's run: where every packet was at the start of each step.
struct Scrub {
    slot: BodySlot,
    step: usize,
    trace: Vec<Vec<pixbots_build::flow::TracePoint>>,
}

pub struct Session {
    pub editor: Editor,
    pub inv_sel: usize,
    pub show_flow: bool,
    pub flow: BuildFlow,
    pub message: Option<(String, f32)>,
    /// Set whenever the build changed; the app clears it after it has rebuilt the meshes and the sim body.
    pub changed: bool,
    /// Edits made since the last save.
    pub unsaved: bool,
    /// Set when the player asked to save; the app does the writing (it knows the path) and clears it.
    pub save_requested: bool,
    /// Packet-driven weapons are on (--packets): the panel and the inspector say what each mount would fire.
    pub show_shots: bool,
    /// While a Drone Bay's own field is open, the bot's editor waits here (and `editor` holds the drone's field as a one-part build).
    parent: Option<(Editor, Target)>,
    /// The energy replay: one part's packets, step by step.
    scrub: Option<Scrub>,
    /// The last tooltip delta worked out (key, text): the hover shows it every frame, the simulator runs only when something changed.
    delta_cache: std::cell::RefCell<Option<((Target, usize, u64, u64, usize), Option<String>)>>,
    /// The part tab shown on the flat garage screen.
    pub tab: BodySlot,
    /// The haul list's search text, sort order and type filter, and whether keys go to the search box.
    pub search: String,
    pub sort: SortMode,
    pub kind: Option<u8>,
    pub typing: bool,
    /// The static path arrows on the flat screen (G's "Show Static Paths").
    pub show_paths: bool,
    paths_cache: std::cell::RefCell<Option<((BodySlot, u64, usize, u64), Vec<((i32, i32), u8)>)>>,
    /// A link, an intake or a way back lifted into the player's hand to be moved on its own part: (original slot, original hex, tile). Must be placed before switching tiles or returns on close.
    pub held_link: Option<(BodySlot, HexCoord, Tile)>,
    /// Tiles lifted off the grid, latest last, so that one put back is set as it was: the haul counts only types, rarities and levels, and a
    /// weapon set to 16x came back as a plain one that fired often and weakly (the owner, 2026-12-31).
    lifted: Vec<Tile>,
    /// Every part taken off in this run, as it was built (`layouts.rs`).
    layouts: Vec<layouts::Layout>,
    /// What the run's Drone Bays have given up of what they came with (`bays.rs`); saved with the run.
    pub opened: bays::Opened,
    /// The other built bots, and the one question before giving up what they use (`bots.rs`, `ask.rs`).
    pub bots: bots::Bots,
    pub ask: Option<ask::Ask>,
    /// The stat column: what the bot can do before and after the last edit, and the build it is of.
    stats: (Vec<Stat>, Vec<Stat>, Option<Build>),
    /// The bot's size (its displacement), worked out at each edit.
    pub size: u32,
    /// The bot on the bench is a loaned one (a tournament's spares): its parts are not remembered or raised.
    pub on_loan: bool,
    /// RAISE was pressed once, on this part at this rarity: the next press pays.
    raise_asked: Option<(BodySlot, u8)>,
    /// The tile being dragged from one hex to another: it keeps everything, a Drone Bay's drone included.
    moving: Option<Tile>,
}

mod bays;
pub use bays::Opened;
pub mod ask;
pub mod bots;
mod layouts;
pub mod loan;
pub mod sheet;

/// How many lifted tiles the garage remembers.
const LIFTED_KEPT: usize = 64;

/// How the haul list is ordered on the flat screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Name,
    Rarity,
    Count,
}

impl SortMode {
    pub fn next(self) -> Self {
        match self {
            SortMode::Name => SortMode::Rarity,
            SortMode::Rarity => SortMode::Count,
            SortMode::Count => SortMode::Name,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            SortMode::Name => "NAME",
            SortMode::Rarity => "RARITY",
            SortMode::Count => "COUNT",
        }
    }
}

/// G's tile categories, for the haul filter.
pub fn kind_label(k: Option<u8>) -> &'static str {
    match k {
        None => "ALL",
        Some(0) => "CONDUIT",
        Some(1) => "PROCESSOR",
        Some(2) => "STORAGE",
        Some(3) => "ROUTER",
        Some(4) => "CONVERTER",
        Some(5) => "OUTPUT",
        _ => "SPECIAL",
    }
}

/// The inventory as a sorted list: by tile type, then rarity.
pub fn inventory(haul: &Haul) -> Vec<(LootTile, u32)> {
    let mut v = haul.tiles.clone();
    v.sort_by(|a, b| a.0.tile_type.cmp(&b.0.tile_type).then(a.0.rarity.cmp(&b.0.rarity)).then(b.0.makers.cmp(&a.0.makers)).then(b.0.level.cmp(&a.0.level)));
    v
}

impl Session {
    /// Where a weapon points, as a 15 degree step clockwise from straight ahead (0 to 23): its own heading if it has one, else what the entry face and aim steps
    /// make of it now (so stepping an old build's mount starts from where it already points).
    pub fn heading_of(&self, slot: BodySlot, hex: HexCoord) -> u8 {
        let Some(t) = self.editor.build.part(slot).and_then(|p| p.tile_index_at(hex).map(|i| &p.tiles[i])) else { return 0 };
        if let Some(h) = t.heading {
            return h;
        }
        let deg = pixbots_build::shots::previews(&self.editor.build, &self.flow)
            .into_iter()
            .find(|p| p.slot == slot && p.coord == (hex.q, hex.r))
            .map_or(t.aim as f32 * 60.0, |p| p.angle.to_degrees());
        ((deg / pixbots_build::shots::HEADING_STEP).round() as i32).rem_euclid(24) as u8
    }

    pub fn new(build: Build) -> Self {
        let size = pixbots_build::displacement::of(&build);
        let editor = Editor::new(build);
        let flow = editor.flow();
        Self {
            editor,
            inv_sel: 0,
            show_flow: true,
            flow,
            message: None,
            changed: false,
            unsaved: false,
            save_requested: false,
            show_shots: false,
            parent: None,
            scrub: None,
            delta_cache: std::cell::RefCell::new(None),
            tab: BodySlot::Torso,
            search: String::new(),
            sort: SortMode::Name,
            kind: None,
            typing: false,
            show_paths: true,
            paths_cache: std::cell::RefCell::new(None),
            held_link: None,
            lifted: Vec::new(),
            layouts: Vec::new(),
            opened: Default::default(),
            bots: Default::default(),
            ask: None,
            size,
            stats: Default::default(),
            on_loan: false,
            raise_asked: None,
            moving: None,
        }
    }

    /// The bot as it was just fitted for the fight, for the stat column. What the last edit changed stays marked until the next one.
    pub fn show_stats(&mut self, v: &Vitals) {
        if self.stats.2.as_ref() == Some(&self.editor.build) {
            return;
        }
        self.stats = (std::mem::take(&mut self.stats.1), v.stats(), Some(self.editor.build.clone()));
    }

    pub fn has_stats(&self) -> bool {
        self.stats.2.is_some()
    }

    /// Return a held chassis link back to its original hex (when closing the garage or cancelling).
    pub fn return_held_link(&mut self) {
        if let Some((slot, _, tile)) = self.held_link.take() {
            self.editor.restore_link(slot, tile);
            self.edited();
        }
    }

    /// Auto-fill one part (`slot`) or every part (`None`) from the haul: the tiles that were needed leave the haul, the edit is one undo step per part.
    fn auto_fill(&mut self, slot: Option<BodySlot>, haul: &mut Haul) {
        use pixbots_build::autofill::{fill_build, fill_slot, StockItem};
        let stock: Vec<StockItem> = inventory(haul)
            .into_iter()
            .filter(|(t, _)| matches!(t.tile_type.as_str(), "Amplifier" | "Reflector" | "Elemental Infuser" | "Weapon Mount"))
            .map(|(t, n)| StockItem::new(&t.tile_type, t.rarity, n))
            .collect();
        if stock.is_empty() {
            return self.say("the haul has no reflectors, amplifiers or mounts to lay");
        }
        let (plans, before, after): (Vec<(BodySlot, Vec<Tile>, Vec<(String, u8, (i32, i32))>)>, f64, f64) = match slot {
            Some(s) => match fill_slot(&self.editor.build, s, &stock, None) {
                Some(p) => {
                    let tiles = p.part.tiles.clone();
                    let (b, a) = (p.before, p.after);
                    (vec![(s, tiles, p.placed)], b, a)
                }
                None => return self.say("nothing reaches that part"),
            },
            None => {
                let p = fill_build(&self.editor.build, &stock, None);
                (p.parts.iter().map(|(s, pl)| (*s, pl.part.tiles.clone(), pl.placed.clone())).collect(), p.before, p.after)
            }
        };
        let mut n = 0;
        for (s, mut tiles, placed) in plans {
            if placed.is_empty() {
                continue;
            }
            let before = loose_of(&self.editor.build, &[s]);
            relevel(haul, &on_grid(&self.editor.build, &[s]), &mut [&mut tiles]);
            if self.editor.set_tiles(s, tiles).is_ok() {
                let after = loose_of(&self.editor.build, &[s]);
                self.settle(haul, &before, &after);
                n += placed.len();
            }
        }
        if n == 0 {
            return self.say("no better layout than what is there");
        }
        self.inv_sel = self.inv_sel.min(self.view(haul).len().saturating_sub(1));
        self.edited();
        self.say(format!("auto-filled: {n} tiles, {:.0} to {:.0}", before, after));
    }

    /// Move the replay one step (`dir` 1 or -1), starting it on the part `slot` (default: the torso) if it is not running.
    fn scrub(&mut self, slot: Option<BodySlot>, dir: i32) {
        if self.scrub.is_none() {
            let slot = slot.unwrap_or(BodySlot::Torso);
            let Some(part) = self.editor.build.part(slot) else { return self.say("no such part") };
            let trace = pixbots_build::flow::trace_on_bot(part, &self.flow);
            if trace.is_empty() {
                return self.say("nothing moves in that part");
            }
            self.scrub = Some(Scrub { slot, step: 0, trace });
            self.show_flow = true;
        } else if let Some(sc) = self.scrub.as_mut() {
            let last = sc.trace.len() - 1;
            sc.step = (sc.step as i32 + dir).clamp(0, last as i32) as usize;
        }
        if let Some(sc) = &self.scrub {
            let n = sc.trace[sc.step].len();
            let e: f64 = sc.trace[sc.step].iter().map(|p| p.magnitude).sum();
            self.message = Some((
                format!("{:?} step {}/{}: {} packet{} {:.0}", sc.slot, sc.step + 1, sc.trace.len(), n, if n == 1 { "" } else { "s" }, e).to_lowercase(),
                0.0,
            ));
        }
    }

    /// Rebuild the routes of one part (or the whole bot) from scratch: the routing pieces are lifted and laid again; one undo step, and the haul follows.
    /// Re-lay the routing of one part, or of all. A new layout is kept only if it hits no softer and silences no gun: the builder's own
    /// measure marks deliberate loops down and would tear them out. If the whole-bot layout is worse, each part is tried on its own.
    fn rebuild(&mut self, slot: Option<BodySlot>, haul: &mut Haul) {
        if self.rebuild_if_better(slot, haul) || slot.is_some() {
            return;
        }
        let slots: Vec<BodySlot> = self.editor.build.parts.iter().map(|p| p.slot).collect();
        let kept = slots.into_iter().filter(|s| self.rebuild_if_better(Some(*s), haul)).count();
        if kept > 0 {
            self.say(format!("rebuilt {kept} part{}", if kept == 1 { "" } else { "s" }));
        }
    }

    /// Guns firing, and their damage a second.
    fn firepower(&self) -> (usize, f32) {
        let p = pixbots_build::shots::previews(&self.editor.build, &self.flow);
        (p.len(), p.iter().map(|p| p.hits_for() * p.rate).sum())
    }

    /// Lay the builder's routing and keep it unless it is weaker than what was there; true if it was kept.
    fn rebuild_if_better(&mut self, slot: Option<BodySlot>, haul: &mut Haul) -> bool {
        let (guns, dps) = self.firepower();
        let changed = self.lay_rebuild(slot, haul);
        let (guns_after, dps_after) = self.firepower();
        if changed > 0 && (guns_after < guns || (guns_after == guns && dps_after < dps - 0.5)) {
            for _ in 0..changed {
                self.undo_with_haul(haul);
            }
            self.edited();
            self.say("no better routing than what is there");
            return false;
        }
        changed > 0
    }

    /// The builder's routing laid as it comes; how many parts it changed.
    fn lay_rebuild(&mut self, slot: Option<BodySlot>, haul: &mut Haul) -> usize {
        use pixbots_build::autofill::{rebuild, StockItem};
        let mut stock: Vec<StockItem> = inventory(haul)
            .into_iter()
            .filter(|(t, _)| matches!(t.tile_type.as_str(), "Amplifier" | "Reflector" | "Elemental Infuser" | "Weapon Mount"))
            .map(|(t, n)| StockItem::new(&t.tile_type, t.rarity, n))
            .collect();
        stock.retain(|s| s.count > 0);
        let r = rebuild(&self.editor.build, slot, &stock, None);
        if r.changed.is_empty() {
            self.say("no better routing than what is there");
            return 0;
        }
        let before = loose_of(&self.editor.build, &r.changed);
        let mut plans: Vec<(BodySlot, Vec<Tile>)> = r.changed.iter().filter_map(|s| r.build.part(*s).map(|p| (*s, p.tiles.clone()))).collect();
        relevel(haul, &on_grid(&self.editor.build, &r.changed), &mut plans.iter_mut().map(|p| &mut p.1).collect::<Vec<_>>());
        let mut laid = 0;
        for (s, tiles) in plans {
            if self.editor.set_tiles(s, tiles).is_err() {
                let after = loose_of(&self.editor.build, &r.changed);
                self.settle(haul, &before, &after);
                self.say("could not rebuild that part");
                return laid;
            }
            laid += 1;
        }
        let after = loose_of(&self.editor.build, &r.changed);
        self.settle(haul, &before, &after);
        self.inv_sel = self.inv_sel.min(self.view(haul).len().saturating_sub(1));
        self.edited();
        self.say(format!("rebuilt {} part{}: {:.0} to {:.0}", r.changed.len(), if r.changed.len() == 1 { "" } else { "s" }, r.before, r.after));
        laid
    }

    /// The coach's lines for the bot on the grid and the tiles in the haul (`pixbots_build::coach`).
    pub fn breaks(&self) -> Vec<(BodySlot, (i32, i32))> {
        pixbots_build::coach::breaks(&self.editor.build, &self.flow)
    }

    pub fn coach(&self, haul: &Haul) -> Vec<String> {
        let spare: Vec<pixbots_build::coach::Spare> = inventory(haul).into_iter().map(|(t, n)| (t.tile_type, n)).collect();
        pixbots_build::coach::advise(&self.editor.build, &self.flow, &spare)
    }

    /// FIX ROUTING: re-lay every part's routing (the same work as REBUILD ALL), then say what it did in plain words: which guns came alive and what the
    /// firepower did. If it finds nothing better, say what the coach thinks is wrong instead of a bare "nothing".
    fn fix_routing(&mut self, haul: &mut Haul) {
        let count = |s: &Session| pixbots_build::shots::previews(&s.editor.build, &s.flow).len();
        let dps = |s: &Session| -> f32 { pixbots_build::shots::previews(&s.editor.build, &s.flow).iter().map(|p| p.hits_for() * p.rate).sum() };
        let (guns_before, dps_before) = (count(self), dps(self));
        self.rebuild(None, haul);
        let (guns_after, dps_after) = (count(self), dps(self));
        if guns_after == guns_before && (dps_after - dps_before).abs() < 0.5 {
            let first = self.coach(haul).into_iter().next().unwrap_or_default();
            return self.say(format!("fix routing found nothing better to lay. {}", first.to_lowercase()));
        }
        let fed = guns_after.saturating_sub(guns_before);
        let mut text = format!("fixed routing: {dps_before:.0} to {dps_after:.0} dps");
        if fed > 0 {
            text.push_str(&format!(", {fed} silent gun{} now fire{}", if fed == 1 { "" } else { "s" }, if fed == 1 { "s" } else { "" }));
        }
        text.push_str(" (Z undoes)");
        self.say(text);
    }

    /// Is a Drone Bay's own field open (the plates shown are the drone's, not the bot's)?
    pub fn in_drone(&self) -> bool {
        self.parent.is_some()
    }

    /// Open the bay at `t`, or close the open field and write it back.
    fn toggle_drone(&mut self, t: Option<Target>) {
        if let Some((main, (slot, hex))) = self.parent.take() {
            let sub = std::mem::replace(&mut self.editor, main);
            let field = sub.build.parts.into_iter().next();
            if let Some(field) = field {
                if let Err(e) = self.editor.set_loadout(slot, HexCoord::new(hex.0, hex.1), field) {
                    self.say(e.say());
                }
            }
            self.tab = slot;
            self.edited();
            self.say("drone field saved into its bay");
            return;
        }
        let Some(t) = t else { return self.say("point at a drone bay") };
        let Some(tile) = self.tile_at(t) else { return self.say("point at a drone bay") };
        let Some(field) = tile.loadout.as_deref().filter(|_| tile.tile_type == "Drone Bay") else { return self.say("that is not a drone bay") };
        let sub = Build { name: "Drone".into(), parts: vec![field.clone()] };
        let main = std::mem::replace(&mut self.editor, Editor::new(sub));
        self.parent = Some((main, t));
        // the field is a one-part build of its own: show that part, not the tab the bay sits on (the tile popup looks the tab up)
        self.tab = self.editor.build.parts[0].slot;
        self.changed = true;
        self.flow = self.editor.flow();
        self.say("drone field open: B to close");
    }

    fn say(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), 0.0));
    }

    /// Put a part into its slot, just as it is: the old part is remembered (`layouts.rs`) and its loose tiles go back to the haul, so nothing is lost. One undo
    /// step. Returns how many tiles went back.
    pub fn try_part(&mut self, mut part: pixbots_build::model::Part, haul: &mut Haul) -> Result<usize, pixbots_build::editor::EditError> {
        let worn = self.editor.build.part(part.slot).cloned();
        for raised in self.layouts.iter().map(|l| &l.part).chain(&worn) {
            part.keep_growth(raised);
        }
        let tiles = self.editor.replace_part(part)?;
        self.bring_back(&tiles, haul);
        if let Some(worn) = worn {
            self.remember(worn);
        }
        self.edited();
        Ok(tiles.len())
    }

    /// Put a part from the library into its slot, and say so.
    pub fn use_part(&mut self, part: pixbots_build::model::Part, haul: &mut Haul) {
        let name = part.name.clone();
        match self.try_part(part, haul) {
            Ok(n) => self.say(format!("fitted {name}: {n} loose tile{} went back to the haul (Z undoes)", if n == 1 { "" } else { "s" })),
            Err(e) => self.say(e.say()),
        }
    }

    /// Set the element of the tile at `t` to `syn` (the picker on the flat screen's tile popup).
    pub fn set_element(&mut self, t: Target, syn: u8) {
        match self.editor.set_element(t.0, HexCoord::new((t.1).0, (t.1).1), syn) {
            Ok(s) => {
                let name = self
                    .editor
                    .build
                    .part(t.0)
                    .and_then(|p| p.tiles.iter().find(|x| (x.coord.q, x.coord.r) == t.1))
                    .map_or("", |x| pixbots_build::flow::element_name(&x.tile_type, s))
                    .to_uppercase();
                self.edited();
                self.say(format!("now {name}"));
            }
            Err(e) => self.say(e.say()),
        }
    }

    pub fn set_decoy_sync(&mut self, at: Target, target: Option<(BodySlot, i32, i32)>) {
        if let Some(t) = self.editor.build.parts.iter_mut().find(|p| p.slot == at.0).and_then(|p| p.tiles.iter_mut().find(|t| (t.coord.q, t.coord.r) == at.1)) {
            t.decoy_sync = target;
            self.edited();
            self.say(match target {
                None => "sync: even spread".to_string(),
                Some((sl, _, _)) => format!("synced to {}", slot_short(sl).to_lowercase()),
            });
        }
    }

    fn edited(&mut self) {
        if !self.in_drone() {
            self.size = pixbots_build::displacement::of(&self.editor.build);
        }
        self.scrub = None; // a replay of the old layout would lie
        *self.paths_cache.borrow_mut() = None;
        self.changed = true;
        self.unsaved = true;
        self.flow = self.editor.flow();
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some((_, age)) = self.message.as_mut() {
            *age += dt;
        }
        if self.message.as_ref().is_some_and(|(_, a)| *a > 4.0) {
            self.message = None;
        }
    }

    /// The haul as the player sees it: filtered by the search text and the type, in the chosen order. `inv_sel` indexes this list.
    pub fn view(&self, haul: &Haul) -> Vec<(LootTile, u32)> {
        let q = self.search.trim().to_lowercase();
        let mut v: Vec<(LootTile, u32)> = inventory(haul)
            .into_iter()
            .filter(|(t, _)| {
                (q.is_empty() || t.tile_type.to_lowercase().contains(&q)) && self.kind.is_none_or(|k| pixbots_build::flow::category_of(&t.tile_type) == k)
            })
            .collect();
        match self.sort {
            SortMode::Name => {}
            SortMode::Rarity => v.sort_by(|a, b| b.0.rarity.cmp(&a.0.rarity).then(a.0.tile_type.cmp(&b.0.tile_type))),
            SortMode::Count => v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.tile_type.cmp(&b.0.tile_type))),
        }
        v
    }

    /// The directions a tile's packets leave by, over a whole run of the part (for the static path arrows): (hex, face), each once.
    pub fn paths(&self, slot: BodySlot) -> Vec<((i32, i32), u8)> {
        let Some(part) = self.editor.build.part(slot) else { return Vec::new() };
        let key = (
            slot,
            self.flow.generated.to_bits(),
            self.editor.build.parts.iter().map(|p| p.tiles.len()).sum::<usize>(),
            self.flow.delivered(OutputKind::Weapon).to_bits(),
        );
        if let Some((k, v)) = self.paths_cache.borrow().as_ref() {
            if *k == key {
                return v.clone();
            }
        }
        // (a limb with a reactor of its own is fed by the torso all the same: until 2027-01-01 those arrows went out)
        let mut out: Vec<((i32, i32), u8)> = Vec::new();
        for step in pixbots_build::flow::trace_on_bot(part, &self.flow) {
            for p in step {
                if !out.contains(&(p.coord, p.dir)) {
                    out.push((p.coord, p.dir));
                }
            }
        }
        *self.paths_cache.borrow_mut() = Some((key, out.clone()));
        out
    }

    /// Drag a tile from one hex to another (lift it, place it; if the new hex refuses it the move is undone).
    pub fn move_tile(&mut self, src: Target, dst: Target, haul: &mut Haul) {
        let Some(tile) = self.tile_at(src).cloned() else { return };
        if pixbots_build::flow::is_link(&tile.tile_type) {
            // a link goes by the hand and never through the haul: put down where it may go, or back where it was
            self.apply(GarageAction::Remove, Some(src), haul);
            self.apply(GarageAction::Place, Some(dst), haul);
            self.return_held_link();
            return;
        }
        let keep = self.inv_sel;
        self.apply(GarageAction::Remove, Some(src), haul);
        let lifted = bays::as_loot(&tile);
        let found = self.view(haul).iter().position(|(t, _)| *t == lifted);
        if let Some(i) = found {
            self.inv_sel = i;
        }
        if found.is_none() {
            self.apply(GarageAction::Undo, None, haul);
            self.inv_sel = keep;
            return;
        }
        self.lifted.pop();
        self.moving = Some(tile.clone());
        self.apply(GarageAction::Place, Some(dst), haul);
        self.moving = None;
        if self.tile_at(dst).map(|t| (&t.tile_type, t.rarity)) != Some((&tile.tile_type, tile.rarity)) {
            self.apply(GarageAction::Undo, None, haul);
            self.say("it does not fit there");
        } else {
            self.say(format!("moved {}", tile.tile_type.to_lowercase()));
        }
        self.inv_sel = keep.min(self.view(haul).len().saturating_sub(1));
    }

    /// Change the search text: the list changes, so the pick goes back to the top and the tooltip is worked out again.
    pub fn set_search(&mut self, text: String) {
        self.search = text;
        self.inv_sel = 0;
        *self.delta_cache.borrow_mut() = None;
    }

    pub fn selected(&self, haul: &Haul) -> Option<LootTile> {
        if let Some((_, _, ref t)) = self.held_link {
            return Some(bays::as_loot(t));
        }
        self.view(haul).get(self.inv_sel).map(|(t, _)| t.clone())
    }

    /// Select a specific haul entry by name and rarity (scripts and tests).
    pub fn select(&mut self, haul: &Haul, name: &str, rarity: u8) -> bool {
        match self.view(haul).iter().position(|(t, _)| t.tile_type.eq_ignore_ascii_case(name) && t.rarity == rarity) {
            Some(i) => {
                self.inv_sel = i;
                true
            }
            None => false,
        }
    }

    pub(crate) fn tile_at(&self, (slot, (q, r)): Target) -> Option<&Tile> {
        let part = self.editor.build.part(slot)?;
        part.tile_index_at(HexCoord::new(q, r)).map(|i| &part.tiles[i]) // any hex of a three-hex tile
    }

    /// Do one editor action. `target` is the hex the cursor (or the script line) points at.
    pub fn apply(&mut self, a: GarageAction, target: Option<Target>, haul: &mut Haul) {
        let hex = |t: Target| (t.0, HexCoord::new((t.1).0, (t.1).1));
        if self.held_link.is_some()
            && matches!(
                a,
                GarageAction::InvPrev
                    | GarageAction::InvNext
                    | GarageAction::TabNext
                    | GarageAction::TabPrev
                    | GarageAction::SortNext
                    | GarageAction::FilterNext
                    | GarageAction::SellOne
                    | GarageAction::SellUpTo(_)
                    | GarageAction::AutoFill
                    | GarageAction::AutoFillAll
                    | GarageAction::Rebuild
                    | GarageAction::RebuildAll
                    | GarageAction::FixRouting
                    | GarageAction::Undo
                    | GarageAction::Redo
                    | GarageAction::Remove
                    | GarageAction::ClearGrid
                    | GarageAction::Save
                    | GarageAction::Drone
            )
        {
            return self.say("put down what you are holding first");
        }
        match a {
            GarageAction::InvPrev | GarageAction::InvNext => {
                let n = self.view(haul).len();
                if n > 0 {
                    self.inv_sel = if a == GarageAction::InvNext { (self.inv_sel + 1) % n } else { (self.inv_sel + n - 1) % n };
                }
            }
            GarageAction::TabNext | GarageAction::TabPrev => {
                let slots: Vec<BodySlot> = self.editor.build.parts.iter().map(|p| p.slot).collect();
                if let Some(i) = slots.iter().position(|s| *s == self.tab).or(Some(0)).filter(|_| !slots.is_empty()) {
                    let n = slots.len();
                    self.tab = slots[if a == GarageAction::TabNext { (i + 1) % n } else { (i + n - 1) % n }];
                }
            }
            GarageAction::SortNext => {
                self.sort = self.sort.next();
                self.inv_sel = 0;
                self.say(format!("sorted by {}", self.sort.label().to_lowercase()));
            }
            GarageAction::FilterNext => {
                self.kind = match self.kind {
                    None => Some(0),
                    Some(k) if k >= 6 => None,
                    Some(k) => Some(k + 1),
                };
                self.inv_sel = 0;
                self.say(format!("showing {}", kind_label(self.kind).to_lowercase()));
            }
            GarageAction::TogglePaths => {
                self.show_paths = !self.show_paths;
                self.say(if self.show_paths { "path arrows on" } else { "path arrows off" });
            }
            GarageAction::ToggleFlat => {} // the app owns the view
            GarageAction::Flow => {
                self.show_flow = !self.show_flow;
                self.say(if self.show_flow { "energy view on" } else { "energy view off" });
            }
            GarageAction::Undo => {
                if self.undo_with_haul(haul) {
                    self.edited();
                    self.say("undone");
                } else {
                    self.say("nothing to undo");
                }
            }
            GarageAction::Redo => {
                if self.redo_with_haul(haul) {
                    self.edited();
                    self.say("redone");
                } else {
                    self.say("nothing to redo");
                }
            }
            GarageAction::Save => {
                if self.in_drone() {
                    self.say("close the drone field first (B)");
                } else {
                    self.save_requested = true
                }
            }
            GarageAction::Drone => self.toggle_drone(target),
            GarageAction::Pattern | GarageAction::Aim | GarageAction::Charge | GarageAction::Group | GarageAction::GroupPart => {
                let Some(t) = target else { return self.say("point at a weapon mount") };
                let (slot, h) = hex(t);
                let r = if a == GarageAction::Group {
                    self.editor.cycle_group(slot, h).map(|g| format!("this weapon is now in fire group {} alone (the FIRE GROUPS button sets several)", g + 1))
                } else if a == GarageAction::GroupPart {
                    self.editor.group_part_like(slot, h).map(|n| format!("{} other mount{} moved into the same fire groups", n, if n == 1 { "" } else { "s" }))
                } else if a == GarageAction::Charge {
                    self.editor.cycle_charge(slot, h).map(|c| if c == 1 { "charge off: it fires every volley".to_string() } else { format!("charge {c}x: it banks {c} volleys and fires one blast") })
                } else if let (true, Some(tile)) = (
 a == GarageAction::Pattern,
 self.editor.build.part(slot).and_then(|p| p.tiles.iter().find(|t| t.coord == h && pixbots_build::editor::mode_count(t) > 0)).cloned(),
) {
                    // the same key steps a tile's mode: a rack's warhead, a Mythic Chopper's split, a Mythic Actuator's ramming style
                    self.editor.set_mode(slot, h, tile.mode + 1).map(|m| match tile.tile_type.as_str() {
                        "Missile Rack" if m == 0 => "missile rack: SEEKING, the missiles steer onto the nearest enemy".to_string(),
                        "Missile Rack" => format!("missile rack: AREA, the missiles fly straight and their blast is {:.0}% wider", pixbots_sim::tune().area_bonus[tile.rarity.min(4) as usize] * 100.0),
                        "Chopper" => format!("chopper: the mount beside it fires {} smaller shots at once", pixbots_build::shots::SPLITS[m as usize % 4]),
                        "Directional Conduit" if m == 1 => "conduit: GATHER, energy from every side goes out its exit face (R turns the exit)".to_string(),
                        "Directional Conduit" => "conduit: PIPE, energy passes straight through it".to_string(),
                        "Resonator" => format!("resonator order: {}", pixbots_build::flow::RESONATOR_ORDERS[m as usize % 6]),
                        "Elemental Infuser" => {
                            let (raw, other) = pixbots_build::flow::mythic_infusion(m);
                            format!("infuser setting {} of 5: turns {:.0}% of raw and {:.0}% of every other element into its own", pixbots_build::flow::infusion_setting(m), raw * 100.0, other * 100.0)
                        }
                        _ => ["actuator: VELOCITY, faster, rams hit softer", "actuator: EMBER, slower, rams hit harder and set the target burning", "actuator: BALANCED, rams knock the target back hard"][m as usize % 3].to_string(),
                    })
                } else if a == GarageAction::Pattern {
                    self.editor.cycle_pattern(slot, h).map(|p| format!("firing pattern: {}", pixbots_sim::FirePattern::from_index(p as usize).name().to_lowercase()))
                } else {
                    let to = (self.heading_of(slot, h) + 1) % 24;
                    self.editor.set_heading(slot, h, Some(to)).map(|_| format!("aim turned to {} degrees from straight ahead (the WEAPONS screen has a dial for it)", to as u32 * 15))
                };
                match r {
                    Ok(msg) => {
                        self.edited();
                        self.say(msg);
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::AutoFill => self.auto_fill(target.map(|t| t.0), haul),
            GarageAction::AutoFillAll => self.auto_fill(None, haul),
            GarageAction::Rebuild => self.rebuild(target.map(|t| t.0), haul),
            GarageAction::RebuildAll => self.rebuild(None, haul),
            GarageAction::FixRouting => self.fix_routing(haul),
            GarageAction::SellOne => {
                let Some(t) = self.selected(haul) else { return self.say("pick a tile in the haul list to sell") };
                if haul.count(&t) == 0 {
                    return self.say("none of that left to sell");
                }
                if t.makers {
                    return self.say(format!("the {} is its maker's own: it is not for sale", t.name().to_lowercase()));
                }
                self.give_up(vec![(t, 1)], haul);
            }
            GarageAction::SellUpTo(max) => {
                let give: Vec<(LootTile, u32)> = haul.tiles.iter().filter(|(t, _)| t.rarity <= max && !t.makers).cloned().collect();
                if give.is_empty() {
                    return self.say("nothing of that rarity to sell");
                }
                self.give_up(give, haul);
            }
            GarageAction::TestRange | GarageAction::Codex | GarageAction::Bots | GarageAction::Parts | GarageAction::Groups | GarageAction::Weapons | GarageAction::Diy | GarageAction::Sculpt | GarageAction::PaintShop => {} // the app handles these
            GarageAction::ClearGrid => {
                let slot = target.map(|t| t.0).unwrap_or(self.tab);
                let Some(part) = self.editor.build.part(slot) else { return self.say("no such part") };
                let (kept, lifted): (Vec<_>, Vec<_>) = part.tiles.iter().cloned().partition(|t| t.is_fixed);
                if lifted.is_empty() {
                    return self.say("nothing loose to lift");
                }
                match self.editor.set_tiles(slot, kept) {
                    Ok(()) => {
                        let n = lifted.len();
                        self.bring_back(&lifted, haul);
                        self.edited();
                        self.say(format!("{n} tile{} back in the haul", if n == 1 { "" } else { "s" }));
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::AutoUpgrade => {
                let slot = target.map(|t| t.0).unwrap_or(self.tab);
                let flow = self.editor.flow();
                let Some(part) = self.editor.build.part(slot) else { return self.say("no such part") };
                let mut cands: Vec<(HexCoord, u8, u8, f64)> = part.tiles.iter().filter_map(|t| flow.part(slot).and_then(|pf| pf.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r))).filter(|c| c.energy > 0.0).map(|c| (t.coord, t.rarity, t.level.max(1), c.energy))).collect();
                cands.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));
                let (mut left, mut plan) = (haul.scrap, Vec::new());
                loop {
                    let mut any = false;
                    for c in cands.iter_mut() {
                        let cost = pixbots_sim::upgrade_cost(c.1, c.2);
                        if c.2 < pixbots_sim::MAX_TILE_LEVEL && left >= cost && plan.len() < 200 {
                            left -= cost;
                            c.2 += 1;
                            plan.push(c.0);
                            any = true;
                        }
                    }
                    if !any {
                        break;
                    }
                }
                if plan.is_empty() {
                    return self.say(if cands.is_empty() { "no tile on this part carries energy".to_string() } else { format!("not enough scrap ({} in the haul)", haul.scrap) });
                }
                let was: Vec<(HexCoord, LootTile)> = part.tiles.iter().map(|t| (t.coord, bays::as_loot(t))).collect();
                match self.editor.upgrade_batch(slot, &plan, pixbots_sim::MAX_TILE_LEVEL) {
                    Ok(n) => {
                        for (h, old) in was {
                            self.follow_hex(slot, h, &old, haul);
                        }
                        let spent = haul.scrap - left;
                        haul.scrap = left;
                        self.edited();
                        self.say(format!("{n} upgrade{} for {spent} scrap ({left} left)", if n == 1 { "" } else { "s" }));
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::ShowScrap => self.say(format!("{} scrap: sell tiles for it (common 10, uncommon 25, rare 75, legendary 250, mythic 1000), spend it on tile upgrades (twice a tile's value per level)", haul.scrap)),
            GarageAction::Upgrade => {
                let Some(t) = target else { return self.say("point at a tile") };
                let (slot, h) = hex(t);
                let Some(tile) = self.editor.build.part(slot).and_then(|p| p.tile_index_at(h).map(|i| p.tiles[i].clone())) else { return self.say("nothing there") };
                let cost = pixbots_sim::upgrade_cost(tile.rarity, tile.level);
                if haul.scrap < cost {
                    return self.say(format!("an upgrade costs {cost} scrap and you have {}", haul.scrap));
                }
                match self.editor.upgrade(slot, h, pixbots_sim::MAX_TILE_LEVEL) {
                    Ok(level) => {
                        self.follow_hex(slot, h, &bays::as_loot(&tile), haul);
                        haul.scrap -= cost;
                        self.edited();
                        self.say(format!("{} is now level {level} (-{cost} scrap, {} left)", tile.tile_type.to_lowercase(), haul.scrap));
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::Promote => {
                let Some(t) = target else { return self.say("point at a tile") };
                let (slot, h) = hex(t);
                let Some(tile) = self.editor.build.part(slot).and_then(|p| p.tile_index_at(h).map(|i| p.tiles[i].clone())) else { return self.say("nothing there") };
                if tile.is_fixed {
                    return self.say("that is part of the chassis");
                }
                let Some(cost) = pixbots_sim::promote_cost(tile.rarity) else { return self.say("it is already mythic") };
                if haul.scrap < cost {
                    return self.say(format!("raising its rarity costs {cost} scrap and you have {}", haul.scrap));
                }
                match self.editor.promote(slot, h) {
                    Ok(r) => {
                        self.follow_hex(slot, h, &bays::as_loot(&tile), haul);
                        haul.scrap -= cost;
                        self.edited();
                        self.say(format!("{} is now {} (-{cost} scrap, {} left)", tile.tile_type.to_lowercase(), pixbots_sim::loot::RARITY_NAMES[r.min(4) as usize].to_lowercase(), haul.scrap));
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::RaisePart => self.raise_part(haul),
            GarageAction::ScrubNext => self.scrub(target.map(|t| t.0), 1),
            GarageAction::ScrubPrev => self.scrub(target.map(|t| t.0), -1),
            GarageAction::ScrubOff => self.scrub = None,
            GarageAction::Kit | GarageAction::KitAll | GarageAction::Paint(_) | GarageAction::QuickPaint => {} // the app handles these (it owns the kit choice and the wallet)
            GarageAction::Place => {
                let Some(t) = target else { return self.say("point at a hex") };
                let (slot, h) = hex(t);
                if let Some((orig_slot, orig_hex, tile)) = self.held_link.take() {
                    if slot != orig_slot {
                        self.held_link = Some((orig_slot, orig_hex, tile));
                        return self.say("it stays on its own part");
                    }
                    let name = tile.tile_type.to_lowercase();
                    if h == orig_hex {
                        self.editor.restore_link(orig_slot, tile);
                        self.edited();
                        return self.say(format!("{name} returned"));
                    }
                    let ok_empty = self.editor.build.part(orig_slot).is_some_and(|p| p.hexes.contains(&h) && p.tile_index_at(h).is_none());
                    if !ok_empty {
                        self.held_link = Some((orig_slot, orig_hex, tile));
                        return self.say("that hex is taken, or not on this part");
                    }
                    self.editor.restore_link(orig_slot, tile);
                    match self.editor.move_link(orig_slot, orig_hex, h) {
                        Ok(()) => {
                            self.edited();
                            self.say(format!("moved {name}"));
                        }
                        Err(e) => self.say(e.say()),
                    }
                    return;
                }
                let Some(item) = self.selected(haul) else { return self.say("the haul is empty (F4 grants tiles while testing)") };
                if haul.count(&item) == 0 {
                    return self.say("none of that left");
                }
                if self.in_drone() && item.tile_type == "Drone Bay" {
                    return self.say("no drone bay inside a drone");
                }
                let same = |t: &Tile| bays::as_loot(t) == item;
                let known = self.lifted.iter().rposition(same);
                let tile = self.moving.take().or_else(|| known.map(|i| self.lifted[i].clone())).unwrap_or_else(|| {
                    let mut fresh = Tile::fresh(&item.tile_type, item.rarity);
                    fresh.level = item.level;
                    fresh.makers = item.makers;
                    fresh
                });
                let bay = (item.tile_type == bays::BAY).then(|| self.bay_from(tile.clone(), haul)).flatten();
                match self.editor.place(slot, h, bay.as_ref().map_or(tile, |b| b.0.clone())) {
                    Ok(()) => {
                        if let Some(i) = known {
                            self.lifted.remove(i);
                        }
                        match bay {
                            Some((_, stock, opened)) => (*haul, self.opened) = (stock, opened),
                            None => _ = haul.take(&item),
                        }
                        let n = self.view(haul).len();
                        self.inv_sel = self.inv_sel.min(n.saturating_sub(1));
                        self.edited();
                        self.say(format!("placed {}", item.tile_type.to_lowercase()));
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::Remove => {
                let Some(t) = target else { return self.say("point at a tile") };
                let (slot, h) = hex(t);
                if self.tile_at(t).is_some_and(|tile| pixbots_build::flow::is_link(&tile.tile_type)) {
                    match self.editor.lift_link(slot, h) {
                        Ok(tile) => {
                            let name = tile.tile_type.to_lowercase();
                            self.held_link = Some((slot, h, tile));
                            self.edited();
                            self.say(format!("holding {name}: click an empty hex of this part to place it"));
                        }
                        Err(e) => self.say(e.say()),
                    }
                    return;
                }
                match self.editor.remove(slot, h) {
                    Ok(tile) => {
                        self.bring_back([&tile], haul);
                        self.edited();
                        self.say(format!("{} back in the haul", tile.tile_type.to_lowercase()));
                        if self.lifted.len() >= LIFTED_KEPT {
                            self.lifted.remove(0);
                        }
                        self.lifted.push(tile); // (a Drone Bay's field is laid again from the haul: `bay_from`)
                    }
                    Err(e) => self.say(e.say()),
                }
            }
            GarageAction::Rotate | GarageAction::Element | GarageAction::Face(_) => {
                let Some(t) = target else { return self.say("point at a tile") };
                let (slot, h) = hex(t);
                let r = match a {
                    GarageAction::Rotate => self.editor.rotate(slot, h).map(|_| "turned".to_string()),
                    GarageAction::Element => self.editor.cycle_element(slot, h).map(|s| format!("now {}", SYN_NAMES[s as usize % SYN_NAMES.len()])),
                    GarageAction::Face(d) => self.editor.toggle_face(slot, h, d).map(|_| format!("face {} toggled", DIR_NAMES[d as usize % 6])),
                    _ => unreachable!(),
                };
                match r {
                    Ok(msg) => {
                        self.edited();
                        self.say(msg);
                    }
                    Err(e) => self.say(e.say()),
                }
            }
        }
    }

    /// Undo and redo move tiles between the build and the haul, so the haul must follow: compare the tile sets before and after.
    fn undo_with_haul(&mut self, haul: &mut Haul) -> bool {
        let before = loose_of(&self.editor.build, &ALL_SLOTS);
        if !self.editor.undo() {
            return false;
        }
        let after = loose_of(&self.editor.build, &ALL_SLOTS);
        self.settle(haul, &before, &after);
        true
    }

    fn redo_with_haul(&mut self, haul: &mut Haul) -> bool {
        let before = loose_of(&self.editor.build, &ALL_SLOTS);
        if !self.editor.redo() {
            return false;
        }
        let after = loose_of(&self.editor.build, &ALL_SLOTS);
        self.settle(haul, &before, &after);
        true
    }

    /// Plate tints for the energy view: dim where nothing flows, the element's colour where it does (brighter for more energy), red where it loops.
    pub fn tints(&self, roll: &RollMesh) -> Vec<Option<[f32; 3]>> {
        roll.cells.iter().map(|c| c.info.as_ref().and_then(|info| self.tint_for(info.slot, info.hex))).collect()
    }

    /// The energy view's colour of one hex (None when the view is off).
    pub fn tint_for(&self, slot: BodySlot, hex: (i32, i32)) -> Option<[f32; 3]> {
        if !self.show_flow {
            return None;
        }
        let info = (slot, hex);
        if let Some(sc) = &self.scrub {
            if slot != sc.slot {
                return Some([0.18, 0.19, 0.23]);
            }
            // now: bright in the packet's element; already crossed: dim in it; not yet reached: dark
            if let Some(p) = sc.trace[sc.step].iter().find(|p| p.coord == hex) {
                let e = element_rgb(p.dominant);
                return Some([e[0].max(0.5), e[1].max(0.5), e[2].max(0.5)]);
            }
            let crossed = sc.trace[..sc.step].iter().any(|st| st.iter().any(|p| p.coord == hex));
            return Some(if crossed { [0.38, 0.40, 0.46] } else { [0.20, 0.21, 0.26] });
        }
        let max = self.flow.part(slot).map_or(0.0, |p| p.cells.iter().map(|x| x.energy).fold(0.0, f64::max)).max(1.0);
        let cell = self.flow.part(slot).and_then(|p| p.cell(hex));
        // a reactor is where the energy starts: it is not "entered" by packets, so light it as the source
        if let Some(t) = self.tile_at(info).filter(|t| pixbots_build::flow::is_reactor(&t.tile_type)) {
            return Some(element_rgb(t.syn));
        }
        Some(match cell {
            None => [0.30, 0.32, 0.38],
            Some(cf) if cf.looping || cf.overload => [1.0, 0.18, 0.18],
            Some(cf) => {
                let k = (0.35 + 0.65 * (cf.energy / max).sqrt()) as f32;
                let e = element_rgb(cf.dominant());
                [e[0] * k, e[1] * k, e[2] * k]
            }
        })
    }

    /// The right-hand panel: haul list, summary, hints.
    pub fn panel(&self, haul: &Haul) -> Panel {
        let inv = self.view(haul);
        let elsewhere = self.in_other_bots();
        let rows = inv
            .iter()
            .enumerate()
            .map(|(i, (t, n))| {
                // a tile's own element is the one it is placed with (the default for its type): shown so the stash can be read without placing anything
                let syn = Tile::fresh(&t.tile_type, t.rarity).syn.filter(|_| t.tile_type != "Drone Bay");
                let name = syn.map_or(String::new(), |s| format!("  {}", SYN_NAMES[s as usize % SYN_NAMES.len()].to_uppercase()));
                let used = if elsewhere.contains(t) { "  IN USE" } else { "" }; // (by another bot)
                (
                    format!("{}{} x{}{}{used}", t.name().to_uppercase(), if t.level > 1 { format!(" L{}", t.level) } else { String::new() }, n, name),
                    t.rarity,
                    i == self.inv_sel,
                    syn,
                )
            })
            .collect();
        let mut summary = Vec::new();
        summary.push(format!("MADE {:.0}   TO WEAPONS {:.0}", self.flow.generated, self.flow.delivered(OutputKind::Weapon)));
        if let Some(cap) = self.editor.budget {
            summary.push(format!("POINTS {} OF {}  (ON A BUDGET)", pixbots_build::budget::points(&self.editor.build), cap));
        }
        summary.push(format!(
            "BANKS {:.0}   MOVEMENT {:.0}   LOST {:.0}",
            self.flow.delivered(OutputKind::Store),
            self.flow.delivered(OutputKind::Mobility),
            self.flow.lost()
        ));
        // one line each, naming the parts: the stock builds carry loops of their own, and a line per tile would bury the panel
        let loops: Vec<String> = self
            .flow
            .parts
            .iter()
            .filter(|p| p.saturated || p.cells.iter().any(|c| c.looping))
            .filter_map(|p| p.slot)
            .map(|s| format!("{s:?}").to_uppercase())
            .collect();
        if !loops.is_empty() {
            summary.push(format!("! LOOPS IN {}", loops.join(", ")));
        }
        let over: Vec<String> =
            self.flow.parts.iter().filter(|p| p.cells.iter().any(|c| c.overload)).filter_map(|p| p.slot).map(|s| format!("{s:?}").to_uppercase()).collect();
        if !over.is_empty() {
            summary.push(format!("! OVERLOAD IN {}", over.join(", ")));
        }
        if !self.editor.build.parts.iter().any(|p| p.tiles.iter().any(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack"))) {
            summary.push("! NO WEAPON MOUNTS".to_string());
        }
        let previews = pixbots_build::shots::previews(&self.editor.build, &self.flow);
        if !previews.is_empty() {
            let dps: f32 = previews.iter().map(|p| p.hits_for() * p.rate).sum();
            let volley: f32 = previews.iter().map(|p| p.hits_for()).sum();
            summary.push(format!("FIREPOWER: {:.0} DPS   {:.0} VOLLEY ({} MOUNTS)", dps, volley, previews.len()));
        }
        let stats = if self.in_drone() {
            Vec::new()
        } else {
            pixbots_build::vitals::changes(&self.stats.0, &self.stats.1).into_iter().map(|(s, c)| (format!("{} {}", s.name, s.text()), c)).collect()
        };
        let mut shots = Vec::new();
        if self.show_shots {
            for p in &previews {
                shots.push(format!(
                    "{} {:.0} DMG {:.1} PER S {}",
                    slot_short(p.slot),
                    p.hits_for(),
                    p.rate,
                    SYN_NAMES[p.elem as usize % SYN_NAMES.len()].to_uppercase()
                ));
            }
            if previews.is_empty() {
                shots.push("NO MOUNT IS FED, NOTHING FIRES".to_string());
            }
        }
        Panel {
            rows,
            summary,
            stats,
            shots,
            hints: vec![
                "CLICK PLACE  RIGHT-CLICK LIFT".into(),
                "R TURN  T ELEMENT  1-6 FACES".into(),
                "WHEEL OR BRACKET KEYS CHOOSE".into(),
                "F ENERGY  Z UNDO  X REDO  S SAVE".into(),
                "K KIT FOR THIS PART  L KIT FOR ALL".into(),
                "LETTERS P O I PAINT  Y QUICK PAINT".into(),
                "B OPEN OR CLOSE A DRONE BAY FIELD".into(),
                "U AUTO-FILL THIS PART  J AUTO-FILL ALL".into(),
                "N PATTERN  M AIM  C CHARGE  (WEAPONS BUTTON)".into(),
                "ZERO KEY: FIRE GROUP  9: WHOLE PART".into(),
                "G REBUILD ROUTES  H REBUILD ALL".into(),
                ", . STEP THE ENERGY  / BACK TO ALL".into(),
            ],
            message: self.message.as_ref().map(|(m, _)| m.to_uppercase()),
            unsaved: self.unsaved,
        }
    }

    /// What the energy to the weapons would become if the hovered tile were lifted off (a tile), or the selected haul tile placed there (an empty hex).
    /// Worked out with the real simulator on a copy, and remembered while the hover, the build and the selection stay the same.
    fn delta_text(&self, t: Target, haul: &Haul) -> Option<String> {
        let now = self.flow.delivered(OutputKind::Weapon);
        let key = (t, self.inv_sel, now.to_bits(), self.flow.generated.to_bits(), self.editor.build.parts.iter().map(|p| p.tiles.len()).sum::<usize>());
        if let Some((k, text)) = self.delta_cache.borrow().as_ref() {
            if *k == key {
                return text.clone();
            }
        }
        let (slot, h) = (t.0, HexCoord::new((t.1).0, (t.1).1));
        let mut ed = Editor::new(self.editor.build.clone());
        let label = if self.tile_at(t).is_some() {
            if self.tile_at(t).is_some_and(|x| x.is_fixed) {
                None
            } else {
                ed.remove(slot, h).ok().map(|x| format!("LIFTING IT OFF: {}", x.tile_type.to_uppercase()))
            }
        } else if let Some((orig_slot, orig_hex, ref link)) = self.held_link {
            if slot == orig_slot {
                ed.restore_link(orig_slot, link.clone());
                ed.move_link(orig_slot, orig_hex, h).ok().map(|_| format!("PLACING {} HERE", link.tile_type.to_uppercase()))
            } else {
                None
            }
        } else {
            self.selected(haul).filter(|i| haul.count(i) > 0).and_then(|item| {
                ed.place(slot, h, Tile::fresh(&item.tile_type, item.rarity)).ok().map(|_| format!("PLACING {} HERE", item.tile_type.to_uppercase()))
            })
        };
        let text = label.map(|l| {
            let after = pixbots_build::simulate_build(&ed.build).delivered(OutputKind::Weapon);
            let d = after - now;
            format!("{l}: WEAPONS {:.0} TO {:.0} ({}{:.0})", now, after, if d >= 0.0 { "+" } else { "-" }, d.abs())
        });
        *self.delta_cache.borrow_mut() = Some((key, text.clone()));
        text
    }

    /// The inspector for a hovered hex: the tile's settings and what the energy did there.
    pub fn describe(&self, t: Target, haul: &Haul) -> Option<(String, String)> {
        let Some(tile) = self.tile_at(t) else {
            // an empty hex: say what the selected tile would do there
            let d = self.delta_text(t, haul)?;
            return Some(("EMPTY HEX".to_string(), d));
        };
        let mut parts: Vec<String> = Vec::new();
        parts.push(format!("{:?}  HEX {},{}  {}", t.0, (t.1).0, (t.1).1, RARITY[tile.rarity.min(4) as usize]).to_uppercase());
        let mut cfg = Vec::new();
        if !tile.faces.is_empty() {
            cfg.push(format!("FACES {}", tile.faces.iter().map(|f| DIR_NAMES[*f as usize % 6]).collect::<Vec<_>>().join(" ")));
        }
        if pixbots_build::flow::takes_rotation(&tile.tile_type) {
            cfg.push(format!("TURN {}", tile.rotation));
        }
        if matches!(tile.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
            if tile.tile_type == "Weapon Mount" {
                cfg.push(format!("PATTERN {}", pixbots_sim::FirePattern::from_index(tile.pattern as usize).name()));
            } else {
                let r = tile.rarity.min(4) as usize;
                cfg.push(if tile.mode == 0 {
                    format!("MISSILES SEEKING, {:.0}% PASS CLOSE BY  N FLIPS IT", pixbots_sim::weapons::SEEK_MISS[r] * 100.0)
                } else {
                    format!("MISSILES AREA, BLAST {:.0}% WIDER  N FLIPS IT", pixbots_sim::tune().area_bonus[r] * 100.0)
                });
            }
            match pixbots_build::shots::previews(&self.editor.build, &self.flow).into_iter().find(|p| p.slot == t.0 && p.coord == t.1) {
                Some(p) => cfg.push(format!("AIM {}", crate::flat::aim_text(p.angle_degrees()))),
                None => cfg.push(format!("AIM STEP {} (NO ENERGY YET)", tile.aim)),
            }
            let names: Vec<String> = (0..6).filter(|g| tile.groups >> g & 1 != 0).map(|g| (g + 1).to_string()).collect();
            cfg.push(format!("FIRE GROUPS {}  0 MOVES IT ON  9 SETS THE PART", names.join(" ")));
            cfg.push(match self.editor.build.part(t.0).map(|p| pixbots_build::shots::effective_charge(p, tile)) {
                Some(c) if c > 1 => format!("CHARGE {c}X: SAVES UP {c} SHOTS FOR ONE BIG ONE"),
                _ if tile.tile_type == "Missile Rack" => "CHARGE OFF  C PACKS 2X, 4X, 8X OR 16X".to_string(),
                _ => "CHARGE OFF  C NEEDS AN ACCUMULATOR".to_string(),
            });
        }
        if let Some((fed, armed)) = pixbots_build::shots::arming(&self.editor.build, &self.flow, t.0, (tile.coord.q, tile.coord.r)) {
            // a three-hex weapon arms once energy comes in on enough of its faces
            let what = if tile.tile_type == "Lance Mount" {
                "A BEAM THROUGH EVERYTHING EVERY 10 S"
            } else {
                "BUILDS A DOME OF ORBS ROUND YOU: EACH STOPS A SHOT OR STRIKES WHAT IT TOUCHES"
            };
            cfg.push(if armed {
                format!("ARMED: {fed} FACES FED (NEEDS {})  {what}  R TURNS IT", pixbots_build::shots::ARM_FACES)
            } else {
                format!("NOT ARMED: {fed} OF {} FACES FED, FEED ENERGY IN ON MORE SIDES  R TURNS IT", pixbots_build::shots::ARM_FACES)
            });
        }
        if let Some(l) = tile.loadout.as_deref().filter(|_| tile.tile_type == "Drone Bay") {
            cfg.push(format!("FIELD {} OF {} HEXES  B EDITS", l.tiles.len(), l.hexes.len()));
        }
        if let (Some(label), Some(s)) = (pixbots_build::flow::element_label(&tile.tile_type), tile.syn) {
            cfg.push(format!("{} {}", label.to_uppercase(), pixbots_build::flow::element_name(&tile.tile_type, s).to_uppercase()));
        }
        if pixbots_build::flow::is_reactor(&tile.tile_type) {
            cfg.push(format!("MAKES {:.0} PER FACE", pixbots_build::flow::reactor_power(&tile.tile_type, tile.rarity)));
        }
        if self.show_shots {
            if let Some(p) = pixbots_build::shots::previews(&self.editor.build, &self.flow).into_iter().find(|p| p.slot == t.0 && p.coord == t.1) {
                cfg.push(format!("FIRES {:.0} DAMAGE {} {:.1} PER SECOND", p.hits_for(), SYN_NAMES[p.elem as usize % SYN_NAMES.len()].to_uppercase(), p.rate));
            }
        }
        // accessories: what the energy reaching them buys (2026-11-27, the user: more power in, a better accessory), and how to use them
        let mut lines: Vec<String> = Vec::new();
        if let Some(a) = accessory_lines(&tile.tile_type, &self.editor.build, &self.flow) {
            lines.push(a);
        }
        if let Some(cf) = self.flow.part(t.0).and_then(|p| p.cell(t.1)) {
            cfg.push(format!("CARRIED {:.0}", cf.energy));
        }
        if !cfg.is_empty() {
            parts.push(cfg.join("  "));
        }
        parts.extend(lines);
        if let Some(sc) = self.scrub.as_ref().filter(|sc| sc.slot == t.0) {
            let n = sc.trace[..=sc.step].iter().flat_map(|st| st.iter()).filter(|p| p.coord == t.1).count();
            parts.push(format!("REPLAY STEP {} OF {}: ENTERED OR LEFT {} TIME{} SO FAR", sc.step + 1, sc.trace.len(), n, if n == 1 { "" } else { "S" }));
        }
        if let Some(d) = self.delta_text(t, haul) {
            parts.push(d);
        }
        Some((tile.tile_type.to_uppercase(), parts.join("\n")))
    }
}

/// The inspector's lines for an accessory tile: the whole build's figure for it (several tiles add up) and how to use it.
pub fn accessory_lines(tile_type: &str, build: &pixbots_build::Build, flow: &pixbots_build::BuildFlow) -> Option<String> {
    Some(match tile_type {
        "Core Reactor" => "MAKES ENERGY AND SENDS IT OUT OF THE FACES YOU SWITCH ON. ITS ELEMENT TINTS WHAT IT MAKES".to_string(),
        "Amplifier" => "MAKES THE ENERGY PASSING THROUGH IT STRONGER. PUT IT BETWEEN THE REACTOR AND A GUN".to_string(),
        "Reflector" => "BENDS ENERGY TOWARD A NEW SIDE SO IT CAN TURN A CORNER (R SETS THE ANGLE)".to_string(),
        "Splitter" => "SPLITS ENERGY ACROSS ITS FACES SO MORE THAN ONE GUN CAN SHARE A REACTOR".to_string(),
        "Elemental Infuser" => "TURNS PART OF PASSING ENERGY INTO ITS ELEMENT (T PICKS WHICH) AND ADDS MORE".to_string(),
        "Accessory Return" => "ENERGY YOUR HEAD AND BACKPACK SEND BACK COMES IN HERE AND LEAVES BY THE FACES YOU SWITCH ON\nLINE THEIR ROUTES WITH AMPLIFIERS OR INFUSERS, THEN AIM THIS AT YOUR ARMS. LIFT IT AND PUT IT DOWN LIKE A LINK\nFACES BY RARITY: 3, 3, 4, 5, 6".to_string(),
        "Weapon Mount" => {
            let own = build.parts.iter().flat_map(|p| &p.tiles).any(|t| t.tile_type == "Weapon Mount" && t.makers);
            let own = if own { format!("\nA FARSIGHT MOUNT HITS {:.1}X AS HARD AS AN ORDINARY ONE", pixbots_build::shots::FARSIGHT_OWN) } else { String::new() };
            format!("A GUN. IT FIRES ONLY WHEN ENERGY REACHES IT, ON YOUR FIRE GROUPS{own}")
        }
        "Cloak Generator" => {
            let c = pixbots_build::cloak::cloak(build, flow)?;
            let firing = match c.firing {
                Some(d) => format!("SHADOW'S OWN: FIRE WHILE HIDDEN, IT DRAINS {d:.0}X AS FAST. A HIT BREAKS IT; 2.5X ONLY IF YOU HAD NOT FIRED"),
                None => "FIRING OR A HIT BREAKS IT; YOUR FIRST SHOTS OUT HIT 2.5X".to_string(),
            };
            format!(
                "CLOAK {:.1} S  REFILLS {:.1}X  SEEN FROM {:.0} M (NORMALLY {:.0})\nB CLOAKS ONCE CHARGED, B AGAIN DROPS IT. {firing}\nIT REFILLS 2 S AFTER IT DROPS. MORE ENERGY IN: LONGER, FASTER REFILL, HARDER TO SPOT",
                c.seconds, c.recharge, c.detect, pixbots_build::cloak::DETECT
            )
        }
        "Jumpjet" => {
            let base = pixbots_sim::JumpjetSpec::BASE;
            let j = pixbots_build::jumpjet::spec(build, flow);
            format!(
                "JETS: FUEL LASTS {:.1} S (BASIC {:.1})  REFILL {:.1}X  PUSH {:.0} (BASIC {:.0})\nHOLD SHIFT TO FLY. MORE JUMPJET TILES (UP TO 6) AND MORE ENERGY: LONGER, FASTER REFILL",
                1.0 / j.burn, 1.0 / base.burn, j.regen_ground / base.regen_ground, j.thrust, base.thrust
            )
        }
        "Jammer Module" => {
            let j = pixbots_build::jammer::jammer(build, flow)?;
            format!("JAMMER FIELD {:.0} M  ENEMY AIM SPOILED {:.0}%\nALWAYS ON. MORE ENERGY IN: WIDER, STRONGER", j.radius, j.strength * 100.0)
        }
        "Smoke Grenade" => {
            let s = pixbots_build::smoke::smoke(build, flow)?;
            format!(
                "SMOKE CLOUD {:.0} M FOR {:.1} S  REFILLS IN {:.1} S\nCTRL DROPS IT WHEN FULL. INSIDE IT FOES SEE YOU ONLY CLOSE UP AND HITS DO HALF (NOT BLASTS)\nMORE ENERGY IN: A BIGGER, LONGER CLOUD, A FASTER REFILL",
                s.radius, s.duration, s.recharge
            )
        }
        "Maneuvering Thruster" | "Actuator" => {
            let (a, t, s) = pixbots_build::utility::agility(build, flow);
            let own = build.parts.iter().flat_map(|p| &p.tiles).any(|t| t.tile_type == "Actuator" && t.makers);
            let own = if own { format!("\nVELOCITY'S OWN ACTUATOR: {:.1}X AN ORDINARY ONE'S SPEED BONUS", pixbots_build::utility::VELOCITY_OWN) } else { String::new() };
            format!("PICK-UP {:.0}%  TURNING {:.0}%  TOP SPEED {:.0}%\nALWAYS ON. THRUSTERS: QUICKER TO START, STOP AND TURN; ACTUATORS: FASTER. MORE ENERGY IN: MORE{own}", a * 100.0, t * 100.0, s * 100.0)
        }
        "Anchor" => format!("HOLDS {:.0}% AGAINST AN ENEMY VORTEX'S PULL, {:.0}% OFF ITS WRINGING\nALWAYS ON. MORE ENERGY IN: A FIRMER HOLD", pixbots_build::utility::anchor(build, flow) * 100.0, pixbots_build::utility::anchor(build, flow) * 50.0),
        "Reactive Plating" => format!("A HIT FROM CLOSE BY ({:.0} M) IS ANSWERED WITH {:.0}% OF IT\nNEEDS NO ENERGY. THE BEST PLATE COUNTS", pixbots_sim::world::REACTIVE_RANGE * pixbots_sim::STANDARD_BOT_SCALE, pixbots_build::utility::reactive(build).unwrap_or(0.0) * 100.0),
        "Phase Shifter" => {
            if pixbots_build::utility::phase(build, flow) {
                "WALK THROUGH THE TABLE'S PIECES (NOT WATER)\nINSIDE THEM IT DRAINS ALL YOUR POWER: WEAPONS, JETS, SHIELD, CLOAK, HEALS. IT COMES BACK ONCE YOU ARE CLEAR".to_string()
            } else {
                "DOES NOTHING YET: IT MUST BE MYTHIC AND GET ENERGY".to_string()
            }
        }
        "Ram Plate" | "Capacitor" | "Decoy Projector" | "Point-Defence Turret" | "Tractor Beam" | "Overclock" | "Spotter Uplink" => {
            let g = pixbots_build::gadgets::gadgets(build, flow);
            let s = pixbots_sim::STANDARD_BOT_SCALE;
            match tile_type {
                "Ram Plate" => format!("RUN INTO AN ENEMY TO HIT IT FOR UP TO {:.0}\nFASTER HITS HARDER. MORE ENERGY IN: HARDER\nLAND ON ONE: UP TO {:.0}% OF ITS HEALTH", g.ram.unwrap_or(0.0) * 1.5, g.stomp.unwrap_or(0.0) * 100.0),
                "Capacitor" => format!("THE FIRST VOLLEY OF EACH WAVE HITS {:.1}X\nIT CHARGES BETWEEN WAVES. MORE ENERGY IN: A BIGGER FIRST VOLLEY", g.capacitor.unwrap_or(1.0)),
                "Decoy Projector" => {
                    let (every, lasts) = g.decoy.unwrap_or((0.0, 0.0));
                    format!("EVERY {every:.0} S A HOLOGRAM OF YOU STAYS BEHIND FOR {lasts:.1} S\nENEMIES CHASE AND SHOOT IT. MORE ENERGY IN: MORE OFTEN, LONGER")
                }
                "Point-Defence Turret" => {
                    let (reach, every) = g.point_defence.unwrap_or((0.0, 0.0));
                    format!("SHOOTS DOWN AN ENEMY SHOT WITHIN {:.0} M EVERY {every:.1} S\nALWAYS ON. MORE ENERGY IN: FURTHER, FASTER", reach * s)
                }
                "Tractor Beam" => match g.tractor {
                    Some((reach, pull)) => format!("PULLS THE ENEMY YOU AIM AT TOWARD YOU ({:.0} M A SECOND, FROM {:.0} M)\nMORE ENERGY IN: FURTHER, STRONGER", pull * s, reach * s),
                    None => "DOES NOTHING BELOW MYTHIC".to_string(),
                },
                "Overclock" => format!("PUSHES ENERGY {:.1}X HARDER THAN AN AMPLIFIER\nWITH HEAT ON, EACH ONE RUNS YOUR GUNS 25% HOTTER", pixbots_build::flow::OVERCLOCK_PUSH),
                _ => "YOUR SEEKING MISSILES AND HOMING SHOTS GO FOR A VEHICLE'S WEAK SPOTS".to_string(),
            }
        }
        "Passive Tap" => "PASSES ENERGY STRAIGHT ON AND SENDS A FULL COPY OUT A SECOND FACE\nR TURNS THE COPY'S FACE".to_string(),
        "Dichroic Filter" => "ENERGY IN ON ITS INPUT FACE (R TURNS IT) LEAVES BY ITS OUTPUT FACE (1-6 SET IT)\nEVERY OTHER STREAM PASSES STRAIGHT THROUGH, UNTOUCHED".to_string(),
        "Directional Conduit" => "GATHER: ENERGY FROM EVERY SIDE GOES OUT ITS EXIT FACE (R TURNS IT)\nN SWITCHES TO PIPE: ENERGY PASSES STRAIGHT THROUGH".to_string(),
        "Buffer Cell" => "HOLDS ENERGY ONE STEP, THEN PASSES IT STRAIGHT ON (STACK THEM FOR LONGER)\nIT DECIDES WHICH STREAM REACHES A RESONATOR FIRST".to_string(),
        "Resonator" => "SHARES EFFECTS: EACH STREAM PAYS 15%, AND THE EFFECTS OF THE STREAMS BEFORE IT (BURN, CHAIN, PULL...)\nRIDE ON ITS SHOTS. THE THIRD STREAM EMPTIES IT. A BUFFER CELL SETS WHO COMES FIRST. MYTHIC: N CHOOSES THE ORDER".to_string(),
        "Remediation Matrix" => "GUARDS AGAINST EVERY STATUS (UP TO 70%)\nNEEDS A LOT OF ENERGY".to_string(),
        "Magnet" => format!("PULLS LOOT FROM {:.0} M FURTHER\nALWAYS ON. MORE ENERGY IN: A LONGER REACH", pixbots_build::magnet::extra_reach(build, flow)),
        "Shield Generator" => format!("SHIELD {:.0}% OF YOUR BODY\nSOAKS HITS FIRST, REFILLS AFTER A PAUSE. MORE ENERGY IN: A BIGGER SHIELD", pixbots_build::shield::pool_share(build, flow) * 100.0),
        "Heal Beacon" | "Heartwood Beacon" => {
            let b = pixbots_build::heal::beacon(build, flow)?;
            format!("HEALS {:.0}% OF YOUR BODY EVERY {:.1} S\nPRESS Z TO HEAL. MORE ENERGY IN: A BIGGER HEAL", b.share * 100.0, b.interval)
        }
        _ => return None,
    })
}

#[derive(Clone)]
pub struct Panel {
    /// (label, rarity, selected, the element the tile has when placed, if it has one)
    pub rows: Vec<(String, u8, bool, Option<u8>)>,
    pub summary: Vec<String>,
    /// What the bot can do besides shooting: each stat's name and value, and where the last edit changed it, what it was and whether it got better.
    pub stats: Vec<(String, Option<(String, bool)>)>,
    /// What each fed weapon mount fires (packet mode only).
    pub shots: Vec<String>,
    pub hints: Vec<String>,
    pub message: Option<String>,
    pub unsaved: bool,
}

pub(crate) fn element_rgb(syn: Option<u8>) -> [f32; 3] {
    if crate::hud::vision() == 3 {
        // tritanopia: told apart along red against green, and by brightness
        return match syn {
            Some(1) => [0.95, 0.25, 0.20], // fire: red
            Some(2) => [0.55, 0.95, 0.90], // ice: pale teal
            Some(3) => [1.00, 0.75, 0.80], // lightning: pale pink
            Some(4) => [0.60, 0.20, 0.35], // vortex: wine
            Some(5) => [0.00, 0.60, 0.45], // poison: green
            Some(6) => [0.80, 0.40, 0.35], // explosion: brick
            Some(7) => [0.95, 0.96, 0.98], // kinetic: white
            Some(8) => [0.00, 0.35, 0.40], // pierce: dark teal
            Some(9) => [0.35, 0.08, 0.15], // vampiric: dark red
            _ => [0.60, 0.63, 0.70],       // raw: grey
        };
    }
    if crate::hud::vision() > 0 {
        // Okabe-Ito, the pairs that would clash told apart by brightness as well
        return match syn {
            Some(1) => [0.90, 0.62, 0.00], // fire: orange
            Some(2) => [0.34, 0.71, 0.91], // ice: sky blue
            Some(3) => [0.94, 0.89, 0.26], // lightning: yellow
            Some(4) => [0.80, 0.47, 0.65], // vortex: reddish purple
            Some(5) => [0.00, 0.62, 0.45], // poison: bluish green
            Some(6) => [0.84, 0.37, 0.00], // explosion: vermillion
            Some(7) => [0.95, 0.96, 0.98], // kinetic: white
            Some(8) => [0.00, 0.45, 0.70], // pierce: blue
            Some(9) => [0.45, 0.10, 0.35], // vampiric: dark purple
            _ => [0.60, 0.63, 0.70],       // raw: grey
        };
    }
    match syn {
        Some(1) => [1.00, 0.55, 0.15], // fire
        Some(2) => [0.40, 0.85, 1.00], // ice
        Some(3) => [1.00, 0.95, 0.30], // lightning
        Some(4) => [0.70, 0.40, 1.00], // vortex
        Some(5) => [0.45, 0.95, 0.35], // poison
        Some(6) => [1.00, 0.35, 0.20], // explosion
        Some(7) => [0.92, 0.94, 0.98], // kinetic
        Some(8) => [0.70, 0.78, 0.90], // pierce
        Some(9) => [0.85, 0.15, 0.40], // vampiric
        _ => [0.80, 0.85, 0.95],       // raw
    }
}

/// How many of each (type, rarity) the build carries, for moving the difference between the build and the haul on undo and redo.
const ALL_SLOTS: [BodySlot; 7] =
    [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Head, BodySlot::Backpack];

/// The loose tiles of those parts and of the Drone Bays on them, each as the haul would hold it.
fn loose_of(b: &Build, slots: &[BodySlot]) -> Vec<LootTile> {
    b.parts.iter().filter(|p| slots.contains(&p.slot)).flat_map(|p| p.tiles.iter().filter(|t| !t.is_fixed)).flat_map(bays::with_field).collect()
}

/// The same without what is inside a Drone Bay: what a new layout of those parts may use.
fn on_grid(b: &Build, slots: &[BodySlot]) -> Vec<LootTile> {
    let parts = b.parts.iter().filter(|p| slots.contains(&p.slot));
    parts.flat_map(|p| p.tiles.iter().filter(|t| !t.is_fixed)).map(bays::as_loot).collect()
}

/// A new layout lays level-1 tiles: give it the best levels there are of each (type, rarity), from what it lifts and what the haul holds.
fn relevel(haul: &Haul, before: &[LootTile], layouts: &mut [&mut Vec<Tile>]) {
    let mut pool: Vec<LootTile> = before.to_vec();
    pool.extend(haul.tiles.iter().flat_map(|(t, n)| std::iter::repeat_n(t.clone(), *n as usize)));
    pool.sort_by_key(|t| std::cmp::Reverse((t.makers, t.level))); // (a maker's own tile before any other)
    for t in layouts.iter_mut().flat_map(|l| l.iter_mut()).filter(|t| !t.is_fixed) {
        if let Some(i) = pool.iter().position(|x| x.tile_type == t.tile_type && x.rarity == t.rarity) {
            let from = pool.remove(i);
            (t.level, t.makers) = (from.level, from.makers);
        }
    }
}

/// The bot's loose tiles went from `before` to `after`: the haul gives up or takes back the difference, level for level, so that no
/// upgrade is lost or made. A level that is not there is met by the lowest one of that type and rarity.
fn conserve(haul: &mut Haul, before: &[LootTile], after: &[LootTile]) {
    let mut gone: Vec<LootTile> = before.to_vec();
    let mut new: Vec<LootTile> = Vec::new();
    for t in after {
        match gone.iter().position(|x| x == t) {
            Some(i) => {
                gone.remove(i);
            }
            None => new.push(t.clone()),
        }
    }
    for t in gone {
        haul.give(t);
    }
    for t in new {
        if !haul.take(&t) {
            let lowest = haul
                .tiles
                .iter()
                .map(|(x, _)| x)
                .filter(|x| (&x.tile_type, x.rarity, x.makers) == (&t.tile_type, t.rarity, t.makers))
                .min_by_key(|x| x.level)
                .cloned();
            if let Some(x) = lowest {
                haul.take(&x);
            }
        }
    }
}

pub fn slot_by_name(s: &str) -> Option<BodySlot> {
    Some(match s.to_ascii_lowercase().as_str() {
        "torso" => BodySlot::Torso,
        "larm" | "leftarm" => BodySlot::LeftArm,
        "rarm" | "rightarm" => BodySlot::RightArm,
        "lleg" | "leftleg" => BodySlot::LeftLeg,
        "rleg" | "rightleg" => BodySlot::RightLeg,
        "head" => BodySlot::Head,
        "pack" | "backpack" => BodySlot::Backpack,
        _ => return None,
    })
}

/// One line of a garage script. `grant` is handled by the app (it needs the world); the rest map onto `GarageAction`.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Grant(String, u8, u32),
    /// Add scrap to the haul (`scrap 500`).
    Scrap(u32),
    /// Lay this many of a raised part's new hexes, along its edge (`layhex 4`).
    LayHex(u32),
    /// Open the sculpting studio on the part shown and hold the brush on its middle for this many frames (`sculpt 20`), then keep it (`sculptdone`).
    Sculpt(u32),
    SculptDone,
    Select(String, u8),
    Act(GarageAction, Option<Target>),
    FlowOn(bool),
    /// Step the body kit of one slot (the slot index; `kit torso`, `kit head`...).
    KitSlot(usize),
    /// Show another part's tab (`tab pack`, `tab larm`).
    Tab(BodySlot),
}

fn target_slot_only(name: &str) -> Result<Target, String> {
    slot_by_name(name).map(|s| (s, (0, 0))).ok_or_else(|| format!("unknown part '{name}'"))
}

/// `grant Amplifier 2 3; select Amplifier 2; place torso 1 -1; rotate torso 1 -1; face torso 0 0 3; flow on; undo`
/// Names with spaces are joined with `_`: `grant Weapon_Mount 0`.
pub fn parse_script(text: &str) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    for raw in text.split(';') {
        let w: Vec<&str> = raw.split_whitespace().collect();
        if w.is_empty() {
            continue;
        }
        let num = |i: usize| -> Result<i32, String> {
            w.get(i).ok_or_else(|| format!("'{raw}': missing number {i}"))?.parse::<i32>().map_err(|_| format!("'{raw}': bad number"))
        };
        let target = |i: usize| -> Result<Target, String> {
            let slot = slot_by_name(w.get(i).ok_or_else(|| format!("'{raw}': missing part"))?).ok_or_else(|| format!("'{raw}': unknown part"))?;
            Ok((slot, (num(i + 1)?, num(i + 2)?)))
        };
        let name = |i: usize| -> Result<String, String> { Ok(w.get(i).ok_or_else(|| format!("'{raw}': missing name"))?.replace('_', " ")) };
        out.push(match w[0] {
            "grant" => Step::Grant(name(1)?, num(2)? as u8, if w.len() > 3 { num(3)? as u32 } else { 1 }),
            "scrap" => Step::Scrap(num(1)? as u32),
            "layhex" => Step::LayHex(num(1)?.clamp(0, 22) as u32),
            "sculpt" => Step::Sculpt(num(1)?.clamp(0, 600) as u32),
            "sculptdone" => Step::SculptDone,
            "tab" => {
                Step::Tab(slot_by_name(w.get(1).copied().ok_or_else(|| format!("'{raw}': missing part"))?).ok_or_else(|| format!("'{raw}': unknown part"))?)
            }
            "range" => Step::Act(GarageAction::TestRange, None),
            "cleargrid" => Step::Act(GarageAction::ClearGrid, Some(target_slot_only(w.get(1).copied().unwrap_or("torso"))?)),
            "autoupgrade" => Step::Act(GarageAction::AutoUpgrade, Some(target_slot_only(w.get(1).copied().unwrap_or("torso"))?)),
            "sell" => Step::Act(GarageAction::SellUpTo(num(1)? as u8), None),
            "upgrade" => Step::Act(GarageAction::Upgrade, Some(target(1)?)),
            "raisepart" => Step::Act(GarageAction::RaisePart, None),
            "promote" => Step::Act(GarageAction::Promote, Some(target(1)?)),
            "select" => Step::Select(name(1)?, num(2)? as u8),
            "place" => Step::Act(GarageAction::Place, Some(target(1)?)),
            "remove" => Step::Act(GarageAction::Remove, Some(target(1)?)),
            "rotate" => Step::Act(GarageAction::Rotate, Some(target(1)?)),
            "element" => Step::Act(GarageAction::Element, Some(target(1)?)),
            "face" => Step::Act(GarageAction::Face(num(4)? as u8), Some(target(1)?)),
            "undo" => Step::Act(GarageAction::Undo, None),
            "redo" => Step::Act(GarageAction::Redo, None),
            "save" => Step::Act(GarageAction::Save, None),
            "kit" => match w.get(1).and_then(|k| pixbots_build::kit::SLOT_KEYS.iter().position(|s| s == k)) {
                Some(i) => Step::KitSlot(i),
                None if w.len() > 1 => return Err(format!("unknown kit slot '{}'", w[1])),
                None => Step::Act(GarageAction::Kit, None),
            },
            "kitall" => Step::Act(GarageAction::KitAll, None),
            "paint" => match w.get(1).and_then(|k| pixbots_build::paint::ZONE_KEYS.iter().position(|z| z == k)) {
                Some(z) => Step::Act(GarageAction::Paint(z), None),
                None => return Err(format!("'{raw}': paint main, limbs or trim")),
            },
            "quickpaint" => Step::Act(GarageAction::QuickPaint, None),
            "pattern" => Step::Act(GarageAction::Pattern, Some(target(1)?)),
            "aim" => Step::Act(GarageAction::Aim, Some(target(1)?)),
            "charge" => Step::Act(GarageAction::Charge, Some(target(1)?)),
            "group" => Step::Act(GarageAction::Group, Some(target(1)?)),
            "grouppart" => Step::Act(GarageAction::GroupPart, Some(target(1)?)),
            "autofill" => Step::Act(GarageAction::AutoFill, Some(target_slot_only(w.get(1).copied().unwrap_or("torso"))?)),
            "autofillall" => Step::Act(GarageAction::AutoFillAll, None),
            "rebuild" => Step::Act(GarageAction::Rebuild, Some(target_slot_only(w.get(1).copied().unwrap_or("torso"))?)),
            "rebuildall" => Step::Act(GarageAction::RebuildAll, None),
            "scrub" => {
                let act = match w.get(1) {
                    Some(&"back") => GarageAction::ScrubPrev,
                    Some(&"off") => GarageAction::ScrubOff,
                    _ => GarageAction::ScrubNext,
                };
                Step::Act(act, w.get(2).map(|n| target_slot_only(n)).transpose()?)
            }
            "drone" => Step::Act(GarageAction::Drone, if w.len() > 1 { Some(target(1)?) } else { None }),
            "flow" => Step::FlowOn(w.get(1) != Some(&"off")),
            other => return Err(format!("unknown garage step '{other}'")),
        });
    }
    Ok(out)
}

/// The weapons a group button or the group dial acts on: every weapon in fire group `tab` (1 to 6), in the weapons list's order. Empty for the ALL tab.
pub fn group_members(s: &Session, tab: u8) -> Vec<usize> {
    s.editor
        .build
        .parts
        .iter()
        .flat_map(|p| p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).map(|t| t.groups))
        .enumerate()
        .filter(|(_, g)| tab > 0 && g >> (tab - 1) & 1 != 0)
        .map(|(i, _)| i)
        .collect()
}

/// Point weapons `idxs` (indices in the weapons list) at `heading` (15 degree steps, 0 to 23) or back to automatic (`None`). Returns how many changed.
pub fn set_headings(s: &mut Session, idxs: &[usize], heading: Option<u8>) -> usize {
    let list: Vec<(BodySlot, HexCoord, Option<u8>)> = s
        .editor
        .build
        .parts
        .iter()
        .flat_map(|p| p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).map(move |t| (p.slot, t.coord, t.heading)))
        .collect();
    let mut n = 0;
    for i in idxs {
        if let Some((slot, hex, now)) = list.get(*i) {
            if *now != heading.map(|h| h % 24) && s.editor.set_heading(*slot, *hex, heading).is_ok() {
                n += 1;
            }
        }
    }
    n
}

/// What the aim dial shows for its target: the first weapon it acts on, its heading and the lines of its pattern.
pub fn dial_ui(s: &Session, idxs: &[usize], title: String) -> Option<crate::flat::DialUi> {
    let list: Vec<(BodySlot, HexCoord, &Tile)> = s
        .editor
        .build
        .parts
        .iter()
        .flat_map(|p| p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).map(move |t| (p.slot, t.coord, t)))
        .collect();
    let (slot, hex, t) = list.get(*idxs.first()?)?;
    let pattern = if t.tile_type == "Weapon Mount" { pixbots_sim::FirePattern::from_index(t.pattern as usize) } else { pixbots_sim::FirePattern::Normal };
    let (count, _) = pattern.shots();
    Some(crate::flat::DialUi {
        title,
        degrees: s.heading_of(*slot, *hex) as u16 * 15,
        auto: t.heading.is_none(),
        offsets: (0..count).map(|n| pattern.offset(n)).collect(),
    })
}

/// A click on the weapons screen, as an edit of the build (pure, so it is tested without a window). `tab` is 0 for all weapons or 1 to 6 for a fire group, which the
/// group buttons act on. Returns a line for the message bar.
pub fn weapons_edit(s: &mut Session, tab: u8, hit: crate::flat::Hit) -> Option<String> {
    use crate::flat::Hit;
    use pixbots_build::shots::{charge_options, effective_charge};
    /// What one weapon is set to, read fresh each time.
    struct W {
        slot: BodySlot,
        hex: HexCoord,
        groups: u8,
        rack: bool,
        pattern: u8,
        mode: u8,
        heading: u8,
        charge: u16,
        options: Vec<u16>,
    }
    let read = |s: &Session| -> Vec<W> {
        s.editor
            .build
            .parts
            .iter()
            .flat_map(|p| {
                p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).map(move |t| W {
                    slot: p.slot,
                    hex: t.coord,
                    groups: t.groups,
                    rack: t.tile_type == "Missile Rack",
                    pattern: t.pattern,
                    mode: t.mode,
                    heading: s.heading_of(p.slot, t.coord),
                    charge: effective_charge(p, t),
                    options: charge_options(p, t),
                })
            })
            .collect()
    };
    let step = |v: u8, d: i8, n: u8| (v as i16 + d as i16).rem_euclid(n as i16) as u8;
    let n_patterns = pixbots_sim::PATTERN_COUNT as u8;
    // the next charge along a weapon's own ladder, stopping at the ends
    let next_charge = |w: &W, d: i8| {
        let at = w.options.iter().position(|c| *c == w.charge).unwrap_or(0) as i32;
        w.options[(at + d as i32).clamp(0, w.options.len() as i32 - 1) as usize]
    };
    let ws = read(s);
    let members: Vec<usize> = (0..ws.len()).filter(|i| tab > 0 && ws[*i].groups >> (tab - 1) & 1 != 0).collect();
    match hit {
        Hit::WeaponPattern(i, d) if i < ws.len() => {
            let w = &ws[i];
            if w.rack { s.editor.set_mode(w.slot, w.hex, step(w.mode, d, 2)) } else { s.editor.set_pattern(w.slot, w.hex, step(w.pattern, d, n_patterns)) }
                .err()
                .map(|e| e.say().to_string())
        }
        Hit::WeaponAim(i, d) if i < ws.len() => {
            s.editor.set_heading(ws[i].slot, ws[i].hex, Some(step(ws[i].heading, d, 24))).err().map(|e| e.say().to_string())
        }
        Hit::WeaponCharge(i, d) if i < ws.len() => {
            let w = &ws[i];
            s.editor.set_charge(w.slot, w.hex, next_charge(w, d)).err().map(|e| e.say().to_string())
        }
        Hit::WeaponGroup(i, g) if i < ws.len() => s.editor.toggle_group(ws[i].slot, ws[i].hex, g).err().map(|e| e.say().to_string()),
        Hit::GroupPattern(d) => {
            // mounts in the group take the first mount's pattern, one step on; racks take the first rack's mode, one step on: each ends up the same
            let (fm, fr) = (members.iter().find(|i| !ws[**i].rack), members.iter().find(|i| ws[**i].rack));
            let (pat, mode) = (fm.map(|i| step(ws[*i].pattern, d, n_patterns)), fr.map(|i| step(ws[*i].mode, d, 2)));
            for i in &members {
                let w = &ws[*i];
                let _ = if w.rack { mode.map(|m| s.editor.set_mode(w.slot, w.hex, m)) } else { pat.map(|p| s.editor.set_pattern(w.slot, w.hex, p)) };
            }
            Some(format!(
                "group {tab}: {}",
                [
                    pat.map(|p| pixbots_sim::FirePattern::from_index(p as usize).name().to_lowercase()),
                    mode.map(|m| if m == 0 { "seeking".to_string() } else { "area".to_string() })
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
            ))
        }
        Hit::GroupAim(d) => {
            // each member turns by the same 15 degrees, so a fan set up weapon by weapon stays a fan
            for i in &members {
                let _ = s.editor.set_heading(ws[*i].slot, ws[*i].hex, Some(step(ws[*i].heading, d, 24)));
            }
            Some(format!("group {tab}: turned 15 degrees {}", if d > 0 { "right" } else { "left" }))
        }
        Hit::GroupCharge(d) => {
            // each member moves one step along its own ladder (a mount that cannot charge stays at 1)
            for i in &members {
                let _ = s.editor.set_charge(ws[*i].slot, ws[*i].hex, next_charge(&ws[*i], d));
            }
            Some(format!("group {tab}: charge {} one step", if d > 0 { "up" } else { "down" }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_build::Part;

    fn armed() -> Session {
        let mut b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        // make sure one arm's mount is a plain (non-Mythic) mount in groups 1 and 2, the other in group 3 only
        let mut n = 0;
        for p in b.parts.iter_mut() {
            for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Weapon Mount") {
                t.rarity = 1;
                t.pattern = 0;
                t.aim = 0;
                t.groups = if n == 0 { 0b11 } else { 0b100 };
                n += 1;
            }
        }
        assert!(n >= 2, "the starter has two mounts");
        Session::new(b)
    }

    #[test]
    fn fix_routing_lays_the_haul_back_on_a_stripped_arm_and_says_what_it_did() {
        let mut s = armed();
        let mut haul = Haul::default();
        // lift the left arm's loose tiles (amplifiers, infuser) into the haul by hand: the gun is left bare and the arm weak
        let arm = s.editor.build.part(BodySlot::LeftArm).unwrap();
        let (keep, lifted): (Vec<_>, Vec<_>) = arm
            .tiles
            .iter()
            .cloned()
            .partition(|t| t.is_fixed || pixbots_build::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake" || t.tile_type == "Weapon Mount");
        s.editor.set_tiles(BodySlot::LeftArm, keep).unwrap();
        for t in lifted {
            haul.give(LootTile::new(&t.tile_type, t.rarity));
        }
        s.edited();
        let dps = |s: &Session| -> f32 { pixbots_build::shots::previews(&s.editor.build, &s.flow).iter().map(|p| p.damage * p.rate).sum() };
        let before = dps(&s);
        assert!(!s.coach(&haul).is_empty(), "the coach has something to say");
        s.apply(GarageAction::FixRouting, None, &mut haul);
        assert!(dps(&s) > before, "fix routing lays the amplifiers back: {before} to {}", dps(&s));
        let msg = s.message.as_ref().map(|m| m.0.clone()).unwrap_or_default();
        assert!(msg.starts_with("fixed routing"), "{msg}");
        // a healthy bot with nothing to gain gets a reason, not silence
        s.apply(GarageAction::FixRouting, None, &mut haul);
        let again = s.message.as_ref().map(|m| m.0.clone()).unwrap_or_default();
        assert!(again.starts_with("fix routing found nothing better"), "{again}");
    }

    fn headings(s: &Session) -> Vec<Option<u8>> {
        s.editor.build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| t.tile_type == "Weapon Mount").map(|t| t.heading)).collect()
    }

    fn mounts(s: &Session) -> Vec<(u8, u8, u8)> {
        s.editor.build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| t.tile_type == "Weapon Mount").map(|t| (t.pattern, t.aim, t.groups))).collect()
    }

    fn rack_session() -> Session {
        let mut b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        // turn the right arm's mount into a rack (group 1) and keep the left arm's mount as a mount in group 2
        for p in b.parts.iter_mut() {
            for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Weapon Mount") {
                if p.slot == BodySlot::RightArm {
                    t.tile_type = "Missile Rack".to_string();
                    t.groups = 1;
                } else {
                    t.groups = 2;
                }
                t.rarity = 1;
            }
        }
        Session::new(b)
    }

    fn racks(s: &Session) -> Vec<(u8, u16)> {
        s.editor.build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| t.tile_type == "Missile Rack").map(|t| (t.mode, t.charge))).collect()
    }

    #[test]
    fn the_weapons_screen_flips_a_racks_warhead_and_steps_its_charge_without_an_accumulator() {
        use crate::flat::Hit;
        let mut s = rack_session();
        // weapon order: the arms in part order; find the rack's index
        let idx = s
            .editor
            .build
            .parts
            .iter()
            .flat_map(|p| p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")))
            .position(|t| t.tile_type == "Missile Rack")
            .unwrap();
        assert_eq!(racks(&s), vec![(0, 1)], "a new rack seeks and is not charged");
        assert_eq!(weapons_edit(&mut s, 0, Hit::WeaponPattern(idx, 1)), None);
        assert_eq!(racks(&s)[0].0, 1, "now AREA");
        weapons_edit(&mut s, 0, Hit::WeaponPattern(idx, 1));
        assert_eq!(racks(&s)[0].0, 0, "and back to SEEKING");
        for want in [2u16, 4, 8, 16, 16] {
            weapons_edit(&mut s, 0, Hit::WeaponCharge(idx, 1));
            assert_eq!(racks(&s)[0].1, want, "each press climbs the ladder and stops at 16");
        }
        weapons_edit(&mut s, 0, Hit::WeaponCharge(idx, -1));
        assert_eq!(racks(&s)[0].1, 8);
        // the other weapon is a plain mount with no Accumulator: its charge button does nothing
        let other = 1 - idx;
        let msg = weapons_edit(&mut s, 0, Hit::WeaponCharge(other, 1));
        assert!(msg.is_some_and(|m| m.contains("Accumulator")), "a mount still needs one");
    }

    #[test]
    fn a_groups_buttons_flip_its_racks_and_charge_its_members_together() {
        use crate::flat::Hit;
        let mut s = rack_session();
        weapons_edit(&mut s, 1, Hit::GroupPattern(1)); // group 1 holds only the rack
        assert_eq!(racks(&s)[0].0, 1);
        weapons_edit(&mut s, 1, Hit::GroupCharge(1));
        weapons_edit(&mut s, 1, Hit::GroupCharge(1));
        assert_eq!(racks(&s)[0].1, 4);
        let mount_pattern =
            s.editor.build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| t.tile_type == "Weapon Mount")).map(|t| (t.pattern, t.charge)).next().unwrap();
        assert_eq!(mount_pattern, (0, 1), "group 2's mount was not touched");
    }

    #[test]
    fn the_weapons_screen_sets_pattern_and_aim_on_any_mount_both_ways() {
        use crate::flat::Hit;
        let mut s = armed();
        assert_eq!(weapons_edit(&mut s, 0, Hit::WeaponPattern(0, 1)), None);
        assert_eq!(mounts(&s)[0].0, 1, "a common mount takes a pattern now");
        weapons_edit(&mut s, 0, Hit::WeaponPattern(0, -1));
        weapons_edit(&mut s, 0, Hit::WeaponPattern(0, -1));
        assert_eq!(mounts(&s)[0].0, 4, "stepping back from normal wraps to the last pattern");
        let was = headings(&s)[0];
        weapons_edit(&mut s, 0, Hit::WeaponAim(1, -1));
        assert_eq!(headings(&s)[1], Some(23), "aim steps left 15 degrees too, and wraps below ahead (345 degrees)");
        weapons_edit(&mut s, 0, Hit::WeaponAim(1, 1));
        weapons_edit(&mut s, 0, Hit::WeaponAim(1, 1));
        assert_eq!(headings(&s)[1], Some(1));
        assert_eq!(headings(&s)[0], was, "the other mount is untouched");
    }

    #[test]
    fn a_group_button_sets_every_mount_in_that_group_and_nobody_else() {
        use crate::flat::Hit;
        let mut s = armed();
        // group 1 holds only the first mount; group 3 only the second
        weapons_edit(&mut s, 1, Hit::GroupPattern(1));
        assert_eq!((mounts(&s)[0].0, mounts(&s)[1].0), (1, 0));
        weapons_edit(&mut s, 3, Hit::GroupAim(1));
        assert_eq!((headings(&s)[0], headings(&s)[1].is_some()), (None, true));
        // the first mount is in group 2 as well: the group 2 button reaches it too
        weapons_edit(&mut s, 2, Hit::GroupPattern(1));
        assert_eq!(mounts(&s)[0].0, 2, "one step on from its own pattern");
        // with "ALL" selected a group button does nothing
        let before = mounts(&s);
        weapons_edit(&mut s, 0, Hit::GroupPattern(1));
        assert_eq!(mounts(&s), before);
    }

    #[test]
    fn a_heading_is_absolute_so_every_mount_can_point_ahead_whatever_way_its_energy_enters() {
        use crate::flat::Hit;
        let mut s = armed();
        let idxs: Vec<usize> = vec![0, 1];
        // set both to straight ahead, then to every 15 degree step: the barrel's real angle is exactly that (0 to 345), entry face or not
        for step in 0..24u8 {
            assert_eq!(set_headings(&mut s, &idxs, Some(step)), 2, "step {step}");
            s.flow = pixbots_build::flow::simulate_build(&s.editor.build);
            for p in pixbots_build::shots::previews(&s.editor.build, &s.flow).into_iter().filter(|p| p.tile == "Weapon Mount") {
                let want = (step as i32 * 15 + 180).rem_euclid(360) - 180;
                assert_eq!(p.angle_degrees(), want, "step {step}");
            }
        }
        // AUTO gives the old entry-face behaviour back
        assert_eq!(set_headings(&mut s, &idxs, None), 2);
        assert!(headings(&s).iter().all(|h| h.is_none()));
        // the group dial moves every member to the same heading
        weapons_edit(&mut s, 0, Hit::WeaponGroup(1, 0)); // mount 2 joins group 1 as well as group 3
        let members = group_members(&s, 1);
        assert_eq!(members, vec![0, 1]);
        set_headings(&mut s, &members, Some(6));
        assert_eq!(headings(&s), vec![Some(6), Some(6)]);
    }

    #[test]
    fn the_dial_shows_the_patterns_lines_and_the_heading_of_its_first_weapon() {
        let mut s = armed();
        set_headings(&mut s, &[0], Some(4));
        s.editor
            .set_pattern(
                BodySlot::LeftArm,
                s.editor
                    .build
                    .part(BodySlot::LeftArm)
                    .and_then(|p| p.tiles.iter().find(|t| t.tile_type == "Weapon Mount"))
                    .map(|t| t.coord)
                    .unwrap_or(HexCoord::new(0, 0)),
                1,
            )
            .ok();
        let d = dial_ui(&s, &[0], "x".into()).unwrap();
        assert_eq!(d.degrees, 60);
        assert!(!d.auto);
        assert!(d.offsets.len() == 1 || d.offsets.len() == 5, "one line, or five for a shotgun");
        assert!(dial_ui(&s, &[], "x".into()).is_none());
    }

    #[test]
    fn the_stash_names_the_element_a_tile_has_when_placed() {
        let (s, mut h) = stocked();
        h.give(LootTile::new("Elemental Infuser", 1));
        h.give(LootTile::new("Reflector", 1));
        let p = s.panel(&h);
        let infuser = p.rows.iter().find(|r| r.0.starts_with("ELEMENTAL INFUSER")).expect("an infuser row");
        assert!(infuser.3.is_some() && infuser.0.contains(&pixbots_build::flow::SYN_NAMES[infuser.3.unwrap() as usize].to_uppercase()), "{infuser:?}");
        let refl = p.rows.iter().find(|r| r.0.starts_with("REFLECTOR")).expect("a reflector row");
        assert_eq!(refl.3, None, "a tile with no element of its own shows none: {refl:?}");
    }

    #[test]
    fn a_radial_burst_set_on_the_weapons_screen_really_throws_eight_shots_all_round() {
        use crate::flat::Hit;
        use pixbots_sim::command::BTN_FIRE_1;
        let mut s = armed();
        // make mount 0 a radial burst through the screen's own edit, then build the world the way the game does
        weapons_edit(&mut s, 0, Hit::WeaponPattern(0, 1)); // normal -> shotgun
        weapons_edit(&mut s, 0, Hit::WeaponPattern(0, 1)); // -> radial burst
        let b = s.editor.build.clone();
        let chassis = pixbots_build::Chassis::standard();
        let specs = pixbots_build::shots::mount_specs(&b, &chassis, &pixbots_build::simulate_build(&b));
        assert!(
            specs.iter().any(|m| m.pattern == pixbots_sim::FirePattern::Radial),
            "the spec carries the pattern: {:?}",
            specs.iter().map(|m| m.pattern).collect::<Vec<_>>()
        );
        let mut w = pixbots_sim::World::new(1, 1);
        w.set_body(0, &pixbots_build::body_spec(&b, &chassis));
        w.set_mounts(0, specs);
        let mut dirs: Vec<f32> = Vec::new();
        for seq in 1..=40u32 {
            w.tick(&[pixbots_sim::PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
            for sh in w.snapshot().shots.iter().filter(|sh| sh.owner == 0) {
                let a = sh.vel[0].atan2(sh.vel[2]).to_degrees().rem_euclid(360.0);
                if !dirs.iter().any(|d| (d - a).abs() < 5.0 || (d - a).abs() > 355.0) {
                    dirs.push(a);
                }
            }
        }
        assert!(dirs.len() >= 8, "a radial burst fires in 8 directions, got {} : {dirs:?}", dirs.len());
    }

    #[test]
    fn a_chip_toggles_a_fire_group_but_never_empties_one() {
        use crate::flat::Hit;
        let mut s = armed();
        weapons_edit(&mut s, 0, Hit::WeaponGroup(1, 4));
        assert_eq!(mounts(&s)[1].2, 0b1_0100);
        let msg = weapons_edit(&mut s, 0, Hit::WeaponGroup(1, 2));
        assert_eq!(mounts(&s)[1].2, 0b1_0000, "took group 3 out, left group 5");
        assert!(msg.is_none());
        let msg = weapons_edit(&mut s, 0, Hit::WeaponGroup(1, 4));
        assert!(msg.is_some_and(|m| m.contains("at least one fire group")), "the last group cannot be removed");
    }

    #[test]
    fn the_pattern_survives_the_editors_undo_and_the_weapons_screen_edit_is_one_undo_step() {
        use crate::flat::Hit;
        let mut s = armed();
        weapons_edit(&mut s, 0, Hit::WeaponPattern(0, 1));
        assert!(s.editor.undo());
        assert_eq!(mounts(&s)[0].0, 0);
    }

    fn part_build() -> Build {
        let mut core = Tile::fresh("Core Reactor", 0);
        core.coord = HexCoord::new(0, 0);
        let torso = Part {
            slot: BodySlot::Torso,
            rarity: 0,
            name: "torso".into(),
            hexes: (0..=5).map(|q| HexCoord::new(q, 0)).collect(),
            fixed_sinks: vec![],
            tiles: vec![core],
            blocks: None,
            grown: None,
        };
        Build { name: "t".into(), parts: vec![torso] }
    }

    fn stocked() -> (Session, Haul) {
        let mut h = Haul::default();
        h.give(LootTile::new("Amplifier", 1));
        h.give(LootTile::new("Amplifier", 1));
        h.give(LootTile::new("Weapon Mount", 0));
        (Session::new(part_build()), h)
    }

    fn at(q: i32) -> Option<Target> {
        Some((BodySlot::Torso, (q, 0)))
    }

    #[test]
    fn a_tile_moved_or_put_back_is_set_as_it_was() {
        // the owner, 2026-12-31: a rack at 16x fired rarely and hit hard; after some tiles were moved it fired fast and weakly
        let mut b = part_build();
        let mut rack = Tile::fresh("Missile Rack", 0);
        (rack.coord, rack.charge, rack.mode, rack.groups, rack.heading) = (HexCoord::new(3, 0), 16, 1, 0b101, Some(4));
        b.parts[0].tiles.push(rack);
        let (mut s, mut h) = (Session::new(b), Haul::default());
        let set = |s: &Session, q: i32| s.tile_at((BodySlot::Torso, (q, 0))).map(|t| (t.charge, t.mode, t.groups, t.heading));
        let want = Some((16, 1, 0b101, Some(4)));
        s.move_tile(at(3).unwrap(), at(4).unwrap(), &mut h);
        assert_eq!(set(&s, 4), want, "dragged");
        s.apply(GarageAction::Remove, at(4), &mut h);
        assert!(s.select(&h, "Missile Rack", 0));
        s.apply(GarageAction::Place, at(2), &mut h);
        assert_eq!(set(&s, 2), want, "lifted and put back");
        // another rack from the haul is a plain one
        h.give(LootTile::new("Missile Rack", 0));
        assert!(s.select(&h, "Missile Rack", 0));
        s.apply(GarageAction::Place, at(5), &mut h);
        assert_eq!(set(&s, 5), Some((1, 0, 1, None)));
    }

    #[test]
    fn a_dragged_drone_bay_keeps_its_drone_and_a_lifted_one_cannot_copy_it() {
        let mut b = part_build();
        let mut bay = Tile::fresh("Drone Bay", 0);
        bay.coord = HexCoord::new(3, 0);
        bay.loadout = Some(Box::new(b.parts[0].clone()));
        b.parts[0].tiles.push(bay);
        let (mut s, mut h) = (Session::new(b), Haul::default());
        s.move_tile(at(3).unwrap(), at(4).unwrap(), &mut h);
        assert!(s.tile_at(at(4).unwrap()).unwrap().loadout.is_some());
        s.apply(GarageAction::Remove, at(4), &mut h);
        s.apply(GarageAction::Undo, None, &mut h);
        h.give(LootTile::new("Drone Bay", 0));
        assert!(s.select(&h, "Drone Bay", 0));
        s.apply(GarageAction::Place, at(2), &mut h);
        let again = s.tile_at(at(2).unwrap()).unwrap().loadout.clone();
        assert!(again == Tile::fresh("Drone Bay", 0).loadout, "one drone, not two: it starts with a new bay's field");
        // the owner, 2026-12-31: "under certain circumstances it doesn't recognize drone bays to open with b"
        s.apply(GarageAction::Drone, at(2), &mut h);
        assert!(s.in_drone(), "and it opens");
    }

    #[test]
    fn placing_takes_from_the_haul_and_lifting_gives_it_back() {
        let (mut s, mut h) = stocked();
        assert!(s.select(&h, "Amplifier", 1));
        s.apply(GarageAction::Place, at(2), &mut h);
        assert_eq!(h.count(&LootTile::new("Amplifier", 1)), 1);
        assert!(s.changed && s.unsaved);
        s.apply(GarageAction::Remove, at(2), &mut h);
        assert_eq!(h.count(&LootTile::new("Amplifier", 1)), 2);
        assert_eq!(h.tile_total(), 3, "nothing is created or lost");
    }

    #[test]
    fn selling_pays_g_scrap_and_upgrading_spends_it_and_raises_the_level() {
        let (mut s, mut h) = stocked(); // two uncommon amplifiers and a common mount
        s.apply(GarageAction::SellUpTo(0), None, &mut h);
        assert_eq!((h.scrap, h.tile_total()), (10, 2), "the common mount went for 10");
        s.apply(GarageAction::SellUpTo(0), None, &mut h);
        assert_eq!(h.scrap, 10, "nothing more at that rarity");
        s.apply(GarageAction::SellUpTo(1), None, &mut h);
        assert_eq!((h.scrap, h.tile_total()), (10 + 50, 0), "two uncommon at 25 each");
        // the core at the part's origin is a Core Reactor: a rare-ish tile; find its rarity and level
        let (rarity, level) = {
            let t = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord.q == 0 && t.coord.r == 0).unwrap();
            (t.rarity, t.level)
        };
        let cost = pixbots_sim::upgrade_cost(rarity, level);
        h.scrap = cost - 1;
        s.apply(GarageAction::Upgrade, at(0), &mut h);
        assert_eq!(h.scrap, cost - 1, "too poor: nothing spent");
        h.scrap = cost + 5;
        s.apply(GarageAction::Upgrade, at(0), &mut h);
        let now = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord.q == 0 && t.coord.r == 0).unwrap().level;
        assert_eq!((h.scrap, now), (5, level.max(1) + 1), "scrap spent and the level went up");
    }

    #[test]
    fn clear_grid_lifts_loose_tiles_in_one_undo_step_and_auto_upgrade_spends_scrap_on_the_busiest_tiles() {
        let (mut s, mut h) = stocked();
        s.select(&h, "Amplifier", 1);
        s.apply(GarageAction::Place, at(2), &mut h);
        s.select(&h, "Weapon Mount", 0);
        s.apply(GarageAction::Place, at(3), &mut h);
        let placed = h.tile_total();
        let loose = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().filter(|t| !t.is_fixed).count() as u32;
        assert!(loose >= 2);
        s.apply(GarageAction::ClearGrid, None, &mut h);
        assert_eq!(h.tile_total(), placed + loose, "every loose tile is back in the haul");
        assert!(s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().all(|t| t.is_fixed), "only the chassis' own tiles are left");
        s.apply(GarageAction::Undo, None, &mut h);
        assert_eq!(h.tile_total(), placed, "one undo puts them all back");
        h.scrap = 100_000;
        let before: u32 = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().map(|t| t.level.max(1) as u32).sum();
        s.apply(GarageAction::AutoUpgrade, None, &mut h);
        let after: u32 = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().map(|t| t.level.max(1) as u32).sum();
        assert!(after > before && h.scrap < 100_000, "levels went up ({before} -> {after}) and scrap was spent ({})", h.scrap);
        h.scrap = 0;
        let lv = after;
        s.apply(GarageAction::AutoUpgrade, None, &mut h);
        let again: u32 = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().map(|t| t.level.max(1) as u32).sum();
        assert_eq!(again, lv, "no scrap, no upgrades");
    }

    #[test]
    fn an_upgrade_stays_with_its_tile_and_a_tile_can_be_made_rarer() {
        let (mut s, mut h) = stocked();
        s.select(&h, "Amplifier", 1);
        s.apply(GarageAction::Place, at(2), &mut h);
        h.scrap = 100_000;
        s.apply(GarageAction::Upgrade, at(2), &mut h);
        s.apply(GarageAction::Promote, at(2), &mut h);
        let kept = LootTile::leveled("Amplifier", 2, 2);
        s.apply(GarageAction::Remove, at(2), &mut h);
        assert_eq!(h.count(&kept), 1, "lifted with its level and its new rarity");
        assert!(s.select(&h, "Amplifier", 2));
        s.apply(GarageAction::Place, at(3), &mut h);
        let t =
            s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord.q == at(3).unwrap().1 .0 && t.coord.r == at(3).unwrap().1 .1).unwrap();
        assert_eq!((t.rarity, t.level), (2, 2), "and put back with them");
        s.apply(GarageAction::Undo, None, &mut h);
        assert_eq!(h.count(&kept), 1, "undo hands the same tile back");
    }

    #[test]
    fn a_refused_place_costs_nothing() {
        let (mut s, mut h) = stocked();
        s.select(&h, "Amplifier", 1);
        s.apply(GarageAction::Place, at(0), &mut h); // the core's hex
        assert_eq!(h.tile_total(), 3);
        assert!(!s.changed);
        assert!(s.message.as_ref().unwrap().0.contains("already holds"));
    }

    #[test]
    fn undo_and_redo_move_the_tile_between_the_bot_and_the_haul() {
        let (mut s, mut h) = stocked();
        s.select(&h, "Weapon Mount", 0);
        s.apply(GarageAction::Place, at(3), &mut h);
        assert_eq!(h.count(&LootTile::new("Weapon Mount", 0)), 0);
        s.apply(GarageAction::Undo, None, &mut h);
        assert_eq!(h.count(&LootTile::new("Weapon Mount", 0)), 1, "undo returns it to the haul");
        s.apply(GarageAction::Redo, None, &mut h);
        assert_eq!(h.count(&LootTile::new("Weapon Mount", 0)), 0, "redo takes it again");
        assert_eq!(h.tile_total(), 2);
    }

    #[test]
    fn the_energy_view_lights_the_path_and_dims_the_rest() {
        let (mut s, mut h) = stocked();
        s.select(&h, "Weapon Mount", 0);
        s.apply(GarageAction::Place, at(3), &mut h);
        let roll = pixbots_build::build_roll(&s.editor.build, &pixbots_build::Chassis::standard());
        let tints = s.tints(&roll);
        let lit = tints.iter().flatten().filter(|c| c[0] > 0.5 || c[1] > 0.5).count();
        assert!(lit >= 2, "the reactor and the mount glow on by default");
        assert!(tints.iter().flatten().any(|c| c[0] < 0.35 && c[1] < 0.35), "empty plates dim");
        s.apply(GarageAction::Flow, None, &mut h);
        assert!(s.tints(&roll).iter().all(|t| t.is_none()), "toggles off");
    }

    #[test]
    fn the_inspector_reports_faces_element_and_carried_energy() {
        let (s, _) = stocked();
        let (title, detail) = s.describe((BodySlot::Torso, (0, 0)), &Haul::default()).unwrap();
        assert_eq!(title, "CORE REACTOR");
        assert!(detail.contains("FACES E") && detail.contains("KINETIC") && detail.contains("MAKES 10"), "{detail}");
        assert_eq!(detail.lines().count(), 4, "location line, settings, tile description, then what lifting it would do: {detail}");
        assert!(s.describe((BodySlot::Torso, (4, 0)), &Haul::default()).is_none());
    }

    #[test]
    fn keys_map_and_the_drive_keys_are_untouched() {
        assert_eq!(key_action(KeyCode::KeyR), Some(GarageAction::Rotate));
        assert_eq!(key_action(KeyCode::Digit6), Some(GarageAction::Face(5)));
        assert_eq!(key_action(KeyCode::Tab), None, "the garage toggle is not ours");
        assert_eq!(key_action(KeyCode::Enter), None, "confirm still starts the wave");
        assert_eq!(key_action(KeyCode::KeyA), None, "A and D orbit the camera");
    }

    #[test]
    fn scripts_parse_and_bad_ones_say_why() {
        let s = parse_script("grant Weapon_Mount 0 2; select Weapon_Mount 0; place torso 3 0; face torso 0 0 3; flow on; undo").unwrap();
        assert_eq!(s.len(), 6);
        assert_eq!(s[0], Step::Grant("Weapon Mount".into(), 0, 2));
        assert_eq!(s[2], Step::Act(GarageAction::Place, Some((BodySlot::Torso, (3, 0)))));
        assert_eq!(s[3], Step::Act(GarageAction::Face(3), Some((BodySlot::Torso, (0, 0)))));
        assert!(parse_script("place nowhere 1 1").unwrap_err().contains("unknown part"));
        assert!(parse_script("dance").unwrap_err().contains("unknown garage step"));
        assert!(parse_script("place torso x 1").unwrap_err().contains("bad number"));
    }

    #[test]
    fn the_panel_summarises_the_flow_and_lists_the_haul() {
        let (mut s, mut h) = stocked();
        s.select(&h, "Weapon Mount", 0);
        s.apply(GarageAction::Place, at(2), &mut h);
        let p = s.panel(&h);
        assert_eq!(p.rows.len(), 1, "only the amplifiers are left in the haul");
        assert!(p.rows[0].0.contains("AMPLIFIER x2"), "{}", p.rows[0].0);
        assert!(p.summary[0].starts_with("MADE 10"), "{:?}", p.summary);
        assert!(p.summary.iter().any(|l| l.contains("TO WEAPONS 10")), "9.5 shows as 10: {:?}", p.summary);
        assert!(p.summary.iter().all(|l| !l.contains("-0")), "no negative zero: {:?}", p.summary);
        assert!(p.unsaved);
    }

    #[test]
    fn b_opens_a_bays_own_field_and_closing_writes_the_edit_back_and_saving_is_refused_meanwhile() {
        let mut bay = Tile::fresh("Drone Bay", 1);
        bay.coord = HexCoord::new(2, 0);
        let torso = Part {
            slot: BodySlot::Torso,
            rarity: 0,
            name: "torso".into(),
            hexes: (0..=5).map(|q| HexCoord::new(q, 0)).collect(),
            fixed_sinks: vec![],
            tiles: vec![bay],
            blocks: None,
            grown: None,
        };
        let mut s = Session::new(Build { name: "b".into(), parts: vec![torso] });
        let mut haul = Haul::default();
        let t = Some((BodySlot::Torso, (2, 0)));
        s.apply(GarageAction::Drone, Some((BodySlot::Torso, (4, 0))), &mut haul);
        assert!(!s.in_drone(), "an empty hex opens nothing");
        s.apply(GarageAction::Drone, t, &mut haul);
        assert!(s.in_drone() && s.editor.build.parts[0].name == "Drone", "the drone's field is the editor's build now");
        s.apply(GarageAction::Save, None, &mut haul);
        assert!(!s.save_requested, "the bot's file is never overwritten with a drone's field");
        // remove the mount from the field, close: the bay's field has lost its gun
        let mount = s.editor.build.parts[0].tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap().coord;
        s.editor.remove(BodySlot::Torso, mount).unwrap();
        s.apply(GarageAction::Drone, None, &mut haul);
        assert!(!s.in_drone() && s.editor.build.parts[0].name == "torso", "back to the bot");
        let field = s.editor.build.parts[0].tiles[0].loadout.as_ref().unwrap();
        assert!(field.tiles.iter().all(|t| t.tile_type != "Weapon Mount"), "the edit was written into the bay");
        assert!(s.editor.undo(), "closing is one undo step");
        assert!(s.editor.build.parts[0].tiles[0].loadout.as_ref().unwrap().tiles.iter().any(|t| t.tile_type == "Weapon Mount"));
    }

    #[test]
    fn u_lays_the_route_from_the_haul_spends_only_what_it_used_and_undo_gives_it_back() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(-3, 0);
        core.faces = vec![0];
        core.is_fixed = true;
        let mut mount = Tile::fresh("Weapon Mount", 1);
        mount.coord = HexCoord::new(0, -3);
        let hexes: Vec<HexCoord> = (-3..=3).flat_map(|q| (-3..=3).map(move |r| HexCoord::new(q, r))).filter(|h| (h.q + h.r).abs() <= 3).collect();
        let torso =
            Part { slot: BodySlot::Torso, rarity: 2, name: "torso".into(), hexes, fixed_sinks: vec![], tiles: vec![core, mount], blocks: None, grown: None };
        let mut s = Session::new(Build { name: "b".into(), parts: vec![torso] });
        let mut haul = Haul::default();
        for _ in 0..30 {
            haul.give(LootTile::new("Amplifier", 1));
        }
        for _ in 0..4 {
            haul.give(LootTile::new("Reflector", 0));
        }
        haul.give(LootTile::new("Anchor", 0));
        let before_tiles = s.editor.build.parts[0].tiles.len();
        s.apply(GarageAction::AutoFill, Some((BodySlot::Torso, (0, 0))), &mut haul);
        let after_tiles = s.editor.build.parts[0].tiles.len();
        assert!(after_tiles > before_tiles + 3, "a route was laid: {before_tiles} -> {after_tiles}");
        let used = after_tiles - before_tiles;
        let left = haul.count(&LootTile::new("Amplifier", 1)) + haul.count(&LootTile::new("Reflector", 0));
        assert_eq!(left as usize, 34 - used, "exactly what was laid left the haul");
        assert_eq!(haul.count(&LootTile::new("Anchor", 0)), 1, "other tiles are never touched");
        assert!(s.flow.delivered(OutputKind::Weapon) > 0.0, "and the mount now fires");
        assert!(s.undo_with_haul(&mut haul), "one undo step");
        assert_eq!(s.editor.build.parts[0].tiles.len(), before_tiles);
        assert_eq!(haul.count(&LootTile::new("Amplifier", 1)) + haul.count(&LootTile::new("Reflector", 0)), 34, "the haul is whole again");
    }

    #[test]
    fn g_rebuilds_a_badly_routed_part_from_its_own_pieces_and_undo_restores_the_haul() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(-3, 0);
        core.faces = vec![0];
        core.is_fixed = true;
        let mut mount = Tile::fresh("Weapon Mount", 1);
        mount.coord = HexCoord::new(0, -3);
        let mut tiles = vec![core, mount];
        for (q, r) in [(0, 2), (1, 2), (2, 1)] {
            let mut a = Tile::fresh("Amplifier", 1);
            a.coord = HexCoord::new(q, r);
            tiles.push(a);
        }
        let mut r = Tile::fresh("Reflector", 0);
        r.coord = HexCoord::new(2, 0);
        tiles.push(r);
        let hexes: Vec<HexCoord> = (-3..=3).flat_map(|q| (-3..=3).map(move |r| HexCoord::new(q, r))).filter(|h| (h.q + h.r).abs() <= 3).collect();
        let torso = Part { slot: BodySlot::Torso, rarity: 2, name: "torso".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None };
        let mut s = Session::new(Build { name: "b".into(), parts: vec![torso] });
        let mut haul = Haul::default();
        for _ in 0..3 {
            haul.give(LootTile::new("Reflector", 0));
        }
        let before_tiles = s.editor.build.parts[0].tiles.clone();
        let total = |s: &Session, h: &Haul| s.editor.build.parts[0].tiles.iter().filter(|t| !t.is_fixed).count() as u32 + h.tile_total();
        let sum_before = total(&s, &haul);
        s.apply(GarageAction::Rebuild, Some((BodySlot::Torso, (0, 0))), &mut haul);
        assert_ne!(s.editor.build.parts[0].tiles, before_tiles, "the routing changed");
        assert!(s.flow.delivered(OutputKind::Weapon) > 0.0, "the mount fires now");
        assert_eq!(total(&s, &haul), sum_before, "no tile appeared or vanished: the lifted ones went back into the layout or the haul");
        assert!(s.undo_with_haul(&mut haul), "one undo step");
        assert_eq!(s.editor.build.parts[0].tiles, before_tiles);
        assert_eq!(haul.count(&LootTile::new("Reflector", 0)), 3, "the haul is whole again");
    }

    #[test]
    fn the_tooltip_says_what_placing_or_lifting_does_to_the_weapons() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(-3, 0);
        core.faces = vec![0];
        core.is_fixed = true;
        let mut mount = Tile::fresh("Weapon Mount", 1);
        mount.coord = HexCoord::new(3, 0);
        let hexes: Vec<HexCoord> = (-3..=3).flat_map(|q| (-3..=3).map(move |r| HexCoord::new(q, r))).filter(|h| (h.q + h.r).abs() <= 3).collect();
        let torso =
            Part { slot: BodySlot::Torso, rarity: 2, name: "torso".into(), hexes, fixed_sinks: vec![], tiles: vec![core, mount], blocks: None, grown: None };
        let mut s = Session::new(Build { name: "b".into(), parts: vec![torso] });
        let mut haul = Haul::default();
        haul.give(LootTile::new("Amplifier", 1));
        let (title, text) = s.describe((BodySlot::Torso, (0, 0)), &haul).expect("an empty hex with a tile selected says what it would do");
        assert_eq!(title, "EMPTY HEX");
        assert!(text.contains("PLACING AMPLIFIER HERE") && text.contains('+'), "{text}");
        // an off-line hex does nothing for the weapons
        let (_, off) = s.describe((BodySlot::Torso, (0, -2)), &haul).unwrap();
        assert!(off.contains("(+0)"), "{off}");
        s.apply(GarageAction::Place, Some((BodySlot::Torso, (0, 0))), &mut haul);
        let (_, lift) = s.describe((BodySlot::Torso, (0, 0)), &haul).unwrap();
        assert!(lift.contains("LIFTING IT OFF: AMPLIFIER") && lift.contains('-'), "{lift}");
        assert!(!s.describe((BodySlot::Torso, (-3, 0)), &haul).unwrap().1.contains("LIFTING"), "a fixed tile cannot be lifted");
        assert!(s.describe((BodySlot::Torso, (0, 1)), &Haul::default()).is_none(), "nothing selected, nothing to say");
    }

    #[test]
    fn the_haul_list_filters_sorts_and_a_tile_can_be_moved_between_hexes() {
        let (mut s, mut haul) = stocked();
        haul.give(LootTile::new("Splitter", 0));
        haul.give(LootTile::new("Splitter", 2));
        haul.give(LootTile::new("Splitter", 2));
        let all = s.view(&haul).len();
        assert!(all >= 3);
        s.set_search("spl".into());
        assert!(s.view(&haul).iter().all(|(t, _)| t.tile_type == "Splitter") && s.view(&haul).len() == 2);
        s.sort = SortMode::Rarity;
        assert_eq!(s.view(&haul)[0].0.rarity, 2, "rarity sort puts the best first");
        s.sort = SortMode::Count;
        assert_eq!(s.view(&haul)[0].1, 2, "count sort puts the biggest stack first");
        s.set_search(String::new());
        s.kind = Some(pixbots_build::flow::category_of("Splitter"));
        assert!(s.view(&haul).iter().all(|(t, _)| pixbots_build::flow::category_of(&t.tile_type) == s.kind.unwrap()));
        s.kind = None;
        assert_eq!(s.view(&haul).len(), all);
        // moving: lift from one hex, set down on another; a refused move changes nothing
        assert!(s.select(&haul, "Splitter", 2));
        s.apply(GarageAction::Place, at(1), &mut haul);
        let before = haul.count(&LootTile::new("Splitter", 2));
        s.move_tile(at(1).unwrap(), at(2).unwrap(), &mut haul);
        assert!(s.tile_at(at(1).unwrap()).is_none() && s.tile_at(at(2).unwrap()).is_some(), "the tile moved");
        assert_eq!(haul.count(&LootTile::new("Splitter", 2)), before, "nothing was lost or made");
    }

    #[test]
    fn the_replay_steps_the_packets_forward_and_back_lights_where_they_are_and_ends_on_an_edit() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(-3, 0);
        core.faces = vec![0];
        core.is_fixed = true;
        let mut mount = Tile::fresh("Weapon Mount", 1);
        mount.coord = HexCoord::new(3, 0);
        let hexes: Vec<HexCoord> = (-3..=3).flat_map(|q| (-3..=3).map(move |r| HexCoord::new(q, r))).filter(|h| (h.q + h.r).abs() <= 3).collect();
        let torso =
            Part { slot: BodySlot::Torso, rarity: 2, name: "torso".into(), hexes, fixed_sinks: vec![], tiles: vec![core, mount], blocks: None, grown: None };
        let mut s = Session::new(Build { name: "b".into(), parts: vec![torso] });
        let mut haul = Haul::default();
        let roll = pixbots_build::build_roll(&s.editor.build, &pixbots_build::Chassis::standard());
        let lit = |s: &Session, hex: (i32, i32)| {
            let i = roll.cells.iter().position(|c| c.info.as_ref().is_some_and(|x| x.slot == BodySlot::Torso && x.hex == hex)).unwrap();
            s.tints(&roll)[i].unwrap()
        };
        s.apply(GarageAction::ScrubNext, None, &mut haul);
        assert!(s.scrub.is_some() && s.scrub.as_ref().unwrap().step == 0);
        s.apply(GarageAction::ScrubNext, None, &mut haul);
        s.apply(GarageAction::ScrubNext, None, &mut haul);
        assert_eq!(s.scrub.as_ref().unwrap().step, 2);
        let (here, behind, ahead) = (lit(&s, (-1, 0)), lit(&s, (-3, 0)), lit(&s, (3, 0)));
        assert!(here[0] >= 0.5 && behind[0] < here[0] && ahead[0] < behind[0].max(0.3), "now {here:?}, crossed {behind:?}, ahead {ahead:?}");
        s.apply(GarageAction::ScrubPrev, None, &mut haul);
        assert_eq!(s.scrub.as_ref().unwrap().step, 1);
        let (_, d) = s.describe((BodySlot::Torso, (3, 0)), &haul).unwrap_or_default();
        assert!(d.contains("REPLAY STEP 2"), "{d}");
        for _ in 0..200 {
            s.apply(GarageAction::ScrubPrev, None, &mut haul);
        }
        assert_eq!(s.scrub.as_ref().unwrap().step, 0, "clamped at the start");
        s.apply(GarageAction::ScrubOff, None, &mut haul);
        assert!(s.scrub.is_none());
        s.apply(GarageAction::ScrubNext, None, &mut haul);
        haul.give(LootTile::new("Amplifier", 1));
        s.select(&haul, "Amplifier", 1);
        s.apply(GarageAction::Place, Some((BodySlot::Torso, (0, 0))), &mut haul);
        assert!(s.scrub.is_none(), "an edit ends the replay");
    }

    #[test]
    fn a_reactor_in_a_limb_adds_arrows_and_takes_none_away() {
        // the owner, 2027-01-01: "Sometimes when I add a reactor to a limb the energy flow arrows disappear"
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut tried = 0;
        for slot in [BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg] {
            let mut s = Session::new(b.clone());
            let before = s.paths(slot);
            if before.is_empty() {
                continue; // (the first bot's legs are not fed)
            }
            let part = s.editor.build.part(slot).unwrap();
            let on = |h: &HexCoord| before.iter().any(|(at, _)| *at == (h.q, h.r));
            let Some(free) = part.hexes.iter().find(|h| part.tile_index_at(**h).is_none() && !on(h)).copied() else { continue };
            let mut h = Haul::default();
            h.give(LootTile::new("Core Reactor", 0));
            s.select(&h, "Core Reactor", 0);
            s.apply(GarageAction::Place, Some((slot, (free.q, free.r))), &mut h);
            assert!(s.tile_at((slot, (free.q, free.r))).is_some(), "{:?}", s.message);
            let after = s.paths(slot);
            assert!(before.iter().all(|a| after.contains(a)), "{slot:?}: the torso's energy is still drawn");
            tried += 1;
        }
        assert!(tried > 0);
    }

    #[test]
    fn the_way_back_is_drawn_leaving_by_its_faces_when_the_head_or_pack_sends_energy_home() {
        // the owner, 2027-01-02: "the accessory return isn't showing energy exiting even if energy is going into it in the backpack and head"
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let home = |s: &Session| s.flow.outputs.iter().any(|o| o.kind == OutputKind::Link(BodySlot::Torso) && o.magnitude > 0.0);
        let ret = b.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.tile_type == "Accessory Return").unwrap().clone();
        let at = (ret.coord.q, ret.coord.r);
        let faces = if ret.faces.is_empty() { vec![0] } else { ret.faces.clone() };
        assert!(!home(&Session::new(b.clone())) && !Session::new(b.clone()).paths(BodySlot::Torso).iter().any(|p| p.0 == at), "nothing comes home yet");
        // a reactor in the head, on the first hex and face that reach its way out
        let hexes = b.part(BodySlot::Head).unwrap().hexes.clone();
        let fed = hexes.iter().flat_map(|h| (0..6u8).map(move |d| (*h, d))).find_map(|(h, d)| {
            let mut b = b.clone();
            let head = b.parts.iter_mut().find(|p| p.slot == BodySlot::Head)?;
            if head.tiles.iter().any(|t| t.coord == h && t.is_fixed) {
                return None;
            }
            head.tiles.retain(|t| t.coord != h);
            let mut core = Tile::fresh("Core Reactor", 0);
            (core.coord, core.faces) = (h, vec![d]);
            head.tiles.push(core);
            Some(Session::new(b)).filter(|s| home(s))
        });
        let mut s = fed.expect("a head that sends energy home");
        let drawn = s.paths(BodySlot::Torso);
        assert!(faces.iter().all(|f| drawn.contains(&(at, *f))), "faces {faces:?}, drawn {drawn:?}");
        s.apply(GarageAction::ScrubNext, None, &mut Haul::default());
        assert!(s.scrub.as_ref().unwrap().trace.iter().flatten().any(|p| p.coord == at), "and in the step by step replay");
    }

    #[test]
    fn fitting_a_part_swaps_it_returns_the_old_loose_tiles_and_undoes() {
        let mine = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let other = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/mythic.json")).unwrap();
        let arm = other.part(BodySlot::LeftArm).unwrap().clone();
        let mut s = Session::new(mine);
        let mut haul = Haul::default();
        let before = haul.tile_total();
        s.use_part(arm.clone(), &mut haul);
        assert_eq!(s.editor.build.part(BodySlot::LeftArm).unwrap(), &arm);
        assert!(haul.tile_total() > before, "the old arm's amplifiers and mount came back");
        assert!(s.unsaved && s.message.as_ref().is_some_and(|m| m.0.starts_with("fitted")));
        s.apply(GarageAction::Undo, None, &mut haul);
        assert_ne!(s.editor.build.part(BodySlot::LeftArm).unwrap(), &arm, "undo puts the old arm back");
    }

    #[test]
    fn moving_a_chassis_link_holds_it_in_hand_blocks_switching_and_returns_on_close() {
        let mine = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let torso = mine.part(BodySlot::Torso).unwrap();
        let link = torso.tiles.iter().find(|t| pixbots_build::flow::is_link(&t.tile_type)).unwrap().clone();
        let orig = (link.coord.q, link.coord.r);
        let empty = torso.hexes.iter().find(|h| torso.tile_index_at(**h).is_none()).copied().unwrap();
        let mut s = Session::new(mine);
        let mut haul = Haul::default();
        haul.give(LootTile::new("Amplifier", 0));
        haul.give(LootTile::new("Reflector", 0));

        // right-click lifts the link into hand
        s.apply(GarageAction::Remove, Some((BodySlot::Torso, orig)), &mut haul);
        assert!(s.held_link.is_some());
        assert_eq!(s.selected(&haul).unwrap().tile_type, link.tile_type);
        assert!(s.tile_at((BodySlot::Torso, orig)).is_none());

        // cannot switch held tiles while holding the link
        let sel_before = s.inv_sel;
        s.apply(GarageAction::InvNext, None, &mut haul);
        assert_eq!(s.inv_sel, sel_before);

        // closing the garage while holding returns it to its original hex
        s.return_held_link();
        assert!(s.held_link.is_none());
        assert_eq!(s.tile_at((BodySlot::Torso, orig)).unwrap().tile_type, link.tile_type);

        // lift again and place on an empty chassis hex
        s.apply(GarageAction::Remove, Some((BodySlot::Torso, orig)), &mut haul);
        s.apply(GarageAction::Place, Some((BodySlot::Torso, (empty.q, empty.r))), &mut haul);
        assert!(s.held_link.is_none());
        assert_eq!(s.tile_at((BodySlot::Torso, (empty.q, empty.r))).unwrap().tile_type, link.tile_type);
        assert!(s.tile_at((BodySlot::Torso, orig)).is_none());

        // undo moves it back to orig
        s.apply(GarageAction::Undo, None, &mut haul);
        assert_eq!(s.tile_at((BodySlot::Torso, orig)).unwrap().tile_type, link.tile_type);
    }
}

#[cfg(test)]
mod intake_tests {
    use super::*;
    use pixbots_build::model::Part;

    /// A torso that feeds an arm and a head, each a row of five hexes with the intake in the middle.
    fn bot() -> Build {
        let tile = |kind: &str, rarity, q, faces: Vec<u8>| Tile { coord: HexCoord::new(q, 0), faces, ..Tile::fresh(kind, rarity) };
        let fixed = |kind: &str, q, faces| Tile { is_fixed: true, ..tile(kind, 0, q, faces) };
        let row = |lo: i32, hi: i32| (lo..=hi).map(|q| HexCoord::new(q, 0)).collect::<Vec<_>>();
        let part = |slot, hexes, tiles| Part { slot, rarity: 0, name: "part".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None };
        Build {
            name: "intakes".into(),
            parts: vec![
                part(
                    BodySlot::Torso,
                    row(-1, 1),
                    vec![tile("Core Reactor", 2, 0, vec![0, 3]), fixed("Right Arm Link", 1, vec![]), fixed("Head Link", -1, vec![])],
                ),
                part(BodySlot::RightArm, row(-2, 2), vec![fixed("Energy Intake", 0, vec![0]), tile("Weapon Mount", 0, 2, vec![])]),
                part(BodySlot::Head, row(-2, 2), vec![fixed("Energy Intake", 0, vec![0])]),
            ],
        }
    }

    fn arrives(b: &Build) -> f64 {
        pixbots_build::simulate_build(b).delivered(pixbots_build::flow::OutputKind::Weapon)
    }

    #[test]
    fn an_intake_moves_along_its_part_and_the_energy_comes_in_where_it_is() {
        for slot in [BodySlot::RightArm, BodySlot::Head] {
            let mut s = Session::new(bot());
            let mut haul = Haul::default();
            let fed = arrives(&s.editor.build);
            assert!(fed > 0.0, "the arm's mount is fed to begin with");
            s.apply(GarageAction::Remove, Some((slot, (0, 0))), &mut haul);
            assert!(s.held_link.is_some() && haul.tile_total() == 0, "{slot:?}: in the hand, never in the haul");
            s.apply(GarageAction::Place, Some((BodySlot::Torso, (0, 0))), &mut haul);
            assert!(s.held_link.is_some(), "{slot:?}: it cannot leave its part");
            s.apply(GarageAction::Place, Some((slot, (-2, 0))), &mut haul);
            let part = s.editor.build.part(slot).unwrap();
            assert!(s.held_link.is_none() && part.tiles.iter().filter(|t| t.tile_type == "Energy Intake").count() == 1);
            assert_eq!(part.tiles.iter().find(|t| t.tile_type == "Energy Intake").unwrap().coord, HexCoord::new(-2, 0));
            assert!((-1..=1).all(|q| part.tile_index_at(HexCoord::new(q, 0)).is_none()), "{slot:?}: the free hexes are one run");
            assert_eq!(pixbots_build::flow::entry_hex(part), (-2, 0));
            assert!((arrives(&s.editor.build) - fed).abs() < 0.01, "{slot:?}: {} of {fed} reaches the mount from the new hex", arrives(&s.editor.build));
            // it lasts through a file
            let back = pixbots_build::parse_build(&pixbots_build::save::to_json(&s.editor.build)).unwrap();
            assert_eq!(back.part(slot).unwrap().tiles.iter().find(|t| t.tile_type == "Energy Intake").unwrap().coord, HexCoord::new(-2, 0));
            assert!((arrives(&back) - fed).abs() < 0.01);
            s.apply(GarageAction::Undo, None, &mut haul);
            assert_eq!(s.tile_at((slot, (0, 0))).unwrap().tile_type, "Energy Intake", "{slot:?}: one undo puts it back");
            assert!(s.tile_at((slot, (-2, 0))).is_none());
        }
    }

    #[test]
    fn dragging_an_intake_moves_it_and_a_bad_drop_puts_it_back() {
        let (mut s, mut haul) = (Session::new(bot()), Haul::default());
        let arm = BodySlot::RightArm;
        s.move_tile((arm, (0, 0)), (arm, (-1, 0)), &mut haul);
        assert!(s.held_link.is_none() && s.tile_at((arm, (-1, 0))).is_some_and(|t| t.tile_type == "Energy Intake"));
        for bad in [(arm, (2, 0)), (arm, (9, 9)), (BodySlot::Head, (1, 0))] {
            s.move_tile((arm, (-1, 0)), bad, &mut haul);
            assert!(s.held_link.is_none() && s.tile_at((arm, (-1, 0))).is_some_and(|t| t.tile_type == "Energy Intake"), "{bad:?}");
        }
        assert_eq!(haul.tile_total(), 0);
    }

    #[test]
    fn moving_an_arms_intake_does_not_move_the_arm() {
        let (a, mut b) = (bot(), bot());
        let arm = b.parts.iter_mut().find(|p| p.slot == BodySlot::RightArm).unwrap();
        arm.tiles[0].coord = HexCoord::new(1, 0);
        let c = pixbots_build::Chassis::standard();
        let cells = |b: &Build| pixbots_build::body_spec(b, &c).cubes.iter().map(|x| x.cell).collect::<Vec<_>>();
        assert_eq!(cells(&a), cells(&b));
    }
}

#[cfg(test)]
mod accessory_tests {
    use super::accessory_lines;
    use pixbots_build::model::Part;
    use pixbots_build::{BodySlot, Build, HexCoord, Tile};

    #[test]
    fn the_inspector_says_what_an_accessory_does_and_how_to_use_it() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut cloak = Tile::fresh("Cloak Generator", 1);
        cloak.coord = HexCoord::new(1, 0);
        let hexes: Vec<HexCoord> = (0..4).map(|q| HexCoord::new(q, 0)).collect();
        let b = Build {
            name: "b".into(),
            parts: vec![Part {
                slot: BodySlot::Torso,
                rarity: 3,
                name: "t".into(),
                hexes,
                fixed_sinks: vec![],
                tiles: vec![core, cloak],
                blocks: None,
                grown: None,
            }],
        };
        let f = pixbots_build::simulate_build(&b);
        let text = accessory_lines("Cloak Generator", &b, &f).expect("a cloak line");
        assert!(text.contains("B CLOAKS") && text.contains("SEEN FROM"), "{text}");
        assert!(accessory_lines("Jumpjet", &b, &f).unwrap().contains("HOLD SHIFT"));
        assert!(accessory_lines("Amplifier", &b, &f).unwrap().contains("STRONGER"));
    }

    #[test]
    fn no_developer_notes_in_garage_or_basic_tile_text() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let hexes: Vec<HexCoord> = (0..4).map(|q| HexCoord::new(q, 0)).collect();
        let b = Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "t".into(), hexes, fixed_sinks: vec![], tiles: vec![core], blocks: None, grown: None }],
        };
        let s = super::Session::new(b);
        let h = super::Haul::default();
        let basic = ["Core Reactor", "Amplifier", "Reflector", "Splitter", "Elemental Infuser", "Weapon Mount"];
        for t in basic {
            let line = accessory_lines(t, &s.editor.build, &s.flow).unwrap_or_else(|| panic!("missing inspector text for {t}"));
            for bad in ["NOT PORTED", "IN THE LOG", "TODO", "~/"] {
                assert!(!line.contains(bad), "{t} contains banned substring {bad}: {line}");
            }
        }
        let other = ["Cloak Generator", "Jumpjet", "Shield Generator", "Heal Beacon", "Resonator"];
        for t in other {
            if let Some(line) = accessory_lines(t, &s.editor.build, &s.flow) {
                for bad in ["NOT PORTED", "IN THE LOG", "TODO", "~/"] {
                    assert!(!line.contains(bad), "{t} contains banned substring {bad}: {line}");
                }
            }
        }
        if let Some((_, desc)) = s.describe((BodySlot::Torso, (0, 0)), &h) {
            for bad in ["NOT PORTED", "IN THE LOG", "TODO", "~/"] {
                assert!(!desc.contains(bad), "describe contains {bad}: {desc}");
            }
        }
    }
}
