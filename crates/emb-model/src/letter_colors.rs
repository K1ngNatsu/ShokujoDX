//! Lettering in more than one thread (P27 Milestone 5, ADR 0297): a thread
//! for a letter ([`crate::LetterEdit::thread`]) and for the parts that a
//! font marks with a color ([`crate::PartTuning::color`]).
//!
//! [`color_blocks`] gives the order of the colors: the fewest color changes
//! for which two parts that overlap sew in the same order as with one
//! thread.

use std::collections::{HashMap, HashSet};

use emb_geom::{BBox, Point, region};
use serde::{Deserialize, Serialize};

use crate::{Letter, Lettering, ObjectKind, PartTuning, ThreadId};

/// The color number of the flourish ([`crate::Flourish`]) in
/// [`Lettering::part_threads`]. The numbers of a font are 1 to 99.
pub const FLOURISH_COLOR: u32 = 1000;
/// The color number of the underline.
pub const UNDERLINE_COLOR: u32 = 1001;
/// The largest color number of a font.
pub const MAX_FONT_COLOR: u32 = 99;

/// The thread of the parts with a color number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartThread {
    pub color: u32,
    pub thread: ThreadId,
}

/// Lettering that has only the letters of one thread of a lettering in more
/// threads ([`Lettering::color_pieces`], ADR 0297): the layout of the other
/// letters stays, but only those of this thread are there and sew, with the
/// thread of the object. The threads of the letters are only marks then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetterPiece {
    /// The thread of the object that the lettering was.
    pub own: ThreadId,
    /// The thread whose letters are here.
    pub thread: ThreadId,
}

/// The states that the search for the fewest color changes keeps in a step.
/// With more, it goes on with those that sewed the most. A long text keeps
/// fewer ([`STATE_UNITS`]), so that the plan stays quick.
const MAX_STATES: usize = 200;
/// The most pieces in all the states of a step, if there are more than 8
/// states.
const STATE_UNITS: usize = 20_000;

impl Lettering {
    /// The thread of the parts with color number `color` (0: no number).
    pub fn color_thread(&self, color: u32) -> Option<ThreadId> {
        self.marked_thread(color)
    }

    /// As [`Self::color_thread`], also in a [`LetterPiece`].
    fn marked_thread(&self, color: u32) -> Option<ThreadId> {
        self.part_threads
            .iter()
            .find(|p| color > 0 && p.color == color)
            .map(|p| p.thread)
    }

    /// Sets the thread of the parts with color number `color`. `None`: the
    /// thread of their letter.
    pub fn set_color_thread(&mut self, color: u32, thread: Option<ThreadId>) {
        self.part_threads.retain(|p| p.color != color);
        self.part_threads
            .extend(thread.map(|thread| PartThread { color, thread }));
        self.part_threads.sort_by_key(|p| p.color);
    }

    /// The thread of part `i` of `letter`: of its color number, else of the
    /// letter. `None`: the thread of the object.
    pub fn thread_of(&self, letter: &Letter, i: usize) -> Option<ThreadId> {
        self.piece.is_none().then(|| self.marked(letter, i)).flatten()
    }

    /// As [`Self::thread_of`], also in a [`LetterPiece`].
    fn marked(&self, letter: &Letter, i: usize) -> Option<ThreadId> {
        let tuned = letter.tuning.len() == letter.parts.len();
        let color = letter.tuning.get(i).filter(|_| tuned).map_or(0, |t| t.color);
        self.marked_thread(color)
            .or_else(|| self.edit(letter.index).and_then(|e| e.thread))
    }

