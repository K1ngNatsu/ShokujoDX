//! Pictures of the windows of the program (P17 Milestone 2). Test code
//! only: nothing of this file is in the program that users get.
//!
//! `write_window_pictures` draws the whole program with no screen, in each
//! language: each ribbon tab, each panel, and each window that a command
//! opens. It writes the pictures, a page that shows them next to each
//! other (`index.html`) and a list of what it found (`report.txt`) to
//! `target/window-pictures` (or the folder in `EMB_PICTURES_OUT`). It
//! fails when a window gives an error. It does not compare pictures: a
//! person looks at them before a release.
//!
//! ```text
//! cargo test --release -p emb-app -- --ignored write_window_pictures --nocapture
//! ```
//!
//! The pictures come from a small software renderer for the triangles
//! that egui makes ([`Painter`]), so the test needs no graphics card and
//! no new dependency.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use emb_model::{HoopCatalog, MachineCatalog};

use crate::app::{AppState, EmbApp, Tab};
use crate::ribbon::{Cmd, RibbonTab, SelInfo};

/// A common laptop screen, in points: the windows must fit it.
const SMALL: Vec2 = Vec2::new(1366.0, 768.0);
/// A full HD screen.
const LARGE: Vec2 = Vec2::new(1920.0, 1080.0);

/// A texture of egui (the font atlas, or a picture of the program).
struct Texture {
    size: [usize; 2],
    /// Colors with the alpha multiplied in.
    pixels: Vec<Color32>,
    linear: bool,
    /// The picture repeats (a fabric); else its edge goes on.
    repeat: bool,
}

impl Texture {
    fn texel(&self, x: isize, y: isize) -> [f32; 4] {
        let place = |v: isize, n: usize| match self.repeat {
            true => v.rem_euclid(n as isize) as usize,
            false => v.clamp(0, n as isize - 1) as usize,
        };
        let (x, y) = (place(x, self.size[0]), place(y, self.size[1]));
        self.pixels[y * self.size[0] + x].to_array().map(f32::from)
    }

    /// The color at a place of the texture (0 to 1 in each direction).
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (w, h) = (self.size[0] as f32, self.size[1] as f32);
        if !self.linear {
            return self.texel((u * w).floor() as isize, (v * h).floor() as isize);
        }
        let (x, y) = (u * w - 0.5, v * h - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let (a, b) = (self.texel(x0, y0), self.texel(x0 + 1, y0));
        let (c, d) = (self.texel(x0, y0 + 1), self.texel(x0 + 1, y0 + 1));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }
}

/// A picture: rows of pixels from the top, red, green, blue, alpha.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

impl Picture {
    pub(crate) fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.pixels[y * self.width + x]
    }

    /// The part of the picture in `rect` (in pixels), cut at its edges.
    pub(crate) fn crop(&self, rect: Rect) -> Picture {
        let x0 = (rect.min.x.floor().max(0.0) as usize).min(self.width);
        let y0 = (rect.min.y.floor().max(0.0) as usize).min(self.height);
        let x1 = (rect.max.x.ceil().max(0.0) as usize).clamp(x0, self.width);
        let y1 = (rect.max.y.ceil().max(0.0) as usize).clamp(y0, self.height);
        let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            pixels.extend_from_slice(&self.pixels[y * self.width + x0..y * self.width + x1]);
        }
        Picture {
            width: x1 - x0,
            height: y1 - y0,
            pixels,
        }
    }

    /// The picture as the renderer of the designs has it.
    pub(crate) fn flat(self) -> emb_render::raster::Picture {
        emb_render::raster::Picture {
            width: self.width as u32,
            height: self.height as u32,
            rgba: self.pixels.into_flattened(),
        }
    }

    pub(crate) fn save(&self, path: &Path) -> Result<(), String> {
        if self.pixels.len() != self.width * self.height {
            return Err("the picture has a wrong size".into());
        }
        let bytes: Vec<u8> = self.pixels.iter().flatten().copied().collect();
        write_png(path, self.width as u32, self.height as u32, &bytes)
    }
}

/// Writes RGBA pixels as a PNG file, as small as the encoder makes it with
/// no change of a pixel: with no alpha channel when no pixel is
/// see-through, and with the best compression. The pictures of the help
/// are in the program (ADR 0162): so they were 16.1 MB, and are 9.2 MB (the
/// audit of 2026-11-26).
pub(crate) fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::create(path).map_err(|e| fail(&e))?;
    let encoder = PngEncoder::new_with_quality(
        std::io::BufWriter::new(file),
        CompressionType::Best,
        FilterType::Adaptive,
    );
    let pixels = rgba.as_chunks::<4>().0;
    let written = if pixels.iter().all(|p| p[3] == 255) {
        let rgb: Vec<u8> = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        encoder.write_image(&rgb, width, height, ExtendedColorType::Rgb8)
    } else {
        encoder.write_image(rgba, width, height, ExtendedColorType::Rgba8)
    };
    written.map_err(|e| fail(&e))
}

/// One corner of a triangle: its place in pixels, its place in the
/// texture and its color (0 to 1, with the alpha multiplied in).
#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    color: [f32; 4],
}

/// Twice the area of the triangle a, b, (x, y); its sign says on which
/// side of the line a to b the point is.
fn edge(a: &Corner, b: &Corner, x: f32, y: f32) -> f32 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

/// True if a pixel center on the line a to b is a pixel of this triangle.
/// Of two triangles with the same edge, exactly one takes it, so no pixel
/// of a shape with alpha is painted two times.
fn owns(a: &Corner, b: &Corner) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    dy > 0.0 || (dy == 0.0 && dx < 0.0)
}

/// Draws the triangles that egui makes, as its renderers do: the color of
/// a corner times the color of the texture, blended over the picture.
#[derive(Default)]
pub struct Painter {
    textures: HashMap<egui::TextureId, Texture>,
}

impl Painter {
    /// Takes the new and changed textures of a frame. Call it before
    /// [`Self::paint`] of that frame.
    pub fn set(&mut self, delta: &mut egui::TexturesDelta) {
        let changes: Vec<(egui::TextureId, egui::epaint::ImageDelta)> = delta
            .set
            .drain()
            .flat_map(|(id, list)| list.into_iter().map(move |d| (id, d)))
            .collect();
        for (id, d) in &changes {
            let egui::ImageData::Color(image) = &d.image;
            let [w, h] = image.size;
            match d.pos {
                None => {
                    self.textures.insert(
                        *id,
                        Texture {
                            size: image.size,
                            pixels: image.pixels.clone(),
                            linear: d.options.magnification == egui::TextureFilter::Linear,
                            repeat: d.options.wrap_mode == egui::TextureWrapMode::Repeat,
                        },
                    );
                }
                Some([x, y]) => {
                    let Some(t) = self.textures.get_mut(id) else { continue };
                    for row in 0..h {
                        let to = (y + row) * t.size[0] + x;
                        if x + w <= t.size[0] && to + w <= t.pixels.len() {
                            t.pixels[to..to + w].copy_from_slice(&image.pixels[row * w..(row + 1) * w]);
                        }
                    }
                }
            }
        }
    }

    /// Drops the textures that a frame does not use any more. Call it after
    /// [`Self::paint`] of that frame.
    pub fn free(&mut self, delta: &mut egui::TexturesDelta) {
        for id in delta.free.drain() {
            self.textures.remove(&id);
        }
    }

    /// The picture of the triangles of one frame.
    pub fn paint(&self, primitives: &[egui::ClippedPrimitive], ppp: f32, size: [usize; 2], clear: Color32) -> Picture {
        let mut picture = Picture {
            width: size[0],
            height: size[1],
            pixels: vec![clear.to_array(); size[0] * size[1]],
        };
        for p in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = &p.primitive else {
                continue;
            };
            let Some(texture) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = [
                ((p.clip_rect.min.x * ppp).round().max(0.0) as usize).min(size[0]),
                ((p.clip_rect.min.y * ppp).round().max(0.0) as usize).min(size[1]),
                ((p.clip_rect.max.x * ppp).round().max(0.0) as usize).min(size[0]),
                ((p.clip_rect.max.y * ppp).round().max(0.0) as usize).min(size[1]),
            ];
            let corner = |i: u32| {
                let v = &mesh.vertices[i as usize];
                Corner {
                    x: v.pos.x * ppp,
                    y: v.pos.y * ppp,
                    u: v.uv.x,
                    v: v.uv.y,
                    color: v.color.to_array().map(|c| f32::from(c) / 255.0),
                }
            };
            for t in mesh.indices.as_chunks::<3>().0 {
                if t.iter().all(|i| (*i as usize) < mesh.vertices.len()) {
                    triangle(&mut picture, clip, [corner(t[0]), corner(t[1]), corner(t[2])], texture);
                }
            }
        }
        picture
    }
}

