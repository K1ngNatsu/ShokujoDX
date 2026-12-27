//! Appliqué: a piece of fabric sewn on the design. See
//! `docs/design/p3-plan.md` (Milestone 7).
//!
//! An appliqué object sews in this order, for all its pieces together:
//!
//! 1. The placement line on the outline. The machine stops; the operator
//!    puts the fabric on.
//! 2. The tack-down stitches just inside the outline. They hold the fabric.
//!    If `trim_stop` is set, the machine stops; the operator cuts away the
//!    fabric outside the tack-down line.
//! 3. The cover: a satin border over the cut edge.
//!
//! Partial appliqué: edges in `open_edges` get no cover (for example where
//! another object covers that edge). Combined appliqué: several pieces in
//! one object sew all placement lines, then all tack-downs, then all covers,
//! so there are fewer stops.
//!
//! Layers (P10 Milestone 6): a piece can be on a layer of fabric over the
//! first one (up to [`MAX_LAYERS`]). Each layer in turn sews its placement
//! lines and tack-downs (the machine stops to cut the fabric of the layer
//! before it, and to put on its fabric); the covers of all layers come
//! last, the bottom layer first. Each piece can have its own fabric color.

use emb_geom::region::{self, Join, Region};
use emb_geom::{Path, Point};
use serde::{Deserialize, Serialize};

use crate::{ColumnPattern, Rgb, SatinParams, Underlay};

/// The display color of appliqué fabric with no color set: a light gray.
pub const DEFAULT_FABRIC_COLOR: Rgb = Rgb(200, 200, 205);

/// The most fabric layers of one appliqué object.
pub const MAX_LAYERS: u8 = 4;

fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// One piece of appliqué fabric: its outline, holes in it, and the edges of
/// the outline that get no cover.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliquePiece {
    pub outer: Path,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Path>,
    /// Edges of `outer` (see [`outline_edges`]) with no cover stitches.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open_edges: Vec<usize>,
    /// The layer of fabric (0: the first, up to `MAX_LAYERS - 1`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub layer: u8,
    /// The color of the fabric of this piece, for the display (else the
    /// color of the object).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<Rgb>,
    /// The picture of its fabric (P29, ADR 0301): it shows in place of the
    /// color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<crate::FabricFit>,
}

impl AppliquePiece {
    pub fn new(outer: Path, holes: Vec<Path>) -> AppliquePiece {
        AppliquePiece {
            outer,
            holes,
            open_edges: Vec::new(),
            layer: 0,
            fabric: None,
            picture: None,
        }
    }

    /// The middle of the outline (of its area): it keeps its place in the
    /// piece when the piece moves, turns or changes its size.
    pub fn middle(&self) -> Point {
        let ring = self
            .outer
            .flatten(0.1)
            .into_iter()
            .next()
            .map(|l| l.points)
            .unwrap_or_default();
        let from = ring.first().copied().unwrap_or(Point::ZERO);
        let (mut area, mut sum) = (0.0, Point::ZERO);
        for (i, p) in ring.iter().enumerate() {
            let (a, b) = (*p - from, ring[(i + 1) % ring.len()] - from);
            let c = a.cross(b);
            area += c;
            sum += (a + b) * (c / 3.0);
        }
        let m = from + sum * (1.0 / area);
        match self.outer.control_bbox() {
            // A line with no area has the middle of its box.
            Some(b) if area.abs() < 1e-6 || !b.expand(1.0).contains(m) => b.center(),
            _ => m,
        }
    }

    /// Its outline and its holes as an area.
    fn region(&self, tolerance: f64) -> Option<Region> {
        let ring = |p: &Path| p.flatten(tolerance).into_iter().next().map(|l| l.points);
        let holes = self.holes.iter().filter_map(ring).filter(|h| h.len() > 2);
        Some(Region::new(ring(&self.outer).filter(|r| r.len() > 2)?, holes.collect()))
    }

    /// The outline and the holes moved by `outside_mm` away from the fabric
    /// (less than 0: into it), as areas. A hole, a narrow part or all of a
    /// small piece can go: there is no line for it. The placement line and
    /// the cutting line, the cutter file and the pattern sheet use this.
    pub fn moved(&self, outside_mm: f64, tolerance: f64) -> Vec<Region> {
        let by = line_outside(outside_mm);
        self.region(tolerance)
            .map(|r| region::offset(&[r], by, Join::Miter))
            .unwrap_or_default()
    }

