//! Vigrid's own warp, drawn from the Glass skin's pictures (`warp/*.png` in its folder). Leaving (EF_TELEPORTATION2, 304)
//! has three parts: the rune circle opens round the feet (cast), a pillar of light goes up with a golden spiral, the
//! winged sword and feathers (ascend), and it all bursts in ice shards (vanish), the leaver standing in it till then.
//! Arriving (EF_ENTRY2, 344) is that turned round: the light goes out over the rune circle, the shards fly in, feathers
//! sink, and a golden ring runs outward. Without the pictures the usual bands show.
// ponytail: all of the motion here is Vigrid's design, not the real client's.

use crate::world::{MeshVertex, Vector};

pub const LEAVING: u32 = 304;
pub const ARRIVING: u32 = 344;
/// A logout (EF_EXIT2): it leaves as a teleport does, but without the winged sword.
pub const LOGOUT: u32 = 314;

/// The skin's pictures (`glass::warp_picture`).
const RUNE: &str = "warp/rune_circle.png";
const LANDING: &str = "warp/arrive_ring.png";
/// The pillar of light: it stands on the ground facing the camera, and is added on.
pub const BEAM: &str = "warp/beam.png";
const FLASH: &str = "warp/flash.png";
/// The glint, white in its picture: it takes the colour it is given.
const SPARKLE: &str = "warp/sparkle.png";
const EMBLEM: &str = "warp/emblem_sword.png";
const FEATHERS: [&str; 2] = ["warp/feather.png", "warp/feather2.png"];
const SHARDS: [&str; 3] = ["warp/shard.png", "warp/shard2.png", "warp/shard3.png"];
/// The spiral's ribbon of golden runes, one length of it.
const RIBBON: &str = "warp/ribbon.png";
pub const PICTURES: [&str; 12] = [RUNE, LANDING, BEAM, FLASH, SPARKLE, EMBLEM, FEATHERS[0], FEATHERS[1], SHARDS[0], SHARDS[1], SHARDS[2], RIBBON];

/// When the pillar starts to rise and when it bursts, in 16 ms ticks: the leaver fades from then on.
const ASCEND: f32 = 14.0;
pub const VANISH: f32 = 36.0;
/// How long the leaver takes to fade, in ticks.
pub const DISSOLVE: f32 = 12.0;

/// How far over the ground the circle lies.
const RISE: f32 = 0.9;
/// The squares along a side of the circle's sheet.
const CIRCLE_TILES: usize = 12;
const RUNE_RADIUS: f32 = 12.0;
/// The ribbon's pieces up the spiral, and how many of its lengths that is.
const SPIRAL_STEPS: usize = 36;
const RIBBON_LENGTHS: usize = 4;
const RIBBON_WIDTH: f32 = 4.2;
/// The pillar's width and height in sprite pixels, and how far down its picture the ground is.
const PILLAR: [f32; 2] = [130.0, 336.0];
const PILLAR_FOOT: f32 = 0.94;
const GOLD: [f32; 3] = [1.0, 0.84, 0.46];
const WHITE: [f32; 3] = [1.0; 3];
const ICE: [f32; 3] = [0.5, 0.88, 1.0];

pub fn is_warp(effect: u32) -> bool {
    matches!(effect, LEAVING | ARRIVING | LOGOUT)
}

/// A picture facing the camera: where it is, its top left corner from there and its size in sprite pixels, its turn in
/// degrees, colour and alpha.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub picture: &'static str,
    pub at: Vector,
    pub corner: [f32; 2],
    pub size: [f32; 2],
    pub angle: f32,
    pub colour: [f32; 3],
    pub alpha: f32,
}

/// How far out and up a thing is, half its side, its turn, its colour and its alpha.
type Look = ([f32; 2], f32, f32, [f32; 3], f32);

/// How far `age` is from tick `from` to tick `to`, 0 to 1.
pub fn part(age: f32, from: f32, to: f32) -> f32 {
    ((age - from) / (to - from)).clamp(0.0, 1.0)
}

/// Fast at first, then settling.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// 0 at both ends of a life, 1 in its middle.
pub fn swell(life: f32) -> f32 {
    (life * std::f32::consts::PI).sin().max(0.0)
}

