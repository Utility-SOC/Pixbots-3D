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
//! - and the rest: Arthur (rich: blazer, gold chain, shades up), Grog (bruiser: bandana, a blender on his back), Rudy (scorched, cracked goggles),
//!   Professor P. (lab coat, test tubes), Maya (hood, scope), Jin (eyeshade, cards, dice), Rex (half your colours, half his, a COPY tag), Hrothgar (wizard
//!   hat, beard, staff), Dan (hardware-store vest, tape measure), Evan (pale, sunglasses, clipboard), Silas (hood, trench pockets full of contraband), the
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
    Trainer,
    Radio,
}

impl Person {
    pub const ALL: [Person; 25] = [
        Person::Silas, Person::Arthur, Person::Beatrice, Person::Grog, Person::Leo, Person::Luna, Person::Rudy, Person::Professor, Person::Zane, Person::Chloe,
        Person::Vance, Person::Maya, Person::Declan, Person::Jin, Person::Sammy, Person::Rex, Person::Hrothgar, Person::Dan, Person::Evan, Person::ParentA,
        Person::ParentB, Person::InspectorA, Person::InspectorB, Person::Trainer, Person::Radio,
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
            Person::Trainer => "trainer",
            Person::Radio => "radio",
        }
    }

    pub fn parse(id: &str) -> Option<Person> {
        let k = id.trim().to_ascii_lowercase();
        Person::ALL.iter().copied().find(|p| p.id() == k || (k == "prof" && *p == Person::Professor))
    }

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
            Person::Grog => "bruiser: broad, bandana, scars, spiked pauldrons, a blender jug on his back",
            Person::Rudy => "overclocker: soot, singed tufts, cracked goggles, a fire extinguisher on the belt",
            Person::Professor => "alchemist: white lab coat, test-tube rack, goggles, grey hair puff, bow tie",
            Person::Maya => "sniper: hood up, one scope lens, a long case on her back, camouflage scraps",
            Person::Jin => "gambler: green eyeshade, waistcoat, bow tie, cards in the band, dice earrings",
            Person::Rex => "mimic: split down the middle between your blue and his orange, a COPY tag",
            Person::Hrothgar => "battle-wizard: purple robe, pointed hat, long beard, a glowing staff, a rolled map",
            Person::Dan => "hardware store: orange vest with reflective stripes, tape measure, heavy brow, pencil",
            Person::Evan => "rogue: pale and thin, dark sunglasses, a lanyard badge, a clipboard",
            Person::Silas => "shady kid: hood lump, cap pulled low, a trench coat with pockets full of wrappers, watches and a calculator",
            Person::ParentA => "a parent: a long coat, a scarf, a worried tilt",
            Person::ParentB => "a parent: a felt hat, a handbag, a coat with a brooch",
            Person::InspectorA | Person::InspectorB => "inspector: tall and dark, a visor slit instead of a window, a silver tie plate, a serial number",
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
        b(m, [sx * 5.5, 2.0, 1.5], [7.0, 4.0, 11.0], if sx < 0.0 { a } else { c }); // odd shoes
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
        m.cuboid_roll([x, 8.8, z], [1.7, 1.7, 0.3], 0.785, if k % 2 == 0 { WHITE } else { red }); // a sawblade of diamonds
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
    for (x, y, w, h, col) in [(-5.0f32, 22.0f32, 4.0f32, 3.0f32, [0.82, 0.66, 0.12]), (4.0, 17.0, 3.0, 5.0, [0.62, 0.10, 0.08]), (-3.0, 11.0, 6.0, 2.0, [0.28, 0.22, 0.14]), (7.0, 26.0, 2.0, 2.0, [0.82, 0.66, 0.12])] {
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
            m.cuboid_roll([sx * 3.3 + (k as f32 - 1.0) * 1.3, 28.0, 8.9], [0.3, 2.4, 0.3], (k as f32 - 1.0) * 0.6, [0.85, 0.12, 0.10]); // red veins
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
        b(m, [a.cos() * -4.6, 22.5 - a.sin() * 5.0, 8.2], [1.0, 1.0, 0.5], gold); // a gold chain in a U
    }
    b(m, [0.0, 17.0, 8.3], [2.4, 2.4, 0.5], gold);
    b(m, [-15.0, 15.0, 1.0], [2.0, 2.0, 7.0], gold); // a gold watch on the clamp
    b(m, [-8.0, 37.5, 5.0], [3.0, 3.0, 1.0], [0.95, 0.95, 0.95]); // popped collar
    b(m, [8.0, 37.5, 5.0], [3.0, 3.0, 1.0], [0.95, 0.95, 0.95]);
    b(m, [0.0, 40.0, 0.0], [14.0, 2.0, 11.0], [0.90, 0.78, 0.35]); // slicked blond hair
    b(m, [0.0, 41.5, -2.0], [10.0, 1.6, 7.0], [0.93, 0.82, 0.42]);
    shades(m, 33.8, [0.05, 0.05, 0.08], 8.2); // sunglasses pushed up onto the forehead
}

