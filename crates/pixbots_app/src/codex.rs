//! The Synergy Codex: what each element does in this game today (G's `SynergyCodexPopup`, but only the parts that are really ported).
//!
//! Written against the sim, not against G: where G has a status or a flight style that 3D does not have yet, the entry says what the shot does here.
//! A test keeps the table the same length as the element list so a new element cannot be forgotten.

/// (index into `flow::SYN_NAMES`, what it does, in lines short enough for the overlay).
pub const ENTRIES: [(usize, &str, &str); 11] = [
    (0, "RAW", "The plain element: no effects, no counters. A bolt of pure damage."),
    (1, "FIRE", "Burns for 3 s: damage over time that grows with the shot (5 to 25+ a second). Lights oil slicks it lands near."),
    (2, "ICE", "Chills: the target moves 60 percent slower for 2.5 s."),
    (3, "LIGHTNING", "Shocks: the target cannot move for 0.4 s, then shrugs off another bolt for 3 s."),
    (4, "VORTEX", "A gravity orb that drags enemies toward the impact and chews at them."),
    (5, "POISON", "Poisons for 7 s: damage over time and a 20 percent slow."),
    (6, "EXPLOSION", "A shell that bursts in an area when it lands; the radius grows with the energy. Sets off unexploded shells."),
    (7, "KINETIC", "Heavy plain damage. The default element of a weapon with no infuser."),
    (8, "PIERCE", "Goes on through the bots it hits (a count per shot), a little weaker each time."),
    (9, "VAMPIRIC", "Seeks the nearest enemy, and mends your bot by up to 30 percent of the damage it does. Lost cubes stay lost."),
    (10, "NUCLEAR", "A warhead: three shells of blast, the outer one through cover and through bots. Needs a lot of energy."),
];

/// The footer: the things every element shares.
pub const NOTES: [&str; 3] = [
    "Statuses are cut by Freeze, Shock and Stun Guards and Status Resist tiles.",
    "A shot carries its strongest element; mixed packets fly as the dominant one.",
    "Guards, shields and the heal beacon work from the energy the flow carries into them.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_an_entry_for_every_element_in_order_and_each_fits_the_overlay() {
        assert_eq!(ENTRIES.len(), pixbots_build::flow::SYN_NAMES.len());
        for (i, (idx, name, text)) in ENTRIES.iter().enumerate() {
            assert_eq!(*idx, i);
            assert_eq!(name.to_lowercase(), pixbots_build::flow::SYN_NAMES[i], "names agree with the flow's");
            assert!(!text.to_lowercase().contains("ported") && !text.contains(" yet"), "{name}: say what it does");
            assert!(text.len() <= 130, "{name}: {} characters", text.len());
        }
    }
}
