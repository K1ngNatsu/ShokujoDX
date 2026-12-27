//! The size of a drawn product, and the measures from its collar and seams
//! to the design (P29 Milestone 2, ADR 0302).
//!
//! The drawings of `product` are an adult M laid flat. A size has the width
//! at the chest and the length of the body: the drawing gets wider and
//! longer with them, and the usual places of the designs go with it.

use emb_geom::{BBox, Point, Transform};
use serde::{Deserialize, Serialize};

use crate::product::{Placement, ProductKind, ProductPart, ProductView};
use crate::{Design, Side};

/// The limits of the width and of the length of a product, mm.
pub const WIDTH_MM: std::ops::RangeInclusive<f64> = 100.0..=1200.0;
pub const LENGTH_MM: std::ops::RangeInclusive<f64> = 100.0..=2000.0;

/// The size of a product laid flat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GarmentSize {
    /// The letters of the size ("L"), or empty for a size of the user.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// From side seam to side seam at the chest, mm.
    pub width_mm: f64,
    /// From the shoulder at the collar to the hem, mm.
    pub length_mm: f64,
}

/// The letter sizes. The chest girth of the body (cm, the middle of the
/// range) is from the table for men of the European standard EN 13402-3;
/// the drawn M has 68 mm more round the chest than the body. The length is
/// an example (25 mm more for each size), as makers differ.
const LETTERS: [(&str, f64, f64); 8] = [
    ("XS", 82.0, -50.0),
    ("S", 90.0, -25.0),
    ("M", 98.0, 0.0),
    ("L", 106.0, 25.0),
    ("XL", 114.0, 50.0),
    ("XXL", 123.5, 75.0),
    ("3XL", 135.0, 100.0),
    ("4XL", 147.5, 125.0),
];

/// Where a measure starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    /// The name of the line on the product.
    pub name: &'static str,
    /// A line across the product: the measure goes up or down.
    pub down: bool,
    /// The place of the line, product coordinates, mm.
    pub at: f64,
    /// From the line to the middle of the design, not to its near edge.
    pub to_middle: bool,
}

impl ProductKind {
    /// The width and the length of the drawing of this product, mm: at the
    /// chest and from the shoulder for a garment, else its body. `None` for
    /// a cap, which has one drawing.
    pub fn flat_size(self) -> Option<(f64, f64)> {
        use ProductKind::*;
        Some(match self {
            TShirt | TShirtBack | Polo | PoloBack | LongSleeve | LongSleeveBack => (524.0, 725.0),
            Sweatshirt | SweatshirtBack | Hoodie | HoodieBack => (544.0, 726.0),
            Cap => return None,
            Tote | Towel | Cushion | Apron | Beanie | Messenger => {
                let parts = self.parts();
                let Some(ProductPart::Area(body, _)) = parts.first() else {
                    return None;
                };
                let b = body.control_bbox()?;
                (b.width(), b.height())
            }
        })
    }

    /// The letter sizes of a garment (none for the other products).
    pub fn sizes(self) -> Vec<GarmentSize> {
        let Some((width, length)) = self.flat_size().filter(|_| self.turned().is_some()) else {
            return Vec::new();
        };
        let made = |(name, girth, more): (&str, f64, f64)| GarmentSize {
            name: name.into(),
            width_mm: (width + (girth - LETTERS[2].1) * 5.0).round(),
            length_mm: length + more,
        };
        LETTERS.into_iter().map(made).collect()
    }

