//! The fuzz test of sketch commands and the probe of the robustness pass
//! (`docs/design/sketch-robustness-plan.md`, Milestone 1, ADR 0224).
//!
//! A small seeded generator (xorshift) makes sequences of the commands of
//! sketch mode: the draw tools, constraints, dimensions, value edits,
//! parameters, drags, the edits, the transforms, delete, relax and
//! automatic dimensions. After each command the sketch is solved, as the
//! app does. The test asserts what must be true after each step. The probe
//! (`probe_sketch_robustness`, ignored) also counts the faults that later
//! milestones remove, and runs the cases of the plan.
//!
//! The idea of a fuzz test of random sketch commands comes from SolidCraft
//! (MIT OR Apache-2.0), `crates/engine/tests/unit/cmd/sketch_fuzz_tests.rs` at
//! commit 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. The generator and the
//! commands are our own.

use std::collections::BTreeSet;
use std::time::Instant;

use emb_geom::{Point, math};

use super::*;
use crate::edit::ChamferKind;
use crate::equations::{Layout, equations};
use crate::infer::{self, Snap};

/// A small seeded generator (xorshift64).
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Rng {
        let s = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xD1B5_4A32_D192_ED03);
        Rng(if s == 0 { 1 } else { s })
    }

    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A number in `0..n` (0 if `n` is 0).
    pub(crate) fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    /// A number from `lo` to `hi`.
    pub(crate) fn f(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next() % 1_000_000) as f64 / 1_000_000.0 * (hi - lo)
    }

    pub(crate) fn chance(&mut self, p: f64) -> bool {
        self.f(0.0, 1.0) < p
    }

    /// A point in the square of 100 mm round (0, 0), on a grid of 0.1 mm.
    pub(crate) fn pt(&mut self) -> Point {
        let r = |v: f64| (v * 10.0).round() / 10.0;
        Point::new(r(self.f(-50.0, 50.0)), r(self.f(-50.0, 50.0)))
    }

    pub(crate) fn pick<T: Copy>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() {
            None
        } else {
            Some(v[self.below(v.len())])
        }
    }
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// The largest equation of the sketch where it is now (mm, or radians).
pub(crate) fn max_residual(s: &Sketch) -> f64 {
    let l = Layout::of(s);
    equations(s, &l).iter().map(|e| (e.f)(&l.x).abs()).fold(0.0, f64::max)
}

/// The constraints whose equations are not true where the sketch is now
/// (larger than `tol`).
pub(crate) fn untrue(s: &Sketch, tol: f64) -> BTreeSet<ConstraintId> {
    let l = Layout::of(s);
    equations(s, &l)
        .iter()
        .filter(|e| {
            let v = (e.f)(&l.x);
            v.is_nan() || v.abs() > tol
        })
        .filter_map(|e| e.owner)
        .collect()
}

/// The positions of the points and the radii.
fn geometry(s: &Sketch) -> Vec<f64> {
    Layout::of(s).x
}

fn same_geometry(a: &Sketch, b: &Sketch) -> bool {
    let (ga, gb) = (geometry(a), geometry(b));
    ga.len() == gb.len() && ga.iter().zip(&gb).all(|(x, y)| (x - y).abs() <= 1e-9)
}

fn lines(s: &Sketch) -> Vec<CurveId> {
    s.curves.iter().filter(|c| c.is_line()).map(|c| c.id).collect()
}

fn rounds(s: &Sketch) -> Vec<CurveId> {
    s.curves.iter().filter(|c| c.is_round()).map(|c| c.id).collect()
}

fn arcs(s: &Sketch) -> Vec<CurveId> {
    s.curves
        .iter()
        .filter(|c| matches!(c.geometry, Geometry::Arc { .. }))
        .map(|c| c.id)
        .collect()
}

fn curves(s: &Sketch) -> Vec<CurveId> {
    s.curves.iter().map(|c| c.id).collect()
}

fn points(s: &Sketch) -> Vec<PointId> {
    s.points.iter().map(|p| p.id).collect()
}

/// The driving dimensions.
fn dimensions(s: &Sketch) -> Vec<ConstraintId> {
    s.constraints
        .iter()
        .filter(|c| c.constraint.is_dimension() && !c.driven)
        .map(|c| c.id)
        .collect()
}

/// A line or a curve of the sketch near a point of the sketch.
fn point_on(s: &Sketch, id: CurveId, r: &mut Rng) -> Option<Point> {
    let sh = s.shape(id)?;
    Some(sh.at(r.f(0.0, sh.end_param())))
}

/// The commands of the fuzz test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Cmd {
    Line,
    Rectangle,
    Circle,
    Arc,
    Slot,
    Spline,
    Constrain,
    Dimension,
    Value,
    Parameter,
    DragNear,
    DragFar,
    DragLine,
    Trim,
    Extend,
    Split,
    Fillet,
    Chamfer,
    Offset,
    Mirror,
    Pattern,
    Move,
    Scale,
    Delete,
    Relax,
    AutoDimension,
    Driven,
}

impl Cmd {
    const DRAW: [Cmd; 6] = [Cmd::Line, Cmd::Rectangle, Cmd::Circle, Cmd::Arc, Cmd::Slot, Cmd::Spline];
    const OTHER: [Cmd; 21] = [
        Cmd::Constrain,
        Cmd::Constrain,
        Cmd::Dimension,
        Cmd::Dimension,
        Cmd::Value,
        Cmd::Value,
        Cmd::Parameter,
        Cmd::DragNear,
        Cmd::DragFar,
        Cmd::DragLine,
        Cmd::Trim,
        Cmd::Extend,
        Cmd::Split,
        Cmd::Fillet,
        Cmd::Chamfer,
        Cmd::Offset,
        Cmd::Mirror,
        Cmd::Pattern,
        Cmd::Move,
        Cmd::Scale,
        Cmd::Delete,
    ];
    const RARE: [Cmd; 3] = [Cmd::Relax, Cmd::AutoDimension, Cmd::Driven];

    /// A value edit: a change of the values of dimensions (it must keep
    /// the shape, Milestone 4).
    pub(crate) fn is_value_edit(self) -> bool {
        matches!(self, Cmd::Value | Cmd::Parameter | Cmd::Scale)
    }
}

/// The most curves in a sketch of the fuzz test (more makes it slow).
const MAX_CURVES: usize = 24;

/// A click at `at`: snapped to the points and curves of the sketch within
/// 2 mm, as the tools do.
fn click(s: &mut Sketch, at: Point) -> PointId {
    let snap = infer::snap(s, at, 2.0, &[]);
    infer::place(s, &snap)
}

