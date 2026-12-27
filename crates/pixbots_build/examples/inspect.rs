fn main() {
    let n = std::env::args().nth(1).unwrap_or("starter".into());
    let b = pixbots_build::load_build(&format!("config/builds/{n}.json")).expect("a developer example: stop on any problem");
    for p in &b.parts {
        println!("{:?} r{} hexes {} sinks {} tiles {}", p.slot, p.rarity, p.hexes.len(), p.fixed_sinks.len(), p.tiles.len());
        for t in &p.tiles {
            println!("    {} r{} at {:?} dir {:?}", t.tile_type, t.rarity, (t.coord.q, t.coord.r), t.rotation);
        }
    }
}
