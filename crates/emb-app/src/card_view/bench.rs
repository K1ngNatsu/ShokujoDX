//! The pictures and the measures of the trial (P35 Milestone 1). They need a
//! graphics card (or the software adapter), so they are ignored tests:
//!
//! - `cargo test --release -p emb-app -- --ignored card_pictures --nocapture`
//!   writes the reference designs of the view bench at three zooms, the view
//!   of today and the view of the card next to each other, to `out/p35-trial`.
//! - `cargo test --release -p emb-app -- --ignored card_measures --nocapture
//!   --test-threads=1` measures both. `EMB_CARD=integrated`, `software` or
//!   `gl` selects another adapter.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Rect};
use eframe::egui_wgpu::wgpu;
use emb_geom::{BBox, Point};
use emb_model::{Design, Rgb};
use emb_render::fabric::{FabricLook, Ground, Weave};
use emb_render::raster::Picture;
use emb_render::sheen;
use emb_render::surface::{Laid, Surface};
use emb_render::thread3d::{LightPreset, Lighting};
use emb_render::tilt::{Camera, Relief};

use super::draw::{Card, Lit, Shot, Stitches};
use crate::canvas::CanvasView;
use crate::stitch_tiles::{Scene, TileCache, TileFrame};

/// The folder of the pictures.
fn folder() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/p35-trial");
    std::fs::create_dir_all(&dir).expect("a folder for the pictures");
    dir
}

/// The adapter that `EMB_CARD` names, else the graphics card, with the limits
/// that the program asks for (eframe 0.36: those of WebGL2 for OpenGL).
fn device() -> (wgpu::Device, wgpu::Queue, String) {
    let want = std::env::var("EMB_CARD").unwrap_or_default();
    let backends = if want == "gl" {
        wgpu::Backends::GL
    } else {
        wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL
    };
    let mut desc = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle().instance_descriptor;
    desc.backends = backends;
    let instance = wgpu::Instance::new(desc);
    let adapters = pollster::block_on(instance.enumerate_adapters(backends));
    let kind = match want.as_str() {
        "integrated" => wgpu::DeviceType::IntegratedGpu,
        "software" => wgpu::DeviceType::Cpu,
        _ => wgpu::DeviceType::DiscreteGpu,
    };
    let adapter = adapters
        .iter()
        .find(|a| want == "gl" || a.get_info().device_type == kind)
        .or(adapters.first())
        .expect("an adapter");
    let info = adapter.get_info();
    let base = if info.backend == wgpu::Backend::Gl {
        wgpu::Limits::downlevel_webgl2_defaults()
    } else {
        wgpu::Limits::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("card view bench"),
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: 8192,
            ..base
        },
        ..Default::default()
    }))
    .expect("a device");
    (
        device,
        queue,
        format!(
            "{} ({:?}, {:?}, {})",
            info.name, info.backend, info.device_type, info.driver_info
        ),
    )
}

/// The overlay `top` (alpha multiplied in) over `under`, as the canvas does.
fn over(under: &Picture, top: &Picture) -> Picture {
    let rgba = under
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(top.rgba.as_chunks::<4>().0)
        .flat_map(|(u, t)| {
            let keep = 1.0 - f64::from(t[3]) / 255.0;
            let c = |k: usize| (f64::from(t[k]) + f64::from(u[k]) * keep).round().min(255.0) as u8;
            [c(0), c(1), c(2), 255]
        })
        .collect();
    Picture { rgba, ..*under }
}

/// Two pictures next to each other.
fn beside(a: &Picture, b: &Picture) -> Picture {
    const GAP: usize = 6;
    let (w, h) = (a.width as usize, a.height.min(b.height) as usize);
    let mut rgba = Vec::with_capacity((2 * w + GAP) * h * 4);
    for y in 0..h {
        rgba.extend_from_slice(&a.rgba[y * w * 4..(y + 1) * w * 4]);
        rgba.extend(std::iter::repeat_n([255u8, 0, 255, 255], GAP).flatten());
        rgba.extend_from_slice(&b.rgba[y * w * 4..(y + 1) * w * 4]);
    }
    Picture {
        width: (2 * w + GAP) as u32,
        height: h as u32,
        rgba,
    }
}

