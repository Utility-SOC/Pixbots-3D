//! Print what a build's energy flow does: `cargo run --release -p pixbots_build --example flow_report -- path/to/build.json`.
//! Used to design and check starter builds (outputs per mount, shot damage and rate, warnings, per-hex energy with `-v`).
use pixbots_build::{flow, load_build, shots, Chassis};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.iter().find(|a| !a.starts_with('-')).expect("a build path");
    let verbose = args.iter().any(|a| a == "-v");
    let b = load_build(path).expect("a build that loads");
    let f = flow::simulate_build(&b);
    println!("generated {:.1}, lost {:.1}", f.generated, f.lost());
    for o in &f.outputs {
        println!(
            "  output {:?} {} ({},{}) {:?} magnitude {:.1} entry {} elem {:?}",
            o.part,
            o.tile,
            o.coord.0,
            o.coord.1,
            o.kind,
            o.magnitude,
            o.entry_dir,
            o.dominant()
        );
    }
    for m in shots::mount_specs(&b, &Chassis::standard(), &f) {
        println!(
            "  mount damage {:.0} {:?} interval {:.2}s angle {:.2}  => weak {:.0}/s, full volley {:.0}",
            m.damage,
            m.kind,
            m.interval,
            m.angle,
            0.35 * m.damage / m.interval,
            m.damage
        );
    }
    for w in f.warnings() {
        println!("  WARN {w}");
    }
    if verbose {
        for p in &f.parts {
            println!("  part {:?}", p.slot);
            for c in &p.cells {
                if c.energy > 0.0 {
                    println!(
                        "    ({},{}) energy {:.1} visits {:.0}{}{}",
                        c.coord.0,
                        c.coord.1,
                        c.energy,
                        c.visits,
                        if c.looping { " LOOP" } else { "" },
                        if c.overload { " OVERLOAD" } else { "" }
                    );
                }
            }
        }
    }
}
