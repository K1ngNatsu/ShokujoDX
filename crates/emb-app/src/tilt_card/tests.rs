//! The tests of the moving tilt view on the graphics card. They need an
//! adapter: a computer with none (some build computers) passes them with a
//! line of text. `EMB_CARD=integrated`, `software` or `gl` selects another
//! adapter than the graphics card.

use eframe::egui_wgpu::{RendererOptions, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use emb_geom::BBox;
use emb_model::Design;
use emb_render::compare::compare;
use emb_render::fabric::{FabricLook, Ground};
use emb_render::raster::Picture;
use emb_render::surface::Laid;
use emb_render::thread3d::LightPreset;
use emb_render::tilt::Relief;

use super::*;

/// The card as the program has it, or `None` on a computer with no adapter.
fn state() -> Option<RenderState> {
    let want = std::env::var("EMB_CARD").unwrap_or_default();
    let mut new = WgpuSetupCreateNew::without_display_handle();
    new.instance_descriptor.backends = if want == "gl" {
        wgpu::Backends::GL
    } else {
        wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL
    };
    let instance = wgpu::Instance::new(WgpuSetupCreateNew { ..new.clone() }.instance_descriptor);
    new.native_adapter_selector = Some(Arc::new(move |adapters: &[wgpu::Adapter], _| {
        use wgpu::DeviceType as T;
        let order = match want.as_str() {
            "integrated" => [T::IntegratedGpu, T::DiscreteGpu, T::Cpu],
            "software" => [T::Cpu, T::DiscreteGpu, T::IntegratedGpu],
            _ => [T::DiscreteGpu, T::IntegratedGpu, T::Cpu],
        };
        order
            .iter()
            .find_map(|t| adapters.iter().find(|a| a.get_info().device_type == *t))
            .or(adapters.first())
            .cloned()
            .ok_or_else(|| "no adapter".into())
    }));
    let config = WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(new),
        ..Default::default()
    };
    match pollster::block_on(RenderState::create(
        &config,
        &instance,
        None,
        RendererOptions::default(),
    )) {
        Ok(s) => {
            let i = s.adapter.get_info();
            println!("{} ({:?}, {:?})", i.name, i.backend, i.device_type);
            Some(s)
        }
        Err(e) => {
            // (Not `println`: the lines of a test that passes do not show.
            // On the build computers it is a warning on the page of the run.)
            use std::io::Write as _;
            let ci = std::env::var_os("GITHUB_ACTIONS").is_some();
            let _ = writeln!(
                std::io::stderr(),
                "\n{}the moving tilt view is NOT TESTED, no graphics adapter: {e}",
                if ci { "::warning::" } else { "" }
            );
            None
        }
    }
}

/// The card of the computer for the pictures of the windows.
pub(crate) fn card_for_pictures() -> Shared {
    Shared::of(state().as_ref())
}

/// The same, or `None` if it is a software adapter: the program does not use
/// one for this.
fn hardware() -> Option<RenderState> {
    state().filter(|s| s.adapter.get_info().device_type != wgpu::DeviceType::Cpu)
}

/// A design of the bench, laid, with its fabric.
struct Subject {
    laid: Laid,
    ground: Ground,
    under: Under,
}

fn subject(design: &Design) -> Subject {
    let preset = emb_model::FabricCatalog::builtin().of(design);
    Subject {
        laid: emb_cli::view::lay_design(design),
        ground: Ground::of(&preset, design),
        under: design
            .background
            .filter(|_| !preset.is_lace())
            .map(|c| (c, FabricLook::of(&preset, design))),
    }
}

fn corpus(name: &str) -> Subject {
    subject(&emb_cli::corpus::build(name).expect("a design of the corpus"))
}

/// A stone of each shape (P34, ADR 0362), large, in more than one color.
fn stones() -> Subject {
    use emb_model::{Bling, BlingLayout, ObjectKind, Rgb, Stone, StoneShape};
    let mut d = Design::new("stones");
    d.background = Some(Rgb(70, 80, 110));
    let t = d.add_thread("Stones", Rgb(0, 0, 0));
    for (k, shape) in StoneShape::ALL.into_iter().enumerate() {
        let stone = Stone {
            shape,
            color: [Rgb(220, 230, 240), Rgb(200, 20, 50), Rgb(30, 60, 160)][k % 3],
            width_mm: 5.0,
            length_mm: 8.0,
            ..Stone::default()
        };
        let points = vec![emb_geom::Point::new(10.0 * (k % 4) as f64, 11.0 * (k / 4) as f64)];
        d.add_object(
            t,
            ObjectKind::Bling(Box::new(Bling::new(stone, BlingLayout::Stones { points }))),
        );
    }
    subject(&d)
}

/// How different two pictures are.
#[derive(Debug, Clone, Copy)]
struct Difference {
    /// The mean light, a part of it.
    light: f64,
    /// The mean difference of areas of 16 pixels, a part.
    areas: f64,
    /// The mean difference of the pixels, of 255.
    pixels: f64,
    /// The same in the area of 16 pixels where it is largest: a part of the
    /// light that is only on a few threads shows here.
    worst: f64,
}

fn difference(a: &Picture, b: &Picture) -> Difference {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let all = compare(a, b, None, 1, 1);
    let parts = compare(a, b, None, (a.width / 16).max(1), (a.height / 16).max(1));
    let n = f64::from(a.width * a.height);
    let mut sum = 0.0;
    let across = a.width.div_ceil(16);
    let mut squares = vec![0.0; (across * a.height.div_ceil(16)) as usize];
    for (i, (x, y)) in (0u32..).zip(a.rgba.as_chunks::<4>().0.iter().zip(b.rgba.as_chunks::<4>().0)) {
        let d = [0, 1, 2].map(|k| f64::from(x[k].abs_diff(y[k])));
        let d = (d[0] + d[1] + d[2]) / 3.0;
        sum += d;
        squares[(i / a.width / 16 * across + i % a.width / 16) as usize] += d / 256.0;
    }
    Difference {
        light: all.areas.first().map_or(0.0, |x| x.relative()),
        areas: parts.mean_difference(),
        pixels: sum / n,
        worst: squares.into_iter().fold(0.0, f64::max),
    }
}

