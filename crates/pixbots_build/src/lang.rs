//! Translation (`config/lang/<code>.json`): a table from the game's English text to another language's, applied where text is drawn, so a language
//! (or a mod's) needs no change to the game. Plain data: a name and a list of string pairs, nothing that runs.
//!
//! Numbers are written `#` in a key (`"WAVE #/#": "WELLE #/#"`) and put back in the order they came. Keys match without regard to case. Text with
//! no entry is drawn in English.

use serde_json::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, RwLock};

pub const MAX_BYTES: usize = 512 * 1024;
/// The longest string a table may hold, in characters.
pub const MAX_CHARS: usize = 300;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub name: String,
    pub strings: BTreeMap<String, String>,
}

pub fn parse(text: &str) -> Result<Table, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("larger than {MAX_BYTES} bytes"));
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top = v.as_object().ok_or("not a JSON object")?;
    if top.keys().any(|k| k != "name" && k != "strings") {
        return Err("only \"name\" and \"strings\" are allowed".into());
    }
    let good = |s: &str| s.chars().count() <= MAX_CHARS && !s.chars().any(|c| c.is_control());
    let name = top.get("name").and_then(Value::as_str).filter(|n| !n.is_empty() && good(n)).ok_or("a language needs a \"name\"")?.to_string();
    let mut strings = BTreeMap::new();
    for (k, v) in top.get("strings").and_then(Value::as_object).ok_or("\"strings\" must be an object")? {
        let v =
            v.as_str().filter(|v| good(v) && good(k)).ok_or_else(|| format!("{:?}: must be a short line of text", k.chars().take(40).collect::<String>()))?;
        strings.insert(k.to_uppercase(), v.to_string());
    }
    Ok(Table { name, strings })
}

pub fn write(t: &Table) -> String {
    let v = serde_json::json!({ "name": t.name, "strings": t.strings });
    format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default())
}

/// The number of `#` in a string.
pub fn slots(s: &str) -> usize {
    s.matches('#').count()
}

/// A string with every run of digits (a decimal point between digits counts) replaced by `#`, and the runs.
pub fn pattern(s: &str) -> (String, Vec<&str>) {
    let b = s.as_bytes();
    let (mut out, mut nums, mut i, mut from) = (String::new(), Vec::new(), 0, 0);
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_digit() || (b[j] == b'.' && j + 1 < b.len() && b[j + 1].is_ascii_digit())) {
                j += 1;
            }
            out.push_str(&s[from..i]);
            out.push('#');
            nums.push(&s[i..j]);
            (i, from) = (j, j);
        } else {
            i += 1;
        }
    }
    out.push_str(&s[from..]);
    (out, nums)
}

impl Table {
    /// The translation of `s`, if the table has one.
    pub fn find(&self, s: &str) -> Option<String> {
        let up = s.to_uppercase();
        if let Some(t) = self.strings.get(&up).filter(|t| !t.is_empty()) {
            return Some(t.clone());
        }
        let (key, nums) = pattern(&up);
        if nums.is_empty() {
            return None;
        }
        let t = self.strings.get(&key).filter(|t| !t.is_empty())?;
        let mut nums = nums.into_iter();
        Some(t.chars().map(|c| if c == '#' { nums.next().unwrap_or("").to_string() } else { c.to_string() }).collect())
    }
}

struct Active {
    code: String,
    table: Option<Table>,
}

fn active() -> &'static RwLock<Active> {
    static A: OnceLock<RwLock<Active>> = OnceLock::new();
    A.get_or_init(|| RwLock::new(Active { code: "en".into(), table: None }))
}

/// Where untranslated text is noted, when asked (`--lang-collect`), and what has been noted.
fn collector() -> &'static Mutex<Option<(PathBuf, BTreeSet<String>)>> {
    static C: OnceLock<Mutex<Option<(PathBuf, BTreeSet<String>)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

pub fn collect_into(file: PathBuf) {
    *collector().lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((file, BTreeSet::new()));
}

