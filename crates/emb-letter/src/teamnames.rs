//! Team names (P4 Milestone 6, ADR 0020): the design of each row of a
//! team names list, and all rows in one design.

use emb_geom::{BBox, Point, Transform, text};
use emb_model::{Design, FontRef, ObjectKind, TeamNames, TeamRow, ThreadId};

use crate::layout::relayout;
use crate::source::AnyFont;

/// The design of `row`: each column object gets the value of the row (an
/// empty value removes the object), with a smaller height where a column
/// has a width limit. `font` gives the font of a lettering object.
pub fn row_design(
    d: &Design,
    tn: &TeamNames,
    row: &TeamRow,
    font: &mut dyn FnMut(&FontRef) -> Option<AnyFont>,
) -> Result<Design, String> {
    let mut out = d.clone();
    out.team_names = None;
    for (i, col) in tn.columns.iter().enumerate().filter(|(_, c)| !c.file_only) {
        let value = row.values.get(i).map(|v| v.trim()).unwrap_or("");
        let Some(ObjectKind::Lettering(l)) = out.object(col.object).map(|o| o.kind.clone()) else {
            return Err(text::fill("The column \"{}\" has no lettering object.", &[&col.title]));
        };
        if value.is_empty() {
            out.remove_object(col.object);
            continue;
        }
        let f = font(&l.font).ok_or_else(|| text::fill("{} is not on this computer.", &[&l.font.label()]))?;
        // (A piece of a text: the places are those of the whole text.)
        let mut from = (*l).clone();
        let piece = from.piece.take();
        if piece.is_some() {
            relayout(&mut from, f.source());
        }
        let mut n = from.clone();
        n.retarget_edits(value);
        // The letters of a monogram font have a form for each place (P32).
        n.text = crate::monogram::forms(value, f.source()).unwrap_or_else(|| value.to_string());
        n.height_mm = col.full_height(n.height_mm);
        relayout(&mut n, f.source());
        let width = |n: &emb_model::Lettering| {
            (n.parts().filter_map(|p| p.control_bbox()))
                .reduce(BBox::union)
                .map_or(0.0, |b| b.width())
        };
        if let Some(max) = col.max_width_mm.filter(|m| *m > 0.0) {
            let (full, mut w) = (n.height_mm, width(&n));
            let mut k = if w > max { max / w } else { 1.0 };
            // The space between the letters does not get smaller with the
            // height, so one step can leave the name too wide.
            for _ in 0..6 {
                if w <= max * (1.0 + 1e-6) {
                    break;
                }
                let (h0, w0) = (n.height_mm, w);
                n.height_mm = full * k.max(0.1);
                relayout(&mut n, f.source());
                w = width(&n);
                let slope = (w0 - w) / (h0 - n.height_mm);
                if !(slope.is_finite() && slope > 1e-9) {
                    break;
                }
                k = (n.height_mm - (w - max) / slope) / full;
            }
        }
        // The threads go by the place, the other changes of single letters only
        // to the same letters.
        n.take_threads_by_place(&from);
        if piece.is_some() {
            n.piece = piece;
            relayout(&mut n, f.source());
        }
        if let Some(o) = out.object_mut(col.object) {
            o.kind = ObjectKind::Lettering(Box::new(n));
        }
    }
    Ok(out)
}

/// All rows in one design (each row as often as its quantity), in a grid
/// at most `max_width_mm` wide, `gap_mm` apart. The objects sew color by
/// color over all the copies, so the machine changes color as few times as
/// the design has colors. In each copy, the cut lines of a borer keep their
/// place: what sews after a cut can cover it (ADR 0334).
pub fn layout_design(
    d: &Design,
    tn: &TeamNames,
    font: &mut dyn FnMut(&FontRef) -> Option<AnyFont>,
    max_width_mm: f64,
    gap_mm: f64,
) -> Result<Design, String> {
    layout(d, tn, font, max_width_mm, gap_mm, None).map(|(d, _)| d)
}

/// The most hoopings of a layout.
pub const MAX_PAGES: usize = 60;

