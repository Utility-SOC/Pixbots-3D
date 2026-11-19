//! Optics modules: how much the zoom lens magnifies. Installed per bot (a module in the garage later); the demo build carries the
//! lowest tier. The lens shows the view under the reticle at this many times the main camera's pixels per degree.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpticsTier {
    X1_5,
    X2_5,
    X4,
    X8,
}

pub const ALL_TIERS: [OpticsTier; 4] = [OpticsTier::X1_5, OpticsTier::X2_5, OpticsTier::X4, OpticsTier::X8];

impl OpticsTier {
    pub fn magnification(self) -> f32 {
        match self {
            OpticsTier::X1_5 => 1.5,
            OpticsTier::X2_5 => 2.5,
            OpticsTier::X4 => 4.0,
            OpticsTier::X8 => 8.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OpticsTier::X1_5 => "1.5x",
            OpticsTier::X2_5 => "2.5x",
            OpticsTier::X4 => "4x",
            OpticsTier::X8 => "8x",
        }
    }

    /// The next tier up, wrapping from the best back to the basic one (a debug cycle until optics are installed from the garage).
    pub fn next(self) -> OpticsTier {
        match self {
            OpticsTier::X1_5 => OpticsTier::X2_5,
            OpticsTier::X2_5 => OpticsTier::X4,
            OpticsTier::X4 => OpticsTier::X8,
            OpticsTier::X8 => OpticsTier::X1_5,
        }
    }

    /// Accepts "1.5", "2.5", "4", "8" (optionally with a trailing x).
    pub fn parse(s: &str) -> Option<OpticsTier> {
        match s.trim().trim_end_matches(['x', 'X']) {
            "1.5" => Some(OpticsTier::X1_5),
            "2.5" => Some(OpticsTier::X2_5),
            "4" => Some(OpticsTier::X4),
            "8" => Some(OpticsTier::X8),
            _ => None,
        }
    }
}

impl Default for OpticsTier {
    /// The demo build's optics.
    fn default() -> Self {
        OpticsTier::X1_5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_are_ordered_and_the_demo_has_the_basic_one() {
        let mags: Vec<f32> = ALL_TIERS.iter().map(|t| t.magnification()).collect();
        assert_eq!(mags, vec![1.5, 2.5, 4.0, 8.0]);
        assert_eq!(OpticsTier::default(), OpticsTier::X1_5);
    }

    #[test]
    fn cycling_visits_every_tier_and_wraps() {
        let mut t = OpticsTier::X1_5;
        let mut seen = vec![t];
        for _ in 0..4 {
            t = t.next();
            seen.push(t);
        }
        assert_eq!(seen[4], OpticsTier::X1_5, "wraps after four steps");
        assert_eq!(&seen[..4], &ALL_TIERS);
    }

    #[test]
    fn parses_with_or_without_the_x() {
        assert_eq!(OpticsTier::parse("2.5x"), Some(OpticsTier::X2_5));
        assert_eq!(OpticsTier::parse("8"), Some(OpticsTier::X8));
        assert_eq!(OpticsTier::parse("3"), None);
    }
}