/// A code is a short plain name (`de`, `pt_br`): never a path.
pub fn good_code(code: &str) -> bool {
    (2..=12).contains(&code.len()) && code.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

/// The languages there are: (code, name), English first.
pub fn available() -> Vec<(String, String)> {
    let mut out = vec![("en".to_string(), "English".to_string())];
    for p in crate::modfs::list("config/lang").into_iter().filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let code = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if code == "template" || code == "en" || !good_code(&code) {
            continue;
        }
        if let Some(t) = std::fs::read_to_string(&p).ok().and_then(|t| parse(&t).ok()) {
            out.push((code, t.name));
        }
    }
    out
}

/// Switch to `code` ("en": the game's own text).
pub fn set(code: &str) -> Result<(), String> {
    let table = if code == "en" {
        None
    } else if good_code(code) {
        let text = crate::modfs::read_to_string(&format!("config/lang/{code}.json")).map_err(|e| e.to_string())?;
        Some(parse(&text)?)
    } else {
        return Err("not a language code".into());
    };
    *active().write().unwrap_or_else(std::sync::PoisonError::into_inner) = Active { code: code.to_string(), table };
    Ok(())
}

/// The language in use.
pub fn current() -> String {
    active().read().unwrap_or_else(std::sync::PoisonError::into_inner).code.clone()
}

/// The text to draw for `s`.
pub fn tr(s: &str) -> Cow<'_, str> {
    if !s.chars().any(|c| c.is_alphabetic()) {
        return Cow::Borrowed(s);
    }
    let found = active().read().unwrap_or_else(std::sync::PoisonError::into_inner).table.as_ref().and_then(|t| t.find(s));
    if let Some(t) = found {
        return Cow::Owned(t);
    }
    if let Ok(mut c) = collector().try_lock() {
        if let Some((file, seen)) = c.as_mut() {
            let key = pattern(&s.to_uppercase()).0;
            if seen.len() < 5000 && seen.insert(key.clone()) {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
                    let _ = writeln!(f, "{key}");
                }
            }
        }
    }
    Cow::Borrowed(s)
}

/// A mark over a letter, as the game's stroke font draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accent {
    Acute,
    Grave,
    Circumflex,
    Umlaut,
    Tilde,
    Ring,
    Cedilla,
}

/// An accented Latin letter as its plain letter and mark.
pub fn decompose(c: char) -> Option<(char, Accent)> {
    use Accent::*;
    const SETS: [(Accent, &str, &str); 7] = [
        (Acute, "ÁÉÍÓÚÝĆŃŚŹ", "AEIOUYCNSZ"),
        (Grave, "ÀÈÌÒÙ", "AEIOU"),
        (Circumflex, "ÂÊÎÔÛ", "AEIOU"),
        (Umlaut, "ÄËÏÖÜŸ", "AEIOUY"),
        (Tilde, "ÃÑÕ", "ANO"),
        (Ring, "ÅŮ", "AU"),
        (Cedilla, "ÇŞ", "CS"),
    ];
    let up = c.to_uppercase().next().unwrap_or(c);
    SETS.iter().find_map(|(a, from, to)| {
        from.chars().position(|x| x == up).and_then(|i| to.chars().nth(i)).map(|p| (if c.is_lowercase() { p.to_ascii_lowercase() } else { p }, *a))
    })
}

/// Whether the game can draw this character. Its own stroke font has Latin; GNU Unifont has the rest of the basic plane, which is enough for
/// scripts that are set letter by letter. Scripts that join and reorder their letters in more involved ways (Indic, Myanmar, Khmer, Tibetan,
/// Mongolian, Syriac and the like) would come out wrong, so they are reported as not drawable.
pub fn drawable(c: char) -> bool {
    let n = c as u32;
    let shaped = (0x0700..0x08A0).contains(&n) || (0x0900..0x0E00).contains(&n) || (0x0F00..0x10A0).contains(&n) || (0x1780..0x18B0).contains(&n);
    !c.is_control() && n < 0x10000 && !shaped && !(0xD800..0xF900).contains(&n)
}