    /// The letters (indexes into `letters`) in the sew order of the object,
    /// from a needle at `entry`.
    pub fn sew_sequence(&self, entry: Point) -> Vec<usize> {
        use crate::LetterOrder;
        let n = self.letters.len();
        if let Some(lines) = self.line_sequence() {
            // Line by line, each from its first letter on the side where it
            // starts (P27 Milestone 4). The letters of a line are in the order
            // of the text.
            let mut out = Vec::with_capacity(n);
            for (line, _) in lines {
                let of_line = (0..n).filter(|&i| self.letters[i].line == line);
                if self.sews_back(line) {
                    out.extend(of_line.rev());
                } else {
                    out.extend(of_line);
                }
            }
            return out;
        }
        match self.order {
            LetterOrder::Text | LetterOrder::RightToLeft => (0..n).collect(),
            LetterOrder::CenterOut => {
                let m = n / 2;
                (m..n).chain((0..m).rev()).collect()
            }
            LetterOrder::Closest => {
                // The nearest letter next, from each possible first letter; the
                // shortest route wins (from the needle, through the letters).
                let boxes: Vec<Option<BBox>> = self.letters.iter().map(letter_box).collect();
                let dist = |i: usize, p: Point| boxes[i].map_or(f64::MAX, |b| nearest_in(&b, p).distance(p));
                let route = |first: usize| -> (f64, Vec<usize>) {
                    let mut left: Vec<usize> = (0..n).filter(|&i| i != first).collect();
                    let mut out = vec![first];
                    let mut cost = dist(first, entry);
                    let mut at = boxes[first].map_or(entry, |b| b.center());
                    while !left.is_empty() {
                        let k = (0..left.len())
                            .min_by(|&a, &b| dist(left[a], at).total_cmp(&dist(left[b], at)))
                            .unwrap_or(0);
                        let i = left.remove(k);
                        cost += dist(i, at);
                        if let Some(b) = boxes[i] {
                            at = b.center();
                        }
                        out.push(i);
                    }
                    (cost, out)
                };
                (0..n)
                    .map(route)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, r)| r)
                    .unwrap_or_default()
            }
        }
    }

    /// The color numbers of the parts of the letters, in order.
    pub fn colors(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .letters
            .iter()
            .flat_map(|l| l.tuning.iter().map(|t| t.color))
            .filter(|&c| c > 0)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Each thread that the settings name, not the one of the object.
    pub fn named_threads(&self) -> impl Iterator<Item = ThreadId> + '_ {
        let letters = self.edits.iter().filter_map(|e| e.thread);
        letters
            .chain(self.part_threads.iter().map(|p| p.thread))
            .filter(|_| self.piece.is_none())
    }

    pub fn named_threads_mut(&mut self) -> impl Iterator<Item = &mut ThreadId> {
        let named = self.piece.is_none();
        let letters = self.edits.iter_mut().filter_map(|e| e.thread.as_mut());
        letters
            .chain(self.part_threads.iter_mut().map(|p| &mut p.thread))
            .filter(move |_| named)
    }

    /// The letters of the lettering in color blocks, for an object with the
    /// thread `own`. A block has its thread and its letters: only their
    /// parts with that thread, in the order of [`Lettering::letters`].
    /// `None`: one thread, and it is `own`. The order does not depend on the
    /// needle before the lettering, so all that counts or moves colors knows
    /// it without the stitches ([`crate::DesignObject::sew_threads`]).
    pub fn color_blocks(&self, own: ThreadId) -> Option<Vec<(ThreadId, Vec<Letter>)>> {
        if self.named_threads().all(|t| t == own) {
            return None;
        }
        self.blocks_of(own)
    }

    /// The lettering as one lettering for each thread, in the order in which
    /// they sew ([`LetterPiece`]). `None`: one thread, or a thread that must
    /// sew more than one time, because letters lie over each other.
    pub fn color_pieces(&self, own: ThreadId) -> Option<Vec<(ThreadId, Lettering)>> {
        let blocks = self.color_blocks(own)?;
        let twice = |k: usize| blocks[..k].iter().any(|b| b.0 == blocks[k].0);
        if blocks.len() < 2 || (0..blocks.len()).any(twice) {
            return None;
        }
        let one = |(thread, letters): (ThreadId, Vec<Letter>)| {
            let mut l = Lettering {
                letters: Vec::new(),
                ..self.clone()
            };
            l.letters = letters;
            l.piece = Some(LetterPiece { own, thread });
            (thread, l)
        };
        Some(blocks.into_iter().map(one).collect())
    }

    /// After a new layout of a [`LetterPiece`]: only its letters stay.
    pub(crate) fn keep_piece(&mut self) {
        let Some(piece) = self.piece else { return };
        if let Some(blocks) = self.blocks_of(piece.own) {
            let of_thread = blocks.into_iter().filter(|b| b.0 == piece.thread);
            self.letters = of_thread.flat_map(|b| b.1).collect();
        } else if piece.thread != piece.own {
            self.letters.clear();
        }
    }

    fn blocks_of(&self, own: ThreadId) -> Option<Vec<(ThreadId, Vec<Letter>)>> {
        let first = self.letters.first().and_then(letter_box).map(|b| b.center());
        let seq = self.sew_sequence(first.unwrap_or_default());
        // The pieces: the parts of a letter that sew one after the other
        // with one thread.
        struct Piece {
            letter: usize,
            thread: ThreadId,
            parts: Vec<usize>,
            areas: Vec<Area>,
        }
        let mut pieces: Vec<Piece> = Vec::new();
        for &li in &seq {
            let Some(letter) = self.letters.get(li) else { continue };
            let start = pieces.len();
            // The travel runs before a part: they go with it if the part
            // before them has the same thread.
            let mut travel: Vec<usize> = Vec::new();
            for (k, part) in letter.parts.iter().enumerate() {
                if letter.fixed
                    && matches!(part, ObjectKind::Running { .. })
                    && !letter.tuning.get(k).is_some_and(|t| t.stroke)
                {
                    travel.push(k);
                    continue;
                }
                let thread = self.marked(letter, k).unwrap_or(own);
                let same = pieces.len() > start && pieces.last().is_some_and(|p| p.thread == thread);
                if !same {
                    pieces.push(Piece {
                        letter: li,
                        thread,
                        parts: Vec::new(),
                        areas: Vec::new(),
                    });
                    travel.clear();
                }
                if let Some(p) = pieces.last_mut() {
                    p.parts.append(&mut travel);
                    p.parts.push(k);
                    p.areas.extend(Area::of(part));
                }
            }
        }
        if pieces.iter().all(|p| p.thread == own) {
            return None;
        }
        // The pieces that must sew before a piece: those before it that it
        // overlaps, of another thread.
        let before: Vec<Vec<usize>> = (0..pieces.len())
            .map(|i| {
                (0..i)
                    .filter(|&j| {
                        pieces[j].thread != pieces[i].thread
                            && pieces[i]
                                .areas
                                .iter()
                                .any(|a| pieces[j].areas.iter().any(|b| a.overlaps(b)))
                    })
                    .collect()
            })
            .collect();
        let mut threads = vec![own];
        for p in &pieces {
            if !threads.contains(&p.thread) {
                threads.push(p.thread);
            }
        }
        let color_of: Vec<usize> = pieces
            .iter()
            .map(|p| threads.iter().position(|t| *t == p.thread).unwrap_or(0))
            .collect();
        let blocks = fewest_blocks(&color_of, threads.len(), &before);
        let made = blocks.into_iter().map(|(color, units)| {
            // The parts of each letter in this block.
            let mut parts: Vec<(usize, Vec<usize>)> = Vec::new();
            for u in units {
                let p = &pieces[u];
                match parts.iter_mut().find(|x| x.0 == p.letter) {
                    Some(x) => x.1.extend(&p.parts),
                    None => parts.push((p.letter, p.parts.clone())),
                }
            }
            parts.sort_by_key(|x| x.0);
            let letters = parts
                .into_iter()
                .map(|(li, ks)| {
                    let l = &self.letters[li];
                    let tuned = l.tuning.len() == l.parts.len();
                    Letter {
                        parts: ks.iter().map(|&k| l.parts[k].clone()).collect(),
                        tuning: if tuned {
                            ks.iter().map(|&k| l.tuning[k].clone()).collect()
                        } else {
                            Vec::new()
                        },
                        ..l.clone()
                    }
                })
                .collect();
            (threads[color], letters)
        });
        Some(made.collect())
    }
}

