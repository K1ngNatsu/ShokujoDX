use emb_geom::Point;
use proptest::prelude::*;

use super::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn near(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-6
}

/// A rectangle of four lines with shared corners, a little out of shape.
/// Returns the sketch, the four lines (bottom, right, top, left) and the
/// four corners.
fn rough_rectangle() -> (Sketch, [CurveId; 4], [PointId; 4]) {
    let mut s = Sketch::new();
    let c = [p(0.0, 0.0), p(52.0, 1.0), p(49.0, 31.0), p(-1.0, 29.0)].map(|q| s.add_point(q));
    let l = [0, 1, 2, 3].map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap());
    (s, l, c)
}

/// The rectangle with horizontal and vertical sides, 60 × 40, the first
/// corner fixed at (10, 10).
fn rectangle() -> (Sketch, [CurveId; 4], [PointId; 4]) {
    let (mut s, l, c) = rough_rectangle();
    for i in [0, 2] {
        s.add_constraint(Constraint::Horizontal { line: l[i] }).unwrap();
    }
    for i in [1, 3] {
        s.add_constraint(Constraint::Vertical { line: l[i] }).unwrap();
    }
    s.add_constraint(Constraint::Length { line: l[0], mm: 60.0 }).unwrap();
    s.add_constraint(Constraint::Length { line: l[1], mm: 40.0 }).unwrap();
    s.add_constraint(Constraint::Fix {
        point: c[0],
        at: p(10.0, 10.0),
    })
    .unwrap();
    (s, l, c)
}

#[test]
fn a_rectangle_solves_and_is_fully_constrained() {
    let (mut s, _, c) = rectangle();
    let r = s.solve();
    assert!(r.converged, "{r:?}");
    assert!(near(s.point(c[0]).unwrap(), p(10.0, 10.0)));
    assert!(near(s.point(c[1]).unwrap(), p(70.0, 10.0)));
    assert!(near(s.point(c[2]).unwrap(), p(70.0, 50.0)));
    assert!(near(s.point(c[3]).unwrap(), p(10.0, 50.0)));
    let a = s.analyze();
    assert_eq!(a.free, 0, "{a:?}");
    assert!(a.is_fully_constrained());
    assert_eq!(a.fixed_points.len(), 4);
    assert_eq!(a.fixed_curves.len(), 4);
    assert!(a.redundant.is_empty() && a.conflicting.is_empty());
}

#[test]
fn free_motions_without_a_fixed_point() {
    let (mut s, l, _) = rough_rectangle();
    for i in [0, 2] {
        s.add_constraint(Constraint::Horizontal { line: l[i] }).unwrap();
    }
    for i in [1, 3] {
        s.add_constraint(Constraint::Vertical { line: l[i] }).unwrap();
    }
    assert!(s.solve().converged);
    // 8 variables, 4 equations: width, height and the place.
    assert_eq!(s.analyze().free, 4);
    s.add_constraint(Constraint::Length { line: l[0], mm: 60.0 }).unwrap();
    s.add_constraint(Constraint::Length { line: l[1], mm: 40.0 }).unwrap();
    assert!(s.solve().converged);
    let a = s.analyze();
    assert_eq!(a.free, 2, "it can still move as a whole");
    assert!(a.fixed_points.is_empty());
}

#[test]
fn a_repeated_constraint_is_redundant() {
    let (mut s, l, _) = rectangle();
    let extra = s.add_constraint(Constraint::Parallel { a: l[0], b: l[2] }).unwrap();
    assert!(s.solve().converged);
    let a = s.analyze();
    assert_eq!(a.redundant, vec![extra]);
    assert!(a.conflicting.is_empty());
}

#[test]
fn a_conflict_is_named() {
    let (mut s, l, _) = rectangle();
    assert!(s.solve().ok());
    let bad = s.add_constraint(Constraint::Length { line: l[2], mm: 75.0 }).unwrap();
    let r = s.solve();
    assert!(!r.converged);
    let a = s.analyze();
    assert_eq!(a.conflicting, vec![bad], "{a:?}");
    // Remove it, and the sketch solves again.
    assert!(s.remove_constraint(bad));
    assert!(s.solve().converged);
    assert!(s.analyze().conflicting.is_empty());
}

#[test]
fn a_change_of_a_dimension_moves_the_sketch() {
    let (mut s, _, c) = rectangle();
    s.solve();
    let width = s
        .constraints
        .iter()
        .find(|c| c.constraint.value() == Some(60.0))
        .unwrap()
        .id;
    s.set_value(width, 80.0).unwrap();
    assert!(s.solve().converged);
    assert!(near(s.point(c[2]).unwrap(), p(90.0, 50.0)));
    assert_eq!(s.set_value(width, -1.0), Err(SketchError::BadValue));
    assert_eq!(s.set_value(width, f64::NAN), Err(SketchError::BadValue));
}

#[test]
fn circles_arcs_and_tangents() {
    let mut s = Sketch::new();
    let base = s.add_line(p(0.0, 0.0), p(100.0, 0.5));
    let circle = s.add_circle(p(40.0, 12.0), 8.0).unwrap();
    let ring = s.add_circle(p(41.0, 13.0), 3.0).unwrap();
    let arc = s.add_arc(p(80.0, 30.0), p(90.0, 30.0), p(80.0, 41.0)).unwrap();
    s.add_constraint(Constraint::Horizontal { line: base }).unwrap();
    s.add_constraint(Constraint::Tangent {
        a: base,
        b: circle,
        inside: false,
    })
    .unwrap();
    s.add_constraint(Constraint::Radius {
        curve: circle,
        mm: 10.0,
    })
    .unwrap();
    s.add_constraint(Constraint::Concentric { a: circle, b: ring }).unwrap();
    s.add_constraint(Constraint::Diameter { curve: ring, mm: 4.0 }).unwrap();
    s.add_constraint(Constraint::Equal { a: arc, b: circle }).unwrap();
    s.add_constraint(Constraint::Tangent {
        a: circle,
        b: arc,
        inside: false,
    })
    .unwrap();
    let r = s.solve();
    assert!(r.converged, "{r:?}");
    let Geometry::Line { a, b } = s.curve(base).unwrap().geometry else {
        panic!("a line")
    };
    let y = s.point(a).unwrap().y;
    assert!((s.point(b).unwrap().y - y).abs() < 1e-9);
    let Geometry::Circle { center, radius } = s.curve(circle).unwrap().geometry else {
        panic!("a circle")
    };
    let cc = s.point(center).unwrap();
    assert!((radius - 10.0).abs() < 1e-9);
    assert!(((cc.y - y).abs() - 10.0).abs() < 1e-9, "tangent to the line");
    assert!((s.radius(ring).unwrap() - 2.0).abs() < 1e-9);
    let Geometry::Arc {
        center: ac,
        start,
        end,
        radius: ar,
    } = s.curve(arc).unwrap().geometry
    else {
        panic!("an arc")
    };
    assert!((ar - 10.0).abs() < 1e-9, "equal to the circle");
    let acp = s.point(ac).unwrap();
    assert!((acp.distance(cc) - 20.0).abs() < 1e-9, "tangent circles");
    for q in [start, end] {
        assert!(
            (s.point(q).unwrap().distance(acp) - 10.0).abs() < 1e-9,
            "the ends are on the arc"
        );
    }
    // The path of the arc goes from its start to its end.
    let path = s.curve_path(arc).unwrap();
    let pts: Vec<Point> = path.points().collect();
    assert!(near(pts[0], s.point(start).unwrap()));
    assert!(near(*pts.last().unwrap(), s.point(end).unwrap()));
}

#[test]
fn points_on_curves_midpoints_symmetry_and_angles() {
    let mut s = Sketch::new();
    let axis = s.add_line(p(0.0, -20.0), p(0.5, 20.0));
    let l1 = s.add_line(p(-10.0, 0.0), p(-3.0, 8.0));
    let l2 = s.add_line(p(11.0, 1.0), p(4.0, 7.0));
    let mid = s.add_point(p(3.0, 3.0));
    let on = s.add_point(p(30.0, 30.0));
    let circle = s.add_circle(p(0.0, 40.0), 5.0).unwrap();
    s.add_constraint(Constraint::Vertical { line: axis }).unwrap();
    let ends = |s: &Sketch, l: CurveId| match s.curve(l).unwrap().geometry {
        Geometry::Line { a, b } => (a, b),
        _ => unreachable!(),
    };
    let (a1, b1) = ends(&s, l1);
    let (a2, b2) = ends(&s, l2);
    s.add_constraint(Constraint::Symmetric {
        a: a1,
        b: a2,
        line: axis,
    })
    .unwrap();
    s.add_constraint(Constraint::Symmetric {
        a: b1,
        b: b2,
        line: axis,
    })
    .unwrap();
    s.add_constraint(Constraint::Midpoint { point: mid, line: l2 }).unwrap();
    s.add_constraint(Constraint::OnCurve {
        point: on,
        curve: circle,
    })
    .unwrap();
    s.add_constraint(Constraint::Angle {
        a: axis,
        b: l1,
        deg: 30.0,
    })
    .unwrap();
    s.add_constraint(Constraint::Distance { a: a1, b: b1, mm: 12.0 })
        .unwrap();
    let r = s.solve();
    assert!(r.converged, "{r:?}");
    let q = |id| s.point(id).unwrap();
    let ax = q(ends(&s, axis).0).x;
    assert!((q(a1).x + q(a2).x - 2.0 * ax).abs() < 1e-9 && (q(a1).y - q(a2).y).abs() < 1e-9);
    assert!(near(q(mid), q(a2).midpoint(q(b2))));
    let Geometry::Circle { center, radius } = s.curve(circle).unwrap().geometry else {
        unreachable!()
    };
    assert!((q(on).distance(q(center)) - radius).abs() < 1e-9);
    assert!((q(a1).distance(q(b1)) - 12.0).abs() < 1e-9);
    let (da, db) = (q(ends(&s, axis).1) - q(ends(&s, axis).0), q(b1) - q(a1));
    let angle = math::to_degrees(math::atan2(da.cross(db), da.dot(db)));
    assert!((angle - 30.0).abs() < 1e-6, "{angle}");
}