/// A mark drawn over (or under) the letter before it, taking no room of its own.
pub fn zero_width(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2 | 0x05C4..=0x05C5 | 0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06EA..=0x06ED | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x0EB1 | 0x0EB4..=0x0EBC | 0x0EC8..=0x0ECE | 0x200B..=0x200F | 0x3099..=0x309A)
}

/// A character of a script written without spaces between words: a line may break on either side of it.
pub fn breaks_anywhere(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF60)
}

/// The Arabic letters' joined forms: (letter, where its forms start among the presentation forms, how many: 1 alone, 2 joins the letter
/// before only, 4 joins both sides).
const ARABIC: [(u32, u32, u8); 41] = [
    (0x621, 0xFE80, 1),
    (0x622, 0xFE81, 2),
    (0x623, 0xFE83, 2),
    (0x624, 0xFE85, 2),
    (0x625, 0xFE87, 2),
    (0x626, 0xFE89, 4),
    (0x627, 0xFE8D, 2),
    (0x628, 0xFE8F, 4),
    (0x629, 0xFE93, 2),
    (0x62A, 0xFE95, 4),
    (0x62B, 0xFE99, 4),
    (0x62C, 0xFE9D, 4),
    (0x62D, 0xFEA1, 4),
    (0x62E, 0xFEA5, 4),
    (0x62F, 0xFEA9, 2),
    (0x630, 0xFEAB, 2),
    (0x631, 0xFEAD, 2),
    (0x632, 0xFEAF, 2),
    (0x633, 0xFEB1, 4),
    (0x634, 0xFEB5, 4),
    (0x635, 0xFEB9, 4),
    (0x636, 0xFEBD, 4),
    (0x637, 0xFEC1, 4),
    (0x638, 0xFEC5, 4),
    (0x639, 0xFEC9, 4),
    (0x63A, 0xFECD, 4),
    (0x641, 0xFED1, 4),
    (0x642, 0xFED5, 4),
    (0x643, 0xFED9, 4),
    (0x644, 0xFEDD, 4),
    (0x645, 0xFEE1, 4),
    (0x646, 0xFEE5, 4),
    (0x647, 0xFEE9, 4),
    (0x648, 0xFEED, 2),
    (0x649, 0xFEEF, 2),
    (0x64A, 0xFEF1, 4),
    // Persian and Urdu letters
    (0x67E, 0xFB56, 4),
    (0x686, 0xFB7A, 4),
    (0x698, 0xFB8A, 2),
    (0x6A9, 0xFB8E, 4),
    (0x6AF, 0xFB92, 4),
];

/// Arabic letters as the shapes they take beside each other (lam and alef become one).
fn shape(s: &[char]) -> Vec<char> {
    let form = |c: char| ARABIC.iter().find(|a| a.0 == c as u32).copied();
    let neighbour = |mut i: usize, step: isize| loop {
        let k = i.checked_add_signed(step).filter(|k| *k < s.len())?;
        if !zero_width(s[k]) {
            return form(s[k]);
        }
        i = k;
    };
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let Some((_, base, n)) = form(c) else {
            out.push(c);
            i += 1;
            continue;
        };
        let before = n >= 2 && neighbour(i, -1).is_some_and(|p| p.2 == 4);
        // lam followed by an alef is a single shape
        if c == '\u{644}' {
            let lam_alef =
                s.get(i + 1).and_then(|a| [('\u{622}', 0xFEF5), ('\u{623}', 0xFEF7), ('\u{625}', 0xFEF9), ('\u{627}', 0xFEFB)].iter().find(|x| x.0 == *a));
            if let Some((_, f)) = lam_alef {
                out.extend(char::from_u32(f + u32::from(before)));
                i += 2;
                continue;
            }
        }
        let after = n == 4 && neighbour(i, 1).is_some_and(|p| p.2 >= 2);
        // order among the forms: alone, joined before, joined after, joined both
        let k = match (before, after) {
            (false, false) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        };
        out.extend(char::from_u32(base + k));
        i += 1;
    }
    out
}