/// Paints one triangle inside `clip` (left, top, right, bottom in pixels).
fn triangle(picture: &mut Picture, clip: [usize; 4], mut t: [Corner; 3], texture: &Texture) {
    let mut area = edge(&t[0], &t[1], t[2].x, t[2].y);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    if area < 0.0 {
        t.swap(1, 2);
        area = -area;
    }
    let min = |f: fn(&Corner) -> f32| f(&t[0]).min(f(&t[1])).min(f(&t[2]));
    let max = |f: fn(&Corner) -> f32| f(&t[0]).max(f(&t[1])).max(f(&t[2]));
    let x0 = (min(|c| c.x).floor().max(0.0) as usize).max(clip[0]);
    let y0 = (min(|c| c.y).floor().max(0.0) as usize).max(clip[1]);
    let x1 = (max(|c| c.x).ceil().max(0.0) as usize).min(clip[2]);
    let y1 = (max(|c| c.y).ceil().max(0.0) as usize).min(clip[3]);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let tint = |texel: [f32; 4], color: [f32; 4]| -> [f32; 4] { std::array::from_fn(|i| texel[i] * color[i]) };
    // Most triangles have one color and one place in the texture (a plain
    // area): their color is the same for each pixel.
    let plain = t[1..]
        .iter()
        .all(|c| c.u == t[0].u && c.v == t[0].v && c.color == t[0].color);
    let plain = plain.then(|| tint(texture.sample(t[0].u, t[0].v), t[0].color));
    let inside = |w: f32, a: &Corner, b: &Corner| w > 0.0 || (w == 0.0 && owns(a, b));
    for py in y0..y1 {
        let y = py as f32 + 0.5;
        for px in x0..x1 {
            let x = px as f32 + 0.5;
            let w0 = edge(&t[1], &t[2], x, y);
            let w1 = edge(&t[2], &t[0], x, y);
            let w2 = edge(&t[0], &t[1], x, y);
            if !(inside(w0, &t[1], &t[2]) && inside(w1, &t[2], &t[0]) && inside(w2, &t[0], &t[1])) {
                continue;
            }
            let src = plain.unwrap_or_else(|| {
                let (a, b, c) = (w0 / area, w1 / area, w2 / area);
                let mix = |f: fn(&Corner) -> f32| a * f(&t[0]) + b * f(&t[1]) + c * f(&t[2]);
                let color = std::array::from_fn(|i| a * t[0].color[i] + b * t[1].color[i] + c * t[2].color[i]);
                tint(texture.sample(mix(|k| k.u), mix(|k| k.v)), color)
            });
            let dst = &mut picture.pixels[py * picture.width + px];
            let keep = 1.0 - src[3] / 255.0;
            for i in 0..4 {
                dst[i] = (src[i] + f32::from(dst[i]) * keep).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// A text of a frame: where it is, and the area that it can show in.
#[derive(Debug, Clone)]
struct Text {
    text: String,
    rect: Rect,
    clip: Rect,
    /// The program made the text shorter ("…") because it did not fit.
    elided: bool,
}

impl Text {
    /// True if the text shows only in part, because its right end is
    /// outside its area (and not because the user scrolled up or down).
    fn cut(&self) -> bool {
        !self.elided
            && !self.text.trim().is_empty()
            && self.rect.right() > self.clip.right() + 1.5
            && self.rect.left() < self.clip.right() - 6.0
            && self.rect.top() >= self.clip.top() - 1.0
            && self.rect.bottom() <= self.clip.bottom() + 1.0
    }
}

/// The texts of the shapes of a frame.
fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<Text> {
    fn walk(shape: &egui::Shape, clip: Rect, out: &mut Vec<Text>) {
        match shape {
            egui::Shape::Vec(list) => list.iter().for_each(|s| walk(s, clip, out)),
            egui::Shape::Text(t) => out.push(Text {
                text: t.galley.job.text.clone(),
                rect: t.galley.rect.translate(t.pos.to_vec2()),
                clip,
                elided: t.galley.elided,
            }),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in shapes {
        walk(&s.shape, s.clip_rect, &mut out);
    }
    out
}

/// One frame as a picture, with what the checks need.
pub(crate) struct Shot {
    pub(crate) picture: Picture,
    texts: Vec<Text>,
    /// The windows and menus that show, in points.
    pub(crate) windows: Vec<Rect>,
}

/// An egui context with the fonts of the program and a painter. One
/// studio draws all scenes of a language.
pub(crate) struct Studio {
    pub(crate) ctx: egui::Context,
    painter: Painter,
}

impl Studio {
    pub(crate) fn new() -> Self {
        let ctx = egui::Context::default();
        crate::icons::install(&ctx);
        // No fade-in: a picture shows the window as it is at rest.
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        Studio {
            ctx,
            painter: Painter::default(),
        }
    }

    fn frame(&mut self, app: &mut EmbApp, size: Vec2) -> egui::FullOutput {
        self.frame_with(app, size, Vec::new())
    }

    fn frame_with(&mut self, app: &mut EmbApp, size: Vec2, events: Vec<egui::Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| app.draw(ui));
        self.painter.set(&mut out.textures_delta);
        out
    }

    /// One frame with the pointer and key `events`, as a user gives them
    /// (the tutorial steps, `tutorial_steps.rs`).
    pub(crate) fn input(&mut self, app: &mut EmbApp, size: Vec2, events: Vec<egui::Event>) -> egui::FullOutput {
        let mut out = self.frame_with(app, size, events);
        self.painter.free(&mut out.textures_delta);
        out
    }

    /// Draws frames until the windows have their sizes and the background
    /// work of the program is done (or a short time went by), and gives
    /// the picture of the last frame.
    pub(crate) fn shot(&mut self, app: &mut EmbApp, size: Vec2) -> Shot {
        let mut out = self.frame(app, size);
        for i in 0..40 {
            let wait = out
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map_or(std::time::Duration::MAX, |v| v.repaint_delay);
            if i >= 3 {
                if wait > std::time::Duration::from_millis(300) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            self.painter.free(&mut out.textures_delta);
            out = self.frame(app, size);
        }
        let texts = texts(&out.shapes);
        let ppp = out.pixels_per_point;
        let primitives = self.ctx.tessellate(std::mem::take(&mut out.shapes), ppp);
        let pixels = [(size.x * ppp).round() as usize, (size.y * ppp).round() as usize];
        let clear = self.ctx.global_style().visuals.panel_fill;
        let picture = self.painter.paint(&primitives, ppp, pixels, clear);
        self.painter.free(&mut out.textures_delta);
        let windows = self.ctx.memory(|m| {
            let visible = m.areas().visible_layer_ids();
            m.layer_ids()
                .filter(|l| visible.contains(l) && matches!(l.order, egui::Order::Middle | egui::Order::Foreground))
                .filter_map(|l| m.area_rect(l.id))
                .collect()
        });
        Shot {
            picture,
            texts,
            windows,
        }
    }
}

impl Studio {
    /// The picture of a piece of user interface that is not a window of
    /// the program (the picture lists that open as menus).
    fn paint(&mut self, size: Vec2, mut add: impl FnMut(&mut egui::Ui)) -> Picture {
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input(), &mut add);
        self.painter.set(&mut out.textures_delta);
        for _ in 0..3 {
            self.painter.free(&mut out.textures_delta);
            out = self.ctx.run_ui(input(), &mut add);
            self.painter.set(&mut out.textures_delta);
        }
        let ppp = out.pixels_per_point;
        let primitives = self.ctx.tessellate(std::mem::take(&mut out.shapes), ppp);
        let pixels = [(size.x * ppp).round() as usize, (size.y * ppp).round() as usize];
        let clear = self.ctx.global_style().visuals.panel_fill;
        let picture = self.painter.paint(&primitives, ppp, pixels, clear);
        self.painter.free(&mut out.textures_delta);
        picture
    }
}

/// What a scene shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// The whole program, at the two screen sizes.
    Screen,
    /// The windows that are open, at the small screen size.
    Windows,
}

/// A small picture of a woven check fabric in the color `c`.
pub(crate) fn cloth_picture(c: [u8; 3]) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(240, 240, |x, y| {
        let dark = u32::from(x % 80 < 40) + u32::from(y % 80 < 40);
        let dot = (x % 80).abs_diff(60).pow(2) + (y % 80).abs_diff(60).pow(2) < 90;
        let v = c.map(|v| (u32::from(v) + (255 - u32::from(v)) * (2 - dark) * 3 / 8) as u8);
        let v = if dot { [250, 245, 230] } else { v };
        image::Rgba([v[0], v[1], v[2], 255])
    });
    emb_art::encode_png(&img).unwrap_or_default()
}

/// A design of two appliqué pieces with pictures of fabrics, on a fabric
/// with a picture.
pub(crate) fn applique_quilt(st: &mut AppState) {
    use emb_geom::{BBox, Path, Point, Transform};
    st.start_design(emb_model::Design::new("Quilt"));
    let red = st
        .add_fabric_bytes(&cloth_picture([190, 40, 60]), "Red check.png")
        .unwrap_or(0);
    let blue = st
        .add_fabric_bytes(&cloth_picture([40, 80, 160]), "Blue check.png")
        .unwrap_or(0);
    let linen = st
        .add_fabric_bytes(&cloth_picture([200, 190, 165]), "Linen.png")
        .unwrap_or(0);
    let ids = st.doc.edit("Quilt", |d| {
        for p in &mut d.fabric_pictures {
            p.width_mm = 30.0;
        }
        d.set_background_picture(Some(linen));
        let t = d.add_thread("Cream", emb_model::Rgb(240, 220, 170));
        [(red, -24.0), (blue, 24.0)].map(|(id, x)| {
            let at = Point::new(x, 0.0);
            let outer = Path::ellipse(at, 20.0, 25.0);
            let hole = Path::rect(BBox::from_center_size(at, 10.0, 14.0));
            let mut pc = emb_model::AppliquePiece::new(outer, vec![hole]);
            pc.picture = Some(emb_model::FabricFit::new(id));
            let kind = emb_model::ObjectKind::Applique {
                pieces: vec![pc],
                params: Default::default(),
            };
            d.add_object(t, kind)
        })
    });
    st.doc.edit("Turn", |d| {
        d.transform_objects(
            &ids[1..],
            &Transform::rotate_deg(30.0).then(Transform::translate(6.0, 0.0)),
        )
    });
    st.selection.set(ids[1]);
}

/// Puts the program in the state of a scene.
type Setup = Box<dyn Fn(&mut AppState, &egui::Context)>;

/// A state of the program to make a picture of.
struct Scene {
    /// An English name, the same in each language.
    name: String,
    view: View,
    setup: Setup,
}

impl Scene {
    fn new(name: impl Into<String>, view: View, setup: impl Fn(&mut AppState, &egui::Context) + 'static) -> Scene {
        Scene {
            name: name.into(),
            view,
            setup: Box::new(setup),
        }
    }
}

/// The program with the sample design, as a user of `lang` sees it.
pub(crate) fn base(lang: &str) -> AppState {
    let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
    st.start_on_machine("husqvarna_topaz20", None);
    st.add_sample_objects();
    st.selection.clear();
    st.settings.language = lang.into();
    st
}

/// Runs a command as a click on its button does: on all objects if it
/// needs a selection, else with no selection.
fn run_command(st: &mut AppState, ctx: &egui::Context, cmd: Cmd) {
    st.select_all();
    if !st.can(cmd, &SelInfo::of(st)) {
        st.selection.clear();
    }
    if st.can(cmd, &SelInfo::of(st)) {
        st.run(cmd, ctx);
    }
}

/// Objects with the settings of P31.
fn deco_objects() -> Vec<(&'static str, emb_model::ObjectKind)> {
    use emb_model::{FillParams, FillPattern, ObjectKind, PatternLayout};
    let p = emb_geom::Point::new;
    let fill = |params: FillParams| ObjectKind::Fill {
        outer: emb_geom::Path::ellipse(p(0.0, 60.0), 30.0, 22.0),
        holes: Vec::new(),
        params,
    };
    let with = |pattern: FillPattern| FillParams::default().with_pattern(pattern);
    let layout = PatternLayout {
        center: Some(p(-8.0, 56.0)),
        size_percent: 45.0,
        turn_deg: 20.0,
        hole_mm: 6.0,
    };
    let split = |name: &str| FillPattern::ProgramSplit {
        pattern: emb_model::SplitPattern::builtin(name).expect("built-in"),
        scale: 1.0,
    };
    vec![
        (
            "spiral layout",
            fill(FillParams {
                layout,
                spacing_mm: 1.0,
                ..with(FillPattern::Spiral)
            }),
        ),
        (
            "radial layout",
            fill(FillParams {
                layout,
                spacing_mm: 1.0,
                ..with(FillPattern::Radial {
                    center: Some(p(-8.0, 56.0)),
                })
            }),
        ),
        ("pattern satin", fill(with(split("Satin Flowers")))),
        (
            "motif fill",
            fill(emb_model::FillParams {
                spacing_mm: 9.0,
                ..with(FillPattern::Motif {
                    motif: emb_model::Motif::builtin("Wave").expect("built-in"),
                    length_mm: 8.0,
                    height_mm: 6.0,
                    stagger: 0.0,
                    gradient: 1.0,
                    globe: false,
                    more: emb_model::MotifMore {
                        second: emb_model::Motif::builtin("Peak"),
                        warp: Some(emb_model::Warp::new(emb_model::WarpKind::Perspective)),
                        ..Default::default()
                    },
                })
            }),
        ),
        (
            "even contour",
            fill(emb_model::FillParams {
                even_density: true,
                spacing_mm: 1.0,
                ..with(FillPattern::Contour)
            }),
        ),
        (
            "cord",
            ObjectKind::Running {
                path: emb_geom::Path::ellipse(p(0.0, 60.0), 30.0, 22.0),
                params: emb_model::RunningParams {
                    cording: true,
                    cord: Box::new(emb_model::Cord {
                        width_mm: 3.0,
                        name: "Twisted cord 12".into(),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            },
        ),
        (
            "hand look",
            fill(FillParams {
                jagged_mm: 2.0,
                jagged_b_mm: Some(0.0),
                hand_look: Box::new(emb_model::HandLook {
                    along_mm: 0.6,
                    across_mm: 0.3,
                    thick_percent: 20.0,
                    look: 3,
                }),
                ..FillParams::default()
            }),
        ),
        (
            "motif run",
            ObjectKind::Running {
                path: emb_geom::Path::rect(emb_geom::BBox::new(p(-40.0, -30.0), p(40.0, 30.0))),
                params: emb_model::RunningParams {
                    motif: Some(emb_model::MotifRun {
                        fit_curves: true,
                        end_percent: 180.0,
                        ..emb_model::MotifRun::new(emb_model::Motif::builtin("Scallop").expect("built-in"))
                    }),
                    ..Default::default()
                },
            },
        ),
        (
            "stamp on satin",
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry::from_centerline(
                    &emb_geom::Path::new().move_to(p(-30.0, 60.0)).line_to(p(30.0, 60.0)),
                    18.0,
                ),
                params: emb_model::SatinParams {
                    split_mm: 30.0,
                    stamps: vec![emb_model::StampPlacement {
                        stamp: emb_model::Stamp::builtin("Heart").expect("built-in"),
                        center: p(0.0, 60.0),
                        size_mm: 14.0,
                        angle_deg: 20.0,
                    }],
                    ..Default::default()
                },
            },
        ),
    ]
}

/// The object `kind` alone in the design, selected, with the tool of its
/// layout.
fn deco_scene(st: &mut AppState, ctx: &egui::Context, kind: emb_model::ObjectKind) {
    crate::stitch_control::open_folded(ctx);
    st.select_all();
    let old = st.selection.ids().to_vec();
    let id = st.doc.edit("Add", |d| {
        for id in old {
            d.remove_object(id);
        }
        let t = d.threads[0].id;
        d.add_object(t, kind)
    });
    st.selection.set(id);
    st.focus_tab = Some(Tab::Properties);
    if st.layout_object().is_some() {
        st.set_tool(crate::draw::Tool::PatternLayout);
    }
}

/// Objects with the settings of P25, for the pictures of their panels.
fn stitch_control_objects() -> Vec<(&'static str, emb_model::ObjectKind)> {
    use emb_model::{ObjectKind, RunStyle, RunningParams, Sculpt};
    let p = emb_geom::Point::new;
    let wave = emb_geom::Path::new()
        .move_to(p(-30.0, 60.0))
        .cubic_to(p(-10.0, 30.0), p(10.0, 90.0), p(30.0, 60.0));
    let layers = |l: Vec<emb_model::UnderlayLayer>| emb_model::Underlay::Custom(l);
    vec![
        (
            "run",
            ObjectKind::Running {
                path: wave.clone(),
                params: RunningParams {
                    style: RunStyle::Sculpture,
                    sculpt: Some(Sculpt::default()),
                    curve_gap_mm: 0.1,
                    ..RunningParams::default()
                },
            },
        ),
        (
            "fill underlay",
            ObjectKind::Fill {
                outer: emb_geom::Path::ellipse(p(0.0, 60.0), 25.0, 15.0),
                holes: Vec::new(),
                params: emb_model::FillParams {
                    underlay: layers(vec![
                        emb_model::UnderlayLayer::edge_walk(0.6),
                        emb_model::UnderlayLayer::tatami(-0.4, 2.0, 90.0),
                    ]),
                    underlay_by_section: true,
                    ..Default::default()
                },
            },
        ),
        (
            "column",
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry::from_centerline(&wave, 5.0),
                params: emb_model::SatinParams {
                    auto_spacing: true,
                    spacing_table: emb_model::SatinParams::standard_table(),
                    repeats: 3,
                    ..Default::default()
                },
            },
        ),
        (
            "corners",
            ObjectKind::Running {
                path: emb_geom::Path::new()
                    .move_to(p(-30.0, 75.0))
                    .line_to(p(0.0, 45.0))
                    .line_to(p(30.0, 75.0)),
                params: RunningParams {
                    border: Some(emb_model::LineBorder {
                        corner: emb_model::Corner::Lap,
                        ..emb_model::LineBorder::new(4.0, emb_model::ColumnPattern::Satin)
                    }),
                    ..RunningParams::default()
                },
            },
        ),
        (
            "fill sections",
            ObjectKind::Fill {
                outer: emb_geom::Path::ellipse(p(0.0, 60.0), 25.0, 15.0),
                holes: vec![emb_geom::Path::ellipse(p(0.0, 60.0), 8.0, 5.0)],
                params: emb_model::FillParams {
                    section_overlap_mm: 1.0,
                    direction: Some(emb_model::DirectionLine {
                        points: vec![p(-25.0, 60.0), p(-10.0, 50.0), p(10.0, 50.0), p(25.0, 60.0)],
                        angle_deg: 90.0,
                        rest_angle_deg: Some(20.0),
                    }),
                    ..emb_model::FillParams::default().with_pattern(emb_model::FillPattern::Columns {
                        column: emb_model::ColumnPattern::Satin,
                    })
                },
            },
        ),
        (
            "fill rows",
            ObjectKind::Fill {
                outer: emb_geom::Path::ellipse(p(0.0, 60.0), 25.0, 15.0),
                holes: Vec::new(),
                params: emb_model::FillParams {
                    row_offsets: Some(emb_model::RowOffsets::List {
                        offsets_percent: vec![0.0, 50.0, 25.0, 75.0],
                    }),
                    row_random_percent: 30.0,
                    row_ends: emb_model::RowEnds::Staggered { short_mm: 0.5 },
                    pull_b_mm: Some(0.3),
                    pull_percent: 1.0,
                    ..Default::default()
                },
            },
        ),
    ]
}

/// All scenes: the ribbon tabs, the panels, the object kinds in Object
/// Properties, the screens, and each command that can open a window.
/// Lettering from shapes of the outlines of "Logo" in Lato Bold, added to
/// the design of `st`.
fn shapes_lettering(st: &mut AppState) -> Option<emb_model::ObjectId> {
    let font = emb_letter::bundled::font("Lato", "Bold")?;
    let s = 20.0 / font.cap_height;
    let mut x = -25.0;
    let mut shapes = Vec::new();
    for c in "Logo".chars() {
        let g = font.glyph(c)?;
        let rings: Vec<Vec<emb_geom::Point>> = font
            .contours(g)
            .into_iter()
            .map(|r| {
                r.iter()
                    .map(|p| emb_geom::Point::new(x + p.x * s, 70.0 + p.y * s))
                    .collect()
            })
            .collect();
        shapes.push(rings);
        x += font.advance(g) * s;
    }
    let (origin, letters) = emb_letter::shape_letters::letters_from_shapes(&shapes)
        .into_iter()
        .next()?;
    let mut l = emb_model::Lettering::of_shapes(letters, origin);
    emb_letter::relayout_shapes(&mut l);
    let thread = st.doc.design().threads.first()?.id;
    Some(st.doc.edit("Lettering from Shapes", |d| {
        d.add_object(thread, emb_model::ObjectKind::Lettering(Box::new(l)))
    }))
}

/// An order with a table of colors and sizes, for the pictures of the
/// windows and the sheets of a shop (P28).
fn shop_order(st: &mut AppState) {
    use emb_model::order::{DesignStatus, OrderInfo};
    let mut o = OrderInfo {
        number: "A-1042".into(),
        customer: "Riverside FC".into(),
        contact: "Ann Lee".into(),
        sales_person: "Bo Hansen".into(),
        reference: "PO-7731".into(),
        ordered: "2026-10-12".into(),
        due: "2026-11-02".into(),
        garment: "Polo shirt".into(),
        garment_color: "Navy".into(),
        placement: "Left chest".into(),
        ..OrderInfo::default()
    };
    o.quantity = 12;
    o.start_colors();
    for (size, a, b) in [("S", 12, 4), ("M", 20, 8), ("L", 15, 6), ("XL", 5, 2)] {
        o.add_size(size);
        let k = o.sizes.len() - 1;
        o.colors[0].counts[k] = a;
        o.colors[1].counts.resize(k + 1, 0);
        o.colors[1].counts[k] = b;
    }
    o.colors[1].color = "White".into();
    st.set_order(o);
    st.set_status_and_tags(Some(DesignStatus::InReview), vec!["club".into(), "sport".into()]);
    st.doc.edit("Parts", |d| {
        for (t, part) in d.threads.iter_mut().zip(["leaves", "flower"]) {
            t.part = part.into();
        }
    });
    st.doc.end_merge();
}

/// A company with a logo, for the pictures of the sheets.
fn shop_report(st: &mut AppState) {
    let r = &mut st.settings.report;
    r.company = "Stitch Works".into();
    r.address = "Main Street 1\n12345 Example Town\nwww.example.org".into();
    r.terms = "The price is good for 30 days. Changes after the approval cost extra.".into();
    r.logo = "logo-picture.png".into();
    let (w, h) = (120u32, 60u32);
    let rgba = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (f64::from(i % w) - 60.0, f64::from(i / w) * 2.0 - 60.0);
            let inside = x.hypot(y) < 58.0;
            if inside { [20, 90, 140, 255] } else { [255, 255, 255, 0] }
        })
        .collect();
    let pic = emb_render::raster::Picture {
        width: w,
        height: h,
        rgba,
    };
    st.report_logo = Some(("logo-picture.png".into(), Some(std::sync::Arc::new(pic))));
}

/// Designs with details in the library (no files).
fn shop_library(st: &mut AppState) {
    use emb_model::order::DesignStatus;
    let entry = |k: usize| {
        let name = ["Rose badge", "Lions 2026", "Harbor cafe", "Tulip"][k % 4];
        emb_library::Entry {
            path: format!("/Designs/{name}.dst").into(),
            root: 0,
            folder: "Orders".into(),
            file: format!("{name}.dst"),
            name: name.into(),
            format: "dst".into(),
            bytes: 9000,
            modified: 1_780_000_000,
            width_mm: 80.0 + k as f64 * 7.0,
            height_mm: 60.0,
            stitches: 8000 + 900 * k,
            colors: 3 + k,
            trims: 5,
            threads: Vec::new(),
            machine: None,
            notes: String::new(),
            thumb: None,
            error: None,
            details: Default::default(),
        }
    };
    let index = emb_library::Index {
        version: emb_library::INDEX_VERSION,
        roots: vec!["/Designs".into()],
        entries: (0..4).map(entry).collect(),
    };
    for (k, e) in index.entries.iter().enumerate().take(3) {
        st.library.details.set(
            &e.path,
            emb_library::Details {
                customer: ["Riverside FC", "Lakeside School", "Harbor Cafe"][k].into(),
                number: format!("A-104{k}"),
                due: format!("2026-11-{:02}", 5 + 6 * k),
                status: Some(DesignStatus::ALL[k + 1]),
                tags: vec!["club".into()],
                ..Default::default()
            },
        );
    }
    st.library.selected = vec![index.entries[0].path.clone()];
    st.settings.library_folders = vec!["/Designs".into()];
    st.set_library_index(index);
    // No scan: the folder is not on this computer.
    st.library.started = true;
}

/// Stones of each shape, and letters of stones.
fn stones_for_pictures(st: &mut AppState) {
    use emb_geom::{BBox, Path, Point};
    use emb_model::bling::{BlingFill, BlingLayout, STONE_COLORS, Stone, StoneChange};
    use emb_model::stone_font::{StoneFont, StoneText};
    use emb_model::{Bling, ObjectKind, StoneShape};
    st.doc.edit("stones", |d| {
        for id in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            d.remove_object(id);
        }
        let t = crate::draw::thread_for_new(d, None);
        let mut add = |b: Bling| d.add_object(t, ObjectKind::Bling(Box::new(b)));
        let stone = |shape, k: usize| {
            let mut s = Stone::default().with_shape(shape);
            (s.name, s.color) = (STONE_COLORS[k].0.into(), STONE_COLORS[k].1);
            s
        };
        for (i, shape) in StoneShape::ALL.into_iter().enumerate() {
            let y = -60.0 + 8.0 * i as f64;
            let path = (Path::new().move_to(Point::new(-70.0, y))).line_to(Point::new(-10.0, y));
            let mut b = Bling::new(stone(shape, 2 + i), BlingLayout::Run { path });
            b.turn_deg = 90.0;
            if i == 3 {
                let at: Vec<Point> = b.laid().iter().map(|s| s.laid).collect();
                b.edit_stones(&at[2..4], &StoneChange::Stone(stone(StoneShape::Heart, 4)));
                b.edit_stones(&at[5..6], &StoneChange::Move(Point::new(0.0, -2.0)));
                b.edit_stones(&at[7..8], &StoneChange::Turn(45.0));
            }
            add(b);
        }
        for (i, (shape, fill)) in [
            (StoneShape::Drop, BlingFill::Rings),
            (StoneShape::Navette, BlingFill::Rows { angle_deg: 0.0 }),
        ]
        .into_iter()
        .enumerate()
        {
            let area = BBox::from_center_size(Point::new(30.0, -40.0 + 42.0 * i as f64), 60.0, 38.0);
            let outer = Path::ellipse(area.center(), 30.0, 19.0);
            add(Bling::new(
                stone(shape, 6 + i),
                BlingLayout::Fill {
                    outer,
                    holes: Vec::new(),
                    fill,
                },
            ));
        }
        for (i, font) in StoneFont::ALL.into_iter().enumerate() {
            let mut text = StoneText::new(["Rose & Co", "Team 26"][i], Point::new(0.0, 55.0 + 32.0 * i as f64));
            (text.font, text.rows) = (font, [10, 7][i]);
            add(Bling::new(stone(StoneShape::Round, 4 + 4 * i), BlingLayout::Text(text)));
        }
    });
}

/// A straight and a round gradient in artwork; the first one is selected.
fn gradient_for_pictures(st: &mut AppState) {
    use emb_model::gradient::{Gradient, GradientStop};
    use emb_model::{ObjectKind, Rgb, VectorStyle};
    let ids = st.doc.edit("gradient", |d| {
        for id in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            d.remove_object(id);
        }
        let t = crate::draw::thread_for_new(d, None);
        [false, true].map(|round| {
            let x = if round { 30.0 } else { -30.0 };
            let path = emb_geom::Path::ellipse(emb_geom::Point::new(x, 0.0), 27.0, 35.0);
            let stop = |at, color| GradientStop { at, color };
            let stops = [
                stop(0.0, Rgb(250, 210, 60)),
                stop(0.5, Rgb(220, 60, 70)),
                stop(1.0, Rgb(60, 50, 140)),
            ];
            let mut style = VectorStyle::filled(Rgb(0, 0, 0));
            if let Some(place) = Gradient::place_over(&path, round, 30.0) {
                style.set_gradient(Gradient::new(place, &stops));
            }
            d.add_object(t, ObjectKind::Vector { path, style })
        })
    });
    st.selection.set_all([ids[0]]);
}

