//! The attendance check in the Glass look: the whole month as a grid of seven days a row, the keeper beside it with the
//! days left. It takes any month's length; the days go by the server's count of claims, not by the date.

use std::collections::HashMap;
use std::time::Instant;

use rustnarok_client::lua::{Attendance, ItemInfo};
use rustnarok_client::text::Font;

use super::{Hit, Window, day_number};
use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, centred_text, fit_bold, shadowed};
use crate::render::Texture;
use crate::{Layer, contains, inventory};

pub const SIZE: [f32; 2] = [940.0, 480.0];
const COLUMNS: usize = 7;
/// The most days it has room for: five rows.
pub const MOST: usize = 35;
const TILES_AT: [f32; 2] = [16.0, 82.0];
const PITCH: [f32; 2] = [92.0, 78.0];
/// A day's tile, and how far down it the band with its number starts.
pub const TILE: [f32; 2] = [84.0, 70.0];
pub const BAND: f32 = 49.0;
/// The slot of the chest for every day.
pub const CHEST: f32 = 56.0;
const DIVIDER: f32 = 663.0;
/// The side's left edge and width, and the pieces down it: the bubble, the keeper's stage, the time left, the legend.
pub const SIDE: [f32; 2] = [676.0, 248.0];
const BUBBLE: [f32; 2] = [SIDE[0] + 24.0, 84.0];
const STAGE_TOP: f32 = 114.0;
pub const LEFT_CARD: [f32; 2] = [302.0, 118.0];
pub const LEGEND: [f32; 2] = [430.0, 34.0];
/// Where the two angels float, each below its middle.
const ANGELS: [[f32; 2]; 2] = [[738.0, 206.0], [861.0, 199.0]];
/// How many stars fall in the light.
const STARS: usize = 18;
const CYAN: [u8; 3] = [0x7E, 0xDC, 0xFF];
/// The bubble's words.
const INK: [u8; 3] = [0x1C, 0x28, 0x3C];
const GREEN: [u8; 3] = [0x6E, 0xE0, 0xA0];

/// The event's days as shown, and where today is in them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Period {
    /// YYYYMMDD.
    pub start: u32,
    pub end: u32,
    pub days: usize,
    /// The days after today, to the last one.
    pub left: i64,
}

/// The YYYYMMDD date `days` after 1970-01-01.
fn date_of(days: i64) -> u32 {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    ((year + era * 400 + i64::from(month <= 2)) * 10_000 + month * 100 + day) as u32
}

/// The first and last day of the month a date is in.
fn month_of(date: u32) -> (u32, u32) {
    let first = date / 100 * 100 + 1;
    let next = if date / 100 % 100 == 12 { first + 10_000 - 1100 } else { first + 100 };
    (first, date_of(day_number(next) - 1))
}

impl Period {
    /// The event at Unix time `now`, by UTC days as the server counts them. The data's event may be a month that's over
    /// (its file works the month out with `os.date`, which no Lua here has): one that was a whole month is this month.
    pub fn at(event: &Attendance, now: i64) -> Self {
        let today = date_of(now.div_euclid(86_400));
        let whole = month_of(event.start) == (event.start, event.end);
        let running = (event.start..=event.end).contains(&today);
        let (start, end) = if whole && !running { month_of(today) } else { (event.start, event.end) };
        let days = (day_number(end) - day_number(start) + 1).clamp(1, MOST as i64) as usize;
        Self { start, end, days, left: (day_number(end) - day_number(today)).max(0) }
    }

    /// The days, hours and minutes to the end of the last day, which the server counts in UTC.
    pub fn countdown(&self, now: i64) -> [i64; 3] {
        let left = ((day_number(self.end) + 1) * 86_400 - now).max(0) / 60;
        [left / 1440, left / 60 % 24, left % 60]
    }

    /// The day after the last one.
    fn reset(&self) -> u32 {
        date_of(day_number(self.end) + 1)
    }
}

