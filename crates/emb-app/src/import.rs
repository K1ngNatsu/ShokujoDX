//! Import (ADR 0253): one command for each kind of file. The user picks a
//! file; the program sees its type and asks what to make of it. Before,
//! there were six commands, and the user had to know which one takes the
//! file.
//!
//! The File menu still has a command for each way, for users who know them.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui_phosphor::regular as ph;

use crate::app::AppState;
use crate::file::Notice;
use crate::i18n::tr;
use crate::vectors::ArtworkImport;

/// A file that waits for an answer: what to make of it.
#[derive(Debug, Clone)]
pub struct ImportAsk {
    pub path: PathBuf,
    ways: Vec<Way>,
}

/// What the program can make of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// A picture: the Picture to Design window.
    Design,
    /// A picture: under the design, to draw over it.
    Backdrop,
    /// Artwork: fills and lines with stitches.
    Objects,
    /// Artwork: each shape as a line.
    Lines,
    /// Artwork: vectors with no stitches.
    Vectors,
    /// A machine file: its stitches go into this design.
    Insert,
    /// A machine file or an Ink/Stitch file: a design of its own.
    Open,
}

impl Way {
    fn texts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Way::Design => (
                ph::MAGIC_WAND,
                tr("Make embroidery from it"),
                tr("The program removes the background, reduces the colors and makes the stitches with you."),
            ),
            Way::Backdrop => (
                ph::IMAGE,
                tr("Draw over it"),
                tr("The picture goes under the design, and you draw the shapes yourself. It does not sew."),
            ),
            Way::Objects => (
                ph::PAINT_BUCKET,
                tr("Embroidery objects"),
                tr("Fills and lines with stitches, ready to sew."),
            ),
            Way::Lines => (
                ph::PATH,
                tr("Lines only"),
                tr("A running-stitch line along each shape."),
            ),
            Way::Vectors => (
                ph::PEN_NIB,
                tr("Artwork without stitches"),
                tr("The shapes stay artwork. You convert them to stitches later."),
            ),
            Way::Insert => (
                ph::PLUS_CIRCLE,
                tr("Add it to this design"),
                tr("Its stitches go to the middle of the hoop."),
            ),
            Way::Open => (
                ph::FOLDER_OPEN,
                tr("Open it as a design"),
                tr("It opens in a tab of its own. This design does not change."),
            ),
        }
    }
}

/// The type of a file, in lower case.
fn ext_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// What the program can make of the file `path`, the best way first.
fn ways(path: &Path) -> Vec<Way> {
    let ext = ext_of(path);
    let has = |list: &[&str]| list.contains(&ext.as_str());
    if has(&crate::backdrop::FILE_TYPES) {
        vec![Way::Design, Way::Backdrop]
    } else if has(&emb_formats::artwork::ARTWORK_EXTENSIONS) {
        let inkstitch =
            ext == "svg" && crate::dialog::read(path).is_ok_and(|b| emb_formats::inkstitch::is_inkstitch(&b));
        let mut ways = vec![Way::Objects, Way::Vectors, Way::Lines];
        if inkstitch {
            ways.insert(0, Way::Open);
        }
        ways
    } else if has(&emb_formats::READ_EXTENSIONS) {
        vec![Way::Insert, Way::Open]
    } else {
        Vec::new()
    }
}

impl AppState {
    /// Import: asks for a file of any kind, then what to make of it.
    pub fn import_any_dialog(&mut self) {
        let mut all: Vec<&str> = crate::backdrop::FILE_TYPES.to_vec();
        all.extend(emb_formats::artwork::ARTWORK_EXTENSIONS);
        all.push("dxf");
        all.extend(emb_formats::READ_EXTENSIONS);
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Import a file"))
            .add_filter(tr("All files that the program reads"), &all)
            .add_filter(tr("Pictures (PNG, JPEG, BMP, TIFF, GIF)"), &crate::backdrop::FILE_TYPES)
            .add_filter(
                tr("Vector artwork (SVG, PDF, AI, EPS, EMF, WMF)"),
                &emb_formats::artwork::ARTWORK_EXTENSIONS,
            )
            .add_filter(tr("DXF drawing (opens as a sketch)"), &["dxf"])
            .add_filter(tr("Machine files"), &emb_formats::READ_EXTENSIONS)
            .set_directory(self.dialog_dir());
        crate::dialog::open_then(dialog, self, |st, p| st.import_file(&p));
    }

