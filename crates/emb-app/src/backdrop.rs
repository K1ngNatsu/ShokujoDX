//! The backdrop pictures: import, paste, textures, drawing and the Backdrop
//! panel. See `docs/design/p2-plan.md` (Milestone 1 decisions) and ADR 0300
//! (more than one picture; the picture tools work on the current one).

use crate::workspace::Length;
use std::sync::Arc;

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, TextureHandle, TextureOptions};
use emb_geom::{BBox, Point};
use emb_model::{Backdrop, HoopSelection, MergeKey, backdrop::MIN_WIDTH_MM};

use crate::app::AppState;
use crate::file::Notice;
use crate::i18n::tr;
use crate::manipulate::ViewMap;

/// Images larger than this (pixels per side) are made smaller for the texture.
pub const MAX_TEXTURE_SIDE: u32 = 4096;
/// A new backdrop fills this part of the hoop field.
const FIT_FRACTION: f64 = 0.8;
/// Width of a new backdrop when the design has no hoop, in mm.
const OPEN_FIELD_WIDTH_MM: f64 = 100.0;
/// The picture files that the program reads (TIFF and GIF: P10 Milestone 6).
pub const FILE_TYPES: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "tif", "tiff", "gif"];

/// The texture of a backdrop, made again when the image bytes change.
pub struct BackdropTexture {
    data: Arc<Vec<u8>>,
    pub texture: TextureHandle,
}

