//! The trial of the 3D view on the graphics card (P35 Milestone 1, ADR 0370).
//!
//! `ShokujoDX --card-view[=<design file>]` opens a window of its own with the
//! view of today on the left and the view of the graphics card on the right:
//! the same design, the same place and the same light. It reads and writes no
//! settings and changes no design. The rest of the program does not use this
//! module: the 3D view of the program is the same as before, and a computer
//! with no graphics card does not need it.
//!
//! The texts are in English only: the window is for the owner, not for the
//! users.

#[cfg(test)]
mod bench;
mod draw;

use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, Shape, TextureId};
use eframe::egui_wgpu::{RenderState, wgpu};
use emb_geom::{BBox, Point};
use emb_model::{Design, Rgb};
use emb_render::fabric::{FabricLook, Ground, Weave};
use emb_render::surface::{DETAIL_PX_PER_MM, Laid, Surface};
use emb_render::thread3d::Lighting;
use emb_render::tilt::{Camera, MAX_LIFT, MAX_TILT_DEG, Relief};

use crate::canvas::CanvasView;
use crate::startup::Renderer;
use crate::stitch_tiles::{Scene, TileCache};
use draw::{Card, FabricLight, Lit, Shot, Stitches};

/// The numbers of stitches of the synthetic designs.
const STRESS: [usize; 3] = [10_000, 100_000, 800_000];
/// The fabric of the synthetic designs, and of designs with no fabric color.
const COTTON: Rgb = Rgb(238, 234, 226);
/// The view moved this recently: the tilt view of today has half the pixels.
const MOVING: Duration = Duration::from_millis(180);
/// A picture of the card that takes longer than this is slow, ms.
const SLOW_MS: f64 = 40.0;
/// The most pixels of the heights of the tilt view of the card.
const RELIEF_PIXELS: f64 = 16.0e6;

/// The design file of the arguments: `Some(None)` for `--card-view`,
/// `Some(Some(file))` for `--card-view=<file>`.
pub fn wanted(args: &[String]) -> Option<Option<PathBuf>> {
    args.iter().find_map(|a| match a.strip_prefix("--card-view") {
        Some("") => Some(None),
        Some(rest) => rest.strip_prefix('=').map(|f| Some(PathBuf::from(f))),
        None => None,
    })
}

