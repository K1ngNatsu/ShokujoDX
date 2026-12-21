//! The constraint solver and the analysis of a sketch (ADR 0068).
//!
//! The equations are split into groups that share no variables. Each
//! group is solved with damped Newton steps of the smallest weighted size:
//! `Δ = −W⁻¹Jᵀ(JW⁻¹Jᵀ + λI)⁻¹F` (a sparse Cholesky solution), with a short
//! line search; λ goes up when a step does not make the error smaller. The smallest step keeps
//! a sketch with free motions near to where it is; a large weight keeps a
//! dragged point near to the pointer.
//!
//! A group that does not solve gets back its values from before the
//! solve, and so does a group that the solve makes a curve a point in or
//! moves very far (ADR 0225). [`Sketch::solve_change`] refuses a change
//! that makes a true constraint untrue.

use std::collections::{BTreeMap, BTreeSet};

use emb_geom::Point;

use crate::drag::{Keep, frozen, keep_equations};
use crate::equations::{Equation, Layout, Var, equations};
use crate::linalg::{Envelope, RowBasis};
use crate::{ConstraintId, CurveId, Geometry, PointId, Sketch};

/// An equation is true when it is smaller than this, in mm.
pub const TOLERANCE: f64 = 1e-10;
/// The most Newton steps for each group. A group that solves stops early,
/// and so does one that cannot come nearer (a conflict). A shape near to a
/// degenerate one (a triangle with angles of 0.3°) needs about 160 steps.
pub(crate) const MAX_STEPS: usize = 500;
/// The weight of the variables of a dragged point.
const DRAG_WEIGHT: f64 = 1e4;
/// A constraint whose equation is larger than this after the solution is
/// in conflict (it is not true).
pub const CONFLICT: f64 = 1e-6;

// A group stops when it stalls far from a solution: over the last
// `STALL_STEPS` steps its sum of squares went down by at most
// `STALL_DECREASE` of itself, and its largest equation is more than
// `STALL_ERROR` (mm). Such a group is in a valley of constraints that
// conflict, and it would go on to `MAX_STEPS`. Ported from SolidCraft
// (MIT OR Apache-2.0), `crates/sketch/src/solver.rs` (`STALL_ITERS`,
// `STALL_DECREASE`, `STALL_RESIDUAL` and their use in `lm_run_with`), at
// commit 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed: it applies to
// each solve (a solve that fails changes nothing here, so its last values
// are not kept), and it counts the Newton steps of our solver.
const STALL_STEPS: usize = 20;
const STALL_DECREASE: f64 = 1e-5;
const STALL_ERROR: f64 = 1e-4;

/// When a solve stops because it stalls: after `steps` steps in which its
/// sum of squares went down by at most `decrease` of itself.
#[derive(Clone, Copy)]
pub(crate) struct Stall {
    steps: usize,
    decrease: f64,
    /// The most steps of the solve.
    max: usize,
}

/// The stall test of each solve.
const STALL: Stall = Stall {
    steps: STALL_STEPS,
    decrease: STALL_DECREASE,
    max: MAX_STEPS,
};

/// The stall test of the solves that only ask if a set of constraints can
/// be true (the conflict set, ADR 0226): a solve that goes down less than
/// 5 % in 50 steps does not get to 0. A conflict then stops after about
/// 100 steps, not 500; the set that it finds gets a full solve.
pub(crate) const QUICK_STALL: Stall = Stall {
    steps: 50,
    decrease: 0.05,
    max: MAX_STEPS,
};

/// The solve of a step of a drag (ADR 0229): a short move from a solved
/// sketch takes a few steps when it can be; one that needs more is
/// halved.
const DRAG_STEP: Stall = Stall {
    steps: 50,
    decrease: 0.05,
    max: 64,
};

// A solve that makes a line or a radius of `SHRINK_FROM` mm or more less
// than `SHRINK_TO` mm made a curve a point; one that moves a point more
// than `FLUNG` times the size of the sketch (with its largest value) threw
// it to a far solution. Both fail. Ported from SolidCraft (MIT OR Apache-2.0),
// `crates/engine/src/cmd/sketch.rs` (`shrank_to_point`, `shrunk`, `FLUNG`,
// `flung`), at commit 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed:
// the check is for each group of the solve, and the groups that it finds
// get back their values.
const SHRINK_FROM: f64 = 1e-3;
const SHRINK_TO: f64 = 1e-5;
const FLUNG: f64 = 1000.0;

/// True if an equation of value `v` is not true (larger than
/// [`CONFLICT`], or not a number).
fn is_untrue(v: f64) -> bool {
    v.is_nan() || v.abs() > CONFLICT
}