/// The place of a letter in the text of a lettering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    index: usize,
    /// The number of its line, of its word in the line, and of the letter in
    /// the word.
    at: (usize, usize, usize),
    thread: Option<ThreadId>,
}

/// One thread for a letter, a word or a line (`None`: that of the object).
type Mark = Option<ThreadId>;

/// The length of a turn, if `list` has two or more different threads in turn
/// and starts again.
fn turn_of(list: &[Mark]) -> Option<usize> {
    let n = list.len();
    let again = |p: &usize| (*p..n).all(|k| list[k] == list[k - p]);
    let p = (1..n).find(again)?;
    (p > 1 && (0..p).all(|i| !list[..i].contains(&list[i]))).then_some(p)
}

/// The thread of number `k` of `list`: in turn if the list is a pattern
/// ([`turn_of`]); past its end, that of the object.
fn mark_at(list: &[Mark], k: usize) -> Mark {
    let k = turn_of(list).map_or(k, |p| k % p);
    list.get(k).copied().flatten()
}

/// The thread of all the marks, if they are the same.
fn all_one(marks: impl Iterator<Item = Mark>) -> Option<Mark> {
    let mut marks = marks;
    let first = marks.next()?;
    marks.all(|m| m == first).then_some(first)
}

impl Lettering {
    /// The letters with their places, in the order of the text.
    fn places(&self) -> Vec<Place> {
        let chars: Vec<char> = self.text.chars().collect();
        let mut letters: Vec<(usize, usize)> = (self.letters.iter())
            .filter(|x| !x.text.is_empty())
            .map(|x| (x.index, x.line))
            .collect();
        letters.sort_unstable();
        letters.dedup_by_key(|x| x.0);
        let mut out: Vec<Place> = Vec::with_capacity(letters.len());
        for (index, line) in letters {
            let at = match out.last() {
                Some(l) if l.at.0 == line => {
                    let between = chars.get(l.index..index).unwrap_or_default();
                    match between.iter().any(|c| c.is_whitespace()) {
                        true => (line, l.at.1 + 1, 0),
                        false => (line, l.at.1, l.at.2 + 1),
                    }
                }
                _ => (line, 0, 0),
            };
            let thread = self.edit(index).and_then(|e| e.thread);
            out.push(Place { index, at, thread });
        }
        out
    }