/// What the window shows.
#[derive(Debug, Clone, PartialEq)]
enum Source {
    File(PathBuf),
    Sample(&'static str),
    Stress(usize),
}

impl Source {
    fn name(&self) -> String {
        match self {
            Source::File(p) => p
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            Source::Sample(name) => format!("Sample: {name}"),
            Source::Stress(n) => format!("{n} stitches"),
        }
    }
}

/// A design that the window shows.
struct Loaded {
    design: Design,
    plan: Arc<emb_stitch::StitchPlan>,
    laid: Arc<Laid>,
    ground: Ground,
    fabric: Option<(Rgb, FabricLook)>,
    lay_ms: f64,
}

fn load(source: &Source) -> Result<Loaded, String> {
    let design = match source {
        Source::File(p) => emb_model::project::load(p).map_err(|e| e.to_string())?,
        Source::Sample(name) => crate::samples::design(name).ok_or("no such sample")?,
        Source::Stress(_) => Design::new("card view"),
    };
    let plan = match source {
        Source::Stress(n) => crate::stitch_tiles::stress_plan(*n),
        _ => emb_stitch::build_plan(&design, &Default::default(), &mut Default::default()),
    };
    let stress = matches!(source, Source::Stress(_));
    let preset = emb_model::FabricCatalog::builtin().of(&design);
    let ground = Ground::of(&preset, &design);
    let fabric = if stress {
        Some((COTTON, FabricLook::new(Weave::Plain)))
    } else {
        // (Cotton in place of no color, so the light of the fabric shows.)
        (!preset.is_lace()).then(|| (design.background.unwrap_or(COTTON), FabricLook::of(&preset, &design)))
    };
    let t = Instant::now();
    let marks = emb_render::strand::marks(&design, plan.spans.iter().map(|s| (s.object, s.records.clone())));
    // In the coordinates of the canvas, as the lay of the tiles.
    let back = design.from_hoop_transform();
    let strands: Vec<_> = emb_render::strand::strands(&plan.stitches, &marks)
        .into_iter()
        .map(|s| emb_render::strand::Strand {
            a: back.apply(s.a),
            b: back.apply(s.b),
            ..s
        })
        .collect();
    let pieces: Vec<_> = emb_render::strand::pieces(&design)
        .iter()
        .map(|p| p.transformed(&back))
        .collect();
    let laid = emb_render::surface::lay(&strands, &pieces);
    Ok(Loaded {
        design,
        plan: Arc::new(plan),
        laid: Arc::new(laid),
        ground,
        fabric,
        lay_ms: t.elapsed().as_secs_f64() * 1000.0,
    })
}

/// A picture of the card that egui shows.
struct Shown {
    shot: Shot,
    id: TextureId,
}

/// The side of the graphics card.
struct New {
    state: RenderState,
    card: Result<Card, String>,
    /// The stitches on the card, or why they are not there (a design that is
    /// too large). The next design gets its own answer.
    stitches: Option<Result<Stitches, String>>,
    /// The light of the fabric, and the light that it was made for.
    fabric: Option<(String, FabricLight)>,
    /// The last full picture of the tilt view took longer than
    /// [`SLOW_MS`]: it has less detail while the view moves.
    slow: bool,
    shown: Option<Shown>,
    /// The view of the last picture, and the light and the place of `lit`.
    key: String,
    lit_key: String,
    lit: Option<Lit>,
    ms: f64,
}

/// The side of today.
#[derive(Default)]
struct Old {
    tiles: TileCache,
    fabric: Option<(String, egui::TextureHandle)>,
    surface: Option<(String, Arc<Surface>)>,
    job: Option<mpsc::Receiver<(String, Surface)>>,
    relief: Option<(String, Relief)>,
    picture: Option<(String, egui::TextureHandle)>,
    ms: f64,
}

struct Window {
    sources: Vec<Source>,
    source: usize,
    /// The number of the design (the tile cache keeps designs apart).
    doc: u64,
    job: Option<mpsc::Receiver<Result<Loaded, String>>>,
    loaded: Option<Loaded>,
    error: Option<String>,
    adapter: String,
    light: Lighting,
    fabric: bool,
    tilt: bool,
    /// The design turns by itself.
    orbit: bool,
    view: CanvasView,
    camera: Camera,
    fit: bool,
    moved: Option<Instant>,
    last: Instant,
    old: Old,
    new: Option<New>,
}

/// Opens the window of the trial with `renderer` (see the module text).
pub fn run(renderer: Renderer, file: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ShokujoDX: the 3D view on the graphics card (trial)")
            .with_inner_size([1600.0, 860.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: renderer.wgpu(),
        // This window keeps nothing.
        persist_window: false,
        ..Default::default()
    };
    let mut sources: Vec<Source> = file.into_iter().map(Source::File).collect();
    sources.push(Source::Sample("club-crest"));
    let others = crate::samples::SAMPLES
        .iter()
        .map(|s| s.0)
        .filter(|s| *s != "club-crest");
    sources.extend(others.map(Source::Sample));
    sources.extend(STRESS.map(Source::Stress));
    eframe::run_native(
        "emb-app-card-view",
        options,
        Box::new(|cc| {
            let new = cc.wgpu_render_state.clone().map(|state| New {
                card: Card::new(&state.device, &state.queue),
                state,
                stitches: None,
                fabric: None,
                slow: false,
                shown: None,
                key: String::new(),
                lit_key: String::new(),
                lit: None,
                ms: 0.0,
            });
            let adapter = new.as_ref().map_or_else(String::new, |n| {
                let i = n.state.adapter.get_info();
                format!("{} ({:?})", i.name, i.backend)
            });
            let mut window = Window {
                sources,
                source: 0,
                doc: 0,
                job: None,
                loaded: None,
                error: None,
                adapter,
                light: Lighting::default(),
                fabric: true,
                tilt: false,
                orbit: false,
                view: CanvasView::default(),
                camera: Camera::default(),
                fit: true,
                moved: None,
                last: Instant::now(),
                old: Old::default(),
                new,
            };
            window.start(&cc.egui_ctx);
            Ok(Box::new(window))
        }),
    )
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.take(&ctx);
        egui::Panel::top("card view controls").show(ui, |ui| self.controls(ui));
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let all = ui.available_rect_before_wrap();
            let gap = 4.0;
            let w = (all.width() - gap) / 2.0;
            let left = Rect::from_min_size(all.min, egui::vec2(w, all.height()));
            let right = left.translate(egui::vec2(w + gap, 0.0));
            if self.loaded.is_none() {
                let text = self.error.clone().unwrap_or_else(|| "Laying the stitches…".into());
                label(ui, all.center_top() + egui::vec2(0.0, 40.0), &text);
                return;
            }
            self.input(ui, left, right);
            self.draw(ui, left, right);
        });
        let step = self.last.elapsed().as_secs_f64().min(0.1);
        self.last = Instant::now();
        if self.orbit && self.tilt {
            self.camera.turn_deg = (self.camera.turn_deg + 30.0 * step + 180.0).rem_euclid(360.0) - 180.0;
            self.moved = Some(Instant::now());
            ctx.request_repaint();
        } else if self.moved.is_some_and(|m| m.elapsed() < 2 * MOVING) {
            ctx.request_repaint();
        }
    }
}

