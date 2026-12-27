//! The sheets of the colors (P28 Milestone 3, ADR 0272).
//!
//! - The colorway sheet: a picture and the threads of each colorway of the
//!   design, two beside each other.
//! - The color films: a picture for each thread, in sew order. Its
//!   stitches are in their color and the rest of the design is faint, so
//!   a person sees what each thread sews.
//!
//! The pictures are pixels and not lines: a sheet has many of them, and
//! the lines of each would make a very large file.

use std::sync::Arc;

use emb_geom::{BBox, Point, text};
use emb_model::{Design, Rgb, StitchDesign, ThreadId};

use crate::page::{Flow, Op, Page, Paper, cut};
use crate::sheet::{BLACK, BOX, MARGIN, PAPER_GRAY, SheetData, first_header, header, number_pages, picture_areas};
use crate::{Segment, SegmentKind};

/// The height of a picture box, in mm.
const BOX_MM: f64 = 60.0;
/// The space between the two columns, in mm.
const GAP: f64 = 8.0;
/// The pixels on the longest side of a picture.
const PIXELS: f64 = 900.0;
/// The most pixels for each mm of the design.
const PX_PER_MM: f64 = 12.0;
/// The height of a line of threads, in mm.
const LINE: f64 = 4.6;

/// A picture on a sheet with its title and the lines under it.
struct Cell {
    title: String,
    background: Rgb,
    picture: Option<Arc<crate::raster::Picture>>,
    lines: Vec<(Option<Rgb>, String)>,
}

/// A thread of the plan: its place in the sew order (from 1) at each use.
struct Used {
    id: ThreadId,
    places: Vec<usize>,
}

/// The threads that sew, in the order of their first use.
fn used(s: &StitchDesign) -> Vec<Used> {
    let mut out: Vec<Used> = Vec::new();
    if s.stitch_count() == 0 {
        return out;
    }
    let blocks = 1 + s
        .records
        .iter()
        .filter(|r| r.kind == emb_model::StitchKind::ColorChange)
        .count();
    for (k, t) in s.threads.iter().enumerate().take(blocks) {
        match out.iter_mut().find(|u| u.id == t.id) {
            Some(u) => u.places.push(k + 1),
            None => out.push(Used {
                id: t.id,
                places: vec![k + 1],
            }),
        }
    }
    out
}

/// "1, 4, 7"; a long list ends with "…".
fn places(p: &[usize]) -> String {
    let mut t: Vec<String> = p.iter().take(6).map(usize::to_string).collect();
    if p.len() > 6 {
        t.push("…".into());
    }
    t.join(", ")
}

/// The box of the stitches and the areas.
fn bounds(segments: &[Segment], areas: &crate::raster::Areas) -> Option<BBox> {
    BBox::from_points(
        segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Stitch)
            .flat_map(|s| [s.a, s.b])
            .chain(areas.iter().flat_map(|(r, _)| r.iter().flatten().copied())),
    )
    .map(|b| b.expand(1.0))
}

fn draw(
    segments: &[Segment],
    areas: &crate::raster::Areas,
    b: Option<BBox>,
    ground: Rgb,
) -> Option<Arc<crate::raster::Picture>> {
    let b = b?;
    let k = (PIXELS / b.width().max(b.height()).max(1e-6)).min(PX_PER_MM);
    Some(Arc::new(crate::raster::picture_at(
        segments,
        areas,
        b,
        k,
        0.35,
        Some(ground),
    )))
}

