//! Game tables as data (P4.11): numbers that used to be code live in `config/tables/*.json`, with today's values as the defaults (embedded in the binary, so a game
//! run from anywhere still works). A table is read through the mod overlay (`modfs`), so a mod can replace one table by shipping the same file; a table that does
//! not parse is said out loud and the embedded default is used. The modtools edit these files.

use serde_json::Value;
use std::sync::OnceLock;

/// Read table `name` (`config/tables/<name>.json`): the overlay's or the folder's file if it parses with `ok`, else the embedded default.
pub fn load(name: &str, embedded: &'static str, ok: impl Fn(&Value) -> Result<(), String>) -> Value {
    let rel = format!("config/tables/{name}.json");
    if let Ok(text) = crate::modfs::read_to_string(&rel) {
        match serde_json::from_str::<Value>(&text).map_err(|e| e.to_string()).and_then(|v| ok(&v).map(|_| v)) {
            Ok(v) => return v,
            Err(e) => eprintln!("[tables] {rel}: {e} (using the built-in table)"),
        }
    }
    serde_json::from_str(embedded).expect("the embedded table parses")
}

/// How a role fights, as numbers (`pixbots_sim::AiParams`'s fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiNums {
    pub preferred_range: f32,
    pub strafe: f32,
    pub aim_noise: f32,
    pub burst_on: u32,
    pub burst_off: u32,
}

/// What the generator builds a role from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecipeNums {
    pub maker: usize,
    pub mounts: u32,
    pub reflectors: u32,
    pub amplifiers: u32,
    pub elem: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Role {
    pub name: String,
    pub recipe: RecipeNums,
    pub ai: AiNums,
    pub kit: String,
    pub shield: f32,
    pub heal: Option<(f32, f32, f32)>,
    pub jam: Option<(f32, f32)>,
    pub cloak_from_wave: u32,
    /// The first wave its bots carry a Smoke Grenade (0: never).
    pub smoke_from_wave: u32,
    /// The first wave the role may appear in (0 from the start).
    pub unlock_wave: u32,
}

const EMBEDDED_ROLES: &str = include_str!("../../../config/tables/enemy_roles.json");

/// The largest number a role may have, and the largest in the other number tables: far past any use, and small enough that the sums of a fight
/// stay finite (1e308 is a fine number in a file and infinite in the game).
const MOST_IN_A_ROLE: f64 = 1.0e6;
const MOST_IN_A_TABLE: f64 = 1.0e9;
/// The worst aim, in radians: half a turn is as wrong as an aim can be (a billion froze the game, which turns an angle back one turn at a time).
const WORST_AIM: f64 = 3.2;

fn num(v: &Value, k: &str) -> Result<f64, String> {
    let n = v.get(k).and_then(|x| x.as_f64()).ok_or_else(|| format!("missing number \"{k}\""))?;
    let most = if k == "aim_noise" { WORST_AIM } else { MOST_IN_A_ROLE };
    if (0.0..=most).contains(&n) {
        Ok(n)
    } else {
        Err(format!("\"{k}\" must be from 0 to {most}"))
    }
}

fn parse_role(v: &Value) -> Result<Role, String> {
    let name = v.get("name").and_then(|n| n.as_str()).ok_or("a role has no name")?.to_string();
    let err = |e: String| format!("role {name}: {e}");
    let r = v.get("recipe").ok_or_else(|| err("no recipe".into()))?;
    let a = v.get("ai").ok_or_else(|| err("no ai".into()))?;
    let triple = |k: &str| {
        v.get(k).and_then(|x| x.as_array()).filter(|a| a.len() >= 2).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<f32>>())
    };
    let maker = num(r, "maker").map_err(err)? as usize;
    if maker >= 8 {
        return Err(err(format!("maker {maker} is not one of the eight (0 to 7)")));
    }
    let elem = r.get("elem").and_then(|e| e.as_u64());
    if elem.is_some_and(|e| e > 10) {
        return Err(err("elem must be 0 to 10".into()));
    }
    for k in ["shield", "heal", "jam"] {
        let inside = |x: &Value| x.as_f64().is_none_or(|n| (0.0..=MOST_IN_A_ROLE).contains(&n));
        if v.get(k).is_some_and(|x| !x.as_array().map_or_else(|| inside(x), |a| a.iter().all(inside))) {
            return Err(err(format!("\"{k}\" must be from 0 to {MOST_IN_A_ROLE}")));
        }
    }
    for k in ["mounts", "reflectors", "amplifiers"] {
        if num(r, k).map_err(err)? > 100.0 {
            return Err(err(format!("{k} must be at most 100")));
        }
    }
    Ok(Role {
        recipe: RecipeNums {
            maker,
            mounts: num(r, "mounts").map_err(err)? as u32,
            reflectors: num(r, "reflectors").map_err(err)? as u32,
            amplifiers: num(r, "amplifiers").map_err(err)? as u32,
            elem: elem.map(|e| e as u8),
        },
        ai: AiNums {
            preferred_range: num(a, "preferred_range").map_err(err)? as f32,
            strafe: num(a, "strafe").map_err(err)? as f32,
            aim_noise: num(a, "aim_noise").map_err(err)? as f32,
            burst_on: num(a, "burst_on").map_err(err)? as u32,
            burst_off: num(a, "burst_off").map_err(err)? as u32,
        },
        kit: v.get("kit").and_then(|k| k.as_str()).unwrap_or("").to_string(),
        shield: v.get("shield").and_then(|s| s.as_f64()).unwrap_or(0.0) as f32,
        heal: triple("heal").filter(|t| t.len() >= 3).map(|t| (t[0], t[1], t[2])),
        jam: triple("jam").map(|t| (t[0], t[1])),
        cloak_from_wave: v.get("cloak_from_wave").and_then(|c| c.as_u64()).unwrap_or(0) as u32,
        smoke_from_wave: v.get("smoke_from_wave").and_then(|c| c.as_u64()).unwrap_or(0) as u32,
        unlock_wave: v.get("unlock_wave").and_then(|c| c.as_u64()).unwrap_or(0) as u32,
        name,
    })
}