/// A sampler that the chart tools of cross stitch make.
fn chart_for_pictures(st: &mut AppState) {
    let d = emb_cli::corpus::cross_chart_tools();
    st.doc.edit("chart", |x| {
        for id in x.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            x.remove_object(id);
        }
        let objects: Vec<_> = d.objects().iter().map(|o| (**o).clone()).collect();
        x.paste_objects_with(&objects, &d.threads, &d.fabric_pictures);
    });
}

fn scenes() -> Vec<Scene> {
    let mut v = Vec::new();
    for &tab in RibbonTab::visible(false) {
        v.push(Scene::new(format!("ribbon {tab:?}"), View::Screen, move |st, _| {
            st.settings.ribbon_tab = tab;
        }));
    }
    v.push(Scene::new("ribbon Sketch", View::Screen, |st, _| st.start_sketch()));
    // The copies of P30 Milestones 3 and 4.
    v.push(Scene::new("arrangements rows", View::Screen, |st, _| {
        st.select_all();
        let w = &mut st.artwork.arrange;
        w.open = true;
        w.ways.shift_mm = 20.0;
        w.ways.mirror_v = true;
    }));
    v.push(Scene::new("arrangements oval", View::Screen, |st, _| {
        st.select_all();
        let w = &mut st.artwork.arrange;
        w.open = true;
        w.kind = crate::arrangements::ArrangeKind::Wreath;
        w.oval = true;
    }));
    v.push(Scene::new("reference line", View::Screen, |st, _| {
        st.select_all();
        st.open_ref_line(emb_geom::Point::new(-20.0, 0.0), emb_geom::Point::new(20.0, 10.0));
        if let Some(r) = &mut st.ref_line {
            r.angle_deg = 45.0;
        }
    }));
    // The rhinestones of P34.
    v.push(Scene::new("artwork with a gradient", View::Screen, |st, _| {
        gradient_for_pictures(st);
        st.zoom_to_design();
    }));
    v.push(Scene::new("stone lettering window", View::Windows, |st, _| {
        st.toggle_stone_text();
    }));
    v.push(Scene::new("cutting template window", View::Windows, |st, _| {
        stones_for_pictures(st);
        st.settings.output.stone_files = emb_model::bling::TemplateFiles::Colors;
        st.settings.output.stone_area_mm = Some([120.0, 90.0]);
        st.stone_ui.template.open = true;
    }));
    v.push(Scene::new("chart tools of cross stitch", View::Screen, |st, _| {
        chart_for_pictures(st);
        st.set_tool(crate::draw::Tool::CrossBlock);
        st.zoom_to_design();
    }));
    v.push(Scene::new("text on the cross stitch grid", View::Screen, |st, _| {
        chart_for_pictures(st);
        st.set_tool(crate::draw::Tool::CrossText);
        st.zoom_to_design();
    }));
    v.push(Scene::new("shapes on the cross stitch grid", View::Screen, |st, _| {
        chart_for_pictures(st);
        st.set_tool(crate::draw::Tool::CrossShape);
        st.settings.ribbon_tab = crate::ribbon::RibbonTab::Specialty;
        st.zoom_to_design();
    }));
    v.push(Scene::new("single stones that change", View::Screen, |st, _| {
        stones_for_pictures(st);
        st.set_tool(crate::draw::Tool::EditStones);
        st.select_stones_for_pictures();
        st.zoom_to_design();
    }));
    v.push(Scene::new("stones on the canvas", View::Screen, |st, _| {
        stones_for_pictures(st);
        st.settings.output.stone_area_mm = Some([190.0, 170.0]);
        st.settings.output.stone_area_shown = true;
        let id = st.doc.design().objects().last().map(|o| o.id);
        st.selection.set_all(id);
        st.zoom_to_design();
    }));
    // Each page of the options.
    for page in [
        crate::workspace::OptionPage::Units,
        crate::workspace::OptionPage::Mouse,
        crate::workspace::OptionPage::Checks,
    ] {
        v.push(Scene::new(
            format!("option page {page:?}"),
            View::Windows,
            move |st, ctx| {
                st.options_page = page;
                // The list of the warnings opens when one is off.
                st.settings.quiet_checks = [crate::canvas_options::Check::ManyTrims].into();
                st.run(Cmd::Options, ctx);
            },
        ));
    }
    // P31: decorative stitching (each scene has "deco" in its name).
    for (name, kind) in deco_objects() {
        v.push(Scene::new(format!("deco {name}"), View::Screen, move |st, ctx| {
            deco_scene(st, ctx, kind.clone());
        }));
    }
    v.push(Scene::new("deco window patterns", View::Screen, |st, _| {
        st.select_all();
        st.my_patterns.open = true;
    }));
    for (name, made) in [("blends", false), ("blend layers", true)] {
        v.push(Scene::new(
            format!("deco window {name}"),
            View::Screen,
            move |st, ctx| {
                st.stitch_tiles.sync = true;
                let (_, kind) = deco_objects().swap_remove(0);
                deco_scene(st, ctx, kind);
                let peacock = emb_model::blend::blends().into_iter().find(|b| b.name == "Peacock");
                if made && let Some(b) = peacock {
                    st.use_blend(&b, emb_model::BlendThreads::OfTheBlend);
                }
                st.blends.open = true;
            },
        ));
    }
    v.push(Scene::new("deco window stamps", View::Screen, |st, _| {
        st.select_all();
        st.my_patterns.show_stamps();
    }));
    // The tools and windows of P30 Milestone 5.
    v.push(Scene::new("shape library", View::Screen, |st, _| {
        st.set_tool(crate::draw::Tool::LibraryShape);
        st.settings.defaults.library.shape = emb_model::shape_library::LibShape::Heart;
    }));
    v.push(Scene::new("line with sections", View::Screen, |st, _| {
        use crate::sections::SectionType;
        st.set_tool(crate::draw::Tool::Sections);
        let at = |x: f64, y: f64| (emb_geom::Point::new(x, y), true);
        st.draw.points = vec![at(-80.0, -60.0), at(-50.0, -90.0), at(-20.0, -60.0), at(20.0, -80.0)];
        st.draw.points[0].1 = false;
        st.settings.defaults.section = SectionType::Satin;
        let last = st.draw.points.pop();
        st.draw.end_section(&st.settings.defaults);
        st.draw.points.extend(last);
        st.settings.defaults.section = SectionType::EStitch;
        st.settings.defaults.column_side = crate::sections::ColumnSide::Right;
    }));
    v.push(Scene::new("offsets beside", View::Screen, |st, _| {
        let line = st.doc.design().objects()[2].id;
        st.selection.set(line);
        st.artwork.offsets = true;
        st.artwork.beside = Some(emb_model::LineSides::Both);
        st.artwork.spec.count = 3;
    }));
    v.push(Scene::new("offsets trimmed", View::Screen, |st, _| {
        st.select_all();
        st.artwork.offsets = true;
        st.artwork.spec.together = emb_model::OffsetTogether::Trimmed;
        st.artwork.spec.distance_mm = 6.0;
    }));
    // The Sketch Keys window shows only in sketch mode (ADR 0232).
    v.push(Scene::new("sketch keys", View::Windows, |st, _| {
        st.start_sketch();
        st.toggle_sketch_keys();
    }));
    // Two designs side by side (ADR 0318), and a drag from one to the other
    // one (ADR 0319).
    for ask in [false, true] {
        let name = if ask { "two designs touch" } else { "two designs" };
        v.push(Scene::new(name, View::Screen, move |st, _| {
            let mut d = emb_model::Design::new("Baumwolltasche Sommerfest");
            for (k, c) in [(190, 40, 60), (30, 90, 160)].into_iter().enumerate() {
                let th = d.add_thread(format!("Thread {k}"), emb_model::Rgb(c.0, c.1, c.2));
                let at = emb_geom::Point::new(-25.0 + 30.0 * k as f64, -10.0);
                d.add_object(
                    th,
                    emb_model::ObjectKind::Fill {
                        outer: emb_geom::Path::rect(emb_geom::BBox::new(at, at + emb_geom::Point::new(24.0, 24.0))),
                        holes: Vec::new(),
                        params: Default::default(),
                    },
                );
            }
            st.start_design(d);
            let i = st.active_tab;
            st.switch_tab(0);
            st.open_pair(i);
            crate::carry::hang_for_pictures(st, ask);
        }));
    }
    // The Change Shortcuts window that asks about a key (ADR 0310).
    v.push(Scene::new("shortcuts ask", View::Windows, |st, _| {
        st.toggle_shortcuts();
        let k = crate::shortcuts::Keys::parse("Ctrl+D").expect("a key");
        st.push_shortcut(crate::ribbon::Cmd::Group, k, false);
    }));
    // The pattern window of sketch mode and its preview (ADR 0231).
    for circular in [true, false] {
        let name = if circular {
            "sketch circular pattern"
        } else {
            "sketch rectangular pattern"
        };
        v.push(Scene::new(name, View::Screen, move |st, _| {
            st.start_sketch();
            st.edit_sketch("Triangle", None, |sk| {
                let a = sk.add_point(emb_geom::Point::new(12.0, -4.0));
                let b = sk.add_point(emb_geom::Point::new(28.0, -4.0));
                let c = sk.add_point(emb_geom::Point::new(20.0, 6.0));
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    let _ = sk.add_line_between(p, q);
                }
            });
            let curves = st
                .sketch_obj()
                .map(|o| o.sketch().curves.iter().map(|c| c.id).collect())
                .unwrap_or_default();
            crate::sketch::open_pattern_for_pictures(st, circular, curves);
        }));
    }
    for page in [crate::ribbon::FilePage::Recent, crate::ribbon::FilePage::Export] {
        v.push(Scene::new(
            format!("file menu {page:?}"),
            View::Screen,
            move |st, ctx| {
                st.settings.recent = vec![
                    std::path::PathBuf::from("Designs/Rose badge.embproj"),
                    std::path::PathBuf::from("Designs/Team shirts/Lions 2026.embproj"),
                ];
                crate::ribbon::open_file_menu(ctx, page);
            },
        ));
    }
    for &tab in RibbonTab::visible(true) {
        v.push(Scene::new(
            format!("simple mode {tab:?}"),
            View::Screen,
            move |st, _| {
                st.settings.simple_mode = true;
                st.settings.ribbon_tab = tab;
            },
        ));
    }
    for tab in [
        Tab::Sequence,
        Tab::Threads,
        Tab::StitchList,
        Tab::DesignInfo,
        Tab::Styles,
        Tab::Library,
        Tab::Exports,
        Tab::Clipart,
    ] {
        v.push(Scene::new(format!("panel {tab:?}"), View::Screen, move |st, _| {
            st.select_all();
            st.focus_tab = Some(tab);
            // A fabric with a topping, so the Topping check box shows.
            if tab == Tab::Styles {
                let fabrics = st.fabrics.clone();
                st.doc.edit("Fabric", |d| {
                    d.set_fabric(&fabrics, Some("towel"), false);
                });
            }
        }));
    }
    // The compact rows of the Sequence panel (ADR 0246).
    v.push(Scene::new("panel sequence compact", View::Screen, |st, _| {
        st.settings.sequence_compact = true;
        st.select_all();
    }));
    // Panels that the user pinned: the titles of the tabs of a column fit
    // (ADR 0246, `side_bars::fit_column`).
    v.push(Scene::new("panels pinned", View::Screen, |st, _| {
        st.pin_panel(Tab::DesignInfo, true);
        st.pin_panel(Tab::Exports, true);
        st.pin_panel(Tab::Threads, true);
        st.pin_panel(Tab::StitchList, true);
        st.select_all();
    }));
    v.push(Scene::new("start page", View::Screen, |st, _| st.show_start_page()));
    // The help of P19 Part 1: the topics of a way to start, a question with
    // no answer, a mark of Show Me, and the causes of a problem.
    v.push(Scene::new("start page of a shop", View::Screen, |st, _| {
        st.settings.start_way = Some(crate::start::Way::Shop);
        st.show_start_page();
    }));
    v.push(Scene::new("help with no answer", View::Screen, |st, _| {
        st.settings.questions = vec!["Can it sew on glass?".into()];
        st.ask_help("qwertyuiop zxcvb");
    }));
    v.push(Scene::new("show me", View::Screen, |st, _| {
        if let Some(t) = crate::show_me::target_of_command(Cmd::Blends, RibbonTab::Digitize) {
            st.show_me(t);
        }
    }));
    v.push(Scene::new("sew-out problem causes", View::Screen, |st, _| {
        st.open_sample("sew-well");
        st.open_doctor();
        st.doctor.problem = Some(crate::doctor::Problem::Stiff);
    }));
    v.push(Scene::new("lettering kiosk", View::Screen, |st, _| st.open_kiosk()));
    // The settings of the kiosk, and the locked kiosk with the question for
    // its password (P32, ADR 0347).
    for locked in [false, true] {
        let name = if locked {
            "lettering kiosk locked"
        } else {
            "lettering kiosk settings"
        };
        v.push(Scene::new(name, View::Screen, move |st, _| {
            st.set_kiosk_config(crate::kiosk_lock::KioskConfig {
                password: Some(crate::kiosk_lock::Password::new("1234")),
                banner: "Rose Garden Shop".into(),
                max_letters: 12,
                two_lines: true,
                monograms: true,
                ..Default::default()
            });
            st.open_kiosk();
            if !locked {
                st.unlock_kiosk("1234", std::time::Instant::now());
            }
            if let Some(k) = &mut st.kiosk {
                k.choice.text = "Anna".into();
                k.choice.initials = "AMK".into();
                k.choice.monogram = locked.then_some(1);
                k.settings = !locked;
                if locked {
                    k.ask = Some(Default::default());
                }
            }
        }));
    }
    // The folded parts of the windows of P32.
    for special in [true, false] {
        let name = if special {
            "unfolded special font"
        } else {
            "unfolded convert font"
        };
        v.push(Scene::new(name, View::Windows, move |st, ctx| {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(crate::kit::OPEN_PARTS), true));
            st.run(Cmd::Fonts, ctx);
            if special {
                st.fonts_window
                    .open_special(emb_model::FontRef::embroidery("Varsity", ""));
            } else {
                st.fonts_window.open_convert(emb_model::FontRef {
                    family: "Lato".into(),
                    style: "Bold".into(),
                    kind: emb_model::FontKind::TrueType,
                });
            }
        }));
    }
    for (name, cmd) in [
        ("unfolded monogram", Cmd::Monogram),
        ("unfolded team names", Cmd::TeamNames),
        ("unfolded fonts", Cmd::Fonts),
        ("unfolded alphabets", Cmd::Alphabets),
        ("unfolded keyboard designs", Cmd::KeyboardDesigns),
    ] {
        let view = if cmd == Cmd::KeyboardDesigns {
            View::Screen
        } else {
            View::Windows
        };
        v.push(Scene::new(name, view, move |st, ctx| {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(crate::kit::OPEN_PARTS), true));
            // Data of the scene, not of the user.
            let team = |name: &str, n: usize| crate::teams::Team {
                name: name.into(),
                columns: Vec::new(),
                rows: vec![
                    emb_model::TeamRow {
                        values: Vec::new(),
                        quantity: 1
                    };
                    n
                ],
            };
            st.team_window.teams = Some(std::sync::Arc::new(vec![
                ("a".into(), team("Bears U12", 14)),
                ("b".into(), team("Lions", 22)),
            ]));
            if cmd == Cmd::KeyboardDesigns {
                let mut all = crate::keyboard::collections();
                let mut y = -45.0;
                for (k, _) in &all {
                    let (objs, _) =
                        emb_letter::keyboard::type_text(k, "Abg", 20.0, 1.0, emb_geom::Point::new(-40.0, y));
                    st.doc.edit("Keys", |d| {
                        for (color, kind) in objs {
                            let t = d.thread_for_color(color);
                            d.add_object(t, kind);
                        }
                    });
                    y += 38.0;
                }
                let mut own = all[2].clone();
                own.0.name = "Mine".into();
                own.1 = Some("mine.embkdc".into());
                all.truncate(4);
                all.push(own);
                st.keyboard_window.cache = Some(std::sync::Arc::new(all));
                st.keyboard_window.selected = 4;
                st.keyboard_window.drawn_mm = Some(25.0);
                st.show_thread_look = true;
            }
            st.run(cmd, ctx);
        }));
    }
    let design = base("en");
    for (i, o) in design.doc.design().objects().iter().enumerate() {
        let name = format!("object properties {i:02} {}", o.kind.type_name());
        v.push(Scene::new(name, View::Screen, move |st, _| {
            let id = st.doc.design().objects()[i].id;
            st.selection.set(id);
            st.focus_tab = Some(Tab::Properties);
        }));
    }
    // Lettering from shapes: the note and the check box Japanese text (ADR
    // 0218).
    v.push(Scene::new(
        "object properties lettering from shapes",
        View::Screen,
        |st, _| {
            let Some(id) = shapes_lettering(st) else { return };
            st.selection.set(id);
            st.focus_tab = Some(Tab::Properties);
        },
    ));
    // The settings of P27: a badge with a flourish and zigzag letters, and a
    // text with a fixed length.
    for (name, badge) in [("lettering control badge", true), ("lettering control fit", false)] {
        v.push(Scene::new(name, View::Screen, move |st, _| {
            let Some(font) = st.fonts.default_font() else { return };
            let text = if badge { "NORTH\nStar\n1987" } else { "Alexandra" };
            let mut l = emb_model::Lettering::new(text, font.source().font_ref(), 10.0, st.doc.design().hoop.center);
            l.flourish = Some(Default::default());
            if badge {
                l.baseline = crate::lettering::badge_baseline(10.0);
                l.satin = emb_model::SatinParams::with_pattern(emb_model::ColumnPattern::Zigzag);
            } else {
                l.fit = Some(emb_model::Fit {
                    length_mm: 60.0,
                    ..Default::default()
                });
            }
            emb_letter::relayout(&mut l, font.source());
            let id = st.doc.edit("Lettering", |d| {
                let thread = d.objects()[0].thread;
                d.add_object(thread, emb_model::ObjectKind::Lettering(Box::new(l)))
            });
            st.selection.set(id);
        }));
    }
    // Letters in threads of their own (ADR 0297).
    for (name, one) in [
        ("lettering control colors", false),
        ("lettering control one letter", true),
    ] {
        v.push(Scene::new(name, View::Screen, move |st, ctx| {
            let Some(font) = st.fonts.default_font() else { return };
            let mut l = emb_model::Lettering::new("Hanna", font.source().font_ref(), 15.0, st.doc.design().hoop.center);
            l.flourish = Some(Default::default());
            let id = st.doc.edit("Lettering", |d| {
                let own = d.objects()[0].thread;
                let red = d.add_thread("Red", emb_model::Rgb(200, 20, 40));
                let gold = d.add_thread("Gold", emb_model::Rgb(230, 170, 30));
                l.set_color_thread(emb_model::letter_colors::FLOURISH_COLOR, Some(gold));
                emb_letter::relayout(&mut l, font.source());
                crate::letter_control::color_in_turn(
                    &mut l,
                    own,
                    &[own, red, gold],
                    crate::letter_control::ColorEach::Letter,
                );
                d.add_object(own, emb_model::ObjectKind::Lettering(Box::new(l)))
            });
            st.selection.set(id);
            st.focus_tab = Some(Tab::Properties);
            if one {
                // The fields of one letter, with its thread.
                st.tool = crate::draw::Tool::Reshape;
                st.reshape.letter = Some((id, 1));
            } else {
                crate::stitch_control::open_folded(ctx);
            }
        }));
    }
    // Lettering with its own underlay layers (ADR 0258).
    v.push(Scene::new("stitch control lettering", View::Screen, |st, _| {
        let Some(id) = shapes_lettering(st) else { return };
        st.doc.edit("Underlay", |d| {
            if let Some(emb_model::ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
                l.satin.underlay = emb_model::Underlay::Custom(vec![emb_model::UnderlayLayer::CENTER_WALK]);
                l.fill.underlay = emb_model::Underlay::Custom(vec![emb_model::UnderlayLayer::tatami(0.5, 2.0, 90.0)]);
                l.apply_params();
            }
        });
        st.selection.set(id);
        st.focus_tab = Some(Tab::Properties);
    }));
    // The progress window of the letters (Lettering from Shapes and Make
    // Letters Again, ADR 0182, 0215): a job that does not end.
    for again in [false, true] {
        let name = if again {
            "letters job make letters again"
        } else {
            "letters job lettering from shapes"
        };
        v.push(Scene::new(name, View::Screen, move |st, _| {
            st.show_letters_job(again, 12, 5);
        }));
    }
    // An appliqué object (its fabric color and fabric surface, ADR 0128).
    v.push(Scene::new("object properties applique", View::Screen, |st, _| {
        let thread = st.doc.design().threads[0].id;
        let mut id = None;
        st.doc.edit("Appliqué", |d| {
            id = Some(d.add_object(
                thread,
                emb_model::ObjectKind::Applique {
                    pieces: vec![emb_model::AppliquePiece::new(
                        emb_geom::Path::ellipse(emb_geom::Point::new(0.0, 60.0), 15.0, 15.0),
                        Vec::new(),
                    )],
                    params: emb_model::AppliqueParams::default(),
                },
            ));
        });
        if let Some(id) = id {
            st.selection.set(id);
        }
        st.focus_tab = Some(Tab::Properties);
    }));
    // Pictures of fabrics and the steps of appliqué (P29).
    v.push(Scene::new("p29 fabric pictures", View::Screen, |st, _| {
        applique_quilt(st);
        st.show_fabric_pictures = true;
    }));
    v.push(Scene::new("p29 fabric pictures flat", View::Screen, |st, _| {
        applique_quilt(st);
        st.settings.look.three_d = false;
        st.show_plan = false;
    }));
    v.push(Scene::new("p29 product size", View::Screen, |st, _| {
        applique_quilt(st);
        st.set_product(emb_model::ProductKind::TShirt);
        let size = emb_model::ProductKind::TShirt.sizes().into_iter().nth(4);
        let d = st.doc.design().clone();
        st.edit_product("Size", None, |v| v.set_size(size, &d));
        st.product_window = true;
    }));
    v.push(Scene::new("p29 product measures", View::Screen, |st, ctx| {
        applique_quilt(st);
        ctx.data_mut(|d| d.insert_temp(crate::kit::unfold_id(), true));
        st.set_product(emb_model::ProductKind::TShirt);
        st.product_window = true;
    }));
    v.push(Scene::new("p29 output details", View::Screen, |st, ctx| {
        applique_quilt(st);
        ctx.data_mut(|d| d.insert_temp(crate::kit::unfold_id(), true));
        st.open_output_dialog();
        if let Some(d) = &mut st.output {
            d.folder = "/Designs/Output".into();
        }
    }));
    v.push(Scene::new("p29 backdrops", View::Screen, |st, _| {
        for (name, c) in [("leaf.png", [40, 120, 60]), ("rose.png", [190, 40, 70])] {
            st.import_bitmap_bytes(cloth_picture(c), name);
            st.edit_backdrop("Place", None, |b| {
                b.width_mm = 40.0;
                b.opacity = 1.0;
                b.set_center(emb_geom::Point::new(if c[0] > 100 { 25.0 } else { -25.0 }, 0.0));
            });
        }
        st.selection.clear();
    }));
    v.push(Scene::new("p29 applique steps", View::Screen, |st, _| {
        applique_quilt(st);
        let id = st.doc.design().objects()[0].id;
        st.doc.edit("Steps", |d| {
            if let Some(emb_model::ObjectKind::Applique { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                params.set_cover_kind(emb_model::Cover::ALL[3]);
                // (No room for the line in the holes: the hint shows.)
                params.cut_line = Some(emb_model::CutLine {
                    outside_mm: 5.0,
                    ..Default::default()
                });
                params.frame_out = true;
            }
            d.frame_out = Some(emb_geom::Point::new(0.0, -500.0));
        });
        st.selection.set(id);
        st.focus_tab = Some(Tab::Properties);
    }));
    // A closed line with a satin border: the corners and the corner turn
    // (ADR 0192).
    v.push(Scene::new("object properties border", View::Screen, |st, _| {
        let thread = st.doc.design().threads[0].id;
        let id = st.doc.edit("Border", |d| {
            let p = emb_geom::Point::new;
            d.add_object(
                thread,
                emb_model::ObjectKind::Running {
                    path: emb_geom::Path::polygon(&[p(-30.0, 40.0), p(30.0, 40.0), p(30.0, 80.0), p(-30.0, 80.0)]),
                    params: emb_model::RunningParams {
                        border: Some(emb_model::LineBorder::new(4.0, emb_model::ColumnPattern::Satin)),
                        ..Default::default()
                    },
                },
            )
        });
        st.selection.set(id);
        st.focus_tab = Some(Tab::Properties);
    }));
    // The settings of P25 (stitch control), with their parts open.
    for (name, kind) in stitch_control_objects() {
        v.push(Scene::new(
            format!("stitch control {name}"),
            View::Screen,
            move |st, ctx| {
                crate::stitch_control::open_folded(ctx);
                let thread = st.doc.design().threads[0].id;
                let id = st.doc.edit("Object", |d| d.add_object(thread, kind.clone()));
                st.selection.set(id);
                st.focus_tab = Some(Tab::Properties);
            },
        ));
    }
    // A band of a column of bands, with a lean (ADR 0171).
    v.push(Scene::new("object properties band", View::Screen, |st, _| {
        let threads: Vec<_> = st.doc.design().threads.iter().take(2).map(|t| t.id).collect();
        let Some(&first) = threads.first() else { return };
        let id = st.doc.edit("Column", |d| {
            let line = emb_geom::Path::new()
                .move_to(emb_geom::Point::new(-30.0, 60.0))
                .line_to(emb_geom::Point::new(30.0, 60.0));
            d.add_object(
                first,
                emb_model::ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry::from_centerline(&line, 8.0),
                    params: emb_model::SatinParams {
                        lean_deg: 10.0,
                        ..Default::default()
                    },
                },
            )
        });
        st.selection.set(id);
        let last = *threads.last().unwrap_or(&first);
        st.make_bands(&[first, last], 0.3);
        if let Some(&second) = st.selection.ids().get(1)
            && let Some(g) = st.doc.design().object(second).and_then(|o| o.group)
        {
            st.selection.enter(second, g);
        }
        st.focus_tab = Some(Tab::Properties);
    }));
    // Fix Stitches with the sample design opened as a machine file with no
    // trims (ADR 0172): long jumps with no trim.
    // Functions at stitches of an object (P26), and their marks.
    v.push(Scene::new("edit stitches", View::Screen, |st, _| {
        // The design as the stitches of a machine file.
        let plan = st.plan_view().plan.clone();
        st.doc.edit("Stitches", |d| {
            for id in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
                d.remove_object(id);
            }
            for (block, kind, _) in emb_model::objects_from_stitches(&plan.stitches) {
                let t = plan.stitches.threads[block].id;
                d.add_object(t, kind);
            }
        });
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        st.set_tool(crate::draw::Tool::Reshape);
        let nodes = (60..260).map(|idx| (0, emb_geom::nodes::NodeId { sub: 0, idx }));
        st.select_nodes(nodes.collect());
        st.stitch_edit.filter = true;
        st.stitch_edit.to_mm = 1.0;
        st.show_plan = true;
        st.focus_tab = Some(Tab::StitchList);
        st.stitch_count.open = true;
    }));
    v.push(Scene::new("branching", View::Screen, |st, _| {
        let id = st.doc.design().objects()[0].id;
        st.doc.edit("Column", |d| {
            let t = d.object(id).unwrap().thread;
            let line = emb_geom::Path::new()
                .move_to(emb_geom::Point::new(29.0, 0.0))
                .line_to(emb_geom::Point::new(80.0, 20.0));
            d.add_object(
                t,
                emb_model::ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry::from_centerline(&line, 5.0),
                    params: Default::default(),
                },
            );
        });
        st.select_all();
        st.start_branching();
    }));
    v.push(Scene::new("stitch functions", View::Screen, |st, _| {
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        for (part, c) in [
            (2, crate::stitch_functions::AtStitch::Stop),
            (4, crate::stitch_functions::AtStitch::Color),
            (5, crate::stitch_functions::AtStitch::Trim),
        ] {
            let plan = st.plan_view().plan.clone();
            let Some(s) = plan.spans.iter().find(|s| s.object == id) else {
                return;
            };
            st.cursor = Some(s.records.start + s.records.len() * part / 7);
            st.at_stitch(c);
        }
        // An object that sews inside it.
        let plan = st.plan_view().plan.clone();
        let other = st.doc.design().objects()[2].id;
        if let Some(s) = plan.spans.iter().find(|s| s.object == id) {
            st.cursor = Some(s.records.start + s.records.len() / 2);
            st.selection.set(other);
            st.at_stitch(crate::stitch_functions::AtStitch::Object);
            st.selection.set(id);
        }
        st.doc.edit("Note", |d| {
            if let Some(emb_model::FunctionKind::Stop { note }) = d
                .object_mut(id)
                .and_then(|o| o.stitch_functions.first_mut())
                .map(|f| &mut f.kind)
            {
                *note = "Put on the foam".into();
            }
        });
        st.show_plan = true;
        st.focus_tab = Some(Tab::Properties);
        st.toggle_player();
        st.cursor = Some(st.plan_view().plan.stops[0].record);
    }));
    v.push(Scene::new("fix stitches file", View::Windows, |st, _| {
        let mut s = st.plan_view().plan.stitches.clone();
        s.records.retain(|r| r.kind != emb_model::StitchKind::Trim);
        let d = emb_model::design_from_stitches(&s, "file");
        st.doc.edit("Open", |x| *x = d);
        st.fix_stitches.open = true;
    }));
    // The windows that no command opens with the sample design.
    // A lesson (ADR 0177): its window at a step with a mark, and at the
    // first step (the screen, with the mark on the ribbon).
    v.push(Scene::new("lesson", View::Screen, |st, _| {
        st.lesson_doc = Some(("tutorial-first-design".into(), st.doc_id));
        st.start_lesson("tutorial-first-design", 2);
    }));
    v.push(Scene::new("first start", View::Windows, |st, _| {
        st.ask_machine = Some(crate::first_start::MachineStep::new(st));
    }));
    v.push(Scene::new("update question", View::Windows, |st, _| {
        st.updates.ask = true
    }));
    // An agent saved the file of the tab (ADR 0176).
    v.push(Scene::new("file changed", View::Windows, |st, _| {
        let path = std::env::temp_dir().join("Badge.embproj");
        st.file_path = Some(path.clone());
        st.file_watch.changed = Some(path);
        st.doc.mark_unsaved();
    }));
    for (name, status) in [
        (
            "update found",
            crate::update::Status::Found(crate::update::Release {
                version: "9.0.0".into(),
                url: crate::update::RELEASES_PAGE.into(),
                notes: "Tuned fonts.\nMore motifs.".into(),
            }),
        ),
        ("update newest", crate::update::Status::Newest),
        (
            "update failed",
            crate::update::Status::Failed(crate::update::Problem::NoCurl),
        ),
    ] {
        v.push(Scene::new(name, View::Windows, move |st, _| {
            st.updates.window = true;
            st.updates.status = status.clone();
        }));
    }
    // The windows that need a picture, a product or a place on the canvas.
    v.push(Scene::new("picture to design", View::Windows, |st, _| {
        let data = crate::product_photo::tests::shirt_png();
        let size = image::load_from_memory(&data).map_or((1, 1), |i| (i.width(), i.height()));
        st.doc.edit("Add backdrop", |d| {
            d.backdrop = Some(emb_model::Backdrop::new(
                "picture",
                data,
                size,
                emb_geom::Point::ZERO,
                80.0,
            ));
        });
        st.open_wizard();
    }));
    // The Finish step, with the fabric color (ADR 0204).
    v.push(Scene::new("picture to design finish", View::Windows, |st, _| {
        let data = crate::product_photo::tests::shirt_png();
        let size = image::load_from_memory(&data).map_or((1, 1), |i| (i.width(), i.height()));
        st.doc.edit("Add backdrop", |d| {
            d.backdrop = Some(emb_model::Backdrop::new(
                "picture",
                data,
                size,
                emb_geom::Point::ZERO,
                80.0,
            ));
        });
        st.open_wizard();
        if let Some(w) = st.wizard.as_mut() {
            w.step = crate::wizard::Step::Finish;
        }
    }));
    // The work of a shop (P28): the scenes have "shop" in their names.
    v.push(Scene::new("shop order", View::Windows, |st, _| {
        shop_order(st);
        st.show_order = true;
    }));
    v.push(Scene::new("shop report", View::Windows, |st, _| {
        shop_order(st);
        shop_report(st);
        st.show_report = true;
    }));
    v.push(Scene::new("shop threads", View::Screen, |st, ctx| {
        shop_order(st);
        run_command(st, ctx, Cmd::ThreadsPanel);
    }));
    v.push(Scene::new("shop sheet worksheet", View::Windows, |st, _| {
        shop_order(st);
        shop_report(st);
        st.preview = Some(crate::output::Preview::default());
    }));
    v.push(Scene::new("shop sheet approval", View::Windows, |st, _| {
        shop_order(st);
        shop_report(st);
        st.preview = Some(crate::output::Preview {
            kind: crate::output::SheetKind::Approval,
            page: 0,
        });
    }));
    for (name, kind) in [
        ("shop sheet colorways", crate::output::SheetKind::Colorways),
        ("shop sheet films", crate::output::SheetKind::Films),
    ] {
        v.push(Scene::new(name, View::Windows, move |st, _| {
            shop_order(st);
            shop_report(st);
            st.new_colorway();
            st.doc.edit("Colors", |d| {
                d.background = Some(emb_model::Rgb(30, 40, 75));
                d.threads[0].color = emb_model::Rgb(20, 140, 90);
                d.threads[0].name = "Green".into();
            });
            st.switch_colorway(0);
            st.preview = Some(crate::output::Preview { kind, page: 0 });
        }));
    }
    v.push(Scene::new("shop output", View::Windows, |st, _| {
        shop_order(st);
        st.settings.output.name_number = crate::output_names::NameNumber::After;
        st.settings.output.name_prefix = "RF-".into();
        st.save_profile("Topaz", None);
        st.settings.output.csv = true;
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        st.open_output_dialog();
        if let Some(d) = &mut st.output {
            d.folder = "/Designs/Output".into();
            d.part = crate::parts::Part::Selection;
        }
    }));
    v.push(Scene::new("shop picture", View::Screen, |st, _| {
        st.toggle_save_picture();
        st.save_picture.area = crate::save_picture::Area::Box;
        st.save_picture.rect = Some(emb_geom::BBox::from_center_size(emb_geom::Point::ZERO, 60.0, 40.0));
    }));
    v.push(Scene::new("shop charts", View::Windows, |st, _| {
        let c = st.charts.iter().find(|c| c.name == "Madeira Rayon").cloned();
        if let Some(mut c) = c {
            c.name = "Shop".into();
            st.add_my_chart(c);
        }
        st.charts_window.open = true;
    }));
    v.push(Scene::new("shop compare", View::Windows, |st, _| {
        shop_order(st);
        st.settings.recent_machines = ["brother_pr1055x", "janome_mb7"].map(String::from).to_vec();
        st.show_compare = true;
    }));
    v.push(Scene::new("shop library", View::Screen, |st, _| {
        shop_library(st);
        st.library.list_view = true;
        st.focus_library = true;
    }));
    v.push(Scene::new("shop library details", View::Windows, |st, _| {
        shop_library(st);
        st.open_library_details();
    }));
    // Designs with different values, and the question of Output Hoopings.
    v.push(Scene::new("shop library different", View::Windows, |st, _| {
        shop_library(st);
        let all: Vec<_> = st.library.index.entries.iter().map(|e| e.path.clone()).collect();
        st.library.selected = all.into_iter().collect();
        st.open_library_details();
    }));
    v.push(Scene::new("shop hoopings question", View::Windows, |st, _| {
        let dir = std::env::temp_dir().join("emb-hoopings-question");
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(dir.join("Untitled hoopings.pdf"), "other").ok();
        st.auto_layout();
        st.hoopings_ui.ask = Some(crate::hooping::HoopingOutput {
            folder: dir,
            name: "Untitled".into(),
            replace: false,
        });
    }));
    // The color box (ADR 0255), and new lettering with a text.
    v.push(Scene::new("color box", View::Screen, |st, ctx| {
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        ctx.data_mut(|d| d.insert_temp(crate::color_pick::open_first(), true));
    }));
    v.push(Scene::new("lettering start", View::Screen, |st, _| {
        st.start_lettering();
        if let Some(d) = &mut st.lettering_dialog {
            d.text = "Annabelle".into();
        }
    }));
    v.push(Scene::new("lettering window", View::Windows, |st, _| {
        let font = st.letter_font.clone();
        let dialog = crate::lettering::LetteringDialog::new(emb_geom::Point::ZERO, "Name", font, 12.0);
        st.open_lettering_dialog(dialog);
    }));
    // Text that needs shaping (ADR 0114): the text box shows the
    // characters, and the canvas shows the shaped lettering.
    v.push(Scene::new("lettering window arabic", View::Screen, |st, _| {
        let (family, style) = emb_letter::bundled::ARABIC;
        let font = emb_model::FontRef::new(family, style);
        let text = "\u{0633}\u{0644}\u{0627}\u{0645}\u{0020}\u{0639}\u{0644}\u{064A}\u{0643}\u{0645}";
        let dialog = crate::lettering::LetteringDialog::new(emb_geom::Point::ZERO, text, font, 20.0);
        st.open_lettering_dialog(dialog);
    }));
    v.push(Scene::new("lettering window devanagari", View::Screen, |st, _| {
        let (family, style) = emb_letter::bundled::DEVANAGARI;
        let font = emb_model::FontRef::new(family, style);
        let text = "\u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947}";
        let dialog = crate::lettering::LetteringDialog::new(emb_geom::Point::ZERO, text, font, 20.0);
        st.open_lettering_dialog(dialog);
    }));
    v.push(Scene::new(
        "lettering window missing letters",
        View::Windows,
        |st, _| {
            let font = st.letter_font.clone();
            let text = "\u{0633}\u{0644}\u{0627}\u{0645}\u{0020}\u{0639}\u{0644}\u{064A}\u{0643}\u{0645}";
            let dialog = crate::lettering::LetteringDialog::new(emb_geom::Point::ZERO, text, font, 20.0);
            st.open_lettering_dialog(dialog);
        },
    ));
    // A font with styles has two lists in its row.
    v.push(Scene::new("kerning window styles", View::Windows, |st, _| {
        st.show_kerning_of(&emb_model::FontRef::new("Lato", "Bold"));
        st.kerning_window.open = true;
    }));
    // The Fonts window with the quality score of a font (ADR 0115), in the
    // order of the scores.
    v.push(Scene::new("fonts window quality", View::Windows, |st, _| {
        st.fonts_window.open = true;
        st.fonts_window.by_quality = true;
        st.fonts_window.select(emb_model::FontRef::embroidery("Brush Hand", ""));
    }));
    for kind in emb_model::family::Kind::ALL {
        let name = match kind {
            emb_model::family::Kind::Motif => "families window motif",
            emb_model::family::Kind::Split => "families window split pattern",
            emb_model::family::Kind::Stamp => "families window stamp",
            emb_model::family::Kind::Clipart => "families window clipart",
        };
        v.push(Scene::new(name, View::Windows, move |st, _| {
            st.families_window.show(kind);
            st.families_window.choose(1);
        }));
    }
    v.push(Scene::new("fonts window convert", View::Windows, |st, _| {
        st.fonts_window.open = true;
        st.fonts_window.open_convert(emb_model::FontRef::new("Lato", "Bold"));
    }));
    v.push(Scene::new("fonts window fill fonts", View::Windows, |st, _| {
        st.fonts_window.open = true;
        st.fonts_window.large_text = true;
        st.fonts_window
            .select(emb_model::FontRef::embroidery("Slab Heavy Fill", ""));
    }));
    v.push(Scene::new("product window with a product", View::Windows, |st, ctx| {
        st.set_product(emb_model::ProductKind::ALL[0]);
        run_command(st, ctx, Cmd::ProductWindow);
    }));
    v.push(Scene::new("turntable with a product", View::Windows, |st, ctx| {
        st.set_product(emb_model::ProductKind::ALL[0]);
        run_command(st, ctx, Cmd::Turntable);
    }));
    // The tilt view on the canvas and the checks of the surface (ADR 0129).
    v.push(Scene::new("tilt view on the canvas", View::Screen, |st, _| {
        st.stitch_tiles.sync = true;
        st.tilt.on_canvas = true;
    }));
    // The Thread Look menu: with a graphics card it has a setting more
    // (ADR 0371).
    v.push(Scene::new("thread look menu", View::Screen, |st, ctx| {
        st.tilt_card = crate::tilt_card::tests::card_for_pictures();
        st.settings.ribbon_tab = RibbonTab::View;
        egui::Popup::open_id(ctx, crate::ribbon::look_menu());
    }));
    // The stitches by the kind of their part (ADR 0131).
    v.push(Scene::new("recognize objects", View::Windows, |st, _| {
        // The stitches of the sample design as a stitch object.
        let plan = st.plan_view().plan.clone();
        let d = emb_model::design_from_stitches(&plan.stitches, "sample");
        st.doc = emb_model::Document::new(d);
        st.select_all();
        st.open_recognize_objects();
    }));
    // With the limits of the user (ADR 0330): the wide satin is a fill.
    v.push(Scene::new("recognize objects with limits", View::Windows, |st, _| {
        let plan = st.plan_view().plan.clone();
        let d = emb_model::design_from_stitches(&plan.stitches, "sample");
        st.doc = emb_model::Document::new(d);
        st.select_all();
        st.settings.recognize_limits.satin_max_mm = 3.0;
        st.settings.recognize_limits.run_min_mm = 5.0;
        st.open_recognize_objects();
    }));
    // The machine files of a machine (ADR 0333): a DST and a PES machine.
    for id in ["tajima_tmex_c1201", "generic_pes"] {
        let name = format!("machine files {id}");
        v.push(Scene::new(
            Box::leak(name.into_boxed_str()),
            View::Windows,
            move |st, _| {
                let mut d = st.doc.design().clone();
                d.machine = Some(id.into());
                st.doc = emb_model::Document::new(d);
                st.show_sew_times = true;
                st.unfold_machine_files = Some(true);
                st.set_machine_file(
                    id,
                    emb_model::FileSettings {
                        no_trims: true,
                        start_jumps: 2,
                        ..Default::default()
                    },
                );
            },
        ));
    }
    // A format that is a test (ADR 0335).
    v.push(Scene::new("export sew", View::Windows, |st, _| {
        st.export = Some(crate::export::ExportDialog {
            format: crate::export::Format::Sew,
            part: crate::parts::Part::All,
        });
    }));
    // The borer of a machine (ADR 0334): the kit and the settings.
    v.push(Scene::new("cutwork borer", View::Windows, |st, _| {
        st.doc.edit("Machine", |d| d.machine = Some("tajima".into()));
        st.set_machine_file(
            "tajima",
            emb_model::FileSettings {
                borer_needle: Some(15),
                ..Default::default()
            },
        );
        st.cutwork.open = true;
    }));
    // The kit on a machine with no borer, and a needle sequence with a stop.
    v.push(Scene::new("cutwork no borer", View::Windows, |st, _| {
        st.cutwork.borer = Some(true);
        st.cutwork.open = true;
    }));
    v.push(Scene::new("needles borer stop", View::Windows, |st, _| {
        st.doc.edit("Machine", |d| {
            d.machine = Some("tajima".into());
            let red = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let path = emb_geom::Path::ellipse(emb_geom::Point::ZERO, 3.0, 3.0);
            let params = emb_model::RunningParams::default();
            let hole = d.add_object(red, emb_model::ObjectKind::Running { path, params });
            d.make_borer(&[hole], 1.0);
        });
        let file = emb_model::FileSettings {
            borer_needle: Some(4),
            start_stop: true,
            ..Default::default()
        };
        st.set_machine_file("tajima", file);
        st.show_needles = true;
    }));
    v.push(Scene::new("machine files borer", View::Windows, |st, _| {
        st.doc.edit("Machine", |d| d.machine = Some("tajima".into()));
        st.set_machine_file(
            "tajima",
            emb_model::FileSettings {
                borer_needle: Some(15),
                borer_offset_mm: 12.0,
                ..Default::default()
            },
        );
        st.show_sew_times = true;
        st.unfold_machine_files = Some(true);
    }));
    // A hoop that turns by half a turn (ADR 0331): the editor, the canvas
    // and the preview.
    let turning = |st: &mut AppState| {
        let mut d = emb_cli::corpus::build("multi-hoop").unwrap_or_else(|| emb_model::Design::new("sample"));
        d.hooping = None;
        d.hoop.selection = emb_model::HoopSelection::Preset {
            id: "husqvarna_majestic_turn".into(),
        };
        st.doc = emb_model::Document::new(d);
        st.set_hooping_mode(true);
        st.fit_requested = true;
    };
    v.push(Scene::new("hoop that turns, form", View::Windows, |st, _| {
        let h = st.hoops.get("husqvarna_majestic_turn").cloned();
        st.hoop_windows.my_hoops = true;
        st.hoop_windows.form = h.map(|h| (h, None));
    }));
    v.push(Scene::new("hoop that turns", View::Screen, move |st, _| turning(st)));
    v.push(Scene::new("hoop that turns, preview", View::Windows, move |st, _| {
        turning(st);
        st.hoopings_ui.preview = true;
    }));
    // With the outlines of the design (ADR 0137).
    v.push(Scene::new("recognize objects with outlines", View::Windows, |st, _| {
        let svg = emb_render::svg::outlines(st.doc.design()).unwrap_or_default();
        let plan = st.plan_view().plan.clone();
        let d = emb_model::design_from_stitches(&plan.stitches, "sample");
        st.doc = emb_model::Document::new(d);
        st.select_all();
        st.open_recognize_objects();
        if let (Some(w), Ok(read)) = (
            st.recognize_dialog.as_mut(),
            emb_formats::svg::import_svg_vectors(svg.as_bytes()),
        ) {
            w.set_outlines("sample outlines.svg", crate::recognize_objects::outlines_of(&read));
        }
    }));
    v.push(Scene::new("stitch parts", View::Screen, |st, _| {
        st.stitch_tiles.sync = true;
        st.parts_view.on = true;
    }));
    v.push(Scene::new("surface checks", View::Screen, |st, _| {
        st.stitch_tiles.sync = true;
        st.show_through = true;
        st.show_high_thread = true;
    }));
    // A circular fill with a hole: its travel goes across rings that are
    // sewn (P22 Milestone 1, ADR 0167).
    v.push(Scene::new("travel that shows", View::Screen, |st, _| {
        use emb_geom::{BBox, Path, Point};
        use emb_model::{FillParams, FillPattern, ObjectKind, Rgb};
        st.doc.edit("Travel", |d| {
            let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
            for id in ids {
                d.remove_object(id);
            }
            let t = d.add_thread("Orange", Rgb(230, 120, 30));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(-25.0, -25.0), Point::new(25.0, 25.0))),
                    holes: vec![Path::rect(BBox::new(Point::new(-7.0, -7.0), Point::new(7.0, 7.0)))],
                    params: FillParams::default().with_pattern(FillPattern::Circular { center: None }),
                },
            );
        });
        st.show_travel = true;
    }));
    v.push(Scene::new("product photo", View::Windows, |st, _| {
        let data = crate::product_photo::tests::shirt_png();
        if st.set_product_picture(data, "shirt.png", 500.0).is_ok() {
            st.photo_editor.open = true;
        }
    }));
    let mut seen: Vec<Cmd> = Vec::new();
    for (cmd, tab, _) in crate::ribbon::all_commands() {
        if cmd.opens_dialog() || seen.contains(&cmd) {
            continue;
        }
        seen.push(cmd);
        v.push(Scene::new(format!("{tab:?} {cmd:?}"), View::Windows, move |st, ctx| {
            run_command(st, ctx, cmd);
        }));
    }
    v
}

