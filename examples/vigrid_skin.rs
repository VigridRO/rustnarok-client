//! Draws Vigrid's UI skin: the window chrome every stock window shares (title bars, the title bar's buttons, text
//! buttons, footers, scroll bars) in the Vigrid homepage's palette, at the stock pieces' sizes and in their roles.
//! Those pieces read nothing from the game's data: every pixel is drawn here.
//!
//! With `--from <DATA.INI>`, the rest of `basic_interface` (each window's own backgrounds, tabs and boxes) and the HUD's
//! `shortcut` and `minimap` pictures are recoloured from the player's data into the same palette (`recolour`): greys
//! onto a cool slate ramp, the game's blues onto navy or a light slate blue, a window's own title bar onto the navy
//! bar. Light stays light, so the game's dark text still reads.
//!
//! `cargo run --release --example vigrid_skin -- Skin/Vigrid [--from DATA.INI]` writes the skin folder (gitignored);
//! pick "Vigrid" under Game Settings' skins. `src/ui/window.rs` reads the matching text colours when the skin is "Vigrid".
//!
//! The look: navy chrome (title bars, frames, scroll thumbs) with a gold hairline along each title bar's top, around
//! light bodies so the game's dark text stays readable; gold marks what the pointer is on.

use std::path::Path;

use image::{Rgb, RgbImage, RgbaImage};