#[test]
fn a_drag_keeps_the_constraints() {
    // A free point goes to the pointer.
    let mut s = Sketch::new();
    let free = s.add_point(p(0.0, 0.0));
    assert!(s.drag(free, p(5.0, 7.0)).converged);
    assert!(near(s.point(free).unwrap(), p(5.0, 7.0)));
    // A line 30 mm long from a fixed point: its end goes toward the pointer.
    let mut s = Sketch::new();
    let l = s.add_line(p(0.0, 0.0), p(30.0, 0.0));
    let Geometry::Line { a, b } = s.curve(l).unwrap().geometry else {
        unreachable!()
    };
    s.add_constraint(Constraint::Fix {
        point: a,
        at: p(0.0, 0.0),
    })
    .unwrap();
    s.add_constraint(Constraint::Length { line: l, mm: 30.0 }).unwrap();
    let r = s.drag(b, p(0.0, 50.0));
    assert!(r.converged, "{r:?}");
    assert!(near(s.point(a).unwrap(), p(0.0, 0.0)));
    assert!(near(s.point(b).unwrap(), p(0.0, 30.0)), "{:?}", s.point(b));
    // In a rectangle with free motions, the dragged corner follows the pointer.
    let (mut s, l, c) = rough_rectangle();
    for i in [0, 2] {
        s.add_constraint(Constraint::Horizontal { line: l[i] }).unwrap();
    }
    for i in [1, 3] {
        s.add_constraint(Constraint::Vertical { line: l[i] }).unwrap();
    }
    s.solve();
    assert!(s.drag(c[2], p(80.0, 60.0)).converged);
    assert!(s.point(c[2]).unwrap().distance(p(80.0, 60.0)) < 1e-3);
}

#[test]
fn a_line_drags_with_both_ends() {
    let (mut s, l, c) = rough_rectangle();
    for i in [0, 2] {
        s.add_constraint(Constraint::Horizontal { line: l[i] }).unwrap();
    }
    for i in [1, 3] {
        s.add_constraint(Constraint::Vertical { line: l[i] }).unwrap();
    }
    s.solve();
    // The top line goes 10 mm up: the rectangle grows, the bottom stays.
    let (a, b) = (s.point(c[2]).unwrap(), s.point(c[3]).unwrap());
    let bottom = s.point(c[0]).unwrap();
    let up = p(0.0, 10.0);
    assert!(s.drag_points(&[(c[2], a + up), (c[3], b + up)]).converged);
    assert!(near(s.point(c[2]).unwrap(), a + up));
    assert!(near(s.point(c[0]).unwrap(), bottom));
}

#[test]
fn wrong_curves_and_missing_parts_are_refused() {
    let mut s = Sketch::new();
    let l = s.add_line(p(0.0, 0.0), p(10.0, 0.0));
    let c = s.add_circle(p(0.0, 10.0), 3.0).unwrap();
    assert!(matches!(
        s.add_constraint(Constraint::Horizontal { line: c }),
        Err(SketchError::WrongCurves(_))
    ));
    assert!(matches!(
        s.add_constraint(Constraint::Radius { curve: l, mm: 2.0 }),
        Err(SketchError::WrongCurves(_))
    ));
    assert!(matches!(
        s.add_constraint(Constraint::Equal { a: l, b: c }),
        Err(SketchError::WrongCurves(_))
    ));
    assert!(matches!(
        s.add_constraint(Constraint::Parallel { a: l, b: l }),
        Err(SketchError::WrongCurves(_))
    ));
    assert_eq!(
        s.add_constraint(Constraint::Horizontal { line: CurveId(999) }),
        Err(SketchError::Missing)
    );
    assert_eq!(s.add_circle(p(0.0, 0.0), 0.0), Err(SketchError::BadRadius));
    assert_eq!(
        s.add_constraint(Constraint::Length { line: l, mm: 1e9 }),
        Err(SketchError::BadValue)
    );
}

#[test]
fn removing_a_curve_removes_its_constraints_and_points() {
    let (mut s, l, c) = rectangle();
    let n_points = s.points.len();
    assert!(s.remove_curve(l[0]));
    // The corners stay (the other lines use them); the length of the line goes.
    assert_eq!(s.points.len(), n_points);
    assert!(!s.constraints.iter().any(|x| x.constraint.curves().contains(&l[0])));
    assert!(s.remove_curve(l[1]));
    // Corner 1 has no line now.
    assert!(s.point(c[1]).is_none());
    assert!(s.point(c[0]).is_some());
}

#[test]
fn json_round_trip() {
    let (mut s, _, _) = rectangle();
    let arc = s.add_arc(p(0.0, 0.0), p(5.0, 0.0), p(0.0, 5.0)).unwrap();
    s.set_construction(arc, true);
    s.solve();
    let text = serde_json::to_string(&s).unwrap();
    let back: Sketch = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s);
    // New ids do not repeat old ones.
    let mut back = back;
    let id = back.add_point(p(1.0, 1.0));
    assert!(s.points.iter().all(|q| q.id != id));
}

/// A chain of `n` lines with shared ends, each 10 mm long, every other one
/// horizontal (the others at 30°), and the first point fixed: as drawn,
/// so the constraints are true.
fn chain(n: usize) -> (Sketch, PointId) {
    let mut s = Sketch::new();
    let mut prev = s.add_point(p(0.0, 0.0));
    let first = prev;
    let mut at = p(0.0, 0.0);
    for i in 0..n {
        let (sin, cos) = if i % 2 == 0 { (0.0, 1.0) } else { (0.5, 0.75f64.sqrt()) };
        at += p(10.0 * cos, 10.0 * sin);
        let q = s.add_point(at);
        let l = s.add_line_between(prev, q).unwrap();
        s.add_constraint(Constraint::Length { line: l, mm: 10.0 }).unwrap();
        if i % 2 == 0 {
            s.add_constraint(Constraint::Horizontal { line: l }).unwrap();
        }
        prev = q;
    }
    s.add_constraint(Constraint::Fix {
        point: first,
        at: p(0.0, 0.0),
    })
    .unwrap();
    s.solve();
    (s, prev)
}

#[test]
fn two_hundred_curves_solve_fast_enough_for_a_drag() {
    let (mut s, last) = chain(200);
    let to = s.point(last).unwrap() + p(-15.0, 20.0);
    let t = std::time::Instant::now();
    let r = s.drag(last, to);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    assert!(r.converged, "{r:?}");
    eprintln!("drag of a chain of 200 lines: {ms:.2} ms");
    // The exit test of the milestone: under 20 ms (release build).
    let limit = if cfg!(debug_assertions) { 2000.0 } else { 20.0 };
    assert!(ms < limit, "{ms:.1} ms");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A random polygon with constraints made from its own shape always
    /// solves after its points move a little.
    #[test]
    fn solvable_sketches_solve(
        pts in prop::collection::vec((-50.0f64..50.0, -50.0f64..50.0), 3..8),
        kinds in prop::collection::vec(0u8..4, 8),
        noise in prop::collection::vec((-1.0f64..1.0, -1.0f64..1.0), 8),
    ) {
        let mut s = Sketch::new();
        let ids: Vec<PointId> = pts.iter().map(|(x, y)| s.add_point(p(*x, *y))).collect();
        let n = ids.len();
        // No two points at one place (the shape would have no direction).
        for i in 0..n {
            for j in i + 1..n {
                prop_assume!(s.point(ids[i]).unwrap().distance(s.point(ids[j]).unwrap()) > 1.0);
            }
        }
        let lines: Vec<CurveId> = (0..n).map(|i| s.add_line_between(ids[i], ids[(i + 1) % n]).unwrap()).collect();
        let len = |s: &Sketch, l: CurveId| match s.curve(l).unwrap().geometry {
            Geometry::Line { a, b } => s.point(a).unwrap().distance(s.point(b).unwrap()),
            _ => unreachable!(),
        };
        for (i, l) in lines.iter().enumerate() {
            match kinds[i % kinds.len()] {
                0 => { s.add_constraint(Constraint::Length { line: *l, mm: len(&s, *l) }).unwrap(); }
                1 => {
                    let (a, b) = (ids[i], ids[(i + 1) % n]);
                    let d = s.point(b).unwrap() - s.point(a).unwrap();
                    s.add_constraint(Constraint::HorizontalDistance { a, b, mm: d.x }).unwrap();
                }
                2 => {
                    let next = lines[(i + 1) % n];
                    let (da, db) = match (s.curve(*l).unwrap().geometry, s.curve(next).unwrap().geometry) {
                        (Geometry::Line { a, b }, Geometry::Line { a: c, b: d }) => (
                            s.point(b).unwrap() - s.point(a).unwrap(),
                            s.point(d).unwrap() - s.point(c).unwrap(),
                        ),
                        _ => unreachable!(),
                    };
                    let deg = math::to_degrees(math::atan2(da.cross(db), da.dot(db)));
                    s.add_constraint(Constraint::Angle { a: *l, b: next, deg }).unwrap();
                }
                _ => {}
            }
        }
        let first = s.point(ids[0]).unwrap();
        s.add_constraint(Constraint::Fix { point: ids[0], at: first }).unwrap();
        for (k, id) in ids.iter().enumerate() {
            let q = s.point(*id).unwrap();
            let (dx, dy) = noise[k % noise.len()];
            s.set_point(*id, q + p(dx, dy));
        }
        let r = s.solve();
        prop_assert!(r.converged, "{:?}", r);
        prop_assert!(r.max_error < 1e-6);
    }
}

