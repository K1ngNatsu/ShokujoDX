//! The shape library (P30 Milestone 5, ADR 0316): a window with pictures of
//! the shapes of `emb_model::shape_library`, and the tool that puts the
//! chosen shape on the canvas.

use eframe::egui::{self, Modifiers, Pos2, Vec2};
use emb_geom::{BBox, Point};
use emb_model::ObjectKind;
use emb_model::shape_library::{LibShape, ShapeGroup, ShapeMake, object};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::draw::Tool;
use crate::i18n::{fill, tr};

/// The larger side of a shape that a click puts on the canvas.
const CLICK_MM: f64 = 30.0;

/// The shape and what it becomes, for the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryChoice {
    pub shape: LibShape,
    pub make: ShapeMake,
}

impl LibraryChoice {
    pub fn is_standard(&self) -> bool {
        *self == LibraryChoice::default()
    }
}

/// The box of a drag. Ctrl: the proportions of the shape. Alt: from the
/// center.
pub fn drag_box(shape: LibShape, start: Point, end: Point, mods: Modifiers) -> BBox {
    if !mods.command {
        return crate::draw::drag_box(start, end, mods);
    }
    let d = end - start;
    let h = d.y.abs().max(d.x.abs() / shape.aspect());
    let own = Point::new(h * shape.aspect() * d.x.signum(), h * d.y.signum());
    let no_ctrl = Modifiers {
        command: false,
        ctrl: false,
        mac_cmd: false,
        ..mods
    };
    crate::draw::drag_box(start, start + own, no_ctrl)
}

/// The width of the column of an object of the library.
pub(crate) fn column_of(kind: &ObjectKind) -> Option<f64> {
    match kind {
        ObjectKind::Running { params, .. } => params.border.as_ref().map(|b| b.width_mm),
        _ => None,
    }
}

impl AppState {
    /// The object of the chosen shape in the box `b`.
    pub fn library_object(&self, b: BBox) -> Option<ObjectKind> {
        let d = &self.settings.defaults;
        let design = self.doc.design();
        let thread = self
            .current_thread
            .and_then(|t| design.thread(t))
            .or(design.threads.first());
        object(
            d.library.shape,
            b,
            d.library.make,
            &design.current,
            d.safe_width_mm(),
            thread.map_or(crate::draw::FIRST_THREAD, |t| t.color),
        )
    }

    /// Says that the column of a shape is narrower than the field says.
    pub(crate) fn tell_narrow_column(&mut self, width: Option<f64>) {
        if let Some(w) = width.filter(|w| *w < self.settings.defaults.safe_width_mm() - 1e-6) {
            let w = self.settings.units.fmt_dec(w, 1);
            self.message = fill(
                "The column is {} wide, so that it does not go over itself in this shape.",
                &[&w],
            );
        }
    }

    /// A click with the tool: the shape with its own proportions.
    pub fn click_library_shape(&mut self, at: Point) {
        let b = self.settings.defaults.library.shape.own_box(at, CLICK_MM);
        if let Some(kind) = self.library_object(b) {
            let width = column_of(&kind);
            self.add_drawn(kind);
            self.tell_narrow_column(width);
        }
    }
}

/// What a shape can become, with a name and a tooltip.
fn makes() -> [(ShapeMake, &'static str, &'static str); 4] {
    [
        (ShapeMake::Fill, tr("Fill"), tr("A filled shape.")),
        (ShapeMake::Line, tr("Line"), tr("A running-stitch line.")),
        (ShapeMake::Column, tr("Column"), tr("A satin column along the outline.")),
        (ShapeMake::Artwork, tr("Artwork"), tr("Artwork with no stitches.")),
    ]
}

/// The list of the property bar (a row of buttons is higher than the bar).
pub fn make_combo(ui: &mut egui::Ui, make: &mut ShapeMake) {
    let now = makes().into_iter().find(|m| m.0 == *make).map_or("", |m| m.1);
    egui::ComboBox::from_id_salt("bar_library_make")
        .selected_text(now)
        .width(80.0)
        .show_ui(ui, |ui| {
            for (m, name, tip) in makes() {
                ui.selectable_value(make, m, name).on_hover_text(tip);
            }
        });
}

