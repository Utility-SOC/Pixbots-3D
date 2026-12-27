//! Share codes: a whole build as one line of text (`PXB1-...`) that can be pasted into a chat and loaded back.
//!
//! The code is the saved loadout JSON, minified, packed with a small LZ77 coder and written in URL-safe base64 with a CRC-32 on the packed bytes.
//! Loading never trusts the code: the checksum must match, the unpacked size is capped, the text must parse as a build, and the caller gets a
//! `Shared` whose `flow` is the **re-simulated** energy (a code carries no claimed numbers, so none can be faked).

use crate::flow::{simulate_build, BuildFlow, OutputKind};
use crate::model::{Build, Part};

pub const PREFIX: &str = "PXB1-";
/// A single part (one head, one limb) as its own code, so parts can be mixed between bots.
pub const PART_PREFIX: &str = "PXP1-";
/// A build bigger than this unpacked is refused (a code is never a way to make the game allocate without limit).
const MAX_UNPACKED: usize = 4 * 1024 * 1024;

/// What a code decoded to, with its energy worked out here and now.
#[derive(Debug)]
pub struct Shared {
    pub build: Build,
    pub flow: BuildFlow,
}

impl Shared {
    /// Energy that reaches weapons: the one number that tells builds apart at a glance.
    pub fn weapon_energy(&self) -> f64 {
        self.flow.delivered(OutputKind::Weapon)
    }
}

/// The share code of a build.
pub fn encode(b: &Build) -> String {
    pack_with(PREFIX, b)
}

fn pack_with(prefix: &str, b: &Build) -> String {
    let json = crate::save::to_json(b);
    let min = serde_json::from_str::<serde_json::Value>(&json).map(|v| v.to_string()).unwrap_or(json);
    let packed = lz_pack(min.as_bytes());
    let mut bytes = packed.clone();
    bytes.extend_from_slice(&crc32(&packed).to_be_bytes());
    format!("{prefix}{}", b64(&bytes))
}

/// The share code of one part. The part is wrapped in a one-part build so the file format stays the single source of truth.
pub fn encode_part(p: &Part) -> String {
    pack_with(PART_PREFIX, &Build { name: p.name.clone(), parts: vec![p.clone()] })
}

/// Read a part code. Energy is not claimed: nothing in the code is trusted beyond the build format's own checks.
pub fn decode_part(code: &str) -> Result<Part, String> {
    let b = decode_with(PART_PREFIX, code)?;
    let mut parts = b.parts;
    if parts.len() != 1 {
        return Err("a part code holds exactly one part".into());
    }
    Ok(parts.remove(0))
}

/// Is `s` a part code?
pub fn looks_like_part_code(s: &str) -> bool {
    s.trim_start().starts_with(PART_PREFIX)
}

/// `build` with `part` taking the place of the part in the same slot (added if the slot is empty). Part and build stay valid by construction.
pub fn graft(build: &Build, part: &Part) -> Build {
    let mut b = build.clone();
    match b.parts.iter().position(|p| p.slot == part.slot) {
        Some(i) => b.parts[i] = part.clone(),
        None => b.parts.push(part.clone()),
    }
    b
}

/// Read a code (whitespace and line breaks inside it are ignored, so a wrapped paste still works).
pub fn decode(code: &str) -> Result<Shared, String> {
    let build = decode_with(PREFIX, code)?;
    let flow = simulate_build(&build);
    Ok(Shared { build, flow })
}

fn decode_with(prefix: &str, code: &str) -> Result<Build, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let body = code.strip_prefix(prefix).ok_or_else(|| format!("not the right kind of Pixbots code (it should start with {prefix})"))?;
    let bytes = unb64(body).ok_or("the code has characters that cannot be part of one")?;
    if bytes.len() < 5 {
        return Err("the code is too short".into());
    }
    let (packed, sum) = bytes.split_at(bytes.len() - 4);
    if crc32(packed).to_be_bytes() != sum {
        return Err("the code is damaged (checksum mismatch): copy it again".into());
    }
    let raw = lz_unpack(packed, MAX_UNPACKED)?;
    let text = String::from_utf8(raw).map_err(|_| "the code does not hold text")?;
    let build = crate::load::parse_build(&text)?;
    if build.parts.is_empty() {
        return Err("the code holds a bot with no parts".into());
    }
    Ok(build)
}