fn tile(index: usize) -> [f32; 2] {
    [TILES_AT[0] + PITCH[0] * (index % COLUMNS) as f32, TILES_AT[1] + PITCH[1] * (index / COLUMNS) as f32]
}

/// The last row's room after the days: the summary card (a whole row after 28 days).
fn summary(days: usize) -> Option<[f32; 4]> {
    let free = MOST - days;
    (free > 0).then(|| {
        let [x, y] = tile(days.max(MOST - COLUMNS));
        let across = free.min(COLUMNS) as f32;
        [x, y, across * PITCH[0] - (PITCH[0] - TILE[0]), TILE[1]]
    })
}

/// The chests round the keeper's feet, without the keeper and the room's white sparkles.
pub fn chests(picture: &image::RgbaImage) -> Option<image::RgbaImage> {
    const LEFT: u32 = 348;
    // Where the keeper stands in front of them.
    const KEEPER: std::ops::Range<u32> = 386..410;
    let mut chests = cut(picture, [LEFT, 238, 102, 34])?;
    for (x, _, pixel) in chests.enumerate_pixels_mut() {
        if KEEPER.contains(&(x + LEFT)) {
            *pixel = image::Rgba([0; 4]);
        }
    }
    // The sparkles are pale and reach the picture's edge, level with the lids; the chests' own white is lower.
    const LIDS: u32 = 14;
    let (wide, high) = (chests.width(), LIDS);
    let mut seen = vec![false; (wide * high) as usize];
    let mut next: Vec<(u32, u32)> = (0..wide).map(|x| (x, 0)).chain((0..high).flat_map(|y| [(0, y), (wide - 1, y)])).collect();
    while let Some((x, y)) = next.pop() {
        if x >= wide || y >= high || std::mem::replace(&mut seen[(y * wide + x) as usize], true) {
            continue;
        }
        let pixel = chests.get_pixel_mut(x, y);
        if pixel[3] > 0 && pixel.0[..3].iter().any(|&part| part < 200) {
            continue;
        }
        *pixel = image::Rgba([0; 4]);
        next.extend([(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)]);
    }
    Some(chests)
}

/// A part of the window's own picture, without the blue room behind it; none for a picture of another size.
fn cut(picture: &image::RgbaImage, [left, top, wide, high]: [u32; 4]) -> Option<image::RgbaImage> {
    if picture.dimensions() != (super::SIZE[0] as u32, super::SIZE[1] as u32) {
        return None;
    }
    Some(image::RgbaImage::from_fn(wide, high, |x, y| {
        let pixel = *picture.get_pixel(x + left, y + top);
        if i32::from(pixel[2]) > i32::from(pixel[0]) + 20 { image::Rgba([0; 4]) } else { pixel }
    }))
}

/// Star `index` of the light at `seconds`: its place across and down the light (0 to 1) and how bright it is (0 to 1).
/// Each falls at its own pace, over and over, swaying a little, and fades in at the top and out at the plate.
fn star(index: usize, seconds: f32) -> ([f32; 2], f32) {
    let seed = |salt: f32| ((index as f32 + 1.0) * salt).fract();
    let turn = seconds / (3.2 + 2.6 * seed(0.618)) + seed(0.755);
    let down = turn.fract();
    // Another way down each time.
    let across = (seed(0.414) + turn.floor() * 0.382).fract();
    let sway = (seconds * 1.4 + index as f32).sin() * 0.02;
    let twinkle = 0.75 + 0.25 * (seconds * 5.0 + index as f32 * 1.7).sin();
    ([(across + sway).clamp(0.0, 1.0), down], (down * 6.0).min((1.0 - down) * 4.0).min(1.0) * twinkle)
}