    /// Asks what to make of the file `path`. A file with one way (a DXF
    /// drawing, a project) comes in at once.
    pub fn import_file(&mut self, path: &Path) {
        let ways = ways(path);
        if ways.is_empty() {
            self.open_imported(path);
        } else {
            self.import_ask = Some(ImportAsk {
                path: path.to_path_buf(),
                ways,
            });
        }
    }

    /// Opens the file as File > Open does (in a browser: the upload).
    fn open_imported(&mut self, path: &Path) {
        #[cfg(not(target_arch = "wasm32"))]
        self.open_any(path);
        #[cfg(target_arch = "wasm32")]
        match crate::dialog::read(path) {
            Ok(b) if emb_formats::inkstitch::is_inkstitch(&b) => self.open_svg_design(path),
            Ok(b) => self.open_upload(&path.display().to_string(), b),
            Err(e) => self.message = crate::i18n::fill("Cannot read {}: {}", &[&(path.display()), &e]),
        }
    }

    /// Brings the file in, in the way that the user chose.
    pub fn import_as(&mut self, path: &Path, way: Way) {
        if way == Way::Open {
            self.open_imported(path);
            return;
        }
        if way == Way::Insert {
            self.insert_machine_file(path, &ext_of(path));
            return;
        }
        let bytes = match crate::dialog::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot read file".into(),
                    lines: vec![path.display().to_string(), e.to_string()],
                });
                return;
            }
        };
        let name = path.display().to_string();
        match way {
            Way::Design | Way::Backdrop => {
                let before = self.doc.state_id();
                self.import_bitmap_bytes(bytes, &name);
                if way == Way::Design && self.notice.is_none() {
                    self.open_wizard();
                    let now = self.doc.state_id();
                    if let Some(w) = self.wizard.as_mut() {
                        w.imported = (now != before).then_some(now);
                    }
                }
            }
            Way::Objects => self.import_svg_as(&bytes, &name, ArtworkImport::Objects),
            Way::Lines => self.import_svg_as(&bytes, &name, ArtworkImport::Lines),
            Way::Vectors => self.import_svg_as(&bytes, &name, ArtworkImport::Vectors),
            Way::Insert | Way::Open => {}
        }
    }
}

/// The window that asks what to make of the file.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    let Some(ask) = st.import_ask.clone() else { return };
    let mut picked = None;
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::new("Import")).show(ctx, |ui| {
        ui.set_width(460.0_f32.min(ctx.content_rect().width() - 40.0));
        close = crate::kit::modal_title(ui, tr("Import"));
        let name = ask.path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        ui.label(crate::i18n::fill("What do you want to make of {}?", &[&name]));
        ui.add_space(4.0);
        for way in &ask.ways {
            let (icon, name, text) = way.texts();
            if crate::kit::option_row(ui, icon, name, text).clicked() {
                picked = Some(*way);
            }
        }
        ui.add_space(4.0);
        close |= crate::kit::button(ui, tr("Cancel")).clicked();
    });
    if let Some(way) = picked {
        st.import_ask = None;
        st.import_as(&ask.path, way);
    } else if close || modal.should_close() {
        st.import_ask = None;
    }
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog, ObjectKind};

    use super::*;

    #[test]
    fn each_kind_of_file_has_its_ways() {
        let w = |name: &str| ways(Path::new(name));
        assert_eq!(w("Dog.JPG"), [Way::Design, Way::Backdrop]);
        assert_eq!(w("logo.pdf"), [Way::Objects, Way::Vectors, Way::Lines]);
        assert_eq!(w("patch.DST"), [Way::Insert, Way::Open]);
        assert!(w("part.dxf").is_empty() && w("a.embproj").is_empty());
    }

    #[test]
    fn an_svg_comes_in_as_the_user_chose() {
        let dir = std::env::temp_dir().join(format!("emb-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let svg = dir.join("shape.svg");
        std::fs::write(
            &svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="20mm" viewBox="0 0 40 20"><rect width="40" height="20" fill="red"/></svg>"#,
        )
        .unwrap();
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.import_file(&svg);
        let ask = st.import_ask.take().expect("the question");
        let kinds: Vec<&str> = ask
            .ways
            .clone()
            .into_iter()
            .map(|way| {
                st.import_as(&ask.path, way);
                let kind = match st.doc.design().objects().last().map(|o| &o.kind) {
                    Some(ObjectKind::Fill { .. }) => "fill",
                    Some(ObjectKind::Vector { .. }) => "vector",
                    Some(ObjectKind::Running { .. }) => "line",
                    _ => "other",
                };
                st.undo();
                kind
            })
            .collect();
        assert_eq!(kinds, ["fill", "vector", "line"]);
        std::fs::remove_dir_all(dir).ok();
    }
}
