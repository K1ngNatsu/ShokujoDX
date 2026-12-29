//! How an object that is larger than the hoop is cut between hoopings
//! where the split lines alone do not say it (P33 Milestone 5, ADR 0332):
//! satin columns, stitch objects, cross stitch and lettering.
//!
//! A column or a sequence of stitches is a row of short steps. Each step
//! goes to one hooping. A step in the zone of its hooping costs nothing, a
//! step in the field of another hooping costs its length, a step outside
//! the field costs much more, and each change of the hooping costs a
//! fixed length. The way with the least cost cuts at the split line, and it
//! moves the cut only where a part does not fit its field or where the
//! object goes along the line.

use emb_geom::region::{self, Region};
use emb_geom::{BBox, Path, Point, Transform};

use crate::cross::{Cell, CrossStitch, Line};
use crate::import::stitch_subpaths;
use crate::object::{Accordion, point_at};
use crate::{HoopPreset, Letter, Lettering, ObjectKind, SatinGeometry, SatinParams};

/// A change of the hooping costs as much as this length outside the zone, so
/// an object that goes along a split line is not cut again and again, mm.
/// Each cut of a column shows a little.
const COLUMN_CHANGE_MM: f64 = 15.0;
/// The same for single stitches and lines of a grid: their cut is at a
/// needle point.
const STITCH_CHANGE_MM: f64 = 5.0;
/// The same where the sew order needs the cut at the split line.
const STRICT_CHANGE_MM: f64 = 0.05;
/// A step outside the field costs this many times its length.
const OUTSIDE: f64 = 1000.0;
/// The steps along a satin column, mm.
const STEP_MM: f64 = 0.25;
/// Where the stitches of another hooping are left out, the needle goes on
/// with one stitch if it is not longer than this, else with a trim, mm.
const NEXT_MM: f64 = 4.0;
/// The length of a tie stitch at a cut of a stitch object, mm.
const TIE_MM: f64 = 0.6;
/// The hooping of a step whose stitch is longer than each field.
const WIDE: usize = usize::MAX;
/// The most stitches that [`Fields::along`] looks at (about).
const MAX_WIDE: usize = 4_000;
/// Above this many steps times hoopings each step goes to its best hooping
/// with no look at the other steps (a damaged or a very large file).
const MAX_WORK: usize = 40_000_000;

/// A part of an object: its hooping, and where it starts and ends.
pub(crate) struct Piece {
    pub hooping: usize,
    pub kind: ObjectKind,
    pub start: Option<Point>,
    pub end: Option<Point>,
}

impl Piece {
    pub fn new(hooping: usize, kind: ObjectKind) -> Piece {
        Piece {
            hooping,
            kind,
            start: None,
            end: None,
        }
    }
}

/// How an object goes to the hoopings if the sew order needs it (see
/// `hooping_order`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Mode {
    pub side: Side,
    /// Cut at the split line, and a letter in its parts too: a change of the
    /// hooping costs nearly nothing.
    pub strict: bool,
}

/// The hooping of a step that is in more than one zone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum Side {
    /// The hooping of its middle.
    #[default]
    Middle,
    /// The first one: another object must be on top.
    Early,
    /// The last one: the object must be on top.
    Late,
}

/// The zones and the fields of the hoopings, in design coordinates.
#[derive(Clone)]
pub(crate) struct Fields<'a> {
    /// The zones of each hooping.
    pub zones: &'a [Vec<Region>],
    /// The zones made larger by [`Fields::ext`].
    pub grown: &'a [Vec<Region>],
    pub hoops: &'a [HoopPreset],
    /// From the design to the machine file of each hooping.
    pub out: Vec<Transform>,
    pub margin: f64,
    /// Half the join overlap: a column goes this far past its cut, mm.
    pub ext: f64,
    pub mode: Mode,
}

