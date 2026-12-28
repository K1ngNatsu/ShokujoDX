//! The Report Settings window (P28 Milestone 2, ADR 0271): the company,
//! the logo and the terms on the sheets, the sections that print, and the
//! text of the barcode. They are settings of the user, for all designs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use emb_render::page::Paper;
use emb_render::raster::Picture;
use emb_render::report::{FIELDS, MAX_TEXT_CHARS, Report, ReportSettings, Section};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The most pixels on the longest side of a logo (50 mm at 500 dpi).
const LOGO_PIXELS: u32 = 1000;

/// The logo of the settings and its file name; `None`: it cannot be read.
pub type Logo = Option<(String, Option<Arc<Picture>>)>;

/// The folder of the logos.
fn folder() -> Option<PathBuf> {
    crate::about::user_folder().map(|d| d.join("report"))
}

/// A picture file as pixels, not larger than [`LOGO_PIXELS`].
fn read(path: &Path) -> Result<Picture, String> {
    let bytes = crate::dialog::read(path).map_err(|e| e.to_string())?;
    let rgba = emb_art::decode_fit(&bytes, LOGO_PIXELS, crate::resources::decode_budget())
        .map_err(|e| crate::resources::decode_error(&e))?;
    Ok(Picture {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// Copies the picture at `from` as PNG in `dir`. The name has a number of
/// its pixels, so another logo has another name. Returns the file name.
fn keep(from: &Path, dir: &Path) -> Result<(String, Picture), String> {
    use std::hash::{Hash, Hasher};
    let pic = read(from)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (pic.width, &pic.rgba).hash(&mut h);
    let name = format!("logo-{:016x}.png", h.finish());
    // A browser has no folder: the logo stays until the page closes.
    if cfg!(target_arch = "wasm32") {
        return Ok((name, pic));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let to = dir.join(&name);
    emb_geom::file::write(&to, pic.png()).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok((name, pic))
}

/// The settings of the report with the pixels of the logo.
pub fn report(settings: &ReportSettings, logo: &Logo) -> Report {
    Report {
        settings: settings.clone(),
        logo: logo
            .as_ref()
            .filter(|(name, _)| *name == settings.logo && !name.is_empty())
            .and_then(|(_, p)| p.clone()),
    }
}

impl AppState {
    /// Reads the logo of the settings, if it is another one than before.
    pub fn refresh_logo(&mut self) {
        let name = self.settings.report.logo.clone();
        if name.is_empty() {
            self.report_logo = None;
            return;
        }
        if self.report_logo.as_ref().is_some_and(|(n, _)| *n == name) {
            return;
        }
        // Only a file of the folder: the name in the settings is no path.
        let plain = Path::new(&name).file_name().is_some_and(|f| f == name.as_str());
        let pic = folder()
            .filter(|_| plain)
            .and_then(|d| read(&d.join(&name)).ok())
            .map(Arc::new);
        self.report_logo = Some((name, pic));
    }

    /// The report settings with the logo, for the sheets.
    pub fn report(&self) -> Report {
        report(&self.settings.report, &self.report_logo)
    }

    /// Changes the report settings.
    fn set_report(&mut self, r: ReportSettings) {
        if r != self.settings.report {
            self.set_settings(crate::workspace::Settings {
                report: r,
                ..self.settings.clone()
            });
        }
    }

    /// Asks for a picture and makes it the logo.
    fn choose_logo(&mut self) {
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Choose a Logo"))
            .add_filter(tr("Pictures"), &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .set_directory(self.dialog_dir());
        crate::dialog::open_then(dialog, self, |st, p| st.take_logo(&p));
    }

    /// Makes the picture file `from` the logo.
    fn take_logo(&mut self, from: &Path) {
        let kept = folder()
            .or_else(|| cfg!(target_arch = "wasm32").then(PathBuf::new))
            .ok_or_else(|| tr("The program has no folder for its settings.").to_string())
            .and_then(|d| keep(from, &d));
        match kept {
            Ok((name, pic)) => {
                self.report_logo = Some((name.clone(), Some(Arc::new(pic))));
                self.set_report(ReportSettings {
                    logo: name,
                    ..self.settings.report.clone()
                });
            }
            Err(e) => {
                self.notice = Some(crate::file::Notice {
                    title: "Logo not read".into(),
                    lines: vec![from.display().to_string(), e],
                })
            }
        }
    }
}

/// The logo in a small box.
fn logo_box(ui: &mut egui::Ui, logo: &Arc<Picture>) {
    let id = egui::Id::new("report-logo");
    let ptr = Arc::as_ptr(logo) as usize;
    let kept = ui.data(|d| d.get_temp::<(usize, egui::TextureHandle)>(id));
    let tex = match kept.filter(|(p, _)| *p == ptr) {
        Some((_, t)) => t,
        None => {
            let size = [logo.width as usize, logo.height as usize];
            let img = egui::ColorImage::from_rgba_unmultiplied(size, &logo.rgba);
            let t = crate::resources::load_texture(ui.ctx(), "report-logo", img, egui::TextureOptions::LINEAR);
            ui.data_mut(|d| d.insert_temp(id, (ptr, t.clone())));
            t
        }
    };
    let (w, h) = (logo.width.max(1) as f32, logo.height.max(1) as f32);
    let k = (150.0 / w).min(48.0 / h);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w * k + 8.0, h * k + 8.0), egui::Sense::hover());
    // White as the paper: a dark logo shows.
    ui.painter().rect_filled(rect, 2.0, egui::Color32::WHITE);
    ui.painter().image(
        tex.id(),
        rect.shrink(4.0),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

/// The Report Settings window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_report {
        return;
    }
    let mut open = true;
    let mut r = st.settings.report.clone();
    let mut paper = st.settings.output.paper;
    let (mut choose, mut preview) = (false, false);
    let window = crate::kit::Window::new(tr("Report Settings")).id(egui::Id::new("Report Settings"));
    crate::dock::docked(window, ctx, egui::Id::new("Report Settings"), st.canvas_rect)
        .open(&mut open)
        .resizable(false)
        .default_height(crate::dock::list_height(st.canvas_rect, 640.0))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.weak(tr(
                    "For the worksheet, the approval sheet, the quote and the other sheets of all designs.",
                ));
                egui::Grid::new("report_company")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        crate::order::text_row(ui, tr("Company"), &mut r.company, "");
                        ui.label(tr("Address"));
                        ui.add(
                            egui::TextEdit::multiline(&mut r.address)
                                .char_limit(MAX_TEXT_CHARS)
                                .desired_rows(3)
                                .desired_width(220.0)
                                .hint_text(tr("Street, city, phone, web")),
                        );
                        ui.end_row();
                        ui.label(tr("Logo"));
                        ui.vertical(|ui| {
                            match &st.report_logo {
                                Some((_, Some(l))) => logo_box(ui, l),
                                Some((_, None)) => {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(230, 150, 20),
                                        tr("The logo cannot be read. Choose it again."),
                                    );
                                }
                                None => {}
                            }
                            ui.horizontal(|ui| {
                                choose = ui.button(tr("Choose…")).clicked();
                                if ui
                                    .add_enabled(!r.logo.is_empty(), egui::Button::new(tr("Remove")))
                                    .clicked()
                                {
                                    r.logo.clear();
                                }
                            });
                        });
                        ui.end_row();
                        ui.label(tr("Terms"));
                        ui.add(
                            egui::TextEdit::multiline(&mut r.terms)
                                .char_limit(MAX_TEXT_CHARS)
                                .desired_rows(3)
                                .desired_width(220.0)
                                .hint_text(tr("For the quote and the approval sheet")),
                        );
                        ui.end_row();
                        ui.label(tr("Paper"));
                        let all = Paper::ALL.map(|x| (x, tr(x.label()), ""));
                        crate::kit::choice(ui, &mut paper, &all);
                        ui.end_row();
                    });
                egui::CollapsingHeader::new(tr("Details"))
                    .id_salt("report_details")
                    .show(ui, |ui| details(ui, st, &mut r));
                ui.add_space(4.0);
                preview = crate::kit::button(ui, tr("Print Preview…")).clicked();
            });
        });
    st.set_report(r);
    if paper != st.settings.output.paper {
        let mut s = st.settings.clone();
        s.output.paper = paper;
        st.set_settings(s);
    }
    st.refresh_logo();
    if choose {
        st.choose_logo();
    }
    if preview {
        st.preview = Some(Default::default());
    }
    if !open {
        st.show_report = false;
    }
}

