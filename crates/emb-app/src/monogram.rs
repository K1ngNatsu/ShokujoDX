//! The Monogram window (P4 Milestone 5, ADR 0019): initials, a template,
//! the style, the font and size, the border, the ornaments and the colors,
//! with a preview. "Add" puts the monogram in the middle of the hoop as one
//! group; with a monogram selected, the window changes it.
//!
//! Templates: the built-in ones, and the user's in the `monograms` folder
//! next to the settings file (`.monogram`, JSON).

use crate::workspace::Length;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use emb_geom::{BBox, Point};
use emb_model::monogram::TEMPLATE_EXTENSION;
use emb_model::{
    BorderShape, BorderStitch, FontRef, MonogramSpec, MonogramStyle, MonogramTemplate, ObjectKind, OrnamentPlace,
    OrnamentShape, Rgb,
};

use crate::app::AppState;
use crate::i18n::tr;

/// The state of the Monogram window.
#[derive(Debug, Clone)]
pub struct MonogramWindow {
    pub open: bool,
    pub initials: String,
    pub spec: MonogramSpec,
    /// The group of the monogram that the window changes.
    pub replace: Option<u32>,
    /// The name for Save as template.
    pub template_name: String,
    /// The templates, read when the window opens and after Save as template.
    pub templates: Option<Arc<Vec<MonogramTemplate>>>,
    /// The preview: the initials and the spec that made it, and its objects.
    pub preview: Option<Arc<Preview>>,
}

/// The objects of the preview, made again only when the monogram changes.
#[derive(Debug)]
pub struct Preview {
    pub initials: String,
    pub spec: MonogramSpec,
    /// The initials (a lettering object), the ornaments and the borders.
    pub letters: ObjectKind,
    pub ornaments: Vec<ObjectKind>,
    pub borders: Vec<ObjectKind>,
    /// The stitches of all the objects, in their colors.
    pub stitches: Vec<emb_render::Segment>,
}

impl Preview {
    /// The objects with their colors.
    fn objects(&self) -> Vec<(Rgb, &ObjectKind)> {
        let mut objs = vec![(self.spec.letter_color, &self.letters)];
        objs.extend(self.ornaments.iter().map(|k| (self.spec.ornament_color, k)));
        objs.extend(self.borders.iter().map(|k| (self.spec.border_color, k)));
        objs
    }
}

/// The stitches of the objects `objs`, each in its color.
fn stitches_of(objs: &[(Rgb, &ObjectKind)]) -> Vec<emb_render::Segment> {
    let mut d = emb_model::Design::new("");
    for (color, kind) in objs {
        let t = crate::file::thread_for_color(&mut d, *color);
        d.add_object(t, (*kind).clone());
    }
    let plan = emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    let mut s = emb_render::segments(&plan.stitches);
    s.retain(|s| s.kind == emb_render::SegmentKind::Stitch);
    s
}

/// Draws the stitches fitted into `rect`, as thread of its real width.
fn draw_stitches(painter: &egui::Painter, rect: Rect, stitches: &[emb_render::Segment]) {
    let Some(b) = emb_render::bounds(stitches) else { return };
    let r = rect.shrink(10.0);
    let scale = (f64::from(r.width()) / b.width().max(1.0)).min(f64::from(r.height()) / b.height().max(1.0));
    let c = b.center();
    let at = |q: Point| r.center() + Vec2::new(((q.x - c.x) * scale) as f32, ((q.y - c.y) * scale) as f32);
    for s in stitches {
        let width = (0.4 * s.width_factor() * scale).max(0.8) as f32;
        let color = Color32::from_rgb(s.color.0, s.color.1, s.color.2);
        painter.line_segment([at(s.a), at(s.b)], Stroke::new(width, color));
    }
}

impl Default for MonogramWindow {
    fn default() -> Self {
        MonogramWindow {
            open: false,
            initials: "ABC".into(),
            spec: MonogramSpec::new(default_font()),
            replace: None,
            template_name: String::new(),
            templates: None,
            preview: None,
        }
    }
}

fn default_font() -> FontRef {
    FontRef::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY, "")
}

/// The folder of the user's monogram templates.
pub fn templates_dir() -> Option<PathBuf> {
    crate::workspace::settings_path()?.parent().map(|d| d.join("monograms"))
}