/// Decodes an image file to RGBA pixels, upright (the EXIF orientation of
/// a photo applied), at most [`MAX_TEXTURE_SIDE`] and `max_side` pixels on
/// its long side, with the memory budget of a decode (ADR 0077).
pub fn decode(bytes: &[u8], max_side: usize) -> Result<egui::ColorImage, String> {
    let side = MAX_TEXTURE_SIDE.min(u32::try_from(max_side).unwrap_or(u32::MAX));
    let rgba = emb_art::decode_fit(bytes, side, crate::resources::decode_budget())
        .map_err(|e| crate::resources::decode_error(&e))?;
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

/// Pixel size of an image file, upright, without a full decode.
fn pixel_size(bytes: &[u8]) -> Result<(u32, u32), String> {
    emb_art::picture_size(bytes)
}

/// Gives the backdrop and the product picture of a design that was saved
/// before P12 Milestone 1 their upright pixel size: then the program did
/// not apply the EXIF orientation, so a turned photo has its width and
/// height the wrong way round. The backdrop keeps its width and center.
pub fn upright(d: &mut emb_model::Design) {
    let turned = |data: &[u8], pixels: (u32, u32)| {
        pixel_size(data)
            .ok()
            .filter(|&p| p != pixels && p == (pixels.1, pixels.0))
    };
    for b in d.backdrop.iter_mut().chain(&mut d.pictures) {
        if let Some(p) = turned(&b.data, b.pixels) {
            let c = b.center();
            b.pixels = p;
            b.set_center(c);
        }
    }
    if let Some(p) = d.product.as_mut().and_then(|v| v.picture.as_mut())
        && let Some(px) = turned(&p.data, p.pixels)
    {
        p.pixels = px;
    }
}

impl AppState {
    /// The box that a new backdrop fits in: the hoop field, or an open field at the hoop center.
    fn backdrop_target(&self) -> BBox {
        let d = self.doc.design();
        let c = d.hoop.center;
        match &d.hoop.selection {
            HoopSelection::Preset { id } => match self.hoops.get(id) {
                Some(h) => h.field_bbox(c),
                None => BBox::from_center_size(c, OPEN_FIELD_WIDTH_MM, OPEN_FIELD_WIDTH_MM),
            },
            HoopSelection::OpenField => BBox::from_center_size(c, OPEN_FIELD_WIDTH_MM, OPEN_FIELD_WIDTH_MM),
        }
    }

    /// Puts the image under the design, on top of the other pictures and
    /// fitted to the hoop, as one undo step. It is the current picture then.
    pub fn import_bitmap_bytes(&mut self, bytes: Vec<u8>, name: &str) {
        self.take_bitmap(bytes, name, false);
    }

    /// As [`Self::import_bitmap_bytes`]; with `replace`, in place of the
    /// current picture.
    fn take_bitmap(&mut self, bytes: Vec<u8>, name: &str, replace: bool) {
        let pixels = match pixel_size(&bytes).and_then(|p| {
            if p.0 > 0 && p.1 > 0 {
                Ok(p)
            } else {
                Err("empty image".into())
            }
        }) {
            Ok(p) => p,
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot load picture".into(),
                    lines: vec![name.to_string(), e],
                });
                return;
            }
        };
        // The design file goes to other people: no place and time of a photo.
        let bytes = match emb_art::metadata::without_metadata(&bytes, crate::resources::decode_budget()) {
            Ok(b) => b,
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot load picture".into(),
                    lines: vec![name.to_string(), crate::resources::decode_error(&e)],
                });
                return;
            }
        };
        let target = self.backdrop_target();
        let aspect = f64::from(pixels.1) / f64::from(pixels.0);
        let width = (target.width() * FIT_FRACTION).min(target.height() * FIT_FRACTION / aspect);
        let file = std::path::Path::new(name)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| name.to_string());
        let mut backdrop = Backdrop::new(file, bytes, pixels, target.center(), width);
        let more = !replace && self.doc.design().backdrop.is_some();
        // One more picture goes over the others: the user moves it first.
        backdrop.locked = !more;
        self.doc.edit(tr("Load backdrop"), |d| {
            if replace {
                d.backdrop = Some(backdrop);
            } else {
                d.add_backdrop(backdrop);
            }
        });
        if self.doc.is_refused() {
            // (The notice of the refused change says why.)
            return;
        }
        self.message = if more {
            tr("One more backdrop picture. Drag it to its place, then lock it in the Backdrop panel.").into()
        } else {
            tr("Backdrop loaded and locked. Unlock it in the Backdrop panel to move it.").into()
        };
    }

    /// Pastes the picture of the system clipboard (a screenshot, a picture
    /// copied in a browser) as a backdrop picture. `false`: there is none.
    pub fn paste_picture(&mut self) -> bool {
        match clipboard_picture() {
            Some(Ok(img)) => {
                self.paste_picture_image(&img);
                true
            }
            Some(Err(e)) => {
                self.message = e;
                true
            }
            None => false,
        }
    }

    pub(crate) fn paste_picture_image(&mut self, img: &emb_art::RgbaImage) {
        match emb_art::encode_png(img) {
            Ok(png) => self.import_bitmap_bytes(png, tr("Pasted picture")),
            Err(e) => self.message = e,
        }
    }

    /// Asks for a picture file and adds it to the backdrop pictures.
    pub fn import_bitmap_dialog(&mut self) {
        self.bitmap_dialog(false);
    }

    /// Asks for a picture file for the place of the current picture.
    pub fn replace_bitmap_dialog(&mut self) {
        self.bitmap_dialog(true);
    }

    fn bitmap_dialog(&mut self, replace: bool) {
        crate::dialog::open_then(self.picture_dialog(), self, move |st, p| st.load_bitmap(&p, replace));
    }

    /// The dialog for a picture file.
    pub(crate) fn picture_dialog(&self) -> crate::dialog::FileDialog {
        crate::dialog::FileDialog::new()
            .set_title(tr("Load backdrop picture"))
            .add_filter(tr("Pictures (PNG, JPEG, BMP, TIFF, GIF)"), &FILE_TYPES)
            .set_directory(self.dialog_dir())
    }

    /// Takes the picture file `p` as the backdrop.
    pub(crate) fn load_bitmap(&mut self, p: &std::path::Path, replace: bool) {
        match emb_geom::fs::read(p) {
            Ok(bytes) => self.take_bitmap(bytes, &p.display().to_string(), replace),
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot read file".into(),
                    lines: vec![p.display().to_string(), e.to_string()],
                })
            }
        }
    }

    /// Changes the backdrop as one undo step. `merge` joins the steps of one slider drag.
    pub(crate) fn edit_backdrop(&mut self, label: &str, merge: Option<&str>, f: impl FnOnce(&mut Backdrop)) {
        let change = |d: &mut emb_model::Design| {
            if let Some(b) = d.backdrop.as_mut() {
                f(b);
            }
        };
        match merge {
            Some(k) => self
                .doc
                .edit_merged(label, MergeKey::new(format!("backdrop-{k}")), change),
            None => self.doc.edit(label, change),
        };
    }

    /// The texture for the picture `data`; made on first use.
    fn backdrop_texture(&mut self, ctx: &egui::Context, data: Arc<Vec<u8>>) -> Option<TextureHandle> {
        if let Some(t) = self.backdrop_tex.iter().find(|t| Arc::ptr_eq(&t.data, &data)) {
            return Some(t.texture.clone());
        }
        // A picture that cannot show: one message, not one in each frame.
        if self.backdrop_bad.iter().any(|d| Arc::ptr_eq(d, &data)) {
            return None;
        }
        // A photo has up to 64 MB on the graphics card. The first pictures are
        // sharp; with many of them, the others have fewer pixels.
        let side = match self.backdrop_tex.len() {
            0..4 => MAX_TEXTURE_SIDE,
            4..12 => MAX_TEXTURE_SIDE / 2,
            _ => MAX_TEXTURE_SIDE / 4,
        };
        let side = crate::resources::max_texture_side(ctx).min(side as usize);
        let texture = match decode(&data, side) {
            Ok(img) => ctx.load_texture("backdrop", img, TextureOptions::LINEAR),
            Err(e) => {
                self.message = crate::i18n::fill("Cannot show the backdrop: {}", &[&e]);
                self.backdrop_bad.push(data);
                return None;
            }
        };
        self.backdrop_tex.push(BackdropTexture {
            data,
            texture: texture.clone(),
        });
        Some(texture)
    }
}