/// The sections that print, and the text of the barcode.
fn details(ui: &mut egui::Ui, st: &mut AppState, r: &mut ReportSettings) {
    ui.label(tr("These parts print:"));
    ui.horizontal_wrapped(|ui| {
        for s in Section::ALL {
            let mut on = r.shows(s);
            if ui.checkbox(&mut on, tr(s.label())).changed() {
                r.set(s, on);
            }
        }
    });
    ui.checkbox(&mut r.all_colorways, tr("All colorways")).on_hover_text(tr(
        "The worksheet and the approval sheet end with a picture and the threads of each colorway. The Threads panel can leave a colorway out.",
    ));
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(tr("Barcode text"));
        ui.add(
            egui::TextEdit::singleline(&mut r.barcode_text)
                .char_limit(emb_model::order::MAX_FIELD_CHARS)
                .hint_text(tr("Order number or file name"))
                .desired_width(170.0),
        );
        let field = |f: &str| match f {
            "{order}" => tr("Order number"),
            "{file}" => tr("File name"),
            "{design}" => tr("Design name"),
            "{customer}" => tr("Customer"),
            "{reference}" => tr("Customer reference"),
            "{due}" => tr("Due date"),
            _ => tr("Colorway"),
        };
        ui.menu_button(egui_phosphor::regular::CARET_DOWN, |ui| {
            for f in FIELDS {
                if ui.button(format!("{}  {f}", field(f))).clicked() {
                    r.barcode_text.push_str(f);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tr("Add a field to the text"));
    });
    if !r.barcode_text.trim().is_empty() {
        let kind = st.settings.output.barcode;
        let data = st.barcode_sample(r);
        ui.weak(fill("This design: {}", &[&data]));
        if kind == emb_render::barcode::BarcodeKind::None {
            ui.weak(tr("The barcode is off (Output Design > Details)."));
        } else if emb_render::barcode::width_mm(kind, &data, 70.0).is_none_or(|w| w > emb_render::sheet::MAX_BARCODE_MM)
        {
            ui.colored_label(
                egui::Color32::from_rgb(230, 150, 20),
                tr("The barcode cannot hold this text: it is too long or has other letters. The worksheet has no barcode then."),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use emb_model::{HoopCatalog, MachineCatalog};

    fn state() -> AppState {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_sample_objects();
        st
    }

    #[test]
    fn the_window_draws_and_changes_nothing() {
        let mut st = state();
        let before = st.settings.clone();
        st.show_report = true;
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), &mut st));
            out.textures_delta.clear();
        }
        assert!(st.show_report && st.settings == before);
    }

    #[test]
    fn a_logo_is_kept_as_a_file_and_prints() {
        let dir = std::env::temp_dir().join(format!("emb-logo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("mine.png");
        let red = Picture {
            width: 40,
            height: 20,
            rgba: [200, 0, 0, 255].repeat(800),
        };
        std::fs::write(&from, red.png()).unwrap();
        let (name, pic) = keep(&from, &dir.join("report")).unwrap();
        assert_eq!((pic.width, pic.height), (40, 20));
        assert!(dir.join("report").join(&name).is_file());
        assert_eq!(
            keep(&from, &dir.join("report")).unwrap().0,
            name,
            "the same logo, one file"
        );
        std::fs::write(&from, b"no picture").unwrap();
        assert!(keep(&from, &dir).is_err());
        std::fs::remove_dir_all(&dir).ok();

        let mut st = state();
        let plain = st.preview_pages_for_test(Default::default());
        st.settings.report.company = "Stitch Works".into();
        st.settings.report.logo = name.clone();
        st.report_logo = Some((name, Some(Arc::new(pic))));
        let with = st.preview_pages_for_test(Default::default());
        let images = |p: &emb_render::page::Page| {
            let is = |o: &&emb_render::page::Op| matches!(o, emb_render::page::Op::Image { .. });
            p.ops.iter().filter(is).count()
        };
        assert_eq!((images(&plain[0]), images(&with[0])), (0, 1));
        // A logo that is gone: the sheets have the company only.
        st.report_logo = Some((st.settings.report.logo.clone(), None));
        assert_eq!(images(&st.preview_pages_for_test(Default::default())[0]), 0);
        // The name in the settings is no path to another folder.
        st.settings.report.logo = "../settings.json".into();
        st.refresh_logo();
        assert!(matches!(st.report_logo, Some((_, None))));
    }
}