/// The built-in templates and the user's.
pub fn templates() -> Vec<MonogramTemplate> {
    let mut all = MonogramTemplate::builtin(&default_font());
    if let Some(Ok(rd)) = templates_dir().map(std::fs::read_dir) {
        let mut user: Vec<MonogramTemplate> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(TEMPLATE_EXTENSION))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .filter_map(|s| MonogramTemplate::from_json(&s).ok())
            .collect();
        user.sort_by_key(|a| a.name.to_lowercase());
        all.extend(user);
    }
    all
}

impl AppState {
    /// Opens the Monogram window: for the selected monogram, or for a new one.
    pub fn open_monogram(&mut self) {
        self.fonts.start_scan();
        let d = self.doc.design();
        let selected = self
            .selection
            .ids()
            .iter()
            .filter_map(|id| d.object(*id)?.group)
            .find_map(|g| d.monograms.iter().find(|r| r.group == g));
        let w = &mut self.monogram_window;
        match selected {
            Some(r) => {
                w.initials = r.initials.clone();
                w.spec = r.spec.clone();
                w.replace = Some(r.group);
            }
            None => w.replace = None,
        }
        w.open = true;
    }

    /// The objects of the monogram of the window, at `center` (`None` if the
    /// font is missing or has none of the initials).
    fn monogram_objects(&mut self, center: Point) -> Option<emb_letter::monogram::MonogramObjects> {
        let w = self.monogram_window.clone();
        let font = self.fonts.get(&w.spec.font)?;
        emb_letter::monogram::build(&w.initials, &w.spec, font.source(), center)
    }

    /// Adds the monogram of the window (or changes the selected one), as one
    /// undo step, and selects it.
    pub fn place_monogram(&mut self) {
        let w = self.monogram_window.clone();
        let replace = w
            .replace
            .and_then(|g| self.doc.design().monograms.iter().find(|r| r.group == g).cloned());
        let center = replace.as_ref().map_or(self.doc.design().hoop.center, |r| r.center);
        let Some(mut m) = self.monogram_objects(center) else {
            self.message = crate::i18n::fill(
                "{} is not on this computer or has none of these initials.",
                &[&(w.spec.font.label())],
            );
            return;
        };
        // The monogram suits the fabric of the design, as other objects
        // (ADR 0163).
        let change = self.doc.design().fabric_change(&self.fabrics);
        change.satin(&mut m.letters.satin);
        change.fill(&mut m.letters.fill);
        m.letters.apply_params();
        for kind in m.borders.iter_mut().chain(m.ornaments.iter_mut()) {
            change.object(kind);
        }
        let label = if replace.is_some() {
            tr("Change monogram")
        } else {
            tr("Add monogram")
        };
        let group = replace.map(|r| r.group);
        let chart = self.chart().cloned();
        let ids = self.doc.edit(label, |d| {
            let from = d.threads.len();
            let ids = emb_letter::monogram::add_to_design(d, &w.initials, &w.spec, m, center, group);
            crate::color_pick::name_new_threads(d, from, chart.as_ref());
            ids
        });
        self.selection.set_all(ids.iter().copied());
        if let Some(g) = self.doc.design().object(ids[0]).and_then(|o| o.group) {
            self.monogram_window.replace = Some(g);
        }
    }

    /// Saves the spec of the window as a user template.
    pub fn save_monogram_template(&mut self) -> Result<PathBuf, String> {
        let name = self.monogram_window.template_name.trim().to_string();
        if name.is_empty() {
            return Err(tr("Type a name for the template.").into());
        }
        let dir = templates_dir().ok_or(tr("No folder for templates."))?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = dir.join(format!("{file}.{TEMPLATE_EXTENSION}"));
        let t = MonogramTemplate {
            name,
            spec: self.monogram_window.spec.clone(),
        };
        emb_geom::file::write(&path, t.to_json()).map_err(|e| e.to_string())?;
        self.monogram_window.templates = None;
        Ok(path)
    }
}

fn rgb_edit(ui: &mut egui::Ui, label: &str, c: &mut Rgb) {
    ui.horizontal(|ui| {
        ui.label(label);
        crate::color_pick::button(ui, c);
    });
}

fn combo<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    salt: &str,
    label: &str,
    v: &mut T,
    all: &[T],
    name: fn(T) -> &'static str,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(salt)
            .selected_text(tr(name(*v)))
            .show_ui(ui, |ui| {
                for x in all {
                    ui.selectable_value(v, *x, tr(name(*x)));
                }
            });
    });
}

