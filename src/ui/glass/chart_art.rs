//! The World Atlas's sea chart: a world's picture laid on one night sea. A page of four islands has each in a corner of
//! it, their frames gone and their waters the sea's; land that runs to the edge of its picture gets a coast there. A
//! whole world lies in the middle. Midgard's is made ready for the night the UI's shader gives it (`Texture::graded`).

use super::RgbaImage;
use super::atlas_art::spans;
use image::Rgba;
use image::imageops::{FilterType, crop_imm, resize};

/// The chart's size in pixels; the atlas shows it in this shape.
pub const CHART: [u32; 2] = [1600, 1000];
/// How wide an island's picture is on it, and how much of the picture it takes: the data writes the island's name in
/// the lowest part.
const ISLAND: u32 = 745;
const NAMED_FROM: f32 = 0.89;
/// One cell of the coarse grid the sea is followed on.
const CELL: u32 = 6;

pub struct Chart {
    pub image: RgbaImage,
    /// Its pieces: what each shows of the picture (left, top, right, bottom), and where, as shares of the chart.
    pub pieces: Vec<([f32; 4], [f32; 4])>,
}

type Color = [f32; 3];

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn mix(a: Color, b: Color, part: f32) -> Color {
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * part)
}

/// Soft noise around 0, in four sizes.
fn noise(x: f32, y: f32) -> f32 {
    let dot = |x: i32, y: i32| {
        let mut n = (x as u32).wrapping_mul(374_761_393).wrapping_add((y as u32).wrapping_mul(668_265_263));
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
    };
    let one = |x: f32, y: f32| {
        let (cx, cy) = (x.floor(), y.floor());
        let ease = |part: f32| part * part * (3.0 - 2.0 * part);
        let (px, py) = (ease(x - cx), ease(y - cy));
        let (cx, cy) = (cx as i32, cy as i32);
        let row = |y: i32| dot(cx, y) + (dot(cx + 1, y) - dot(cx, y)) * px;
        row(cy) + (row(cy + 1) - row(cy)) * py
    };
    let sizes = [(130.0, 1.0), (58.0, 0.6), (26.0, 0.35), (11.0, 0.2)];
    sizes.iter().enumerate().map(|(n, &(size, amount))| (one(x / size + n as f32 * 17.3, y / size + n as f32 * 9.1) - 0.5) * amount).sum()
}

/// How much a pixel looks like water by its colour: blue, or a teal that isn't a wood's.
fn water([r, g, b]: Color) -> f32 {
    smooth(4.0, 42.0, b - r) * smooth(0.74, 0.9, b / (g + 1.0))
}

fn light([r, g, b]: Color) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

/// The open sea's share of a graded picture's tone (`tones`): above it lies the light along a coast.
const OPEN: f32 = 0.8;

/// Takes the name written on Midgard's picture out of it: the ground below it, mirrored.
// ponytail: where the name is was measured on `worldmap.jpg`, the only picture this is for.
fn erase_name(picture: &mut RgbaImage) {
    const RIGHT: u32 = 425;
    const BOTTOM: u32 = 62;
    const SOFT: u32 = 30;
    if picture.width() < RIGHT + SOFT || picture.height() < 2 * BOTTOM {
        return;
    }
    for y in 0..BOTTOM {
        for x in 0..RIGHT + SOFT {
            let ground = *picture.get_pixel(x, 2 * BOTTOM - y);
            let part = (1.0 - smooth(RIGHT as f32, (RIGHT + SOFT) as f32, x as f32)) * smooth(0.0, 8.0, (BOTTOM - y) as f32);
            let out = mix(color(picture.get_pixel(x, y)), color(&ground), part);
            picture.put_pixel(x, y, Rgba([out[0] as u8, out[1] as u8, out[2] as u8, 0xFF]));
        }
    }
}