    /// Gives the letters the threads of the letters of `from` by their places,
    /// for another text in its place (a name of Team Names, ADR 0297): the
    /// first letter gets the thread of the first letter. A line or a word with
    /// one thread gives it to all of the line or the word. Threads in turn go
    /// on in turn. A letter at a place that `from` does not have gets the
    /// thread of the object. The letters of both must be laid out.
    pub fn take_threads_by_place(&mut self, from: &Lettering) {
        for e in &mut self.edits {
            e.thread = None;
        }
        let old = from.places();
        if old.iter().any(|p| p.thread.is_some()) {
            // The threads of the lines and of the words that have only one.
            let mut lines: Vec<Option<Mark>> = Vec::new();
            let mut words: Vec<((usize, usize), Option<Mark>)> = Vec::new();
            for p in &old {
                let of_line = old.iter().filter(|q| q.at.0 == p.at.0);
                if p.at.0 >= lines.len() {
                    lines.resize(p.at.0 + 1, Some(None));
                    lines[p.at.0] = all_one(of_line.clone().map(|q| q.thread));
                }
                if p.at.2 == 0 {
                    let of_word = of_line.filter(|q| q.at.1 == p.at.1);
                    words.push(((p.at.0, p.at.1), all_one(of_word.map(|q| q.thread))));
                }
            }
            let marks: Vec<Mark> = old.iter().map(|p| p.thread).collect();
            let of_lines: Option<Vec<Mark>> = lines.iter().copied().collect();
            let of_words: Option<Vec<Mark>> = words.iter().map(|w| w.1).collect();
            // Words of one letter are letters.
            let of_words = of_words.filter(|w| w.len() < old.len());
            let mut word = 0;
            let new = self.places();
            for (k, p) in new.iter().enumerate() {
                let (line, in_line, letter) = p.at;
                word += usize::from(k > 0 && letter == 0);
                let thread = if let Some(l) = of_lines.as_ref().filter(|l| l.len() > 1) {
                    mark_at(l, line)
                } else if let Some(w) = of_words.as_ref().filter(|w| turn_of(w).is_some()) {
                    mark_at(w, word)
                } else if turn_of(&marks).is_some() {
                    mark_at(&marks, k)
                } else if let Some(Some(one)) = lines.get(line) {
                    *one
                } else if let Some((_, Some(one))) = words.iter().find(|w| w.0 == (line, in_line)) {
                    *one
                } else {
                    old.iter().find(|q| q.at == p.at).and_then(|q| q.thread)
                };
                if thread.is_some() {
                    self.edit_mut(p.index).thread = thread;
                }
            }
        }
        self.prune_edits();
    }
}

