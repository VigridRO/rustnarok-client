//! The Gacha Rewards panel's pure parts (Caravan's `core/gacha_rewards`, the DLL's `reward_list` and
//! `draw_rewards_window`): which prizes a tab shows, where the tabs, slots and scroll bar are, how the wheel and the bar
//! move the rows, and the slots' texts. Positions are the panel's px.

use super::layout::{GRID, RSCROLL, Rect, TAB_PITCH, TAB0, TABGOLD};
use super::state::{Prize, State};

/// The slots: 11 x 4, scrolled by whole rows.
pub const COLS: i32 = 11;
pub const ROWS: i32 = 4;
/// Tabs at most (the art has six faces).
pub const TABS: i32 = 6;
/// A mystery tier shows this many "?" tiles at most.
pub const MYSTERY: i32 = 22;
/// A mystery tile's name (its tooltip).
pub const MYSTERY_NAME: &str = "A gacha-exclusive costume (a surprise until won)";

/// Tier `t` came with no prize rows (an older server kept the costumes a surprise).
pub fn mystery(state: &State, t: i32) -> bool {
    state.prizes(t).is_empty()
}

/// Every prize of tier `tab`, in the server's order; a mystery tier as min(22, max(1, count)) "?" tiles (id -1).
pub fn list(state: &State, tab: i32) -> Vec<Prize> {
    let Some(tier) = usize::try_from(tab).ok().and_then(|tab| state.tiers().get(tab)) else { return Vec::new() };
    if mystery(state, tab) {
        let n = tier.count.clamp(1, MYSTERY);
        return (0..n).map(|_| Prize { tier: tab, id: -1, amount: 1, qp: 0, name: MYSTERY_NAME.into() }).collect();
    }
    state.prizes(tab).to_vec()
}

/// One tab per tier, six at most.
pub fn tabs(state: &State) -> i32 {
    (state.tiers().len() as i32).min(TABS)
}

pub fn clamp_tab(tab: i32, ntab: i32) -> i32 {
    tab.min(ntab - 1).max(0)
}

fn shifted(rect: Rect, i: i32) -> Rect {
    rect.moved([i as f32 * TAB_PITCH, 0.0])
}

pub fn tab_rect(i: i32) -> Rect {
    shifted(TAB0, i)
}

pub fn gold_rect(i: i32) -> Rect {
    shifted(TABGOLD, i)
}

pub fn tab_at(ntab: i32, at: [f32; 2]) -> Option<i32> {
    (0..ntab).find(|&i| tab_rect(i).contains(at))
}

/// A long tier name shrinks to fit its tab: the font scale, at most 1.
pub fn tab_fit(name_w: f32, pct_w: f32) -> f32 {
    ((TAB0.width() - 8.0) / name_w.max(pct_w).max(1.0)).min(1.0)
}

/// The slot grid in GRID: a slot's side and the pitch across and down.
#[derive(Debug, Clone, Copy)]
pub struct Grid {
    pub slot: f32,
    pub px: f32,
    pub py: f32,
}

pub fn grid() -> Grid {
    let slot = GRID.height() / (ROWS as f32 + (ROWS - 1) as f32 * 0.14);
    Grid { slot, px: (GRID.width() - slot) / (COLS - 1) as f32, py: (GRID.height() - slot) / (ROWS - 1) as f32 }
}

/// Slot `i` (0..43, row by row).
pub fn slot(g: &Grid, i: i32) -> Rect {
    let (x, y) = (GRID.x0 + (i % COLS) as f32 * g.px, GRID.y0 + (i / COLS) as f32 * g.py);
    Rect { x0: x, y0: y, x1: x + g.slot, y1: y + g.slot }
}

pub fn slot_at(g: &Grid, at: [f32; 2]) -> Option<i32> {
    (0..COLS * ROWS).find(|&i| slot(g, i).contains(at))
}

/// The rows that can scroll away for `n` prizes.
pub fn max_scroll(n: i32) -> i32 {
    ((n + COLS - 1) / COLS - ROWS).max(0)
}

pub fn clamp_scroll(row: i32, max: i32) -> i32 {
    row.min(max).max(0)
}

/// One row per wheel notch: up (`wheel` > 0) shows earlier rows.
pub fn wheel(row: i32, wheel: i32, max: i32) -> i32 {
    clamp_scroll(row - wheel.signum(), max)
}

/// The scroll bar's thumb: its height (24 px at least) and its top.
pub fn thumb(row: i32, max: i32) -> (f32, f32) {
    let h = RSCROLL.height();
    let th = (h * ROWS as f32 / (ROWS + max) as f32).max(24.0);
    (th, if max > 0 { RSCROLL.y0 + (h - th) * row as f32 / max as f32 } else { RSCROLL.y0 })
}

/// Where the bar takes presses: 3 px wider on each side than drawn.
pub fn bar_hit() -> Rect {
    Rect { x0: RSCROLL.x0 - 3.0, x1: RSCROLL.x1 + 3.0, ..RSCROLL }
}