/// The circles on the ground at a tick, by picture: how far inside its square the picture's rim lies, then the rim's
/// radius, its turn in degrees and its alpha.
fn circles(leaving: bool, age: f32) -> Vec<(&'static str, f32, [f32; 3])> {
    let rune = |radius: f32, turn: f32, alpha: f32| (RUNE, 0.72, [RUNE_RADIUS * radius, turn, alpha]);
    if leaving {
        let radius = 0.3 + 0.7 * ease_out(part(age, 0.0, 14.0)) + 0.12 * ease_out(part(age, VANISH, VANISH + 10.0));
        return vec![rune(radius, 0.9 * age + 0.03 * age * age, part(age, 0.0, 5.0) * (1.0 - part(age, 48.0, 72.0)))];
    }
    let settled = 1.2 - 0.35 * ease_out(part(age, 0.0, 16.0));
    let wave = RUNE_RADIUS * (0.5 + ease_out(part(age, 6.0, 44.0)));
    vec![
        (LANDING, 0.76, [wave, 0.25 * age, part(age, 6.0, 10.0) * (1.0 - part(age, 22.0, 44.0))]),
        rune(settled, -1.2 * age, part(age, 0.0, 5.0) * (1.0 - part(age, 38.0, 62.0))),
    ]
}

/// The part of the golden spiral that shows at a tick, from its tail to its head, 0 at its foot and 1 at its top.
fn spiral(age: f32) -> Option<(f32, f32)> {
    let (tail, head) = (ease_out(part(age, 30.0, 54.0)), ease_out(part(age, ASCEND, 36.0)));
    (head > tail).then_some((tail, head))
}

/// The spiral's ribbon at a tick round the feet `at`: its runes stay in place on it as it runs up.
fn ribbon(age: f32, at: Vector) -> Vec<MeshVertex> {
    let Some((tail, head)) = spiral(age) else { return Vec::new() };
    let per_length = SPIRAL_STEPS / RIBBON_LENGTHS;
    let mut strip = Vec::new();
    for step in 0..SPIRAL_STEPS {
        let (from, to) = ((step as f32 / SPIRAL_STEPS as f32).max(tail), ((step + 1) as f32 / SPIRAL_STEPS as f32).min(head));
        if from >= to {
            continue;
        }
        let vertex = |along: f32, top: bool| {
            let (sin, cos) = (180.0 + 400.0 * along).to_radians().sin_cos();
            let radius = 9.0 - 1.5 * along;
            let up = 1.0 + 17.0 * along + if top { RIBBON_WIDTH } else { 0.0 };
            // It winds leftward seen from outside, and its runes read rightward.
            let u = 1.0 - (along * RIBBON_LENGTHS as f32 - (step / per_length) as f32);
            let alpha = part(along, tail, tail + 0.25);
            MeshVertex {
                position: [at[0] + sin * radius, at[1] + up, at[2] + cos * radius],
                uv: [u, if top { 0.0 } else { 1.0 }],
                tint: [1.0, 1.0, 1.0, alpha],
            }
        };
        let [a, b, c, d] = [vertex(from, false), vertex(from, true), vertex(to, false), vertex(to, true)];
        strip.extend([a, b, c, b, c, d]);
    }
    strip
}

/// A picture lying on the ground round `at`, over its slopes (`ground` gives the height at a point): its rim's radius, its
/// turn in degrees and its alpha; `rim` is how far inside its square the picture's rim lies.
pub fn circle_sheet([radius, turn, alpha]: [f32; 3], rim: f32, at: Vector, ground: &impl Fn(f32, f32) -> f32) -> Vec<MeshVertex> {
    let half = radius / rim;
    let (sin, cos) = turn.to_radians().sin_cos();
    // The picture's top is north, or its runes would read as in a mirror.
    let corner = |column: usize, row: usize| {
        let [u, v] = [column, row].map(|step| step as f32 / CIRCLE_TILES as f32);
        let (x, z) = (half * (2.0 * u - 1.0), half * (2.0 * v - 1.0));
        let (x, z) = (at[0] + x * cos - z * sin, at[2] + x * sin + z * cos);
        MeshVertex { position: [x, ground(x, z) + RISE, z], uv: [u, 1.0 - v], tint: [1.0, 1.0, 1.0, alpha] }
    };
    let tiles = (0..CIRCLE_TILES * CIRCLE_TILES).flat_map(|tile| {
        let (column, row) = (tile % CIRCLE_TILES, tile / CIRCLE_TILES);
        let [a, b, c, d] = [corner(column, row), corner(column + 1, row), corner(column + 1, row + 1), corner(column, row + 1)];
        [a, b, c, a, c, d]
    });
    tiles.collect()
}

/// The circles on the ground at a tick, laid over its slopes: `ground` gives the height at a point.
pub fn circle_meshes(effect: u32, age: f32, at: Vector, ground: impl Fn(f32, f32) -> f32) -> Vec<(&'static str, Vec<MeshVertex>)> {
    let shown = circles(effect != ARRIVING, age).into_iter().filter(|(.., [_, _, alpha])| *alpha > 0.0);
    shown.map(|(picture, rim, circle)| (picture, circle_sheet(circle, rim, at, &ground))).collect()
}