/// The box of a letter.
pub fn letter_box(l: &Letter) -> Option<BBox> {
    l.parts.iter().filter_map(|p| p.control_bbox()).reduce(BBox::union)
}

/// The point of `b` nearest `p`.
pub fn nearest_in(b: &BBox, p: Point) -> Point {
    // Not `clamp`: a box from a damaged file can have no order.
    Point::new(p.x.max(b.min.x).min(b.max.x), p.y.max(b.min.y).min(b.max.y))
}

/// The colors of the objects `threads` as color numbers of the parts of a
/// letter of a font: the first one has the number 0 (the thread of the
/// letter), the others 1, 2, …
pub fn color_numbers(threads: &[ThreadId]) -> Vec<u32> {
    let mut seen: Vec<ThreadId> = Vec::new();
    threads
        .iter()
        .map(|t| match seen.iter().position(|s| s == t) {
            Some(k) => k as u32,
            None => {
                seen.push(*t);
                (seen.len() as u32 - 1).min(MAX_FONT_COLOR)
            }
        })
        .collect()
}

/// Puts the color numbers `colors` (one for each part) in `tuning`.
pub fn set_colors(tuning: &mut Vec<PartTuning>, colors: &[u32]) {
    if colors.iter().all(|&c| c == 0) && tuning.iter().all(|t| t.color == 0) {
        return;
    }
    tuning.resize(colors.len(), PartTuning::default());
    for (t, &c) in tuning.iter_mut().zip(colors) {
        t.color = c;
    }
}

/// The area of a part, as rings, with its box.
struct Area {
    rings: Vec<Vec<Point>>,
    bbox: BBox,
}

impl Area {
    fn of(k: &ObjectKind) -> Option<Area> {
        let rings: Vec<Vec<Point>> = match k {
            ObjectKind::Satin { geometry, .. } => {
                let (a, b) = (geometry.rail_a.flatten(0.1), geometry.rail_b.flatten(0.1));
                let (a, b) = (a.first()?, b.first()?);
                if a.closed && b.closed {
                    vec![a.points.clone(), b.points.clone()]
                } else {
                    vec![a.points.iter().chain(b.points.iter().rev()).copied().collect()]
                }
            }
            _ => k.paths().flat_map(|p| p.flatten(0.1)).map(|pl| pl.points).collect(),
        };
        let bbox = BBox::from_points(rings.iter().flatten().copied())?;
        Some(Area { rings, bbox })
    }

    fn contains(&self, p: Point) -> bool {
        self.rings.iter().filter(|r| region::ring_contains(r, p)).count() % 2 == 1
    }

