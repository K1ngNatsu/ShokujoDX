//! The shapes sheet (P23 Milestone 4, ADR 0182): a text as lettering of a
//! bundled TrueType font and, under it, the same outlines as lettering
//! from shapes, so a sew-out compares the two ways. The outlines can also
//! go to an SVG file, to try Lettering from Shapes in the program as with
//! the text of a logo.

use std::fmt::Write as _;

use emb_geom::{BBox, Point};
use emb_letter::{Font, bundled};
use emb_model::{Design, Justify, Lettering, ObjectKind, Rgb};

/// The default text of the sheet: round, straight and slanted strokes,
/// junctions, a dot and digits.
pub const TEXT: &str = "Hamburgefonstiv 2026";

/// The space between the two lines, in capital heights.
const LINE_GAP: f64 = 1.0;

/// A sheet and the outlines of its second line.
pub struct Sheet {
    pub design: Design,
    /// The outlines of the letters of the second line (one shape for each
    /// letter, in mm, Y down), before they became lettering.
    pub outlines: Vec<Vec<Vec<Point>>>,
}

/// The bundled TrueType font `family` in `style` (empty: the first style
/// of the family).
pub fn font(family: &str, style: &str) -> Option<Font> {
    if style.is_empty() {
        bundled::fonts()
            .into_iter()
            .find(|f| f.family.eq_ignore_ascii_case(family))
    } else {
        bundled::font(family, style)
    }
}

/// The outlines of the letters of `text` in `font` (one shape for each
/// letter, Y down), at capital height `cap_mm`, as the font lays them out
/// with no kerning: the baseline at `at.y` and the middle of the line at
/// `at.x`.
pub fn text_shapes(font: &Font, text: &str, cap_mm: f64, at: Point) -> Vec<Vec<Vec<Point>>> {
    let s = cap_mm / font.cap_height;
    let mut x = 0.0;
    let mut out = Vec::new();
    for c in text.chars() {
        let Some(g) = font.glyph(c) else { continue };
        let rings: Vec<Vec<Point>> = font
            .contours(g)
            .into_iter()
            .map(|r| r.into_iter().map(|q| Point::new(x + q.x * s, q.y * s)).collect())
            .collect();
        if !rings.is_empty() {
            out.push(rings);
        }
        x += font.advance(g) * s;
    }
    let left = at.x - x / 2.0;
    for q in out.iter_mut().flatten().flatten() {
        *q = Point::new(q.x + left, q.y + at.y);
    }
    out
}

/// Adds lettering from `shapes` to `d` in `thread`, as Lettering from
/// Shapes makes it: one object for each group of letters.
pub fn add_shapes_lettering(d: &mut Design, thread: emb_model::ThreadId, shapes: &[Vec<Vec<Point>>]) {
    for (origin, letters) in emb_letter::shape_letters::letters_from_shapes(shapes) {
        let mut l = Lettering::of_shapes(letters, origin);
        emb_letter::relayout_shapes(&mut l);
        d.add_object(thread, ObjectKind::Lettering(Box::new(l)));
    }
}

/// The sheet of `text` in `font` at capital height `cap_mm`: the lettering
/// of the font on the first line, the lettering from its outlines on the
/// second line.
pub fn sheet(font: &Font, text: &str, cap_mm: f64) -> Sheet {
    let mut d = Design::new(format!("{} {} shapes sheet", font.family, font.style));
    let navy = d.add_thread("Navy", Rgb(25, 35, 90));
    let red = d.add_thread("Red", Rgb(170, 30, 40));
    let mut l = Lettering::new(
        text,
        font.font_ref(),
        cap_mm,
        Point::new(0.0, -cap_mm * (1.0 + LINE_GAP) / 2.0),
    );
    l.justify = Justify::Center;
    emb_letter::relayout(&mut l, font);
    let id = d.add_object(navy, ObjectKind::Lettering(Box::new(l)));
    // The second line: its baseline under the first line.
    let first = d.object(id).and_then(|o| o.control_bbox());
    let base = first.map_or(cap_mm, |b| b.max.y) + cap_mm * (1.0 + LINE_GAP);
    let outlines = text_shapes(font, text, cap_mm, Point::new(0.0, base));
    add_shapes_lettering(&mut d, red, &outlines);
    Sheet { design: d, outlines }
}

/// The outlines as an SVG file in mm: a black path for each shape (holes
/// by the even-odd rule), as a logo with its text as outlines.
pub fn outlines_svg(shapes: &[Vec<Vec<Point>>]) -> String {
    let b = BBox::from_points(shapes.iter().flatten().flatten().copied())
        .unwrap_or(BBox::new(Point::ZERO, Point::new(10.0, 10.0)));
    let (x, y) = (b.min.x - 5.0, b.min.y - 5.0);
    let (w, h) = (b.width() + 10.0, b.height() + 10.0);
    let mut s = String::new();
    writeln!(s, r#"<?xml version="1.0" encoding="UTF-8"?>"#).ok();
    writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.3}mm" height="{h:.3}mm" viewBox="{x:.3} {y:.3} {w:.3} {h:.3}">"#
    )
    .ok();
    for shape in shapes {
        let mut d = String::new();
        for ring in shape {
            for (i, p) in ring.iter().enumerate() {
                write!(d, "{}{:.3} {:.3} ", if i == 0 { "M" } else { "L" }, p.x, p.y).ok();
            }
            d.push_str("Z ");
        }
        writeln!(
            s,
            r##"  <path fill="#1a1a1a" fill-rule="evenodd" d="{}"/>"##,
            d.trim_end()
        )
        .ok();
    }
    s.push_str("</svg>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_has_both_ways_and_its_outlines_read_back() {
        let f = font("Lato", "").expect("Lato is bundled");
        let s = sheet(&f, "Hiq 26", 12.0);
        let lettering: Vec<&Lettering> = s
            .design
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) => Some(l.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(lettering.len(), 2);
        assert!(!lettering[0].from_shapes() && lettering[1].from_shapes());
        // The i and its dot are one letter.
        assert_eq!(lettering[1].letters.len(), 5);
        // The SVG file gives the same shapes: a fill for each letter (and
        // for the dot of the i).
        let svg = outlines_svg(&s.outlines);
        let import = emb_formats::svg::import_svg(svg.as_bytes()).expect("the SVG reads");
        assert_eq!(import.objects.len(), s.outlines.len() + 1);
        let read = import.to_design("outlines");
        let b1 = read
            .objects()
            .iter()
            .filter_map(|o| o.control_bbox())
            .reduce(BBox::union)
            .unwrap();
        let b2 = BBox::from_points(s.outlines.iter().flatten().flatten().copied()).unwrap();
        assert!((b1.width() - b2.width()).abs() < 0.01 && (b1.height() - b2.height()).abs() < 0.01);
    }
}
