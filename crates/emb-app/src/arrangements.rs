//! The Arrangements window (P6 Milestone 3, P30 Milestone 4, ADR 0314): a
//! mirror copy, an array, a wreath or a kaleidoscope of the selection, with
//! a live preview.
//!
//! The preview and the button go through one function ([`make`]), so what
//! the canvas shows is what the button makes. The engine work is in
//! `emb_model::arrange` and `emb_model::copies`; copies that touch become
//! one object with `join::merge_copies`.

use eframe::egui;
use emb_model::arrange::MAX_ARRANGED;
use emb_model::{Arrangement, ArrayWays, Design, ObjectId, WreathWays};

use crate::app::AppState;
use crate::artwork::{count, number};
use crate::i18n::{fill, tr};

/// The kind of arrangement that the window makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArrangeKind {
    Mirror,
    #[default]
    Array,
    Wreath,
    Kaleidoscope,
}

/// The values of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrangeWindow {
    pub open: bool,
    pub kind: ArrangeKind,
    pub mirror_gap_mm: f64,
    /// Mirror copies to the right and below.
    pub mirror_h: bool,
    pub mirror_v: bool,
    pub rows: u32,
    pub columns: u32,
    pub gap_x_mm: f64,
    pub gap_y_mm: f64,
    pub ways: ArrayWays,
    pub count: u32,
    pub radius_mm: f64,
    /// The radius across while the wreath is an oval.
    pub oval: bool,
    pub across_mm: f64,
    pub upright: bool,
    /// Copies that touch become one object.
    pub merge: bool,
}

impl Default for ArrangeWindow {
    fn default() -> Self {
        ArrangeWindow {
            open: false,
            kind: ArrangeKind::default(),
            mirror_gap_mm: 2.0,
            mirror_h: true,
            mirror_v: false,
            rows: 2,
            columns: 3,
            gap_x_mm: 5.0,
            gap_y_mm: 5.0,
            ways: ArrayWays::default(),
            count: 6,
            radius_mm: 30.0,
            oval: false,
            across_mm: 45.0,
            upright: false,
            merge: false,
        }
    }
}

impl ArrangeWindow {
    /// The arrangement of the values.
    pub fn arrangement(&self) -> Arrangement {
        match self.kind {
            ArrangeKind::Mirror => Arrangement::MirrorMerge {
                horizontal: self.mirror_h,
                vertical: self.mirror_v,
                gap_mm: self.mirror_gap_mm,
            },
            ArrangeKind::Array => Arrangement::Array {
                rows: self.rows,
                columns: self.columns,
                gap_x_mm: self.gap_x_mm,
                gap_y_mm: self.gap_y_mm,
                ways: self.ways,
            },
            ArrangeKind::Wreath => Arrangement::Wreath {
                count: self.count,
                radius_mm: self.radius_mm,
                ways: WreathWays {
                    across_mm: self.oval.then_some(self.across_mm),
                    upright: self.upright,
                },
            },
            ArrangeKind::Kaleidoscope => Arrangement::Kaleidoscope {
                count: self.count,
                radius_mm: self.radius_mm,
            },
        }
    }
}

/// Makes the arrangement of the objects `ids`: the objects and their copies,
/// or with `merge` the objects that they become. Also the number of copies.
pub fn make(d: &mut Design, ids: &[ObjectId], a: &Arrangement, merge: bool) -> (Vec<ObjectId>, usize) {
    let ids = d.with_inserted(ids);
    let copies = d.arrange_copies(&ids, a);
    let n = copies.iter().map(Vec::len).sum();
    let mut sets = vec![ids];
    sets.extend(copies);
    if merge {
        (crate::join::merge_copies(d, &sets), n)
    } else {
        (sets.concat(), n)
    }
}

