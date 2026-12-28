//! Pictures of the library items in the lists (the review of P17, lane 3):
//! a program-split pattern as its needle points, a carving stamp as its
//! lines, and a decorative border as its stitches round a small box. A
//! list of 48 patterns is hard to use by names only.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, Sense, Stroke, Vec2};
use emb_geom::{BBox, Point};
use emb_model::{Design, Frame, Rgb, SplitPattern, Stamp, StitchKind};

/// The size of the picture of a cell in a list, in screen points.
pub const CELL: Vec2 = Vec2::new(84.0, 52.0);
/// The cells in a row of a list.
pub const COLUMNS: usize = 4;

/// The pictures in one row of a window: a phone has room for three.
pub fn columns(ui: &egui::Ui) -> usize {
    if crate::kit::on_phone(ui.ctx()) { 3 } else { COLUMNS }
}

/// Draws a split pattern in `rect`: the needle points of its rows, at
/// 0.4 mm from one row to the next, `px_per_mm` large.
pub fn pattern(painter: &egui::Painter, rect: Rect, p: &SplitPattern, px_per_mm: f32, ink: Color32) {
    if p.rows.is_empty() || p.width_mm <= 0.0 {
        return;
    }
    const ROW_MM: f64 = 0.4;
    let (width, height) = (
        f64::from(rect.width() / px_per_mm),
        f64::from(rect.height() / px_per_mm),
    );
    // A large tile shows smaller, so the picture has at least one of it.
    let zoom = (width / (p.width_mm + p.tiling.gap_x_mm)).min(1.0);
    let zoom = p
        .art
        .as_ref()
        .map_or(zoom, |a| zoom.min(height / (a.height_mm + p.tiling.gap_y_mm)))
        .max(0.02);
    let px = f64::from(px_per_mm) * zoom;
    let tiles = emb_model::split::Tiles::new(p, 1.0);
    let radius = (0.16 * px as f32).clamp(0.6, 1.4);
    let row_px = (ROW_MM * px).max(1.0);
    let at = |u: f64, y: f64| rect.min + Vec2::new((u * px) as f32, y as f32);
    // The satin as areas, so that satin and fill are easy to tell apart.
    if let Some(a) = &p.art
        && !a.satin.is_empty()
    {
        let weak = ink.gamma_multiply(0.35);
        let pitch = tiles.pitch(ROW_MM);
        for n in 0..(height / zoom / pitch.1).ceil() as i64 {
            let shift = (n as f64 * p.tiling.offset_percent / 100.0).rem_euclid(1.0) * pitch.0;
            for m in -1..(width / zoom / pitch.0).ceil() as i64 {
                for ring in &a.satin {
                    let to = |q: &Point| {
                        let (x, y) = (m as f64 * pitch.0 + shift, n as f64 * pitch.1);
                        at(x + q.x * p.width_mm, (y + q.y * a.height_mm) * px)
                    };
                    painter.add(egui::Shape::closed_line(
                        ring.iter().map(to).collect(),
                        Stroke::new(1.0, weak),
                    ));
                }
            }
        }
    }
    let mut us = Vec::new();
    for row in 0..(f64::from(rect.height()) / row_px) as i64 {
        let v = (row as f64 + 0.5) * row_px / px;
        us.clear();
        // A pattern of rows: each row of the tile; artwork: where it is.
        tiles.points(row, v, ROW_MM, 3.0, (0.0, width / zoom), &mut us);
        for u in &us {
            painter.circle_filled(at(*u, row as f64 * row_px), radius, ink);
        }
    }
}

/// Draws the lines of a stamp in the middle of `rect`.
pub fn stamp(painter: &egui::Painter, rect: Rect, s: &Stamp, ink: Color32) {
    let side = rect.width().min(rect.height());
    let at = |q: &Point| rect.center() + Vec2::new(q.x as f32 * side, q.y as f32 * side);
    for line in &s.lines {
        painter.add(egui::Shape::line(line.iter().map(at).collect(), Stroke::new(1.3, ink)));
    }
}

/// Draws a motif two times, one after the other.
pub fn motif(painter: &egui::Painter, rect: Rect, m: &emb_model::Motif, ink: Color32) {
    let ys = || m.points.iter().map(|p| p.y);
    let (lo, hi) = (ys().fold(0.0, f64::min), ys().fold(0.0, f64::max));
    let across = f64::from(rect.width()) / 2.2;
    let scale = across.min(f64::from(rect.height()) / (hi - lo).max(0.05));
    let start = f64::from(rect.center().x) - across;
    let line = (0..2)
        .flat_map(|k| m.points.iter().map(move |p| (p.x + f64::from(k), p.y)))
        .map(|(x, y)| {
            let y = f64::from(rect.center().y) + (y - (lo + hi) / 2.0) * scale;
            egui::pos2((start + x * across) as f32, y as f32)
        })
        .collect();
    painter.add(egui::Shape::line(line, Stroke::new(1.2, ink)));
}

/// The stitches of a border as lines (one for each run of stitches), in mm.
pub type Lines = Arc<Vec<Vec<Point>>>;

