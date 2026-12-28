//! The pattern sheet of an appliqué (P29 Milestone 6, ADR 0306): each piece
//! of fabric at full size on paper, with the number that it has on the
//! worksheet. A piece that is larger than the paper goes on more sheets; the
//! user cuts them on their frame lines and joins them at the marks.

use emb_geom::{BBox, Point, Transform, text};
use emb_model::{Design, Rgb};

use crate::page::{Op, Page, Paper, cut, text_width_mm};
use crate::template::{clip, edges, scale_line};

const MARGIN_MM: f64 = 10.0;
/// The space for the text at the top of a sheet, in mm.
const HEADER_MM: f64 = 16.0;
/// The space for the text under a piece, and between two pieces, in mm.
const CAPTION_MM: f64 = 5.0;
const GAP_MM: f64 = 5.0;
/// The most sheets of one piece, and of all pieces together.
const MAX_PIECE_SHEETS: usize = 100;
const MAX_SHEETS: usize = 500;

const INK: Rgb = Rgb(0, 0, 0);
const GRAY: Rgb = Rgb(150, 150, 150);
const PALE: Rgb = Rgb(235, 235, 235);

/// A piece of fabric of the design, with its number on the sheets.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternPiece {
    /// From 1, in sew order, the lower layers of an appliqué first.
    pub number: usize,
    /// The name of the appliqué, the fabric and the layer.
    pub text: String,
    /// The outline and the holes in output coordinates (as `fabric_areas`).
    pub rings: Vec<Vec<Point>>,
    pub color: Rgb,
    /// Where its number goes.
    pub label: Point,
}

impl PatternPiece {
    fn bbox(&self) -> Option<BBox> {
        BBox::from_points(self.rings.iter().flatten().copied())
    }

    /// The line for the piece on the worksheet and under it.
    pub fn line(&self) -> String {
        let size = self.bbox().map_or(String::new(), |b| {
            let size = emb_geom::units::current().fmt_size(b.width(), b.height(), 0);
            format!(", {size}")
        });
        format!("{}. {}{size}", self.number, self.text)
    }
}

/// The pieces of the appliqués of `design`, with their numbers.
pub fn pieces(design: &Design) -> Vec<PatternPiece> {
    let to_out = design.output_transform();
    let mut out: Vec<PatternPiece> = Vec::new();
    for o in design.objects() {
        let Some((pieces, params)) = o.kind.applique_pieces() else {
            continue;
        };
        let name = o.name.clone().unwrap_or_else(|| text::tr("Appliqué").to_string());
        let mut order: Vec<_> = pieces.iter().collect();
        order.sort_by_key(|p| p.layer);
        for pc in order {
            // The lines to cut along: the cutting line, if there is one.
            let rings: Vec<Vec<Point>> = (pc.cut_rings(params, 0.02).iter())
                .map(|ring| ring.iter().map(|q| to_out.apply(*q)).collect())
                .filter(|r: &Vec<Point>| r.len() >= 3)
                .collect();
            if rings.is_empty() {
                continue;
            }
            let mut words = vec![name.clone()];
            if let Some(f) = pc.picture.and_then(|f| design.fabric_picture(f.picture)) {
                words.push(f.name.clone());
            }
            if pieces.iter().any(|p| p.layer != pc.layer) {
                words.push(text::fill("layer {}", &[&(pc.layer + 1)]));
            }
            out.push(PatternPiece {
                number: out.len() + 1,
                text: words.join(", "),
                label: label_place(&rings),
                rings,
                color: design.piece_color(pc, params),
            });
        }
    }
    out
}

/// A place in the piece with much space on both sides.
fn label_place(rings: &[Vec<Point>]) -> Point {
    let Some(b) = BBox::from_points(rings.iter().flatten().copied()) else {
        return Point::ZERO;
    };
    let mut best = (0.0, b.center());
    for k in 1..12 {
        let y = b.min.y + b.height() * f64::from(k) / 12.0;
        let mut xs: Vec<f64> = rings
            .iter()
            .flat_map(|r| edges(r))
            .filter(|(a, c)| (a.y > y) != (c.y > y))
            .map(|(a, c)| a.x + (c.x - a.x) * (y - a.y) / (c.y - a.y))
            .collect();
        xs.sort_by(f64::total_cmp);
        for w in xs.as_chunks::<2>().0 {
            // (The middle of the piece wins if the space is near the same.)
            let near = 1.0 - 0.3 * (f64::from(k) / 6.0 - 1.0).abs();
            let room = (w[1] - w[0]) * near;
            if room > best.0 {
                best = (room, Point::new((w[0] + w[1]) / 2.0, y));
            }
        }
    }
    best.1
}