    /// `true` if a line at `outside_mm` from the outline leaves out the piece
    /// or one of its holes, as there is no room for it.
    pub fn loses_line(&self, outside_mm: f64) -> bool {
        const TOLERANCE_MM: f64 = 0.05;
        let by = line_outside(outside_mm);
        let Some(r) = self.region(TOLERANCE_MM).filter(|_| by != 0.0) else {
            return false;
        };
        if by < 0.0 {
            return region::offset(&[r], by, Join::Miter).is_empty();
        }
        (r.holes.into_iter()).any(|h| region::offset(&[Region::new(h, Vec::new())], -by, Join::Miter).is_empty())
    }

    /// The rings to cut the fabric along: the cutting line of `params`, or
    /// the outline with its holes if there is none (or no room for one).
    pub fn cut_rings(&self, params: &AppliqueParams, tolerance: f64) -> Vec<Vec<Point>> {
        let outside = params.cut_line.map_or(0.0, |c| line_outside(c.outside_mm));
        if outside != 0.0 {
            let moved = self.moved(outside, tolerance);
            if !moved.is_empty() {
                return moved
                    .into_iter()
                    .flat_map(|r| std::iter::once(r.outer).chain(r.holes))
                    .collect();
            }
        }
        std::iter::once(&self.outer)
            .chain(&self.holes)
            .flat_map(|p| p.flatten(tolerance))
            .map(|l| l.points)
            .collect()
    }

    /// The fabric color of the piece for the display.
    pub fn fabric_color(&self, params: &AppliqueParams) -> Rgb {
        self.fabric.or(params.fabric).unwrap_or(DEFAULT_FABRIC_COLOR)
    }
}

/// A distance from the outline that the program makes, mm (a wrong value in
/// a file must not put a line kilometers away).
pub fn line_outside(v: f64) -> f64 {
    if v.is_finite() { v.clamp(-10.0, 10.0) } else { 0.0 }
}

/// The covers that sew along the edge of the fabric in place of a column
/// over it (P29 Milestone 3, ADR 0303).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeStitch {
    /// A line along the edge with a stitch into the fabric at each step.
    EStitch,
    /// The same with more thread: each part sews more than one time, as a
    /// blanket stitch by hand.
    Blanket,
}

/// The line that the operator cuts the fabric along (P29 Milestone 3).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CutLine {
    /// How far outside the outline the line is (less than 0: inside), mm.
    pub outside_mm: f64,
    pub stitch_mm: f64,
}

impl Default for CutLine {
    fn default() -> Self {
        CutLine {
            outside_mm: 0.0,
            stitch_mm: 2.5,
        }
    }
}

/// How the tack-down holds the fabric.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TackDown {
    /// A running line.
    #[default]
    Run,
    /// A narrow zigzag. It holds fabric that frays better.
    Zigzag,
    /// No tack-down (for example for felt with a wide cover).
    None,
}

/// Parameters of an appliqué object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppliqueParams {
    /// Sew a placement line and stop, so that the operator knows where to
    /// put the fabric. Off: the fabric is put on before the object starts.
    pub placement: bool,
    pub placement_stitch_mm: f64,
    /// How far outside the outline the placement line is (less than 0:
    /// inside), mm.
    #[serde(skip_serializing_if = "on_line")]
    pub placement_outside_mm: f64,
    /// A line to cut the fabric along, before the tack-down: the machine
    /// stops after it, and not after the tack-down.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_line: Option<CutLine>,
    /// The frame moves out to the operator before each stop of the appliqué
    /// (`Design::frame_out`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub frame_out: bool,
    pub tack_down: TackDown,
    /// Distance of the tack-down line inside the outline.
    pub tack_inset_mm: f64,
    /// Width and stitch spacing of a zigzag tack-down.
    pub tack_width_mm: f64,
    pub tack_spacing_mm: f64,
    /// Stop after the tack-down, so that the operator can cut the fabric.
    pub trim_stop: bool,
    /// Sew the satin cover.
    pub cover: bool,
    pub cover_width_mm: f64,
    /// How far the cover goes outside the outline.
    pub cover_outside_mm: f64,
    /// Density, pull compensation and underlay of the cover satin.
    pub cover_satin: SatinParams,
    /// The stitches of the column go into each corner of the outline, and do
    /// not lean along the sides of a sharp one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cover_corners: bool,
    /// An edge stitch in place of the column. The width of the cover is the
    /// length of its prongs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_edge: Option<EdgeStitch>,
    /// The distance of the prongs of an edge stitch, mm.
    #[serde(skip_serializing_if = "is_usual_prong")]
    pub cover_prong_mm: f64,
    /// The color of the appliqué fabric, for the display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fabric: Option<Rgb>,
    /// The weave of the appliqué fabric, for the 3D view (ADR 0128);
    /// `None`: twill, the usual fabric of appliqué.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weave: Option<crate::Weave>,
}