/// Is `s` a share code (rather than a file name)?
pub fn looks_like_code(s: &str) -> bool {
    s.trim_start().starts_with(PREFIX)
}

// ---- LZ77: control byte 0..=127 is a literal run of (b+1) bytes; 128..=255 a match of (b-128+3) bytes at a 2-byte back offset ----

fn lz_pack(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4);
    let mut lits: Vec<u8> = Vec::new();
    let flush = |out: &mut Vec<u8>, lits: &mut Vec<u8>| {
        for chunk in lits.chunks(128) {
            out.push(chunk.len() as u8 - 1);
            out.extend_from_slice(chunk);
        }
        lits.clear();
    };
    const HASH: usize = 1 << 15;
    let mut head = vec![usize::MAX; HASH];
    let mut prev = vec![usize::MAX; data.len()];
    let hash = |i: usize| ((data[i] as usize) << 10 ^ (data[i + 1] as usize) << 5 ^ data[i + 2] as usize) & (HASH - 1);
    let mut i = 0;
    while i < data.len() {
        let (mut best_len, mut best_off) = (0usize, 0usize);
        if i + 3 <= data.len() {
            let mut cand = head[hash(i)];
            let mut tries = 0;
            while cand != usize::MAX && tries < 32 && i - cand <= 65535 {
                let max = (data.len() - i).min(130);
                let mut l = 0;
                while l < max && data[cand + l] == data[i + l] {
                    l += 1;
                }
                if l > best_len {
                    best_len = l;
                    best_off = i - cand;
                }
                cand = prev[cand];
                tries += 1;
            }
        }
        let step = if best_len >= 3 {
            flush(&mut out, &mut lits);
            out.push(128 + (best_len - 3) as u8);
            out.extend_from_slice(&(best_off as u16).to_be_bytes());
            best_len
        } else {
            lits.push(data[i]);
            1
        };
        for k in i..i + step {
            if k + 3 <= data.len() {
                let h = hash(k);
                prev[k] = head[h];
                head[h] = k;
            }
        }
        i += step;
    }
    flush(&mut out, &mut lits);
    out
}

fn lz_unpack(packed: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < packed.len() {
        let c = packed[i];
        i += 1;
        if c < 128 {
            let n = c as usize + 1;
            let lit = packed.get(i..i + n).ok_or("the code is cut short")?;
            out.extend_from_slice(lit);
            i += n;
        } else {
            let n = (c - 128) as usize + 3;
            let off = packed.get(i..i + 2).ok_or("the code is cut short")?;
            let off = u16::from_be_bytes([off[0], off[1]]) as usize;
            i += 2;
            if off == 0 || off > out.len() {
                return Err("the code is corrupt".into());
            }
            for _ in 0..n {
                out.push(out[out.len() - off]);
            }
        }
        if out.len() > limit {
            return Err("the code unpacks to something too large".into());
        }
    }
    Ok(out)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for k in 0..=chunk.len() {
            s.push(ALPHABET[(n >> (18 - 6 * k) & 63) as usize] as char);
        }
    }
    s
}

