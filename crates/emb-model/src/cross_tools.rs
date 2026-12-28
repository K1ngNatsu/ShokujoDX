//! Drawing on the grid of a cross stitch (P34 Milestone 4, ADR 0366): the
//! cells of a line, a box and an ellipse, a flood fill, the outline of an area
//! in backstitch, blocks that copy, turn and mirror, text, and the lock of a
//! color.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::cross::{Cell, Corner, CrossStitch, Line, Part};
use crate::{Design, ObjectId, ObjectKind, Thread, ThreadId};

/// A cell of the grid: column and row.
pub type At = (i32, i32);

/// A side of a shape that is longer than this is a slip of the mouse.
pub const MAX_SIDE: i32 = 1000;

/// The cells of a box or an ellipse over two corners, in order.
fn corners(a: At, b: At) -> (At, At) {
    let limit = |v: i32, from: i32| v.clamp(from.saturating_sub(MAX_SIDE), from.saturating_add(MAX_SIDE));
    let b = (limit(b.0, a.0), limit(b.1, a.1));
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}

/// The cells of a line, one in each column or in each row.
pub fn line(a: At, b: At) -> Vec<At> {
    let (dx, dy) = (i64::from(b.0) - i64::from(a.0), i64::from(b.1) - i64::from(a.1));
    let n = dx.abs().max(dy.abs()).min(i64::from(MAX_SIDE));
    if n == 0 {
        return vec![a];
    }
    let at = |k: i64, d: i64| (2 * k * d + n).div_euclid(2 * n) as i32;
    let long = dx.abs().max(dy.abs());
    let (dx, dy) = (dx * n / long, dy * n / long);
    (0..=n).map(|k| (a.0 + at(k, dx), a.1 + at(k, dy))).collect()
}

/// The cells of a box: all, or the ones at its edge.
pub fn rect(a: At, b: At, filled: bool) -> Vec<At> {
    let (p, q) = corners(a, b);
    (p.1..=q.1)
        .flat_map(|r| (p.0..=q.0).map(move |c| (c, r)))
        .filter(|&(c, r)| filled || c == p.0 || c == q.0 || r == p.1 || r == q.1)
        .collect()
}

/// The cells of an ellipse in the box of two corners: all, or the ones at its
/// edge. It is the same in each quarter.
pub fn ellipse(a: At, b: At, filled: bool) -> Vec<At> {
    let (p, q) = corners(a, b);
    let (w, h) = (f64::from(q.0 - p.0 + 1), f64::from(q.1 - p.1 + 1));
    // The columns of a row whose middles are inside: from `i` to its mirror.
    let first = |r: i32| -> i32 {
        // The middle row, or the two middle rows, go to the sides of the box.
        if (2 * (r - p.1) + 1 - (q.1 - p.1 + 1)).abs() <= 1 {
            return 0;
        }
        let y = (2.0 * f64::from(r - p.1) + 1.0 - h) / h;
        let half = (1.0 - y * y).max(0.0).sqrt() * w / 2.0;
        let i = (w / 2.0 - half - 0.5).ceil().max(0.0) as i32;
        i.min((q.0 - p.0) / 2)
    };
    let inside = |c: i32, r: i32| {
        r >= p.1 && r <= q.1 && {
            let i = first(r);
            c >= p.0 + i && c <= q.0 - i
        }
    };
    (p.1..=q.1)
        .flat_map(|r| (p.0 + first(r)..=q.0 - first(r)).map(move |c| (c, r)))
        .filter(|&(c, r)| filled || !(inside(c - 1, r) && inside(c + 1, r) && inside(c, r - 1) && inside(c, r + 1)))
        .collect()
}