pub(crate) fn parse_roles(v: &Value) -> Result<Vec<Role>, String> {
    let list = v.get("roles").and_then(|r| r.as_array()).ok_or("the table has no \"roles\" list")?;
    let roles: Vec<Role> = list.iter().map(parse_role).collect::<Result<_, _>>()?;
    if roles.len() < 5 {
        return Err("the first five roles (the authored designs) must be there".into());
    }
    Ok(roles)
}

/// Every enemy role, in order (the first five are the authored designs).
pub fn roles() -> &'static [Role] {
    static R: OnceLock<Vec<Role>> = OnceLock::new();
    R.get_or_init(|| {
        let v = load("enemy_roles", EMBEDDED_ROLES, |v| parse_roles(v).map(|_| ()));
        parse_roles(&v).expect("the table parsed once")
    })
}

/// A role by name.
pub fn role(name: &str) -> Option<&'static Role> {
    roles().iter().find(|r| r.name == name)
}

/// Check a role table's text (the tool and `modcheck` use this).
pub fn check_roles(text: &str) -> Result<usize, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_roles(&v).map(|r| r.len())
}

const EMBEDDED_WAVES: &str = include_str!("../../../config/tables/waves.json");

fn points(v: Option<&Value>, what: &str) -> Result<Vec<(u32, f32)>, String> {
    let a = v.and_then(|x| x.as_array()).ok_or_else(|| format!("no \"{what}\" list"))?;
    if a.is_empty() {
        return Err(format!("\"{what}\" needs at least one breakpoint"));
    }
    let mut out: Vec<(u32, f32)> = Vec::new();
    for p in a {
        let pair = p.as_array().filter(|p| p.len() == 2).ok_or_else(|| format!("{what}: each breakpoint is [wave, count]"))?;
        let (w, c) = (
            pair[0].as_u64().ok_or_else(|| format!("{what}: wave must be a whole number"))? as u32,
            pair[1].as_f64().filter(|c| (0.0..=64.0).contains(c)).ok_or_else(|| format!("{what}: count must be 0 to 64"))? as f32,
        );
        if out.last().is_some_and(|l| w <= l.0) {
            return Err(format!("{what}: waves must rise (wave {w} comes after wave {})", out.last().map_or(0, |l| l.0)));
        }
        out.push((w, c));
    }
    Ok(out)
}

/// The wave size tables (`waves.json`) as the sim wants them.
pub fn waves() -> pixbots_sim::game::WaveTables {
    let v = load("waves", EMBEDDED_WAVES, |v| parse_waves(v).map(|_| ()));
    parse_waves(&v).expect("the table parsed once")
}

fn parse_waves(v: &Value) -> Result<pixbots_sim::game::WaveTables, String> {
    Ok(pixbots_sim::game::WaveTables { curve: points(v.get("curve"), "curve")?, floor: points(v.get("floor"), "floor")? })
}

/// Check a wave table's text.
pub fn check_waves(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_waves(&v).map(|_| ())
}

const EMBEDDED_WEAPONS: &str = include_str!("../../../config/tables/weapons.json");

/// Read a numbers table into its tuning struct with serde: a name left out keeps its built-in value (so a mod can change one number), a name
/// the struct does not have is an error that says it (no silent writes), keys starting with `_` are notes, and every number must be from zero to
/// `MOST_IN_A_TABLE`. Each table's own rules (shares at most 1, floors) are checked after.
fn numbers<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
    fn check(v: &Value, at: &str) -> Result<(), String> {
        match v {
            Value::Number(n) => n
                .as_f64()
                .filter(|f| (0.0..=MOST_IN_A_TABLE).contains(f))
                .map(|_| ())
                .ok_or_else(|| format!("\"{at}\" must be a number from zero to a billion")),
            Value::Array(a) => a.iter().try_for_each(|x| check(x, at)),
            _ => Err(format!("\"{at}\" must be a number (or a list of numbers)")),
        }
    }
    let mut obj = v.as_object().cloned().ok_or("the table must be a JSON object of names and numbers")?;
    obj.retain(|k, _| !k.starts_with('_'));
    for (k, x) in &obj {
        check(x, k)?;
    }
    serde_json::from_value(Value::Object(obj.clone())).map_err(|e| {
        // serde does not say which field a wrong shape belongs to: find it by trying the fields one at a time
        let bad = obj.iter().find(|(k, x)| serde_json::from_value::<T>(serde_json::json!({ k.as_str(): x })).is_err()).map(|(k, _)| k.clone());
        match bad {
            Some(k) if !e.to_string().contains(&k) => format!("\"{k}\": {e}"),
            _ => e.to_string(),
        }
    })
}

