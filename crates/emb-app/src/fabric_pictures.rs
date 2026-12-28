//! The Fabric Pictures window (P29 Milestones 1 and 2, ADR 0301): the
//! photos of the user's fabrics in the design, each with its real width. A
//! fabric goes behind the design (for the current colorway) or on the
//! selected pieces of appliqué.

use std::sync::Arc;

use eframe::egui;
use emb_model::fabric_picture::{FABRIC_WIDTH_MM, MAX_FABRIC_PICTURES};
use emb_model::{FabricFit, FabricPicture, MergeKey, ObjectId, ObjectKind, Rgb};

use crate::app::AppState;
use crate::file::Notice;
use crate::i18n::{fill, tr};
use crate::workspace::Length;

/// The real width of a new picture, mm: about a hand and a half. The user
/// measures it.
const NEW_WIDTH_MM: f64 = 200.0;
/// The side of a small picture in the list, points.
const THUMB: f32 = 56.0;

impl AppState {
    /// Adds the picture file `bytes` as a fabric (one undo step) and
    /// returns its number; an error shows as a notice.
    pub fn add_fabric_bytes(&mut self, bytes: &[u8], name: &str) -> Option<u32> {
        let file = std::path::Path::new(name)
            .file_stem()
            .map_or_else(|| name.to_string(), |n| n.to_string_lossy().into_owned());
        let made = emb_art::fabric_image(bytes, crate::resources::decode_budget())
            .map_err(|e| crate::resources::decode_error(&e));
        let (data, pixels) = match made {
            Ok(v) => v,
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot load picture".into(),
                    lines: vec![name.to_string(), e],
                });
                return None;
            }
        };
        let data = Arc::new(data);
        let color = emb_render::cloth::Cloth::shared(&data).map_or(Rgb(255, 255, 255), |c| c.mean());
        let picture = FabricPicture {
            id: 0,
            name: file,
            data,
            pixels,
            width_mm: NEW_WIDTH_MM,
            color,
        };
        // (Also if the user measured it or gave it another name.)
        if let Some(old) = (self.doc.design().fabric_pictures.iter()).find(|p| p.data == picture.data) {
            self.message = tr("The design has this fabric already.").into();
            return Some(old.id);
        }
        if self.doc.design().fabric_pictures.len() >= MAX_FABRIC_PICTURES {
            self.message = fill("A design has at most {} pictures of fabrics.", &[&MAX_FABRIC_PICTURES]);
            return None;
        }
        let id = self
            .doc
            .edit(tr("Add fabric picture"), |d| d.add_fabric_picture(picture));
        if self.doc.is_refused() {
            return None;
        }
        self.message = tr("Fabric added. Set the real width of the fabric in the picture.").into();
        Some(id)
    }

    /// Asks for a picture file of a fabric.
    pub fn add_fabric_dialog(&mut self) -> Option<u32> {
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Load a picture of a fabric"))
            .add_filter(tr("Pictures (PNG, JPEG, BMP, TIFF, GIF)"), &crate::backdrop::FILE_TYPES)
            .set_directory(self.dialog_dir());
        #[cfg(not(target_arch = "wasm32"))]
        return self.add_fabric_file(&dialog.pick_file()?);
        // The browser: the picture comes in a later frame, in the list.
        #[cfg(target_arch = "wasm32")]
        {
            crate::dialog::open_then(dialog, self, |st, p| {
                st.add_fabric_file(&p);
            });
            None
        }
    }

    /// Adds the picture file `p` of a fabric.
    fn add_fabric_file(&mut self, p: &std::path::Path) -> Option<u32> {
        match crate::dialog::read(p) {
            Ok(bytes) => self.add_fabric_bytes(&bytes, &p.display().to_string()),
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot read file".into(),
                    lines: vec![p.display().to_string(), e.to_string()],
                });
                None
            }
        }
    }

    /// The selected appliqué objects that can change (not locked and not
    /// hidden).
    fn selected_appliques(&self) -> Vec<ObjectId> {
        let d = self.doc.design();
        let change = |id: &ObjectId| {
            d.object(*id).is_some_and(|o| {
                !o.locked && self.view_filter.shows(o) && matches!(o.kind, ObjectKind::Applique { .. })
            })
        };
        self.selected().into_iter().filter(change).collect()
    }

    /// Puts the fabric `id` on all the pieces of the selected appliqué
    /// objects (one undo step). A piece keeps the turn of its fabric.
    pub fn fabric_on_selection(&mut self, id: u32) {
        let ids = self.selected_appliques();
        if ids.is_empty() {
            self.message = tr("Select an appliqué object first.").into();
            return;
        }
        let d = self.doc.design();
        let mut all = ids.iter().filter_map(|o| d.object(*o)).flat_map(|o| match &o.kind {
            ObjectKind::Applique { pieces, .. } => pieces.as_slice(),
            _ => &[],
        });
        if all.all(|p| p.picture.is_some_and(|f| f.picture == id)) {
            self.message = tr("The pieces have this fabric already.").into();
            return;
        }
        let n = self.doc.edit(tr("Fabric on the pieces"), |d| {
            let mut n = 0;
            for o in &ids {
                if let Some(ObjectKind::Applique { pieces, .. }) = d.object_mut(*o).map(|o| &mut o.kind) {
                    for p in pieces.iter_mut() {
                        let fit = p.picture.unwrap_or(FabricFit::new(id));
                        p.picture = Some(FabricFit { picture: id, ..fit });
                        n += 1;
                    }
                }
            }
            n
        });
        self.message = crate::kit::count(n, "The fabric is on 1 piece.", "The fabric is on {} pieces.");
    }
}

