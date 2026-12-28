//! The Save Picture window (P28 Milestone 5, ADR 0276): a PNG picture of
//! the whole design, of the current view, or of an area that the user
//! drags on the canvas.

use std::path::Path;

use eframe::egui;
use emb_geom::{BBox, Point};
use emb_render::raster::Picture;

use crate::app::AppState;
use crate::draw::Tool;
use crate::i18n::{fill, tr};
use crate::output::PICTURE_DPI;

/// The most pixels on a side.
const MAX_SIDE: f64 = 8192.0;

/// What the picture shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Area {
    #[default]
    Design,
    View,
    Box,
}

/// The state of the window. Boxes are in the coordinates of the canvas.
#[derive(Debug, Clone)]
pub struct SavePicture {
    pub open: bool,
    pub area: Area,
    /// The area that the user dragged.
    pub rect: Option<BBox>,
    /// The next drag on the canvas is the area; the tool of before.
    pub drawing: Option<Tool>,
    pub dpi: u32,
    pub clear: bool,
    pub flat: bool,
}

impl Default for SavePicture {
    fn default() -> Self {
        SavePicture {
            open: false,
            area: Area::Design,
            rect: None,
            drawing: None,
            dpi: PICTURE_DPI[1],
            clear: false,
            flat: false,
        }
    }
}

/// The pixels for each mm: the dots of `dpi`, less for a very large area.
fn px_per_mm(b: BBox, dpi: u32) -> f64 {
    (f64::from(dpi) / 25.4).min(MAX_SIDE / b.width().max(b.height()).max(1e-6))
}

impl AppState {
    /// Opens the Save Picture window, or closes it.
    pub fn toggle_save_picture(&mut self) {
        self.save_picture.open = !self.save_picture.open;
        self.end_picture_area(None);
    }

    /// The next drag on the canvas is the area of the picture.
    pub fn draw_picture_area(&mut self) {
        if self.save_picture.drawing.is_none() {
            let before = self.tool;
            self.set_tool(Tool::Zoom);
            self.save_picture.drawing = Some(before);
        }
    }

    /// `true` while the drag of the Zoom tool is for the picture.
    pub fn picture_area_waits(&self) -> bool {
        self.save_picture.drawing.is_some() && self.tool == Tool::Zoom
    }

    /// Ends the drag of the area, with the tool of before.
    pub fn end_picture_area(&mut self, rect: Option<BBox>) {
        if let Some(before) = self.save_picture.drawing.take()
            && self.tool == Tool::Zoom
        {
            self.set_tool(before);
        }
        if let Some(r) = rect {
            self.save_picture.rect = Some(r);
            self.save_picture.area = Area::Box;
        }
    }

    /// The area of the picture on the canvas. `None`: nothing to show.
    pub fn picture_area(&mut self) -> Option<BBox> {
        match self.save_picture.area {
            Area::Design => {
                let plan = self.plan_view().plan.clone();
                let d = self.doc.design();
                let (segments, areas) = (
                    emb_render::segments(&plan.stitches),
                    emb_render::sheet::picture_areas(d),
                );
                let b = emb_render::picture::area_of(&segments, &areas, 2.4)?;
                let to = d.from_hoop_transform();
                let corners = [b.min, Point::new(b.max.x, b.min.y), b.max, Point::new(b.min.x, b.max.y)];
                BBox::from_points(corners.map(|p| to.apply(p)))
            }
            Area::View => {
                let r = self.canvas_rect?;
                let (a, b) = (self.view.to_mm(r, r.min), self.view.to_mm(r, r.max));
                BBox::from_points([a, b])
            }
            Area::Box => self.save_picture.rect,
        }
        .filter(|b| b.width() > 0.01 && b.height() > 0.01)
    }

