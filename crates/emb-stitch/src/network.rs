//! Sewing a network of lines in one piece: redwork and branching.
//!
//! Not a port. The methods are a depth-first walk of a graph, and an Euler
//! path (Hierholzer's method) with shortest ways (Dijkstra's method), which
//! are common knowledge:
//!
//! 1. Lines are cut where they cross each other and where an end of one line
//!    touches another line ([`TOUCH_MM`]). Ends nearer than that are one node.
//! 2. Redwork: from the node nearest to the needle, each line is sewn out and
//!    later back, depth first. Each line is sewn two times, and the needle
//!    ends where it started.
//! 3. Branching: each line one time, and the fewest lines two times, so
//!    the walk is one path (an Euler path, ADR 0213). The nodes where an
//!    odd number of lines meet are the ends of the branches: the walk
//!    starts at the one nearest to the needle, and the shortest paths (along
//!    the lines) between pairs of the others, nearest pairs first, are sewn
//!    two times; the one that stays is the end. A ring sews one time round.
//!    A part with more than [`MAX_PAIRED`] such nodes takes the walk of
//!    redwork, with the path to the node farthest from the start sewn last
//!    and one time.
//! 4. Lines that do not touch are separate needle paths; the stitch plan
//!    connects them with a travel stitch or a trim.
//! 5. A bean stitch (`repeats`) sews the first pass of each line; the pass
//!    back along a line is one time (ADR 0213).
//!
//! The walk uses a stack, not recursion: the lines of a picture can make a
//! deep tree (ADR 0077).

use emb_geom::{BBox, Point, Polyline};

use crate::running;

/// Ends and crossings nearer than this are connected, in mm.
pub const TOUCH_MM: f64 = 0.5;
/// A branching walk pairs at most this many nodes where an odd number of
/// lines meet (the pairs take a search from each node).
pub const MAX_PAIRED: usize = 400;

/// A piece of a line between two nodes.
#[derive(Debug, Clone)]
struct Edge {
    a: usize,
    b: usize,
    pts: Vec<Point>,
    len: f64,
}