/// A line with the help of the Line tool (horizontal, vertical, tangent).
fn draw_line(s: &mut Sketch, a: Point, b: Point) -> Option<CurveId> {
    let sa = infer::snap(s, a, 2.0, &[]);
    let sb = infer::snap(s, b, 2.0, &[]);
    let (end, hints) = infer::line_hints(s, &sa, &sb);
    let sb = if sb.is_held() { sb } else { Snap::free(end) };
    let pa = infer::place(s, &sa);
    let pb = infer::place(s, &sb);
    if pa == pb {
        return None;
    }
    let l = s.add_line_between(pa, pb).ok()?;
    infer::apply_hints(s, l, &hints);
    Some(l)
}

/// A rectangle as the Rectangle tool makes it: four sides with shared
/// corners, horizontal and vertical.
fn draw_rectangle(s: &mut Sketch, a: Point, b: Point) -> Option<()> {
    if (a.x - b.x).abs() < 1.0 || (a.y - b.y).abs() < 1.0 {
        return None;
    }
    let c = [a, p(b.x, a.y), b, p(a.x, b.y)].map(|q| click(s, q));
    let l: Vec<CurveId> = (0..4)
        .filter_map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).ok())
        .collect();
    if l.len() == 4 {
        for i in [0, 2] {
            let _ = s.add_constraint(Constraint::Horizontal { line: l[i] });
        }
        for i in [1, 3] {
            let _ = s.add_constraint(Constraint::Vertical { line: l[i] });
        }
    }
    Some(())
}

/// A slot as the Slot tool makes it: two lines and two half circles,
/// tangent, with equal ends and a construction line between the centers.
fn draw_slot(s: &mut Sketch, ca: Point, cb: Point, r: f64) -> Option<()> {
    let dir = (cb - ca).normalized()?;
    if ca.distance(cb) < 1.0 {
        return None;
    }
    let n = dir.perp();
    let a = s.add_point(ca);
    let b = s.add_point(cb);
    let p1 = s.add_point(ca + n * r);
    let p2 = s.add_point(cb + n * r);
    let p3 = s.add_point(cb - n * r);
    let p4 = s.add_point(ca - n * r);
    let top = s.add_line_between(p1, p2).ok()?;
    let bottom = s.add_line_between(p3, p4).ok()?;
    let end_b = s.add_arc_between(b, p3, p2, r).ok()?;
    let end_a = s.add_arc_between(a, p1, p4, r).ok()?;
    for (l, arc) in [(top, end_a), (top, end_b), (bottom, end_a), (bottom, end_b)] {
        let _ = s.add_constraint(Constraint::Tangent {
            a: l,
            b: arc,
            inside: false,
        });
    }
    let _ = s.add_constraint(Constraint::Equal { a: end_a, b: end_b });
    let axis = s.add_line_between(a, b).ok()?;
    s.set_construction(axis, true);
    Some(())
}

/// An arc from its center, its start and a point in the direction of its
/// end, as the Center Arc tool makes it.
fn draw_arc(s: &mut Sketch, c: Point, start: Point, toward: Point) -> Option<()> {
    let r = c.distance(start);
    if r.is_nan() || r <= 0.5 {
        return None;
    }
    let dir = (toward - c).normalized()?;
    let pc = click(s, c);
    let ps = click(s, start);
    let pe = s.add_point(c + dir * r);
    s.add_arc_between(pc, ps, pe, r).ok()?;
    Some(())
}

/// A constraint of a random kind on random parts.
fn random_constraint(s: &Sketch, r: &mut Rng) -> Option<Constraint> {
    let (ps, ls, cs, rs) = (points(s), lines(s), curves(s), rounds(s));
    Some(match r.below(11) {
        0 => Constraint::Coincident {
            a: r.pick(&ps)?,
            b: r.pick(&ps)?,
        },
        1 => Constraint::Horizontal { line: r.pick(&ls)? },
        2 => Constraint::Vertical { line: r.pick(&ls)? },
        3 => Constraint::Parallel {
            a: r.pick(&ls)?,
            b: r.pick(&ls)?,
        },
        4 => Constraint::Perpendicular {
            a: r.pick(&ls)?,
            b: r.pick(&ls)?,
        },
        5 => Constraint::Equal {
            a: r.pick(&cs)?,
            b: r.pick(&cs)?,
        },
        6 => Constraint::Tangent {
            a: r.pick(&cs)?,
            b: r.pick(&cs)?,
            inside: r.chance(0.2),
        },
        7 => Constraint::Concentric {
            a: r.pick(&rs)?,
            b: r.pick(&rs)?,
        },
        8 => Constraint::OnCurve {
            point: r.pick(&ps)?,
            curve: r.pick(&cs)?,
        },
        9 => Constraint::Midpoint {
            point: r.pick(&ps)?,
            line: r.pick(&ls)?,
        },
        _ => match r.below(3) {
            0 => Constraint::Collinear {
                a: r.pick(&ls)?,
                b: r.pick(&ls)?,
            },
            1 => Constraint::Symmetric {
                a: r.pick(&ps)?,
                b: r.pick(&ps)?,
                line: r.pick(&ls)?,
            },
            _ => {
                let point = r.pick(&ps)?;
                Constraint::Fix {
                    point,
                    at: s.point(point)?,
                }
            }
        },
    })
}

/// A dimension of a random kind on random parts, with the size that the
/// sketch has now (as the Dimension tool makes it).
fn random_dimension(s: &Sketch, r: &mut Rng) -> Option<Constraint> {
    let (ps, ls, rs, arcs) = (points(s), lines(s), rounds(s), arcs(s));
    let c = match r.below(9) {
        0 => Constraint::Distance {
            a: r.pick(&ps)?,
            b: r.pick(&ps)?,
            mm: 1.0,
        },
        1 => Constraint::HorizontalDistance {
            a: r.pick(&ps)?,
            b: r.pick(&ps)?,
            mm: 1.0,
        },
        2 => Constraint::VerticalDistance {
            a: r.pick(&ps)?,
            b: r.pick(&ps)?,
            mm: 1.0,
        },
        3 => Constraint::LineDistance {
            point: r.pick(&ps)?,
            line: r.pick(&ls)?,
            mm: 1.0,
        },
        4 => Constraint::Length {
            line: r.pick(&ls)?,
            mm: 1.0,
        },
        5 => Constraint::Angle {
            a: r.pick(&ls)?,
            b: r.pick(&ls)?,
            deg: 1.0,
        },
        6 => Constraint::Radius {
            curve: r.pick(&rs)?,
            mm: 1.0,
        },
        7 => Constraint::Diameter {
            curve: r.pick(&rs)?,
            mm: 1.0,
        },
        _ => Constraint::ArcLength {
            curve: r.pick(&arcs)?,
            mm: 1.0,
        },
    };
    let v = s.measure(&c)?;
    Some(c.with_value(v))
}