    /// The lines of this product that a shop measures from.
    pub fn measures(self) -> Vec<Measure> {
        use ProductKind::*;
        let line = |name, down, at| Measure {
            name,
            down,
            at,
            to_middle: false,
        };
        let middle = Measure {
            to_middle: true,
            ..line("Center line", false, 0.0)
        };
        let Some((width, length)) = self.flat_size() else {
            return vec![line("Brim seam", true, 0.0), middle];
        };
        let mut v = match self {
            TShirt | Polo | LongSleeve => vec![line("Collar", true, 95.0)],
            Sweatshirt => vec![line("Collar", true, 90.0)],
            Hoodie => vec![line("Neck opening", true, 90.0)],
            HoodieBack => vec![line("Hood seam", true, 32.0)],
            TShirtBack | PoloBack | SweatshirtBack | LongSleeveBack => vec![line("Collar", true, 22.0)],
            _ => vec![line("Top edge", true, 0.0)],
        };
        if self.turned().is_some() {
            v.push(line("Shoulder at the collar", true, 0.0));
            v.push(line("Hem", true, length));
            v.push(middle);
            v.push(line("Side seam", false, width / 2.0));
        } else {
            v.push(line("Bottom edge", true, length));
            v.push(middle);
            v.push(line("Side edge", false, width / 2.0));
        }
        v
    }
}

impl ProductView {
    /// How much wider and longer than its drawing the product is.
    fn scale_of(&self, kind: ProductKind) -> (f64, f64) {
        match (&self.size, kind.flat_size()) {
            (Some(s), Some((w, l))) => (s.width_mm / w, s.length_mm / l),
            _ => (1.0, 1.0),
        }
    }

    fn sized(&self, kind: ProductKind, p: Point) -> Point {
        let (x, y) = self.scale_of(kind);
        Point::new(p.x * x, p.y * y)
    }

    /// The drawing of the product in its size (see [`ProductKind::parts`]).
    /// The width of a line and of a fold stays.
    pub fn parts(&self) -> Vec<ProductPart> {
        let mut parts = self.kind.parts();
        let (x, y) = self.scale_of(self.kind);
        if (x, y) == (1.0, 1.0) {
            return parts;
        }
        let t = Transform::scale(x, y);
        for p in &mut parts {
            match p {
                ProductPart::Area(path, _) | ProductPart::Line(path, _) | ProductPart::Fold { path, .. } => {
                    *path = path.transformed(&t);
                }
            }
        }
        parts
    }

    /// The box of the drawn product in its size, product coordinates.
    pub fn drawn_bbox(&self) -> BBox {
        let b = self.kind.bbox();
        BBox::new(self.sized(self.kind, b.min), self.sized(self.kind, b.max))
    }

    /// The usual places for a design on the product in its size.
    pub fn placements(&self) -> Vec<Placement> {
        self.placements_of(self.kind)
    }

    /// As [`ProductView::placements`], on the side `side`.
    pub fn placements_on(&self, side: Side) -> Vec<Placement> {
        self.placements_of(self.kind.on(side))
    }

    fn placements_of(&self, kind: ProductKind) -> Vec<Placement> {
        let (x, y) = self.scale_of(kind);
        let made = |p: &Placement| Placement {
            at: self.sized(kind, p.at),
            max: (p.max.0 * x, p.max.1 * y),
            ..*p
        };
        kind.placements().iter().map(made).collect()
    }

    /// Changes the size (`None`: the drawing as it is). The open design and
    /// the other designs that are at a usual place stay at it; the others
    /// keep their distance from the collar and the center line.
    pub fn set_size(&mut self, size: Option<GarmentSize>, design: &Design) {
        let place = self.placement_of(design).map(|p| p.name);
        let extras: Vec<Option<&'static str>> = (self.extras.iter())
            .map(|e| self.placement_of_extra(e).map(|p| p.name))
            .collect();
        self.size = size;
        let at = |list: Vec<Placement>, name: Option<&str>| {
            let p = list.into_iter().find(|p| Some(p.name) == name);
            p.map(|p| p.at)
        };
        for (i, name) in extras.into_iter().enumerate() {
            if let Some(p) = at(self.placements_on(self.extras[i].side), name) {
                self.extras[i].at = p;
            }
        }
        if let Some(p) = at(self.placements(), place) {
            self.put_design_at(design, p);
        }
    }

    /// The lines of the product in its size that a shop measures from. None
    /// for a photo.
    pub fn measures(&self) -> Vec<Measure> {
        if self.picture.is_some() {
            return Vec::new();
        }
        let (x, y) = self.scale_of(self.kind);
        let mut v = self.kind.measures();
        for m in &mut v {
            m.at *= if m.down { y } else { x };
        }
        v
    }

