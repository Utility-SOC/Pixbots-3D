//! The story's cast of bells: the kids (Pixbots-G's named regulars and elite), the parents, the inspectors, Silas, and two props that speak (the radio and
//! the Trainer). Everybody wears the same diving-bell body as Frank and keeps the same window with two eyes behind it, but each has one **signature
//! look** you can read at a glance, in silhouette first and then in colour (see `docs/CAST.md`):
//!
//! - **Leo and Luna**, the stealth twins: creepy matching black-and-white stripes, huge unblinking eyes, a stitched seam where a mouth would be, a bow each;
//! - **Declan**, the alt kid: a black bell with a spiky 80s thrash-band logo across the front, studs, a mohawk, smudged eyeliner;
//! - **Vance**, the grown man in a business suit: pinstripes, lapels, a white collar and a red tie, a briefcase, a comb-over;
//! - **Zane**, the sci-fi superfan: a bright uniform with a delta badge, antenna bobbers, a glowing tube sword, star stickers, a ray-gun pin;
//! - **Chloe**, lolita goth: black and burgundy with a lace hem, a ruffled skirt, a headdress and big bow, a parasol;
//! - **Sammy**, the slob: stained, crumbs, a crooked hem and hat, a shoe untied, flies, a bag of chips and a can on a string;
//! - **Beatrice**, awake for forty days: grey-green, giant eye bags, bloodshot eyes, frizz, a pencil behind the ear, sticky notes all over, a huge mug;
//! - and the rest: Arthur (rich: blazer, gold chain, shades up), Grog (bruiser: bandana, an oak cask on his back), Rudy (scorched, cracked goggles),
//!   Professor P. (lab coat, test tubes), Maya (hood, scope), Jin (eyeshade, cards, dice), Rex (half your colours, half his, a COPY tag), Hrothgar (Heartwood's mad wizard: crooked hat, floating gnarled staff and book), Dan (barbarian: furs, a horned cap, a big axe), Evan (stealth rogue: cowl, mask, daggers, cloak), Silas (hood, trench pockets full of contraband), the
//!   parents (coat and scarf; hat and handbag), the inspectors (tall, dark, visor slit, tie plate).
//!
//! A figure name in a scene file is `kid:<id>` (the id is the cast id: `leo`, `parent_a`, ...). Standing on y = 0, facing +Z, about 42 units tall like Frank.

use crate::scenery::{glow, scale, Mesh};

type V3 = [f32; 3];

/// Everyone in the cast who has a figure of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Person {
    Silas,
    Arthur,
    Beatrice,
    Grog,
    Leo,
    Luna,
    Rudy,
    Professor,
    Zane,
    Chloe,
    Vance,
    Maya,
    Declan,
    Jin,
    Sammy,
    Rex,
    Hrothgar,
    Dan,
    Evan,
    ParentA,
    ParentB,
    InspectorA,
    InspectorB,
    Cosplayer,
    Coach,
    Preppy,
    BandKid,
    Influencer,
    TinyKid,
    Trainer,
    Radio,
}

impl Person {
    pub const ALL: [Person; 31] = [
        Person::Silas,
        Person::Arthur,
        Person::Beatrice,
        Person::Grog,
        Person::Leo,
        Person::Luna,
        Person::Rudy,
        Person::Professor,
        Person::Zane,
        Person::Chloe,
        Person::Vance,
        Person::Maya,
        Person::Declan,
        Person::Jin,
        Person::Sammy,
        Person::Rex,
        Person::Hrothgar,
        Person::Dan,
        Person::Evan,
        Person::ParentA,
        Person::ParentB,
        Person::InspectorA,
        Person::InspectorB,
        Person::Cosplayer,
        Person::Coach,
        Person::Preppy,
        Person::BandKid,
        Person::Influencer,
        Person::TinyKid,
        Person::Trainer,
        Person::Radio,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Person::Silas => "silas",
            Person::Arthur => "arthur",
            Person::Beatrice => "beatrice",
            Person::Grog => "grog",
            Person::Leo => "leo",
            Person::Luna => "luna",
            Person::Rudy => "rudy",
            Person::Professor => "professor",
            Person::Zane => "zane",
            Person::Chloe => "chloe",
            Person::Vance => "vance",
            Person::Maya => "maya",
            Person::Declan => "declan",
            Person::Jin => "jin",
            Person::Sammy => "sammy",
            Person::Rex => "rex",
            Person::Hrothgar => "hrothgar",
            Person::Dan => "dan",
            Person::Evan => "evan",
            Person::ParentA => "parent_a",
            Person::ParentB => "parent_b",
            Person::InspectorA => "inspector_a",
            Person::InspectorB => "inspector_b",
            Person::Cosplayer => "cosplayer",
            Person::Coach => "coach",
            Person::Preppy => "preppy",
            Person::BandKid => "band",
            Person::Influencer => "influencer",
            Person::TinyKid => "tiny",
            Person::Trainer => "trainer",
            Person::Radio => "radio",
        }
    }

    pub fn parse(id: &str) -> Option<Person> {
        let k = id.trim().to_ascii_lowercase();
        Person::ALL.iter().copied().find(|p| p.id() == k || (k == "prof" && *p == Person::Professor))
    }

    #[cfg(test)]
    /// A one-line description of the signature look (for the docs and the review sheet).
    pub fn look(self) -> &'static str {
        match self {
            Person::Leo => "creepy twin: black-and-white stripes, huge unblinking eyes, a stitched seam, a striped bow",
            Person::Luna => "creepy twin: the same stripes inverted, the same stare, a bow",
            Person::Declan => "alt kid: black bell, a spiky 80s thrash-band logo on the front, studs, a mohawk, eyeliner",
            Person::Vance => "a grown man in a business suit: pinstripes, lapels, collar, red tie, briefcase, comb-over",
            Person::Zane => "sci-fi superfan: delta badge, antenna bobbers, glowing tube sword, star stickers, ray-gun pin",
            Person::Chloe => "lolita goth: black and burgundy, lace hem, ruffled skirt, headdress and bow, parasol",
            Person::Sammy => "slob: stains, crumbs, crooked hem and hat, untied shoe, flies, a bag of chips, a can on a string",
            Person::Beatrice => "awake for forty days: giant eye bags, bloodshot eyes, frizz, pencil behind the ear, sticky notes, a huge mug",
            Person::Arthur => "rich kid: navy blazer, gold chain, shades pushed up, slicked blond hair, a gold watch",
            Person::Grog => "bruiser: broad, bandana, scars, spiked pauldrons, an oak cask strapped across his back",
            Person::Rudy => "overclocker: soot, singed tufts, cracked goggles, a fire extinguisher on the belt",
            Person::Professor => "alchemist: white lab coat, test-tube rack, goggles, grey hair puff, bow tie",
            Person::Maya => "sniper: hood up, one scope lens, a long case on her back, camouflage scraps",
            Person::Jin => "gambler: green eyeshade, waistcoat, bow tie, cards in the band, dice earrings",
            Person::Rex => "mimic: split down the middle between your blue and his orange, a COPY tag",
            Person::Hrothgar => "Heartwood's mad battle-wizard: a moss robe, a crooked bent hat, wild hair, one eye too wide, a gnarled staff and an open book floating beside him",
            Person::Dan => "barbarian: a plain starter-grey bell in furs, a horned iron cap, war paint, braided beard, a studded belt and a big double-headed axe",
            Person::Evan => "stealth rogue: a deep cowl and a mask with only an eye slit, a knife bandolier, twin daggers, a tattered cloak, a notebook with your file in it",
            Person::Silas => "shady kid: hood lump, cap pulled low, a trench coat with pockets full of wrappers, watches and a calculator",
            Person::ParentA => "a parent: a long coat, a scarf, a worried tilt",
            Person::ParentB => "a parent: a felt hat, a handbag, a coat with a brooch",
            Person::InspectorA | Person::InspectorB => "inspector: tall and dark, a visor slit instead of a window, a silver tie plate, a serial number",
            Person::Cosplayer => "cosplayer: a cardboard-and-duct-tape mecha costume, a foam sword, a tall paper crest, a convention lanyard",
            Person::Coach => "coach: a red tracksuit with white stripes, a cap, a whistle on a lanyard, a clipboard and a stopwatch, a moustache",
            Person::Preppy => "preppy hall monitor: a navy blazer with a crest, a striped tie, a plaid hem, an orange HALL MONITOR sash, neat hair, round glasses, a clipboard",
            Person::BandKid => "marching-band ska kid: a checkered lower half, a braided band jacket, a plumed shako with a checker band, a trumpet hovering beside his head",
            Person::Influencer => "influencer: a pastel pink bell holding a selfie stick up and out, the phone and a ring light at its end (her face showing)",
            Person::TinyKid => "a tiny kid with a huge bot: a small bell with a controller, and a giant chunky robot towering behind",
            Person::Trainer => "the Trainer: a floating cyan screen with a status bar",
            Person::Radio => "the league radio: a speaker grille, a dial and an antenna",
        }
    }
}

/// `kid:leo`, `kid:parent_a`... Returns the person; the caller handles `rep:` names itself.
pub fn parse_figure(f: &str) -> Option<Person> {
    Person::parse(f.strip_prefix("kid:")?)
}

fn b(m: &mut Mesh, c: V3, size: V3, col: V3) {
    m.cuboid(c, size, col);
}

const DARK: V3 = [0.17, 0.19, 0.25];
const GLASS: V3 = [0.52, 0.72, 0.84];
const EYE: V3 = [0.08, 0.10, 0.16];
const WHITE: V3 = [0.95, 0.95, 0.93];
const BLACK: V3 = [0.05, 0.05, 0.06];

/// How the bell is drawn before the person's own details.
struct Shell {
    suit: V3,
    trim: V3,
    /// Body half-width scale and height (Frank is 21 wide and 34 tall).
    w: f32,
    h: f32,
    glass: V3,
    /// Leave off the roof lamp, the back hose, the name plate, the side clamps, the eyes.
    lamp: bool,
    hose: bool,
    plate: bool,
    clamps: bool,
    eyes: bool,
}

impl Shell {
    fn new(suit: V3) -> Shell {
        Shell { suit, trim: scale(suit, 0.72), w: 21.0, h: 34.0, glass: GLASS, lamp: true, hose: true, plate: true, clamps: true, eyes: true }
    }
    fn bare(mut self) -> Shell {
        self.lamp = false;
        self.hose = false;
        self.plate = false;
        self
    }
    /// Y of the window's centre and the top of the body.
    fn win_y(&self) -> f32 {
        4.0 + self.h * 0.82
    }
    fn top(&self) -> f32 {
        4.0 + self.h
    }
    fn draw(&self, m: &mut Mesh) {
        let (w, h) = (self.w, self.h);
        let cy = 4.0 + h * 0.5;
        for sx in [-1.0f32, 1.0] {
            b(m, [sx * 5.5, 2.0, 1.5], [7.0, 4.0, 11.0], DARK); // feet
            if self.clamps {
                b(m, [sx * (w * 0.5 + 1.3), 20.0, 0.0], [3.0, 9.0, 9.0], self.trim);
            }
        }
        b(m, [0.0, cy, 0.0], [w, h, 15.0], self.suit);
        b(m, [0.0, 5.5, 0.0], [w + 1.4, 3.0, 16.4], self.trim);
        b(m, [0.0, self.top() - 2.0, 0.0], [w + 1.4, 2.6, 16.4], self.trim);
        let wy = self.win_y();
        b(m, [0.0, wy, 7.6], [15.0, 11.0, 1.0], DARK);
        b(m, [0.0, wy, 8.2], [13.0, 9.0, 0.6], self.glass);
        if self.eyes {
            for sx in [-1.0f32, 1.0] {
                b(m, [sx * 2.6, wy + 0.4, 8.7], [2.0, 3.2, 0.5], EYE);
            }
            b(m, [-4.6, wy + 3.6, 8.7], [3.0, 0.8, 0.5], [0.85, 0.92, 0.97]);
        }
        if self.plate {
            b(m, [0.0, 15.0, 7.8], [9.0, 5.0, 0.5], [0.93, 0.92, 0.88]);
            b(m, [0.0, 15.0, 8.1], [6.0, 0.8, 0.4], [0.85, 0.2, 0.2]);
        }
        if self.lamp {
            b(m, [0.0, self.top() + 1.6, 0.0], [3.0, 4.0, 3.0], DARK);
            b(m, [0.0, self.top() + 4.4, 0.0], [5.0, 2.4, 5.0], [1.0, 0.85, 0.40]);
        }
        if self.hose {
            b(m, [6.5, 26.0, -9.0], [3.0, 20.0, 3.0], DARK);
        }
    }
}

/// Pupils and a ring: the eyes of the creepy twins and of the very tired.
fn wide_eyes(m: &mut Mesh, wy: f32, ring: V3, pupil: V3) {
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.4, wy + 0.3, 8.65], [4.6, 5.4, 0.4], ring);
        b(m, [sx * 3.4, wy + 0.3, 8.95], [1.4, 1.6, 0.4], pupil);
    }
}

/// Eyes hidden behind dark lenses (sunglasses, a visor).
fn shades(m: &mut Mesh, wy: f32, col: V3, z: f32) {
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.8, wy + 0.2, z], [5.6, 3.8, 0.6], col);
    }
    b(m, [0.0, wy + 0.8, z], [2.0, 0.6, 0.6], col);
}