/// A new value for a dimension: the old one times 0.2 to 3 (angles 0.5 to
/// 1.5, less than 175°), with its sign.
fn new_value(c: &Constraint, r: &mut Rng) -> Option<f64> {
    let old = c.value()?;
    Some(match c {
        Constraint::Angle { .. } => (old * r.f(0.5, 1.5)).clamp(-175.0, 175.0),
        _ => old * r.f(0.2, 3.0),
    })
}

/// What one step did.
pub(crate) struct Step {
    pub cmd: Cmd,
    /// The engine refused the command (an `Err`); the sketch did not change.
    pub refused: bool,
    pub report: SolveReport,
    /// The sketch after the command, before the last solve.
    pub before_solve: Sketch,
    /// The change did not solve, and the sketch is as before the step
    /// (`Sketch::solve_change`, as the app does it; ADR 0225).
    pub refusal: Option<Refusal>,
    /// The time of `solve_change`, ms.
    pub ms: f64,
}

/// True if each constraint of `a` is in `b`.
fn subset(a: &BTreeSet<ConstraintId>, b: &BTreeSet<ConstraintId>) -> bool {
    a.iter().all(|c| b.contains(c))
}

/// Runs one random command on `s` and solves, as the app does.
pub(crate) fn step(s: &mut Sketch, r: &mut Rng) -> Step {
    let before = s.clone();
    let cmd = if s.curves.len() < 3 || (s.curves.len() < MAX_CURVES && r.chance(0.3)) {
        Cmd::DRAW[r.below(Cmd::DRAW.len())]
    } else if r.chance(0.05) {
        Cmd::RARE[r.below(Cmd::RARE.len())]
    } else {
        Cmd::OTHER[r.below(Cmd::OTHER.len())]
    };
    let ok = run(s, cmd, r).is_some();
    if !ok {
        *s = before.clone();
    }
    // A drag never makes a true constraint untrue (ADR 0225).
    if matches!(cmd, Cmd::DragNear | Cmd::DragFar | Cmd::DragLine) {
        assert!(
            subset(&untrue(s, 1e-6), &untrue(&before, 1e-6)),
            "a drag made a constraint untrue"
        );
    }
    let before_solve = s.clone();
    // Nor does a plain solve (on a copy): a group that fails gets back its
    // values.
    let mut plain = s.clone();
    let plain_report = plain.solve();
    assert!(
        subset(&untrue(&plain, 1e-6), &untrue(&before_solve, 1e-6)),
        "a solve made a constraint untrue: {plain_report:?}"
    );
    // The change as the app makes it: from the sketch before the step,
    // with the edited sketch not yet solved (a new value goes through the
    // steps of ADR 0227).
    let t = Instant::now();
    let result = s.solve_change(&before);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let (report, refusal) = match result {
        Ok(r) => (r, None),
        Err(e) => {
            assert_eq!(*s, before, "a refused change gives back the sketch");
            (plain_report, Some(e))
        }
    };
    // A solve changes only the shape: an accepted change keeps the text
    // of its parameters, its expressions, its units and its label places
    // (also where the values go in steps, ADR 0227).
    if refusal.is_none() {
        assert!(
            s.parameters == before_solve.parameters
                && s.exprs == before_solve.exprs
                && s.units == before_solve.units
                && s.label_at == before_solve.label_at,
            "the solve of a change lost a part of it: {cmd:?}"
        );
    }
    Step {
        cmd,
        refused: !ok,
        report,
        before_solve,
        refusal,
        ms,
    }
}

