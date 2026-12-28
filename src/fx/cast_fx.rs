//! Vigrid's own look of a cast, drawn from the Glass skin's pictures (`cast/` in its folder), all of them white and tinted by the
//! skill's element. Start: a rune circle opens under the caster and motes drift in. Charge: a second ring turns the other way
//! round the waist and light streams to the staff's tip. Lock: the last, fixed part of the cast, in pulsing gold. Release:
//! the circle runs out as a shockwave and the tip flares. A cast cut off crumbles in a muted red instead. An arc round the
//! circle fills clockwise with the cast (`cast_fs` in the world's shader cuts it). Without the pictures the usual auras show.
//!
//! The server sends a cast's whole time only, so where its fixed part starts comes from `cast_times.txt`; it sends no word
//! of a cast that ends well either: that is the skill's own packet, or the time running out.
// ponytail: all of the motion here is Vigrid's design, not the real client's.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use crate::prims::warp_rune::{ease_out, part, swell};
use crate::render::{Gpu, Texture};
use crate::world::{CELL, CastVertex, SPRITE_SCALE, Vector};

/// Skill id to its fixed cast time and whether hits leave its cast alone (rathena's skill_db.yml).
const TIMES: &str = include_str!("cast_times.txt");
/// The least and the most of a cast that shows as its lock: the packet has neither the level nor the caster's reductions,
/// so the table's time can come out longer than the cast.
const LOCK: [f32; 2] = [0.12, 0.45];
/// How much of the cast is through when the charge starts and when it is in full.
const CHARGE: [f32; 2] = [0.3, 0.42];
/// How long the circle takes to open, a release and an instant skill's flash to play and a cut-off cast to crumble, in seconds.
const OPEN: f32 = 0.28;
const RELEASE: f32 = 0.45;
const FLASH: f32 = 0.24;
const CRUMBLE: f32 = 0.15;

/// The skill's element (rathena's ELE_*: neutral, water, earth, fire, wind, poison, holy, dark, ghost, undead) to its colour.
// ponytail: the design has no colour for poison and undead: they take the dark's.
pub const TINTS: [[u8; 3]; 10] = [NEUTRAL, WATER, EARTH, FIRE, WIND, DARK, HOLY, DARK, DARK, DARK];
const NEUTRAL: [u8; 3] = [0xD8, 0xEC, 0xFF];
const WATER: [u8; 3] = [0x55, 0xCC, 0xFF];
const EARTH: [u8; 3] = [0xC8, 0x8A, 0x4B];
const FIRE: [u8; 3] = [0xFF, 0x5E, 0x3A];
const WIND: [u8; 3] = [0x52, 0xE5, 0xB7];
const HOLY: [u8; 3] = [0xFF, 0xE0, 0x66];
const DARK: [u8; 3] = [0xA8, 0x66, 0xFF];
/// The lock's colours, which it goes between, and a cut-off cast's.
pub const GOLD: [u8; 3] = [0xFF, 0xE0, 0x66];
pub const PALE_GOLD: [u8; 3] = [0xFF, 0xF6, 0xCC];
pub const CUT: [u8; 3] = [0x8E, 0x5A, 0x56];

pub fn tint(element: u32) -> [u8; 3] {
    TINTS.get(element as usize).copied().unwrap_or(NEUTRAL)
}

/// A screen colour as the additive pass takes it: light, not sRGB.
fn light(color: [u8; 3]) -> [f32; 3] {
    color.map(|part| {
        let part = f32::from(part) / 255.0;
        if part <= 0.040_45 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    })
}

fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share)
}

/// A skill's fixed cast time in ms, and whether hits leave its cast alone.
fn times(skill: u16) -> (u32, bool) {
    let row = |line: &str| {
        let mut words = line.split('\t');
        (words.next()?.parse() == Ok(skill)).then_some(())?;
        Some((words.next()?.parse().ok()?, words.next() == Some("1")))
    };
    TIMES.lines().filter(|line| !line.starts_with('#')).find_map(row).unwrap_or_default()
}