/// The picture of the system clipboard. `None`: there is none.
#[cfg(not(target_arch = "wasm32"))]
fn clipboard_picture() -> Option<Result<emb_art::RgbaImage, String>> {
    // A test does not read the clipboard of the person at the computer.
    if cfg!(test) {
        return None;
    }
    let img = arboard::Clipboard::new().ok()?.get_image().ok()?;
    let (w, h) = (u32::try_from(img.width).ok()?, u32::try_from(img.height).ok()?);
    if w == 0 || h == 0 {
        return None;
    }
    let img = emb_art::RgbaImage::from_raw(w, h, img.bytes.into_owned());
    Some(img.ok_or_else(|| tr("The picture could not be made.").into()))
}

#[cfg(target_arch = "wasm32")]
fn clipboard_picture() -> Option<Result<emb_art::RgbaImage, String>> {
    None
}

/// Finds a press of Ctrl+V that brought no text: the window system layer
/// (egui) tells a paste only when the clipboard has text. The press of such
/// a V does not come at all, and only its release does.
#[derive(Debug, Default)]
pub struct PasteKey {
    /// The V that is down came as a key or as a paste with text.
    known: bool,
    /// Ctrl was down since the last V. (It can come up before the V.)
    command: bool,
    /// A key of the user asked for the text of the clipboard: the frames
    /// that it can take.
    asked: u8,
}

impl PasteKey {
    /// A key of the user for Paste asked the system for its text. With no
    /// answer, [`PasteKey::no_text`] says so.
    pub fn ask(&mut self) {
        self.asked = 2;
    }

    pub fn is_asked(&self) -> bool {
        self.asked > 0
    }

    /// Looks at the events of a frame: `true` if Ctrl+V found no text.
    /// `command`: Ctrl is down in this frame.
    pub fn no_text(&mut self, events: &[egui::Event], command: bool) -> bool {
        let mut found = false;
        self.command |= command;
        for e in events {
            match e {
                egui::Event::Paste(_) => self.known = true,
                egui::Event::Key {
                    key: egui::Key::V,
                    pressed: true,
                    ..
                } => self.known = true,
                egui::Event::Key {
                    key: egui::Key::V,
                    pressed: false,
                    modifiers,
                    ..
                } => {
                    let known = std::mem::take(&mut self.known);
                    let command = std::mem::replace(&mut self.command, command);
                    found |= !known && (command || modifiers.command);
                }
                // A V that went down in another program.
                egui::Event::WindowFocused(_) => *self = Self::default(),
                _ => {}
            }
        }
        if self.asked > 0 {
            let text = events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
            self.asked = if text { 0 } else { self.asked - 1 };
            found |= !text && self.asked == 0;
        }
        found
    }
}