impl AppState {
    /// Adds the copies of an arrangement of the selection. One undo step.
    pub fn arrange_selection(&mut self, a: &Arrangement, merge: bool) {
        let ids = self.sel();
        if ids.is_empty() {
            self.message = tr("Select objects first.").into();
            return;
        }
        if a.copies() == 0 || too_many(self.doc.design(), &ids, a) {
            self.message = tr("Too many or no copies: change the numbers.").into();
            return;
        }
        // The preview has made it already.
        let made = self.made_preview(values(a, merge));
        let (all, n) = self.doc.edit(tr("Arrange copies"), |d| match made {
            Some(m) => {
                *d = m.design.clone();
                (m.ids.clone(), m.copies)
            }
            None => make(d, &ids, a, merge),
        });
        self.message = fill("{} copies added.", &[&n]);
        self.selection.set_all(all);
    }
}

/// The values of a preview.
fn values(a: &Arrangement, merge: bool) -> String {
    format!("{a:?} {merge}")
}

fn too_many(d: &Design, ids: &[ObjectId], a: &Arrangement) -> bool {
    a.copies().saturating_mul(d.with_inserted(ids).len()) > MAX_ARRANGED
}

/// The Arrangements window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.artwork.arrange.open {
        return;
    }
    let mut w = st.artwork.arrange.clone();
    let ids = st.sel();
    let size = st
        .doc
        .design()
        .screen_bbox_of(&ids)
        .map_or((0.0, 0.0), |b| (b.width(), b.height()));
    let too_many = too_many(st.doc.design(), &ids, &w.arrangement());
    let (mut open, mut apply) = (true, false);
    let id = egui::Id::new("Arrangements");
    crate::dock::docked(
        crate::kit::Window::new(tr("Arrangements")).id(id),
        ctx,
        id,
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .show(ctx, |ui| {
        let mut kind = w.kind;
        crate::kit::choice(
            ui,
            &mut kind,
            &[
                (
                    ArrangeKind::Mirror,
                    tr("Mirror"),
                    tr("A mirror copy next to the selection."),
                ),
                (
                    ArrangeKind::Array,
                    tr("Rows and columns"),
                    tr("Copies in rows and columns."),
                ),
                (
                    ArrangeKind::Wreath,
                    tr("Wreath"),
                    tr("Copies round a center below the selection."),
                ),
                (
                    ArrangeKind::Kaleidoscope,
                    tr("Kaleidoscope"),
                    tr("A wreath with a mirror copy in each part."),
                ),
            ],
        );
        w.kind = kind;
        ui.add_space(6.0);
        match w.kind {
            ArrangeKind::Mirror => {
                ui.checkbox(&mut w.mirror_h, tr("Right"));
                ui.checkbox(&mut w.mirror_v, tr("Below"));
                number(
                    ui,
                    tr("Gap"),
                    tr("The space between the selection and its mirror copy."),
                    &mut w.mirror_gap_mm,
                    -100.0..=100.0,
                );
            }
            ArrangeKind::Array => array_ui(ui, &mut w, size),
            ArrangeKind::Wreath | ArrangeKind::Kaleidoscope => ring_ui(ui, &mut w),
        }
        ui.separator();
        ui.checkbox(&mut w.merge, tr("Merge copies that touch"))
            .on_hover_text(tr(
                "Fills that overlap become one fill. Lines and columns whose ends meet become one line or column. The others stay copies.",
            ));
        if ids.is_empty() {
            ui.weak(tr("Select objects first."));
        } else if too_many {
            ui.weak(tr("Too many or no copies: change the numbers."));
        } else {
            // A merge of many copies needs time (`show_slow_preview`).
            let ready = !w.merge || st.made_preview(values(&w.arrangement(), true)).is_some();
            ui.weak(match (ready, w.arrangement().copies()) {
                (false, _) => tr("The copies are being merged…").into(),
                (true, 1) => tr("The canvas shows 1 copy.").into(),
                (true, n) => fill("The canvas shows {} copies.", &[&n]),
            });
        }
        let ready = !w.merge || st.ghost.is_some();
        let can = ready && !ids.is_empty() && !too_many && w.arrangement().copies() > 0;
        apply = crate::kit::main_button(ui, can, tr("Make Copies")).clicked();
    });
    w.open = open;
    let (a, merge) = (w.arrangement(), w.merge);
    st.artwork.arrange = w;
    if apply {
        st.arrange_selection(&a, merge);
    } else if open && !ids.is_empty() && !too_many && a.copies() > 0 {
        if merge {
            st.show_slow_preview(ctx, values(&a, true), move |d| make(d, &ids, &a, true));
        } else {
            st.show_preview(values(&a, false), |d| make(d, &ids, &a, false).0);
        }
    }
}