const BACK: [u8; 4] = [32, 32, 32, 255];

/// The picture at rest and the picture of the card with `rays` rays.
#[allow(clippy::too_many_arguments)]
fn pair(
    card: &Card,
    s: &Subject,
    surface: &Arc<Surface>,
    loaded: &mut Loaded,
    light: &Lighting,
    camera: &Camera,
    rays: u32,
    (w, h): (u32, u32),
) -> (Picture, Picture) {
    let turned = light.turned(camera.turn_deg);
    let relief = Relief::of(surface, &turned, s.under.clone());
    let mut old = emb_render::tilt::project(&relief, camera, w, h, BACK);
    // On the screen, a pixel that a thread covers in part shows what is behind
    // the picture.
    for p in old.rgba.as_chunks_mut::<4>().0 {
        let a = f64::from(p[3]) / 255.0;
        for (c, b) in p.iter_mut().zip(BACK).take(3) {
            *c = (f64::from(*c) * a + f64::from(b) * (1.0 - a)).round() as u8;
        }
        p[3] = 255;
    }
    let shot = card.shot(w, h).expect("a picture");
    card.picture(loaded, &turned, camera, [32; 3], rays, &shot, true)
        .expect("the card draws");
    (old, card.read(&shot).expect("the picture"))
}

fn save(name: &str, pictures: &[&Picture]) {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/p35-tilt");
    std::fs::create_dir_all(&dir).expect("a folder");
    let h = pictures[0].height as usize;
    let mut rgba = Vec::new();
    for y in 0..h {
        for p in pictures {
            let w = p.width as usize * 4;
            rgba.extend_from_slice(&p.rgba[y * w..(y + 1) * w]);
            rgba.extend_from_slice(&[255, 0, 255, 255].repeat(4));
        }
    }
    let all = Picture {
        width: (rgba.len() / 4 / h) as u32,
        height: h as u32,
        rgba,
    };
    std::fs::write(dir.join(format!("{name}.png")), all.png()).expect("a picture");
}

/// A light is one of the lights that a user can set.
fn lights() -> Vec<(&'static str, Lighting)> {
    let light = Lighting::default();
    vec![
        ("one", light),
        ("low", LightPreset::LowSide.apply(&light)),
        ("two", LightPreset::Two.apply(&light)),
        ("above", LightPreset::Above.apply(&light)),
        (
            "dark",
            Lighting {
                lights_off: true,
                ..light
            },
        ),
        ("weak", Lighting { strength: 0.4, ..light }),
        (
            "no shadows",
            Lighting {
                shadows: false,
                ..light
            },
        ),
    ]
}

/// The card has the light of `sheen::light` and the picture of
/// `tilt::project` at each pixel (with one ray for each pixel). This test
/// fails when one of the two functions changes and `card.wgsl` does not.
#[test]
fn the_card_makes_the_picture_of_the_processor() {
    let Some(state) = state() else { return };
    let card = Card::new(&state.device, &state.queue).expect("the pipelines");
    let mut subjects: Vec<(&str, Subject)> = [
        "view-thread-kinds",
        "view-towel",
        "view-rhinestones",
        "view-cutwork",
        "view-applique",
        "view-puff",
        "view-lace",
        "view-quilting",
    ]
    .map(|name| (name, corpus(name)))
    .into();
    subjects.push(("stones", stones()));
    // The picture of a cloth, and no fabric color.
    let mut design = emb_cli::corpus::build("view-run").expect("a design of the corpus");
    let picture = Picture {
        width: 2,
        height: 2,
        rgba: [200, 40, 40, 255, 30, 90, 200, 255, 240, 230, 60, 255, 20, 120, 40, 255].into(),
    };
    design.fabric_pictures = vec![emb_model::FabricPicture {
        id: 1,
        name: "squares".into(),
        data: Arc::new(picture.png()),
        pixels: (2, 2),
        width_mm: 9.0,
        color: emb_model::Rgb(120, 120, 90),
    }];
    design.background_picture = Some(1);
    subjects.push(("a cloth", subject(&design)));
    assert!(subjects[9].1.under.as_ref().is_some_and(|(_, f)| f.cloth.is_some()));
    // Fabrics with a second color, and thread that is light and has a color (the
    // tone curve).
    for id in ["denim", "knit"] {
        let (_, color, mix, _) = emb_cli::view::FABRICS
            .into_iter()
            .find(|f| f.0 == id)
            .expect("a fabric of the bench");
        let mut design = emb_cli::corpus::build("view-towel").expect("a design of the corpus");
        design.set_fabric(&emb_model::FabricCatalog::builtin(), Some(id), true);
        design.background = Some(color);
        design.fabric_mix = mix;
        for t in &mut design.threads {
            t.color = emb_model::Rgb(255, 235, 60);
            t.kind = emb_model::ThreadKind::Rayon;
        }
        subjects.push((id, subject(&design)));
    }
    subjects.push((
        "no color",
        Subject {
            under: None,
            ..corpus("view-run")
        },
    ));
    for (name, s) in &subjects {
        let b = s.laid.bounds();
        // Each kind of light for the threads and the stones.
        let many = ["view-thread-kinds", "view-rhinestones", "stones", "denim"].contains(name);
        let mut lights = lights();
        if !many {
            lights.truncate(2);
        }
        if *name == "view-puff" {
            // The shadow of the second light.
            let low = LightPreset::LowSide.apply(&Lighting::default());
            lights.push(("two low", Lighting { two: true, ..low }));
        }
        for (kind, light) in lights {
            for (ppm, turn_deg, tilt_deg) in [(8.0, 0.0, 0.0), (4.0, 33.0, 50.0), (16.0, -100.0, 70.0)] {
                let area = BBox::from_center_size(b.center(), b.width().min(30.0), b.height().min(30.0));
                let surface = Arc::new(s.laid.surface_on(area, ppm, &light, Some(&s.ground)));
                let mut loaded = card.load(&surface, &s.under, &light, None).expect("the surface");
                let camera = Camera {
                    center: area.center(),
                    // (Not 7: from straight above, each seventh row would be just
                    // between two pixels of the surface.)
                    px_per_mm: 7.03,
                    turn_deg,
                    tilt_deg,
                    lift: 3.0,
                };
                let (old, new) = pair(&card, s, &surface, &mut loaded, &light, &camera, 1, (220, 200));
                let d = difference(&old, &new);
                println!("{name} {kind} {ppm} {turn_deg}: {d:.4?}");
                if std::env::var("EMB_SAVE").is_ok() {
                    save(&format!("{name}-{kind}-{ppm}"), &[&old, &new]);
                }
                // (The card has the light of a fabric as waves of the direction: a
                // pile is the farthest from them.)
                let most = match *name {
                    "view-towel" => 2.3,
                    "knit" | "denim" => 1.3,
                    _ => 0.8,
                };
                assert!(
                    d.light.abs() < 0.0045 && d.areas < 0.0035 && d.pixels < 1.1 && d.worst < most,
                    "{name} {kind} {ppm}: {d:?}"
                );
            }
        }
    }
}