/// The command `cmd` on `s`. `None`: the command could not run here, or
/// the engine refused it.
fn run(s: &mut Sketch, cmd: Cmd, r: &mut Rng) -> Option<()> {
    match cmd {
        Cmd::Line => {
            let (a, b) = (r.pt(), r.pt());
            draw_line(s, a, b)?;
        }
        Cmd::Rectangle => {
            let (a, b) = (r.pt(), r.pt());
            draw_rectangle(s, a, b)?;
        }
        Cmd::Circle => {
            let c = click(s, r.pt());
            s.add_circle_on(c, r.f(0.5, 20.0)).ok()?;
        }
        Cmd::Arc => {
            let (c, a, b) = (r.pt(), r.pt(), r.pt());
            draw_arc(s, c, a, b)?;
        }
        Cmd::Slot => {
            let (a, b) = (r.pt(), r.pt());
            draw_slot(s, a, b, r.f(1.0, 10.0))?;
        }
        Cmd::Spline => {
            let n = 3 + r.below(3);
            let pts: Vec<Point> = (0..n).map(|_| r.pt()).collect();
            s.add_spline(&pts, r.chance(0.2)).ok()?;
        }
        Cmd::Constrain => {
            let c = random_constraint(s, r)?;
            s.add_constraint(c).ok()?;
        }
        Cmd::Dimension => {
            let c = random_dimension(s, r)?;
            s.add_dimension(c).ok()?;
        }
        Cmd::Value => {
            let id = r.pick(&dimensions(s))?;
            let c = *s.constraint(id)?;
            let v = new_value(&c, r)?;
            s.set_value(id, v).ok()?;
        }
        Cmd::Parameter => {
            if s.parameters.is_empty() || r.chance(0.3) {
                // A parameter for one or two length dimensions.
                let id = r.pick(&dimensions(s))?;
                let c = *s.constraint(id)?;
                if matches!(c, Constraint::Angle { .. }) {
                    return None;
                }
                let v = c.value()?.abs();
                s.set_parameter("w", &format!("{v:.3}")).ok()?;
                s.set_dimension_expr(id, "w").ok()?;
                // Another dimension at twice the parameter, if it fits.
                if let Some(other) = r.pick(&dimensions(s))
                    && other != id
                    && let Some(oc) = s.constraint(other).copied()
                    && !matches!(oc, Constraint::Angle { .. })
                    && let Some(ov) = oc.value()
                    && (ov.abs() - 2.0 * v).abs() < 1e-3
                {
                    let _ = s.set_dimension_expr(other, "w * 2");
                }
            } else {
                let w = s.eval("w", false).ok()?;
                s.set_parameter("w", &format!("{:.3}", w * r.f(0.3, 2.5))).ok()?;
            }
        }
        Cmd::DragNear | Cmd::DragFar => {
            let q = r.pick(&points(s))?;
            let reach = if cmd == Cmd::DragNear { 5.0 } else { 100.0 };
            let d = p(r.f(-reach, reach), r.f(-reach, reach));
            let moves: Vec<(PointId, Point)> = s
                .with_handles(&[q])
                .into_iter()
                .filter_map(|x| Some((x, s.point(x)? + d)))
                .collect();
            s.drag_points(&moves);
        }
        Cmd::DragLine => {
            let l = r.pick(&lines(s))?;
            let Geometry::Line { a, b } = s.curve(l)?.geometry else {
                return None;
            };
            let d = p(r.f(-20.0, 20.0), r.f(-20.0, 20.0));
            let moves = [(a, s.point(a)? + d), (b, s.point(b)? + d)];
            s.drag_points(&moves);
        }
        Cmd::Trim | Cmd::Extend | Cmd::Split => {
            let c = r.pick(&curves(s))?;
            let at = point_on(s, c, r)?;
            match cmd {
                Cmd::Trim => s.trim(c, at).ok()?,
                Cmd::Extend => s.extend(c, at).ok()?,
                _ => {
                    s.split(c, at).ok()?;
                }
            }
        }
        Cmd::Fillet => {
            let q = r.pick(&points(s))?;
            s.fillet(q, r.f(0.5, 8.0)).ok()?;
        }
        Cmd::Chamfer => {
            let q = r.pick(&points(s))?;
            let kind = match r.below(3) {
                0 => ChamferKind::Equal(r.f(0.5, 6.0)),
                1 => ChamferKind::Two(r.f(0.5, 6.0), r.f(0.5, 6.0)),
                _ => ChamferKind::Angle(r.f(0.5, 6.0), r.f(20.0, 70.0)),
            };
            s.chamfer_with(q, kind).ok()?;
        }
        Cmd::Offset => {
            let c = r.pick(&curves(s))?;
            let mm = r.f(0.5, 5.0) * if r.chance(0.5) { -1.0 } else { 1.0 };
            s.offset(&[c], mm).ok()?;
        }
        Cmd::Mirror => {
            let axis = r.pick(&lines(s))?;
            let list: Vec<CurveId> = (0..1 + r.below(3)).filter_map(|_| r.pick(&curves(s))).collect();
            if list.contains(&axis) || s.curves.len() + list.len() > MAX_CURVES {
                return None;
            }
            s.mirror(&list, axis).ok()?;
        }
        Cmd::Pattern => {
            let list: Vec<CurveId> = (0..1 + r.below(2)).filter_map(|_| r.pick(&curves(s))).collect();
            if s.curves.len() + 2 * list.len() > MAX_CURVES {
                return None;
            }
            match r.below(4) {
                0 => {
                    s.rect_pattern(&list, 2, 1, r.f(-30.0, 30.0), r.f(-30.0, 30.0)).ok()?;
                }
                1 => {
                    s.circular_pattern(&list, r.pt(), 3, 360.0).ok()?;
                }
                // Patterns that keep their copies in place (ADR 0231).
                2 => {
                    let ids: Vec<PointId> = s.points.iter().map(|q| q.id).collect();
                    let center = r.pick(&ids)?;
                    let spec = PatternSpec::Circular {
                        center,
                        count: 3,
                        angle_deg: if r.chance(0.5) { 360.0 } else { r.f(30.0, 300.0) },
                        fitted: r.chance(0.7),
                    };
                    s.add_pattern(&list, spec, true).ok()?;
                }
                _ => {
                    let spec = PatternSpec::Rectangular {
                        count: [2, 1],
                        spacing_mm: [r.f(-30.0, 30.0), 10.0],
                        dir_deg: [r.f(0.0, 180.0), 90.0],
                        fitted: r.chance(0.5),
                    };
                    s.add_pattern(&list, spec, true).ok()?;
                }
            }
        }
        Cmd::Move | Cmd::Scale => {
            let list: Vec<CurveId> = (0..1 + r.below(4)).filter_map(|_| r.pick(&curves(s))).collect();
            let base = r.pt();
            if cmd == Cmd::Move {
                let d = p(r.f(-20.0, 20.0), r.f(-20.0, 20.0));
                s.transform_parts(&list, &[], &move |q| q + d, 1.0, false, false).ok()?;
            } else {
                let k = r.f(0.5, 2.0);
                s.transform_parts(&list, &[], &move |q| base + (q - base) * k, k, false, false)
                    .ok()?;
            }
        }
        Cmd::Delete => {
            if r.chance(0.6) {
                let id = r.pick(&s.constraints.iter().map(|c| c.id).collect::<Vec<_>>())?;
                s.remove_constraint(id).then_some(())?;
            } else {
                let id = r.pick(&curves(s))?;
                s.remove_curve(id).then_some(())?;
            }
        }
        Cmd::Relax => {
            s.relax();
        }
        Cmd::AutoDimension => {
            s.auto_dimension(&curves(s));
        }
        Cmd::Driven => {
            let ids: Vec<ConstraintId> = s
                .constraints
                .iter()
                .filter(|c| c.constraint.is_dimension())
                .map(|c| c.id)
                .collect();
            let id = r.pick(&ids)?;
            let on = !s.is_driven(id);
            s.set_driven(id, on);
        }
    }
    Some(())
}

/// The asserts of each step: what must be true today. Returns `false` if
/// the report says "converged" but an equation is not true (the probe
/// counts it; the test asserts it).
fn check_step(s: &Sketch, st: &Step, seed: u64, k: usize) -> bool {
    let at = || format!("seed {seed}, step {k} ({:?})", st.cmd);
    for q in &s.points {
        assert!(q.pos.is_finite(), "a point is not finite: {}", at());
    }
    for c in &s.curves {
        if let Geometry::Circle { radius, .. } | Geometry::Arc { radius, .. } = c.geometry {
            assert!(radius.is_finite() && radius > 0.0, "a radius is wrong: {}", at());
        }
    }
    let text = serde_json::to_string(s).expect("a sketch writes");
    let back: Sketch = serde_json::from_str(&text).expect("a sketch reads");
    assert_eq!(&back, s, "a round trip changed the sketch: {}", at());
    let a = s.analyze();
    assert!(a.free <= Layout::of(s).x.len(), "{}", at());
    st.refusal.is_some() || !st.report.converged || max_residual(s) < 1e-8
}

/// The turn of each corner of two lines that share an end: (the corner,
/// the two lines, the sine of the turn). Only clear turns (|sin| > 0.05).
fn corner_turns(s: &Sketch) -> Vec<((PointId, CurveId, CurveId), f64)> {
    let mut out = Vec::new();
    let ls: Vec<(CurveId, PointId, PointId)> = s
        .curves
        .iter()
        .filter_map(|c| match c.geometry {
            Geometry::Line { a, b } => Some((c.id, a, b)),
            _ => None,
        })
        .collect();
    for (i, &(l1, a1, b1)) in ls.iter().enumerate() {
        for &(l2, a2, b2) in &ls[i + 1..] {
            for q in [a1, b1] {
                if q != a2 && q != b2 {
                    continue;
                }
                let o1 = if q == a1 { b1 } else { a1 };
                let o2 = if q == a2 { b2 } else { a2 };
                let (Some(c), Some(e1), Some(e2)) = (s.point(q), s.point(o1), s.point(o2)) else {
                    continue;
                };
                let (u, v) = (e1 - c, e2 - c);
                let n = u.length() * v.length();
                if n > 1e-6 {
                    let sin = u.cross(v) / n;
                    if sin.abs() > 0.05 {
                        out.push(((q, l1, l2), sin));
                    }
                }
            }
        }
    }
    out
}