fn unb64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let vals: Option<Vec<u32>> = s.bytes().map(|c| ALPHABET.iter().position(|&a| a == c).map(|p| p as u32)).collect();
    for chunk in vals?.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for k in 0..4 {
            n = n << 6 | chunk.get(k).copied().unwrap_or(0);
        }
        for k in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * k)) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter() -> Build {
        crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).expect("starter loads")
    }

    #[test]
    fn a_build_survives_a_round_trip_and_its_energy_is_worked_out_again() {
        for name in ["starter", "mythic", "baytest"] {
            let b = crate::load_build(&format!("{}/../../config/builds/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let code = encode(&b);
            assert!(code.starts_with(PREFIX) && code.is_ascii());
            let s = decode(&code).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(crate::save::to_json(&s.build), crate::save::to_json(&b), "{name}: the same build comes back");
            assert!((s.weapon_energy() - simulate_build(&b).delivered(OutputKind::Weapon)).abs() < 1e-6);
            println!("{name}: {} characters", code.len());
        }
    }

    #[test]
    fn a_code_is_short_and_pastes_through_line_breaks() {
        let code = encode(&starter());
        assert!(code.len() < 6000, "{} characters", code.len());
        let wrapped: String = code.as_bytes().chunks(60).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("\n ");
        assert!(decode(&wrapped).is_ok());
        assert!(looks_like_code(&code) && !looks_like_code("config/builds/starter.json"));
    }

    #[test]
    fn damaged_short_foreign_and_hostile_codes_are_refused_not_trusted() {
        let code = encode(&starter());
        let mut bad = code.clone().into_bytes();
        let mid = bad.len() / 2;
        bad[mid] = if bad[mid] == b'A' { b'B' } else { b'A' };
        assert!(decode(std::str::from_utf8(&bad).unwrap()).unwrap_err().contains("damaged"));
        assert!(decode("hello").is_err());
        assert!(decode("PXB1-").is_err());
        assert!(decode("PXB1-!!!!").is_err());
        assert!(decode(&code[..code.len() / 2]).is_err(), "cut short");
        // a zip-bomb: a match that unpacks without end is stopped at the cap
        let mut bomb = vec![0u8, b'a'];
        for _ in 0..200_000 {
            bomb.extend_from_slice(&[255, 0, 1]);
        }
        let mut bytes = bomb.clone();
        bytes.extend_from_slice(&crc32(&bomb).to_be_bytes());
        assert!(decode(&format!("{PREFIX}{}", b64(&bytes))).unwrap_err().contains("too large"));
        // a valid wrapper around something that is not a build
        let junk = lz_pack(br#"{"hello": 1}"#);
        let mut bytes = junk.clone();
        bytes.extend_from_slice(&crc32(&junk).to_be_bytes());
        assert!(decode(&format!("{PREFIX}{}", b64(&bytes))).is_err());
    }

    /// A small seeded number stream: the same "random" damage on every run.
    fn rng(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *seed >> 33
    }

    /// Packed bytes as a code with a **right** checksum, as somebody who means harm would send them.
    fn sealed(prefix: &str, packed: &[u8]) -> String {
        let mut bytes = packed.to_vec();
        bytes.extend_from_slice(&crc32(packed).to_be_bytes());
        format!("{prefix}{}", b64(&bytes))
    }

    /// Every value inside a JSON tree, in a fixed order.
    fn count(v: &serde_json::Value) -> usize {
        1 + match v {
            serde_json::Value::Array(a) => a.iter().map(count).sum(),
            serde_json::Value::Object(o) => o.values().map(count).sum(),
            _ => 0,
        }
    }

    fn nth<'a>(v: &'a mut serde_json::Value, n: &mut usize) -> Option<&'a mut serde_json::Value> {
        if *n == 0 {
            return Some(v);
        }
        *n -= 1;
        match v {
            serde_json::Value::Array(a) => a.iter_mut().find_map(|x| nth(x, n)),
            serde_json::Value::Object(o) => o.values_mut().find_map(|x| nth(x, n)),
            _ => None,
        }
    }

    /// Everything the game does with a stranger's bot before it stands on the table.
    fn use_it(b: &Build) {
        let c = crate::chassis::Chassis::standard();
        let _ = simulate_build(b);
        let _ = crate::mesh::body_spec(b, &c);
        let _ = crate::mesh::build_meshes(b, &c, crate::mesh::MeshMode::Fold);
        let _ = crate::save::to_json(b);
    }

    #[test]
    fn a_code_with_damaged_bytes_and_a_right_checksum_never_stops_the_game() {
        let good = lz_pack(crate::save::to_json(&starter()).as_bytes());
        let mut seed = 11u64;
        for n in 0..3000 {
            let mut b = good.clone();
            for _ in 0..rng(&mut seed) % 4 + 1 {
                let i = rng(&mut seed) as usize % b.len();
                b[i] = rng(&mut seed) as u8;
            }
            if n % 3 == 0 {
                b.truncate(rng(&mut seed) as usize % b.len());
            }
            let _ = decode(&sealed(PREFIX, &b)); // must return, either way
            let _ = decode_part(&sealed(PART_PREFIX, &b));
        }
    }

    #[test]
    fn a_bot_with_absurd_values_never_stops_the_game() {
        use serde_json::{json, Value};
        let whole: Value = serde_json::from_str(&crate::save::to_json(&starter())).unwrap();
        let values = count(&whole);
        // mostly values of the kind that was there, so that the parser lets them through and the code behind it has to cope
        let numbers = [0i64, -1, 5, 6, 7, 24, 40, -40, 200, 255, 1000, i32::MAX as i64, i32::MIN as i64, i64::MAX, i64::MIN];
        let words = ["", "Drone Bay", "Core Reactor", "Energy Intake", "Torso Return", "no such tile"];
        let others = [json!(1e308), json!([]), json!({}), json!(null), json!([0, 1, 2, 3, 4, 5, 250])];
        let (mut seed, mut read) = (5u64, 0);
        for _ in 0..4000 {
            let mut v = whole.clone();
            for _ in 0..rng(&mut seed) % 4 + 1 {
                let mut n = rng(&mut seed) as usize % values;
                let r = rng(&mut seed) as usize;
                if let Some(x) = nth(&mut v, &mut n) {
                    *x = match x {
                        _ if r.is_multiple_of(16) => others[r / 16 % others.len()].clone(),
                        Value::Number(_) => json!(numbers[r / 16 % numbers.len()]),
                        Value::String(_) => json!(words[r / 16 % words.len()]),
                        Value::Bool(b) => json!(!*b),
                        Value::Array(a) if !a.is_empty() => {
                            let twice = a[r / 16 % a.len()].clone();
                            a.push(twice);
                            continue;
                        }
                        _ => continue,
                    };
                }
            }
            if let Ok(s) = decode(&sealed(PREFIX, &lz_pack(v.to_string().as_bytes()))) {
                read += 1;
                use_it(&s.build);
            }
        }
        assert!(read > 1000, "only {read} damaged bots were still read: the test does not reach the code behind the parser");
    }

    #[test]
    fn a_part_travels_alone_and_grafts_into_another_bot() {
        let a = starter();
        let m = crate::load_build(&format!("{}/../../config/builds/mythic.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
        for part in &m.parts {
            let code = encode_part(part);
            assert!(code.starts_with(PART_PREFIX) && looks_like_part_code(&code) && !looks_like_code(&code));
            let back = decode_part(&code).unwrap();
            assert_eq!(back, *part, "{:?} comes back whole", part.slot);
            let g = graft(&a, &back);
            assert_eq!(g.parts.iter().filter(|p| p.slot == part.slot).count(), 1, "one part per slot after a graft");
            assert!(g.parts.iter().any(|p| p == part));
            assert!(simulate_build(&g).delivered(OutputKind::Weapon) >= 0.0);
        }
        // the two code kinds are not interchangeable, and a build code is not a part code
        assert!(decode_part(&encode(&a)).is_err() || a.parts.len() == 1);
        assert!(decode(&encode_part(&a.parts[0])).is_err());
        assert!(decode_part("PXP1-!!").is_err());
    }

    #[test]
    fn the_packer_round_trips_any_bytes() {
        let mut seed = 99u64;
        for len in [0usize, 1, 2, 3, 100, 5000] {
            let data: Vec<u8> = (0..len)
                .map(|i| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    if i % 7 < 4 {
                        (seed >> 60) as u8
                    } else {
                        (seed >> 33) as u8
                    }
                })
                .collect();
            assert_eq!(lz_unpack(&lz_pack(&data), 1 << 20).unwrap(), data, "len {len}");
            assert_eq!(unb64(&b64(&data)).unwrap(), data);
        }
    }
}