/// Puts the cells on pages, two beside each other.
fn grid(d: &SheetData, cells: Vec<Cell>, title: &str, next: &str, paper: Paper) -> Vec<Page> {
    let mut p = Page::new(paper);
    let width_mm = p.width_mm - 2.0 * MARGIN;
    let y = first_header(&mut p, d, title, width_mm) + 2.0;
    let head = |p: &mut Page| header(p, d, next) + 2.0;
    let width = (p.width_mm - 2.0 * MARGIN - GAP) / 2.0;
    // A cell is at most as high as a page.
    let most = ((p.height_mm - 2.0 * MARGIN - 24.0 - 10.0 - BOX_MM) / LINE).floor() as usize;
    let mut f = Flow::new(Vec::new(), p, y, MARGIN, paper, &head);
    if cells.is_empty() {
        let y = f.line(6.0);
        f.page
            .gray_text(MARGIN, y, 10.0, text::tr("The design has no stitches."));
    }
    for pair in cells.chunks(2) {
        let lines = pair.iter().map(|c| c.lines.len().min(most)).max().unwrap_or(0);
        let height = 3.0 + BOX_MM + 4.6 + LINE * lines as f64;
        f.room(height);
        let top = f.y;
        for (k, c) in pair.iter().enumerate() {
            let x = MARGIN + (width + GAP) * k as f64;
            f.page.text(x, top, 10.0, true, cut(&c.title, 10.0, width));
            let area = BBox::new(Point::new(x, top + 2.0), Point::new(x + width, top + 2.0 + BOX_MM));
            f.page.ops.push(Op::Rect {
                rect: area,
                fill: Some(c.background),
                stroke: Some((0.2, BOX)),
            });
            if let Some(pic) = &c.picture {
                let (w, h) = (f64::from(pic.width.max(1)), f64::from(pic.height.max(1)));
                let s = ((area.width() - 4.0) / w).min((area.height() - 4.0) / h);
                let half = Point::new(w * s / 2.0, h * s / 2.0);
                f.page.ops.push(Op::Image {
                    rect: BBox::new(area.center() - half, area.center() + half),
                    picture: pic.clone(),
                });
            }
            let mut y = area.max.y + 4.6;
            let left_out = c.lines.len().saturating_sub(most);
            let shown = if left_out > 0 { most - 1 } else { c.lines.len() };
            for (color, line) in &c.lines[..shown] {
                let mut lx = x;
                if let Some(color) = color {
                    f.page.ops.push(Op::Rect {
                        rect: BBox::new(Point::new(x, y - 3.0), Point::new(x + 6.0, y + 0.6)),
                        fill: Some(*color),
                        stroke: Some((0.15, BLACK)),
                    });
                    lx += 8.0;
                }
                f.page.text(lx, y, 8.5, false, cut(line, 8.5, x + width - lx));
                y += LINE;
            }
            if left_out > 0 {
                let t = text::fill("and {} more", &[&(left_out + 1)]);
                f.page.gray_text(x, y, 8.5, t);
            }
        }
        f.y = top + height + 8.0;
    }
    let mut pages = f.done();
    number_pages(&mut pages);
    pages
}

/// The colorway sheet: each colorway of the design that prints
/// (`Colorway::no_sheet`), or the colors of a design with no colorways.
/// `s`: the stitches of the plan.
pub fn colorways(d: &SheetData, design: &Design, s: &StitchDesign, paper: Paper) -> Vec<Page> {
    let used = used(s);
    let areas = picture_areas(design);
    let mut s = s.clone();
    let first = crate::segments(&s);
    let b = bounds(&first, &areas);
    let mut cells = Vec::new();
    for i in 0..design.colorways.len().max(1) {
        let way = design.colorways.get(i);
        if way.is_some_and(|w| w.no_sheet) {
            continue;
        }
        let looks: std::collections::BTreeMap<_, _> = design.colorway_looks(i).into_iter().collect();
        for t in &mut s.threads {
            if let Some(l) = looks.get(&t.id) {
                t.color = l.color;
                t.kind = l.kind;
                t.weight = l.weight;
            }
        }
        let ground = if i == design.colorway {
            design.background
        } else {
            way.and_then(|w| w.background)
        }
        .unwrap_or(PAPER_GRAY);
        cells.push(Cell {
            title: way.map_or_else(|| text::tr("Colors").to_string(), |w| w.name.clone()),
            background: ground,
            picture: draw(&crate::segments(&s), &areas, b, ground),
            lines: used
                .iter()
                .filter_map(|u| {
                    let l = looks.get(&u.id)?;
                    let mut t = format!("{}  {}", places(&u.places), l.name);
                    let code = [l.brand.as_deref(), l.code.as_deref()];
                    let code: Vec<&str> = code.into_iter().flatten().collect();
                    if !code.is_empty() {
                        t.push_str(&format!(" ({})", code.join(" ")));
                    }
                    Some((Some(l.color), t))
                })
                .collect(),
        });
    }
    grid(
        d,
        cells,
        text::tr("Colorways"),
        text::tr("Colorways (continued)"),
        paper,
    )
}

/// A faint color for the stitches that are not the ones of the film.
fn faint(ground: Rgb) -> Rgb {
    let light = u32::from(ground.0) + u32::from(ground.1) + u32::from(ground.2) > 3 * 110;
    let mix = |c: u8| -> u8 {
        let to = if light { 90.0 } else { 200.0 };
        (f64::from(c) + 0.2 * (to - f64::from(c))).round() as u8
    };
    Rgb(mix(ground.0), mix(ground.1), mix(ground.2))
}