fn parse_weapons(v: &Value) -> Result<pixbots_sim::Tuning, String> {
    // the charge meter is gone (2026-12-24): a mod's table that still sets it loads, and the numbers do nothing
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        for k in ["charge_seconds", "charge_hold_seconds", "charge_drain_seconds"] {
            o.remove(k);
        }
    }
    let mut t: pixbots_sim::Tuning = numbers(&v)?;
    t.vortex_pulse = t.vortex_pulse.max(0.02);
    if t.arc_falloff > 1.0 || t.weak_shot > 1.0 || t.player_shot > 1.0 || t.lightning_share > 1.0 {
        return Err("arc_falloff, weak_shot, player_shot and lightning_share are shares: at most 1".into());
    }
    if t.lightning_bolts > 24 || t.arc_jumps > 24 {
        return Err("lightning_bolts and arc_jumps must be at most 24".into()); // each one is a shot or a search, for every trigger pull
    }
    Ok(t)
}

/// The weapon numbers (`weapons.json`).
pub fn weapons() -> pixbots_sim::Tuning {
    let v = load("weapons", EMBEDDED_WEAPONS, |v| parse_weapons(v).map(|_| ()));
    parse_weapons(&v).expect("the table parsed once")
}

/// Check a weapon table's text.
pub fn check_weapons(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_weapons(&v).map(|_| ())
}

const EMBEDDED_SHOTS: &str = include_str!("../../../config/tables/shots.json");

fn parse_shots(v: &Value) -> Result<crate::shots::ShotTuning, String> {
    let t: crate::shots::ShotTuning = numbers(v)?;
    for (k, x, lo) in [
        ("damage_per_energy", t.damage_per_energy, 0.001),
        ("max_shot_damage", t.max_shot_damage, 1.0),
        ("nuke_damage", t.nuke_damage, 1.0),
        ("base_interval", t.base_interval, 0.016),
        ("reference_damage", t.reference_damage, 1.0),
        ("max_interval", t.max_interval, 0.016),
        ("banked_bonus", t.banked_bonus, 1.0),
        ("soft_anchor", t.soft_anchor, 1.0),
        ("heat_k", t.heat_k as f64, 0.01),
    ] {
        if x < lo {
            return Err(format!("\"{k}\" must be a number of at least {lo}"));
        }
    }
    if t.max_interval < t.base_interval {
        return Err("max_interval must not be under base_interval".into());
    }
    Ok(t)
}

/// The shot-making numbers (`shots.json`).
pub fn shots() -> crate::shots::ShotTuning {
    let v = load("shots", EMBEDDED_SHOTS, |v| parse_shots(v).map(|_| ()));
    parse_shots(&v).expect("the table parsed once")
}

/// Check a shot table's text.
pub fn check_shots(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_shots(&v).map(|_| ())
}

/// One named cutscene camera.
#[derive(Clone, Debug, PartialEq)]
pub struct CamShot {
    pub name: String,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
    pub push_in: bool,
}

const EMBEDDED_CAMERAS: &str = include_str!("../../../config/tables/cameras.json");

fn vec3(v: Option<&Value>, what: &str) -> Result<[f32; 3], String> {
    let a = v.and_then(|x| x.as_array()).filter(|a| a.len() == 3).ok_or_else(|| format!("{what} must be three numbers"))?;
    let mut o = [0.0f32; 3];
    for (i, x) in a.iter().enumerate() {
        o[i] = x.as_f64().filter(|f| f.is_finite() && f.abs() < 10000.0).ok_or_else(|| format!("{what} must be three numbers"))? as f32;
    }
    Ok(o)
}

fn parse_cameras(v: &Value) -> Result<Vec<CamShot>, String> {
    let list = v.get("shots").and_then(|s| s.as_array()).ok_or("no \"shots\" list")?;
    let mut out: Vec<CamShot> = Vec::new();
    for s in list {
        let name = s.get("name").and_then(|n| n.as_str()).filter(|n| !n.is_empty()).ok_or("a shot has no name")?.to_string();
        let err = |e: String| format!("shot {name}: {e}");
        let fov = s.get("fov").and_then(|f| f.as_f64()).filter(|f| (5.0..=120.0).contains(f)).ok_or_else(|| err("fov must be 5 to 120".into()))? as f32;
        if out.iter().any(|o| o.name == name) {
            return Err(err("it is in the table twice".into()));
        }
        out.push(CamShot {
            eye: vec3(s.get("eye"), "eye").map_err(err)?,
            target: vec3(s.get("target"), "target").map_err(|e| format!("shot {name}: {e}"))?,
            fov,
            push_in: s.get("push_in").and_then(|p| p.as_bool()).unwrap_or(true),
            name,
        });
    }
    if !out.iter().any(|s| s.name == "two") {
        return Err("the table needs the shot called two (the one any unknown name gets)".into());
    }
    Ok(out)
}

