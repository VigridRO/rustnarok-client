//! The attendance check in the Glass look: the whole month as a grid of seven days a row, the keeper beside it with the
//! days left. It takes any month's length; the days go by the server's count of claims, not by the date.

use std::collections::HashMap;

use rustnarok_client::lua::{Attendance, ItemInfo};
use rustnarok_client::text::Font;

use super::{Hit, Window, day_number};
use crate::glass::{self, GOLD_TEXT, MUTED, TEXT, centred_text, draw_label_button, fit_bold, shadowed};
use crate::render::Texture;
use crate::{Layer, contains, inventory};

pub const SIZE: [f32; 2] = [720.0, 460.0];
const COLUMNS: usize = 7;
/// The most days it has room for: five rows.
pub const MOST: usize = 35;
const TILES_AT: [f32; 2] = [16.0, 78.0];
const PITCH: [f32; 2] = [70.0, 66.0];
pub const TILE: [f32; 2] = [66.0, 62.0];
/// The side's left edge and width, and the pieces down it: the bubble, the keeper's stage, the days left.
const SIDE: [f32; 2] = [520.0, 184.0];
const BUBBLE: [f32; 2] = [78.0, 44.0];
const STAGE_TOP: f32 = 126.0;
const LEFT_CARD: [f32; 2] = [272.0, 78.0];
const LEGEND_Y: f32 = 366.0;
const FOOT_Y: f32 = 414.0;
const CLOSE: [f32; 4] = [600.0, 421.0, 104.0, 26.0];
const CYAN: [u8; 3] = [0x7E, 0xDC, 0xFF];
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

/// The keeper and the chests out of the window's own picture, without the blue room behind them; none for a picture of
/// another size.
pub fn keeper(picture: &image::RgbaImage) -> Option<image::RgbaImage> {
    cut(picture, [346, 172, 104, 100])
}

/// The golden chest at the keeper's left.
pub fn chest(picture: &image::RgbaImage) -> Option<image::RgbaImage> {
    cut(picture, [349, 244, 24, 25])
}

fn cut(picture: &image::RgbaImage, [left, top, wide, high]: [u32; 4]) -> Option<image::RgbaImage> {
    // The bubble's tail, white as the keeper's outline.
    const TAIL: [u32; 2] = [417, 184];
    if picture.dimensions() != (super::SIZE[0] as u32, super::SIZE[1] as u32) {
        return None;
    }
    Some(image::RgbaImage::from_fn(wide, high, |x, y| {
        let (x, y) = (x + left, y + top);
        let pixel = *picture.get_pixel(x, y);
        let blue = i32::from(pixel[2]) > i32::from(pixel[0]) + 20;
        if blue || (x >= TAIL[0] && y < TAIL[1]) { image::Rgba([0; 4]) } else { pixel }
    }))
}

