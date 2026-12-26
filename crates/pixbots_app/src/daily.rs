//! The Daily run: the date picks the seed, so everyone who plays on the same day gets the same table, the same loot and the same house rules.
//!
//! The sim is deterministic from its seed (`World::with_layout(seed, ...)`), so a daily is just a seed. The date comes from the clock at launch, outside
//! the sim; nothing in the simulation ever reads the clock.

/// Days since 1970-01-01 as (year, month, day), by Howard Hinnant's civil-from-days.
pub fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + (m <= 2) as i64) as i32, m, d)
}

/// The seed for a day number: the day passed through a mixing function so neighbouring days give unrelated tables.
pub fn seed_for(days: i64) -> u64 {
    let mut z = (days as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) | 1
}

/// Today (UTC) as a day number.
pub fn today() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as i64)
}

/// "2026-11-23".
pub fn date_label(days: i64) -> String {
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today's best result so far, from `<dir>/daily_best.txt` (one line per day: `day wave score`).
pub fn best(dir: &std::path::Path, day: i64) -> Option<(u32, u32)> {
    let t = std::fs::read_to_string(dir.join("daily_best.txt")).ok()?;
    t.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (d, wave, score) = (w.next()?.parse::<i64>().ok()?, w.next()?.parse::<u32>().ok()?, w.next()?.parse::<u32>().ok()?);
            (d == day).then_some((wave, score))
        })
        .next()
}

/// Record a finished daily run: kept if it beats the day's best (a later wave, or the same wave with a higher score). Returns whether it is the new best.
pub fn record(dir: &std::path::Path, day: i64, wave: u32, score: u32) -> bool {
    if best(dir, day).is_some_and(|(w, s)| (w, s) >= (wave, score)) {
        return false;
    }
    let old = std::fs::read_to_string(dir.join("daily_best.txt")).unwrap_or_default();
    // one line per day, the last 60 days
    let mut lines: Vec<String> = old
        .lines()
        .filter(|l| l.split_whitespace().next().and_then(|d| d.parse::<i64>().ok()).is_some_and(|d| d != day && d > day - 60))
        .map(String::from)
        .collect();
    lines.push(format!("{day} {wave} {score}"));
    let _ = std::fs::create_dir_all(dir);
    std::fs::write(dir.join("daily_best.txt"), lines.join("\n") + "\n").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_numbers_become_the_right_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_358), (2023, 1, 1));
        assert_eq!(civil(19_416), (2023, 2, 28));
        assert_eq!(civil(19_417), (2023, 3, 1));
        assert_eq!(civil(19_782), (2024, 2, 29), "a leap day");
        assert_eq!(date_label(19_358), "2023-01-01");
    }

    #[test]
    fn a_day_always_gives_the_same_seed_and_neighbours_differ() {
        assert_eq!(seed_for(20_000), seed_for(20_000));
        assert_ne!(seed_for(20_000), seed_for(20_001));
        assert_ne!(seed_for(20_000), 0);
    }

    #[test]
    fn the_days_best_is_kept_only_when_beaten() {
        let d = std::env::temp_dir().join(format!("pixbots_daily_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(best(&d, 100), None);
        assert!(record(&d, 100, 12, 900));
        assert!(!record(&d, 100, 12, 800), "the same wave with a lower score is no better");
        assert!(!record(&d, 100, 10, 5000), "an earlier wave is no better");
        assert!(record(&d, 100, 12, 950) && record(&d, 100, 13, 1));
        assert_eq!(best(&d, 100), Some((13, 1)));
        assert_eq!(best(&d, 101), None, "another day starts clean");
        assert!(record(&d, 101, 3, 3));
        assert_eq!(best(&d, 100), Some((13, 1)), "and does not forget yesterday");
        let _ = std::fs::remove_dir_all(&d);
    }
}