/// A file name from the name of a scene.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// What the run found for one scene in one language.
#[derive(Debug, Default, Clone)]
struct Found {
    /// The files (a label and the path from the output folder).
    files: Vec<(String, String)>,
    /// The size of the windows together, in points.
    size: Option<Vec2>,
    /// The windows do not fit the small screen.
    too_large: bool,
    /// Texts that show only in part.
    cut: Vec<String>,
    /// Texts that the program made shorter.
    elided: Vec<String>,
    /// The error of a scene that did not draw.
    error: Option<String>,
}

/// Draws one scene in one language and writes its pictures to `out` (no
/// files if `out` is `None`).
fn draw_scene(studio: &mut Studio, scene: &Scene, lang: &str, out: Option<&Path>) -> Found {
    let mut app = EmbApp::for_test(base(lang));
    // The scenes of one language share the context: a menu that the scene
    // before opened (the File menu) must not show in this scene.
    egui::Popup::close_all(&studio.ctx);
    (scene.setup)(app.state(), &studio.ctx);
    let mut result = Found::default();
    let file = slug(&scene.name);
    let save = |picture: &Picture, folder: &str, label: String, name: String, result: &mut Found| {
        let Some(out) = out else { return };
        let path = format!("{folder}/{name}");
        match picture.save(&out.join(&path)) {
            Ok(()) => result.files.push((label, path)),
            Err(e) => result.error = Some(e),
        }
    };
    let found = |shot: &Shot, area: Rect, result: &mut Found| {
        for t in shot.texts.iter().filter(|t| t.rect.intersects(area)) {
            if t.elided {
                result.elided.push(t.text.clone());
            } else if t.cut() {
                result.cut.push(t.text.clone());
            }
        }
    };
    match scene.view {
        View::Screen => {
            for size in [SMALL, LARGE] {
                let shot = studio.shot(&mut app, size);
                let label = format!("{} × {}", size.x, size.y);
                let name = format!("{file}.{lang}.{}x{}.png", size.x, size.y);
                save(&shot.picture, "screens", label, name, &mut result);
                if size == SMALL {
                    found(&shot, Rect::from_min_size(Pos2::ZERO, size), &mut result);
                }
            }
        }
        View::Windows => {
            let shot = studio.shot(&mut app, SMALL);
            let Some(all) = shot.windows.iter().copied().reduce(Rect::union) else {
                return result;
            };
            let screen = Rect::from_min_size(Pos2::ZERO, SMALL);
            result.too_large = shot.windows.iter().any(|w| !screen.expand(0.5).contains_rect(*w));
            result.size = Some(all.size());
            found(&shot, all, &mut result);
            let picture = shot.picture.crop(all.expand(8.0).intersect(screen));
            let label = format!("{:.0} × {:.0}", all.width(), all.height());
            save(&picture, "windows", label, format!("{file}.{lang}.png"), &mut result);
        }
    }
    result
}