impl Fields<'_> {
    /// The same fields with another mode.
    pub fn with(&self, mode: Mode) -> Self {
        Fields { mode, ..self.clone() }
    }

    /// The first or the last hooping whose zones (with the join overlap)
    /// touch a corner of `pts`. `None` for [`Side::Middle`] and outside all
    /// zones.
    fn by_side(&self, pts: &[Point]) -> Option<usize> {
        let mut has = (0..self.len()).filter(|k| pts.iter().any(|p| self.grown[*k].iter().any(|r| r.contains(*p))));
        match self.mode.side {
            Side::Middle => None,
            Side::Early => has.next(),
            Side::Late => has.next_back(),
        }
    }

    /// The strict mode cuts something with these corners.
    fn must_cut(&self, pts: &[Point]) -> bool {
        let zones = (0..self.len()).filter(|k| pts.iter().any(|p| self.zones[*k].iter().any(|r| r.contains(*p))));
        self.mode.strict && self.mode.side == Side::Middle && zones.count() > 1
    }

    pub fn len(&self) -> usize {
        self.zones.len()
    }

    /// All points are in the field of hooping `k`.
    pub fn fits(&self, k: usize, pts: &[Point]) -> bool {
        self.fits_by(k, pts, 0.0)
    }

    /// As [`Fields::fits`], `more` (mm) farther in from the edge.
    fn fits_by(&self, k: usize, pts: &[Point], more: f64) -> bool {
        pts.iter()
            .all(|p| self.hoops[k].contains(self.out[k].apply(*p), self.margin + more))
    }

    /// The points of a part of a satin, a lettering, a cross stitch or a
    /// stitch object are in the field of hooping `k`. Its box can be larger:
    /// in a round hoop, and for a grid on a slant. `None` for other kinds.
    pub fn fits_points(&self, k: usize, kind: &ObjectKind) -> Option<bool> {
        match kind {
            ObjectKind::Satin { .. } | ObjectKind::Lettering(_) | ObjectKind::Stitches { .. } => {
                Some(kind.paths().all(|p| p.points().all(|q| self.fits(k, &[q]))))
            }
            ObjectKind::CrossStitch(x) => {
                let cells = x.cells.iter().all(|c| self.fits(k, &cell_corners(x, c)));
                let lines = x.lines.iter().all(|l| self.fits(k, &l.map(|h| x.half_point(h))));
                Some(cells && lines)
            }
            _ => None,
        }
    }

    /// The hooping whose zone has `p`; `near` if `p` is on a split line or
    /// outside all zones.
    fn zone(&self, p: Point, near: usize) -> usize {
        // The next step is most often in the zone of the step before.
        let has = |k: usize| self.zones[k].iter().any(|r| r.contains(p));
        if has(near) {
            return near;
        }
        (0..self.len()).find(|k| has(*k)).unwrap_or(near)
    }

    /// The hooping that takes something whole with its middle at `c` and
    /// its corners at `pts`: the hooping of the zone, else the nearest
    /// hooping where it fits. `None` if it fits no hooping.
    fn whole(&self, c: Point, pts: &[Point], near: usize) -> Option<usize> {
        if let Some(k) = self.by_side(pts).filter(|k| self.fits(*k, pts)) {
            return Some(k);
        }
        let own = self.zone(c, near);
        if self.fits(own, pts) {
            return Some(own);
        }
        (0..self.len()).filter(|k| self.fits(*k, pts)).min_by(|a, b| {
            let far = |k: usize| self.out[k].apply(c).length();
            far(*a).total_cmp(&far(*b))
        })
    }

    /// The hooping of each step (see the module notes). `ext`: the parts go
    /// this far past a cut, and must fit there too.
    fn assign(&self, steps: &[Step], change_mm: f64, ext: f64) -> Vec<usize> {
        let n = self.len();
        let change_mm = if self.mode.strict { STRICT_CHANGE_MM } else { change_mm };
        let mut own = Vec::with_capacity(steps.len());
        let mut near = 0;
        for s in steps {
            near = if let Some(k) = self.by_side(&s.corners) {
                k
            } else if s.early {
                self.zone(s.a, near).min(self.zone(s.b, near))
            } else {
                self.zone(s.a.midpoint(s.b), near)
            };
            own.push(near);
        }
        if n < 2 || steps.is_empty() {
            return own;
        }
        let cost = |i: usize, k: usize| {
            let s = &steps[i];
            let len = s.len.max(0.01);
            let away = if own[i] == k { 0.0 } else { len };
            if self.fits_by(k, &s.corners, ext) {
                away
            } else {
                away + OUTSIDE * len
            }
        };
        if steps.len().saturating_mul(n) > MAX_WORK {
            return (0..steps.len())
                .map(|i| match self.fits_by(own[i], &steps[i].corners, ext) {
                    true => own[i],
                    false => (0..n)
                        .find(|k| self.fits_by(*k, &steps[i].corners, ext))
                        .unwrap_or(own[i]),
                })
                .collect();
        }
        // The least cost of all ways to step `i` that end in hooping `k`, and
        // the hooping of the step before.
        let mut total: Vec<f64> = (0..n).map(|k| cost(0, k)).collect();
        let mut from: Vec<u32> = Vec::with_capacity(steps.len() * n);
        from.extend(0..n as u32);
        for (i, step) in steps.iter().enumerate().skip(1) {
            let best = (0..n).min_by(|a, b| total[*a].total_cmp(&total[*b])).unwrap_or(0);
            let change = total[best] + if step.free { 0.0 } else { change_mm };
            for (k, t) in total.iter_mut().enumerate() {
                if change < *t {
                    *t = change;
                    from.push(best as u32);
                } else {
                    from.push(k as u32);
                }
                *t += cost(i, k);
            }
        }
        let mut k = (0..n).min_by(|a, b| total[*a].total_cmp(&total[*b])).unwrap_or(0);
        let mut out = vec![0; steps.len()];
        for i in (0..steps.len()).rev() {
            out[i] = k;
            k = from[i * n + k] as usize;
        }
        out
    }

    /// The parts of an object that does not fit one hooping, each with its
    /// hooping. `None` if it cannot be cut.
    pub fn cut(&self, kind: &ObjectKind) -> Option<Vec<Piece>> {
        match kind {
            ObjectKind::Satin { geometry, params } => self.satin(geometry, params),
            ObjectKind::Stitches { path, trims } => Some(self.stitches(path, trims)),
            ObjectKind::CrossStitch(x) => Some(self.cross(x)),
            _ => None,
        }
    }

    /// A satin column: cut across its rails at the same pair, each part
    /// [`Fields::ext`] past the cut along the column.
    fn satin(&self, g: &SatinGeometry, params: &SatinParams) -> Option<Vec<Piece>> {
        let col = CutColumn::new(g)?;
        let steps: Vec<Step> = col
            .places
            .windows(2)
            .map(|w| {
                let [a, b] = [w[0], w[1]].map(|(s, t)| (col.a.at(s), col.b.at(t)));
                Step {
                    a: a.0.midpoint(a.1),
                    b: b.0.midpoint(b.1),
                    corners: vec![a.0, a.1, b.0, b.1],
                    len: ((w[1].0 - w[0].0) + (w[1].1 - w[0].1)) / 2.0,
                    free: false,
                    early: false,
                }
            })
            .collect();
        let mut at = self.assign(&steps, COLUMN_CHANGE_MM, 2.0 * self.ext);
        // A stitch longer than a field: this part is cut along the column.
        for (k, s) in at.iter_mut().zip(&steps) {
            if !self.fits(*k, &s.corners) {
                *k = WIDE;
            }
        }
        let mut runs = runs_of(&at);
        // The last run of a ring goes on into its first run.
        let n = steps.len();
        if col.ring && runs.len() > 1 && runs[0].0 == runs[runs.len() - 1].0 {
            let (_, _, end) = runs.remove(0);
            if let Some(last) = runs.last_mut() {
                last.2 = n + end;
            }
        }
        if runs.len() == 1 && runs[0].0 != WIDE {
            let kind = ObjectKind::Satin {
                geometry: g.clone(),
                params: params.clone(),
            };
            return Some(vec![Piece::new(at[0], kind)]);
        }
        let out = runs
            .into_iter()
            .flat_map(|(k, from, to)| {
                // The overlap must fit too: on a curve the outer rail goes
                // farther than the middle.
                let ext = |i: usize, d: f64| {
                    [1.0, 0.5, 0.25].map(|f| f * d).into_iter().find(|d| {
                        let (s, t) = col.past(i, *d);
                        k == WIDE || self.fits(k, &[col.a.round(s), col.b.round(t)])
                    })
                };
                let past = (ext(from, -self.ext).unwrap_or(0.0), ext(to, self.ext).unwrap_or(0.0));
                let Some((geometry, span)) = col.part(from, to, past) else {
                    return Vec::new();
                };
                let mut params = params.clone();
                params.accordion = params.accordion.as_ref().map(|a| slice(a, span));
                params.share = params.share.as_ref().map(|s| Box::new(s.part(span)));
                let kind = |geometry| ObjectKind::Satin {
                    geometry,
                    params: params.clone(),
                };
                if k == WIDE {
                    // A band of the parts is not the band of the column: the
                    // parts are of the column of the band, with no band and
                    // each with its own underlay.
                    let band = params
                        .active_band()
                        .and_then(|b| Some((geometry.band(&b)?, params.banded(&b))));
                    let (geometry, params) = match band {
                        Some((g, p)) => (g, SatinParams { band: None, ..p }),
                        None => (geometry, params.clone()),
                    };
                    let part = |(k, geometry)| {
                        let params = params.clone();
                        Piece::new(k, ObjectKind::Satin { geometry, params })
                    };
                    return self.along(&geometry).into_iter().map(part).collect();
                }
                // All parts sew in one direction, so the light falls on
                // their stitches in the same way.
                let mid = |i| {
                    let (s, t) = col.place(i);
                    col.a.round(s).midpoint(col.b.round(t))
                };
                vec![Piece {
                    hooping: k,
                    start: Some(mid(from)),
                    end: Some(mid(to)),
                    kind: kind(geometry),
                }]
            })
            .collect();
        Some(out)
    }

    /// A column whose stitches are longer than the field: each hooping gets
    /// the part of each stitch in its zone, with the join overlap, as
    /// columns next to each other.
    fn along(&self, g: &SatinGeometry) -> Vec<(usize, SatinGeometry)> {
        let Some(col) = CutColumn::new(g) else {
            return Vec::new();
        };
        let n = col.places.len();
        let every = 2.max(n / MAX_WIDE);
        let pairs: Vec<(Point, Point)> = (0..n)
            .filter(|i| i % every == 0 || i + 1 == n)
            .map(|i| (col.a.at(col.places[i].0), col.b.at(col.places[i].1)))
            .collect();
        let mut out = Vec::new();
        for (k, zone) in self.grown.iter().enumerate() {
            for r in zone {
                let r = std::slice::from_ref(r);
                let mut runs: Vec<WideRun> = Vec::new();
                let mut done = Vec::new();
                for (i, &(a, b)) in pairs.iter().enumerate() {
                    let on = |s: Span| (a.lerp(b, s.0), a.lerp(b, s.1));
                    let mut spans = parts_in(r, a, b);
                    let all = spans.clone();
                    let mut next = Vec::new();
                    for mut run in runs.drain(..) {
                        // The part that touches most of the part before.
                        let best = (0..spans.len())
                            .filter(|j| common(run.last, spans[*j]).is_some())
                            .max_by(|x, y| {
                                let len = |j: usize| common(run.last, spans[j]).map_or(0.0, |s| s.1 - s.0);
                                len(*x).total_cmp(&len(*y)).then(y.cmp(x))
                            });
                        if let Some(j) = best {
                            run.last = spans.remove(j);
                            run.pairs.push(on(run.last));
                            next.push(run);
                            continue;
                        }
                        // Two parts become one: the column goes on to it.
                        if let Some(s) = all.iter().find_map(|s| common(run.last, *s)) {
                            run.pairs.push(on(s));
                        }
                        done.push(run);
                    }
                    for s in spans {
                        // One part becomes two: the new column starts at it.
                        let before = i.checked_sub(1).map(|j| pairs[j]);
                        let start = before.and_then(|(a, b)| {
                            let s = parts_in(r, a, b).into_iter().find_map(|p| common(p, s))?;
                            Some((a.lerp(b, s.0), a.lerp(b, s.1)))
                        });
                        next.push(WideRun {
                            first: i,
                            last: s,
                            pairs: start.into_iter().chain([on(s)]).collect(),
                        });
                    }
                    runs = next;
                }
                done.append(&mut runs);
                done.sort_by_key(|r| r.first);
                out.extend(done.iter().filter_map(|r| column_of(&r.pairs)).map(|g| (k, g)));
            }
        }
        out
    }

    /// A stitch object: cut at needle points. A stitch across a split line
    /// goes to the earlier hooping, so the later one covers its end. The two
    /// parts have the needle point of the cut both, and tie stitches there.
    fn stitches(&self, path: &Path, trims: &[usize]) -> Vec<Piece> {
        // A step for each stitch; a part of one needle point is one step.
        let parts = stitch_subpaths(path);
        let mut steps = Vec::new();
        for pts in &parts {
            let one = [pts[0], pts[0]];
            let pairs: Vec<&[Point]> = if pts.len() == 1 {
                vec![&one]
            } else {
                pts.windows(2).collect()
            };
            for (i, w) in pairs.iter().enumerate() {
                steps.push(Step {
                    a: w[0],
                    b: w[1],
                    corners: w.to_vec(),
                    len: w[0].distance(w[1]),
                    free: i == 0,
                    early: true,
                });
            }
        }
        let at = self.assign(&steps, STITCH_CHANGE_MM, 0.0);
        let mut out = Vec::new();
        for k in 0..self.len() {
            if !at.contains(&k) {
                continue;
            }
            let mut p = Part::default();
            let mut i = 0;
            for (s, pts) in parts.iter().enumerate() {
                p.trim |= trims.contains(&s);
                let count = pts.len().max(2) - 1;
                for j in 0..count {
                    let (step, mine) = (&steps[i + j], at[i + j] == k);
                    if !mine {
                        p.leave();
                        continue;
                    }
                    if j == 0 || p.away {
                        p.enter(step.a, j > 0);
                    }
                    if pts.len() > 1 {
                        p.lines.last_mut().expect("enter makes a line").push(step.b);
                    }
                }
                p.end_line();
                i += count;
            }
            let (path, trims) = p.done();
            if !path.cmds.is_empty() {
                out.push(Piece::new(k, ObjectKind::Stitches { path, trims }));
            }
        }
        out
    }

    /// Cross stitch: each cell and each line in one hooping, on the same
    /// grid. A line longer than the field is cut at the points of the grid.
    fn cross(&self, x: &CrossStitch) -> Vec<Piece> {
        let mut parts: Vec<CrossStitch> = vec![x.same_grid_empty(); self.len()];
        let mut near = 0;
        for c in &x.cells {
            let pts = cell_corners(x, c);
            let mid = pts[0].midpoint(pts[2]);
            near = self.whole(mid, &pts, near).unwrap_or_else(|| self.zone(mid, near));
            parts[near].cells.push(*c);
        }
        for l in &x.lines {
            let ends = l.map(|h| x.half_point(h));
            if let Some(k) = self.whole(ends[0].midpoint(ends[1]), &ends, near) {
                parts[k].lines.push(*l);
                continue;
            }
            let pieces = grid_steps(l);
            let steps: Vec<Step> = pieces
                .iter()
                .map(|p| {
                    let [a, b] = p.map(|h| x.half_point(h));
                    Step {
                        a,
                        b,
                        corners: vec![a, b],
                        len: a.distance(b),
                        free: false,
                        early: false,
                    }
                })
                .collect();
            for (k, from, to) in runs_of(&self.assign(&steps, STITCH_CHANGE_MM, 0.0)) {
                parts[k].lines.push([pieces[from][0], pieces[to - 1][1]]);
            }
        }
        parts
            .into_iter()
            .enumerate()
            .filter(|(_, p)| !p.is_empty())
            .map(|(k, p)| Piece {
                start: cut_side(x, &p),
                ..Piece::new(k, ObjectKind::CrossStitch(Box::new(p)))
            })
            .collect()
    }

    /// Lettering: each letter in one hooping. `cut` makes the parts of a
    /// part of a letter that is larger than each field.
    pub fn lettering(&self, l: &Lettering, cut: &dyn Fn(&ObjectKind) -> Vec<Piece>) -> Vec<Piece> {
        let mut letters: Vec<Vec<Letter>> = vec![Vec::new(); self.len()];
        let mut near = 0;
        for letter in &l.letters {
            let Some(b) = letter
                .parts
                .iter()
                .filter_map(ObjectKind::control_bbox)
                .reduce(BBox::union)
            else {
                continue;
            };
            let corners = [b.min, b.max, Point::new(b.min.x, b.max.y), Point::new(b.max.x, b.min.y)];
            let strict = self.mode.strict && self.by_side(&corners).is_some_and(|k| !self.fits(k, &corners));
            let whole = (!strict && !self.must_cut(&corners)).then(|| self.whole(b.center(), &corners, near));
            if let Some(k) = whole.flatten() {
                near = k;
                letters[k].push(letter.clone());
                continue;
            }
            // The parts of the letter: whole where they fit, else cut. Each
            // keeps its tuning. The travel runs of a letter in a fixed order
            // stay out: the column that hides one can be in another hooping.
            let mut of: Vec<Letter> = vec![
                Letter {
                    parts: Vec::new(),
                    tuning: Vec::new(),
                    ..letter.clone()
                };
                self.len()
            ];
            for (i, part) in letter.parts.iter().enumerate() {
                let tuning = letter.tuning.get(i);
                let travel = letter.fixed && !tuning.is_some_and(|t| t.stroke);
                if travel && matches!(part, ObjectKind::Running { .. }) {
                    continue;
                }
                let Some(b) = part.control_bbox() else { continue };
                let corners = [b.min, b.max, Point::new(b.min.x, b.max.y), Point::new(b.max.x, b.min.y)];
                let k = self.by_side(&corners).unwrap_or_else(|| self.zone(b.center(), near));
                let pieces = if self.fits(k, &corners) && !self.must_cut(&corners) {
                    vec![Piece::new(k, part.clone())]
                } else {
                    cut(part)
                };
                for p in pieces {
                    let k = p.hooping;
                    of[k].parts.push(p.kind);
                    of[k].tuning.extend(tuning.cloned());
                }
            }
            for (k, part) in of.into_iter().enumerate() {
                if !part.parts.is_empty() {
                    letters[k].push(part);
                }
            }
        }
        letters
            .into_iter()
            .enumerate()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, letters)| {
                let part = Lettering { letters, ..l.clone() };
                Piece::new(k, ObjectKind::Lettering(Box::new(part)))
            })
            .collect()
    }
}