/// A row of small ruffles or scallops along a horizontal line.
fn ruffle(m: &mut Mesh, y: f32, w: f32, n: usize, col: V3) {
    for k in 0..n {
        let x = -w * 0.5 + (k as f32 + 0.5) * w / n as f32;
        b(m, [x, y, 8.1], [w / n as f32 * 0.86, 1.5, 0.9], col);
    }
}

/// A figure made in the modtools (`config/characters/<id>/figure.json`) as a stage mesh.
pub fn build_custom(f: &pixbots_build::figure::Figure) -> Mesh {
    use pixbots_build::figure::Shape;
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    for p in &f.parts {
        match p.shape {
            Shape::Box if p.roll != 0.0 => {
                // tilt in the front face's plane first, then turn: the order `Mesh::cuboid_roll` under a placed yaw draws in
                m.place(p.pos, p.yaw);
                m.cuboid_roll([0.0; 3], p.size, p.roll, p.colour);
                m.place([0.0; 3], 0.0);
            }
            Shape::Box if p.yaw != 0.0 => m.cuboid_yaw(p.pos, p.size, p.yaw, p.colour),
            Shape::Box => m.cuboid(p.pos, p.size, p.colour),
            Shape::Frustum => m.frustum(p.pos, [p.size[0] * 0.5, p.size[2] * 0.5], [p.top[0] * 0.5, p.top[1] * 0.5], p.size[1], p.yaw, p.colour),
        }
    }
    m
}

/// Frank's suit colour (his sheet's and the scenes' placeholder).
pub const FRANK_BLUE: [f32; 3] = [0.30, 0.55, 0.83];

/// Every character drawn by code, by the id its figure file takes (`config/characters/<id>/figure.json`): Frank, the whole cast, and each
/// maker's rep friendly and cold (`rep_<maker>`, `rep_<maker>_cold`).
pub fn builtin_ids() -> Vec<String> {
    let mut v = vec!["frank".to_string()];
    v.extend(Person::ALL.iter().map(|p| p.id().to_string()));
    for (name, ..) in crate::scenery::BRANDS {
        let maker = name.split(' ').next().unwrap_or(name).to_lowercase();
        v.push(format!("rep_{maker}"));
        v.push(format!("rep_{maker}_cold"));
    }
    v
}

/// The id a scene actor's figure file would have: a cast member's, a rep's, or the actor's own (Frank is `frank`).
pub fn figure_id(actor: &str, person: Option<Person>, rep: Option<(usize, bool)>) -> String {
    if let Some(p) = person {
        return p.id().to_string();
    }
    if let Some((b, cold)) = rep {
        let maker = crate::scenery::BRANDS[b.min(7)].0.split(' ').next().unwrap_or("").to_lowercase();
        return if cold { format!("rep_{maker}_cold") } else { format!("rep_{maker}") };
    }
    actor.to_string()
}

/// The code's own drawing of a built-in character (None for an id that is not one).
pub fn build_builtin(id: &str) -> Option<Mesh> {
    if id == "frank" {
        return Some(crate::scenery::build_figure(FRANK_BLUE));
    }
    if let Some(p) = Person::ALL.into_iter().find(|p| p.id() == id) {
        return Some(build_person(p));
    }
    let rest = id.strip_prefix("rep_")?;
    let (maker, cold) = rest.strip_suffix("_cold").map_or((rest, false), |m| (m, true));
    let b = crate::reps::parse(maker)?;
    Some(crate::reps::build_rep_mood(b, if cold { crate::reps::Mood::Cold } else { crate::reps::Mood::Friendly }))
}

/// A built-in character as a figure the modtools can edit: the code's solids, written down as it draws them.
/// The stage mesh for a character with a figure file: the file's, or None to draw it from the code (an unedited export whose code drawing
/// has changed since: logged once per character).
pub fn figure_mesh(id: &str) -> Result<Option<Mesh>, String> {
    let (f, stamp) = pixbots_build::figure::load_stamped(id)?;
    let code = export_builtin(id).map(|c| c.fingerprint());
    if pixbots_build::figure::file_wins(&f, stamp.as_deref(), code.as_deref()) {
        return Ok(Some(build_custom(&f)));
    }
    static TOLD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    if let Ok(mut t) = TOLD.lock() {
        if !t.contains(&id.to_string()) {
            t.push(id.to_string());
            println!("[figure] {id}: its file is an unedited export and the game's drawing has changed since: drawing it from the code (run pixbots --export-cast --refresh to update the file)");
        }
    }
    Ok(None)
}

pub fn export_builtin(id: &str) -> Option<pixbots_build::figure::Figure> {
    let m = Mesh::recorded(|| build_builtin(id).unwrap_or_else(Mesh::new));
    let parts: Vec<_> = m
        .rec?
        .into_iter()
        .enumerate()
        .map(|(i, mut p)| {
            p.label = format!("part {}", i + 1);
            p
        })
        .collect();
    (!parts.is_empty()).then(|| pixbots_build::figure::Figure { name: id.to_string(), parts })
}

/// `fig:<id>`: a figure made in the modtools (the id; the file is read when the mesh is built).
pub fn parse_custom(f: &str) -> Option<String> {
    f.strip_prefix("fig:").map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn build_person(p: Person) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    match p {
        Person::Leo | Person::Luna => twin(&mut m, p == Person::Luna),
        Person::Declan => declan(&mut m),
        Person::Vance => vance(&mut m),
        Person::Zane => zane(&mut m),
        Person::Chloe => chloe(&mut m),
        Person::Sammy => sammy(&mut m),
        Person::Beatrice => beatrice(&mut m),
        Person::Arthur => arthur(&mut m),
        Person::Grog => grog(&mut m),
        Person::Rudy => rudy(&mut m),
        Person::Professor => professor(&mut m),
        Person::Maya => maya(&mut m),
        Person::Jin => jin(&mut m),
        Person::Rex => rex(&mut m),
        Person::Hrothgar => hrothgar(&mut m),
        Person::Dan => dan(&mut m),
        Person::Evan => evan(&mut m),
        Person::Silas => silas(&mut m),
        Person::ParentA => parent(&mut m, false),
        Person::ParentB => parent(&mut m, true),
        Person::InspectorA => inspector(&mut m, false),
        Person::InspectorB => inspector(&mut m, true),
        Person::Cosplayer => cosplayer(&mut m),
        Person::Coach => coach(&mut m),
        Person::Preppy => preppy(&mut m),
        Person::BandKid => band_kid(&mut m),
        Person::Influencer => influencer(&mut m),
        Person::TinyKid => tiny_kid(&mut m),
        Person::Trainer => trainer(&mut m),
        Person::Radio => radio(&mut m),
    }
    m
}

/// Leo (black body, white stripes) and Luna (white body, black stripes): seven vertical slabs, a window with huge unblinking eyes and a stitched seam, a bow.
fn twin(m: &mut Mesh, inverse: bool) {
    let (a, c) = if inverse { (WHITE, BLACK) } else { (BLACK, WHITE) };
    let mut sh = Shell::new(a).bare();
    sh.clamps = false;
    sh.trim = c;
    sh.glass = [0.80, 0.84, 0.86];
    sh.eyes = false;
    sh.draw(m);
    // stripes: the body is redrawn as seven slabs, alternating, a hair in front of the plain bell
    for k in 0..7 {
        let col = if k % 2 == 0 { a } else { c };
        b(m, [-9.0 + k as f32 * 3.0, 21.0, 0.0], [3.0, 34.2, 15.2], col);
    }
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 5.5, 2.0, 1.5], [7.0, 4.0, 11.0], if sx < 0.0 { a } else { c });
        // odd shoes
    }
    // the window again over the stripes, with eyes far too big, and no blink
    b(m, [0.0, 28.0, 7.7], [15.0, 11.0, 1.0], BLACK);
    b(m, [0.0, 28.0, 8.3], [13.0, 9.0, 0.6], [0.82, 0.85, 0.86]);
    wide_eyes(m, 28.0, WHITE, BLACK);
    // a stitched seam where a mouth would be, below the window: dark line with white stitches
    b(m, [0.0, 22.5, 7.9], [11.0, 0.7, 0.5], BLACK);
    for k in 0..7 {
        b(m, [-4.5 + k as f32 * 1.5, 22.5, 8.2], [0.5, 2.0, 0.4], c);
    }
    // a bow on the top (Luna: black, Leo: white, so the matching pair is mismatched)
    let bow = if inverse { BLACK } else { WHITE };
    b(m, [0.0, 39.0, 0.0], [2.0, 2.0, 2.0], scale(bow, 0.8));
    m.cuboid_roll([-3.5, 39.6, 0.0], [5.0, 2.4, 1.6], 0.35, bow);
    m.cuboid_roll([3.5, 39.6, 0.0], [5.0, 2.4, 1.6], -0.35, bow);
}

/// Declan: a black bell with a violet trim, a spiky thrash-band logo on the front, a mohawk, studs and smudged eyeliner.
fn declan(m: &mut Mesh) {
    let (black, violet, red) = ([0.06, 0.05, 0.08], [0.38, 0.16, 0.50], [0.85, 0.12, 0.14]);
    let mut sh = Shell::new(black);
    sh.trim = [0.12, 0.10, 0.14];
    sh.plate = false;
    sh.lamp = false;
    sh.draw(m);
    // eyeliner smudges under the eyes
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 2.6, 25.8, 8.75], [3.4, 1.1, 0.4], BLACK);
        b(m, [sx * 4.6, 25.2, 8.75], [1.0, 1.6, 0.4], BLACK);
    }
    // the band logo, white with a red shadow: a starburst of spikes over a sawblade bar
    let (cx, cy, z) = (0.0f32, 15.5, 7.9);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4 + 0.2;
        let len = if k % 2 == 0 { 12.0 } else { 7.5 };
        let c = [cx + a.cos() * len * 0.5, cy + a.sin() * len * 0.5];
        m.cuboid_roll([c[0] + 0.5, c[1] - 0.5, z], [len, 1.1, 0.3], a, red);
        m.cuboid_roll([c[0], c[1], z + 0.3], [len, 1.0, 0.3], a, WHITE);
    }
    b(m, [cx, cy, z + 0.5], [3.4, 3.4, 0.4], WHITE);
    b(m, [cx, cy, z + 0.8], [1.6, 1.6, 0.4], red);
    // a jagged wordmark above and below the star: rows of tall teeth leaning alternately, like a thrash-metal logo
    for (row, y) in [(0usize, 21.0f32), (1, 10.5)] {
        for k in 0..10 {
            let x = -9.0 + k as f32 * 2.0;
            let lean = if (k + row) % 2 == 0 { 0.32 } else { -0.32 };
            m.cuboid_roll([x, y, z], [0.9, 4.2 + (k % 3) as f32 * 0.7, 0.3], lean, if k % 3 == 0 { red } else { WHITE });
        }
    }
    for k in 0..9 {
        let x = -9.0 + k as f32 * 2.25;
        m.cuboid_roll([x, 8.8, z], [1.7, 1.7, 0.3], 0.785, if k % 2 == 0 { WHITE } else { red });
        // a sawblade of diamonds
    }
    // studded collar band and a mohawk
    for k in 0..9 {
        b(m, [-9.0 + k as f32 * 2.25, 36.0, 8.4], [0.9, 0.9, 0.9], [0.75, 0.77, 0.80]);
    }
    for (k, h) in [4.0f32, 6.5, 8.5, 7.0, 5.0].iter().enumerate() {
        m.frustum([0.0, 38.0, -4.0 + k as f32 * 2.4], [0.9, 1.1], [0.1, 0.2], *h, 0.0, if k % 2 == 0 { violet } else { BLACK });
    }
}

/// Vance: a pinstripe suit with lapels, a white shirt and collar, a red tie, a pocket square, a briefcase and a comb-over.
fn vance(m: &mut Mesh) {
    let (navy, stripe, shirt, tie) = ([0.13, 0.15, 0.27], [0.30, 0.33, 0.50], WHITE, [0.80, 0.10, 0.14]);
    let mut sh = Shell::new(navy);
    sh.w = 23.0;
    sh.h = 36.0;
    sh.trim = [0.10, 0.11, 0.20];
    sh.lamp = false;
    sh.hose = false;
    sh.plate = false;
    sh.clamps = false;
    sh.draw(m);
    for k in 0..6 {
        b(m, [-9.5 + k as f32 * 3.8, 20.0, 7.6], [0.35, 26.0, 0.3], stripe); // pinstripes
    }
    // shirt front and collar points under the window
    b(m, [0.0, 21.0, 7.9], [5.0, 15.0, 0.5], shirt);
    m.cuboid_roll([-2.4, 24.8, 8.2], [3.4, 1.6, 0.4], 0.6, shirt);
    m.cuboid_roll([2.4, 24.8, 8.2], [3.4, 1.6, 0.4], -0.6, shirt);
    // lapels: two long angled bars from the shoulders down to the button
    m.cuboid_roll([-4.4, 19.0, 8.0], [1.8, 13.0, 0.7], -0.30, [0.20, 0.22, 0.38]);
    m.cuboid_roll([4.4, 19.0, 8.0], [1.8, 13.0, 0.7], 0.30, [0.20, 0.22, 0.38]);
    m.cuboid_roll([-3.0, 24.5, 8.4], [3.0, 1.3, 0.5], 0.5, [0.24, 0.26, 0.44]); // the notch
    m.cuboid_roll([3.0, 24.5, 8.4], [3.0, 1.3, 0.5], -0.5, [0.24, 0.26, 0.44]);
    // the tie and its clip, a pocket square
    b(m, [0.0, 22.8, 8.4], [2.2, 1.8, 0.5], scale(tie, 0.85));
    m.cuboid_roll([0.0, 17.5, 8.4], [2.4, 9.0, 0.5], 0.0, tie);
    b(m, [0.0, 15.0, 8.7], [3.0, 0.5, 0.4], [0.8, 0.8, 0.82]);
    b(m, [7.0, 20.5, 8.0], [3.0, 1.0, 0.5], shirt);
    // a comb-over: a thin lock across a bald top
    b(m, [-1.0, 40.4, 0.0], [10.0, 0.6, 7.0], [0.35, 0.28, 0.20]);
    b(m, [-8.0, 38.0, 0.0], [1.4, 3.0, 8.0], [0.35, 0.28, 0.20]);
    // glasses: thin dark frames over the eyes, a briefcase and a watch
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.8, 29.4, 9.2], [5.2, 0.4, 0.4], BLACK);
        b(m, [sx * 3.8, 26.9, 9.2], [5.2, 0.4, 0.4], BLACK);
    }
    b(m, [17.0, 7.0, 1.0], [10.0, 9.0, 3.6], [0.35, 0.22, 0.12]);
    b(m, [17.0, 11.8, 1.0], [4.0, 1.0, 1.4], [0.7, 0.55, 0.2]);
}