/// What each pixel of a graded picture is, for the shader: land 0, open sea `OPEN`, up to 1 along a coast.
fn tones(picture: &RgbaImage) -> Vec<f32> {
    const CELL: u32 = 4;
    let (w, h) = picture.dimensions();
    let coarse = resize(picture, (w / CELL).max(1), (h / CELL).max(1), FilterType::Triangle);
    let (cw, ch) = (coarse.width() as usize, coarse.height() as usize);
    let mut wet: Vec<bool> = coarse.pixels().map(color).map(|[r, g, b]| b / (g + 1.0) > 0.62 && r / (g + 1.0) < 0.96 && g > 30.0).collect();
    // A few cells of water are a roof or a shade; a few of land, a line on the sea.
    for (kind, least) in [(true, 90), (false, 14)] {
        let mut seen = vec![false; wet.len()];
        for from in 0..wet.len() {
            if seen[from] || wet[from] != kind {
                continue;
            }
            seen[from] = true;
            let mut all = vec![from];
            let mut next = 0;
            while let Some(&n) = all.get(next) {
                next += 1;
                let (x, y) = (n % cw, n / cw);
                let sides = [(x > 0).then(|| n - 1), (x + 1 < cw).then_some(n + 1), (y > 0).then(|| n - cw), (y + 1 < ch).then_some(n + cw)];
                for at in sides.into_iter().flatten() {
                    if !seen[at] && wet[at] == kind {
                        seen[at] = true;
                        all.push(at);
                    }
                }
            }
            if all.len() < least {
                all.into_iter().for_each(|n| wet[n] = !kind);
            }
        }
    }
    let blurred = |cells: &[f32], far: usize| -> Vec<f32> {
        (0..cells.len())
            .map(|n| {
                let (x, y) = (n % cw, n / cw);
                let near = (y.saturating_sub(far)..(y + far + 1).min(ch)).flat_map(|y| (x.saturating_sub(far)..(x + far + 1).min(cw)).map(move |x| y * cw + x));
                let (sum, count) = near.fold((0.0, 0.0), |(sum, count), at| (sum + cells[at], count + 1.0));
                sum / count
            })
            .collect()
    };
    let sea: Vec<f32> = wet.into_iter().map(|wet| f32::from(u8::from(wet))).collect();
    let (soft, wide) = (blurred(&sea, 1), blurred(&sea, 2));
    let at = |cells: &[f32], x: u32, y: u32| {
        let place = |pixel: u32, count: usize| ((pixel as f32 + 0.5) / CELL as f32 - 0.5).clamp(0.0, (count - 1) as f32);
        let (cx, cy) = (place(x, cw), place(y, ch));
        let is = |x: usize, y: usize| cells[y.min(ch - 1) * cw + x.min(cw - 1)];
        let row = |y: usize| is(cx as usize, y) * (1.0 - cx.fract()) + is(cx as usize + 1, y) * cx.fract();
        row(cy as usize) * (1.0 - cy.fract()) + row(cy as usize + 1) * cy.fract()
    };
    let points = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
    points.map(|(x, y)| smooth(0.4, 0.62, at(&soft, x, y)) * (OPEN + (1.0 - OPEN) * smooth(0.0, 0.5, 1.0 - at(&wide, x, y)))).collect()
}

fn color(pixel: &Rgba<u8>) -> Color {
    [pixel.0[0], pixel.0[1], pixel.0[2]].map(f32::from)
}

/// The coarse cells that are sea: from the ones of its colour over even ground, whatever tone the water takes on there.
fn sea(cells: &[Color], wide: usize) -> Vec<bool> {
    let high = cells.len() / wide.max(1);
    let lights: Vec<f32> = cells.iter().map(|&cell| light(cell)).collect();
    let rough: Vec<f32> = (0..cells.len())
        .map(|n| {
            let (x, y) = (n % wide, n / wide);
            let near = (y.saturating_sub(1)..(y + 2).min(high)).flat_map(|y| (x.saturating_sub(1)..(x + 2).min(wide)).map(move |x| y * wide + x));
            let (low, top) = near.fold((f32::MAX, f32::MIN), |(low, top), at| (low.min(lights[at]), top.max(lights[at])));
            top - low
        })
        .collect();
    // Over any colour where the ground is very even; over rougher water only where it can't be grass or shade.
    let grown = |most: f32, step: f32, open: &dyn Fn(usize) -> bool| {
        let even = |n: usize| rough[n] < most && open(n);
        let mut found: Vec<bool> = (0..cells.len()).map(|n| water(cells[n]) > 0.7 && even(n)).collect();
        let mut next: Vec<usize> = (0..cells.len()).filter(|&n| found[n]).collect();
        while let Some(n) = next.pop() {
            let (x, y) = (n % wide, n / wide);
            let sides = [(x > 0).then(|| n - 1), (x + 1 < wide).then_some(n + 1), (y > 0).then(|| n - wide), (y + 1 < high).then_some(n + wide)];
            for at in sides.into_iter().flatten() {
                if !found[at] && even(at) && cells[at].iter().zip(cells[n]).map(|(a, b)| (a - b).abs()).sum::<f32>() < step {
                    found[at] = true;
                    next.push(at);
                }
            }
        }
        found
    };
    let calm = grown(14.0, 16.0, &|_| true);
    let murky = grown(34.0, 34.0, &|n| lights[n] > 48.0 && cells[n][1] - cells[n][0].max(cells[n][2]) < 14.0);
    calm.into_iter().zip(murky).map(|(calm, murky)| calm || murky).collect()
}