/// A short step along an object.
struct Step {
    a: Point,
    b: Point,
    /// The points that must be in the field.
    corners: Vec<Point>,
    len: f64,
    /// A change of the hooping before this step costs nothing (a jump).
    free: bool,
    /// The earliest hooping of its two ends takes the step, not the hooping
    /// of its middle.
    early: bool,
}

/// The runs of equal values: the value, the first index, the index after
/// the last one.
fn runs_of(at: &[usize]) -> Vec<(usize, usize, usize)> {
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (i, &k) in at.iter().enumerate() {
        match out.last_mut() {
            Some(r) if r.0 == k => r.2 = i + 1,
            _ => out.push((k, i, i + 1)),
        }
    }
    out
}

/// A part of a stitch, as fractions of it.
type Span = (f64, f64);

/// A column of parts of stitches that touch.
struct WideRun {
    /// The first stitch.
    first: usize,
    last: Span,
    pairs: Vec<(Point, Point)>,
}

/// What two parts of stitches next to each other have in common.
fn common(p: Span, s: Span) -> Option<Span> {
    let c = (p.0.max(s.0), p.1.min(s.1));
    (c.0 <= c.1).then_some(c)
}

/// The parts of the line `a`-`b` in the region, in order along the line. A
/// part of less than 0.3 mm goes out.
fn parts_in(r: &[Region], a: Point, b: Point) -> Vec<Span> {
    let whole = a.distance(b);
    let l = emb_geom::Polyline {
        points: vec![a, b],
        closed: false,
    };
    let mut out: Vec<Span> = region::clip_lines(r, std::slice::from_ref(&l))
        .iter()
        .filter_map(|l| {
            let at = |p: &Point| p.distance(a) / whole;
            let (s, t) = (at(l.points.first()?), at(l.points.last()?));
            Some((s.min(t), s.max(t)))
        })
        .filter(|(s, t)| (t - s) * whole >= 0.3)
        .collect();
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    out
}

/// A column from its stitches, with a rung at every fourth one.
fn column_of(pairs: &[(Point, Point)]) -> Option<SatinGeometry> {
    if pairs.len() < 2 {
        return None;
    }
    let rail = |at: fn(&(Point, Point)) -> Point| {
        pairs[1..]
            .iter()
            .fold(Path::new().move_to(at(&pairs[0])), |p, q| p.line_to(at(q)))
    };
    Some(SatinGeometry {
        rail_a: rail(|p| p.0),
        rail_b: rail(|p| p.1),
        rungs: pairs[1..pairs.len() - 1].iter().copied().step_by(4).collect(),
    })
}

/// The corners of a cell, round it.
pub(crate) fn cell_corners(x: &CrossStitch, c: &Cell) -> [Point; 4] {
    let (u, v) = (f64::from(c.col), f64::from(c.row));
    [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(a, b)| x.at(u + a, v + b))
}

/// A line of the half grid in its smallest steps from grid point to grid
/// point.
fn grid_steps(l: &Line) -> Vec<Line> {
    let d = |i: usize| i64::from(l[1][i]) - i64::from(l[0][i]);
    let gcd = |mut a: i64, mut b: i64| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    // At most 10,000 steps (a damaged file).
    let g = gcd(d(0).abs(), d(1).abs()).max(1);
    let g = if g > 10_000 { 1 } else { g };
    let at = |i: i64| [0, 1].map(|c| (i64::from(l[0][c]) + d(c) / g * i) as i32);
    let mut out: Vec<Line> = (0..g).map(|i| [at(i), at(i + 1)]).collect();
    if let Some(last) = out.last_mut() {
        last[1] = l[1];
    }
    out
}

