//! Where the Auto window's parts go (Caravan's `vg_auto`, `vg_style` and `row_logic`), in the DLL's pixels: the
//! game draws one 12 px font, like the DLL at 100 %.

use super::State;

pub const W: i32 = 760;
pub const H: i32 = 660;
pub const PAD_X: i32 = 12;
pub const PAD_Y: i32 = 10;
pub const SPACING: i32 = 8;
pub const BANNER_X: i32 = 12;
pub const BANNER_Y: i32 = 36;
pub const BANNER_W: i32 = 736;
pub const BANNER_H: i32 = 135;
pub const FONT: i32 = 16;
pub const STRIP_TEXT_Y: i32 = 5;
pub const TAB_H: i32 = 36;
pub const BODY_PAD_X: i32 = 14;
pub const BODY_PAD_Y: i32 = 10;
pub const BAND_H: i32 = 30;
pub const ICON_COL: i32 = 46;
pub const ICON: i32 = 32;
pub const ROW_PAD: i32 = 12;
pub const NUMBER_W: i32 = 72;
pub const STEP_W: i32 = 30;
pub const SWITCH_W: i32 = 64;
pub const SWITCH_H: i32 = 28;
pub const SEGMENT_H: i32 = 30;
pub const SEGMENT_GAP: i32 = 3;
pub const BUTTON_H: i32 = 26;
pub const SCROLL_W: i32 = 14;
pub const BODY_BOTTOM: i32 = H - PAD_Y;
/// The rows' width: the window less its padding, the body's and the scroll bar.
pub const ROW_W: i32 = W - 2 * PAD_X - 2 * BODY_PAD_X - SCROLL_W;
pub const SLOT_ROW_H: i32 = 34;
pub const CLEAR_W: i32 = 58;

/// A segment button's width for `count` choices.
pub fn segment_w(count: usize) -> i32 {
    match count {
        0..=2 => 128,
        3 => 100,
        4 => 86,
        _ => 74,
    }
}

pub fn strip_h() -> i32 {
    FONT + 2 * STRIP_TEXT_Y
}

/// The window's top part, top to bottom: banner, the red message strip, the connection line, the tabs, the body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub strip_y: i32,
    pub line_y: i32,
    pub tab_y: i32,
    pub body_y: i32,
    pub body_bottom: i32,
}

pub fn layout(strip: bool, line: bool) -> Layout {
    let mut y = BANNER_Y + BANNER_H + SPACING;
    let strip_y = y;
    if strip {
        y += strip_h() + SPACING;
    }
    let line_y = y;
    if line {
        y += FONT + SPACING;
    }
    Layout { strip_y, line_y, tab_y: y, body_y: y + TAB_H, body_bottom: BODY_BOTTOM }
}

/// Shown only while the bridge isn't Ready.
pub fn connection_text(state: State) -> Option<&'static str> {
    match state {
        State::Ready => None,
        State::Refused => Some("Not connected \u{2014} refused by the server (log in again to retry)"),
        _ => Some("Not connected \u{2014} retrying"),
    }
}

/// What a number box holds: spaces around, an optional '-', digits only, an i32. Junk is never sent.
pub fn parse_number_entry(text: &str) -> Option<i32> {
    let text = text.trim_matches(' ');
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || digits.len() > 11 {
        return None;
    }
    text.parse::<i64>().ok().and_then(|value| i32::try_from(value).ok())
}

pub fn clamp_buy_below(value: i32) -> i32 {
    value.max(0)
}

pub fn clamp_buy_amount(value: i32) -> i32 {
    value.clamp(0, 500)
}

/// Rows of a scrolled page: `y[i]` (-1 hidden) and `h[i]` from the top of the page, and the last `first` that still
/// fills the page.
#[derive(Debug, Clone, PartialEq)]
pub struct RowLayout {
    pub y: Vec<i32>,
    pub h: Vec<i32>,
    pub max_first: usize,
}