/// A number in a circle at `c`.
fn number(p: &mut Page, c: Point, n: usize, size_pt: f64) {
    let t = n.to_string();
    let w = text_width_mm(&t, size_pt);
    let h = size_pt * 0.25;
    p.ops.push(Op::Rect {
        rect: BBox::from_center_size(c, w + 1.6, h + 1.6),
        fill: Some(Rgb(255, 255, 255)),
        stroke: Some((0.2, INK)),
    });
    p.text(c.x - w / 2.0, c.y + h / 2.0, size_pt, true, t);
}

/// The numbers of the pieces on a picture of the design: `at` gives the
/// place on the page.
pub(crate) fn numbers(p: &mut Page, pieces: &[PatternPiece], at: impl Fn(Point) -> Point) {
    for pc in pieces {
        number(p, at(pc.label), pc.number, 7.0);
    }
}

/// The sheets, at full size (100 %), and the numbers of the pieces that are
/// too large to print. No pieces give no sheets.
pub fn pattern_sheets(pieces: &[PatternPiece], name: &str, paper: Paper) -> (Vec<Page>, Vec<usize>) {
    let (w, h) = paper.size_mm();
    let field = BBox::new(
        Point::new(MARGIN_MM, MARGIN_MM + HEADER_MM),
        Point::new(w - MARGIN_MM, h - MARGIN_MM - 3.0),
    );
    let mut pages: Vec<Page> = Vec::new();
    let mut too_large = Vec::new();
    let new_page = |pages: &mut Vec<Page>| {
        let mut p = Page::new(paper);
        let y = MARGIN_MM + 4.0;
        let room = w - 2.0 * MARGIN_MM - 60.0;
        let title = text::fill("Pattern sheet: {}", &[&name]);
        p.text(MARGIN_MM, y, 11.0, true, cut(&title, 11.0, room));
        p.gray_text(
            MARGIN_MM,
            y + 5.0,
            8.0,
            cut(
                text::tr("The pieces of fabric at full size, seen from the front. Cut on the black line."),
                8.0,
                w - 2.0 * MARGIN_MM - 72.0,
            ),
        );
        if pages.is_empty() {
            // The scale test: the user measures this line.
            let (scale, note) = scale_line();
            let x1 = w - MARGIN_MM;
            let x0 = x1 - scale;
            p.line(Point::new(x0, y), Point::new(x1, y), 0.5, INK);
            for x in [x0, x1] {
                p.line(Point::new(x, y - 1.5), Point::new(x, y + 1.5), 0.5, INK);
            }
            p.gray_text(x1 - text_width_mm(&note, 7.0), y + 5.0, 7.0, note);
        }
        pages.push(p);
    };

    // The pieces that fit go side by side in rows.
    let mut row: Option<(f64, f64, f64)> = None; // the next x, y, and the height
    let mut large: Vec<(&PatternPiece, BBox)> = Vec::new();
    for pc in pieces {
        let Some(b) = pc.bbox() else { continue };
        let fits = |w: f64, h: f64| w <= field.width() && h + CAPTION_MM <= field.height();
        let turned = !fits(b.width(), b.height());
        if turned && !fits(b.height(), b.width()) {
            large.push((pc, b));
            continue;
        }
        let turn = if turned {
            Transform::rotate_deg(90.0)
        } else {
            Transform::IDENTITY
        };
        let rings: Vec<Vec<Point>> = (pc.rings.iter())
            .map(|r| r.iter().map(|q| turn.apply(*q)).collect())
            .collect();
        let Some(b) = BBox::from_points(rings.iter().flatten().copied()) else {
            continue;
        };
        let mut line = pc.line();
        if turned {
            line = format!("{line} ({})", text::tr("turned by 90°"));
        }
        // The text under the piece can be wider than the piece.
        let cell_w = b.width().max(text_width_mm(&line, 7.0).min(60.0)).min(field.width());
        let cell_h = b.height() + CAPTION_MM;
        let (x, y, tall) = match row {
            Some((x, y, tall)) if x + cell_w <= field.max.x + 1e-9 && y + cell_h <= field.max.y + 1e-9 => (x, y, tall),
            // A new row, if it has a place.
            Some((_, y, tall)) if y + tall + GAP_MM + cell_h <= field.max.y + 1e-9 => {
                (field.min.x, y + tall + GAP_MM, 0.0)
            }
            _ => {
                if pages.len() >= MAX_SHEETS {
                    too_large.push(pc.number);
                    continue;
                }
                new_page(&mut pages);
                (field.min.x, field.min.y, 0.0)
            }
        };
        row = Some((x + cell_w + GAP_MM, y, f64::max(tall, cell_h)));
        let Some(p) = pages.last_mut() else { continue };
        let on_page = Point::new(x, y) - b.min;
        outline(p, &rings, on_page, None);
        let label = turn.apply(pc.label) + on_page;
        number(
            p,
            label,
            pc.number,
            if b.width().min(b.height()) < 12.0 { 6.0 } else { 11.0 },
        );
        p.gray_text(x, y + b.height() + 3.6, 7.0, cut(&line, 7.0, cell_w));
    }

    // The large ones, each on its own sheets.
    for (pc, b) in large {
        let b = b.expand(2.0);
        let (tw, th) = (field.width(), field.height() - CAPTION_MM);
        let cols = (b.width() / tw).ceil().max(1.0);
        let rows = (b.height() / th).ceil().max(1.0);
        let sheets = cols * rows;
        let fits = sheets.is_finite() && sheets <= MAX_PIECE_SHEETS as f64;
        if !fits || pages.len() + sheets as usize > MAX_SHEETS {
            too_large.push(pc.number);
            continue;
        }
        let (cols, rows) = (cols as usize, rows as usize);
        let origin = b.center() - Point::new(cols as f64 * tw / 2.0, rows as f64 * th / 2.0);
        for r in 0..rows {
            for c in 0..cols {
                new_page(&mut pages);
                let Some(p) = pages.last_mut() else { continue };
                let min = origin + Point::new(c as f64 * tw, r as f64 * th);
                let tile = BBox::new(min, min + Point::new(tw, th));
                let on_page = field.min - min;
                outline(p, &pc.rings, on_page, Some(&tile));
                let (a, z) = (tile.min + on_page, tile.max + on_page);
                p.ops.push(Op::Rect {
                    rect: BBox::new(a, z),
                    fill: None,
                    stroke: Some((0.2, GRAY)),
                });
                // The marks where two sheets join: a half diamond on each
                // side, with the letter of the joint.
                let mid = BBox::new(a, z).center();
                let name = |i: usize| joint_name(i);
                // (The joints to the right come first, then those below.)
                let right = |r: usize, c: usize| r * (cols - 1) + c;
                let below = |r: usize, c: usize| rows * (cols - 1) + r * cols + c;
                let mut mark = |at: Point, into: Point, i: usize| {
                    let side = Point::new(-into.y, into.x);
                    let tip = at + into * 4.0;
                    for s in [-4.0, 4.0] {
                        p.line(at + side * s, tip, 0.3, INK);
                    }
                    let t = name(i);
                    let c = at + into * 7.0;
                    p.text(c.x - text_width_mm(&t, 8.0) / 2.0, c.y + 1.0, 8.0, true, t);
                };
                if c + 1 < cols {
                    mark(Point::new(z.x, mid.y), Point::new(-1.0, 0.0), right(r, c));
                }
                if c > 0 {
                    mark(Point::new(a.x, mid.y), Point::new(1.0, 0.0), right(r, c - 1));
                }
                if r + 1 < rows {
                    mark(Point::new(mid.x, z.y), Point::new(0.0, -1.0), below(r, c));
                }
                if r > 0 {
                    mark(Point::new(mid.x, a.y), Point::new(0.0, 1.0), below(r - 1, c));
                }
                if tile.contains(pc.label) {
                    number(p, pc.label + on_page, pc.number, 14.0);
                }
                let sheet = text::fill(
                    "Sheet {} of {} (row {}, column {})",
                    &[&(r * cols + c + 1), &(cols * rows), &(r + 1), &(c + 1)],
                );
                let line = format!("{}  ·  {sheet}", pc.line());
                p.gray_text(a.x, z.y + 3.6, 7.0, cut(&line, 7.0, tw));
                p.gray_text(
                    a.x,
                    z.y + 7.2,
                    7.0,
                    text::tr("Cut each sheet on its gray frame and join the sheets at the marks with the same letter."),
                );
            }
        }
    }
    crate::sheet::number_pages(&mut pages);
    (pages, too_large)
}

