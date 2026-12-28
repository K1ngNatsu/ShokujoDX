//! The rows of a fill or of a column that sew (P31 Milestone 7, ADR 0327):
//! the density profile of the curved fills and of motif fills, and the rows
//! that the layers of a blend share.

use emb_model::blend::RowShare;
use emb_model::{Accordion, FillParams};

/// Which rows, rings or lines of a fill sew.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Rows<'a> {
    All,
    /// The spacing between the rows changes.
    Profile(&'a Accordion),
    /// The rows of one layer of a blend.
    Share(&'a RowShare),
}

impl<'a> Rows<'a> {
    /// The rows of the fill `p` (of a type with rows).
    pub fn of(p: &'a FillParams) -> Rows<'a> {
        match (p.active_share(), p.active_accordion()) {
            (Some(s), _) => Rows::Share(s),
            (None, Some(a)) => Rows::Profile(a),
            (None, None) => Rows::All,
        }
    }

    /// For each of `n` rows one spacing apart: does it sew?
    pub fn kept(&self, n: usize) -> Vec<bool> {
        let t = |k: usize| k as f64 / n.saturating_sub(1).max(1) as f64;
        match self {
            Rows::All => vec![true; n],
            Rows::Profile(a) => {
                let mut last = f64::NEG_INFINITY;
                (0..n)
                    .map(|k| {
                        let keep = k as f64 - last >= a.factor(t(k)) - 1e-9;
                        if keep {
                            last = k as f64;
                        }
                        keep
                    })
                    .collect()
            }
            Rows::Share(s) => (0..n).map(|k| s.sews(k as i64, n as i64 - 1, t(k))).collect(),
        }
    }

    /// The rows of `all` that sew, in order.
    pub fn pick<T>(&self, all: Vec<T>) -> Vec<T> {
        if matches!(self, Rows::All) {
            return all;
        }
        let kept = self.kept(all.len());
        all.into_iter().zip(kept).filter(|(_, k)| *k).map(|(r, _)| r).collect()
    }
}