/// Zane: a bright yellow uniform with a black collar and gold delta badge, antenna bobbers, a glowing tube sword, a ray-gun pin and star stickers.
fn zane(m: &mut Mesh) {
    let (yellow, gold, cyan) = ([0.95, 0.80, 0.14], [0.95, 0.72, 0.10], [0.20, 0.85, 1.0]);
    let mut sh = Shell::new(yellow);
    sh.lamp = false;
    sh.plate = false;
    sh.draw(m);
    // black collar yoke and the delta badge (a gold chevron on black)
    b(m, [0.0, 36.5, 8.0], [21.4, 3.0, 1.0], BLACK);
    b(m, [0.0, 17.0, 7.8], [8.0, 8.0, 0.5], BLACK);
    m.cuboid_roll([-1.6, 17.0, 8.1], [6.0, 1.3, 0.4], 1.2, gold);
    m.cuboid_roll([1.6, 17.0, 8.1], [6.0, 1.3, 0.4], -1.2, gold);
    b(m, [0.0, 14.8, 8.1], [1.3, 3.0, 0.4], gold);
    // a ray-gun pin and a few star stickers
    b(m, [6.5, 24.0, 7.9], [3.0, 1.4, 0.5], [0.8, 0.8, 0.85]);
    b(m, [7.8, 22.8, 7.9], [0.9, 1.6, 0.5], [0.8, 0.8, 0.85]);
    for (x, y) in [(-6.5f32, 11.0f32), (7.0, 10.0), (-7.5, 23.0)] {
        m.cuboid_roll([x, y, 7.9], [2.0, 0.6, 0.4], 0.0, [1.0, 1.0, 0.9]);
        m.cuboid_roll([x, y, 7.9], [2.0, 0.6, 0.4], 1.57, [1.0, 1.0, 0.9]);
    }
    // antenna bobbers on a headband
    b(m, [0.0, 38.8, 0.0], [15.0, 1.2, 7.0], BLACK);
    for sx in [-1.0f32, 1.0] {
        m.cuboid_roll([sx * 3.6, 43.0, 0.0], [0.7, 8.0, 0.7], -sx * 0.22, [0.7, 0.72, 0.75]);
        b(m, [sx * 4.6, 47.4, 0.0], [2.6, 2.6, 2.6], glow(cyan));
    }
    // a tube sword at the hip, glowing, and a thin visor of clear cyan over one eye
    b(m, [-15.5, 12.0, 2.0], [2.0, 6.0, 2.0], [0.30, 0.30, 0.34]);
    b(m, [-15.5, 24.0, 2.0], [1.6, 18.0, 1.6], glow(cyan));
    b(m, [-3.8, 28.4, 9.2], [5.2, 4.4, 0.3], [0.2, 0.85, 1.0]);
}

/// Chloe: black and burgundy, a ruffled skirt and lace hem, a headdress with a huge bow, a cross, and a parasol.
fn chloe(m: &mut Mesh) {
    let (black, burg, lace) = ([0.07, 0.05, 0.08], [0.45, 0.07, 0.17], [0.97, 0.95, 0.92]);
    let mut sh = Shell::new(black);
    sh.trim = burg;
    sh.lamp = false;
    sh.plate = false;
    sh.hose = false;
    sh.draw(m);
    // the skirt: tiers that flare below the body, with white lace at each edge
    b(m, [0.0, 7.0, 0.0], [26.0, 7.0, 19.0], burg);
    b(m, [0.0, 4.4, 0.0], [29.0, 3.0, 21.0], black);
    ruffle(m, 10.2, 25.0, 12, lace);
    for k in 0..14 {
        b(m, [-13.0 + k as f32 * 2.0, 3.0, 10.9], [1.4, 1.8, 0.8], lace); // the lace hem
    }
    // a bodice: crossed lacing down the front and a cross pendant
    for k in 0..4 {
        m.cuboid_roll([-1.2, 29.0 - k as f32 * 3.0 - 8.0, 8.0], [3.6, 0.5, 0.4], 0.5, lace);
        m.cuboid_roll([1.2, 29.0 - k as f32 * 3.0 - 8.0, 8.0], [3.6, 0.5, 0.4], -0.5, lace);
    }
    b(m, [0.0, 20.5, 8.2], [0.8, 3.6, 0.5], [0.8, 0.8, 0.85]);
    b(m, [0.0, 21.2, 8.2], [2.4, 0.8, 0.5], [0.8, 0.8, 0.85]);
    // collar lace, long lashes, a pale face tint
    ruffle(m, 34.5, 20.0, 10, lace);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 2.6, 30.4, 8.8], [3.2, 0.5, 0.4], BLACK);
    }
    // the headdress: a lace band, a big burgundy bow with black dots
    b(m, [0.0, 38.6, 0.0], [18.0, 1.6, 12.0], lace);
    b(m, [-9.0, 40.8, 2.0], [4.2, 3.4, 1.6], burg);
    m.cuboid_roll([-12.0, 41.2, 2.0], [5.5, 3.2, 1.6], 0.5, burg);
    m.cuboid_roll([-6.0, 41.2, 2.0], [5.5, 3.2, 1.6], -0.5, burg);
    // the parasol, closed against the side: a handle and a black canopy cone with a lace tip
    b(m, [-17.5, 14.0, 1.0], [1.0, 26.0, 1.0], [0.25, 0.20, 0.22]);
    m.frustum([-17.5, 20.0, 1.0], [3.4, 3.4], [0.2, 0.2], 18.0, 0.0, burg);
    b(m, [-17.5, 39.0, 1.0], [1.0, 3.0, 1.0], lace);
}

/// Sammy: a stained, rumpled bell with a crooked hem, a crooked hat, an untied shoe, crumbs, flies, a bag of chips and a can on a string.
fn sammy(m: &mut Mesh) {
    let grub = [0.50, 0.44, 0.34];
    let mut sh = Shell::new(grub);
    sh.trim = [0.38, 0.32, 0.24];
    sh.glass = [0.50, 0.62, 0.66];
    sh.plate = false;
    sh.draw(m);
    // stains and crumbs: mustard, ketchup, grease
    for (x, y, w, h, col) in [
        (-5.0f32, 22.0f32, 4.0f32, 3.0f32, [0.82, 0.66, 0.12]),
        (4.0, 17.0, 3.0, 5.0, [0.62, 0.10, 0.08]),
        (-3.0, 11.0, 6.0, 2.0, [0.28, 0.22, 0.14]),
        (7.0, 26.0, 2.0, 2.0, [0.82, 0.66, 0.12]),
    ] {
        b(m, [x, y, 7.9], [w, h, 0.4], col);
    }
    for (x, y) in [(-8.0f32, 8.0f32), (-2.0, 13.5), (3.0, 9.0), (8.0, 14.0), (0.0, 19.5)] {
        b(m, [x, y, 8.0], [0.8, 0.8, 0.5], [0.85, 0.72, 0.45]);
    }
    // an untucked, crooked hem: a flap that hangs lower on one side
    b(m, [-6.0, 3.0, 8.0], [9.0, 5.0, 1.0], [0.40, 0.34, 0.26]);
    b(m, [-8.0, 6.0, 8.1], [3.0, 4.0, 0.8], [0.40, 0.34, 0.26]);
    // an untied shoe: a long loose lace
    b(m, [6.0, 0.6, 8.5], [5.0, 0.5, 0.5], WHITE);
    b(m, [10.0, 0.5, 9.5], [0.5, 0.5, 4.0], WHITE);
    // a crooked paper hat, a flat lump of a hat tipping off one side
    m.frustum([-3.0, 38.0, 0.0], [8.0, 6.5], [4.0, 3.0], 5.5, 0.4, [0.55, 0.30, 0.20]);
    // a can on a string, a bag of chips in the clamp, and flies
    b(m, [15.8, 20.0, 4.0], [0.4, 12.0, 0.4], [0.5, 0.5, 0.5]);
    b(m, [15.8, 12.0, 4.0], [3.6, 4.5, 3.6], [0.70, 0.72, 0.76]);
    b(m, [-14.5, 18.0, 6.0], [5.0, 8.0, 1.6], [0.90, 0.40, 0.12]);
    b(m, [-14.5, 21.5, 6.0], [5.2, 1.0, 1.8], [0.95, 0.85, 0.2]);
    for (x, y, z) in [(-6.0f32, 44.0f32, 3.0f32), (-2.0, 46.5, -2.0), (3.0, 43.5, 4.0)] {
        b(m, [x, y, z], [0.8, 0.8, 0.8], BLACK);
    }
}

/// Beatrice: awake for forty days: a pale grey-green bell, giant dark eye bags, bloodshot eyes, frizz, a pencil, sticky notes and a huge mug.
fn beatrice(m: &mut Mesh) {
    let mut sh = Shell::new([0.55, 0.66, 0.62]);
    sh.eyes = false;
    sh.glass = [0.62, 0.74, 0.74];
    sh.plate = false;
    sh.draw(m);
    // heavy purple bags under half-lidded, bloodshot eyes
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.3, 25.5, 8.6], [5.4, 2.4, 0.4], [0.36, 0.22, 0.42]);
        b(m, [sx * 3.3, 28.4, 8.6], [4.4, 3.4, 0.4], [0.97, 0.90, 0.88]); // a too-white eye
        b(m, [sx * 3.3, 29.6, 8.9], [4.6, 1.4, 0.4], [0.40, 0.32, 0.34]); // a heavy lid
        b(m, [sx * 3.3, 27.9, 9.0], [1.2, 1.4, 0.4], EYE);
        for k in 0..3 {
            m.cuboid_roll([sx * 3.3 + (k as f32 - 1.0) * 1.3, 28.0, 8.9], [0.3, 2.4, 0.3], (k as f32 - 1.0) * 0.6, [0.85, 0.12, 0.10]);
            // red veins
        }
    }
    // frizz: wild tufts up and out
    for (k, (x, h)) in [(-8.0f32, 4.0f32), (-5.0, 6.5), (-2.0, 5.0), (1.0, 7.0), (4.0, 5.5), (7.0, 6.0), (9.0, 3.5)].iter().enumerate() {
        m.cuboid_yaw([*x, 38.0 + h * 0.5, (k as f32 - 3.0) * 0.8], [2.0, *h, 1.8], x * 0.1, [0.28, 0.20, 0.14]);
    }
    b(m, [-6.0, 36.5, 5.0], [0.7, 4.0, 0.7], [0.95, 0.78, 0.15]); // a pencil behind the ear
                                                                  // sticky notes all over, and a notebook in the pocket
    for (x, y, col) in [(-7.5f32, 14.0f32, [1.0, 0.95, 0.4]), (5.0, 12.0, [1.0, 0.7, 0.8]), (-3.0, 19.0, [0.6, 0.95, 0.7]), (7.5, 20.0, [1.0, 0.95, 0.4])] {
        b(m, [x, y, 7.9], [3.4, 3.4, 0.4], col);
    }
    b(m, [-14.5, 22.0, 5.0], [5.0, 8.0, 3.0], [0.20, 0.30, 0.55]); // a notebook
                                                                   // an enormous mug, steaming
    b(m, [15.5, 14.0, 4.0], [7.0, 9.0, 6.0], [0.92, 0.92, 0.88]);
    b(m, [15.5, 17.5, 4.0], [5.6, 1.2, 4.8], [0.30, 0.18, 0.10]);
    b(m, [19.8, 14.0, 4.0], [1.6, 5.0, 1.6], [0.92, 0.92, 0.88]);
    b(m, [15.5, 21.0, 4.0], [0.8, 3.0, 0.8], [0.85, 0.85, 0.85]);
}