/// One picture on the chart.
struct Piece {
    /// Its corner on the chart.
    at: [u32; 2],
    /// Its sides that lie in the sea: left, top, right, bottom.
    open: [bool; 4],
    /// An island: its water takes the sea's colour, and its land ends in a coast. A whole world's edge only fades.
    isle: bool,
}

/// How far each pixel of a picture's open sides lets it through is given to `seen`, with its place on the chart.
fn lay(chart: &mut [Color], waves: &[f32], picture: &RgbaImage, piece: &Piece, mut seen: impl FnMut(usize, u32, u32, f32)) {
    let (w, h) = picture.dimensions();
    let coarse = resize(picture, (w / CELL).max(1), (h / CELL).max(1), FilterType::Triangle);
    let (cw, ch) = coarse.dimensions();
    let found = if piece.isle { sea(&coarse.pixels().map(color).collect::<Vec<_>>(), cw as usize) } else { vec![false; (cw * ch) as usize] };
    let found_at = |x: u32, y: u32| {
        let at = |pixel: u32, cells: u32| ((pixel as f32 + 0.5) / CELL as f32 - 0.5).clamp(0.0, (cells - 1) as f32);
        let (cx, cy) = (at(x, cw), at(y, ch));
        let is = |x: f32, y: f32| f32::from(found[(y.min((ch - 1) as f32) as u32 * cw + x.min((cw - 1) as f32) as u32) as usize]);
        let (px, py) = (cx.fract(), cy.fract());
        let row = |y: f32| is(cx.floor(), y) * (1.0 - px) + is(cx.floor() + 1.0, y) * px;
        row(cy.floor()) * (1.0 - py) + row(cy.floor() + 1.0) * py
    };
    let [left, top, right, bottom] = piece.open;
    let side = |open: bool, far: f32| if open { far } else { f32::MAX };
    for (x, y, pixel) in picture.enumerate_pixels() {
        let n = ((piece.at[1] + y) * CHART[0] + piece.at[0] + x) as usize;
        let across = side(left, x as f32 + 0.5).min(side(right, (w - x) as f32 - 0.5));
        let down = side(top, y as f32 + 0.5).min(side(bottom, (h - y) as f32 - 0.5));
        // How far into the picture it is, round at the corners.
        let (cx, cy) = ((150.0 - across).max(0.0), (150.0 - down).max(0.0));
        let edge = if cx > 0.0 && cy > 0.0 { 150.0 - cx.hypot(cy) } else { across.min(down) };
        let wave = waves[n];
        let deep = edge + wave * 70.0;
        let own = color(pixel);
        let wet = if piece.isle { water(own).max(smooth(0.02, 0.45, found_at(x, y))) } else { 1.0 };
        let level = light(own);
        let shown = mix(own.map(|side| side * 0.93), [level * 0.30 + 4.0, level * 0.62 + 10.0, level * 0.78 + 26.0], if piece.isle { wet * 0.8 } else { 0.0 });
        let dry = 1.0 - wet;
        // Water fades into the sea; land ends in a coast, a line and foam before it.
        let through = smooth(20.0, 190.0, deep) * smooth(0.0, 14.0, edge) * wet + ((deep - 52.0) / 2.0).clamp(0.0, 1.0) * dry;
        seen(n, x, y, through);
        let foam = if deep < 54.0 { 0.55 * smooth(40.0, 53.0, deep) + 0.5 * (1.0 - (deep - 38.0 - 6.0 * wave).abs() / 1.6).clamp(0.0, 1.0) } else { 0.0 };
        let line = (1.0 - (deep - 54.0).abs() / 2.6).clamp(0.0, 1.0);
        let mut out = mix(chart[n], [190.0, 226.0, 232.0], foam * dry);
        out = mix(out, shown, through);
        chart[n] = mix(out, [52.0, 34.0, 22.0], line * dry * 0.85);
    }
}