/// Draws the backdrop pictures under the design, with the design rotation.
pub fn draw(painter: &egui::Painter, ctx: &egui::Context, map: &ViewMap, st: &mut AppState) {
    let all: Vec<Backdrop> = st.doc.design().backdrops().into_iter().cloned().collect();
    // The textures of pictures that are gone go too.
    st.backdrop_tex
        .retain(|t| all.iter().any(|b| Arc::ptr_eq(&b.data, &t.data)));
    st.backdrop_bad.retain(|d| all.iter().any(|b| Arc::ptr_eq(&b.data, d)));
    // To read a photo takes time: one new picture in each frame.
    let mut new = 0;
    for b in all.iter().filter(|b| b.visible) {
        let known = |st: &AppState| {
            let mut read = (st.backdrop_tex.iter().map(|t| &t.data)).chain(&st.backdrop_bad);
            read.any(|d| Arc::ptr_eq(d, &b.data))
        };
        if !known(st) {
            new += 1;
            if new > 1 {
                ctx.request_repaint();
                continue;
            }
        }
        draw_one(painter, ctx, map, st, b);
    }
}

fn draw_one(painter: &egui::Painter, ctx: &egui::Context, map: &ViewMap, st: &mut AppState, b: &Backdrop) {
    let Some(tex) = st.backdrop_texture(ctx, b.data.clone()) else {
        return;
    };
    let bb = b.bbox();
    let corners = [
        Point::new(bb.min.x, bb.min.y),
        Point::new(bb.max.x, bb.min.y),
        Point::new(bb.max.x, bb.max.y),
        Point::new(bb.min.x, bb.max.y),
    ];
    let uvs = [
        Pos2::new(0.0, 0.0),
        Pos2::new(1.0, 0.0),
        Pos2::new(1.0, 1.0),
        Pos2::new(0.0, 1.0),
    ];
    let tint = Color32::WHITE.gamma_multiply(b.opacity.clamp(0.0, 1.0) as f32);
    let mut mesh = Mesh::with_texture(tex.id());
    for (c, uv) in corners.iter().zip(uvs) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: map.to_screen(*c),
            uv,
            color: tint,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    if !b.locked {
        let r = Rect::from_points(&corners.map(|c| map.to_screen(c)));
        painter.rect_stroke(
            r,
            0.0,
            egui::Stroke::new(1.0, Color32::from_rgb(80, 160, 255)),
            egui::StrokeKind::Outside,
        );
    }
}

/// The unlocked, visible backdrop picture at the point (design coordinates):
/// its place in `Design::backdrops`. The top one, if there is more than one.
pub fn grabs(st: &AppState, p: Point) -> Option<usize> {
    let all = st.doc.design().backdrops();
    all.iter().rposition(|b| b.visible && !b.locked && b.bbox().contains(p))
}

/// The list of the pictures, the top one first: a click makes one the
/// current picture, which the panel and the picture tools change.
fn list(ui: &mut egui::Ui, st: &mut AppState) {
    use egui_phosphor::regular as ph;
    let d = st.doc.design();
    let names: Vec<(String, bool)> = d.backdrops().iter().map(|b| (b.name.clone(), b.visible)).collect();
    let Some(now) = d.current_backdrop() else { return };
    if names.len() > 1 {
        for (i, (name, visible)) in names.iter().enumerate().rev() {
            let text = format!("{}  {name}", if *visible { ph::EYE } else { ph::EYE_SLASH });
            let r = ui.add(egui::Button::selectable(i == now, text).truncate());
            if r.clicked() {
                st.doc
                    .edit_merged(tr("Choose backdrop"), MergeKey::new("backdrop-choose"), |d| {
                        d.set_current_backdrop(i);
                    });
            }
        }
    }
    ui.horizontal(|ui| {
        if ui
            .button(tr("Add Picture…"))
            .on_hover_text(tr(
                "One more picture under the design. Ctrl+V pastes a picture that you copied.",
            ))
            .clicked()
        {
            st.import_bitmap_dialog();
        }
        if names.len() < 2 {
            return;
        }
        for (up, icon, tip) in [
            (true, ph::ARROW_UP, tr("Move this picture up, over the next one")),
            (false, ph::ARROW_DOWN, tr("Move this picture down, under the next one")),
        ] {
            let can = if up { now + 1 < names.len() } else { now > 0 };
            if ui
                .add_enabled(can, egui::Button::new(icon))
                .on_hover_text(tip)
                .clicked()
            {
                st.doc.edit(tr("Order of the backdrops"), |d| d.move_backdrop(up));
            }
        }
    });
}