/// When the view stops, the picture of the card goes to the picture at rest
/// with no jump, for each design of the bench.
#[test]
fn the_change_to_the_picture_at_rest_is_small() {
    let Some(state) = state() else { return };
    let card = Card::new(&state.device, &state.queue).expect("the pipelines");
    let light = Lighting::default();
    let (w, h) = (900, 700);
    let reference = emb_cli::view::REFERENCE.iter().map(|r| (r.name, corpus(r.name)));
    for (name, s) in reference.chain([("stones", stones())]) {
        let b = s.laid.bounds();
        for (zoom, times) in [("whole", 1.0), ("near", 4.0)] {
            let camera = Camera {
                center: b.center(),
                px_per_mm: f64::from(h) * 0.8 / b.width().max(b.height()) * times,
                turn_deg: 25.0,
                ..Camera::default()
            };
            let (area, ppm) = crate::tilt::wanted(b, &camera, f64::from(w), f64::from(h)).expect("the design");
            let surface = Arc::new(s.laid.surface_on(area, ppm, &light, Some(&s.ground)));
            let mut loaded = card.load(&surface, &s.under, &light, None).expect("the surface");
            let (rest, moving) = pair(&card, &s, &surface, &mut loaded, &light, &camera, 4, (w, h));
            let d = difference(&rest, &moving);
            println!("{name} {zoom} ({:.1} on {ppm}): {d:.4?}", camera.px_per_mm);
            if std::env::var("EMB_SAVE").is_ok() {
                save(&format!("{name}-{zoom}"), &[&rest, &moving]);
            }
            assert!(d.light.abs() < 0.01 && d.areas < 0.04, "{name} {zoom}: {d:?}");
        }
    }
}

fn view(shared: &Shared) -> crate::test_util::Harness {
    let mut h = crate::test_util::Harness::new();
    h.st.stitch_tiles.sync = true;
    h.st.tilt.on_canvas = true;
    h.st.tilt_card = shared.clone();
    h
}

fn frame(h: &mut crate::test_util::Harness, events: Vec<egui::Event>) -> egui::FullOutput {
    frame_in(h, events, egui::vec2(900.0, 700.0), 1.0)
}

/// A frame in a window of `size` points with `ppp` pixels for each point.
fn frame_in(
    h: &mut crate::test_util::Harness,
    events: Vec<egui::Event>,
    size: egui::Vec2,
    ppp: f32,
) -> egui::FullOutput {
    let st = &mut h.st;
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(ppp);
    h.ctx.run_ui(input, |ui| {
        egui::CentralPanel::no_frame().show(ui, |ui| crate::tilt::canvas(ui, st));
        crate::tilt::window(&ui.ctx().clone(), st);
    })
}

/// The card of the program for a view. Many tests run at the same time, so
/// each picture has a time that is not slow.
fn shared(state: &RenderState) -> Shared {
    let device = Device::new(state);
    device.test_ms.store(1, Ordering::Relaxed);
    Shared(Some(Arc::new(device)))
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

/// The frames of the program on the card, as the program draws them.
struct Screen<'a> {
    state: &'a RenderState,
    card: Card,
    shot: Shot,
    pipeline_ready: egui::Context,
}

impl Screen<'_> {
    /// What `out` shows on the screen.
    fn draw(&mut self, mut out: egui::FullOutput) -> Picture {
        let s = self.state;
        let mut r = s.renderer.write();
        for (id, deltas) in std::mem::take(&mut out.textures_delta.set) {
            for delta in &deltas {
                r.update_texture(&s.device, &s.queue, id, delta);
            }
        }
        let size = eframe::egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.shot.texture.width(), self.shot.texture.height()],
            pixels_per_point: out.pixels_per_point,
        };
        let jobs = self.pipeline_ready.tessellate(out.shapes, out.pixels_per_point);
        let mut encoder = s.device.create_command_encoder(&Default::default());
        let more = r.update_buffers(&s.device, &s.queue, &mut encoder, &jobs, &size);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.shot.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            r.render(&mut pass.forget_lifetime(), &jobs, &size);
        }
        s.queue.submit(more.into_iter().chain([encoder.finish()]));
        for id in &out.textures_delta.free {
            r.free_texture(id);
        }
        drop(r);
        self.card.read(&self.shot).expect("the screen")
    }
}