/// Every cutscene camera (`cameras.json`).
pub fn cameras() -> &'static [CamShot] {
    static C: OnceLock<Vec<CamShot>> = OnceLock::new();
    C.get_or_init(|| {
        let v = load("cameras", EMBEDDED_CAMERAS, |v| parse_cameras(v).map(|_| ()));
        parse_cameras(&v).expect("the table parsed once")
    })
}

/// A shot by name, or the shot called two.
pub fn camera(name: &str) -> &'static CamShot {
    cameras().iter().find(|c| c.name == name).or_else(|| cameras().iter().find(|c| c.name == "two")).expect("the table has two")
}

/// Check a camera table's text.
pub fn check_cameras(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_cameras(&v).map(|_| ())
}

const EMBEDDED_TILES: &str = include_str!("../../../config/tables/tiles.json");

fn parse_tiles(v: &Value) -> Result<crate::flow::FlowTuning, String> {
    let t: crate::flow::FlowTuning = numbers(v)?;
    if t.rarity_multiplier.iter().any(|m| *m <= 0.0) {
        return Err("rarity_multiplier must be above zero (a zero would silence every tile of that rarity)".into());
    }
    Ok(t)
}

/// The tile numbers (`tiles.json`).
pub fn tiles() -> crate::flow::FlowTuning {
    let v = load("tiles", EMBEDDED_TILES, |v| parse_tiles(v).map(|_| ()));
    parse_tiles(&v).expect("the table parsed once")
}

/// Check a tile table's text.
pub fn check_tiles(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_tiles(&v).map(|_| ())
}

const EMBEDDED_LOOT: &str = include_str!("../../../config/tables/loot.json");

fn parse_loot(v: &Value) -> Result<pixbots_sim::loot::LootTuning, String> {
    let t: pixbots_sim::loot::LootTuning = numbers(v)?;
    if [
        t.component_drop_chance,
        t.boss_tile_drop_chance,
        t.streak_drop_rate,
        t.mythic_max,
        t.boost_max,
        t.flood_factor,
        t.flood_min,
        t.splitter_drop_chance,
        t.splitter_max,
    ]
    .iter()
    .any(|c| *c > 1.0)
    {
        return Err("the chances, the flood numbers and the ceilings are shares: at most 1".into());
    }
    Ok(t)
}

/// The loot numbers (`loot.json`).
pub fn loot() -> pixbots_sim::loot::LootTuning {
    let v = load("loot", EMBEDDED_LOOT, |v| parse_loot(v).map(|_| ()));
    parse_loot(&v).expect("the table parsed once")
}

/// Check a loot table's text.
pub fn check_loot(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_loot(&v).map(|_| ())
}

const DEFAULT_CHAMPIONS: [(&str, [f32; 3]); 6] = [
    ("BRONZE CHAMPION", [0.74, 0.46, 0.22]),
    ("SILVER CHAMPION", [0.80, 0.83, 0.88]),
    ("SAPPHIRE CHAMPION", [0.16, 0.38, 0.92]),
    ("GOLD CHAMPION", [0.95, 0.78, 0.22]),
    ("PRISMATIC CHAMPION", [0.85, 0.55, 1.0]),
    ("GRAND CHAMPION", [0.90, 0.93, 0.97]),
];

/// The kit tier table (`kit_tiers.json`).
#[derive(Clone, Debug, PartialEq)]
pub struct KitTiers {
    pub tier_names: Vec<String>,
    pub champion_gold: [f32; 3],
    /// The six champion kits, one per league (Common to Mythic, then the Grand Championship): name and metal.
    pub champions: Vec<(String, [f32; 3])>,
    /// Per maker in bay order: (id, accent colour, arm element).
    pub makers: Vec<(String, [f32; 3], u8)>,
}

const EMBEDDED_KIT_TIERS: &str = include_str!("../../../config/tables/kit_tiers.json");

fn rgb(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let mut out = [0.0f32; 3];
    for (i, x) in a.iter().enumerate() {
        let f = x.as_f64().filter(|f| (0.0..=1.0).contains(f))?;
        out[i] = f as f32;
    }
    Some(out)
}

