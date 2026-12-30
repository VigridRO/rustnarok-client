//! Vigrid's own looks of some skills, drawn from the Glass skin's pictures (`heal/`, `ruwach/`, `sight/`, `safetywall/` and
//! `quicken/` in its folder). Heal: a green circle and a flower open on the ground, a ribbon of light goes up, crosses and leaves rise.
//! Ruwach: a golden circle opens (invocation), a winged light flies round (orbit), a ring of light runs out (reveal), and
//! it goes on circling as long as Ruwach is on (vigilance); whoever it finds gets a mark. Sight does the same in
//! fire: two fireballs fly round and one stays, and flames run out along the ground. Safety Wall: a violet circle opens
//! (cast), the barrier comes up (rise) and stands as long as the wall does (protect); a blow it stops flashes on it (deflect).
//! The quickens (Two-Hand's and Spear's) in gold and Aura Blade in blue: a golden sword falls and opens into two over a circle, or a winged blue one rises, streaks of light run round,
//! wind and light play at the player's feet while the status is on, and each blow draws a gust.
//! Without the pictures the usual effects show.
// ponytail: all of the motion here is Vigrid's design, not the real client's.

use super::warp_rune::{Face, circle_sheet, ease_out, part, swell};
use crate::world::{MeshVertex, Vector};

/// The effects of the skills: Heal's by its amount, Ruwach and Safety Wall.
const HEALS: [(u32, f32); 4] = [(7, 0.75), (312, 0.9), (313, 1.05), (325, 1.2)];
const SIGHT: u32 = 22;
const RUWACH: u32 = 33;
const SAFETY_WALL: u32 = 315;
/// Two-Hand Quicken's and Spear Quicken's, and Aura Blade's.
const QUICKENS: [u32; 2] = [130, 250];
const AURA_BLADES: u32 = 367;
/// Ruwach's skill, whose hits are what it finds, and Safety Wall's unit on the ground (rathena's UNT_SAFETYWALL).
pub const RUWACH_SKILL: u16 = 24;
pub const WALL_UNIT: u32 = 0x7e;
/// How far away a blow may come from for the wall to be what stops it, in cells: farther ones go through it.
pub const WALL_REACH: u32 = 3;
/// How far from its unit Sight finds the hidden, in cells.
pub const SIGHT_REACH: u32 = 3;

const HEAL: [&str; 12] = [
    "heal/sigil.png",
    "heal/flower.png",
    "heal/swirl.png",
    "heal/burst.png",
    "heal/cross1.png",
    "heal/cross2.png",
    "heal/cross3.png",
    "heal/leaf1.png",
    "heal/leaf2.png",
    "heal/leaf3.png",
    "heal/spark1.png",
    "heal/spark2.png",
];
const SPIRITS: [&str; 3] = ["ruwach/spirit1.png", "ruwach/spirit2.png", "ruwach/spirit3.png"];
const RUWACHS: [&str; 14] = [
    "ruwach/sigil.png",
    "ruwach/pulse.png",
    "ruwach/comet.png",
    "ruwach/halo.png",
    "ruwach/burst.png",
    "ruwach/alert.png",
    "ruwach/cross1.png",
    "ruwach/cross2.png",
    "ruwach/cross3.png",
    "ruwach/spark1.png",
    "ruwach/spark2.png",
    SPIRITS[0],
    SPIRITS[1],
    SPIRITS[2],
];
const FIRES: [&str; 3] = ["sight/fire1.png", "sight/fire2.png", "sight/fire3.png"];
const SIGHTS: [&str; 13] = [
    "sight/sigil.png",
    "sight/arc.png",
    "sight/halo.png",
    "sight/burst.png",
    "sight/alert.png",
    "sight/cross1.png",
    "sight/cross2.png",
    "sight/cross3.png",
    "sight/spark1.png",
    "sight/spark2.png",
    FIRES[0],
    FIRES[1],
    FIRES[2],
];
/// A fireball flies down to the left in its picture: what turns it to fly right.
const FIRE_TURN: f32 = -135.0;
const WALLS: [&str; 11] = [
    "safetywall/sigil.png",
    "safetywall/wall.png",
    "safetywall/burst.png",
    "safetywall/hit1.png",
    "safetywall/hit2.png",
    "safetywall/block.png",
    "safetywall/rune1.png",
    "safetywall/rune2.png",
    "safetywall/rune3.png",
    "safetywall/spark1.png",
    "safetywall/spark2.png",
];

const QUICKEN: [&str; 10] = [
    "quicken/sigil.png",
    "quicken/sword.png",
    "quicken/gust1.png",
    "quicken/gust2.png",
    "quicken/gust3.png",
    "quicken/spark.png",
    "quicken/spark2.png",
    "quicken/flame.png",
    "quicken/burst.png",
    "quicken/streak.png",
];
const AURA_BLADE: [&str; 10] = [
    "aurablade/sigil.png",
    "aurablade/sword.png",
    "aurablade/gust1.png",
    "aurablade/gust2.png",
    "aurablade/gust3.png",
    "aurablade/spark.png",
    "aurablade/spark2.png",
    "aurablade/flame.png",
    "aurablade/burst.png",
    "aurablade/streak.png",
];
/// When the falling sword lands and opens into two, in ticks.
const LANDS: f32 = 10.0;
/// The pieces of a streak round the unit, and how far round it reaches.
const STREAK_STEPS: usize = 20;
const STREAK_REACH: f32 = 3.6;

