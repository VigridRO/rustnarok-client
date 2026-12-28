//! Walking to a place picked on the big minimap: the way there over the whole map, walked leg by leg, since the server
//! refuses a walk longer than 14 steps with something between (rathena's OFFICIAL_WALKPATH), or 17 without.
// ponytail: Vigrid's own; the real client has no such walk.

use rustnarok_client::map::Gat;

use crate::world::{find_path, find_trail, walk_counts};

/// How many steps are asked for at a time, and how few may be left before the next ones are.
const LEG: usize = 12;
const NEXT: usize = 6;
/// The most steps the server's own path to a leg's end may take.
const MOST: usize = 14;
/// How long an asked walk may take to begin, in ms, and how many times in a row one may come to nothing.
const PATIENCE_MS: u64 = 700;
const TRIES: u32 = 4;
/// How far from the way the player may be before it's looked for again.
const ASTRAY: i32 = 2;
/// How far from a place that can't be walked on the walk may end, and how far it stays from the warps on its way.
const AROUND: i32 = 15;
const BERTH: i32 = 2;

fn apart(a: [i32; 2], b: [i32; 2]) -> i32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
}

/// The way from `from` to `to`, or to the nearest cell to it that can be walked to, ending `within` cells of it. It keeps off
/// `warps`, except one it is meant to go to, unless there's no other way.
pub fn way(gat: &Gat, warps: &[[i32; 2]], from: [i32; 2], to: [i32; 2], within: i32) -> Option<Vec<[i32; 2]>> {
    let mut kept_off = Gat { width: gat.width, height: gat.height, cells: gat.cells.clone() };
    for warp in warps.iter().filter(|&&warp| apart(warp, to) > BERTH) {
        for y in warp[1] - BERTH..=warp[1] + BERTH {
            for x in warp[0] - BERTH..=warp[0] + BERTH {
                if gat.walkable([x, y]) && [x, y] != from {
                    kept_off.cells[y as usize * gat.width + x as usize].1 = 1;
                }
            }
        }
    }
    let nearest = |gat: &Gat| {
        let steps = walk_counts(gat, from);
        let near = (-AROUND..=AROUND).flat_map(|y| (-AROUND..=AROUND).map(move |x| [x, y]));
        near.filter_map(|[x, y]| {
            let cell = [to[0] + x, to[1] + y];
            steps(cell).map(|steps| (x * x + y * y, steps, cell))
        })
        .min()
    };
    let (off, any) = (nearest(&kept_off), nearest(gat)?);
    let (gat, goal) = off.filter(|off| off.0 <= any.0).map_or((gat, any.2), |off| (&kept_off, off.2));
    let mut path = find_trail(gat, from, goal)?;
    if let Some(end) = path.iter().position(|&cell| apart(cell, to) <= within) {
        path.truncate(end + 1);
    }
    Some(path)
}

/// Whether the server takes a walk from `from` to `to`: its search isn't the whole way's, and can go longer round.
pub fn taken(gat: &Gat, from: [i32; 2], to: [i32; 2]) -> bool {
    find_path(gat, from, to).is_some_and(|path| path.len() <= MOST)
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Wait,
    /// A walk to ask for: its cell, and where on the way that is (`Route::asked`).
    Walk([i32; 2], usize),
    Arrived,
    /// Off the way, or not getting on: look for it again.
    Astray,
}

pub struct Route {
    pub map: String,
    /// The place picked, and how near it is near enough.
    pub to: [i32; 2],
    pub within: i32,
    pub path: Vec<[i32; 2]>,
    /// How far along the way the player is.
    pub at: usize,
    /// The last walk asked for: to where on the way, from where, and when.
    asked: Option<(usize, usize, u64)>,
    tries: u32,
    /// How many times the way was looked for again.
    pub again: u32,
}

impl Route {
    pub fn new(map: String, to: [i32; 2], within: i32, path: Vec<[i32; 2]>) -> Self {
        Self { map, to, within, path, at: 0, asked: None, tries: 0, again: 0 }
    }

    /// The cells still to walk.
    pub fn left(&self) -> &[[i32; 2]] {
        self.path.get(self.at..).unwrap_or_default()
    }

    pub fn asked(&mut self, end: usize, now: u64) {
        self.asked = Some((end, self.at, now));
    }