    /// The work that makes the picture of the area `b`, for a thread.
    fn picture_work(&mut self, b: BBox) -> impl FnOnce() -> Picture + Send + 'static {
        let plan = self.plan_view().plan.clone();
        let mut d = self.doc.design().clone();
        let fabrics = self.fabrics.clone();
        let SavePicture { dpi, clear, flat, .. } = self.save_picture;
        // As the canvas shows it, with the hoop center at the origin: a
        // turned hoop turns the stitches of the plan back.
        let center = d.hoop.center;
        let turn = emb_geom::Transform::rotate_deg(d.hoop.angle_deg);
        let b = BBox::new(b.min - center, b.max - center);
        d.hoop.angle_deg = 0.0;
        move || {
            let mut stitches = plan.stitches.clone();
            for r in &mut stitches.records {
                r.pos = turn.apply(r.pos);
            }
            let look = crate::output::sheet_look(&d, &fabrics, flat);
            let background = (!clear).then_some(d.background).flatten();
            let k = px_per_mm(b, dpi);
            if flat {
                // The cords are between the stitches, where they are laid.
                let spans = plan.spans.iter().map(|s| (s.object, s.records.clone()));
                let marks = emb_render::strand::marks(&d, spans);
                let segments = emb_render::strand::segments_with_cords(&stitches, &marks);
                let areas = emb_render::sheet::areas_under_stitches(&d);
                return emb_render::raster::picture_at_look(&segments, &areas, b, k, 0.4, background, &look);
            }
            let ground = Some(emb_render::fabric::Ground::of(&fabrics.of(&d), &d));
            let spans = plan.spans.iter().map(|s| (s.object, s.records.clone()));
            emb_render::picture::Embroidery::of_design(&d, &stitches, spans, ground).picture(
                b,
                k,
                &look,
                background,
                emb_render::picture::FULL_DETAIL,
                &|_| true,
            )
        }
    }

    /// Writes the picture to `path` (a job).
    pub fn save_picture_to(&mut self, path: &Path) -> bool {
        let Some(b) = self.picture_area() else {
            self.message = tr("There is nothing to show in the picture.").into();
            return false;
        };
        let work = self.picture_work(b);
        let p = path.to_path_buf();
        let job: crate::jobs::Work = Box::new(move || {
            emb_geom::file::write(&p, work().png()).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok(crate::jobs::JobOutput {
                message: fill("Saved {}", &[&p.display()]),
                files: vec![p],
                ..Default::default()
            })
        });
        let what = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let folder = path.parent().map(Path::to_path_buf);
        self.queue_job("Save Picture", &what.unwrap_or_default(), folder, None, job);
        true
    }
}

/// The box of the picture on the canvas, while the window is open.
pub fn draw_area(painter: &egui::Painter, st: &AppState, map: &crate::manipulate::ViewMap) {
    let s = &st.save_picture;
    if let Some(b) = s.rect.filter(|_| s.open && s.area == Area::Box) {
        let r = egui::Rect::from_two_pos(map.to_screen(b.min), map.to_screen(b.max));
        let line = |c: egui::Color32, w: f32| egui::Stroke::new(w, c);
        painter.rect_stroke(r, 0.0, line(egui::Color32::BLACK, 3.0), egui::StrokeKind::Outside);
        painter.rect_stroke(r, 0.0, line(egui::Color32::WHITE, 1.0), egui::StrokeKind::Outside);
    }
}

