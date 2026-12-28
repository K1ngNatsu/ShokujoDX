//! The pieces of an appliqué: fabric in an area that lines enclose, and
//! pieces that touch become one (P29 Milestone 5, ADR 0305).

use emb_geom::linework::enclosed_area;
use emb_geom::path::Polyline;
use emb_geom::region::{self, Join, Region};
use emb_geom::simplify::{Simplify, simplified};
use emb_geom::{BBox, Path, Point};

use crate::applique::{AppliquePiece, outline_edges};
use crate::{Design, DesignObject, ObjectId, ObjectKind};

/// Lines nearer than two times this close round an area, in mm. The widest
/// first: through a gap, an area would go on into the one next to it. A
/// place in a narrow part between two lines needs the other one.
const GAP_HALF_MM: [f64; 2] = [0.4, 0.15];
/// Pieces nearer than two times this touch, in mm. (Two pieces that share a
/// line do not have exactly the same edge.)
const TOUCH_HALF_MM: f64 = 0.15;
/// The parts of a line that ends inside an area leave slits narrower than
/// two times this, in mm.
const SLIT_HALF_MM: f64 = 0.02;
/// Smaller areas are no pieces, in mm².
const MIN_AREA_MM2: f64 = 0.5;
const FLATTEN_MM: f64 = 0.05;

/// A ring as a path with few nodes.
fn ring(points: &[Point]) -> Path {
    let s = Simplify {
        tolerance_mm: 0.05,
        corner_deg: 40.0,
        curves: true,
    };
    simplified(&Path::polygon(points), &s)
}

fn piece_of(r: &Region) -> AppliquePiece {
    AppliquePiece::new(ring(&r.outer), r.holes.iter().map(|h| ring(h)).collect())
}

/// The regions with no slits and no very thin parts.
fn closed_slits(rs: &[Region]) -> Vec<Region> {
    let grown = region::offset(rs, SLIT_HALF_MM, Join::Miter);
    let mut out = region::offset(&grown, -SLIT_HALF_MM, Join::Miter);
    out.retain(|r| r.area() >= MIN_AREA_MM2);
    out
}

/// [`enclosed_area`], with only the lines near `p` first: a drawing with
/// thousands of lines gives the area of a click in a short time.
fn area_near(lines: &[Polyline], p: Point, half: f64) -> Option<Region> {
    let all = BBox::from_points(lines.iter().flat_map(|l| l.points.iter().copied()))?;
    if !all.contains(p) {
        return None;
    }
    let mut reach = 10.0;
    loop {
        let r = Point::new(reach, reach);
        let window = BBox::new(p - r, p + r);
        if window.contains(all.min) && window.contains(all.max) {
            return enclosed_area(lines, p, half);
        }
        let near = lines_in(lines, &window);
        if near
            .iter()
            .flat_map(Polyline::segments)
            .any(|(a, b)| p.distance_to_segment(a, b) < half)
        {
            return None;
        }
        // The lines out of the window do not touch what is in this box.
        let inside = window.expand(-4.0 * half - 1.0);
        if let Some(area) = enclosed_area(&near, p, half).filter(|a| a.outer.iter().all(|q| inside.contains(*q))) {
            return Some(area);
        }
        reach *= 2.5;
    }
}

/// The parts of the lines whose segments can be in `window`.
fn lines_in(lines: &[Polyline], window: &BBox) -> Vec<Polyline> {
    let mut out: Vec<Polyline> = Vec::new();
    for l in lines {
        let mut part: Vec<Point> = Vec::new();
        let mut end = |part: &mut Vec<Point>| {
            if part.len() > 1 {
                out.push(Polyline {
                    points: std::mem::take(part),
                    closed: false,
                });
            }
            part.clear();
        };
        for (a, b) in l.segments() {
            if !BBox::from_points([a, b]).is_some_and(|s| s.intersects(window)) {
                end(&mut part);
                continue;
            }
            if part.is_empty() {
                part.push(a);
            }
            part.push(b);
        }
        end(&mut part);
    }
    out
}