#[test]
fn the_origin_is_fixed_and_stays() {
    let mut s = Sketch::with_origin();
    let o = s.origin.unwrap();
    assert_eq!(s.point(o), Some(Point::ZERO));
    // It cannot go, and its Fix cannot go.
    assert!(!s.remove_point(o));
    let fix = s.constraints[0].id;
    assert!(!s.remove_constraint(fix));
    // A drag does not move it.
    s.drag(o, p(10.0, 5.0));
    assert!(s.point(o).unwrap().distance(Point::ZERO) < 1e-6);
    // A line can start at it.
    let a = s.add_point(p(20.0, 0.0));
    let l = s.add_line_between(o, a).unwrap();
    assert!(s.remove_curve(l));
    assert!(s.point(o).is_some(), "the origin stays when its line goes");
    // Through a file, and a file of an older version has no origin.
    let back: Sketch = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(back.origin, Some(o));
    let old: Sketch = serde_json::from_str(&serde_json::to_string(&Sketch::new()).unwrap()).unwrap();
    assert_eq!(old.origin, None);
}

// ---------------------------------------------------------------------
// A failed solve changes nothing (sketch robustness plan, Milestone 2,
// ADR 0225).
// ---------------------------------------------------------------------

/// A triangle with a fixed corner, a horizontal side and two sides of
/// 10 mm. Returns the sketch and its three sides.
fn triangle_of_tens() -> (Sketch, [CurveId; 3]) {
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
    assert!(s.solve().ok());
    (s, l)
}

#[test]
fn a_solve_that_fails_changes_nothing() {
    // Case c of the plan: lengths of 10, 10 and 30 mm cannot make a
    // triangle. The triangle stayed flat before.
    let (mut s, l) = triangle_of_tens();
    let shape: Vec<Point> = s.points.iter().map(|q| q.pos).collect();
    let id = s.add_constraint(Constraint::Length { line: l[2], mm: 30.0 }).unwrap();
    let r = s.solve();
    assert!(!r.converged && r.restored, "{r:?}");
    assert!(r.failing.contains(&id), "{r:?}");
    assert_eq!(s.points.iter().map(|q| q.pos).collect::<Vec<_>>(), shape);
    // A solve that stalls far from a solution stops early.
    assert!(r.steps < 100, "{} steps", r.steps);
    // Only the new length is not true; Relax removes it.
    assert_eq!(s.untrue(), vec![id]);
    let removed = s.relax();
    assert_eq!(removed, vec![Constraint::Length { line: l[2], mm: 30.0 }]);
    assert!(s.solve().ok());
}

