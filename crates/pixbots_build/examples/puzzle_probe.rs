use pixbots_build::flow::{simulate_build, OutputKind};
use pixbots_build::model::{BodySlot, Build, Part, Tile};
use pixbots_build::HexCoord;

fn line(n: i32) -> Vec<HexCoord> {
    (-1..=n).map(|q| HexCoord::new(q, 0)).collect()
}
fn at(kind: &str, r: u8, q: i32, rr: i32) -> Tile {
    let mut t = Tile::fresh(kind, r);
    t.coord = HexCoord::new(q, rr);
    t
}
fn report(name: &str, part: Part) {
    let b = Build { name: name.into(), parts: vec![part] };
    let f = simulate_build(&b);
    let w: Vec<(String, f64, Vec<f64>)> =
        f.outputs.iter().filter(|o| o.kind == OutputKind::Weapon).map(|o| (o.tile.clone(), o.magnitude, o.syn.to_vec())).collect();
    println!("{name}: generated {:.1}; weapons {:?}", f.generated, w.iter().map(|x| (x.0.as_str(), (x.1 * 10.0).round() / 10.0)).collect::<Vec<_>>());
}
fn main() {
    let mut core = at("Core Reactor", 0, 0, 0);
    core.faces = vec![0];
    let mk = |tiles: Vec<Tile>, hexes: Vec<HexCoord>| Part {
        slot: BodySlot::Torso,
        rarity: 0,
        name: "p".into(),
        hexes,
        fixed_sinks: vec![],
        tiles,
        blocks: None,
        grown: None,
    };
    report("straight 4", mk(vec![core.clone(), at("Weapon Mount", 0, 4, 0)], line(4)));
    report(
        "straight 4 + 3 amps",
        mk(vec![core.clone(), at("Amplifier", 0, 1, 0), at("Amplifier", 0, 2, 0), at("Amplifier", 0, 3, 0), at("Weapon Mount", 0, 4, 0)], line(4)),
    );
    let mut inf = at("Elemental Infuser", 0, 2, 0);
    inf.syn = Some(1);
    report("fire infuser", mk(vec![core.clone(), at("Amplifier", 0, 1, 0), inf, at("Weapon Mount", 0, 4, 0)], line(4)));
    let mut acc = at("Accumulator", 0, 4, 1);
    acc.charge = 4;
    let mut m = at("Weapon Mount", 0, 4, 0);
    m.charge = 4;
    report(
        "accumulator beside mount",
        mk(vec![core.clone(), m, acc], {
            let mut l = line(4);
            l.push(HexCoord::new(4, 1));
            l
        }),
    );
    let mut core6 = at("Core Reactor", 4, 0, 0);
    core6.faces = vec![0, 1, 2];
    let hexes: Vec<HexCoord> = (-3..=3).flat_map(|q| (-3..=3).map(move |r| HexCoord::new(q, r))).filter(|h| (h.q + h.r).abs() <= 3).collect();
    report(
        "mythic core 3 faces, mounts adjacent",
        mk(vec![core6, at("Weapon Mount", 4, 1, 0), at("Weapon Mount", 4, 0, 1), at("Weapon Mount", 4, -1, 1)], hexes),
    );
}