/// The mouse in the real view, drawn as the program draws it: a drag and the
/// wheel show the card, then the picture at rest comes with no jump, and no
/// frame is empty.
#[test]
fn the_mouse_moves_the_view_and_no_frame_jumps() {
    let Some(state) = hardware() else { return };
    let shared = shared(&state);
    let mut h = view(&shared);
    // (A new context gives all of its textures to the screen.)
    h.ctx = egui::Context::default();
    let card = Card::new(&state.device, &state.queue).expect("the pipelines");
    let mut screen = Screen {
        shot: card.shot(900, 700).expect("a screen"),
        card,
        state: &state,
        pipeline_ready: h.ctx.clone(),
    };
    for _ in 0..3 {
        let out = frame(&mut h, vec![]);
        screen.draw(out);
    }
    // The jobs run on their threads, as in the program.
    h.st.stitch_tiles.sync = false;
    assert!(h.st.tilt.mover.loaded.is_none(), "nothing on the card before a move");
    let at = Pos2::new(450.0, 400.0);
    // The pointer comes: the surface goes to the card.
    let t = Instant::now();
    let mut k = 0.0;
    while h.st.tilt.mover.loaded.is_none() && t.elapsed() < Duration::from_secs(60) {
        k += 1.0;
        let to = at + egui::vec2(k % 7.0, 0.0);
        let out = frame(&mut h, vec![egui::Event::PointerMoved(to)]);
        screen.draw(out);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(h.st.tilt.mover.loaded.is_some(), "the surface is on the card");
    let first = h.st.tilt.camera;
    let out = frame(&mut h, vec![egui::Event::PointerMoved(at), button(at, true)]);
    screen.draw(out);
    for k in 1..=10 {
        let to = at + egui::vec2(8.0 * k as f32, 2.0 * k as f32);
        let out = frame(&mut h, vec![egui::Event::PointerMoved(to)]);
        screen.draw(out);
    }
    assert!(h.st.tilt.mover.on_screen().is_some(), "the card draws the drag");
    let moved = h.st.tilt.camera;
    assert!(moved.turn_deg != first.turn_deg && moved.tilt_deg != first.tilt_deg);
    let end = at + egui::vec2(80.0, 20.0);
    let out = frame(&mut h, vec![button(end, false)]);
    // To the picture at rest: each frame is near the one before.
    let mut before = screen.draw(out);
    let mut largest = 0.0f64;
    let mut n = 0;
    let start = before.clone();
    let t = Instant::now();
    while h.st.tilt.mover.on_screen().is_some() && t.elapsed() < Duration::from_secs(60) {
        let out = frame(&mut h, vec![]);
        let now = screen.draw(out);
        let d = difference(&before, &now);
        if std::env::var("EMB_SAVE").is_ok() {
            save(&format!("frame-{n:02}"), &[&before, &now]);
            println!("{n}: {d:.4?}");
            n += 1;
        }
        // (egui mixes the two pictures in the colors of the screen: in the
        // middle of the change the light is up to 1.2 % lower.)
        assert!(d.light.abs() < 0.02 && d.areas < 0.04, "a jump: {d:?}");
        largest = largest.max(d.pixels);
        before = now;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(h.st.tilt.mover.on_screen().is_none(), "the picture at rest is there");
    println!(
        "the largest step of a frame: {largest:.2}; from the card to rest: {:?}",
        difference(&start, &before)
    );
    let out = frame(&mut h, vec![]);
    let rest = screen.draw(out);
    assert!(
        difference(&before, &rest).pixels < 0.2,
        "{:?}",
        difference(&before, &rest)
    );
    // The wheel zooms with the card.
    let zoom = h.st.tilt.camera.px_per_mm;
    for _ in 0..6 {
        let out = frame(
            &mut h,
            vec![
                egui::Event::PointerMoved(end),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 40.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Default::default(),
                },
            ],
        );
        screen.draw(out);
    }
    assert!(h.st.tilt.camera.px_per_mm > zoom * 1.05);
    assert!(h.st.tilt.mover.on_screen().is_some(), "the card draws the zoom");
    // A while after the last move the memory of the card is free.
    let t = Instant::now();
    while h.st.tilt.mover.on_screen().is_some() && t.elapsed() < Duration::from_secs(60) {
        let out = frame(&mut h, vec![]);
        screen.draw(out);
        std::thread::sleep(Duration::from_millis(5));
    }
    h.st.tilt.mover.used = Instant::now().checked_sub(KEEP);
    let out = frame(&mut h, vec![]);
    screen.draw(out);
    assert!(h.st.tilt.mover.loaded.is_none() && h.st.tilt.mover.shown.is_none());
}

/// A move of the camera and a frame, with the jobs on this thread; `true` if
/// the card drew it.
fn moves(h: &mut crate::test_util::Harness) -> bool {
    h.st.tilt.camera.turn_deg += 7.0;
    h.st.tilt.moved_now();
    let mut out = frame(h, vec![]);
    out.textures_delta.clear();
    h.st.tilt.mover.on_screen().is_some()
}

#[test]
fn turn_by_itself_turns_and_closing_frees_the_card() {
    let Some(state) = hardware() else { return };
    let mut h = view(&shared(&state));
    frame(&mut h, vec![]).textures_delta.clear();
    h.st.tilt.turns = true;
    let turn = h.st.tilt.camera.turn_deg;
    for _ in 0..3 {
        frame(&mut h, vec![]).textures_delta.clear();
    }
    assert!(h.st.tilt.camera.turn_deg != turn);
    assert!(h.st.tilt.mover.on_screen().is_some());
    // Close comes in a frame that has drawn the picture of the card already:
    // the picture goes one frame later.
    h.st.tilt.on_canvas = false;
    crate::tilt::tidy(&h.ctx, &mut h.st.tilt);
    let mover = &h.st.tilt.mover;
    assert!(!h.st.tilt.turns && mover.loaded.is_none() && mover.shown.is_none());
    assert!(mover.before.is_some(), "the frame still has its picture");
    crate::tilt::tidy(&h.ctx, &mut h.st.tilt);
    assert!(h.st.tilt.mover.is_empty());
}

/// A new design in the view, another size of the window and the fast change
/// of the zoom: the picture at rest is always the one with no card.
#[test]
fn the_picture_at_rest_is_the_one_without_the_card() {
    let Some(state) = hardware() else { return };
    let picture = |h: &crate::test_util::Harness| {
        let r = h.st.tilt.shown_picture.clone();
        r.expect("a picture at rest")
    };
    let rests = |card: &Shared| {
        let mut h = view(card);
        frame(&mut h, vec![]).textures_delta.clear();
        let mut out = Vec::new();
        for step in 0..3 {
            for k in 0..3 {
                h.st.tilt.camera.turn_deg += 10.0;
                h.st.tilt.camera.px_per_mm *= 1.3;
                if step == 1 && k == 1 {
                    // A change of the design while the view moves.
                    h.st.doc
                        .edit("Color", |d| d.background = Some(emb_model::Rgb(30, 60, 90)));
                }
                h.st.tilt.moved_now();
                frame(&mut h, vec![]).textures_delta.clear();
            }
            // (The surface is made in the frame here, and can take longer than
            // a move lasts.)
            h.st.tilt.moved_now();
            frame(&mut h, vec![]).textures_delta.clear();
            assert_eq!(h.st.tilt.mover.on_screen().is_some(), card.is_there());
            h.st.tilt.at_rest();
            for _ in 0..3 {
                frame(&mut h, vec![]).textures_delta.clear();
            }
            assert!(h.st.tilt.mover.on_screen().is_none());
            out.push(picture(&h));
        }
        out
    };
    let (with, without) = (rests(&shared(&state)), rests(&Shared::of(None)));
    for (a, b) in with.iter().zip(&without) {
        assert_eq!((a.width, a.height), (b.width, b.height));
        assert!(a.rgba == b.rgba, "the same picture, byte for byte");
    }
}

/// Each fault of the card ends in the view of the processor, with no message
/// and no stop.
#[test]
fn a_fault_of_the_card_leaves_the_view_to_the_processor() {
    // No card.
    let mut h = view(&Shared::of(None));
    frame(&mut h, vec![]).textures_delta.clear();
    assert!(!moves(&mut h) && !h.st.tilt_card.is_there());
    assert!(h.st.tilt.has_picture());

    // A software adapter is no card.
    let Some(state) = state() else { return };
    let software = state.adapter.get_info().device_type == wgpu::DeviceType::Cpu;
    assert_eq!(Shared::of(Some(&state)).is_there(), !software);
    if software {
        return;
    }
    // The setting is off.
    let card = shared(&state);
    let mut h = view(&card);
    frame(&mut h, vec![]).textures_delta.clear();
    h.st.settings.look.tilt_card = false;
    assert!(!moves(&mut h));
    h.st.settings.look.tilt_card = true;
    assert!(moves(&mut h));
    h.st.settings.look.tilt_card = false;
    assert!(!moves(&mut h) && h.st.tilt.mover.loaded.is_none(), "off frees the card");
    h.st.settings.look.tilt_card = true;

    // A slow card: first one ray, then the processor.
    let time = |ms| card.0.as_ref().expect("a card").test_ms.store(ms, Ordering::Relaxed);
    time(1_000_000);
    for k in 1..SLOW * (LEAST + 1) {
        assert!(moves(&mut h), "{k}");
        assert_eq!(h.st.tilt.mover.less, k / SLOW);
    }
    assert!(!moves(&mut h) && !moves(&mut h), "too slow for this surface");
    assert!(card.usable(), "another surface gets a try");
    time(1);
    let surface = |w: f64, hh: f64, ppm: f64| {
        let s = Surface::empty(emb_geom::Point::ZERO, ppm, w as u32, hh as u32, &Lighting::default());
        Arc::new(s)
    };
    // A design that does not fit in a texture of the card.
    let ctx = h.ctx.clone();
    let light = Lighting::default();
    let mut mover = Mover::default();
    let most = f64::from(state.device.limits().max_texture_dimension_2d);
    let large = surface(most + 1.0, 4.0, 4.0);
    let faults = |c: &Shared| c.0.as_ref().map_or(0, |d| d.faults.load(Ordering::Relaxed));
    let n = faults(&card);
    mover.load(&card, &ctx, &large, &None, &light, true);
    assert!(mover.loaded.is_none() && mover.job.is_none());
    assert_eq!(faults(&card), n, "a large design is no fault of the card");
    // The next design is on the card again.
    let small = surface(64.0, 64.0, 4.0);
    mover.load(&card, &ctx, &small, &None, &light, true);
    assert!(mover.loaded.is_some());
    // An error of the graphics library comes back as an error.
    let bad = draw::error_for_a_test(&state.device);
    assert!(bad.is_err(), "{bad:?}");
    // A picture with many steps is smaller while the speed is not known; one
    // with too many is not for the card.
    let made = Card::new(&state.device, &state.queue).expect("the pipelines");
    let shot = made.shot(2000, 2000).expect("a picture");
    let camera = Camera {
        lift: 4.0,
        tilt_deg: 75.0,
        px_per_mm: 40.0,
        ..Camera::default()
    };
    let puff = corpus("view-puff");
    let high = Arc::new(puff.laid.surface_on(puff.laid.bounds(), 32.0, &light, None));
    let mut loaded = made.load(&high, &None, &light, None).expect("the surface");
    let plan = made.plan(&loaded, &camera, (2000, 2000), 0).expect("a smaller picture");
    assert!(plan.rays == 1 && plan.part < 1.0, "{plan:?}");
    made.picture(&mut loaded, &light, &Camera::default(), [0; 3], 1, &shot, true)
        .expect("a picture");
    let endless = Camera {
        px_per_mm: 1e8,
        ..camera
    };
    assert_eq!(made.plan(&loaded, &endless, (2000, 2000), 0), None);

    // A lost card: with a surface on it, and before a new one.
    h.st.tilt_card.try_again();
    let mut h = view(&card);
    frame(&mut h, vec![]).textures_delta.clear();
    assert!(moves(&mut h));
    state.device.destroy();
    for _ in 0..6 {
        moves(&mut h);
    }
    assert!(!moves(&mut h) && h.st.tilt.has_picture());
    assert!(!card.usable());
    let mut mover = Mover::default();
    mover.load(&shared(&state), &ctx, &small, &None, &light, true);
    assert!(mover.loaded.is_none());
}

#[test]
fn a_picture_is_slow_when_the_processor_is_faster() {
    assert!(limit_ms(true, 1.0) > 15.0, "fast enough for each screen");
    assert!(limit_ms(true, 100.0) < 90.0 && limit_ms(true, 100.0) > 70.0);
    assert!(limit_ms(false, 100.0) < 40.0);
}

/// The times of the moving view, of the processor and of the card. Run with
/// `cargo test --release -p emb-app card_times -- --ignored --nocapture`.
#[test]
#[ignore = "a measure: run it alone in a release build"]
fn card_times() {
    let Some(state) = state() else { return };
    let card = Card::new(&state.device, &state.queue).expect("the pipelines");
    let light = Lighting::default();
    let (w, h) = (1600u32, 1000u32);
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        format!("{:.1} / {:.1}", v[0], v[v.len() / 2])
    };
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let small = corpus("view-lettering");
    let puff = corpus("view-puff");
    // A real large design: `n` × `n` copies of the letters and the fills.
    let many = |n: i32| {
        let mut d = emb_cli::corpus::build("view-dark").expect("a design of the corpus");
        let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
        let b = small.laid.bounds();
        let (w, h) = (b.width() + 2.0, b.height() + 2.0);
        for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).skip(1) {
            d.duplicate_objects(&ids, emb_geom::Point::new(f64::from(x) * w, f64::from(y) * h));
        }
        let s = subject(&d);
        println!("{} copies: {} threads", n * n, s.laid.len());
        s
    };
    for (name, s) in [
        ("small", &small),
        ("puff", &puff),
        ("many letters", &many(8)),
        ("very many letters", &many(20)),
    ] {
        let b = s.laid.bounds();
        for near in [1.0, 6.0] {
            let camera = |k: usize| Camera {
                center: b.center(),
                px_per_mm: f64::from(h) * 0.8 / b.width().max(b.height()) * near,
                turn_deg: 5.0 + 5.0 * k as f64,
                tilt_deg: 40.0,
                ..Camera::default()
            };
            let (area, ppm) = crate::tilt::wanted(b, &camera(0), f64::from(w), f64::from(h)).expect("the design");
            let surface = Arc::new(s.laid.surface_on(area, ppm, &light, Some(&s.ground)));
            println!(
                "== {name} x{near}: surface {} x {}, {ppm} for each mm, {:.1} mm high",
                surface.width,
                surface.height,
                surface.max_height()
            );
            let turned = |k| light.turned(camera(k).turn_deg);
            let old = |f: f64| {
                median(
                    (0..9)
                        .map(|k| {
                            let t = Instant::now();
                            let relief = Relief::of(&surface, &turned(k), s.under.clone());
                            let cam = Camera {
                                px_per_mm: camera(k).px_per_mm * f,
                                ..camera(k)
                            };
                            let (w, h) = ((f64::from(w) * f) as u32, (f64::from(h) * f) as u32);
                            emb_render::tilt::project(&relief, &cam, w, h, BACK);
                            ms(t)
                        })
                        .collect(),
                )
            };
            println!("processor, a turn, half of the pixels: {}", old(0.5));
            println!("processor, a turn, all pixels: {}", old(1.0));
            let t = Instant::now();
            let mut loaded = card.load(&surface, &s.under, &light, None).expect("the surface");
            let first = ms(t);
            let fabric = loaded.fabric.clone();
            let t = Instant::now();
            loaded = card
                .load(&surface, &s.under, &light, fabric.as_ref())
                .expect("the surface");
            println!(
                "card, load on its thread: {first:.1}, again with the same fabric {:.1}",
                ms(t)
            );
            // (The first picture says how fast the card is.)
            for less in [0, 0, 1] {
                for (what, step) in [("a turn", 1), ("only the tilt", 0)] {
                    let plan = card.plan(&loaded, &camera(0), (w, h), less).expect("a plan");
                    let part = |v: u32| (f64::from(v) * plan.part) as u32;
                    let shot = card.shot(part(w), part(h)).expect("a picture");
                    let rays = plan.rays;
                    let times = (0..9)
                        .map(|k| {
                            let mut cam = camera(k * step);
                            cam.tilt_deg += k as f64;
                            cam.px_per_mm *= plan.part;
                            card.picture(
                                &mut loaded,
                                &light.turned(cam.turn_deg),
                                &cam,
                                [32; 3],
                                rays,
                                &shot,
                                true,
                            )
                            .map_or(f64::NAN, |c| c.ms.unwrap_or(f64::NAN))
                        })
                        .collect();
                    println!("card, {what}, {plan:?}: {}", median(times));
                }
            }
            let pixels = f64::from(surface.width) * f64::from(surface.height);
            println!(
                "card, memory: {:.0} MB and {:.0} MB for the fabric",
                (pixels * 25.0 + f64::from(w * h * 4)) / 1048576.0,
                loaded.fabric.as_ref().map_or(0.0, |f| f.bytes() as f64 / 1048576.0)
            );
        }
    }
}