/// The color films: a picture for each thread, in the order of its first
/// use.
pub fn films(d: &SheetData, design: &Design, s: &StitchDesign, paper: Paper) -> Vec<Page> {
    let ground = design.background.unwrap_or(PAPER_GRAY);
    let gray = faint(ground);
    let areas: Vec<_> = picture_areas(design).into_iter().map(|(r, _)| (r, gray)).collect();
    let segments = crate::segments(s);
    let b = bounds(&segments, &areas);
    // The block of each segment: the number of the block is its color.
    let blocks: Vec<usize> = {
        let mut marked = s.clone();
        for (k, t) in marked.threads.iter_mut().enumerate() {
            t.color = Rgb((k >> 16) as u8, (k >> 8) as u8, k as u8);
        }
        let number = |c: Rgb| (usize::from(c.0) << 16) | (usize::from(c.1) << 8) | usize::from(c.2);
        crate::segments(&marked).iter().map(|m| number(m.color)).collect()
    };
    let mut cells = Vec::new();
    for (k, u) in used(s).iter().enumerate() {
        let own = u.places.first().and_then(|p| d.colors.get(p - 1));
        let color = own.map_or(gray, |c| c.color);
        let (film, rest): (Vec<_>, Vec<_>) = segments
            .iter()
            .zip(&blocks)
            .partition(|(_, block)| s.threads.get(**block).is_some_and(|t| t.id == u.id));
        // The faint stitches first: the film lies on them.
        let ordered: Vec<Segment> = rest
            .into_iter()
            .map(|(s, _)| Segment { color: gray, ..*s })
            .chain(film.into_iter().map(|(s, _)| *s))
            .collect();
        let stitches: usize = u
            .places
            .iter()
            .filter_map(|p| d.colors.get(p - 1))
            .map(|c| c.stitches)
            .sum();
        let name = own.map(|c| c.thread_text()).unwrap_or_default();
        let mut lines = Vec::new();
        if let Some(part) = own.map(|c| c.part.trim()).filter(|p| !p.is_empty()) {
            lines.push((None, part.to_string()));
        }
        lines.push((
            Some(color),
            text::fill("Sews as color {} · {} stitches", &[&places(&u.places), &stitches]),
        ));
        cells.push(Cell {
            title: format!("{}. {name}", k + 1),
            background: ground,
            picture: draw(&ordered, &areas, b, ground),
            lines,
        });
    }
    grid(
        d,
        cells,
        text::tr("Color films"),
        text::tr("Color films (continued)"),
        paper,
    )
}