fn parse_kit_tiers(v: &Value) -> Result<KitTiers, String> {
    let names: Vec<String> =
        v.get("tier_names").and_then(|n| n.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if names.len() != 6 {
        return Err("tier_names needs six names (Common to Mythic, then champion)".into());
    }
    let champion_gold = rgb(v.get("champion_gold")).ok_or("champion_gold must be three numbers from 0 to 1")?;
    // the six champion kits (2026-11-26); a table from before them gets today's six
    let champions = match v.get("champion_kits") {
        None => DEFAULT_CHAMPIONS.iter().map(|(n, c)| (n.to_string(), *c)).collect(),
        Some(list) => {
            let list = list.as_array().ok_or("champion_kits must be a list")?;
            if list.len() != 6 {
                return Err("champion_kits needs six (Common to Mythic, then the Grand Championship)".into());
            }
            let mut out = Vec::new();
            for (i, c) in list.iter().enumerate() {
                let name = c.get("name").and_then(|x| x.as_str()).filter(|n| !n.trim().is_empty()).ok_or_else(|| format!("champion kit {}: no name", i + 1))?;
                let metal = rgb(c.get("metal")).ok_or_else(|| format!("{name}: metal must be three numbers from 0 to 1"))?;
                out.push((name.to_uppercase(), metal));
            }
            out
        }
    };
    let list = v.get("makers").and_then(|m| m.as_array()).ok_or("no \"makers\" list")?;
    if list.len() != 8 {
        return Err("makers needs all eight, in the shop's bay order".into());
    }
    let mut makers = Vec::new();
    for m in list {
        let id = m.get("id").and_then(|x| x.as_str()).ok_or("a maker has no id")?.to_string();
        let accent = rgb(m.get("accent")).ok_or_else(|| format!("{id}: accent must be three numbers from 0 to 1"))?;
        let el = m.get("arm_element").and_then(|x| x.as_u64()).filter(|e| *e <= 10).ok_or_else(|| format!("{id}: arm_element must be 0 to 10"))? as u8;
        makers.push((id, accent, el));
    }
    Ok(KitTiers { tier_names: names, champion_gold, champions, makers })
}

pub fn kit_tiers() -> &'static KitTiers {
    static T: OnceLock<KitTiers> = OnceLock::new();
    T.get_or_init(|| {
        let v = load("kit_tiers", EMBEDDED_KIT_TIERS, |v| parse_kit_tiers(v).map(|_| ()));
        parse_kit_tiers(&v).expect("the table parsed once")
    })
}

/// Check a kit tier table's text.
pub fn check_kit_tiers(text: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    parse_kit_tiers(&v).map(|_| ())
}

const EMBEDDED_STAGES: &str = include_str!("../../../config/tables/stages.json");

/// The rooms a table can stand in, as the game names them (`scenery::Room::parse`): skyline is the city, farm the open fields under a big
/// sky, crypt the stone hall of pillars.
pub const ROOMS: [&str; 8] = ["shop", "rails", "corner", "skyline", "farm", "crypt", "arena", "none"];
/// The table surfaces (`scenery::Theme::parse`).
pub const SURFACES: [&str; 8] = ["mat", "felt", "dungeon", "gothic", "scifi", "city", "dust", "field"];

/// How a table looks: its room in play and at a tournament, and its surface (names from `ROOMS` and `SURFACES`; None keeps the game's own).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableLook {
    pub room: Option<String>,
    pub tournament_room: Option<String>,
    pub surface: Option<String>,
    /// The table's own slogans for the wall boards while you play on it.
    pub ads: Option<Vec<String>>,
}

/// Which table is played when (`stages.json`): the wave plan the sim follows, each tournament sponsor's table, and how each table looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Stages {
    pub plan: pixbots_sim::recipes::TablePlan,
    /// (sponsor id or "grand", table).
    pub tournament: Vec<(String, pixbots_sim::recipes::Family)>,
    pub looks: Vec<(pixbots_sim::recipes::Family, TableLook)>,
    /// (sponsor id, slogans): at a tournament the boards show only its sponsor.
    pub sponsor_ads: Vec<(String, Vec<String>)>,
}

impl Stages {
    /// A tournament sponsor's slogans.
    pub fn sponsor_ads(&self, sponsor: &str) -> &[String] {
        self.sponsor_ads.iter().find(|(k, _)| k == sponsor).map_or(&[], |(_, v)| v.as_slice())
    }

    /// How `family` looks, if the table says.
    pub fn look(&self, family: pixbots_sim::recipes::Family) -> Option<&TableLook> {
        self.looks.iter().find(|(f, _)| *f == family).map(|(_, l)| l)
    }
}