/// The row a press or drag at panel `y` scrolls to: the thumb's middle follows the pointer.
pub fn bar_row(y: f32, max: i32) -> i32 {
    let th = thumb(0, max).0;
    let f = (y - RSCROLL.y0 - th * 0.5) / (RSCROLL.height() - th);
    clamp_scroll((f * max as f32).round() as i32, max)
}

/// A slot's tooltip: "[Rare] 3x Convex Mirror", "[Quest Points] 50 Quest Points".
pub fn tip(state: &State, prize: &Prize) -> String {
    let tier = state.tier_name(prize.tier);
    if prize.id == 0 {
        return format!("[{tier}] {} Quest Points", prize.amount);
    }
    let count = if prize.amount > 1 { format!("{}x ", prize.amount) } else { String::new() };
    format!("[{tier}] {count}{}", prize.name)
}

/// The count in a slot's corner: "x3" for items, "50" for Quest Points, "" otherwise.
pub fn amount(prize: &Prize) -> String {
    if prize.id == 0 {
        prize.amount.to_string()
    } else if prize.amount > 1 && prize.id > 0 {
        format!("x{}", prize.amount)
    } else {
        String::new()
    }
}

/// The item a right-click on a prize shows: its id, None for Quest Points or a mystery tile.
pub fn info_item(prize: &Prize) -> Option<u32> {
    u32::try_from(prize.id).ok().filter(|&id| id > 0)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{INFO, info_full, info_mystery, opened};
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn same(r: Rect, [x0, y0, x1, y1]: [f32; 4]) -> bool {
        close(r.x0, x0) && close(r.y0, y0) && close(r.x1, x1) && close(r.y1, y1)
    }

    fn prize(tier: i32, id: i32, amount: i32, name: &str) -> Prize {
        Prize { tier, id, amount, qp: 0, name: name.into() }
    }

    #[test]
    fn list_in_server_order() {
        let s = opened(INFO);
        let l = list(&s, 0);
        assert_eq!(l.iter().map(|p| p.id).collect::<Vec<_>>(), [607, 12016, 645, 656]);
        assert!(l[0].tier == 0 && l[0].amount == 3 && l[0].name == "Yggdrasil Berry");
        let l = list(&s, 4);
        assert!(l.len() == 2 && l[0].id == 0 && l[0].amount == 50 && l[1].amount == 100);
        assert!(!mystery(&s, 5));
        let l = list(&s, 5);
        assert!(l.len() == 3 && l[0].id == 20626);
        assert!(list(&s, 6).is_empty() && list(&s, -1).is_empty());
        assert_eq!(list(&opened(&info_full()), 1).len(), 92);
    }

    #[test]
    fn mystery_tiles() {
        let s = opened(&info_mystery());
        assert!(mystery(&s, 5) && !mystery(&s, 0));
        let l = list(&s, 5);
        assert_eq!(l.len(), 22);
        assert!(l.iter().all(|p| p.tier == 5 && p.id == -1 && p.amount == 1 && p.qp == 0 && p.name == MYSTERY_NAME));
        let few = opened(
            "[vgauto] gacha notes=1 pity=0 pity_at=100 enabled=1 pending=0 price=1\n[vgauto] gacha tier 0:Costume:1%:0\n[vgauto] gacha tier 1:Costume:1%:5",
        );
        assert_eq!((list(&few, 0).len(), list(&few, 1).len()), (1, 5));
    }

    #[test]
    fn right_click_shows_only_items() {
        assert_eq!(info_item(&prize(0, 4403, 3, "")), Some(4403));
        assert_eq!(info_item(&prize(0, 0, 50, "")), None);
        assert!(list(&opened(&info_mystery()), 5).iter().all(|p| info_item(p).is_none()));
        let f = opened(&info_full());
        let all: Vec<Prize> = (0..tabs(&f)).flat_map(|t| list(&f, t)).collect();
        assert!(all.iter().any(|p| info_item(p).is_some()));
        assert_eq!(all.iter().filter(|p| info_item(p).is_none()).count(), 2);
    }

    #[test]
    fn tab_strip() {
        assert_eq!(tabs(&State::default()), 0);
        assert_eq!(tabs(&opened(INFO)), 6);
        let seven = INFO.replacen("[vgauto] gacha tier 5", "[vgauto] gacha tier 6:Extra:1%:1\n[vgauto] gacha tier 5", 1);
        let s7 = opened(&seven);
        assert_eq!((s7.tiers().len(), tabs(&s7)), (7, 6));
        assert_eq!([clamp_tab(7, 6), clamp_tab(-1, 6), clamp_tab(3, 0), clamp_tab(2, 6)], [5, 0, 0, 2]);
        assert!(same(tab_rect(0), [98.0, 173.0, 177.0, 200.0]));
        assert!(same(tab_rect(1), [195.08, 173.0, 274.08, 200.0]));
        assert!(same(tab_rect(5), [583.4, 173.0, 662.4, 200.0]));
        assert!(same(gold_rect(0), [94.0, 170.0, 181.0, 206.0]));
        assert!(same(gold_rect(2), [288.16, 170.0, 375.16, 206.0]));
        assert_eq!(tab_at(6, [98.0, 173.0]), Some(0));
        assert_eq!(tab_at(6, [176.9, 199.9]), Some(0));
        assert_eq!(tab_at(6, [177.0, 180.0]), None);
        assert_eq!(tab_at(6, [180.0, 180.0]), None);
        assert_eq!(tab_at(6, [196.0, 180.0]), Some(1));
        assert_eq!(tab_at(6, [600.0, 190.0]), Some(5));
        assert_eq!(tab_at(3, [600.0, 190.0]), None);
        assert_eq!(tab_at(6, [600.0, 200.0]), None);
        assert_eq!(tab_at(6, [600.0, 172.0]), None);
        assert!(close(tab_fit(60.0, 30.0), 1.0) && close(tab_fit(30.0, 71.0), 1.0));
        assert!(close(tab_fit(142.0, 40.0), 0.5) && close(tab_fit(0.0, 0.0), 1.0));
    }

    #[test]
    fn slot_grid() {
        let g = grid();
        assert!(close(g.slot, 211.0 / 4.42));
        assert!(close(g.px, (585.0 - 211.0 / 4.42) / 10.0));
        assert!(close(g.py, (211.0 - 211.0 / 4.42) / 3.0));
        assert!(same(slot(&g, 0), [87.0, 223.0, 87.0 + g.slot, 223.0 + g.slot]));
        let r12 = slot(&g, 12);
        assert!(same(r12, [87.0 + g.px, 223.0 + g.py, 87.0 + g.px + g.slot, 223.0 + g.py + g.slot]));
        let r43 = slot(&g, 43);
        assert!(close(r43.x1, 672.0) && close(r43.y1, 434.0));
        assert_eq!(slot_at(&g, [87.0, 223.0]), Some(0));
        assert_eq!(slot_at(&g, [100.0, 240.0]), Some(0));
        assert_eq!(slot_at(&g, [137.0, 240.0]), None);
        assert_eq!(slot_at(&g, [r12.x0 + 1.0, r12.y0 + 1.0]), Some(12));
        assert_eq!(slot_at(&g, [671.5, 433.5]), Some(43));
        assert_eq!(slot_at(&g, [672.0, 433.0]), None);
        assert_eq!(slot_at(&g, [86.0, 240.0]), None);
        assert_eq!(slot_at(&g, [100.0, 440.0]), None);
    }

    #[test]
    fn scrolling() {
        assert_eq!([0, 22, 44, 45, 92, 699].map(max_scroll), [0, 0, 0, 1, 5, 60]);
        assert_eq!([clamp_scroll(7, 5), clamp_scroll(-2, 5), clamp_scroll(3, 0)], [5, 0, 0]);
        assert_eq!(wheel(2, 120, 5), 1);
        assert_eq!(wheel(2, -120, 5), 3);
        assert_eq!(wheel(2, 240, 5), 1);
        assert_eq!(wheel(0, 120, 5), 0);
        assert_eq!(wheel(5, -120, 5), 5);
        assert_eq!(wheel(0, -120, 0), 0);
        assert_eq!(wheel(3, 0, 5), 3);
    }

    #[test]
    fn scroll_bar() {
        let (th, ty) = thumb(0, 5);
        assert!(close(th, 92.0) && close(ty, 225.0));
        assert!(close(thumb(5, 5).1, 340.0));
        let (th, ty) = thumb(60, 60);
        assert!(close(th, 24.0) && close(ty, 408.0));
        assert!(close(thumb(30, 60).1, 225.0 + 183.0 * 0.5));
        assert!(same(bar_hit(), [671.0, 225.0, 684.0, 432.0]));
        assert_eq!(bar_row(271.0, 5), 0);
        assert_eq!(bar_row(386.0, 5), 5);
        assert_eq!(bar_row(328.5, 5), 3);
        assert_eq!(bar_row(317.0, 5), 2);
        assert_eq!(bar_row(0.0, 5), 0);
        assert_eq!(bar_row(1000.0, 5), 5);
        assert_eq!(bar_row(237.0 + 91.5, 60), 30);
    }

    #[test]
    fn texts() {
        let s = opened(INFO);
        assert_eq!(tip(&s, &prize(2, 12214, 3, "Convex Mirror")), "[Rare] 3x Convex Mirror");
        assert_eq!(tip(&s, &prize(2, 1000335, 1, "HD Etherium")), "[Rare] HD Etherium");
        assert_eq!(tip(&s, &prize(4, 0, 50, "50 Quest Points")), "[Quest Points] 50 Quest Points");
        assert_eq!(tip(&s, &prize(5, -1, 1, MYSTERY_NAME)), "[Costume] A gacha-exclusive costume (a surprise until won)");
        assert_eq!(tip(&s, &prize(9, 607, 1, "Yggdrasil Berry")), "[] Yggdrasil Berry");
        assert_eq!(amount(&prize(0, 607, 3, "")), "x3");
        assert_eq!(amount(&prize(0, 607, 1, "")), "");
        assert_eq!(amount(&prize(4, 0, 50, "")), "50");
        assert_eq!(amount(&prize(5, -1, 1, "")), "");
    }
}