fn on_line(v: &f64) -> bool {
    *v == 0.0
}

/// The usual distance of the prongs of an edge stitch, mm.
const PRONG_MM: f64 = 3.0;

fn is_usual_prong(v: &f64) -> bool {
    *v == PRONG_MM
}

/// The covers of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    Satin,
    Zigzag,
    EStitch,
    Blanket,
    Raised,
}

impl Cover {
    pub const ALL: [Cover; 5] = [
        Cover::Satin,
        Cover::Zigzag,
        Cover::EStitch,
        Cover::Blanket,
        Cover::Raised,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Cover::Satin => "Satin",
            Cover::Zigzag => "Zigzag",
            Cover::EStitch => "E stitch",
            Cover::Blanket => "Blanket stitch",
            Cover::Raised => "Raised satin",
        }
    }
}

impl AppliqueParams {
    /// `true` if the placement line or the cutting line leaves out one of
    /// `pieces` or a hole, as there is no room for the line.
    pub fn loses_line(&self, pieces: &[AppliquePiece]) -> bool {
        let placement = self.placement.then_some(self.placement_outside_mm);
        let cut = self.cut_line.map(|c| c.outside_mm);
        [placement, cut]
            .into_iter()
            .flatten()
            .any(|mm| pieces.iter().any(|p| p.loses_line(mm)))
    }

    /// `pieces` without the area `cut` (a knockout). The placement line, the
    /// cutting line and the cover can go out of the outline, so the fabric
    /// stops that far before the cut. A rest that is too narrow for the
    /// stitches goes.
    pub fn cut_pieces(&self, pieces: &[AppliquePiece], cut: &[Region]) -> Vec<AppliquePiece> {
        const TOLERANCE_MM: f64 = 0.05;
        const MIN_WIDTH_MM: f64 = 2.0;
        let outside = [
            self.cover.then_some(self.cover_outside_mm),
            self.placement.then_some(self.placement_outside_mm),
            self.cut_line.map(|c| c.outside_mm),
        ];
        let out = (outside.into_iter().flatten().map(line_outside)).fold(0.0, f64::max);
        let wide = region::offset(cut, out, Join::Round);
        let near = |pc: &AppliquePiece| {
            let b = pc.outer.control_bbox();
            (wide.iter()).any(|r| r.bbox().zip(b).is_some_and(|(a, b)| a.intersects(&b)))
        };
        let mut left = Vec::new();
        for pc in pieces {
            let Some(area) = pc.region(TOLERANCE_MM).filter(|_| near(pc)) else {
                left.push(pc.clone());
                continue;
            };
            let from = pc.middle();
            let rest = region::difference(std::slice::from_ref(&area), &wide);
            left.extend(
                (rest.iter())
                    .filter(|r| !region::offset(std::slice::from_ref(*r), -MIN_WIDTH_MM / 2.0, Join::Miter).is_empty())
                    .map(|r| {
                        let mut p = AppliquePiece {
                            outer: Path::polygon(&r.outer),
                            holes: r.holes.iter().map(|h| Path::polygon(h)).collect(),
                            // The numbers of the edges are those of the old outline.
                            open_edges: Vec::new(),
                            ..pc.clone()
                        };
                        // Its fabric stays where it was.
                        let to = p.middle();
                        if let Some(f) = &mut p.picture {
                            f.offset += from - to;
                        }
                        p
                    }),
            );
        }
        left
    }

    /// The kind of cover. A column of another kind (from a script) counts
    /// as satin.
    pub fn cover_kind(&self) -> Cover {
        match (self.cover_edge, self.cover_satin.pattern) {
            (Some(EdgeStitch::EStitch), _) => Cover::EStitch,
            (Some(EdgeStitch::Blanket), _) => Cover::Blanket,
            (None, ColumnPattern::Zigzag) => Cover::Zigzag,
            (None, ColumnPattern::Raised { .. }) => Cover::Raised,
            (None, _) => Cover::Satin,
        }
    }

