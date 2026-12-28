//! Strands (P18 view plan, Milestone 3, ADR 0124): the stitches of a
//! stitch plan as the surface of the view needs them. A strand is one
//! stitch with its thread (color, kind, weight) and the foam under it.
//!
//! The stitch plan does not mark which stitches are underlay. The surface
//! does not need it: the underlay sews first, so the stitches of the top
//! lie on it ([`crate::surface`]).
//!
//! [`pieces`] gives what is not thread (ADR 0128): appliqué fabric,
//! rhinestones, the padding of trapunto fills and the holes of the cut
//! lines of cutting needles. The cut lines are not thread ([`Marks::cuts`]).
//!
//! The fabric pulls the stitches in (P24 Milestone 2, [`Marks::pulls`]):
//! along each line of stitches, the needle points move in by the pull of
//! the fabric. The pull compensation of an object puts its needle points
//! out by about that much, so the view shows the stitches where the
//! sew-out has them: on the outline. The stitch file does not change.

use std::ops::Range;

use emb_geom::{Path, Point};
use emb_model::{
    Design, FabricCatalog, ObjectId, ObjectKind, Rgb, SatinParams, StitchDesign, StitchKind, StitchRecord, ThreadKind,
};

use crate::FALLBACK_COLOR;
use crate::cloth::ClothMap;
use crate::surface::{Piece, PieceKind};

/// The height of puff foam under its columns, mm (3 mm foam, pressed by
/// the stitches).
pub const FOAM_MM: f64 = 2.0;
/// The height of the padding under a trapunto fill, mm.
pub const PAD_MM: f64 = 1.5;
/// The width of the hole that a cut line that is not closed makes, mm.
pub const SLIT_MM: f64 = 0.25;

/// What the objects of a design do to their stitches in the view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    /// The record ranges that sew over foam (puff columns and puff
    /// lettering), with the height of the foam.
    pub lifts: Vec<(Range<usize>, f64)>,
    /// The record ranges of cut lines (cutting needles, ADR 0051): they are
    /// not thread, they cut holes ([`pieces`]).
    pub cuts: Vec<Range<usize>>,
    /// The record ranges that the fabric pulls in, with the pull
    /// ([`pull_points`]).
    pub pulls: Vec<(Range<usize>, Pull)>,
    /// The cords (P31, ADR 0326).
    pub cords: Vec<CordMark>,
}

/// The pull of the fabric on a line of stitches, at each end of the line,
/// mm (P24 Milestone 2). A line is stitches that go on in one direction:
/// a stitch of a satin column is a line of one stitch, a row of a fill is
/// a line of more stitches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    /// A line of one stitch.
    pub single_mm: f64,
    /// A line of more stitches.
    pub line_mm: f64,
}

/// Stitches go on in one line when the angle between each of them and the
/// first stitch of the line is less than 30° (its cosine): a curve is more
/// lines.
const LINE_COS: f64 = 0.866;
/// The pull of the base fabric (woven cotton) on a row of a fill, mm. It is
/// less than on a satin stitch: the stitches of a row are short, and the
/// rows next to it hold it (the needle points of a tatami are offset). The
/// base settings of a fill have no pull compensation, so a fill shows a
/// little inside its outline, as it sews.
pub const FILL_PULL_MM: f64 = 0.1;
/// A line moves in at each end by at most this part of its length.
const PULL_MAX_PART: f64 = 0.25;
/// Two lines go back and forth when the cosine of the angle between them
/// is less than this (they go back).
const BACK_COS: f64 = -0.5;
/// ... and the free ends of two lines next to each other are this near, mm
/// (the stitches of a satin, the rows of an open zigzag), or the line
/// between two rows is this short (the step of a fill along its edge).
const ZIG_MM: f64 = 4.0;
/// A line that comes back into the needle holes of the line before it
/// (a bean stitch, a lock) is a run: its ends are this near, mm.
const SAME_HOLE_MM: f64 = 0.05;

/// One stitch on the fabric.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strand {
    pub a: Point,
    pub b: Point,
    pub color: Rgb,
    pub kind: ThreadKind,
    pub weight: u16,
    /// The foam under the stitch (puff), mm; 0 for none.
    pub lift_mm: f64,
    /// The record of the plan at the end of the stitch: the stitch player
    /// shows the stitch from this record on.
    pub record: u32,
    /// A part of a cord (P31, ADR 0326), not a stitch: its width.
    pub cord: Option<CordPart>,
}

/// A part of a cord that lies on the fabric and on the stitches before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CordPart {
    pub width_mm: f64,
    /// The length of the cord before this part, mm (its twist goes on).
    pub at_mm: f64,
}