/// The setting works with the thread look off (the tilt view is there too),
/// and it does not show with no card.
#[test]
fn the_setting_works_without_the_thread_look() {
    let menu = |h: &mut crate::test_util::Harness, events| {
        let (ctx, st) = (h.ctx.clone(), &mut h.st);
        ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| crate::viewtools::look_ui(ui, st));
        });
        out.textures_delta.clear();
        crate::test_util::reader_nodes(&out)
            .into_iter()
            .find(|(t, _)| t.starts_with("Graphics card"))
            .map(|(_, r)| r)
    };
    let mut h = view(&Shared::default());
    h.st.show_thread_look = false;
    assert!(menu(&mut h, vec![]).is_none());
    let Some(state) = hardware() else { return };
    h.st.tilt_card = shared(&state);
    let at = menu(&mut h, vec![]).expect("the setting").center();
    menu(&mut h, vec![egui::Event::PointerMoved(at)]);
    menu(&mut h, vec![button(at, true)]);
    menu(&mut h, vec![button(at, false)]);
    assert!(!h.st.settings.look.tilt_card, "the click turns it off");
    // It stays after the next start; a file of before has it on.
    let text = serde_json::to_string(&h.st.settings.look).expect("the settings");
    let again: crate::viewtools::LookSettings = serde_json::from_str(&text).expect("the settings");
    assert!(!again.tilt_card);
    let old: crate::viewtools::LookSettings = serde_json::from_str("{}").expect("the settings");
    assert!(old.tilt_card);
}