    /// Changes the kind of cover. A new kind of column gets its usual
    /// spacing; the settings of the column stay while an edge stitch is on.
    pub fn set_cover_kind(&mut self, kind: Cover) {
        self.cover_edge = match kind {
            Cover::EStitch => Some(EdgeStitch::EStitch),
            Cover::Blanket => Some(EdgeStitch::Blanket),
            _ => None,
        };
        let pattern = match kind {
            Cover::Satin => ColumnPattern::Satin,
            Cover::Zigzag => ColumnPattern::Zigzag,
            Cover::Raised => ColumnPattern::Raised { layers: 2 },
            Cover::EStitch | Cover::Blanket => return,
        };
        if self.cover_kind() != kind {
            // (The corners of the satin cover stay as they were always.)
            self.cover_corners |= kind != Cover::Satin;
            self.cover_satin.pattern = pattern;
            self.cover_satin.spacing_mm = pattern.default_spacing_mm();
        }
    }

    /// The weave of the appliqué fabric.
    pub fn fabric_weave(&self) -> crate::Weave {
        self.weave.unwrap_or(crate::Weave::Twill)
    }
}

impl Default for AppliqueParams {
    fn default() -> Self {
        AppliqueParams {
            placement: true,
            placement_stitch_mm: 2.5,
            placement_outside_mm: 0.0,
            cut_line: None,
            frame_out: false,
            tack_down: TackDown::Run,
            tack_inset_mm: 0.5,
            tack_width_mm: 1.2,
            tack_spacing_mm: 1.5,
            trim_stop: true,
            cover: true,
            cover_width_mm: 3.0,
            cover_outside_mm: 1.0,
            cover_satin: SatinParams {
                // The tack-down is the underlay of the cover.
                underlay: Underlay::None,
                ..SatinParams::default()
            },
            cover_corners: false,
            cover_edge: None,
            cover_prong_mm: PRONG_MM,
            fabric: None,
            weave: None,
        }
    }
}