impl Strand {
    /// The width of the thread or of the cord, mm.
    pub fn width_mm(&self) -> f64 {
        self.cord
            .map_or_else(|| emb_model::thread::width_mm(self.weight), |c| c.width_mm)
    }
}

/// A cord of the design in output coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct CordMark {
    /// The records of its object: the operator lays the cord at the first
    /// stop in them.
    pub records: Range<usize>,
    pub cord: emb_model::Cord,
    pub lines: Vec<Vec<Point>>,
}

impl CordMark {
    /// The record before which the cord is laid: the stop of the object (a
    /// machine with no stops: the trim after the line that shows the
    /// place).
    fn place(&self, records: &[StitchRecord]) -> usize {
        let end = self.records.end.min(records.len());
        let start = self.records.start.min(end);
        let first = |kind| records[start..end].iter().position(|r| r.kind == kind);
        first(StitchKind::Stop)
            .or_else(|| first(StitchKind::Trim))
            .map_or(start, |i| start + i)
    }

    /// The parts of the cord.
    fn strands(&self, record: usize) -> impl Iterator<Item = Strand> + '_ {
        self.lines.iter().flat_map(move |line| {
            let mut at_mm = 0.0;
            line.windows(2).map(move |w| {
                let cord = CordPart {
                    width_mm: self.cord.width_mm,
                    at_mm,
                };
                at_mm += w[0].distance(w[1]);
                Strand {
                    a: w[0],
                    b: w[1],
                    color: self.cord.color,
                    // A cord has no shine.
                    kind: ThreadKind::Cotton,
                    weight: emb_model::thread::DEFAULT_WEIGHT,
                    lift_mm: 0.0,
                    record: record as u32,
                    cord: Some(cord),
                }
            })
        })
    }
}

/// The cords of the design as parts, each with the place in the records
/// where it is laid (in the order of these places).
fn cord_strands(records: &[StitchRecord], marks: &Marks) -> std::vec::IntoIter<(usize, Vec<Strand>)> {
    let mut out: Vec<(usize, Vec<Strand>)> = (marks.cords.iter())
        .map(|c| {
            let at = c.place(records);
            (at, c.strands(at).collect())
        })
        .collect();
    out.sort_by_key(|(at, _)| *at);
    out.into_iter()
}

/// The segments of a plan ([`crate::segments`]) with the cords of the
/// design between them, each where it is laid.
pub fn segments_with_cords(design: &StitchDesign, marks: &Marks) -> Vec<crate::Segment> {
    if marks.cords.is_empty() {
        return crate::segments(design);
    }
    let mut out = Vec::new();
    let mut from = 0;
    let all = crate::segments_at(design);
    for (at, parts) in cord_strands(&design.records, marks) {
        let to = from + all[from..].partition_point(|(i, _)| *i < at);
        out.extend(all[from..to].iter().map(|(_, s)| *s));
        from = to;
        out.extend(parts.into_iter().map(|p| crate::Segment {
            a: p.a,
            b: p.b,
            color: p.color,
            kind: crate::SegmentKind::Stitch,
            thread_kind: p.kind,
            thread_weight: p.weight,
            cord: p.cord,
        }));
    }
    out.extend(all[from..].iter().map(|(_, s)| *s));
    out
}