/// Where in a cast its lock starts, 0 to 1.
fn lock_from(fixed_ms: u32, cast_ms: u32) -> f32 {
    1.0 - (fixed_ms as f32 / cast_ms.max(1) as f32).clamp(LOCK[0], LOCK[1])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Start,
    Charge,
    Lock,
    Release,
    Cancel,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Start => "start",
            Phase::Charge => "charge",
            Phase::Lock => "lock",
            Phase::Release => "release",
            Phase::Cancel => "cancel",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cast {
    skill: u16,
    /// The skill's element, for its colour (`TINTS`).
    pub element: u32,
    start: Instant,
    /// None at all for a skill without a cast time, which only flashes.
    length: Duration,
    lock: f32,
    /// Hits leave the cast alone.
    pub steady: bool,
    /// How it ended (`Phase::Release` or `Cancel`) and when.
    end: Option<(Phase, Instant)>,
}

impl Cast {
    pub fn instant(&self) -> bool {
        self.length.is_zero()
    }

    /// How much of it is through, 0 to 1: where it stopped once cut off, all of it once released.
    pub fn done(&self, now: Instant) -> f32 {
        let at = match self.end {
            Some((Phase::Cancel, at)) => at,
            Some(_) => return 1.0,
            None => now,
        };
        (at.saturating_duration_since(self.start).as_secs_f32() / self.length.as_secs_f32().max(0.001)).min(1.0)
    }

    pub fn phase(&self, now: Instant) -> Phase {
        match (self.end, self.done(now)) {
            (Some((end, _)), _) => end,
            (None, done) if done >= self.lock => Phase::Lock,
            (None, done) if done >= CHARGE[0] => Phase::Charge,
            _ => Phase::Start,
        }
    }

    /// How far it has turned to the lock's gold, 0 to 1.
    pub fn gold(&self, now: Instant) -> f32 {
        part(self.done(now), self.lock - 0.03, self.lock + 0.02)
    }

    /// Seconds since it ended.
    fn since_end(&self, now: Instant) -> Option<f32> {
        self.end.map(|(_, at)| now.saturating_duration_since(at).as_secs_f32())
    }

    /// Whether it ended a moment ago: its bar stays that long.
    pub fn just_ended(&self, now: Instant) -> bool {
        self.since_end(now).is_some_and(|since| since < CRUMBLE)
    }

    fn over(&self, now: Instant) -> bool {
        let lasts = match self.end {
            Some((Phase::Cancel, _)) => CRUMBLE,
            _ if self.instant() => FLASH,
            _ => RELEASE,
        };
        self.since_end(now).is_some_and(|since| since >= lasts)
    }
}

/// The casts showing, by caster (None = the player).
#[derive(Default)]
pub struct Casts(HashMap<Option<u32>, Cast>);

impl Casts {
    /// A caster starts `skill`. One without a cast time only flashes, and not over a cast still going.
    pub fn start(&mut self, unit: Option<u32>, skill: u16, element: u32, cast_ms: u32, now: Instant) {
        if cast_ms == 0 && self.0.get(&unit).is_some_and(|cast| cast.end.is_none()) {
            return;
        }
        let (fixed, steady) = times(skill);
        let end = (cast_ms == 0).then_some((Phase::Release, now));
        let length = Duration::from_millis(u64::from(cast_ms));
        self.0.insert(unit, Cast { skill, element, start: now, length, lock: lock_from(fixed, cast_ms), steady, end });
    }

    /// `skill` came out: its cast is released. A hit of another skill (one still on the ground) leaves the cast going.
    pub fn release(&mut self, unit: Option<u32>, skill: u16, now: Instant) {
        if let Some(cast) = self.0.get_mut(&unit).filter(|cast| cast.end.is_none() && cast.skill == skill) {
            cast.end = Some((Phase::Release, now));
        }
    }

    pub fn cancel(&mut self, unit: Option<u32>, now: Instant) {
        if let Some(cast) = self.0.get_mut(&unit).filter(|cast| cast.end.is_none()) {
            cast.end = Some((Phase::Cancel, now));
        }
    }

    /// A cast whose time is up is released; what has played out, and the casts of units gone from sight, go.
    pub fn advance(&mut self, now: Instant, here: impl Fn(Option<u32>) -> bool) {
        for cast in self.0.values_mut().filter(|cast| cast.end.is_none()) {
            let up = cast.start + cast.length;
            if now >= up {
                cast.end = Some((Phase::Release, up));
            }
        }
        self.0.retain(|&unit, cast| !cast.over(now) && here(unit));
    }

    pub fn get(&self, unit: Option<u32>) -> Option<&Cast> {
        self.0.get(&unit)
    }

    /// Every cast, in the order of the casters' ids.
    pub fn all(&self) -> Vec<(Option<u32>, &Cast)> {
        let mut all: Vec<_> = self.0.iter().map(|(&unit, cast)| (unit, cast)).collect();
        all.sort_unstable_by_key(|(unit, _)| *unit);
        all
    }
}

/// How much of someone else's cast shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guard {
    pub alpha: f32,
    /// The ring round the waist, the streams and the motes, not just the circle on the ground.
    pub detail: bool,
}

pub const FULL: Guard = Guard { alpha: 1.0, detail: true };
/// This many casts, or units in sight, and it's a crowd.
const CROWD: [usize; 2] = [6, 25];
/// In a crowd: the cells from which casts start to fade, those by which they're faintest, and how faint; and the farthest
/// with their details.
const FADES: [f32; 2] = [4.0, 13.0];
const FAINTEST: f32 = 0.35;
const DETAIL_CELLS: f32 = 5.0;
/// Without a crowd the details show this far, and an instant skill's flash.
const CLEAR_CELLS: f32 = 12.0;

