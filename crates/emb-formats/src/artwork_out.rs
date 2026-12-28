//! Writes artwork as PDF and EPS (P34 Milestone 1, ADR 0361), from the
//! public references of both formats. (The DXF writer is in [`crate::dxf`],
//! SVG in `emb_render::svg`, EMF in [`crate::emf`].)
//!
//! Each shape is a path with its fill (even-odd) and its line, at real size:
//! the page is the box of the shapes with 1 mm round it, as in the SVG file.
//! The coordinates in the files are mm; one transform at the start brings
//! them to points. A gradient is an axial or radial shading. In EPS, the shape
//! has its mean color first, for programs of PostScript level 1 and 2, which
//! have no shadings.

use std::fmt::Write;

use emb_geom::{BBox, Path, PathCmd, Point};
use emb_model::gradient::{Gradient, GradientShape};
use emb_model::{Rgb, VectorStyle};

/// Points (1/72 inch) in one mm.
const PT_PER_MM: f64 = 72.0 / 25.4;

/// One shape: its path in mm (y down), its look and its name.
pub type Shape = (Path, VectorStyle, String);

fn n(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn xy(p: Point) -> String {
    format!("{} {}", n(p.x), n(p.y))
}

fn color(c: Rgb) -> String {
    [c.0, c.1, c.2].map(|v| n(f64::from(v) / 255.0)).join(" ")
}

/// The box of the page: the shapes with their lines, and 1 mm round them.
/// `None` if there is nothing to write.
fn page(shapes: &[Shape]) -> Option<BBox> {
    let of = |s: &Shape| {
        let line = if s.1.stroke.is_some() {
            s.1.stroke_mm.max(0.0)
        } else {
            0.0
        };
        s.0.control_bbox().map(|b| b.expand(line))
    };
    Some(shapes.iter().filter_map(of).reduce(BBox::union)?.expand(1.0))
}

/// The operators of a path, with the names `ops` for move, line, curve and
/// close.
fn path_text(path: &Path, ops: [&str; 4]) -> String {
    let mut s = String::new();
    for c in &path.cmds {
        let _ = match *c {
            PathCmd::MoveTo(p) => write!(s, "{} {} ", xy(p), ops[0]),
            PathCmd::LineTo(p) => write!(s, "{} {} ", xy(p), ops[1]),
            PathCmd::CubicTo(a, b, p) => write!(s, "{} {} {} {} ", xy(a), xy(b), xy(p), ops[2]),
            PathCmd::Close => write!(s, "{} ", ops[3]),
        };
    }
    s
}

/// The shading of a gradient (the same dictionary in both formats), in a
/// space where a round one is a circle of 1 round zero ([`round_space`]).
fn shading(g: &Gradient) -> String {
    let (kind, coords) = match g.shape {
        GradientShape::Linear { from, to } => (2, format!("{} {}", xy(from), xy(to))),
        GradientShape::Radial { .. } => (3, "0 0 0 0 0 1".to_string()),
    };
    format!(
        "<< /ShadingType {kind} /ColorSpace /DeviceRGB /Coords [{coords}] /Extend [true true] /Function {} >>",
        function(g)
    )
}

/// The colors of a gradient as a function from 0 to 1: a part between each
/// two stops.
fn function(g: &Gradient) -> String {
    let part = |a: Rgb, b: Rgb| {
        format!(
            "<< /FunctionType 2 /Domain [0 1] /C0 [{}] /C1 [{}] /N 1 >>",
            color(a),
            color(b)
        )
    };
    let mut parts: Vec<(f64, f64, String)> = Vec::new();
    let mut last = (0.0, g.color(-1.0));
    let ends = g.stops.iter().map(|s| (s.at, s.color));
    for (at, c) in ends.chain([(1.0, g.color(2.0))]) {
        if at > last.0 + 1e-6 {
            parts.push((last.0, at, part(last.1, c)));
        }
        last = (at.max(last.0), c);
    }
    match parts.as_slice() {
        [] => part(last.1, last.1),
        [one] => one.2.clone(),
        many => {
            let bounds: Vec<String> = many[1..].iter().map(|p| format!("{:.6}", p.0)).collect();
            let list: Vec<&str> = many.iter().map(|p| p.2.as_str()).collect();
            format!(
                "<< /FunctionType 3 /Domain [0 1] /Bounds [{}] /Encode [{}] /Functions [{}] >>",
                bounds.join(" "),
                vec!["0 1"; many.len()].join(" "),
                list.join(" ")
            )
        }
    }
}

/// The matrix that brings the circle of [`shading`] to its place.
fn round_space(g: &Gradient) -> [f64; 6] {
    match g.shape {
        GradientShape::Linear { .. } => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        GradientShape::Radial { center, u, v } => [u.x, u.y, v.x, v.y, center.x, center.y],
    }
}

fn matrix(m: [f64; 6]) -> String {
    m.map(|v| format!("{v:.6}")).join(" ")
}

/// The shapes as a file of the type `ext`: "pdf", "eps", "dxf" or "emf".
/// `None` if there is nothing to write.
pub fn write(ext: &str, shapes: &[Shape]) -> Option<Vec<u8>> {
    if shapes.is_empty() {
        return None;
    }
    match ext {
        "pdf" => write_pdf(shapes),
        "eps" => write_eps(shapes),
        "dxf" => Some(crate::dxf::write_dxf(shapes).into_bytes()),
        "emf" => {
            let shapes: Vec<_> = (shapes.iter())
                .map(|(path, style, _)| crate::emf::EmfShape {
                    path: path.clone(),
                    fill: style.fill,
                    stroke: style.stroke,
                    stroke_mm: style.stroke_mm,
                })
                .collect();
            Some(crate::emf::write_emf(&shapes))
        }
        _ => None,
    }
}

/// The shapes as a PDF file with one page. `None` if there is nothing to
/// write.
pub fn write_pdf(shapes: &[Shape]) -> Option<Vec<u8>> {
    let b = page(shapes)?;
    let k = PT_PER_MM;
    let (w, h) = (b.width() * k, b.height() * k);
    let place = [k, 0.0, 0.0, -k, -b.min.x * k, b.max.y * k];
    let mut body = format!("{} cm\n", matrix(place));
    let mut patterns = String::new();
    for (i, (path, style, _)) in shapes.iter().enumerate() {
        match (style.shown_gradient(), style.fill) {
            (Some(g), _) => {
                // The space of a pattern is the page, not the shape.
                let [a, b, c, d, e, f] = round_space(g);
                let m = [a * k, -b * k, c * k, -d * k, e * k + place[4], -f * k + place[5]];
                let _ = write!(
                    patterns,
                    "/P{i} << /PatternType 2 /Matrix [{}] /Shading {} >> ",
                    matrix(m),
                    shading(g)
                );
                let _ = write!(body, "/Pattern cs /P{i} scn ");
            }
            (None, Some(c)) => {
                let _ = write!(body, "{} rg ", color(c));
            }
            (None, None) => {}
        }
        if let Some(c) = style.stroke {
            let _ = write!(body, "{} RG {} w ", color(c), n(style.stroke_mm.max(0.0)));
        }
        let paint = match (style.fill.is_some(), style.stroke.is_some()) {
            (true, true) => "B*",
            (true, false) => "f*",
            (false, true) => "S",
            (false, false) => continue,
        };
        let _ = writeln!(body, "{}{paint}", path_text(path, ["m", "l", "c", "h"]));
    }
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.4} {h:.4}] /Contents 4 0 R /Resources << /Pattern << {patterns}>> >> >>"
        ),
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len() + 1),
        "<< /Producer (ShokujoDX) >>".to_string(),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for a in &at {
        let _ = writeln!(out, "{a:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    Some(out.into_bytes())
}

/// The shapes as an EPS file. `None` if there is nothing to write.
pub fn write_eps(shapes: &[Shape]) -> Option<Vec<u8>> {
    let b = page(shapes)?;
    let k = PT_PER_MM;
    let (w, h) = (b.width() * k, b.height() * k);
    let place = [k, 0.0, 0.0, -k, -b.min.x * k, b.max.y * k];
    let mut s = format!(
        "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 {} {}\n%%HiResBoundingBox: 0 0 {w:.4} {h:.4}\n\
         %%Creator: ShokujoDX\n%%LanguageLevel: 2\n%%Pages: 1\n%%EndComments\n%%Page: 1 1\n\
         gsave\n/m {{moveto}} bind def /l {{lineto}} bind def /c {{curveto}} bind def /h {{closepath}} bind def\n\
         /level3 /languagelevel where {{pop languagelevel 3 ge}} {{false}} ifelse def\n[{}] concat\n",
        w.ceil(),
        h.ceil(),
        matrix(place)
    );
    for (path, style, _) in shapes {
        if style.fill.is_none() && style.stroke.is_none() {
            continue;
        }
        let _ = write!(s, "newpath {}", path_text(path, ["m", "l", "c", "h"]));
        if let Some(c) = style.fill {
            let _ = write!(s, "gsave {} setrgbcolor eofill grestore ", color(c));
        }
        if let Some(g) = style.shown_gradient() {
            let _ = write!(
                s,
                "level3 {{gsave eoclip newpath [{}] concat {} shfill grestore}} if ",
                matrix(round_space(g)),
                shading(g)
            );
        }
        if let Some(c) = style.stroke {
            let _ = write!(
                s,
                "{} setrgbcolor {} setlinewidth stroke",
                color(c),
                n(style.stroke_mm.max(0.0))
            );
        }
        s.push('\n');
    }
    s.push_str("grestore\nshowpage\n%%EOF\n");
    Some(s.into_bytes())
}

#[cfg(test)]
mod tests {
    use emb_model::ObjectKind;
    use emb_model::gradient::GradientStop;

    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn shapes() -> Vec<Shape> {
        let stop = |at, r, g, b| GradientStop {
            at,
            color: Rgb(r, g, b),
        };
        let mut sunset = VectorStyle::filled(Rgb(0, 0, 0));
        sunset.set_gradient(Gradient::new(
            GradientShape::Linear {
                from: p(10.0, 0.0),
                to: p(50.0, 0.0),
            },
            &[stop(0.0, 255, 0, 0), stop(0.25, 0, 255, 0), stop(1.0, 0, 0, 255)],
        ));
        let mut ball = VectorStyle::filled(Rgb(0, 0, 0));
        ball.set_gradient(Gradient::new(
            GradientShape::Radial {
                center: p(80.0, 20.0),
                u: p(12.0, 0.0),
                v: p(0.0, 6.0),
            },
            &[stop(0.0, 255, 255, 255), stop(1.0, 0, 0, 0)],
        ));
        let both = VectorStyle {
            stroke: Some(Rgb(0, 0, 255)),
            stroke_mm: 1.5,
            ..VectorStyle::filled(Rgb(255, 128, 0))
        };
        vec![
            (Path::rect(BBox::new(p(10.0, 5.0), p(50.0, 25.0))), sunset, "a".into()),
            (Path::ellipse(p(80.0, 20.0), 12.0, 6.0), ball, "b".into()),
            (
                Path::joined([
                    &Path::ellipse(p(20.0, 50.0), 10.0, 10.0),
                    &Path::ellipse(p(20.0, 50.0), 4.0, 4.0),
                ]),
                both,
                "c".into(),
            ),
        ]
    }

    /// The box of each vector in an import.
    fn boxes(r: &crate::svg::SvgImport) -> Vec<BBox> {
        r.objects.iter().map(|o| o.kind.control_bbox().unwrap()).collect()
    }

    #[test]
    fn pdf_and_eps_read_back_with_their_size_and_colors() {
        let s = shapes();
        let pdf = crate::pdf::import_pdf(&write_pdf(&s).unwrap(), true).unwrap();
        let eps = crate::eps::import_eps(&write_eps(&s).unwrap(), true).unwrap();
        assert!(pdf.warnings.is_empty(), "{:?}", pdf.warnings);
        // The page starts 1 mm outside of the shapes and their lines (the
        // ring has a line on its left).
        let shift = p(7.5, 4.0);
        for r in [&pdf, &eps] {
            let b: Vec<BBox> = boxes(r);
            for (path, ..) in &s {
                let want = path.control_bbox().unwrap();
                assert!(
                    b.iter()
                        .any(|b| (b.min + shift - want.min).length() < 1e-3
                            && (b.max + shift - want.max).length() < 1e-3),
                    "{want:?} in {b:?}"
                );
            }
        }
        let ObjectKind::Vector { style, .. } = &pdf.objects[0].kind else {
            panic!()
        };
        let g = style.shown_gradient().expect("the gradient");
        for (x, c) in [(10.0, Rgb(255, 0, 0)), (20.0, Rgb(0, 255, 0)), (50.0, Rgb(0, 0, 255))] {
            assert_eq!(g.color_at(p(x - 7.5, 3.0)), c);
        }
        let ObjectKind::Vector { style, .. } = &pdf.objects[1].kind else {
            panic!()
        };
        let g = style.shown_gradient().expect("the round gradient");
        assert!((g.place(p(86.0 - 7.5, 16.0)) - 0.5).abs() < 1e-3);
        let ObjectKind::Vector { style, .. } = &pdf.objects[2].kind else {
            panic!()
        };
        assert_eq!(
            (style.fill, style.stroke),
            (Some(Rgb(255, 128, 0)), Some(Rgb(0, 0, 255)))
        );
        assert!((style.stroke_mm - 1.5).abs() < 1e-4);
        assert!(write_pdf(&[]).is_none() && write_eps(&[]).is_none());
    }
}