/// The program on the card, with its surface on the card and the jobs on
/// their threads.
fn running<'a>(state: &'a RenderState, h: &mut crate::test_util::Harness) -> Screen<'a> {
    h.ctx = egui::Context::default();
    let card = Card::new(&state.device, &state.queue).expect("the pipelines");
    let mut screen = Screen {
        shot: card.shot(900, 700).expect("a screen"),
        card,
        state,
        pipeline_ready: h.ctx.clone(),
    };
    for _ in 0..3 {
        let out = frame(h, vec![]);
        screen.draw(out);
    }
    h.st.tilt.moved_now();
    let out = frame(h, vec![]);
    screen.draw(out);
    assert!(h.st.tilt.mover.on_screen().is_some(), "the card draws");
    h.st.stitch_tiles.sync = false;
    screen
}

/// The light, the size of the window or the design changes in each frame just
/// after the view stopped: the view follows, as with no card, and does not stay
/// at the last picture of the card.
#[test]
fn a_change_at_the_stop_shows_at_once() {
    let Some(state) = hardware() else { return };
    let mut h = view(&shared(&state));
    running(&state, &mut h);
    h.st.tilt.at_rest();
    let t = Instant::now();
    let mut shown = Vec::new();
    for k in 0..12 {
        h.st.settings.look.light.azimuth_deg = 10.0 * f64::from(k);
        frame(&mut h, vec![]).textures_delta.clear();
        if h.st.tilt.mover.on_screen().is_none() {
            shown.push(h.st.tilt.shown_picture.clone().expect("a picture").rgba);
        }
    }
    println!("{} pictures in {:?}", shown.len(), t.elapsed());
    shown.dedup();
    assert!(shown.len() >= 11, "the view shows {} of 12 lights", shown.len());
}