/// Arthur: a navy blazer with gold buttons, a popped collar, a gold chain, a pocket handkerchief, slicked hair and shades pushed up.
fn arthur(m: &mut Mesh) {
    let (navy, gold) = ([0.12, 0.16, 0.38], [0.95, 0.78, 0.20]);
    let mut sh = Shell::new(navy);
    sh.trim = gold;
    sh.plate = false;
    sh.draw(m);
    for k in 0..3 {
        b(m, [3.0, 22.0 - k as f32 * 4.0, 7.9], [1.4, 1.4, 0.5], gold); // blazer buttons
    }
    b(m, [-6.0, 19.0, 8.0], [3.6, 2.4, 0.5], WHITE); // a handkerchief
    for k in 0..6 {
        let a = k as f32 / 5.0 * 3.1416;
        b(m, [a.cos() * -4.6, 22.5 - a.sin() * 5.0, 8.2], [1.0, 1.0, 0.5], gold);
        // a gold chain in a U
    }
    b(m, [0.0, 17.0, 8.3], [2.4, 2.4, 0.5], gold);
    b(m, [-15.0, 15.0, 1.0], [2.0, 2.0, 7.0], gold); // a gold watch on the clamp
    b(m, [-8.0, 37.5, 5.0], [3.0, 3.0, 1.0], [0.95, 0.95, 0.95]); // popped collar
    b(m, [8.0, 37.5, 5.0], [3.0, 3.0, 1.0], [0.95, 0.95, 0.95]);
    b(m, [0.0, 40.0, 0.0], [14.0, 2.0, 11.0], [0.90, 0.78, 0.35]); // slicked blond hair
    b(m, [0.0, 41.5, -2.0], [10.0, 1.6, 7.0], [0.93, 0.82, 0.42]);
    shades(m, 37.2, [0.05, 0.05, 0.08], 8.9); // sunglasses pushed up onto the forehead: on the band above the window, in front of it (they sat inside the glass)
}

/// Grog: broad, a red-brown bell, a bandana, spiked pauldrons, scars, and an oak cask strapped across his back.
fn grog(m: &mut Mesh) {
    let mut sh = Shell::new([0.62, 0.30, 0.18]);
    sh.w = 25.0;
    sh.h = 36.0;
    sh.plate = false;
    sh.hose = false;
    sh.draw(m);
    b(m, [0.0, 40.0, 0.0], [26.0, 2.8, 17.0], [0.80, 0.12, 0.12]); // bandana
    b(m, [13.0, 38.0, 1.0], [2.0, 5.0, 3.0], [0.80, 0.12, 0.12]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 14.0, 37.0, 0.0], [5.0, 3.0, 9.0], [0.30, 0.26, 0.26]); // pauldrons with spikes
        for k in 0..2 {
            m.frustum([sx * 14.0, 38.5, -2.0 + k as f32 * 4.0], [1.0, 1.0], [0.1, 0.1], 4.0, 0.0, [0.85, 0.85, 0.80]);
        }
    }
    for k in 0..3 {
        m.cuboid_roll([-3.0 + k as f32 * 0.9, 29.5, 8.8], [0.4, 4.0, 0.3], 0.5, [0.70, 0.60, 0.55]);
        // scars across the window
    }
    b(m, [0.0, 29.6, 8.9], [14.0, 1.0, 0.4], [0.45, 0.14, 0.10]); // a heavy brow
                                                                  // the cask: an oak barrel lying across his back, bulged in the middle, with iron hoops, a bung and a tap, held by two leather straps over his chest
    let (oak, hoop) = ([0.55, 0.36, 0.18], [0.20, 0.20, 0.22]);
    b(m, [0.0, 27.0, -11.5], [22.0, 14.0, 13.0], oak);
    b(m, [0.0, 27.0, -11.5], [14.0, 17.0, 16.0], oak); // the belly
    for x in [-9.0f32, -4.0, 4.0, 9.0] {
        b(m, [x, 27.0, -11.5], [1.2, 17.6, 16.6], hoop); // iron hoops
    }
    b(m, [0.0, 27.0, -11.5], [22.4, 0.9, 13.4], scale(oak, 0.6)); // a stave seam
    b(m, [0.0, 35.6, -11.5], [3.0, 1.6, 3.0], [0.30, 0.20, 0.10]); // the bung
    b(m, [12.5, 25.0, -11.5], [3.0, 2.0, 2.0], [0.75, 0.62, 0.20]); // a brass tap
    b(m, [14.0, 23.0, -11.5], [1.2, 3.0, 1.2], [0.75, 0.62, 0.20]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 7.5, 34.0, 0.0], [2.2, 3.0, 17.0], [0.25, 0.16, 0.10]); // straps over the shoulders
        b(m, [sx * 7.5, 25.0, 7.7], [2.2, 20.0, 0.5], [0.25, 0.16, 0.10]); // and down the chest
        b(m, [sx * 7.5, 16.0, 7.9], [3.0, 1.6, 0.4], [0.75, 0.62, 0.20]); // buckles
    }
}

/// Rudy: scorched: soot patches, singed hair tufts, cracked goggles on the forehead and a fire extinguisher on the belt.
fn rudy(m: &mut Mesh) {
    let mut sh = Shell::new([0.55, 0.30, 0.18]);
    sh.plate = false;
    sh.draw(m);
    for (x, y, w, h) in [(-5.0f32, 24.0f32, 8.0f32, 7.0f32), (5.0, 12.0, 7.0, 9.0), (-3.0, 9.0, 9.0, 3.0), (0.0, 36.0, 17.0, 2.0)] {
        b(m, [x, y, 7.9], [w, h, 0.4], [0.10, 0.08, 0.07]); // soot
    }
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 4.0, 38.0 + 3.0, 0.0], [5.0, 1.8, 5.0], [0.65, 0.62, 0.60]); // goggle lenses on the forehead
        b(m, [sx * 4.0, 38.9, 0.0], [5.4, 2.4, 5.4], [0.20, 0.18, 0.18]);
    }
    b(m, [0.0, 39.5, 0.0], [20.0, 1.0, 6.0], [0.25, 0.22, 0.20]); // goggle strap
    m.cuboid_roll([-3.5, 41.6, 3.3], [0.4, 3.0, 0.3], 0.7, [0.1, 0.1, 0.1]); // cracks
    for (k, (x, h)) in [(-7.0f32, 3.0f32), (-3.0, 5.0), (2.0, 4.0), (6.0, 6.0)].iter().enumerate() {
        m.cuboid_yaw([*x, 40.0 + h * 0.5 + 1.5, (k as f32 - 1.5) * 1.2], [1.8, *h, 1.8], 0.3, [0.30, 0.20, 0.10]);
        // singed tufts
    }
    b(m, [-15.5, 12.0, 3.0], [4.0, 11.0, 4.0], [0.85, 0.10, 0.10]); // fire extinguisher
    b(m, [-15.5, 18.4, 3.0], [2.0, 2.0, 2.0], [0.2, 0.2, 0.2]);
    b(m, [10.0, 44.0, 0.0], [1.5, 3.0, 1.5], [0.55, 0.55, 0.55]); // a wisp of smoke
}

/// Professor P.: a white lab coat, a test-tube rack on the chest, goggles, a grey hair puff and a bow tie.
fn professor(m: &mut Mesh) {
    let mut sh = Shell::new([0.93, 0.94, 0.95]);
    sh.trim = [0.72, 0.76, 0.80];
    sh.plate = false;
    sh.draw(m);
    b(m, [0.0, 21.0, 8.0], [0.5, 22.0, 0.3], [0.7, 0.72, 0.75]); // the coat's front seam
    for (k, col) in [[0.2, 0.9, 0.3], [0.9, 0.2, 0.7], [1.0, 0.7, 0.1], [0.2, 0.7, 1.0]].iter().enumerate() {
        b(m, [-5.4 + k as f32 * 3.6, 17.5, 8.4], [1.8, 5.0, 1.4], glow(*col)); // test tubes
    }
    b(m, [0.0, 14.6, 8.4], [15.5, 1.2, 1.6], [0.4, 0.3, 0.2]);
    b(m, [0.0, 24.0, 8.4], [4.0, 1.8, 0.8], [0.7, 0.1, 0.15]); // a bow tie
    b(m, [-2.4, 24.0, 8.4], [2.0, 2.4, 0.8], [0.7, 0.1, 0.15]);
    b(m, [2.4, 24.0, 8.4], [2.0, 2.4, 0.8], [0.7, 0.1, 0.15]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 4.0, 28.4, 9.2], [5.6, 5.0, 0.5], [0.3, 0.9, 0.5]); // green goggle lenses
        b(m, [sx * 4.0, 28.4, 9.0], [6.4, 5.8, 0.3], [0.3, 0.3, 0.32]);
    }
    for (x, h) in [(-7.0f32, 4.0f32), (-3.0, 6.0), (1.0, 7.0), (5.0, 5.0), (8.0, 3.5)] {
        b(m, [x, 38.0 + h * 0.5, 0.0], [3.6, h, 6.0], [0.78, 0.78, 0.76]); // a hair puff
    }
}

/// Maya: a hood up, one scope lens, a long case on the back and camouflage scraps.
fn maya(m: &mut Mesh) {
    let mut sh = Shell::new([0.32, 0.40, 0.30]);
    sh.plate = false;
    sh.lamp = false;
    sh.draw(m);
    b(m, [0.0, 40.0, 0.0], [22.0, 5.0, 17.0], [0.26, 0.33, 0.24]); // the hood
    b(m, [0.0, 36.0, 7.6], [20.0, 2.0, 1.4], [0.22, 0.28, 0.20]);
    for (x, y, w, h, col) in
        [(-6.0f32, 12.0f32, 6.0f32, 5.0f32, [0.50, 0.46, 0.30]), (6.0, 18.0, 5.0, 6.0, [0.20, 0.26, 0.18]), (-4.0, 22.0, 4.0, 4.0, [0.45, 0.50, 0.32])]
    {
        b(m, [x, y, 7.9], [w, h, 0.4], col);
    }
    b(m, [3.8, 28.2, 9.5], [6.2, 6.2, 0.5], [0.10, 0.10, 0.12]); // one scope lens, ringed
    b(m, [3.8, 28.2, 9.8], [4.6, 4.6, 0.4], glow([1.0, 0.25, 0.20]));
    b(m, [-8.0, 33.0, 8.8], [0.5, 8.0, 0.3], [0.2, 0.2, 0.2]); // the strap
    b(m, [0.0, 24.0, -10.0], [6.0, 34.0, 5.0], [0.18, 0.18, 0.20]); // a long rifle case on the back
    b(m, [0.0, 41.5, -10.0], [4.0, 3.0, 4.0], [0.30, 0.30, 0.34]);
}

/// Jin: a green eyeshade, a waistcoat and bow tie, cards in the band, dice for earrings.
fn jin(m: &mut Mesh) {
    let mut sh = Shell::new([0.50, 0.12, 0.14]);
    sh.plate = false;
    sh.draw(m);
    b(m, [0.0, 38.4, 4.0], [21.0, 1.6, 12.0], [0.10, 0.50, 0.28]); // eyeshade band
    b(m, [0.0, 35.5, 9.0], [17.0, 2.8, 1.4], [0.12, 0.55, 0.30]); // visor brim over the window
    for k in 0..4 {
        m.cuboid_yaw([-4.5 + k as f32 * 3.0, 38.5, 5.0], [2.6, 0.3, 3.8], 0.0, WHITE); // cards tucked in the band
        b(m, [-4.5 + k as f32 * 3.0, 38.8, 5.0], [1.0, 0.3, 1.0], if k % 2 == 0 { [0.85, 0.1, 0.1] } else { BLACK });
    }
    b(m, [0.0, 20.0, 7.9], [11.0, 14.0, 0.5], [0.08, 0.06, 0.08]); // waistcoat
    for k in 0..3 {
        b(m, [0.0, 24.0 - k as f32 * 3.4, 8.3], [1.0, 1.0, 0.4], [0.9, 0.75, 0.2]);
    }
    b(m, [0.0, 26.0, 8.3], [2.4, 1.6, 0.5], WHITE);
    b(m, [-2.6, 26.0, 8.3], [2.4, 2.6, 0.5], [0.1, 0.1, 0.1]); // a bow tie
    b(m, [2.6, 26.0, 8.3], [2.4, 2.6, 0.5], [0.1, 0.1, 0.1]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 11.8, 26.0, 2.0], [2.2, 2.2, 2.2], WHITE); // dice earrings
        b(m, [sx * 11.8, 26.0, 3.2], [0.5, 0.5, 0.4], BLACK);
    }
}

/// Rex: split down the middle, half your blue (the player's colours) and half his orange, with a paper COPY tag and a cardboard clipboard.
fn rex(m: &mut Mesh) {
    let (blue, orange) = ([0.30, 0.55, 0.83], [0.91, 0.53, 0.23]);
    let mut sh = Shell::new(orange);
    sh.plate = false;
    sh.draw(m);
    b(m, [-5.3, 21.0, 0.2], [10.8, 34.2, 15.2], blue);
    b(m, [-5.3, 5.5, 0.2], [11.4, 3.0, 16.6], scale(blue, 0.72));
    b(m, [-5.3, 36.0, 0.2], [11.4, 2.6, 16.6], scale(blue, 0.72));
    // one window, his own, across the seam (a second "copied" window on the blue half overlapped it and read as a broken face)
    b(m, [0.0, 21.0, 8.0], [0.5, 33.0, 0.4], BLACK); // the seam
    b(m, [-5.0, 15.0, 8.0], [9.0, 5.0, 0.5], WHITE); // a COPY tag
    for k in 0..4 {
        b(m, [-8.0 + k as f32 * 2.2, 15.0, 8.4], [1.2, 3.0, 0.3], [0.8, 0.12, 0.12]);
    }
    b(m, [-0.0, 38.6, 0.0], [3.0, 4.0, 3.0], DARK);
    b(m, [-2.6, 42.4, 0.0], [5.0, 2.4, 5.0], [1.0, 0.85, 0.40]);
    b(m, [2.6, 42.4, 0.0], [5.0, 2.4, 5.0], [1.0, 0.85, 0.40]); // two lamps: one his, one the copy
}

