//! The Cutting Template window (P34 Milestone 2, ADR 0364): the holes, the
//! work area of the cutter, and one file or a file for each color.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Rect, Stroke};
use emb_geom::BBox;
use emb_model::bling::{StoneTemplate, TemplateFiles};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::workspace::Length;

/// A state of the design, a clearance, the template of them, and its holes that
/// run into each other.
type Made = (u64, f64, Option<std::sync::Arc<StoneTemplate>>, usize);

#[derive(Debug, Default)]
pub struct TemplateWindow {
    pub open: bool,
    /// Files with these names are there: the user must say yes.
    ask: Option<(PathBuf, Vec<PathBuf>)>,
    /// The template of a state of the design and its clearance.
    made: std::cell::RefCell<Option<Made>>,
}

/// The smallest and the largest side of a work area, mm.
const AREA_MM: std::ops::RangeInclusive<f64> = 20.0..=3000.0;

/// `area` (width, height) as it covers `need`: as it is, or turned by 90°.
/// `None`: `need` is larger.
fn covers(area: [f64; 2], need: BBox) -> Option<[f64; 2]> {
    [area, [area[1], area[0]]]
        .into_iter()
        .find(|a| need.width() <= a[0] + 1e-6 && need.height() <= a[1] + 1e-6)
}

impl TemplateWindow {
    /// The question is for the files of one design.
    pub fn design_changed(&mut self) {
        self.ask = None;
    }
}

impl AppState {
    /// The template of the design with the settings of the output.
    fn template_now(&self) -> Option<std::sync::Arc<StoneTemplate>> {
        let (state, more) = (self.doc.state_id(), self.settings.output.stone_clearance_mm);
        let mut made = self.stone_ui.template.made.borrow_mut();
        if let Some((s, m, t, _)) = made.as_ref()
            && (*s, *m) == (state, more)
        {
            return t.clone();
        }
        let t = self.doc.design().stone_template(more).map(std::sync::Arc::new);
        let cross = t.as_ref().map_or(0, |t| t.crossing_holes());
        *made = Some((state, more, t.clone(), cross));
        t
    }

    /// The holes of [`Self::template_now`] that run into each other.
    fn crossing_holes(&self) -> usize {
        self.stone_ui.template.made.borrow().as_ref().map_or(0, |m| m.3)
    }

    /// Writes the template to `path`, in one file or in parts. It asks for the
    /// files that are there and that are not in `replace` (the files of the
    /// question before: the design or the settings can be others now).
    pub fn write_template_files(&mut self, path: &Path, replace: &[PathBuf]) {
        let Some(t) = self.template_now() else {
            self.message = tr("The design has no rhinestones.").into();
            return;
        };
        let how = self.settings.output.stone_files;
        let mut files = emb_formats::stones::files(&t, how, path);
        // In a browser more files than one go out in one zip file.
        if crate::web::ON && files.len() > 1 {
            let zip = crate::dialog::output_folder(Path::new(""));
            for (p, _) in &mut files {
                *p = zip.join(p.file_name().unwrap_or_default());
            }
        }
        // The file dialog has asked for `path` itself.
        let there: Vec<PathBuf> = (files.iter())
            .map(|(p, _)| p.clone())
            .filter(|p| p != path && !replace.contains(p) && emb_geom::fs::there(p))
            .collect();
        if !there.is_empty() {
            self.stone_ui.template.ask = Some((path.to_path_buf(), there));
            return;
        }
        for (p, part) in &files {
            if let Err(e) = self.write_stone_template(part, p) {
                self.notice = Some(crate::file::Notice {
                    title: tr("Template not written").into(),
                    lines: vec![e],
                });
                return;
            }
        }
        let size = crate::workspace::units().fmt_dec(self.settings.output.stone_clearance_mm, 2);
        self.message = match files.as_slice() {
            [(p, _)] => fill(
                "Wrote the template ({} holes, {} larger than the stones) to {}",
                &[&t.holes.len(), &size, &p.display()],
            ),
            _ => fill("Wrote {} template files next to {}", &[&files.len(), &path.display()]),
        };
    }

    /// Asks for a file name and writes the template. `ext` is the type that
    /// the name has first.
    fn save_stone_template(&mut self, ext: &str) {
        let name = format!("{} template.{ext}", crate::file::shown_name(&self.doc.design().name));
        let Some(p) = crate::dialog::FileDialog::new()
            .set_title(tr("Rhinestone template"))
            .add_filter(tr("SVG (cutting machines)"), &["svg"])
            .add_filter(tr("DXF (cutter and laser programs)"), &["dxf"])
            .add_filter(tr("PDF (on paper, at full size)"), &["pdf"])
            .set_directory(self.dialog_dir())
            .set_file_name(name)
            .save_file()
        else {
            return;
        };
        self.write_template_files(&p, &[]);
    }
}