/// How many colorways of the design print.
pub fn colorways_on_sheets(design: &Design) -> usize {
    design.colorways.iter().filter(|w| !w.no_sheet).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use emb_model::{StitchKind, StitchRecord};

    /// Three threads in four blocks (red, white, gold, red), and two
    /// colorways: the second has a blue background and a green thread.
    fn sample(colorways: usize) -> (Design, StitchDesign) {
        let mut d = Design::new("Rose");
        let ids: Vec<ThreadId> = [
            ("Red", Rgb(200, 0, 0)),
            ("White", Rgb(250, 250, 250)),
            ("Gold", Rgb(220, 170, 20)),
        ]
        .into_iter()
        .map(|(n, c)| d.add_thread(n, c))
        .collect();
        d.threads.retain(|t| ids.contains(&t.id));
        for k in 1..colorways {
            let i = d.add_colorway(format!("Way {k}"));
            let mut look = d.colorway_looks(i)[0].1.clone();
            look.name = "Green".into();
            look.color = Rgb(0, 160, 0);
            d.set_colorway_look(i, ids[0], look);
            d.background = Some(Rgb(20, 30, 90));
        }
        if colorways > 1 {
            d.switch_colorway(0);
        }
        let mut s = StitchDesign::default();
        for (k, id) in [0, 1, 2, 0].into_iter().enumerate() {
            if k > 0 {
                s.records
                    .push(StitchRecord::new(Point::new(0.0, 0.0), StitchKind::ColorChange));
            }
            s.threads.extend(d.thread(ids[id]).cloned());
            for n in 0..20 {
                let at = Point::new(k as f64 * 10.0 + f64::from(n % 2) * 8.0, f64::from(n));
                s.records.push(StitchRecord::new(at, StitchKind::Stitch));
            }
        }
        (d, s)
    }

    fn texts(pages: &[Page]) -> Vec<String> {
        let mut out = Vec::new();
        for p in pages {
            for o in &p.ops {
                match o {
                    Op::Text { at, text, size_pt, .. } => {
                        let right = at.x + crate::page::text_width_mm(text, *size_pt);
                        assert!(right < p.width_mm - 10.0 && at.y < p.height_mm - 8.0, "{text}");
                        out.push(text.clone());
                    }
                    Op::Image { rect, .. } => {
                        assert!(rect.min.x > 10.0 && rect.max.x < p.width_mm - 10.0);
                        assert!(rect.max.y < p.height_mm - 14.0);
                    }
                    _ => {}
                }
            }
        }
        out
    }

    fn pictures(pages: &[Page]) -> Vec<Arc<crate::raster::Picture>> {
        pages
            .iter()
            .flat_map(|p| &p.ops)
            .filter_map(|o| match o {
                Op::Image { picture, .. } => Some(picture.clone()),
                _ => None,
            })
            .collect()
    }

    fn has(p: &crate::raster::Picture, c: Rgb) -> bool {
        p.rgba.chunks(4).any(|x| {
            let near = |a: u8, b: u8| a.abs_diff(b) < 12;
            near(x[0], c.0) && near(x[1], c.1) && near(x[2], c.2)
        })
    }

    #[test]
    fn the_colorway_sheet_has_a_picture_of_each_colorway() {
        let (mut d, s) = sample(3);
        let data = SheetData::from_stitches("Rose", &s);
        for paper in Paper::ALL {
            let pages = colorways(&data, &d, &s, paper);
            let t = texts(&pages);
            for want in ["Colorway 1", "Way 1", "Way 2", "1, 4  Red", "1, 4  Green", "2  White"] {
                assert!(t.iter().any(|x| x == want), "{want}: {t:?}");
            }
            let pics = pictures(&pages);
            assert_eq!(pics.len(), 3);
            assert!(has(&pics[0], Rgb(200, 0, 0)) && !has(&pics[0], Rgb(0, 160, 0)));
            assert!(has(&pics[1], Rgb(0, 160, 0)) && has(&pics[1], Rgb(20, 30, 90)));
        }
        d.colorways[1].no_sheet = true;
        assert_eq!(colorways_on_sheets(&d), 2);
        assert_eq!(pictures(&colorways(&data, &d, &s, Paper::A4)).len(), 2);
        // No colorways: the colors of the design.
        let (d, s) = sample(1);
        assert_eq!(pictures(&colorways(&data, &d, &s, Paper::A4)).len(), 1);
    }

    #[test]
    fn a_film_shows_its_thread_and_the_rest_faint() {
        let (d, mut s) = sample(1);
        s.threads[0].part = "leaves".into();
        let data = SheetData::from_stitches("Rose", &s);
        let pages = films(&data, &d, &s, Paper::Letter);
        let t = texts(&pages);
        for want in [
            "1. Red",
            "2. White",
            "3. Gold",
            "leaves",
            "Sews as color 1, 4 · 40 stitches",
        ] {
            assert!(t.iter().any(|x| x == want), "{want}: {t:?}");
        }
        let pics = pictures(&pages);
        assert_eq!(pics.len(), 3, "a thread that sews two times is one film");
        assert!(has(&pics[0], Rgb(200, 0, 0)) && !has(&pics[0], Rgb(220, 170, 20)));
        assert!(has(&pics[2], Rgb(220, 170, 20)) && !has(&pics[2], Rgb(200, 0, 0)));
        assert!(pics.iter().all(|p| has(p, faint(PAPER_GRAY))));
    }

    #[test]
    fn many_threads_and_no_stitches() {
        // 90 threads: some pages, and the lists end with "and … more".
        let mut d = Design::new("Many");
        let mut s = StitchDesign::default();
        for k in 0..90u8 {
            let id = d.add_thread("糸の長い名前".repeat(9), Rgb(k, 100, 200 - k));
            s.threads.extend(d.thread(id).cloned());
            if k > 0 {
                s.records.push(StitchRecord::new(Point::ZERO, StitchKind::ColorChange));
            }
            for n in 0..3 {
                s.records.push(StitchRecord::new(
                    Point::new(f64::from(k), f64::from(n)),
                    StitchKind::Stitch,
                ));
            }
        }
        let data = SheetData::from_stitches("Many", &s);
        for paper in Paper::ALL {
            let t = texts(&colorways(&data, &d, &s, paper));
            assert!(t.iter().any(|x| x.contains(" more")), "{t:?}");
            let pages = films(&data, &d, &s, paper);
            texts(&pages);
            assert_eq!(pictures(&pages).len(), 90);
        }
        let none = StitchDesign::default();
        let data = SheetData::from_stitches("None", &none);
        let d = Design::new("None");
        for pages in [
            films(&data, &d, &none, Paper::A4),
            colorways(&data, &d, &none, Paper::A4),
        ] {
            assert_eq!(pages.len(), 1);
            assert!(!crate::pdf::write(&pages, "x").is_empty());
        }
    }
}
