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
use emb_model::monogram::{MAX_ORNAMENT_PARTS, TEMPLATE_EXTENSION};
use emb_model::{
    BorderShape, BorderStitch, ColumnPattern, FillPattern, FontRef, LetterStitch, MonogramSpec, MonogramStyle,
    MonogramTemplate, MoreBorder, ObjectKind, Ornament, OrnamentPart, OrnamentPlace, OrnamentShape, OrnamentSpot,
    OrnamentStitch, Rgb,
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
    /// There is a template with this name: Save as template again replaces it.
    pub replace_template: Option<String>,
    /// The templates, read when the window opens and after Save as template.
    pub templates: Option<Arc<Vec<MonogramTemplate>>>,
    /// The preview: the initials and the spec that made it, and its objects.
    pub preview: Option<Arc<Preview>>,
}

/// The objects of the preview, made again only when the monogram changes.
#[derive(Debug)]
pub struct Preview {
    pub initials: String,
    /// The letters that the font does not have.
    pub missing: Option<String>,
    pub spec: MonogramSpec,
    /// The stitches of all the objects, in their colors.
    pub stitches: Vec<emb_render::Segment>,
}

/// The stitches of the monogram `m` in the font `src`.
pub(crate) fn stitches_of(
    m: emb_letter::monogram::MonogramObjects,
    initials: &str,
    spec: &MonogramSpec,
    src: &dyn emb_letter::LetterSource,
) -> Vec<emb_render::Segment> {
    let mut d = emb_model::Design::new("");
    add_monogram(&mut d, initials, spec, m, Point::ZERO, None, src);
    let plan = emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    let mut s = emb_render::segments(&plan.stitches);
    s.retain(|s| s.kind == emb_render::SegmentKind::Stitch);
    s
}

/// Adds the monogram to the design, with the threads and the foam that its
/// font needs (P32, ADR 0342).
pub(crate) fn add_monogram(
    d: &mut emb_model::Design,
    initials: &str,
    spec: &MonogramSpec,
    mut m: emb_letter::monogram::MonogramObjects,
    center: Point,
    replace: Option<u32>,
    src: &dyn emb_letter::LetterSource,
) -> Vec<emb_model::ObjectId> {
    emb_letter::special::set_up(d, &mut m.letters, Some(spec.letter_color), src, None);
    // The threads that the user gave to the colors of the font stay.
    let old = (d.objects().iter())
        .filter(|o| replace.is_some() && o.group == replace)
        .find_map(|o| match &o.kind {
            ObjectKind::Lettering(l) if l.font.same(&m.letters.font) => Some(l.part_threads.clone()),
            _ => None,
        });
    for p in old.into_iter().flatten() {
        m.letters.set_color_thread(p.color, Some(p.thread));
    }
    emb_letter::monogram::add_to_design(d, initials, spec, m, center, replace)
}

/// What a monogram of `text` leaves out, for the window and the kiosk.
pub(crate) fn left_out_note(text: &str, style: emb_model::MonogramStyle) -> Option<String> {
    let rest = emb_letter::monogram::left_out(text, style);
    let most = emb_letter::monogram::most_letters(style);
    (!rest.is_empty()).then(|| too_many_note(most, &rest))
}