/// The backstitch lines round the cells, one for each straight side.
pub fn outline(cells: &[At]) -> Vec<Line> {
    let set: HashSet<At> = cells.iter().copied().collect();
    // The sides of the cells with nothing on the other side: the line it is
    // on, and its place on that line.
    let mut across: BTreeSet<At> = BTreeSet::new();
    let mut down: BTreeSet<At> = BTreeSet::new();
    for &(c, r) in &set {
        for (side, other) in [(r, (c, r - 1)), (r + 1, (c, r + 1))] {
            if !set.contains(&other) {
                across.insert((side, c));
            }
        }
        for (side, other) in [(c, (c - 1, r)), (c + 1, (c + 1, r))] {
            if !set.contains(&other) {
                down.insert((side, r));
            }
        }
    }
    let mut out = Vec::new();
    for (sides, turn) in [(across, false), (down, true)] {
        let mut run: Option<(i32, i32, i32)> = None;
        let mut end = |r: Option<(i32, i32, i32)>| {
            if let Some((on, a, b)) = r {
                let p = |x: i32| if turn { [2 * on, 2 * x] } else { [2 * x, 2 * on] };
                out.push([p(a), p(b + 1)]);
            }
        };
        for (on, k) in sides {
            match &mut run {
                Some((o, _, b)) if *o == on && *b + 1 == k => *b = k,
                _ => {
                    end(run.take());
                    run = Some((on, k, k));
                }
            }
        }
        end(run.take());
    }
    out
}

/// Why a flood fill does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoFlood {
    /// The empty area goes on to the outside.
    Open,
    /// The cell has a locked color.
    Locked,
}

/// The most cells of one flood fill.
const MAX_FLOOD: usize = 4_000_000;

/// The cells and the lines of a part of a grid, with their threads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    /// The size in cells.
    pub cols: i32,
    pub rows: i32,
    pub parts: Vec<BlockColor>,
}

/// What a block has of one color. The places are from its upper left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockColor {
    pub id: ThreadId,
    pub thread: Thread,
    pub cells: Vec<Cell>,
    pub lines: Vec<Line>,
}

/// The part after a change of its corners.
fn part_with(p: Part, to: impl Fn(Corner) -> Corner) -> Part {
    match p {
        Part::Full => Part::Full,
        Part::Quarter(c) => Part::Quarter(to(c)),
        Part::ThreeQuarter(c) => Part::ThreeQuarter(to(c)),
        // `/` goes from the bottom left to the top right.
        Part::HalfUp | Part::HalfDown => {
            let from = if p == Part::HalfUp {
                Corner::BottomLeft
            } else {
                Corner::TopLeft
            };
            match to(from) {
                Corner::BottomLeft | Corner::TopRight => Part::HalfUp,
                _ => Part::HalfDown,
            }
        }
    }
}

impl Block {
    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(|p| p.cells.is_empty() && p.lines.is_empty())
    }

    /// Each cell goes to `cell`, each corner to `corner` and each point of the
    /// half grid to `half`.
    fn mapped(&self, cell: impl Fn(At) -> At, corner: impl Fn(Corner) -> Corner, half: impl Fn(At) -> At) -> Block {
        let parts = (self.parts.iter())
            .map(|p| {
                let mut cells: Vec<Cell> = (p.cells.iter())
                    .map(|c| {
                        let (col, row) = cell((c.col, c.row));
                        Cell {
                            row,
                            col,
                            part: part_with(c.part, &corner),
                        }
                    })
                    .collect();
                cells.sort();
                let lines = (p.lines.iter())
                    .map(|l| {
                        l.map(|h| {
                            let (x, y) = half((h[0], h[1]));
                            [x, y]
                        })
                    })
                    .collect();
                BlockColor {
                    cells,
                    lines,
                    ..p.clone()
                }
            })
            .collect();
        Block { parts, ..self.clone() }
    }

    /// Left and right change sides.
    pub fn mirrored_across(&self) -> Block {
        let (w, w2) = (self.cols - 1, 2 * self.cols);
        self.mapped(
            |(c, r)| (w - c, r),
            |c| match c {
                Corner::TopLeft => Corner::TopRight,
                Corner::TopRight => Corner::TopLeft,
                Corner::BottomRight => Corner::BottomLeft,
                Corner::BottomLeft => Corner::BottomRight,
            },
            |(x, y)| (w2 - x, y),
        )
    }

    /// Top and bottom change sides.
    pub fn mirrored_down(&self) -> Block {
        let (h, h2) = (self.rows - 1, 2 * self.rows);
        self.mapped(
            |(c, r)| (c, h - r),
            |c| match c {
                Corner::TopLeft => Corner::BottomLeft,
                Corner::BottomLeft => Corner::TopLeft,
                Corner::TopRight => Corner::BottomRight,
                Corner::BottomRight => Corner::TopRight,
            },
            |(x, y)| (x, h2 - y),
        )
    }

    /// Turned by 90° clockwise.
    pub fn turned(&self) -> Block {
        let (h, h2) = (self.rows - 1, 2 * self.rows);
        let mut b = self.mapped(
            |(c, r)| (h - r, c),
            |c| match c {
                Corner::TopLeft => Corner::TopRight,
                Corner::TopRight => Corner::BottomRight,
                Corner::BottomRight => Corner::BottomLeft,
                Corner::BottomLeft => Corner::TopLeft,
            },
            |(x, y)| (h2 - y, x),
        );
        (b.cols, b.rows) = (self.rows, self.cols);
        b
    }
}