/// A list of the fabrics of the design for one piece: its color, a picture,
/// or a new one. Returns the choice, if the user made one.
pub fn choose(
    ui: &mut egui::Ui,
    st: &mut AppState,
    salt: impl std::hash::Hash + std::fmt::Debug,
    now: Option<u32>,
) -> Option<Option<u32>> {
    let list: Vec<(u32, String)> = (st.doc.design().fabric_pictures.iter())
        .map(|p| (p.id, p.name.clone()))
        .collect();
    let mut chosen = None;
    let mut add = false;
    let name = now.and_then(|id| list.iter().find(|p| p.0 == id)).map(|p| p.1.clone());
    egui::ComboBox::from_id_salt(salt)
        .selected_text(name.unwrap_or_else(|| tr("Only the color").into()))
        .width(130.0)
        .truncate()
        .show_ui(ui, |ui| {
            if ui.selectable_label(now.is_none(), tr("Only the color")).clicked() {
                chosen = Some(None);
            }
            for (id, name) in &list {
                if ui.selectable_label(now == Some(*id), name).clicked() {
                    chosen = Some(Some(*id));
                }
            }
            if ui.selectable_label(false, tr("Add a Picture…")).clicked() {
                add = true;
            }
        })
        .response
        .on_hover_text(tr("The picture of the fabric of this piece."));
    if add {
        chosen = st.add_fabric_dialog().map(Some);
    }
    chosen
}

/// The Fabric Pictures window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_fabric_pictures {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("Fabric Pictures");
    let window = crate::kit::Window::new(tr("Fabric Pictures")).id(id);
    crate::dock::docked(window, ctx, id, st.canvas_rect)
        .open(&mut open)
        .default_width(420.0)
        .show(ctx, |ui| contents(ui, st));
    st.show_fabric_pictures &= open;
}

fn contents(ui: &mut egui::Ui, st: &mut AppState) {
    ui.weak(tr(
        "Photos of your fabrics, taken straight from above. They are in the project file. \
         Each fabric shows at its real size: measure the part that the photo shows.",
    ));
    ui.add_space(4.0);
    let some = !st.doc.design().fabric_pictures.is_empty();
    if some {
        egui::ScrollArea::vertical()
            .max_height(crate::dock::list_height(st.canvas_rect, 380.0))
            .show(ui, |ui| list(ui, st));
        ui.add_space(4.0);
    }
    crate::kit::row(ui, |ui| {
        if crate::kit::main_button(ui, true, tr("Add Picture…")).clicked() {
            st.add_fabric_dialog();
        }
        let behind = st.doc.design().background_picture.is_some();
        if behind
            && crate::kit::button(ui, tr("No Fabric Behind the Design"))
                .on_hover_text(tr("The canvas shows the background color again."))
                .clicked()
        {
            st.doc
                .edit(tr("Fabric behind the design"), |d| d.set_background_picture(None));
        }
    });
}