const WHITE: [f32; 3] = [1.0; 3];
/// How long a look that lasts takes to go once it is over, in 16 ms ticks.
pub const FADE: f32 = 16.0;
/// When a look's parts start (the pictures' 0.15, 0.35 and 0.55 s), in ticks.
const SECOND: f32 = 9.0;
const THIRD: f32 = 22.0;
const LAST: f32 = 34.0;
/// Where Ruwach's light flies on the screen round its unit, in sprite pixels from the feet: the middle's height, half its
/// width and height, and how much it leans.
const ORBIT: [f32; 4] = [-92.0, 54.0, 17.0, -0.24];
/// The barrier's size in sprite pixels, and how far down its picture the ground is.
const BARRIER: [f32; 2] = [107.0, 170.0];
const BARRIER_FOOT: f32 = 0.8;

/// The two buffs of a sword that move alike, each with pictures of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blade {
    /// A quicken's gold.
    Gold,
    /// Aura Blade's blue.
    Blue,
}

impl Blade {
    /// The one a status brings.
    pub fn of(status: u16) -> Option<Self> {
        match status {
            crate::actor::AURA_BLADE => Some(Blade::Blue),
            _ => crate::actor::QUICKENS.contains(&status).then_some(Blade::Gold),
        }
    }

    fn pictures(self) -> &'static [&'static str; 10] {
        match self {
            Blade::Gold => &QUICKEN,
            Blade::Blue => &AURA_BLADE,
        }
    }

    /// How far on in its motions it is, in ticks, so that the two together don't move as one.
    fn ahead(self) -> f32 {
        if self == Blade::Gold { 0.0 } else { 37.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// By its size.
    Heal(f32),
    Ruwach,
    /// On whoever Ruwach finds.
    Found,
    Sight,
    /// On whoever Sight finds.
    Seen,
    Wall,
    /// A blow the wall stopped, from the right of the screen or the left.
    Block {
        right: bool,
    },
    /// A quicken or Aura Blade starts.
    Quicken(Blade),
    /// On the player for as long as it lasts.
    Quickened(Blade),
    /// A quickened blow, to the right of the screen or the left, cutting up or down.
    Flurry {
        right: bool,
        up: bool,
        blade: Blade,
    },
}

impl Look {
    /// The look of an effect.
    pub fn of(effect: u32) -> Option<Self> {
        match effect {
            RUWACH => Some(Look::Ruwach),
            SIGHT => Some(Look::Sight),
            SAFETY_WALL => Some(Look::Wall),
            _ if QUICKENS.contains(&effect) => Some(Look::Quicken(Blade::Gold)),
            AURA_BLADES => Some(Look::Quicken(Blade::Blue)),
            _ => HEALS.iter().find(|(heal, _)| *heal == effect).map(|&(_, size)| Look::Heal(size)),
        }
    }

    /// The effect whose place it takes (/effect off hides it with that one).
    pub fn effect(self) -> u32 {
        match self {
            Look::Heal(_) => HEALS[1].0,
            Look::Ruwach | Look::Found => RUWACH,
            Look::Sight | Look::Seen => SIGHT,
            Look::Wall | Look::Block { .. } => SAFETY_WALL,
            Look::Quicken(blade) | Look::Quickened(blade) | Look::Flurry { blade, .. } => match blade {
                Blade::Gold => QUICKENS[0],
                Blade::Blue => AURA_BLADES,
            },
        }
    }

    pub fn pictures(self) -> &'static [&'static str] {
        match self {
            Look::Heal(_) => &HEAL,
            Look::Ruwach | Look::Found => &RUWACHS,
            Look::Sight | Look::Seen => &SIGHTS,
            Look::Wall | Look::Block { .. } => &WALLS,
            Look::Quicken(blade) | Look::Quickened(blade) | Look::Flurry { blade, .. } => blade.pictures(),
        }
    }

    /// How long it shows, in ticks; none for one that stands until it is told to go.
    pub fn length(self) -> Option<f32> {
        match self {
            Look::Heal(_) => Some(92.0),
            Look::Found | Look::Seen | Look::Block { .. } => Some(50.0),
            Look::Quicken(_) => Some(84.0),
            Look::Flurry { .. } => Some(15.0),
            Look::Ruwach | Look::Sight | Look::Wall | Look::Quickened(_) => None,
        }
    }
}

/// Bigger than it ends up for a moment, as it comes.
fn pop(life: f32) -> f32 {
    ease_out(part(life, 0.0, 0.12)) * (1.0 + 0.25 * (1.0 - part(life, 0.08, 0.25)))
}

/// A streak of light round the feet `at`: its head's turn in radians, how high it runs and how far that tilts, how far out, its
/// width (all in world units) and its alpha. It stands in the world, so the unit covers what is behind it.
fn streak(at: Vector, head: f32, [up, tilt]: [f32; 2], radius: f32, wide: f32, alpha: f32) -> Vec<MeshVertex> {
    let corner = |step: usize, top: bool| {
        let along = step as f32 / STREAK_STEPS as f32;
        let (sin, cos) = (head - STREAK_REACH * (1.0 - along)).sin_cos();
        let height = up + tilt * cos + if top { wide / 2.0 } else { -wide / 2.0 };
        MeshVertex {
            position: [at[0] + sin * radius, at[1] + height, at[2] + cos * radius],
            uv: [along * 0.998 + 0.001, if top { 0.0 } else { 1.0 }],
            tint: [1.0, 1.0, 1.0, alpha],
        }
    };
    let pieces = (0..STREAK_STEPS).flat_map(|step| {
        let [a, b, c, d] = [corner(step, false), corner(step, true), corner(step + 1, false), corner(step + 1, true)];
        [a, b, c, b, c, d]
    });
    pieces.collect()
}

