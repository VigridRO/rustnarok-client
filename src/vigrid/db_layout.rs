//! The Database window's layout rules, apart from the drawing so they're tested (Caravan's `core/db_layout`): the
//! filter chips wrap to the left pane, the hit list scrolls to its note or More, and the breadcrumbs stop before
//! "← back". Sizes are the DLL's (`ui_db.cpp`); text widths come measured in the font they're drawn in.
//!
//! Caravan's `DbStay` (reopening the window after a map change) isn't here: rustnarok keeps its windows across a map
//! load.

/// The left (search) pane's width: the DLL's LEFT_W.
pub const LEFT_WIDTH: i32 = 230;
pub const CHIP_H: i32 = 20;
pub const CHIP_PAD_X: i32 = 14;
pub const CHIP_GAP: i32 = 4;

/// One filter chip's place, px from the chip area's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChipPlace {
    pub x: i32,
    pub y: i32,
    pub w: i32,
}

#[derive(Debug, Default, PartialEq)]
pub struct ChipRows {
    pub chips: Vec<ChipPlace>,
    /// From the first row's top to the last row's bottom; 0 for no chips.
    pub height: i32,
}

/// A chip is its label (`text_widths`) + 14 wide and 20 high, 4 px after the last; one that would end past `room`
/// starts the next row (4 px lower) unless it's the first on its row.
pub fn chip_rows(text_widths: &[i32], room: i32) -> ChipRows {
    let (mut x, mut y) = (0, 0);
    let mut chips = Vec::new();
    for &text in text_widths {
        let w = text + CHIP_PAD_X;
        if x + w > room && x > 0 {
            x = 0;
            y += CHIP_H + CHIP_GAP;
        }
        chips.push(ChipPlace { x, y, w });
        x += w + CHIP_GAP;
    }
    let height = if chips.is_empty() { 0 } else { y + CHIP_H };
    ChipRows { chips, height }
}

/// The first of `links` (the crumbs before the current one, as drawn widths) to show: at most four, and the oldest
/// folded into the "... ›" marker (`more_w` with its gap) until the links, each followed by `after_link_w` (gap,
/// separator, gap), and the current crumb (`current` px) fit `room`.
pub fn crumb_first(links: &[i32], current: i32, room: i32, more_w: i32, after_link_w: i32) -> usize {
    let count = links.len();
    let mut first = count.saturating_sub(4);
    while first < count {
        let width = if first > 0 { more_w } else { 0 } + links[first..].iter().map(|link| link + after_link_w).sum::<i32>();
        if width + current <= room {
            break;
        }
        first += 1;
    }
    first
}

/// The hit list's view, scrolled by whole rows.
#[derive(Debug, Default, PartialEq)]
pub struct ListView {
    /// `top` clamped to 0..=max_top.
    pub top: i32,
    /// Rows shown from top: as many as fit.
    pub rows: i32,
    /// The footer shows under them (the last row is shown and it fits).
    pub footer: bool,
    /// The first top from which the last rows and the footer all fit.
    pub max_top: i32,
}

/// `count` rows of `row_h`, then a footer `footer_h` high (the note or More; 0 none), in `view_h` px, from row `top`.
pub fn list_view(count: i32, row_h: i32, footer_h: i32, view_h: i32, top: i32) -> ListView {
    if row_h <= 0 || count < 0 {
        return ListView::default();
    }
    let fit = view_h / row_h;
    // A footer taller than the whole view never shows: the rows then scroll alone.
    let footer_fits = footer_h > 0 && footer_h <= view_h;
    let with_footer = if footer_fits { (view_h - footer_h) / row_h } else { fit };
    let max_top = (count - with_footer).max(0);
    let top = top.clamp(0, max_top);
    let rows = (count - top).min(fit);
    ListView { top, rows, footer: footer_fits && top + rows == count && rows * row_h + footer_h <= view_h, max_top }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_wrap_to_the_pane() {
        // Seven labels as wide as the Equipment ones: chips 34 59 54 76 60 69 94.
        let rows = chip_rows(&[20, 45, 40, 62, 46, 55, 80], 230);
        let at: Vec<(i32, i32)> = rows.chips.iter().map(|chip| (chip.x, chip.y)).collect();
        assert_eq!(at, [(0, 0), (38, 0), (101, 0), (0, 24), (80, 24), (144, 24), (0, 48)]);
        assert_eq!(rows.chips[3].w, 76);
        assert_eq!(rows.height, 48 + 20);
        assert!(rows.chips.iter().all(|chip| chip.x + chip.w <= 230));
        // A chip wider than the pane keeps its row alone; none is no height.
        let wide = chip_rows(&[300, 10], 230);
        assert!(wide.chips[0].x == 0 && wide.chips[1].y == 24);
        assert_eq!(chip_rows(&[], 230).height, 0);
    }

    // The more marker is 30 px and every link is followed by 4 + 6 + 4 (gap, ">", gap).
    const ROOM: i32 = 400;
    const MORE: i32 = 30;
    const AFTER: i32 = 14;

    #[test]
    fn crumbs_fold_the_oldest() {
        assert_eq!(crumb_first(&[60, 60], 60, ROOM, MORE, AFTER), 0);
        assert_eq!(crumb_first(&[], 200, ROOM, MORE, AFTER), 0);
        // 30 + 2 x 174 + 100 = 478 doesn't fit; 30 + 174 + 100 = 304 does.
        assert_eq!(crumb_first(&[160, 160, 160, 160], 100, ROOM, MORE, AFTER), 3);
        assert_eq!(crumb_first(&[30, 30, 30, 30, 30, 30], 50, ROOM, MORE, AFTER), 2);
        // From 1: 30 + 154 + 104 + 150 = 438 > 400; from 2: 30 + 104 + 150 = 284.
        assert_eq!(crumb_first(&[120, 140, 90], 150, ROOM, MORE, AFTER), 2);
    }

    #[test]
    fn the_list_scrolls_to_its_footer() {
        // 7 rows + 46 fit in 324.
        assert_eq!(list_view(20, 36, 46, 324, 0), ListView { top: 0, rows: 9, footer: false, max_top: 13 });
        assert_eq!(list_view(20, 36, 46, 324, 13), ListView { top: 13, rows: 7, footer: true, max_top: 13 });
        assert_eq!(list_view(20, 36, 46, 324, 99).top, 13);
        assert_eq!(list_view(3, 36, 26, 324, 5), ListView { top: 0, rows: 3, footer: true, max_top: 0 });
        let empty = list_view(0, 36, 26, 324, 0);
        assert!(empty.rows == 0 && empty.footer);
        let bare = list_view(10, 36, 0, 324, 0);
        assert!(bare.max_top == 1 && !bare.footer);
        // A footer taller than the list never shows; the rows still scroll.
        assert_eq!(list_view(10, 36, 400, 324, 50), ListView { top: 1, rows: 9, footer: false, max_top: 1 });
    }
}