    /// What to do with the player on `cell` at `now` (ms). `taken`: whether the server takes a walk to a cell from there.
    pub fn step(&mut self, cell: [i32; 2], moving: bool, now: u64, taken: impl Fn([i32; 2]) -> bool) -> Step {
        let Some(last) = self.path.len().checked_sub(1) else { return Step::Arrived };
        let ahead = self.path.iter().enumerate().skip(self.at).take(3 * LEG);
        let Some((off, at)) = ahead.map(|(n, &on)| (apart(on, cell), n)).min() else { return Step::Astray };
        if off > ASTRAY {
            return Step::Astray;
        }
        self.at = at;
        if at == last && off == 0 {
            return Step::Arrived;
        }
        if let Some((end, from, when)) = self.asked {
            if at > from {
                self.tries = 0;
            }
            if moving && (end == last || end > at + NEXT) || !moving && now < when + PATIENCE_MS {
                return Step::Wait;
            }
            if !moving && at <= from {
                self.tries += 1;
                if self.tries >= TRIES {
                    return Step::Astray;
                }
            }
        }
        // One that came to nothing is asked again half as long.
        let farthest = (at + (LEG >> self.tries)).min(last);
        let end = (at + 1..=farthest).rev().find(|&end| taken(self.path[end])).unwrap_or((at + 1).min(last));
        Step::Walk(self.path[end], end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map of open cells but for `walls`.
    fn open(side: usize, walls: impl Fn(i32, i32) -> bool) -> Gat {
        let cells = (0..side * side).map(|n| ([0.0; 4], u8::from(walls((n % side) as i32, (n / side) as i32)))).collect();
        Gat { width: side, height: side, cells }
    }

    #[test]
    fn walks_a_long_way_leg_by_leg() {
        let gat = open(80, |x, y| x == 40 && y != 70);
        let path = way(&gat, &[], [5, 5], [75, 5], 0).unwrap();
        assert!(path.contains(&[40, 70]) && path.last() == Some(&[75, 5]));
        let mut route = Route::new("a".into(), [75, 5], 0, path.clone());
        let (mut legs, mut now) = (0, 0);
        let mut goal = 0;
        for on in 0..path.len() {
            now += 150;
            match route.step(path[on], on > 0, now, |cell| taken(&gat, path[on], cell)) {
                Step::Walk(cell, end) => {
                    // No leg is longer than the server takes, and the next is asked for before this one ends.
                    assert!(end - on <= LEG && cell == path[end] && (on == 0 || goal > on));
                    (legs, goal) = (legs + 1, end);
                    route.asked(end, now);
                }
                Step::Wait => assert!(goal > on),
                Step::Arrived => assert_eq!(on, path.len() - 1),
                Step::Astray => panic!("astray at {on}"),
            }
        }
        assert!(legs > 5 && route.left() == [[75, 5]]);
    }

    #[test]
    fn a_walk_that_comes_to_nothing_is_asked_again_and_then_given_up() {
        let path: Vec<_> = (0..30).map(|x| [x, 0]).collect();
        let mut route = Route::new("a".into(), [29, 0], 0, path);
        assert_eq!(route.step([0, 0], false, 0, |_| true), Step::Walk([12, 0], 12));
        route.asked(12, 0);
        assert_eq!(route.step([0, 0], false, 100, |_| true), Step::Wait);
        for (n, end) in [(1, 6), (2, 3), (3, 1)] {
            assert_eq!(route.step([0, 0], false, 1000 * n, |_| true), Step::Walk([end, 0], end as usize));
            route.asked(end as usize, 1000 * n);
        }
        assert_eq!(route.step([0, 0], false, 9000, |_| true), Step::Astray);
        // No farther than the server takes.
        let path: Vec<_> = (0..30).map(|x| [x, 0]).collect();
        assert_eq!(Route::new("a".into(), [29, 0], 0, path).step([0, 0], false, 0, |cell| cell[0] < 9), Step::Walk([8, 0], 8));
        // Knocked away from it.
        assert_eq!(Route::new("a".into(), [5, 0], 0, vec![[0, 0], [1, 0]]).step([0, 9], false, 0, |_| true), Step::Astray);
    }

    #[test]
    fn ends_beside_what_cant_be_walked_on_and_goes_round_warps() {
        // Water from x 50 on: the shore nearest to the click.
        let sea = open(80, |x, _| x >= 50);
        assert_eq!(way(&sea, &[], [5, 5], [58, 20], 0).unwrap().last(), Some(&[49, 20]));
        assert_eq!(way(&sea, &[], [5, 5], [75, 20], 0), None);
        // Near enough to talk to somebody.
        assert_eq!(way(&sea, &[], [5, 5], [20, 5], 2).unwrap().last(), Some(&[18, 5]));
        // Round a warp on the way, into one that's picked, and through one there's no way round.
        let round = way(&sea, &[[20, 5]], [5, 5], [40, 5], 0).unwrap();
        assert!(round.iter().all(|&cell| apart(cell, [20, 5]) > BERTH));
        assert_eq!(way(&sea, &[[20, 5]], [5, 5], [20, 5], 0).unwrap().last(), Some(&[20, 5]));
        let pass = open(40, |x, y| x == 20 && y != 5);
        assert!(way(&pass, &[[20, 5]], [5, 5], [35, 5], 0).unwrap().contains(&[20, 5]));
    }
}