/// The piece of fabric in the area round `p` that `lines` enclose, with a
/// hole for each closed shape in it. Gaps up to 0.8 mm close. `None`: the
/// lines do not go all round `p`.
pub fn enclosed_piece(lines: &[Polyline], p: Point) -> Option<AppliquePiece> {
    let r = GAP_HALF_MM.iter().find_map(|half| area_near(lines, p, *half))?;
    let r = closed_slits(&[r]).into_iter().find(|r| r.contains(p))?;
    Some(piece_of(&r))
}

fn area_of(p: &AppliquePiece) -> Vec<Region> {
    crate::shaping::even_odd(&Path::joined(std::iter::once(&p.outer).chain(&p.holes)))
}

/// The edges of `outer` that lie on edges with no cover of `pieces`.
fn edges_with_no_cover(outer: &Path, pieces: &[&AppliquePiece]) -> Vec<usize> {
    let open: Vec<Vec<Point>> = pieces
        .iter()
        .flat_map(|p| {
            let edges = outline_edges(&p.outer, FLATTEN_MM).into_iter().enumerate();
            edges.filter(|(e, _)| p.open_edges.contains(e)).map(|(_, pts)| pts)
        })
        .collect();
    if open.is_empty() {
        return Vec::new();
    }
    let on_open = |q: Point| {
        open.iter()
            .flat_map(|pts| pts.windows(2))
            .any(|w| q.distance_to_segment(w[0], w[1]) < 0.12)
    };
    outline_edges(outer, FLATTEN_MM)
        .iter()
        .enumerate()
        .filter(|(_, pts)| pts.windows(2).all(|w| on_open(w[0].midpoint(w[1]))))
        .map(|(e, _)| e)
        .collect()
}

/// The pieces with those of one layer that touch as one piece, in the place
/// of the first of them, with the fabric of the largest one. The other
/// pieces stay as they are.
pub fn merged_pieces(pieces: &[AppliquePiece]) -> Vec<AppliquePiece> {
    let grown: Vec<Vec<Region>> = pieces
        .iter()
        .map(|p| region::offset(&area_of(p), TOUCH_HALF_MM, Join::Miter))
        .collect();
    let boxes: Vec<Option<BBox>> = pieces.iter().map(|p| p.outer.control_bbox()).collect();
    // The group of each piece: the first piece that it touches, also through
    // others.
    let mut group: Vec<usize> = (0..pieces.len()).collect();
    for i in 0..pieces.len() {
        for j in i + 1..pieces.len() {
            let near = match (&boxes[i], &boxes[j]) {
                (Some(a), Some(b)) => a.expand(2.0 * TOUCH_HALF_MM).intersects(b),
                _ => false,
            };
            if pieces[i].layer != pieces[j].layer || group[i] == group[j] || !near {
                continue;
            }
            if region::intersection(&grown[i], &grown[j]).is_empty() {
                continue;
            }
            let (a, b) = (group[i].min(group[j]), group[i].max(group[j]));
            for g in &mut group {
                if *g == b {
                    *g = a;
                }
            }
        }
    }
    let mut out = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        let of: Vec<usize> = (0..pieces.len()).filter(|j| group[*j] == group[i]).collect();
        if of.len() < 2 {
            out.push(p.clone());
            continue;
        }
        if of[0] != i {
            continue;
        }
        let all = of
            .iter()
            .fold(Vec::new(), |acc: Vec<Region>, j| region::union(&acc, &grown[*j]));
        let area = |j: usize| area_of(&pieces[j]).iter().map(Region::area).sum::<f64>();
        let largest = of
            .iter()
            .copied()
            .max_by(|a, b| area(*a).total_cmp(&area(*b)))
            .unwrap_or(i);
        let members: Vec<&AppliquePiece> = of.iter().map(|j| &pieces[*j]).collect();
        for r in region::offset(&all, -TOUCH_HALF_MM, Join::Miter) {
            if r.area() < MIN_AREA_MM2 {
                continue;
            }
            // (A hole that is only the space between two edges goes.)
            let mut r = r;
            r.holes
                .retain(|h| Region::new(h.clone(), Vec::new()).area() >= MIN_AREA_MM2);
            let mut new = piece_of(&r);
            new.open_edges = edges_with_no_cover(&new.outer, &members);
            new.layer = p.layer;
            new.fabric = pieces[largest].fabric;
            new.picture = pieces[largest].picture;
            out.push(new);
        }
    }
    out
}