/// Rows from `first` down while they fit; the first that doesn't fit stops the page (a later short one doesn't jump
/// in), but is shown shrunk to the room left when that's at least its `min` height. A row's gap counts only below
/// another shown row.
pub fn layout_rows(heights: &[i32], mins: &[i32], gaps: &[i32], wanted: &[bool], first: usize, page: i32) -> RowLayout {
    let n = heights.len();
    let mut out = RowLayout { y: vec![-1; n], h: heights.to_vec(), max_first: 0 };
    let (mut y, mut full, mut any) = (0, false, false);
    for i in first..n {
        if !wanted[i] || full {
            continue;
        }
        let top = y + if any { gaps[i] } else { 0 };
        if top + heights[i] > page {
            full = true;
            if page - top >= mins[i] && mins[i] < heights[i] {
                out.y[i] = top;
                out.h[i] = page - top;
            }
            continue;
        }
        out.y[i] = top;
        y = top + heights[i];
        any = true;
    }
    let mut used = 0;
    for i in (0..n).rev() {
        if !wanted[i] {
            continue;
        }
        if used + heights[i] > page {
            out.max_first = (i + 1..n).find(|&j| wanted[j]).unwrap_or(n);
            break;
        }
        used += heights[i] + gaps[i];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(heights: &[i32], wanted: &[bool], first: usize, page: i32) -> RowLayout {
        layout_rows(heights, heights, &vec![0; heights.len()], wanted, first, page)
    }

    #[test]
    fn window_layout() {
        let p = layout(false, false);
        assert_eq!((p.tab_y, p.body_y, p.body_bottom), (179, 215, 650));
        let s = layout(true, false);
        assert_eq!((s.strip_y, s.tab_y, s.body_y), (179, 179 + 26 + 8, 179 + 34 + 36));
        let l = layout(false, true);
        assert_eq!((l.line_y, l.tab_y), (179, 179 + 24));
        let b = layout(true, true);
        assert_eq!((b.strip_y, b.line_y, b.tab_y, b.body_y), (179, 213, 237, 273));
        assert_eq!(ROW_W, 694);
    }

    #[test]
    fn connection_line() {
        assert_eq!(connection_text(State::Ready), None);
        assert_eq!(connection_text(State::Connecting), Some("Not connected \u{2014} retrying"));
        assert_eq!(connection_text(State::Lost), Some("Not connected \u{2014} retrying"));
        assert_eq!(connection_text(State::Refused), Some("Not connected \u{2014} refused by the server (log in again to retry)"));
    }

    #[test]
    fn number_entry() {
        assert_eq!([" 7 ", "12", "-5", "0", "2147483647"].map(parse_number_entry), [Some(7), Some(12), Some(-5), Some(0), Some(i32::MAX)]);
        for bad in ["", "   ", "-", "abc", "1e3", "1 2", "99999999999", "+3", "2147483648"] {
            assert_eq!(parse_number_entry(bad), None, "{bad}");
        }
        assert_eq!(parse_number_entry("-2147483648"), Some(i32::MIN));
    }

    #[test]
    fn buy_clamps() {
        assert_eq!((clamp_buy_below(-3), clamp_buy_below(40)), (0, 40));
        assert_eq!((clamp_buy_amount(-1), clamp_buy_amount(501), clamp_buy_amount(20)), (0, 500, 20));
    }

    #[test]
    fn rows_stop_at_the_first_that_does_not_fit() {
        let l = plain(&[40, 40, 38, 10], &[true; 4], 0, 100);
        assert_eq!(l.y, [0, 40, -1, -1]);
        assert_eq!(plain(&[40, 40, 40], &[true, false, true], 0, 100).y, [0, -1, 40]);
        assert_eq!(plain(&[40; 4], &[true; 4], 2, 100).y, [-1, -1, 0, 40]);
    }

    #[test]
    fn rows_shrink_a_tall_one_into_the_room_left() {
        let l = layout_rows(&[30, 30, 200, 10], &[30, 30, 60, 10], &[0; 4], &[true; 4], 0, 140);
        assert_eq!(l.y, [0, 30, 60, -1]);
        assert_eq!(l.h[..3], [30, 30, 80]);
        assert_eq!(layout_rows(&[30, 30, 200], &[30, 30, 60], &[0; 3], &[true; 3], 0, 100).y[2], -1);
        assert_eq!(layout_rows(&[30, 30, 200], &[30, 30, 60], &[0; 3], &[true; 3], 0, 220).max_first, 2);
    }

    #[test]
    fn rows_max_first_keeps_the_page_full() {
        assert_eq!(plain(&[50, 30, 30, 30, 30], &[true; 5], 0, 100).max_first, 2);
        assert_eq!(plain(&[20, 20], &[true; 2], 0, 100).max_first, 0);
        assert_eq!(plain(&[60, 60, 60], &[true, true, false], 0, 100).max_first, 1);
    }

    #[test]
    fn rows_gaps_between_shown_rows() {
        let h = [38, 22, 38, 48];
        let gaps = [0, 0, 12, 0];
        assert_eq!(layout_rows(&h, &h, &gaps, &[true; 4], 0, 200).y, [0, 38, 72, 110]);
        let top = layout_rows(&h, &h, &gaps, &[true; 4], 2, 200);
        assert_eq!((top.y[2], top.y[3]), (0, 38));
        let cut = layout_rows(&h, &h, &gaps, &[true; 4], 0, 105);
        assert_eq!(cut.y[1..], [38, -1, -1]);
        assert_eq!(layout_rows(&h, &h, &gaps, &[true; 4], 0, 100).max_first, 2);
    }
}