/// The Save Picture window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    // Another tool: the user does not want the area any more.
    if st.save_picture.drawing.is_some() && st.tool != Tool::Zoom {
        st.save_picture.drawing = None;
    }
    if !st.save_picture.open {
        return;
    }
    let mut open = true;
    let area = st.picture_area();
    let mut s = st.save_picture.clone();
    let (mut draw, mut save) = (false, false);
    let window = crate::kit::Window::new(tr("Save Picture")).id(egui::Id::new("Save Picture"));
    crate::dock::docked(window, ctx, egui::Id::new("Save Picture"), st.canvas_rect)
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            crate::kit::choice(
                ui,
                &mut s.area,
                &[
                    (Area::Design, tr("Whole design"), ""),
                    (Area::View, tr("Current view"), tr("What the canvas shows now.")),
                    (Area::Box, tr("An area"), tr("A box that you drag on the canvas.")),
                ],
            );
            if s.area == Area::Box {
                let text = if s.rect.is_some() {
                    tr("Draw Again")
                } else {
                    tr("Draw the Area")
                };
                draw = ui.button(text).clicked();
                if st.picture_area_waits() {
                    ui.weak(tr("Drag a box on the canvas."));
                }
            }
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.clear, tr("No background"));
                let mut three_d = !s.flat;
                ui.checkbox(&mut three_d, tr("3D thread look"));
                s.flat = !three_d;
            });
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("picture_dpi")
                    .selected_text(fill("{} dpi", &[&s.dpi]))
                    .show_ui(ui, |ui| {
                        for dpi in PICTURE_DPI {
                            ui.selectable_value(&mut s.dpi, dpi, fill("{} dpi", &[&dpi]));
                        }
                    });
                match area {
                    Some(b) => {
                        let k = px_per_mm(b, s.dpi);
                        let (w, h) = ((b.width() * k).ceil(), (b.height() * k).ceil());
                        ui.weak(fill(
                            "{} · {} × {} pixels",
                            &[&crate::workspace::units().fmt_size(b.width(), b.height(), 1), &w, &h],
                        ));
                    }
                    None => {
                        ui.weak(tr("There is nothing to show in the picture."));
                    }
                }
            });
            save = crate::kit::main_button(ui, area.is_some(), tr("Save…")).clicked();
        });
    s.open = open;
    st.save_picture = s;
    if draw {
        st.draw_picture_area();
    }
    if !open {
        st.end_picture_area(None);
    }
    if save {
        let name = format!("{}.png", emb_model::order::file_text(&st.doc.design().name));
        if let Some(p) = crate::dialog::FileDialog::new()
            .set_title(tr("Save Picture"))
            .add_filter("PNG", &["png"])
            .set_directory(st.dialog_dir())
            .set_file_name(name)
            .save_file()
        {
            st.save_picture_to(&crate::file::with_ext(&p, "png"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn picture(st: &mut AppState) -> Picture {
        let b = st.picture_area().unwrap();
        st.picture_work(b)()
    }

    fn has(p: &Picture, c: [u8; 3]) -> bool {
        p.rgba
            .chunks(4)
            .any(|x| x[3] > 200 && x[..3].iter().zip(c).all(|(a, b)| a.abs_diff(b) < 60))
    }

    #[test]
    fn the_picture_shows_its_area_also_with_a_turned_hoop() {
        let mut h = Harness::new();
        let st = &mut h.st;
        // The gold star is on the right of the sample, the red patch on
        // the left (the box of the star in the view).
        for (angle, turn) in [(0.0, 0), (30.0, 0), (0.0, 90)] {
            st.doc.edit("Hoop", |d| {
                d.hoop.angle_deg = angle;
                d.hoop.center = Point::new(12.0, -7.0);
                d.rotation = match turn {
                    90 => emb_model::Rotation::Deg90,
                    _ => emb_model::Rotation::Deg0,
                };
            });
            let d = st.doc.design();
            let star = d
                .objects()
                .iter()
                .position(|o| d.thread(o.thread).is_some_and(|t| t.name == "Gold"));
            let id = d.objects()[star.unwrap()].id;
            let c = d.rotation_transform().apply(d.bbox_of(&[id]).unwrap().center());
            st.save_picture.area = Area::Box;
            st.save_picture.rect = Some(BBox::from_center_size(c, 8.0, 8.0));
            for flat in [true, false] {
                st.save_picture.flat = flat;
                let p = picture(st);
                assert_eq!((p.width, p.height), (80, 80));
                assert!(
                    has(&p, [226, 168, 32]) && !has(&p, [200, 30, 45]),
                    "{angle} {turn} {flat}"
                );
            }
        }
        // The whole design has both.
        st.save_picture.area = Area::Design;
        let p = picture(st);
        assert!(has(&p, [226, 168, 32]) && has(&p, [200, 30, 45]));
    }

    #[test]
    fn a_very_large_area_has_a_limit() {
        let b = BBox::from_center_size(Point::ZERO, 90_000.0, 10.0);
        assert!(b.width() * px_per_mm(b, 600) <= MAX_SIDE + 1.0);
    }

    #[test]
    fn the_window_draws_and_the_area_gives_the_tool_back() {
        let mut h = Harness::new();
        h.st.toggle_save_picture();
        h.st.save_picture.area = Area::Box;
        let ctx = egui::Context::default();
        let st = &mut h.st;
        let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
        out.textures_delta.clear();
        assert!(!st.save_picture_to(Path::new("none.png")), "no area yet");
        st.set_tool(Tool::Reshape);
        st.draw_picture_area();
        assert!(st.picture_area_waits());
        st.end_picture_area(Some(BBox::from_center_size(Point::ZERO, 5.0, 5.0)));
        assert_eq!(st.tool, Tool::Reshape);
        assert!(st.picture_area().is_some());
        // Another tool ends it.
        st.draw_picture_area();
        st.set_tool(Tool::Select);
        let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
        out.textures_delta.clear();
        assert!(st.save_picture.drawing.is_none() && st.tool == Tool::Select);
    }
}