impl Window {
    pub(super) fn glass_hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(title) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(title));
        }
        if summary(self.period.days).is_some_and(|[x, y, w, h]| contains([x, y], [w, h], local)) {
            return Some(Hit::Complete);
        }
        Some((0..self.period.days).find(|&index| contains(tile(index), TILE, local)).map_or(Hit::Window, Hit::Slot))
    }

    pub(super) fn glass_boxes(&self) -> Vec<(String, [f32; 4])> {
        let place = |[x, y]: [f32; 2], [w, h]: [f32; 2]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        let buttons = glass::tech_title_buttons(SIZE[0]).map(|[x, y, w, h]| place([x, y], [w, h]));
        let mut boxes: Vec<_> = ["attendance_minimize", "attendance_close"].map(str::to_owned).into_iter().zip(buttons).collect();
        if !self.frame.minimized {
            boxes.extend((0..self.period.days).map(|index| (format!("attendance_day_{}", index + 1), place(tile(index), TILE))));
            boxes.extend(summary(self.period.days).map(|[x, y, w, h]| ("attendance_complete".to_owned(), place([x, y], [w, h]))));
        }
        boxes
    }

    /// Today's day, by its number − 1: the one to claim, or the one claimed today.
    pub(super) fn today(&self) -> Option<usize> {
        if self.claimable { Some(self.claimed) } else { self.claimed.min(self.period.days).checked_sub(1).filter(|_| self.taken_today) }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_glass<'a>(
        &'a self,
        layer: &mut Layer<'a>,
        assets: &'a super::Assets,
        glass: &'a glass::Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        event: &Attendance,
        pointer: [f32; 2],
        now: Instant,
    ) {
        let (tech, art, period) = (&glass.tech, &assets.art, &self.period);
        let at = |local: [f32; 2]| self.frame.at(local);
        let middle = |layer: &mut Layer<'a>, [x, y, w, h]: [f32; 4], text: &str, colour: [u8; 3], bold: bool| {
            shadowed(layer, text.to_owned(), centred_text(font, at([x, y]), [w, h], text, bold), colour, bold);
        };
        let (title, tag) = ("ATTENDANCE REWARD", "[ VIGRID RO ]");
        let title_width = font.ui_bold_width(title).ceil();
        tech.draw_frame(layer, glass, at([0.0; 2]), SIZE, title, title_width + 10.0 + font.width(tag), self.frame.minimized, pointer);
        shadowed(layer, tag.to_owned(), at([55.0 + title_width, 11.0]), CYAN, false);
        if self.frame.minimized {
            return;
        }
        // Gold on three of the window's corners; the crest has the fourth.
        let edge = art.corners[0].size[0];
        for (corner, place) in [(1, [SIZE[0] - edge, 8.0]), (2, [0.0, SIZE[1] - edge]), (3, [SIZE[0] - edge, SIZE[1] - edge])] {
            layer.sprites.push((&art.corners[corner], at(place), [edge; 2]));
        }
        let hit = self.glass_hit(pointer);
        let days = period.days;
        let claimed = self.claimed.min(days);
        let share = claimed as f32 / days as f32;
        // What waits to be claimed breathes: its light twice as strong half of the time.
        let seconds = now.saturating_duration_since(self.opened).as_secs_f32();
        let lights = |over: bool| 1 + usize::from(over || seconds.fract() < 0.5);

        // The dates, how many days, and how far the claims are.
        let [start, end] = [period.start, period.end].map(|date| format!("{:02}/{:02}", date / 100 % 100, date % 100));
        layer.sprites.push((&art.calendar, at([16.0, 50.0]), art.calendar.size));
        let dates = format!("Event Period: {start} ~ {end} 24:00");
        shadowed(layer, dates.clone(), at([36.0, 50.0]), TEXT, false);
        let pill = [44.0 + font.width(&dates).ceil(), 47.0, font.ui_bold_width(&format!("{days} DAYS")).ceil() + 18.0, 20.0];
        tech.gold_pill.draw(layer, at([pill[0], pill[1]]), [pill[2], pill[3]]);
        middle(layer, pill, &format!("{days} DAYS"), GOLD_TEXT, true);
        let progress = |layer: &mut Layer<'a>, [x, y, w, h]: [f32; 4], fill: &'a Texture| {
            glass.input.draw(layer, at([x, y]), [w, h]);
            layer.sprites.push((fill, at([x + 2.0, y + 2.0]), [((w - 4.0) * share).floor(), h - 4.0]));
        };
        let bar = [690.0, 52.0, 194.0, 10.0];
        let count = format!("{claimed} / {days} CLAIMED");
        shadowed(layer, count.clone(), at([bar[0] - 10.0 - font.ui_bold_width(&count).ceil(), 50.0]), CYAN, true);
        progress(layer, bar, &art.bars[0]);
        let percent = format!("{}%", claimed * 100 / days);
        shadowed(layer, percent.clone(), at([SIZE[0] - 16.0 - font.ui_bold_width(&percent).ceil(), 50.0]), CYAN, true);
        layer.sprites.push((&tech.rule_line, at([12.0, 73.0]), [SIZE[0] - 24.0, 1.0]));

        // The days.
        let today = self.today();
        let icon_of = |item: u32| items.get(&item).and_then(|info| icons.get(&inventory::icon_path(info, true))).and_then(Option::as_ref);
        for index in 0..days {
            let [x, y] = tile(index);
            let (number, taken, last) = (index + 1, index < claimed, index + 1 == days);
            let reward = event.rewards.get(index);
            let bonus = last || (number >= 14 && number % 7 == 0) || matches!(reward, Some((0, _)));
            let look = if today == Some(index) { 2 } else { usize::from(bonus && !taken) };
            layer.sprites.push((&art.tiles[look], at([x, y]), TILE));
            let icon = match reward {
                Some((0, _)) => Some(&art.points),
                Some((item, _)) => icon_of(*item),
                None => None,
            };
            if let Some(icon) = icon {
                let place = [x + ((TILE[0] - icon.size[0]) * 0.5).floor(), y + 2.0 + ((BAND - icon.size[1]) * 0.5).floor()];
                layer.sprites.push((icon, at(place), icon.size));
            }
            if taken && today != Some(index) {
                layer.sprites.push((&art.shade, at([x + 1.0, y + 1.0]), [TILE[0] - 2.0, TILE[1] - 2.0]));
            }
            if today == Some(index) || (last && !taken) {
                let glow = &art.glow[usize::from(today != Some(index))];
                let lights = if self.claims(Hit::Slot(index)) { lights(hit == Some(Hit::Slot(index))) } else { 1 };
                for _ in 0..lights {
                    layer.sprites.push((glow, at([x - 6.0, y - 6.0]), glow.size));
                }
            }
            let quiet = if taken && today != Some(index) { MUTED } else { TEXT };
            match reward {
                Some((_, amount)) => {
                    let amount = format!("x{amount}");
                    let wide = font.ui_bold_width(&amount).ceil();
                    let left = x + TILE[0] - 7.0 - wide;
                    layer.sprites.push((&art.shade, at([left - 3.0, y + 31.0]), [wide + 6.0, 15.0]));
                    shadowed(layer, amount, at([left, y + 31.0]), quiet, true);
                }
                None => middle(layer, [x, y, TILE[0], BAND], "No reward", MUTED, false),
            }
            let label = if bonus && !taken { GOLD_TEXT } else { quiet };
            middle(layer, [x, y + BAND, TILE[0], TILE[1] - BAND], &format!("Day {number}"), label, false);
            if taken {
                layer.sprites.push((&art.check, at([x + TILE[0] - 18.0, y + 4.0]), art.check.size));
            }
            if today == Some(index) {
                layer.sprites.push((&art.dots[1], at([x + TILE[0] - 13.0, y + TILE[1] - 13.0]), art.dots[1].size));
            }
            if last {
                let crown = &glass.status_hud.crown;
                layer.sprites.push((crown, at([x + 6.0, y + 6.0]), crown.size));
            }
        }
        // What the row has left: the reward for every day, its chest claimed here once they all are.
        if let Some([x, y, w, h]) = summary(days) {
            tech.tab_gold.draw(layer, at([x, y]), [w, h]);
            let ready = self.claims(Hit::Complete);
            let slot = [x + w - 8.0 - CHEST, y + ((h - CHEST) * 0.5).floor()];
            tech.tab_gold.draw(layer, at(slot), [CHEST; 2]);
            layer.sprites.push((&art.chest, at([0, 1].map(|side| slot[side] + ((CHEST - art.chest.size[side]) * 0.5).floor())), art.chest.size));
            if ready {
                for _ in 0..lights(hit == Some(Hit::Complete)) {
                    layer.sprites.push((&art.glow[2], at([slot[0] - 6.0, slot[1] - 6.0]), art.glow[2].size));
                }
            }
            if self.complete_taken {
                layer.sprites.push((&art.check, at([slot[0] + CHEST - 16.0, slot[1] + 2.0]), art.check.size));
            }
            let room = slot[0] - x - 26.0;
            shadowed(layer, fit_bold(font, "MONTHLY MILESTONE", room), at([x + 14.0, y + 9.0]), GOLD_TEXT, true);
            let (goal, colour) = match event.complete {
                Some(_) if self.complete_taken => ("Costume box claimed!".to_owned(), GREEN),
                Some(_) if ready => ("Click to claim your costume box!".to_owned(), CYAN),
                Some(_) => (format!("Claim all {days} days for a costume box"), MUTED),
                None => (format!("Claim all {days} days this month"), MUTED),
            };
            shadowed(layer, crate::window::fit(font, &goal, room), at([x + 14.0, y + 27.0]), colour, false);
            let count = format!("{claimed} / {days}");
            let wide = font.width("31 / 31").ceil();
            progress(layer, [x + 14.0, y + 48.0, room - wide - 10.0, 10.0], &art.bars[1]);
            shadowed(layer, count, at([x + 14.0 + room - wide, y + 46.0]), TEXT, false);
        }

        // The line between the days and the side, a diamond at each end.
        let (top, bottom) = (TILES_AT[1], SIZE[1] - 16.0);
        layer.sprites.push((&art.bars[2], at([DIVIDER, top + 4.0]), [2.0, bottom - top - 8.0]));
        for y in [top, bottom - 9.0] {
            layer.sprites.push((&art.diamond, at([DIVIDER - 3.5, y]), art.diamond.size));
        }

        // The side: what to do, the keeper, the days left.
        let [left, wide] = SIDE;
        layer.sprites.push((&art.stage, at([left, STAGE_TOP]), art.stage.size));
        let feet = [left + wide * 0.5, STAGE_TOP + glass::STAGE_FEET];
        let stars = |layer: &mut Layer<'a>, front: bool| {
            for index in (0..STARS).filter(|index| (index % 3 == 0) == front) {
                let ([across, down], bright) = star(index, seconds);
                let level = (bright * art.stars[0].len() as f32) as usize;
                let Some(level) = level.checked_sub(1) else { continue };
                let star = &art.stars[index % 2][level.min(art.stars[0].len() - 1)];
                let place = [left + 34.0 + across * (wide - 68.0) - star.size[0] * 0.5, STAGE_TOP + 6.0 + down * (glass::STAGE_FEET - 8.0)];
                layer.sprites.push((star, at(place), star.size));
            }
        };
        stars(layer, false);
        if let Some(chests) = &assets.chests {
            layer.sprites.push((chests, at([feet[0] - 50.0, feet[1] - 22.0]), chests.size));
        }
        // A sprite's own place is its feet: the Kafra's a little over the plate's middle, the angels' in the air.
        let float = |angel: usize| (seconds * 1.9 + angel as f32 * 2.2).sin() * 3.0;
        for (place, glow) in ANGELS.iter().zip(&art.angel_glow) {
            layer.sprites.push((glow, at([place[0] - glow.size[0] * 0.5, place[1] - 18.0 - glow.size[1] * 0.5]), glow.size));
        }
        let places = [[feet[0], feet[1] + 8.0], ANGELS[0], ANGELS[1]];
        for (index, figure) in self.figures.iter().enumerate() {
            let Some((sprites, pose)) = figure else { continue };
            let up = if index == 0 { 0.0 } else { float(index) };
            let [x, y] = places[index];
            for &(key, [dx, dy], size, _) in pose {
                // The halo is the one flat layer: gold here, over the sprite's white line.
                if index > 0 && size[0].abs() > size[1] * 2.5 && size[1] > 4.0 {
                    let place = [x + dx.min(dx + size[0]) - 3.0, y + dy + up - 3.0];
                    layer.sprites.push((&art.halo, at(place), [size[0].abs() + 6.0, size[1] + 6.0]));
                } else {
                    layer.sprites.push((sprites.texture(key), at([x + dx, y + dy + up]), size));
                }
            }
        }
        stars(layer, true);
        // What the Kafra says, with hearts that beat.
        layer.sprites.push((&art.bubble, at(BUBBLE), art.bubble.size));
        let tag = [BUBBLE[0] + 10.0, BUBBLE[1] - 9.0];
        layer.sprites.push((&art.tag, at(tag), art.tag.size));
        middle(layer, [tag[0], tag[1], art.tag.size[0], art.tag.size[1]], "KAFRA", GOLD_TEXT, true);
        let words = if self.claimable {
            [format!("Day {} is ready!", self.claimed + 1), "Click it to claim, Adventurer~".to_owned()]
        } else if self.claims(Hit::Complete) {
            [format!("All {days} days claimed!"), "Your costume box is ready~".to_owned()]
        } else if self.claimed >= event.rewards.len().min(days) {
            ["Every reward claimed!".to_owned(), "See you next month~".to_owned()]
        } else {
            [format!("Day {} reward claimed!", self.claimed), "See you tomorrow, Adventurer~".to_owned()]
        };
        for (line, text) in words.into_iter().enumerate() {
            let bold = line == 0;
            let place = centred_text(font, at([BUBBLE[0], BUBBLE[1] + 12.0 + line as f32 * 16.0]), [art.bubble.size[0], 16.0], &text, bold);
            if bold {
                layer.bold.push(layer.texts.len());
            }
            layer.texts.push((text, place, INK));
        }
        for (index, (heart, [x, y])) in art.hearts.iter().zip([[898.0, 82.0], [884.0, 95.0]]).enumerate() {
            let beat = (seconds * 4.2 + index as f32 * 1.3).sin();
            let size = heart.size.map(|side| side * (1.0 + 0.09 * beat));
            let up = (seconds * 1.6 + index as f32).sin() * 1.5;
            layer.sprites.push((heart, at([x - size[0] * 0.5, y + up - size[1] * 0.5]), size));
        }

        // The time left, and when the days start again.
        let [top, _] = LEFT_CARD;
        layer.sprites.push((&art.card, at([left, top]), art.card.size));
        let heading = "EVENT ENDS IN";
        let across = font.ui_bold_width(heading).ceil() + 18.0;
        let from = left + ((wide - across) * 0.5).floor();
        layer.sprites.push((&art.hourglass, at([from, top + 10.0]), art.hourglass.size));
        shadowed(layer, heading.to_owned(), at([from + 18.0, top + 9.0]), GOLD_TEXT, true);
        let fade = from - left - 22.0;
        layer.sprites.push((&art.fades[0], at([left + 14.0, top + 17.0]), [fade, 1.0]));
        layer.sprites.push((&art.fades[1], at([from + across + 8.0, top + 17.0]), [fade, 1.0]));
        for (part, name) in ["DAYS", "HRS", "MIN"].into_iter().enumerate() {
            let x = left + 36.0 + part as f32 * 64.0;
            let picture = &art.count[usize::from(part > 0)];
            layer.sprites.push((picture, at([x - 6.0, top + 25.0]), picture.size));
            if let Some(count) = &self.count {
                let number = &count[part];
                let place = [x + (48.0 - number.size[0]) * 0.5, top + 31.0 + (36.0 - number.size[1]) * 0.5];
                layer.sprites.push((number, at(place), number.size));
            }
            layer.sprites.push((&art.shade, at([x + 3.0, top + 48.5]), [42.0, 1.0]));
            middle(layer, [x, top + 68.0, 48.0, 16.0], name, MUTED, false);
            if part > 0 {
                for y in [44.0, 53.0] {
                    layer.sprites.push((&art.dots[2], at([x - 10.0, top + y - 2.0]), [4.0; 2]));
                }
            }
        }
        let reset = period.reset();
        let words = ["Resets ".to_owned(), format!("{:02}/{:02} 00:00", reset / 100 % 100, reset % 100), " (server time)".to_owned()];
        let mut from = left + ((wide - words.iter().map(|part| font.width(part)).sum::<f32>() - 18.0) * 0.5).floor();
        layer.sprites.push((&art.calendar, at([from, top + 95.0]), art.calendar.size));
        from += 18.0;
        for (part, colour) in words.into_iter().zip([MUTED, CYAN, MUTED]) {
            let across = font.width(&part);
            shadowed(layer, part, at([from, top + 94.0]), colour, false);
            from += across;
        }
        let [top, high] = LEGEND;
        layer.sprites.push((&art.legend, at([left, top]), art.legend.size));
        let legend = ["Claimed", "Today", "Bonus"];
        let widths = legend.map(|name| art.dots[0].size[0] + 6.0 + font.width(name).ceil());
        let gap = 22.0;
        let mut x = left + ((wide - widths.iter().sum::<f32>() - gap * 2.0) * 0.5).floor();
        for ((name, across), dot) in legend.into_iter().zip(widths).zip(&art.dots) {
            layer.sprites.push((dot, at([x, top + ((high - dot.size[1]) * 0.5).floor()]), dot.size));
            let text = centred_text(font, at([x + dot.size[0] + 6.0, top]), [across - dot.size[0] - 6.0, high], name, false);
            shadowed(layer, name.to_owned(), text, TEXT, false);
            x += across + gap;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::utc;
    use super::*;
    use crate::window::TitleHit;

    fn event(start: u32, end: u32, rewards: u32) -> Attendance {
        Attendance { start, end, rewards: (0..rewards).map(|day| (501 + day, 1)).collect(), complete: Some((480_097, 1)) }
    }

    #[test]
    fn takes_any_months_length() {
        let october = event(20261001, 20261031, 20);
        for (today, start, end, days, left) in [
            (20261009, 20261001, 20261031, 31, 22),
            (20261223, 20261201, 20261231, 31, 8),
            (20270215, 20270201, 20270228, 28, 13),
            (20280229, 20280201, 20280229, 29, 0),
            (20270430, 20270401, 20270430, 30, 0),
        ] {
            assert_eq!(Period::at(&october, utc(today, 23, 59)), Period { start, end, days, left });
        }
        assert_eq!(Period::at(&october, utc(20261223, 0, 0)).reset(), 20270101);
        let december = Period::at(&october, utc(20261223, 7, 50));
        assert_eq!(december.countdown(utc(20261223, 7, 50)), [8, 16, 10]);
        assert_eq!(december.countdown(utc(20270101, 0, 0)), [0; 3]);
        // An event that isn't a month stays what the data says, over or not.
        assert_eq!(Period::at(&event(20261005, 20261018, 14), utc(20261223, 0, 0)), Period { start: 20261005, end: 20261018, days: 14, left: 0 });
        for date in [19700101, 20240229, 20261231, 20270101] {
            assert_eq!(date_of(day_number(date)), date);
        }
    }

    #[test]
    fn the_summary_fills_the_last_row() {
        let across = |days: usize| summary(days).map(|[x, _, w, _]| ((x - TILES_AT[0]) / PITCH[0], (w + PITCH[0] - TILE[0]) / PITCH[0]));
        assert_eq!([31, 30, 29, 28, 35].map(across), [Some((3.0, 4.0)), Some((2.0, 5.0)), Some((1.0, 6.0)), Some((0.0, 7.0)), None]);
        assert!(summary(28).is_some_and(|[_, y, _, h]| y == tile(28)[1] && y + h < SIZE[1]));
    }

    #[test]
    fn the_glass_window_is_pressed_where_it_draws() {
        crate::window::TEST_GLASS.set(true);
        let event = event(20261001, 20261031, 31);
        let mut window = Window::open(80, &event, utc(20261209, 0, 0), std::time::Instant::now());
        assert_eq!((window.period.days, window.today()), (31, Some(8)));
        for (name, [x, y, w, h]) in window.button_boxes(&event) {
            let hit = window.hit([x + w / 2.0, y + h / 2.0]).unwrap();
            let want = match name.as_str() {
                "attendance_minimize" => Hit::Title(TitleHit::Minimize),
                "attendance_close" => Hit::Title(TitleHit::Close),
                "attendance_complete" => Hit::Complete,
                day => Hit::Slot(day.trim_start_matches("attendance_day_").parse::<usize>().unwrap() - 1),
            };
            assert_eq!(hit, want, "{name}");
        }
        assert!(window.claims(Hit::Slot(8)) && !window.claims(Hit::Slot(9)));
        window.rewarded(9, &event);
        assert_eq!((window.today(), window.claimable), (Some(8), false));
        // The server's own word that today's is taken; and the next day's opening.
        window.refresh(91, &event);
        assert_eq!(window.today(), Some(8));
        window.refresh(90, &event);
        assert_eq!(window.today(), Some(9));
        // A month longer than the data's rewards: the days are there, without one to claim.
        window.refresh(200, &super::super::tests::event());
        assert_eq!((window.today(), window.claimable), (None, false));
        crate::window::TEST_GLASS.set(false);
    }

    #[test]
    fn the_box_is_claimed_after_every_day() {
        crate::window::TEST_GLASS.set(true);
        let event = event(20261201, 20261231, 31);
        let mut window = Window::open(300, &event, utc(20261231, 0, 0), std::time::Instant::now());
        assert!(window.claims(Hit::Slot(30)) && !window.claims(Hit::Complete), "a day is left");
        window.rewarded(31, &event);
        assert!(window.claims(Hit::Complete), "the last day claimed");
        window.rewarded(32, &event);
        assert!(!window.claims(Hit::Complete) && window.complete_taken);
        assert_eq!(window.today(), Some(30));
        // The server's own words for the same; and an event without a box.
        window.refresh(311, &event);
        assert!(window.claims(Hit::Complete));
        window.refresh(321, &event);
        assert!(!window.claims(Hit::Complete) && window.complete_taken);
        window.refresh(311, &Attendance { complete: None, ..event });
        assert!(!window.claims(Hit::Complete) && !window.complete_taken);
        crate::window::TEST_GLASS.set(false);
    }

    #[test]
    fn stars_fall_and_start_again() {
        for index in 0..STARS {
            let mut before = star(index, 0.0).0[1];
            let mut starts = 0;
            for step in 1..200 {
                let ([across, down], bright) = star(index, step as f32 * 0.1);
                assert!((0.0..=1.0).contains(&across) && (0.0..=1.0).contains(&bright));
                starts += usize::from(down < before);
                before = down;
            }
            assert!((3..=7).contains(&starts), "star {index} fell {starts} times in 20 s");
        }
    }

    #[test]
    fn cuts_the_chests_out_of_the_room() {
        let mut picture = image::RgbaImage::from_pixel(488, 413, image::Rgba([120, 150, 230, 255]));
        for x in [355, 400] {
            picture.put_pixel(x, 250, image::Rgba([200, 90, 60, 255]));
        }
        // A sparkle, and a chest's white inside its dark line.
        picture.put_pixel(440, 240, image::Rgba([250, 250, 250, 255]));
        for (x, y) in (419..422).flat_map(|x| (249..252).map(move |y| (x, y))) {
            let white = (x, y) == (420, 250);
            picture.put_pixel(x, y, image::Rgba(if white { [250, 250, 250, 255] } else { [90, 40, 30, 255] }));
        }
        let cut = chests(&picture).unwrap();
        assert_eq!(cut.pixels().filter(|pixel| pixel[3] > 0).count(), 10, "the blue room, the keeper and the sparkle go");
        assert!(chests(&image::RgbaImage::new(10, 10)).is_none());
    }
}