/// The note that only `most` letters sew, and `rest` does not.
pub(crate) fn too_many_note(most: usize, rest: &str) -> String {
    crate::i18n::fill("Up to {} letters. These do not sew: {}", &[&most, &rest])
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
            replace_template: None,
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
    if let Some(Ok(rd)) = templates_dir().map(emb_geom::fs::read_dir) {
        let mut user: Vec<MonogramTemplate> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(TEMPLATE_EXTENSION))
            .filter_map(|p| emb_geom::fs::read_to_string(p).ok())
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
        if self.fonts.want(&w.spec.font) {
            self.message = crate::lettering::no_font(self, &w.spec.font);
            return;
        }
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
        for kind in m.shapes_mut() {
            change.object(kind);
        }
        let Some(font) = self.fonts.get(&w.spec.font) else {
            return;
        };
        let label = if replace.is_some() {
            tr("Change monogram")
        } else {
            tr("Add monogram")
        };
        let group = replace.map(|r| r.group);
        let chart = self.chart().cloned();
        let ids = self.doc.edit(label, |d| {
            let from = d.threads.len();
            let ids = add_monogram(d, &w.initials, &w.spec, m, center, group, font.source());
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
        emb_geom::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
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
        self.save_template_in(&dir, &file, name)
    }

    /// Writes the template `name`. The file of a template with another name
    /// stays, and a template with this name is replaced only when the user says
    /// it again (P32, ADR 0344: it went with no question).
    fn save_template_in(&mut self, dir: &std::path::Path, file: &str, name: String) -> Result<PathBuf, String> {
        let same = |a: &str| a.to_lowercase() == name.to_lowercase();
        let mut n = 1;
        let path = loop {
            let number = if n == 1 { String::new() } else { format!("-{n}") };
            let path = dir.join(format!(
                "{}{number}.{TEMPLATE_EXTENSION}",
                crate::teamnames::file_part(file)
            ));
            if !emb_geom::fs::there(&path) {
                break path;
            }
            let there = emb_geom::fs::read_to_string(&path)
                .ok()
                .and_then(|s| MonogramTemplate::from_json(&s).ok());
            if there.is_some_and(|t| same(&t.name)) {
                let asked = &mut self.monogram_window.replace_template;
                if asked.as_deref().is_some_and(same) {
                    break path;
                }
                *asked = Some(name.clone());
                return Err(crate::i18n::fill(
                    "There is a template {}. Choose Save as Template again to replace it.",
                    &[&name],
                ));
            }
            n += 1;
        };
        self.monogram_window.replace_template = None;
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
    crate::kit::row(ui, |ui| {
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
    crate::kit::row(ui, |ui| {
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

/// The stitches of the initials (P32, ADR 0344), folded.
fn letters_ui(ui: &mut egui::Ui, l: &mut emb_model::LetterLook) {
    crate::kit::folded(ui, tr("Stitches of the initials"))
        .id_salt("mono_letters")
        .show(ui, |ui| {
            crate::kit::choice(
                ui,
                &mut l.stitch,
                &[
                    (LetterStitch::Auto, tr("Automatic"), ""),
                    (LetterStitch::Satin, tr("Satin"), ""),
                    (LetterStitch::Fill, tr("Fill"), ""),
                ],
            );
            if l.stitch != LetterStitch::Fill {
                column_combo(ui, "mono_letter_column", &mut l.column);
            }
            if l.stitch != LetterStitch::Satin {
                pattern_combo(ui, "mono_letter_pattern", &mut l.pattern);
            }
        });
}

/// The list of column types.
fn column_combo(ui: &mut egui::Ui, salt: &str, v: &mut ColumnPattern) {
    combo(ui, salt, tr("Column"), v, &ColumnPattern::ALL, |c| c.name());
}

/// The list of the fill types that need no place in the design.
fn pattern_combo(ui: &mut egui::Ui, salt: &str, v: &mut FillPattern) {
    crate::kit::row(ui, |ui| {
        ui.label(tr("Fill"));
        egui::ComboBox::from_id_salt(salt)
            .selected_text(tr(v.name()))
            .show_ui(ui, |ui| {
                for p in crate::letter_stitches::fill_types() {
                    let name = tr(p.name());
                    ui.selectable_value(v, p, name);
                }
            });
    });
}

fn length(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.add(
        crate::workspace::drag(v)
            .range(range)
            .clamp_existing_to_range(false)
            .speed(0.1)
            .length(),
    );
}

/// More borders and more ornaments (P32, ADR 0344), folded: each has its own
/// shape, size, color and stitch.
fn more_ui(ui: &mut egui::Ui, st: &mut AppState, spec: &mut MonogramSpec) {
    let borders = spec.more_borders.len() + usize::from(spec.border.shape != BorderShape::None);
    if spec.border.shape != BorderShape::None {
        crate::kit::folded(ui, crate::i18n::fill("More borders ({})", &[&spec.more_borders.len()]))
            .id_salt("mono_more_borders")
            .show(ui, |ui| {
                if spec.border.stitch == BorderStitch::Satin {
                    crate::kit::row(ui, |ui| {
                        ui.label(tr("First border"));
                        column_combo(ui, "mono_border_column", &mut spec.border_column);
                    });
                }
                let mut gone = None;
                for (i, b) in spec.more_borders.iter_mut().enumerate() {
                    ui.push_id(("mono_border", i), |ui| {
                        ui.separator();
                        crate::kit::row(ui, |ui| {
                            combo(
                                ui,
                                "shape",
                                tr("Shape"),
                                &mut b.border.shape,
                                &BorderShape::ALL[1..],
                                BorderShape::name,
                            );
                            crate::color_pick::button(ui, &mut b.color);
                            if ui.small_button(tr("Remove")).clicked() {
                                gone = Some(i);
                            }
                        });
                        crate::kit::row(ui, |ui| {
                            combo(
                                ui,
                                "stitch",
                                tr("Stitch"),
                                &mut b.border.stitch,
                                &BorderStitch::ALL,
                                BorderStitch::name,
                            );
                            if b.border.stitch == BorderStitch::Satin {
                                column_combo(ui, "column", &mut b.column);
                            }
                        });
                        crate::kit::row(ui, |ui| {
                            if b.border.stitch == BorderStitch::Satin {
                                length(ui, tr("Width"), &mut b.border.width_mm, 0.8..=10.0);
                            }
                            length(ui, tr("Space"), &mut b.border.margin_mm, 0.0..=30.0);
                        });
                    });
                }
                if let Some(i) = gone {
                    spec.more_borders.remove(i);
                }
                let room = borders < emb_model::monogram::MAX_BORDERS;
                if ui
                    .add_enabled(room, egui::Button::new(tr("Add a Border")))
                    .on_hover_text(tr("One more border round the others. A monogram has up to four."))
                    .clicked()
                {
                    spec.more_borders.push(MoreBorder {
                        border: emb_model::Border {
                            shape: spec.border.shape,
                            stitch: BorderStitch::Triple,
                            width_mm: 1.5,
                            margin_mm: 1.5,
                        },
                        column: ColumnPattern::Satin,
                        color: spec.border_color,
                    });
                }
            });
    }
    crate::kit::folded(
        ui,
        crate::i18n::fill("Single ornaments ({})", &[&spec.more_ornaments.len()]),
    )
    .id_salt("mono_more_ornaments")
    .show(ui, |ui| {
        let mut gone = None;
        for (i, o) in spec.more_ornaments.iter_mut().enumerate() {
            ui.push_id(("mono_ornament", i), |ui| {
                ui.separator();
                ornament_ui(ui, st, o, || gone = Some(i));
            });
        }
        if let Some(i) = gone {
            spec.more_ornaments.remove(i);
        }
        let full = spec.first_ornaments() + spec.more_ornaments.len() >= emb_model::monogram::MAX_ORNAMENTS;
        let spot = spec.free_spot().filter(|_| !full);
        if ui
            .add_enabled(spot.is_some(), egui::Button::new(tr("Add an Ornament")))
            .on_hover_text(tr(
                "An ornament with its own place, size, color and stitch. A monogram has up to eight.",
            ))
            .clicked()
            && let Some(spot) = spot
        {
            spec.more_ornaments
                .push(Ornament::new(OrnamentShape::Star, spot, spec.ornament_color));
        }
    });
}

/// The settings of one ornament.
fn ornament_ui(ui: &mut egui::Ui, st: &mut AppState, o: &mut Ornament, mut remove: impl FnMut()) {
    crate::kit::row(ui, |ui| {
        if o.design.is_empty() {
            combo(
                ui,
                "shape",
                tr("Shape"),
                &mut o.shape,
                &OrnamentShape::ALL[1..],
                OrnamentShape::name,
            );
            crate::color_pick::button(ui, &mut o.color);
        } else {
            ui.label(crate::i18n::fill("Design: {}", &[&o.design_name]));
            if ui.small_button(tr("Use a Shape")).clicked() {
                o.design.clear();
                o.design_name.clear();
            }
        }
        if ui.small_button(tr("Remove")).clicked() {
            remove();
        }
    });
    crate::kit::row(ui, |ui| {
        combo(
            ui,
            "spot",
            tr("Place"),
            &mut o.spot,
            &OrnamentSpot::ALL,
            OrnamentSpot::name,
        );
        length(ui, tr("Size"), &mut o.size_mm, 1.0..=60.0);
    });
    if o.design.is_empty() {
        crate::kit::row(ui, |ui| {
            combo(
                ui,
                "stitch",
                tr("Stitch"),
                &mut o.stitch,
                &OrnamentStitch::ALL,
                OrnamentStitch::name,
            );
            if o.stitch == OrnamentStitch::Fill && o.shape != OrnamentShape::Scroll {
                pattern_combo(ui, "pattern", &mut o.pattern);
            }
        });
    }
    crate::kit::row(ui, |ui| {
        let selected = !st.selection.is_empty();
        if ui
            .add_enabled(selected, egui::Button::new(tr("From the Selected Objects")).small())
            .on_hover_text(tr(
                "The selected objects of the design become the ornament, with their stitches and colors.",
            ))
            .on_disabled_hover_text(tr("Select objects of the design first."))
            .clicked()
        {
            let d = st.doc.design();
            let ids = st.sel();
            let name = d.name.clone();
            let parts = ornament_parts(d, |id| ids.contains(&id));
            st.take_ornament(o, parts, name);
        }
        if ui
            .small_button(tr("From a File…"))
            .on_hover_text(tr(
                "A design of yours becomes the ornament, with its stitches and colors.",
            ))
            .clicked()
        {
            let mut extensions = vec![emb_model::project::FILE_EXTENSION];
            extensions.extend(emb_formats::READ_EXTENSIONS);
            let dialog = crate::dialog::FileDialog::new()
                .set_title(tr("Ornament from a file"))
                .add_filter(tr("Embroidery files"), &extensions)
                .set_directory(st.dialog_dir());
            if crate::web::ON {
                // The file comes in a later frame, when the window is in its
                // place again. The ornament is the one with these settings.
                let old = o.clone();
                crate::dialog::open_then(dialog, st, move |st, p| {
                    let mut o = old.clone();
                    st.ornament_from_file(&mut o, &p);
                    let all = &mut st.monogram_window.spec.more_ornaments;
                    if let Some(place) = all.iter_mut().find(|x| **x == old) {
                        *place = o;
                    }
                });
            } else if let Some(p) = dialog.pick_file() {
                st.ornament_from_file(o, &p);
            }
        }
    });
}

/// The objects of `d` for an ornament: their stitches and colors.
fn ornament_parts(d: &emb_model::Design, take: impl Fn(emb_model::ObjectId) -> bool) -> Vec<OrnamentPart> {
    d.objects()
        .iter()
        .filter(|o| take(o.id))
        .filter_map(|o| OrnamentPart::of(d, o))
        .collect()
}

impl AppState {
    fn take_ornament(&mut self, o: &mut Ornament, parts: Vec<OrnamentPart>, name: String) {
        if parts.is_empty() {
            self.message = tr("There are no objects for an ornament.").into();
        } else if parts.len() > MAX_ORNAMENT_PARTS {
            self.message = crate::i18n::fill(
                "An ornament has up to {} objects; this design has {}.",
                &[&MAX_ORNAMENT_PARTS, &parts.len()],
            );
        } else {
            o.fabrics.clear();
            for f in parts.iter().filter_map(|p| p.loose.as_ref()).flat_map(|l| &l.fabrics) {
                if !o.fabrics.contains(f) {
                    o.fabrics.push(f.clone());
                }
            }
            o.design = parts;
            o.design_name = name;
        }
    }

    /// Makes the design in the file `path` the ornament `o`.
    fn ornament_from_file(&mut self, o: &mut Ornament, path: &std::path::Path) {
        let design = match crate::file::machine_ext(path) {
            Some(ext) => self.read_machine_file(path, &ext),
            None => match emb_model::project::load(path) {
                Ok(d) => Some(d),
                Err(e) => {
                    self.message = format!("{}: {e}", path.display());
                    None
                }
            },
        };
        if let Some(d) = design {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            self.take_ornament(o, ornament_parts(&d, |_| true), name);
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
        crate::kit::row(ui, |ui| {
            ui.label(tr("Initials"))
                .on_hover_text(tr("One to three letters, for example \"JMK\"."));
            let field = ui.add(
                egui::TextEdit::singleline(&mut w.initials)
                    .desired_width(80.0)
                    .char_limit(5),
            );
            if crate::web::native_text(ui, &field, &mut w.initials, false) {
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
        letters_ui(ui, &mut w.spec.letters);
        crate::kit::row(ui, |ui| {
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
            crate::kit::row(ui, |ui| {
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
            crate::kit::row(ui, |ui| {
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
        more_ui(ui, st, &mut w.spec);
        crate::kit::row(ui, |ui| {
            rgb_edit(ui, tr("Initials"), &mut w.spec.letter_color);
            rgb_edit(ui, tr("Border"), &mut w.spec.border_color);
            rgb_edit(ui, tr("Ornaments"), &mut w.spec.ornament_color);
        });
        // Preview.
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(crate::kit::picture_width(ui, 400.0), 180.0),
            egui::Sense::hover(),
        );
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
            let font = st.fonts.get(&w.spec.font)?;
            Some(Arc::new(Preview {
                initials: w.initials.clone(),
                spec: w.spec.clone(),
                missing: m.letters.missing_warning(),
                stitches: stitches_of(m, &w.initials, &w.spec, font.source()),
            }))
        });
        w.preview = preview.clone();
        // No letter goes away with no word (P32).
        let missing = preview.as_ref().and_then(|p| p.missing.clone());
        for note in [left_out_note(&w.initials, w.spec.style), missing]
            .into_iter()
            .flatten()
        {
            ui.colored_label(ui.visuals().warn_fg_color, note);
        }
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
        crate::kit::row(ui, |ui| {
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
        crate::kit::row(ui, |ui| {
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

    /// An ornament from the objects of a design, in a monogram and in a
    /// template; a template is not written over with no question (P32, ADR
    /// 0344).
    #[test]
    fn an_ornament_from_a_design_and_a_template_with_the_same_name() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.doc.edit("draw", |d| {
            for (x, c) in [(0.0, 10), (30.0, 200)] {
                let t = d.add_thread("t", Rgb(c, c, 0));
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer: emb_geom::Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0))),
                        holes: vec![],
                        params: Default::default(),
                    },
                );
            }
        });
        let mut o = Ornament::new(OrnamentShape::Star, OrnamentSpot::Top, Rgb(1, 1, 1));
        let parts = ornament_parts(st.doc.design(), |_| true);
        st.take_ornament(&mut o, parts.clone(), "Two squares".into());
        assert_eq!(o.design.len(), 2);
        st.take_ornament(&mut o, vec![parts[0].clone(); MAX_ORNAMENT_PARTS + 1], "Large".into());
        assert_eq!((o.design.len(), o.design_name.as_str()), (2, "Two squares"));
        st.open_monogram();
        st.monogram_window.spec.more_ornaments.push(o);
        st.place_monogram();
        let d = st.doc.design();
        assert_eq!(d.objects().len(), 5);
        assert_eq!(d.objects()[3].thread, d.objects()[0].thread, "the color of the design");
        // The template.
        let dir = std::env::temp_dir().join(format!("emb-monogram-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = st.save_template_in(&dir, "A_B", "A/B".into()).unwrap();
        let text = std::fs::read_to_string(&a).unwrap();
        // Another name with the same file name.
        let b = st.save_template_in(&dir, "A_B", "A:B".into()).unwrap();
        assert!(a != b && std::fs::read_to_string(&a).unwrap() == text);
        // The same name: only at the second time.
        st.monogram_window.spec.height_mm = 44.0;
        assert!(st.save_template_in(&dir, "A_B", "a/b".into()).is_err());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), text);
        assert_eq!(st.save_template_in(&dir, "A_B", "a/b".into()).unwrap(), a);
        assert!(std::fs::read_to_string(&a).unwrap() != text);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A lettering with a second color as an ornament: its threads are those
    /// of the design that the monogram goes in, so the design can be saved; also
    /// from a template (the review of P32).
    #[test]
    fn an_ornament_has_the_threads_of_the_new_design() {
        use emb_model::{Design, FunctionKind, StitchFunction, StitchPlace, TrimMode, project};
        let f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        let mut other = Design::new("Other");
        for i in 0..6 {
            other.add_thread(format!("T{i}"), Rgb(10 * i, 0, 0));
        }
        let (own, second) = (
            other.add_thread("Own", Rgb(1, 2, 3)),
            other.add_thread("Second", Rgb(200, 20, 40)),
        );
        let mut l = emb_model::Lettering::new("HI", emb_letter::LetterSource::font_ref(&f), 15.0, Point::ZERO);
        l.edit_mut(1).thread = Some(second);
        l.set_color_thread(1, Some(second));
        emb_letter::relayout(&mut l, &f);
        let id = other.add_object(own, ObjectKind::Lettering(Box::new(l)));
        let o = other.object_mut(id).unwrap();
        o.functions.trim = TrimMode::Never;
        o.functions.stop = true;
        o.start = Some(Point::new(0.0, 0.0));
        o.end = Some(Point::new(10.0, 0.0));
        o.stitch_functions.push(StitchFunction::new(
            StitchPlace::at(Point::new(5.0, 0.0)),
            FunctionKind::Stop { note: "Ring".into() },
        ));
        let mut o = Ornament::new(OrnamentShape::Star, OrnamentSpot::Top, Rgb(1, 1, 1));
        o.design = ornament_parts(&other, |_| true);
        let mut spec = MonogramSpec::new(default_font());
        spec.more_ornaments.push(o);
        // The spec of a template, as its file has it.
        let spec: MonogramSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
        assert!(spec.is_right());
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.open_monogram();
        st.monogram_window.spec = spec;
        st.place_monogram();
        let d = st.doc.design();
        let text = project::checked_string(d).expect("it can be saved");
        assert_eq!(project::from_str(&text).unwrap().objects().len(), d.objects().len());
        let o = &d.objects()[1];
        let colors: Vec<Rgb> = o.sew_threads().iter().map(|t| d.thread(*t).unwrap().color).collect();
        assert_eq!(colors, [Rgb(1, 2, 3), Rgb(200, 20, 40)]);
        // What the object does stays, at its new place.
        assert!(o.functions.stop && o.functions.trim == TrimMode::Never);
        let b = o.control_bbox().unwrap().expand(1.0);
        assert!(b.contains(o.start.unwrap()) && b.contains(o.end.unwrap()));
        assert!(b.contains(o.stitch_functions[0].place.at));
        // A file of a spec with wrong points is refused.
        let mut bad = st.monogram_window.spec.clone();
        bad.more_ornaments[0].design[0].loose.as_mut().unwrap().start = Some(Point::new(1e12, 0.0));
        assert!(!bad.is_right());
    }

    /// A piece of fabric with a picture in an ornament takes its picture to
    /// the new design, which has it one time (P29, P32); and through a template.
    #[test]
    fn an_ornament_keeps_the_pictures_of_its_fabrics() {
        use emb_model::{AppliquePiece, Design, FabricFit, FabricPicture, project};
        let mut other = Design::new("Other");
        let picture = |name: &str| FabricPicture {
            id: 0,
            name: name.into(),
            data: Arc::new(name.as_bytes().to_vec()),
            pixels: (20, 10),
            width_mm: 80.0,
            color: Rgb(200, 100, 50),
        };
        let first = other.add_fabric_picture(picture("dots"));
        let second = other.add_fabric_picture(picture("stripes"));
        let t = other.add_thread("Red", Rgb(200, 0, 0));
        for (x, id) in [(0.0, second), (30.0, second), (60.0, first)] {
            let square = emb_geom::Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0)));
            let mut p = AppliquePiece::new(square, Vec::new());
            p.picture = Some(FabricFit::new(id));
            other.add_object(
                t,
                ObjectKind::Applique {
                    pieces: vec![p],
                    params: Default::default(),
                },
            );
        }
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        // The new design has another picture with the number 1.
        st.doc.edit("p", |d| d.add_fabric_picture(picture("checks")));
        let mut o = Ornament::new(OrnamentShape::Star, OrnamentSpot::Top, Rgb(1, 1, 1));
        st.take_ornament(&mut o, ornament_parts(&other, |_| true), "Quilt".into());
        assert_eq!(o.fabrics.len(), 2, "each picture one time");
        let mut spec = MonogramSpec::new(default_font());
        o.spot = OrnamentSpot::Left;
        spec.more_ornaments.push(o.clone());
        o.spot = OrnamentSpot::Right;
        spec.more_ornaments.push(o);
        let spec: MonogramSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
        st.open_monogram();
        st.monogram_window.spec = spec;
        st.place_monogram();
        let d = project::from_str(&project::checked_string(st.doc.design()).unwrap()).unwrap();
        let names: Vec<&str> = (d.objects().iter())
            .filter_map(|o| match &o.kind {
                ObjectKind::Applique { pieces, .. } => Some(pieces),
                _ => None,
            })
            .flatten()
            .map(|p| d.fabric_picture(p.picture.unwrap().picture).unwrap().name.as_str())
            .collect();
        assert_eq!(names, ["stripes", "stripes", "dots", "stripes", "stripes", "dots"]);
        assert_eq!(d.fabric_pictures.len(), 3);
        // A key and a letter of a font have no pictures: the color stays.
        let ObjectKind::Applique { pieces, .. } = other.with_plain_fabric(other.objects()[0].kind.clone()) else {
            panic!()
        };
        assert_eq!((pieces[0].picture, pieces[0].fabric), (None, Some(Rgb(200, 100, 50))));
    }

    /// The thread that the user gave to a color of the font stays when the
    /// monogram changes (the review of P32).
    #[test]
    fn a_change_of_a_monogram_keeps_the_threads_of_the_font() {
        let mut font = emb_letter::bundled::embroidery("Block Sans").unwrap();
        font.family = "Two".into();
        font.colors = vec![emb_letter::embfont::FontColor {
            color: 1,
            name: "Second".into(),
            rgb: Rgb(20, 30, 90),
        }];
        let spec = MonogramSpec::new(emb_letter::LetterSource::font_ref(&font));
        let build = |t: &str| emb_letter::monogram::build(t, &spec, &font, Point::ZERO).unwrap();
        let mut d = emb_model::Design::new("m");
        let ids = add_monogram(&mut d, "ABC", &spec, build("ABC"), Point::ZERO, None, &font);
        let red = d.add_thread("My red", Rgb(200, 0, 0));
        let ObjectKind::Lettering(l) = &mut d.object_mut(ids[0]).unwrap().kind else {
            panic!()
        };
        l.set_color_thread(1, Some(red));
        let group = d.object(ids[0]).unwrap().group;
        let ids = add_monogram(&mut d, "XYZ", &spec, build("XYZ"), Point::ZERO, group, &font);
        let ObjectKind::Lettering(l) = &d.object(ids[0]).unwrap().kind else {
            panic!()
        };
        assert_eq!(l.text, "XYZ");
        assert_eq!(l.part_threads.iter().map(|p| p.thread).collect::<Vec<_>>(), [red]);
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

    /// "Anna" is a monogram of "Ann", and the window says so (P32).
    #[test]
    fn the_letters_that_do_not_sew_are_said() {
        use emb_model::MonogramStyle;
        assert_eq!(left_out_note("A n n", MonogramStyle::Classic), None);
        assert!(left_out_note("Anna", MonogramStyle::Classic).is_some_and(|n| n.contains('3') && n.ends_with('a')));
        assert!(left_out_note("Anna", MonogramStyle::Single).is_some_and(|n| n.ends_with("nna")));
        let mut h = crate::test_util::Harness::empty();
        h.st.monogram_window.open = true;
        h.st.monogram_window.initials = "Anna".into();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut names = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| window(ui.ctx(), &mut h.st));
            out.textures_delta.clear();
            names = crate::test_util::reader_nodes(&out);
        }
        assert!(names.iter().any(|(n, _)| n.starts_with("Up to 3 letters")), "{names:?}");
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