/// Hrothgar, Heartwood's mad battle-wizard: a moss-green robe with bark trim, a crooked bent hat, wild white hair and an uneven beard, one eye too wide,
/// a gnarled staff and an open book that both float beside him (nothing holds them), leaf motifs on the hat band.
fn hrothgar(m: &mut Mesh) {
    let (robe, bark, leaf, amber) = ([0.26, 0.40, 0.22], [0.36, 0.24, 0.14], [0.45, 0.70, 0.25], [1.0, 0.65, 0.15]);
    let mut sh = Shell::new(robe);
    sh.trim = bark;
    sh.w = 22.0;
    sh.lamp = false;
    sh.plate = false;
    sh.eyes = false;
    sh.draw(m);
    b(m, [0.0, 6.0, 0.0], [27.0, 7.0, 19.0], robe); // a robe that flares at the foot
    b(m, [0.0, 3.0, 0.0], [28.0, 1.2, 20.0], bark);
    for k in 0..5 {
        m.cuboid_roll([-8.0 + k as f32 * 4.0, 9.5, 9.6], [2.6, 1.0, 0.4], if k % 2 == 0 { 0.5 } else { -0.5 }, leaf);
        // leaf trim along the hem
    }
    // mad eyes: one huge and ringed, one a squint, the pupils pointing different ways
    b(m, [-3.4, 28.3, 8.65], [5.0, 5.8, 0.4], WHITE);
    b(m, [-3.0, 28.5, 8.95], [1.3, 1.5, 0.4], glow(amber));
    b(m, [3.4, 28.4, 8.65], [4.0, 2.4, 0.4], WHITE);
    b(m, [3.8, 28.4, 8.95], [1.2, 1.2, 0.4], glow(amber));
    m.cuboid_roll([3.4, 30.6, 9.1], [4.6, 0.9, 0.4], -0.35, [0.85, 0.85, 0.82]); // wild brows
    m.cuboid_roll([-3.4, 31.4, 9.1], [4.6, 0.9, 0.4], 0.25, [0.85, 0.85, 0.82]);
    // wild white hair out at the sides, under the hat
    for (k, (x, y, w, h)) in
        [(-12.0f32, 35.0f32, 3.0f32, 6.0f32), (-13.5, 31.0, 2.5, 5.0), (12.0, 35.5, 3.0, 5.0), (13.5, 30.5, 2.5, 6.0), (-12.5, 27.0, 2.0, 4.0)]
            .iter()
            .enumerate()
    {
        m.cuboid_roll([*x, *y, 0.5], [*w, *h, 7.0], if k % 2 == 0 { 0.4 } else { -0.5 }, [0.90, 0.90, 0.88]);
    }
    // an uneven beard: long on one side, a tangle
    for (x, h) in [(-5.5f32, 6.0f32), (-2.0, 12.0), (1.5, 9.0), (4.8, 5.0)] {
        b(m, [x, 22.0 - h * 0.5, 8.4], [2.6, h, 0.8], [0.88, 0.88, 0.86]);
    }
    // the crooked hat: a tilted brim and three stacked sections that bend over to one side, a band with leaves, a buckle
    m.cuboid_roll([0.0, 38.4, 0.0], [21.0, 1.2, 16.0], 0.12, [0.20, 0.30, 0.16]);
    m.frustum([-1.0, 38.8, 0.0], [8.5, 7.5], [5.5, 5.0], 6.0, 0.0, [0.22, 0.34, 0.18]);
    m.frustum([-2.5, 44.6, 0.0], [5.5, 5.0], [3.2, 3.0], 6.0, 0.0, [0.22, 0.34, 0.18]);
    m.frustum([-6.0, 50.4, 0.0], [3.2, 3.0], [0.6, 0.6], 6.0, 0.0, [0.20, 0.31, 0.16]); // the tip flops over
    b(m, [-1.2, 39.8, 0.0], [17.5, 1.4, 14.0], bark);
    for k in 0..3 {
        m.cuboid_roll([-5.0 + k as f32 * 4.5, 40.4, 7.5], [3.0, 1.2, 0.5], 0.6 - k as f32 * 0.5, leaf);
        // leaves on the band
    }
    // a gnarled staff floating at his left (nothing touches it): a twisted bark shaft ending in a knot with a glowing green heart
    let sx = -21.0;
    for k in 0..6 {
        let (y, dx) = (10.0 + k as f32 * 5.5, ((k as f32) * 1.3).sin() * 0.9);
        b(m, [sx + dx, y + 1.0, 3.0], [1.8 + (k % 2) as f32 * 0.5, 6.4, 1.8], if k % 2 == 0 { bark } else { scale(bark, 0.8) });
    }
    for (dx, dy, r) in [(-2.0f32, 44.0f32, 0.9f32), (2.2, 45.0, -0.9), (0.0, 46.5, 0.2), (-1.0, 42.0, 0.6)] {
        m.cuboid_roll([sx + dx, dy, 3.0], [1.3, 5.0, 1.3], r, bark); // gnarled, curling prongs
    }
    b(m, [sx, 44.0, 3.0], [3.4, 3.4, 3.4], glow(leaf)); // a glowing heart in the crook
                                                        // an open book floating at his right, tilted: two pages and a spine, glowing runes, a few sparks
    let bx = 21.5;
    m.cuboid_roll([bx - 3.6, 24.0, 3.0], [7.0, 9.5, 0.8], 0.22, [0.92, 0.88, 0.74]);
    m.cuboid_roll([bx + 3.6, 24.5, 3.0], [7.0, 9.5, 0.8], -0.12, [0.92, 0.88, 0.74]);
    b(m, [bx, 23.4, 2.6], [1.2, 10.0, 1.4], [0.35, 0.18, 0.10]);
    for k in 0..4 {
        b(m, [bx - 4.5 + (k % 2) as f32 * 8.0, 26.0 - (k / 2) as f32 * 2.6, 3.5], [3.8, 0.5, 0.3], glow(leaf));
        // runes
    }
    for (dx, dy) in [(-3.0f32, 31.0f32), (3.0, 33.0), (0.0, 35.5)] {
        b(m, [bx + dx, dy, 3.0], [0.9, 0.9, 0.9], glow(amber)); // sparks
    }
    for (dx, dy) in [(-2.0f32, 6.0f32), (2.0, 4.5)] {
        b(m, [sx + dx, dy, 3.0], [0.7, 0.7, 0.7], glow(leaf)); // sparks under the staff
    }
}

/// Dan, the barbarian: a plain starter-grey bell (no custom parts, no Mythic anything) wearing furs: a horned iron cap, a shaggy fur mantle, a bare braided beard,
/// war paint across the window, a studded belt and a big double-headed axe at his side.
fn dan(m: &mut Mesh) {
    let (fur, iron, leather) = ([0.55, 0.40, 0.25], [0.58, 0.60, 0.64], [0.30, 0.20, 0.12]);
    let mut sh = Shell::new([0.55, 0.56, 0.58]);
    sh.w = 23.0;
    sh.h = 36.0;
    sh.plate = false;
    sh.lamp = false;
    sh.draw(m);
    // a shaggy fur mantle over the shoulders and down one side, in ragged tufts
    b(m, [0.0, 36.5, 0.0], [26.0, 4.0, 18.0], fur);
    for (k, (x, y, w, h)) in [
        (-11.0f32, 31.0f32, 4.0f32, 8.0f32),
        (-8.0, 30.0, 3.0, 10.0),
        (-4.0, 31.5, 3.5, 7.0),
        (4.0, 31.0, 3.0, 8.0),
        (8.0, 30.5, 3.5, 9.0),
        (11.0, 31.0, 4.0, 7.0),
    ]
    .iter()
    .enumerate()
    {
        m.cuboid_roll([*x, *y, 8.2], [*w, *h, 1.2], if k % 2 == 0 { 0.12 } else { -0.12 }, if k % 2 == 0 { fur } else { scale(fur, 0.8) });
    }
    // war paint: three red slashes across the window, and a heavy scowling brow
    for k in 0..3 {
        m.cuboid_roll([-4.0 + k as f32 * 3.6, 27.6, 9.0], [0.9, 7.0, 0.3], 0.55, [0.80, 0.12, 0.10]);
    }
    m.cuboid_roll([-3.5, 30.8, 9.0], [5.0, 1.1, 0.4], -0.35, [0.14, 0.10, 0.08]);
    m.cuboid_roll([3.5, 30.8, 9.0], [5.0, 1.1, 0.4], 0.35, [0.14, 0.10, 0.08]);
    // a horned iron cap: a dome and two curved horns (a stack of tilted blocks)
    b(m, [0.0, 40.0, 0.0], [18.0, 3.6, 13.0], iron);
    b(m, [0.0, 38.4, 8.0], [18.4, 1.2, 3.0], scale(iron, 0.8));
    for sx in [-1.0f32, 1.0] {
        m.cuboid_roll([sx * 10.0, 41.5, 0.0], [3.0, 5.0, 3.0], -sx * 0.5, [0.92, 0.90, 0.80]);
        m.cuboid_roll([sx * 12.4, 45.0, 0.0], [2.4, 5.0, 2.4], -sx * 0.2, [0.92, 0.90, 0.80]);
        m.cuboid_roll([sx * 12.8, 49.0, 0.0], [1.6, 4.0, 1.6], sx * 0.35, [0.95, 0.93, 0.86]);
    }
    // a braided beard hanging below the window, two plaits
    for sx in [-1.0f32, 1.0] {
        for k in 0..4 {
            b(m, [sx * 3.0, 22.5 - k as f32 * 2.4, 8.4], [2.2, 2.6, 1.0], if k % 2 == 0 { [0.40, 0.26, 0.14] } else { [0.30, 0.19, 0.10] });
        }
        b(m, [sx * 3.0, 12.6, 8.4], [1.4, 1.4, 1.0], [0.8, 0.2, 0.15]);
    }
    // a studded belt and a joke tape measure ("measure twice, then hit it")
    b(m, [0.0, 11.0, 7.9], [23.4, 3.0, 0.6], leather);
    for k in 0..7 {
        b(m, [-9.0 + k as f32 * 3.0, 11.0, 8.3], [1.0, 1.0, 0.4], [0.80, 0.80, 0.82]);
    }
    b(m, [-8.0, 8.0, 8.2], [3.4, 3.4, 1.0], [0.95, 0.80, 0.10]);
    // the axe: a long handle at his side and a double-headed blade
    b(m, [17.5, 22.0, 3.0], [1.6, 38.0, 1.6], leather);
    for sx in [-1.0f32, 1.0] {
        m.cuboid_roll([17.5 + sx * 4.5, 36.0, 3.0], [8.0, 8.0, 1.2], sx * 0.15, iron);
        m.cuboid_roll([17.5 + sx * 7.5, 36.0, 3.0], [2.0, 10.0, 1.0], sx * 0.15, [0.85, 0.87, 0.92]);
        // the sharp edges
    }
    b(m, [17.5, 41.5, 3.0], [1.2, 3.0, 1.2], iron);
}

/// Evan, the stealth rogue: a slim, dark grey-green bell under a deep cowl, a cloth mask over everything but a narrow slit for the eyes, a bandolier of throwing
/// knives, twin daggers at the hips, a tattered cloak with a ragged hem and soft dark boots. (He still carries the little notebook with your file in it.)
fn evan(m: &mut Mesh) {
    let (cloak, dark, steel) = ([0.16, 0.19, 0.20], [0.08, 0.09, 0.10], [0.80, 0.84, 0.90]);
    let mut sh = Shell::new([0.22, 0.26, 0.27]);
    sh.w = 18.0;
    sh.h = 38.0;
    sh.trim = dark;
    sh.lamp = false;
    sh.hose = false;
    sh.plate = false;
    sh.clamps = false;
    sh.eyes = false;
    sh.draw(m);
    let wy = 4.0 + 38.0 * 0.82;
    // the mask: the window is covered but for a narrow slit with two glinting eyes
    b(m, [0.0, wy + 2.8, 8.9], [14.0, 3.6, 0.5], dark);
    b(m, [0.0, wy - 2.8, 8.9], [14.0, 4.2, 0.5], dark);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.2, wy, 8.7], [2.6, 1.2, 0.4], [0.9, 0.95, 0.85]);
        b(m, [sx * 3.2, wy, 9.0], [0.8, 0.9, 0.3], [0.05, 0.05, 0.05]);
    }
    // the cowl: a deep hood over the top with a pointed peak, shadowing the brow
    b(m, [0.0, 42.4, -0.5], [19.0, 4.0, 16.0], cloak);
    m.frustum([0.0, 44.0, -1.0], [8.0, 6.5], [1.0, 1.0], 5.5, 0.0, cloak);
    b(m, [0.0, 38.6, 8.2], [19.4, 1.8, 2.4], dark);
    // a throwing-knife bandolier across the chest, a belt with twin daggers (blades down)
    m.cuboid_roll([0.0, 22.0, 8.3], [28.0, 2.0, 0.6], 0.7, [0.30, 0.22, 0.14]);
    for k in 0..4 {
        m.cuboid_roll([-4.5 + k as f32 * 3.0, 24.8 - k as f32 * 2.9 + 1.2, 8.7], [0.8, 3.2, 0.3], 0.7, steel);
    }
    b(m, [0.0, 13.0, 7.9], [18.4, 2.2, 0.6], [0.30, 0.22, 0.14]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 9.5, 9.0, 4.0], [1.6, 9.0, 1.0], steel); // a dagger blade, point down
        b(m, [sx * 9.5, 14.4, 4.0], [3.6, 1.2, 1.4], [0.60, 0.50, 0.15]);
        b(m, [sx * 9.5, 16.0, 4.0], [1.4, 2.4, 1.4], [0.20, 0.14, 0.10]);
    }
    // a tattered cloak down the back with a ragged hem
    b(m, [0.0, 24.0, -8.6], [19.0, 34.0, 1.2], cloak);
    for (k, h) in [4.0f32, 5.5, 3.0, 5.0, 2.5, 4.5].iter().enumerate() {
        b(m, [-7.5 + k as f32 * 3.0, 6.0 - h * 0.5, -8.6], [2.6, *h, 1.0], cloak);
    }
    b(m, [-5.0, 12.0, 7.9], [4.0, 5.0, 0.7], [0.45, 0.30, 0.18]); // the little notebook in his belt
    b(m, [-5.0, 12.0, 8.3], [3.0, 4.0, 0.3], [0.85, 0.82, 0.70]);
}