/// Draws the objects, each in its color, fitted into `rect`.
pub(crate) fn draw_preview(painter: &egui::Painter, rect: Rect, objs: &[(Rgb, &ObjectKind)]) {
    let Some(bb) = objs.iter().filter_map(|(_, k)| k.control_bbox()).reduce(BBox::union) else {
        return;
    };
    let pad = 8.0;
    let s = ((rect.width() - 2.0 * pad) as f64 / bb.width().max(1e-6))
        .min((rect.height() - 2.0 * pad) as f64 / bb.height().max(1e-6));
    let off = Vec2::new(
        (rect.width() - (bb.width() * s) as f32) / 2.0,
        (rect.height() - (bb.height() * s) as f32) / 2.0,
    );
    let to = |p: Point| rect.min + off + Vec2::new(((p.x - bb.min.x) * s) as f32, ((p.y - bb.min.y) * s) as f32);
    for (c, k) in objs {
        let color = Color32::from_rgb(c.0, c.1, c.2);
        let parts: Vec<&ObjectKind> = match k {
            ObjectKind::Lettering(l) => l.parts().collect(),
            k => vec![*k],
        };
        for part in parts {
            for path in part.paths() {
                for pl in path.flatten(0.1) {
                    let mut pts: Vec<Pos2> = pl.points.into_iter().map(to).collect();
                    if pl.closed
                        && let Some(&f) = pts.first()
                    {
                        pts.push(f);
                    }
                    painter.add(egui::Shape::line(pts, Stroke::new(1.2, color)));
                }
            }
        }
    }
}