/// The stitches of `design` in sew order (jumps and the movements after a
/// trim are not stitches). The records in a range of `marks.lifts` have the
/// foam of the range under them; the records of `marks.cuts` are not
/// thread.
pub fn strands(design: &StitchDesign, marks: &Marks) -> Vec<Strand> {
    let lifts = &marks.lifts;
    let mut pos: Vec<Point> = design.records.iter().map(|r| r.pos).collect();
    for (range, pull) in &marks.pulls {
        pull_points(&design.records, range.clone(), *pull, &mut pos);
    }
    // The cuts and the lift of each record: a design can have thousands of
    // ranges.
    let n = design.records.len();
    let of = |r: &std::ops::Range<usize>| r.start.min(n)..r.end.min(n).max(r.start.min(n));
    let mut is_cut = vec![false; if marks.cuts.is_empty() { 0 } else { n }];
    for c in &marks.cuts {
        is_cut[of(c)].fill(true);
    }
    let mut lift = vec![0.0; if lifts.is_empty() { 0 } else { n }];
    // The first range that has a record gives its lift.
    for (range, mm) in lifts.iter().rev() {
        lift[of(range)].fill(*mm);
    }
    let mut out = Vec::with_capacity(design.records.len());
    let mut thread_index = 0usize;
    let mut last: Option<Point> = None;
    let mut cut = false;
    let thread = |i: usize| design.threads.get(i);
    let mut cords = cord_strands(&design.records, marks).peekable();
    for (i, r) in design.records.iter().enumerate() {
        while let Some((_, parts)) = cords.next_if(|(at, _)| *at <= i) {
            out.extend(parts);
        }
        match r.kind {
            StitchKind::Stitch | StitchKind::Jump => {
                let p = pos[i];
                if let Some(a) = last
                    && a != p
                    && r.kind == StitchKind::Stitch
                    && !cut
                    && !is_cut.get(i).copied().unwrap_or(false)
                {
                    let t = thread(thread_index);
                    out.push(Strand {
                        a,
                        b: p,
                        color: t.map_or(FALLBACK_COLOR, |t| t.color),
                        kind: t.map_or(ThreadKind::default(), |t| t.kind),
                        weight: t.map_or(emb_model::thread::DEFAULT_WEIGHT, |t| t.weight),
                        lift_mm: lift.get(i).copied().unwrap_or(0.0),
                        record: i as u32,
                        cord: None,
                    });
                }
                if r.kind == StitchKind::Stitch {
                    cut = false;
                }
                last = Some(p);
            }
            StitchKind::Trim => cut = true,
            StitchKind::ColorChange => {
                thread_index += 1;
                cut = true;
            }
            StitchKind::Slow | StitchKind::Fast | StitchKind::Stop | StitchKind::FrameOut | StitchKind::End => {}
        }
    }
    out
}

/// The marks of the objects of `design`: the foam under puff columns and
/// puff lettering, the cut lines and the pull of the fabric. `spans` are
/// the objects of the stitch plan and their records.
///
/// The pull of the fabric (P24 Milestone 2) is the pull compensation that
/// the base settings give a satin column (on woven cotton, the base
/// fabric) or [`FILL_PULL_MM`] for a fill, and the `pull_mm` of the fabric
/// of the design: the fabric pulls a column with the base settings back to
/// its outline. The pull is a pull of the stitches: a line of one stitch
/// (a satin stitch, a row of a fill in a narrow place) gets the pull of
/// satin. A longer line gets the pull of a fill (a row of a fill), but in a
/// satin column and in appliqué the pull of satin (the split stitches of a
/// wide column). Only lines that go back and forth are pulled
/// ([`pull_points`]): runs, steps along an edge and bean stitches are not,
/// also in lettering and stitch objects. Running and cross-stitch objects
/// and the bands of a column (`SatinParams::band`: the bands pull on the
/// same line from the two sides, so they get no pull; the audit of P24)
/// get no pull. The fabric is the fabric of the design in the built-in
/// catalog (a fabric that is not in it pulls as woven cotton).
pub fn marks(design: &Design, spans: impl IntoIterator<Item = (ObjectId, Range<usize>)>) -> Marks {
    let mut m = Marks::default();
    static FABRICS: std::sync::LazyLock<FabricCatalog> = std::sync::LazyLock::new(FabricCatalog::builtin);
    let fabric = FABRICS.of(design).pull_mm;
    let satin = (SatinParams::default().pull_compensation_mm + fabric).max(0.0);
    let fill = (FILL_PULL_MM + fabric).max(0.0);
    for (id, r) in spans {
        let kind = design.object(id).map(|o| &o.kind);
        match kind {
            Some(ObjectKind::Satin { params, .. }) if params.puff => m.lifts.push((r.clone(), FOAM_MM)),
            Some(ObjectKind::Lettering(l)) if l.satin.puff => m.lifts.push((r.clone(), FOAM_MM)),
            Some(ObjectKind::Running { params, .. }) if params.cut => m.cuts.push(r.clone()),
            Some(ObjectKind::Running { params, .. }) if params.cording => m.cords.extend(cord_mark(design, id, &r)),
            _ => {}
        }
        let pull = match kind {
            Some(ObjectKind::Satin { params, .. }) if params.active_band().is_some() => None,
            Some(ObjectKind::Satin { .. } | ObjectKind::Applique { .. }) => Some((satin, satin)),
            Some(ObjectKind::Fill { .. } | ObjectKind::Lettering(_) | ObjectKind::Stitches { .. }) => {
                Some((satin, fill))
            }
            _ => None,
        };
        if let Some((single_mm, line_mm)) = pull
            && (single_mm > 0.0 || line_mm > 0.0)
        {
            m.pulls.push((r, Pull { single_mm, line_mm }));
        }
    }
    m
}