/// Silas: a shady kid: a dark bell with a hood lump behind a cap pulled low, a trench front with pockets of contraband (wrappers, watches, a calculator),
/// one raised brow.
fn silas(m: &mut Mesh) {
    let mut sh = Shell::new([0.29, 0.29, 0.32]);
    sh.plate = false;
    sh.lamp = false;
    sh.draw(m);
    b(m, [0.0, 39.5, -3.0], [18.0, 5.0, 10.0], [0.24, 0.24, 0.27]); // a hood lump
    b(m, [0.0, 39.0, 3.0], [19.0, 2.6, 12.0], [0.15, 0.30, 0.50]); // a cap
    b(m, [0.0, 37.6, 10.0], [19.0, 1.2, 7.0], [0.12, 0.24, 0.42]); // pulled low: the brim
    b(m, [0.0, 21.0, 7.8], [0.5, 22.0, 0.4], [0.16, 0.16, 0.18]); // the coat opening
    for (sx, y) in [(-1.0f32, 22.0f32), (1.0, 22.0), (-1.0, 14.0), (1.0, 14.0)] {
        b(m, [sx * 5.0, y, 8.0], [6.5, 5.5, 0.6], [0.20, 0.20, 0.22]); // inside pockets
    }
    for (x, y, col) in [(-6.0f32, 24.0f32, [0.95, 0.2, 0.2]), (-4.0, 24.4, [0.2, 0.7, 0.95]), (5.0, 24.0, [0.95, 0.85, 0.2])] {
        b(m, [x, y, 8.4], [1.4, 2.4, 0.3], col); // candy wrappers peeking out
    }
    for k in 0..4 {
        b(m, [-6.5 + k as f32 * 1.6, 15.5, 8.4], [1.1, 1.1, 0.3], [0.85, 0.80, 0.55]);
        // a row of watches
    }
    b(m, [5.0, 15.0, 8.4], [3.4, 4.0, 0.3], [0.16, 0.20, 0.16]); // a calculator
    b(m, [5.0, 16.0, 8.7], [2.6, 1.0, 0.3], [0.6, 0.85, 0.6]);
    m.cuboid_roll([3.6, 31.4, 9.0], [4.4, 0.8, 0.4], 0.35, [0.1, 0.1, 0.1]); // one raised brow
    b(m, [-3.6, 30.6, 9.0], [4.4, 0.8, 0.4], [0.1, 0.1, 0.1]);
    weathered(m, &sh, 0x5115);
}

/// A bell that has been knocked about for years (the user, 2026-11-25: Silas's "should have scratches and wear on it - bare metal and rust
/// should be showing through the paint"): chipped edges with a ring of rust round the bare metal, scrapes across the front and sides, rust
/// blooming along the bottom band where water sits, and rust streaks running down from the window's corners. Seeded, so it is the same bell
/// every time; nothing covers the glass.
fn weathered(m: &mut Mesh, sh: &Shell, seed: u32) {
    const METAL: V3 = [0.70, 0.71, 0.74];
    const SCRAPE: V3 = [0.80, 0.81, 0.84];
    const RUST: V3 = [0.50, 0.25, 0.10];
    const RUST_DARK: V3 = [0.33, 0.16, 0.07];
    const RUST_LIGHT: V3 = [0.66, 0.36, 0.14];
    let mut r = seed.wrapping_mul(2_654_435_761) | 1;
    let mut rnd = move || {
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        (r % 10_000) as f32 / 10_000.0
    };
    let (hw, top, fz) = (sh.w * 0.5, 4.0 + sh.h, 7.5);
    let wy = sh.win_y();
    let off_glass = |x: f32, y: f32| x.abs() > 8.2 || (y - wy).abs() > 6.2;
    // chips: bare metal with rust round it, mostly at the front's edges and corners, where a bell gets knocked
    for _ in 0..16 {
        let edge = rnd() < 0.7;
        let x = if edge { (hw - 0.4 - rnd() * 2.2) * if rnd() < 0.5 { -1.0 } else { 1.0 } } else { (rnd() - 0.5) * 2.0 * (hw - 1.0) };
        let y = 6.0 + rnd() * (top - 8.0);
        if !off_glass(x, y) {
            continue;
        }
        let sz = 0.9 + rnd() * 1.4;
        // the rust bleeds unevenly, mostly downward, so the metal is never framed in the middle of it
        let (dx, dy) = ((rnd() - 0.5) * 0.7, -0.3 - rnd() * 0.6);
        b(m, [x + dx, y + dy, fz + 0.22], [sz + 0.6 + rnd() * 1.2, sz * 0.8 + 0.6 + rnd() * 1.4, 0.3], if rnd() < 0.5 { RUST } else { RUST_DARK });
        b(m, [x, y, fz + 0.36], [sz, sz * (0.5 + rnd() * 0.5), 0.3], METAL);
    }
    // scrapes: thin bright strips at a slant across the front, and long horizontal ones down the sides
    for _ in 0..12 {
        let (x, y) = ((rnd() - 0.5) * 2.0 * (hw - 2.0), 7.0 + rnd() * (top - 10.0));
        if !off_glass(x, y) {
            continue;
        }
        m.cuboid_roll([x, y, fz + 0.3], [2.5 + rnd() * 5.0, 0.32, 0.3], (rnd() - 0.5) * 1.1, SCRAPE);
    }
    for sx in [-1.0f32, 1.0] {
        for _ in 0..5 {
            let (y, z) = (7.0 + rnd() * (top - 10.0), (rnd() - 0.5) * 11.0);
            b(m, [sx * (hw + 0.15), y, z], [0.3, 0.32, 2.5 + rnd() * 5.0], SCRAPE);
        }
        // a rust patch low on each side
        for _ in 0..3 {
            let (y, z, s) = (6.5 + rnd() * 5.0, (rnd() - 0.5) * 10.0, 1.2 + rnd() * 2.0);
            b(m, [sx * (hw + 0.12), y, z], [0.3, s, s * 1.3], if rnd() < 0.5 { RUST } else { RUST_DARK });
        }
    }
    // rust along the bottom band, where water sits: overlapping blotches in three tones
    for _ in 0..14 {
        let s = 1.0 + rnd() * 1.6;
        let x = (rnd() - 0.5) * 2.0 * (hw + 0.7 - s * 0.7); // inside the band's ends
        let col = [RUST, RUST_DARK, RUST_LIGHT][(rnd() * 2.99) as usize];
        b(m, [x, 4.6 + s * 0.5 + rnd() * (2.6 - s).max(0.0), fz + 0.75], [s * 1.4, s, 0.3], col);
    }
    // streaks running down from the window's lower corners
    for sx in [-1.0f32, 1.0] {
        let x = sx * (hw - 1.1 - rnd() * 0.4); // outside the coat's pockets
        let len = 4.0 + rnd() * 4.0;
        b(m, [x, wy - 5.5 - len * 0.5, fz + 0.2], [0.9, len, 0.3], RUST_LIGHT);
        b(m, [x + 0.25, wy - 5.5 - len * 0.35, fz + 0.28], [0.5, len * 0.7, 0.3], RUST);
    }
}

/// The parents: bigger bells in coats and scarves; B wears a felt hat and carries a handbag.
fn parent(m: &mut Mesh, b_variant: bool) {
    let coat = if b_variant { [0.40, 0.46, 0.54] } else { [0.55, 0.45, 0.34] };
    let mut sh = Shell::new(coat);
    sh.w = 22.0;
    sh.h = 36.0;
    sh.plate = false;
    sh.lamp = false;
    sh.hose = false;
    sh.draw(m);
    for k in 0..3 {
        b(m, [0.0, 22.0 - k as f32 * 4.5, 8.0], [1.4, 1.4, 0.5], scale(coat, 0.5));
        // coat buttons
    }
    let scarf = if b_variant { [0.80, 0.30, 0.34] } else { [0.30, 0.50, 0.62] };
    b(m, [0.0, 35.0, 0.0], [23.4, 3.4, 17.6], scarf);
    b(m, [6.0, 29.0, 8.4], [4.0, 10.0, 0.8], scarf);
    m.cuboid_roll([-6.5, 31.0, 8.2], [0.4, 3.0, 0.3], 0.5, [0.1, 0.1, 0.1]); // worried brows
    m.cuboid_roll([6.5, 31.0, 8.2], [0.4, 3.0, 0.3], -0.5, [0.1, 0.1, 0.1]);
    if b_variant {
        m.frustum([0.0, 40.0, 0.0], [10.0, 8.0], [6.0, 5.0], 5.0, 0.0, [0.30, 0.22, 0.16]); // a felt hat
        b(m, [0.0, 40.4, 0.0], [24.0, 1.0, 18.0], [0.28, 0.20, 0.14]);
        b(m, [15.5, 11.0, 2.0], [8.0, 7.0, 3.5], [0.45, 0.12, 0.14]); // a handbag
        b(m, [15.5, 15.6, 2.0], [5.0, 1.2, 0.8], [0.7, 0.55, 0.2]);
        b(m, [-6.0, 24.0, 8.3], [2.0, 2.0, 0.5], [0.95, 0.80, 0.20]); // a brooch
    } else {
        b(m, [0.0, 40.4, 0.0], [20.0, 1.6, 14.0], [0.40, 0.34, 0.28]); // thinning hair
    }
}

/// The inspectors: very tall, dark bells, with a visor slit where the window would be, a silver tie plate and a serial number.
fn inspector(m: &mut Mesh, second: bool) {
    let mut sh = Shell::new(if second { [0.10, 0.10, 0.14] } else { [0.08, 0.08, 0.11] });
    sh.w = 19.0;
    sh.h = 42.0;
    sh.trim = [0.20, 0.20, 0.25];
    sh.lamp = false;
    sh.hose = false;
    sh.plate = false;
    sh.clamps = false;
    sh.glass = [0.03, 0.03, 0.04];
    sh.eyes = false;
    sh.draw(m);
    let wy = 4.0 + 42.0 * 0.82;
    b(m, [0.0, wy, 8.4], [15.0, 1.6, 0.6], glow([0.8, 0.12, 0.10])); // the visor slit, a thin red line
    b(m, [0.0, 26.0, 7.9], [3.0, 14.0, 0.5], [0.72, 0.74, 0.78]); // a silver tie plate
    b(m, [0.0, 34.0, 7.9], [6.0, 2.0, 0.5], [0.72, 0.74, 0.78]);
    for k in 0..4 {
        b(m, [-3.0 + k as f32 * 2.0, 12.0, 7.9], [1.0, 2.0, 0.4], if second { [0.55, 0.57, 0.62] } else { [0.62, 0.64, 0.70] });
        // a serial number
    }
    b(m, [0.0, 47.0, 0.0], [17.0, 2.0, 13.0], [0.12, 0.12, 0.16]); // a flat cap of hair
}

/// The cosplayer: a cardboard-and-duct-tape mecha costume over a white bell: boxy shoulder plates, a chest panel, a tall paper crest, a foam sword, a convention badge.
fn cosplayer(m: &mut Mesh) {
    let (card, tape, paint) = ([0.70, 0.52, 0.32], [0.72, 0.74, 0.78], [0.90, 0.35, 0.12]);
    let mut sh = Shell::new([0.92, 0.92, 0.94]);
    sh.plate = false;
    sh.lamp = false;
    sh.draw(m);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 14.0, 36.0, 0.0], [8.0, 6.0, 12.0], card); // cardboard shoulder boxes
        b(m, [sx * 14.0, 39.2, 0.0], [8.4, 0.9, 12.4], tape);
        b(m, [sx * 10.5, 17.0, 0.0], [3.0, 12.0, 14.0], card); // forearm tubes
        b(m, [sx * 10.5, 22.8, 0.0], [3.4, 0.9, 14.4], tape);
    }
    b(m, [0.0, 16.0, 8.0], [14.0, 11.0, 1.2], card); // a chest panel, painted
    b(m, [0.0, 16.0, 8.7], [8.0, 1.6, 0.4], paint);
    b(m, [0.0, 13.2, 8.7], [8.0, 1.6, 0.4], paint);
    for (x, y) in [(-7.0f32, 21.5f32), (7.0, 21.5), (-7.0, 10.5), (7.0, 10.5)] {
        b(m, [x, y, 8.0], [3.0, 0.9, 0.4], tape); // duct tape strips at the corners
    }
    // a tall paper crest over the helmet, a cardboard visor over the eyes' top
    b(m, [0.0, 39.0, 0.0], [16.0, 2.4, 10.0], card);
    m.cuboid_roll([-3.0, 44.0, 0.0], [1.6, 10.0, 0.8], 0.45, paint);
    m.cuboid_roll([3.0, 44.0, 0.0], [1.6, 10.0, 0.8], -0.45, paint);
    b(m, [0.0, 36.0, 8.8], [13.0, 1.4, 0.5], card);
    // a long foam sword: a grey blade and a gold guard, held out at the side, and a badge
    b(m, [-16.0, 26.0, 3.0], [2.4, 30.0, 1.0], [0.80, 0.82, 0.86]);
    b(m, [-16.0, 10.0, 3.0], [7.0, 1.4, 1.6], [0.95, 0.78, 0.20]);
    b(m, [-16.0, 6.5, 3.0], [1.8, 6.0, 1.8], [0.30, 0.20, 0.14]);
    b(m, [6.0, 25.0, 8.0], [4.0, 5.0, 0.4], WHITE); // a convention badge on a lanyard
    b(m, [6.0, 30.0, 7.9], [0.4, 8.0, 0.3], [0.20, 0.22, 0.60]);
}