/// The part of a hoop for names, in mm, and how far the hoops of two hoopings
/// are apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Page {
    pub width_mm: f64,
    pub height_mm: f64,
    pub step_mm: f64,
}

/// [`layout_design`] for a hoop of a limited height (P32, ADR 0345): the names
/// that do not fit in one hooping go on in the next one. The hoopings are in a
/// row from left to right; the names of one hooping sew color by color. A
/// turned design is made straight. Returns the design and the middles of the
/// hoopings (one middle: all names fit in one hooping).
pub fn layout_pages(
    d: &Design,
    tn: &TeamNames,
    font: &mut dyn FnMut(&FontRef) -> Option<AnyFont>,
    page: Page,
    gap_mm: f64,
) -> Result<(Design, Vec<Point>), String> {
    layout(d, tn, font, page.width_mm, gap_mm, Some(page))
}

fn layout(
    d: &Design,
    tn: &TeamNames,
    font: &mut dyn FnMut(&FontRef) -> Option<AnyFont>,
    max_width_mm: f64,
    gap_mm: f64,
    page: Option<Page>,
) -> Result<(Design, Vec<Point>), String> {
    let straight = page.filter(|_| d.rotation.degrees() != 0).map(|_| {
        let turn = d.rotation_transform();
        let mut s = d.clone();
        let ids: Vec<_> = s.objects().iter().map(|o| o.id).collect();
        for id in ids {
            if let Some(o) = s.object_mut(id) {
                *o = o.transformed(&turn);
            }
        }
        s.rotation = Default::default();
        s
    });
    let d = straight.as_ref().unwrap_or(d);
    let mut copies = Vec::new();
    for row in &tn.rows {
        let rd = row_design(d, tn, row, font)?;
        for _ in 0..row.quantity.min(emb_model::teamnames::MAX_QUANTITY) {
            copies.push(rd.clone());
        }
    }
    let boxes: Vec<Option<BBox>> = copies
        .iter()
        .map(|c| {
            let ids: Vec<_> = c.objects().iter().map(|o| o.id).collect();
            c.bbox_of(&ids)
        })
        .collect();
    let cell_w = boxes.iter().flatten().map(BBox::width).fold(0.0, f64::max) + gap_mm;
    let cell_h = boxes.iter().flatten().map(BBox::height).fold(0.0, f64::max) + gap_mm;
    let per_row = (((max_width_mm + gap_mm) / cell_w.max(1e-6)).floor() as usize).max(1);
    let rows = copies.len().div_ceil(per_row);
    // The rows of one hooping, and the names in it.
    let page_rows = page.map_or(rows, |p| {
        (((p.height_mm + gap_mm) / cell_h.max(1e-6)).floor() as usize).max(1)
    });
    let on_page = (per_row * page_rows).max(1);
    let pages = copies.len().div_ceil(on_page).max(1);
    if page.is_some() && pages > MAX_PAGES {
        return Err(text::fill(
            "The names need {} hoopings; a layout has up to {}. Use a larger hoop, or make the list in parts.",
            &[&pages, &MAX_PAGES],
        ));
    }
    let step = page.map_or(0.0, |p| p.step_mm);
    let c = d.hoop.center;
    let middles: Vec<Point> = (0..pages).map(|p| Point::new(c.x + p as f64 * step, c.y)).collect();
    // The grid of a hooping is centered on the hoop center.
    let origin = |p: usize| {
        let n = (copies.len() - p * on_page).min(on_page);
        let rows = n.div_ceil(per_row);
        Point::new(
            middles[p].x - (per_row.min(n) as f64 * cell_w - gap_mm) / 2.0 + (cell_w - gap_mm) / 2.0,
            middles[p].y - (rows as f64 * cell_h - gap_mm) / 2.0 + (cell_h - gap_mm) / 2.0,
        )
    };
    let moved: Vec<Vec<emb_model::DesignObject>> = copies
        .iter()
        .zip(&boxes)
        .enumerate()
        .map(|(k, (copy, b))| {
            let (origin, k) = (origin(k / on_page), k % on_page);
            let cell = Point::new(
                origin.x + (k % per_row) as f64 * cell_w,
                origin.y + (k / per_row) as f64 * cell_h,
            );
            let at = b.map_or(Point::ZERO, |b| b.center());
            let t = Transform::translate(cell.x - at.x, cell.y - at.y);
            copy.objects().iter().map(|o| o.transformed(&t)).collect()
        })
        .collect();
    let mut out = d.clone();
    out.team_names = None;
    out.monograms.clear();
    out.buttonholes.clear();
    let ids: Vec<_> = out.objects().iter().map(|o| o.id).collect();
    for id in ids {
        out.remove_object(id);
    }
    // Color by color, in the order the colors first sew in the design. A
    // text with letters in more threads is one object for each of them
    // (ADR 0297), so the color of all the copies sews in one block.
    struct Unit<'a> {
        color: usize,
        copy: usize,
        of: &'a emb_model::DesignObject,
        piece: Option<ObjectKind>,
        thread: ThreadId,
    }
    let mut threads: Vec<ThreadId> = Vec::new();
    for t in d.objects().iter().flat_map(|o| o.sew_threads()) {
        if !threads.contains(&t) {
            threads.push(t);
        }
    }
    // An object inside another one goes with it, and both stay whole.
    let inside: Vec<_> = copies.iter().map(Design::inserted).collect();
    let mut ids = vec![std::collections::HashMap::new(); moved.len()];
    // The names of a hooping sew before those of the next one.
    for first_copy in (0..moved.len()).step_by(on_page) {
        let mut units: Vec<Unit> = Vec::new();
        // The pieces of one text keep their order.
        let mut before: Vec<Vec<usize>> = Vec::new();
        for (copy, objects) in moved.iter().enumerate().skip(first_copy).take(on_page) {
            // The units since the last change between cuts and stitches, and the
            // units before that change, which sew first.
            let (mut cutting, mut group, mut first_units) = (false, Vec::new(), Vec::new());
            for o in objects.iter().filter(|o| !inside[copy].contains_key(&o.id)) {
                let pieces = match &o.kind {
                    ObjectKind::Lettering(l) if o.stitch_functions.is_empty() => l.color_pieces(o.thread),
                    _ => None,
                };
                let first = copies[copy].sew_threads_with(o, &inside[copy]).first().copied();
                let pieces = pieces.map_or_else(
                    || vec![(first.unwrap_or(o.thread), None)],
                    |v| {
                        v.into_iter()
                            .map(|(t, l)| (t, Some(ObjectKind::Lettering(Box::new(l)))))
                            .collect()
                    },
                );
                let all = copies[copy].sew_threads_with(o, &inside[copy]);
                let cuts = all.iter().any(|t| d.is_borer(*t));
                if cuts != cutting {
                    cutting = cuts;
                    first_units = std::mem::take(&mut group);
                }
                for (k, (t, piece)) in pieces.into_iter().enumerate() {
                    let mut needs: Vec<usize> = first_units.clone();
                    needs.extend((k > 0).then(|| units.len() - 1));
                    before.push(needs);
                    group.push(units.len());
                    units.push(Unit {
                        color: threads.iter().position(|x| *x == t).unwrap_or(0),
                        copy,
                        of: o,
                        thread: if piece.is_some() { t } else { o.thread },
                        piece,
                    });
                }
            }
        }
        let colors: Vec<usize> = units.iter().map(|u| u.color).collect();
        let blocks = emb_model::letter_colors::fewest_blocks(&colors, threads.len(), &before);
        let mut add = |out: &mut Design, copy: usize, o: &emb_model::DesignObject, thread, kind| {
            let id = out.add_object(thread, kind);
            ids[copy].insert(o.id, id);
            if let Some(n) = out.object_mut(id) {
                n.name = o.name.clone();
                n.functions = o.functions;
                n.stitch_functions = o.stitch_functions.clone();
                n.start = o.start;
                n.end = o.end;
            }
        };
        for u in blocks.into_iter().flat_map(|b| b.1) {
            let u = &units[u];
            let kind = u.piece.clone().unwrap_or_else(|| u.of.kind.clone());
            add(&mut out, u.copy, u.of, u.thread, kind);
            let host = |id| {
                let mut at = id;
                while let Some(i) = inside[u.copy].get(&at) {
                    at = i.host;
                }
                at
            };
            let guests = moved[u.copy]
                .iter()
                .filter(|g| g.id != u.of.id && host(g.id) == u.of.id);
            for g in guests {
                add(&mut out, u.copy, g, g.thread, g.kind.clone());
            }
        }
    }
    // An object that sews inside another one sews in the copy of that one.
    for ids in &ids {
        out.settle_copies(ids);
    }
    Ok((out, middles))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use emb_model::{Lettering, Rgb, TeamColumn};

    use super::*;
    use crate::bundled;

    fn team() -> (Design, TeamNames) {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut d = Design::new("Team");
        let navy = d.add_thread("Navy", Rgb(25, 35, 90));
        let red = d.add_thread("Red", Rgb(200, 30, 45));
        let mut name = Lettering::new("NAME", crate::LetterSource::font_ref(&f), 12.0, Point::new(0.0, -10.0));
        name.justify = emb_model::Justify::Center;
        relayout(&mut name, &f);
        let mut number = Lettering::new("00", crate::LetterSource::font_ref(&f), 25.0, Point::new(0.0, 25.0));
        number.justify = emb_model::Justify::Center;
        relayout(&mut number, &f);
        let a = d.add_object(navy, ObjectKind::Lettering(Box::new(name)));
        let b = d.add_object(red, ObjectKind::Lettering(Box::new(number)));
        let mut tn = TeamNames {
            columns: vec![
                TeamColumn {
                    object: a,
                    title: "Name".into(),
                    max_width_mm: Some(60.0),
                    shown_height_mm: None,
                    file_only: false,
                },
                TeamColumn {
                    object: b,
                    title: "Number".into(),
                    max_width_mm: None,
                    shown_height_mm: None,
                    file_only: false,
                },
            ],
            rows: vec![],
        };
        tn.import_text("Anna,7\nMaximiliana Longname,12\nLee,\n", false);
        (d, tn)
    }

    fn fonts() -> impl FnMut(&FontRef) -> Option<AnyFont> {
        let f = Arc::new(bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap());
        move |_| Some(AnyFont::Embroidery(f.clone()))
    }

    #[test]
    fn each_row_gets_its_values() {
        let (d, tn) = team();
        let mut font = fonts();
        let anna = row_design(&d, &tn, &tn.rows[0], &mut font).unwrap();
        let ObjectKind::Lettering(l) = &anna.objects()[0].kind else {
            panic!()
        };
        assert_eq!(l.text, "Anna");
        // A long name gets smaller to fit 60 mm.
        let long = row_design(&d, &tn, &tn.rows[1], &mut font).unwrap();
        let ObjectKind::Lettering(l) = &long.objects()[0].kind else {
            panic!()
        };
        let w = l
            .parts()
            .filter_map(|p| p.control_bbox())
            .reduce(BBox::union)
            .unwrap()
            .width();
        assert!(w <= 60.5 && l.height_mm < 12.0, "{w} {}", l.height_mm);
        // The initials of a row get the forms of a monogram font (P32).
        let mut mono = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        mono.special = Some(crate::special::Special::Monogram);
        let mono = Arc::new(mono);
        let mut row = tn.rows[0].clone();
        row.values[0] = "ABC".into();
        let abc = row_design(&d, &tn, &row, &mut |_| Some(AnyFont::Embroidery(mono.clone()))).unwrap();
        let ObjectKind::Lettering(l) = &abc.objects()[0].kind else {
            panic!()
        };
        assert_eq!(l.text, "aB\u{E102}");
        // No number: no number object.
        let lee = row_design(&d, &tn, &tn.rows[2], &mut font).unwrap();
        assert_eq!(lee.objects().len(), 1);
    }

    #[test]
    fn all_names_in_one_design_color_by_color() {
        let (d, mut tn) = team();
        tn.rows[0].quantity = 2;
        let mut font = fonts();
        let all = layout_design(&d, &tn, &mut font, 200.0, 10.0).unwrap();
        // 4 copies; Lee has no number: 4 names and 3 numbers.
        assert_eq!(all.objects().len(), 7);
        let threads: Vec<ThreadId> = all.objects().iter().map(|o| o.thread).collect();
        let changes = threads.windows(2).filter(|w| w[0] != w[1]).count();
        assert_eq!(changes, 1, "all names, then all numbers");
        // The copies do not overlap.
        let boxes: Vec<BBox> = all.objects()[..4].iter().filter_map(|o| o.control_bbox()).collect();
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                let overlap = a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y;
                assert!(!overlap, "{i} {j}");
            }
        }
    }

    /// Forty names in a small hoop: as many hoopings as they need, each full
    /// but the last, and each sews color by color (P32, ADR 0345).
    #[test]
    fn forty_names_go_on_in_the_next_hoopings() {
        let (mut d, mut tn) = team();
        tn.rows.clear();
        let list: Vec<String> = (1..=40).map(|i| format!("Player{i};{i}")).collect();
        tn.import_text(&list.join("\n"), false);
        // A column for the file changes nothing in the stitches.
        tn.columns.push(TeamColumn::for_file("Order"));
        tn.fit_rows();
        for quarter in 0..2 {
            let page = Page {
                width_mm: 170.0,
                height_mm: 110.0,
                step_mm: 230.0,
            };
            let (all, middles) = layout_pages(&d, &tn, &mut fonts(), page, 10.0).unwrap();
            assert!(middles.len() > 1 && middles.len() < 40, "{}", middles.len());
            // The next hooping is to the right.
            assert!(middles.windows(2).all(|w| (w[1].x - w[0].x - 230.0).abs() < 1e-9));
            assert_eq!(all.rotation.degrees(), 0);
            let page_of = |o: &emb_model::DesignObject| {
                let b = o.control_bbox().unwrap();
                middles.iter().position(|m| {
                    (b.min.x - m.x).abs() <= 85.5
                        && (b.max.x - m.x).abs() <= 85.5
                        && (b.min.y - m.y).abs() <= 55.5
                        && (b.max.y - m.y).abs() <= 55.5
                })
            };
            let pages: Vec<usize> = all
                .objects()
                .iter()
                .map(|o| page_of(o).expect("in a hooping"))
                .collect();
            assert_eq!(pages.len(), 80, "a name and a number each");
            assert!(pages.windows(2).all(|w| w[0] <= w[1]), "one hooping after the other");
            for p in 0..middles.len() {
                let threads: Vec<ThreadId> = (all.objects().iter().zip(&pages))
                    .filter(|(_, x)| **x == p)
                    .map(|(o, _)| o.thread)
                    .collect();
                assert!(threads.len() > 1);
                assert_eq!(
                    threads.windows(2).filter(|w| w[0] != w[1]).count(),
                    1,
                    "hooping {p}, {quarter}"
                );
            }
            d.rotation = d.rotation.turned_cw();
        }
        for r in &mut tn.rows {
            r.quantity = 999;
        }
        let small = Page {
            width_mm: 50.0,
            height_mm: 50.0,
            step_mm: 100.0,
        };
        tn.rows.truncate(1);
        let e = layout_pages(&d, &tn, &mut fonts(), small, 10.0).unwrap_err();
        assert!(e.contains("999"), "{e}");
    }

    #[test]
    fn a_name_with_letter_spacing_keeps_the_width_limit() {
        let (mut d, tn) = team();
        let id = tn.columns[0].object;
        if let Some(o) = d.object_mut(id)
            && let ObjectKind::Lettering(l) = &mut o.kind
        {
            l.letter_spacing_mm = 2.0;
        }
        let mut font = fonts();
        let r = row_design(&d, &tn, &tn.rows[1], &mut font).unwrap(); // Maximiliana Longname
        let w = r.bbox_of(&[id]).unwrap().width();
        assert!(w <= 60.5, "{w}"); // now clearly more than 60
    }

    /// The review of P27: letters in threads of their own sew color by color
    /// over all the names, and a piece stays a piece after a new layout.
    #[test]
    fn colored_letters_sew_color_by_color_over_all_the_names() {
        let (mut d, mut tn) = team();
        tn.columns.truncate(1);
        tn.rows.clear();
        tn.import_text("NAME\nNAMES\nNAMEN\nNAMED\nNAME 5\nNAME 6", false);
        let blue = d.add_thread("Blue", Rgb(20, 40, 220));
        let id = tn.columns[0].object;
        let number = d.objects()[1].id;
        d.remove_object(number);
        let own = d.object(id).unwrap().thread;
        if let Some(ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
            l.edit_mut(0).thread = Some(blue);
            l.edit_mut(2).thread = Some(blue);
        }
        let mut font = fonts();
        let all = layout_design(&d, &tn, &mut font, 200.0, 10.0).unwrap();
        let threads: Vec<ThreadId> = all.objects().iter().flat_map(|o| o.sew_threads()).collect();
        let changes = threads.windows(2).filter(|w| w[0] != w[1]).count();
        assert_eq!((threads.len(), changes), (12, 1));
        assert_eq!(all.sewn_color_blocks().len(), 2);
        let parts = |o: &emb_model::DesignObject| match &o.kind {
            ObjectKind::Lettering(l) => l.parts().count(),
            _ => 0,
        };
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        for o in all.objects() {
            let mut again = (**o).clone();
            let ObjectKind::Lettering(l) = &mut again.kind else {
                panic!()
            };
            l.satin.spacing_mm = 0.5;
            relayout(l, &f);
            assert_eq!(parts(&again), parts(o));
            assert!(parts(o) > 0);
        }
        assert!(own != blue);
    }

    /// The threads of letters go to the names by their places, and other
    /// changes of a letter only to the same letter (ADR 0297).
    #[test]
    fn a_thread_goes_to_the_letter_at_the_same_place() {
        let (mut d, mut tn) = team();
        tn.columns.truncate(1);
        tn.rows.clear();
        tn.import_text("Anna\nNora\nLee", false);
        let blue = d.add_thread("Blue", Rgb(20, 40, 220));
        let id = tn.columns[0].object;
        if let Some(ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
            l.edit_mut(0).thread = Some(blue);
            l.edit_mut(0).kern_mm = 2.0;
        }
        let mut font = fonts();
        let edit = |d: &Design| match &d.object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (l.edit(0).unwrap().clone(), l.edits.len()),
            _ => panic!(),
        };
        for (row, kern) in tn.rows.iter().zip([0.0, 2.0, 0.0]) {
            let (e, n) = edit(&row_design(&d, &tn, row, &mut font).unwrap());
            assert_eq!((e.thread, e.kern_mm, n), (Some(blue), kern, 1), "{row:?}");
        }
        // All copies: the first letters in one block.
        let all = layout_design(&d, &tn, &mut font, 200.0, 10.0).unwrap();
        assert_eq!(all.threads_in_a_row().len(), 3, "navy, blue, and the red number");
        assert_eq!(all.objects().len(), 9);
    }

    /// The copy of an object with another one in it has the copy of that one,
    /// not another object (the independent review).
    #[test]
    fn objects_in_objects_stay_in_their_copy() {
        let (mut d, tn) = team();
        let (host, guest) = (tn.columns[1].object, tn.columns[0].object);
        let place = emb_model::StitchPlace::at(Point::new(0.0, 20.0));
        assert_eq!(d.insert_into(host, place, &[guest]), 1);
        let all = layout_design(&d, &tn, &mut fonts(), 200.0, 10.0).unwrap();
        let inside = all.inserted();
        // Anna and Maximiliana; Lee has no number.
        assert_eq!(inside.len(), 2);
        let text = |id| match &all.object(id).unwrap().kind {
            ObjectKind::Lettering(l) => l.text.clone(),
            _ => String::new(),
        };
        let mut pairs: Vec<(String, String)> = inside.iter().map(|(g, i)| (text(i.host), text(*g))).collect();
        pairs.sort();
        assert_eq!(pairs[0], ("12".into(), "Maximiliana Longname".into()));
        assert_eq!(pairs[1], ("7".into(), "Anna".into()));
    }
}