/// Where the part `p` of the cross stitch `x` starts. A row goes out and
/// comes back, and at its far end it goes along one cell side: at a cut
/// these sides would show as a line. So the rows start at the cut, and from
/// the top or from the bottom, so that a row ends where the next one starts.
fn cut_side(x: &CrossStitch, p: &CrossStitch) -> Option<Point> {
    let cut = |d: i32| {
        p.cells
            .iter()
            .filter(|c| {
                let col = c.col.saturating_add(d);
                p.get(col, c.row).is_none() && x.get(col, c.row).is_some()
            })
            .count()
    };
    let (left, right) = (cut(-1), cut(1));
    if left == right {
        return None;
    }
    let cols = p.cells.iter().map(|c| c.col);
    let rows = p.cells.iter().map(|c| c.row);
    let from_top = left < right;
    let col = if left < right {
        f64::from(cols.max()?) + 1.0
    } else {
        f64::from(cols.min()?)
    };
    let row = if from_top {
        f64::from(rows.min()?)
    } else {
        f64::from(rows.max()?) + 1.0
    };
    Some(x.at(col, row))
}

/// The accordion profile of the part `span` (0 to 1) of a column.
fn slice(a: &Accordion, span: (f64, f64)) -> Accordion {
    let len = (span.1 - span.0).max(1e-9);
    let mut points = vec![(0.0, a.factor(span.0))];
    points.extend(
        a.points
            .iter()
            .filter(|p| p.0 > span.0 && p.0 < span.1)
            .map(|p| ((p.0 - span.0) / len, p.1)),
    );
    points.push((1.0, a.factor(span.1)));
    Accordion { points }
}

/// The stitches of one hooping of a stitch object.
#[derive(Default)]
struct Part {
    lines: Vec<Vec<Point>>,
    trims: Vec<usize>,
    /// A trim goes before the next line.
    trim: bool,
    /// The steps before this one are in another hooping.
    away: bool,
    /// The last line ends at a cut, and no stitch goes on from it yet.
    open: bool,
    /// The last line ends where the line of the object ends.
    ended: bool,
    /// The lines that start at a cut: they get a tie.
    ties: Vec<usize>,
}

impl Part {
    /// The next step is in another hooping.
    fn leave(&mut self) {
        if !self.away {
            self.away = true;
            self.open = !self.lines.is_empty() && !self.ended;
        }
    }

    /// A step of this hooping starts at `p`; `cut`: in the middle of a line
    /// of the object.
    fn enter(&mut self, p: Point, cut: bool) {
        // A trim since the last stitch stays in its place.
        if self.away && cut && self.open && !self.trim {
            let last = self.lines.last_mut().expect("open has a line");
            if last.last().is_some_and(|q| q.distance(p) <= NEXT_MM) {
                if last.last() != Some(&p) {
                    last.push(p);
                }
                (self.away, self.open, self.ended) = (false, false, false);
                return;
            }
        }
        self.close();
        let far = self
            .lines
            .last()
            .and_then(|l| l.last())
            .is_some_and(|q| q.distance(p) > NEXT_MM);
        if !self.lines.is_empty() && (self.trim || (self.away && far)) {
            self.trims.push(self.lines.len());
        }
        self.trim = false;
        self.lines.push(Vec::new());
        let line = self.lines.last_mut().expect("just pushed");
        line.push(p);
        if self.away && cut {
            // The tie goes toward the next needle point: it is made at the
            // end, when the next point is there.
            self.ties.push(self.lines.len() - 1);
        }
        (self.away, self.open, self.ended) = (false, false, false);
    }

    /// A line of the object ends.
    fn end_line(&mut self) {
        self.ended |= !self.away;
    }

    /// Ties the end of the last line if it ends at a cut.
    fn close(&mut self) {
        if std::mem::take(&mut self.open)
            && let Some(l) = self.lines.last_mut()
        {
            tie(l, true);
        }
    }

    fn done(mut self) -> (Path, Vec<usize>) {
        self.close();
        let mut path = Path::new();
        for k in std::mem::take(&mut self.ties) {
            tie(&mut self.lines[k], false);
        }
        for l in &self.lines {
            path = path.move_to(l[0]);
            for p in &l[1..] {
                path = path.line_to(*p);
            }
        }
        (path, self.trims)
    }
}

/// Two small stitches along the line and back, at its end or its start.
fn tie(l: &mut Vec<Point>, end: bool) {
    let n = l.len();
    let (p, q) = match (n < 2, end) {
        (true, _) => return,
        (_, true) => (l[n - 1], l[n - 2]),
        (_, false) => (l[0], l[1]),
    };
    let d = p.distance(q);
    if d < 1e-6 {
        return;
    }
    let t = p.lerp(q, (TIE_MM / d).min(1.0));
    if end {
        l.extend([t, p]);
    } else {
        l.splice(1..1, [t, p]);
    }
}

/// A rail as a line, with the length at each point.
struct CutRail {
    pts: Vec<Point>,
    len: Vec<f64>,
}

impl CutRail {
    fn total(&self) -> f64 {
        self.len[self.len.len() - 1]
    }

    fn at(&self, s: f64) -> Point {
        point_at(&self.pts, &self.len, s)
    }

    /// The point at `s`, on a ring also past its end and before its start.
    fn round(&self, s: f64) -> Point {
        let t = self.total();
        if (0.0..=t).contains(&s) {
            self.at(s)
        } else {
            self.at(s.rem_euclid(t))
        }
    }

    /// The rail from `from` to `to`, with the points between them. The rail
    /// of a ring goes on past its end and before its start.
    fn part(&self, from: f64, to: f64, ring: bool) -> Path {
        let t = self.total();
        let mut path = Path::new().move_to(self.round(from));
        for turn in if ring { -1..=1 } else { 0..=0 } {
            for (p, l) in self.pts.iter().zip(&self.len) {
                let s = l + f64::from(turn) * t;
                // The end of a ring is the start of its next turn.
                if s > from + 1e-6 && s < to - 1e-6 && !(ring && *l >= t) {
                    path = path.line_to(*p);
                }
            }
        }
        path.line_to(self.round(to))
    }
}

/// A satin column to cut: its rails and its pairs.
struct CutColumn {
    a: CutRail,
    b: CutRail,
    /// The rungs (and the two ends) as lengths along the rails.
    keys: Vec<(f64, f64)>,
    /// Pairs about [`STEP_MM`] apart, from the start to the end.
    places: Vec<(f64, f64)>,
    ring: bool,
}

impl CutColumn {
    fn new(g: &SatinGeometry) -> Option<CutColumn> {
        let l = g.lines(STEP_MM)?;
        let [a, b] = [(l.a, l.at_a), (l.b, l.at_b)].map(|(pts, len)| CutRail { pts, len });
        let same = |r: &CutRail| r.pts[0].distance(r.pts[r.pts.len() - 1]) < 1e-6;
        let ring = same(&a) && same(&b);
        Some(CutColumn {
            a,
            b,
            keys: l.keys,
            places: l.places,
            ring,
        })
    }

    /// The pair at `i`; a ring goes on past its last pair.
    fn place(&self, i: usize) -> (f64, f64) {
        let n = self.places.len() - 1;
        if i > n {
            let p = self.places[(i - n).min(n)];
            return (p.0 + self.a.total(), p.1 + self.b.total());
        }
        self.places[i]
    }

    /// The pair `d` (mm) from the pair at `i` along the column, back if `d`
    /// is negative: between two pairs at the same part of each rail.
    fn past(&self, i: usize, d: f64) -> (f64, f64) {
        let n = self.places.len() - 1;
        let (ta, tb) = (self.a.total(), self.b.total());
        // The pairs of the turn before and the turn after of a ring.
        let get = |j: isize| -> Option<(f64, f64)> {
            if self.ring {
                let turn = j.div_euclid(n as isize) as f64;
                let p = self.places[j.rem_euclid(n as isize) as usize];
                Some((p.0 + turn * ta, p.1 + turn * tb))
            } else {
                usize::try_from(j).ok().and_then(|j| self.places.get(j)).copied()
            }
        };
        let way = if d < 0.0 { -1 } else { 1 };
        let mut left = d.abs();
        let mut j = i as isize;
        let mut p = self.place(i);
        // At most one turn.
        for _ in 0..n {
            let Some(q) = get(j + way) else { break };
            let len = ((q.0 - p.0).abs() + (q.1 - p.1).abs()) / 2.0;
            if len >= left {
                let f = if len > 0.0 { left / len } else { 0.0 };
                return (p.0 + f * (q.0 - p.0), p.1 + f * (q.1 - p.1));
            }
            left -= len;
            p = q;
            j += way;
        }
        p
    }