impl Stages {
    /// The table a tournament is held on: the Grand Championship's, else its sponsor's, else the city board.
    pub fn tournament_table(&self, sponsor: &str, grand: bool) -> pixbots_sim::recipes::Family {
        let key = if grand { "grand" } else { sponsor };
        self.tournament.iter().find(|(k, _)| k == key).map_or(pixbots_sim::recipes::Family::City, |(_, f)| *f)
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StagesFile {
    #[serde(rename = "_comment", default)]
    _comment: Option<String>,
    change_every: u32,
    acts: Vec<ActTables>,
    #[serde(default)]
    tournament_tables: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    looks: std::collections::BTreeMap<String, TableLook>,
    #[serde(default)]
    sponsor_ads: std::collections::BTreeMap<String, Vec<String>>,
}

/// Whether the wall boards can draw a line (their font: A-Z, 0-9, space and . , ! - : ').
pub fn board_text_ok(line: &str) -> Result<(), String> {
    match line.chars().find(|c| !(c.is_ascii_uppercase() || c.is_ascii_digit() || " .,!-:'".contains(*c))) {
        Some(c) => Err(format!("\"{line}\": the boards cannot draw '{c}' (A-Z, 0-9, space and . , ! - : ' only)")),
        None => Ok(()),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ActTables {
    from_wave: u32,
    tables: Vec<String>,
}

fn family(name: &str) -> Result<pixbots_sim::recipes::Family, String> {
    pixbots_sim::recipes::Family::parse(name).ok_or_else(|| format!("\"{name}\" is not a table (mat, farmland, industrial, gothic, desert, wetland, forest, cavern, hyper, city, fort, canyon, wizard, megacity, crash, aftermath)"))
}

/// Parse a stages table; an unknown key, an unknown table name or an act with no tables is an error naming it.
pub fn parse_stages(text: &str) -> Result<Stages, String> {
    let f: StagesFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if f.change_every == 0 {
        return Err("change_every must be at least 1".into());
    }
    let mut acts = Vec::new();
    for a in f.acts {
        if a.tables.is_empty() {
            return Err(format!("the act from wave {} has no tables", a.from_wave));
        }
        acts.push((a.from_wave, a.tables.iter().map(|t| family(t)).collect::<Result<Vec<_>, _>>()?));
    }
    acts.sort_by_key(|a| a.0);
    let tournament = f.tournament_tables.iter().map(|(k, v)| family(v).map(|t| (k.clone(), t))).collect::<Result<Vec<_>, _>>()?;
    let mut looks = Vec::new();
    for (k, l) in f.looks {
        let fam = family(&k)?;
        for (what, v, names) in [("room", &l.room, &ROOMS[..]), ("tournament_room", &l.tournament_room, &ROOMS[..]), ("surface", &l.surface, &SURFACES[..])] {
            if let Some(v) = v {
                if !names.contains(&v.as_str()) {
                    return Err(format!("{k}: {what} \"{v}\" is not one of {}", names.join(", ")));
                }
            }
        }
        for a in l.ads.iter().flatten() {
            board_text_ok(a).map_err(|e| format!("{k} ads: {e}"))?;
        }
        looks.push((fam, l));
    }
    let mut sponsor_ads = Vec::new();
    for (k, v) in f.sponsor_ads {
        for a in &v {
            board_text_ok(a).map_err(|e| format!("{k} sponsor ads: {e}"))?;
        }
        sponsor_ads.push((k, v));
    }
    Ok(Stages { plan: pixbots_sim::recipes::TablePlan { change_every: f.change_every, acts }, tournament, looks, sponsor_ads })
}

/// The stages in force (read once, through the mod overlay; the built-in table if the file does not parse).
pub fn stages() -> &'static Stages {
    static S: OnceLock<Stages> = OnceLock::new();
    S.get_or_init(|| {
        let v = load("stages", EMBEDDED_STAGES, |v| parse_stages(&v.to_string()).map(|_| ()));
        parse_stages(&v.to_string()).expect("the table parsed once")
    })
}

/// Check a stages table's text.
pub fn check_stages(text: &str) -> Result<(), String> {
    parse_stages(text).map(|_| ())
}

/// One number for every gameplay table in force (weapons, shots, tiles, loot, waves, stages) and the same for the built-in ones. Two games that
/// will play together must show the same number (the sim's hash would part ways as soon as a different table changed an outcome); the game
/// prints both at start-up. Kept small on purpose: the tables stay read-once globals (`docs/archive/CODE_REVIEW_2026-11-25.md` B1).
pub fn fingerprint() -> (u64, u64) {
    fn fnv(t: &str) -> u64 {
        t.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
    }
    let now = format!("{:?}{:?}{:?}{:?}{:?}{:?}", weapons(), shots(), tiles(), loot(), Some(waves()), Some(stages().clone()));
    let built = format!(
        "{:?}{:?}{:?}{:?}{:?}{:?}",
        parse_weapons(&serde_json::from_str(EMBEDDED_WEAPONS).unwrap_or_default()).unwrap_or_default(),
        parse_shots(&serde_json::from_str(EMBEDDED_SHOTS).unwrap_or_default()).unwrap_or_default(),
        parse_tiles(&serde_json::from_str(EMBEDDED_TILES).unwrap_or_default()).unwrap_or_default(),
        parse_loot(&serde_json::from_str(EMBEDDED_LOOT).unwrap_or_default()).unwrap_or_default(),
        parse_waves(&serde_json::from_str(EMBEDDED_WAVES).unwrap_or_default()).ok(),
        parse_stages(EMBEDDED_STAGES).ok(),
    );
    (fnv(&now), fnv(&built))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stages_table_is_the_standard_plan_and_names_a_specialist_table_for_every_sponsor() {
        use pixbots_sim::recipes::{Family, TablePlan};
        let s = parse_stages(EMBEDDED_STAGES).unwrap();
        assert_eq!(s.plan, TablePlan::standard(), "the file and the built-in plan agree");
        for sponsor in ["farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"] {
            assert!(s.tournament.iter().any(|(k, _)| k == sponsor), "{sponsor} has a tournament table");
        }
        assert_eq!(s.tournament_table("anyone", true), Family::Megacity);
        assert!(parse_stages(r#"{"change_every": 5, "acts": [{"from_wave": 1, "tables": ["moon"]}]}"#).unwrap_err().contains("moon"));
        assert!(parse_stages(r#"{"change_every": 5, "acts": [], "colour": 1}"#).is_err(), "an unknown key is an error, not ignored");
        assert!(parse_stages(r#"{"change_every": 0, "acts": []}"#).is_err());
        assert_eq!(s.look(Family::City).and_then(|l| l.tournament_room.as_deref()), Some("skyline"), "the city's tournaments are in the skyline room");
        assert_eq!(s.looks.len(), Family::ALL.len(), "every table has a look");
        assert!(parse_stages(r#"{"change_every": 5, "acts": [], "looks": {"city": {"room": "moon"}}}"#).unwrap_err().contains("moon"));
        assert!(
            parse_stages(r#"{"change_every": 5, "acts": [], "looks": {"city": {"ads": ["WHAT?"]}}}"#).unwrap_err().contains("'?'"),
            "the board font is checked"
        );
        assert!(s.look(Family::Farmland).and_then(|l| l.ads.as_ref()).is_some_and(|a| !a.is_empty()), "tables carry their own ads");
        for sponsor in ["farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"] {
            assert!(!s.sponsor_ads(sponsor).is_empty(), "{sponsor} has tournament slogans");
        }
    }

    #[test]
    fn the_embedded_role_table_parses_and_has_the_nine_roles_with_todays_numbers() {
        let r = roles();
        assert_eq!(
            r.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
            vec!["assassin", "gunner", "pyro", "ranger", "warden", "scout", "brute", "support", "jammer"]
        );
        assert_eq!(role("ranger").unwrap().ai.preferred_range, 230.0);
        assert_eq!(role("assassin").unwrap().cloak_from_wave, 8);
        assert_eq!(
            (role("scout").unwrap().unlock_wave, role("jammer").unwrap().unlock_wave, role("gunner").unwrap().unlock_wave),
            (12, 18, 0),
            "one new role every second wave from 12 (docs/ACT1.md)"
        );
        assert!(role("support").unwrap().heal.is_some() && role("jammer").unwrap().jam.is_some());
        assert_eq!(role("gunner").unwrap().recipe.elem, None);
        assert_eq!(role("pyro").unwrap().recipe.elem, Some(2));
        assert!(role("nobody").is_none());
    }

    #[test]
    fn a_bad_table_is_named() {
        assert!(check_roles("{}").unwrap_err().contains("roles"));
        assert!(check_roles(r#"{"roles":[{"name":"a"}]}"#).is_err());
        assert!(check_roles(EMBEDDED_ROLES).is_ok());
        let mut v: Value = serde_json::from_str(EMBEDDED_ROLES).unwrap();
        v["roles"][0]["recipe"]["maker"] = Value::from(9);
        assert!(check_roles(&v.to_string()).unwrap_err().contains("maker 9"));
    }

    #[test]
    fn numbers_no_fight_can_use_are_refused_by_name() {
        let good: Value = serde_json::from_str(EMBEDDED_ROLES).unwrap();
        let role = |at: &str, x: Value| {
            let mut v = good.clone();
            *v.pointer_mut(&format!("/roles/0{at}")).unwrap() = x;
            check_roles(&v.to_string())
        };
        for (at, x) in [("/ai/aim_noise", 1.0e9), ("/ai/burst_on", 4294967295.0), ("/ai/preferred_range", 1.0e308), ("/ai/strafe", -1.0), ("/shield", 1.0e308)]
        {
            assert!(role(at, x.into()).unwrap_err().contains(at.rsplit('/').next().unwrap()), "{at} {x}");
        }
        assert!(role("/ai/aim_noise", 1.0.into()).is_ok(), "a very bad shot is allowed");
        for (check, name) in [
            (check_weapons as fn(&str) -> Result<(), String>, "arc_range"),
            (check_shots, "soft_anchor"),
            (check_tiles, "level_step"),
            (check_loot, "boost_base"),
        ] {
            assert!(check(&format!("{{\"{name}\": 1e308}}")).unwrap_err().contains(name), "{name}");
            assert!(check(&format!("{{\"{name}\": 1e6}}")).is_ok(), "{name}");
        }
    }

    #[test]
    fn the_kit_tier_table_has_todays_colours_and_elements_and_bad_ones_are_named() {
        let t = kit_tiers();
        assert_eq!(t.makers.len(), 8);
        assert_eq!(t.makers[2].0, "shadow");
        assert_eq!(t.makers[5].2, 1, "Prime's kitted arms are fire");
        assert_eq!(t.tier_names[5], "CHAMPION");
        assert_eq!(t.champions.len(), 6);
        assert_eq!(t.champions[2].0, "SAPPHIRE CHAMPION");
        assert!(check_kit_tiers(&EMBEDDED_KIT_TIERS.replace("[0.16, 0.38, 0.92]", "[2, 0, 0]")).unwrap_err().contains("SAPPHIRE"));
        assert!(check_kit_tiers("{}").is_err());
        assert!(check_kit_tiers(&EMBEDDED_KIT_TIERS.replace("0.45, 0.72, 0.35", "4, 0, 0")).unwrap_err().contains("farsight"));
        assert!(check_kit_tiers(&EMBEDDED_KIT_TIERS.replace("\"arm_element\": 8", "\"arm_element\": 99")).is_err());
    }

    #[test]
    fn the_wave_table_is_todays_curve_and_bad_ones_are_named() {
        let t = waves();
        for w in 0..300 {
            assert_eq!(pixbots_sim::game::eval_breakpoints(&t.curve, w).round() as usize, pixbots_sim::game::curve_enemies_builtin(w), "wave {w}");
            assert_eq!(pixbots_sim::game::eval_breakpoints(&t.floor, w).round() as usize, pixbots_sim::game::curve_floor_builtin(w), "floor {w}");
        }
        assert!(check_waves("{}").unwrap_err().contains("curve"));
        assert!(check_waves(r#"{"curve":[[5,1],[3,2]],"floor":[[1,1]]}"#).unwrap_err().contains("rise"));
        assert!(check_waves(r#"{"curve":[[1,500]],"floor":[[1,1]]}"#).unwrap_err().contains("0 to 64"));
    }

    #[test]
    fn with_no_mods_the_fingerprint_is_the_built_in_one() {
        let (now, built) = fingerprint();
        assert_eq!(now, built);
    }

    #[test]
    fn the_weapon_table_is_the_built_in_numbers_and_bad_ones_are_named() {
        assert_eq!(parse_weapons(&serde_json::from_str(EMBEDDED_WEAPONS).unwrap()).unwrap(), pixbots_sim::Tuning::default(), "today's values are the defaults");
        let mut v: Value = serde_json::from_str(EMBEDDED_WEAPONS).unwrap();
        v["weak_shot"] = Value::from(3.0);
        assert!(check_weapons(&v.to_string()).unwrap_err().contains("at most 1"));
        v["weak_shot"] = Value::from(0.5);
        // a name left out keeps the built-in number, so a mod can change just one
        v.as_object_mut().unwrap().remove("seek_range");
        assert_eq!(parse_weapons(&v).unwrap().seek_range, pixbots_sim::Tuning::default().seek_range);
        assert_eq!(parse_weapons(&serde_json::json!({"seek_loft": 120.0})).unwrap().seek_loft, 120.0, "a one-number mod");
        // a misspelt name is an error that says it, never a silent write into another number (the old parser's catch-all)
        v["seek_rnage"] = Value::from(10.0);
        assert!(check_weapons(&v.to_string()).unwrap_err().contains("seek_rnage"));
    }

    #[test]
    fn the_shot_table_is_the_built_in_numbers_and_bad_ones_are_named() {
        assert_eq!(parse_shots(&serde_json::from_str(EMBEDDED_SHOTS).unwrap()).unwrap(), crate::shots::ShotTuning::default());
        let mut v: Value = serde_json::from_str(EMBEDDED_SHOTS).unwrap();
        v["max_interval"] = Value::from(0.05);
        assert!(check_shots(&v.to_string()).unwrap_err().contains("max_interval"));
        v["damage_per_energy"] = Value::from(-1.0);
        assert!(check_shots(&v.to_string()).unwrap_err().contains("damage_per_energy"));
    }

    #[test]
    fn the_camera_table_has_todays_shots_and_an_unknown_name_gets_two() {
        assert_eq!(cameras().len(), 5);
        assert_eq!(camera("window").fov, 34.0);
        assert!(!camera("window").push_in && camera("wide").push_in);
        assert_eq!(camera("nonsense").name, "two");
        assert!(check_cameras(r#"{"shots":[{"name":"a","eye":[0,0,0],"target":[0,0,1],"fov":40}]}"#).unwrap_err().contains("two"));
        assert!(check_cameras(&EMBEDDED_CAMERAS.replace("\"fov\": 44", "\"fov\": 400")).unwrap_err().contains("fov"));
    }

    #[test]
    fn the_tile_table_is_the_built_in_numbers_and_bad_ones_are_named() {
        assert_eq!(parse_tiles(&serde_json::from_str(EMBEDDED_TILES).unwrap()).unwrap(), crate::flow::FlowTuning::default());
        let mut v: Value = serde_json::from_str(EMBEDDED_TILES).unwrap();
        v["rarity_multiplier"] = serde_json::json!([1, 1, 0, 1, 1]);
        assert!(check_tiles(&v.to_string()).unwrap_err().contains("above zero"));
        v["core_power"] = serde_json::json!([1, 2]);
        assert!(check_tiles(&v.to_string()).unwrap_err().contains("core_power"));
    }

    #[test]
    fn the_loot_table_is_the_built_in_numbers_and_bad_ones_are_named() {
        assert_eq!(parse_loot(&serde_json::from_str(EMBEDDED_LOOT).unwrap()).unwrap(), pixbots_sim::loot::LootTuning::default());
        let mut v: Value = serde_json::from_str(EMBEDDED_LOOT).unwrap();
        v["component_drop_chance"] = Value::from(2.0);
        assert!(check_loot(&v.to_string()).unwrap_err().contains("at most 1"));
        v["component_drop_chance"] = Value::from(0.5);
        v.as_object_mut().unwrap().remove("flood_min");
        assert_eq!(parse_loot(&v).unwrap().flood_min, pixbots_sim::loot::LootTuning::default().flood_min, "left out: the built-in number");
        v["pity_threshold"] = Value::from(-2);
        assert!(check_loot(&v.to_string()).unwrap_err().contains("pity_threshold"));
    }
}
