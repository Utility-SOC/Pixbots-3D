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
}

const EMBEDDED_ROLES: &str = include_str!("../../../config/tables/enemy_roles.json");

fn num(v: &Value, k: &str) -> Result<f64, String> {
    v.get(k).and_then(|x| x.as_f64()).ok_or_else(|| format!("missing number \"{k}\""))
}

fn parse_role(v: &Value) -> Result<Role, String> {
    let name = v.get("name").and_then(|n| n.as_str()).ok_or("a role has no name")?.to_string();
    let err = |e: String| format!("role {name}: {e}");
    let r = v.get("recipe").ok_or_else(|| err("no recipe".into()))?;
    let a = v.get("ai").ok_or_else(|| err("no ai".into()))?;
    let triple = |k: &str| v.get(k).and_then(|x| x.as_array()).filter(|a| a.len() >= 2).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<f32>>());
    let maker = num(r, "maker").map_err(err)? as usize;
    if maker >= 8 {
        return Err(err(format!("maker {maker} is not one of the eight (0 to 7)")));
    }
    Ok(Role {
        recipe: RecipeNums { maker, mounts: num(r, "mounts").map_err(err)? as u32, reflectors: num(r, "reflectors").map_err(err)? as u32, amplifiers: num(r, "amplifiers").map_err(err)? as u32, elem: r.get("elem").and_then(|e| e.as_u64()).map(|e| e as u8) },
        ai: AiNums { preferred_range: num(a, "preferred_range").map_err(err)? as f32, strafe: num(a, "strafe").map_err(err)? as f32, aim_noise: num(a, "aim_noise").map_err(err)? as f32, burst_on: num(a, "burst_on").map_err(err)? as u32, burst_off: num(a, "burst_off").map_err(err)? as u32 },
        kit: v.get("kit").and_then(|k| k.as_str()).unwrap_or("").to_string(),
        shield: v.get("shield").and_then(|s| s.as_f64()).unwrap_or(0.0) as f32,
        heal: triple("heal").filter(|t| t.len() >= 3).map(|t| (t[0], t[1], t[2])),
        jam: triple("jam").map(|t| (t[0], t[1])),
        cloak_from_wave: v.get("cloak_from_wave").and_then(|c| c.as_u64()).unwrap_or(0) as u32,
        name,
    })
}

fn parse_roles(v: &Value) -> Result<Vec<Role>, String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_role_table_parses_and_has_the_nine_roles_with_todays_numbers() {
        let r = roles();
        assert_eq!(r.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["assassin", "gunner", "pyro", "ranger", "warden", "scout", "brute", "support", "jammer"]);
        assert_eq!(role("ranger").unwrap().ai.preferred_range, 230.0);
        assert_eq!(role("assassin").unwrap().cloak_from_wave, 8);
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
        let bad_maker = EMBEDDED_ROLES.replace("\"maker\": 3, \"mounts\": 3", "\"maker\": 9, \"mounts\": 3");
        assert!(check_roles(&bad_maker).unwrap_err().contains("maker 9"));
    }
}