/// The number of corners whose clear turn changed sign from `a` to `b`.
fn corner_flips(a: &Sketch, b: &Sketch) -> usize {
    let after = corner_turns(b);
    corner_turns(a)
        .into_iter()
        .filter(|(k, sin)| after.iter().any(|(k2, s2)| k2 == k && s2 * sin < 0.0))
        .count()
}

/// A line or a radius that the solve made a point (from 10⁻³ mm or more
/// to less than 10⁻⁵ mm), or a point that it moved more than 1,000 times
/// the size of the sketch (with its largest value).
fn collapsed(a: &Sketch, b: &Sketch) -> bool {
    let size = |s: &Sketch, c: &Curve| match c.geometry {
        Geometry::Line { a, b } => Some(s.point(a)?.distance(s.point(b)?)),
        Geometry::Circle { radius, .. } | Geometry::Arc { radius, .. } => Some(radius),
        Geometry::Bezier { .. } => None,
    };
    for c in &a.curves {
        if let (Some(x), Some(y)) = (size(a, c), b.curve(c.id).and_then(|cb| size(b, cb)))
            && x >= 1e-3
            && y < 1e-5
        {
            return true;
        }
    }
    let bbox = emb_geom::BBox::from_points(a.points.iter().map(|q| q.pos));
    let extent = bbox.map_or(0.0, |bb| bb.min.distance(bb.max));
    let longest = b
        .constraints
        .iter()
        .filter_map(|c| c.constraint.value())
        .map(f64::abs)
        .fold(0.0, f64::max);
    let reach = 1000.0 * (extent + longest).max(1.0);
    a.points.iter().any(|q| {
        b.point(q.id)
            .is_some_and(|x| x.distance(q.pos) > reach || x.distance(q.pos).is_nan())
    })
}

/// The counts of the probe.
#[derive(Debug, Default, Clone)]
pub(crate) struct Counts {
    pub steps: usize,
    pub refused: usize,
    /// Steps after which a constraint that was true (or is new) is not
    /// true: the app refuses these (decision A, ADR 0225).
    pub unsolved: usize,
    /// Steps whose failed solve moved the geometry (Milestone 1; none
    /// since ADR 0225).
    pub moved_on_fail: usize,
    /// Value edits that solved and turned a corner of two lines over.
    pub folds: usize,
    /// Steps that shrank a line or a radius to a point, or flung points
    /// (refused since ADR 0225).
    pub collapses: usize,
    /// Edits (not solves) that made a curve of 0.001 mm or more shorter
    /// than 0.00001 mm.
    pub edit_collapses: usize,
    /// Value edits refused because they turn the shape over (ADR 0227).
    pub folds_refused: usize,
    /// Accepted value edits that turned an orientation of ADR 0227 over
    /// (none: the test asserts it).
    pub orient_flips: usize,
    /// Drags that turned an orientation over or took an arc round through
    /// its start (none: the test asserts it; ADR 0229).
    pub drag_jumps: usize,
    /// Points that the analysis shows fixed (not held by Fix) that a drag
    /// of 0.5 mm moves.
    pub false_fixed: usize,
    /// Solves that report "converged" with an equation that is not true
    /// (a circle with a radius below 0).
    pub false_solved: usize,
    /// For each command: how many times it ran, and its time in ms (the
    /// command with its solve, and the checks).
    pub time: std::collections::BTreeMap<Cmd, (usize, f64, f64)>,
    /// For each command: the longest `solve_change`, ms.
    pub slowest: std::collections::BTreeMap<Cmd, f64>,
}

/// A point that the analysis shows fixed and a small drag moves.
/// True if a drag from `before` to `now` jumped: an orientation turned
/// over both along the lines as they are now and along their directions in
/// `before` (a line can go round in many steps, or back through its other
/// end in one), or an arc ran into its own start (ADR 0229).
fn drag_jumped(before: &Sketch, now: &Sketch) -> bool {
    let kept = crate::orient::Kept::of(before);
    let senses = crate::orient::senses(before);
    (!kept.flipped(now).is_empty() && !kept.flipped_in(now, Some(&senses)).is_empty())
        || crate::drag::ran_into_start(before, now)
}

fn false_fixed(s: &Sketch, r: &mut Rng) -> usize {
    let a = s.analyze();
    let held: BTreeSet<PointId> = s
        .constraints
        .iter()
        .filter_map(|c| match c.constraint {
            Constraint::Fix { point, .. } if !c.driven => Some(point),
            _ => None,
        })
        .collect();
    let mut n = 0;
    for q in a.fixed_points.iter().filter(|q| !held.contains(q)).take(3) {
        let Some(at) = s.point(*q) else { continue };
        for _ in 0..2 {
            let mut t = s.clone();
            let ang = r.f(0.0, std::f64::consts::TAU);
            let rep = t.drag(*q, at + p(math::cos(ang), math::sin(ang)) * 0.5);
            if rep.converged && t.point(*q).is_some_and(|x| x.distance(at) > 1e-3) {
                n += 1;
                break;
            }
        }
    }
    n
}