/// The cord of the object `id` with the records `records`.
fn cord_mark(design: &Design, id: ObjectId, records: &Range<usize>) -> Option<CordMark> {
    let to_out = design.output_transform();
    let placed = design.cord_of(id)?;
    Some(CordMark {
        records: records.clone(),
        cord: placed.cord,
        lines: placed
            .lines
            .iter()
            .map(|l| {
                let mut pts: Vec<Point> = l.points.iter().map(|p| to_out.apply(*p)).collect();
                if l.closed {
                    pts.push(pts[0]);
                }
                pts
            })
            .collect(),
    })
}

/// Moves the needle points of the records `range` of `records` in by the
/// pull of the fabric (P24 Milestone 2): along each line of stitches (see
/// [`Pull`]) that goes back and forth with the lines next to it, the points
/// go toward the middle of the line, so its ends move in by the pull (at
/// most [`PULL_MAX_PART`] of its length) and the points between them in
/// proportion. A line goes back and forth when a line next to it goes back
/// with its free end [`ZIG_MM`] or nearer (a satin), or the line after the
/// next goes back over a line of [`ZIG_MM`] or shorter (the rows of a fill
/// and their step); not when the line next to it comes back into the same
/// needle holes (a bean stitch). A needle point at the end of two
/// lines (the turn of a satin stitch, the end of a row) moves as the line
/// that moves it more. `pos` are the needle points of all records.
pub fn pull_points(records: &[StitchRecord], range: Range<usize>, pull: Pull, pos: &mut [Point]) {
    let end = range.end.min(records.len()).min(pos.len());
    let start = range.start.min(end);
    if end - start < 2 {
        return;
    }
    // The stitch that ends at record k goes from k - 1 to k.
    let stitch = |k: usize| {
        k > start
            && records[k].kind == StitchKind::Stitch
            && matches!(records[k - 1].kind, StitchKind::Stitch | StitchKind::Jump)
            && records[k].pos != records[k - 1].pos
    };
    let dir = |k: usize| {
        let (a, b) = (records[k - 1].pos, records[k].pos);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l = (dx * dx + dy * dy).sqrt();
        (dx / l, dy / l)
    };
    // The lines: the stitches that go on in the direction of the first.
    // `joined`: the line starts where the line before it ends.
    struct Line {
        first: usize,
        last: usize,
        a: Point,
        b: Point,
        len: f64,
        dir: (f64, f64),
        joined: bool,
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut k = start + 1;
    while k < end {
        if !stitch(k) {
            k += 1;
            continue;
        }
        let first = k - 1;
        let mut last = k;
        let d0 = dir(k);
        while last + 1 < end && stitch(last + 1) {
            let d1 = dir(last + 1);
            if d0.0 * d1.0 + d0.1 * d1.1 < LINE_COS {
                break;
            }
            last += 1;
        }
        let (a, b) = (records[first].pos, records[last].pos);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = (dx * dx + dy * dy).sqrt();
        let joined = lines.last().is_some_and(|l| l.last == first);
        lines.push(Line {
            first,
            last,
            a,
            b,
            len,
            dir: if len > 1e-9 { (dx / len, dy / len) } else { (0.0, 0.0) },
            joined,
        });
        k = last + 1;
    }
    // A line is pulled where it goes back and forth with the lines next to
    // it (the stitches of a satin, the rows of a fill): a line next to it
    // goes back with its free end near, or the line after the next goes
    // back over a short line between (the step of a fill along its edge).
    // A step, a run and a stitch back into the same holes (a bean stitch,
    // a lock) are not pulled (the audit of P24: the steps of a fill moved
    // the ends of its rows along the edge, and bean stitches lost their
    // holes).
    let back = |i: usize, j: usize| {
        let (p, q) = (&lines[i], &lines[j]);
        p.dir.0 * q.dir.0 + p.dir.1 * q.dir.1 < BACK_COS
    };
    // `pt` is in a needle hole of `line`.
    let in_hole =
        |line: &Line, pt: Point| (line.first..=line.last).any(|r| records[r].pos.distance(pt) <= SAME_HOLE_MM);
    let zig = |i: usize| {
        let n = lines.len();
        let near = |j: usize| {
            // `p` and the line `q` after it, joined to it.
            let (p, q) = (&lines[i.min(j)], &lines[i.max(j)]);
            q.joined && back(i, j) && p.a.distance(q.b) <= ZIG_MM && !in_hole(p, q.b) && !in_hole(q, p.a)
        };
        let over = |j: usize| {
            let m = (i + j) / 2;
            lines[m].joined && lines[m.max(i).max(j)].joined && lines[m].len <= ZIG_MM && back(i, j)
        };
        (i > 0 && near(i - 1))
            || (i + 1 < n && near(i + 1))
            || (i > 1 && lines[i].joined && over(i - 2))
            || (i + 2 < n && lines[i + 1].joined && over(i + 2))
    };
    // The move of each record and its length (squared).
    let mut moves: Vec<(f64, f64, f64)> = vec![(0.0, 0.0, 0.0); end - start];
    for (i, line) in lines.iter().enumerate() {
        if !zig(i) {
            continue;
        }
        let Line {
            first,
            last,
            a,
            len,
            dir: (ux, uy),
            ..
        } = *line;
        let p = if last - first == 1 {
            pull.single_mm
        } else {
            pull.line_mm
        };
        let e = p.min(PULL_MAX_PART * len);
        if len > 1e-6 && e > 0.0 {
            // Each point goes toward the middle: the length becomes
            // `len - 2e`.
            let scale = 2.0 * e / len;
            for j in first..=last {
                let q = records[j].pos;
                let t = ((q.x - a.x) * ux + (q.y - a.y) * uy).clamp(0.0, len);
                let m = (len / 2.0 - t) * scale;
                let (mx, my) = (ux * m, uy * m);
                let size = mx * mx + my * my;
                let slot = &mut moves[j - start];
                if size > slot.2 {
                    *slot = (mx, my, size);
                }
            }
        }
    }
    for (j, (mx, my, _)) in moves.into_iter().enumerate() {
        let q = &mut pos[start + j];
        q.x += mx;
        q.y += my;
    }
}

/// The rings of `paths` in output coordinates (`to_out`).
fn rings_of<'a>(paths: impl IntoIterator<Item = &'a Path>, to_out: &emb_geom::Transform) -> Vec<Vec<Point>> {
    paths
        .into_iter()
        .flat_map(|p| p.flatten(0.1))
        .map(|pl| pl.points.iter().map(|q| to_out.apply(*q)).collect())
        .collect()
}