    /// The part of the column between the pairs `from` and `to`, with `past`
    /// (mm; the first one negative) past each cut, but not past an end of
    /// the column, and its place in the column (0 to 1). `None` for a part
    /// with no length.
    fn part(&self, from: usize, to: usize, past: (f64, f64)) -> Option<(SatinGeometry, (f64, f64))> {
        let n = self.places.len() - 1;
        let start = if self.ring || from > 0 {
            self.past(from, past.0)
        } else {
            self.place(from)
        };
        let end = if self.ring || to < n {
            self.past(to, past.1)
        } else {
            self.place(to)
        };
        if end.0 - start.0 < 1e-3 || end.1 - start.1 < 1e-3 {
            return None;
        }
        // The rungs in the part: between two rungs the stitches go to the
        // same parts of the rails as in the whole column.
        let (ta, tb) = (self.a.total(), self.b.total());
        let mut rungs = Vec::new();
        for turn in if self.ring { -1..=1 } else { 0..=0 } {
            for (i, &(s, t)) in self.keys.iter().enumerate() {
                let end_key = i == 0 || i + 1 == self.keys.len();
                // The seam of a ring is a rung inside a part.
                if end_key && !(self.ring && i == 0) {
                    continue;
                }
                let (s2, t2) = (s + f64::from(turn) * ta, t + f64::from(turn) * tb);
                if s2 > start.0 + 1e-3 && s2 < end.0 - 1e-3 && t2 > start.1 + 1e-3 && t2 < end.1 - 1e-3 {
                    rungs.push((self.a.at(s), self.b.at(t)));
                }
            }
        }
        let part = SatinGeometry {
            rail_a: self.a.part(start.0, end.0, self.ring),
            rail_b: self.b.part(start.1, end.1, self.ring),
            rungs,
        };
        let at = |p: (f64, f64)| ((p.0 + p.1) / (ta + tb)).clamp(0.0, 1.0);
        Some((part, (at(start), at(end))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cross::Part as CrossPart;
    use crate::hooping::{DEFAULT_MARGIN_MM, DEFAULT_OVERLAP_MM, HoopingOut};
    use crate::{Design, HoopCatalog, HoopingLayout, Rgb, ThreadId};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn line(pts: &[Point]) -> Path {
        pts[1..].iter().fold(Path::new().move_to(pts[0]), |q, r| q.line_to(*r))
    }

    /// The hoopings of a design with one object, in the Crown hoop.
    fn cut(kind: ObjectKind) -> Vec<HoopingOut> {
        let mut d = Design::new("cut");
        d.add_thread("Blue", Rgb(0, 0, 200));
        d.add_object(ThreadId(0), kind);
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        d.hooping = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM);
        d.hooping.as_mut().unwrap().marks = false;
        d.hoopings(&hoop)
    }

    fn satins(outs: &[HoopingOut]) -> Vec<Vec<SatinGeometry>> {
        outs.iter()
            .map(|o| {
                assert!(o.warnings.is_empty(), "{:?}", o.warnings);
                o.design
                    .objects()
                    .iter()
                    .map(|x| match &x.kind {
                        ObjectKind::Satin { geometry, .. } => geometry.clone(),
                        k => panic!("{}", k.type_name()),
                    })
                    .collect()
            })
            .collect()
    }

    fn satin(geometry: SatinGeometry) -> ObjectKind {
        ObjectKind::Satin {
            geometry,
            params: SatinParams::default(),
        }
    }

    /// The largest distance of a pair of `part` from the pairs of `whole`
    /// (both ends of the pair count together).
    fn off(part: &SatinGeometry, whole: &SatinGeometry) -> f64 {
        let pairs = |g: &SatinGeometry, step: f64| {
            let c = CutColumn::new(g).unwrap();
            let l = g.lines(step).unwrap();
            l.places
                .iter()
                .map(|&(s, t)| (c.a.at(s), c.b.at(t)))
                .collect::<Vec<_>>()
        };
        let all = pairs(whole, 0.05);
        pairs(part, 0.5)
            .iter()
            .map(|(a, b)| {
                all.iter()
                    .map(|(c, d)| a.distance(*c).max(b.distance(*d)))
                    .fold(f64::MAX, f64::min)
            })
            .fold(0.0, f64::max)
    }

    fn length(g: &SatinGeometry) -> f64 {
        let l = g.lines(1.0).unwrap();
        (l.at_a[l.at_a.len() - 1] + l.at_b[l.at_b.len() - 1]) / 2.0
    }

    #[test]
    fn a_column_is_cut_across_its_rails_with_the_join_overlap() {
        // A wave, 6 mm wide at one end and 3 mm at the other, with rungs.
        let mid = |x: f64| p(x, 20.0 * emb_geom::math::sin(x / 30.0));
        let xs: Vec<f64> = (0..=80).map(|k| -160.0 + 4.0 * f64::from(k)).collect();
        let up = |x: f64, s: f64| mid(x) + p(0.0, s * (3.0 - (x + 160.0) / 213.4));
        let g = SatinGeometry {
            rail_a: line(&xs.iter().map(|x| up(*x, -1.0)).collect::<Vec<_>>()),
            rail_b: line(&xs.iter().map(|x| up(*x, 1.0)).collect::<Vec<_>>()),
            rungs: [-100.0, -3.0, 2.0, 90.0]
                .map(|x| (up(x, -1.0), up(x + 2.0, 1.0)))
                .to_vec(),
        };
        let parts = satins(&cut(satin(g.clone())));
        assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);
        let mut total = 0.0;
        for part in parts.iter().flatten() {
            assert!(off(part, &g) < 0.06, "{}", off(part, &g));
            total += length(part);
        }
        // Each part has the rungs of its side, also those near the cut.
        let rungs: Vec<usize> = parts.iter().flatten().map(|g| g.rungs.len()).collect();
        assert_eq!(rungs, [2, 2]);
        // Together they are the column and the join overlap (1 mm).
        assert!((total - length(&g) - 1.0).abs() < 0.01, "{total}");
        // The cut is at the split line, x = 0.
        let end = parts[0][0].rail_a.flatten(0.05)[0].points.last().copied().unwrap();
        assert!(end.x.abs() < 2.5, "{end:?}");
    }

    /// A part of a column has the spacing that the column has there.
    #[test]
    fn a_part_keeps_the_spacing_of_its_place() {
        let whole = Accordion {
            points: vec![(0.0, 1.0), (0.3, 3.0), (0.6, 1.5), (0.8, 4.0), (1.0, 2.0)],
        };
        for span in [(0.0, 0.5), (0.5, 1.0), (0.2, 0.9)] {
            let part = slice(&whole, span);
            for k in 0..=100 {
                let t = f64::from(k) / 100.0;
                let (a, b) = (part.factor(t), whole.factor(span.0 + t * (span.1 - span.0)));
                assert!((a - b).abs() < 1e-9, "{span:?} at {t}: {a} {b}");
            }
        }
    }

    /// The machine stops one time in each hooping, also for more columns.
    #[test]
    fn a_column_with_a_stop_stops_after_its_last_part() {
        // A zigzag that crosses the split line three times.
        let path = line(&[p(-150.0, -60.0), p(150.0, -20.0), p(-150.0, 20.0), p(150.0, 60.0)]);
        let mut d = Design::new("stop");
        d.add_thread("Blue", Rgb(0, 0, 200));
        d.add_object(ThreadId(0), satin(SatinGeometry::from_centerline(&path, 4.0)));
        std::sync::Arc::make_mut(&mut d.objects[0]).functions.stop = true;
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        d.hooping = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM);
        for o in d.hoopings(&hoop) {
            let stops: Vec<bool> = o
                .design
                .objects()
                .iter()
                .filter(|x| matches!(x.kind, ObjectKind::Satin { .. }))
                .map(|x| x.functions.stop)
                .collect();
            assert_eq!(stops, [false, true]);
        }
    }