/// The Vigrid homepage's colours (vigrid-homepage/app/globals.css).
const INK: [u8; 3] = [0x05, 0x0B, 0x18];
const PANEL: [u8; 3] = [0x0D, 0x1A, 0x2F];
/// The title bar's lit top row, under the gold hairline: PANEL raised a step.
const PANEL_LIT: [u8; 3] = [0x1C, 0x2E, 0x4F];
/// A title button's disc under the pointer.
const PANEL_HOVER: [u8; 3] = [0x24, 0x39, 0x5F];
const GOLD: [u8; 3] = [0xD7, 0xA9, 0x57];
const GOLD_BRIGHT: [u8; 3] = [0xF7, 0xE3, 0xAE];
const GOLD_DEEP: [u8; 3] = [0x8A, 0x62, 0x22];
const MUTED: [u8; 3] = [0xA7, 0xB2, 0xC5];
const DIM: [u8; 3] = [0x7F, 0x8D, 0xA6];
const TEXT: [u8; 3] = [0xF3, 0xF5, 0xFA];
/// Light grounds: a footer a step under the body (TEXT), a scroll track, a quiet line on them.
const FOOTER: [u8; 3] = [0xE4, 0xE9, 0xF1];
const TRACK: [u8; 3] = [0xE1, 0xE6, 0xEE];
const RULE: [u8; 3] = [0xC6, 0xCF, 0xDD];
const DISABLED: [u8; 3] = [0xE6, 0xE9, 0xEF];
const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
/// The client's colour key: drawn as nothing.
const KEY: [u8; 3] = [0xFF, 0x00, 0xFF];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().filter(|arg| !arg.starts_with("--")).cloned().unwrap_or_else(|| "Skin/Vigrid".into());
    let from = args.iter().position(|arg| arg == "--from").and_then(|at| args.get(at + 1));
    let out = Path::new(&out);
    let basic = out.join("basic_interface");
    std::fs::create_dir_all(&basic).expect("skin folder");
    let save = |image: RgbImage, path: &Path| image.save(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));

    // Title bars: 17 high, a gold hairline on top, the lit row, navy, an ink line at the bottom; caps round the top.
    save(title_bar(12, true, false), &basic.join("titlebar_left.bmp"));
    save(title_bar(12, false, false), &basic.join("titlebar_mid.bmp"));
    save(title_bar(12, false, true), &basic.join("titlebar_right.bmp"));
    save(title_bar(280, true, true), &basic.join("titlebar_fix.bmp"));

    // The title bar's buttons, 11 by 11 on the bar: a muted glyph, gold on a lit disc under the pointer.
    for (name, glyph) in [("base", Glyph::Square), ("mini", Glyph::Bar), ("close", Glyph::Cross)] {
        save(title_button(glyph, false), &basic.join(format!("sys_{name}_off.bmp")));
        save(title_button(glyph, true), &basic.join(format!("sys_{name}_on.bmp")));
    }

    // Text buttons in three 6 by 20 pieces: white with a navy outline; light gold under the pointer, gold held down,
    // grey switched off. Their labels stay the game's dark text.
    for (look, fill, edge, shade) in
        [("out", WHITE, PANEL, Some(RULE)), ("over", GOLD_BRIGHT, GOLD_DEEP, Some(GOLD)), ("press", GOLD, GOLD_DEEP, None), ("disable", DISABLED, DIM, None)]
    {
        for (part, piece) in [("left", Piece::Left), ("mid", Piece::Middle), ("right", Piece::Right)] {
            save(text_button(piece, fill, edge, shade), &basic.join(format!("btn_{look}_{part}.bmp")));
        }
    }

    // Footers, 21 and 29 high: a light strip under a rule, the navy frame down its sides and along the bottom with
    // rounded bottom corners, closing the body's frame.
    for (set, height) in [("", 21), ("2", 29)] {
        for (part, piece) in [("left", Piece::Left), ("mid", Piece::Middle), ("right", Piece::Right)] {
            save(footer(piece, height), &basic.join(format!("btnbar_{part}{set}.bmp")));
        }
    }

    // Scroll bars, 13 wide: a light track between rules, navy arrows with a light chevron, a navy thumb.
    save(scroll_arrow(true), &out.join("scroll0up.bmp"));
    save(scroll_arrow(false), &out.join("scroll0down.bmp"));
    save(scroll_track(), &out.join("scroll0mid.bmp"));
    save(thumb_cap(true), &out.join("scroll0bar_up.bmp"));
    save(fill(13, 4, KEY, |image| rect(image, 2, 0, 9, 4, PANEL)), &out.join("scroll0bar_mid.bmp"));
    save(thumb_cap(false), &out.join("scroll0bar_down.bmp"));
    // The hotkey bar's switch, hotbar 1 and 2 (10 by 26, in the interface folder itself).
    save(bar_switch(DIGIT_1), &out.join("shortcut_1_bts.bmp"));
    save(bar_switch(DIGIT_2), &out.join("shortcut_2_bts.bmp"));
    if let Some(ini) = from {
        // The windows' own pictures, then the HUD's: the hotkey bar's frame and buttons, the minimap's buttons.
        for folder in RECOLOURED {
            let recoloured = recolour_interface(Path::new(ini), folder, &out.join(folder));
            println!("{recoloured} of the data's {folder} pictures recoloured");
        }
        // The Quick bar's Stop and Config icons: their red and bright blue into gold (ice means Auto running).
        let quick = gild_quick_icons(Path::new(ini), &out.join("vigrid"));
        println!("{quick} of the Quick bar's icons gilded");
    }
    println!("Vigrid skin written to {}", out.display());
}

/// The interface folders recoloured from the data with `--from`.
const RECOLOURED: [&str; 3] = ["basic_interface", "shortcut", "minimap"];