/// The Monogram window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.monogram_window.open {
        st.monogram_window.templates = None;
        st.monogram_window.preview = None;
        return;
    }
    let templates = st
        .monogram_window
        .templates
        .get_or_insert_with(|| Arc::new(templates()))
        .clone();
    let mut open = true;
    let (mut place, mut save) = (false, false);
    let mut w = st.monogram_window.clone();
    crate::dock::docked(
        crate::kit::Window::new(if w.replace.is_some() {
            tr("Monogram (Selected)")
        } else {
            tr("Monogram")
        })
        .id(egui::Id::new("Monogram")),
        ctx,
        egui::Id::new("Monogram"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(420.0)
    .show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Initials"))
                .on_hover_text(tr("One to three letters, for example \"JMK\"."));
            let _field = ui.add(
                egui::TextEdit::singleline(&mut w.initials)
                    .desired_width(80.0)
                    .char_limit(5),
            );
            #[cfg(target_arch = "wasm32")]
            {
                crate::web::native_text(ui, &_field, &mut w.initials, false);
                w.initials = w.initials.chars().take(5).collect();
            }
        });
        ui.label(tr("Templates"));
        ui.horizontal_wrapped(|ui| {
            for t in templates.iter() {
                if ui
                    .button(tr(&t.name))
                    .on_hover_text(tr("Use the style, border, ornaments and colors of this template."))
                    .clicked()
                {
                    w.spec = t.spec.clone();
                }
            }
        });
        ui.separator();
        combo(
            ui,
            "mono_style",
            tr("Style"),
            &mut w.spec.style,
            &MonogramStyle::ALL,
            MonogramStyle::name,
        );
        crate::lettering::font_picker(ui, st, &mut w.spec.font, "monogram");
        ui.horizontal(|ui| {
            ui.label(tr("Height"))
                .on_hover_text(tr("The height of the largest initial."));
            ui.add(
                crate::workspace::drag(&mut w.spec.height_mm)
                    .range(5.0..=200.0)
                    .clamp_existing_to_range(false)
                    .speed(0.2)
                    .length(),
            );
        });
        ui.separator();
        ui.strong(tr("Border"));
        combo(
            ui,
            "mono_border",
            tr("Shape"),
            &mut w.spec.border.shape,
            &BorderShape::ALL,
            BorderShape::name,
        );
        if w.spec.border.shape != BorderShape::None {
            combo(
                ui,
                "mono_border_stitch",
                tr("Stitch"),
                &mut w.spec.border.stitch,
                &BorderStitch::ALL,
                BorderStitch::name,
            );
            ui.horizontal(|ui| {
                if w.spec.border.stitch == BorderStitch::Satin {
                    ui.label(tr("Width"));
                    ui.add(
                        crate::workspace::drag(&mut w.spec.border.width_mm)
                            .range(0.8..=10.0)
                            .clamp_existing_to_range(false)
                            .speed(0.05)
                            .length(),
                    );
                }
                ui.label(tr("Space to the border"))
                    .on_hover_text(tr("The space between the initials and the border."));
                ui.add(
                    crate::workspace::drag(&mut w.spec.border.margin_mm)
                        .range(0.0..=30.0)
                        .clamp_existing_to_range(false)
                        .speed(0.1)
                        .length(),
                );
            });
        }
        ui.strong(tr("Ornaments"));
        combo(
            ui,
            "mono_orn",
            tr("Shape"),
            &mut w.spec.ornaments.shape,
            &OrnamentShape::ALL,
            OrnamentShape::name,
        );
        if w.spec.ornaments.shape != OrnamentShape::None {
            combo(
                ui,
                "mono_orn_place",
                tr("Place"),
                &mut w.spec.ornaments.place,
                &OrnamentPlace::ALL,
                OrnamentPlace::name,
            );
            ui.horizontal(|ui| {
                ui.label(tr("Size"));
                ui.add(
                    crate::workspace::drag(&mut w.spec.ornaments.size_mm)
                        .range(1.0..=60.0)
                        .clamp_existing_to_range(false)
                        .speed(0.1)
                        .length(),
                );
            });
        }
        ui.horizontal(|ui| {
            rgb_edit(ui, tr("Initials"), &mut w.spec.letter_color);
            rgb_edit(ui, tr("Border"), &mut w.spec.border_color);
            rgb_edit(ui, tr("Ornaments"), &mut w.spec.ornament_color);
        });
        // Preview.
        let (rect, _) = ui.allocate_exact_size(egui::vec2(400.0, 180.0), egui::Sense::hover());
        // On the fabric color of the design, else on white fabric.
        let fabric = st.doc.design().background.unwrap_or(Rgb(250, 250, 248));
        let fabric = Color32::from_rgb(fabric.0, fabric.1, fabric.2);
        ui.painter().rect_filled(rect, 4.0, fabric);
        st.monogram_window = w.clone();
        let kept = w
            .preview
            .clone()
            .filter(|p| p.initials == w.initials && p.spec == w.spec);
        // A missing font can come with the font scan, so only a preview with
        // objects is kept.
        let preview = kept.or_else(|| {
            let m = st.monogram_objects(Point::ZERO)?;
            let mut p = Preview {
                initials: w.initials.clone(),
                spec: w.spec.clone(),
                letters: ObjectKind::Lettering(Box::new(m.letters)),
                ornaments: m.ornaments,
                borders: m.borders,
                stitches: Vec::new(),
            };
            p.stitches = stitches_of(&p.objects());
            Some(Arc::new(p))
        });
        w.preview = preview.clone();
        match preview.as_deref() {
            Some(m) => {
                draw_stitches(ui.painter(), rect, &m.stitches);
            }
            None => {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    tr("Type initials, or choose a font that has them."),
                    egui::FontId::proportional(13.0),
                    crate::kit::text_on(fabric),
                );
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            let text = if w.replace.is_some() {
                tr("Change the Monogram")
            } else {
                tr("Add to the Design")
            };
            place = crate::kit::main_button(ui, !w.initials.trim().is_empty(), text).clicked();
            if w.replace.is_some() && crate::kit::button(ui, tr("Add as New")).clicked() {
                w.replace = None;
                place = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut w.template_name)
                    .hint_text(tr("Template name"))
                    .desired_width(160.0),
            );
            save = ui.button(tr("Save as Template")).clicked();
        });
    });
    w.open = open;
    st.monogram_window = w;
    if place {
        st.place_monogram();
    }
    if save {
        st.message = match st.save_monogram_template() {
            Ok(p) => crate::i18n::fill("Saved template {}", &[&p.display()]),
            Err(e) => e,
        };
    }
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    #[test]
    fn a_three_letter_monogram_with_a_border_from_a_template() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.open_monogram();
        assert!(st.monogram_window.open && st.monogram_window.replace.is_none());
        let t = templates()
            .into_iter()
            .find(|t| t.name == "Classic in a circle")
            .unwrap();
        st.monogram_window.spec = t.spec;
        st.monogram_window.initials = "JMK".into();
        st.place_monogram();
        let d = st.doc.design();
        assert_eq!(d.objects().len(), 2, "initials and border");
        assert_eq!(d.monograms.len(), 1);
        assert_eq!(st.selection.ids().len(), 2);
        let plan = st.plan_view().plan.clone();
        assert!(plan.stitches.stitch_count() > 1000);
        assert_eq!(plan.stitches.color_count(), 2);
        // Select it again: the window changes it.
        st.monogram_window = MonogramWindow::default();
        st.open_monogram();
        assert_eq!(st.monogram_window.initials, "JMK");
        assert!(st.monogram_window.replace.is_some());
        st.monogram_window.spec.border.shape = BorderShape::DoubleCircle;
        st.place_monogram();
        assert_eq!(st.doc.design().objects().len(), 3);
        assert_eq!(st.doc.design().monograms.len(), 1);
        st.undo();
        assert_eq!(st.doc.design().objects().len(), 2);
        st.undo();
        assert!(st.doc.design().objects().is_empty() && st.doc.design().monograms.is_empty());
    }

    #[test]
    fn right_click_edit_opens_the_monogram_or_the_text() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.open_monogram();
        st.monogram_window.initials = "AB".into();
        st.place_monogram();
        st.monogram_window = MonogramWindow::default();
        // One object of the monogram is enough.
        let first = st.selection.ids()[0];
        st.selection.set(first);
        assert_eq!(st.edit_target(), Some(crate::lettering::EditTarget::Monogram));
        assert!(st.edit_selection());
        assert!(st.monogram_window.open && st.monogram_window.replace.is_some());
        assert_eq!(st.monogram_window.initials, "AB");
        // The menu shows the item (and draws with no edit).
        let before = st.doc.undo_len();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::commands::object_menu(ui, &mut st)
        });
        out.textures_delta.clear();
        assert_eq!(st.doc.undo_len(), before);
        // Plain lettering: the Lettering window with its text.
        st.add_lettering(crate::lettering::LetteringDialog::new(
            Point::new(0.0, 60.0),
            "Zoe",
            emb_model::FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let id = st.selection.single().unwrap();
        assert_eq!(st.edit_target(), Some(crate::lettering::EditTarget::Lettering(id)));
        assert!(st.edit_selection());
        assert_eq!(st.lettering_dialog.as_ref().map(|d| d.text.as_str()), Some("Zoe"));
        // Nothing to edit for an empty selection.
        st.selection.clear();
        assert!(!st.edit_selection());
    }

    #[test]
    fn the_window_draws() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.open_monogram();
        st.monogram_window.spec = MonogramTemplate::builtin(&default_font())[4].spec.clone();
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| window(ui.ctx(), &mut st));
            out.textures_delta.clear();
        }
        assert!(st.monogram_window.open);
    }

    #[test]
    fn the_preview_is_made_again_only_after_a_change() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.open_monogram();
        let ctx = egui::Context::default();
        let frame = |st: &mut AppState| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| window(ui.ctx(), st));
            out.textures_delta.clear();
        };
        frame(&mut st);
        let (t, p) = (
            st.monogram_window.templates.clone().expect("the templates"),
            st.monogram_window.preview.clone().expect("the preview"),
        );
        frame(&mut st);
        assert!(Arc::ptr_eq(&t, st.monogram_window.templates.as_ref().unwrap()));
        assert!(Arc::ptr_eq(&p, st.monogram_window.preview.as_ref().unwrap()));
        st.monogram_window.initials = "XY".into();
        frame(&mut st);
        let q = st.monogram_window.preview.clone().unwrap();
        assert!(!Arc::ptr_eq(&p, &q) && q.initials == "XY");
        st.monogram_window.open = false;
        frame(&mut st);
        assert!(st.monogram_window.templates.is_none() && st.monogram_window.preview.is_none());
    }

    /// The warnings of Design Info for the monogram of `initials` with
    /// `spec`, on the fabric `fabric`, on the reference machine.
    fn monogram_warnings(initials: &str, spec: &MonogramSpec, fabric: &str) -> Vec<String> {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.start_on_machine("husqvarna_topaz20", None);
        st.new_design();
        st.apply_fabric(Some(fabric), true);
        st.open_monogram();
        st.monogram_window.spec = spec.clone();
        st.monogram_window.initials = initials.into();
        st.place_monogram();
        st.design_info().issues.iter().map(|i| i.text.clone()).collect()
    }

    /// The monogram templates sew with no warning: no thread that builds
    /// up at the joints of the letters, and no short lock stitch (ADR
    /// 0163); the oval and the diamond styles too (ADR 0164); on towel
    /// fabric (denser, heavy underlay) too, since the stitches that meet a
    /// side at a small angle are short (ADR 0180).
    #[test]
    fn the_monogram_templates_sew_with_no_warning() {
        let mut bad = Vec::new();
        for t in MonogramTemplate::builtin(&default_font()) {
            for (initials, fabric) in [
                ("JMK", "cotton"),
                ("ABC", "cotton"),
                ("EAN", "cotton"),
                ("JMK", "towel"),
                ("ABC", "towel"),
                ("SRW", "towel"),
            ] {
                let w = monogram_warnings(initials, &t.spec, fabric);
                if !w.is_empty() {
                    bad.push(format!("{initials} on {fabric}, {}: {w:?}", t.name));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// The styles that make an initial larger (the middle of Classic, Oval
    /// and Diamond) build up no thread at 60 mm, also on towel: a letter
    /// that is larger than the columns of the font go sews as its fill
    /// letter, and the stitches at the cap of a wide column end do not
    /// crowd (ADR 0181). The initials with the most build-up before.
    #[test]
    fn the_large_styles_build_up_no_thread() {
        let mut bad = Vec::new();
        for style in [MonogramStyle::Classic, MonogramStyle::Diamond, MonogramStyle::Oval] {
            let mut spec = MonogramSpec::new(default_font());
            spec.style = style;
            spec.height_mm = 60.0;
            for initials in ["ABC", "SRW"] {
                for fabric in ["cotton", "towel"] {
                    let w = monogram_warnings(initials, &spec, fabric);
                    if w.iter().any(|t| t.contains("builds up")) {
                        bad.push(format!("{initials} on {fabric}, {}: {w:?}", style.name()));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// A monogram and new lettering get the settings of the fabric of the
    /// design, as the objects that the tools draw (ADR 0163).
    #[test]
    fn a_monogram_suits_the_fabric() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.new_design();
        st.apply_fabric(Some("towel"), true);
        st.open_monogram();
        st.monogram_window.spec.border.shape = BorderShape::Circle;
        st.monogram_window.initials = "AB".into();
        st.place_monogram();
        let d = st.doc.design();
        let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
            panic!("the initials")
        };
        assert_eq!(l.satin.underlay, emb_model::Underlay::Heavy);
        assert!((l.satin.spacing_mm - 0.4 * 0.9).abs() < 1e-9, "{}", l.satin.spacing_mm);
        let ObjectKind::Satin { params, .. } = &d.objects()[1].kind else {
            panic!("the border")
        };
        assert_eq!(params.underlay, emb_model::Underlay::Heavy);
        st.add_lettering(crate::lettering::LetteringDialog::new(
            Point::new(0.0, 60.0),
            "Zoe",
            emb_model::FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[2].kind else {
            panic!("the lettering")
        };
        assert_eq!(l.satin.underlay, emb_model::Underlay::Heavy);
    }

    /// The warnings of each monogram template with more initials, and of
    /// each style at two heights, with and without a circle.
    /// `cargo test -p emb-app -- --ignored probe_monogram_warnings --nocapture`
    #[test]
    #[ignore = "a probe: prints the warnings of the monograms"]
    fn probe_monogram_warnings() {
        let mut cases: Vec<(String, MonogramSpec)> = MonogramTemplate::builtin(&default_font())
            .into_iter()
            .map(|t| (t.name, t.spec))
            .collect();
        for style in MonogramStyle::ALL {
            for h in [30.0, 60.0] {
                let mut spec = MonogramSpec::new(default_font());
                spec.style = style;
                spec.height_mm = h;
                cases.push((format!("style {} {h} mm", style.name()), spec.clone()));
                spec.border.shape = BorderShape::Circle;
                cases.push((format!("style {} {h} mm circle", style.name()), spec));
            }
        }
        for initials in ["JMK", "ABC", "SRW", "EAN"] {
            for fabric in ["cotton", "towel"] {
                for (name, spec) in &cases {
                    let w = monogram_warnings(initials, spec, fabric);
                    println!("{initials} {fabric} / {name}: {w:?}");
                }
            }
        }
    }
}