/// The cells of a text on the grid: each dot of a letter is `dot` × `dot`
/// cells. The first letter starts at column 0, and the top of the capitals is
/// row 0. The lines are 11 dots apart.
pub fn text_cells(text: &str, dot: i32) -> Vec<At> {
    let dot = dot.clamp(1, 20);
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate().take(100) {
        let l: String = l.chars().take(200).collect();
        for (c, r) in crate::pixel_font::line(&l).1 {
            let (c, r) = (c * dot, (r + 11 * i as i32) * dot);
            out.extend((0..dot * dot).map(|k| (c + k % dot, r + k / dot)));
        }
    }
    out
}

impl Design {
    /// All cross-stitch objects on the grid with their threads, also the
    /// locked ones, in the sew order.
    fn crosses_on<'a>(
        &'a self,
        grid: &'a CrossStitch,
    ) -> impl Iterator<Item = (ObjectId, ThreadId, bool, &'a CrossStitch)> {
        self.objects().iter().filter_map(move |o| match &o.kind {
            ObjectKind::CrossStitch(x) if x.same_grid(grid) => Some((o.id, o.thread, o.locked, x.as_ref())),
            _ => None,
        })
    }

    /// The colors on the grid in the sew order, and `true` for a locked one.
    pub fn cross_colors(&self, grid: &CrossStitch) -> Vec<(ThreadId, bool)> {
        let mut out: Vec<(ThreadId, bool)> = Vec::new();
        for (_, t, locked, _) in self.crosses_on(grid) {
            match out.iter_mut().find(|(id, _)| *id == t) {
                // A color with an open object can change.
                Some((_, l)) => *l &= locked,
                None => out.push((t, locked)),
            }
        }
        out
    }

    /// Locks or opens all cells of a color on the grid. Returns `true` if one
    /// changed.
    pub fn lock_cross_color(&mut self, grid: &CrossStitch, thread: ThreadId, on: bool) -> bool {
        let ids: Vec<ObjectId> = (self.crosses_on(grid))
            .filter(|(_, t, locked, _)| *t == thread && *locked != on)
            .map(|x| x.0)
            .collect();
        for id in &ids {
            if let Some(o) = self.object_mut(*id) {
                o.locked = on;
            }
        }
        !ids.is_empty()
    }

    /// The cells of the grid that a locked object has.
    pub fn cross_locked_cells(&self, grid: &CrossStitch) -> HashSet<At> {
        (self.crosses_on(grid))
            .filter(|x| x.2)
            .flat_map(|x| x.3.cells.iter().map(|c| (c.col, c.row)))
            .collect()
    }

    /// The cells that are one area with `start`: all of the same color and part,
    /// or empty ones with cells or backstitch lines all round.
    pub fn cross_flood(&self, grid: &CrossStitch, start: At) -> Result<Vec<At>, NoFlood> {
        let mut has: HashMap<At, (ThreadId, Part, bool)> = HashMap::new();
        // The sides of the cells that a line covers: the upper side and the
        // left side of a cell.
        let (mut top, mut left): (HashSet<At>, HashSet<At>) = Default::default();
        let mut edge: Option<(At, At)> = None;
        let mut grow = |c: i32, r: i32| {
            edge = Some(match edge {
                None => ((c, r), (c, r)),
                Some((a, b)) => ((a.0.min(c), a.1.min(r)), (b.0.max(c), b.1.max(r))),
            });
        };
        for (_, t, locked, x) in self.crosses_on(grid) {
            for c in &x.cells {
                has.insert((c.col, c.row), (t, c.part, locked));
                grow(c.col, c.row);
            }
            for [a, b] in &x.lines {
                let on = |v: i32| v % 2 == 0;
                if a[1] == b[1] && on(a[1]) {
                    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
                    let row = a[1] / 2;
                    // Only whole sides: a line of half a cell leaves a gap.
                    for c in (x0 + 1).div_euclid(2)..x1.div_euclid(2) {
                        top.insert((c, row));
                        grow(c, row);
                        grow(c, row - 1);
                    }
                } else if a[0] == b[0] && on(a[0]) {
                    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
                    let col = a[0] / 2;
                    for r in (y0 + 1).div_euclid(2)..y1.div_euclid(2) {
                        left.insert((col, r));
                        grow(col, r);
                        grow(col - 1, r);
                    }
                }
            }
        }
        let same = |p: &At| has.get(p).map(|(t, part, _)| (*t, *part));
        let want = same(&start);
        if has.get(&start).is_some_and(|h| h.2) {
            return Err(NoFlood::Locked);
        }
        let Some((lo, hi)) = edge else {
            return Err(NoFlood::Open);
        };
        let mut seen: HashSet<At> = HashSet::from([start]);
        let mut todo = vec![start];
        let mut out = Vec::new();
        while let Some((c, r)) = todo.pop() {
            if want.is_none() && (c < lo.0 || r < lo.1 || c > hi.0 || r > hi.1) || out.len() > MAX_FLOOD {
                return Err(NoFlood::Open);
            }
            out.push((c, r));
            for (next, wall) in [
                ((c - 1, r), left.contains(&(c, r))),
                ((c + 1, r), left.contains(&(c + 1, r))),
                ((c, r - 1), top.contains(&(c, r))),
                ((c, r + 1), top.contains(&(c, r + 1))),
            ] {
                if !wall && same(&next) == want && seen.insert(next) {
                    todo.push(next);
                }
            }
        }
        out.sort_by_key(|&(c, r)| (r, c));
        Ok(out)
    }

    /// The cells and the lines of the grid in the box of two cells. A line
    /// needs both ends in the box. `all`: also the ones of locked colors.
    pub fn cross_block(&self, grid: &CrossStitch, a: At, b: At, all: bool) -> Block {
        let (p, q) = corners(a, b);
        let mut out = Block {
            cols: q.0 - p.0 + 1,
            rows: q.1 - p.1 + 1,
            parts: Vec::new(),
        };
        for (_, t, _, x) in self.crosses_on(grid).filter(|x| all || !x.2) {
            let cells: Vec<Cell> = (x.cells.iter())
                .filter(|c| c.col >= p.0 && c.col <= q.0 && c.row >= p.1 && c.row <= q.1)
                .map(|c| Cell {
                    row: c.row - p.1,
                    col: c.col - p.0,
                    part: c.part,
                })
                .collect();
            let lines: Vec<Line> = (x.lines.iter())
                .map(|l| l.map(|h| [h[0] - 2 * p.0, h[1] - 2 * p.1]))
                .filter(|l| {
                    (l.iter()).all(|h| (0..=2 * out.cols).contains(&h[0]) && (0..=2 * out.rows).contains(&h[1]))
                })
                .collect();
            let Some(thread) = self.thread(t) else { continue };
            if cells.is_empty() && lines.is_empty() {
                continue;
            }
            match out.parts.iter_mut().find(|k| k.id == t) {
                Some(k) => {
                    k.cells.extend(cells);
                    k.lines.extend(lines);
                }
                None => out.parts.push(BlockColor {
                    id: t,
                    thread: thread.clone(),
                    cells,
                    lines,
                }),
            }
        }
        out
    }

    /// Takes the cells and the lines out of the box of two cells, but not the
    /// locked ones. Returns `true` if one went.
    pub fn cross_clear_block(&mut self, grid: &CrossStitch, a: At, b: At) -> bool {
        let changed = self.cross_empty_block(grid, a, b);
        self.cross_drop_empty(grid);
        changed
    }

    /// Puts `block` in the place of the open cells of the box of `a` and `b`,
    /// with its upper left cell at `at`. The objects keep their names and their
    /// settings. `None`: a locked color is in the way.
    pub fn cross_replace_block(
        &mut self,
        grid: &CrossStitch,
        a: At,
        b: At,
        block: &Block,
        at: At,
    ) -> Option<Vec<ObjectId>> {
        let locked = self.cross_locked_cells(grid);
        let hits = |c: &Cell| locked.contains(&(c.col.saturating_add(at.0), c.row.saturating_add(at.1)));
        if !locked.is_empty() && block.parts.iter().flat_map(|p| &p.cells).any(hits) {
            return None;
        }
        self.cross_empty_block(grid, a, b);
        let ids = self.cross_place(grid, block, at);
        self.cross_drop_empty(grid);
        Some(ids)
    }

    fn cross_drop_empty(&mut self, grid: &CrossStitch) {
        let empty: Vec<ObjectId> = (self.crosses_on(grid))
            .filter(|x| !x.2 && x.3.is_empty())
            .map(|x| x.0)
            .collect();
        for id in empty {
            self.remove_object(id);
        }
    }

    fn cross_empty_block(&mut self, grid: &CrossStitch, a: At, b: At) -> bool {
        let (p, q) = corners(a, b);
        let ids = self.cross_objects_on(grid);
        let mut changed = false;
        for id in ids {
            let Some(ObjectKind::CrossStitch(x)) = self.object(id).map(|o| &o.kind) else {
                continue;
            };
            let mut n = x.clone();
            n.cells
                .retain(|c| c.col < p.0 || c.col > q.0 || c.row < p.1 || c.row > q.1);
            n.lines.retain(|l| {
                !(l.iter()).all(|h| (2 * p.0..=2 * q.0 + 2).contains(&h[0]) && (2 * p.1..=2 * q.1 + 2).contains(&h[1]))
            });
            if n.cells.len() == x.cells.len() && n.lines.len() == x.lines.len() {
                continue;
            }
            changed = true;
            if let Some(o) = self.object_mut(id) {
                o.kind = ObjectKind::CrossStitch(n);
            }
        }
        changed
    }

    /// Puts a block on the grid with its upper left cell at `at`. Cells with a
    /// locked color stay. A color that this design does not have is added.
    /// Returns the objects that have the cells.
    pub fn cross_place(&mut self, grid: &CrossStitch, block: &Block, at: At) -> Vec<ObjectId> {
        let mut out = Vec::new();
        for p in &block.parts {
            let like = |t: &Thread| t.color == p.thread.color && t.name == p.thread.name && t.code == p.thread.code;
            let thread = if self.thread(p.id).is_some_and(like) {
                p.id
            } else {
                let there = self.threads.iter().find(|t| like(t)).map(|t| t.id);
                there.unwrap_or_else(|| {
                    let id = self.add_thread(p.thread.name.clone(), p.thread.color);
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == id) {
                        *t = Thread { id, ..p.thread.clone() };
                    }
                    id
                })
            };
            let cells: Vec<(i32, i32, Part)> = (p.cells.iter())
                .map(|c| (c.col.saturating_add(at.0), c.row.saturating_add(at.1), c.part))
                .collect();
            let mut ids: Vec<ObjectId> = self.cross_paint(grid, thread, &cells).into_iter().collect();
            for l in &p.lines {
                let [a, b] = l.map(|h| [h[0].saturating_add(2 * at.0), h[1].saturating_add(2 * at.1)]);
                ids.extend(self.cross_add_line(grid, thread, a, b));
            }
            for id in ids {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        // A later color can take all cells of an earlier one.
        out.retain(|id| self.object(*id).is_some());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgb;
    use emb_geom::Point;

    fn picture(cells: &[At]) -> Vec<String> {
        let (w, h) = cells.iter().fold((0, 0), |m, c| (m.0.max(c.0), m.1.max(c.1)));
        let set: HashSet<At> = cells.iter().copied().collect();
        assert_eq!(set.len(), cells.len(), "each cell one time");
        let mark = |c, r| if set.contains(&(c, r)) { '#' } else { '.' };
        (0..=h).map(|r| (0..=w).map(|c| mark(c, r)).collect()).collect()
    }

    #[test]
    fn shapes_on_the_grid() {
        assert_eq!(picture(&line((0, 0), (5, 2))), ["##....", "..##..", "....##"]);
        assert_eq!(line((3, 3), (3, 3)), [(3, 3)]);
        assert_eq!(line((0, 4), (0, 0)).len(), 5);
        assert_eq!(picture(&rect((3, 2), (0, 0), false)), ["####", "#..#", "####"]);
        assert_eq!(rect((0, 0), (3, 2), true).len(), 12);
        assert_eq!(
            picture(&ellipse((0, 0), (6, 6), false)),
            [
                "..###..", ".#...#.", "#.....#", "#.....#", "#.....#", ".#...#.", "..###.."
            ]
        );
        assert_eq!(picture(&ellipse((0, 0), (4, 2), true)), [".###.", "#####", ".###."]);
        for (a, b) in [
            ((0, 0), (0, 0)),
            ((0, 0), (0, 5)),
            ((0, 0), (9, 1)),
            ((-3, 2), (17, 30)),
        ] {
            let (all, edge) = (ellipse(a, b, true), ellipse(a, b, false));
            assert!(edge.iter().all(|c| all.contains(c)));
            // Each side of the box has a cell, and a mirror changes nothing.
            for side in [
                all.iter().map(|c| c.0).min() == Some(a.0),
                all.iter().map(|c| c.0).max() == Some(b.0),
                all.iter().map(|c| c.1).min() == Some(a.1),
                all.iter().map(|c| c.1).max() == Some(b.1),
            ] {
                assert!(side, "{a:?} {b:?}");
            }
            let set: HashSet<At> = all.iter().copied().collect();
            assert!(
                (all.iter()).all(|c| set.contains(&(a.0 + b.0 - c.0, c.1)) && set.contains(&(c.0, a.1 + b.1 - c.1)))
            );
        }
        // A slip of the mouse does not fill the memory.
        assert!(rect((0, 0), (i32::MAX, i32::MIN), false).len() < 5000);
        assert!(line((i32::MIN, 0), (i32::MAX, 5)).len() < 5000);
    }

    #[test]
    fn an_outline_goes_round_each_area_and_hole() {
        let ring = rect((0, 0), (3, 3), false);
        let mut lines = outline(&ring);
        lines.sort();
        assert_eq!(lines.len(), 8, "four sides, and four of the hole: {lines:?}");
        assert!(lines.contains(&[[0, 0], [8, 0]]) && lines.contains(&[[2, 2], [2, 6]]));
        assert!(outline(&[]).is_empty());
    }

    fn design() -> (Design, CrossStitch, ThreadId, ThreadId) {
        let mut d = Design::new("t");
        let a = d.add_thread("Red", Rgb(200, 0, 0));
        let b = d.add_thread("Blue", Rgb(0, 0, 200));
        (d, CrossStitch::new(Point::ZERO, 2.0), a, b)
    }

    fn full(cells: &[At]) -> Vec<(i32, i32, Part)> {
        cells.iter().map(|&(c, r)| (c, r, Part::Full)).collect()
    }

    #[test]
    fn a_flood_stays_in_its_area() {
        let (mut d, g, red, _) = design();
        assert_eq!(d.cross_flood(&g, (0, 0)), Err(NoFlood::Open), "an empty grid");
        d.cross_paint(&g, red, &full(&rect((0, 0), (5, 4), false)));
        assert_eq!(d.cross_flood(&g, (2, 2)).unwrap().len(), 4 * 3);
        assert_eq!(d.cross_flood(&g, (9, 9)), Err(NoFlood::Open));
        // The ring itself is one area of one color.
        assert_eq!(d.cross_flood(&g, (0, 0)).unwrap().len(), 18);
        // A gap in the ring opens it, a corner does not.
        d.cross_erase(&g, &[(0, 0)]);
        assert!(d.cross_flood(&g, (2, 2)).is_ok());
        d.cross_erase(&g, &[(2, 0)]);
        assert_eq!(d.cross_flood(&g, (2, 2)), Err(NoFlood::Open));
        // Backstitch closes an area, too.
        let (mut d, g, ..) = design();
        let (red, blue) = (d.threads[0].id, d.threads[1].id);
        for [a, b] in outline(&rect((0, 0), (3, 2), true)) {
            d.cross_add_line(&g, blue, a, b);
        }
        assert_eq!(d.cross_flood(&g, (1, 1)).unwrap().len(), 12);
        assert_eq!(d.cross_flood(&g, (4, 1)), Err(NoFlood::Open));
        // A locked color does not change.
        d.cross_paint(&g, red, &full(&[(1, 1)]));
        d.lock_cross_color(&g, red, true);
        assert_eq!(d.cross_flood(&g, (1, 1)), Err(NoFlood::Locked));
        assert_eq!(d.cross_flood(&g, (0, 0)).unwrap().len(), 11);
    }

    #[test]
    fn a_locked_color_keeps_its_cells() {
        let (mut d, g, red, blue) = design();
        d.cross_paint(&g, red, &full(&rect((0, 0), (3, 0), true)));
        assert!(d.lock_cross_color(&g, red, true));
        assert!(!d.lock_cross_color(&g, red, true));
        assert_eq!(d.cross_colors(&g), [(red, true)]);
        d.cross_paint(&g, blue, &full(&rect((0, 0), (5, 0), true)));
        assert!(!d.cross_clear_block(&g, (0, 0), (3, 3)));
        assert!(!d.cross_erase(&g, &[(0, 0)]));
        let count = |d: &Design| -> Vec<usize> { (d.crosses_on(&g)).map(|x| x.3.cells.len()).collect() };
        assert_eq!(count(&d), [4, 2]);
        // All cells are locked: nothing changes, and no empty object comes.
        assert_eq!(d.cross_paint(&g, blue, &full(&[(1, 0)])), None);
        assert_eq!(d.cross_paint(&g, red, &full(&[(1, 0)])), None);
        assert_eq!(count(&d), [4, 2]);
        assert!(d.lock_cross_color(&g, red, false));
        d.cross_paint(&g, blue, &full(&[(1, 0)]));
        assert_eq!(count(&d), [3, 3]);
    }

    /// The legs of each part, seen in the design, go where the block goes.
    #[test]
    fn a_block_turns_and_mirrors_each_part() {
        let (mut d, g, red, blue) = design();
        for (i, p) in Part::all().into_iter().enumerate() {
            let t = if i % 2 == 0 { red } else { blue };
            d.cross_paint(&g, t, &[(i as i32 % 4, i as i32 / 4, p)]);
        }
        d.cross_add_line(&g, red, [0, 1], [3, 6]);
        d.cross_add_line(&g, red, [0, 0], [20, 0]);
        let b = d.cross_block(&g, (3, 2), (0, 0), true);
        assert_eq!((b.cols, b.rows, b.parts.len()), (4, 3, 2));
        assert_eq!(
            b.parts[0].lines,
            [[[0, 1], [3, 6]]],
            "the long line goes out of the box"
        );
        type Legs = BTreeSet<Vec<(i64, i64)>>;
        let legs = |b: &Block, to: &dyn Fn(f64, f64) -> (f64, f64)| -> Legs {
            let mut out = Legs::new();
            for p in &b.parts {
                let mut add = |a: (f64, f64), z: (f64, f64)| {
                    let mut l: Vec<(i64, i64)> = [a, z]
                        .map(|(x, y)| to(x, y))
                        .map(|(x, y)| ((x * 2.0) as i64, (y * 2.0) as i64))
                        .to_vec();
                    l.sort();
                    out.insert(l);
                };
                for c in &p.cells {
                    let (x, y) = (f64::from(c.col), f64::from(c.row));
                    for (a, z) in c.part.legs() {
                        add((x + a.0, y + a.1), (x + z.0, y + z.1));
                    }
                }
                for l in &p.lines {
                    let q = l.map(|h| (f64::from(h[0]) / 2.0, f64::from(h[1]) / 2.0));
                    add(q[0], q[1]);
                }
            }
            out
        };
        assert_eq!(
            legs(&b.mirrored_across(), &|x, y| (x, y)),
            legs(&b, &|x, y| (4.0 - x, y))
        );
        assert_eq!(legs(&b.mirrored_down(), &|x, y| (x, y)), legs(&b, &|x, y| (x, 3.0 - y)));
        assert_eq!(legs(&b.turned(), &|x, y| (x, y)), legs(&b, &|x, y| (3.0 - y, x)));
        let round = b.turned().turned().turned().turned();
        assert_eq!(legs(&round, &|x, y| (x, y)), legs(&b, &|x, y| (x, y)));
        // Placed again, it is the same block.
        d.cross_place(&g, &b, (10, -7));
        assert_eq!(
            legs(&d.cross_block(&g, (10, -7), (13, -5), true), &|x, y| (x, y)),
            legs(&b, &|x, y| (x, y))
        );
        // In another design, with its colors.
        let mut other = Design::new("o");
        other.add_thread("Green", Rgb(0, 200, 0));
        assert_eq!(other.cross_place(&g, &b, (0, 0)).len(), 2);
        assert_eq!(other.threads.len(), 3);
        assert_eq!(other.threads[1].color, Rgb(200, 0, 0));
        // A move keeps the object and its settings.
        let id = d.cross_objects_on(&g)[1];
        if let Some(ObjectKind::CrossStitch(x)) = d.object_mut(id).map(|o| &mut o.kind) {
            x.params.passes = 3;
        }
        let n = d.objects().len();
        d.cross_replace_block(&g, (10, -7), (13, -5), &b, (20, 20)).unwrap();
        d.cross_replace_block(&g, (0, 0), (3, 2), &b, (30, 20)).unwrap();
        assert_eq!(d.objects().len(), n);
        let passes = d.crosses_on(&g).find(|x| x.0 == id).map(|x| x.3.params.passes);
        assert_eq!(passes, Some(3));
        d.cross_place(&g, &b, (0, 0));
        assert!(d.cross_clear_block(&g, (0, 0), (3, 2)));
        assert_eq!(
            d.cross_block(&g, (0, 0), (3, 2), true),
            Block {
                cols: 4,
                rows: 3,
                parts: Vec::new()
            }
        );
    }

    #[test]
    fn text_on_the_grid() {
        assert_eq!(
            picture(&text_cells("Hi", 1)),
            [
                "#...#.#", "#...#..", "#...#.#", "#####.#", "#...#.#", "#...#.#", "#...#.#"
            ]
        );
        assert_eq!(text_cells("Hi", 3).len(), 9 * text_cells("Hi", 1).len());
        assert_eq!(text_cells("A\nA", 1).iter().map(|c| c.1).max(), Some(17));
        assert!(text_cells("", 1).is_empty() && !text_cells("A", -4).is_empty());
    }
}