fn label(ui: &egui::Ui, at: Pos2, text: &str) {
    let p = ui.painter();
    let g = p.layout_no_wrap(text.into(), egui::FontId::proportional(14.0), Color32::WHITE);
    let r = Rect::from_min_size(at - egui::vec2(g.size().x / 2.0, 0.0), g.size());
    p.rect_filled(r.expand(5.0), 4.0, Color32::from_black_alpha(170));
    p.galley(r.min, g, Color32::WHITE);
}

impl Window {
    /// Starts to load and to lay the design of the list.
    fn start(&mut self, ctx: &egui::Context) {
        let source = self.sources[self.source].clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(load(&source));
            ctx.request_repaint();
        });
        self.job = Some(rx);
        self.loaded = None;
        self.error = None;
    }

    /// Takes a design that is laid and puts it on the card.
    fn take(&mut self, ctx: &egui::Context) {
        let Some(done) = self.job.as_ref().and_then(|j| j.try_recv().ok()) else {
            return;
        };
        self.job = None;
        self.doc += 1;
        self.fit = true;
        self.old = Old::default();
        match done {
            Err(e) => self.error = Some(e),
            Ok(l) => {
                if let Some(New {
                    card,
                    stitches,
                    fabric,
                    lit,
                    key,
                    lit_key,
                    ..
                }) = &mut self.new
                {
                    (*stitches, *fabric, *lit) = (None, None, None);
                    key.clear();
                    lit_key.clear();
                    if let Ok(c) = card {
                        *stitches = Some(c.stitches(&l.laid, Some(&l.ground)));
                    }
                }
                self.loaded = Some(l);
            }
        }
        ctx.request_repaint();
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let before = self.source;
            egui::ComboBox::from_id_salt("card view design")
                .selected_text(self.sources[self.source].name())
                .show_ui(ui, |ui| {
                    for (i, s) in self.sources.iter().enumerate() {
                        ui.selectable_value(&mut self.source, i, s.name());
                    }
                });
            if self.source != before {
                self.start(ui.ctx());
            }
            ui.checkbox(&mut self.tilt, "Tilt");
            ui.add_enabled(self.tilt, egui::Checkbox::new(&mut self.orbit, "Turn by itself"));
            if ui.button("Fit").clicked() {
                self.fit = true;
            }
            ui.checkbox(&mut self.fabric, "Fabric");
            ui.checkbox(&mut self.light.shadows, "Shadows");
            ui.checkbox(&mut self.light.two, "Two lights");
            ui.add(crate::workspace::slider(&mut self.light.azimuth_deg, 0.0..=360.0).text("Light from"));
            ui.add(crate::workspace::slider(&mut self.light.elevation_deg, 5.0..=90.0).text("Light height"));
            if self.tilt {
                ui.add(crate::workspace::slider(&mut self.camera.tilt_deg, 0.0..=MAX_TILT_DEG).text("Tilt"));
                ui.add(crate::workspace::slider(&mut self.camera.lift, 1.0..=MAX_LIFT).text("Heights"));
            }
            ui.label(&self.adapter);
            ui.label(self.memory());
        });
    }

    /// The memory of the two views: the tiles (and the surfaces of the tilt
    /// view), and the data and the textures on the card.
    fn memory(&self) -> String {
        let old = self.old.tiles.bytes() + self.old.surface.as_ref().map_or(0, |s| s.1.bytes());
        let new = self.new.as_ref().map_or(0, |n| {
            n.card.as_ref().map_or(0, Card::block_bytes)
                + n.stitches.as_ref().and_then(|s| s.as_ref().ok()).map_or(0, |s| s.bytes)
                + n.fabric.as_ref().map_or(0, |f| f.1.bytes)
                + n.lit.as_ref().map_or(0, |l| l.bytes)
        });
        format!("Memory: today {} MB, card {} MB", old >> 20, new >> 20)
    }

    /// Drags and the wheel, on each of the two views, move both.
    fn input(&mut self, ui: &egui::Ui, left: Rect, right: Rect) {
        for (k, rect) in [left, right].into_iter().enumerate() {
            let r = ui.interact(rect, ui.id().with(("card view", k)), egui::Sense::click_and_drag());
            let d = r.drag_delta();
            let turn = self.tilt && r.dragged_by(egui::PointerButton::Primary);
            if turn {
                let c = &mut self.camera;
                c.turn_deg = (c.turn_deg - f64::from(d.x) * 0.4 + 180.0).rem_euclid(360.0) - 180.0;
                c.tilt_deg = (c.tilt_deg + f64::from(d.y) * 0.3).clamp(0.0, MAX_TILT_DEG);
            } else if r.dragged() && self.tilt {
                let c = &mut self.camera;
                let (st, ct) = emb_geom::math::sin_cos_deg(c.turn_deg);
                let (_, cv) = emb_geom::math::sin_cos_deg(c.tilt_deg);
                let (sx, sy) = (f64::from(d.x) / c.px_per_mm, f64::from(d.y) / c.px_per_mm / cv.max(0.2));
                c.center = Point::new(c.center.x - sx * ct + sy * st, c.center.y - sx * st - sy * ct);
            } else if r.dragged() {
                self.view.pan_by(d);
            }
            let mut moved = r.dragged();
            if r.hovered() {
                let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                let f = f64::from(pinch) * (f64::from(scroll) * 0.0015).exp();
                if f != 1.0 {
                    moved = true;
                    if self.tilt {
                        self.camera.px_per_mm = (self.camera.px_per_mm * f).clamp(0.05, 200.0);
                    } else if let Some(at) = r.hover_pos() {
                        self.view.zoom_at(rect, at, f);
                    }
                }
            }
            if r.double_clicked() {
                self.fit = true;
            }
            if moved {
                self.moved = Some(Instant::now());
            }
        }
    }

    fn draw(&mut self, ui: &egui::Ui, left: Rect, right: Rect) {
        let Some(l) = &self.loaded else { return };
        if std::mem::take(&mut self.fit) {
            let b = l.laid.bounds();
            self.view.fit(left, b);
            self.camera.center = b.center();
            self.camera.px_per_mm =
                f64::from(left.width().min(left.height())) * 0.8 / b.width().max(b.height()).max(1.0);
        }
        let back = Color32::from_gray(if ui.visuals().dark_mode { 32 } else { 248 });
        ui.painter().rect_filled(left.union(right), 0.0, back);
        let (old_ms, new) = if self.tilt {
            (self.old_tilt(ui, left, back), self.new_tilt(ui, right, back))
        } else {
            self.draw_fabric(ui, left);
            self.draw_fabric(ui, right);
            (self.old_flat(ui, left), self.new_flat(ui, right))
        };
        let Some(l) = &self.loaded else { return };
        let stitches = l.plan.stitches.stitch_count();
        let at = |r: Rect| r.center_top() + egui::vec2(0.0, 8.0);
        label(
            ui,
            at(left),
            &format!("Today: {old_ms:.1} ms ({stitches} stitches, lay {:.0} ms)", l.lay_ms),
        );
        let text = match new {
            Ok(ms) => format!("Graphics card: {ms:.1} ms for a picture"),
            Err(e) => format!("Graphics card: {e}"),
        };
        label(ui, at(right), &text);
    }

    /// The fabric under both views, as the canvas draws it.
    fn draw_fabric(&mut self, ui: &egui::Ui, rect: Rect) {
        let Some((color, look)) = self.loaded.as_ref().and_then(|l| l.fabric.clone()) else {
            return;
        };
        let p = ui.painter().with_clip_rect(rect);
        if !self.fabric {
            p.rect_filled(rect, 0.0, crate::canvas::color32(color));
            return;
        }
        let fabric = look.fabric();
        let ppm = self.view.scale() * f64::from(ui.ctx().pixels_per_point());
        let level = emb_render::fabric::level_for(fabric.repeat.0, ppm);
        let key = format!("{} {level} {:?}", self.doc, self.light);
        if self.old.fabric.as_ref().is_none_or(|f| f.0 != key) {
            let pic = fabric.shade(&self.light).picture(level, color, look.mix);
            let image = egui::ColorImage::from_rgba_unmultiplied([pic.width as usize, pic.height as usize], &pic.rgba);
            let t = crate::resources::load_texture(
                ui.ctx(),
                "card-view-fabric",
                image,
                egui::TextureOptions::LINEAR_REPEAT,
            );
            self.old.fabric = Some((key, t));
        }
        if let Some((_, t)) = &self.old.fabric {
            let n = emb_render::fabric::SPAN as f64;
            let b = self.view.visible(rect);
            let uv = |q: Point| {
                Pos2::new(
                    (q.x / (fabric.repeat.0 * n)) as f32,
                    (q.y / (fabric.repeat.1 * n)) as f32,
                )
            };
            p.image(t.id(), rect, Rect::from_min_max(uv(b.min), uv(b.max)), Color32::WHITE);
        }
    }

    /// The canvas of today: the tiles.
    fn old_flat(&mut self, ui: &egui::Ui, rect: Rect) -> f64 {
        let Some(l) = &self.loaded else { return 0.0 };
        let filter = crate::viewing::ViewFilter::default();
        let scene = Scene {
            doc: self.doc,
            state: 1,
            plan: &l.plan,
            design: &l.design,
            lighting: self.light,
            ground: Some(l.ground.clone()),
            filter: &filter,
            cursor: None,
            moving: &[],
            lead: false,
        };
        let t = Instant::now();
        let frame = self.old.tiles.draw(ui.ctx(), rect, &self.view, &scene);
        if let Some(f) = frame {
            ui.painter().with_clip_rect(rect).extend(f.shapes);
            if !f.complete {
                label(ui, rect.center(), "Making the tiles…");
                ui.ctx().request_repaint();
            }
        } else {
            label(ui, rect.center(), "Laying the stitches…");
            ui.ctx().request_repaint();
        }
        self.old.ms = ms_since(t);
        self.old.ms
    }

    /// The tilt view of today (as `tilt::view`): a surface made one time, the
    /// light of the room for each turn, and the projection.
    fn old_tilt(&mut self, ui: &egui::Ui, rect: Rect, back: Color32) -> f64 {
        let Some(l) = &self.loaded else { return 0.0 };
        let ctx = ui.ctx();
        let ppp = f64::from(ctx.pixels_per_point());
        let (w, h) = (f64::from(rect.width()) * ppp, f64::from(rect.height()) * ppp);
        let cam = Camera {
            px_per_mm: self.camera.px_per_mm * ppp,
            ..self.camera
        };
        let old = &mut self.old;
        if let Some((k, s)) = old.job.as_ref().and_then(|j| j.try_recv().ok()) {
            old.surface = Some((k, Arc::new(s)));
            old.job = None;
        }
        let Some((area, ppm)) = crate::tilt::wanted(l.laid.bounds(), &cam, w, h) else {
            return 0.0;
        };
        let key = format!("{} {area:?} {ppm} {:?}", self.doc, self.light);
        if old.job.is_none() && old.surface.as_ref().is_none_or(|s| s.0 != key) {
            let (tx, rx) = mpsc::channel();
            let (laid, light, ground, ctx) = (l.laid.clone(), self.light, l.ground.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send((key, laid.surface_on(area, ppm, &light, Some(&ground))));
                ctx.request_repaint();
            });
            old.job = Some(rx);
        }
        let Some((surface_key, surface)) = &old.surface else {
            label(ui, rect.center(), "Making the surface…");
            return 0.0;
        };
        let turned = self.light.turned(self.camera.turn_deg);
        let fabric = l.fabric.clone().filter(|_| self.fabric);
        let t = Instant::now();
        let relief_key = format!("{surface_key} {turned:?} {}", self.fabric);
        if old.relief.as_ref().is_none_or(|r| r.0 != relief_key) {
            old.relief = Some((relief_key.clone(), Relief::of(surface, &turned, fabric)));
        }
        let Some((_, relief)) = &old.relief else { return 0.0 };
        let f = if self.moved.is_some_and(|m| m.elapsed() < MOVING) {
            0.5
        } else {
            1.0
        };
        let (pw, ph) = ((w * f).round().max(1.0) as u32, (h * f).round().max(1.0) as u32);
        let key = format!("{relief_key} {cam:?} {pw} {ph}");
        if old.picture.as_ref().is_none_or(|p| p.0 != key) {
            let cam = Camera {
                px_per_mm: cam.px_per_mm * f,
                ..cam
            };
            let pic = emb_render::tilt::project(relief, &cam, pw, ph, back.to_array());
            let image = egui::ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &pic.rgba);
            let texture = crate::resources::load_texture(ctx, "card-view-tilt", image, egui::TextureOptions::LINEAR);
            old.picture = Some((key, texture));
            old.ms = ms_since(t);
        }
        if let Some((_, t)) = &old.picture {
            ui.painter().image(t.id(), rect, FULL, Color32::WHITE);
        }
        old.ms
    }

    fn new_flat(&mut self, ui: &egui::Ui, rect: Rect) -> Result<f64, String> {
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let ppm = self.view.scale() * ppp;
        let corner = self.view.to_mm(rect, rect.min);
        let size = pixels(rect, ppp);
        let key = format!("{:?} {ppm} {corner:?} {size:?}", self.light);
        let light = self.light;
        self.new_picture(ui, rect, size, key, |new, card, s, shot| {
            let lit = card.light(s, &light, corner, ppm, size.0, size.1, DETAIL_PX_PER_MM);
            card.overlay(s, &light, &lit, shot);
            new.0.clear();
            *new.1 = Some(lit);
        })
    }

    fn new_tilt(&mut self, ui: &egui::Ui, rect: Rect, back: Color32) -> Result<f64, String> {
        let Some(l) = &self.loaded else { return Ok(0.0) };
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let size = pixels(rect, ppp);
        let cam = Camera {
            px_per_mm: self.camera.px_per_mm * ppp,
            ..self.camera
        };
        let turned = self.light.turned(self.camera.turn_deg);
        // The light of the fabric is for all directions of the light.
        if let Some(New {
            card: Ok(card), fabric, ..
        }) = &mut self.new
            && let Some((c, f)) = &l.fabric
        {
            let light = Lighting {
                azimuth_deg: 0.0,
                ..self.light
            };
            let key = format!("{light:?}");
            if fabric.as_ref().is_none_or(|f| f.0 != key) {
                *fabric = Some((key, card.fabric_light(f, *c, &light)));
            }
        }
        let quick = self.new.as_ref().is_some_and(|n| n.slow) && self.moved.is_some_and(|m| m.elapsed() < MOVING);
        // (No picture where the view does not meet the design.)
        let Some((area, ppm)) = relief_area(l.laid.bounds(), &cam, size) else {
            return Ok(0.0);
        };
        let (ppm, detail, rays) = if quick {
            (ppm / 2.0, ppm / 2.0, 1)
        } else {
            (ppm, DETAIL_PX_PER_MM, 4)
        };
        let with_fabric = self.fabric;
        let key = format!(
            "tilt {turned:?} {cam:?} {size:?} {with_fabric} {back:?} {quick} {:?}",
            self.light
        );
        let ms = self.new_picture(ui, rect, size, key, |(lit_key, lit, fabric), card, s, shot| {
            let key = format!("{turned:?} {area:?} {ppm}");
            if *lit_key != key {
                let (w, h) = ((area.width() * ppm).ceil() as u32, (area.height() * ppm).ceil() as u32);
                *lit = Some(card.light(s, &turned, area.min, ppm, w, h, detail));
                *lit_key = key;
            }
            if let Some(lit) = lit {
                let fabric = fabric.filter(|_| with_fabric);
                let back = [back.r(), back.g(), back.b()];
                card.tilt(s, lit, fabric, &turned, &cam, back, rays, shot);
            }
        });
        if let (false, Ok(ms), Some(new)) = (quick, &ms, &mut self.new) {
            new.slow = *ms > SLOW_MS;
        }
        ms
    }

    /// Makes the picture of the card with `make` if the view (`key`) changed,
    /// and shows it. Gives the time of the last picture, ms (until the card
    /// has made it).
    fn new_picture(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        (w, h): (u32, u32),
        key: String,
        make: impl FnOnce((&mut String, &mut Option<Lit>, Option<&FabricLight>), &Card, &Stitches, &Shot),
    ) -> Result<f64, String> {
        let Some(new) = &mut self.new else {
            return Err("no graphics library".into());
        };
        let card = new.card.as_ref().map_err(Clone::clone)?;
        let Some(s) = &new.stitches else { return Ok(0.0) };
        let s = s.as_ref().map_err(Clone::clone)?;
        let fits = |x: &Shown| (x.shot.texture.width(), x.shot.texture.height()) == (w, h);
        if !new.shown.as_ref().is_some_and(fits) {
            let shot = card.shot(w, h);
            let mut renderer = new.state.renderer.write();
            let id = match &new.shown {
                Some(old) => {
                    renderer.update_egui_texture_from_wgpu_texture(
                        &new.state.device,
                        &shot.view,
                        wgpu::FilterMode::Linear,
                        old.id,
                    );
                    old.id
                }
                None => renderer.register_native_texture(&new.state.device, &shot.view, wgpu::FilterMode::Linear),
            };
            new.shown = Some(Shown { shot, id });
            new.key.clear();
        }
        let Some(shown) = &new.shown else { return Ok(0.0) };
        if new.key != key {
            let t = Instant::now();
            make(
                (&mut new.lit_key, &mut new.lit, new.fabric.as_ref().map(|f| &f.1)),
                card,
                s,
                &shown.shot,
            );
            card.wait();
            new.ms = ms_since(t);
            new.key = key;
        }
        ui.painter()
            .with_clip_rect(rect)
            .add(Shape::image(shown.id, rect, FULL, Color32::WHITE));
        Ok(new.ms)
    }
}