/// How different two pictures are: the difference of the mean light (a part
/// of it), the mean and the largest difference of areas of about 8 pixels
/// (`compare`), and the mean difference of the pixels (of 255).
fn difference(a: &Picture, b: &Picture) -> [f64; 4] {
    let all = emb_render::compare::compare(a, b, None, 1, 1);
    let parts = emb_render::compare::compare(a, b, None, (a.width / 8).clamp(1, 64), (a.height / 8).clamp(1, 64));
    let pixels = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .map(|(x, y)| f64::from(x.abs_diff(*y)))
        .sum::<f64>()
        / (a.rgba.len() as f64 * 0.75).max(1.0);
    [
        all.areas.first().map_or(0.0, |x| x.relative()),
        parts.mean_difference(),
        parts.largest().map_or(0.0, |x| x.relative()),
        pixels,
    ]
}

/// A design of the bench, laid, with its fabric.
struct Subject {
    laid: Laid,
    ground: Ground,
    fabric: Option<(Rgb, FabricLook)>,
}

fn subject(design: &Design) -> Subject {
    let preset = emb_model::FabricCatalog::builtin().of(design);
    let ground = Ground::of(&preset, design);
    let fabric = design
        .background
        .filter(|_| !preset.is_lace())
        .map(|c| (c, FabricLook::of(&preset, design)));
    Subject {
        laid: emb_cli::view::lay_design(design),
        ground,
        fabric,
    }
}

/// The fabric alone, or gray where there is none.
fn under(s: &Subject, area: BBox, ppm: f64, w: u32, h: u32, light: &Lighting) -> Picture {
    match &s.fabric {
        Some(f) => sheen::light(&Surface::empty(area.min, ppm, w, h, light), light, Some(f.clone())),
        None => Picture {
            width: w,
            height: h,
            rgba: [128u8, 128, 128, 255].repeat((w * h) as usize),
        },
    }
}

fn card_flat(card: &Card, st: &Stitches, area: BBox, ppm: f64, w: u32, h: u32, light: &Lighting) -> (Lit, Shot) {
    let lit = card.light(st, light, area.min, ppm, w, h, 16.0);
    let shot = card.shot(w, h);
    card.overlay(st, light, &lit, &shot);
    (lit, shot)
}