/// The coach: a taller adult bell in a red tracksuit with white stripes down the sides, a cap, a whistle on a lanyard, a clipboard, a stopwatch and a moustache.
fn coach(m: &mut Mesh) {
    let red = [0.78, 0.12, 0.14];
    let mut sh = Shell::new(red);
    sh.w = 23.0;
    sh.h = 36.0;
    sh.trim = [0.95, 0.95, 0.95];
    sh.lamp = false;
    sh.hose = false;
    sh.plate = false;
    sh.draw(m);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 10.0, 21.0, 7.7], [1.6, 32.0, 0.4], WHITE); // the stripes
        b(m, [sx * 11.6, 21.0, 4.0], [0.4, 32.0, 6.0], WHITE);
    }
    b(m, [0.0, 36.0, 8.0], [8.0, 3.0, 0.8], [0.70, 0.10, 0.12]); // a zip collar
    b(m, [0.0, 29.0, 8.1], [0.5, 12.0, 0.3], WHITE); // the zip
                                                     // a cap with a brim, a whistle and a stopwatch
    b(m, [0.0, 40.0, 0.0], [20.0, 2.6, 15.0], [0.10, 0.12, 0.30]);
    b(m, [0.0, 38.6, 9.0], [18.0, 0.9, 6.0], [0.08, 0.10, 0.24]);
    b(m, [0.0, 24.0, 7.9], [0.4, 9.0, 0.3], [0.85, 0.85, 0.80]);
    b(m, [0.0, 19.0, 8.3], [3.4, 2.0, 1.4], [0.85, 0.85, 0.88]);
    b(m, [-8.0, 14.0, 8.3], [3.2, 3.2, 1.2], [0.90, 0.80, 0.30]);
    b(m, [0.0, 24.6, 9.1], [8.0, 1.6, 0.6], [0.14, 0.10, 0.08]); // a moustache, big
    b(m, [14.5, 16.0, 3.0], [1.0, 14.0, 10.0], [0.55, 0.42, 0.28]); // a clipboard
    b(m, [15.1, 16.0, 3.0], [0.4, 12.0, 8.0], WHITE);
}

/// The preppy kid and hall monitor: a navy blazer with a crest, a striped tie, a plaid hem, a bright HALL MONITOR sash, neat hair and round glasses, a clipboard.
fn preppy(m: &mut Mesh) {
    let (navy, crest) = ([0.10, 0.14, 0.34], [0.85, 0.72, 0.20]);
    let mut sh = Shell::new(navy);
    sh.plate = false;
    sh.draw(m);
    b(m, [0.0, 22.0, 7.9], [4.0, 14.0, 0.5], WHITE); // shirt front
    b(m, [0.0, 23.0, 8.3], [2.0, 10.0, 0.4], [0.70, 0.12, 0.16]);
    for k in 0..4 {
        b(m, [0.0, 26.0 - k as f32 * 2.6, 8.5], [2.2, 0.7, 0.3], WHITE); // tie stripes
    }
    b(m, [-6.0, 21.0, 8.1], [4.4, 5.0, 0.5], crest); // the school crest
    b(m, [-6.0, 21.0, 8.5], [2.6, 3.0, 0.4], navy);
    for k in 0..8 {
        let col = if k % 2 == 0 { [0.62, 0.12, 0.16] } else { [0.12, 0.30, 0.20] };
        b(m, [-9.0 + k as f32 * 2.6, 7.5, 8.2], [2.6, 3.4, 0.5], col); // a plaid hem
    }
    // the sash: a bright orange band across the chest with a white strip (a hall monitor)
    m.cuboid_roll([0.0, 21.0, 8.4], [30.0, 3.2, 0.6], -0.9, [0.98, 0.50, 0.08]);
    m.cuboid_roll([0.0, 21.0, 8.8], [26.0, 1.0, 0.4], -0.9, WHITE);
    // neat side-parted hair, round glasses
    b(m, [0.0, 40.0, 0.0], [20.0, 2.2, 14.0], [0.30, 0.22, 0.14]);
    b(m, [-6.0, 41.8, 1.0], [6.0, 1.4, 9.0], [0.34, 0.25, 0.16]);
    for sx in [-1.0f32, 1.0] {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            b(m, [sx * 3.8 + a.cos() * 2.9, 28.4 + a.sin() * 2.9, 9.4], [0.7, 0.7, 0.4], [0.10, 0.10, 0.12]);
        }
    }
    b(m, [0.0, 28.6, 9.4], [1.6, 0.4, 0.4], [0.10, 0.10, 0.12]);
    b(m, [14.0, 18.0, 3.0], [1.0, 12.0, 9.0], [0.55, 0.42, 0.28]); // clipboard
    b(m, [14.6, 18.0, 3.0], [0.4, 10.0, 7.0], WHITE);
    b(m, [14.6, 24.6, 3.0], [0.4, 1.4, 3.0], [0.85, 0.15, 0.15]);
}

/// The marching-band kid, a little bit ska: a black-and-white checkered lower half, a red band jacket with gold braid, a plumed shako with a checker band, and a
/// brass trumpet hovering beside his head.
fn band_kid(m: &mut Mesh) {
    let (red, gold, brass) = ([0.75, 0.10, 0.14], [0.95, 0.78, 0.20], [0.90, 0.70, 0.18]);
    let mut sh = Shell::new(red);
    sh.trim = gold;
    sh.plate = false;
    sh.lamp = false;
    sh.draw(m);
    // checkered "pants": a grid over the lower body on the front and the sides
    for r in 0..4 {
        for c in 0..6 {
            let col = if (r + c) % 2 == 0 { BLACK } else { WHITE };
            b(m, [-8.75 + c as f32 * 3.5, 6.0 + r as f32 * 3.5, 7.8], [3.5, 3.5, 0.6], col);
        }
        for (sx, z0) in [(-1.0f32, 0.0f32), (1.0, 0.0)] {
            let col = if r % 2 == 0 { BLACK } else { WHITE };
            b(m, [sx * 10.8, 6.0 + r as f32 * 3.5, z0], [0.6, 3.5, 14.0], col);
        }
    }
    // gold braid across the chest and epaulettes
    m.cuboid_roll([0.0, 26.0, 8.0], [26.0, 1.0, 0.5], 0.7, gold);
    m.cuboid_roll([0.0, 24.0, 8.1], [26.0, 1.0, 0.5], -0.7, gold);
    for k in 0..4 {
        b(m, [0.0, 29.0 - k as f32 * 3.0, 8.2], [1.2, 1.2, 0.5], gold); // jacket buttons
    }
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 11.5, 36.5, 0.0], [3.4, 2.0, 9.0], gold);
        for k in 0..4 {
            b(m, [sx * 11.5, 34.2, -3.5 + k as f32 * 2.4], [0.5, 2.6, 0.5], gold);
            // fringe
        }
    }
    // a shako with a checker band and a tall plume
    b(m, [0.0, 41.0, 0.0], [16.0, 6.0, 12.0], [0.10, 0.10, 0.12]);
    for k in 0..8 {
        b(m, [-7.0 + k as f32 * 2.0, 39.0, 6.2], [2.0, 1.6, 0.5], if k % 2 == 0 { BLACK } else { WHITE });
    }
    b(m, [0.0, 38.0, 8.0], [14.0, 0.8, 4.0], [0.05, 0.05, 0.06]);
    b(m, [0.0, 47.0, -2.0], [1.6, 8.0, 1.6], WHITE);
    b(m, [0.5, 52.0, -2.0], [3.0, 3.0, 2.0], red);
    // the trumpet, hovering at his side: a long tube, valves, a flared bell, nothing holding it
    let tx = 22.0;
    b(m, [tx, 28.0, 3.0], [14.0, 1.6, 1.6], brass);
    b(m, [tx, 26.0, 3.0], [11.0, 1.2, 1.2], brass);
    for k in 0..3 {
        b(m, [tx - 2.0 + k as f32 * 2.2, 30.4, 3.0], [1.0, 3.0, 1.0], [0.85, 0.85, 0.88]);
    }
    m.cuboid_roll([tx + 9.5, 28.0, 3.0], [3.0, 5.0, 3.0], 0.0, brass);
    m.cuboid_roll([tx + 11.5, 28.0, 3.0], [1.4, 9.0, 4.0], 0.0, [0.98, 0.84, 0.30]); // the flare
    for (dx, dy) in [(8.0f32, 33.0f32), (10.5, 35.5), (13.0, 33.5)] {
        b(m, [tx + dx - 5.0, dy, 3.0], [1.0, 1.0, 1.0], glow([1.0, 0.9, 0.4])); // notes in the air
    }
}

/// The influencer: a pastel pink bell with her own face showing, holding a selfie stick up and out to one side; at its end the phone (its back to us,
/// a lens and a REC light) inside a ring light, so she films herself (2026-11-28, the user: the phone was blocking her face). A scrunchie, hearts.

fn influencer(m: &mut Mesh) {
    let pink = [0.95, 0.65, 0.78];
    let sh = Shell::new(pink);
    sh.draw(m);
    // a scrunchie
    b(m, [8.0, 39.0, 0.0], [3.0, 3.0, 3.0], [0.98, 0.40, 0.60]);
    // the selfie stick: from her hand at the side, up and out and a little forward, in short segments
    let (hand, tip) = ([11.0f32, 20.0f32, 6.0f32], [23.0f32, 40.0f32, 13.0f32]);
    // (thick and bright enough to read at the cutscene camera's distance: thinner, it vanished and left the ring light floating by her
    // head, which read as the old phone-over-the-face model; the user, 2026-11-29)
    b(m, hand, [3.6, 4.0, 3.6], [0.20, 0.20, 0.22]); // the grip
    for k in 0..=12 {
        let s = k as f32 / 12.0;
        b(m, [hand[0] + (tip[0] - hand[0]) * s, hand[1] + (tip[1] - hand[1]) * s, hand[2] + (tip[2] - hand[2]) * s], [2.0, 3.2, 2.0], [0.86, 0.88, 0.92]);
    }
    // the phone at the end, its back to us (she watches its screen): a dark slab with a pink case rim, a lens and a REC light
    let ph = [tip[0], tip[1] + 3.0, tip[2]];
    b(m, ph, [8.0, 12.0, 1.6], [0.98, 0.45, 0.70]); // the case
    b(m, [ph[0], ph[1], ph[2] + 0.3], [6.6, 10.6, 1.4], [0.08, 0.08, 0.10]);
    b(m, [ph[0] - 1.4, ph[1] + 3.2, ph[2] + 0.7], [1.8, 1.8, 0.3], [0.15, 0.15, 0.18]); // the lens
    b(m, [ph[0] + 1.6, ph[1] + 3.4, ph[2] + 0.7], [0.9, 0.9, 0.3], glow([1.0, 0.15, 0.15])); // REC
                                                                                             // the ring light round the phone
    for k in 0..14 {
        let a = k as f32 * std::f32::consts::TAU / 14.0;
        b(m, [ph[0] + a.cos() * 8.0, ph[1] + a.sin() * 8.0, ph[2] - 0.4], [2.0, 2.0, 1.4], glow([1.0, 0.98, 0.9]));
    }
    // a couple of hearts floating up from the phone (the likes)
    for (x, y) in [(ph[0] - 6.0, ph[1] + 10.0), (ph[0] + 2.0, ph[1] + 12.0)] {
        b(m, [x, y, ph[2]], [1.8, 1.8, 0.4], glow([1.0, 0.3, 0.5]));
    }
    for (x, y) in [(-6.0f32, 15.0f32), (6.0, 13.0), (0.0, 10.0)] {
        b(m, [x, y, 7.9], [1.6, 1.6, 0.4], [1.0, 0.95, 0.4]); // sticker stars
    }
}