/// The variables of a group that are fixed a short step along its free
/// motions, back on its equations (ADR 0228). `None` if the step does not
/// solve back, or the rank there is not the same. Ported from SolidCraft
/// (MIT OR Apache-2.0), `Nearby::determined` in
/// `crates/sketch/src/solver.rs`, at commit
/// 614710fde88ceef857150bfd9dd4f3b49eb6ce0f; see `nearby.rs`.
fn nearby(eqs: &[Equation], eq_ids: &[usize], vars: &[usize], x: &[f64], basis: &RowBasis) -> Option<Vec<bool>> {
    // A direction in the null space: a vector of weights less its part in
    // the rows.
    let mut dir: Vec<f64> = (0..vars.len()).map(crate::nearby::weight).collect();
    basis.remove_span(&mut dir);
    let peak = dir.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    if peak.is_nan() || peak <= 1e-9 {
        return None;
    }
    let size = vars.iter().fold(1.0_f64, |m, v| m.max(x[*v].abs()));
    let step = crate::nearby::NEARBY_STEP * size / peak;
    let mut y = x.to_vec();
    for (v, d) in vars.iter().zip(&dir) {
        y[*v] += step * d;
    }
    let group: Vec<&Equation> = eq_ids.iter().map(|k| &eqs[*k]).collect();
    let (ok, _, _) = solve_group(&group, vars, &mut y, &|_| 1.0, STALL);
    if !ok {
        return None;
    }
    let local: BTreeMap<usize, usize> = vars.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    let mut near = RowBasis::new();
    for &k in eq_ids {
        let mut row = vec![0.0; vars.len()];
        for (v, d) in gradient(&eqs[k], &mut y) {
            row[local[&v]] = d;
        }
        near.add(row);
    }
    (near.rank() == basis.rank()).then(|| {
        (0..vars.len())
            .map(|j| near.in_span(j) > 1.0 - crate::nearby::NEARBY_FREE)
            .collect()
    })
}

/// Solves `s` with the points `moves` held at their places (a fix for
/// each, for this solve only), from the sketch as it is.
fn held_solve(s: &mut Sketch, moves: &[(PointId, Point)], stall: Stall) -> SolveReport {
    held_keeping(s, moves, stall, &[])
}

/// As `held_solve`, with the parts `keep` kept (a drag, ADR 0230).
fn held_keeping(s: &mut Sketch, moves: &[(PointId, Point)], stall: Stall, keep: &[Keep]) -> SolveReport {
    let (n, next) = (s.constraints.len(), s.next_id);
    for &(point, to) in moves {
        let _ = s.add_constraint(crate::Constraint::Fix { point, at: to });
    }
    let mut r = s.solve_keeping(&[], moves, stall, keep);
    s.constraints.truncate(n);
    s.next_id = next;
    // The fixes of the hold are not constraints of the sketch.
    r.failing.retain(|c| s.constraint(*c).is_some());
    r
}

/// True if a solve with report `r` gave `s` with no collapse and no
/// constraint untrue that is not in `was` (the constraints that were not
/// true before: a group of an older file that does not solve gets back its
/// values, ADR 0225).
pub(crate) fn holds_with(s: &Sketch, r: &SolveReport, was: &BTreeSet<ConstraintId>) -> bool {
    r.collapse.is_none() && (r.converged || s.untrue().iter().all(|c| was.contains(c)))
}

/// What made a solve fail although its equations can be true.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Collapse {
    /// The solve made this line, circle or arc a point.
    Shrunk(CurveId),
    /// The solve moved points more than 1,000 times the size of the sketch.
    Flung,
}

/// The result of a solution.
#[derive(Debug, Clone, PartialEq)]
pub struct SolveReport {
    /// True if all the equations are true.
    pub converged: bool,
    /// The largest equation where the solution stopped, in mm (or radians
    /// for an angle, or the sine of an angle for parallel and
    /// perpendicular).
    pub max_error: f64,
    /// The most Newton steps of a group.
    pub steps: usize,
    /// The constraints that were not true where a group that did not
    /// solve stopped (before its values went back).
    pub failing: Vec<ConstraintId>,
    /// True if a group got back its values from before the solve: it did
    /// not solve, or the solve made a curve a point or moved points very
    /// far.
    pub restored: bool,
    /// The solve made a curve a point or moved points very far.
    pub collapse: Option<Collapse>,
    /// A drag stopped before the pointer: the constraints do not let the
    /// points go further (ADR 0229).
    pub stopped: bool,
}

impl SolveReport {
    pub(crate) fn solved() -> SolveReport {
        SolveReport {
            converged: true,
            max_error: 0.0,
            steps: 0,
            failing: Vec::new(),
            restored: false,
            collapse: None,
            stopped: false,
        }
    }

    /// True if all the equations are true and nothing collapsed.
    pub fn ok(&self) -> bool {
        self.converged && self.collapse.is_none()
    }
}

/// Why the program refuses a change of a sketch (ADR 0225, 0226).
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// These constraints cannot all be true: the constraints that the
    /// change made untrue, then the others that were not true where the
    /// solve stopped. Some can be new (not in the sketch before).
    Conflict(Vec<(ConstraintId, crate::Constraint)>),
    /// The constraints that the change adds or gives a new value
    /// (`new`) cannot be true with the constraints `with` of the sketch:
    /// the smallest such set ([`Sketch::conflict_set`]).
    ConflictsWith {
        new: Vec<(ConstraintId, crate::Constraint)>,
        with: Vec<(ConstraintId, crate::Constraint)>,
    },
    /// The solve made a curve a point or moved points very far.
    Collapse(Collapse),
    /// The new value only turns the shape over: these constraints set
    /// the orientations that it turns (ADR 0227).
    Fold(Vec<(ConstraintId, crate::Constraint)>),
}

/// The free motions of a sketch and its bad constraints.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Analysis {
    /// The free motions (degrees of freedom): the variables less the rank
    /// of the equations. 0: fully constrained.
    pub free: usize,
    /// The points that cannot move.
    pub fixed_points: Vec<PointId>,
    /// The curves whose points and radius cannot move.
    pub fixed_curves: Vec<CurveId>,
    /// Constraints that repeat others (the newer one).
    pub redundant: Vec<ConstraintId>,
    /// Constraints that conflict with others (the newer one).
    pub conflicting: Vec<ConstraintId>,
}

