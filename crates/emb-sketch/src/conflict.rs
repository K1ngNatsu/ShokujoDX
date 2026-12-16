//! The names of conflicts (sketch robustness plan, Milestone 3,
//! ADR 0226): the constraints that a repeated constraint repeats
//! ([`Sketch::repeats`]), and the smallest set of constraints that a
//! refused change conflicts with ([`Sketch::conflict_set`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::equations::{Layout, equations};
use crate::linalg::sparse_cholesky_solve;
use crate::solve::{gradient, groups};
use crate::{ConstraintId, Sketch};

/// A group with more variables than this does not get the names of what
/// a constraint repeats: the test is dense (rows × rank × variables).
/// The value of SolidCraft (`MAX_REDUNDANCY_VARS`).
const MAX_VARS: usize = 400;

/// A row that keeps less than this part of its length after the
/// projection on the rows before it is a combination of them.
const DEPENDENT: f64 = 1e-6;

/// A sketch with more constraints in the groups of a refused change than
/// this does not get the smallest set (each part of the set needs a
/// solve). The value of SolidCraft (`CONFLICT_PROBE_MAX`).
pub const CONFLICT_SET_MAX: usize = 64;

/// The most solves of the conflict search that run at one time (on
/// threads; the audit of 2026-12-15).
const MAX_LANES: usize = 8;

/// The number of solves of the conflict search that run at one time: one
/// for each processor, at most [`MAX_LANES`].
fn lanes() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MAX_LANES)
}

/// How far the conflict search moves each point before its solves, mm
/// (times a weight from 0.5 to 1.5 for each coordinate).
const NUDGE_MM: f64 = 0.01;