fn right_to_left(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x06FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

/// A line in the order it is drawn, left to right. Lines with Hebrew or Arabic are shaped and turned round, with numbers and Latin words
/// left reading their own way. (A short form of the Unicode rules, for the game's one-line strings.)
pub fn visual(s: &str) -> Cow<'_, str> {
    if !s.chars().any(right_to_left) {
        return Cow::Borrowed(s);
    }
    let logical: Vec<char> = s.chars().collect();
    let mut line = shape(&logical);
    let first_strong = line.iter().find(|c| c.is_alphabetic()).is_some_and(|c| right_to_left(*c));
    let ltr = |c: char| (c.is_alphanumeric() && !right_to_left(c)) || matches!(c, '\u{660}'..='\u{669}' | '\u{6F0}'..='\u{6F9}' | '#');
    let mirror = |c: char| match c {
        '(' => ')',
        ')' => '(',
        '<' => '>',
        '>' => '<',
        '[' => ']',
        ']' => '[',
        c => c,
    };
    if first_strong {
        line.reverse();
        line.iter_mut().for_each(|c| *c = mirror(*c));
    }
    // turn back every run that reads left to right (in a right-to-left line), or turn every right-to-left run (in a Latin one)
    let wanted = |c: char| if first_strong { ltr(c) } else { right_to_left(c) };
    let other = |c: char| if first_strong { right_to_left(c) } else { ltr(c) };
    let mut i = 0;
    while i < line.len() {
        if !wanted(line[i]) {
            i += 1;
            continue;
        }
        let mut end = i;
        let mut j = i + 1;
        while j < line.len() && !other(line[j]) {
            if wanted(line[j]) {
                end = j;
            }
            j += 1;
        }
        line[i..=end].reverse();
        i = end + 1;
    }
    Cow::Owned(line.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_translates_whole_lines_and_lines_with_numbers_and_refuses_anything_else() {
        let t = parse(r##"{"name":"Deutsch","strings":{"New Game":"NEUES SPIEL","WAVE #/#":"WELLE # VON #"}}"##).unwrap();
        assert_eq!(t.find("NEW GAME").as_deref(), Some("NEUES SPIEL"));
        assert_eq!(t.find("Wave 3/10").as_deref(), Some("WELLE 3 VON 10"));
        assert_eq!(t.find("QUIT"), None);
        assert_eq!(parse(&write(&t)).unwrap(), t);
        assert!(parse(r#"{"name":"x","strings":{},"run":"sh"}"#).is_err());
        assert!(parse(r#"{"name":"x","strings":{"A":1}}"#).is_err());
        assert!(!good_code("../x") && !good_code("a/b") && good_code("pt_br"));
        assert_eq!(pattern("2.5 S, 10").0, "# S, #");
        assert_eq!(decompose('ü'), Some(('u', Accent::Umlaut)));
        assert!(drawable('É') && drawable('ß') && drawable('漢') && drawable('Ж') && !drawable('क'));
    }

    #[test]
    fn right_to_left_lines_are_shaped_and_turned_and_others_are_left_alone() {
        assert_eq!(visual("WAVE 12"), "WAVE 12");
        // Hebrew: reversed, with the number still reading 12
        assert_eq!(visual("גל 12"), "12 לג");
        // Arabic: beh alone is one shape; two of them join; lam and alef are one
        assert_eq!(visual("\u{628}"), "\u{FE8F}");
        assert_eq!(visual("\u{628}\u{628}"), "\u{FE90}\u{FE91}");
        assert_eq!(visual("\u{644}\u{627}"), "\u{FEFB}");
        // a Latin line keeps its order round a Hebrew word
        assert_eq!(visual("HI גל"), "HI לג");
    }
}
