//! The needle points of a stitch object, many at a time (P26 Milestone 3,
//! ADR 0283). A node of the path of a stitch object is a needle point.

use std::collections::HashSet;

use emb_geom::nodes::{NodeId, NodePath, Seg};

use crate::{DesignObject, ObjectKind};

/// Removes the needle points `gone` of a stitch object: the stitches before
/// and after a removed one become one stitch. A part with no needle point
/// goes, and a trim before it is then before the next part. Returns the
/// number of the points that went; 0 for another kind of object.
pub fn delete_points(kind: &mut ObjectKind, gone: &HashSet<NodeId>) -> usize {
    let ObjectKind::Stitches { path, trims } = kind else {
        return 0;
    };
    let old = NodePath::from_path(path);
    let mut new = NodePath::default();
    let mut new_trims = Vec::new();
    let mut trim = false;
    let mut count = 0;
    for (k, mut sub) in old.subs.into_iter().enumerate() {
        trim |= trims.contains(&k);
        let before = sub.nodes.len();
        let mut idx = 0;
        sub.nodes.retain(|_| {
            idx += 1;
            !gone.contains(&NodeId { sub: k, idx: idx - 1 })
        });
        count += before - sub.nodes.len();
        if sub.nodes.is_empty() {
            continue;
        }
        if sub.nodes.len() < before {
            sub.closed &= sub.nodes.len() > 2;
            sub.segs = vec![Seg::Line; sub.nodes.len() - usize::from(!sub.closed)];
        }
        // (No trim before the first part of an object: the plan has it.)
        if std::mem::take(&mut trim) && (k == 0 || !new.subs.is_empty()) {
            new_trims.push(new.subs.len());
        }
        new.subs.push(sub);
    }
    if count > 0 {
        *path = new.to_path();
        *trims = new_trims;
    }
    count
}

/// The number of needle points of a stitch object, 0 for another kind.
pub fn point_count(o: &DesignObject) -> usize {
    match &o.kind {
        ObjectKind::Stitches { path, .. } => path.points().count(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};

    use super::*;

    fn parts(list: &[&[f64]]) -> Path {
        let mut p = Path::new();
        for part in list {
            p = p.move_to(Point::new(part[0], 0.0));
            for x in &part[1..] {
                p = p.line_to(Point::new(*x, 0.0));
            }
        }
        p
    }

    fn gone(list: &[(usize, usize)]) -> HashSet<NodeId> {
        list.iter().map(|&(sub, idx)| NodeId { sub, idx }).collect()
    }

    #[test]
    fn points_go_and_the_trims_stay_at_their_parts() {
        let kind = |list: &[&[f64]], trims: &[usize]| ObjectKind::Stitches {
            path: parts(list),
            trims: trims.to_vec(),
        };
        let all: &[&[f64]] = &[&[0.0, 1.0, 2.0], &[5.0, 6.0], &[9.0, 10.0, 11.0]];
        let after = |g: &[(usize, usize)]| {
            let mut k = kind(all, &[1]);
            assert_eq!(delete_points(&mut k, &gone(g)), g.len());
            k
        };
        assert_eq!(after(&[]), kind(all, &[1]));
        assert_eq!(
            after(&[(0, 1), (2, 0), (2, 2)]),
            kind(&[&[0.0, 2.0], &[5.0, 6.0], &[10.0]], &[1])
        );
        // The trim before a part that goes is before the next part.
        assert_eq!(after(&[(1, 0), (1, 1)]), kind(&[all[0], all[2]], &[1]));
        // No part before the trim: the part is the first one.
        assert_eq!(after(&[(0, 0), (0, 1), (0, 2)]), kind(&[all[1], all[2]], &[]));
        // Points that are not there.
        let mut k = kind(all, &[1]);
        assert_eq!(delete_points(&mut k, &gone(&[(7, 0), (0, 99)])), 0);
        assert_eq!(k, kind(all, &[1]));
        let mut other = ObjectKind::Running {
            path: parts(all),
            params: Default::default(),
        };
        assert_eq!(delete_points(&mut other, &gone(&[(0, 0)])), 0);
    }
}