/// Weights that no simple relation ties together (the golden ratio),
/// from 0.5 to 1.5.
fn weight(k: usize) -> f64 {
    0.5 + ((k as f64 + 1.0) * 0.618_033_988_749_895).fract()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

impl Sketch {
    /// The constraints that already set what constraint `id` asks for,
    /// where the sketch is now: the constraints whose rows its rows are a
    /// combination of. Empty when `id` adds a row of its own (it is not
    /// repeated), or when its group is too large to test.
    ///
    /// Ported from SolidCraft (MIT OR Apache-2.0), `determined_by` and
    /// `classify_rows` in `crates/sketch/src/redundancy.rs`, at commit
    /// 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed: the rows are the
    /// rows of our equations (the equations of the arcs first, then the
    /// constraints in their order, `id` last), and the combination comes
    /// from a Cholesky solution of the Gram matrix of the rows.
    pub fn repeats(&self, id: ConstraintId) -> Vec<ConstraintId> {
        let layout = Layout::of(self);
        let eqs = equations(self, &layout);
        let mut x = layout.x.clone();
        let Some((eq_ids, vars)) = groups(&eqs, x.len())
            .into_iter()
            .find(|(ids, _)| ids.iter().any(|k| eqs[*k].owner == Some(id)))
        else {
            return Vec::new();
        };
        if vars.len() > MAX_VARS {
            return Vec::new();
        }
        let local: BTreeMap<usize, usize> = vars.iter().enumerate().map(|(i, v)| (*v, i)).collect();
        let row_of = |k: usize, x: &mut [f64]| {
            let mut row = vec![0.0; vars.len()];
            for (v, d) in gradient(&eqs[k], x) {
                row[local[&v]] = d;
            }
            row
        };
        // The rows of the others in order, then the rows of `id`.
        let (mine, others): (Vec<usize>, Vec<usize>) = eq_ids.iter().partition(|k| eqs[**k].owner == Some(id));
        // Orthonormal directions of the independent rows, and those rows
        // with their constraints.
        let mut q: Vec<Vec<f64>> = Vec::new();
        let mut basis: Vec<(Vec<f64>, Option<ConstraintId>)> = Vec::new();
        let mut targets: Vec<Vec<f64>> = Vec::new();
        for (k, last) in others
            .iter()
            .map(|k| (*k, false))
            .chain(mine.iter().map(|k| (*k, true)))
        {
            let v = row_of(k, &mut x);
            let norm = dot(&v, &v).sqrt();
            let mut w = v.clone();
            if norm.is_finite() && norm > 0.0 {
                for _ in 0..2 {
                    for d in &q {
                        let p = dot(d, &w);
                        for (wk, dk) in w.iter_mut().zip(d) {
                            *wk -= p * dk;
                        }
                    }
                }
            }
            let left = dot(&w, &w).sqrt();
            if norm.is_finite() && left.is_finite() && norm > 0.0 && left > DEPENDENT * norm {
                if last {
                    // A row of `id` that adds rank: it is not repeated.
                    return Vec::new();
                }
                q.push(w.iter().map(|wk| wk / left).collect());
                basis.push((v, eqs[k].owner));
            } else if last && norm > 0.0 {
                targets.push(v);
            }
        }
        if targets.is_empty() || basis.is_empty() {
            return Vec::new();
        }
        // The combination of the independent rows that gives each row of
        // `id`: the least-squares solution of Bᵀa = v, from (B Bᵀ) a = B v.
        let m = basis.len();
        let mut gram = BTreeMap::new();
        for r in 0..m {
            for c in 0..=r {
                let g = dot(&basis[r].0, &basis[c].0);
                if g != 0.0 {
                    gram.insert((r, c), g);
                }
            }
        }
        let mut by: BTreeSet<ConstraintId> = BTreeSet::new();
        for v in &targets {
            let rhs: Vec<f64> = basis.iter().map(|(b, _)| dot(b, v)).collect();
            let Some(a) = sparse_cholesky_solve(m, &gram, &rhs) else {
                continue;
            };
            let big = a.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
            for (ak, (_, owner)) in a.iter().zip(&basis) {
                if ak.abs() > 1e-6 * big
                    && let Some(o) = owner
                {
                    by.insert(*o);
                }
            }
        }
        // In the order of the sketch.
        self.constraints
            .iter()
            .map(|c| c.id)
            .filter(|c| by.contains(c))
            .collect()
    }

    /// The smallest set of the other constraints with which the
    /// constraints `new` cannot all be true, where the sketch is now: each
    /// constraint whose removal lets the sketch solve stays; each other
    /// constraint goes (in chunks that get smaller, so a small set in a
    /// large sketch needs few solves). In the order of the sketch. Empty
    /// when the sketch solves, when it does not solve also with only `new`
    /// (the new constraints ask for what cannot be), when the set that it
    /// finds solves, or when the groups of `new` have more than
    /// [`CONFLICT_SET_MAX`] constraints.
    ///
    /// Ported from SolidCraft (MIT OR Apache-2.0), `conflict_probe` in
    /// `crates/engine/src/cmd/sketch.rs`, at commit
    /// 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed: only the
    /// constraints of the groups of `new` are tried (a constraint of
    /// another group cannot be a part of it); chunks in place of one
    /// constraint at a time; quick solves from a shape moved a little,
    /// with a full solve of the set at the end; a solve holds when its
    /// report is `ok` (no collapse, ADR 0225); the solves of the next
    /// chunks run at one time (`lanes`), and the search uses each result
    /// only if the set that it is for is the set of the search, so the
    /// result does not depend on the number of processors.
    pub fn conflict_set(&self, new: &[ConstraintId]) -> Vec<ConstraintId> {
        self.conflict_set_in(new, lanes())
    }

    /// [`Sketch::conflict_set`] with `lanes` solves at one time.
    pub(crate) fn conflict_set_in(&self, new: &[ConstraintId], lanes: usize) -> Vec<ConstraintId> {
        let candidates = self.group_constraints(new);
        if candidates.len() > CONFLICT_SET_MAX {
            return Vec::new();
        }
        // The sketch with only the candidates `keep` and `new`, the points
        // of their constraints moved a little: a solve from a shape at a
        // turning point (a line at its longest across) does not find the
        // way off it. The constraints of the other groups share no
        // variable with them: without them a group of an older file that
        // does not solve does not stop the search, and the solves do not
        // get slower with the size of the sketch.
        let moved = {
            let mut t = self.clone();
            let ours: BTreeSet<ConstraintId> = candidates.iter().chain(new).copied().collect();
            t.constraints.retain(|c| ours.contains(&c.id));
            let mut points: BTreeSet<crate::PointId> = BTreeSet::new();
            for c in &t.constraints {
                points.extend(c.constraint.points());
                for k in c.constraint.curves() {
                    points.extend(self.curve(k).map(|x| x.points()).unwrap_or_default());
                }
            }
            for (k, q) in t.points.iter_mut().enumerate() {
                if points.contains(&q.id) {
                    q.pos += emb_geom::Point::new(NUDGE_MM * weight(2 * k), NUDGE_MM * weight(2 * k + 1));
                }
            }
            t
        };
        let with = |keep: &[ConstraintId]| {
            let mut t = moved.clone();
            t.constraints
                .retain(|c| !candidates.contains(&c.id) || keep.contains(&c.id));
            t
        };
        let quick = |keep: &[ConstraintId]| with(keep).solve_quick().ok();
        let full = |keep: &[ConstraintId]| with(keep).solve().ok();
        // The quick solves of `trials`, at most `lanes` at one time.
        let quick_all = |trials: &[Vec<ConstraintId>]| -> Vec<bool> {
            if trials.len() < 2 {
                return trials.iter().map(|t| quick(t)).collect();
            }
            std::thread::scope(|scope| {
                let quick = &quick;
                let others: Vec<_> = trials[1..].iter().map(|t| scope.spawn(move || quick(t))).collect();
                let mut out = vec![quick(&trials[0])];
                // A solve that panics is a solve that does not hold.
                out.extend(others.into_iter().map(|h| h.join().unwrap_or(false)));
                out
            })
        };
        // With no candidates the sketch must solve, and with all it must
        // not; else the set is not the cause.
        if full(&candidates) || !quick(&[]) {
            return Vec::new();
        }
        // Take out chunks of candidates while the rest still does not
        // solve; the chunks get smaller down to one constraint. A
        // constraint without which the sketch solves stays: it is a part
        // of the set (it stays one with fewer constraints too).
        let mut keep = candidates.clone();
        let mut chunk = keep.len().div_ceil(2).max(1);
        let lanes = lanes.max(1);
        loop {
            let mut i = 0;
            while i < keep.len() {
                // The trials of the next chunks, each without its chunk.
                let starts: Vec<usize> = (0..lanes)
                    .map(|k| i + k * chunk)
                    .take_while(|s| *s < keep.len())
                    .collect();
                let trials: Vec<Vec<ConstraintId>> = starts
                    .iter()
                    .map(|&s| {
                        let end = (s + chunk).min(keep.len());
                        keep[..s].iter().chain(&keep[end..]).copied().collect()
                    })
                    .collect();
                let held = quick_all(&trials);
                // As one at a time: a chunk that holds stays; the first
                // that does not hold goes, and the trials after it were
                // for a set that the search no longer has.
                for (k, &s) in starts.iter().enumerate() {
                    if held[k] {
                        i = (s + chunk).min(keep.len());
                    } else {
                        keep = trials[k].clone();
                        i = s;
                        break;
                    }
                }
            }
            if chunk == 1 {
                break;
            }
            chunk = chunk.div_ceil(2);
        }
        // A quick solve can stop before a slow solution: the set must not
        // solve with all the steps of a solve.
        if keep.is_empty() || full(&keep) {
            return Vec::new();
        }
        keep
    }

    /// The constraints (not `new`, not driven) whose equations share a
    /// group of variables with the equations of `new`, in the order of the
    /// sketch.
    pub(crate) fn group_constraints(&self, new: &[ConstraintId]) -> Vec<ConstraintId> {
        let layout = Layout::of(self);
        let eqs = equations(self, &layout);
        let mut found: BTreeSet<ConstraintId> = BTreeSet::new();
        for (ids, _) in groups(&eqs, layout.x.len()) {
            if ids.iter().any(|k| eqs[*k].owner.is_some_and(|o| new.contains(&o))) {
                found.extend(ids.iter().filter_map(|k| eqs[*k].owner));
            }
        }
        self.constraints
            .iter()
            .filter(|c| !c.driven && !new.contains(&c.id) && found.contains(&c.id))
            .map(|c| c.id)
            .collect()
    }
}