/// A quicken's streaks at a tick.
fn streaks(look: Look, age: f32, left: f32, at: Vector) -> Vec<(&'static str, Vec<MeshVertex>)> {
    // Each its head's turn, its height and tilt, how far out it runs, its width and its alpha.
    let (Look::Quicken(blade) | Look::Quickened(blade)) = look else { return Vec::new() };
    let light = blade.pictures()[9];
    let run: Vec<(f32, [f32; 2], f32, f32, f32)> = match look {
        Look::Quicken(_) => {
            let on = part(age, LANDS, LANDS + 6.0) * (1.0 - part(age, 58.0, 76.0));
            let turn = 0.13 * age;
            let out = 5.5 + 3.0 * ease_out(part(age, LANDS, 28.0));
            vec![(turn, [3.5, 1.2], out + 0.8, 5.0, on), (turn + 2.1, [7.0, -1.4], out, 4.4, on), (turn + 4.2, [10.5, 1.0], out - 0.9, 3.6, on)]
        }
        Look::Quickened(_) => {
            let on = part(age, 56.0, 84.0) * left;
            let turn = 0.07 * (age + blade.ahead());
            vec![(1.9 * turn, [1.6, 0.4], 7.8, 2.8, 0.8 * on), (1.4 * turn + 3.1, [5.5, 1.3], 7.0, 2.6, 0.7 * on)]
        }
        _ => Vec::new(),
    };
    let shown = run.into_iter().filter(|(.., alpha)| *alpha > 0.0);
    let mut meshes: Vec<_> = shown.map(|(head, height, radius, wide, alpha)| (light, streak(at, head, height, radius, wide, alpha))).collect();
    // Thin light goes up round a quickened player.
    if matches!(look, Look::Quickened(_)) {
        let strands = (0..7).flat_map(|n| {
            let life = ((age + blade.ahead()) / 46.0 + n as f32 * 0.618) % 1.0;
            let (sin, cos) = (n as f32 * 2.4 + ((age + blade.ahead()) / 46.0 + n as f32 * 0.618).floor()).sin_cos();
            let foot = 0.3 + 9.0 * life;
            let corner = |side: f32, up: bool| MeshVertex {
                position: [at[0] + sin * 6.4 + cos * side, at[1] + foot + if up { 0.0 } else { -5.0 * swell(life) }, at[2] + cos * 6.4 - sin * side],
                uv: [if up { 0.95 } else { 0.02 }, 0.5 + side / 0.9],
                tint: [1.0, 1.0, 1.0, 0.8 * swell(life) * part(age, 56.0, 84.0) * left],
            };
            let [a, b, c, d] = [corner(-0.45, false), corner(-0.45, true), corner(0.45, false), corner(0.45, true)];
            [a, b, c, b, c, d]
        });
        // Tongues of wind at the feet, each to its own beat, standing on the ring they burn in: the unit covers those behind.
        let flames = (0..11).flat_map(|n| {
            let life = ((age + blade.ahead()) / 34.0 + n as f32 * 0.382) % 1.0;
            let (sin, cos) = (n as f32 * std::f32::consts::TAU / 11.0 + 0.012 * age).sin_cos();
            let side = (4.0 + 0.8 * (n % 3) as f32) * (0.7 + 0.4 * swell(life));
            let corner = |across: f32, up: f32| MeshVertex {
                position: [at[0] + sin * (5.4 + up) + cos * across * side, at[1] + 0.1 + up * side, at[2] + cos * (5.4 + up) - sin * across * side],
                uv: [if n % 2 == 0 { 0.5 + across } else { 0.5 - across }, 1.0 - up],
                tint: [1.0, 1.0, 1.0, 0.85 * swell(life) * part(age, 56.0, 84.0) * left],
            };
            let [a, b, c, d] = [corner(-0.5, 0.0), corner(-0.5, 1.0), corner(0.5, 0.0), corner(0.5, 1.0)];
            [a, b, c, b, c, d]
        });
        if left > 0.0 && age > 56.0 {
            meshes.push((blade.pictures()[7], flames.collect()));
            meshes.push((light, strands.collect()));
        }
    }
    // Light stands up off the circle's rim as the sword lands.
    let rise = part(age, LANDS, 40.0);
    if matches!(look, Look::Quicken(_)) && rise > 0.0 && rise < 1.0 {
        let spikes = (0..18).flat_map(|n| {
            let (sin, cos) = (n as f32 * std::f32::consts::TAU / 18.0).sin_cos();
            let high = [8.0, 4.5, 6.0][n % 3] * swell(rise).sqrt();
            let corner = |side: f32, up: bool| MeshVertex {
                position: [at[0] + sin * 9.5 + cos * side, at[1] + if up { high } else { 0.2 }, at[2] + cos * 9.5 - sin * side],
                uv: [if up { 0.02 } else { 0.95 }, 0.5 + side / 1.8],
                tint: [1.0, 1.0, 1.0, 1.0 - rise * rise],
            };
            let [a, b, c, d] = [corner(-0.9, false), corner(-0.9, true), corner(0.9, false), corner(0.9, true)];
            [a, b, c, b, c, d]
        });
        meshes.push((light, spikes.collect()));
    }
    meshes
}