/// The stitches of the borders, made one time for each border.
#[derive(Debug, Clone, Default)]
pub struct FramePictures {
    made: HashMap<String, Lines>,
}

impl FramePictures {
    /// The size of the box that the border of a picture goes round, in mm.
    const BOX_MM: (f64, f64) = (34.0, 20.0);
    /// The borders that are made in one frame of the program, so the list
    /// opens at once.
    pub const IN_A_FRAME: usize = 6;

    /// The stitches of `frame` round a small box, if they are made.
    pub fn get(&self, frame: &Frame) -> Option<Lines> {
        self.made.get(&frame.name).cloned()
    }

    /// Makes the stitches of `frame` round a small box (the stitch engine
    /// sews the objects of the border).
    pub fn make(&mut self, frame: &Frame) -> Lines {
        if let Some(lines) = self.made.get(&frame.name) {
            return lines.clone();
        }
        let mut d = Design::new("");
        let t = d.add_thread("Border", Rgb(0, 0, 0));
        let b = BBox::from_center_size(Point::ZERO, Self::BOX_MM.0, Self::BOX_MM.1);
        for kind in emb_model::decor::frame_objects(frame, &b, 2.0) {
            d.add_object(t, kind);
        }
        let plan = emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default());
        let mut lines: Vec<Vec<Point>> = vec![Vec::new()];
        for r in &plan.stitches.records {
            if r.kind == StitchKind::Stitch {
                lines.last_mut().expect("one line").push(r.pos);
            } else if lines.last().is_some_and(|l| !l.is_empty()) {
                lines.push(Vec::new());
            }
        }
        lines.retain(|l| l.len() >= 2);
        let lines = Arc::new(lines);
        self.made.insert(frame.name.clone(), lines.clone());
        lines
    }
}

/// Draws the stitches of a border in `rect`.
pub fn border(painter: &egui::Painter, rect: Rect, lines: &[Vec<Point>], ink: Color32) {
    let Some(b) = BBox::from_points(lines.iter().flatten().copied()) else {
        return;
    };
    let scale = (f64::from(rect.width()) / b.width().max(1.0)).min(f64::from(rect.height()) / b.height().max(1.0));
    let c = b.center();
    let at = |q: &Point| rect.center() + Vec2::new(((q.x - c.x) * scale) as f32, ((q.y - c.y) * scale) as f32);
    for line in lines {
        painter.add(egui::Shape::line(line.iter().map(at).collect(), Stroke::new(0.8, ink)));
    }
}

/// One cell of a picture list: the picture that `draw` paints (in the
/// rectangle and the color that it gets), and the name under it. A click
/// on the picture or on the name is a click on the cell.
pub fn cell(
    ui: &mut egui::Ui,
    selected: bool,
    name: &str,
    draw: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    ui.vertical(|ui| {
        ui.set_max_width(CELL.x);
        let (rect, picture) = ui.allocate_exact_size(CELL, Sense::click());
        let visuals = ui.visuals();
        let (accent, ink) = (visuals.selection.bg_fill, visuals.text_color());
        ui.painter().rect_filled(rect, 3.0, visuals.extreme_bg_color);
        if selected || picture.hovered() {
            let width = if selected { 2.0 } else { 1.0 };
            ui.painter()
                .rect_stroke(rect, 3.0, Stroke::new(width, accent), egui::StrokeKind::Inside);
        }
        draw(&ui.painter().with_clip_rect(rect), rect.shrink(5.0), ink);
        // A built-in name shows in the language of the program (the name
        // stays English in the design).
        let name = crate::i18n::tr(name);
        let picture = crate::a11y::named(picture, name);
        let label = ui.add(egui::Button::selectable(selected, egui::RichText::new(name).small()).truncate());
        picture.union(label)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stitches_of_each_border_are_made_one_time() {
        let mut pictures = FramePictures::default();
        for f in emb_model::decor::frames() {
            assert!(pictures.get(&f).is_none());
            let lines = pictures.make(&f);
            assert!(!lines.is_empty(), "{}", f.name);
            // The border goes round the box.
            let b = BBox::from_points(lines.iter().flatten().copied()).unwrap();
            assert!(b.width() >= 34.0 && b.height() >= 20.0, "{}: {b:?}", f.name);
            assert!(b.width() < 90.0 && b.height() < 80.0, "{}: {b:?}", f.name);
            // The second time it is the same list.
            assert!(Arc::ptr_eq(&lines, &pictures.make(&f)));
            assert!(pictures.get(&f).is_some());
        }
    }

    #[test]
    fn the_pictures_draw() {
        let ctx = crate::test_util::ready_context();
        let mut pictures = FramePictures::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                for p in emb_model::split::split_patterns() {
                    cell(ui, false, &p.name, |painter, rect, ink| {
                        pattern(painter, rect, &p, 4.0, ink)
                    });
                }
                for s in emb_model::split::stamps() {
                    cell(ui, true, &s.name, |painter, rect, ink| stamp(painter, rect, &s, ink));
                }
                for f in emb_model::decor::frames() {
                    let lines = pictures.make(&f);
                    cell(ui, false, &f.name, |painter, rect, ink| {
                        border(painter, rect, &lines, ink)
                    });
                }
            });
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
    }
}