/// Draws the work area of the cutter round the template.
pub fn draw_area(painter: &egui::Painter, rect: Rect, st: &AppState) {
    let out = &st.settings.output;
    if !(out.stone_area_shown || st.stone_ui.template.open) {
        return;
    }
    let (Some(area), Some(b)) = (out.stone_area_mm, st.template_now().and_then(|t| t.bbox())) else {
        return;
    };
    let fits = covers(area, b);
    let [w, h] = fits.unwrap_or(area);
    // The template is in design mm with the rotation: as the canvas.
    let a = BBox::from_center_size(b.center(), w, h);
    let r = Rect::from_two_pos(st.view.to_screen(rect, a.min), st.view.to_screen(rect, a.max));
    let color = if fits.is_some() {
        Color32::from_rgb(40, 150, 90)
    } else {
        Color32::from_rgb(220, 50, 40)
    };
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(egui::Shape::dashed_line(&corners, Stroke::new(1.5, color), 8.0, 5.0));
    painter.text(
        r.left_top() + egui::vec2(4.0, -3.0),
        egui::Align2::LEFT_BOTTOM,
        tr("Work area of the cutter"),
        egui::FontId::proportional(12.0),
        color,
    );
}

/// The fields of the template: also in the Output Design window.
pub fn fields(ui: &mut egui::Ui, out: &mut crate::output::OutputProfile) {
    crate::kit::row(ui, |ui| {
        ui.label(tr("Files"));
        crate::kit::next_line(ui);
        crate::kit::choice(
            ui,
            &mut out.stone_files,
            &[
                (
                    TemplateFiles::One,
                    tr("One file"),
                    tr("All stones in one file, with a group for each stone."),
                ),
                (
                    TemplateFiles::Colors,
                    tr("Each color"),
                    tr(
                        "A file for each stone color: one template for each color, so no stone falls in a hole of another color.",
                    ),
                ),
                (
                    TemplateFiles::Stones,
                    tr("Each stone"),
                    tr("A file for each kind of stone: its color, its size and its shape."),
                ),
            ],
        );
    });
}

fn area_ui(ui: &mut egui::Ui, st: &mut AppState, need: BBox) {
    let mut s = st.settings.clone();
    let out = &mut s.output;
    crate::kit::row(ui, |ui| {
        let mut on = out.stone_area_mm.is_some();
        if ui
            .checkbox(&mut on, tr("Work area"))
            .on_hover_text(tr("The largest template that your cutter or your heat press takes."))
            .changed()
        {
            out.stone_area_mm = on.then_some([300.0, 300.0]);
        }
        if let Some([w, h]) = &mut out.stone_area_mm {
            for (k, v) in [w, h].into_iter().enumerate() {
                if k == 1 {
                    ui.label("×");
                }
                let field = crate::workspace::drag(v)
                    .range(AREA_MM)
                    .clamp_existing_to_range(false)
                    .length();
                ui.add(field).on_hover_text(if k == 0 {
                    tr("Width of the work area")
                } else {
                    tr("Height of the work area")
                });
            }
        }
    });
    if let Some(area) = out.stone_area_mm {
        ui.checkbox(&mut out.stone_area_shown, tr("Show the work area on the canvas"));
        let size = crate::workspace::units().fmt_size(need.width(), need.height(), 0);
        if covers(area, need).is_some() {
            ui.weak(fill("The template ({} with its marks) fits.", &[&size]));
        } else {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                fill(
                    "The template ({} with its marks) is larger than the work area. Make the design smaller, or cut it in parts.",
                    &[&size],
                ),
            );
        }
    }
    if s.output != st.settings.output {
        st.set_settings(s);
    }
}

/// A button for each type: a download has no question for its type.
fn save_buttons(ui: &mut egui::Ui, st: &mut AppState) {
    crate::kit::row(ui, |ui| {
        for ext in ["svg", "dxf", "pdf"] {
            if crate::kit::button(ui, fill("Save {}", &[&ext.to_uppercase()]))
                .on_hover_text(tr("SVG or DXF for a cutter, or PDF on paper."))
                .clicked()
            {
                st.save_stone_template(ext);
            }
        }
    });
}

pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.stone_ui.template.open {
        return;
    }
    let mut open = true;
    let title = tr("Cutting Template");
    let id = egui::Id::new("Cutting Template");
    let window = crate::kit::Window::new(title).id(id);
    crate::dock::docked(window, ctx, id, st.canvas_rect)
        .open(&mut open)
        .default_width(400.0)
        .show(ctx, |ui| {
            let Some(t) = st.template_now() else {
                ui.label(tr("The design has no rhinestones."));
                return;
            };
            let mut s = st.settings.clone();
            ui.horizontal(|ui| {
                crate::bling::clearance_ui(ui, &mut s.output.stone_clearance_mm);
            });
            fields(ui, &mut s.output);
            if s.output != st.settings.output {
                st.set_settings(s);
            }
            if let Some(b) = t.bbox() {
                area_ui(ui, st, b);
            }
            ui.separator();
            let parts = t.parts(st.settings.output.stone_files);
            egui::ScrollArea::vertical()
                .max_height(crate::dock::list_height(st.canvas_rect, 180.0))
                .show(ui, |ui| {
                    for (name, part) in &parts {
                        if !name.is_empty() {
                            ui.strong(name);
                        }
                        for (stone, n) in part.counts() {
                            ui.horizontal(|ui| {
                                crate::bling::stone_icon(ui, &stone, 14.0);
                                ui.label(format!("{}: {n}", stone.label()));
                            });
                        }
                    }
                });
            let overlaps = st.placed_stones().iter().filter(|s| s.overlaps).count();
            if overlaps > 0 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    fill(
                        "{} stones overlap (red): their holes run into each other.",
                        &[&overlaps],
                    ),
                );
            }
            let cross = st.crossing_holes();
            if overlaps == 0 && cross > 0 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    fill(
                        "{} holes run into each other: make the gap of the stones larger, or the holes smaller.",
                        &[&cross],
                    ),
                );
            }
            ui.separator();
            if let Some((path, there)) = st.stone_ui.template.ask.clone() {
                ui.colored_label(ui.visuals().warn_fg_color, tr("These files are there already:"));
                for p in &there {
                    ui.label(
                        p.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    );
                }
                crate::kit::row(ui, |ui| {
                    if ui.button(tr("Replace")).clicked() {
                        st.stone_ui.template.ask = None;
                        st.write_template_files(&path, &there);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        st.stone_ui.template.ask = None;
                    }
                });
            } else if crate::web::ON {
                save_buttons(ui, st);
            } else if ui
                .button(tr("Save the Template…"))
                .on_hover_text(tr("SVG or DXF for a cutter, or PDF on paper."))
                .clicked()
            {
                st.save_stone_template("svg");
            }
        });
    if !open {
        st.stone_ui.template = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Point;
    use emb_model::{Bling, BlingLayout, ObjectKind, Rgb, Stone};

    use super::*;
    use crate::test_util::Harness;

    fn two_colors() -> Harness {
        let mut h = Harness::empty();
        h.st.doc.edit("t", |d| {
            let t = d.add_thread("Stones", Rgb(0, 0, 0));
            for (k, (name, color)) in [("Red", Rgb(190, 20, 40)), ("Gold", Rgb(212, 170, 60))]
                .into_iter()
                .enumerate()
            {
                let stone = Stone {
                    name: name.into(),
                    color,
                    ..Stone::default()
                };
                let points = vec![Point::new(20.0 * k as f64, 0.0), Point::new(20.0 * k as f64, 10.0)];
                d.add_object(
                    t,
                    ObjectKind::Bling(Box::new(Bling::new(stone, BlingLayout::Stones { points }))),
                );
            }
        });
        h
    }

    #[test]
    fn a_file_for_each_color_and_no_file_goes_with_no_question() {
        let mut h = two_colors();
        h.st.settings.output.stone_files = TemplateFiles::Colors;
        let dir = std::env::temp_dir().join(format!("emb-template-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rose template.svg");
        std::fs::write(dir.join("rose template Gold.svg"), "mine").unwrap();
        h.st.write_template_files(&path, &[]);
        assert_eq!(std::fs::read(dir.join("rose template Gold.svg")).unwrap(), b"mine");
        let (p, there) = h.st.stone_ui.template.ask.clone().expect("a question");
        assert_eq!((p.as_path(), there.len()), (path.as_path(), 1));
        // Other files before the answer: it asks for them, too.
        let other = dir.join("rose template SS10 Gold.svg");
        std::fs::write(&other, "mine too").unwrap();
        h.st.settings.output.stone_files = TemplateFiles::Stones;
        h.st.write_template_files(&path, &there);
        assert_eq!(std::fs::read(&other).unwrap(), b"mine too");
        assert_eq!(h.st.stone_ui.template.ask.take().unwrap().1, [other]);
        h.st.settings.output.stone_files = TemplateFiles::Colors;
        h.st.write_template_files(&path, &there);
        assert!(!path.exists());
        let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
        let (red, gold) = (read("rose template Red.svg"), read("rose template Gold.svg"));
        for (a, name) in [(&red, "Red"), (&gold, "Gold")] {
            assert_eq!(a.matches("<circle").count(), 2);
            assert_eq!(a.matches("<path").count(), 4, "the marks");
            assert!(a.contains(name));
        }
        // The same page: the templates lie on each other.
        let page = |t: &str| {
            t.split("viewBox=")
                .nth(1)
                .unwrap()
                .split('>')
                .next()
                .unwrap()
                .to_string()
        };
        assert_eq!(page(&red), page(&gold));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_area_can_turn() {
        let b = BBox::from_center_size(Point::ZERO, 200.0, 90.0);
        assert_eq!(covers([210.0, 100.0], b), Some([210.0, 100.0]));
        assert_eq!(covers([100.0, 210.0], b), Some([210.0, 100.0]));
        assert_eq!(covers([150.0, 150.0], b), None);
    }
}