fn array_ui(ui: &mut egui::Ui, w: &mut ArrangeWindow, size: (f64, f64)) {
    count(ui, tr("Number of rows"), &mut w.rows, 1..=100);
    count(ui, tr("Number of columns"), &mut w.columns, 1..=100);
    let mut by_centers = w.ways.by_centers;
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Distance"));
        crate::kit::choice(
            ui,
            &mut by_centers,
            &[
                (
                    false,
                    tr("Between edges"),
                    tr("The space between two copies. A negative value lets them overlap."),
                ),
                (
                    true,
                    tr("Center to center"),
                    tr("The distance from one copy to the next."),
                ),
            ],
        );
    });
    if by_centers != w.ways.by_centers {
        // The copies stay where they are.
        let k = if by_centers { 1.0 } else { -1.0 };
        w.gap_x_mm += k * size.0;
        w.gap_y_mm += k * size.1;
        w.ways.by_centers = by_centers;
    }
    let (across, down) = if by_centers {
        (tr("Distance across"), tr("Distance down"))
    } else {
        (tr("Gap across"), tr("Gap down"))
    };
    number(
        ui,
        across,
        tr("Between two columns."),
        &mut w.gap_x_mm,
        -1000.0..=1000.0,
    );
    number(ui, down, tr("Between two rows."), &mut w.gap_y_mm, -1000.0..=1000.0);
    ui.separator();
    ui.strong(tr("Every second row"));
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Moved by"))
            .on_hover_text(tr("Every second row starts this far to the right, as bricks."));
        ui.add({
            use crate::workspace::Length;
            crate::workspace::drag(&mut w.ways.shift_mm)
                .range(-1000.0..=1000.0)
                .clamp_existing_to_range(false)
                .speed(0.1)
                .fixed_decimals(1)
                .length()
        });
        if ui
            .button(tr("Half"))
            .on_hover_text(tr("Half of the distance between two columns."))
            .clicked()
        {
            let step = if by_centers { w.gap_x_mm } else { w.gap_x_mm + size.0 };
            w.ways.shift_mm = step / 2.0;
        }
    });
    ui.checkbox(&mut w.ways.mirror_h, tr("Mirrored left-right"));
    ui.checkbox(&mut w.ways.mirror_v, tr("Mirrored up-down"));
}