/// The pieces of the appliqué `o` for the object `host`: a piece that has the
/// fabric color of its object keeps that color there.
pub fn pieces_with_fabric_of(o: &DesignObject, host: &DesignObject) -> Vec<AppliquePiece> {
    let (ObjectKind::Applique { pieces, params }, ObjectKind::Applique { params: new, .. }) = (&o.kind, &host.kind)
    else {
        return Vec::new();
    };
    let mut pieces = pieces.clone();
    for p in &mut pieces {
        let color = p.fabric_color(params);
        if p.fabric_color(new) != color {
            p.fabric = Some(color);
        }
    }
    pieces
}

impl Design {
    /// The appliqués `ids` become one object, in the place of the first one,
    /// and their pieces that touch become one piece. Returns the object, how
    /// many pieces it has now and how many color changes at stitches went.
    /// `None`: there is nothing to merge, and the design stays as it is.
    ///
    /// Each other object stays over or under the fabric, as it is now
    /// ([`Design::together`]): an appliqué that would change that does not
    /// merge.
    pub fn merge_applique_pieces(&mut self, ids: &[ObjectId]) -> Option<(ObjectId, usize, usize)> {
        let ids: Vec<ObjectId> = (self.objects().iter())
            .filter(|o| ids.contains(&o.id) && matches!(o.kind, ObjectKind::Applique { .. }))
            .map(|o| o.id)
            .collect();
        let place = self.together(&ids);
        let ids = place.ids;
        let objs: Vec<_> = (self.objects().iter())
            .filter(|o| ids.contains(&o.id) && matches!(o.kind, ObjectKind::Applique { .. }))
            .cloned()
            .collect();
        let first = objs.first()?.id;
        let before: Vec<AppliquePiece> = objs.iter().flat_map(|o| pieces_with_fabric_of(o, &objs[0])).collect();
        let after = merged_pieces(&before);
        if after.len() == before.len() || after.is_empty() {
            return None;
        }
        let others: Vec<ObjectId> = objs[1..].iter().map(|o| o.id).collect();
        let lost = self.join_functions(first, &others);
        let n = after.len();
        if let Some(ObjectKind::Applique { pieces, .. }) = self.object_mut(first).map(|o| &mut o.kind) {
            *pieces = after;
        }
        for id in others {
            self.remove_object(id);
        }
        if ids.len() > 1 {
            self.move_object(first, place.at);
        }
        Some((first, n, lost))
    }

