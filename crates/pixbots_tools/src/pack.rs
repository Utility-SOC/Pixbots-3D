//! `pixbots_tools pack`: zip a mod folder for sharing (P4.11). A tiny writer and reader of the "stored" (uncompressed) zip format, so no dependency is needed and
//! any unzip tool opens the result. Mods are small JSON files; compression would save little.

use std::path::{Path, PathBuf};

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc = table[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if name.starts_with('.') || name.ends_with(".bak") {
            continue;
        }
        if p.is_dir() {
            collect(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push((rel.to_string_lossy().replace('\\', "/"), p));
        }
    }
}

/// The zip bytes of a list of (name, content).
pub fn zip_bytes(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let off = out.len() as u32;
        let crc = crc32(data);
        let n = name.as_bytes();
        // local header
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]); // version, flags, method stored, time, date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(n.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(n);
        out.extend_from_slice(data);
        // central directory entry
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(n.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 8]); // extra, comment, disk, internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(n);
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Read the files back out of `zip_bytes`' output (stored entries only): (name, content).
pub fn unzip_bytes(z: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let u32at = |i: usize| z.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or("truncated zip");
    let u16at = |i: usize| z.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or("truncated zip");
    let mut out = Vec::new();
    let mut i = 0;
    while u32at(i)? == 0x04034b50 {
        let method = u16at(i + 8)?;
        if method != 0 {
            return Err("only stored zips are read here".into());
        }
        let crc = u32at(i + 14)?;
        let size = u32at(i + 22)? as usize;
        let (nl, el) = (u16at(i + 26)?, u16at(i + 28)?);
        let name = String::from_utf8_lossy(z.get(i + 30..i + 30 + nl).ok_or("truncated zip")?).to_string();
        let data = z.get(i + 30 + nl + el..i + 30 + nl + el + size).ok_or("truncated zip")?.to_vec();
        if crc32(&data) != crc {
            return Err(format!("{name}: bad checksum"));
        }
        out.push((name, data));
        i += 30 + nl + el + size;
    }
    Ok(out)
}

/// Pack the mod folder `dir` into the zip file `out`: refused if the mod has problems (`pixbots_build::modcheck`). Returns the number of files.
pub fn pack_mod(dir: &Path, out: &Path) -> Result<usize, String> {
    let problems = pixbots_build::modcheck::check_mod(dir);
    if !problems.is_empty() {
        return Err(format!("refusing to pack a mod with problems:\n{}", problems.join("\n")));
    }
    let mut paths = Vec::new();
    collect(dir, dir, &mut paths);
    let name = pixbots_build::modfs::read_mod(dir)?.name;
    let files: Vec<(String, Vec<u8>)> = paths
        .into_iter()
        .map(|(rel, p)| std::fs::read(&p).map(|d| (format!("{name}/{rel}"), d)).map_err(|e| format!("{}: {e}", p.display())))
        .collect::<Result<_, _>>()?;
    let n = files.len();
    std::fs::write(out, zip_bytes(&files)).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_known_check_value_and_a_zip_round_trips() {
        assert_eq!(crc32(b"123456789"), 0xCBF43926);
        let files =
            vec![("m/mod.json".to_string(), b"{\"name\":\"m\"}".to_vec()), ("m/config/a.json".to_string(), b"{}".to_vec()), ("m/empty".to_string(), vec![])];
        assert_eq!(unzip_bytes(&zip_bytes(&files)).unwrap(), files);
        let mut bad = zip_bytes(&files);
        bad[40] ^= 0xFF;
        assert!(unzip_bytes(&bad).is_err(), "a corrupted entry is caught");
    }

    #[test]
    fn packing_a_mod_refuses_a_broken_one_and_names_the_mod_folder_in_the_zip() {
        let d = std::env::temp_dir().join(format!("pixbots_pack_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("config/tables")).unwrap();
        std::fs::write(d.join("mod.json"), r#"{"name":"Cool Mod","version":"2"}"#).unwrap();
        std::fs::write(d.join("config/tables/x.json"), "{ nope").unwrap();
        let out = d.join("out.zip");
        assert!(pack_mod(&d, &out).unwrap_err().contains("x.json"));
        assert!(!out.exists());
        std::fs::write(d.join("config/tables/x.json"), "{}").unwrap();
        let n = pack_mod(&d, &d.join("..").join(format!("pixbots_pack_{}.zip", std::process::id()))).unwrap();
        assert_eq!(n, 2 + 0);
        let z = std::fs::read(d.join("..").join(format!("pixbots_pack_{}.zip", std::process::id()))).unwrap();
        let names: Vec<String> = unzip_bytes(&z).unwrap().into_iter().map(|f| f.0).collect();
        assert!(names.contains(&"Cool Mod/mod.json".to_string()) && names.contains(&"Cool Mod/config/tables/x.json".to_string()), "{names:?}");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_file(std::env::temp_dir().join(format!("pixbots_pack_{}.zip", std::process::id())));
    }
}