/// What shows of another caster's cast `cells` away, with `casts` going on and `units` in sight; none of an instant skill's
/// flash in a crowd or far off, since the server tells of every skill used.
pub fn guard(cells: f32, casts: usize, units: usize, instant: bool) -> Option<Guard> {
    let crowd = casts >= CROWD[0] || units >= CROWD[1];
    if instant && (crowd || cells > CLEAR_CELLS) {
        return None;
    }
    if !crowd {
        return Some(Guard { alpha: 1.0, detail: cells <= CLEAR_CELLS });
    }
    Some(Guard { alpha: 1.0 - (1.0 - FAINTEST) * part(cells, FADES[0], FADES[1]), detail: cells <= DETAIL_CELLS })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Picture {
    /// Not a picture: the soft dark disc under the circle, so that its light also shows on pale ground.
    Shade,
    Rune,
    Ring,
    /// The progress track: its marks in red, the arc that fills in green.
    Track,
    Shock,
    WispLeft,
    WispRight,
    Flare,
    Sparkle,
    Mote,
}

const PICTURES: [(Picture, &str); 10] = [
    (Picture::Shade, "cast/track.png"),
    (Picture::Rune, "cast/rune.png"),
    (Picture::Ring, "cast/ring.png"),
    (Picture::Track, "cast/track.png"),
    (Picture::Shock, "cast/shock.png"),
    (Picture::WispLeft, "cast/wisp1.png"),
    (Picture::WispRight, "cast/wisp2.png"),
    (Picture::Flare, "cast/flare.png"),
    (Picture::Sparkle, "cast/sparkle.png"),
    (Picture::Mote, "cast/mote.png"),
];

/// The skin's pictures, their pixels kept.
pub struct Art([Texture; PICTURES.len()]);

impl Art {
    /// None when one is missing.
    pub fn load(gpu: &Gpu) -> Option<Self> {
        let textures: Vec<Texture> = PICTURES.iter().filter_map(|(_, name)| crate::glass::pixel_picture(gpu, name)).collect();
        textures.try_into().ok().map(Self)
    }
}

/// Where a cast is drawn and how.
pub struct Place<'a> {
    pub feet: Vector,
    /// The camera's right and up.
    pub right: Vector,
    pub up: Vector,
    /// The staff is on the screen's right of the caster, else on its left.
    pub right_hand: bool,
    /// A player: anything else has no staff, and its size isn't known here, so it gets the circle and its motes alone.
    pub person: bool,
    pub guard: Guard,
    /// The settings' intensity, 0 to 1, and whether they ask for fewer flashes.
    pub intensity: f32,
    pub calm: bool,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

/// The progress track's middle line, in world units from the feet; the pictures' rims lie this far out in their squares.
const RADIUS: f32 = 1.9 * CELL;
const RIM: f32 = 0.93;
/// How dark the shade under the circle is.
const SHADE: f32 = 0.6;
/// How far over the ground the circles lie, and how far they're drawn toward the camera so that it doesn't cut them.
const LIFT: f32 = 0.05;
const GROUND_PULL: f32 = 0.0004;
const FACE_PULL: f32 = 0.01;
/// The squares along a side of a circle's sheet, and of one without its details.
const TILES: [usize; 2] = [6, 12];
/// How high the waist is and how far out its ring runs, in world units.
const WAIST: f32 = 8.4;
const WAIST_RADIUS: f32 = 7.8;
/// How deep the waist's ring is for its width: a full circle would lie over the rune on the ground.
const WAIST_DEPTH: f32 = 0.72;
/// The staff's tip, in sprite pixels from the feet.
// ponytail: one place for every job and weapon; the sprites have no mark of where theirs ends.
const TIP: [f32; 2] = [21.0, -74.0];

/// The vertices being made, by picture.
#[derive(Default)]
pub struct Shapes(HashMap<Picture, Vec<CastVertex>>);

/// How a shape is coloured.
#[derive(Clone, Copy)]
struct Paint {
    tint: [f32; 3],
    alpha: f32,
    /// How white its brightest pixels are.
    hot: f32,
    /// How many of its pixels have crumbled away, 0 to 1.
    crumbled: f32,
    /// How much of the track's arc is filled; -1 for any other picture, -2 for the shade.
    arc: f32,
}

impl Shapes {
    /// The meshes to draw, in the pictures' order.
    pub fn meshes(mut self, art: &Art) -> Vec<(&Texture, Vec<CastVertex>)> {
        PICTURES.iter().zip(&art.0).filter_map(|((picture, _), texture)| Some((texture, self.0.remove(picture)?))).collect()
    }

    fn quad(&mut self, picture: Picture, corners: [Vector; 4], uvs: [[f32; 2]; 4], paint: Paint, pull: f32) {
        let [red, green, blue] = paint.tint;
        let look = [paint.arc, paint.hot, pull, paint.crumbled];
        let vertex = |n: usize| CastVertex { position: corners[n], uv: uvs[n], tint: [red, green, blue, paint.alpha], look };
        self.0.entry(picture).or_default().extend([0, 1, 2, 0, 2, 3].map(vertex));
    }

    /// A picture lying flat round the feet, its top up the screen and turned `turn` radians clockwise: over the ground's
    /// slopes, or level at `height` over the feet.
    fn flat(&mut self, picture: Picture, place: &Place, half: f32, turn: f32, height: Option<f32>, paint: Paint) {
        if paint.alpha <= 0.0 {
            return;
        }
        let tiles = if height.is_some() { 1 } else { TILES[usize::from(place.guard.detail)] };
        let length = f32::hypot(place.right[0], place.right[2]).max(0.001);
        let [across, along] = [place.right[0] / length, place.right[2] / length];
        let (sin, cos) = turn.sin_cos();
        let corner = |column: usize, row: usize| {
            let [u, v] = [column, row].map(|step| step as f32 / tiles as f32);
            let (x, y) = ((2.0 * u - 1.0) * half, (1.0 - 2.0 * v) * half);
            let (x, y) = (x * cos + y * sin, y * cos - x * sin);
            // Up the screen is a quarter turn left of the camera's right.
            let y = if height.is_some() { y * WAIST_DEPTH } else { y };
            let [x, z] = [place.feet[0] + x * across - y * along, place.feet[2] + x * along + y * across];
            ([x, height.map_or_else(|| (place.ground)(x, z) + LIFT, |height| place.feet[1] + height), z], [u, v])
        };
        for (column, row) in (0..tiles * tiles).map(|tile| (tile % tiles, tile / tiles)) {
            let four = [corner(column, row), corner(column + 1, row), corner(column + 1, row + 1), corner(column, row + 1)];
            self.quad(picture, four.map(|corner| corner.0), four.map(|corner| corner.1), paint, GROUND_PULL);
        }
    }

    /// A picture facing the camera, its middle at `at`, `size` sprite pixels, turned `turn` radians clockwise.
    fn face(&mut self, picture: Picture, place: &Place, at: Vector, size: f32, turn: f32, paint: Paint) {
        if paint.alpha <= 0.0 || size <= 0.0 {
            return;
        }
        let half = size * SPRITE_SCALE / 2.0;
        let (sin, cos) = turn.sin_cos();
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let corners = uvs.map(|[u, v]: [f32; 2]| {
            let (x, y) = ((2.0 * u - 1.0) * half, (1.0 - 2.0 * v) * half);
            let (x, y) = (x * cos + y * sin, y * cos - x * sin);
            std::array::from_fn(|axis| at[axis] + place.right[axis] * x + place.up[axis] * y)
        });
        self.quad(picture, corners, uvs, paint, FACE_PULL);
    }

    /// A line of light from one point to another, facing the camera, `wide` sprite pixels at each end.
    fn line(&mut self, place: &Place, ends: [Vector; 2], wide: [f32; 2], paint: Paint) {
        let run: Vector = std::array::from_fn(|axis| ends[1][axis] - ends[0][axis]);
        let on = |axes: Vector| -> f32 { (0..3).map(|axis| run[axis] * axes[axis]).sum() };
        let (x, y) = (on(place.right), on(place.up));
        let length = f32::hypot(x, y);
        if paint.alpha <= 0.0 || length < 1e-4 {
            return;
        }
        let edge = |end: usize, way: f32| -> Vector {
            let half = way * wide[end] * SPRITE_SCALE / 2.0 / length;
            std::array::from_fn(|axis| ends[end][axis] + (place.up[axis] * x - place.right[axis] * y) * half)
        };
        // The mote's middle pixel is solid.
        self.quad(Picture::Mote, [edge(0, 1.0), edge(1, 1.0), edge(1, -1.0), edge(0, -1.0)], [[0.5; 2]; 4], paint, FACE_PULL);
    }

    /// Adds a cast as it shows at `now`.
    pub fn add(&mut self, cast: &Cast, place: &Place, now: Instant) {
        let side = if place.right_hand { 1.0 } else { -1.0 };
        let tip = std::array::from_fn(|axis| place.feet[axis] + (place.right[axis] * TIP[0] * side - place.up[axis] * TIP[1]) * SPRITE_SCALE);
        let strength = place.guard.alpha * place.intensity;
        let element = light(tint(cast.element));
        let age = now.saturating_duration_since(cast.start).as_secs_f32();
        let since = cast.since_end(now).unwrap_or(0.0);
        match cast.phase(now) {
            Phase::Release if cast.instant() => self.flash(place, tip, since, element, strength),
            Phase::Release => self.release(place, tip, age, since, element, strength),
            Phase::Cancel => {
                let gone = part(since, 0.0, CRUMBLE);
                // A quick flash as it breaks, then its pixels fall away.
                let flash = if place.calm { 1.0 } else { 1.5 - 0.5 * part(gone, 0.0, 0.4) };
                let paint = Paint { tint: light(CUT), alpha: strength * flash * (1.0 - 0.5 * gone), hot: 0.0, crumbled: gone, arc: -1.0 };
                self.circle(place, age, 1.0, cast.done(now), paint);
            }
            _ => self.casting(cast, place, tip, age, now, element, strength),
        }
    }

    /// The rune circle and its track, `open` of its full size.
    fn circle(&mut self, place: &Place, age: f32, open: f32, done: f32, paint: Paint) {
        let half = RADIUS * open / RIM;
        self.flat(Picture::Shade, place, half * 1.12, 0.0, None, Paint { alpha: SHADE * paint.alpha.min(1.0) * (1.0 - paint.crumbled), arc: -2.0, ..paint });
        self.flat(Picture::Rune, place, half * 0.94, 0.45 * age, None, Paint { alpha: 0.8 * paint.alpha, ..paint });
        self.flat(Picture::Track, place, half * RIM / 0.8825, 0.0, None, Paint { arc: done, ..paint });
    }

    #[allow(clippy::too_many_arguments)]
    fn casting(&mut self, cast: &Cast, place: &Place, tip: Vector, age: f32, now: Instant, element: [f32; 3], strength: f32) {
        let (done, gold) = (cast.done(now), cast.gold(now));
        // The lock goes between gold and pale gold three times a second.
        let beat = if place.calm { 0.35 } else { 0.5 - 0.5 * (age * 3.0 * TAU).cos() };
        let tint = mix(element, mix(light(GOLD), light(PALE_GOLD), beat), gold);
        let paint = Paint { tint, alpha: strength, hot: 0.25 + 0.35 * gold * beat, crumbled: 0.0, arc: -1.0 };
        let open = ease_out(part(age, 0.0, OPEN));
        let shown = part(age, 0.0, 0.08);
        self.circle(place, age, 0.25 + 0.75 * open, done, Paint { alpha: strength * shown * (1.0 + 0.35 * gold * beat), ..paint });
        if !place.guard.detail {
            return;
        }
        // Motes drifting in over the circle, all through the cast; in the lock they rise off its rim instead.
        let on_ring = |angle: f32, radius: f32, height: f32| {
            let (sin, cos) = angle.sin_cos();
            [place.feet[0] + sin * radius, place.feet[1] + height, place.feet[2] + cos * radius]
        };
        for n in 0..10 {
            let (lap, life) = lap(age, n as f32 * 0.09, 0.9);
            let Some(life) = life else { continue };
            let angle = (n as f32 * 137.5 + lap * 47.0).to_radians();
            let size = 5.0 + 2.0 * (n % 3) as f32;
            let drift = on_ring(angle, RADIUS * (1.05 - 0.7 * life), 0.4 + 4.5 * life);
            self.face(Picture::Mote, place, drift, size, 0.0, Paint { alpha: 0.8 * strength * swell(life) * (1.0 - gold), ..paint });
            let spark = on_ring(angle, RADIUS, 0.2 + 5.0 * ease_out(life));
            self.face(Picture::Mote, place, spark, size, 0.0, Paint { alpha: strength * swell(life) * gold, ..paint });
        }
        // In the lock spikes of light stand up off the circle's rim, each to its own beat.
        if gold > 0.0 {
            for n in 0..28 {
                let angle = (n as f32 * 360.0 / 28.0 + 5.0 * (n % 3) as f32).to_radians();
                let own = if place.calm { 0.5 } else { 0.5 + 0.5 * (age * 9.0 + n as f32 * 2.4).sin() };
                let high = (1.0 + 2.6 * own) * if n % 4 == 0 { 1.5 } else { 1.0 };
                let spike = [on_ring(angle, RADIUS, 0.1), on_ring(angle, RADIUS * 1.03, high)];
                self.line(place, spike, [4.0, 0.3], Paint { alpha: strength * gold * (0.45 + 0.4 * own), ..paint });
            }
        }
        let charge = ease_out(part(done, CHARGE[0], CHARGE[1]));
        if charge <= 0.0 || !place.person {
            return;
        }
        let bob = 0.25 * (age * 2.2).sin();
        let waist = WAIST - 2.5 * (1.0 - charge) + bob;
        let ring = Paint { alpha: 0.85 * strength * charge, ..paint };
        self.flat(Picture::Ring, place, WAIST_RADIUS * (0.6 + 0.4 * charge) / RIM, -0.8 * age, Some(waist), ring);
        // Long curved streaks winding in to the tip, thick at the head and thinning out behind it.
        for n in 0..5 {
            let (lap, Some(life)) = lap(age, n as f32 * 0.23, 1.15) else { continue };
            let from = (n as f32 * 72.0 + lap * 29.0 + 100.0).to_radians();
            let way = if (n % 2 == 0) == place.right_hand { 1.0 } else { -1.0 };
            let far = 62.0 + 9.0 * (n % 3) as f32;
            // Where the streak runs, `along` its way: a spiral wider than it's high, in sprite pixels round the tip.
            let spot = |along: f32| -> Vector {
                let (sin, cos) = (from + way * 2.9 * along).sin_cos();
                // Flatter under the tip, to stay off the caster.
                let high = if sin < 0.0 { 0.3 } else { 0.62 };
                let radius = far * (1.0 - along).powf(1.15) * SPRITE_SCALE;
                std::array::from_fn(|axis| tip[axis] + (place.right[axis] * cos + place.up[axis] * sin * high) * radius)
            };
            let shown = charge * swell(life).powf(0.6) * (1.0 - 0.4 * gold);
            const PIECES: usize = 16;
            for piece in 0..PIECES {
                let [back, front] = [piece + 1, piece].map(|end| life - 0.4 * end as f32 / PIECES as f32);
                if back <= 0.0 {
                    break;
                }
                let thin = 1.0 - piece as f32 / PIECES as f32;
                let streak = Paint { alpha: strength * shown * thin, hot: 0.7 * thin, ..paint };
                self.line(place, [spot(back), spot(front)], [0.4 + 2.2 * (thin - 1.0 / PIECES as f32), 0.4 + 2.2 * thin], streak);
            }
            self.face(Picture::Mote, place, spot(life), 6.0, 0.0, Paint { alpha: strength * shown, ..paint });
            // Sparks left in its wake.
            let wake = spot((life - 0.3).max(0.0));
            self.face(Picture::Mote, place, wake, 4.0, 0.0, Paint { alpha: 0.7 * strength * shown, ..paint });
        }
        // The painted wisps wind in round the tip, one each way.
        for (picture, late, way) in [(Picture::WispLeft, 0.0, 1.0), (Picture::WispRight, 0.6, -1.0)] {
            let (_, Some(life)) = lap(age, late, 1.2) else { continue };
            let alpha = 0.7 * strength * charge * swell(life) * (1.0 - 0.6 * gold);
            // Up and out from the tip as it starts, clear of the caster's face.
            let out = 20.0 * (1.0 - ease_out(life)) * SPRITE_SCALE;
            let outward = if place.right_hand { out } else { -out };
            let at = std::array::from_fn(|axis| tip[axis] + place.right[axis] * outward + place.up[axis] * 0.8 * out);
            self.face(picture, place, at, 84.0 - 50.0 * ease_out(life), way * 3.0 * life, Paint { alpha, ..paint });
        }
        // The tip lights up, and in the lock a four-pointed sparkle beats on it.
        self.face(Picture::Sparkle, place, tip, 16.0 + 6.0 * charge, 0.0, Paint { alpha: 0.8 * strength * charge * (1.0 - gold), ..paint });
        let sparkle = Paint { alpha: strength * gold * (0.7 + 0.3 * beat), hot: 0.8, ..paint };
        self.face(Picture::Sparkle, place, tip, 34.0 + 12.0 * beat, 0.0, sparkle);
        self.face(Picture::Flare, place, tip, 52.0, 0.0, Paint { alpha: 0.65 * strength * gold, ..paint });
    }

    fn release(&mut self, place: &Place, tip: Vector, age: f32, since: f32, element: [f32; 3], strength: f32) {
        let white = [1.0; 3];
        let tint = mix(element, white, 0.25);
        let gone = part(since, 0.0, RELEASE);
        let soft = if place.calm { 0.45 } else { 1.0 };
        let paint = Paint { tint, alpha: strength, hot: 0.4 * soft, crumbled: 0.0, arc: -1.0 };
        // The circle snaps outward and is gone, the shockwave running on past it.
        let snap = part(since, 0.0, 0.16);
        self.circle(place, age, 1.0 + 0.3 * ease_out(snap), 1.0, Paint { alpha: strength * (1.0 - snap), ..paint });
        let wave = RADIUS * (0.7 + 1.0 * ease_out(gone)) / 0.8;
        self.flat(Picture::Shade, place, wave, 0.0, None, Paint { alpha: 0.6 * SHADE * strength * (1.0 - gone), arc: -2.0, ..paint });
        self.flat(Picture::Shock, place, wave, 0.0, None, Paint { alpha: 0.8 * soft * strength * (1.0 - gone).powf(1.4), ..paint });
        if !place.person {
            return;
        }
        let burst = part(since, 0.0, 0.3);
        let flare = Paint { alpha: soft * strength * (1.0 - burst), hot: soft, ..paint };
        self.face(Picture::Flare, place, tip, 56.0 + 44.0 * ease_out(burst), 0.0, flare);
        if place.guard.detail {
            for n in 0..6 {
                let (sin, cos) = (n as f32 * 60.0 + 20.0).to_radians().sin_cos();
                let far = (10.0 + 26.0 * ease_out(gone)) * SPRITE_SCALE;
                let at = std::array::from_fn(|axis| tip[axis] + (place.right[axis] * sin + place.up[axis] * cos) * far);
                self.face(Picture::Sparkle, place, at, 14.0 - 6.0 * gone, 0.0, Paint { alpha: strength * (1.0 - gone), ..paint });
            }
        }
    }

    /// A skill without a cast time: a small release.
    fn flash(&mut self, place: &Place, tip: Vector, since: f32, element: [f32; 3], strength: f32) {
        let gone = part(since, 0.0, FLASH);
        let soft = if place.calm { 0.4 } else { 0.75 };
        let paint = Paint { tint: mix(element, [1.0; 3], 0.2), alpha: soft * strength * (1.0 - gone), hot: 0.4 * soft, crumbled: 0.0, arc: -1.0 };
        self.face(Picture::Flare, place, tip, 34.0 + 18.0 * ease_out(gone), 0.0, paint);
        self.flat(Picture::Shock, place, RADIUS * (0.35 + 0.45 * ease_out(gone)) / 0.8, 0.0, None, Paint { alpha: 0.6 * paint.alpha, ..paint });
    }
}

/// How far through its life something is that comes back again and again, `lasts` seconds each time and the first `late`
/// seconds in: which time it is, and 0 to 1 (none before the first).
fn lap(age: f32, late: f32, lasts: f32) -> (f32, Option<f32>) {
    let laps = (age - late) / lasts;
    (laps.floor(), (laps >= 0.0).then_some(laps.fract()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORM_GUST: u16 = 89;

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    fn shapes(cast: &Cast, guard: Guard, now: Instant) -> HashMap<Picture, Vec<CastVertex>> {
        shapes_of(true, cast, guard, now)
    }

    fn shapes_of(person: bool, cast: &Cast, guard: Guard, now: Instant) -> HashMap<Picture, Vec<CastVertex>> {
        let place = Place {
            feet: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.8, 0.6],
            right_hand: true,
            person,
            guard,
            intensity: 1.0,
            calm: false,
            ground: &|_, _| 0.0,
        };
        let mut shapes = Shapes::default();
        shapes.add(cast, &place, now);
        shapes.0
    }

    #[test]
    fn reads_fixed_times_and_steady_casts() {
        assert_eq!(times(STORM_GUST), (1500, false));
        assert_eq!(times(1), (0, false), "not listed");
        assert!(TIMES.lines().any(|line| line.ends_with("\t1")), "some casts go on through hits");
        // Every row reads.
        for line in TIMES.lines().filter(|line| !line.starts_with('#')) {
            let words: Vec<u32> = line.split('\t').map(|word| word.parse().unwrap()).collect();
            assert!(words.len() == 3 && words[2] < 2, "{line}");
        }
        // The lock is the fixed part, within bounds: never all of a cast, never none of it.
        assert!((lock_from(1500, 6000) - 0.75).abs() < 1e-6);
        assert!((lock_from(1500, 1000) - (1.0 - LOCK[1])).abs() < 1e-6 && (lock_from(0, 6000) - (1.0 - LOCK[0])).abs() < 1e-6);
    }

    #[test]
    fn a_cast_goes_through_its_phases() {
        let (mut casts, start) = (Casts::default(), Instant::now());
        casts.start(None, STORM_GUST, 1, 6000, start);
        let at = |casts: &Casts, ms| casts.get(None).map(|cast| cast.phase(after(start, ms)));
        assert_eq!([100, 1500, 2000, 4400, 4600].map(|ms| at(&casts, ms).unwrap()), {
            use Phase::*;
            [Start, Start, Charge, Charge, Lock]
        });
        // Another skill's damage doesn't end it; its own does, once.
        casts.release(None, 21, after(start, 5000));
        assert_eq!(at(&casts, 5000), Some(Phase::Lock));
        casts.release(None, STORM_GUST, after(start, 5990));
        casts.cancel(None, after(start, 5995));
        assert_eq!(at(&casts, 6000), Some(Phase::Release));
        casts.advance(after(start, 6400), |_| true);
        assert!(casts.get(None).is_some());
        casts.advance(after(start, 6450), |_| true);
        assert!(casts.get(None).is_none());
    }

    #[test]
    fn a_cast_ends_by_its_time_or_cut_off_or_with_its_unit() {
        let (mut casts, start) = (Casts::default(), Instant::now());
        for unit in [1, 2, 3] {
            casts.start(Some(unit), STORM_GUST, 1, 1000, start);
        }
        casts.cancel(Some(2), after(start, 500));
        casts.advance(after(start, 600), |unit| unit != Some(3));
        assert_eq!(casts.all().iter().map(|(unit, _)| unit.unwrap()).collect::<Vec<_>>(), [1, 2]);
        // Cut off, it stops where it was and never releases.
        let cut = casts.get(Some(2)).unwrap();
        assert_eq!((cut.phase(after(start, 640)), cut.done(after(start, 640))), (Phase::Cancel, 0.5));
        casts.advance(after(start, 1010), |_| true);
        assert!(casts.get(Some(2)).is_none());
        assert_eq!(casts.get(Some(1)).unwrap().phase(after(start, 1010)), Phase::Release);
    }

    #[test]
    fn an_instant_skill_only_flashes() {
        let (mut casts, start) = (Casts::default(), Instant::now());
        casts.start(None, 5, 0, 0, start);
        let cast = *casts.get(None).unwrap();
        assert!(cast.instant() && cast.phase(start) == Phase::Release);
        let drawn = shapes(&cast, FULL, after(start, 50));
        assert!(drawn.contains_key(&Picture::Flare) && !drawn.contains_key(&Picture::Rune) && !drawn.contains_key(&Picture::Track));
        casts.advance(after(start, 240), |_| true);
        assert!(casts.get(None).is_none());
        // Not over a cast that's going.
        casts.start(None, STORM_GUST, 1, 1000, start);
        casts.start(None, 5, 0, 0, after(start, 100));
        assert!(!casts.get(None).unwrap().instant());
    }

    #[test]
    fn each_phase_has_its_shapes() {
        let (mut casts, start) = (Casts::default(), Instant::now());
        casts.start(None, STORM_GUST, 1, 6000, start);
        let cast = *casts.get(None).unwrap();
        let has = |drawn: &HashMap<_, _>, pictures: &[Picture]| pictures.iter().all(|picture| drawn.contains_key(picture));
        let opening = shapes(&cast, FULL, after(start, 1000));
        assert!(has(&opening, &[Picture::Rune, Picture::Track, Picture::Mote]) && !has(&opening, &[Picture::Ring]));
        let charging = shapes(&cast, FULL, after(start, 3900));
        assert!(has(&charging, &[Picture::Rune, Picture::Track, Picture::Ring, Picture::WispLeft]));
        // The arc carries how much is done, and nothing else has one.
        assert!(charging[&Picture::Track].iter().all(|vertex| (vertex.look[0] - 0.65).abs() < 1e-3));
        assert!(charging[&Picture::Rune].iter().all(|vertex| vertex.look[0] < 0.0));
        // Far off in a crowd: the circle alone, on fewer tiles.
        let far = shapes(&cast, Guard { alpha: 0.35, detail: false }, after(start, 3900));
        assert_eq!(far.len(), 3);
        assert!(far[&Picture::Track].len() < charging[&Picture::Track].len());
        // A monster's: nothing at a staff it hasn't got.
        let beast = shapes_of(false, &cast, FULL, after(start, 3900));
        assert!(has(&beast, &[Picture::Track, Picture::Mote]) && !has(&beast, &[Picture::Ring]) && !has(&beast, &[Picture::Sparkle]));
        // Cut off: the circle crumbling, without a shockwave.
        casts.cancel(None, after(start, 3900));
        let cut = shapes(casts.get(None).unwrap(), FULL, after(start, 4000));
        assert!(cut.len() == 3 && cut[&Picture::Rune].iter().all(|vertex| vertex.look[3] > 0.5));
    }

    #[test]
    fn the_circle_lies_on_the_ground_with_its_top_up_the_screen() {
        let (mut casts, start) = (Casts::default(), Instant::now());
        casts.start(None, STORM_GUST, 1, 6000, start);
        let drawn = shapes(casts.get(None).unwrap(), FULL, after(start, 1000));
        let track = &drawn[&Picture::Track];
        // The camera looks north (its right is east): the picture's top edge is the northern one, its left the western one.
        let top = track.iter().find(|vertex| vertex.uv == [0.0, 0.0]).unwrap();
        assert!(top.position[0] < 0.0 && top.position[2] > 0.0 && (top.position[1] - LIFT).abs() < 1e-6);
    }

    #[test]
    fn others_casts_give_way_in_a_crowd() {
        assert_eq!(guard(3.0, 1, 5, false), Some(FULL));
        assert_eq!(guard(3.0, 8, 5, false), Some(FULL), "close by they stay");
        let far = guard(13.0, 1, 40, false).unwrap();
        assert!((far.alpha - FAINTEST).abs() < 1e-6 && !far.detail);
        assert_eq!((guard(3.0, 1, 5, true), guard(3.0, 1, 40, true), guard(20.0, 1, 5, true)), (Some(FULL), None, None));
    }

    #[test]
    fn elements_have_the_designs_colours() {
        assert_eq!([0, 1, 2, 3, 4, 6, 7, 8].map(tint), [NEUTRAL, WATER, EARTH, FIRE, WIND, HOLY, DARK, DARK]);
        assert_eq!(tint(99), NEUTRAL);
        assert_eq!(light([255, 0, 255]), [1.0, 0.0, 1.0]);
    }
}
