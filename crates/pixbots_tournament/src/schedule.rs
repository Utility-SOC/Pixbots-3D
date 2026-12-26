//! When the tournaments are, which league each is, and who sponsors it (the user, 2026-11-25).
//!
//! Eight tournaments, one per brand in the order of the new-game maker screen (Heartwood last), one every 25 waves, none of which advances the wave number:
//! Common, Uncommon, Rare, Legendary, Mythic, two bonus Mythic ones, then the Grand Championship at wave 200. The rarity climbs to Mythic and stays there. After the
//! eighth the cycle of sponsors repeats with the leagues pinned at Mythic, and the Grand Championship (Heartwood's) comes back every eighth tournament: that is
//! my proposal for "tournaments continue" and is still the user's to confirm.

/// The eight brands in the maker screen's order (Heartwood last).
pub const BRANDS: [&str; 8] = ["farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"];

pub const WAVES_PER_TOURNAMENT: u32 = 25;

/// The signature tile each brand makes (`newgame.rs` `MAKERS[].tile`).
pub fn signature_tile(brand: &str) -> &'static str {
    match brand {
        "farsight" => "Weapon Mount",
        "aegis" => "Shield Generator",
        "shadow" => "Cloak Generator",
        "velocity" => "Actuator",
        "keeneye" => "Drone Bay",
        "prime" => "Accumulator",
        "gridwork" => "Microcore",
        _ => "Heartwood Beacon",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TournamentInfo {
    /// 1 for the first tournament (wave 25).
    pub number: u32,
    /// The wave after which it is held (the wave number does not move).
    pub wave: u32,
    /// The league's component and tile rarity, 0 (Common) to 4 (Mythic).
    pub rarity: u8,
    pub sponsor: &'static str,
    /// The Grand Championship: Frank, Dan, Evan, Hrothgar and Joe compete only here.
    pub grand: bool,
}

/// Tournament number `n` (from 1).
pub fn info(n: u32) -> TournamentInfo {
    let n = n.max(1);
    TournamentInfo {
        number: n,
        wave: n * WAVES_PER_TOURNAMENT,
        rarity: (n - 1).min(4) as u8,
        sponsor: BRANDS[((n - 1) % 8) as usize],
        grand: n.is_multiple_of(8),
    }
}

/// The tournament held after `wave` is cleared, if there is one (every 25th wave).
pub fn tournament_after_wave(wave: u32) -> Option<TournamentInfo> {
    (wave > 0 && wave.is_multiple_of(WAVES_PER_TOURNAMENT)).then(|| info(wave / WAVES_PER_TOURNAMENT))
}

pub fn league_name(i: &TournamentInfo) -> String {
    if i.grand {
        return "GRAND CHAMPIONSHIP".to_string();
    }
    const R: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"];
    let bonus = if i.number > 5 { " (BONUS)" } else { "" };
    format!("{} LEAGUE{}", R[i.rarity as usize], bonus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_tournaments_one_per_brand_climb_to_mythic_and_end_in_the_grand_championship_at_wave_200() {
        let t: Vec<TournamentInfo> = (1..=8).map(info).collect();
        assert_eq!(t.iter().map(|i| i.wave).collect::<Vec<_>>(), vec![25, 50, 75, 100, 125, 150, 175, 200]);
        assert_eq!(t.iter().map(|i| i.rarity).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 4, 4, 4], "the rarity climbs to Mythic and stays there");
        assert_eq!(t.iter().map(|i| i.sponsor).collect::<Vec<_>>(), BRANDS.to_vec(), "one brand each, in the maker screen's order");
        assert_eq!(t[7].sponsor, "heartwood", "Heartwood is last");
        assert_eq!(t.iter().map(|i| i.grand).collect::<Vec<_>>(), vec![false, false, false, false, false, false, false, true]);
        assert_eq!(league_name(&t[0]), "COMMON LEAGUE");
        assert_eq!(league_name(&t[5]), "MYTHIC LEAGUE (BONUS)");
        assert_eq!(league_name(&t[7]), "GRAND CHAMPIONSHIP");
    }

    #[test]
    fn a_tournament_follows_every_25th_wave_and_the_cycle_goes_on_after_200() {
        assert!(tournament_after_wave(0).is_none() && tournament_after_wave(24).is_none() && tournament_after_wave(26).is_none());
        assert_eq!(tournament_after_wave(25).unwrap().number, 1);
        assert!(tournament_after_wave(200).unwrap().grand);
        let t9 = tournament_after_wave(225).unwrap();
        assert_eq!((t9.sponsor, t9.rarity, t9.grand), ("farsight", 4, false), "the sponsors repeat, the league stays Mythic");
        assert!(tournament_after_wave(400).unwrap().grand, "the Grand Championship returns every eighth tournament");
    }

    #[test]
    fn every_brand_has_a_signature_tile() {
        let tiles: Vec<&str> = BRANDS.iter().map(|b| signature_tile(b)).collect();
        let mut u = tiles.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), 8, "{tiles:?}");
    }
}