    #[test]
    fn a_ring_is_two_open_columns_with_no_cut_at_its_seam() {
        // The seam of the ring (its start) is at the left, not at a split.
        let ring = |r: f64| {
            let pts: Vec<Point> = (0..180)
                .map(|k| {
                    let a = emb_geom::math::to_radians(180.0 + 2.0 * f64::from(k));
                    p(r * emb_geom::math::cos(a), 80.0 / 150.0 * r * emb_geom::math::sin(a))
                })
                .collect();
            Path::polygon(&pts)
        };
        let g = SatinGeometry {
            rail_a: ring(148.0),
            rail_b: ring(152.0),
            rungs: vec![],
        };
        let parts = satins(&cut(satin(g.clone())));
        assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);
        let total: f64 = parts.iter().flatten().map(length).sum();
        assert!((total - length(&g) - 2.0).abs() < 0.02, "{total} {}", length(&g));
        for part in parts.iter().flatten() {
            assert!(off(part, &g) < 0.06);
        }
    }

    /// A column along the split line goes to one hooping, also where it goes
    /// a little to the other side.
    #[test]
    fn a_column_along_the_split_line_is_not_cut_again_and_again() {
        let mid: Vec<Point> = (0..=160)
            .map(|k| {
                let y = -170.0 + 2.125 * f64::from(k);
                p(1.5 * emb_geom::math::sin(y / 3.0), y)
            })
            .collect();
        let mut d = Design::new("line");
        d.add_thread("Blue", Rgb(0, 0, 200));
        // A fill makes the design 2 × 2 hoopings.
        d.add_object(
            ThreadId(0),
            ObjectKind::Fill {
                outer: Path::rect(BBox::from_center_size(Point::ZERO, 340.0, 340.0)),
                holes: Vec::new(),
                params: Default::default(),
            },
        );
        d.add_object(ThreadId(0), satin(SatinGeometry::from_centerline(&line(&mid), 3.0)));
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        d.hooping = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM);
        let n: usize = d
            .hoopings(&hoop)
            .iter()
            .flat_map(|o| o.design.objects())
            .filter(|o| matches!(o.kind, ObjectKind::Satin { .. }))
            .count();
        assert_eq!(n, 2);
    }

    #[test]
    fn the_accordion_goes_on_over_the_cut() {
        let kind = ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&line(&[p(-150.0, 0.0), p(150.0, 0.0)]), 4.0),
            params: SatinParams {
                accordion: Some(Accordion {
                    points: vec![(0.0, 1.0), (1.0, 5.0)],
                }),
                ..Default::default()
            },
        };
        let mut ends = Vec::new();
        for o in &cut(kind) {
            let ObjectKind::Satin { params, .. } = &o.design.objects()[0].kind else {
                panic!()
            };
            let a = params.accordion.clone().unwrap();
            ends.push((a.factor(0.0), a.factor(1.0)));
        }
        assert!((ends[0].0 - 1.0).abs() < 1e-9 && (ends[1].1 - 5.0).abs() < 1e-9);
        assert!(
            (ends[0].1 - 3.0).abs() < 0.02 && (ends[1].0 - 3.0).abs() < 0.02,
            "{ends:?}"
        );
    }

    #[test]
    fn a_stitch_object_is_cut_at_its_needle_points() {
        // Rows of 4 mm stitches, 0.5 mm apart, each a bit farther.
        let mut path = Path::new();
        for r in 0..40 {
            let shift = f64::from(r % 4);
            let mut xs: Vec<f64> = (0..=75).map(|k| -150.0 + 4.0 * f64::from(k) - shift).collect();
            if r % 2 == 1 {
                xs.reverse();
            }
            for (i, x) in xs.iter().enumerate() {
                let q = p(*x, 0.5 * f64::from(r));
                path = if r == 0 && i == 0 {
                    path.move_to(q)
                } else {
                    path.line_to(q)
                };
            }
        }
        // A second line after a trim, all at the right.
        path = path.move_to(p(100.0, 40.0)).line_to(p(103.0, 40.0));
        let stitches = |path: &Path| -> Vec<(Point, Point)> {
            stitch_subpaths(path)
                .iter()
                .flat_map(|l| l.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>())
                .collect()
        };
        let all = stitches(&path);
        let outs = cut(ObjectKind::Stitches { path, trims: vec![1] });
        let mut found = vec![0; all.len()];
        for (k, o) in outs.iter().enumerate() {
            assert!(o.warnings.is_empty());
            assert_eq!(o.design.objects().len(), 1);
            let ObjectKind::Stitches { path, trims } = &o.design.objects()[0].kind else {
                panic!()
            };
            // One line: from row to row the needle goes on with a stitch.
            assert_eq!(stitch_subpaths(path).len(), 1 + k, "hooping {k}");
            assert_eq!(trims.len(), k);
            for s in stitches(path) {
                if let Some(i) = all.iter().position(|q| *q == s) {
                    found[i] += 1;
                }
                assert!(s.0.distance(s.1) <= 4.5);
            }
        }
        // Each stitch is in one hooping.
        assert!(found.iter().all(|n| *n == 1), "{found:?}");
    }

    #[test]
    fn a_far_part_starts_with_a_trim_and_ties() {
        // Two long lines 30 mm apart, joined at the right.
        let mut path = Path::new().move_to(p(-150.0, 0.0));
        for k in 1..=100 {
            path = path.line_to(p(-150.0 + 3.0 * f64::from(k), 0.0));
        }
        for k in 0..=100 {
            path = path.line_to(p(150.0 - 3.0 * f64::from(k), 30.0));
        }
        let outs = cut(ObjectKind::Stitches { path, trims: vec![] });
        let ObjectKind::Stitches { path, trims } = &outs[0].design.objects()[0].kind else {
            panic!()
        };
        let lines = stitch_subpaths(path);
        assert_eq!((lines.len(), trims.as_slice()), (2, &[1][..]));
        // The end at the cut: in by 0.6 mm and back. The start too.
        let l = &lines[0];
        let n = l.len();
        assert_eq!(l[n - 1], l[n - 3]);
        assert!((l[n - 2].distance(l[n - 1]) - TIE_MM).abs() < 1e-9);
        assert_eq!(lines[1][0], lines[1][2]);
        // The ends of the object have no new ties.
        assert_eq!(lines[0][1], p(-147.0, 0.0));
    }

    #[test]
    fn cross_stitch_is_cut_along_its_grid() {
        let mut x = CrossStitch::new(p(-150.0, 0.0), 2.5);
        for row in 0..10 {
            for col in 0..120 {
                x.cells.push(Cell {
                    row,
                    col,
                    part: CrossPart::Full,
                });
            }
        }
        // A backstitch line along all of the lower side, and a short one.
        x.lines = vec![[[0, 20], [240, 20]], [[118, 0], [122, 0]]];
        let outs = cut(ObjectKind::CrossStitch(Box::new(x.clone())));
        let mut cells = Vec::new();
        let mut long = 0;
        for o in &outs {
            assert!(o.warnings.is_empty());
            let ObjectKind::CrossStitch(part) = &o.design.objects()[0].kind else {
                panic!()
            };
            assert!(part.same_grid(&x));
            assert_eq!(part.cells.len(), 600);
            cells.extend(part.cells.clone());
            long += part
                .lines
                .iter()
                .filter(|l| l[0][1] == 20)
                .map(|l| l[1][0] - l[0][0])
                .sum::<i32>();
        }
        cells.sort_by_key(|c| (c.row, c.col));
        assert_eq!(cells, x.cells);
        assert_eq!(long, 240);
    }

    fn letter(parts: Vec<ObjectKind>, index: usize) -> Letter {
        Letter {
            text: "I".into(),
            line: 0,
            index,
            frame: Default::default(),
            center: Point::ZERO,
            parts,
            fixed: false,
            tuning: Vec::new(),
        }
    }

    fn lettering(letters: Vec<Letter>) -> ObjectKind {
        let l: Lettering = serde_json::from_value(serde_json::json!({
            "text": "I".repeat(letters.len()),
            "font": serde_json::to_value(crate::lettering::FontRef::default()).unwrap(),
            "height_mm": 20.0,
        }))
        .unwrap();
        ObjectKind::Lettering(Box::new(Lettering { letters, ..l }))
    }

    #[test]
    fn lettering_is_cut_between_letters() {
        let letters = (0..16)
            .map(|k| {
                let x = -155.0 + 20.0 * f64::from(k);
                let g = SatinGeometry::from_centerline(&line(&[p(x, -10.0), p(x + 12.0, 10.0)]), 4.0);
                letter(vec![satin(g)], k as usize)
            })
            .collect();
        let kind = lettering(letters);
        let outs = cut(kind.clone());
        let ObjectKind::Lettering(whole) = &kind else { panic!() };
        let mut all = Vec::new();
        for o in &outs {
            assert!(o.warnings.is_empty());
            assert_eq!(o.design.objects().len(), 1);
            let ObjectKind::Lettering(l) = &o.design.objects()[0].kind else {
                panic!()
            };
            all.extend(l.letters.clone());
        }
        assert_eq!(all, whole.letters, "whole letters, in their order");
    }

    #[test]
    fn a_letter_larger_than_the_hoop_is_cut_in_its_parts() {
        let bar = SatinGeometry::from_centerline(&line(&[p(-150.0, -60.0), p(150.0, -60.0)]), 8.0);
        let stem = SatinGeometry::from_centerline(&line(&[p(-140.0, -56.0), p(-140.0, 60.0)]), 8.0);
        let fill = ObjectKind::Fill {
            outer: Path::rect(BBox::from_center_size(p(0.0, 20.0), 280.0, 30.0)),
            holes: Vec::new(),
            params: Default::default(),
        };
        let outs = cut(lettering(vec![letter(vec![satin(bar), satin(stem), fill], 0)]));
        let kinds: Vec<Vec<&str>> = outs
            .iter()
            .map(|o| {
                assert!(o.warnings.is_empty(), "{:?}", o.warnings);
                let ObjectKind::Lettering(l) = &o.design.objects()[0].kind else {
                    panic!()
                };
                assert_eq!(l.letters.len(), 1);
                l.letters[0].parts.iter().map(ObjectKind::type_name).collect()
            })
            .collect();
        assert_eq!(kinds, [vec!["Satin", "Satin", "Fill"], vec!["Satin", "Fill"]]);
    }

    #[test]
    fn an_object_that_fits_another_hooping_goes_there_whole() {
        let mut d = Design::new("whole");
        d.add_thread("Blue", Rgb(0, 0, 200));
        d.add_object(
            ThreadId(0),
            ObjectKind::Fill {
                outer: Path::rect(BBox::from_center_size(Point::ZERO, 360.0, 100.0)),
                holes: Vec::new(),
                params: Default::default(),
            },
        );
        // More of it is at the left, but it goes farther to the right than
        // the left field does. The right field has room at the left.
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        let mut l = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM).unwrap();
        l.splits = vec![vec![p(20.0, -200.0), p(20.0, 200.0)]];
        l.hoopings[1].center.x = 60.0;
        l.hoopings[0].center.x = -120.0;
        d.hooping = Some(l);
        let g = SatinGeometry::from_centerline(&line(&[p(-50.0, 0.0), p(60.0, 0.0)]), 4.0);
        let id = d.add_object(ThreadId(0), satin(g));
        let outs = d.hoopings(&hoop);
        assert!(outs[0].design.object(id).is_none() && outs[1].design.object(id).is_some());
        assert!(outs.iter().all(|o| !o.warnings.iter().any(|w| w.contains("Satin"))));
    }

    /// Stitches longer than the field (a letter of 40 cm): the parts of each
    /// stitch, side by side.
    #[test]
    fn a_very_wide_column_is_cut_along_its_length() {
        let g = SatinGeometry {
            rail_a: line(&[p(-150.0, -20.0), p(-150.0, 20.0)]),
            rail_b: line(&[p(150.0, -20.0), p(150.0, 20.0)]),
            rungs: vec![],
        };
        let parts = satins(&cut(satin(g)));
        assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);
        let ends: Vec<BBox> = parts
            .iter()
            .flatten()
            .map(|g| g.rail_a.control_bbox().unwrap().union(g.rail_b.control_bbox().unwrap()))
            .collect();
        assert!(
            (ends[0].min.x + 150.0).abs() < 1e-6 && (ends[0].max.x - 0.5).abs() < 1e-6,
            "{ends:?}"
        );
        assert!(
            (ends[1].min.x + 0.5).abs() < 1e-6 && (ends[1].max.x - 150.0).abs() < 1e-6,
            "{ends:?}"
        );
        assert!(ends.iter().all(|b| (b.height() - 40.0).abs() < 1e-6));
    }

    /// A layout with two hoopings and a split line at x = 20, on a design
    /// 360 mm wide (the fill, that later objects do not cover).
    fn two_hoopings(x: [f64; 2]) -> (Design, HoopPreset) {
        let mut d = Design::new("order");
        d.add_thread("Blue", Rgb(0, 0, 200));
        d.add_thread("Red", Rgb(200, 0, 0));
        d.add_object(
            ThreadId(0),
            ObjectKind::Fill {
                outer: Path::rect(BBox::from_center_size(p(0.0, -60.0), 360.0, 20.0)),
                holes: Vec::new(),
                params: Default::default(),
            },
        );
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        let mut l = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM).unwrap();
        l.splits = vec![vec![p(20.0, -200.0), p(20.0, 200.0)]];
        // The fields go 125 mm to each side.
        l.hoopings[0].center = p(x[0], 0.0);
        l.hoopings[1].center = p(x[1], 0.0);
        d.hooping = Some(l);
        (d, hoop)
    }

    /// The object on top at `at` after all hoopings are sewn: the thread.
    fn on_top(outs: &[HoopingOut], at: Point) -> Option<ThreadId> {
        outs.iter()
            .flat_map(|o| o.design.objects())
            .rev()
            .find(|o| {
                let kinds: Vec<&ObjectKind> = match &o.kind {
                    ObjectKind::Lettering(l) => l.parts().collect(),
                    k => vec![k],
                };
                let area = kinds.into_iter().filter_map(crate::shaping::area_of).flatten();
                area.into_iter().any(|r| r.contains(at))
            })
            .map(|o| o.thread)
    }

    fn bar(x: (f64, f64), y: f64, width: f64) -> ObjectKind {
        satin(SatinGeometry::from_centerline(&line(&[p(x.0, y), p(x.1, y)]), width))
    }

    fn block(x: (f64, f64), height: f64) -> ObjectKind {
        ObjectKind::Fill {
            outer: Path::rect(BBox::new(p(x.0, -height / 2.0), p(x.1, height / 2.0))),
            holes: Vec::new(),
            params: Default::default(),
        }
    }

    /// The audit of P33: an object that goes whole to a later hooping must
    /// not cover an object that is on top of it.
    #[test]
    fn an_object_does_not_go_whole_over_an_object_on_top_of_it() {
        let (mut d, hoop) = two_hoopings([-120.0, 60.0]);
        d.add_object(ThreadId(0), bar((-50.0, 60.0), 0.0, 12.0));
        d.add_object(ThreadId(1), bar((-45.0, -25.0), 0.0, 4.0));
        let outs = d.hoopings(&hoop);
        // The field of hooping 1 ends before the split line: this is the
        // warning of the first fill.
        let of_first = |w: &String| w.contains("#1");
        assert!(outs.iter().flat_map(|o| &o.warnings).all(of_first));
        assert_eq!(on_top(&outs, p(-35.0, 0.0)), Some(ThreadId(1)), "red is on top");
        for x in [-49.0, -10.0, 19.0, 21.0, 59.0] {
            assert_eq!(on_top(&outs, p(x, 0.0)), Some(ThreadId(0)), "{x}");
        }
        // The other way round: an object on top that is whole in an earlier
        // hooping than the object under it.
        let (mut d, hoop) = two_hoopings([-60.0, 60.0]);
        d.add_object(ThreadId(0), block((-40.0, 100.0), 30.0));
        d.add_object(ThreadId(1), bar((-60.0, 45.0), 0.0, 4.0));
        let outs = d.hoopings(&hoop);
        // The field of hooping 1 ends before the split line: this is the
        // warning of the first fill.
        let of_first = |w: &String| w.contains("#1");
        assert!(outs.iter().flat_map(|o| &o.warnings).all(of_first));
        for x in [-59.0, -30.0, 10.0, 19.0, 21.0, 30.0, 44.0] {
            assert_eq!(on_top(&outs, p(x, 0.0)), Some(ThreadId(1)), "{x}");
        }
    }

    /// Stitches so long that each object fits only one hooping: the order
    /// cannot be right, and the program says which objects.
    #[test]
    fn an_order_that_cannot_be_right_gives_a_warning() {
        let (mut d, hoop) = two_hoopings([-60.0, 60.0]);
        let wide = |x: f64| satin(SatinGeometry::from_centerline(&line(&[p(x, -10.0), p(x, 10.0)]), 230.0));
        d.add_object(ThreadId(0), wide(65.0));
        d.add_object(ThreadId(1), wide(-65.0));
        let outs = d.hoopings(&hoop);
        let warnings: Vec<&String> = outs.iter().flat_map(|o| &o.warnings).collect();
        assert!(
            outs[1]
                .warnings
                .iter()
                .any(|w| w.contains("#2") && w.contains("covers a part of object #3")),
            "{warnings:?}"
        );
        // With a layout that has no such place there is no warning.
        let (mut d, hoop) = two_hoopings([-60.0, 60.0]);
        d.add_object(ThreadId(0), wide(-65.0));
        d.add_object(ThreadId(1), wide(65.0));
        assert!(
            d.hoopings(&hoop)
                .iter()
                .all(|o| !o.warnings.iter().any(|w| w.contains("covers")))
        );
    }

    /// A letter over the split line, on a fill that is cut there: the part of
    /// the fill in the later hooping does not cover the letter. A column on
    /// a slant too, where its cut is not along the split line.
    #[test]
    fn what_is_on_a_cut_fill_stays_on_top() {
        let stem = |x: f64| SatinGeometry::from_centerline(&line(&[p(x, -10.0), p(x, 10.0)]), 6.0);
        let over = [
            (lettering(vec![letter(vec![satin(stem(18.0))], 0)]), 18.0),
            (
                satin(SatinGeometry::from_centerline(
                    &line(&[p(-70.0, -90.0), p(110.0, 90.0)]),
                    10.0,
                )),
                20.0,
            ),
        ];
        for (kind, x) in over {
            let (mut d, hoop) = two_hoopings([-60.0, 85.0]);
            d.add_object(ThreadId(0), block((-150.0, 150.0), 60.0));
            d.add_object(ThreadId(1), kind.clone());
            let outs = d.hoopings(&hoop);
            let area = match &kind {
                ObjectKind::Lettering(l) => crate::shaping::area_of(l.parts().next().unwrap()),
                k => crate::shaping::area_of(k),
            }
            .unwrap();
            let mut n = 0;
            for i in 0..60 {
                for j in 0..60 {
                    let q = p(x - 14.75 + 0.5 * f64::from(i), -14.75 + 0.5 * f64::from(j));
                    if area.iter().any(|r| r.contains(q)) {
                        n += 1;
                        assert_eq!(on_top(&outs, q), Some(ThreadId(1)), "{q:?} in {}", kind.type_name());
                    }
                }
            }
            assert!(n > 100);
        }
    }

    /// The bands of a column with stitches longer than the field sew the
    /// same places as before the cut, not a band of each part.
    #[test]
    fn a_band_of_a_very_wide_column_stays_the_band() {
        let whole = SatinGeometry {
            rail_a: line(&[p(-150.0, -20.0), p(-150.0, 20.0)]),
            rail_b: line(&[p(150.0, -20.0), p(150.0, 20.0)]),
            rungs: vec![],
        };
        for index in 0..3 {
            let band = crate::ColumnBand {
                index,
                count: 3,
                overlap_mm: 0.0,
            };
            let kind = ObjectKind::Satin {
                geometry: whole.clone(),
                params: SatinParams {
                    band: Some(band),
                    ..Default::default()
                },
            };
            let x0 = -150.0 + 100.0 * f64::from(index);
            let mut sewn: Option<BBox> = None;
            for o in cut(kind).iter().flat_map(|o| o.design.objects()) {
                let ObjectKind::Satin { geometry, params } = &o.kind else {
                    panic!()
                };
                let g = match params.active_band() {
                    Some(b) => geometry.band(&b).unwrap(),
                    None => geometry.clone(),
                };
                let b = g.rail_a.control_bbox().unwrap().union(g.rail_b.control_bbox().unwrap());
                assert!(b.min.x > x0 - 0.01 && b.max.x < x0 + 100.01, "band {index}: {b:?}");
                sewn = Some(sewn.map_or(b, |s| s.union(b)));
            }
            let sewn = sewn.unwrap();
            assert!((sewn.width() - 100.0).abs() < 0.01, "band {index}: {sewn:?}");
        }
    }

    /// A stitch longer than the field that goes over the split line three
    /// times: all of its parts sew.
    #[test]
    fn all_parts_of_a_very_wide_column_sew() {
        let whole = SatinGeometry {
            rail_a: line(&[p(-150.0, -20.0), p(-150.0, 20.0)]),
            rail_b: line(&[p(150.0, -20.0), p(150.0, 20.0)]),
            rungs: vec![],
        };
        let mut d = Design::new("wide");
        d.add_thread("Blue", Rgb(0, 0, 200));
        d.add_object(ThreadId(0), satin(whole));
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        let mut l = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM).unwrap();
        l.marks = false;
        // An S on its side.
        l.splits = vec![
            [
                (0.0, -200.0),
                (0.0, -8.0),
                (40.0, 12.0),
                (40.0, -12.0),
                (-40.0, 8.0),
                (0.0, 14.0),
                (0.0, 200.0),
            ]
            .map(|(x, y)| p(x, y))
            .to_vec(),
        ];
        d.hooping = Some(l);
        let outs = d.hoopings(&hoop);
        let areas: Vec<Region> = outs
            .iter()
            .flat_map(|o| o.design.objects())
            .filter_map(|o| crate::shaping::area_of(&o.kind))
            .flatten()
            .collect();
        let (mut open, mut all) = (Vec::new(), 0);
        for i in 0..299 {
            for j in 0..39 {
                let q = p(-149.0 + f64::from(i), -19.0 + f64::from(j));
                all += 1;
                if !areas.iter().any(|r| r.contains(q)) {
                    open.push(q);
                }
            }
        }
        assert!(open.is_empty(), "{} of {all} are open: {:?}", open.len(), &open[..3]);
    }

    /// Line 1 to the right, a trim, line 2 back to the left 3 mm above, and
    /// line 3 near its end: the trim stays between line 1 and line 2.
    #[test]
    fn a_trim_at_the_cut_stays_in_its_place() {
        let row = |y: f64, back: bool| {
            let mut pts: Vec<Point> = (0..=100).map(|k| p(-150.0 + 3.0 * f64::from(k), y)).collect();
            if back {
                pts.reverse();
            }
            line(&pts)
        };
        let end = line(&[p(-150.0, 4.0), p(-147.0, 4.0), p(-144.0, 4.0)]);
        let path = Path::joined([&row(0.0, false), &row(3.0, true), &end]);
        let outs = cut(ObjectKind::Stitches { path, trims: vec![1] });
        let ObjectKind::Stitches { path, trims } = &outs[0].design.objects()[0].kind else {
            panic!()
        };
        let lines = stitch_subpaths(path);
        assert_eq!((lines.len(), trims.as_slice()), (3, &[1][..]));
        assert!(lines[0].iter().all(|q| q.y == 0.0) && lines[1].iter().all(|q| q.y == 3.0));
    }

    /// Damaged and very large values: no panic, no value that is not a
    /// number, and no part is lost.
    #[test]
    fn wrong_values_do_not_stop_the_cut() {
        let dot = p(3.0, 3.0);
        let kinds = [
            satin(SatinGeometry {
                rail_a: line(&[dot, dot]),
                rail_b: line(&[p(-150.0, 0.0), p(150.0, 0.0)]),
                rungs: vec![(dot, dot)],
            }),
            satin(SatinGeometry {
                rail_a: line(&[p(-9e5, 0.0), p(9e5, 0.0)]),
                rail_b: line(&[p(9e5, 5.0), p(-9e5, 5.0)]),
                rungs: vec![(p(0.0, 0.0), p(0.0, 5.0)); 3],
            }),
            // Wider than the field: cut along the column.
            satin(SatinGeometry {
                rail_a: line(&[p(-300.0, -200.0), p(300.0, -200.0)]),
                rail_b: line(&[p(-300.0, 200.0), p(300.0, 200.0)]),
                rungs: vec![],
            }),
            ObjectKind::Stitches {
                path: line(&[p(-9e5, 0.0), p(9e5, 0.0), p(9e5, 0.0)]).move_to(p(5.0, 5.0)),
                trims: vec![0, 1, 7, usize::MAX],
            },
            ObjectKind::CrossStitch(Box::new(CrossStitch {
                lines: vec![[[-200_000, 0], [200_000, 7]], [[-200_000, 0], [200_000, 0]]],
                ..CrossStitch::new(Point::ZERO, 2.5)
            })),
            lettering(vec![
                letter(vec![], 0),
                letter(vec![satin(SatinGeometry::default())], 1),
            ]),
        ];
        let hoop = HoopCatalog::builtin().get("topaz20_crown").unwrap().clone();
        for kind in kinds {
            let mut d = Design::new("wrong");
            d.add_thread("Blue", Rgb(0, 0, 200));
            d.add_object(
                ThreadId(0),
                ObjectKind::Fill {
                    outer: Path::rect(BBox::from_center_size(Point::ZERO, 360.0, 260.0)),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            );
            d.hooping = HoopingLayout::auto(&d, &hoop, DEFAULT_OVERLAP_MM, DEFAULT_MARGIN_MM);
            for join in [0.0, 1.0, -4.0, 500.0] {
                let mut d = d.clone();
                d.hooping.as_mut().unwrap().join_mm = join;
                let name = kind.type_name();
                d.add_object(ThreadId(0), kind.clone());
                let outs = d.hoopings(&hoop);
                let n = outs
                    .iter()
                    .flat_map(|o| o.design.objects())
                    .filter(|o| o.type_name() == name)
                    .inspect(|o| {
                        let b = o.control_bbox();
                        assert!(b.is_none_or(|b| b.min.x.is_finite() && b.max.y.is_finite()), "{name}");
                    })
                    .count();
                assert!(n >= 1, "{name} {join}");
            }
        }
    }
}