/// A, B, … Z, AA, AB, …
fn joint_name(i: usize) -> String {
    let letter = |k: usize| char::from(b'A' + (k % 26) as u8);
    if i < 26 {
        letter(i).to_string()
    } else {
        format!("{}{}", letter(i / 26 - 1), letter(i))
    }
}

/// The outline of a piece, pale inside; `tile`: only the part in it.
fn outline(p: &mut Page, rings: &[Vec<Point>], on_page: Point, tile: Option<&BBox>) {
    if tile.is_none() {
        p.ops.push(Op::Area {
            rings: rings.iter().map(|r| r.iter().map(|q| *q + on_page).collect()).collect(),
            fill: PALE,
        });
    }
    for ring in rings {
        for (a, b) in edges(ring) {
            let part = match tile {
                Some(t) => clip(a, b, t),
                None => Some((a, b)),
            };
            if let Some((a, b)) = part {
                p.line(a + on_page, b + on_page, 0.25, INK);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{AppliqueParams, AppliquePiece, ObjectKind};

    use super::*;

    fn design(pieces: Vec<AppliquePiece>) -> Design {
        let mut d = Design::new("Quilt");
        let t = d.add_thread("red", Rgb(200, 0, 0));
        d.add_object(
            t,
            ObjectKind::Applique {
                pieces,
                params: AppliqueParams::default(),
            },
        );
        d
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> AppliquePiece {
        let hole = Path::ellipse(Point::new(x + w / 2.0, y + h / 4.0), w / 8.0, w / 8.0);
        AppliquePiece::new(
            Path::rect(BBox::new(Point::new(x, y), Point::new(x + w, y + h))),
            vec![hole],
        )
    }

    /// The black lines of each page of a PDF file, in mm (Y down), from the
    /// file itself: `m … l S` with the width of the outlines. The file has
    /// its size in points (1/72 in).
    fn lines_of_pdf(pdf: &[u8]) -> Vec<Vec<(Point, Point)>> {
        let text = String::from_utf8_lossy(pdf);
        let mut pages = Vec::new();
        for part in text.split("stream\n").skip(1).step_by(2) {
            let body = part.split("endstream").next().unwrap_or("");
            let mut lines = Vec::new();
            for l in body.lines() {
                let v: Vec<&str> = l.split_whitespace().collect();
                let width = |s: &str| s.parse::<f64>().is_ok_and(|w| (w * 25.4 / 72.0 - 0.25).abs() < 0.01);
                if let Some(m) = v.iter().position(|t| *t == "m")
                    && l.trim_end().ends_with("l S")
                    && v.iter().position(|t| *t == "w").is_some_and(|w| width(v[w - 1]))
                {
                    let n = |i: usize| v[i].parse::<f64>().unwrap() * 25.4 / 72.0;
                    let at = |i: usize| Point::new(n(i), -n(i + 1));
                    lines.push((at(m - 2), at(m + 1)));
                }
            }
            pages.push(lines);
        }
        pages
    }

    fn bbox(lines: &[(Point, Point)]) -> BBox {
        BBox::from_points(lines.iter().flat_map(|(a, b)| [*a, *b])).unwrap()
    }

    #[test]
    fn the_pieces_have_their_size_in_the_pdf() {
        let d = design(vec![rect(0.0, 0.0, 40.0, 30.0)]);
        let (pages, large) = pattern_sheets(&pieces(&d), &d.name, Paper::A4);
        assert_eq!((pages.len(), large.len()), (1, 0));
        let pdf = crate::pdf::write(&pages, "t");
        let lines = &lines_of_pdf(&pdf)[0];
        let b = bbox(lines);
        assert!((b.width() - 40.0).abs() < 0.02, "{}", b.width());
        assert!((b.height() - 30.0).abs() < 0.02, "{}", b.height());
        // The paper has its size too.
        assert!(String::from_utf8_lossy(&pdf).contains("595.28"), "A4 is 210 mm wide");
    }

    #[test]
    fn a_large_piece_joins_from_its_sheets_within_half_a_mm() {
        // Larger than the paper on both sides; the pieces turned in the hoop.
        for (w, h, sheets) in [(230.0, 400.0, 4), (186.0, 700.0, 3)] {
            for paper in [Paper::A4, Paper::Letter] {
                let d = design(vec![rect(-50.0, 20.0, w, h)]);
                let all = pieces(&d);
                let (pages, large) = pattern_sheets(&all, &d.name, paper);
                assert!(large.is_empty());
                assert!(pages.len() >= sheets, "{}", pages.len());
                let read = lines_of_pdf(&crate::pdf::write(&pages, "t"));
                // Join the sheets: each has the same frame on the paper.
                let (pw, ph) = paper.size_mm();
                let (tw, th) = (pw - 20.0, ph - 2.0 * MARGIN_MM - HEADER_MM - 3.0 - CAPTION_MM);
                let cols = ((w + 4.0) / tw).ceil() as usize;
                let joined: Vec<(Point, Point)> = read
                    .iter()
                    .enumerate()
                    .flat_map(|(i, lines)| {
                        let shift = Point::new((i % cols) as f64 * tw, (i / cols) as f64 * th);
                        lines.iter().map(move |(a, b)| (*a + shift, *b + shift))
                    })
                    .collect();
                let b = bbox(&joined);
                assert!((b.width() - w).abs() < 0.05, "{} {w}", b.width());
                assert!((b.height() - h).abs() < 0.05, "{} {h}", b.height());
                // The full outline is there: the length of all lines.
                let len: f64 = joined.iter().map(|(a, b)| a.distance(*b)).sum();
                let want: f64 = all[0]
                    .rings
                    .iter()
                    .flat_map(|r| edges(r))
                    .map(|(a, b)| a.distance(b))
                    .sum();
                assert!((len - want).abs() < 0.5, "{len} {want}");
                // Each joint has its letter on two sheets.
                let marks = |t: &str| {
                    let is = |o: &Op| matches!(o, Op::Text { text, .. } if text == t);
                    pages.iter().filter(|p| p.ops.iter().any(is)).count()
                };
                assert_eq!((marks("A"), marks("B")), (2, 2));
            }
        }
    }

    #[test]
    fn many_pieces_lie_on_the_paper_and_not_on_another_one() {
        let list: Vec<AppliquePiece> = (0..45)
            .map(|k| {
                let k = f64::from(k);
                rect(k * 3.0, k, 8.0 + (k * 7.0) % 90.0, 6.0 + (k * 11.0) % 230.0)
            })
            .collect();
        let d = design(list);
        let all = pieces(&d);
        assert_eq!(
            all.iter().map(|p| p.number).collect::<Vec<_>>(),
            (1..=45).collect::<Vec<_>>()
        );
        let (pages, large) = pattern_sheets(&all, &d.name, Paper::Letter);
        assert!(large.is_empty());
        let mut seen = 0;
        for p in &pages {
            let boxes: Vec<BBox> = p
                .ops
                .iter()
                .filter_map(|o| match o {
                    Op::Area { rings, .. } => BBox::from_points(rings.iter().flatten().copied()),
                    _ => None,
                })
                .collect();
            seen += boxes.len();
            for (i, a) in boxes.iter().enumerate() {
                assert!(a.min.x >= MARGIN_MM - 0.01 && a.max.x <= p.width_mm - MARGIN_MM + 0.01);
                assert!(a.min.y >= MARGIN_MM + HEADER_MM - 0.01 && a.max.y <= p.height_mm - MARGIN_MM);
                assert!(boxes[i + 1..].iter().all(|b| !a.intersects(b)));
            }
        }
        assert_eq!(seen, 45);
    }

    #[test]
    fn a_huge_piece_makes_no_sheets() {
        let d = design(vec![rect(0.0, 0.0, 900_000.0, 900_000.0), rect(0.0, 0.0, 20.0, 20.0)]);
        let (pages, large) = pattern_sheets(&pieces(&d), &d.name, Paper::A4);
        assert_eq!((pages.len(), large), (1, vec![1]));
        assert!(pattern_sheets(&[], "", Paper::A4).0.is_empty());
        assert_eq!(joint_name(27), "AB");
    }

    #[test]
    fn a_number_is_in_its_piece() {
        // A C shape: its middle is not in it.
        let p = Point::new;
        let c = Path::polygon(&[
            p(0.0, 0.0),
            p(30.0, 0.0),
            p(30.0, 5.0),
            p(8.0, 5.0),
            p(8.0, 25.0),
            p(30.0, 25.0),
            p(30.0, 30.0),
            p(0.0, 30.0),
        ]);
        let d = design(vec![AppliquePiece::new(c, Vec::new())]);
        let pc = &pieces(&d)[0];
        let r = emb_geom::region::Region::new(pc.rings[0].clone(), Vec::new());
        assert!(r.contains(pc.label), "{:?}", pc.label);
    }
}