impl Window {
    pub(super) fn glass_hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = glass::tech_local(&self.frame, SIZE, cursor)?;
        if let Some(title) = glass::tech_title_hit(SIZE[0], local) {
            return Some(Hit::Title(title));
        }
        if contains([CLOSE[0], CLOSE[1]], [CLOSE[2], CLOSE[3]], local) {
            return Some(Hit::Close);
        }
        Some((0..self.period.days).find(|&index| contains(tile(index), TILE, local)).map_or(Hit::Window, Hit::Slot))
    }

    pub(super) fn glass_boxes(&self) -> Vec<(String, [f32; 4])> {
        let place = |[x, y]: [f32; 2], [w, h]: [f32; 2]| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        let [[x, y, w, h], _] = glass::tech_title_buttons(SIZE[0]);
        let mut boxes = vec![("attendance_minimize".to_owned(), place([x, y], [w, h]))];
        if !self.frame.minimized {
            boxes.push(("attendance_close".to_owned(), place([CLOSE[0], CLOSE[1]], [CLOSE[2], CLOSE[3]])));
            boxes.extend((0..self.period.days).map(|index| (format!("attendance_day_{}", index + 1), place(tile(index), TILE))));
        }
        boxes
    }

    /// Today's day, by its number − 1: the one to claim, or the one claimed today.
    pub(super) fn today(&self) -> Option<usize> {
        if self.claimable { Some(self.claimed) } else { self.claimed.checked_sub(1).filter(|_| self.taken_today) }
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
        let hit = self.glass_hit(pointer);
        let days = period.days;
        let claimed = self.claimed.min(days);

        // The dates, how many days, and how far the claims are.
        let [start, end] = [period.start, period.end].map(|date| format!("{:02}/{:02}", date / 100 % 100, date % 100));
        layer.sprites.push((&art.calendar, at([16.0, 46.0]), art.calendar.size));
        let dates = format!("Event Period: {start} ~ {end} 24:00");
        shadowed(layer, dates.clone(), at([36.0, 46.0]), TEXT, false);
        let pill = [44.0 + font.width(&dates).ceil(), 43.0, font.ui_bold_width(&format!("{days} DAYS")).ceil() + 18.0, 20.0];
        tech.gold_pill.draw(layer, at([pill[0], pill[1]]), [pill[2], pill[3]]);
        middle(layer, pill, &format!("{days} DAYS"), GOLD_TEXT, true);
        let bar = [544.0, 49.0, 160.0, 8.0];
        let count = format!("{claimed} / {days} CLAIMED");
        shadowed(layer, count.clone(), at([bar[0] - 10.0 - font.ui_bold_width(&count).ceil(), 46.0]), CYAN, true);
        glass.input.draw(layer, at([bar[0], bar[1]]), [bar[2], bar[3]]);
        let filled = ((bar[2] - 4.0) * claimed as f32 / days as f32).floor();
        layer.sprites.push((&tech.line_cyan, at([bar[0] + 2.0, bar[1] + 2.0]), [filled, bar[3] - 4.0]));
        layer.sprites.push((&tech.rule_line, at([12.0, 70.0]), [SIZE[0] - 24.0, 1.0]));

        // The days.
        let today = self.today();
        let icon_of = |item: u32| items.get(&item).and_then(|info| icons.get(&inventory::icon_path(info, true))).and_then(Option::as_ref);
        for index in 0..days {
            let [x, y] = tile(index);
            let (number, taken, last) = (index + 1, index < claimed, index + 1 == days);
            let bonus = last || (number >= 14 && number % 7 == 0);
            let over = hit == Some(Hit::Slot(index)) && self.claims(Hit::Slot(index));
            (if bonus || over { &tech.tab_gold } else { &tech.tab_dark }).draw(layer, at([x, y]), TILE);
            let reward = event.rewards.get(index);
            if let Some((0, _)) = reward {
                let place = [x + ((TILE[0] - art.points.size[0]) * 0.5).floor(), y + 7.0];
                layer.sprites.push((&art.points, at(place), art.points.size));
            } else if let Some(icon) = reward.and_then(|&(item, _)| icon_of(item)) {
                layer.sprites.push((icon, at([x + ((TILE[0] - icon.size[0]) * 0.5).floor(), y + ((42.0 - icon.size[1]) * 0.5).floor() + 3.0]), icon.size));
            }
            if taken {
                layer.sprites.push((&art.shade, at([x + 1.0, y + 1.0]), [TILE[0] - 2.0, TILE[1] - 2.0]));
            }
            if today == Some(index) || (last && !taken) {
                let glow = &art.glow[usize::from(today != Some(index))];
                layer.sprites.push((glow, at([x - 6.0, y - 6.0]), glow.size));
            }
            let quiet = if taken { MUTED } else { TEXT };
            match reward {
                Some((_, amount)) => {
                    let amount = format!("x{amount}");
                    let left = x + TILE[0] - 5.0 - font.ui_bold_width(&amount).ceil();
                    layer.bold.push(layer.texts.len());
                    layer.texts.push((amount.clone(), at([left + 1.0, y + 29.0]), [0; 3]));
                    layer.bold.push(layer.texts.len());
                    layer.texts.push((amount, at([left, y + 28.0]), quiet));
                }
                None => middle(layer, [x, y + 4.0, TILE[0], 40.0], "No reward", MUTED, false),
            }
            let label = if bonus && !taken { GOLD_TEXT } else { quiet };
            middle(layer, [x, y + 43.0, TILE[0], 16.0], &format!("Day {number}"), label, false);
            if taken {
                layer.sprites.push((&art.check, at([x + TILE[0] - 17.0, y + 3.0]), art.check.size));
            }
            if today == Some(index) {
                layer.sprites.push((&art.dots[1], at([x + TILE[0] - 11.0, y + TILE[1] - 11.0]), art.dots[1].size));
            }
            if last {
                let crown = &glass.status_hud.crown;
                layer.sprites.push((crown, at([x + 5.0, y + 5.0]), crown.size));
            }
        }
        // What the row has left: the month's goal.
        if let Some([x, y, w, h]) = summary(days) {
            tech.tab_gold.draw(layer, at([x, y]), [w, h]);
            let mut room = w - 24.0;
            if let Some(chest) = &assets.chest {
                let size = chest.size.map(|side| side * 2.0);
                layer.sprites.push((chest, at([x + w - 12.0 - size[0], y + ((h - size[1]) * 0.5).floor()]), size));
                room -= size[0] + 8.0;
            }
            shadowed(layer, fit_bold(font, "MONTHLY MILESTONE", room), at([x + 12.0, y + 14.0]), GOLD_TEXT, true);
            let goal = format!("Claim all {days} days this month");
            shadowed(layer, crate::window::fit(font, &goal, room), at([x + 12.0, y + 33.0]), MUTED, false);
        }

        // The side: what to do, the keeper, the days left.
        layer.sprites.push((&tech.rule_line, at([512.0, 80.0]), [1.0, FOOT_Y - 90.0]));
        glass.slot_cyan.draw(layer, at([SIDE[0], BUBBLE[0]]), [SIDE[1], BUBBLE[1]]);
        layer.sprites.push((&art.tail, at([SIDE[0] + 112.0, BUBBLE[0] + BUBBLE[1] - 1.0]), art.tail.size));
        let words = if self.claimable {
            [format!("Day {} is ready!", self.claimed + 1), "Click it to claim.".to_owned()]
        } else if self.claimed >= event.rewards.len().min(days) {
            ["You have claimed".to_owned(), "every reward!".to_owned()]
        } else {
            ["You have claimed".to_owned(), format!("day {} reward!", self.claimed)]
        };
        for (line, text) in words.iter().enumerate() {
            middle(layer, [SIDE[0], BUBBLE[0] + 6.0 + line as f32 * 16.0, SIDE[1], 16.0], text, TEXT, false);
        }
        layer.sprites.push((&art.stage, at([SIDE[0], STAGE_TOP]), art.stage.size));
        if let Some(keeper) = &assets.keeper {
            layer.sprites.push((keeper, at([SIDE[0] + ((SIDE[1] - keeper.size[0]) * 0.5).floor(), STAGE_TOP + 18.0]), keeper.size));
        }
        let [top, high] = LEFT_CARD;
        tech.tab_gold.draw(layer, at([SIDE[0], top]), [SIDE[1], high]);
        middle(layer, [SIDE[0], top + 6.0, SIDE[1], 16.0], "ENDS IN", MUTED, false);
        if let Some((_, left)) = &self.glass_left {
            let place = [SIDE[0] + ((SIDE[1] - left.size[0]) * 0.5).floor(), top + 23.0 + ((30.0 - left.size[1]) * 0.5).floor()];
            layer.sprites.push((left, at(place), left.size));
        }
        let reset = period.reset();
        middle(layer, [SIDE[0], top + 55.0, SIDE[1], 16.0], &format!("Resets {:02}/{:02} 00:00", reset / 100 % 100, reset % 100), MUTED, false);
        let legend = [("Claimed", GREEN), ("Today", CYAN), ("Bonus", GOLD_TEXT)];
        let widths = legend.map(|(name, _)| art.dots[0].size[0] + 5.0 + font.width(name).ceil());
        let gap = ((SIDE[1] - widths.iter().sum::<f32>()) / 4.0).floor();
        let mut x = SIDE[0] + gap;
        for (((name, colour), wide), dot) in legend.into_iter().zip(widths).zip(&art.dots) {
            layer.sprites.push((dot, at([x, LEGEND_Y + 4.0]), dot.size));
            shadowed(layer, name.to_owned(), at([x + dot.size[0] + 5.0, LEGEND_Y]), colour, false);
            x += wide + gap;
        }

        // The foot.
        layer.sprites.push((&tech.rule_line, at([12.0, FOOT_Y]), [SIZE[0] - 24.0, 1.0]));
        layer.sprites.push((&art.info, at([16.0, FOOT_Y + 13.0]), art.info.size));
        shadowed(layer, "Log in daily to claim monthly rewards.".to_owned(), at([36.0, FOOT_Y + 13.0]), MUTED, false);
        let [x, y, w, h] = CLOSE;
        draw_label_button(layer, glass, font, at([x, y]), [w, h], "CLOSE", false, true, hit == Some(Hit::Close));
    }

    /// The days left in big letters.
    pub(super) fn left_words(&self) -> String {
        match self.period.left {
            0 => "LAST DAY".to_owned(),
            1 => "1 DAY".to_owned(),
            left => format!("{left} DAYS"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::utc;
    use super::*;
    use crate::window::TitleHit;

    fn event(start: u32, end: u32, rewards: u32) -> Attendance {
        Attendance { start, end, rewards: (0..rewards).map(|day| (501 + day, 1)).collect() }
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
        // An event that isn't a month stays what the data says, over or not.
        assert_eq!(Period::at(&event(20261005, 20261018, 14), utc(20261223, 0, 0)), Period { start: 20261005, end: 20261018, days: 14, left: 0 });
        for date in [19700101, 20240229, 20261231, 20270101] {
            assert_eq!(date_of(day_number(date)), date);
        }
    }

    #[test]
    fn the_summary_fills_the_last_row() {
        let across = |days: usize| summary(days).map(|[x, _, w, _]| ((x - TILES_AT[0]) / PITCH[0], (w + 4.0) / PITCH[0]));
        assert_eq!([31, 30, 29, 28, 35].map(across), [Some((3.0, 4.0)), Some((2.0, 5.0)), Some((1.0, 6.0)), Some((0.0, 7.0)), None]);
        assert!(summary(28).is_some_and(|[_, y, _, h]| y == tile(28)[1] && y + h < FOOT_Y));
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
                "attendance_close" => Hit::Close,
                day => Hit::Slot(day.trim_start_matches("attendance_day_").parse::<usize>().unwrap() - 1),
            };
            assert_eq!(hit, want, "{name}");
        }
        assert!(window.claims(Hit::Slot(8)) && !window.claims(Hit::Slot(9)));
        window.rewarded(9);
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
    fn cuts_the_keeper_out_of_the_room() {
        let mut picture = image::RgbaImage::from_pixel(488, 413, image::Rgba([120, 150, 230, 255]));
        picture.put_pixel(400, 220, image::Rgba([200, 90, 100, 255]));
        picture.put_pixel(425, 175, image::Rgba([255; 4]));
        let cut = keeper(&picture).unwrap();
        assert_eq!(cut.pixels().filter(|pixel| pixel[3] > 0).count(), 1, "the blue room and the bubble's tail go");
        assert!(keeper(&image::RgbaImage::new(10, 10)).is_none());
    }
}