/// The lines of `parts` joined where an end of one is at an end of another
/// (the cutting needles cut a line in parts by direction), with `true` for
/// a line that closes.
fn join_lines(mut parts: Vec<Vec<Point>>) -> Vec<(Vec<Point>, bool)> {
    const NEAR: f64 = 0.05;
    let near = |a: Point, b: Point| (a.x - b.x).abs() <= NEAR && (a.y - b.y).abs() <= NEAR;
    let mut out = Vec::new();
    while let Some(mut line) = parts.pop() {
        while let (Some(&first), Some(&last)) = (line.first(), line.last()) {
            if line.len() > 2 && near(first, last) {
                line.pop();
                out.push((line, true));
                break;
            }
            let next = parts
                .iter()
                .position(|p| p.first().is_some_and(|q| near(*q, last)) || p.last().is_some_and(|q| near(*q, last)));
            let Some(k) = next else {
                out.push((line, false));
                break;
            };
            let mut p = parts.swap_remove(k);
            if !p.first().is_some_and(|q| near(*q, last)) {
                p.reverse();
            }
            line.extend(p.into_iter().skip(1));
        }
    }
    out
}

/// A thin ring round an open line (a slit `SLIT_MM` wide).
fn slit(points: &[Point]) -> Vec<Point> {
    let half = SLIT_MM / 2.0;
    let side = |k: usize| {
        let (a, b) = (points[k.saturating_sub(1)], points[(k + 1).min(points.len() - 1)]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        (-dy / len * half, dx / len * half)
    };
    let left = (0..points.len()).map(|k| {
        let (nx, ny) = side(k);
        Point::new(points[k].x + nx, points[k].y + ny)
    });
    let right: Vec<Point> = (0..points.len())
        .rev()
        .map(|k| {
            let (nx, ny) = side(k);
            Point::new(points[k].x - nx, points[k].y - ny)
        })
        .collect();
    left.chain(right).collect()
}

/// What is not thread in `design` (ADR 0128), in output coordinates (as the
/// stitch plan), in the order of their height: the padding under trapunto
/// fills, the holes of the cut lines, the appliqué fabric (the pieces of
/// each object by layer, in their colors and the weave of the object) and
/// the rhinestones.
pub fn pieces(design: &Design) -> Vec<Piece> {
    let to_out = design.output_transform();
    let mut out = Vec::new();
    for o in design.objects() {
        if let ObjectKind::Fill { outer, holes, params } = &o.kind
            && params.trapunto
        {
            out.push(Piece {
                rings: rings_of(std::iter::once(outer).chain(holes), &to_out),
                color: Rgb(255, 255, 255),
                kind: PieceKind::Pad { height: PAD_MM },
                cloth: None,
            });
        }
    }
    // The cut lines of all cutting needles, joined again into whole lines.
    let mut cuts: Vec<Vec<Point>> = Vec::new();
    for o in design.objects() {
        if let ObjectKind::Running { path, params } = &o.kind
            && params.cut
        {
            for pl in path.flatten(0.1) {
                let mut pts: Vec<Point> = pl.points.iter().map(|q| to_out.apply(*q)).collect();
                if pl.closed
                    && let Some(&first) = pts.first()
                {
                    pts.push(first);
                }
                if pts.len() >= 2 {
                    cuts.push(pts);
                }
            }
        }
    }
    for (line, closed) in join_lines(cuts) {
        out.push(Piece {
            rings: vec![if closed { line } else { slit(&line) }],
            color: crate::sheen::BEHIND,
            kind: PieceKind::Hole,
            cloth: None,
        });
    }
    for o in design.objects() {
        if let Some((pieces, params)) = o.kind.applique_pieces() {
            let mut sorted: Vec<&emb_model::AppliquePiece> = pieces.iter().collect();
            sorted.sort_by_key(|pc| pc.layer);
            for pc in sorted {
                let rings = rings_of(std::iter::once(&pc.outer).chain(pc.holes.iter()), &to_out);
                out.push(Piece {
                    cloth: ClothMap::of_piece(design, pc, &to_out),
                    ..Piece::fabric(rings, design.piece_color(pc, params), params.fabric_weave())
                });
            }
        }
    }
    for (c, r, color) in crate::sheet::stones_of(design).0 {
        let disk = (0..32)
            .map(|i| {
                let a = emb_geom::math::to_radians(11.25 * f64::from(i));
                Point::new(c.x + r * emb_geom::math::cos(a), c.y + r * emb_geom::math::sin(a))
            })
            .collect();
        out.push(Piece {
            rings: vec![disk],
            color,
            kind: PieceKind::Stone { center: c, radius: r },
            cloth: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use emb_model::{StitchRecord, Thread, ThreadId};

    use super::*;

    #[test]
    fn stitches_become_strands_with_their_thread() {
        let rec = |x: f64, k| StitchRecord::new(Point::new(x, 0.0), k);
        let design = StitchDesign {
            threads: vec![
                Thread {
                    id: ThreadId(0),
                    color: Rgb(1, 2, 3),
                    kind: ThreadKind::Rayon,
                    weight: 60,
                    ..Default::default()
                },
                Thread {
                    id: ThreadId(1),
                    color: Rgb(9, 9, 9),
                    ..Default::default()
                },
            ],
            records: vec![
                rec(0.0, StitchKind::Jump),
                rec(1.0, StitchKind::Stitch),
                rec(2.0, StitchKind::Stitch),
                rec(2.0, StitchKind::Trim),
                rec(9.0, StitchKind::Jump),
                rec(9.0, StitchKind::ColorChange),
                rec(10.0, StitchKind::Stitch),
                rec(11.0, StitchKind::Stitch),
                rec(11.0, StitchKind::End),
            ],
        };
        let marks = Marks {
            lifts: vec![(6..8, 2.0)],
            ..Default::default()
        };
        let s = strands(&design, &marks);
        // The jump after the trim and the movement after the color change
        // are not stitches (as in `crate::segments`).
        let xs: Vec<(f64, f64)> = s.iter().map(|s| (s.a.x, s.b.x)).collect();
        assert_eq!(xs, vec![(0.0, 1.0), (1.0, 2.0), (10.0, 11.0)]);
        assert_eq!(
            (s[0].kind, s[0].weight, s[0].color),
            (ThreadKind::Rayon, 60, Rgb(1, 2, 3))
        );
        assert_eq!((s[2].color, s[2].lift_mm), (Rgb(9, 9, 9), 2.0));
        assert_eq!(s[0].lift_mm, 0.0);
        assert_eq!((s[0].record, s[1].record, s[2].record), (1, 2, 7));
    }

    /// The needle points `points` (all stitches) after the pull.
    fn pulled(points: &[(f64, f64)], single_mm: f64, line_mm: f64) -> Vec<Point> {
        let records: Vec<StitchRecord> = points
            .iter()
            .map(|&(x, y)| StitchRecord::new(Point::new(x, y), StitchKind::Stitch))
            .collect();
        let mut pos: Vec<Point> = records.iter().map(|r| r.pos).collect();
        pull_points(&records, 0..records.len(), Pull { single_mm, line_mm }, &mut pos);
        pos
    }

    #[test]
    fn the_fabric_pulls_the_stitches_in() {
        // The stitches of a satin column 2 mm wide: each side moves in by
        // the pull of one stitch.
        let p = pulled(&[(0.0, 0.0), (2.0, 0.4), (0.0, 0.8), (2.0, 1.2), (0.0, 1.6)], 0.2, 0.1);
        for q in &p {
            let want = if q.x < 1.0 { 0.2 } else { 1.8 };
            assert!((q.x - want).abs() < 0.01, "{q:?}");
        }
        // A row of a fill (a line of four stitches), a step and the next
        // row back: the ends of a row move in by the pull of a line, the
        // points between in proportion.
        let p = pulled(
            &[
                (0.0, 0.0),
                (1.0, 0.0),
                (2.0, 0.0),
                (3.0, 0.0),
                (4.0, 0.0),
                (4.0, 0.4),
                (2.0, 0.4),
                (0.0, 0.4),
            ],
            0.2,
            0.1,
        );
        let xs: Vec<f64> = p[..5].iter().map(|q| (q.x * 1000.0).round() / 1000.0).collect();
        assert_eq!(xs, vec![0.1, 1.05, 2.0, 2.95, 3.9]);
        // A short satin (a narrow end) moves in by a part of its length only.
        let p = pulled(&[(0.0, 0.0), (0.2, 0.1), (0.0, 0.2)], 0.2, 0.1);
        assert!(p[1].x - p[0].x > 0.09, "{p:?}");
    }

    /// The audit of P24: the rows of a fill on a slanted edge move in along
    /// the rows, not along the edge (the steps between them are not
    /// pulled); runs and bean stitches keep their needle holes.
    #[test]
    fn steps_runs_and_bean_stitches_keep_their_places() {
        // Rows 0.4 mm apart that end on an edge at 45°.
        let mut pts = Vec::new();
        for row in 0..6 {
            let y = 0.4 * f64::from(row);
            let (l, r) = (0.0, 10.0 + y);
            if row % 2 == 0 {
                pts.extend([(l, y), (r / 2.0, y), (r, y)]);
            } else {
                pts.extend([(r, y), (r / 2.0, y), (l, y)]);
            }
        }
        let p = pulled(&pts, 0.2, 0.1);
        for (q, &(_, y)) in p.iter().zip(&pts) {
            assert!((q.y - y).abs() < 1e-9, "a row end moved along the edge: {q:?}");
        }
        // A run and a bean stitch (A B A B C, as each pass goes back into
        // the same holes): no move.
        for points in [
            vec![(0.0, 0.0), (2.5, 0.0), (5.0, 0.5), (7.5, 2.0)],
            vec![
                (0.0, 0.0),
                (2.5, 0.0),
                (0.0, 0.0),
                (2.5, 0.0),
                (5.0, 0.0),
                (2.5, 0.0),
                (5.0, 0.0),
            ],
        ] {
            let p = pulled(&points, 0.2, 0.1);
            for (q, &(x, y)) in p.iter().zip(&points) {
                assert!((q.x - x).abs() < 1e-9 && (q.y - y).abs() < 1e-9, "{q:?}");
            }
        }
    }

    #[test]
    fn a_curve_is_more_lines() {
        // A circle of 64 stitches: each line turns by less than 30°, so no
        // point moves more than the pull (one line round the circle would
        // move the points far).
        let points: Vec<(f64, f64)> = (0..=64)
            .map(|i| {
                let a = emb_geom::math::to_radians(f64::from(i) * 360.0 / 64.0);
                (10.0 * emb_geom::math::cos(a), 10.0 * emb_geom::math::sin(a))
            })
            .collect();
        let p = pulled(&points, 0.2, 0.1);
        for (q, &(x, y)) in p.iter().zip(&points) {
            let moved = ((q.x - x).powi(2) + (q.y - y).powi(2)).sqrt();
            assert!(moved <= 0.1 + 1e-9, "{moved}");
        }
    }

    /// The cord lies on the stitches before its stop, and the zigzag after
    /// it goes over the cord; a cord is no thread.
    #[test]
    fn a_cord_is_between_the_line_and_the_zigzag() {
        use emb_model::{Cord, ObjectKind, RunningParams};
        let mut d = Design::new("Cord");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let mut params = RunningParams {
            cording: true,
            ..Default::default()
        };
        *params.cord = Cord {
            width_mm: 3.0,
            color: Rgb(1, 2, 3),
            ..Default::default()
        };
        let path = emb_geom::Path::new()
            .move_to(Point::new(-20.0, 0.0))
            .line_to(Point::new(20.0, 0.0));
        let id = d.add_object(t, ObjectKind::Running { path, params });
        let at = |x: f64, y: f64, k| StitchRecord::new(Point::new(x, y), k);
        let mut records = vec![at(-20.0, 0.0, StitchKind::Stitch)];
        records.extend((1..=20).map(|i| at(-20.0 + 2.0 * f64::from(i), 0.0, StitchKind::Stitch)));
        records.push(at(20.0, 0.0, StitchKind::Trim));
        records.push(at(20.0, 0.0, StitchKind::Stop));
        records.extend((0..=20).map(|i| {
            let side = if i % 2 == 0 { 1.9 } else { -1.9 };
            at(20.0 - 2.0 * f64::from(i), side, StitchKind::Stitch)
        }));
        let n = records.len();
        let plan = StitchDesign {
            threads: d.threads.iter().map(|t| Thread { ..t.clone() }).collect(),
            records,
        };
        let m = marks(&d, [(id, 0..n)]);
        let s = strands(&plan, &m);
        let first = s.iter().position(|s| s.cord.is_some()).unwrap();
        assert_eq!(first, 20, "after the line");
        assert!(s[..first].iter().all(|s| s.cord.is_none()) && s.len() > first + 15);
        let laid = crate::surface::lay(&s, &pieces(&d));
        // In the middle: the top of the cord, with or without a stitch on it.
        let h = laid.max_height_in(emb_geom::BBox::new(Point::new(-9.0, -0.2), Point::new(9.0, 0.2)));
        assert!((3.0..4.2).contains(&h), "{h}");
        let show = laid.surface(
            emb_geom::BBox::new(Point::new(-10.0, -3.0), Point::new(10.0, 3.0)),
            10.0,
        );
        let (mut cord, mut red) = (0, 0);
        for y in 0..show.height {
            for x in 0..show.width {
                let (tile, k) = show.at(x, y);
                let c = tile.color[k];
                if tile.cover[k] > 128 {
                    cord += usize::from(c[0] < 10);
                    red += usize::from(c[0] > 100);
                }
            }
        }
        assert!(cord > 2000 && red > 200, "the cord {cord}, the thread {red}");
        // The product gets the same parts, in the same order.
        let segs = segments_with_cords(&plan, &m);
        assert_eq!(segs.iter().position(|s| s.cord.is_some()), Some(20));
        // A change lays the same as new.
        let mut less = s.clone();
        less.remove(5);
        assert_eq!(
            crate::surface::relay(&laid, &less, &[]).0,
            crate::surface::lay(&less, &[])
        );
    }

    /// Each cord is laid in the stitches of its line, in the order in which
    /// the lines sew (not the order of the objects); a machine with no stops
    /// lays it at the trim.
    #[test]
    fn cords_are_laid_in_the_sew_order() {
        use emb_model::{ObjectKind, RunningParams};
        let mut d = Design::new("Cords");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let mut line = |y: f64| {
            let params = RunningParams {
                cording: true,
                ..Default::default()
            };
            let path = emb_geom::Path::new()
                .move_to(Point::new(0.0, y))
                .line_to(Point::new(10.0, y));
            d.add_object(t, ObjectKind::Running { path, params })
        };
        let (a, b) = (line(0.0), line(20.0));
        for lay in [StitchKind::Stop, StitchKind::Trim] {
            // The second line sews first.
            let mut records = Vec::new();
            let mut spans = Vec::new();
            for (id, y) in [(b, 20.0), (a, 0.0)] {
                let from = records.len();
                let at = |x: f64, k| StitchRecord::new(Point::new(x, y), k);
                records.extend((0..=5).map(|i| at(2.0 * f64::from(i), StitchKind::Stitch)));
                records.push(at(10.0, lay));
                records.extend((0..=5).map(|i| at(10.0 - 2.0 * f64::from(i), StitchKind::Stitch)));
                records.push(at(0.0, StitchKind::Trim));
                spans.push((id, from..records.len()));
            }
            // (In the order of the objects.)
            spans.reverse();
            let plan = StitchDesign {
                threads: d.threads.clone(),
                records,
            };
            // (`true`: a part of a cord.)
            let mut order: Vec<(bool, i64)> = (strands(&plan, &marks(&d, spans)).iter())
                .map(|s| (s.cord.is_some(), s.a.y as i64))
                .collect();
            order.dedup();
            let want = [(false, 20), (true, 20), (false, 20), (false, 0), (true, 0), (false, 0)];
            assert_eq!(order, want, "{lay:?}");
        }
    }
}