#[test]
fn a_change_that_does_not_solve_is_refused() {
    let (s, l) = triangle_of_tens();
    let before = s.clone();
    let mut work = s.clone();
    let id = work
        .add_constraint(Constraint::Length { line: l[2], mm: 30.0 })
        .unwrap();
    match work.solve_change(&before) {
        // The names of the conflict: ADR 0226.
        Err(Refusal::ConflictsWith { new, .. }) => {
            assert_eq!(new[0].0, id, "the new length first: {new:?}");
            assert!(matches!(new[0].1, Constraint::Length { mm, .. } if mm == 30.0));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(work, before, "the sketch is as before");
    // A value that solves is not refused.
    let mut work = s.clone();
    let id = work
        .add_constraint(Constraint::Length { line: l[2], mm: 12.0 })
        .unwrap();
    assert!(work.solve_change(&before).is_ok());
    assert!(work.constraint(id).is_some());
    assert!(work.untrue().is_empty());
}

#[test]
fn a_solve_that_makes_a_line_a_point_fails() {
    let mut s = Sketch::new();
    let l = s.add_line(p(0.0, 0.0), p(10.0, 0.0));
    let Geometry::Line { a, b } = s.curve(l).unwrap().geometry else {
        unreachable!()
    };
    let before = s.clone();
    s.add_constraint(Constraint::Coincident { a, b }).unwrap();
    match s.solve_change(&before) {
        Err(Refusal::Collapse(Collapse::Shrunk(c))) => assert_eq!(c, l),
        other => panic!("{other:?}"),
    }
    assert_eq!(s, before);
    // The plain solve reports it and keeps the line.
    s.add_constraint(Constraint::Coincident { a, b }).unwrap();
    let r = s.solve();
    assert_eq!(r.collapse, Some(Collapse::Shrunk(l)));
    assert!(r.restored && !r.ok());
    assert!(s.point(a).unwrap().distance(s.point(b).unwrap()) > 9.9);
}

#[test]
fn a_drag_out_of_reach_keeps_the_lengths() {
    // Case f of the plan: an arm of two lines of 30 mm. A drag to 200 mm
    // failed and left the lengths 45 mm wrong.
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
    assert!(s.solve().ok());
    let before = s.clone();
    let r = s.drag(c, p(200.0, 0.0));
    assert!(s.untrue().is_empty(), "the lengths stay true: {r:?}");
    if !r.ok() {
        assert!(r.restored);
        assert_eq!(s, before, "a drag that does not solve changes nothing");
    }
    // The next drag keeps the elbow on its side.
    assert!(s.drag(c, p(42.0, 0.0)).ok());
    assert!(s.point(b).unwrap().y < 0.0);
}

#[test]
fn an_old_conflict_does_not_refuse_other_changes() {
    // A sketch from a file with a conflict (lengths of 10, 10 and 30 mm),
    // and a free line apart from it.
    let (mut s, l) = triangle_of_tens();
    let id = s.add_constraint(Constraint::Length { line: l[2], mm: 30.0 }).unwrap();
    let other = s.add_line(p(50.0, 0.0), p(60.0, 3.0));
    let before = s.clone();
    let mut work = s.clone();
    work.add_constraint(Constraint::Horizontal { line: other }).unwrap();
    let r = work.solve_change(&before).expect("the free line can be horizontal");
    assert!(!r.converged, "the old conflict stays");
    assert_eq!(work.untrue(), vec![id]);
    let Some(Shape::Line { a, b }) = work.shape(other) else {
        unreachable!()
    };
    assert!((a.y - b.y).abs() < 1e-9);
}

// ---------------------------------------------------------------------
// Milestone 3 of the robustness plan: conflicts with names (ADR 0226).
// ---------------------------------------------------------------------

/// The constraints of a refusal that conflicts with others.
fn conflicts_with(r: Result<SolveReport, Refusal>) -> (Vec<Constraint>, Vec<Constraint>) {
    match r {
        Err(Refusal::ConflictsWith { new, with }) => (
            new.into_iter().map(|(_, c)| c).collect(),
            with.into_iter().map(|(_, c)| c).collect(),
        ),
        other => panic!("not a conflict with names: {other:?}"),
    }
}

#[test]
fn a_third_length_names_the_two_lengths() {
    // Case c of the plan: the triangle of 10 and 10 mm and a third side
    // of 30 mm. The set is the two lengths, and nothing more.
    let (before, l) = triangle_of_tens();
    let mut s = before.clone();
    s.add_constraint(Constraint::Length { line: l[2], mm: 30.0 }).unwrap();
    let (new, with) = conflicts_with(s.solve_change(&before));
    assert_eq!(new, vec![Constraint::Length { line: l[2], mm: 30.0 }]);
    assert_eq!(
        with,
        vec![
            Constraint::Length { line: l[0], mm: 10.0 },
            Constraint::Length { line: l[1], mm: 10.0 }
        ]
    );
    assert_eq!(s, before);
}

#[test]
fn a_second_width_names_the_first_width() {
    let (mut before, l, _) = rectangle();
    assert!(before.solve().ok());
    let mut s = before.clone();
    s.add_constraint(Constraint::Length { line: l[2], mm: 50.0 }).unwrap();
    let (_, with) = conflicts_with(s.solve_change(&before));
    assert!(with.contains(&Constraint::Length { line: l[0], mm: 60.0 }), "{with:?}");
    // Not the height, not the fixed corner.
    assert!(!with.contains(&Constraint::Length { line: l[1], mm: 40.0 }), "{with:?}");
    assert!(!with.iter().any(|c| matches!(c, Constraint::Fix { .. })), "{with:?}");
    // A new value of a dimension names the others in the same way.
    let mut s = before.clone();
    s.add_constraint(Constraint::Length { line: l[2], mm: 60.0 }).unwrap();
    s.solve();
    let before = s.clone();
    let width = before
        .constraints
        .iter()
        .find(|c| c.constraint == Constraint::Length { line: l[0], mm: 60.0 })
        .unwrap()
        .id;
    s.set_value(width, 70.0).unwrap();
    let (new, with) = conflicts_with(s.solve_change(&before));
    assert_eq!(new, vec![Constraint::Length { line: l[0], mm: 70.0 }]);
    assert!(with.contains(&Constraint::Length { line: l[2], mm: 60.0 }), "{with:?}");
}

#[test]
fn a_repeated_constraint_names_what_it_repeats() {
    let (mut s, l, _) = rectangle();
    let par = s.add_constraint(Constraint::Parallel { a: l[1], b: l[3] }).unwrap();
    assert!(s.solve().ok());
    let a = s.analyze();
    assert!(a.redundant.contains(&par), "{a:?}");
    let v: Vec<Constraint> = s.repeats(par).iter().map(|id| *s.constraint(*id).unwrap()).collect();
    assert_eq!(
        v,
        vec![Constraint::Vertical { line: l[1] }, Constraint::Vertical { line: l[3] }]
    );
    // Each of the three is a combination of the other two.
    let v1 = s
        .constraints
        .iter()
        .find(|c| c.constraint == Constraint::Vertical { line: l[1] })
        .unwrap()
        .id;
    let v: Vec<Constraint> = s.repeats(v1).iter().map(|id| *s.constraint(*id).unwrap()).collect();
    assert_eq!(
        v,
        vec![
            Constraint::Vertical { line: l[3] },
            Constraint::Parallel { a: l[1], b: l[3] }
        ]
    );
    // A second vertical on a side names the vertical that it repeats.
    let again = s.add_constraint(Constraint::Vertical { line: l[3] }).unwrap();
    let v: Vec<Constraint> = s.repeats(again).iter().map(|id| *s.constraint(*id).unwrap()).collect();
    assert_eq!(v, vec![Constraint::Vertical { line: l[3] }]);
    // A constraint that adds a row of its own repeats nothing.
    let width = s
        .constraints
        .iter()
        .find(|c| matches!(c.constraint, Constraint::Length { .. }))
        .unwrap()
        .id;
    assert!(s.repeats(width).is_empty());
}

#[test]
fn the_conflict_set_of_a_chain_names_each_length() {
    // A chain of 32 lines (32 lengths, 16 horizontals, a fix: 49
    // constraints) and a distance from its start to its end that is too
    // long: the set is the 32 lengths, and each must be shown (a worst
    // case: about 130 ms in a release build).
    let (before, last) = chain(32);
    let first = before.points[0].id;
    let mut s = before.clone();
    s.add_constraint(Constraint::Distance {
        a: first,
        b: last,
        mm: 400.0,
    })
    .unwrap();
    let (_, with) = conflicts_with(s.solve_change(&before));
    assert!(with.iter().all(|c| matches!(c, Constraint::Length { .. })), "{with:?}");
    assert_eq!(with.len(), 32);
}

/// A strip of `n` cells of 10 × 10 mm: horizontal and vertical sides, a
/// width for each cell, the height and a fixed corner. Returns the sketch
/// and the top lines.
fn strip(n: usize) -> (Sketch, Vec<CurveId>) {
    let mut s = Sketch::new();
    let low: Vec<PointId> = (0..=n).map(|i| s.add_point(p(10.0 * i as f64, 0.0))).collect();
    let high: Vec<PointId> = (0..=n).map(|i| s.add_point(p(10.0 * i as f64, 10.0))).collect();
    let mut tops = Vec::new();
    for i in 0..=n {
        let v = s.add_line_between(low[i], high[i]).unwrap();
        s.add_constraint(Constraint::Vertical { line: v }).unwrap();
    }
    for i in 0..n {
        let b = s.add_line_between(low[i], low[i + 1]).unwrap();
        let t = s.add_line_between(high[i], high[i + 1]).unwrap();
        s.add_constraint(Constraint::Horizontal { line: b }).unwrap();
        s.add_constraint(Constraint::Horizontal { line: t }).unwrap();
        s.add_constraint(Constraint::Length { line: b, mm: 10.0 }).unwrap();
        tops.push(t);
    }
    s.add_constraint(Constraint::VerticalDistance {
        a: low[0],
        b: high[0],
        mm: 10.0,
    })
    .unwrap();
    s.add_constraint(Constraint::Fix {
        point: low[0],
        at: Point::ZERO,
    })
    .unwrap();
    assert!(s.solve().ok());
    (s, tops)
}

/// The audit of 2026-12-15: the conflict search runs its solves at one
/// time on threads, and the set does not depend on how many.
#[test]
fn the_conflict_set_is_the_same_with_each_number_of_threads() {
    let (before, last) = chain(12);
    let first = before.points[0].id;
    let mut s = before.clone();
    let id = s
        .add_constraint(Constraint::Distance {
            a: first,
            b: last,
            mm: 160.0,
        })
        .unwrap();
    let _ = s.solve();
    let one = s.conflict_set_in(&[id], 1);
    assert_eq!(one.len(), 12, "{one:?}");
    for lanes in [2, 3, 8] {
        assert_eq!(s.conflict_set_in(&[id], lanes), one, "{lanes} lanes");
    }
}

#[test]
fn the_conflict_set_of_64_constraints_is_fast() {
    // 12 cells: 13 verticals, 24 horizontals, 12 widths, the height and
    // the fix (51 constraints, one group), and a top line of 12 mm in the
    // middle cell: the set is its width, its two sides and its bottom.
    let (before, tops) = strip(12);
    let n = before.constraints.len();
    assert!(n <= crate::CONFLICT_SET_MAX, "{n}");
    let mut s = before.clone();
    s.add_constraint(Constraint::Length {
        line: tops[6],
        mm: 12.0,
    })
    .unwrap();
    let t = std::time::Instant::now();
    let (_, with) = conflicts_with(s.solve_change(&before));
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("the conflict set of {n} constraints: {ms:.1} ms: {with:?}");
    assert_eq!(with.len(), 4, "{with:?}");
    assert_eq!(
        with.iter()
            .filter(|c| matches!(c, Constraint::Horizontal { .. }))
            .count(),
        1
    );
    assert_eq!(
        with.iter().filter(|c| matches!(c, Constraint::Vertical { .. })).count(),
        2
    );
    assert_eq!(
        with.iter().filter(|c| matches!(c, Constraint::Length { .. })).count(),
        1
    );
    // The exit test of the milestone: under 50 ms (release build).
    let limit = if cfg!(debug_assertions) { 5000.0 } else { 50.0 };
    assert!(ms < limit, "{ms:.1} ms");
}

// ---------------------------------------------------------------------
// Milestone 4 of the robustness plan: value edits keep the shape, and
// equations keep their side (ADR 0227).
// ---------------------------------------------------------------------

/// Case e of the plan: a rectangle of 40 × 20 mm, fixed at its first
/// corner, with a fillet of 5 mm at its top right corner. Returns the
/// sketch, the height dimension and the four lines.
fn filleted_corner() -> (Sketch, ConstraintId, [CurveId; 4]) {
    let mut s = Sketch::new();
    let c = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 20.0), p(0.0, 20.0)].map(|q| s.add_point(q));
    let l = [0, 1, 2, 3].map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap());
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
    assert!(s.solve().ok());
    s.fillet(c[2], 5.0).unwrap();
    assert!(s.solve().ok());
    (s, h, l)
}

#[test]
fn a_height_that_folds_the_fillet_is_refused() {
    let (before, h, l) = filleted_corner();
    for v in [4.0, 2.0] {
        let mut s = before.clone();
        s.set_value(h, v).unwrap();
        match s.solve_change(&before) {
            Err(Refusal::Fold(list)) => {
                let names: Vec<Constraint> = list.iter().map(|(_, c)| *c).collect();
                assert!(
                    names.iter().any(|c| matches!(c, Constraint::Tangent { .. })),
                    "{names:?}"
                );
                assert!(
                    names
                        .iter()
                        .any(|c| matches!(c, Constraint::Radius { mm, .. } if (*mm - 5.0).abs() < 1e-9)),
                    "{names:?}"
                );
            }
            other => panic!("{v} mm: {other:?}"),
        }
        assert_eq!(s, before, "{v} mm");
    }
    for v in [6.0, 20.0, 45.0] {
        let mut s = before.clone();
        s.set_value(h, v).unwrap();
        assert!(s.solve_change(&before).is_ok(), "{v} mm");
        // The right side goes up from its corner at (40, 0).
        let Some(Shape::Line { a, b }) = s.shape(l[1]) else {
            panic!("a line")
        };
        assert!((a.y.max(b.y) - (v - 5.0)).abs() < 1e-6, "{v} mm: {a:?} {b:?}");
    }
}