/// The other triangles at a tick round the feet `at`, by picture: the leaver's ribbon.
pub fn meshes(effect: u32, age: f32, at: Vector) -> Vec<(&'static str, Vec<MeshVertex>)> {
    let strip = if effect != ARRIVING { ribbon(age, at) } else { Vec::new() };
    if strip.is_empty() { Vec::new() } else { vec![(RIBBON, strip)] }
}

/// The pictures facing the camera at a tick, farthest back first.
pub fn faces(effect: u32, age: f32, at: Vector) -> Vec<Face> {
    let leaving = effect != ARRIVING;
    let mut faces = Vec::new();
    // The pillar, behind the rest, drawing in as it goes: a leaver's shoots up, an arrival's is there at once.
    let (light, up, strength) = if leaving {
        (part(age, ASCEND, ASCEND + 5.0) * (1.0 - part(age, VANISH + 6.0, 64.0)), ease_out(part(age, ASCEND, ASCEND + 12.0)), 0.55)
    } else {
        (part(age, 0.0, 3.0) * (1.0 - part(age, 10.0, 34.0)), 1.0, 0.45)
    };
    if light > 0.0 {
        let size = [PILLAR[0] * (0.35 + 0.65 * light), PILLAR[1] * up];
        faces.push(Face { picture: BEAM, at, corner: [-size[0] / 2.0, -size[1] * PILLAR_FOOT], size, angle: 0.0, colour: WHITE, alpha: strength * light });
    }
    // `count` things, each a golden angle on from the last and `gap` ticks later, living `lasts` ticks: `look` gives how
    // far out and up each is, half its side, its turn, its colour and alpha.
    let mut spray = |pictures: &[&'static str], count: usize, from: f32, gap: f32, lasts: f32, look: &dyn Fn(usize, f32, f32) -> Look| {
        for each in 0..count {
            let since = age - from - gap * each as f32;
            if (0.0..lasts).contains(&since) {
                let (sin, cos) = (each as f32 * 137.5).to_radians().sin_cos();
                let ([out, up], half, angle, colour, alpha) = look(each, since / lasts, sin);
                let picture = pictures[each % pictures.len()];
                let at = [at[0] + sin * out, at[1] + up, at[2] + cos * out];
                faces.push(Face { picture, at, corner: [-half; 2], size: [half * 2.0; 2], angle, colour, alpha });
            }
        }
    };
    if !leaving {
        spray(&[FLASH], 1, 0.0, 0.0, 14.0, &|_, life, _| ([0.0, 3.0], 40.0 + 40.0 * life, 0.0, WHITE, 0.7 * (1.0 - life)));
        spray(&[SPARKLE], 12, 4.0, 2.5, 34.0, &|each, life, _| {
            ([5.0 + (each % 3) as f32 * 1.5, 1.0 + 13.0 * life], 11.0 + (each % 3) as f32 * 4.0, 0.0, if each % 2 == 0 { GOLD } else { ICE }, swell(life))
        });
        // The shards fly in, pointing the way they came from, and are gone in the middle.
        spray(&SHARDS, 8, 0.0, 0.0, 22.0, &|each, life, sin| {
            let near = life * life;
            let high = 6.0 + (each % 4) as f32 * 3.5;
            (
                [1.0 + 10.0 * (1.0 - near), 2.0 + high * (1.0 - near)],
                15.0 + (each % 3) as f32 * 5.0,
                50.0 * sin,
                WHITE,
                part(life, 0.0, 0.25) * (1.0 - part(life, 0.8, 1.0)),
            )
        });
        spray(&FEATHERS, 5, 6.0, 3.0, 46.0, &|each, life, _| {
            let sway = (life * 6.0 + each as f32).sin();
            ([7.5 + sway, 1.0 + (15.0 + each as f32 * 1.5) * (1.0 - life)], 18.0, 60.0 * each as f32 + 35.0 * sway, WHITE, swell(life).sqrt())
        });
        return faces;
    }
    // Cast: golden sparks off the circle.
    spray(&[SPARKLE], 12, 2.0, 2.0, 26.0, &|each, life, _| {
        ([8.0 - 2.0 * life, 0.5 + 12.0 * life], 11.0 + (each % 3) as f32 * 4.0, 0.0, if each % 4 == 3 { ICE } else { GOLD }, swell(life))
    });
    // Ascend: a teleport's winged sword over the head, and feathers swaying up round it.
    spray(&[EMBLEM], usize::from(effect == LEAVING), ASCEND + 2.0, 0.0, 34.0, &|_, life, _| {
        ([0.0, 17.0 + 6.0 * ease_out(life)], 48.0 + 6.0 * life, 0.0, WHITE, part(life, 0.0, 0.2) * (1.0 - part(life, 0.7, 1.0)))
    });
    spray(&FEATHERS, 6, ASCEND, 3.0, 40.0, &|each, life, _| {
        let sway = (life * 7.0 + each as f32).sin();
        ([9.5 + sway, 2.0 + (14.0 + each as f32 * 1.5) * life], 20.0, 60.0 * each as f32 + 35.0 * sway, WHITE, swell(life).sqrt())
    });
    // Vanish: the burst, and shards of ice thrown up and out of it, pointing the way they fly.
    spray(&[FLASH], 1, VANISH - 2.0, 0.0, 20.0, &|_, life, _| ([0.0, 4.0], 60.0 + 45.0 * ease_out(life), 0.0, WHITE, 1.0 - life));
    spray(&SHARDS, 12, VANISH, 0.0, 26.0, &|each, life, sin| {
        let fly = ease_out(life);
        let high = 7.0 + (each % 4) as f32 * 4.0;
        ([1.0 + 9.0 * fly, 2.0 + high * fly], 15.0 + (each % 3) as f32 * 6.0, 50.0 * sin, WHITE, 1.0 - part(life, 0.5, 1.0))
    });
    faces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_leaver_has_its_parts_in_order() {
        let shown = |age: f32, picture: &str| {
            faces(LEAVING, age, [0.0; 3]).iter().any(|face| face.picture == picture)
                || meshes(LEAVING, age, [0.0; 3]).iter().any(|(name, _)| *name == picture)
                || circle_meshes(LEAVING, age, [0.0; 3], |_, _| 0.0).iter().any(|(name, _)| *name == picture)
        };
        // Cast: the circle alone. Ascend: the pillar, the sword and the feathers. Vanish: the shards.
        assert_eq!([RUNE, BEAM, EMBLEM, FEATHERS[0], SHARDS[0]].map(|picture| shown(10.0, picture)), [true, false, false, false, false]);
        assert_eq!([RUNE, BEAM, EMBLEM, FEATHERS[0], SHARDS[0]].map(|picture| shown(30.0, picture)), [true, true, true, true, false]);
        assert!(shown(VANISH + 4.0, SHARDS[1]) && shown(VANISH, FLASH));
        assert!(spiral(ASCEND).is_none() && spiral(30.0).is_some() && spiral(60.0).is_none());
    }

    #[test]
    fn a_warp_is_over_in_time() {
        for (effect, ticks) in [(LEAVING, 90.0), (LOGOUT, 90.0), (ARRIVING, 100.0)] {
            assert!(!circle_meshes(effect, 30.0, [0.0; 3], |_, _| 0.0).is_empty() && !faces(effect, 12.0, [0.0; 3]).is_empty());
            assert!(
                circle_meshes(effect, ticks, [0.0; 3], |_, _| 0.0).is_empty()
                    && meshes(effect, ticks, [0.0; 3]).is_empty()
                    && faces(effect, ticks, [0.0; 3]).is_empty()
            );
        }
        assert!(!is_warp(312));
    }

    #[test]
    fn a_logout_has_no_sword() {
        let pictures = |effect: u32| faces(effect, 30.0, [0.0; 3]).iter().map(|face| face.picture).collect::<Vec<_>>();
        let without: Vec<_> = pictures(LEAVING).into_iter().filter(|picture| *picture != EMBLEM).collect();
        assert!(pictures(LEAVING).contains(&EMBLEM));
        assert_eq!(pictures(LOGOUT), without);
    }

    #[test]
    fn the_ribbon_keeps_its_runes_in_place() {
        let strip = ribbon(30.0, [0.0; 3]);
        assert!(strip.iter().all(|vertex| (-0.0001..=1.0001).contains(&vertex.uv[0])), "a length at a time, never past its end");
        // A tick later the same height still has the same place on the picture.
        let low = |age: f32| ribbon(age, [0.0; 3])[0];
        assert_eq!((low(26.0).position, low(26.0).uv), (low(27.0).position, low(27.0).uv));
    }

    #[test]
    fn the_circle_lies_on_the_slope() {
        let (_, sheet) = circle_meshes(ARRIVING, 20.0, [5.0, 0.0, 5.0], |x, _| x * 0.5).remove(0);
        assert_eq!(sheet.len(), CIRCLE_TILES * CIRCLE_TILES * 6);
        assert!(sheet.iter().all(|vertex| (vertex.position[1] - vertex.position[0] * 0.5 - RISE).abs() < 1e-4));
    }
}