/// All of a texture.
const FULL: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1.0, y: 1.0 },
};

/// The pixels of `rect`.
fn pixels(rect: Rect, ppp: f64) -> (u32, u32) {
    let side = |v: f32| ((f64::from(v) * ppp).round() as u32).clamp(1, 8192);
    (side(rect.width()), side(rect.height()))
}

/// The area and the detail of the heights that the tilt view of the card
/// needs: as today (`tilt::wanted`), with up to [`RELIEF_PIXELS`] pixels.
fn relief_area(bounds: BBox, cam: &Camera, (w, h): (u32, u32)) -> Option<(BBox, f64)> {
    let (area, _) = crate::tilt::wanted(bounds, cam, f64::from(w), f64::from(h))?;
    let mut ppm = 2f64.powf(cam.px_per_mm.clamp(4.0, 32.0).log2().ceil());
    while area.width() * area.height() * ppm * ppm > RELIEF_PIXELS || area.width().max(area.height()) * ppm > 8000.0 {
        ppm /= 2.0;
    }
    Some((area, ppm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_argument_opens_the_trial() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(wanted(&args(&["design.embproj", "--view-bench"])), None);
        assert_eq!(wanted(&args(&["--card-viewer"])), None);
        assert_eq!(wanted(&args(&["--card-view"])), Some(None));
        assert_eq!(
            wanted(&args(&["--renderer=gl", "--card-view=a.embproj"])),
            Some(Some(PathBuf::from("a.embproj")))
        );
    }

    #[test]
    fn the_heights_of_the_tilt_view_fit_a_texture() {
        let cam = Camera {
            px_per_mm: 100.0,
            ..Camera::default()
        };
        for side in [1.0, 100.0, 1000.0, 1.0e6] {
            let b = BBox::from_center_size(Point::ZERO, side, side);
            let far = Camera { px_per_mm: 0.05, ..cam };
            for c in [cam, far] {
                let (area, ppm) = relief_area(b, &c, (1600, 900)).expect("the design shows");
                assert!(area.width() * ppm <= 8000.0 && ppm > 0.0, "{side} {ppm}");
            }
        }
    }
}