#[test]
fn a_circle_that_touches_a_line_stays_on_its_side() {
    // A fixed line, a circle of 5 mm on it, and a distance from its center
    // to a fixed point 10 mm under the line. A distance of 12 mm puts the
    // circle under the line only: refused, and the circle stays above.
    let mut s = Sketch::new();
    let a = s.add_point(p(-30.0, 0.0));
    let b = s.add_point(p(30.0, 0.0));
    let l = s.add_line_between(a, b).unwrap();
    let below = s.add_point(p(0.0, -10.0));
    for q in [a, b, below] {
        let at = s.point(q).unwrap();
        s.add_constraint(Constraint::Fix { point: q, at }).unwrap();
    }
    let center = s.add_point(p(8.0, 6.0));
    let c = s.add_circle_on(center, 5.0).unwrap();
    s.add_constraint(Constraint::Radius { curve: c, mm: 5.0 }).unwrap();
    s.add_constraint(Constraint::Tangent {
        a: l,
        b: c,
        inside: false,
    })
    .unwrap();
    let d = s
        .add_constraint(Constraint::Distance {
            a: center,
            b: below,
            mm: 17.0,
        })
        .unwrap();
    assert!(s.solve().ok());
    assert!((s.point(center).unwrap().y - 5.0).abs() < 1e-9);
    let before = s.clone();
    s.set_value(d, 12.0).unwrap();
    assert!(s.solve_change(&before).is_err());
    assert_eq!(s, before);
    // 20 mm is above: accepted.
    s.set_value(d, 20.0).unwrap();
    assert!(s.solve_change(&before).is_ok());
    let at = s.point(center).unwrap();
    assert!(
        (at.y - 5.0).abs() < 1e-9 && (at.x.hypot(15.0) - 20.0).abs() < 1e-6,
        "{at:?}"
    );
}

#[test]
fn an_arc_length_near_a_whole_turn_changes_with_no_jump() {
    let mut s = Sketch::new();
    let arc = s.add_arc(Point::ZERO, p(10.0, 0.0), p(0.0, 10.0)).unwrap();
    let Geometry::Arc { center, start, .. } = s.curve(arc).unwrap().geometry else {
        unreachable!()
    };
    s.add_constraint(Constraint::Fix {
        point: center,
        at: Point::ZERO,
    })
    .unwrap();
    s.add_constraint(Constraint::Radius { curve: arc, mm: 10.0 }).unwrap();
    s.add_constraint(Constraint::Fix {
        point: start,
        at: p(10.0, 0.0),
    })
    .unwrap();
    let len = s
        .add_constraint(Constraint::ArcLength {
            curve: arc,
            mm: 10.0 * std::f64::consts::FRAC_PI_2,
        })
        .unwrap();
    assert!(s.solve().ok());
    let sweep = |s: &Sketch| match s.curve(arc).unwrap().geometry {
        Geometry::Arc { center, start, end, .. } => {
            let (c, u, v) = (s.point(center).unwrap(), s.point(start).unwrap(), s.point(end).unwrap());
            let t = emb_geom::math::atan2((u - c).cross(v - c), (u - c).dot(v - c));
            if t <= 0.0 { t + std::f64::consts::TAU } else { t }
        }
        _ => unreachable!(),
    };
    for mm in [40.0, 60.0, 62.0, 62.5, 62.8, 30.0, 5.0, 1.0, 0.5] {
        let before = s.clone();
        s.set_value(len, mm).unwrap();
        assert!(s.solve_change(&before).is_ok(), "{mm} mm");
        assert!((sweep(&s) * 10.0 - mm).abs() < 1e-6, "{mm} mm: sweep {}", sweep(&s));
    }
}

#[test]
fn a_tangent_off_its_arc_is_found() {
    // A quarter arc from 0° to 90° and a line under its circle: the touch
    // point is at 270°, not on the arc (ADR 0227).
    let mut s = Sketch::new();
    let arc = s.add_arc(Point::ZERO, p(10.0, 0.0), p(0.0, 10.0)).unwrap();
    let a = s.add_point(p(-20.0, -10.0));
    let b = s.add_point(p(20.0, -10.0));
    let under = s.add_line_between(a, b).unwrap();
    let t = s
        .add_constraint(Constraint::Tangent {
            a: under,
            b: arc,
            inside: false,
        })
        .unwrap();
    assert_eq!(s.off_arc_tangents(), vec![t]);
    // A line that touches the circle at 45° touches the arc.
    let mut s = Sketch::new();
    let arc = s.add_arc(Point::ZERO, p(10.0, 0.0), p(0.0, 10.0)).unwrap();
    let k = 10.0 / 2.0_f64.sqrt();
    let a = s.add_point(p(k + 10.0, k - 10.0));
    let b = s.add_point(p(k - 10.0, k + 10.0));
    let line = s.add_line_between(a, b).unwrap();
    s.add_constraint(Constraint::Tangent {
        a: line,
        b: arc,
        inside: false,
    })
    .unwrap();
    assert!(s.off_arc_tangents().is_empty());
}

// ---------------------------------------------------------------------
// Milestone 5 of the robustness plan: the analysis at turning points
// (ADR 0228).
// ---------------------------------------------------------------------

#[test]
fn a_line_at_a_turning_point_is_not_shown_fixed() {
    // Case g of the plan: a line turns round its fixed end a; a point on
    // it is 10 mm from a fixed point q, at the foot of the perpendicular.
    // The line can turn (one way): its free end is not fixed.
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
    let foot = s.add_point(p(0.0, 0.0));
    s.add_constraint(Constraint::OnCurve { point: foot, curve: l }).unwrap();
    s.add_constraint(Constraint::Distance {
        a: q,
        b: foot,
        mm: 10.0,
    })
    .unwrap();
    assert!(s.solve().ok());
    let an = s.analyze();
    assert!(!an.fixed_points.contains(&b), "{an:?}");
    assert!(!an.fixed_curves.contains(&l), "{an:?}");
    assert!(an.fixed_points.contains(&a) && an.fixed_points.contains(&q), "{an:?}");
    assert_eq!(an.free, 1, "{an:?}");
    // And the end can move: a drag turns the line down.
    let r = s.drag(b, p(19.0, -5.0));
    assert!(r.ok(), "{r:?}");
    assert!(s.point(b).unwrap().y < -1e-3, "{:?}", s.point(b));
}

#[test]
fn a_half_circle_takes_a_new_radius() {
    // Case a of the plan: a half circle with its ends fixed. Its radius
    // is not repeated, and it goes from 10 to 15 mm: the center goes
    // 11.18 mm off the chord, away from the arc.
    let mut s = Sketch::new();
    let c0 = s.add_point(p(0.0, 0.0));
    let st = s.add_point(p(10.0, 0.0));
    let en = s.add_point(p(-10.0, 0.0));
    let a = s.add_arc_between(c0, st, en, 10.0).unwrap();
    for (q, at) in [(st, p(10.0, 0.0)), (en, p(-10.0, 0.0))] {
        s.add_constraint(Constraint::Fix { point: q, at }).unwrap();
    }
    let rd = s.add_constraint(Constraint::Radius { curve: a, mm: 10.0 }).unwrap();
    assert!(s.solve().ok());
    let an = s.analyze();
    assert!(!an.redundant.contains(&rd), "{an:?}");
    assert_eq!(an.free, 0, "{an:?}");
    let before = s.clone();
    s.set_value(rd, 15.0).unwrap();
    let r = s.solve_change(&before);
    assert!(r.is_ok(), "{r:?}");
    assert!((s.radius(a).unwrap() - 15.0).abs() < 1e-9);
    let c = s.point(c0).unwrap();
    assert!((c.y + 125f64.sqrt()).abs() < 1e-6 && c.x.abs() < 1e-6, "{c:?}");
}

// ---------------------------------------------------------------------
// Milestone 6 of the robustness plan: drags that do not jump (ADR 0229).
// ---------------------------------------------------------------------

/// Case f of the plan: an arm of two lines of 30 mm from a fixed point,
/// its elbow below the line to its hand.
fn arm() -> (Sketch, PointId, PointId) {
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
    assert!(s.solve().ok());
    (s, b, c)
}

#[test]
fn a_hand_dragged_out_of_reach_stops_at_the_edge() {
    let (mut s, elbow, hand) = arm();
    let r = s.drag(hand, p(200.0, 0.0));
    assert!(r.ok() && r.stopped, "{r:?}");
    let at = s.point(hand).unwrap();
    assert!((at.length() - 60.0).abs() < 1e-3, "{at:?}");
    assert!(at.y.abs() < 0.5, "toward the pointer: {at:?}");
    assert!(s.untrue().is_empty(), "the lengths stay exact");
    // The elbow stays on its side.
    let r = s.drag(hand, p(42.0, 0.0));
    assert!(r.ok() && !r.stopped, "{r:?}");
    assert!(s.point(elbow).unwrap().y < 0.0, "{:?}", s.point(elbow));
}

