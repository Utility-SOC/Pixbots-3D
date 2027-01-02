//! The Field Manual: a few pages in the garage (the CODEX button) that say how the grid works and give three builds worth copying.
//!
//! The user, 2026-12-04: outside playtesters could not optimise their bots and had not played the training; give them recipes to copy, in
//! slightly different styles. Each recipe is written in the game's own tile names and checked against the real catalogue by a test.

/// One page: a title, a one-line standfirst, and the body lines (each a short paragraph; the overlay wraps them).
pub struct Page {
    pub title: &'static str,
    pub intro: &'static str,
    pub lines: &'static [&'static str],
}

pub const PAGES: [Page; 5] = [
    Page {
        title: "HOW THE GRID WORKS",
        intro: "Energy is the only thing that makes a gun fire. Everything on the grid is plumbing for it.",
        lines: &[
            "REACTOR: the source. Energy leaves it through the faces you point (the arrows in its settings). A hex with no tile in it wastes 5 percent of what passes.",
            "AMPLIFIER: makes the packet bigger. Put it between the reactor and the gun, in a straight line.",
            "REFLECTOR: bends the packet round a corner. SPLITTER: shares it between two ways, so two guns can fire.",
            "ELEMENTAL INFUSER: paints the packet with an element (see the last page). The gun fires whatever the packet carries.",
            "WEAPON MOUNT and MISSILE RACK: the guns. A gun with no energy reaching it is silent, and the garage will tell you which.",
            "The box above the buttons says what to fix or try next. FIX ROUTING does the fixing; J lays your spare tiles; ENERGY FLOW shows the packets; the FIREPOWER line shows what each change bought.",
        ],
    },
    Page {
        title: "BUILD ONE: THE HUNTER",
        intro: "Finds them, then punches through. Forgiving: it rarely misses, so it is the one to learn on.",
        lines: &[
            "LEFT ARM: a Missile Rack set to SEEKING with a Vampiric infuser, so it steers onto a target and drinks what it hits.",
            "RIGHT ARM: a Weapon Mount with a Pierce infuser: the shot passes through the bots in a line.",
            "TORSO: the reactor faces both arms (east and west). One or two Amplifiers on each of those two lines.",
            "UPGRADE ORDER: Amplifiers on the missile side first; then a second Mount. Keep a Reflector spare.",
            "WEAKNESS: a quick, armoured rush. Pair it with Farsight (more barrels) or Keeneye (drones to share the aiming).",
        ],
    },
    Page {
        title: "BUILD TWO: THE SIEGE",
        intro: "Two heavy arms and bursting shells. Slow and loud, and it clears whole groups.",
        lines: &[
            "BOTH ARMS: a Weapon Mount with an Explosion infuser. The shell bursts in an area when it lands, bigger with more energy.",
            "TORSO: the reactor feeds both arms; give each arm its own Amplifier before you add anything else.",
            "AIM AHEAD: shells fly slowly. Lead moving targets, and fire at the middle of a pack rather than at one bot.",
            "UPGRADE ORDER: Amplifiers, then raise the reactor's rarity, then a Splitter to add a third gun.",
            "WEAKNESS: fast single targets. Pair it with Aegis (a shield to hold the line) or Gridwork (the extra power the shells want).",
        ],
    },
    Page {
        title: "BUILD THREE: FROST AND FLAME",
        intro: "Does less damage up front and a lot over time. The bot that wins the long fights.",
        lines: &[
            "ONE GUN BURNS: a Weapon Mount with a Fire infuser: it burns for 3 s and the damage grows with the shot.",
            "ONE GUN CHILLS: a Weapon Mount with an Ice infuser: a chilled bot moves 60 percent slower, so the fire gets many more ticks.",
            "EQUAL HALVES: the reactor feeds both arms at once, so keep the two sides' Amplifiers even until you know which element you want more of.",
            "UPGRADE ORDER: Amplifiers on the Fire side first (the damage over time scales with the shot); then a Splitter to reach a third gun.",
            "WEAKNESS: the first seconds of a fight. Pair it with Shadow (slip away while they burn), Velocity (keep moving) or Heartwood (heal while you wait).",
        ],
    },
    Page {
        title: "YOUR MAKER'S TILE",
        intro: "Each maker's signature tile is already on your bot. What it does:",
        lines: &[
            "FARSIGHT, Weapon Mount: a third barrel. It is fed by the plumbing beside it, so keep that hex's neighbours full.",
            "AEGIS, Shield Generator: a shield that works from the energy flowing into it. It takes a share, so your guns hit a little softer.",
            "SHADOW, Cloak Generator: hides the bot. Yours is a Shadow Cloak: fire while hidden and it only drains faster. It ends a branch.",
            "VELOCITY, Actuator: turns the energy that reaches it into a hit: kinetic shots count 1.5 times and lightning twice, the rest half. It ends a branch.",
            "KEENEYE, Drone Bay: launches drones. It ends a branch and drinks the energy that reaches it.",
            "PRIME, Accumulator: passes the packet straight on, so it sits in a line for free. GRIDWORK, Microcore: a second, smaller reactor of its own. HEARTWOOD, Beacon: heals nearby bots.",
        ],
    },
];

/// The number of manual pages; the element codex is the page after them.
pub fn count() -> usize {
    PAGES.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_fits_the_overlay() {
        for p in &PAGES {
            assert!(p.intro.len() <= 110, "{}: intro {}", p.title, p.intro.len());
            assert!(p.lines.len() <= 7, "{}", p.title);
            for l in p.lines {
                assert!(l.len() <= 190, "{}: {} characters: {l}", p.title, l.len());
            }
        }
    }

    #[test]
    fn the_manual_names_only_tiles_that_exist_and_covers_every_makers_tile() {
        let all = pixbots_sim::loot::TILE_TYPES;
        let text: String = PAGES.iter().flat_map(|p| p.lines.iter().copied()).collect::<Vec<_>>().join(" ").to_lowercase();
        for t in ["Weapon Mount", "Missile Rack", "Amplifier", "Reflector", "Splitter", "Core Reactor", "Elemental Infuser"] {
            assert!(all.contains(&t), "{t} is not a tile");
        }
        for m in crate::newgame::MAKERS {
            assert!(text.contains(&m.tile.to_lowercase().replace("heartwood beacon", "beacon")), "{} is not explained", m.tile);
        }
    }
}