/// Grog: broad, a red-brown bell, a bandana, spiked pauldrons, scars and a blender jug strapped on his back.
fn grog(m: &mut Mesh) {
    let mut sh = Shell::new([0.62, 0.30, 0.18]);
    sh.w = 25.0;
    sh.h = 36.0;
    sh.plate = false;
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
        m.cuboid_roll([-3.0 + k as f32 * 0.9, 29.5, 8.8], [0.4, 4.0, 0.3], 0.5, [0.70, 0.60, 0.55]); // scars across the window
    }
    b(m, [0.0, 29.6, 8.9], [14.0, 1.0, 0.4], [0.45, 0.14, 0.10]); // a heavy brow
    b(m, [0.0, 26.0, -14.0], [11.0, 18.0, 9.0], [0.78, 0.86, 0.90]); // the blender jug on his back
    b(m, [0.0, 14.5, -14.0], [13.0, 6.0, 11.0], [0.20, 0.20, 0.22]); // its base
    b(m, [0.0, 36.5, -14.0], [12.0, 1.4, 10.0], [0.15, 0.15, 0.18]); // its lid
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
        m.cuboid_yaw([*x, 40.0 + h * 0.5 + 1.5, (k as f32 - 1.5) * 1.2], [1.8, *h, 1.8], 0.3, [0.30, 0.20, 0.10]); // singed tufts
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
    for (x, y, w, h, col) in [(-6.0f32, 12.0f32, 6.0f32, 5.0f32, [0.50, 0.46, 0.30]), (6.0, 18.0, 5.0, 6.0, [0.20, 0.26, 0.18]), (-4.0, 22.0, 4.0, 4.0, [0.45, 0.50, 0.32])] {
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
    b(m, [-5.3, 28.0, 7.7], [7.0, 11.0, 0.9], DARK);
    b(m, [-5.3, 28.0, 8.3], [6.0, 9.0, 0.5], GLASS);
    b(m, [-2.6, 28.4, 8.8], [2.0, 3.2, 0.5], EYE);
    b(m, [-7.8, 28.4, 8.8], [2.0, 3.2, 0.5], EYE);
    b(m, [0.0, 21.0, 8.0], [0.5, 33.0, 0.4], BLACK); // the seam
    b(m, [-5.0, 15.0, 8.0], [9.0, 5.0, 0.5], WHITE); // a COPY tag
    for k in 0..4 {
        b(m, [-8.0 + k as f32 * 2.2, 15.0, 8.4], [1.2, 3.0, 0.3], [0.8, 0.12, 0.12]);
    }
    b(m, [-0.0, 38.6, 0.0], [3.0, 4.0, 3.0], DARK);
    b(m, [-2.6, 42.4, 0.0], [5.0, 2.4, 5.0], [1.0, 0.85, 0.40]);
    b(m, [2.6, 42.4, 0.0], [5.0, 2.4, 5.0], [1.0, 0.85, 0.40]); // two lamps: one his, one the copy
}

/// Hrothgar: a purple robe, a pointed hat, a long beard, a glowing staff and a rolled map.
fn hrothgar(m: &mut Mesh) {
    let (robe, trim) = ([0.36, 0.14, 0.52], [0.90, 0.75, 0.25]);
    let mut sh = Shell::new(robe);
    sh.trim = trim;
    sh.w = 22.0;
    sh.lamp = false;
    sh.plate = false;
    sh.draw(m);
    b(m, [0.0, 6.0, 0.0], [27.0, 7.0, 19.0], robe); // a robe that flares at the foot
    b(m, [0.0, 3.0, 0.0], [28.0, 1.2, 20.0], trim);
    m.frustum([0.0, 38.0, 0.0], [9.5, 8.0], [0.6, 0.6], 15.0, 0.0, [0.28, 0.10, 0.42]); // the hat
    b(m, [0.0, 38.6, 0.0], [20.0, 1.2, 16.0], [0.28, 0.10, 0.42]);
    b(m, [0.0, 39.6, 8.2], [8.0, 1.0, 0.5], trim);
    for (k, (x, h)) in [(-4.5f32, 7.0f32), (-1.5, 11.0), (1.5, 11.0), (4.5, 7.0)].iter().enumerate() {
        let _ = k;
        b(m, [*x, 22.5 - h * 0.5, 8.4], [2.6, *h, 0.8], [0.88, 0.88, 0.86]); // the beard
    }
    b(m, [-17.0, 18.0, 3.0], [1.4, 34.0, 1.4], [0.35, 0.22, 0.12]); // staff
    b(m, [-17.0, 37.0, 3.0], [4.0, 4.0, 4.0], glow([0.95, 0.40, 0.90]));
    b(m, [17.0, 14.0, 3.0], [3.6, 12.0, 3.6], [0.85, 0.78, 0.55]); // a rolled map
    b(m, [17.0, 20.2, 3.0], [4.0, 1.0, 4.0], [0.8, 0.2, 0.2]);
}