/// Runs `steps` commands from `seed`; asserts each step and counts the
/// faults (`probe` also looks for parts shown fixed that move).
pub(crate) fn run_seed(seed: u64, steps: usize, probe: bool, counts: &mut Counts) {
    let mut r = Rng::new(seed);
    let mut s = if r.chance(0.5) {
        Sketch::with_origin()
    } else {
        Sketch::new()
    };
    for k in 0..steps {
        let before = s.clone();
        let t0 = Instant::now();
        let st = step(&mut s, &mut r);
        let t1 = Instant::now();
        if !check_step(&s, &st, seed, k) {
            assert!(
                probe,
                "a solved sketch has an equation of {}: seed {seed}, step {k}",
                max_residual(&s)
            );
            counts.false_solved += 1;
        }
        let e = counts.time.entry(st.cmd).or_default();
        e.0 += 1;
        e.1 += (t1 - t0).as_secs_f64() * 1000.0;
        e.2 += t1.elapsed().as_secs_f64() * 1000.0;
        let m = counts.slowest.entry(st.cmd).or_default();
        *m = m.max(st.ms);
        counts.steps += 1;
        if st.refused {
            counts.refused += 1;
            continue;
        }
        match &st.refusal {
            Some(Refusal::Collapse(_)) => {
                counts.collapses += 1;
                continue;
            }
            Some(Refusal::Fold(_)) => {
                counts.folds_refused += 1;
                continue;
            }
            Some(_) => {
                counts.unsolved += 1;
                continue;
            }
            None => {}
        }
        // An accepted change: no new untrue constraint, and the solve
        // collapsed nothing. (An edit can make a curve very short by
        // itself: a trim at a crossing near an end. The probe counts it.)
        assert!(
            subset(&untrue(&s, 1e-6), &untrue(&before, 1e-6)),
            "seed {seed}, step {k}"
        );
        assert!(!collapsed(&st.before_solve, &s), "seed {seed}, step {k}");
        if collapsed(&before, &st.before_solve) {
            counts.edit_collapses += 1;
        }
        if !st.report.converged && !same_geometry(&st.before_solve, &s) && max_residual(&s) > 1e-6 {
            counts.moved_on_fail += 1;
        }
        if st.cmd.is_value_edit() && corner_flips(&before, &s) > 0 {
            counts.folds += 1;
        }
        // A value edit keeps the orientations of the sketch (ADR 0227).
        if matches!(st.cmd, Cmd::Value | Cmd::Parameter)
            && before.untrue().is_empty()
            && !crate::orient::Kept::of(&before).flipped(&s).is_empty()
        {
            counts.orient_flips += 1;
            assert!(probe, "a value edit turned the shape over: seed {seed}, step {k}");
        }
        // A drag does not jump (ADR 0229).
        if matches!(st.cmd, Cmd::DragNear | Cmd::DragFar | Cmd::DragLine)
            && before.untrue().is_empty()
            && drag_jumped(&before, &s)
        {
            counts.drag_jumps += 1;
            assert!(probe, "a drag turned the shape over: seed {seed}, step {k}");
        }
        if probe && k % 5 == 4 && max_residual(&s) < 1e-8 {
            counts.false_fixed += false_fixed(&s, &mut r);
        }
    }
}

#[test]
fn random_sketch_commands() {
    let mut counts = Counts::default();
    let t = Instant::now();
    for seed in 1..=SEEDS {
        run_seed(seed, STEPS, false, &mut counts);
    }
    eprintln!("{counts:?} in {:.1} s", t.elapsed().as_secs_f64());
    assert_eq!(counts.steps, SEEDS as usize * STEPS);
}

/// The seeds and steps of the fuzz test in `cargo test`.
const SEEDS: u64 = 3;
const STEPS: usize = 70;

// ---------------------------------------------------------------------
// The families: shapes whose value edits in their range must solve.
// ---------------------------------------------------------------------

/// A filleted rectangle: width, height, the fillet radii. The values to
/// edit (each with its range) and the sketch.
fn filleted_rectangle(r: &mut Rng) -> (Sketch, Vec<(ConstraintId, f64, f64)>) {
    let (w, h) = (r.f(20.0, 60.0), r.f(20.0, 60.0));
    let mut s = Sketch::new();
    let c = [p(0.0, 0.0), p(w, 0.0), p(w, h), p(0.0, h)].map(|q| s.add_point(q));
    let l: Vec<CurveId> = (0..4)
        .map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap())
        .collect();
    s.add_constraint(Constraint::Fix {
        point: c[0],
        at: p(0.0, 0.0),
    })
    .unwrap();
    for i in [0, 2] {
        s.add_constraint(Constraint::Horizontal { line: l[i] }).unwrap();
    }
    for i in [1, 3] {
        s.add_constraint(Constraint::Vertical { line: l[i] }).unwrap();
    }
    let wd = s
        .add_constraint(Constraint::HorizontalDistance {
            a: c[0],
            b: c[1],
            mm: w,
        })
        .unwrap();
    let hd = s
        .add_constraint(Constraint::VerticalDistance {
            a: c[0],
            b: c[3],
            mm: h,
        })
        .unwrap();
    s.solve();
    let rmax = 5.0;
    let mut edits = vec![(wd, 2.0 * rmax + 2.0, 80.0), (hd, 2.0 * rmax + 2.0, 80.0)];
    for k in 0..1 + r.below(4) {
        let (_, dim) = s.fillet(c[(k + 2) % 4], r.f(1.0, rmax)).unwrap();
        s.solve();
        edits.push((dim, 0.5, rmax));
    }
    (s, edits)
}

/// A slot: the distance between its centers and the radius of an end.
fn slot(r: &mut Rng) -> (Sketch, Vec<(ConstraintId, f64, f64)>) {
    let mut s = Sketch::with_origin();
    let a = p(r.f(-20.0, 0.0), r.f(-10.0, 10.0));
    let b = a + p(r.f(10.0, 40.0), r.f(-10.0, 10.0));
    draw_slot(&mut s, a, b, r.f(2.0, 8.0)).unwrap();
    let (axis, end) = (s.curves.iter().find(|c| c.construction).unwrap().id, arcs(&s)[0]);
    let Geometry::Line { a: ca, b: cb } = s.curve(axis).unwrap().geometry else {
        unreachable!()
    };
    let o = s.origin.unwrap();
    s.add_constraint(Constraint::Coincident { a: o, b: ca }).unwrap();
    s.add_constraint(Constraint::Horizontal { line: axis }).unwrap();
    let len = s.point(ca).unwrap().distance(s.point(cb).unwrap());
    let ld = s
        .add_constraint(Constraint::Distance { a: ca, b: cb, mm: len })
        .unwrap();
    let rd = s
        .add_constraint(Constraint::Radius {
            curve: end,
            mm: s.radius(end).unwrap(),
        })
        .unwrap();
    s.solve();
    (s, vec![(ld, 1.0, 80.0), (rd, 1.0, 30.0)])
}

/// A triangle of distances on a fixed side of length `base`: the two
/// distances to the third corner (the ranges keep the triangle).
fn distance_triangle(r: &mut Rng) -> (Sketch, ConstraintId, ConstraintId, f64) {
    let base = r.f(20.0, 40.0);
    let mut s = Sketch::new();
    let a = s.add_point(p(0.0, 0.0));
    let b = s.add_point(p(base, 0.0));
    let c = s.add_point(p(base * r.f(0.2, 0.8), -r.f(5.0, 30.0)));
    for (x, y) in [(a, b), (b, c), (c, a)] {
        s.add_line_between(x, y).unwrap();
    }
    s.add_constraint(Constraint::Fix {
        point: a,
        at: p(0.0, 0.0),
    })
    .unwrap();
    s.add_constraint(Constraint::Fix {
        point: b,
        at: p(base, 0.0),
    })
    .unwrap();
    let pc = s.point(c).unwrap();
    let da = s
        .add_constraint(Constraint::Distance {
            a,
            b: c,
            mm: pc.length(),
        })
        .unwrap();
    let db = s
        .add_constraint(Constraint::Distance {
            a: b,
            b: c,
            mm: pc.distance(p(base, 0.0)),
        })
        .unwrap();
    s.solve();
    (s, da, db, base)
}