#[test]
#[ignore = "needs a graphics card; writes pictures"]
fn card_pictures() {
    let (device, queue, name) = device();
    let card = Card::new(&device, &queue).expect("the pipelines");
    let dir = folder();
    let only = std::env::var("EMB_PICTURES_ONLY").unwrap_or_default();
    let mut text = format!("Adapter: {name}\n\n");
    let _ = writeln!(
        text,
        "{:<36} {:>11} {:>9} {:>9} {:>9} {:>9}",
        "picture", "size", "light %", "areas %", "worst %", "pixels"
    );
    let line = |text: &mut String, name: &str, a: &Picture, b: &Picture| {
        let d = difference(a, b);
        let _ = writeln!(
            text,
            "{name:<36} {:>11} {:>9.2} {:>9.2} {:>9.1} {:>9.2}",
            format!("{}x{}", a.width, a.height),
            100.0 * d[0],
            100.0 * d[1],
            100.0 * d[2],
            d[3]
        );
        std::fs::write(dir.join(format!("{name}.png")), beside(a, b).png()).expect("a picture");
    };
    for r in emb_cli::view::REFERENCE.iter().filter(|r| r.name.contains(&only)) {
        let design = emb_cli::corpus::build(r.name).expect("a design of the corpus");
        let s = subject(&design);
        let st = card
            .stitches(&s.laid, Some(&s.ground))
            .expect("the stitches on the card");
        let light = Lighting::default();
        let all = s.laid.bounds().expand(1.0);
        let at = design.output_transform().apply(Point::new(r.close.0, r.close.1));
        let low = LightPreset::LowSide.apply(&light);
        for (zoom, ppm, area, light) in [
            ("whole", 2.0, all, light),
            ("normal", 8.0, all, light),
            ("close", 32.0, BBox::from_center_size(at, 16.0, 16.0), light),
            ("close-low", 32.0, BBox::from_center_size(at, 16.0, 16.0), low),
        ] {
            // With the threads round the picture, as the tiles of the canvas.
            let (w, h) = ((area.width() * ppm).ceil() as u32, (area.height() * ppm).ceil() as u32);
            let more = (emb_render::surface::APRON_MM * ppm).ceil() as u32;
            let surface = s
                .laid
                .surface_on(area.expand(f64::from(more) / ppm), ppm, &light, Some(&s.ground))
                .crop(more, more, w, h);
            let ground = under(&s, area, ppm, w, h, &light);
            let old = over(&ground, &sheen::overlay(&surface, &light));
            let (_, shot) = card_flat(&card, &st, area, ppm, w, h, &light);
            let new = over(&ground, &card.read(&shot).expect("the picture"));
            line(&mut text, &format!("{}-{zoom}", r.name), &old, &new);
        }
        // The tilt view.
        let ppm = 8.0;
        let turned = light.turned(20.0);
        let area = s.laid.bounds();
        let surface = s.laid.surface_on(area, ppm, &light, Some(&s.ground));
        let relief = Relief::of(&surface, &turned, s.fabric.clone());
        let camera = Camera {
            center: area.center(),
            px_per_mm: ppm * 0.9,
            turn_deg: 20.0,
            tilt_deg: 55.0,
            lift: 4.0,
        };
        let (w, h) = (surface.width.max(200), surface.height.max(200));
        let old = emb_render::tilt::project(&relief, &camera, w, h, [128, 128, 128, 255]);
        let lit = card.light(
            &st,
            &turned,
            area.min,
            16.0,
            surface.width * 2,
            surface.height * 2,
            16.0,
        );
        let fabric = s.fabric.as_ref().map(|(c, f)| card.fabric_light(f, *c, &light));
        let shot = card.shot(w, h);
        card.tilt(&st, &lit, fabric.as_ref(), &turned, &camera, [128; 3], 4, &shot);
        let new = card.read(&shot).expect("the picture");
        line(&mut text, &format!("{}-tilt", r.name), &old, &new);
    }
    print!("{text}");
    if only.is_empty() {
        std::fs::write(dir.join("differences.txt"), text).expect("the report");
    }
}

/// The card draws the look of the engine: the same light in each kind of
/// light, at zooms between the levels, with each thing that is not thread.
/// Empty and very large designs stop with no error.
#[test]
#[ignore = "needs a graphics card"]
fn card_has_the_look_of_today() {
    let (device, queue, name) = device();
    println!("{name}");
    let card = Card::new(&device, &queue).expect("the pipelines");
    let light = Lighting::default();
    let two = LightPreset::Two.apply(&light);
    let dark = Lighting {
        lights_off: true,
        ..light
    };
    let weak = Lighting { strength: 0.4, ..light };
    let no_shadows = Lighting {
        shadows: false,
        ..light
    };
    for name in [
        "view-thread-kinds",
        "view-towel",
        "view-rhinestones",
        "view-cutwork",
        "view-puff",
    ] {
        let s = subject(&emb_cli::corpus::build(name).expect("a design"));
        let st = card.stitches(&s.laid, Some(&s.ground)).expect("the stitches");
        for (kind, light) in [
            ("one", light),
            ("two", two),
            ("dark", dark),
            ("weak", weak),
            ("no shadows", no_shadows),
        ] {
            for ppm in [1.3, 5.6, 11.0] {
                let area = s.laid.bounds().expand(1.0);
                let surface = s.laid.surface_on(area, ppm, &light, Some(&s.ground));
                let (w, h) = (surface.width, surface.height);
                let ground = under(&s, area, ppm, w, h, &light);
                let old = over(&ground, &sheen::overlay(&surface, &light));
                let (_, shot) = card_flat(&card, &st, area, ppm, w, h, &light);
                let new = over(&ground, &card.read(&shot).expect("the picture"));
                let d = difference(&old, &new);
                println!(
                    "{name} {kind} {ppm}: light {:.2} %, areas {:.2} %, pixels {:.2}",
                    100.0 * d[0],
                    100.0 * d[1],
                    d[3]
                );
                assert!(d[0].abs() < 0.05 && d[1] < 0.06, "{name} {kind} {ppm}: {d:?}");
            }
        }
    }
    let far = |x: f64| {
        let a = Point::new(x, 0.0);
        emb_render::strand::Strand {
            a,
            b: Point::new(x + 3.0, 0.0),
            color: Rgb(200, 0, 0),
            kind: Default::default(),
            weight: 40,
            lift_mm: 0.0,
            record: 0,
            cord: None,
        }
    };
    for strands in [vec![], vec![far(-500_000.0), far(500_000.0)]] {
        let laid = emb_render::surface::lay(&strands, &[]);
        let st = card.stitches(&laid, None).expect("the stitches");
        let c = laid.bounds().center();
        let (_, shot) = card_flat(&card, &st, BBox::from_center_size(c, 50.0, 50.0), 4.0, 200, 200, &light);
        let p = card.read(&shot).expect("a picture");
        assert!(p.rgba.as_chunks::<4>().0.iter().all(|c| c[3] == 0), "nothing there");
    }
}