/// Recolours every picture in the data's interface folder `source` that the skin doesn't draw itself, into `folder`.
fn recolour_interface(ini: &Path, source: &str, folder: &Path) -> usize {
    let mut grf = rustnarok_client::grf::Grf::open_data_ini(ini, None).unwrap_or_else(|error| panic!("{}: {error}", ini.display()));
    grf.add_overlay(ini.parent().expect("the data folder"));
    std::fs::create_dir_all(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    let prefix = format!("data\\texture\\유저인터페이스\\{source}\\");
    let paths: Vec<String> = grf.paths().filter(|path| path.starts_with(&prefix) && path.ends_with(".bmp")).map(str::to_owned).collect();
    let mut done = 0;
    for path in paths {
        let name = &path[prefix.len()..];
        // Only the folder's own pictures (not its subfolders'), and never over a piece drawn above.
        if name.contains('\\') || folder.join(name).exists() {
            continue;
        }
        let Ok(image) = grf.read(&path).map_err(|error| error.to_string()).and_then(|bytes| image::load_from_memory(&bytes).map_err(|error| error.to_string()))
        else {
            continue;
        };
        if recolour(&image.to_rgba8()).save(folder.join(name)).is_ok() {
            done += 1;
        }
    }
    done
}

/// A hue range, in degrees.
type Hues = (f32, f32);

/// The Quick bar icons that turn gold, each with the hues that do and the least saturation that does. Stop's swords
/// carry a faint red, so its bar is low: they turn a pale gold with the frame. Config keeps its steel-blue swords and
/// loses only the ring's strong blue.
const GILDED: [(&str, [Hues; 2], f32); 2] = [("quick_red", [(0.0, 25.0), (330.0, 360.0)], 0.06), ("quick_config", [(185.0, 235.0); 2], 0.55)];

/// Writes the gilded Quick bar icons from the data (`vigrid_ui.grf`) into `folder`.
fn gild_quick_icons(ini: &Path, folder: &Path) -> usize {
    let mut grf = rustnarok_client::grf::Grf::open_data_ini(ini, None).unwrap_or_else(|error| panic!("{}: {error}", ini.display()));
    grf.add_overlay(ini.parent().expect("the data folder"));
    std::fs::create_dir_all(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    let mut done = 0;
    for (name, hues, least) in GILDED {
        let path = format!("data\\texture\\유저인터페이스\\vigrid\\{name}.png");
        let Ok(image) = grf.read(&path).map_err(|error| error.to_string()).and_then(|bytes| image::load_from_memory(&bytes).map_err(|error| error.to_string()))
        else {
            continue;
        };
        let mut image = image.to_rgba8();
        for pixel in image.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            pixel.0 = match gild([r, g, b], hues, least) {
                Some([r, g, b]) => [r, g, b, a],
                None => pixel.0,
            };
        }
        if image.save(folder.join(format!("{name}.png"))).is_ok() {
            done += 1;
        }
    }
    done
}

/// A pixel in one of `hues` and at least `least` saturated, as the homepage's gold (hue 38) at its own lightness.
fn gild(rgb: [u8; 3], hues: [Hues; 2], least: f32) -> Option<[u8; 3]> {
    let [h, s, v] = hsv(rgb.map(|c| f32::from(c) / 255.0));
    if s < least || !hues.iter().any(|&(low, high)| (low..=high).contains(&h)) {
        return None;
    }
    Some(from_hsv([38.0, (s * 0.85).min(0.75), v.max(0.35)]).map(|c| (c * 255.0).round() as u8))
}

fn hsv([r, g, b]: [f32; 3]) -> [f32; 3] {
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    [h, if max == 0.0 { 0.0 } else { d / max }, max]
}

fn from_hsv([h, s, v]: [f32; 3]) -> [f32; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let [r, g, b] = match (h / 60.0) as u32 {
        0 => [c, x, 0.0],
        1 => [x, c, 0.0],
        2 => [0.0, c, x],
        3 => [0.0, x, c],
        4 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    [r + m, g + m, b + m]
}

/// A stock picture in Vigrid's palette. The colour key stays; greys go onto the slate ramp by their lightness; the
/// game's blues onto navy when dark and a light slate blue when light; any other colour (icons, marks) stays. A title
/// bar across the top (a blue band over a black line at row 16) becomes the navy bar under its gold hairline.
fn recolour(image: &RgbaImage) -> RgbImage {
    let (width, height) = image.dimensions();
    let titled = has_title_bar(image);
    RgbImage::from_fn(width, height, |x, y| {
        let pixel = image.get_pixel(x, y).0;
        let rgb = [pixel[0], pixel[1], pixel[2]];
        if is_key(rgb) || pixel[3] == 0 {
            return Rgb(KEY);
        }
        if titled && y <= 16 {
            return Rgb(match y {
                0 => GOLD,
                1 => PANEL_LIT,
                16 => INK,
                _ => PANEL,
            });
        }
        Rgb(tone(rgb))
    })
}

fn is_key([r, g, b]: [u8; 3]) -> bool {
    r > 240 && g < 20 && b > 240
}

/// A window picture's own title bar: 17 rows high (the game's), its rows 2 to 15 mostly blue and row 16 mostly black.
fn has_title_bar(image: &RgbaImage) -> bool {
    let (width, height) = image.dimensions();
    if width < 60 || height < 40 {
        return false;
    }
    let share = |y: u32, test: &dyn Fn([u8; 3]) -> bool| {
        let hits = (0..width)
            .filter(|&x| {
                test({
                    let p = image.get_pixel(x, y).0;
                    [p[0], p[1], p[2]]
                })
            })
            .count();
        hits * 10 >= width as usize * 8
    };
    share(16, &|rgb| luma(rgb) < 40) && (2..16).all(|y| share(y, &|rgb| is_blue(rgb) || is_key(rgb)))
}

fn luma([r, g, b]: [u8; 3]) -> u8 {
    ((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000) as u8
}

fn saturation([r, g, b]: [u8; 3]) -> f32 {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max == 0 { 0.0 } else { f32::from(max - min) / f32::from(max) }
}

/// The game's interface blues: hue between cyan-blue and violet-blue, with some colour in them.
fn is_blue(rgb @ [r, g, b]: [u8; 3]) -> bool {
    saturation(rgb) >= 0.12 && b > r && b >= g && {
        let (max, min) = (f32::from(b), f32::from(r.min(g)));
        let hue = 60.0 * ((f32::from(r) - f32::from(g)) / (max - min)) + 240.0;
        (190.0..=255.0).contains(&hue)
    }
}

/// One colour onto Vigrid's palette (see `recolour`).
fn tone(rgb: [u8; 3]) -> [u8; 3] {
    let light = luma(rgb);
    if saturation(rgb) < 0.12 {
        ramp(light, &SLATE)
    } else if is_blue(rgb) {
        ramp(light, if light >= 170 { &LIGHT_BLUE } else { &NAVY })
    } else {
        rgb
    }
}

/// Greys by lightness: ink, navy, the homepage's dim and muted, the rules, the footer and the body.
const SLATE: [(u8, [u8; 3]); 8] =
    [(0, INK), (40, PANEL), (110, [0x3A, 0x4A, 0x66]), (150, DIM), (195, RULE), (230, FOOTER), (244, [0xEC, 0xEF, 0xF5]), (255, TEXT)];
/// Dark blues: navy rising to the hover blue.
const NAVY: [(u8, [u8; 3]); 4] = [(0, INK), (60, PANEL), (120, PANEL_HOVER), (170, [0x3D, 0x57, 0x84])];
/// Light blues (selections, tabs, highlights): a soft slate blue, still light under dark text.
const LIGHT_BLUE: [(u8, [u8; 3]); 3] = [(170, [0xB4, 0xC5, 0xE0]), (215, [0xCF, 0xDB, 0xEE]), (255, [0xEE, 0xF3, 0xFB])];

/// `light` placed on `stops` (lightness, colour), blending between the two around it.
fn ramp(light: u8, stops: &[(u8, [u8; 3])]) -> [u8; 3] {
    let at = stops.iter().position(|&(stop, _)| stop >= light).unwrap_or(stops.len() - 1);
    if at == 0 || stops[at].0 <= light {
        return stops[at].1;
    }
    let ((from, low), (to, high)) = (stops[at - 1], stops[at]);
    let t = f32::from(light - from) / f32::from(to - from);
    [0, 1, 2].map(|channel| (f32::from(low[channel]) + (f32::from(high[channel]) - f32::from(low[channel])) * t).round() as u8)
}

#[derive(Clone, Copy, PartialEq)]
enum Piece {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy)]
enum Glyph {
    Square,
    Bar,
    Cross,
}

fn fill(width: u32, height: u32, colour: [u8; 3], draw: impl FnOnce(&mut RgbImage)) -> RgbImage {
    let mut image = RgbImage::from_pixel(width, height, Rgb(colour));
    draw(&mut image);
    image
}

/// 4 by 7 digits, a row a string, `#` lit.
const DIGIT_1: [&str; 7] = [".##.", "###.", ".##.", ".##.", ".##.", ".##.", "####"];
const DIGIT_2: [&str; 7] = [".##.", "#..#", "...#", "..#.", ".#..", "#...", "####"];

/// The bar switch: a navy tab under the title bars' gold hairline, its bar's number in light gold in the middle.
fn bar_switch(digit: [&str; 7]) -> RgbImage {
    fill(10, 26, PANEL, |image| {
        rect(image, 0, 0, 10, 1, GOLD);
        rect(image, 0, 1, 10, 1, PANEL_LIT);
        rect(image, 0, 25, 10, 1, INK);
        for (y, row) in digit.iter().enumerate() {
            for (x, lit) in row.chars().enumerate() {
                if lit == '#' {
                    image.put_pixel(3 + x as u32, 10 + y as u32, Rgb(GOLD_BRIGHT));
                }
            }
        }
    })
}

fn rect(image: &mut RgbImage, x: u32, y: u32, width: u32, height: u32, colour: [u8; 3]) {
    for py in y..(y + height).min(image.height()) {
        for px in x..(x + width).min(image.width()) {
            image.put_pixel(px, py, Rgb(colour));
        }
    }
}

fn dot(image: &mut RgbImage, x: u32, y: u32, colour: [u8; 3]) {
    if x < image.width() && y < image.height() {
        image.put_pixel(x, y, Rgb(colour));
    }
}

/// Keys out a 2 px rounded corner: the corner pixel and its two neighbours on the outer row.
fn round(image: &mut RgbImage, left: bool, top: bool) {
    let x = |dx: u32| if left { dx } else { image.width() - 1 - dx };
    let y = |dy: u32| if top { dy } else { image.height() - 1 - dy };
    let (x0, x1, y0, y1) = (x(0), x(1), y(0), y(1));
    for (px, py) in [(x0, y0), (x1, y0), (x0, y1)] {
        image.put_pixel(px, py, Rgb(KEY));
    }
}

fn title_bar(width: u32, round_left: bool, round_right: bool) -> RgbImage {
    fill(width, 17, PANEL, |image| {
        rect(image, 0, 0, width, 1, GOLD);
        rect(image, 0, 1, width, 1, PANEL_LIT);
        rect(image, 0, 16, width, 1, INK);
        // The hairline turns down the rounded corner: a gold pixel where the corner's curve meets the side.
        if round_left {
            round(image, true, true);
            dot(image, 1, 1, GOLD);
            dot(image, 0, 2, GOLD_DEEP);
        }
        if round_right {
            round(image, false, true);
            dot(image, width - 2, 1, GOLD);
            dot(image, width - 1, 2, GOLD_DEEP);
        }
    })
}

fn title_button(glyph: Glyph, hovered: bool) -> RgbImage {
    fill(11, 11, KEY, |image| {
        if hovered {
            // A 9 px disc: the square with its corners cut.
            rect(image, 2, 1, 7, 9, PANEL_HOVER);
            rect(image, 1, 2, 9, 7, PANEL_HOVER);
        }
        let ink = if hovered { GOLD_BRIGHT } else { MUTED };
        match glyph {
            // The base button (fix the window in place): a square's outline.
            Glyph::Square => {
                rect(image, 3, 3, 5, 1, ink);
                rect(image, 3, 7, 5, 1, ink);
                rect(image, 3, 3, 1, 5, ink);
                rect(image, 7, 3, 1, 5, ink);
            }
            Glyph::Bar => rect(image, 3, 6, 5, 2, ink),
            Glyph::Cross => {
                for step in 0..5 {
                    dot(image, 3 + step, 3 + step, ink);
                    dot(image, 7 - step, 3 + step, ink);
                    // Thickened a half pixel to the right, so it holds at 1 px.
                    dot(image, 4 + step.min(3), 3 + step, ink);
                    dot(image, 6 - step.min(3), 3 + step, ink);
                }
            }
        }
    })
}

fn text_button(piece: Piece, fill_colour: [u8; 3], edge: [u8; 3], shade: Option<[u8; 3]>) -> RgbImage {
    fill(6, 20, fill_colour, |image| {
        rect(image, 0, 0, 6, 1, edge);
        rect(image, 0, 19, 6, 1, edge);
        if let Some(shade) = shade {
            rect(image, 0, 18, 6, 1, shade);
        }
        match piece {
            Piece::Left => {
                rect(image, 0, 0, 1, 20, edge);
                round(image, true, true);
                round(image, true, false);
                dot(image, 1, 1, edge);
                dot(image, 1, 18, edge);
            }
            Piece::Right => {
                rect(image, 5, 0, 1, 20, edge);
                round(image, false, true);
                round(image, false, false);
                dot(image, 4, 1, edge);
                dot(image, 4, 18, edge);
            }
            Piece::Middle => {}
        }
    })
}

fn footer(piece: Piece, height: u32) -> RgbImage {
    fill(21, height, FOOTER, |image| {
        rect(image, 0, 0, 21, 1, RULE);
        rect(image, 0, height - 1, 21, 1, PANEL);
        match piece {
            Piece::Left => {
                rect(image, 0, 0, 1, height, PANEL);
                round(image, true, false);
                dot(image, 1, height - 2, PANEL);
            }
            Piece::Right => {
                rect(image, 20, 0, 1, height, PANEL);
                round(image, false, false);
                dot(image, 19, height - 2, PANEL);
            }
            Piece::Middle => {}
        }
    })
}

fn scroll_arrow(up: bool) -> RgbImage {
    fill(13, 13, KEY, |image| {
        rect(image, 1, 1, 11, 11, PANEL);
        round(image, true, true);
        round(image, false, true);
        round(image, true, false);
        round(image, false, false);
        // A chevron, 7 wide and 4 high, its strokes 2 px thick, centred.
        for row in 0..4 {
            for thick in 0..2 {
                let y = if up { 4 + row + thick } else { 8 - row - thick };
                dot(image, 6 - row, y, TEXT);
                dot(image, 6 + row, y, TEXT);
            }
        }
    })
}

fn scroll_track() -> RgbImage {
    fill(13, 13, TRACK, |image| {
        rect(image, 0, 0, 1, 13, RULE);
        rect(image, 12, 0, 1, 13, RULE);
    })
}

/// The thumb's top or bottom, 13 by 4: its rounded end.
fn thumb_cap(top: bool) -> RgbImage {
    fill(13, 4, KEY, |image| {
        let rows: [(u32, u32); 4] = [(4, 5), (3, 7), (2, 9), (2, 9)];
        for (row, (x, width)) in rows.into_iter().enumerate() {
            let y = if top { row as u32 } else { 3 - row as u32 };
            rect(image, x, y, width, 1, PANEL);
        }
        // A gold glint at the very end, so the thumb reads as something to hold.
        let y = if top { 1 } else { 2 };
        rect(image, 5, y, 3, 1, GOLD);
    })
}