/// A family: the sketch and its values to edit, each with its range.
type Family = fn(&mut Rng) -> (Sketch, Vec<(ConstraintId, f64, f64)>);

/// The counts of the families: (edits, unsolved, corner flips).
pub(crate) fn run_families(seeds: u64) -> (usize, usize, usize) {
    let (mut edits, mut unsolved, mut flips) = (0, 0, 0);
    // Each edit as the app makes it (ADR 0225, 0227): a refusal is "not
    // solved"; an accepted edit must keep the turns of the corners and
    // the orientations.
    let mut tally = |before: &Sketch, s: &mut Sketch| {
        edits += 1;
        match s.solve_change(before) {
            Err(_) => unsolved += 1,
            Ok(_) if corner_flips(before, s) > 0 || !crate::orient::Kept::of(before).flipped(s).is_empty() => {
                flips += 1
            }
            Ok(_) => {}
        }
    };
    for seed in 1..=seeds {
        let mut r = Rng::new(seed);
        for build in [filleted_rectangle as Family, slot] {
            let (mut s, list) = build(&mut r);
            for _ in 0..12 {
                let (id, lo, hi) = list[r.below(list.len())];
                let before = s.clone();
                s.set_value(id, r.f(lo, hi)).unwrap();
                tally(&before, &mut s);
            }
        }
        let (mut s, da, db, base) = distance_triangle(&mut r);
        for _ in 0..12 {
            // |a - b| < base < a + b, with 1 mm to spare.
            let a = r.f(base / 2.0 + 1.0, 60.0);
            let b = r.f((base - a).abs() + 1.0, (a + base - 1.0).min(60.0));
            let before = s.clone();
            s.set_value(da, a).unwrap();
            s.set_value(db, b).unwrap();
            tally(&before, &mut s);
        }
    }
    (edits, unsolved, flips)
}

#[test]
fn a_slot_keeps_round_ends() {
    // A slot 6 mm wide: lengths from 0.2 to 3 times its width keep both
    // ends half circles that bulge out (ADR 0227).
    let mut s = Sketch::with_origin();
    draw_slot(&mut s, p(0.0, 0.0), p(20.0, 0.0), 3.0).unwrap();
    let axis = s.curves.iter().find(|c| c.construction).unwrap().id;
    let Geometry::Line { a: ca, b: cb } = s.curve(axis).unwrap().geometry else {
        unreachable!()
    };
    let o = s.origin.unwrap();
    s.add_constraint(Constraint::Coincident { a: o, b: ca }).unwrap();
    s.add_constraint(Constraint::Horizontal { line: axis }).unwrap();
    let ld = s
        .add_constraint(Constraint::Distance { a: ca, b: cb, mm: 20.0 })
        .unwrap();
    s.add_constraint(Constraint::Radius {
        curve: arcs(&s)[0],
        mm: 3.0,
    })
    .unwrap();
    assert!(s.solve().ok());
    let start = s.clone();
    let kept = crate::orient::Kept::of(&start);
    for times in [3.0, 1.0, 0.5, 0.2, 2.0] {
        let before = s.clone();
        s.set_value(ld, times * 6.0).unwrap();
        assert!(s.solve_change(&before).is_ok(), "× {times}");
        assert!(kept.flipped(&s).is_empty(), "× {times}");
        assert_eq!(corner_flips(&start, &s), 0, "× {times}");
        for arc in arcs(&s) {
            let Geometry::Arc { center, start, end, .. } = s.curve(arc).unwrap().geometry else {
                unreachable!()
            };
            let (m, a, b) = (s.point(center).unwrap(), s.point(start).unwrap(), s.point(end).unwrap());
            let (u, v) = (a - m, b - m);
            let sweep = emb_geom::math::atan2(u.cross(v), u.dot(v)).rem_euclid(std::f64::consts::TAU);
            assert!((sweep - std::f64::consts::PI).abs() < 1e-6, "× {times}: {sweep}");
        }
    }
}

#[test]
fn value_edits_of_the_families_solve() {
    let (edits, unsolved, flips) = run_families(8);
    eprintln!("families: {edits} edits, {unsolved} not solved, {flips} turned over");
    assert_eq!(unsolved, 0);
    assert_eq!(flips, 0);
}

// ---------------------------------------------------------------------
// The probe.
// ---------------------------------------------------------------------

