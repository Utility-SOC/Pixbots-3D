//! Writes config/builds/testbed.json: the starter's body with every part and tile Mythic, routes laid by the auto-fill from a Mythic stock,
//! and every hex left over filled with a Mythic Structural Strut (a full internal).
use pixbots_build::autofill::{fill_build, StockItem};
use pixbots_build::model::Tile;

fn main() {
    let mut b = pixbots_build::load_build("config/builds/starter.json").expect("a developer example: stop on any problem");
    b.name = "Testbed".into();
    for p in b.parts.iter_mut() {
        p.rarity = 4;
        for t in p.tiles.iter_mut() {
            t.rarity = 4;
        }
    }
    let stock = vec![StockItem::new("Amplifier", 4, 60), StockItem::new("Reflector", 4, 30), StockItem::new("Weapon Mount", 4, 6)];
    let plan = fill_build(&b, &stock, None);
    let mut b = plan.build;
    for p in b.parts.iter_mut() {
        let taken: Vec<_> = p.tiles.iter().map(|t| t.coord).collect();
        for h in p.hexes.clone() {
            if !taken.contains(&h) && !p.fixed_sinks.contains(&h) {
                let mut t = Tile::fresh("Structural Strut", 4);
                t.coord = h;
                p.tiles.push(t);
            }
        }
    }
    let f = pixbots_build::flow::simulate_build(&b);
    println!(
        "energy to weapons {:.0} (starter {:.0})",
        f.delivered(pixbots_build::flow::OutputKind::Weapon),
        pixbots_build::flow::simulate_build(&pixbots_build::load_build("config/builds/starter.json").expect("a developer example: stop on any problem"))
            .delivered(pixbots_build::flow::OutputKind::Weapon)
    );
    for p in &b.parts {
        println!("{:?}: {} hexes, {} tiles", p.slot, p.hexes.len(), p.tiles.len());
    }
    pixbots_build::save::save_build(&b, std::path::Path::new("config/builds/testbed.json")).expect("a developer example: stop on any problem");
}