/// Every point of the chart by `at`, worked out on several threads.
fn points<T: Send + Copy + Default>(at: impl Fn(f32, f32) -> T + Sync) -> Vec<T> {
    let wide = CHART[0] as usize;
    let mut all = vec![T::default(); wide * CHART[1] as usize];
    let rows = CHART[1] as usize / 8;
    std::thread::scope(|scope| {
        for (n, part) in all.chunks_mut(rows * wide).enumerate() {
            let at = &at;
            scope.spawn(move || {
                for (m, point) in part.iter_mut().enumerate() {
                    *point = at((m % wide) as f32 + 0.5, (n * rows + m / wide) as f32 + 0.5);
                }
            });
        }
    });
    all
}

/// The open sea, its rhumb lines from the middle.
fn open_sea() -> Vec<Color> {
    const LINES: f32 = 32.0;
    let [w, h] = CHART.map(|side| side as f32);
    points(|x, y| {
        let (dx, dy) = (x - w / 2.0, y - h / 2.0);
        let far = (dx / w).hypot(dy / h);
        let sea = mix([20.0, 60.0, 92.0], [9.0, 30.0, 54.0], (far * 1.5).min(1.0)).map(|side| side * (1.0 + 0.1 * noise(x * 0.8, y * 2.2)));
        let (step, r) = (std::f32::consts::TAU / LINES, dx.hypot(dy));
        let off = ((dy.atan2(dx) / step + 0.5).rem_euclid(1.0) - 0.5).abs() * step * r;
        mix(sea, [200.0, 214.0, 220.0], (1.1 - off).clamp(0.0, 1.0) * 0.16 * smooth(60.0, 120.0, r))
    })
}