/// The best and the median of times, ms.
fn best_median(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    let at = |k: usize| v.get(k).copied().unwrap_or(f64::NAN);
    format!("{:>8.1} {:>8.1}", at(0), at(v.len() / 2))
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// How many times each step is measured.
const TIMES: usize = 9;
/// The view of the measures, pixels.
const VIEW: (u32, u32) = (1600, 1000);

/// One frame of the canvas of today.
fn frame(ctx: &egui::Context, cache: &mut TileCache, view: &CanvasView, scene: &Scene) -> Option<TileFrame> {
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(VIEW.0 as f32, VIEW.1 as f32));
    let mut got = None;
    let input = egui::RawInput {
        screen_rect: Some(rect),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| got = cache.draw(ui.ctx(), rect, view, scene));
    out.textures_delta.clear();
    got
}

/// Frames until all tiles of the view show the plan of `scene`: the time of
/// the first frame, the time until each place has a picture (a draft or a
/// quick picture in a new light), and the time until all is made, ms.
fn settle(ctx: &egui::Context, cache: &mut TileCache, view: &CanvasView, scene: &Scene) -> [f64; 3] {
    let t = Instant::now();
    let mut times = [f64::NAN; 3];
    while t.elapsed() < Duration::from_secs(120) {
        let f = frame(ctx, cache, view, scene);
        if times[0].is_nan() {
            times[0] = ms(t);
        }
        if let Some(f) = f.filter(|_| cache.laid(scene.doc, scene.state)) {
            if f.shown && times[1].is_nan() {
                times[1] = ms(t);
            }
            if f.complete {
                times[2] = ms(t);
                if times[1].is_nan() {
                    times[1] = times[2];
                }
                break;
            }
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    cache.wait(ctx, Duration::from_secs(120));
    times
}

fn strands_of(plan: &emb_stitch::StitchPlan) -> Vec<emb_render::strand::Strand> {
    emb_render::strand::strands(&plan.stitches, &Default::default())
}

/// A design for the measures: its name, its plan and the plan with one
/// object moved by a small part.
fn cases() -> Vec<(String, Arc<emb_stitch::StitchPlan>, Arc<emb_stitch::StitchPlan>)> {
    let small = emb_cli::corpus::build("view-lettering").expect("a design");
    let opts = emb_cli::plan_options(&small, None).expect("the machine");
    let mut plans = vec![emb_cli::plan(&small, &opts)];
    plans.extend([100_000, 800_000].map(crate::stitch_tiles::stress_plan));
    plans
        .into_iter()
        .map(|plan| {
            let mut changed = plan.clone();
            let r = changed.spans[changed.spans.len() / 5].records.clone();
            for rec in &mut changed.stitches.records[r] {
                rec.pos.x += 0.3;
            }
            (
                format!("{} stitches", plan.stitches.stitch_count()),
                Arc::new(plan),
                Arc::new(changed),
            )
        })
        .collect()
}

#[test]
#[ignore = "needs a graphics card; run it alone in a release build"]
fn card_measures() {
    let (device, queue, name) = device();
    let t = Instant::now();
    let card = Card::new(&device, &queue).expect("the pipelines");
    let mut text = format!(
        "Adapter: {name}\nThe pipelines of the card: {:.0} ms (one time); textures of a block: {} MB\n\
         A view of {} x {} pixels; {TIMES} times; the best and the median, ms\n",
        ms(t),
        card.block_bytes() >> 20,
        VIEW.0,
        VIEW.1
    );
    let only_new = std::env::var("EMB_ONLY_CARD").is_ok();
    let ctx = egui::Context::default();
    let design = Design::new("bench");
    let ground = Ground::new(Weave::Plain, 0.25, true);
    let look = Some((Rgb(238, 234, 226), FabricLook::new(Weave::Plain)));
    let filter = crate::viewing::ViewFilter::default();
    let light = Lighting::default();
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(VIEW.0 as f32, VIEW.1 as f32));
    let (w, h) = VIEW;
    // `EMB_SKIP_LARGE` leaves out the largest design (the software adapter
    // needs seconds for each picture of it).
    let count = if std::env::var("EMB_SKIP_LARGE").is_ok() { 2 } else { 3 };
    for (title, plan, changed) in cases().into_iter().take(count) {
        let _ = writeln!(text, "\n== {title}");
        let mut row = |name: &str, v: Vec<f64>| {
            let line = format!("{name:<58} {}", best_median(v));
            println!("{line}");
            let _ = writeln!(text, "{line}");
        };
        let strands = strands_of(&plan);
        let mut laid = None;
        let lay = (0..3)
            .map(|_| {
                let t = Instant::now();
                laid = Some(emb_render::surface::lay(&strands, &[]));
                ms(t)
            })
            .collect();
        row("both: lay the stitches (processor)", lay);
        let laid = laid.expect("laid");
        let mut view = CanvasView::default();
        view.fit(rect, laid.bounds());
        let near = CanvasView {
            zoom: view.zoom * 6.0,
            ..view
        };
        let scene = Scene {
            doc: 1,
            state: 1,
            plan: &plan,
            design: &design,
            lighting: light,
            ground: Some(ground.clone()),
            filter: &filter,
            cursor: None,
            moving: &[],
            lead: false,
        };
        // Today: the tiles.
        if !only_new {
            let n = if title.len() > 14 { 3 } else { TIMES };
            let mut first = [vec![], vec![]];
            let mut cache = TileCache::default();
            for _ in 0..n {
                cache = TileCache::default();
                let t = settle(&ctx, &mut cache, &view, &scene);
                first[0].push(t[1]);
                first[1].push(t[2]);
            }
            let [a, b] = first;
            row("today: first view with the lay, a picture everywhere", a);
            row("today: first view with the lay, all made", b);
            for (name, base, step) in [("whole", view, 60.0), ("near (6 times)", near, 200.0)] {
                settle(&ctx, &mut cache, &base, &scene);
                let mut v = base;
                let mut got = [vec![], vec![]];
                for _ in 0..TIMES {
                    v.center.x += step / base.scale();
                    let t = settle(&ctx, &mut cache, &v, &scene);
                    got[0].push(t[0]);
                    got[1].push(t[2]);
                }
                let [a, b] = got;
                row(&format!("today: pan, {name}: a frame"), a);
                row(&format!("today: pan, {name}: until all is made"), b);
            }
            let mut got = [vec![], vec![]];
            for k in 0..TIMES {
                let v = CanvasView {
                    zoom: view.zoom * 1.5f64.powi(k as i32 + 1),
                    center: Point::new(view.center.x + 0.3 * k as f64, view.center.y),
                };
                let t = settle(&ctx, &mut cache, &v, &scene);
                got[0].push(t[0]);
                got[1].push(t[2]);
            }
            let [a, b] = got;
            row("today: zoom in: a frame", a);
            row("today: zoom in: until all is made", b);
            // A jump to a place and a zoom whose tiles are not made.
            let mut got = [vec![], vec![]];
            for k in 0..TIMES {
                let mut cache = TileCache::default();
                settle(&ctx, &mut cache, &view, &scene);
                let away = laid.bounds().width() * 0.03 * (k as f64 - 4.0);
                let v = CanvasView {
                    zoom: view.zoom * 6.0,
                    center: Point::new(view.center.x + away, view.center.y + away),
                };
                let t = settle(&ctx, &mut cache, &v, &scene);
                got[0].push(t[1]);
                got[1].push(t[2]);
            }
            let [a, b] = got;
            row("today: a jump to 6 times near: a sharp picture", a);
            row("today: a jump to 6 times near: until all is made", b);
            for (name, v) in [("whole", view), ("near (6 times)", near)] {
                settle(&ctx, &mut cache, &v, &scene);
                let mut got = [vec![], vec![]];
                for k in 0..TIMES {
                    let scene = Scene {
                        lighting: Lighting {
                            azimuth_deg: 100.0 - 7.0 * k as f64,
                            ..light
                        },
                        ground: Some(ground.clone()),
                        ..scene
                    };
                    let t = settle(&ctx, &mut cache, &v, &scene);
                    got[0].push(t[1]);
                    got[1].push(t[2]);
                }
                let [a, b] = got;
                row(&format!("today: turn the light, {name}: a quick picture"), a);
                row(&format!("today: turn the light, {name}: until all is made"), b);
            }
            settle(&ctx, &mut cache, &view, &scene);
            let mut got = vec![];
            for k in 0..TIMES as u64 {
                let scene = Scene {
                    state: 2 + k,
                    plan: if k % 2 == 0 { &changed } else { &plan },
                    ground: Some(ground.clone()),
                    ..scene
                };
                got.push(settle(&ctx, &mut cache, &view, &scene)[2]);
            }
            row("today: a change of one object, with the lay", got);
            row("today: memory of the tiles, MB", vec![cache.bytes() as f64 / 1048576.0]);
        }
        row("both: memory of the lay, MB", vec![laid.bytes() as f64 / 1048576.0]);
        // The card.
        let upload = |laid: &Laid| card.stitches(laid, Some(&ground)).expect("the stitches");
        let mut st = None;
        let times = (0..TIMES)
            .map(|_| {
                let t = Instant::now();
                st = Some(upload(&laid));
                card.wait();
                ms(t)
            })
            .collect();
        row("card: the laid stitches to the card", times);
        let st = st.expect("the stitches");
        let shot = card.shot(w, h);
        let picture = |st: &Stitches, v: &CanvasView, light: &Lighting| {
            let t = Instant::now();
            let lit = card.light(st, light, v.to_mm(rect, rect.min), v.scale(), w, h, 16.0);
            card.overlay(st, light, &lit, &shot);
            card.wait();
            (ms(t), lit.bytes)
        };
        let mut memory = 0;
        for (name, base) in [("whole", view), ("near (6 times)", near)] {
            let times = (0..TIMES)
                .map(|k| {
                    let v = CanvasView {
                        center: Point::new(base.center.x + 0.5 * k as f64, base.center.y),
                        ..base
                    };
                    let light = Lighting {
                        azimuth_deg: 100.0 - 7.0 * k as f64,
                        ..light
                    };
                    let (t, bytes) = picture(&st, &v, &light);
                    memory = bytes;
                    t
                })
                .collect();
            row(&format!("card: any picture (pan, zoom, light), {name}"), times);
        }
        let mut old = laid.clone();
        let mut relays = vec![];
        let times = (0..TIMES)
            .map(|k| {
                let plan = if k % 2 == 0 { &changed } else { &plan };
                let t = Instant::now();
                let (new, _) = emb_render::surface::relay(&old, &strands_of(plan), &[]);
                relays.push(ms(t));
                let st = upload(&new);
                picture(&st, &view, &light);
                old = new;
                ms(t)
            })
            .collect();
        row("both: lay again after a change of one object", relays);
        row("card: a change of one object, with the lay", times);
        row(
            "card: memory (stitches, block, picture), MB",
            vec![(st.bytes + card.block_bytes() + memory + u64::from(w * h * 4)) as f64 / 1048576.0],
        );
        // The tilt view.
        let mut cam = Camera {
            center: laid.bounds().center(),
            px_per_mm: view.scale(),
            tilt_deg: 40.0,
            ..Camera::default()
        };
        let (area, ppm) = crate::tilt::wanted(laid.bounds(), &cam, f64::from(w), f64::from(h)).expect("the design");
        let back = [32, 32, 32, 255];
        if !only_new {
            let mut surface = None;
            let times = (0..3)
                .map(|_| {
                    let t = Instant::now();
                    surface = Some(laid.surface_on(area, ppm, &light, Some(&ground)));
                    ms(t)
                })
                .collect();
            row("today: tilt view: the surface (one time for each zoom)", times);
            let surface = surface.expect("a surface");
            let half = Camera {
                px_per_mm: cam.px_per_mm / 2.0,
                ..cam
            };
            let turn = |k: usize, cam: &Camera, w: u32, h: u32, look: Option<&(Rgb, FabricLook)>| {
                let turn_deg = 5.0 * k as f64;
                let t = Instant::now();
                let relief = Relief::of(&surface, &light.turned(turn_deg), look.cloned());
                emb_render::tilt::project(&relief, &Camera { turn_deg, ..*cam }, w, h, back);
                ms(t)
            };
            let turns = |cam: &Camera, w, h, look| (0..TIMES).map(|k| turn(k, cam, w, h, look)).collect();
            row(
                "today: tilt view: a turn, half of the pixels",
                turns(&half, w / 2, h / 2, look.as_ref()),
            );
            row(
                "today: tilt view: a turn, half of the pixels, no fabric",
                turns(&half, w / 2, h / 2, None),
            );
            row("today: tilt view: a turn, all pixels", turns(&cam, w, h, look.as_ref()));
            let relief = Relief::of(&surface, &light, look.clone());
            let tilts = (0..TIMES)
                .map(|k| {
                    let tilt_deg = 30.0 + 3.0 * k as f64;
                    let t = Instant::now();
                    emb_render::tilt::project(&relief, &Camera { tilt_deg, ..cam }, w, h, back);
                    ms(t)
                })
                .collect();
            row("today: tilt view: only the tilt or a pan, all pixels", tilts);
        }
        let (area, ppm) = super::relief_area(laid.bounds(), &cam, VIEW).expect("the design");
        let t = Instant::now();
        let fabric = look.as_ref().map(|(c, f)| card.fabric_light(f, *c, &light));
        row("card: tilt view: the fabric (one time)", vec![ms(t)]);
        let size = [area.width(), area.height()].map(|mm| (mm * ppm).ceil() as u32);
        let mut lit = None;
        let mut only_tilt = vec![];
        let times = (0..TIMES)
            .map(|k| {
                cam.turn_deg = 5.0 * k as f64;
                let turned = light.turned(cam.turn_deg);
                let t = Instant::now();
                let l = card.light(&st, &turned, area.min, ppm, size[0], size[1], 16.0);
                card.tilt(&st, &l, fabric.as_ref(), &turned, &cam, [32; 3], 4, &shot);
                card.wait();
                let all = ms(t);
                cam.tilt_deg += 2.0;
                let t = Instant::now();
                card.tilt(&st, &l, fabric.as_ref(), &turned, &cam, [32; 3], 4, &shot);
                card.wait();
                only_tilt.push(ms(t));
                lit = Some(l);
                all
            })
            .collect();
        row(
            &format!(
                "card: tilt view: a turn, all pixels, 4 rays ({} x {} heights)",
                size[0], size[1]
            ),
            times,
        );
        row("card: tilt view: only the tilt or a pan", only_tilt);
        // For a slow card, while the view moves: half of the detail and half of
        // the pixels, with one ray.
        let small = card.shot(w / 2, h / 2);
        let times = (0..TIMES)
            .map(|k| {
                let cam = Camera {
                    turn_deg: 5.0 * k as f64,
                    px_per_mm: cam.px_per_mm / 2.0,
                    tilt_deg: 40.0,
                    ..cam
                };
                let turned = light.turned(cam.turn_deg);
                let t = Instant::now();
                let l = card.light(&st, &turned, area.min, ppm / 2.0, size[0] / 2, size[1] / 2, ppm / 2.0);
                card.tilt(&st, &l, fabric.as_ref(), &turned, &cam, [32; 3], 1, &small);
                card.wait();
                ms(t)
            })
            .collect();
        row("card: tilt view: a turn, half of the pixels and the detail", times);
        row(
            "card: tilt view: more memory, MB",
            vec![(lit.map_or(0, |l| l.bytes) + fabric.map_or(0, |f| f.bytes)) as f64 / 1048576.0],
        );
    }
    let kind = std::env::var("EMB_CARD").unwrap_or_else(|_| "card".into());
    std::fs::write(folder().join(format!("measures-{kind}.txt")), text).expect("the report");
}