/// The phones of the tests, held upright: a narrow one and a usual one.
#[cfg(test)]
const PHONES: [Vec2; 2] = [Vec2::new(360.0, 740.0), Vec2::new(390.0, 844.0)];

/// What goes past the edges of the phone `phone` in the scene `scene`: the windows
/// and the texts that are cut at the right. With `out`, it writes the
/// picture of the screen.
#[cfg(test)]
fn past_a_phone(studio: &mut Studio, scene: &Scene, lang: &str, phone: Vec2, out: Option<&Path>) -> Vec<String> {
    let mut app = EmbApp::for_test(base(lang));
    egui::Popup::close_all(&studio.ctx);
    // (The windows do not keep the size of the scene before.)
    studio.ctx.memory_mut(|m| m.reset_areas());
    studio.ctx.data_mut(|d| d.clear());
    (scene.setup)(app.state(), &studio.ctx);
    let shot = studio.shot(&mut app, phone);
    if let Some(out) = out {
        let name = format!("{}.{lang}.{}.png", slug(&scene.name), phone.x);
        shot.picture.save(&out.join(name)).unwrap();
    }
    let screen = Rect::from_min_size(Pos2::ZERO, phone).expand(0.5);
    let mut found: Vec<String> = (shot.windows.iter())
        .filter(|w| !screen.contains_rect(**w))
        .map(|w| {
            format!(
                "window {:.0}..{:.0} x {:.0}..{:.0}",
                w.left(),
                w.right(),
                w.top(),
                w.bottom()
            )
        })
        .collect();
    let in_window = |t: &&Text| shot.windows.iter().any(|w| w.expand(1.0).contains_rect(t.clip));
    let cut = shot.texts.iter().filter(in_window).filter(|t| t.cut());
    found.extend(cut.map(|t| format!("text {:?}", t.text)));
    let scrolls = egui::Id::new(crate::kit::PHONE_SCROLLS);
    let scrolls: Option<(egui::Vec2b, Vec2)> = studio.ctx.data(|d| d.get_temp(scrolls));
    if let Some((on, over)) = scrolls.filter(|(on, _)| on.any()) {
        let part = |on: bool, name: &str, by: f32| if on { format!(" {name} {by:.0}") } else { String::new() };
        found.push(format!("scrolls{}{}", part(on.x, "x", over.x), part(on.y, "y", over.y)));
    }
    found
}