/// The cases (a) to (g) of the plan: what the engine does with them.
pub(crate) fn plan_cases() -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    // (a) A half circle with fixed ends: the radius from 10 to 15 mm.
    {
        let mut s = Sketch::new();
        let c0 = s.add_point(p(0.0, 0.0));
        let st = s.add_point(p(10.0, 0.0));
        let en = s.add_point(p(-10.0, 0.0));
        let a = s.add_arc_between(c0, st, en, 10.0).unwrap();
        s.add_constraint(Constraint::Fix {
            point: st,
            at: p(10.0, 0.0),
        })
        .unwrap();
        s.add_constraint(Constraint::Fix {
            point: en,
            at: p(-10.0, 0.0),
        })
        .unwrap();
        let rd = s.add_constraint(Constraint::Radius { curve: a, mm: 10.0 }).unwrap();
        let before = s.analyze();
        s.set_value(rd, 15.0).unwrap();
        let rep = s.solve();
        out.push((
            "a",
            format!(
                "repeated before: {}; solved: {}; radius {:.3}",
                before.redundant.contains(&rd),
                rep.converged,
                s.radius(a).unwrap()
            ),
        ));
    }
    // (c) Lengths 10, 10 and a new 30 in a triangle.
    {
        let mut s = Sketch::new();
        let c = [p(0.0, 0.0), p(10.0, 0.0), p(5.0, -8.0)].map(|q| s.add_point(q));
        let l = [0, 1, 2].map(|i| s.add_line_between(c[i], c[(i + 1) % 3]).unwrap());
        s.add_constraint(Constraint::Fix {
            point: c[0],
            at: p(0.0, 0.0),
        })
        .unwrap();
        s.add_constraint(Constraint::Horizontal { line: l[0] }).unwrap();
        s.add_constraint(Constraint::Length { line: l[0], mm: 10.0 }).unwrap();
        s.add_constraint(Constraint::Length { line: l[1], mm: 10.0 }).unwrap();
        s.solve();
        let before = s.clone();
        s.add_constraint(Constraint::Length { line: l[2], mm: 30.0 }).unwrap();
        let rep = s.solve();
        out.push((
            "c",
            format!(
                "solved: {}; shape kept: {}; corner turn kept: {}",
                rep.converged,
                same_geometry(&before, &s),
                corner_flips(&before, &s) == 0 && corner_turns(&s).len() == corner_turns(&before).len()
            ),
        ));
    }
    // (e) A rectangle with a fillet of 5 mm: the height 20 → 4 mm.
    {
        let mut s = Sketch::new();
        let c = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 20.0), p(0.0, 20.0)].map(|q| s.add_point(q));
        let l: Vec<CurveId> = (0..4)
            .map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap())
            .collect();
        s.add_constraint(Constraint::Fix {
            point: c[0],
            at: Point::ZERO,
        })
        .unwrap();
        for i in [0, 2] {
            s.add_constraint(Constraint::Horizontal { line: l[i] }).unwrap();
        }
        for i in [1, 3] {
            s.add_constraint(Constraint::Vertical { line: l[i] }).unwrap();
        }
        s.add_constraint(Constraint::Length { line: l[0], mm: 40.0 }).unwrap();
        let h = s
            .add_constraint(Constraint::VerticalDistance {
                a: c[0],
                b: c[3],
                mm: 20.0,
            })
            .unwrap();
        s.solve();
        s.fillet(c[2], 5.0).unwrap();
        s.solve();
        let before = s.clone();
        s.set_value(h, 4.0).unwrap();
        // A plain solve, then the change as the app makes it (ADR 0227).
        let mut plain = s.clone();
        let rep = plain.solve();
        // The right side goes up from its corner at (40, 0) to the fillet.
        let folded = match plain.shape(l[1]) {
            Some(Shape::Line { a, b }) => a.y.max(b.y) < 1e-6,
            _ => true,
        };
        let change = match s.solve_change(&before) {
            Ok(_) => "accepted".to_string(),
            Err(Refusal::Fold(list)) => format!("refused as a fold of {} constraints", list.len()),
            Err(e) => format!("refused: {e:?}"),
        };
        out.push((
            "e",
            format!(
                "a plain solve: solved: {}; the right side folded back past its corner: {folded}; \
                 corner flips {}; the change: {change}",
                rep.converged,
                corner_flips(&before, &plain)
            ),
        ));
    }
    // (f) A two-line arm dragged out of reach.
    {
        let mut s = Sketch::new();
        let a = s.add_point(p(0.0, 0.0));
        let b = s.add_point(p(21.213, -21.213));
        let c = s.add_point(p(42.426, 0.0));
        let l1 = s.add_line_between(a, b).unwrap();
        let l2 = s.add_line_between(b, c).unwrap();
        s.add_constraint(Constraint::Fix {
            point: a,
            at: p(0.0, 0.0),
        })
        .unwrap();
        s.add_constraint(Constraint::Length { line: l1, mm: 30.0 }).unwrap();
        s.add_constraint(Constraint::Length { line: l2, mm: 30.0 }).unwrap();
        s.solve();
        let rep = s.drag(c, p(200.0, 0.0));
        let err = max_residual(&s);
        let hand = s.point(c).unwrap();
        s.drag(c, p(42.0, 0.0));
        let elbow_below = s.point(b).unwrap().y < 0.0;
        out.push((
            "f",
            format!(
                "solved: {}; error {:.3} mm; hand at ({:.2}, {:.2}); elbow kept after the next drag: {elbow_below}",
                rep.converged, err, hand.x, hand.y
            ),
        ));
    }
    // (g) A line that turns round its fixed end, at a turning point.
    {
        let mut s = Sketch::new();
        let a = s.add_point(p(-20.0, 0.0));
        let b = s.add_point(p(20.0, 0.0));
        let l = s.add_line_between(a, b).unwrap();
        s.add_constraint(Constraint::Fix {
            point: a,
            at: p(-20.0, 0.0),
        })
        .unwrap();
        s.add_constraint(Constraint::Length { line: l, mm: 40.0 }).unwrap();
        let q = s.add_point(p(0.0, -10.0));
        s.add_constraint(Constraint::Fix {
            point: q,
            at: p(0.0, -10.0),
        })
        .unwrap();
        let pt = s.add_point(p(0.0, 0.0));
        s.add_constraint(Constraint::OnCurve { point: pt, curve: l }).unwrap();
        s.add_constraint(Constraint::Distance { a: q, b: pt, mm: 10.0 })
            .unwrap();
        s.solve();
        let an = s.analyze();
        out.push((
            "g",
            format!("the free end shown fixed: {}", an.fixed_points.contains(&b)),
        ));
    }
    out
}

/// The probe of the plan (release build):
/// The hash of the bits of the points and radii after each step of the
/// first `SKETCH_FUZZ_SEEDS` seeds (60 by default), and of each refusal:
/// a change of the solver that must not change the numbers keeps it
/// (ADR 0235: `d704d2a3c6ecd1d1`, 413 refusals, on 2026-12-15).
/// `cargo test --release -p emb-sketch -- --ignored probe_sketch_bits --nocapture`.
#[test]
#[ignore]
fn probe_sketch_bits() {
    use std::hash::{Hash, Hasher};
    let seeds: u64 = std::env::var("SKETCH_FUZZ_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    let t = Instant::now();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut refusals = 0usize;
    for seed in 1..=seeds {
        let mut r = Rng::new(seed);
        let mut s = if r.chance(0.5) {
            Sketch::with_origin()
        } else {
            Sketch::new()
        };
        for _ in 0..150 {
            let st = step(&mut s, &mut r);
            if let Some(f) = &st.refusal {
                refusals += 1;
                format!("{f:?}").hash(&mut h);
            }
            for p in &s.points {
                p.pos.x.to_bits().hash(&mut h);
                p.pos.y.to_bits().hash(&mut h);
            }
            for c in &s.curves {
                if let Geometry::Circle { radius, .. } | Geometry::Arc { radius, .. } = c.geometry {
                    radius.to_bits().hash(&mut h);
                }
            }
        }
    }
    println!(
        "bits: {:016x}, {refusals} refusals, {seeds} seeds in {:.1} s",
        h.finish(),
        t.elapsed().as_secs_f64()
    );
}

/// `cargo test --release -p emb-sketch -- --ignored probe_sketch_robustness --nocapture`.
/// `SKETCH_FUZZ_SEEDS` sets the number of seeds (1,000 by default).
#[test]
#[ignore]
fn probe_sketch_robustness() {
    let seeds: u64 = std::env::var("SKETCH_FUZZ_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let t = Instant::now();
    let mut counts = Counts::default();
    for seed in 1..=seeds {
        run_seed(seed, 150, true, &mut counts);
    }
    println!(
        "fuzz: {seeds} seeds of 150 commands in {:.1} s",
        t.elapsed().as_secs_f64()
    );
    println!("{counts:#?}");
    let (edits, unsolved, flips) = run_families(64);
    println!("families: {edits} edits, {unsolved} not solved, {flips} turned over");
    for (case, text) in plan_cases() {
        println!("case {case}: {text}");
    }
}