/// Dan: a plain grey bell with a hardware-store vest (orange, reflective stripes), a tape measure, a pencil behind the ear, a heavy brow.
fn dan(m: &mut Mesh) {
    let mut sh = Shell::new([0.55, 0.56, 0.58]);
    sh.w = 22.0;
    sh.plate = false;
    sh.draw(m);
    b(m, [0.0, 19.0, 7.8], [21.5, 20.0, 0.6], [0.95, 0.45, 0.08]); // vest over the front
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 7.0, 19.0, 8.2], [1.8, 20.0, 0.3], [0.88, 0.90, 0.80]); // reflective stripes
        b(m, [sx * 4.5, 12.0, 8.2], [5.5, 4.0, 0.5], [0.80, 0.36, 0.06]); // pockets
    }
    b(m, [0.0, 29.0, 8.9], [14.0, 1.4, 0.4], [0.20, 0.16, 0.12]); // a heavy brow
    m.cuboid_roll([-4.5, 30.4, 8.9], [4.5, 1.0, 0.4], -0.3, [0.20, 0.16, 0.12]);
    m.cuboid_roll([4.5, 30.4, 8.9], [4.5, 1.0, 0.4], 0.3, [0.20, 0.16, 0.12]);
    b(m, [13.0, 10.0, 1.0], [4.0, 4.0, 4.0], [0.95, 0.80, 0.10]); // tape measure
    b(m, [-6.0, 38.5, 5.0], [0.7, 4.0, 0.7], [0.95, 0.78, 0.15]); // pencil
    b(m, [0.0, 40.0, 0.0], [20.0, 2.0, 14.0], [0.30, 0.26, 0.22]); // short hair
}

/// Evan: pale and thin, dark sunglasses, a lanyard badge and a clipboard.
fn evan(m: &mut Mesh) {
    let mut sh = Shell::new([0.84, 0.85, 0.90]);
    sh.w = 18.0;
    sh.h = 38.0;
    sh.trim = [0.62, 0.64, 0.70];
    sh.lamp = false;
    sh.hose = false;
    sh.plate = false;
    sh.clamps = false;
    sh.draw(m);
    shades(m, 4.0 + 38.0 * 0.82, [0.04, 0.04, 0.06], 8.8);
    b(m, [0.0, 25.0, 7.7], [0.5, 16.0, 0.3], [0.2, 0.2, 0.26]); // a lanyard
    b(m, [0.0, 16.0, 7.9], [5.0, 6.0, 0.5], WHITE); // the badge
    b(m, [0.0, 17.0, 8.3], [3.0, 2.0, 0.3], [0.3, 0.3, 0.4]);
    b(m, [-13.5, 17.0, 3.0], [1.0, 14.0, 10.0], [0.55, 0.42, 0.28]); // a clipboard at his side
    b(m, [-14.1, 17.0, 3.0], [0.4, 12.0, 8.0], WHITE);
    b(m, [-14.4, 24.5, 3.0], [0.6, 1.4, 3.0], [0.75, 0.75, 0.78]);
    b(m, [0.0, 42.4, 0.0], [17.0, 2.0, 12.0], [0.22, 0.22, 0.26]); // neat dark hair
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
        b(m, [-6.5 + k as f32 * 1.6, 15.5, 8.4], [1.1, 1.1, 0.3], [0.85, 0.80, 0.55]); // a row of watches
    }
    b(m, [5.0, 15.0, 8.4], [3.4, 4.0, 0.3], [0.16, 0.20, 0.16]); // a calculator
    b(m, [5.0, 16.0, 8.7], [2.6, 1.0, 0.3], [0.6, 0.85, 0.6]);
    m.cuboid_roll([3.6, 31.4, 9.0], [4.4, 0.8, 0.4], 0.35, [0.1, 0.1, 0.1]); // one raised brow
    b(m, [-3.6, 30.6, 9.0], [4.4, 0.8, 0.4], [0.1, 0.1, 0.1]);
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
        b(m, [0.0, 22.0 - k as f32 * 4.5, 8.0], [1.4, 1.4, 0.5], scale(coat, 0.5)); // coat buttons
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
        b(m, [-3.0 + k as f32 * 2.0, 12.0, 7.9], [1.0, 2.0, 0.4], if second { [0.55, 0.57, 0.62] } else { [0.62, 0.64, 0.70] }); // a serial number
    }
    b(m, [0.0, 47.0, 0.0], [17.0, 2.0, 13.0], [0.12, 0.12, 0.16]); // a flat cap of hair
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
            assert!(hi[0].max(-lo[0]) < 26.0 && hi[2].max(-lo[2]) < 20.0, "{p:?} fits a counter spot: x {:?} z {:?}", (lo[0], hi[0]), (lo[2], hi[2]));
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
        let outer = |m: &Mesh, col: V3| boxes(m, |v| dist(v.color, col) < 0.02 && v.pos[0].abs() > 7.6 && v.pos[0].abs() < 10.6 && v.pos[1] > 37.6 && v.pos[2] > 7.0); // the slabs' top front corners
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
}