    /// The distance from the line `m` to the design, mm: to its near edge,
    /// or to its middle (positive on the right of the picture, which is the
    /// left of the wearer). Less than 0: the design goes over the line.
    pub fn measured(&self, design: &Design, m: &Measure) -> Option<f64> {
        let b = design.view_extents()?;
        let c = b.center() - self.origin;
        Some(match (m.down, m.to_middle) {
            (_, true) if m.down => c.y - m.at,
            (_, true) => c.x - m.at,
            // A line over the middle of the product: down to the top edge.
            (true, false) if m.at < self.drawn_bbox().center().y => c.y - b.height() / 2.0 - m.at,
            (true, false) => m.at - (c.y + b.height() / 2.0),
            // The seam on the side of the design.
            (false, false) => m.at - (c.x.abs() + b.width() / 2.0),
        })
    }

    /// Moves the product so that the distance from the line `m` to the
    /// design is `value`.
    pub fn set_measured(&mut self, design: &Design, m: &Measure, value: f64) {
        let Some(now) = self.measured(design, m) else { return };
        let more = value - now;
        let left = design.view_extents().is_some_and(|b| b.center().x < self.origin.x);
        // The design moves on the product, so the product moves back.
        let d = match (m.down, m.to_middle) {
            (true, false) if m.at >= self.drawn_bbox().center().y => Point::new(0.0, -more),
            (true, _) => Point::new(0.0, more),
            (false, true) => Point::new(more, 0.0),
            (false, false) => Point::new(if left { more } else { -more }, 0.0),
        };
        self.origin -= d;
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;

    use super::*;
    use crate::{ObjectKind, ProductExtra, Rgb, RunningParams, project};

    /// A design 60 × 40 mm round (100, 50).
    fn design() -> Design {
        let mut d = Design::new("logo");
        let t = d.add_thread("red", Rgb(200, 0, 0));
        d.add_object(
            t,
            ObjectKind::Running {
                path: Path::rect(BBox::from_center_size(Point::new(100.0, 50.0), 60.0, 40.0)),
                params: RunningParams::default(),
            },
        );
        d
    }

    #[test]
    fn the_sizes_are_those_of_the_table() {
        let of =
            |k: ProductKind| -> Vec<(String, f64)> { k.sizes().into_iter().map(|s| (s.name, s.width_mm)).collect() };
        let shirt = of(ProductKind::TShirt);
        assert_eq!(shirt[1], ("S".into(), 484.0));
        assert_eq!(shirt[2], ("M".into(), 524.0));
        assert_eq!(shirt[5], ("XXL".into(), 652.0));
        assert!(shirt.is_sorted_by(|a, b| a.1 < b.1));
        assert!(of(ProductKind::Cap).is_empty() && of(ProductKind::Tote).is_empty());
        // M is the drawing.
        for k in ProductKind::ALL {
            for s in k.sizes().iter().filter(|s| s.name == "M") {
                assert_eq!(Some((s.width_mm, s.length_mm)), k.flat_size());
            }
        }
    }

    #[test]
    fn the_drawn_width_and_length_are_right() {
        for k in ProductKind::ALL {
            let Some((w, l)) = k.flat_size() else { continue };
            let v = ProductView::new(k, Rgb(255, 255, 255));
            let ProductPart::Area(body, _) = &v.parts()[0] else {
                panic!("{k:?}")
            };
            let ring = &body.flatten(0.1)[0].points;
            let low = ring.iter().map(|p| p.y).fold(f64::MIN, f64::max);
            assert!((low - l).abs() < 1.5, "{k:?}: length {low}");
            // The body has this width at the underarm (its widest place
            // with no sleeve).
            let inside = |x: f64, y: f64| emb_geom::region::ring_contains(ring, Point::new(x, y));
            let y = l * 0.45;
            assert!(inside(w / 2.0 - 12.0, y) && !inside(w / 2.0 + 12.0, y), "{k:?}");
        }
    }

    #[test]
    fn a_size_takes_the_designs_with_it() {
        let d = design();
        let mut v = ProductView::new(ProductKind::TShirt, Rgb(255, 255, 255));
        v.put_design_at(&d, v.placements()[0].at);
        v.extras
            .push(ProductExtra::new("back", design(), v.placements_on(Side::Back)[2].at));
        v.extras[0].side = Side::Back;
        v.extras
            .push(ProductExtra::new("own", design(), Point::new(-70.0, 333.0)));
        let m = v.clone();
        let sizes = v.kind.sizes();
        v.set_size(Some(sizes[4].clone()), &d);
        assert_eq!(v.placement_of(&d).unwrap().name, "Left chest");
        assert_eq!(v.placement_of_extra(&v.extras[0]).unwrap().name, "Full back");
        assert!(v.extras[0].at.y > m.extras[0].at.y);
        assert_eq!(v.extras[1].at, Point::new(-70.0, 333.0));
        assert!((v.bbox().height() / m.bbox().height() - 775.0 / 725.0).abs() < 1e-9);
        v.set_size(None, &d);
        assert!(v.placement_of(&d).is_some());
        assert_eq!(v.parts(), m.parts());
        // The other side has the size too.
        v.set_size(Some(sizes[6].clone()), &d);
        let front = v.bbox();
        v.turn(&d);
        assert!((v.bbox().width() - front.width()).abs() < 1e-9);
    }

    #[test]
    fn the_measures_are_those_of_a_ruler() {
        let d = design();
        let mut v = ProductView::new(ProductKind::TShirt, Rgb(255, 255, 255));
        v.put_design_at(&d, Point::new(110.0, 190.0));
        let find = |v: &ProductView, name: &str| v.measures().into_iter().find(|m| m.name == name).unwrap();
        let read = |v: &ProductView, name: &str| v.measured(&d, &find(v, name)).unwrap();
        assert!((read(&v, "Collar") - (170.0 - 95.0)).abs() < 1e-9);
        assert!((read(&v, "Shoulder at the collar") - 170.0).abs() < 1e-9);
        assert!((read(&v, "Hem") - (725.0 - 210.0)).abs() < 1e-9);
        assert!((read(&v, "Center line") - 110.0).abs() < 1e-9);
        assert!((read(&v, "Side seam") - (262.0 - 140.0)).abs() < 1e-9);
        // Each measure can be set, in each size and on both sides.
        for (kind, x) in [
            (ProductKind::Hoodie, 80.0),
            (ProductKind::TShirtBack, -80.0),
            (ProductKind::Cap, 5.0),
        ] {
            v.kind = kind;
            v.put_design_at(&d, Point::new(x, 150.0));
            for size in std::iter::once(None).chain(kind.sizes().into_iter().map(Some)) {
                v.set_size(size, &d);
                for m in v.measures() {
                    let mut w = v.clone();
                    w.set_measured(&d, &m, 33.0);
                    let got = w.measured(&d, &m).unwrap();
                    assert!((got - 33.0).abs() < 1e-9, "{kind:?} {}: {got}", m.name);
                    let moved = w.origin - v.origin;
                    assert!(if m.down { moved.x == 0.0 } else { moved.y == 0.0 });
                }
            }
        }
        // An empty design has no measure, and a photo has no lines.
        let empty = Design::new("e");
        assert!(v.measured(&empty, &v.measures()[0]).is_none());
    }

    #[test]
    fn a_product_with_no_size_has_the_file_of_before() {
        let mut d = design();
        d.product = Some(ProductView::new(ProductKind::Polo, Rgb(1, 2, 3)));
        let old = project::to_string(&d);
        assert!(!old.contains("\"size\""));
        d.product.as_mut().unwrap().size = Some(ProductKind::Polo.sizes()[3].clone());
        let new = project::to_string(&d);
        assert_eq!(project::from_str(&new).unwrap().product, d.product);
        for (w, l) in [(0.0, 700.0), (500.0, -3.0), (1e9, 700.0), (500.0, 1e300)] {
            let s = d.product.as_mut().unwrap().size.as_mut().unwrap();
            (s.width_mm, s.length_mm) = (w, l);
            assert!(project::from_str(&project::to_string(&d)).is_err(), "{w} × {l}");
        }
    }
}
