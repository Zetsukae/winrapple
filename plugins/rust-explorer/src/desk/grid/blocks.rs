//! Room for the widgets: blocks of whole cells that the icons then leave alone (pure, tested). And which cell a saved
//! place gets.
use super::Grid;
use crate::desk_metrics;
use std::collections::HashSet;

type Cell = (i32, i32);

/// The cells a widget stands on, `rect` around them (left, top, right, bottom) and the size of one, in px from origin().
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Block {
    cells: Vec<Cell>,
    pub(crate) rect: [i32; 4],
    pub(crate) cell: (i32, i32),
}

impl Grid {
    /// The block of `cols` by `rows` cells with its corner on `c`, wholly on one monitor or not.
    fn block_at(&self, c: Cell, (cols, rows): (i32, i32)) -> Block {
        let a = self.area(c);
        let (x, y) = a.slot(c);
        let cells: Vec<Cell> = (0..cols * rows).map(|i| a.snap((x + i % cols * a.cx, y + i / cols * a.cy))).collect();
        let (first, last) = (cells[0], cells[cells.len() - 1]);
        Block { rect: [first.0, first.1, last.0 + a.cx, last.1 + a.cy], cell: (a.cx, a.cy), cells }
    }
    fn blocks(&self, size: (i32, i32), taken: &HashSet<Cell>) -> Vec<Block> {
        let free: HashSet<Cell> = self.cells.iter().filter(|c| !taken.contains(c)).copied().collect();
        self.cells.iter().map(|&c| self.block_at(c, size)).filter(|b| b.cells.iter().all(|c| free.contains(c))).collect()
    }
    /// The free block with its corner nearest to `want`.
    pub(crate) fn block(&self, want: Cell, size: (i32, i32), taken: &HashSet<Cell>) -> Option<Block> {
        let here = self.block_at(self.area(want).snap(want), size);
        if here.cells.iter().all(|c| self.cells.contains(c) && !taken.contains(c)) { return Some(here); }
        let off = |b: &Block| (i64::from(b.rect[0]) - i64::from(want.0)).pow(2) + (i64::from(b.rect[1]) - i64::from(want.1)).pow(2);
        self.blocks(size, taken).into_iter().min_by_key(off)
    }
    /// The corner for `b` in another size: it keeps the edges that are nearer to those of the screen.
    pub(crate) fn resized(&self, b: &Block, (cols, rows): (i32, i32)) -> Cell {
        let (a, r) = (self.area(b.cells[0]), b.rect);
        let keep = |near: i32, far: i32, low: i32, high: i32, long: i32| if near - low <= high - far { near } else { far - long };
        (keep(r[0], r[2], a.l, a.r, cols * a.cx), keep(r[1], r[3], a.t, a.b, rows * a.cy))
    }
    /// The first free block for a new widget: down the right edge of the primary monitor, then the next column.
    pub(crate) fn right_block(&self, size: (i32, i32), taken: &HashSet<Cell>) -> Option<Block> {
        self.blocks(size, taken).into_iter().filter(|b| self.areas[0].distance(b.cells[0]) == 0).min_by_key(|b| (-b.rect[2], b.rect[1]))
    }
    /// From here on no icon gets a cell of the block.
    pub(crate) fn hold(&mut self, b: &Block) {
        self.cells.retain(|c| !b.cells.contains(c));
        self.held.extend(&b.cells);
    }
    /// Restore saved positions while the work area settles (#2526). A partial row or column can keep
    /// its icon if half the cell still fits. Do not offer those places for new icons or drops.
    pub(crate) fn loose_cell(&self, p: Cell) -> Option<Cell> {
        let a = self.area(p);
        let (x, y) = a.snap(p);
        (a.distance((x, y)) == 0 && !self.held.contains(&(x, y)) && (self.cells.contains(&(x, y))
            || (i64::from(x) + i64::from(a.cx / 2) <= i64::from(a.r)
                && i64::from(y) + i64::from(a.cy / 2) <= i64::from(a.b)))).then_some((x, y))
    }
    /// A partial right column can still work, but a saved row must leave room for its label.
    pub(crate) fn visible_cell(&self, p: Cell, minimum: i32) -> Option<Cell> {
        self.loose_cell(p).filter(|&c| {
            let a = self.area(c);
            c.1.saturating_add(desk_metrics::scaled(minimum, a.scale)) <= a.b
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Area;
    use super::*;

    fn grid(w: i32, h: i32) -> Grid {
        Grid::new((0, 0), 48, vec![Area::new((0, 0, w, h), (100, 90), 1.0, 0)])
    }

    #[test]
    fn widgets_and_icons_never_share_a_cell() {
        let mut g = grid(1000, 540);
        let none = HashSet::new();
        for (size, corner) in [((2, 2), (800, 0)), ((2, 2), (800, 180)), ((4, 2), (600, 360)), ((2, 2), (600, 0))] {
            let b = g.right_block(size, &none).unwrap();
            assert_eq!((b.rect[0], b.rect[1]), corner);
            assert_eq!((b.rect[2], b.rect[3]), (corner.0 + size.0 * 100, corner.1 + size.1 * 90));
            g.hold(&b);
        }
        assert_eq!(g.cells.len(), 60 - 20);
        // a saved icon under a widget goes to the nearest cell beside it, a dropped one too
        assert_eq!((g.cell((900, 90)), g.loose_cell((900, 90))), (None, None));
        assert_eq!(g.fallback(&none, Some((600, 90))), (500, 90));
        // and home again when the widget is gone
        assert_eq!(grid(1000, 540).loose_cell((900, 90)), Some((900, 90)));
    }

    #[test]
    fn a_widget_looks_for_a_place_without_icons() {
        let g = grid(1000, 540);
        assert_eq!(g.block((310, 80), (2, 2), &HashSet::new()).unwrap().rect, [300, 90, 500, 270]);
        assert_eq!(g.block((310, 80), (2, 2), &[(400, 180)].into()).unwrap().rect, [300, 0, 500, 180]); // an icon in it
        assert_eq!(g.block((5000, 5000), (4, 2), &HashSet::new()).unwrap().rect, [600, 360, 1000, 540]); // whole, on the screen
        assert_eq!(g.block((0, 0), (2, 2), &g.cells.iter().copied().collect()), None);
        assert_eq!(grid(150, 90).right_block((2, 2), &HashSet::new()), None);
    }

    #[test]
    fn a_widget_grows_away_from_the_edge_of_the_screen_and_back() {
        let g = grid(1000, 540);
        for corner in [(800, 0), (0, 0), (800, 360), (0, 360)] {
            let small = g.block(corner, (2, 2), &HashSet::new()).unwrap();
            let large = g.block(g.resized(&small, (4, 4)), (4, 4), &HashSet::new()).unwrap();
            assert!(corner.0 >= large.rect[0] && corner.0 + 200 <= large.rect[2] && corner.1 >= large.rect[1] && corner.1 + 180 <= large.rect[3], "{:?}", large.rect);
            assert_eq!(g.resized(&large, (2, 2)), corner);
        }
    }

    #[test]
    fn the_narrower_last_column_counts() {
        let g = grid(1090, 540); // 90 px left at the right: an eleventh column, moved left by 10
        let b = g.right_block((2, 2), &HashSet::new()).unwrap();
        assert_eq!((b.rect, b.cells.len()), ([900, 0, 1090, 180], 4));
        assert_eq!(g.block((b.rect[0], b.rect[1]), (2, 2), &HashSet::new()), Some(b));
    }
}