#[test]
fn a_filleted_rectangle_dragged_by_a_corner_keeps_its_fillets() {
    // A rectangle of 40 × 20 mm with its sides horizontal and vertical,
    // its first corner fixed, and a fillet of 4 mm at each of the other
    // three corners. The far corner is dragged over the fixed corner.
    let mut s = Sketch::new();
    let c = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 20.0), p(0.0, 20.0)].map(|q| s.add_point(q));
    let l = [0, 1, 2, 3].map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap());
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
    assert!(s.solve().ok());
    for k in [1, 2, 3] {
        s.fillet(c[k], 4.0).unwrap();
        assert!(s.solve().ok());
    }
    let arcs: Vec<CurveId> = s
        .curves
        .iter()
        .filter(|k| matches!(k.geometry, Geometry::Arc { .. }))
        .map(|k| k.id)
        .collect();
    assert_eq!(arcs.len(), 3);
    let kept = crate::orient::Kept::of(&s);
    // The top right corner of the rectangle is now the center of its
    // fillet plus the radius: drag the end of the top line.
    let Geometry::Line { a: top_end, .. } = s.curve(l[2]).unwrap().geometry else {
        unreachable!()
    };
    let r = s.drag(top_end, p(-30.0, -15.0));
    assert!(r.ok(), "{r:?}");
    assert!(kept.flipped(&s).is_empty(), "a fillet turned over");
    assert!(s.untrue().is_empty());
}

#[test]
fn a_circle_dragged_across_its_line_stays_on_its_side() {
    // A fixed line and a circle of 5 mm on it: a drag of the center far
    // under the line moves it along the line, toward the pointer.
    let mut s = Sketch::new();
    let a = s.add_point(p(-30.0, 0.0));
    let b = s.add_point(p(30.0, 0.0));
    let l = s.add_line_between(a, b).unwrap();
    for q in [a, b] {
        let at = s.point(q).unwrap();
        s.add_constraint(Constraint::Fix { point: q, at }).unwrap();
    }
    let center = s.add_point(p(0.0, 6.0));
    let c = s.add_circle_on(center, 5.0).unwrap();
    s.add_constraint(Constraint::Radius { curve: c, mm: 5.0 }).unwrap();
    s.add_constraint(Constraint::Tangent {
        a: l,
        b: c,
        inside: false,
    })
    .unwrap();
    assert!(s.solve().ok());
    let r = s.drag(center, p(4.0, -20.0));
    assert!(r.ok(), "{r:?}");
    let at = s.point(center).unwrap();
    assert!((at.y - 5.0).abs() < 1e-9, "{at:?}");
    assert!((at.x - 4.0).abs() < 0.01, "{at:?}");
    assert!(s.untrue().is_empty());
}

#[test]
fn a_rigid_point_does_not_jump_to_another_solution() {
    // A point 10.05 mm from two fixed points 20 mm apart: two solutions,
    // (10, 1.0) and (10, -1.0). The point cannot move. A drag toward the
    // other solution must not jump there.
    let mut s = Sketch::new();
    let a = s.add_point(p(0.0, 0.0));
    let b = s.add_point(p(20.0, 0.0));
    for (q, at) in [(a, p(0.0, 0.0)), (b, p(20.0, 0.0))] {
        s.add_constraint(Constraint::Fix { point: q, at }).unwrap();
    }
    let y = (10.05f64 * 10.05 - 100.0).sqrt();
    let c = s.add_point(p(10.0, y));
    s.add_constraint(Constraint::Distance { a, b: c, mm: 10.05 }).unwrap();
    s.add_constraint(Constraint::Distance { a: b, b: c, mm: 10.05 })
        .unwrap();
    assert!(s.solve().ok());
    assert!(s.analyze().fixed_points.contains(&c));
    let r = s.drag(c, p(10.0, -3.0));
    let at = s.point(c).unwrap();
    assert!(at.y > 0.9, "the point jumped to {at:?} ({r:?})");
}

/// A quarter arc of 10 mm round a fixed center from a fixed start, with an
/// arc length dimension.
fn arc_with_length() -> (Sketch, ConstraintId, CurveId) {
    let mut s = Sketch::new();
    let arc = s.add_arc(Point::ZERO, p(10.0, 0.0), p(0.0, 10.0)).unwrap();
    let Geometry::Arc { center, start, .. } = s.curve(arc).unwrap().geometry else {
        unreachable!()
    };
    s.add_constraint(Constraint::Fix {
        point: center,
        at: Point::ZERO,
    })
    .unwrap();
    s.add_constraint(Constraint::Radius { curve: arc, mm: 10.0 }).unwrap();
    s.add_constraint(Constraint::Fix {
        point: start,
        at: p(10.0, 0.0),
    })
    .unwrap();
    let len = s
        .add_constraint(Constraint::ArcLength {
            curve: arc,
            mm: 10.0 * std::f64::consts::FRAC_PI_2,
        })
        .unwrap();
    assert!(s.solve().ok());
    (s, len, arc)
}

#[test]
fn a_parameter_that_needs_steps_keeps_its_text() {
    // Near a whole turn the values go in steps (ADR 0227); the new text of
    // the parameter and the expressions must stay with the new values.
    let (mut s, len, arc) = arc_with_length();
    s.set_parameter("al", "15.7").unwrap();
    s.set_dimension_expr(len, "al").unwrap();
    assert!(s.solve().ok());
    let length = |s: &Sketch| match s.shape(arc) {
        Some(Shape::Arc { sweep, r, .. }) => sweep.abs() * r,
        other => panic!("{other:?}"),
    };
    for v in ["40", "60", "62", "62.5", "62.8", "30", "50", "3", "61"] {
        let before = s.clone();
        s.set_parameter("al", v).unwrap();
        assert!(s.solve_change(&before).is_ok(), "{v}");
        assert_eq!(s.parameter("al").map(|p| p.expr.as_str()), Some(v));
        assert_eq!(s.dimension_expr(len), Some("al"), "{v}");
        let mm: f64 = v.parse().unwrap();
        assert!((length(&s) - mm).abs() < 1e-6, "{v}: {}", length(&s));
    }
    // A typed number takes the place of the expression.
    let before = s.clone();
    s.set_value(len, 30.0).unwrap();
    s.clear_dimension_expr(len);
    assert!(s.solve_change(&before).is_ok());
    assert_eq!(s.dimension_expr(len), None);
    assert!((length(&s) - 30.0).abs() < 1e-6);
}

/// Adds a triangle of distances 10, 10 and 30 mm at `at`: a conflict, as
/// in a sketch of an older file. Returns its three distances.
fn old_conflict(s: &mut Sketch, at: Point) -> [ConstraintId; 3] {
    let q = [p(0.0, 0.0), p(10.0, 0.0), p(5.0, 8.0)].map(|v| s.add_point(at + v));
    let mut d = |a: usize, b: usize, mm: f64| s.add_constraint(Constraint::Distance { a: q[a], b: q[b], mm }).unwrap();
    let ids = [d(0, 1, 10.0), d(1, 2, 10.0), d(0, 2, 30.0)];
    s.solve();
    assert!(!s.untrue().is_empty());
    ids
}

#[test]
fn an_old_conflict_does_not_stop_a_drag_elsewhere() {
    let mut s = Sketch::new();
    old_conflict(&mut s, p(100.0, 100.0));
    let a = s.add_point(p(0.0, 0.0));
    let b = s.add_point(p(60.0, 3.0));
    s.add_line_between(a, b).unwrap();
    let r = s.drag(b, p(70.0, 10.0));
    assert!(!r.stopped, "{r:?}");
    assert!(s.point(b).unwrap().distance(p(70.0, 10.0)) < 1e-6);
    // Scale (a drag of all the points of the parts) works too.
    let line: Vec<CurveId> = s.curves.iter().map(|c| c.id).collect();
    let last = *line.last().unwrap();
    s.transform_parts(&[last], &[], &|q| q * 2.0, 2.0, false, false)
        .unwrap();
    assert!(s.point(b).unwrap().distance(p(140.0, 20.0)) < 1e-6);
    // A drag shorter than the shortest step: the report says that the
    // sketch does not solve (the old conflict stays).
    let at = s.point(b).unwrap();
    let r = s.drag(b, at + p(5e-7, 0.0));
    assert!(!r.converged, "{r:?}");
}

#[test]
fn an_old_conflict_does_not_stop_the_fold_check() {
    let (mut before, h, _) = filleted_corner();
    old_conflict(&mut before, p(100.0, 100.0));
    let mut s = before.clone();
    s.set_value(h, 4.0).unwrap();
    assert!(matches!(s.solve_change(&before), Err(Refusal::Fold(_))));
    assert_eq!(s, before);
    // A height that keeps the fillet is accepted.
    s.set_value(h, 30.0).unwrap();
    assert!(s.solve_change(&before).is_ok());
}

#[test]
fn an_old_conflict_is_not_named_in_a_new_one() {
    let mut s = Sketch::new();
    let old = old_conflict(&mut s, p(100.0, 100.0));
    let q = [p(0.0, 0.0), p(10.0, 0.0), p(5.0, 8.0)].map(|v| s.add_point(v));
    let ab = s
        .add_constraint(Constraint::Distance {
            a: q[0],
            b: q[1],
            mm: 10.0,
        })
        .unwrap();
    let bc = s
        .add_constraint(Constraint::Distance {
            a: q[1],
            b: q[2],
            mm: 10.0,
        })
        .unwrap();
    s.solve();
    let before = s.clone();
    let ac = s
        .add_constraint(Constraint::Distance {
            a: q[0],
            b: q[2],
            mm: 30.0,
        })
        .unwrap();
    match s.solve_change(&before) {
        Err(Refusal::ConflictsWith { new, with }) => {
            assert_eq!(new.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![ac]);
            assert_eq!(with.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![ab, bc]);
        }
        other => panic!("{other:?}"),
    }
    assert!(old.iter().all(|id| before.constraint(*id).is_some()));
}