/// The edges of the first subpath of `path`, each flattened to points: one
/// edge for each line or curve, and one for the closing line if it has a
/// length. The last point of an edge is the first point of the next one.
pub fn outline_edges(path: &Path, tolerance: f64) -> Vec<Vec<Point>> {
    use emb_geom::path::PathCmd;
    let mut out: Vec<Vec<Point>> = Vec::new();
    let (mut start, mut pen) = (None, Point::ZERO);
    for cmd in &path.cmds {
        match *cmd {
            PathCmd::MoveTo(p) => {
                if start.is_some() {
                    break;
                }
                start = Some(p);
                pen = p;
            }
            PathCmd::LineTo(p) => {
                if p != pen {
                    out.push(vec![pen, p]);
                }
                pen = p;
            }
            PathCmd::CubicTo(c1, c2, p) => {
                let pts = Path::new()
                    .move_to(pen)
                    .cubic_to(c1, c2, p)
                    .flatten(tolerance)
                    .into_iter()
                    .next()
                    .map_or_else(|| vec![pen, p], |l| l.points);
                out.push(pts);
                pen = p;
            }
            PathCmd::Close => {
                if let Some(s) = start
                    && s != pen
                {
                    out.push(vec![pen, s]);
                }
                break;
            }
        }
    }
    // An outline that ends at its start without a Close has no closing edge.
    if let (Some(s), Some(last)) = (start, out.last())
        && last.last() != Some(&s)
        && !path.cmds.iter().any(|c| matches!(c, PathCmd::Close))
    {
        out.push(vec![pen, s]);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_covers_change_only_what_they_need() {
        use super::*;
        let old = AppliqueParams::default();
        let text = serde_json::to_string(&old).unwrap();
        for new in [
            "placement_outside",
            "cut_line",
            "cover_edge",
            "cover_prong",
            "cover_corners",
            "frame_out",
        ] {
            assert!(!text.contains(new), "{new}");
        }
        let mut p = old.clone();
        p.set_cover_kind(Cover::Satin);
        assert_eq!(p, old, "no change");
        p.cover_satin.spacing_mm = 0.45;
        for k in Cover::ALL {
            p.set_cover_kind(k);
            assert_eq!(p.cover_kind(), k);
            let back: AppliqueParams = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
            assert_eq!(back, p);
            if k == Cover::EStitch {
                // The settings of the column come back.
                let mut q = p.clone();
                q.set_cover_kind(Cover::Zigzag);
                assert_eq!(q.cover_satin, p.cover_satin);
            }
        }
        // A design with a new step needs a new program.
        let mut d = crate::Design::new("p");
        let t = d.add_thread("red", Rgb(1, 2, 3));
        let square = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0)));
        let mut add = |params: AppliqueParams| {
            d.remove_object(crate::ObjectId(1));
            let pieces = vec![AppliquePiece::new(square.clone(), Vec::new())];
            d.add_object(t, crate::ObjectKind::Applique { pieces, params });
            crate::project::version_of(&d)
        };
        assert_eq!(add(old.clone()), 1);
        p.set_cover_kind(Cover::Blanket);
        assert_eq!(add(p.clone()), 2);
    }

    use emb_geom::BBox;

    use super::*;

    #[test]
    fn edges_of_a_rectangle_and_a_curve() {
        let r = Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(10.0, 5.0)));
        let e = outline_edges(&r, 0.05);
        assert_eq!(e.len(), 4);
        assert_eq!(e[0][0], Point::new(0.0, 0.0));
        assert_eq!(e[3].last(), Some(&Point::new(0.0, 0.0)));
        let c = Path::new()
            .move_to(Point::new(0.0, 0.0))
            .cubic_to(Point::new(0.0, 10.0), Point::new(10.0, 10.0), Point::new(10.0, 0.0))
            .close();
        let e = outline_edges(&c, 0.05);
        assert_eq!(e.len(), 2, "the curve and the closing line");
        assert!(e[0].len() > 4);
        // A polygon from points without Close still closes.
        let open = Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(5.0, 0.0))
            .line_to(Point::new(5.0, 5.0));
        assert_eq!(outline_edges(&open, 0.05).len(), 3);
    }

    #[test]
    fn a_moved_line_does_not_turn_inside_out() {
        let p = Point::new;
        let rect = |a: Point, b: Point| Path::rect(BBox::new(a, b));
        // A hole with a radius of 2 mm goes with a line 5 mm outside.
        let hole = Path::ellipse(p(20.0, 20.0), 2.0, 2.0);
        let ring = AppliquePiece::new(rect(p(0.0, 0.0), p(40.0, 40.0)), vec![hole]);
        let out = ring.moved(5.0, 0.05);
        assert!(out.len() == 1 && out[0].holes.is_empty());
        assert!(ring.loses_line(5.0) && !ring.loses_line(1.0) && !ring.loses_line(-1.0));
        // Inside, the hole is larger.
        assert_eq!(ring.moved(-3.0, 0.05)[0].holes.len(), 1);
        // A strip of 1 mm has no line 3 mm inside.
        let strip = AppliquePiece::new(rect(p(0.0, 0.0), p(40.0, 1.0)), Vec::new());
        assert!(strip.moved(-3.0, 0.05).is_empty() && strip.loses_line(-3.0));
        // The pieces to cut are the outline then.
        let mut params = AppliqueParams {
            cut_line: Some(CutLine {
                outside_mm: -3.0,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(params.loses_line(&[ring.clone(), strip.clone()]));
        assert!(!params.loses_line(std::slice::from_ref(&ring)));
        assert_eq!(strip.cut_rings(&params, 0.05)[0].len(), 4);
        // Else the cutting line, and with no offset the outline to the bit.
        let width = |rings: &[Vec<Point>]| BBox::from_points(rings[0].iter().copied()).unwrap().width();
        assert!((width(&ring.cut_rings(&params, 0.05)) - 34.0).abs() < 1e-6);
        params.cut_line = Some(CutLine::default());
        let plain = AppliqueParams::default();
        assert_eq!(ring.cut_rings(&params, 0.05), ring.cut_rings(&plain, 0.05));
        assert!((width(&ring.cut_rings(&plain, 0.05)) - 40.0).abs() < 1e-9);
        // A notch of 4 mm closes with a line 3 mm outside.
        let notch = Path::polygon(&[
            p(0.0, 0.0),
            p(18.0, 0.0),
            p(18.0, 20.0),
            p(22.0, 20.0),
            p(22.0, 0.0),
            p(40.0, 0.0),
            p(40.0, 40.0),
            p(0.0, 40.0),
        ]);
        let out = AppliquePiece::new(notch, Vec::new()).moved(3.0, 0.05);
        assert_eq!(out.len(), 1);
        assert!((out[0].area() - 46.0 * 46.0).abs() < 1.0, "{}", out[0].area());
        // A wrong value makes no line far away.
        assert!(strip.moved(f64::NAN, 0.05).len() == 1 && line_outside(1e300) == 10.0);
    }

    #[test]
    fn params_serialize_short_and_default() {
        let p: AppliqueParams = serde_json::from_str(r#"{"cover_width_mm":4.0}"#).unwrap();
        assert_eq!(p.cover_width_mm, 4.0);
        assert!(p.placement && p.trim_stop);
        assert_eq!(p.cover_satin.underlay, Underlay::None);
        let s = serde_json::to_string(&TackDown::Zigzag).unwrap();
        assert_eq!(s, "\"zigzag\"");
    }
}