/// Lace: where a thread covers a part of a pixel, the change to the picture at
/// rest is as smooth as on fabric.
#[test]
fn lace_does_not_flash_when_the_view_stops() {
    let Some(state) = hardware() else { return };
    let mut h = view(&shared(&state));
    let lace = emb_cli::corpus::build("view-lace").expect("a design of the corpus");
    h.st.doc.edit("Lace", |d| *d = lace);
    let mut screen = running(&state, &mut h);
    let out = frame(&mut h, vec![]);
    let mut frames = vec![screen.draw(out)];
    h.st.tilt.at_rest();
    let t = Instant::now();
    while h.st.tilt.mover.on_screen().is_some() && t.elapsed() < Duration::from_secs(60) {
        let out = frame(&mut h, vec![]);
        frames.push(screen.draw(out));
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = frame(&mut h, vec![]);
    let rest = screen.draw(out);
    let last = frames.last().expect("a frame");
    if std::env::var("EMB_SAVE").is_ok() {
        save("lace-stop", &[&frames[0], last, &rest]);
    }
    let d = difference(last, &rest);
    println!(
        "card to rest {:?}, the last frame to rest {d:?}",
        difference(&frames[0], &rest)
    );
    assert!(d.pixels < 0.1 && d.light.abs() < 0.001, "a flash: {d:?}");
}

/// The tab changes to another design while the view turns: the card never shows
/// the design of the tab before.
#[test]
fn the_card_does_not_show_the_design_of_another_tab() {
    let Some(state) = hardware() else { return };
    let mut h = view(&shared(&state));
    running(&state, &mut h);
    h.st.new_design();
    h.st.add_sample_objects();
    h.st.doc.edit("Less", |d| {
        let ids: Vec<_> = d.objects().iter().skip(1).map(|o| o.id).collect();
        for id in ids {
            d.remove_object(id);
        }
    });
    let old = h.st.tilt.mover.loaded.as_ref().map(|l| Arc::as_ptr(&l.surface));
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(60) {
        if moves(&mut h) {
            let now = h.st.tilt.mover.loaded.as_ref().map(|l| Arc::as_ptr(&l.surface));
            assert_ne!(now, old, "the card shows the design of the other tab");
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the card does not draw the new design");
}

/// A computer that is busy for a moment does not turn a good card off: a
/// surface gets a new try after a while, and good pictures take the faults away.
#[test]
fn a_busy_computer_does_not_turn_the_card_off_for_ever() {
    let Some(state) = hardware() else { return };
    let card = shared(&state);
    let time = |ms| card.0.as_ref().expect("a card").test_ms.store(ms, Ordering::Relaxed);
    let mut h = view(&card);
    frame(&mut h, vec![]).textures_delta.clear();
    for round in 0..5 {
        time(1_000_000);
        for _ in 0..SLOW * (LEAST + 1) {
            moves(&mut h);
        }
        assert!(!moves(&mut h), "too slow: the processor draws");
        time(1);
        h.st.tilt.mover.refused_long_ago();
        for _ in 0..4 {
            moves(&mut h);
        }
        assert!(moves(&mut h), "round {round}: the card is good again");
    }
    // One picture that is much too late: the card draws less, and more again when
    // it has time. It is no error of the card.
    time(u32::MAX);
    assert!(moves(&mut h));
    assert_eq!(h.st.tilt.mover.less, 1);
    time(1);
    for _ in 0..GOOD * MEASURE_EACH {
        assert!(moves(&mut h));
    }
    assert_eq!(h.st.tilt.mover.less, 0);
    let device = card.0.as_ref().expect("a card");
    assert_eq!(device.faults.load(Ordering::Relaxed), 0);
    // Three of them: the processor draws, with no more waits.
    time(u32::MAX);
    assert!((0..=LEAST).map(|_| moves(&mut h)).eq([true, true, false]));
    // A card that is always slow gets few tries.
    device.slow.store(0, Ordering::Relaxed);
    h.st.tilt.mover.refused_long_ago();
    time(1_000_000);
    let mut drawn = 0;
    for _ in 0..200 {
        drawn += u32::from(moves(&mut h));
        h.st.tilt.mover.refused_long_ago();
    }
    assert!(drawn <= FAULTS * SLOW * (LEAST + 1) && !card.usable(), "{drawn}");
}

/// Starts and stops, a zoom, a tilt, another size of the window and another zoom
/// of the system, in any order: each frame on the screen is near the picture of
/// the processor for the same moment.
#[test]
fn each_frame_is_near_the_picture_of_the_processor() {
    let Some(state) = hardware() else { return };
    let card = Card::new(&state.device, &state.queue).expect("the pipelines");
    let new_screen = |h: &mut crate::test_util::Harness| {
        h.ctx = egui::Context::default();
        Screen {
            shot: card.shot(4, 4).expect("a screen"),
            card: Card::new(&state.device, &state.queue).expect("the pipelines"),
            state: &state,
            pipeline_ready: h.ctx.clone(),
        }
    };
    let mut h = view(&shared(&state));
    let mut screen = new_screen(&mut h);
    // The same view with no card, always at rest.
    let mut plain = view(&Shared::default());
    let mut plain_screen = new_screen(&mut plain);
    let (mut by_card, mut largest) = (0, 0.0f64);
    let mut last = (egui::Vec2::ZERO, 0.0);
    for k in 0..90u32 {
        let ppp = [1.0, 1.25, 1.5, 2.0][(k / 23) as usize];
        let size = egui::vec2(520.0 + 24.0 * (k % 23 / 6) as f32, 420.0 - 13.0 * (k % 23 / 9) as f32);
        for s in [&mut screen, &mut plain_screen] {
            let px = |v: f32| (v * ppp).round() as u32;
            if last != (size, ppp) {
                s.shot = card.shot(px(size.x), px(size.y)).expect("a screen");
            }
        }
        last = (size, ppp);
        // Two frames move, then two are at rest, with other steps between.
        let moves = k % 5 < 2 || k % 7 == 0;
        for x in [&mut h, &mut plain] {
            let cam = &mut x.st.tilt.camera;
            if moves && k > 3 {
                cam.turn_deg += 4.0;
                cam.tilt_deg = f64::from(k % 13) * 5.0;
                cam.px_per_mm *= if k % 20 < 10 { 1.02 } else { 0.98 };
            }
        }
        if moves && k > 3 {
            h.st.tilt.moved_now();
        } else {
            h.st.tilt.at_rest();
        }
        h.st.stitch_tiles.sync = k % 23 < 6;
        let out = frame_in(&mut h, vec![], size, ppp);
        let now = screen.draw(out);
        by_card += u32::from(h.st.tilt.mover.on_screen().is_some());
        let out = frame_in(&mut plain, vec![], size, ppp);
        let right = plain_screen.draw(out);
        let d = difference(&right, &now);
        if std::env::var("EMB_SAVE").is_ok() {
            println!(
                "{k} {ppp} {size:?} moves {moves} card {}: {d:.4?}",
                h.st.tilt.mover.on_screen().is_some()
            );
            save(&format!("near-{k:02}"), &[&right, &now]);
        }
        // (A surface for another detail comes a while after the zoom.)
        if k > 6 {
            assert!(d.light.abs() < 0.03 && d.areas < 0.06, "{k}: {d:?}");
        }
        largest = largest.max(d.areas);
    }
    println!("{by_card} of 90 frames by the card, the largest difference {largest:.4}");
    assert!(by_card > 40, "{by_card}");
}