/// The pictures lying on the ground at a tick, laid over its slopes, lowest first. `left` is how much of the look is left:
/// 1 until it goes, then down to 0.
pub fn circles(look: Look, age: f32, left: f32, at: Vector, ground: impl Fn(f32, f32) -> f32) -> Vec<(&'static str, Vec<MeshVertex>)> {
    // Each picture, how far inside its square its rim lies, the rim's radius, its turn in degrees and its alpha.
    let laid: Vec<(&'static str, f32, [f32; 3])> = match look {
        Look::Heal(size) => {
            let open = ease_out(part(age, 0.0, 12.0));
            let bloom = ease_out(part(age, 8.0, 26.0));
            vec![
                (HEAL[0], 0.8, [9.5 * size * (0.3 + 0.7 * open), 0.7 * age, part(age, 0.0, 6.0) * (1.0 - part(age, 62.0, 90.0))]),
                (HEAL[1], 0.9, [5.5 * size * (0.2 + 0.8 * bloom), -1.1 * age, 0.85 * part(age, 8.0, 14.0) * (1.0 - part(age, 46.0, 70.0))]),
            ]
        }
        Look::Ruwach => {
            let open = ease_out(part(age, 0.0, SECOND));
            let out = part(age, THIRD, 42.0);
            // Full while it is cast, then fainter for as long as it lasts.
            let steady = 1.0 - 0.45 * part(age, LAST, 60.0);
            vec![
                (RUWACHS[0], 0.8, [9.5 * (0.3 + 0.7 * open), 0.4 * age, part(age, 0.0, 5.0) * steady * left]),
                (RUWACHS[1], 0.78, [5.0 + 13.0 * ease_out(out), 0.0, part(age, THIRD, THIRD + 3.0) * (1.0 - out) * left]),
            ]
        }
        Look::Wall => {
            let open = ease_out(part(age, 0.0, SECOND));
            vec![(WALLS[0], 0.74, [8.5 * (0.3 + 0.7 * open), 0.3 * age, part(age, 0.0, 5.0) * (1.0 - 0.2 * part(age, LAST, 60.0)) * left])]
        }
        Look::Sight => {
            let open = ease_out(part(age, 0.0, SECOND));
            let steady = 1.0 - 0.4 * part(age, LAST, 60.0);
            vec![(SIGHTS[0], 0.72, [9.0 * (0.3 + 0.7 * open), 0.4 * age, part(age, 0.0, 5.0) * steady * left])]
        }
        Look::Quicken(blade) => {
            let open = ease_out(part(age, 2.0, 18.0));
            let wave = part(age, LANDS, 30.0);
            // Aura Blade sends rings of light out instead of its circle.
            let (ring, strong) = if blade == Blade::Gold { (blade.pictures()[0], 0.5) } else { (blade.pictures()[8], 0.9) };
            vec![
                (blade.pictures()[0], 0.8, [9.5 * (0.3 + 0.7 * open), 0.9 * age, part(age, 2.0, 8.0) * (1.0 - part(age, 58.0, 84.0))]),
                (ring, 0.8, [8.0 + 7.0 * ease_out(wave), 0.9 * age, if age < LANDS { 0.0 } else { strong * (1.0 - wave) }]),
            ]
        }
        // No circle: that would look like a cast going on and on.
        Look::Quickened(_) | Look::Found | Look::Seen | Look::Block { .. } | Look::Flurry { .. } => Vec::new(),
    };
    let shown = laid.into_iter().filter(|(.., [_, _, alpha])| *alpha > 0.0);
    shown.map(|(picture, rim, circle)| (picture, circle_sheet(circle, rim, at, &ground))).chain(streaks(look, age, left, at)).collect()
}

/// Where a light circling its unit is `since` ticks after it set off, `speed` radians a tick once its first rush is over and
/// `ahead` of the usual place: its place in sprite pixels from the feet, the way it flies in degrees and how near it is (1 in
/// front of the unit, 0 behind it).
fn flight(since: f32, speed: f32, ahead: f32) -> ([f32; 2], f32, f32) {
    let since = since.max(0.0);
    let turn = 2.4 + speed * since + 3.6 * ease_out(part(since, 0.0, 40.0)) + ahead;
    let (sin, cos) = turn.sin_cos();
    let [middle, wide, high, lean] = ORBIT;
    let bob = 2.5 * (since * 0.07).sin();
    let way = [-wide * sin, high * cos - lean * wide * sin];
    ([wide * cos, middle + high * sin + lean * wide * cos + bob], way[1].atan2(way[0]).to_degrees(), 0.5 + 0.5 * sin)
}