#[test]
fn a_solve_makes_no_curve_a_point_in_many_groups() {
    // Ten lines, each with its ends on one place: each group would make
    // its line a point, so each gets back its values.
    let mut s = Sketch::new();
    for k in 0..10 {
        let y = 20.0 * k as f64;
        let a = s.add_point(p(0.0, y));
        let b = s.add_point(p(10.0, y));
        s.add_line_between(a, b).unwrap();
        s.add_constraint(Constraint::Coincident { a, b }).unwrap();
    }
    let r = s.solve();
    assert!(r.collapse.is_some());
    for c in &s.curves {
        let Some(Shape::Line { a, b }) = s.shape(c.id) else {
            panic!("a line")
        };
        assert!((a.distance(b) - 10.0).abs() < 1e-9);
    }
}

#[test]
fn a_drag_of_a_circle_edge_stops_at_its_radius() {
    let mut s = Sketch::new();
    let center = s.add_point(Point::ZERO);
    let free = s.add_circle_on(center, 5.0).unwrap();
    let other = s.add_point(p(50.0, 0.0));
    let held = s.add_circle_on(other, 5.0).unwrap();
    s.add_constraint(Constraint::Radius { curve: held, mm: 5.0 }).unwrap();
    let radius = |s: &Sketch, c: CurveId| match s.curve(c).unwrap().geometry {
        Geometry::Circle { radius, .. } => radius,
        _ => unreachable!(),
    };
    let r = s.drag_radius(free, 8.0);
    assert!(!r.stopped && (radius(&s, free) - 8.0).abs() < 1e-9, "{r:?}");
    let r = s.drag_radius(held, 8.0);
    assert!(r.stopped && (radius(&s, held) - 5.0).abs() < 1e-9, "{r:?}");
}

#[test]
fn an_arc_center_dragged_far_goes_with_the_pointer() {
    // The ends of an arc are fixed; its center goes from under the chord
    // to over it. The sweep goes from 23° through 180° to 337° in steps:
    // no step goes through the start of the arc (ADR 0229).
    let mut s = Sketch::new();
    let arc = s.add_arc(p(0.0, -50.0), p(10.0, 0.0), p(-10.0, 0.0)).unwrap();
    let Geometry::Arc { center, start, end, .. } = s.curve(arc).unwrap().geometry else {
        unreachable!()
    };
    for (q, at) in [(start, p(10.0, 0.0)), (end, p(-10.0, 0.0))] {
        s.add_constraint(Constraint::Fix { point: q, at }).unwrap();
    }
    let r = s.drag(center, p(0.0, 50.0));
    assert!(!r.stopped, "{r:?}");
    assert!(s.point(center).unwrap().distance(p(0.0, 50.0)) < 1e-6);
}

/// A line from (-30, 0) to (30, 0) (or from a fixed point at (0, 0)) and
/// a circle of 5 mm on it at x = `cx`.
fn line_and_circle(fixed: bool, cx: f64) -> (Sketch, PointId, PointId, PointId, CurveId) {
    let mut s = Sketch::new();
    let a = s.add_point(p(if fixed { 0.0 } else { -30.0 }, 0.0));
    let b = s.add_point(p(30.0, 0.0));
    let l = s.add_line_between(a, b).unwrap();
    if fixed {
        s.add_constraint(Constraint::Fix {
            point: a,
            at: Point::ZERO,
        })
        .unwrap();
    }
    let center = s.add_point(p(cx, 5.0));
    let c = s.add_circle_on(center, 5.0).unwrap();
    s.add_constraint(Constraint::Radius { curve: c, mm: 5.0 }).unwrap();
    s.add_constraint(Constraint::Tangent {
        a: l,
        b: c,
        inside: false,
    })
    .unwrap();
    assert!(s.solve().ok());
    (s, a, b, center, l)
}

#[test]
fn a_line_turned_round_keeps_the_side_of_its_circle() {
    // The line turned by a half turn: the circle stays where it is (it
    // still touches the line), it does not jump to the other side.
    let (before, a, b, center, l) = line_and_circle(false, 0.0);
    let mut s = before.clone();
    s.transform_parts(&[l], &[], &|q| p(-q.x, -q.y), 1.0, false, false)
        .unwrap();
    assert!(s.solve_change(&before).is_ok());
    assert!(s.point(a).unwrap().distance(p(30.0, 0.0)) < 1e-6);
    assert!(s.point(b).unwrap().distance(p(-30.0, 0.0)) < 1e-6);
    assert!(
        s.point(center).unwrap().distance(p(0.0, 5.0)) < 1e-6,
        "{:?}",
        s.point(center)
    );
    // The end of a line dragged past its fixed start: the same.
    let (mut s, _, b, center, _) = line_and_circle(true, 10.0);
    let r = s.drag(b, p(-30.0, 0.0));
    assert!(!r.stopped, "{r:?}");
    assert!(s.point(b).unwrap().distance(p(-30.0, 0.0)) < 1e-6);
    assert!(
        s.point(center).unwrap().distance(p(10.0, 5.0)) < 1e-6,
        "{:?}",
        s.point(center)
    );
}

#[test]
fn a_line_end_goes_past_the_other_end() {
    // A point 5 mm along a line from its fixed start: a drag of the other
    // end past the start turns the line round, and the point stays.
    let mut s = Sketch::new();
    let a = s.add_point(Point::ZERO);
    let b = s.add_point(p(20.0, 0.0));
    let l = s.add_line_between(a, b).unwrap();
    s.add_constraint(Constraint::Fix {
        point: a,
        at: Point::ZERO,
    })
    .unwrap();
    let q = s.add_point(p(5.0, 0.0));
    s.add_constraint(Constraint::OnCurve { point: q, curve: l }).unwrap();
    s.add_constraint(Constraint::Distance { a, b: q, mm: 5.0 }).unwrap();
    assert!(s.solve().ok());
    let r = s.drag(b, p(-20.0, 0.0));
    assert!(!r.stopped, "{r:?}");
    assert!(s.point(b).unwrap().distance(p(-20.0, 0.0)) < 1e-6);
    assert!(s.point(q).unwrap().distance(p(5.0, 0.0)) < 1e-6);
}

#[test]
fn an_old_collapse_does_not_refuse_a_change_elsewhere() {
    // A line whose two ends must be at one place (a sketch of an older
    // file): its solve collapses, so it keeps its values. A change of
    // another part is not refused for it.
    let mut s = Sketch::new();
    let a = s.add_point(Point::ZERO);
    let b = s.add_point(p(10.0, 0.0));
    s.add_line_between(a, b).unwrap();
    s.add_constraint(Constraint::Coincident { a, b }).unwrap();
    let c = s.add_point(p(0.0, 20.0));
    let d = s.add_point(p(30.0, 25.0));
    let other = s.add_line_between(c, d).unwrap();
    assert!(s.clone().solve().collapse.is_some());
    let before = s.clone();
    s.add_constraint(Constraint::Horizontal { line: other }).unwrap();
    assert!(s.solve_change(&before).is_ok());
    assert!((s.point(c).unwrap().y - s.point(d).unwrap().y).abs() < 1e-9);
    assert!((s.point(a).unwrap().distance(s.point(b).unwrap()) - 10.0).abs() < 1e-9);
}

// Drags of shapes that the constraints leave free (ADR 0230).

/// A drag in `frames` moves of the pointer, as the program sends them.
fn drag_in_frames(s: &mut Sketch, pts: &[PointId], delta: Point, frames: usize) {
    let start: Vec<(PointId, Point)> = pts.iter().map(|q| (*q, s.point(*q).unwrap())).collect();
    for f in 1..=frames {
        let t = f as f64 / frames as f64;
        let moves: Vec<(PointId, Point)> = start.iter().map(|(q, at)| (*q, *at + delta * t)).collect();
        s.drag_points(&moves);
    }
}

fn line_dir(s: &Sketch, l: CurveId) -> Point {
    let Some(Geometry::Line { a, b }) = s.curve(l).map(|c| c.geometry) else {
        panic!("not a line")
    };
    s.point(b).unwrap() - s.point(a).unwrap()
}

/// The angle between two directions, degrees.
fn turn_deg(a: Point, b: Point) -> f64 {
    emb_geom::math::atan2(a.cross(b), a.dot(b)).to_degrees().abs()
}

/// A rectangle at an angle with no size: perpendicular and parallel
/// sides, as the Three-Point Rectangle tool makes it.
fn loose_rectangle() -> (Sketch, [PointId; 4], [CurveId; 4]) {
    let mut s = Sketch::new();
    let c = [p(0.0, 0.0), p(40.0, 20.0), p(28.0, 44.0), p(-12.0, 24.0)].map(|q| s.add_point(q));
    let l = [0, 1, 2, 3].map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap());
    s.add_constraint(Constraint::Perpendicular { a: l[0], b: l[1] })
        .unwrap();
    s.add_constraint(Constraint::Parallel { a: l[0], b: l[2] }).unwrap();
    s.add_constraint(Constraint::Parallel { a: l[1], b: l[3] }).unwrap();
    (s, c, l)
}