/// The tiny kid with the huge bot: a small bell holding a controller, and a giant chunky robot towering behind (arms, a cannon, a lamp for an eye).
fn tiny_kid(m: &mut Mesh) {
    let suit = [0.95, 0.55, 0.20];
    // the little bell, standing in front
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.0, 1.2, 12.0], [4.0, 2.4, 6.0], DARK);
    }
    b(m, [0.0, 11.0, 12.0], [11.0, 18.0, 8.0], suit);
    b(m, [0.0, 3.5, 12.0], [11.8, 2.0, 8.8], scale(suit, 0.7));
    b(m, [0.0, 14.5, 16.2], [8.0, 6.0, 0.6], DARK);
    b(m, [0.0, 14.5, 16.6], [7.0, 5.0, 0.4], GLASS);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 1.6, 14.7, 16.9], [1.2, 2.0, 0.3], EYE);
    }
    b(m, [0.0, 20.8, 12.0], [2.0, 2.0, 2.0], [1.0, 0.85, 0.4]); // a lamp
    b(m, [7.2, 9.0, 14.0], [3.4, 2.2, 2.0], [0.15, 0.15, 0.18]); // the controller
    b(m, [8.4, 11.6, 14.0], [0.4, 3.0, 0.4], [0.15, 0.15, 0.18]);
    // the huge bot: chunky legs, a wide torso, big arms, a cannon, a single lamp eye, a number
    let (steel, trim) = ([0.55, 0.60, 0.68], [0.95, 0.75, 0.15]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 9.0, 11.0, -8.0], [10.0, 22.0, 12.0], scale(steel, 0.8)); // legs
        b(m, [sx * 9.0, 2.0, -6.0], [12.0, 4.0, 16.0], [0.20, 0.22, 0.28]); // feet
        b(m, [sx * 20.0, 34.0, -8.0], [9.0, 22.0, 9.0], steel); // arms
        b(m, [sx * 20.0, 21.0, -8.0], [10.0, 6.0, 10.0], trim);
    }
    b(m, [0.0, 36.0, -8.0], [30.0, 24.0, 16.0], steel);
    b(m, [0.0, 28.0, 0.5], [22.0, 5.0, 1.0], trim);
    b(m, [0.0, 52.0, -8.0], [16.0, 9.0, 12.0], scale(steel, 0.9));
    b(m, [0.0, 52.0, -1.6], [8.0, 3.0, 1.0], glow([1.0, 0.3, 0.2])); // the single eye
    b(m, [14.0, 46.0, 2.0], [5.0, 5.0, 24.0], [0.25, 0.27, 0.32]); // a cannon on the shoulder
    b(m, [-6.0, 34.0, 0.4], [6.0, 5.0, 0.6], WHITE); // a number plate
    b(m, [-6.0, 34.0, 0.8], [3.0, 3.0, 0.4], [0.7, 0.1, 0.1]);
}

/// The Trainer: a floating screen with a glowing cyan face and a status bar.
fn trainer(m: &mut Mesh) {
    let cyan = [0.15, 0.80, 0.95];
    b(m, [0.0, 26.0, 0.0], [26.0, 20.0, 4.0], [0.08, 0.10, 0.14]);
    b(m, [0.0, 26.0, 2.2], [23.0, 17.0, 0.5], [0.04, 0.16, 0.22]);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 5.0, 28.0, 2.6], [4.0, 5.0, 0.4], glow(cyan));
    }
    b(m, [0.0, 20.5, 2.6], [14.0, 1.2, 0.4], glow(cyan)); // a status bar
    b(m, [0.0, 20.5, 2.9], [8.0, 0.7, 0.3], glow([0.4, 1.0, 0.7]));
    b(m, [0.0, 13.0, 0.0], [2.0, 6.0, 2.0], [0.2, 0.2, 0.24]); // a stand
    b(m, [0.0, 9.5, 0.0], [10.0, 1.5, 6.0], [0.2, 0.2, 0.24]);
}

/// The league radio on the counter: a speaker grille, a dial and an antenna.
fn radio(m: &mut Mesh) {
    b(m, [0.0, 10.0, 0.0], [30.0, 18.0, 10.0], [0.55, 0.38, 0.22]);
    b(m, [-6.0, 10.0, 5.2], [14.0, 12.0, 0.4], [0.16, 0.14, 0.12]);
    for k in 0..5 {
        b(m, [-6.0, 5.5 + k as f32 * 2.2, 5.5], [12.0, 0.5, 0.3], [0.45, 0.40, 0.34]);
    }
    b(m, [9.0, 12.0, 5.3], [6.0, 6.0, 0.5], [0.90, 0.88, 0.80]);
    b(m, [9.0, 12.0, 5.7], [0.5, 3.0, 0.3], [0.8, 0.15, 0.12]);
    b(m, [9.0, 6.5, 5.3], [4.0, 1.4, 0.5], glow([1.0, 0.7, 0.2]));
    m.cuboid_roll([7.0, 24.0, 0.0], [0.7, 18.0, 0.7], -0.35, [0.75, 0.75, 0.78]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_character_exports_to_a_figure_that_draws_the_same() {
        for id in builtin_ids() {
            let code = build_builtin(&id).unwrap_or_else(|| panic!("{id} builds"));
            let fig = export_builtin(&id).unwrap_or_else(|| panic!("{id} exports"));
            let text = fig.to_json().to_string();
            let back = pixbots_build::figure::Figure::parse(&text).unwrap_or_else(|e| panic!("{id}: {e}"));
            let data = build_custom(&back);
            let (a, b) = (bounds(&code), bounds(&data));
            for k in 0..3 {
                assert!((a.0[k] - b.0[k]).abs() < 0.06 && (a.1[k] - b.1[k]).abs() < 0.06, "{id}: bounds {a:?} drawn from data as {b:?}");
            }
            assert!(data.v.len() >= code.v.len(), "{id}: every solid comes back ({} vertices from data, {} from code)", data.v.len(), code.v.len());
            let colours = |m: &Mesh| {
                let mut c: Vec<[i32; 3]> =
                    m.v.iter().map(|v| [(v.color[0] * 1000.0) as i32, (v.color[1] * 1000.0) as i32, (v.color[2] * 1000.0) as i32]).collect();
                c.sort();
                c.dedup();
                c
            };
            assert_eq!(colours(&code), colours(&data), "{id}: the same colours");
        }
        assert_eq!(figure_id("chloe", Some(Person::Chloe), None), "chloe");
        assert_eq!(figure_id("rep", None, Some((1, true))), "rep_aegis_cold");
        assert_eq!(figure_id("frank", None, None), "frank");
    }

    fn bounds(m: &Mesh) -> ([f32; 3], [f32; 3]) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &m.v {
            for k in 0..3 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        (lo, hi)
    }
    fn dist(a: V3, b: V3) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }
    fn boxes(m: &Mesh, pick: impl Fn(&pixbots_build::Vertex) -> bool) -> usize {
        m.v.iter().filter(|v| pick(v)).count() / 3
    }

    #[test]
    fn ids_round_trip_and_figure_names_parse() {
        for p in Person::ALL {
            assert_eq!(Person::parse(p.id()), Some(p));
            assert_eq!(parse_figure(&format!("kid:{}", p.id())), Some(p));
            assert!(p.look().len() > 20);
        }
        assert_eq!(parse_figure("rep:aegis"), None);
        assert_eq!(parse_figure("kid:nobody"), None);
        assert_eq!(Person::parse("prof"), Some(Person::Professor));
    }

    #[test]
    fn everyone_is_a_finite_cheap_figure_standing_on_the_floor() {
        for p in Person::ALL {
            let m = build_person(p);
            assert_eq!(m.v.len() % 3, 0);
            assert!(m.v.iter().all(|v| v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite())), "{p:?}");
            assert!(m.v.len() / 36 < 400, "{p:?}: {} boxes", m.v.len() / 36);
            let (lo, hi) = bounds(&m);
            if !matches!(p, Person::Trainer | Person::Radio) {
                assert!(lo[1].abs() < 0.01, "{p:?} stands on y = 0, not {}", lo[1]);
                assert!(hi[1] > 36.0 && hi[1] < 60.0, "{p:?} is {} tall", hi[1]);
            }
            assert!(hi[0].max(-lo[0]) < 36.0 && hi[2].max(-lo[2]) < 20.0, "{p:?} fits a counter spot: x {:?} z {:?}", (lo[0], hi[0]), (lo[2], hi[2]));
        }
    }

    #[test]
    fn nobody_in_the_cast_shares_a_silhouette_and_a_colour_signature() {
        let mut sigs = std::collections::HashSet::new();
        for p in Person::ALL {
            let m = build_person(p);
            let n = m.v.len() / 36;
            let (lo, hi) = bounds(&m);
            let mean = |k: usize| m.v.iter().map(|v| v.color[k]).sum::<f32>() / m.v.len() as f32;
            sigs.insert((n, (hi[1] as i32), (hi[0] as i32), (mean(0) * 20.0) as i32, (mean(2) * 20.0) as i32));
            let _ = lo;
        }
        assert_eq!(sigs.len(), Person::ALL.len(), "every figure reads differently");
    }

    #[test]
    fn the_twins_are_a_matching_inverse_pair_of_black_and_white_stripes() {
        let (leo, luna) = (build_person(Person::Leo), build_person(Person::Luna));
        for m in [&leo, &luna] {
            let black = boxes(m, |v| dist(v.color, BLACK) < 0.02 && v.pos[2] > 7.0);
            let white = boxes(m, |v| dist(v.color, WHITE) < 0.02 && v.pos[2] > 7.0);
            assert!(black >= 6 && white >= 6, "stripes in both colours: {black} black, {white} white");
        }
        // inverse: Leo's outer slabs are black, Luna's white
        let outer =
            |m: &Mesh, col: V3| boxes(m, |v| dist(v.color, col) < 0.02 && v.pos[0].abs() > 7.6 && v.pos[0].abs() < 10.6 && v.pos[1] > 37.6 && v.pos[2] > 7.0); // the slabs' top front corners
        assert!(outer(&leo, BLACK) > outer(&leo, WHITE));
        assert!(outer(&luna, WHITE) > outer(&luna, BLACK));
        // huge unblinking eyes: a ring much bigger than a bell's normal eye
        assert!(boxes(&leo, |v| dist(v.color, WHITE) < 0.02 && v.pos[1] > 26.0 && v.pos[1] < 31.0 && v.pos[2] > 8.6) >= 2);
    }

    #[test]
    fn declan_wears_a_spiky_band_logo_on_the_front_and_vance_a_suit_with_lapels() {
        let d = build_person(Person::Declan);
        // many thin white spikes on the chest in front of the body
        let spikes = boxes(&d, |v| dist(v.color, WHITE) < 0.02 && v.pos[2] > 7.8 && v.pos[1] > 7.0 && v.pos[1] < 24.0);
        assert!(spikes >= 12, "a spiky logo: {spikes} white pieces on the chest");
        assert!(boxes(&d, |v| dist(v.color, [0.85, 0.12, 0.14]) < 0.02) >= 8, "with a red shadow");
        let v = build_person(Person::Vance);
        assert!(boxes(&v, |c| dist(c.color, [0.80, 0.10, 0.14]) < 0.02) >= 2, "a red tie");
        assert!(boxes(&v, |c| dist(c.color, WHITE) < 0.02 && c.pos[1] > 14.0 && c.pos[1] < 27.0) >= 3, "a white shirt and collar");
        assert!(boxes(&v, |c| dist(c.color, [0.20, 0.22, 0.38]) < 0.02) >= 2, "two lapels");
        let (lo, hi) = bounds(&v);
        assert!(hi[1] > 39.5 && hi[0] - lo[0] > 23.0, "a grown man: taller and broader than a kid: {:?} {:?}", lo, hi);
    }

    #[test]
    fn the_signature_details_are_there() {
        let m = |p| build_person(p);
        // the sci-fi fan glows (antenna balls, a tube sword), the slob has stains and flies, the tired one has bags and red veins
        assert!(boxes(&m(Person::Zane), |v| v.color.iter().any(|c| *c > 1.0)) >= 3);
        assert!(boxes(&m(Person::Sammy), |v| dist(v.color, [0.82, 0.66, 0.12]) < 0.02) >= 2);
        assert!(boxes(&m(Person::Sammy), |v| dist(v.color, BLACK) < 0.02 && v.pos[1] > 42.0) >= 3, "flies");
        assert!(boxes(&m(Person::Beatrice), |v| dist(v.color, [0.36, 0.22, 0.42]) < 0.02) >= 2, "eye bags");
        assert!(boxes(&m(Person::Beatrice), |v| dist(v.color, [0.85, 0.12, 0.10]) < 0.02) >= 4, "bloodshot");
        assert!(boxes(&m(Person::Chloe), |v| dist(v.color, [0.97, 0.95, 0.92]) < 0.02) >= 20, "lace");
        assert!(bounds(&m(Person::Chloe)).1[0] > 14.0, "a flared skirt");
        assert!(boxes(&m(Person::InspectorA), |v| v.color.iter().any(|c| *c > 1.0)) >= 1, "a glowing visor slit");
    }

    #[test]
    fn no_shipped_figure_file_is_a_stale_unedited_export() {
        // a code change to a character must be re-exported (or the file must have been edited on purpose): the stamp says which
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok();
        for id in builtin_ids() {
            let Ok((file, stamp)) = pixbots_build::figure::load_stamped(&id) else { continue };
            let code = export_builtin(&id).map(|f| f.fingerprint());
            // (no stamp, or edited since export: the file is someone's on purpose and wins; nothing to check)
            let Some(stamp) = stamp.filter(|s| file.fingerprint() == *s) else { continue };
            assert_eq!(
                code.as_deref(),
                Some(stamp.as_str()),
                "{id}: the drawing in cast.rs changed since its figure file was exported: run pixbots --export-cast --refresh"
            );
        }
    }
}