impl Analysis {
    pub fn is_fully_constrained(&self) -> bool {
        self.free == 0 && self.conflicting.is_empty()
    }
}

/// The groups of equations that share variables: the equations and the
/// variables of each.
pub(crate) fn groups(eqs: &[Equation], n: usize) -> Vec<(Vec<usize>, Vec<usize>)> {
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for e in eqs {
        for w in e.vars.windows(2) {
            let (a, b) = (find(&mut parent, w[0]), find(&mut parent, w[1]));
            if a != b {
                parent[a] = b;
            }
        }
    }
    let mut by_root: BTreeMap<usize, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (k, e) in eqs.iter().enumerate() {
        if let Some(&v) = e.vars.first() {
            let r = find(&mut parent, v);
            by_root.entry(r).or_default().0.push(k);
        }
    }
    for v in 0..n {
        let r = find(&mut parent, v);
        if let Some(g) = by_root.get_mut(&r) {
            g.1.push(v);
        }
    }
    by_root.into_values().collect()
}

/// The derivatives of equation `e` at `x`, by central differences:
/// (variable, derivative).
pub(crate) fn gradient(e: &Equation, x: &mut [f64]) -> Vec<(usize, f64)> {
    e.vars.iter().map(|&v| (v, derivative(e, x, v))).collect()
}

/// The gradient of `e` as a row of all the variables.
fn full_row(e: &Equation, x: &mut [f64]) -> Vec<f64> {
    let mut row = vec![0.0; x.len()];
    for (v, d) in gradient(e, x) {
        row[v] = d;
    }
    row
}

/// The rows of a sketch, see [`Sketch::rank_test`].
pub(crate) struct RankTest {
    arcs: Vec<(PointId, Point)>,
    basis: RowBasis,
}

/// The derivative of equation `e` by variable `v` at `x` (a central
/// difference).
fn derivative(e: &Equation, x: &mut [f64], v: usize) -> f64 {
    let x0 = x[v];
    let h = 1e-7 * (1.0 + x0.abs());
    x[v] = x0 + h;
    let up = (e.f)(x);
    x[v] = x0 - h;
    let down = (e.f)(x);
    x[v] = x0;
    (up - down) / (2.0 * h)
}