/// The pictures facing the camera at a tick, farthest back first.
pub fn faces(look: Look, age: f32, left: f32, at: Vector) -> Vec<Face> {
    let mut faces = Vec::new();
    // Sight's flames: some along its circle as it is lit, then a ring of them running out over the ground. Each has its own
    // size, start and flicker, so that they burn as a fire does.
    if look == Look::Sight {
        for (count, from, lasts, [near, far], big) in [(9, 1.0, 26.0, [6.0, 7.5], 17.0), (38, THIRD - 2.0, 26.0, [7.0, 12.0], 36.0)] {
            for n in 0..count {
                let own = |salt: f32| ((n as f32 * 12.9898 + salt * 78.233).sin() * 43758.547).fract().abs();
                let life = part(age, from + 5.0 * own(1.0), from + 5.0 * own(1.0) + lasts * (0.75 + 0.25 * own(2.0)));
                let alpha = 0.85 * swell(life).sqrt() * left;
                if alpha <= 0.01 {
                    continue;
                }
                let (sin, cos) = ((n as f32 + 0.6 * own(3.0)) * std::f32::consts::TAU / count as f32).sin_cos();
                let radius = near + (far - near) * ease_out(life);
                let side = big * (0.7 + 0.5 * own(4.0)) * (1.0 - 0.45 * life) * (1.0 + 0.08 * (age * 0.22 + n as f32 * 2.0).sin());
                let place = [at[0] + sin * radius, at[1] + 0.5 + 2.0 * life, at[2] + cos * radius];
                // The pictures' flames lean to the right: turned to stand up, swaying a little.
                let angle = -45.0 + 9.0 * (age * 0.12 + n as f32 * 1.7).sin();
                faces.push(Face { picture: FIRES[n % 3], at: place, corner: [-side / 2.0, -side * 0.8], size: [side; 2], angle, colour: WHITE, alpha });
            }
        }
    }
    // A picture whose middle is `x` and `y` sprite pixels from the feet.
    let mut show = |picture: &'static str, [x, y]: [f32; 2], [w, h]: [f32; 2], angle: f32, alpha: f32| {
        if alpha * left > 0.0 {
            faces.push(Face { picture, at, corner: [x - w / 2.0, y - h / 2.0], size: [w, h], angle, colour: WHITE, alpha: alpha * left });
        }
    };
    // How far through its life each of `count` things is that come `gap` ticks apart from tick `from`, `lasts` ticks each.
    let each = |count: usize, from: f32, gap: f32, lasts: f32| {
        (0..count).map(move |n| (n, (age - from - gap * n as f32) / lasts)).filter(|(_, life)| (0.0..1.0).contains(life))
    };
    // The same for things that come again and again, once all have come.
    let again = |count: usize, from: f32, lasts: f32| {
        (0..count).filter_map(move |n| {
            let since = age - from - lasts * n as f32 / count as f32;
            (since >= 0.0).then(|| (n, since / lasts % 1.0))
        })
    };
    let side_of = |n: usize| (n as f32 * 137.5).to_radians().sin();
    match look {
        Look::Heal(size) => {
            let up = ease_out(part(age, 8.0, 24.0));
            let high = 165.0 * size * up;
            show(HEAL[2], [0.0, 8.0 - high / 2.0], [62.0 * size, high], 0.0, 0.62 * part(age, 8.0, 13.0) * (1.0 - part(age, 48.0, 72.0)));
            let flash = part(age, 12.0, 32.0);
            show(HEAL[3], [0.0, -48.0], [130.0 * size * (0.5 + 0.5 * ease_out(flash)); 2], 0.0, if age < 12.0 { 0.0 } else { 0.9 * (1.0 - flash) });
            for (n, life) in each(4, 18.0, 6.0, 42.0) {
                let sway = (life * 5.0 + n as f32).sin();
                show(
                    HEAL[7 + n % 3],
                    [46.0 * size * side_of(n + 2) + 7.0 * sway, -12.0 - 95.0 * size * life],
                    [22.0; 2],
                    70.0 * n as f32 + 40.0 * sway,
                    swell(life).sqrt(),
                );
            }
            for (n, life) in each(8, 6.0, 4.0, 30.0) {
                let big = 15.0 + (n % 3) as f32 * 5.0;
                show(HEAL[10 + n % 2], [42.0 * size * side_of(n), -8.0 - (50.0 + 12.0 * (n % 4) as f32) * life], [big; 2], 0.0, swell(life));
            }
            // The crosses, the biggest in the middle.
            for (n, life) in each(5, 16.0, 6.0, 44.0) {
                let (x, big) = [(0.0, 34.0), (-30.0, 25.0), (30.0, 25.0), (-16.0, 18.0), (17.0, 18.0)][n];
                let picture = HEAL[4 + [0, 1, 1, 2, 2][n]];
                show(picture, [x * size, -38.0 - 78.0 * size * ease_out(life)], [big * size * pop(life); 2], 0.0, 1.0 - part(life, 0.6, 1.0));
            }
        }
        Look::Ruwach => {
            let flight = |back: f32| flight(age - SECOND - back, 0.05, 0.0);
            show(RUWACHS[9], [16.0, -72.0], [58.0 * pop(age / 60.0); 2], 0.0, 1.0 - part(age, SECOND, 20.0));
            // The painted ribbons only flash by; the light that stays is the spirit's own tail.
            show(RUWACHS[2], [0.0, -52.0], [122.0, 97.0], 0.0, 0.35 * swell(part(age, SECOND, 36.0)));
            show(RUWACHS[3], [0.0, ORBIT[0]], [126.0, 66.0], 0.0, 0.5 * swell(part(age, THIRD, 56.0)));
            // The tail: light dropped along the way, thinner and fainter the older it is, with a glint here and there.
            for old in (1..=44).rev().filter(|&old| age - SECOND > 1.5 * old as f32) {
                let gone = old as f32 / 45.0;
                let ([x, y], _, near) = flight(1.5 * old as f32);
                let sway = 2.0 * gone * (age * 0.1 + old as f32 * 0.4).sin();
                let glint = if old % 7 == 3 { 1.5 + 0.4 * (age * 0.2 + old as f32).sin() } else { 1.0 };
                let side = (20.0 - 13.0 * gone) * (0.8 + 0.3 * near) * glint;
                show(RUWACHS[10], [x, y + 5.0 + sway], [side; 2], 0.0, 0.6 * (1.0 - gone).powf(1.2) * (0.75 + 0.25 * near));
            }
            let (light, way, near) = flight(0.0);
            let flash = part(age, THIRD - 3.0, LAST + 4.0);
            show(RUWACHS[4], light, [60.0 + 60.0 * ease_out(flash); 2], 15.0 * flash, 0.75 * swell(flash));
            // The spirit beats its wings, leans into its way and turns from one picture into the next bit by bit.
            let beat = (age * 0.32).sin();
            let side = 48.0 * (0.8 + 0.3 * near);
            let size = [side * (1.0 - 0.05 * beat), side * (1.0 + 0.1 * beat)];
            let come = part(age, SECOND, SECOND + 6.0) * (0.75 + 0.25 * near);
            let lean = 12.0 * way.to_radians().cos();
            let golden = part(age, THIRD, LAST);
            let other = 0.5 + 0.5 * (age * 0.1).sin();
            show(SPIRITS[0], light, size, lean, come * (1.0 - golden));
            show(SPIRITS[1], light, size, lean, come * golden);
            show(SPIRITS[2], light, size, lean, come * golden * other);
            for (n, life) in each(4, 14.0, 6.0, 44.0) {
                let big = [20.0, 15.0, 12.0][n % 3];
                let sway = 4.0 * (life * 4.0 + n as f32).sin();
                show(RUWACHS[6 + n % 3], [46.0 * side_of(n + 1) + sway, -14.0 - 70.0 * ease_out(life)], [big; 2], 0.0, 0.9 * swell(life));
            }
            // Motes of light off the circle.
            for (n, life) in again(8, SECOND, 96.0) {
                let sway = 6.0 * (life * 5.0 + n as f32 * 2.0).sin();
                let big = (9.0 + 3.0 * (n % 3) as f32) * (1.0 - 0.4 * life);
                show(RUWACHS[10], [52.0 * side_of(n) + sway, -2.0 - (58.0 + 12.0 * (n % 3) as f32) * life], [big; 2], 0.0, 0.8 * swell(life));
            }
        }
        Look::Sight => {
            let flight = |back: f32, ahead: f32| flight(age - SECOND - back, 0.055, ahead);
            let kindled = 1.0 - part(age, SECOND, 20.0);
            show(FIRES[1], [16.0, -78.0], [46.0 * pop(age / 60.0); 2], -45.0, kindled);
            show(SIGHTS[8], [16.0, -72.0], [50.0 * pop(age / 60.0); 2], 0.0, 0.7 * kindled);
            // The painted ribbons only flash by; the fire that stays is the ball's own tail.
            show(SIGHTS[1], [0.0, -62.0], [128.0, 86.0], 0.0, 0.7 * swell(part(age, SECOND, 36.0)));
            show(SIGHTS[2], [0.0, ORBIT[0]], [130.0, 76.0], 0.0, 0.5 * swell(part(age, THIRD, 56.0)));
            // One picture turns into the next bit by bit.
            let (frame, blend) = ((age / 10.0) as usize, age / 10.0 % 1.0);
            let come = part(age, SECOND, SECOND + 6.0);
            for (ahead, size, alpha, tail) in [(std::f32::consts::PI, 34.0, come * (1.0 - part(age, THIRD, LAST + 8.0)), 12), (0.0, 46.0, come, 30)] {
                // The tail: flames dropped along the way, smaller and fainter the older they are.
                for old in (1..=tail).rev().filter(|&old| age - SECOND > 2.0 * old as f32) {
                    let gone = old as f32 / (tail + 1) as f32;
                    let ([x, y], way, near) = flight(2.0 * old as f32, ahead);
                    let sway = 2.5 * gone * (age * 0.15 + old as f32 * 0.8).sin();
                    let side = size * (0.8 - 0.6 * gone) * (0.8 + 0.3 * near);
                    show(FIRES[2], [x, y + sway - 4.0 * gone], [side; 2], way + FIRE_TURN, 0.5 * alpha * (1.0 - gone).powf(1.2) * (0.75 + 0.25 * near));
                }
                let (ball, way, near) = flight(0.0, ahead);
                let side = size * (0.8 + 0.3 * near) * (1.0 + 0.04 * (age * 0.3).sin());
                let alpha = alpha * (0.75 + 0.25 * near);
                show(FIRES[frame % 3], ball, [side; 2], way + FIRE_TURN, alpha);
                show(FIRES[(frame + 1) % 3], ball, [side; 2], way + FIRE_TURN, alpha * blend);
            }
            let flash = part(age, THIRD - 3.0, LAST + 2.0);
            show(SIGHTS[3], flight(0.0, 0.0).0, [45.0 + 45.0 * ease_out(flash); 2], 20.0 * flash, 0.65 * swell(flash));
            for (n, life) in each(4, 14.0, 6.0, 44.0) {
                let big = [18.0, 14.0, 11.0][n % 3];
                let sway = 5.0 * (life * 5.0 + n as f32).sin();
                show(SIGHTS[5 + n % 3], [46.0 * side_of(n + 1) + sway, -14.0 - 70.0 * ease_out(life)], [big; 2], 0.0, 0.8 * swell(life));
            }
            // Embers off the circle.
            for (n, life) in again(9, SECOND, 84.0) {
                let sway = 7.0 * (life * 6.0 + n as f32 * 2.0).sin();
                let big = (8.0 + 4.0 * (n % 3) as f32) * (1.0 - 0.5 * life);
                show(SIGHTS[9], [54.0 * side_of(n) + sway, -2.0 - (60.0 + 14.0 * (n % 3) as f32) * life], [big; 2], 0.0, 0.85 * swell(life));
            }
        }
        Look::Found | Look::Seen => {
            let (burst, alert) = if look == Look::Found { (RUWACHS[4], RUWACHS[5]) } else { (SIGHTS[3], SIGHTS[4]) };
            let life = age / 50.0;
            show(burst, [0.0, -45.0], [70.0 + 50.0 * ease_out(part(age, 0.0, 14.0)); 2], 0.0, 1.0 - part(age, 4.0, 18.0));
            show(alert, [0.0, -128.0 - 6.0 * ease_out(life)], [44.0 * pop(life); 2], 0.0, 1.0 - part(life, 0.75, 1.0));
        }
        Look::Wall => {
            let up = ease_out(part(age, SECOND, THIRD));
            let [wide, high] = [BARRIER[0], BARRIER[1] * up];
            // Clear once it stands, so that whoever is inside shows.
            let glow = 0.92 - 0.3 * part(age, THIRD, LAST) + 0.06 * (age * 0.06).sin();
            show(WALLS[1], [0.0, high * (0.5 - BARRIER_FOOT)], [wide, high], 0.0, glow * part(age, SECOND, SECOND + 5.0));
            // Sparks off the circle, then runes and sparks out of the barrier for as long as it stands.
            for (n, life) in each(8, 0.0, 2.0, 26.0) {
                show(WALLS[10], [50.0 * side_of(n), -4.0 - 60.0 * life], [16.0; 2], 0.0, swell(life));
            }
            for (n, life) in again(4, 12.0, 110.0) {
                show(WALLS[6 + n % 3], [60.0 * side_of(n + 1), -30.0 - 105.0 * life], [19.0; 2], 0.0, 0.9 * swell(life));
            }
            for (n, life) in again(4, LAST, 80.0) {
                show(WALLS[9], [58.0 * side_of(n + 3), -40.0 - 22.0 * n as f32], [18.0; 2], 0.0, 0.8 * swell(life));
            }
        }
        Look::Quicken(blade) => {
            let art = blade.pictures();
            if blade == Blade::Blue {
                // One winged sword rises over the head.
                let up = ease_out(part(age, 2.0, 24.0));
                let gone = part(age, 52.0, 70.0);
                let long = 142.0 * (0.6 + 0.4 * up) * (1.0 + 0.06 * swell(part(age, 20.0, 34.0)));
                let middle = -90.0 - 60.0 * up - 2.5 * (0.12 * age).sin() - 22.0 * gone * gone;
                show(art[1], [0.0, middle], [0.66 * long, long], 0.0, part(age, 2.0, 10.0) * (1.0 - gone));
            } else {
                // One sword falls; where it lands it opens into two behind the shoulders.
                let fall = part(age, 0.0, LANDS);
                let open = ease_out(part(age, LANDS, LANDS + 14.0));
                let gone = part(age, 48.0, 64.0);
                let alpha = part(age, 0.0, 4.0) * (1.0 - gone);
                let long = 134.0 * (1.0 + 0.12 * swell(part(age, LANDS, LANDS + 10.0)));
                for way in if open > 0.0 { &[-1.0, 1.0][..] } else { &[0.0][..] } {
                    let angle = way * 40.0 * open;
                    let (sin, cos) = angle.to_radians().sin_cos();
                    // Its hilt stays near the shoulder as it turns.
                    let hilt = [way * 15.0 * open, -34.0 - 10.0 * open - 110.0 * (1.0 - fall * fall) - 12.0 * gone];
                    show(art[1], [hilt[0] + sin * 0.36 * long, hilt[1] - cos * 0.36 * long], [0.308 * long, long], angle, alpha);
                }
            }
            let flash = part(age, LANDS - 2.0, 26.0);
            let light = if blade == Blade::Gold { art[8] } else { art[5] };
            show(light, [0.0, -22.0], [90.0 + 90.0 * ease_out(flash); 2], 0.0, if age < LANDS - 2.0 { 0.0 } else { 0.9 * (1.0 - flash) });
            for (n, life) in each(9, LANDS, 4.0, 26.0) {
                let big = [22.0, 16.0, 12.0][n % 3];
                show(
                    if blade == Blade::Gold { art[5 + n % 2] } else { art[5] },
                    [58.0 * side_of(n + 1), -18.0 - (52.0 + 16.0 * (n % 4) as f32) * ease_out(life)],
                    [big * pop(life); 2],
                    0.0,
                    swell(life),
                );
            }
        }
        Look::Quickened(blade) => {
            let (art, late) = (blade.pictures(), blade.ahead());
            // A gust whips past low down, from one side and then the other.
            for (n, life) in again(2, 60.0 + 2.0 * late, 150.0) {
                let sweep = life / 0.2;
                let way = if n == 0 { 1.0 } else { -1.0 };
                if sweep < 1.0 {
                    show(art[4], [(-26.0 + 52.0 * ease_out(sweep)) * way, -26.0 - 14.0 * sweep], [92.0 * way, 92.0], -14.0 * sweep * way, 0.75 * swell(sweep));
                }
            }
            // Now and then lightning cracks beside the body.
            for (n, life) in again(3, 90.0 + late, 230.0) {
                let crack = life / 0.06;
                if crack < 1.0 {
                    let [x, y] = [[30.0, -78.0], [-32.0, -52.0], [24.0, -30.0]][n];
                    let size = 40.0 + 14.0 * crack;
                    let (size, turn) =
                        if blade == Blade::Gold { ([size; 2], [0.0, 200.0, 90.0][n]) } else { ([1.5 * size, 0.63 * size], [-50.0, 55.0, -20.0][n]) };
                    show(art[6], [x, y], size, turn, 1.0 - crack * crack);
                }
            }
            for (n, life) in again(4, 60.0 + late, 70.0) {
                show(
                    if blade == Blade::Gold { art[6] } else { art[5] },
                    [40.0 * side_of(n + 1), -12.0 - (50.0 + 12.0 * n as f32) * life],
                    [13.0; 2],
                    0.0,
                    0.8 * swell(life),
                );
            }
        }
        Look::Flurry { right, up, blade } => {
            let art = blade.pictures();
            // One gust cuts up and out to the right in its picture; the other bulges to the left, turned round to cut down.
            let way = if right { 1.0 } else { -1.0 };
            let life = age / 15.0;
            let turn = if up { 40.0 - 65.0 * ease_out(life) } else { -40.0 + 65.0 * ease_out(life) };
            let side = 118.0 + 26.0 * ease_out(life);
            let (gust, face) = if up { (art[3], way) } else { (art[2], -way) };
            let place = [(4.0 + 14.0 * ease_out(life)) * way, -46.0];
            show(gust, place, [side * face, side], turn * way, (1.0 - part(life, 0.55, 1.0)) * part(age, 0.0, 1.5));
            show(art[5], [54.0 * way, -46.0], [34.0 * (1.0 - 0.5 * life); 2], 40.0 * life, 0.8 * (1.0 - life));
        }
        Look::Block { right } => {
            // The pictures show a blow from the right: turned round, they are as wide the other way.
            let way = if right { 1.0 } else { -1.0 };
            let life = age / 50.0;
            show(WALLS[2], [20.0 * way, -48.0], [70.0 + 60.0 * ease_out(part(age, 0.0, 14.0)); 2], 0.0, 0.9 * (1.0 - part(age, 3.0, 16.0)));
            let big = 74.0 * pop(life);
            show(WALLS[3], [40.0 * way, -48.0], [big * way, big], 0.0, 1.0 - part(age, 10.0, 18.0));
            show(WALLS[4], [40.0 * way, -48.0], [58.0 * way, 58.0], 0.0, part(age, 10.0, 16.0) * (1.0 - part(age, 20.0, 34.0)));
            let word = pop(life);
            show(WALLS[5], [0.0, -138.0 - 10.0 * ease_out(life)], [58.0 * word, 45.0 * word], 0.0, 1.0 - part(life, 0.7, 1.0));
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKS: [Look; 15] = [
        Look::Heal(1.0),
        Look::Ruwach,
        Look::Found,
        Look::Sight,
        Look::Seen,
        Look::Wall,
        Look::Block { right: true },
        Look::Quicken(Blade::Gold),
        Look::Quickened(Blade::Gold),
        Look::Flurry { right: true, up: true, blade: Blade::Gold },
        Look::Flurry { right: false, up: false, blade: Blade::Gold },
        Look::Quicken(Blade::Blue),
        Look::Quickened(Blade::Blue),
        Look::Flurry { right: true, up: true, blade: Blade::Blue },
        Look::Flurry { right: false, up: false, blade: Blade::Blue },
    ];

    fn shown(look: Look, age: f32, left: f32) -> Vec<&'static str> {
        let circles = circles(look, age, left, [0.0; 3], |_, _| 0.0).into_iter().map(|(picture, _)| picture);
        circles.chain(faces(look, age, left, [0.0; 3]).into_iter().map(|face| face.picture)).collect()
    }

    #[test]
    fn every_picture_shows_and_is_the_skills_own() {
        for look in LOOKS {
            let all: Vec<_> = (0..400).flat_map(|age| shown(look, age as f32, 1.0)).collect();
            assert!(!all.is_empty() && all.iter().all(|picture| look.pictures().contains(picture)), "{look:?}");
        }
        for skill in [&LOOKS[..1], &LOOKS[1..3], &LOOKS[3..5], &LOOKS[5..7], &LOOKS[7..11], &LOOKS[11..]] {
            let all: Vec<_> = skill.iter().flat_map(|&look| (0..400).flat_map(move |age| shown(look, age as f32, 1.0))).collect();
            assert!(skill[0].pictures().iter().all(|picture| all.contains(picture)), "{:?}", skill[0]);
        }
    }

    #[test]
    fn a_look_goes_when_it_is_over() {
        for look in LOOKS {
            match look.length() {
                Some(length) => assert!(shown(look, length, 1.0).is_empty(), "{look:?}"),
                // Ruwach and the wall stand on and on, until they are told to go.
                None => assert!(!shown(look, 5000.0, 1.0).is_empty() && shown(look, 5000.0, 0.0).is_empty(), "{look:?}"),
            }
        }
    }

    #[test]
    fn the_parts_come_in_order() {
        let has = |look, age, picture: &str| shown(look, age, 1.0).contains(&picture);
        assert_eq!([5.0, 15.0, 30.0, 200.0].map(|age| has(Look::Ruwach, age, "ruwach/comet.png")), [false, true, true, false]);
        assert_eq!([5.0, 15.0, 30.0, 200.0].map(|age| has(Look::Ruwach, age, "ruwach/pulse.png")), [false, false, true, false]);
        assert_eq!([5.0, 15.0, 30.0, 200.0].map(|age| has(Look::Sight, age, "sight/halo.png")), [false, false, true, false]);
        assert_eq!([5.0, 15.0, 200.0].map(|age| has(Look::Wall, age, "safetywall/wall.png")), [false, true, true]);
        assert!(has(Look::Wall, 5.0, "safetywall/sigil.png"));
    }

    #[test]
    fn effects_have_their_looks() {
        assert_eq!(
            [7, 312, 325, 33, 315, 130, 250, 367, 304].map(Look::of),
            [
                Some(Look::Heal(0.75)),
                Some(Look::Heal(0.9)),
                Some(Look::Heal(1.2)),
                Some(Look::Ruwach),
                Some(Look::Wall),
                Some(Look::Quicken(Blade::Gold)),
                Some(Look::Quicken(Blade::Gold)),
                Some(Look::Quicken(Blade::Blue)),
                None
            ]
        );
    }

    #[test]
    fn the_sword_opens_into_two_and_the_wind_goes_round() {
        let swords =
            |look, age| faces(look, age, 1.0, [0.0; 3]).into_iter().filter(|face| face.picture == QUICKEN[1]).map(|face| face.angle).collect::<Vec<_>>();
        assert_eq!(swords(Look::Quicken(Blade::Gold), 5.0), [0.0]);
        assert_eq!(swords(Look::Quicken(Blade::Gold), 30.0), [-40.0, 40.0]);
        // The streaks go round the unit, not through it.
        let round = circles(Look::Quickened(Blade::Gold), 200.0, 1.0, [0.0; 3], |_, _| 0.0);
        let streak = &round.iter().find(|(picture, _)| *picture == QUICKEN[9]).unwrap().1;
        assert!(streak.iter().all(|vertex| vertex.position[0].hypot(vertex.position[2]) > 6.0));
    }

    #[test]
    fn a_blow_from_the_left_is_turned_round() {
        let shield = |right| faces(Look::Block { right }, 5.0, 1.0, [0.0; 3]).into_iter().find(|face| face.picture == WALLS[3]).unwrap();
        let (right, left) = (shield(true), shield(false));
        assert!(right.size[0] > 0.0 && left.size[0] == -right.size[0] && left.corner[0] == -right.corner[0]);
    }
}