    /// Adds `piece` to the appliqué `host`. Its fabric must lie under the
    /// object at the place `under` of the list and all after it: the
    /// appliqué comes to a place before them, if no object goes over or
    /// under its other pieces with that. Returns the number of its pieces;
    /// `None`: it cannot, and the design stays as it is.
    pub fn add_applique_piece(&mut self, host: ObjectId, piece: AppliquePiece, under: usize) -> Option<usize> {
        let o = self.object(host)?;
        let ObjectKind::Applique { params, .. } = &o.kind else {
            return None;
        };
        if self.index_of(host)? > under {
            let mut new = self.clone();
            let alone = ObjectKind::Applique {
                pieces: vec![piece.clone()],
                params: params.clone(),
            };
            let alone = new.insert_object(under, o.thread, alone);
            let place = new.together(&[host, alone]);
            if !place.left.is_empty() {
                return None;
            }
            self.move_object(host, place.at);
        }
        let Some(ObjectKind::Applique { pieces, .. }) = self.object_mut(host).map(|o| &mut o.kind) else {
            return None;
        };
        pieces.push(piece);
        Some(pieces.len())
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;

    use super::*;
    use crate::{AppliqueParams, FabricFit, Rgb};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn line(pts: &[Point]) -> Polyline {
        Polyline {
            points: pts.to_vec(),
            closed: false,
        }
    }

    fn area(pc: &AppliquePiece) -> f64 {
        area_of(pc).iter().map(Region::area).sum()
    }

    /// A window of 5 x 4 areas of lines drawn by hand: the lines go past
    /// the frame or stop up to 0.6 mm before it, and T joints on both sides.
    fn window() -> Vec<Polyline> {
        let mut lines = vec![
            line(&[p(-1.0, 0.0), p(101.0, 0.2)]),
            line(&[p(100.0, -1.0), p(100.0, 80.4)]),
            line(&[p(100.3, 80.0), p(0.5, 80.0)]),
            line(&[p(0.0, 80.5), p(0.0, 0.4)]),
        ];
        for k in 1..5 {
            let x = 20.0 * k as f64;
            let gap = 0.15 * k as f64;
            lines.push(line(&[p(x, gap), p(x + 1.5, 40.0), p(x, 80.0 - gap)]));
        }
        for k in 1..4 {
            let y = 20.0 * k as f64;
            // Curved, with a T joint at each end.
            let pts: Vec<Point> = (0..=50)
                .map(|i| {
                    p(
                        2.0 * f64::from(i),
                        y + 1.2 * emb_geom::math::sin(f64::from(i) * 0.25 + f64::from(k)),
                    )
                })
                .collect();
            lines.push(line(&pts));
        }
        lines
    }

    #[test]
    fn a_drawing_with_20_areas_gives_20_pieces() {
        let mut lines = window();
        // A line that ends inside an area does not divide it, and a closed
        // shape in an area is a hole in it.
        lines.push(line(&[p(0.0, 10.0), p(8.0, 10.0)]));
        lines.extend(Path::ellipse(p(30.0, 10.0), 3.0, 3.0).flatten(0.05));
        let mut pieces = Vec::new();
        for i in 0..5 {
            for j in 0..4 {
                let at = p(20.0 * i as f64 + 14.0, 20.0 * j as f64 + 14.0);
                let pc = enclosed_piece(&lines, at).unwrap_or_else(|| panic!("area {i} {j}"));
                assert!(area_of(&pc).iter().any(|r| r.contains(at)));
                assert!((300.0..500.0).contains(&area(&pc)), "{i} {j}: {}", area(&pc));
                assert_eq!(pc.holes.len(), usize::from((i, j) == (1, 0)), "{i} {j}");
                pieces.push(pc);
            }
        }
        // Together they fill the window, and none lies on another one.
        let sum: f64 = pieces.iter().map(area).sum();
        assert!((sum + 28.3 - 8000.0).abs() < 60.0, "{sum}");
        for (k, a) in pieces.iter().enumerate() {
            for b in &pieces[k + 1..] {
                let both: f64 = region::intersection(&area_of(a), &area_of(b))
                    .iter()
                    .map(Region::area)
                    .sum();
                assert!(both < 2.0, "{both}");
            }
            // The outline has a corner at each T joint, and not hundreds of nodes.
            assert!(a.outer.cmds.len() < 40, "{}", a.outer.cmds.len());
        }
        assert!(enclosed_piece(&lines, p(-10.0, 10.0)).is_none());
        assert!(enclosed_piece(&[], p(0.0, 0.0)).is_none());
        // All of them as one piece; the round hole stays.
        let one = merged_pieces(&pieces);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].holes.len(), 1, "{:?}", one[0].holes);
        assert!((area(&one[0]) - sum).abs() < 40.0, "{} {sum}", area(&one[0]));
    }

    /// The area is the same with the lines near the place only.
    #[test]
    fn the_lines_near_a_place_give_the_same_area() {
        let mut lines = window();
        lines.extend(Path::ellipse(p(30.0, 10.0), 3.0, 3.0).flatten(0.05));
        lines.extend(Path::ellipse(p(50.0, 40.0), 200.0, 180.0).flatten(0.05));
        let whole = |rs: &[Region]| rs.iter().map(Region::area).sum::<f64>();
        let mut found = 0;
        for i in 0..24 {
            for j in 0..20 {
                let at = p(9.7 * f64::from(i) - 60.0, 8.9 * f64::from(j) - 50.0);
                for half in GAP_HALF_MM {
                    let (a, b) = (area_near(&lines, at, half), enclosed_area(&lines, at, half));
                    assert_eq!(a.is_some(), b.is_some(), "{at:?}");
                    let (Some(a), Some(b)) = (a, b) else { continue };
                    let other = whole(&region::xor(std::slice::from_ref(&a), std::slice::from_ref(&b)));
                    // (Where a sharp corner is cut off is not the same to the
                    // bit: less than 0.5 of about 400 mm2, on the lines.)
                    assert!(other < 0.5, "{at:?}: {other}");
                    found += 1;
                }
            }
        }
        assert!(found > 300, "{found}");
    }

    #[test]
    fn pieces_that_touch_merge_and_the_others_stay() {
        let square = |x: f64, w: f64| AppliquePiece::new(Path::rect(BBox::new(p(x, 0.0), p(x + w, 10.0))), Vec::new());
        let mut a = square(0.0, 10.0);
        // Its left side has no cover.
        a.open_edges = vec![3];
        let mut b = square(10.1, 20.0);
        b.fabric = Some(Rgb(1, 2, 3));
        b.picture = Some(FabricFit::new(4));
        let far = square(50.0, 10.0);
        let mut over = square(5.0, 10.0);
        over.layer = 1;
        let out = merged_pieces(&[a.clone(), far.clone(), b.clone(), over.clone()]);
        assert_eq!(out.len(), 3);
        assert_eq!((&out[1], &out[2]), (&far, &over));
        assert_eq!(
            (out[0].fabric, out[0].picture),
            (b.fabric, b.picture),
            "of the largest one"
        );
        assert!((area(&out[0]) - 301.0).abs() < 0.5, "{}", area(&out[0]));
        assert_eq!(out[0].outer.cmds.len(), 5, "a rectangle: {:?}", out[0].outer);
        assert_eq!(out[0].open_edges.len(), 1);

        // The objects become one; with nothing that touches, no change.
        let mut d = Design::new("m");
        let t = d.add_thread("red", Rgb(1, 2, 3));
        let mut add = |pc: &AppliquePiece| {
            d.add_object(
                t,
                ObjectKind::Applique {
                    pieces: vec![pc.clone()],
                    params: AppliqueParams::default(),
                },
            )
        };
        let ids = [add(&a), add(&far), add(&b)];
        let before = d.clone();
        assert_eq!(d.merge_applique_pieces(&ids[..2]), None);
        assert!(d.same_content(&before));
        assert_eq!(d.merge_applique_pieces(&ids), Some((ids[0], 2, 0)));
        assert_eq!(d.objects().len(), 1);
        assert_eq!(d.merge_applique_pieces(&ids), None);
    }

    /// Each piece keeps the fabric of its object, and a merged one has that
    /// of its largest part.
    #[test]
    fn a_merge_keeps_the_fabric_of_each_piece() {
        let square = |x: f64, w: f64| AppliquePiece::new(Path::rect(BBox::new(p(x, 0.0), p(x + w, 10.0))), Vec::new());
        let mut d = Design::new("m");
        let t = d.add_thread("red", Rgb(1, 2, 3));
        let mut add = |x: f64, w: f64, fabric: Option<Rgb>| {
            d.add_object(
                t,
                ObjectKind::Applique {
                    pieces: vec![square(x, w)],
                    params: AppliqueParams {
                        fabric,
                        ..Default::default()
                    },
                },
            )
        };
        let (red, blue) = (Rgb(200, 0, 0), Rgb(0, 0, 200));
        let ids = [
            add(0.0, 10.0, Some(red)),
            add(10.0, 20.0, Some(blue)),
            add(50.0, 10.0, None),
            add(70.0, 10.0, Some(red)),
        ];
        let (id, n, _) = d.merge_applique_pieces(&ids).unwrap();
        assert_eq!(n, 3);
        let ObjectKind::Applique { pieces, params } = &d.object(id).unwrap().kind else {
            panic!()
        };
        let colors: Vec<Rgb> = pieces.iter().map(|p| p.fabric_color(params)).collect();
        assert_eq!(colors, [blue, crate::DEFAULT_FABRIC_COLOR, red]);
    }

    #[test]
    fn wrong_pieces_do_no_harm() {
        let empty = AppliquePiece::new(Path::new(), Vec::new());
        let dot = AppliquePiece::new(Path::polygon(&[p(1.0, 1.0); 3]), Vec::new());
        assert_eq!(merged_pieces(&[empty.clone(), dot.clone(), empty, dot]).len(), 4);
        assert!(merged_pieces(&[]).is_empty());
    }
}