fn max_abs(f: &[f64]) -> f64 {
    f.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn sum_sq(f: &[f64]) -> f64 {
    f.iter().map(|v| v * v).sum()
}

/// The pattern of the matrices of the solve of one group, made one time
/// (the audit of 2026-12-15: the solver made it again for each matrix).
/// The entries of `J W⁻¹ Jᵀ` are added in the order of the variables, as
/// before, so the solutions are the same to the last bit.
struct Pattern {
    /// The local variable numbers of the gradient of each equation.
    cols: Vec<Vec<usize>>,
    /// For each variable: the equations that have it, each with the place
    /// of the variable in its gradient.
    rows: Vec<Vec<(usize, usize)>>,
    /// For each variable: the pairs of its rows (`a`, `b` in `rows`, the
    /// equation of `a` not before that of `b`) and the slot of their entry.
    pairs: Vec<Vec<(usize, usize, usize)>>,
    /// The slot of each diagonal entry.
    diagonal: Vec<usize>,
    envelope: Envelope,
}

impl Pattern {
    fn of(eqs: &[&Equation], local: &BTreeMap<usize, usize>) -> Pattern {
        let m = eqs.len();
        let cols: Vec<Vec<usize>> = eqs.iter().map(|e| e.vars.iter().map(|v| local[v]).collect()).collect();
        let mut rows: Vec<Vec<(usize, usize)>> = vec![Vec::new(); local.len()];
        for (i, cs) in cols.iter().enumerate() {
            for &c in cs {
                // The first place of the variable in the gradient.
                let k = cs.iter().position(|d| *d == c).unwrap_or(0);
                rows[c].push((i, k));
            }
        }
        let mut keys: BTreeSet<(usize, usize)> = (0..m).map(|i| (i, i)).collect();
        for r in &rows {
            for &(i, _) in r {
                for &(j, _) in r {
                    if i >= j {
                        keys.insert((i, j));
                    }
                }
            }
        }
        let keys: Vec<(usize, usize)> = keys.into_iter().collect();
        let envelope = Envelope::new(m, &keys);
        let pairs = rows
            .iter()
            .map(|r| {
                let mut out = Vec::new();
                for (a, &(i, _)) in r.iter().enumerate() {
                    for (b, &(j, _)) in r.iter().enumerate() {
                        if i >= j {
                            out.push((a, b, envelope.slot(i, j)));
                        }
                    }
                }
                out
            })
            .collect();
        let diagonal = (0..m).map(|i| envelope.slot(i, i)).collect();
        Pattern {
            cols,
            rows,
            pairs,
            diagonal,
            envelope,
        }
    }

    /// The values of `J W⁻¹ Jᵀ` for the Jacobian `jac`.
    fn normal(&self, jac: &[Vec<(usize, f64)>], inv_w: &[f64]) -> Vec<f64> {
        let mut a = vec![0.0; self.envelope.len()];
        for ((rows, pairs), w) in self.rows.iter().zip(&self.pairs).zip(inv_w) {
            for &(p, q, slot) in pairs {
                let ((i, ki), (j, kj)) = (rows[p], rows[q]);
                a[slot] += jac[i][ki].1 * jac[j][kj].1 * w;
            }
        }
        a
    }
}

/// Solves one group. `weight(v)` is the weight of variable `v`. Returns
/// (converged, max error, steps).
fn solve_group(
    eqs: &[&Equation],
    vars: &[usize],
    x: &mut [f64],
    weight: &dyn Fn(usize) -> f64,
    stall: Stall,
) -> (bool, f64, usize) {
    let local: BTreeMap<usize, usize> = vars.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    let inv_w: Vec<f64> = vars.iter().map(|v| 1.0 / weight(*v)).collect();
    let eval = |x: &[f64]| -> Vec<f64> { eqs.iter().map(|e| (e.f)(x)).collect() };
    let pattern = Pattern::of(eqs, &local);
    // The sparse Jacobian, with local variable numbers (filled at each
    // step).
    let mut jac: Vec<Vec<(usize, f64)>> = pattern
        .cols
        .iter()
        .map(|cols| cols.iter().map(|&c| (c, 0.0)).collect())
        .collect();
    let mut f = eval(x);
    let mut lambda = 1e-12;
    // The sum of squares at each step, for the stall test.
    let mut costs: Vec<f64> = Vec::new();
    for step in 0..stall.max {
        let err = max_abs(&f);
        if err < TOLERANCE {
            return (true, err, step);
        }
        let cost = sum_sq(&f);
        if let Some(&earlier) = step.checked_sub(stall.steps).and_then(|k| costs.get(k))
            && err > STALL_ERROR
            && earlier - cost <= stall.decrease * earlier
        {
            return (false, err, step);
        }
        costs.push(cost);
        for (e, row) in eqs.iter().zip(&mut jac) {
            for (&v, entry) in e.vars.iter().zip(row.iter_mut()) {
                entry.1 = derivative(e, x, v);
            }
        }
        let before = sum_sq(&f);
        let mut improved = false;
        // J W⁻¹ Jᵀ (on and under the diagonal), from the equations of each
        // variable; each try adds its λI.
        let base = pattern.normal(&jac, &inv_w);
        let scale = pattern.diagonal.iter().map(|&k| base[k]).fold(0.0, f64::max).max(1e-12);
        for _ in 0..16 {
            let mut a = base.clone();
            for &k in &pattern.diagonal {
                a[k] += lambda * scale;
            }
            let Some(y) = pattern.envelope.solve(&mut a, &f) else {
                lambda = (lambda * 100.0).max(1e-9);
                continue;
            };
            // Δ = −W⁻¹Jᵀy.
            let mut delta = vec![0.0; vars.len()];
            for (row, yi) in jac.iter().zip(&y) {
                for &(c, d) in row {
                    delta[c] -= d * yi * inv_w[c];
                }
            }
            // Line search.
            let x0: Vec<f64> = vars.iter().map(|v| x[*v]).collect();
            let mut t = 1.0;
            for _ in 0..3 {
                for (k, v) in vars.iter().enumerate() {
                    x[*v] = x0[k] + t * delta[k];
                }
                let trial = eval(x);
                if sum_sq(&trial) < before && trial.iter().all(|v| v.is_finite()) {
                    f = trial;
                    improved = true;
                    break;
                }
                t *= 0.5;
            }
            if improved {
                lambda = (lambda / 3.0).max(1e-12);
                break;
            }
            for (k, v) in vars.iter().enumerate() {
                x[*v] = x0[k];
            }
            lambda = (lambda * 10.0).max(1e-6);
        }
        if !improved {
            let err = max_abs(&f);
            return (err < TOLERANCE, err, step);
        }
    }
    let err = max_abs(&f);
    (err < TOLERANCE, err, stall.max)
}

/// The first curve that the solve from `start` to `x` made a point, or a
/// point that it moved very far (see `SHRINK_FROM` and `FLUNG`), with the
/// variables of that curve or point.
fn collapse(sk: &Sketch, layout: &Layout, start: &[f64], x: &[f64]) -> Option<(Collapse, Vec<usize>)> {
    let pos = |v: &[f64], p: PointId| layout.point(p).map(|i| (Point::new(v[i], v[i + 1]), i));
    for c in &sk.curves {
        let (before, after, vars) = match c.geometry {
            crate::Geometry::Line { a, b } => {
                let (Some((a0, ia)), Some((b0, ib)), Some((a1, _)), Some((b1, _))) =
                    (pos(start, a), pos(start, b), pos(x, a), pos(x, b))
                else {
                    continue;
                };
                (a0.distance(b0), a1.distance(b1), vec![ia, ia + 1, ib, ib + 1])
            }
            crate::Geometry::Circle { .. } | crate::Geometry::Arc { .. } => {
                let Some(i) = layout.radius_var(c.id) else { continue };
                (start[i].abs(), x[i].abs(), vec![i])
            }
            crate::Geometry::Bezier { .. } => continue,
        };
        if before >= SHRINK_FROM && (after < SHRINK_TO || after.is_nan()) {
            return Some((Collapse::Shrunk(c.id), vars));
        }
    }
    let bbox = emb_geom::BBox::from_points(sk.points.iter().filter_map(|p| pos(start, p.id).map(|(q, _)| q)));
    let extent = bbox.map_or(0.0, |b| b.min.distance(b.max));
    let longest = sk
        .constraints
        .iter()
        .filter(|c| !c.driven)
        .filter_map(|c| c.constraint.value())
        .map(f64::abs)
        .filter(|v| v.is_finite())
        .fold(0.0, f64::max);
    let reach = FLUNG * (extent + longest).max(1.0);
    for p in &sk.points {
        if let (Some((a, i)), Some((b, _))) = (pos(start, p.id), pos(x, p.id))
            && (a.distance(b) > reach || a.distance(b).is_nan())
        {
            return Some((Collapse::Flung, vec![i, i + 1]));
        }
    }
    None
}

impl Sketch {
    /// Moves the points and radii so that the constraints are true, with
    /// the smallest change. A group of constraints that does not solve, or
    /// that the solve makes a curve a point in or moves very far, gets back
    /// its values (see [`SolveReport`]).
    pub fn solve(&mut self) -> SolveReport {
        self.solve_weighted(&[], STALL)
    }

    /// A solve that only asks if the constraints can be true: it stops
    /// sooner when it stalls ([`QUICK_STALL`]).
    pub(crate) fn solve_quick(&mut self) -> SolveReport {
        self.solve_weighted(&[], QUICK_STALL)
    }

    /// Solves the sketch after a change from `before` (ADR 0225). The
    /// change is refused if the solve makes a curve a point or moves
    /// points very far, or if a constraint is not true after it that was
    /// true in `before` (or is new): then the sketch is `before` again, and
    /// the result says why. Constraints that were not true in `before` (a
    /// sketch of an older file with a conflict) do not refuse a change.
    pub fn solve_change(&mut self, before: &Sketch) -> Result<SolveReport, Refusal> {
        let was: BTreeSet<ConstraintId> = before.untrue().into_iter().collect();
        // A new value keeps the orientations of the sketch (ADR 0227): one
        // solve, else the values go there in steps.
        let mut first_solve = None;
        if let Some(values) = crate::orient::value_edit(before, self) {
            let kept = crate::orient::Kept::of(before);
            let mut first = self.clone();
            let r = first.solve();
            // A group of an older file that does not solve gets back its
            // values; it does not stop the fold check and the steps.
            let solved = holds_with(&first, &r, &was);
            let flipped = kept.flipped(&first);
            if solved && flipped.is_empty() {
                *self = first;
                return Ok(r);
            }
            if let Some((s, r)) = crate::orient::solve_in_steps(before, &values, &kept, &was) {
                // The steps change only the values and the shape: the
                // other changes of the edit stay (the text of a
                // parameter, an expression, the units, a label place).
                self.points = s.points;
                self.curves = s.curves;
                self.update_driven();
                return Ok(r);
            }
            if solved {
                *self = before.clone();
                return Err(crate::orient::fold(&first, &flipped));
            }
            first_solve = Some((first, r));
        }
        // The solve of the change (that of a value edit is done).
        let r = match first_solve {
            Some((first, r)) => {
                *self = first;
                r
            }
            None => self.solve(),
        };
        // A group of an older file that collapses also without the change
        // gets back its values and does not refuse it (a group that the
        // change makes collapse gets back the values of the change, and
        // its new constraints are not true there).
        if let Some(c) = r.collapse
            && before.clone().solve().collapse != Some(c)
        {
            *self = before.clone();
            return Err(Refusal::Collapse(c));
        }
        let mut names: Vec<ConstraintId> = self.untrue().into_iter().filter(|c| !was.contains(c)).collect();
        if names.is_empty() {
            return Ok(r);
        }
        // The smallest set of the other constraints that the new ones
        // cannot be true with (ADR 0226).
        let changed: Vec<ConstraintId> = self
            .constraints
            .iter()
            .filter(|c| before.constraints.iter().find(|b| b.id == c.id) != Some(*c) && !c.driven)
            .map(|c| c.id)
            .collect();
        // The other constraints that were not true where the solve
        // stopped, in the groups of the change and of the names (not
        // those of a group of an older file that has nothing to do with
        // it).
        let near: BTreeSet<ConstraintId> = {
            let mut of: Vec<ConstraintId> = changed.clone();
            of.extend(names.iter().copied());
            self.group_constraints(&of).into_iter().chain(of).collect()
        };
        for c in &r.failing {
            if !names.contains(c) && !was.contains(c) && near.contains(c) {
                names.push(*c);
            }
        }
        let pair = |s: &Sketch, id: &ConstraintId| s.constraint(*id).map(|c| (*id, *c));
        let with = if changed.is_empty() {
            Vec::new()
        } else {
            self.conflict_set(&changed)
        };
        let refusal = if with.is_empty() {
            Refusal::Conflict(names.iter().filter_map(|id| pair(self, id)).collect())
        } else {
            Refusal::ConflictsWith {
                new: changed.iter().filter_map(|id| pair(self, id)).collect(),
                with: with.iter().filter_map(|id| pair(self, id)).collect(),
            }
        };
        *self = before.clone();
        Err(refusal)
    }

    /// The constraints that are not true where the sketch is now: an
    /// equation larger than [`CONFLICT`]. Driven dimensions are not
    /// equations.
    pub fn untrue(&self) -> Vec<ConstraintId> {
        let layout = Layout::of(self);
        let mut out: Vec<ConstraintId> = Vec::new();
        for e in equations(self, &layout) {
            if let Some(id) = e.owner
                && is_untrue((e.f)(&layout.x))
                && !out.contains(&id)
            {
                out.push(id);
            }
        }
        out
    }

    /// Moves point `point` to `to` and solves, with the point as near to
    /// `to` as the constraints let it: first with the point held at `to`
    /// and the far parts of the sketch kept where they are, level by level
    /// (ADR 0230, `drag::keep_levels`), then with no part kept; if the
    /// constraints do not let the point be there, in steps that stop at the
    /// edge of its reach (ADR 0229).
    pub fn drag(&mut self, point: PointId, to: Point) -> SolveReport {
        self.drag_points(&[(point, to)])
    }

    /// As [`Sketch::drag`] for more points at a time (for example the two
    /// ends of a line that moves). If no solve succeeds, the sketch stays
    /// as it was (`restored`).
    pub fn drag_points(&mut self, moves: &[(PointId, Point)]) -> SolveReport {
        let moves: Vec<(PointId, Point)> = moves
            .iter()
            .copied()
            .filter(|(p, to)| to.is_finite() && self.point(*p).is_some())
            .collect();
        if moves.is_empty() {
            return self.solve();
        }
        let start = self.clone();
        // The whole move in one solve, with the points held there; it is
        // kept if it solves and turns nothing over (ADR 0229). The parts
        // far from the moved points stay first, then fewer of them, then
        // none (ADR 0230).
        let mut checks = crate::drag::DragChecks::of(&start);
        let held: Vec<PointId> = moves.iter().map(|(p, _)| *p).collect();
        let levels = crate::drag::keep_levels(&start, &held);
        for keep in levels.iter().map(Vec::as_slice).chain([&[][..]]) {
            let mut whole = start.clone();
            // A level that keeps parts stops soon when it does not solve:
            // the next level or the drag with no kept part comes after it.
            let stall = if keep.is_empty() { STALL } else { DRAG_STEP };
            let r = held_keeping(&mut whole, &moves, stall, keep);
            let held_at = |s: &mut Sketch, m: &[(PointId, Point)]| held_keeping(s, m, DRAG_STEP, keep);
            if checks.hold(&whole, &r)
                && crate::drag::at_places(&whole, &moves)
                && checks.continuous(&start, &whole, &moves, &held_at, true)
            {
                *self = whole;
                return r;
            }
        }
        // Else in steps along the move, then toward the pointer.
        // A step that cannot be stops sooner (ADR 0229).
        let step = |s: &mut Sketch, m: &[(PointId, Point)]| held_solve(s, m, DRAG_STEP);
        let (s, mut r, reached) = crate::drag::in_steps(&start, &moves, &mut checks, &step, &|s, m| {
            let heavy: Vec<PointId> = m.iter().map(|(p, _)| *p).collect();
            s.solve_from(&heavy, m, DRAG_STEP)
        });
        r.stopped = !reached;
        if s == start && !reached {
            r.restored = true;
        }
        *self = s;
        r
    }

    /// Gives circle `curve` the radius `radius` and solves: the drag of
    /// its edge (ADR 0229). A result that does not solve or that turns the
    /// shape over is not kept (the sketch stays as it is). Where the
    /// constraints do not let the circle have that radius, the report
    /// says `stopped`.
    pub fn drag_radius(&mut self, curve: CurveId, radius: f64) -> SolveReport {
        let stopped = SolveReport {
            stopped: true,
            ..SolveReport::solved()
        };
        let start = self.clone();
        let mut s = start.clone();
        let Some(r) = s
            .curves
            .iter_mut()
            .find(|c| c.id == curve)
            .and_then(|c| match &mut c.geometry {
                crate::Geometry::Circle { radius, .. } => Some(radius),
                _ => None,
            })
        else {
            return stopped;
        };
        if !(radius.is_finite() && radius > 0.0) {
            return stopped;
        }
        *r = radius;
        let checks = crate::drag::DragChecks::of(&start);
        let mut report = s.solve();
        if !checks.hold(&s, &report) {
            report.restored = true;
            report.stopped = true;
            return report;
        }
        let now = s.curve(curve).and_then(|c| match c.geometry {
            crate::Geometry::Circle { radius, .. } => Some(radius),
            _ => None,
        });
        report.stopped = now.is_none_or(|v| (v - radius).abs() > 1e-3);
        *self = s;
        report
    }

    fn solve_weighted(&mut self, heavy: &[PointId], stall: Stall) -> SolveReport {
        self.solve_from(heavy, &[], stall)
    }

    /// As `solve_weighted`, with the points `to` moved there at the start
    /// of the solve. The equations are made from the sketch as it is, so
    /// an equation that keeps a side (ADR 0227) keeps the side of the
    /// sketch before the move (ADR 0229); a group that fails gets back the
    /// values from before the move.
    fn solve_from(&mut self, heavy: &[PointId], to: &[(PointId, Point)], stall: Stall) -> SolveReport {
        self.solve_keeping(heavy, to, stall, &[])
    }

    /// As `solve_from`, with the equations of the keeps `keep` of a drag
    /// (ADR 0230).
    fn solve_keeping(
        &mut self,
        heavy: &[PointId],
        to: &[(PointId, Point)],
        stall: Stall,
        keep: &[Keep],
    ) -> SolveReport {
        let mut layout = Layout::of(self);
        let start = layout.x.clone();
        let mut x = start.clone();
        // A half circle whose radius dimension asks for another radius
        // starts with its center a little off its chord (ADR 0228).
        let arcs = crate::nearby::chord_arcs(self, true);
        crate::nearby::lift(&layout, &mut x, &arcs);
        for (p, q) in to {
            if let Some(i) = layout.point(*p) {
                x[i] = q.x;
                x[i + 1] = q.y;
            }
        }
        // A line that the move turns round (an end dragged past the other
        // end, a part turned by a half turn): a circle that touches it
        // keeps its side of the line as it was (ADR 0229).
        for c in &self.curves {
            if let Geometry::Line { a, b } = c.geometry
                && let (Some(i), Some(j)) = (layout.point(a), layout.point(b))
            {
                let was = Point::new(start[j] - start[i], start[j + 1] - start[i + 1]);
                let now = Point::new(x[j] - x[i], x[j + 1] - x[i + 1]);
                if was.dot(now) < 0.0 {
                    layout.flip.insert(c.id);
                }
            }
        }
        // The variables that the keeps hold are not variables of this
        // solve (ADR 0230): an equation of only such variables must be
        // true, else the keeps do not let the sketch solve.
        let held = frozen(keep, &layout);
        for (v, at) in &held {
            x[*v] = *at;
        }
        let prepared = |mut eqs: Vec<Equation>, l: &Layout, x: &[f64]| -> Option<Vec<Equation>> {
            eqs.extend(keep_equations(keep, l));
            if held.is_empty() {
                return Some(eqs);
            }
            let mut out = Vec::with_capacity(eqs.len());
            for mut e in eqs {
                e.vars.retain(|v| !held.contains_key(v));
                if !e.vars.is_empty() {
                    out.push(e);
                } else if is_untrue((e.f)(x)) {
                    return None;
                }
            }
            Some(out)
        };
        let Some(eqs) = prepared(equations(self, &layout), &layout, &x) else {
            return SolveReport {
                converged: false,
                restored: true,
                ..SolveReport::solved()
            };
        };
        let heavy_vars: Vec<usize> = heavy
            .iter()
            .filter_map(|p| layout.point(*p))
            .flat_map(|i| [i, i + 1])
            .collect();
        let weight = |v: usize| if heavy_vars.contains(&v) { DRAG_WEIGHT } else { 1.0 };
        let mut report = SolveReport::solved();
        let all = groups(&eqs, x.len());
        let is_radius = |v: usize| matches!(layout.vars[v], Var::Radius(_));
        for (eq_ids, vars) in &all {
            let group: Vec<&Equation> = eq_ids.iter().map(|k| &eqs[*k]).collect();
            let (mut ok, mut err, mut steps) = solve_group(&group, vars, &mut x, &weight, stall);
            // A radius below 0 solves the equations, but not the sketch (a
            // circle with a radius of −1 mm that touches another is inside
            // it). From the radius above 0 the group solves again once,
            // else it did not solve (ADR 0225).
            let negative: Vec<usize> = vars.iter().copied().filter(|v| is_radius(*v) && x[*v] < 0.0).collect();
            if ok && !negative.is_empty() {
                for v in &negative {
                    x[*v] = -x[*v];
                }
                let (ok2, err2, steps2) = solve_group(&group, vars, &mut x, &weight, stall);
                ok = ok2 && vars.iter().all(|v| !is_radius(*v) || x[*v] > 0.0);
                err = err2;
                steps += steps2;
            }
            let finite = vars.iter().all(|v| x[*v].is_finite());
            report.steps = report.steps.max(steps);
            report.max_error = report.max_error.max(if finite { err } else { f64::INFINITY });
            if ok && finite {
                continue;
            }
            // The group did not solve: the constraints that are not true
            // where it stopped, then its values go back.
            report.converged = false;
            for k in eq_ids {
                let e = &eqs[*k];
                if let Some(id) = e.owner
                    && is_untrue((e.f)(&x))
                    && !report.failing.contains(&id)
                {
                    report.failing.push(id);
                }
            }
            for v in vars {
                x[*v] = start[*v];
            }
            report.restored = true;
        }
        // The equations made again at the result must be true too: an
        // equation that keeps the side or the sweep of the start of the
        // solve (ADR 0227) can be true where the sketch is not (an arc
        // length past a whole turn). Such a group gets back its values.
        let mut again = self.clone();
        layout.write_back(&x, &mut again);
        let at = Layout::of(&again);
        // An equation of held values only that is not true at the result:
        // the solve fails, as at its start (the audit of 2026-12-15).
        let Some(fresh) = prepared(equations(&again, &at), &at, &x) else {
            return SolveReport {
                converged: false,
                restored: true,
                ..SolveReport::solved()
            };
        };
        if at.vars == layout.vars && fresh.len() == eqs.len() && fresh.iter().zip(&eqs).all(|(a, b)| a.owner == b.owner)
        {
            for (eq_ids, vars) in &all {
                let wrong: Vec<usize> = eq_ids
                    .iter()
                    .copied()
                    .filter(|k| is_untrue((fresh[*k].f)(&x)) && !is_untrue((eqs[*k].f)(&x)))
                    .collect();
                if wrong.is_empty() {
                    continue;
                }
                report.converged = false;
                report.restored = true;
                for k in wrong {
                    if let Some(id) = fresh[k].owner
                        && !report.failing.contains(&id)
                    {
                        report.failing.push(id);
                    }
                }
                for v in vars {
                    x[*v] = start[*v];
                }
            }
        }
        // A group that made a curve a point or moved points very far gets
        // back its values too (each time at least one group, so the loop
        // ends).
        for _ in 0..=all.len() {
            let Some((c, bad)) = collapse(self, &layout, &start, &x) else {
                break;
            };
            report.collapse.get_or_insert(c);
            report.converged = false;
            report.restored = true;
            for (_, vars) in all.iter().filter(|(_, vars)| vars.iter().any(|v| bad.contains(v))) {
                for v in vars {
                    x[*v] = start[*v];
                }
            }
            for v in bad {
                x[v] = start[v];
            }
        }
        layout.write_back(&x, self);
        self.update_driven();
        report
    }

    /// The rows of the equations of the sketch, for the test of one more
    /// constraint after the other ([`Sketch::adds_rank`]).
    pub(crate) fn rank_test(&self) -> RankTest {
        let layout = Layout::of(self);
        let arcs = crate::nearby::chord_arcs(self, false);
        let mut x = layout.x.clone();
        crate::nearby::lift(&layout, &mut x, &arcs);
        let mut basis = RowBasis::new();
        for e in equations(self, &layout) {
            basis.add(full_row(&e, &mut x));
        }
        RankTest { arcs, basis }
    }

    /// `true` if constraint `id`, the last one of the sketch, neither
    /// repeats nor conflicts with the others: each of its equations adds to
    /// the rank, as [`Sketch::analyze`] reads it. `test` has the rows of the
    /// others, and gets the ones of `id` if they add.
    pub(crate) fn adds_rank(&self, id: ConstraintId, test: &mut RankTest) -> bool {
        // A radius of a half circle moves its center off the chord for the
        // rank (ADR 0228): all rows are new.
        if crate::nearby::chord_arcs(self, false) != test.arcs {
            let a = self.analyze();
            if a.redundant.contains(&id) || a.conflicting.contains(&id) {
                return false;
            }
            *test = self.rank_test();
            return true;
        }
        let layout = Layout::of(self);
        let mut x = layout.x.clone();
        crate::nearby::lift(&layout, &mut x, &test.arcs);
        let before = test.basis.rank();
        for e in equations(self, &layout).iter().filter(|e| e.owner == Some(id)) {
            if !test.basis.add(full_row(e, &mut x)) {
                test.basis.truncate(before);
                return false;
            }
        }
        true
    }

    /// The free motions, the fixed points and curves, and the constraints
    /// that repeat or conflict, at the sketch as it is now (solve first).
    pub fn analyze(&self) -> Analysis {
        let layout = Layout::of(self);
        let eqs = equations(self, &layout);
        // The rank of a half circle with a radius dimension is read with
        // its center a little off its chord (ADR 0228): on the chord its
        // radius is at a turning point.
        let arcs = crate::nearby::chord_arcs(self, false);
        let mut x = layout.x.clone();
        crate::nearby::lift(&layout, &mut x, &arcs);
        let mut out = Analysis::default();
        let mut fixed_vars = vec![false; x.len()];
        let mut rank = 0;
        for (eq_ids, vars) in groups(&eqs, x.len()) {
            let local: BTreeMap<usize, usize> = vars.iter().enumerate().map(|(i, v)| (*v, i)).collect();
            let mut basis = RowBasis::new();
            for &k in &eq_ids {
                let e = &eqs[k];
                let mut row = vec![0.0; vars.len()];
                for (v, d) in gradient(e, &mut x) {
                    row[local[&v]] = d;
                }
                if !basis.add(row)
                    && let Some(id) = e.owner
                {
                    let list = if (e.f)(&layout.x).abs() > CONFLICT {
                        &mut out.conflicting
                    } else {
                        &mut out.redundant
                    };
                    if !list.contains(&id) {
                        list.push(id);
                    }
                }
            }
            let mut fixed: Vec<bool> = (0..vars.len()).map(|j| basis.in_span(j) > 1.0 - 1e-6).collect();
            // A short step along the free motions shows the parts that a
            // turning point hides (ADR 0228).
            if basis.rank() < vars.len()
                && fixed.iter().any(|f| *f)
                && vars.len() <= crate::nearby::MAX_VARS
                && let Some(near) = nearby(&eqs, &eq_ids, &vars, &x, &basis)
            {
                for (f, n) in fixed.iter_mut().zip(near) {
                    *f = *f && n;
                }
            }
            rank += basis.rank();
            for (j, v) in vars.iter().enumerate() {
                fixed_vars[*v] = fixed[j];
            }
        }
        out.free = x.len() - rank;
        // A constraint can be in both lists if its two equations differ;
        // a conflict counts first.
        let conflicting = out.conflicting.clone();
        out.redundant.retain(|id| !conflicting.contains(id));
        let fixed = |var: Var| {
            layout
                .vars
                .iter()
                .position(|v| *v == var)
                .is_some_and(|i| fixed_vars[i])
        };
        out.fixed_points = self
            .points
            .iter()
            .filter(|p| fixed(Var::X(p.id)) && fixed(Var::Y(p.id)))
            .map(|p| p.id)
            .collect();
        out.fixed_curves = self
            .curves
            .iter()
            .filter(|c| {
                c.points().iter().all(|p| out.fixed_points.contains(p)) && (!c.is_round() || fixed(Var::Radius(c.id)))
            })
            .map(|c| c.id)
            .collect();
        out
    }
}