fn ring_ui(ui: &mut egui::Ui, w: &mut ArrangeWindow) {
    // The selection is one of them.
    count(ui, tr("Number in the ring"), &mut w.count, 2..=500);
    let wreath = w.kind == ArrangeKind::Wreath;
    let radius = if wreath && w.oval {
        tr("Radius down")
    } else {
        tr("Radius")
    };
    number(
        ui,
        radius,
        tr("The distance from the middle of the selection to the center, which is below it."),
        &mut w.radius_mm,
        0.0..=1000.0,
    );
    if !wreath {
        return;
    }
    ui.checkbox(&mut w.oval, tr("Oval")).on_hover_text(tr(
        "Another radius across than down. The copies have the same distance along the oval.",
    ));
    if w.oval {
        number(
            ui,
            tr("Radius across"),
            tr("Half of the width of the oval."),
            &mut w.across_mm,
            0.0..=1000.0,
        );
    }
    ui.checkbox(&mut w.upright, tr("Copies stay upright"))
        .on_hover_text(tr("The copies do not turn round the center."));
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point};
    use emb_model::ObjectKind;

    use super::*;
    use crate::test_util::{Harness, rect_at};

    fn kinds() -> Vec<ArrangeWindow> {
        let base = ArrangeWindow::default();
        let mut all = vec![base.clone()];
        for (h, v) in [(true, false), (false, true), (true, true)] {
            all.push(ArrangeWindow {
                kind: ArrangeKind::Mirror,
                mirror_h: h,
                mirror_v: v,
                ..base.clone()
            });
        }
        all.push(ArrangeWindow {
            rows: 4,
            gap_x_mm: 12.0,
            gap_y_mm: 9.0,
            ways: ArrayWays {
                by_centers: true,
                shift_mm: 6.0,
                mirror_h: true,
                mirror_v: true,
            },
            ..base.clone()
        });
        for (oval, upright) in [(false, false), (true, false), (true, true)] {
            all.push(ArrangeWindow {
                kind: ArrangeKind::Wreath,
                oval,
                upright,
                ..base.clone()
            });
        }
        all.push(ArrangeWindow {
            kind: ArrangeKind::Kaleidoscope,
            ..base
        });
        all
    }

    /// The canvas shows the outlines of exactly the objects that the button
    /// makes, for each kind, with and without the merge.
    #[test]
    fn the_preview_is_the_result() {
        for w in kinds() {
            for merge in [false, true] {
                let mut h = Harness::empty();
                let a = rect_at(&mut h, 0.0);
                let line = h.st.doc.edit("t", |d| {
                    let t = d.objects()[0].thread;
                    let path = Path::new()
                        .move_to(Point::new(0.0, 40.0))
                        .line_to(Point::new(20.0, 45.0));
                    d.add_object(
                        t,
                        ObjectKind::Running {
                            path,
                            params: Default::default(),
                        },
                    )
                });
                h.st.selection.set_all(vec![a, line]);
                h.st.artwork.arrange = ArrangeWindow {
                    open: true,
                    merge,
                    ..w.clone()
                };
                let ctx = h.ctx.clone();
                let before = h.st.doc.state_id();
                for _ in 0..500 {
                    ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), &mut h.st))
                        .textures_delta
                        .clear();
                    if h.st.ghost.is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                assert_eq!(h.st.doc.state_id(), before, "a preview changes nothing");
                assert_eq!(h.st.made_preview(values(&w.arrangement(), merge)).is_some(), merge);
                let ghost = h.st.ghost.clone().expect("a preview");
                h.st.arrange_selection(&w.arrangement(), merge);
                let d = h.st.doc.design();
                let ids = h.st.selection.ids().to_vec();
                let made = crate::ghost::outlines(d, &ids);
                assert_eq!(ghost.lines, made, "{w:?} merge {merge}");
                h.st.doc.undo();
                assert_eq!(h.st.doc.design().objects().len(), 2, "one undo step");
            }
        }
    }

    #[test]
    fn copies_that_overlap_merge() {
        let mut h = Harness::empty();
        let a = rect_at(&mut h, 0.0);
        let b = h.st.doc.design().object(a).unwrap().control_bbox().unwrap();
        h.st.selection.set(a);
        // Three in a row that overlap, and a second row that does not touch.
        let w = ArrangeWindow {
            gap_x_mm: -2.0,
            gap_y_mm: 10.0,
            ..Default::default()
        };
        h.st.arrange_selection(&w.arrangement(), true);
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 2);
        let first: BBox = d.objects()[0].control_bbox().unwrap();
        assert!((first.width() - (3.0 * b.width() - 4.0)).abs() < 1e-6, "{first:?}");
        // Mirror copies of a line whose end is at the mirror make one line.
        let mut h = Harness::empty();
        let id = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let path = Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 5.0));
            d.add_object(
                t,
                ObjectKind::Running {
                    path,
                    params: Default::default(),
                },
            )
        });
        h.st.selection.set(id);
        let w = ArrangeWindow {
            kind: ArrangeKind::Mirror,
            mirror_gap_mm: 0.0,
            ..Default::default()
        };
        h.st.arrange_selection(&w.arrangement(), true);
        assert_eq!(h.st.doc.design().objects().len(), 1);
        assert_eq!(h.st.selection.ids().len(), 1);
    }

    /// 500 copies of a real shape (600 points): the merge does not hold the
    /// window, the preview is not made again in each frame, and the button
    /// puts in what the preview made.
    #[test]
    fn a_merge_of_five_hundred_copies_does_not_hold_the_window() {
        let mut h = Harness::empty();
        let id = h.st.doc.edit("t", |d| {
            let t = d.add_thread("a", emb_model::Rgb(1, 2, 3));
            let pts: Vec<Point> = (0..600)
                .map(|k| {
                    let a = f64::from(k) / 600.0 * std::f64::consts::TAU;
                    let r = 9.0 + (a * 9.0).sin();
                    Point::new(r * a.cos(), r * a.sin())
                })
                .collect();
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::polygon(&pts),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            )
        });
        h.st.selection.set(id);
        h.st.artwork.arrange = ArrangeWindow {
            open: true,
            rows: 20,
            columns: 25,
            gap_x_mm: -2.0,
            gap_y_mm: -2.0,
            merge: true,
            ..Default::default()
        };
        let ctx = h.ctx.clone();
        let start = std::time::Instant::now();
        let mut longest = std::time::Duration::ZERO;
        let mut frames = 0;
        while h.st.ghost.is_none() {
            let t = std::time::Instant::now();
            ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), &mut h.st))
                .textures_delta
                .clear();
            longest = longest.max(t.elapsed());
            frames += 1;
            assert!(start.elapsed().as_secs() < 120, "it ends");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        println!("{frames} frames, the longest {longest:?}, all {:?}", start.elapsed());
        // (A test computer with other work is slow.)
        assert!(longest.as_secs_f64() < 1.0, "{longest:?}");
        assert!(!h.st.ghost.as_ref().unwrap().lines.is_empty());
        let t = std::time::Instant::now();
        let a = h.st.artwork.arrange.arrangement();
        h.st.arrange_selection(&a, true);
        assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());
        assert_eq!(h.st.doc.design().objects().len(), 1);
        assert_eq!(h.st.selection.len(), 1);
        h.st.doc.undo();
        assert_eq!(h.st.selection.ids().len(), 1);
    }

    /// A copy is the whole object: a two-color text, letters of fabric, a
    /// piece with a picture and frame-out, a monogram with ornaments, locked
    /// objects and objects inside others keep their threads, pictures and
    /// functions in each arrangement, in Duplicate and in Copy Again; and the
    /// copies sew in hoopings.
    #[test]
    fn copies_keep_threads_pictures_and_functions() {
        use emb_model::{AppliquePiece, FabricFit, FabricPicture, Ornament, OrnamentShape, OrnamentSpot, Rgb};
        let mut h = Harness::empty();
        let picture = |name: &str| FabricPicture {
            id: 0,
            name: name.into(),
            data: std::sync::Arc::new(name.as_bytes().to_vec()),
            pixels: (20, 10),
            width_mm: 80.0,
            color: Rgb(200, 100, 50),
        };
        let square = |x: f64, y: f64| Path::rect(BBox::new(Point::new(x, y), Point::new(x + 15.0, y + 15.0)));
        let block = emb_letter::bundled::embroidery("Block Sans").unwrap();
        // A monogram with an ornament of the shapes, and one of a design.
        let mut spec = emb_model::MonogramSpec::new(emb_letter::LetterSource::font_ref(&block));
        for (shape, spot) in [
            (OrnamentShape::Star, OrnamentSpot::Top),
            (OrnamentShape::Heart, OrnamentSpot::Bottom),
        ] {
            spec.more_ornaments.push(Ornament::new(shape, spot, Rgb(9, 99, 9)));
        }
        h.st.open_monogram();
        h.st.monogram_window.spec = spec;
        h.st.place_monogram();
        assert!(h.st.doc.design().objects().len() >= 3);
        h.st.doc.edit("t", |d| {
            let red = d.add_thread("Red", Rgb(200, 0, 0));
            let blue = d.add_thread("Blue", Rgb(0, 0, 200));
            let dots = d.add_fabric_picture(picture("dots"));
            let mut two = emb_model::Lettering::new(
                "HI",
                emb_letter::LetterSource::font_ref(&block),
                15.0,
                Point::new(60.0, 0.0),
            );
            two.edit_mut(1).thread = Some(blue);
            emb_letter::relayout(&mut two, &block);
            d.add_object(red, ObjectKind::Lettering(Box::new(two)));
            // Letters of fabric.
            let mut f = block.clone();
            f.family = "Fabric".into();
            f.special = Some(emb_letter::special::Special::Applique);
            let a = f.letters.get_mut(&'A').unwrap();
            a.parts = vec![ObjectKind::Applique {
                pieces: vec![AppliquePiece::new(square(0.0, -15.0), Vec::new())],
                params: Default::default(),
            }];
            (a.fixed, a.tuning) = (false, Vec::new());
            let mut l = emb_model::Lettering::new(
                "A",
                emb_letter::LetterSource::font_ref(&f),
                20.0,
                Point::new(100.0, 0.0),
            );
            emb_letter::special::set_up(d, &mut l, None, &f, None);
            emb_letter::relayout(&mut l, &f);
            d.add_object(red, ObjectKind::Lettering(Box::new(l)));
            // A piece with a picture and frame-out, locked, with a line inside.
            let mut piece = AppliquePiece::new(square(0.0, 60.0), Vec::new());
            piece.picture = Some(FabricFit::new(dots));
            let host = d.add_object(
                red,
                ObjectKind::Applique {
                    pieces: vec![piece],
                    params: emb_model::AppliqueParams {
                        frame_out: true,
                        ..Default::default()
                    },
                },
            );
            d.object_mut(host).unwrap().locked = true;
            let fill = d.add_object(
                blue,
                ObjectKind::Fill {
                    outer: square(40.0, 60.0),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            );
            let guest = d.add_object(
                red,
                ObjectKind::Fill {
                    outer: square(42.0, 62.0),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            );
            d.insert_into(fill, emb_model::StitchPlace::at(Point::new(47.0, 67.0)), &[guest]);
        });
        let all: Vec<ObjectId> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        type What = (Vec<emb_model::ThreadId>, Vec<Option<u32>>, usize, bool, bool, String);
        let what = |d: &Design, id: ObjectId| -> What {
            let o = d.object(id).unwrap();
            let pictures = match &o.kind {
                ObjectKind::Applique { pieces, .. } => pieces.iter().map(|p| p.picture.map(|f| f.picture)).collect(),
                _ => Vec::new(),
            };
            let frame_out = matches!(&o.kind, ObjectKind::Applique { params, .. } if params.frame_out);
            (
                o.sew_threads(),
                pictures,
                o.stitch_functions.len(),
                o.locked,
                frame_out,
                o.type_name().into(),
            )
        };
        let n = all.len();
        let before: Vec<What> = all.iter().map(|id| what(h.st.doc.design(), *id)).collect();
        assert!(before.iter().any(|w| w.0.len() > 1) && before.iter().any(|w| w.4 && w.1[0].is_some()));
        let threads = h.st.doc.design().threads.len();
        let check = |h: &Harness, name: &str| {
            let d = h.st.doc.design();
            let ids: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
            assert!(ids.len() > n && ids.len().is_multiple_of(n), "{name}: {}", ids.len());
            for (k, id) in ids.iter().enumerate() {
                assert_eq!(what(d, *id), before[k % n], "{name}: object {k}");
            }
            assert_eq!((d.threads.len(), d.fabric_pictures.len()), (threads, 1), "{name}");
            // Each copy has its own object inside.
            let inside = d.inserted();
            assert_eq!(inside.len(), ids.len() / n, "{name}");
            emb_model::project::checked_string(d).expect("it can be saved");
        };
        let select = |h: &mut Harness| h.st.selection.set_all(all.clone());
        for w in kinds() {
            for merge in [false, true] {
                if merge && w.kind == ArrangeKind::Kaleidoscope {
                    continue;
                }
                let mut a = w.arrangement();
                // Far from each other, so a merge joins nothing.
                match &mut a {
                    Arrangement::Array { gap_x_mm, gap_y_mm, .. } => (*gap_x_mm, *gap_y_mm) = (400.0, 400.0),
                    Arrangement::Wreath { radius_mm, ways, .. } => {
                        *radius_mm = 900.0;
                        ways.across_mm = ways.across_mm.map(|_| 990.0);
                    }
                    Arrangement::Kaleidoscope { radius_mm, .. } => *radius_mm = 900.0,
                    Arrangement::MirrorMerge { gap_mm, .. } => *gap_mm = 50.0,
                }
                select(&mut h);
                h.st.arrange_selection(&a, merge);
                check(&h, &format!("{a:?} {merge}"));
                h.st.doc.undo();
            }
        }
        select(&mut h);
        h.st.duplicate_selection();
        h.st.nudge_selection(0.0, 150.0);
        check(&h, "Duplicate");
        h.st.copy_again();
        check(&h, "Copy Again");
        assert_eq!(h.st.doc.design().objects().len(), 3 * n);
        // In hoopings: each piece keeps its picture.
        h.st.doc.edit("hoop", |d| {
            d.hoop.selection = emb_model::HoopSelection::Preset {
                id: "medium_130x180".into(),
            };
        });
        h.st.auto_layout();
        let d = h.st.doc.design();
        let parts = d.hoopings_of(&h.st.hoops).unwrap();
        assert!(parts.len() > 1);
        let mut pieces = 0;
        for part in &parts {
            for o in part.design.objects() {
                if let ObjectKind::Applique { pieces: p, .. } = &o.kind {
                    assert!(p.iter().all(|p| p.picture.is_some()));
                    pieces += p.len();
                }
            }
        }
        assert!(pieces >= 3, "{pieces}");
    }

    /// In a turned design, "right" and "down" are right and down on the
    /// screen, and the size of the window is the size on the screen.
    #[test]
    fn the_directions_are_those_of_the_screen() {
        for turns in 0..4 {
            let mut h = Harness::empty();
            h.st.doc.edit("t", |d| {
                for _ in 0..turns {
                    d.rotation = d.rotation.turned_cw();
                }
            });
            let a = rect_at(&mut h, 0.0);
            let size = |h: &Harness, id| {
                let b = h.st.doc.design().screen_bbox_of(&[id]).unwrap();
                (b.width(), b.height(), b.center())
            };
            let (w, t, c) = size(&h, a);
            let array = |rows, columns| Arrangement::Array {
                rows,
                columns,
                gap_x_mm: 5.0,
                gap_y_mm: 7.0,
                ways: Default::default(),
            };
            let mirror = Arrangement::MirrorMerge {
                horizontal: true,
                vertical: false,
                gap_mm: 5.0,
            };
            let wreath = Arrangement::Wreath {
                count: 2,
                radius_mm: 30.0,
                ways: Default::default(),
            };
            for (a_, want) in [
                (array(1, 2), Point::new(w + 5.0, 0.0)),
                (array(2, 1), Point::new(0.0, t + 7.0)),
                (mirror, Point::new(w + 5.0, 0.0)),
                (wreath, Point::new(0.0, 60.0)),
            ] {
                h.st.selection.set(a);
                h.st.arrange_selection(&a_, false);
                let new = h.id(1);
                let got = size(&h, new).2 - c;
                assert!(got.distance(want) < 1e-6, "{turns} {a_:?}: {got:?}");
                h.st.doc.undo();
            }
        }
    }
}