fn picture(painter: &egui::Painter, rect: egui::Rect, shape: LibShape, ink: egui::Color32) {
    let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
    let size = if shape.aspect() >= 1.0 {
        w.min(h * shape.aspect())
    } else {
        h.min(w / shape.aspect())
    };
    let (outer, holes) = shape.paths(shape.own_box(Point::ZERO, size));
    let rings: Vec<Vec<Pos2>> = outer
        .iter()
        .chain(&holes)
        .flat_map(|q| q.flatten(0.2))
        .map(|l| {
            l.points
                .iter()
                .map(|q| rect.center() + Vec2::new(q.x as f32, q.y as f32))
                .collect()
        })
        .collect();
    painter.add(crate::applique::scanline_mesh(
        &rings,
        ink.gamma_multiply(0.45),
        rect.expand(2.0),
    ));
    for mut ring in rings {
        if let Some(&first) = ring.first() {
            ring.push(first);
        }
        painter.add(egui::Shape::line(ring, egui::Stroke::new(1.2, ink)));
    }
}

/// The window. It is open while its tool is on.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if st.tool != Tool::LibraryShape {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("Shape Library");
    crate::dock::docked(
        crate::kit::Window::new(tr("Shape Library")).id(id),
        ctx,
        id,
        st.canvas_rect,
    )
    .open(&mut open)
    .show(ctx, |ui| {
        ui.weak(tr(
            "Choose a shape, then drag a box on the canvas, or click for the standard size.",
        ));
        let units = st.settings.units;
        let d = &mut st.settings.defaults;
        crate::kit::choice(ui, &mut d.library.make, &makes());
        if d.library.make == ShapeMake::Column {
            crate::kit::row(ui, |ui| {
                crate::kit::field(ui, tr("Width"));
                crate::workspace::length_value(ui, &mut d.column_width_mm, units, 0.5, 15.0);
            });
        }
        ui.separator();
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for g in ShapeGroup::ALL {
                ui.strong(tr(g.name()));
                let shapes: Vec<LibShape> = LibShape::ALL.iter().copied().filter(|s| s.group() == g).collect();
                egui::Grid::new(g.name()).spacing(Vec2::splat(6.0)).show(ui, |ui| {
                    for row in shapes.chunks(crate::item_pictures::columns(ui)) {
                        for s in row {
                            let on = *s == d.library.shape;
                            let cell = crate::item_pictures::cell(ui, on, s.name(), |painter, rect, ink| {
                                picture(painter, rect, *s, ink);
                            });
                            if cell.clicked() {
                                d.library.shape = *s;
                            }
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
            }
        });
    });
    if !open {
        st.set_tool(Tool::Select);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::PointerButton;

    use super::*;
    use crate::test_util::Harness;

    /// The exit of the milestone: each shape becomes a line, a column, a
    /// fill and artwork, and each one with stitches sews.
    #[test]
    fn each_shape_becomes_each_kind() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::LibraryShape);
        for &shape in LibShape::ALL {
            for make in [ShapeMake::Line, ShapeMake::Column, ShapeMake::Fill, ShapeMake::Artwork] {
                h.st.settings.defaults.library = LibraryChoice { shape, make };
                h.st.click_library_shape(Point::ZERO);
                let d = h.st.doc.design();
                assert_eq!(d.objects().len(), 1, "{shape:?} {make:?}");
                let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
                let n = plan
                    .stitches
                    .records
                    .iter()
                    .filter(|r| r.kind == emb_model::StitchKind::Stitch)
                    .count();
                if make == ShapeMake::Artwork {
                    assert!(matches!(d.objects()[0].kind, ObjectKind::Vector { .. }));
                } else {
                    assert!(n > 20, "{shape:?} {make:?}: {n}");
                    // The stitches fill the size of the shape.
                    let b = emb_geom::BBox::from_points(
                        plan.stitches
                            .records
                            .iter()
                            .filter(|r| r.kind == emb_model::StitchKind::Stitch)
                            .map(|r| r.pos),
                    )
                    .unwrap();
                    let want = shape.own_box(Point::ZERO, CLICK_MM);
                    assert!(
                        b.width() > want.width() * 0.85 && b.height() > want.height() * 0.85,
                        "{shape:?} {make:?}: {b:?}"
                    );
                }
                h.st.doc.undo();
            }
        }
    }

    /// A column along a shape does not go over itself: no place has many
    /// layers of thread, at a small and at a large size.
    #[test]
    fn a_column_does_not_fill_the_shape() {
        let mut h = Harness::empty();
        for size in [20.0, 30.0, 60.0] {
            let mut all = Vec::new();
            for &shape in LibShape::ALL {
                h.st.settings.defaults.library = LibraryChoice {
                    shape,
                    make: ShapeMake::Column,
                };
                let kind = h.st.library_object(shape.own_box(Point::ZERO, size)).unwrap();
                let width = column_of(&kind).unwrap();
                h.st.add_drawn(kind);
                let d = h.st.doc.design();
                let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
                // Each hole that has a column stays open.
                let paths = d.objects()[0].kind.paths().flat_map(|p| p.flatten(0.02));
                for hole in paths.skip(shape.paths(shape.own_box(Point::ZERO, size)).0.len()) {
                    let c = BBox::from_points(hole.points).unwrap().center();
                    let stitches = plan.stitches.records.windows(2);
                    let near = stitches
                        .filter(|w| w[1].kind == emb_model::StitchKind::Stitch)
                        .map(|w| c.distance_to_segment(w[0].pos, w[1].pos))
                        .fold(f64::INFINITY, f64::min);
                    assert!(near > 0.25, "{shape:?} {size}: {near}");
                }
                // The length of the thread in each square of 1 mm.
                let mut cells = std::collections::HashMap::new();
                for w in plan.stitches.records.windows(2) {
                    if w[1].kind != emb_model::StitchKind::Stitch {
                        continue;
                    }
                    let n = (w[0].pos.distance(w[1].pos) / 0.05).ceil().max(1.0);
                    for i in 0..n as usize {
                        let q = w[0].pos.lerp(w[1].pos, i as f64 / n);
                        let cell = (q.x.floor() as i64, q.y.floor() as i64);
                        *cells.entry(cell).or_insert(0.0) += w[0].pos.distance(w[1].pos) / n;
                    }
                }
                let one = 1.0 / d.current.satin.spacing_mm;
                let layers = cells.values().fold(0.0, |a: f64, b| a.max(*b)) / one;
                all.push((layers, shape.name(), width));
                h.st.doc.undo();
            }
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("{size}: {:.1?}", &all[..12]);
            assert!(all[0].0 < 14.0, "{size}: {:?}", all[0]);
        }
    }

    #[test]
    fn a_drag_and_a_click_place_the_shape() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::LibraryShape);
        h.st.settings.defaults.library.shape = LibShape::Heart;
        let (a, b) = (h.screen(Point::new(-20.0, -10.0)), h.screen(Point::new(20.0, 10.0)));
        h.drag(PointerButton::Primary, a, b, Modifiers::NONE);
        let size = |h: &Harness, i: usize| {
            let paths = h.st.doc.design().objects()[i].kind.paths().cloned().collect::<Vec<_>>();
            let points = paths.iter().flat_map(|p| p.flatten(0.01)).flat_map(|l| l.points);
            let b = BBox::from_points(points).unwrap();
            (b.width(), b.height())
        };
        let (w, t) = size(&h, 0);
        assert!((w - 40.0).abs() < 1.0 && (t - 20.0).abs() < 1.0, "{w} {t}");
        h.click(PointerButton::Primary, a);
        let (w, t) = size(&h, 1);
        assert!(
            (w - 30.0).abs() < 0.2 && (w / t - LibShape::Heart.aspect()).abs() < 0.02,
            "{w} {t}"
        );
    }

    #[test]
    fn ctrl_keeps_the_proportions() {
        let b = drag_box(
            LibShape::Banner,
            Point::ZERO,
            Point::new(-30.0, 2.0),
            Modifiers::COMMAND,
        );
        assert!((b.width() - 30.0).abs() < 1e-9 && (b.height() - 10.0).abs() < 1e-9);
        assert!((b.max.x).abs() < 1e-9);
    }
}