    fn overlaps(&self, o: &Area) -> bool {
        if !self.bbox.intersects(&o.bbox) {
            return false;
        }
        let first_in = |a: &Area, b: &Area| {
            a.rings
                .iter()
                .any(|r| r.first().is_some_and(|p| b.bbox.contains(*p) && b.contains(*p)))
        };
        if first_in(self, o) || first_in(o, self) {
            return true;
        }
        // The edges that are in the box of the other area.
        let edges = |a: &Area, b: &BBox| -> Vec<(Point, Point)> {
            a.rings
                .iter()
                .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
                .filter(|(p, q)| BBox::from_points([*p, *q]).is_some_and(|e| e.intersects(b)))
                .collect()
        };
        let (a, b) = (edges(self, &o.bbox), edges(o, &self.bbox));
        a.iter()
            .any(|(p, q)| b.iter().any(|(r, s)| Point::crossing(*p, *q, *r, *s).is_some()))
    }
}

/// The units `0..color.len()` in blocks of one color (`colors` are there),
/// with the fewest blocks: `before[i]` are the units (all with a smaller
/// number) that sew before unit `i`. On a tie, the smaller colors are first.
pub fn fewest_blocks(color: &[usize], colors: usize, before: &[Vec<usize>]) -> Vec<(usize, Vec<usize>)> {
    struct State {
        done: Vec<bool>,
        left: usize,
        blocks: Vec<(usize, Vec<usize>)>,
    }
    let n = color.len();
    let mut states = vec![State {
        done: vec![false; n],
        left: n,
        blocks: Vec::new(),
    }];
    let most = (STATE_UNITS / n.max(1)).clamp(8, MAX_STATES);
    // Each step sews one unit or more.
    for _ in 0..n {
        let mut next: Vec<State> = Vec::new();
        let mut seen: HashSet<Vec<bool>> = HashSet::new();
        for s in &states {
            for c in 0..colors {
                if s.blocks.last().is_some_and(|b| b.0 == c) {
                    continue;
                }
                let mut done = s.done.clone();
                // The numbers go up from `before`, so one way is enough.
                let units: Vec<usize> = (0..n)
                    .filter(|&i| {
                        let now = !done[i] && color[i] == c && before[i].iter().all(|&j| done[j]);
                        done[i] |= now;
                        now
                    })
                    .collect();
                if units.is_empty() || !seen.insert(done.clone()) {
                    continue;
                }
                let left = s.left - units.len();
                let mut blocks = s.blocks.clone();
                blocks.push((c, units));
                if left == 0 {
                    return blocks;
                }
                next.push(State { done, left, blocks });
            }
        }
        // In the order of the colors: on a tie, the smaller colors are first.
        if next.len() > most {
            next.sort_by_key(|s| s.left);
            next.truncate(most);
        }
        states = next;
    }
    // Not reached: the first unit that is left can always sew.
    let mut by: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, c) in color.iter().enumerate() {
        by.entry(*c).or_default().push(i);
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Threads go to another text by the places of the letters.
    #[test]
    fn threads_go_by_the_place() {
        let laid = |text: &str| {
            let mut l = Lettering::new(text, crate::FontRef::default(), 10.0, Point::ZERO);
            let mut line = 0;
            for (index, c) in text.chars().enumerate() {
                line += usize::from(c == '\n');
                if !c.is_whitespace() {
                    l.letters.push(Letter {
                        text: c.to_string(),
                        index,
                        line,
                        ..Default::default()
                    });
                }
            }
            l
        };
        // `r` and `b` are threads, `.` is the thread of the object; both
        // strings have the spaces of their text.
        let check = |from: &str, marks: &str, to: &str, want: &str| {
            let mut a = laid(from);
            for (i, c) in marks.chars().enumerate() {
                match c {
                    'r' => a.edit_mut(i).thread = Some(ThreadId(1)),
                    'b' => a.edit_mut(i).thread = Some(ThreadId(2)),
                    _ => {}
                }
            }
            let mut b = laid(to);
            b.edit_mut(0).kern_mm = 1.0;
            b.take_threads_by_place(&a);
            let got: String = (to.chars().enumerate())
                .map(|(i, c)| match b.edit(i).and_then(|e| e.thread) {
                    _ if c.is_whitespace() => c,
                    Some(ThreadId(1)) => 'r',
                    Some(_) => 'b',
                    None => '.',
                })
                .collect();
            assert_eq!(got, want, "{from:?} {marks:?} {to:?}");
            assert_eq!(b.edit(0).map(|e| e.kern_mm), Some(1.0));
        };
        // The first letter, also of a longer and of a shorter name.
        check("NAME", "b...", "Anna", "b...");
        check("NAME", "b...", "Maximiliana", "b..........");
        check("NAME", "...b", "Lee", "...");
        check("NAME", "...b", "Marie", "...b.");
        check("NAME", "br..", "Lee", "br.");
        // The first letter of each word.
        check("NAME NAME", "b... b...", "Al Maria Lee", "b. b.... ...");
        // A word and a line.
        check("NAME", "bbbb", "Maximiliana Lee", "bbbbbbbbbbb bbb");
        check("THE NAME", "rrr ....", "My Tim", "rr ...");
        check("NAME NAME", "rrrr bbbb", "Al Maria Lee", "rr bbbbb ...");
        check(
            "NAME\nCLUB",
            "....\nrrrr",
            "Al Lee\nThe Reds\nEU",
            ".. ...\nrrr rrrr\n..",
        );
        // In turn: letters, words and lines.
        check("NAME", "rbrb", "Marie", "rbrbr");
        check("NAM", "r.r", "Marie", "r.r.r");
        check("NAME", "rb.r", "Marie", "rb.rb");
        check("NA ME NA ME", "rr bb rr bb", "A Bcd Ef Ghi", "r bbb rr bbb");
        check("NA\nME\nNA", "rr\nbb\nrr", "A\nBcd\nEf\nG", "r\nbbb\nrr\nb");
        // The first and the last letter are not a pattern.
        check("NAME", "b..b", "Marie", "b..b.");
        // No threads.
        check("NAME", "....", "Marie", ".....");
    }

    #[test]
    fn the_blocks_are_the_fewest_that_keep_the_order() {
        // No overlaps: one block for each color, the first color first.
        let b = fewest_blocks(&[1, 0, 1, 0, 2], 3, &vec![Vec::new(); 5]);
        assert_eq!(b, vec![(0, vec![1, 3]), (1, vec![0, 2]), (2, vec![4])]);
        // On a tie, the thread of the object is first, also with fewer units:
        // the object before the lettering has it more often.
        let b = fewest_blocks(&[1, 1, 1, 0, 2, 2], 3, &vec![Vec::new(); 6]);
        assert_eq!(b.iter().map(|x| x.0).collect::<Vec<_>>(), [0, 1, 2]);
        // Each unit over the one before it: 1 must be first.
        let chain: Vec<Vec<usize>> = (0..4).map(|i: usize| i.checked_sub(1).into_iter().collect()).collect();
        let b = fewest_blocks(&[1, 0, 1, 0], 2, &chain);
        assert_eq!(b.len(), 4);
        // Unit 1 (color 0) is over unit 0 (color 1): color 1 first, two blocks.
        let b = fewest_blocks(&[1, 0, 1, 0], 2, &[vec![], vec![0], vec![], vec![]]);
        assert_eq!(b, vec![(1, vec![0, 2]), (0, vec![1, 3])]);
    }

    /// Against a full search of all orders of the colors.
    #[test]
    fn random_overlaps_have_the_fewest_blocks() {
        let mut seed = 7u64;
        let mut rnd = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        fn full(color: &[usize], before: &[Vec<usize>], done: &[bool], last: usize, best: usize) -> usize {
            if done.iter().all(|d| *d) {
                return 0;
            }
            if best == 0 {
                return 99;
            }
            let mut out = 99;
            for c in 0..3 {
                if c == last {
                    continue;
                }
                let mut d = done.to_vec();
                for i in 0..d.len() {
                    if !d[i] && color[i] == c && before[i].iter().all(|&j| d[j]) {
                        d[i] = true;
                    }
                }
                if d != done {
                    out = out.min(1 + full(color, before, &d, c, best - 1));
                }
            }
            out
        }
        for _ in 0..200 {
            let n = 1 + rnd(8) as usize;
            let color: Vec<usize> = (0..n).map(|_| rnd(3) as usize).collect();
            let before: Vec<Vec<usize>> = (0..n)
                .map(|i| (0..i).filter(|&j| color[j] != color[i] && rnd(3) == 0).collect())
                .collect();
            let b = fewest_blocks(&color, 3, &before);
            assert_eq!(
                b.len(),
                full(&color, &before, &vec![false; n], 9, 9),
                "{color:?} {before:?}"
            );
            let order: Vec<usize> = b.iter().flat_map(|x| x.1.clone()).collect();
            assert_eq!(order.len(), n);
            let at = |u: usize| order.iter().position(|x| *x == u).unwrap();
            for (i, js) in before.iter().enumerate() {
                assert!(js.iter().all(|&j| at(j) < at(i)));
            }
            assert!(b.iter().all(|(c, us)| us.iter().all(|&u| color[u] == *c)));
        }
    }

    #[test]
    fn the_colors_of_objects_become_numbers() {
        let t = |n: &[u32]| n.iter().map(|&k| ThreadId(k)).collect::<Vec<_>>();
        assert_eq!(color_numbers(&t(&[5, 5, 2, 5, 9])), [0, 0, 1, 0, 2]);
        let mut v = Vec::new();
        set_colors(&mut v, &[0, 0]);
        assert!(v.is_empty(), "one color: no settings");
        set_colors(&mut v, &[0, 1]);
        assert_eq!(v.iter().map(|x| x.color).collect::<Vec<_>>(), [0, 1]);
    }

    /// The threads of letters go with the object: into another design, when
    /// two threads become one, and in the file.
    #[test]
    fn the_threads_of_letters_stay_right_in_the_design() {
        use crate::{Design, FontRef, Rgb};
        let mut d = Design::new("a");
        let [blue, red, gold] = [("Blue", 200), ("Red", 100), ("Gold", 50)].map(|(n, v)| d.add_thread(n, Rgb(v, 0, 0)));
        let mut l = Lettering::new("ab", FontRef::new("X", ""), 10.0, Point::ZERO);
        l.edit_mut(0).thread = Some(red);
        l.set_color_thread(1, Some(gold));
        let id = d.add_object(blue, ObjectKind::Lettering(Box::new(l)));
        let o = d.object(id).unwrap();
        assert_eq!(o.threads(), [blue, red, gold]);
        assert!(o.uses_thread(gold) && d.used_threads().len() == 3);
        // The file: a version that an older program does not open.
        let text = crate::project::to_string(&d);
        assert!(text.contains("\"version\": 2"));
        assert_eq!(
            crate::project::from_str(&text)
                .unwrap()
                .object(id)
                .unwrap()
                .threads()
                .len(),
            3
        );
        // A thread that is not there is a fault of the file.
        let mut bad = d.clone();
        bad.object_mut(id)
            .unwrap()
            .threads_mut()
            .for_each(|t| *t = ThreadId(77));
        assert!(crate::project::from_str(&crate::project::to_string(&bad)).is_err());
        // Another numbering of the threads, as in a paste.
        for t in d.object_mut(id).unwrap().threads_mut() {
            t.0 += 10;
        }
        let ObjectKind::Lettering(l) = &d.object(id).unwrap().kind else {
            panic!()
        };
        assert_eq!(l.edit(0).unwrap().thread, Some(ThreadId(red.0 + 10)));
        assert_eq!(l.color_thread(1), Some(ThreadId(gold.0 + 10)));
        assert_eq!(l.color_thread(0), None);
        // An empty lettering has no blocks to sew.
        assert!(l.color_blocks(blue).is_none_or(|b| b.is_empty()));
    }
}