/// The Backdrop panel: shown in the Properties tab when the design has a backdrop.
pub fn panel(ui: &mut egui::Ui, st: &mut AppState) {
    let Some(b) = st.doc.design().backdrop.clone() else {
        return;
    };
    egui::CollapsingHeader::new(crate::i18n::fill("Backdrop: {}", &[&b.name]))
        // One header for each picture, in each language.
        .id_salt("backdrop")
        .default_open(true)
        .show(ui, |ui| {
            list(ui, st);
            ui.horizontal(|ui| {
                let mut visible = b.visible;
                if ui.checkbox(&mut visible, tr("Show")).changed() {
                    st.edit_backdrop("Show backdrop", None, |b| b.visible = visible);
                    // The picture tools work on a shown picture only.
                    if !visible && st.tool.uses_backdrop() {
                        st.set_tool(crate::draw::Tool::Select);
                    }
                }
                let mut locked = b.locked;
                if ui
                    .checkbox(&mut locked, tr("Lock"))
                    .on_hover_text(tr("Unlock to drag the picture on the canvas with the Select tool."))
                    .changed()
                {
                    st.edit_backdrop(if locked { "Lock backdrop" } else { "Unlock backdrop" }, None, |b| {
                        b.locked = locked
                    });
                }
            });
            let mut opacity = b.opacity * 100.0;
            let r = ui.add(
                crate::workspace::slider(&mut opacity, 10.0..=100.0)
                    .clamping(egui::SliderClamping::Edits)
                    .text(tr("Strength"))
                    .suffix(" %"),
            );
            if r.changed() {
                st.edit_backdrop("Dim backdrop", Some("opacity"), |b| b.opacity = opacity / 100.0);
            }
            if r.drag_stopped() || (r.changed() && !crate::number_field::dragging(&r)) {
                st.doc.end_merge();
            }
            let mut width = b.width_mm;
            let r = ui.horizontal(|ui| {
                ui.label(tr("Width"));
                ui.add(
                    crate::workspace::drag(&mut width)
                        .range(MIN_WIDTH_MM..=2000.0)
                        .clamp_existing_to_range(false)
                        .speed(0.5)
                        .length(),
                )
            });
            ui.weak(crate::i18n::fill(
                "Height {} ({} × {} px)",
                &[
                    &crate::workspace::units().fmt_dec(b.height_mm(), 1),
                    &b.pixels.0,
                    &b.pixels.1,
                ],
            ));
            crate::picture::panel(ui, st);
            if r.inner.changed() {
                st.edit_backdrop("Resize backdrop", Some("width"), |b| b.set_width(width));
            }
            if r.inner.drag_stopped() || r.inner.lost_focus() {
                st.doc.end_merge();
            }
            let c = b.center() - st.ruler_origin();
            let (mut x, mut y) = (c.x, c.y);
            let r = ui.horizontal(|ui| {
                ui.label(tr("Center X"));
                let a = ui.add(crate::workspace::drag(&mut x).speed(0.5).length());
                ui.label(tr("Y"));
                let b = ui.add(crate::workspace::drag(&mut y).speed(0.5).length());
                a | b
            });
            if r.inner.changed() {
                let hc = st.ruler_origin();
                st.edit_backdrop("Move backdrop", Some("center"), |b| b.set_center(hc + Point::new(x, y)));
            }
            if r.inner.drag_stopped() || r.inner.lost_focus() {
                st.doc.end_merge();
            }
            ui.horizontal(|ui| {
                if ui.button(tr("Replace…")).clicked() {
                    st.replace_bitmap_dialog();
                }
                if ui
                    .button(tr("Edit in Another Program"))
                    .on_hover_text(tr("Save the picture in the other program: the backdrop changes here."))
                    .clicked()
                {
                    st.edit_backdrop_outside();
                }
                if ui.button(tr("Remove")).clicked() {
                    st.doc.edit(tr("Remove backdrop"), |d| {
                        d.remove_backdrop();
                    });
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    #[test]
    fn tiff_and_gif_pictures_decode() {
        let img = image::RgbaImage::from_fn(12, 8, |x, y| image::Rgba([(x * 20) as u8, (y * 30) as u8, 90, 255]));
        for format in [image::ImageFormat::Tiff, image::ImageFormat::Gif] {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(img.clone())
                .write_to(&mut bytes, format)
                .unwrap();
            let bytes = bytes.into_inner();
            let pic = decode(&bytes, 4096).unwrap();
            assert_eq!(pic.size, [12, 8], "{format:?}");
            assert_eq!(pixel_size(&bytes).unwrap(), (12, 8));
        }
    }

    /// A 40 × 20 px JPEG that a phone took turned: its EXIF orientation is
    /// 6 (turn 90° clockwise to see it upright).
    fn turned_jpeg() -> Vec<u8> {
        use image::ImageEncoder;
        let exif = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ];
        let img = image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 40]));
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut out);
        enc.set_exif_metadata(exif.to_vec()).unwrap();
        enc.write_image(img.as_raw(), 40, 20, image::ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    #[test]
    fn a_turned_photo_is_upright_also_in_an_old_project() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.import_bitmap_bytes(turned_jpeg(), "phone.jpg");
        let b = st.doc.design().backdrop.clone().unwrap();
        assert_eq!(b.pixels, (20, 40));
        assert_eq!(decode(&b.data, 4096).unwrap().size, [20, 40]);
        assert!(b.height_mm() > b.width_mm);
        // An old project kept the size of the pixels in the file.
        let mut d = emb_model::Design::new("");
        d.backdrop = Some(Backdrop::new(
            "phone.jpg",
            turned_jpeg(),
            (40, 20),
            Point::new(5.0, 5.0),
            60.0,
        ));
        st.start_design(d);
        let b = st.doc.design().backdrop.clone().unwrap();
        assert_eq!(b.pixels, (20, 40));
        assert!((b.width_mm - 60.0).abs() < 1e-9 && b.center().distance(Point::new(5.0, 5.0)) < 1e-9);
        assert!(!st.doc.can_undo(), "the fix is not an undo step");
    }

    /// A 4 × 2 pixel PNG.
    fn png() -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 30, 40, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn import_fits_the_hoop_and_undoes() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.import_bitmap_bytes(png(), "C:/pictures/logo.png");
        let b = st.doc.design().backdrop.clone().unwrap();
        assert_eq!(b.name, "logo.png");
        assert_eq!(b.pixels, (4, 2));
        assert!(b.locked && b.visible);
        let field = st.backdrop_target();
        assert!(field.contains_box(&b.bbox()));
        assert!((b.center().distance(field.center())) < 1e-9);
        assert!(decode(&b.data, 4096).unwrap().size == [4, 2]);
        st.undo();
        assert!(st.doc.design().backdrop.is_none());
    }

    #[test]
    fn bad_data_is_a_notice() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.import_bitmap_bytes(b"not a picture".to_vec(), "x.png");
        assert!(st.notice.is_some());
        assert!(st.doc.design().backdrop.is_none());
    }

    #[test]
    fn unlocked_backdrop_drags_and_locked_does_not() {
        use eframe::egui::{Modifiers, PointerButton};

        let mut h = crate::test_util::Harness::empty();
        h.st.import_bitmap_bytes(png(), "logo.png");
        h.frame(vec![]);
        let start = h.st.doc.design().backdrop.clone().unwrap();
        let from = h.screen(start.center());
        let to = from + egui::Vec2::new(40.0, 0.0);
        // Locked: the drag is a box select.
        h.drag(PointerButton::Primary, from, to, Modifiers::NONE);
        assert_eq!(h.st.doc.design().backdrop.as_ref().unwrap().origin, start.origin);

        h.st.edit_backdrop("Unlock backdrop", None, |b| b.locked = false);
        h.drag(PointerButton::Primary, from, to, Modifiers::NONE);
        let moved = h.st.doc.design().backdrop.clone().unwrap();
        let dx_mm = 40.0 / h.st.view.scale();
        assert!(
            (moved.origin.x - start.origin.x - dx_mm).abs() < 1e-3,
            "{:?}",
            moved.origin
        );
        // One drag is one undo step.
        h.st.undo();
        assert_eq!(h.st.doc.design().backdrop.as_ref().unwrap().origin, start.origin);
    }

    #[test]
    fn panel_and_canvas_draw_the_backdrop() {
        let mut h = crate::test_util::Harness::empty();
        h.st.import_bitmap_bytes(png(), "logo.png");
        h.frame(vec![]);
        assert_eq!(h.st.backdrop_tex.len(), 1, "the canvas made the texture");
        let ctx = h.ctx.clone();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, &mut h.st));
        });
        out.textures_delta.clear();
        // The panel can hide the backdrop; the canvas then draws no texture.
        h.st.edit_backdrop("Show backdrop", None, |b| b.visible = false);
        h.frame(vec![]);
        assert!(!h.st.doc.design().backdrop.as_ref().unwrap().visible);
    }

    #[test]
    fn a_drag_takes_the_unlocked_picture_on_top() {
        use eframe::egui::{Modifiers, PointerButton};

        let mut h = crate::test_util::Harness::empty();
        for name in ["a.png", "b.png", "c.png"] {
            h.st.import_bitmap_bytes(png(), name);
        }
        h.st.edit_backdrop("Lock backdrop", None, |b| b.locked = true);
        // (One new picture in each frame.)
        for k in 1..=3 {
            h.frame(vec![]);
            assert_eq!(h.st.backdrop_tex.len(), k);
        }
        let names = |h: &crate::test_util::Harness| -> Vec<String> {
            h.st.doc.design().backdrops().iter().map(|b| b.name.clone()).collect()
        };
        assert_eq!(names(&h), ["a.png", "b.png", "c.png"]);
        let steps = h.st.doc.undo_len();
        let center = h.st.doc.design().backdrop.as_ref().unwrap().center();
        let from = h.screen(center);
        // The first is locked (it came alone), the third is locked now.
        h.drag(
            PointerButton::Primary,
            from,
            from + egui::Vec2::new(40.0, 0.0),
            Modifiers::NONE,
        );
        let d = h.st.doc.design();
        assert_eq!(d.backdrop.as_ref().unwrap().name, "b.png", "it is the current one");
        assert!(d.backdrop.as_ref().unwrap().center().x > center.x + 1.0);
        assert_eq!(names(&h), ["a.png", "b.png", "c.png"], "the order stays");
        assert_eq!(h.st.doc.undo_len(), steps + 1, "one undo step");
        // Remove takes the current one, and its texture goes.
        h.st.doc.edit("Remove backdrop", |d| {
            d.remove_backdrop();
        });
        h.frame(vec![]);
        assert_eq!((names(&h).len(), h.st.backdrop_tex.len()), (2, 2));
        // Replace keeps the others.
        h.st.take_bitmap(png(), "d.png", true);
        assert_eq!(names(&h), ["d.png", "c.png"]);
    }

    /// A photo with the place where the user took it.
    fn photo_with_place() -> (Vec<u8>, &'static [u8]) {
        let place: &[u8] = b"52.5200 N 13.4050 E";
        let img = image::RgbImage::from_fn(40, 20, |x, y| image::Rgb([x as u8 * 6, y as u8 * 9, 40]));
        let mut file = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut file)
            .encode_image(&img)
            .unwrap();
        let mut part = vec![0xff, 0xfe, 0, place.len() as u8 + 2];
        part.extend(place);
        file.splice(2..2, part);
        (file, place)
    }

    /// The design file goes to customers: no picture that the user adds has
    /// data about them in it (ADR 0307).
    #[test]
    fn the_design_has_no_place_and_time_of_a_photo() {
        let (file, place) = photo_with_place();
        let has = |data: &[u8]| data.windows(place.len()).any(|w| w == place);
        assert!(has(&file));
        let mut h = crate::test_util::Harness::empty();
        h.st.import_bitmap_bytes(file.clone(), "C:/Users/somebody/a.jpg");
        h.st.add_fabric_bytes(&file, "C:/Users/somebody/b.jpg").unwrap();
        h.st.set_product_picture(file, "c.jpg", 400.0).unwrap();
        let d = h.st.doc.design();
        let product = d.product.as_ref().unwrap().picture.as_ref().unwrap();
        assert!(!has(&d.backdrop.as_ref().unwrap().data));
        assert!(!has(&d.fabric_pictures[0].data) && !has(&product.data));
        assert!(!emb_model::project::to_string(d).contains("somebody"));
        assert_eq!(d.backdrop.as_ref().unwrap().pixels, (40, 20));
    }

    /// The notice of a picture that the design refuses is about pictures.
    #[test]
    fn a_picture_too_many_says_so() {
        let mut h = crate::test_util::Harness::empty();
        let max = emb_model::fabric_picture::MAX_BACKDROPS;
        for _ in 0..max {
            h.st.import_bitmap_bytes(png(), "a.png");
        }
        assert_eq!(h.st.doc.design().backdrops().len(), max);
        let (steps, message) = (h.st.doc.undo_len(), h.st.message.clone());
        h.st.message = "before".into();
        h.st.import_bitmap_bytes(png(), "b.png");
        assert_eq!((h.st.doc.undo_len(), h.st.message.as_str()), (steps, "before"));
        assert_ne!(message, "before");
        h.st.show_refused_change();
        let lines = h.st.notice.take().unwrap().lines.join(" ");
        assert!(lines.contains("too many backdrop") && lines.contains("64"), "{lines}");
        assert!(!lines.contains("km"), "{lines}");
        // An object that is too far has the text of before.
        h.st.doc.edit("Far", |d| d.hoop.center = Point::new(f64::NAN, 0.0));
        h.st.show_refused_change();
        assert!(h.st.notice.take().unwrap().lines.join(" ").contains("km"));
    }

    #[test]
    fn a_paste_with_no_text_is_found_one_time() {
        use egui::{Event, Key, Modifiers};
        let key = |k: Key, pressed: bool, modifiers: Modifiers| Event::Key {
            key: k,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let command = Modifiers::COMMAND;
        let mut p = PasteKey::default();
        // The press of Ctrl+V does not come; its release does.
        assert!(p.no_text(&[key(Key::V, false, command)], true));
        // Text in the clipboard: a paste, and then the release.
        assert!(!p.no_text(&[Event::Paste("x".into())], true));
        assert!(!p.no_text(&[key(Key::V, false, command)], true));
        assert!(p.no_text(&[key(Key::V, false, command)], true), "the next one again");
        // Ctrl comes up before the V.
        assert!(!p.no_text(&[], true));
        assert!(!p.no_text(&[], false));
        assert!(p.no_text(&[key(Key::V, false, Modifiers::NONE)], false));
        assert!(!p.no_text(&[key(Key::V, false, Modifiers::NONE)], false));
        // The same after another program was in front: that V is not ours.
        assert!(!p.no_text(&[], true));
        assert!(!p.no_text(&[Event::WindowFocused(false)], false));
        assert!(!p.no_text(&[key(Key::V, false, Modifiers::NONE)], false));
        // A plain V, and Ctrl held down after it.
        assert!(!p.no_text(&[key(Key::V, true, Modifiers::NONE)], false));
        assert!(!p.no_text(&[key(Key::V, false, command)], true));
        // With no Ctrl it is no paste.
        let mut p = PasteKey::default();
        assert!(!p.no_text(&[key(Key::V, false, Modifiers::NONE)], false));
        assert!(!p.no_text(&[key(Key::C, false, command)], true));
    }

    #[test]
    fn a_pasted_picture_is_a_backdrop() {
        let mut h = crate::test_util::Harness::empty();
        let img = image::RgbaImage::from_pixel(30, 10, image::Rgba([9, 8, 7, 255]));
        h.st.paste_picture_image(&img);
        let b = h.st.doc.design().backdrop.clone().unwrap();
        assert_eq!((b.pixels, b.name.as_str()), ((30, 10), tr("Pasted picture")));
        assert_eq!(emb_art::decode(&b.data).unwrap(), img);
        h.st.undo();
        assert!(h.st.doc.design().backdrop.is_none());
    }

    #[test]
    fn backdrop_is_saved_in_the_project() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.import_bitmap_bytes(png(), "logo.png");
        let s = emb_model::project::to_string(st.doc.design());
        let back = emb_model::project::from_str(&s).unwrap();
        assert_eq!(back.backdrop, st.doc.design().backdrop);
    }
}