fn list(ui: &mut egui::Ui, st: &mut AppState) {
    let pictures = st.doc.design().fabric_pictures.clone();
    for p in &pictures {
        ui.push_id(("fabric", p.id), |ui| row(ui, st, p));
        ui.separator();
    }
}

fn row(ui: &mut egui::Ui, st: &mut AppState, p: &FabricPicture) {
    let d = st.doc.design();
    let behind = d.background.is_some() && d.background_picture == Some(p.id);
    let pieces = d.pieces_with_fabric(p.id);
    let some_applique = !st.selected_appliques().is_empty();
    ui.horizontal(|ui| {
        thumbnail(ui, st, p);
        ui.vertical(|ui| {
            crate::kit::row(ui, |ui| {
                let mut name = p.name.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0));
                if r.changed() {
                    let key = MergeKey::new(format!("fabric-name-{}", p.id));
                    change(st, "Name of the fabric", key, p.id, |f| f.name = name);
                }
                if r.lost_focus() {
                    st.doc.end_merge();
                }
                crate::kit::next_line(ui);
                ui.label(tr("Real width"))
                    .on_hover_text(tr("How wide the fabric in the photo is. The fabric repeats after it."));
                let mut w = p.width_mm;
                let r = ui.add(
                    crate::workspace::drag(&mut w)
                        .range(FABRIC_WIDTH_MM)
                        .clamp_existing_to_range(false)
                        .speed(1.0)
                        .length(),
                );
                if r.changed() {
                    let key = MergeKey::new(format!("fabric-width-{}", p.id));
                    change(st, "Width of the fabric", key, p.id, |f| {
                        f.width_mm = w.clamp(*FABRIC_WIDTH_MM.start(), *FABRIC_WIDTH_MM.end());
                    });
                }
                if r.drag_stopped() || r.lost_focus() {
                    st.doc.end_merge();
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut on = behind;
                if ui
                    .checkbox(&mut on, tr("Behind the design"))
                    .on_hover_text(tr(
                        "The fabric that the design is sewn on. It changes with the colorway.",
                    ))
                    .changed()
                {
                    let id = on.then_some(p.id);
                    st.doc
                        .edit(tr("Fabric behind the design"), |d| d.set_background_picture(id));
                }
                if ui
                    .add_enabled(some_applique, egui::Button::new(tr("On the Selection")))
                    .on_hover_text(tr(
                        "Put this fabric on all the pieces of the selected appliqué objects.",
                    ))
                    .on_disabled_hover_text(tr("Select an appliqué object first."))
                    .clicked()
                {
                    st.fabric_on_selection(p.id);
                }
                if ui
                    .button(tr("Remove"))
                    .on_hover_text(tr(
                        "Take the picture out of the design. The pieces show their color again.",
                    ))
                    .clicked()
                {
                    st.doc
                        .edit(tr("Remove fabric picture"), |d| d.remove_fabric_picture(p.id));
                }
                if pieces > 0 {
                    ui.weak(crate::kit::count(pieces, "on 1 piece", "on {} pieces"));
                }
            });
        });
    });
}

fn change(st: &mut AppState, label: &'static str, key: MergeKey, id: u32, f: impl FnOnce(&mut FabricPicture)) {
    st.doc.edit_merged(tr(label), key, |d| {
        if let Some(p) = d.fabric_pictures.iter_mut().find(|p| p.id == id) {
            f(p);
        }
    });
}