#[test]
fn a_corner_of_a_loose_rectangle_drags_its_two_sides() {
    // Before ADR 0230 the drag moved all the points a little: the
    // rectangle turned and became thin (sides of 2.8 mm).
    let (s0, c, l) = loose_rectangle();
    for (k, delta) in [
        (1, p(-30.0, 20.0)),
        (2, p(-8.0, -6.0)),
        (0, p(-8.0, 10.0)),
        (3, p(10.0, 25.0)),
    ] {
        let mut s = s0.clone();
        drag_in_frames(&mut s, &[c[k]], delta, 20);
        let opposite = c[(k + 2) % 4];
        assert!(
            near(s.point(opposite).unwrap(), s0.point(opposite).unwrap()),
            "{k}: {s:?}"
        );
        assert!(turn_deg(line_dir(&s0, l[0]), line_dir(&s, l[0])) < 1e-6, "{k}");
        assert!(near(s.point(c[k]).unwrap(), s0.point(c[k]).unwrap() + delta));
        assert!(s.untrue().is_empty());
    }
}

/// The audit of 2026-12-15: a side of the rectangle has a pattern (copies
/// tied to its points). The other sides at those points are not tied to
/// the copies, so the drag keeps the far sides as with no pattern.
#[test]
fn a_rectangle_with_a_pattern_of_a_side_drags_its_two_sides() {
    let (mut s0, c, l) = loose_rectangle();
    let spec = PatternSpec::Rectangular {
        count: [3, 1],
        spacing_mm: [60.0, 10.0],
        dir_deg: [0.0, 90.0],
        fitted: false,
    };
    s0.add_pattern(&[l[2]], spec, true).unwrap();
    assert!(s0.solve().converged);
    let delta = p(-8.0, -6.0);
    let mut s = s0.clone();
    drag_in_frames(&mut s, &[c[0]], delta, 20);
    assert!(near(s.point(c[2]).unwrap(), s0.point(c[2]).unwrap()), "{s:?}");
    assert!(turn_deg(line_dir(&s0, l[0]), line_dir(&s, l[0])) < 1e-6);
    assert!(near(s.point(c[0]).unwrap(), s0.point(c[0]).unwrap() + delta));
    assert!(s.untrue().is_empty());
}

#[test]
fn a_rectangle_from_its_center_grows_round_its_center() {
    // The Three-Point Center Rectangle: a construction diagonal with the
    // center at its middle, and the other diagonal with no constraint.
    let mut s = Sketch::new();
    let (sn, cs) = (0.5_f64, 0.75_f64.sqrt());
    let c = [p(20.0, 10.0), p(-20.0, 10.0), p(-20.0, -10.0), p(20.0, -10.0)]
        .map(|q| s.add_point(p(q.x * cs - q.y * sn, q.x * sn + q.y * cs)));
    let l = [0, 1, 2, 3].map(|i| s.add_line_between(c[i], c[(i + 1) % 4]).unwrap());
    s.add_constraint(Constraint::Perpendicular { a: l[0], b: l[1] })
        .unwrap();
    s.add_constraint(Constraint::Parallel { a: l[0], b: l[2] }).unwrap();
    s.add_constraint(Constraint::Parallel { a: l[1], b: l[3] }).unwrap();
    let center = s.add_point(p(0.0, 0.0));
    let d = s.add_line_between(c[0], c[2]).unwrap();
    s.set_construction(d, true);
    s.add_constraint(Constraint::Midpoint { point: center, line: d })
        .unwrap();
    let d2 = s.add_line_between(c[1], c[3]).unwrap();
    s.set_construction(d2, true);
    let s0 = s.clone();
    drag_in_frames(&mut s, &[c[0]], p(15.0, 10.0), 20);
    assert!(near(s.point(center).unwrap(), p(0.0, 0.0)));
    assert!(turn_deg(line_dir(&s0, l[0]), line_dir(&s, l[0])) < 1e-6);
    assert!(near(s.point(c[2]).unwrap(), s.point(c[0]).unwrap() * -1.0));
    assert!(s.untrue().is_empty());
}

#[test]
fn a_polygon_turns_and_grows_round_its_center() {
    // Six corners on a construction circle, the sides equal (the Polygon
    // tool). Before ADR 0230 a drag could fold the sides back and forth.
    let mut s = Sketch::new();
    let ids: Vec<PointId> = (0..6)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 6.0 + 0.24;
            s.add_point(p(20.0 * a.cos(), 20.0 * a.sin()))
        })
        .collect();
    let lines: Vec<CurveId> = (0..6)
        .map(|i| s.add_line_between(ids[i], ids[(i + 1) % 6]).unwrap())
        .collect();
    let center = s.add_point(p(0.0, 0.0));
    let ring = s.add_circle_on(center, 20.0).unwrap();
    s.set_construction(ring, true);
    for q in &ids {
        s.add_constraint(Constraint::OnCurve { point: *q, curve: ring })
            .unwrap();
    }
    for w in lines.windows(2) {
        s.add_constraint(Constraint::Equal { a: w[0], b: w[1] }).unwrap();
    }
    let s0 = s.clone();
    for (k, delta) in [(0, p(-30.0, 20.0)), (2, p(15.0, 10.0)), (4, p(10.0, 25.0))] {
        let mut s = s0.clone();
        drag_in_frames(&mut s, &[ids[k]], delta, 20);
        assert!(near(s.point(center).unwrap(), p(0.0, 0.0)), "{k}");
        // The corner got to the pointer (the drag did not stop short).
        assert!(near(s.point(ids[k]).unwrap(), s0.point(ids[k]).unwrap() + delta), "{k}");
        assert!(s.untrue().is_empty(), "{k}");
        let r = s.point(ids[k]).unwrap().length();
        for i in 0..6 {
            // A regular hexagon: each side is the radius.
            let (a, b) = (s.point(ids[i]).unwrap(), s.point(ids[(i + 1) % 6]).unwrap());
            assert!((a.distance(b) - r).abs() < 1e-6, "{k}: side {i}");
            assert!(a.cross(b) > 0.0, "{k}: side {i} turned back");
        }
    }
}

#[test]
fn a_slot_dragged_at_one_end_keeps_its_width() {
    // Two half circles of the same radius and two lines that touch them.
    let mut s = Sketch::new();
    let (a, b) = (s.add_point(p(0.0, 0.0)), s.add_point(p(40.0, 0.0)));
    let q = [p(0.0, 8.0), p(40.0, 8.0), p(40.0, -8.0), p(0.0, -8.0)].map(|v| s.add_point(v));
    let top = s.add_line_between(q[0], q[1]).unwrap();
    let bottom = s.add_line_between(q[2], q[3]).unwrap();
    let end_b = s.add_arc_between(b, q[2], q[1], 8.0).unwrap();
    let end_a = s.add_arc_between(a, q[0], q[3], 8.0).unwrap();
    for (l, arc) in [(top, end_a), (top, end_b), (bottom, end_a), (bottom, end_b)] {
        s.add_constraint(Constraint::Tangent {
            a: l,
            b: arc,
            inside: false,
        })
        .unwrap();
    }
    s.add_constraint(Constraint::Equal { a: end_a, b: end_b }).unwrap();
    drag_in_frames(&mut s, &[b], p(-10.0, 25.0), 20);
    let radius = |c: CurveId| match s.curve(c).unwrap().geometry {
        Geometry::Arc { radius, .. } => radius,
        _ => unreachable!(),
    };
    assert!((radius(end_a) - 8.0).abs() < 1e-6 && (radius(end_b) - 8.0).abs() < 1e-6);
    assert!(near(s.point(a).unwrap(), p(0.0, 0.0)));
    assert!(near(s.point(b).unwrap(), p(30.0, 25.0)));
    assert!(s.untrue().is_empty());
}

#[test]
fn a_free_point_moves_alone() {
    // A triangle with no constraints: only the dragged corner moves, and a
    // line dragged by its middle moves only its two ends.
    let mut s = Sketch::new();
    let c = [p(0.0, 0.0), p(40.0, 5.0), p(15.0, 35.0)].map(|q| s.add_point(q));
    let l = [0, 1, 2].map(|i| s.add_line_between(c[i], c[(i + 1) % 3]).unwrap());
    let s0 = s.clone();
    drag_in_frames(&mut s, &[c[1]], p(10.0, 10.0), 10);
    assert!(near(s.point(c[1]).unwrap(), p(50.0, 15.0)));
    assert!(near(s.point(c[0]).unwrap(), p(0.0, 0.0)) && near(s.point(c[2]).unwrap(), p(15.0, 35.0)));
    let mut s = s0.clone();
    drag_in_frames(&mut s, &[c[0], c[1]], p(0.0, -10.0), 10);
    assert!(near(s.point(c[2]).unwrap(), p(15.0, 35.0)));
    assert_eq!(line_dir(&s, l[0]), line_dir(&s0, l[0]));
}