/// A world's picture as a chart. `graded`: Midgard's, its name taken out, and its alpha (half to whole) telling the
/// shader's grade land from sea.
pub fn chart(picture: &RgbaImage, graded: bool) -> Chart {
    let mut named = graded.then(|| picture.clone());
    if let Some(picture) = &mut named {
        erase_name(picture);
    }
    let picture = named.as_ref().unwrap_or(picture);
    let mut tone = vec![OPEN; if graded { (CHART[0] * CHART[1]) as usize } else { 0 }];
    let [across, down] = spans(picture);
    let [w, h] = CHART;
    let mut all = open_sea();
    let waves = points(noise);
    let mut pieces = Vec::new();
    let share = |[left, top, right, bottom]: [u32; 4]| [left as f32 / w as f32, top as f32 / h as f32, right as f32 / w as f32, bottom as f32 / h as f32];
    if across.len() == 2 && down.len() == 2 {
        for (row, &[top, bottom]) in down.iter().enumerate() {
            for (column, &[left, right]) in across.iter().enumerate() {
                // Within the frame's own soft edge.
                let from = [left + 2, top + 2, right - 2, top + ((bottom - top) as f32 * NAMED_FROM) as u32];
                let size = [from[2] - from[0], from[3] - from[1]];
                let high = (ISLAND * size[1] / size[0]).min(h);
                let island = resize(&crop_imm(picture, from[0], from[1], size[0], size[1]).to_image(), ISLAND, high, FilterType::CatmullRom);
                let at = [if column == 0 { 0 } else { w - ISLAND }, if row == 0 { 0 } else { h - high }];
                lay(&mut all, &waves, &island, &Piece { at, open: [column == 1, row == 1, column == 0, row == 0], isle: true }, |_, _, _, _| {});
                pieces.push((from.map(|side| side as f32), share([at[0], at[1], at[0] + ISLAND, at[1] + high])));
            }
        }
    } else {
        let (pw, ph) = picture.dimensions();
        let wide = (h * pw / ph.max(1)).clamp(1, w);
        let whole = resize(picture, wide, h, FilterType::CatmullRom);
        let at = [(w - wide) / 2, 0];
        let own = if graded { tones(&whole) } else { Vec::new() };
        lay(&mut all, &waves, &whole, &Piece { at, open: [wide < w, false, wide < w, false], isle: false }, |n, x, y, through| {
            if graded {
                tone[n] += (own[(y * wide + x) as usize] - tone[n]) * through;
            }
        });
        pieces.push(([0.0, 0.0, pw as f32, ph as f32], share([at[0], 0, at[0] + wide, h])));
    }
    let image = RgbaImage::from_fn(w, h, |x, y| {
        let edge = (x.min(w - 1 - x)).min(y.min(h - 1 - y)) as f32;
        let dark = 1.0 - 0.5 * (1.0 - smooth(0.0, 90.0, edge)).powi(2);
        let [r, g, b] = all[(y * w + x) as usize].map(|side| (side * dark).clamp(0.0, 255.0) as u8);
        let alpha = tone.get((y * w + x) as usize).map_or(0xFF, |tone| (127.5 + 127.5 * tone).round() as u8);
        Rgba([r, g, b, alpha])
    });
    Chart { image, pieces }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_islands_take_the_corners_and_a_whole_world_the_middle() {
        let framed = |x: u32| x < 10 || (195..205).contains(&x) || x >= 390;
        let four = chart(&RgbaImage::from_fn(400, 400, |x, y| if framed(x) || framed(y) { Rgba([0, 33, 56, 255]) } else { Rgba([90, 160, 60, 255]) }), false);
        assert_eq!(four.image.dimensions(), (CHART[0], CHART[1]));
        let corners: Vec<_> = four.pieces.iter().map(|(_, to)| [to[0] == 0.0, to[1] == 0.0, to[2] == 1.0, to[3] == 1.0]).collect();
        assert_eq!(corners, [[true, true, false, false], [false, true, true, false], [true, false, false, true], [false, false, true, true]]);
        // Land in the corner, sea between the islands.
        let ([r, g, ..], [sr, _, sb, _]) = (four.image.get_pixel(200, 200).0, four.image.get_pixel(800, 300).0);
        assert!(g > r && g > 100 && sb > sr, "{r} {g}, {sr} {sb}");
        let whole = chart(&RgbaImage::from_fn(320, 256, |x, y| Rgba([90, (100 + (x + y) % 40) as u8, 60, 255])), false);
        assert_eq!(whole.pieces.len(), 1);
        assert!((whole.pieces[0].1[0] - 175.0 / 1600.0).abs() < 0.002);
    }

    #[test]
    fn a_graded_picture_says_what_is_land_and_loses_its_name() {
        // Land with dark letters at its top left, the sea right of 800.
        let land = |x: u32, y: u32| if x < 400 && (20..50).contains(&y) { [20, 20, 10] } else { [170, 140, 70] };
        let picture = RgbaImage::from_fn(1280, 1024, |x, y| {
            let [r, g, b] = if x < 800 { land(x, y) } else { [73, 96, 81] };
            Rgba([r, g, b, 255])
        });
        let chart = chart(&picture, true).image;
        let at = |x: u32, y: u32| chart.get_pixel(175 + x * 1000 / 1024, y * 1000 / 1024).0;
        assert!(at(300, 35)[0] > 120, "{:?}", at(300, 35));
        assert_eq!(at(600, 500)[3], 128);
        assert_eq!(at(1000, 500)[3], (127.5 + 127.5 * OPEN).round() as u8);
        // The coast is brighter than the open sea, somewhere along the way out from the land.
        let coast = (800..860).map(|x| at(x, 500)[3]).max().unwrap();
        assert!(coast > 240, "{coast}");
        // What isn't graded stays opaque.
        assert_eq!(super::chart(&picture, false).image.get_pixel(800, 500).0[3], 255);
    }

    #[test]
    fn the_sea_is_followed_past_its_own_colour_but_not_over_land() {
        // Blue, then a greyer and greyer water, then a coast's dark line and a plain.
        let row: Vec<Color> = (0..40)
            .map(|x| match x {
                0..10 => [40.0, 110.0, 130.0],
                10..28 => [40.0 + 4.0 * (x - 9) as f32, 110.0, 130.0 - 2.0 * (x - 9) as f32],
                28..30 => [20.0, 14.0, 10.0],
                _ => [200.0, 130.0, 60.0],
            })
            .collect();
        let cells: Vec<Color> = (0..6).flat_map(|_| row.clone()).collect();
        let found = sea(&cells, 40);
        assert!(found[2 * 40 + 24] && !found[2 * 40 + 35]);
    }
}