/// Where segment `p`-`q` crosses segment `a`-`b`, as the parameter on `p`-`q`.
fn cross_t(p: Point, q: Point, a: Point, b: Point) -> Option<(f64, f64)> {
    let r = q - p;
    let s = b - a;
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (a - p).cross(s) / den;
    let u = (a - p).cross(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// Lines cut at crossings and touch points.
fn split_lines(lines: &[Vec<Point>]) -> Vec<Vec<Point>> {
    // For each line: cut parameters as (segment index, t).
    let mut cuts: Vec<Vec<(usize, f64)>> = vec![Vec::new(); lines.len()];
    // Lines whose boxes (with the touch distance) do not meet do not cross
    // or touch: the many lines of a picture are not all compared.
    let boxes: Vec<Option<BBox>> = lines
        .iter()
        .map(|l| BBox::from_points(l.iter().copied()).map(|b| b.expand(TOUCH_MM)))
        .collect();
    for i in 0..lines.len() {
        for j in 0..lines.len() {
            if i == j || !matches!((&boxes[i], &boxes[j]), (Some(a), Some(b)) if a.intersects(b)) {
                continue;
            }
            // Crossings (each pair once, both lines get the cut).
            if i < j {
                for (si, w) in lines[i].windows(2).enumerate() {
                    for (sj, v) in lines[j].windows(2).enumerate() {
                        if let Some((t, u)) = cross_t(w[0], w[1], v[0], v[1]) {
                            cuts[i].push((si, t));
                            cuts[j].push((sj, u));
                        }
                    }
                }
            }
            // An end of line j that touches line i.
            for e in [lines[j][0], lines[j][lines[j].len() - 1]] {
                for (si, w) in lines[i].windows(2).enumerate() {
                    let d = w[1] - w[0];
                    let l2 = d.length_sq();
                    let t = if l2 > 0.0 {
                        ((e - w[0]).dot(d) / l2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    if w[0].lerp(w[1], t).distance(e) < TOUCH_MM {
                        cuts[i].push((si, t));
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for (line, mut c) in lines.iter().zip(cuts) {
        c.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
        let mut piece = vec![line[0]];
        let mut ci = 0;
        for s in 0..line.len() - 1 {
            while ci < c.len() && c[ci].0 == s {
                let p = line[s].lerp(line[s + 1], c[ci].1);
                ci += 1;
                // A cut at the start or the end of the line is not a cut.
                if piece.last().is_some_and(|q| q.distance(p) < 1e-6) || p.distance(line[line.len() - 1]) < 1e-6 {
                    continue;
                }
                piece.push(p);
                out.push(std::mem::replace(&mut piece, vec![p]));
            }
            if piece.last() != Some(&line[s + 1]) {
                piece.push(line[s + 1]);
            }
        }
        if piece.len() >= 2 {
            out.push(piece);
        }
    }
    out.retain(|p| p.len() >= 2 && p.windows(2).any(|w| w[0].distance(w[1]) > 1e-9));
    out
}

/// Nodes (clustered ends) and edges.
fn graph(pieces: Vec<Vec<Point>>) -> (Vec<Point>, Vec<Edge>) {
    let mut nodes: Vec<Point> = Vec::new();
    // The nodes of each cell of a grid: a node nearer than `TOUCH_MM` is in
    // the cell of the point or in one round it. The first one counts.
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let cell = |v: f64| (v / TOUCH_MM).floor() as i64;
    let mut node = |p: Point, nodes: &mut Vec<Point>| -> usize {
        let (cx, cy) = (cell(p.x), cell(p.y));
        let near = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (cx + dx, cy + dy)))
            .filter_map(|c| grid.get(&c))
            .flatten()
            .copied()
            .filter(|&i| nodes[i].distance(p) < TOUCH_MM)
            .min();
        if let Some(i) = near {
            i
        } else {
            nodes.push(p);
            grid.entry((cx, cy)).or_default().push(nodes.len() - 1);
            nodes.len() - 1
        }
    };
    let mut edges = Vec::new();
    for pts in pieces {
        let a = node(pts[0], &mut nodes);
        let b = node(pts[pts.len() - 1], &mut nodes);
        let len = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        edges.push(Edge { a, b, pts, len });
    }
    (nodes, edges)
}

/// The stitches along the lines of a network.
#[derive(Debug, Clone, Copy)]
pub struct Stitches {
    pub len_mm: f64,
    /// The largest distance from the line (0: no limit; [`running::curve_points`]).
    pub curve_gap_mm: f64,
    /// The bean stitch of the first pass of each line.
    pub repeats: u32,
}

/// Sews edge `e` from node `from` to the other node, each stitch `repeats`
/// times (a bean stitch: forward, back, forward).
fn sew_edge(e: &Edge, from: usize, st: &Stitches, repeats: u32, out: &mut Vec<Point>) {
    let mut pts = e.pts.clone();
    if e.a != from {
        pts.reverse();
    }
    let line = Polyline {
        points: pts,
        closed: false,
    };
    let sewn = running::bean(&running::curve_points(&line, st.len_mm, st.curve_gap_mm, 1), repeats);
    for p in sewn {
        if out.last().is_none_or(|q| q.distance(p) > 1e-9) {
            out.push(p);
        }
    }
}

/// Needle paths for a network of lines (see the module comment).
/// `branch` makes a branching walk, else a redwork walk.
pub fn network_runs(lines: &[Polyline], entry: Point, st: &Stitches, branch: bool) -> Vec<Vec<Point>> {
    let lines: Vec<Vec<Point>> = lines
        .iter()
        .map(|l| {
            let mut p = l.points.clone();
            if l.closed && p.len() > 2 {
                p.push(p[0]);
            }
            p
        })
        .filter(|p| p.len() >= 2)
        .collect();
    let (nodes, edges) = graph(split_lines(&lines));
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (k, e) in edges.iter().enumerate() {
        adj[e.a].push(k);
        if e.b != e.a {
            adj[e.b].push(k);
        }
    }
    let other = |k: usize, n: usize| if edges[k].a == n { edges[k].b } else { edges[k].a };
    let mut edge_done = vec![false; edges.len()];
    let mut node_seen = vec![false; nodes.len()];
    let mut runs = Vec::new();
    let mut needle = entry;
    // Made one time for all the parts of the network: each part writes
    // only its own nodes and edges.
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut dist = vec![f64::INFINITY; nodes.len()];
    let mut sewn = vec![false; edges.len()];
    let mut last_path = vec![false; edges.len()];
    let mut scratch = Scratch {
        times: vec![0; edges.len()],
        next: vec![0; nodes.len()],
    };
    let mut open: Vec<usize> = (0..nodes.len()).filter(|&n| !adj[n].is_empty()).collect();
    loop {
        open.retain(|&n| !node_seen[n]);
        let Some(root) = open
            .iter()
            .copied()
            .min_by(|&i, &j| nodes[i].distance(needle).total_cmp(&nodes[j].distance(needle)))
        else {
            break;
        };
        // Depth-first tree of this component, with path lengths from the root.
        let mut order = vec![root];
        dist[root] = 0.0;
        node_seen[root] = true;
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            for &k in &adj[n] {
                let m = other(k, n);
                if !node_seen[m] {
                    node_seen[m] = true;
                    parent[m] = Some(k);
                    dist[m] = dist[n] + edges[k].len;
                    order.push(m);
                    stack.push(m);
                }
            }
        }
        if branch && let Some((start, walk)) = branch_walk(&nodes, &edges, &adj, &order, needle, &mut scratch) {
            let mut out = vec![nodes[start]];
            for (k, from) in walk {
                let times = if sewn[k] { 1 } else { st.repeats };
                sewn[k] = true;
                sew_edge(&edges[k], from, st, times, &mut out);
            }
            needle = *out.last().unwrap_or(&needle);
            if out.len() >= 2 {
                runs.push(out);
            }
            continue;
        }
        // Branching with many ends: the tree edges to the farthest node are
        // sewn last, one time.
        if branch {
            let far = order
                .iter()
                .copied()
                .max_by(|&i, &j| dist[i].total_cmp(&dist[j]))
                .unwrap_or(root);
            let mut n = far;
            while let Some(k) = parent[n] {
                last_path[k] = true;
                n = other(k, n);
            }
        }
        let mut out = vec![nodes[root]];
        let tree = Tree {
            edges: &edges,
            adj: &adj,
            parent: &parent,
            last_path: &last_path,
            st,
        };
        tree.walk(root, &mut edge_done, &mut out);
        needle = *out.last().unwrap_or(&needle);
        if out.len() >= 2 {
            runs.push(out);
        }
    }
    runs
}

/// A node of a search along the lines: its distance from the start.
#[derive(PartialEq)]
struct Near(f64, usize);

impl Eq for Near {}

impl PartialOrd for Near {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Near {
    /// The nearer node first (a max-heap).
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

/// The distance along the lines from node `from` to each node, and the
/// edge to each node on a shortest way.
fn shortest(nodes: usize, edges: &[Edge], adj: &[Vec<usize>], from: usize) -> (Vec<f64>, Vec<Option<usize>>) {
    let mut dist = vec![f64::INFINITY; nodes];
    let mut via = vec![None; nodes];
    let mut heap = std::collections::BinaryHeap::new();
    dist[from] = 0.0;
    heap.push(Near(0.0, from));
    while let Some(Near(d, n)) = heap.pop() {
        if d > dist[n] {
            continue;
        }
        for &k in &adj[n] {
            let m = if edges[k].a == n { edges[k].b } else { edges[k].a };
            let dm = d + edges[k].len;
            if dm < dist[m] {
                dist[m] = dm;
                via[m] = Some(k);
                heap.push(Near(dm, m));
            }
        }
    }
    (dist, via)
}

/// The lists of [`branch_walk`] for all edges and nodes, made one time for
/// all the parts: how many times each edge is still to sew, and the next
/// edge of each node.
struct Scratch {
    times: Vec<u32>,
    next: Vec<usize>,
}

/// The branching walk of one connected part (`part`: its nodes; see the
/// module comment): the start node and the edges in the order sewn, each
/// with the node that it starts from. `None` if the part has more than
/// [`MAX_PAIRED`] nodes to pair.
fn branch_walk(
    nodes: &[Point],
    edges: &[Edge],
    adj: &[Vec<usize>],
    part: &[usize],
    near: Point,
    scratch: &mut Scratch,
) -> Option<(usize, Vec<(usize, usize)>)> {
    let other = |k: usize, n: usize| if edges[k].a == n { edges[k].b } else { edges[k].a };
    let degree = |n: usize| -> usize {
        adj[n]
            .iter()
            .map(|&k| if edges[k].a == edges[k].b { 2 } else { 1 })
            .sum()
    };
    let odd: Vec<usize> = part.iter().copied().filter(|&n| degree(n) % 2 == 1).collect();
    let nearest = |c: &[usize]| {
        c.iter()
            .copied()
            .min_by(|&i, &j| nodes[i].distance(near).total_cmp(&nodes[j].distance(near)))
    };
    let start = nearest(&odd).or_else(|| nearest(part))?;
    let rest: Vec<usize> = odd.into_iter().filter(|&n| n != start).collect();
    if rest.len() > MAX_PAIRED {
        return None;
    }
    // How many times each edge is sewn: one, and one more on the way
    // between each pair.
    let Scratch { times, next } = scratch;
    for &n in part {
        for &k in &adj[n] {
            times[k] = 1;
        }
    }
    if rest.len() > 1 {
        let ways: Vec<(Vec<f64>, Vec<Option<usize>>)> =
            rest.iter().map(|&n| shortest(nodes.len(), edges, adj, n)).collect();
        let mut pairs: Vec<(f64, usize, usize)> = (0..rest.len())
            .flat_map(|i| (i + 1..rest.len()).map(move |j| (i, j)))
            .map(|(i, j)| (ways[i].0[rest[j]], i, j))
            .collect();
        pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let mut paired = vec![false; rest.len()];
        let mut left = rest.len();
        for (_, i, j) in pairs {
            if left <= 1 {
                break;
            }
            if paired[i] || paired[j] {
                continue;
            }
            paired[i] = true;
            paired[j] = true;
            left -= 2;
            let mut n = rest[j];
            while n != rest[i] {
                let k = ways[i].1[n]?;
                times[k] += 1;
                n = other(k, n);
            }
        }
    }
    // An Euler path from the start (Hierholzer's method, with a stack).
    let mut stack: Vec<(usize, Option<usize>)> = vec![(start, None)];
    let mut path: Vec<(usize, Option<usize>)> = Vec::new();
    while let Some(&(n, _)) = stack.last() {
        while next[n] < adj[n].len() && times[adj[n][next[n]]] == 0 {
            next[n] += 1;
        }
        match adj[n].get(next[n]) {
            Some(&k) => {
                times[k] -= 1;
                stack.push((other(k, n), Some(k)));
            }
            None => path.extend(stack.pop()),
        }
    }
    path.reverse();
    let walk = path.windows(2).filter_map(|w| Some((w[1].1?, w[0].0))).collect();
    Some((start, walk))
}

/// The depth-first tree of one connected part of the network: the edges,
/// the edges at each node, the tree edge to each node, and the edges of the
/// last path (sewn last, one time).
struct Tree<'a> {
    edges: &'a [Edge],
    adj: &'a [Vec<usize>],
    parent: &'a [Option<usize>],
    last_path: &'a [bool],
    st: &'a Stitches,
}

/// A node of the walk: the edges at it to sew (the last-path edge last),
/// the next of them, and the tree edge from its parent (sewn back when the
/// node is done, unless it is on the last path).
struct Frame {
    node: usize,
    edges: Vec<usize>,
    next: usize,
    from: Option<usize>,
}

impl Tree<'_> {
    /// The edges at node `n` that are not sewn, the last-path edge last.
    fn edges_at(&self, n: usize, done: &[bool]) -> Vec<usize> {
        let mut ks: Vec<usize> = self.adj[n].iter().copied().filter(|&k| !done[k]).collect();
        ks.sort_by_key(|&k| self.last_path[k]);
        ks
    }

    /// Sews all edges below node `root`, depth first. Edges on the last
    /// path are sewn last and not back; all others go out and back.
    fn walk(&self, root: usize, done: &mut [bool], out: &mut Vec<Point>) {
        let edges = self.edges;
        let other = |k: usize, n: usize| if edges[k].a == n { edges[k].b } else { edges[k].a };
        let mut stack = vec![Frame {
            node: root,
            edges: self.edges_at(root, done),
            next: 0,
            from: None,
        }];
        while let Some(f) = stack.last_mut() {
            let n = f.node;
            let Some(&k) = f.edges.get(f.next) else {
                // The node is done: back along the edge from its parent.
                if let Some(k) = f.from
                    && !self.last_path[k]
                {
                    sew_edge(&edges[k], n, self.st, 1, out);
                }
                stack.pop();
                continue;
            };
            f.next += 1;
            if done[k] {
                continue;
            }
            done[k] = true;
            let m = other(k, n);
            sew_edge(&edges[k], n, self.st, self.st.repeats, out);
            if self.parent[m] == Some(k) {
                stack.push(Frame {
                    node: m,
                    edges: self.edges_at(m, done),
                    next: 0,
                    from: Some(k),
                });
            } else if !self.last_path[k] {
                sew_edge(&edges[k], m, self.st, 1, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(len_mm: f64, repeats: u32) -> Stitches {
        Stitches {
            len_mm,
            curve_gap_mm: 0.0,
            repeats,
        }
    }

    fn line(pts: &[(f64, f64)]) -> Polyline {
        Polyline {
            points: pts.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            closed: false,
        }
    }

    /// A plus sign: two lines that cross in the middle.
    fn plus() -> Vec<Polyline> {
        vec![line(&[(-10.0, 0.0), (10.0, 0.0)]), line(&[(0.0, -10.0), (0.0, 10.0)])]
    }

    fn length(pts: &[Point]) -> f64 {
        pts.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    #[test]
    fn redwork_sews_each_line_twice_and_returns() {
        let runs = network_runs(&plus(), Point::new(-12.0, 0.0), &st(2.5, 1), false);
        assert_eq!(runs.len(), 1, "one needle path");
        let r = &runs[0];
        assert_eq!(r[0], Point::new(-10.0, 0.0));
        assert_eq!(*r.last().unwrap(), Point::new(-10.0, 0.0), "ends where it starts");
        assert!((length(r) - 80.0).abs() < 1e-6, "40 mm of lines, each sewn two times");
        assert!(r.windows(2).all(|w| w[0].distance(w[1]) <= 2.5 + 1e-9));
    }

    #[test]
    fn branching_does_not_return_on_the_longest_branch() {
        let runs = network_runs(&plus(), Point::new(-12.0, 0.0), &st(2.5, 1), true);
        let r = &runs[0];
        // Start arm (10) + one arm out and back (20) + one arm out and back (20) + last arm (10).
        assert!((length(r) - 60.0).abs() < 1e-6, "{}", length(r));
        assert!(r.last().unwrap().distance(Point::new(-10.0, 0.0)) > 9.0);
    }

    /// ADR 0213: a bean stitch sews the first pass of each line three times;
    /// the pass back is one time.
    #[test]
    fn a_bean_stitch_sews_the_first_pass_of_each_line() {
        let entry = Point::new(-12.0, 0.0);
        let once = network_runs(&plus(), entry, &st(2.5, 1), true);
        let bean = network_runs(&plus(), entry, &st(2.5, 3), true);
        // Branching: four arms of 10 mm, two of them out and back. With the
        // bean: each arm two more times (40 mm more).
        assert!((length(&once[0]) - 60.0).abs() < 1e-6, "{}", length(&once[0]));
        assert!((length(&bean[0]) - 140.0).abs() < 1e-6, "{}", length(&bean[0]));
        // Redwork: each arm out (three times) and back (one time).
        let red = network_runs(&plus(), entry, &st(2.5, 3), false);
        assert!((length(&red[0]) - 160.0).abs() < 1e-6, "{}", length(&red[0]));
        assert_eq!(red[0][0], *red[0].last().unwrap(), "ends where it starts");
    }

    /// ADR 0213: branching sews a ring one time round, and a ring with a
    /// branch: the ring one time, the branch one time.
    #[test]
    fn branching_sews_a_ring_one_time() {
        let square = vec![
            line(&[(0.0, 0.0), (10.0, 0.0)]),
            line(&[(10.0, 0.0), (10.0, 10.0)]),
            line(&[(10.0, 10.0), (0.0, 10.0)]),
            line(&[(0.0, 10.0), (0.0, 0.0)]),
        ];
        let runs = network_runs(&square, Point::new(-1.0, -1.0), &st(2.5, 1), true);
        assert_eq!(runs.len(), 1);
        assert!((length(&runs[0]) - 40.0).abs() < 1e-6, "{}", length(&runs[0]));
        assert_eq!(runs[0][0], *runs[0].last().unwrap());
        // A tail on a corner: it starts at the end of the tail (the node
        // nearer to the needle with an odd number of lines), goes round and
        // ends at the corner.
        let mut tailed = square.clone();
        tailed.push(line(&[(0.0, 0.0), (-5.0, -5.0)]));
        let runs = network_runs(&tailed, Point::new(-6.0, -6.0), &st(2.5, 1), true);
        let tail = 50f64.sqrt();
        assert!((length(&runs[0]) - (40.0 + tail)).abs() < 1e-6, "{}", length(&runs[0]));
        assert_eq!(runs[0][0], Point::new(-5.0, -5.0));
    }

    #[test]
    fn a_touching_end_connects_and_separate_lines_are_separate_runs() {
        // A T: the stem ends on the bar. And a separate line far away.
        let lines = vec![
            line(&[(-10.0, 0.0), (10.0, 0.0)]),
            line(&[(0.0, 0.2), (0.0, 10.0)]),
            line(&[(50.0, 0.0), (60.0, 0.0)]),
        ];
        let runs = network_runs(&lines, Point::ZERO, &st(3.0, 1), false);
        assert_eq!(runs.len(), 2);
        assert!((length(&runs[0]) - 2.0 * 29.8).abs() < 0.5, "{}", length(&runs[0]));
    }
}