/// The middle of the picture as a square.
fn thumbnail(ui: &mut egui::Ui, st: &mut AppState, p: &FabricPicture) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(THUMB, THUMB), egui::Sense::hover());
    let Some(cloth) = emb_render::cloth::Cloth::shared(&p.data) else {
        ui.painter().rect_filled(rect, 3.0, crate::canvas::color32(p.color));
        return;
    };
    let tex = st.cloth_textures.of(ui.ctx(), &cloth);
    let (w, h) = (p.pixels.0.max(1) as f32, p.pixels.1.max(1) as f32);
    let side = w.min(h);
    let half = egui::vec2(side / w, side / h) / 2.0;
    let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), half * 2.0);
    egui::Image::new((tex.id(), rect.size()))
        .uv(uv)
        .corner_radius(3.0)
        .paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point};
    use emb_model::{AppliqueParams, AppliquePiece};

    use super::*;
    use crate::test_util::Harness;

    fn png(c: [u8; 3]) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(16, 8, |x, _| {
            image::Rgba(if x < 8 {
                [c[0], c[1], c[2], 255]
            } else {
                [250, 250, 250, 255]
            })
        });
        emb_art::encode_png(&img).unwrap()
    }

    fn piece(h: &mut Harness, x: f64) -> ObjectId {
        h.st.doc.edit("Add", |d| {
            let t = d.add_thread("red", Rgb(200, 0, 0));
            let square = Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0)));
            d.add_object(
                t,
                ObjectKind::Applique {
                    pieces: vec![AppliquePiece::new(square, Vec::new())],
                    params: AppliqueParams::default(),
                },
            )
        })
    }

    #[test]
    fn a_fabric_goes_on_the_selected_pieces_and_behind_the_design() {
        let mut h = Harness::empty();
        let (a, b) = (piece(&mut h, 0.0), piece(&mut h, 40.0));
        h.st.show_fabric_pictures = true;
        h.frame(vec![]);
        let steps = h.st.doc.undo_len();
        let dots = h.st.add_fabric_bytes(&png([200, 0, 0]), "C:/photos/dots.png").unwrap();
        assert_eq!(h.st.doc.undo_len(), steps + 1, "one undo step");
        assert_eq!(h.st.doc.design().fabric_picture(dots).unwrap().name, "dots");
        assert_eq!(
            h.st.add_fabric_bytes(&png([200, 0, 0]), "dots.png"),
            Some(dots),
            "one time"
        );
        // The same picture makes no undo step, also with another width.
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        h.st.doc.edit("Width", |d| d.fabric_pictures[0].width_mm = 90.0);
        assert_eq!(h.st.add_fabric_bytes(&png([200, 0, 0]), "again.png"), Some(dots));
        assert_eq!(
            (h.st.doc.undo_len(), h.st.doc.design().fabric_pictures.len()),
            (steps + 2, 1)
        );
        h.st.selection.clear();
        h.st.fabric_on_selection(dots);
        assert_eq!(h.st.doc.design().pieces_with_fabric(dots), 0);
        h.st.selection.set_all(vec![a, b]);
        h.st.doc.edit("Lock", |d| d.object_mut(b).unwrap().locked = true);
        h.st.fabric_on_selection(dots);
        assert_eq!(h.st.doc.design().pieces_with_fabric(dots), 1, "not the locked one");
        let steps = h.st.doc.undo_len();
        h.st.fabric_on_selection(dots);
        assert_eq!(h.st.doc.undo_len(), steps, "the same fabric: no undo step");
        h.st.doc.edit("Behind", |d| d.set_background_picture(Some(dots)));
        h.frame(vec![]);
        h.st.show_plan = false;
        h.frame(vec![]);
        // A copy in another tab has the fabric.
        h.st.selection.set(a);
        let ctx = h.ctx.clone();
        h.st.copy_selection(&ctx);
        h.st.start_design(emb_model::Design::new("other"));
        h.st.paste(None);
        assert_eq!(h.st.doc.design().fabric_pictures.len(), 1);
        assert_eq!(h.st.doc.design().pieces_with_fabric(1), 1);
        assert!(h.st.add_fabric_bytes(b"no picture", "x.png").is_none() && h.st.notice.is_some());
    }
}