/// Draws each scene in each language. A scene that panics gets its error
/// in the result, and the other scenes go on.
fn draw_all(scenes: &[Scene], langs: &[&str], out: Option<&Path>) -> Vec<Vec<Found>> {
    let mut all: Vec<Vec<Found>> = scenes.iter().map(|_| Vec::new()).collect();
    for lang in langs {
        crate::i18n::set_language(lang);
        let mut studio = Studio::new();
        for (i, scene) in scenes.iter().enumerate() {
            let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                draw_scene(&mut studio, scene, lang, out)
            }));
            all[i].push(drawn.unwrap_or_else(|e| {
                // A frame that did not end leaves the context in a bad state.
                studio = Studio::new();
                let text = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_string()))
                    .unwrap_or_else(|| "a panic".into());
                Found {
                    error: Some(text),
                    ..Default::default()
                }
            }));
        }
    }
    crate::i18n::set_language("en");
    all
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The page that shows the pictures of each scene next to each other.
fn index_page(scenes: &[Scene], langs: &[&str], results: &[Vec<Found>]) -> String {
    let mut page = String::from(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>ShokujoDX: pictures of the windows</title>\n\
         <style>\nbody{font:14px sans-serif;background:#1e1e1e;color:#ddd;margin:16px}\n\
         .row{display:grid;gap:8px;margin-bottom:28px}\nimg{max-width:100%;border:1px solid #555}\n\
         figure{margin:0}\nfigcaption{color:#aaa;margin-top:2px}\na{color:#8cf}\n.note{color:#fa0}\n\
         .error{color:#f66}\n</style>\n<h1>ShokujoDX: pictures of the windows</h1>\n\
         <p>Each row is one screen or window in each language. See also <a href=\"report.txt\">report.txt</a>.</p>\n",
    );
    for view in [View::Screen, View::Windows] {
        page.push_str(if view == View::Screen {
            "<h2>Screens</h2>\n"
        } else {
            "<h2>Windows</h2>\n"
        });
        for (scene, row) in scenes.iter().zip(results).filter(|(s, _)| s.view == view) {
            if row.iter().all(|r| r.files.is_empty() && r.error.is_none()) {
                continue;
            }
            page.push_str(&format!(
                "<h3 id=\"{}\">{}</h3>\n<div class=\"row\" style=\"grid-template-columns:repeat({},1fr)\">\n",
                slug(&scene.name),
                escape(&scene.name),
                langs.len()
            ));
            for (lang, r) in langs.iter().zip(row) {
                page.push_str("<figure>");
                if let Some((_, first)) = r.files.first() {
                    page.push_str(&format!(
                        "<a href=\"{first}\"><img loading=\"lazy\" src=\"{first}\" alt=\"\"></a>"
                    ));
                }
                page.push_str(&format!("<figcaption>{lang}"));
                for (label, path) in &r.files {
                    page.push_str(&format!(" · <a href=\"{path}\">{}</a>", escape(label)));
                }
                let n = r.cut.len() + r.elided.len();
                if n > 0 {
                    page.push_str(&format!(" · <span class=\"note\">{n} texts do not fit</span>"));
                }
                if r.too_large {
                    page.push_str(" · <span class=\"note\">larger than the small screen</span>");
                }
                if let Some(e) = &r.error {
                    page.push_str(&format!(" · <span class=\"error\">{}</span>", escape(e)));
                }
                page.push_str("</figcaption></figure>\n");
            }
            page.push_str("</div>\n");
        }
    }
    page
}

/// The list of what the run found, as plain text.
fn report(scenes: &[Scene], langs: &[&str], results: &[Vec<Found>]) -> String {
    let mut errors = Vec::new();
    let mut large = Vec::new();
    let mut wide = Vec::new();
    let mut more = Vec::new();
    let mut all = Vec::new();
    for (scene, row) in scenes.iter().zip(results) {
        // The first language is English: the others are compared with it.
        let english = row.first();
        for (lang, r) in langs.iter().zip(row) {
            if let Some(e) = &r.error {
                errors.push(format!("{} [{lang}]: {e}", scene.name));
            }
            if r.too_large {
                let size = r.size.unwrap_or_default();
                large.push(format!("{} [{lang}]: {:.0} × {:.0}", scene.name, size.x, size.y));
            }
            if let (Some(size), Some(en)) = (r.size, english.and_then(|e| e.size))
                && size.x > en.x * 1.2 + 40.0
            {
                wide.push(format!(
                    "{} [{lang}]: {:.0} wide, {:.0} in English",
                    scene.name, size.x, en.x
                ));
            }
            let list = |texts: &[String], what: &str| -> Vec<String> {
                texts
                    .iter()
                    .map(|t| format!("    {what}: {}", t.replace('\n', " ")))
                    .collect()
            };
            let mut lines = list(&r.cut, "cut");
            lines.extend(list(&r.elided, "made shorter"));
            if lines.is_empty() {
                continue;
            }
            let block = format!("{} [{lang}]\n{}", scene.name, lines.join("\n"));
            let n_english = english.map_or(0, |e| e.cut.len() + e.elided.len());
            if lines.len() > n_english {
                more.push(block.clone());
            }
            all.push(block);
        }
    }
    let pictures: usize = results.iter().flatten().map(|r| r.files.len()).sum();
    let mut out = format!(
        "ShokujoDX: pictures of the windows\n{} scenes, {} languages, {pictures} pictures\n",
        scenes.len(),
        langs.len()
    );
    for (title, list) in [
        ("Errors (the test fails)", &errors),
        ("Windows that do not fit a screen of 1366 × 768", &large),
        ("Windows much wider than in English", &wide),
        ("Texts that do not fit: more than in English", &more),
        ("Texts that do not fit: all", &all),
    ] {
        out.push_str(&format!("\n== {title}: {}\n", list.len()));
        for line in list {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The folder for the pictures: `EMB_PICTURES_OUT`, or `target/window-pictures`.
/// The file with the hash of each picture of the last runs.
const HASHES: &str = "hashes.txt";

/// A hash of the bytes of a file (FNV-1a, the same in each run and on
/// each computer).
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Compares the pictures `files` (paths from `out`) with the hashes of
/// the runs before, and writes the new hashes (the hashes of pictures
/// that this run did not draw stay). Returns the pictures that are new
/// and the pictures that changed. So after a change of the program, only
/// these pictures need a look (the review of P17, lane 2).
fn changes(out: &Path, files: &[String]) -> (Vec<String>, Vec<String>) {
    let mut known: std::collections::BTreeMap<String, u64> = std::fs::read_to_string(out.join(HASHES))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (path, h) = l.rsplit_once('\t')?;
            Some((path.to_string(), u64::from_str_radix(h, 16).ok()?))
        })
        .collect();
    let (mut new, mut changed) = (Vec::new(), Vec::new());
    for path in files {
        let Ok(bytes) = std::fs::read(out.join(path)) else {
            continue;
        };
        let h = hash(&bytes);
        match known.insert(path.clone(), h) {
            None => new.push(path.clone()),
            Some(old) if old != h => changed.push(path.clone()),
            Some(_) => {}
        }
    }
    let text: String = known.iter().map(|(path, h)| format!("{path}\t{h:016x}\n")).collect();
    let _ = std::fs::write(out.join(HASHES), text);
    (new, changed)
}

fn out_dir() -> PathBuf {
    std::env::var_os("EMB_PICTURES_OUT").map_or_else(
        || {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("target")
                .join("window-pictures")
        },
        PathBuf::from,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the pictures of the help again with [`write_png`] where that
    /// makes a file smaller; each pixel stays the same (the test reads the
    /// new file and compares).
    ///
    /// ```text
    /// cargo test --release -p emb-app -- --ignored write_help_pictures_smaller --nocapture
    /// ```
    #[test]
    #[ignore = "writes the files of docs/help/pictures; run it by hand"]
    fn write_help_pictures_smaller() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/help/pictures");
        let mut files = Vec::new();
        let mut todo = vec![dir];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    todo.push(p);
                } else if p.extension().is_some_and(|x| x == "png") {
                    files.push(p);
                }
            }
        }
        let (mut before, mut after) = (0, 0);
        let tmp = std::env::temp_dir().join(format!("help picture {}.png", std::process::id()));
        for f in &files {
            let old = std::fs::read(f).unwrap();
            let image = image::load_from_memory(&old).unwrap().to_rgba8();
            write_png(&tmp, image.width(), image.height(), image.as_raw()).unwrap();
            let new = std::fs::read(&tmp).unwrap();
            let again = image::load_from_memory(&new).unwrap().to_rgba8();
            assert!(again == image, "{} changes", f.display());
            before += old.len();
            if new.len() < old.len() {
                std::fs::write(f, &new).unwrap();
                after += new.len();
            } else {
                after += old.len();
            }
        }
        std::fs::remove_file(&tmp).ok();
        println!("{} pictures: {before} bytes before, {after} bytes after", files.len());
        assert!(!files.is_empty());
    }

    /// The painter gives the colors that egui asks for: a plain area, an
    /// area with alpha over it, and text.
    #[test]
    fn the_painter_draws_areas_and_text() {
        let ctx = egui::Context::default();
        let mut painter = Painter::default();
        let size = Vec2::new(200.0, 100.0);
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(40.0)),
                    0.0,
                    Color32::RED,
                );
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::splat(40.0)),
                    0.0,
                    Color32::from_rgba_unmultiplied(0, 0, 255, 128),
                );
                p.text(
                    Pos2::new(100.0, 20.0),
                    egui::Align2::LEFT_TOP,
                    "Text",
                    egui::FontId::proportional(20.0),
                    Color32::WHITE,
                );
            });
            painter.set(&mut out.textures_delta);
            out.textures_delta.clear();
            shapes = std::mem::take(&mut out.shapes);
        }
        let primitives = ctx.tessellate(shapes, 1.0);
        let picture = painter.paint(&primitives, 1.0, [200, 100], Color32::BLACK);
        assert_eq!(picture.at(20, 20), [255, 0, 0, 255], "the plain area");
        assert_eq!(picture.at(150, 80), [0, 0, 0, 255], "the background");
        // Blue with half alpha over red, and over the background.
        let [r, g, b, _] = picture.at(40, 40);
        assert!(
            (120..=135).contains(&r) && g == 0 && (120..=135).contains(&b),
            "{r} {g} {b}"
        );
        let [r, _, b, _] = picture.at(60, 60);
        assert!(r == 0 && (120..=135).contains(&b), "{r} {b}");
        // The text has white pixels and pixels with a part of the white.
        let area = picture.crop(Rect::from_min_size(Pos2::new(100.0, 20.0), Vec2::new(60.0, 24.0)));
        let white = area.pixels.iter().filter(|p| p[0] > 240).count();
        let soft = area.pixels.iter().filter(|p| p[0] > 40 && p[0] < 220).count();
        assert!(white > 20 && soft > 20, "{white} white, {soft} soft");
        assert!(white < area.pixels.len() / 2);
    }

    /// Two triangles with the same edge paint each pixel one time.
    #[test]
    fn an_edge_of_two_triangles_is_painted_one_time() {
        let mut picture = Picture {
            width: 8,
            height: 8,
            pixels: vec![[0, 0, 0, 255]; 64],
        };
        let texture = Texture {
            size: [1, 1],
            pixels: vec![Color32::WHITE],
            linear: true,
            repeat: false,
        };
        let half = [0.5, 0.5, 0.5, 0.5];
        let c = |x: f32, y: f32| Corner {
            x,
            y,
            u: 0.5,
            v: 0.5,
            color: half,
        };
        // A square of 8 pixels, cut along the diagonal through pixel centers.
        triangle(
            &mut picture,
            [0, 0, 8, 8],
            [c(0.0, 0.0), c(8.0, 0.0), c(8.0, 8.0)],
            &texture,
        );
        triangle(
            &mut picture,
            [0, 0, 8, 8],
            [c(0.0, 0.0), c(8.0, 8.0), c(0.0, 8.0)],
            &texture,
        );
        assert!(picture.pixels.iter().all(|p| *p == [128, 128, 128, 255]));
    }

    #[test]
    fn a_text_that_goes_out_of_its_area_is_found() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(100.0, 14.0));
        let text = |clip: Rect| Text {
            text: "Stichlänge".into(),
            rect,
            clip,
            elided: false,
        };
        assert!(!text(rect.expand(2.0)).cut());
        assert!(text(Rect::from_min_max(Pos2::ZERO, Pos2::new(80.0, 40.0))).cut());
        // Scrolled up, or all of it outside: not a text that does not fit.
        assert!(!text(Rect::from_min_max(Pos2::new(0.0, 15.0), Pos2::new(80.0, 40.0))).cut());
        assert!(!text(Rect::from_min_max(Pos2::ZERO, Pos2::new(8.0, 40.0))).cut());
    }

    #[test]
    fn names_of_scenes_are_file_names() {
        assert_eq!(slug("Digitize Tool(Knife)"), "digitize-tool-knife");
        assert_eq!(slug("Help HelpTopic(\"whats-new\")"), "help-helptopic-whats-new");
        let all = scenes();
        let mut names: Vec<String> = all.iter().map(|s| slug(&s.name)).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "two scenes with the same file name");
        assert!(n > 100, "{n} scenes");
    }

    /// One screen and one window draw in English, with no files: the
    /// picture has the window, and its texts are found.
    #[test]
    fn a_screen_and_a_window_draw() {
        let all = scenes();
        let pick = |name: &str| all.iter().position(|s| s.name == name).unwrap();
        let mut studio = Studio::new();
        let mut app = EmbApp::for_test(base("en"));
        (all[pick("Help About")].setup)(app.state(), &studio.ctx);
        let shot = studio.shot(&mut app, SMALL);
        assert_eq!(shot.windows.len(), 1, "the About window");
        let window = shot.picture.crop(shot.windows[0]);
        assert!(window.width > 200 && window.height > 100);
        let mut colors: Vec<[u8; 4]> = window.pixels.clone();
        colors.sort_unstable();
        colors.dedup();
        assert!(colors.len() > 20, "the window has text: {} colors", colors.len());
        assert!(
            shot.texts
                .iter()
                .any(|t| t.text.contains("GNU General Public License") && shot.windows[0].contains_rect(t.rect))
        );
        let row = draw_all(&all[pick("ribbon Digitize")..=pick("ribbon Digitize")], &["en"], None);
        assert!(row[0][0].error.is_none() && row[0][0].files.is_empty());
    }

    /// Writes pictures of the picture lists of the patterns, the stamps and
    /// the borders (the lists open as menus, so no scene shows them):
    /// `cargo test --release -p emb-app -- --ignored write_list_pictures`.
    #[test]
    #[ignore = "writes pictures of the lists; run it by hand in a release build"]
    fn write_list_pictures() {
        use crate::item_pictures::{COLUMNS, FramePictures, border, cell, pattern, stamp};
        let dir = out_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let mut studio = Studio::new();
        let mut frames = FramePictures::default();
        let grid = |ui: &mut egui::Ui, n: usize, one: &mut dyn FnMut(&mut egui::Ui, usize)| {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::Grid::new("list").spacing([6.0, 6.0]).show(ui, |ui| {
                    for i in 0..n {
                        one(ui, i);
                        if i % COLUMNS == COLUMNS - 1 {
                            ui.end_row();
                        }
                    }
                });
            });
        };
        let patterns = emb_model::split::split_patterns();
        let stamps = emb_model::split::stamps();
        let borders = emb_model::decor::frames();
        let size = |n: usize| Vec2::new(390.0, 30.0 + 84.0 * n.div_ceil(COLUMNS) as f32);
        let picture = studio.paint(size(patterns.len()), |ui| {
            grid(ui, patterns.len(), &mut |ui, i| {
                let p = &patterns[i];
                cell(ui, i == 0, &p.name, |painter, rect, ink| {
                    pattern(painter, rect, p, 4.0, ink)
                });
            })
        });
        picture.save(&dir.join("list-patterns.png")).unwrap();
        let picture = studio.paint(size(stamps.len()), |ui| {
            grid(ui, stamps.len(), &mut |ui, i| {
                let s = &stamps[i];
                cell(ui, false, &s.name, |painter, rect, ink| stamp(painter, rect, s, ink));
            })
        });
        picture.save(&dir.join("list-stamps.png")).unwrap();
        let picture = studio.paint(size(borders.len()), |ui| {
            grid(ui, borders.len(), &mut |ui, i| {
                let lines = frames.make(&borders[i]);
                cell(ui, false, &borders[i].name, |painter, rect, ink| {
                    border(painter, rect, &lines, ink)
                });
            })
        });
        picture.save(&dir.join("list-borders.png")).unwrap();
    }

    #[test]
    fn the_pictures_that_changed_are_found() {
        let dir = std::env::temp_dir().join(format!("emb-picture-hashes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("windows")).unwrap();
        let file = |name: &str, bytes: &[u8]| std::fs::write(dir.join(name), bytes).unwrap();
        file("windows/a.png", b"one");
        file("windows/b.png", b"two");
        let all = vec!["windows/a.png".to_string(), "windows/b.png".to_string()];
        // The first run: all pictures are new.
        assert_eq!(changes(&dir, &all), (all.clone(), vec![]));
        // The same pictures again: no change.
        assert_eq!(changes(&dir, &all), (vec![], vec![]));
        // One picture changed. A run of a part of the pictures keeps the
        // hashes of the others.
        file("windows/b.png", b"three");
        assert_eq!(changes(&dir, &all[1..]), (vec![], vec![all[1].clone()]));
        file("windows/a.png", b"four");
        assert_eq!(changes(&dir, &all), (vec![], vec![all[0].clone()]));
        // A picture that is not there is not counted.
        assert_eq!(changes(&dir, &["windows/none.png".to_string()]), (vec![], vec![]));
        assert_ne!(hash(b"one"), hash(b"two"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The pictures of all windows in all languages. Run it by hand in a
    /// release build (see the top of this file).
    #[test]
    #[ignore = "writes the pictures of all windows; run it by hand in a release build"]
    fn write_window_pictures() {
        let out = out_dir();
        // `EMB_PICTURES_ONLY=word`: only the scenes with the word in their
        // name; `EMB_PICTURES_LANGS=en,ja`: only these languages.
        let only = std::env::var("EMB_PICTURES_ONLY").unwrap_or_default().to_lowercase();
        let wanted = std::env::var("EMB_PICTURES_LANGS").unwrap_or_default();
        let all: Vec<Scene> = scenes()
            .into_iter()
            .filter(|s| s.name.to_lowercase().contains(&only))
            .collect();
        // English first: the report compares the other languages with it.
        let langs: Vec<&str> = std::iter::once("en")
            .chain(crate::i18n::languages().iter().map(|l| l.code.as_str()))
            .filter(|l| wanted.is_empty() || wanted.split(',').any(|w| w == *l))
            .collect();
        for folder in ["screens", "windows"] {
            let dir = out.join(folder);
            // A run of all scenes starts with empty folders.
            if only.is_empty() && wanted.is_empty() {
                let _ = std::fs::remove_dir_all(&dir);
            }
            std::fs::create_dir_all(&dir).unwrap();
        }
        let start = std::time::Instant::now();
        let results = draw_all(&all, &langs, Some(&out));
        std::fs::write(out.join("index.html"), index_page(&all, &langs, &results)).unwrap();
        let mut text = report(&all, &langs, &results);
        // The pictures that are not the pictures of the run before.
        let files: Vec<String> = results
            .iter()
            .flatten()
            .flat_map(|r| r.files.iter().map(|(_, path)| path.clone()))
            .collect();
        let (new, changed) = changes(&out, &files);
        let list = |title: &str, paths: &[String]| {
            let mut s = format!("== {title}: {}\n", paths.len());
            for p in paths {
                s.push_str(&format!("{p}\n"));
            }
            s
        };
        std::fs::write(
            out.join("changed.txt"),
            format!(
                "{}\n{}",
                list("Pictures that changed since the run before", &changed),
                list("New pictures", &new)
            ),
        )
        .unwrap();
        text = format!(
            "== Pictures that changed since the run before: {} (new: {}; see changed.txt)\n\n{text}",
            changed.len(),
            new.len()
        );
        std::fs::write(out.join("report.txt"), &text).unwrap();
        let end = text.find("\n== Texts that do not fit: all").unwrap_or(text.len());
        println!("{}", &text[..end]);
        println!(
            "{:.0} s. Open {}",
            start.elapsed().as_secs_f64(),
            out.join("index.html").display()
        );
        let errors: Vec<&Found> = results.iter().flatten().filter(|r| r.error.is_some()).collect();
        assert!(
            errors.is_empty(),
            "{} scenes gave an error (see report.txt)",
            errors.len()
        );
    }

    /// [`past_a_phone`] of the scenes with `only` in their name, on some
    /// threads.
    fn on_phones(lang: &str, only: &str, phone: Vec2, out: Option<&Path>) -> Vec<String> {
        const JOBS: usize = 10;
        std::thread::scope(|s| {
            let run = |job| {
                move || {
                    crate::i18n::set_language(lang);
                    let (mut studio, mut lines) = (Studio::new(), Vec::new());
                    let all = scenes().into_iter().filter(|s| s.name.to_lowercase().contains(only));
                    for scene in all.skip(job).step_by(JOBS) {
                        let found = past_a_phone(&mut studio, &scene, lang, phone, out);
                        if !found.is_empty() {
                            lines.push(format!("{} {lang} | {} | {}", phone.x, scene.name, found.join(" | ")));
                        }
                    }
                    lines
                }
            };
            let jobs: Vec<_> = (0..JOBS).map(|job| s.spawn(run(job))).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        })
    }

    /// Each window fits on a phone that is held upright: no part of it is
    /// past the edge of the screen, and it does not scroll to the side. (A
    /// long window scrolls up and down.)
    #[test]
    fn each_window_fits_a_phone() {
        for lang in ["en", "de"] {
            // (English on the usual phone, and the long words of German on
            // the narrow one.)
            let phone = PHONES[usize::from(lang == "en")];
            let mut bad = on_phones(lang, "", phone, None);
            bad.retain(|l| l.contains("| window ") || l.contains("scrolls x"));
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
        // The list of the styles of a font is not cut at the edge.
        let cut = on_phones("en", "kerning window styles", PHONES[1], None);
        assert!(
            !cut.iter().any(|l| l.contains("Bold") || l.contains("letters")),
            "{cut:?}"
        );
    }

    /// The windows on a phone. `EMB_PICTURES_ONLY` and `EMB_PICTURES_LANGS`
    /// make a part of them.
    #[test]
    #[ignore = "writes the pictures of all windows on a phone; run it by hand in a release build"]
    fn write_phone_pictures() {
        let out = out_dir().join("phone");
        std::fs::create_dir_all(&out).unwrap();
        let only = std::env::var("EMB_PICTURES_ONLY").unwrap_or_default().to_lowercase();
        let langs = std::env::var("EMB_PICTURES_LANGS").unwrap_or("en".into());
        let mut text = String::new();
        for lang in langs.split(',') {
            for phone in PHONES {
                text.push_str(&on_phones(lang, &only, phone, Some(&out)).join("\n"));
                text.push('\n');
            }
        }
        crate::i18n::set_language("en");
        std::fs::write(out.join("report.txt"), &text).unwrap();
        println!("{text}{} scenes. {}", text.lines().count(), out.display());
    }
}
