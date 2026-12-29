//! The measures and the tests of the web version: the address of the page
//! says what to do (`tools/web-harness.mjs`, `tools/web-bench.mjs`).

use std::sync::Mutex;

use wasm_bindgen::JsCast;

use crate::app::AppState;

/// The measures: `?stress=<stitches>` opens a synthetic design
/// with about that many stitches (`emb_render::stress`), `look=` sets the
/// thread look (`flat`, `fast`, `good`, `best`), and `bench=` draws frames
/// with no pause (`still`, `pan` or `zoom`) and writes the frame times to
/// `window.shokujodxStats` (JSON) for the test page.
struct Bench {
    mode: String,
    last: Option<crate::clock::Instant>,
    frames: u32,
    total_ms: f64,
    slowest_ms: f64,
    load_ms: f64,
}

static BENCH: Mutex<Option<Bench>> = Mutex::new(None);

/// The value of `key` in the query of the address of the page.
pub(super) fn param(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search
        .trim_start_matches('?')
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
}

/// Fetches `url` (a file next to the page) as if the user uploaded it, and
/// then exports the design in the format `export`.
fn fetch_as_upload(url: String, export: Option<String>) {
    // Only a file of this site ("./"): a link of a stranger must not put a
    // file of another site in the designs of the user.
    let url = format!("./{url}");
    wasm_bindgen_futures::spawn_local(async move {
        let Some(window) = web_sys::window() else { return };
        let Ok(response) = super::wait(window.fetch_with_str(&url).into()).await else {
            return;
        };
        let Ok(response) = response.dyn_into::<web_sys::Response>() else {
            return;
        };
        let Ok(buffer) = response.array_buffer() else { return };
        let Ok(buffer) = super::wait(buffer.into()).await else {
            return;
        };
        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
        let name = url.rsplit('/').next().unwrap_or("design").to_string();
        super::later(move |st| {
            match super::files::keep_upload(&name, &bytes) {
                Ok(p) => super::files::open(st, &p),
                Err(e) => st.message = e,
            }
            let format = export.and_then(|ext| {
                crate::export::Format::ALL
                    .into_iter()
                    .find(|f| f.ext().eq_ignore_ascii_case(&ext))
            });
            if let Some(f) = format {
                let path = crate::dialog::download_path(&format!("{}.{}", st.doc.design().name, f.ext()));
                if let Err(e) = st.export_to(&path, f) {
                    st.message = e;
                }
            }
        });
    });
}

/// The first frame: the measures that the address asks for.
pub(super) fn first_frame(st: &mut AppState) {
    let mut load_ms = 0.0;
    if let Some(url) = param("open") {
        st.ask_machine = None;
        st.show_start = false;
        st.focus_canvas = true;
        fetch_as_upload(url, param("export"));
    }
    if let Some(text) = param("letter") {
        let text = js_sys::decode_uri_component(&text)
            .ok()
            .and_then(|t| t.as_string())
            .unwrap_or(text);
        st.ask_machine = None;
        st.show_start = false;
        st.focus_canvas = true;
        let t = crate::clock::Instant::now();
        let dialog = crate::lettering::LetteringDialog::new(
            emb_geom::Point::new(-60.0, 0.0),
            &text,
            emb_model::FontRef::new("Lato", "Bold"),
            20.0,
        );
        st.finish_lettering(dialog, true);
        load_ms = t.elapsed().as_secs_f64() * 1000.0;
    }
    if let Some(n) = param("stress").and_then(|v| v.parse::<usize>().ok()) {
        let t = crate::clock::Instant::now();
        let s = emb_render::stress::make(n.min(5_000_000));
        let d = emb_model::design_from_stitches(&s, "Stress");
        st.start_design(d);
        load_ms = t.elapsed().as_secs_f64() * 1000.0;
        st.ask_machine = None;
        st.show_start = false;
        st.focus_canvas = true;
        let ids: Vec<_> = st.doc.design().objects().iter().map(|o| o.id).collect();
        if let Some(b) = st.doc.design().bbox_of(&ids) {
            st.zoom_to = Some(b);
        }
    }
    if let Some(look) = param("look") {
        st.show_thread_look = true;
        let l = &mut st.settings.look;
        l.measured = true;
        match look.as_str() {
            "flat" => l.three_d = false,
            "fast" => {
                l.three_d = true;
                l.set_quality(crate::viewtools::Quality::Fast);
            }
            "good" => {
                l.three_d = true;
                l.set_quality(crate::viewtools::Quality::Good);
            }
            _ => {
                l.three_d = true;
                l.set_quality(crate::viewtools::Quality::Best);
            }
        }
    }
    if let Some(mode) = param("bench") {
        st.ask_machine = None;
        st.show_start = false;
        st.focus_canvas = true;
        if let Ok(mut b) = BENCH.lock() {
            *b = Some(Bench {
                mode,
                last: None,
                frames: 0,
                total_ms: 0.0,
                slowest_ms: 0.0,
                load_ms,
            });
        }
    }
}

/// A frame of the measure: the time since the frame before, a small pan or
/// zoom, and the next frame at once.
pub(super) fn frame(st: &mut AppState, ctx: &eframe::egui::Context) {
    bench_frame(st, ctx);
    probe(st, ctx);
}

fn bench_frame(st: &mut AppState, ctx: &eframe::egui::Context) {
    let Ok(mut guard) = BENCH.lock() else { return };
    let Some(b) = guard.as_mut() else { return };
    let now = crate::clock::Instant::now();
    if let Some(last) = b.last {
        let ms = now.duration_since(last).as_secs_f64() * 1000.0;
        b.frames += 1;
        b.total_ms += ms;
        b.slowest_ms = b.slowest_ms.max(ms);
    }
    b.last = Some(now);
    let k = f64::from(b.frames % 120);
    match b.mode.as_str() {
        "pan" => st.view.center.x += if k < 60.0 { 0.5 } else { -0.5 } / st.view.zoom.max(0.01),
        "zoom" => st.view.zoom *= if k < 60.0 { 1.01 } else { 1.0 / 1.01 },
        _ => {}
    }
    if b.frames % 30 == 0 && b.frames > 0 {
        let tiles = &st.stitch_tiles.stats;
        let stats = serde_json::json!({
            "mode": b.mode,
            "frames": b.frames,
            "mean_ms": b.total_ms / f64::from(b.frames),
            "slowest_ms": b.slowest_ms,
            "load_ms": b.load_ms,
            // The tiles: the longest job, the work of a million pixels of
            // the surface, and the tiles made in parts.
            "tile_ms": tiles.tile_ms,
            "tile_slowest_ms": tiles.slowest_ms,
            "tile_ms_per_mpx": tiles.ms_per_mpx,
            "tiles_in_parts": tiles.assembled,
            "tile_parts": tiles.assembly_parts,
        })
        .to_string();
        if let Some(w) = web_sys::window() {
            let _ = js_sys::Reflect::set(&w, &"shokujodxStats".into(), &stats.into());
        }
    }
    ctx.request_repaint();
}

/// `?probe=1` (also `?touch=1`, the test of touches of web/index.html): the
/// state of the view for a test of the page (`window.shokujodxView`,
/// JSON), each frame.
static PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// All commands, for a test that runs each one: the id, the name in English
/// and `true` if it can run now (`window.shokujodxCommands`, JSON). The test
/// puts an id in `window.shokujodxRun`.
fn commands(st: &mut AppState, ctx: &eframe::egui::Context, w: &web_sys::Window) {
    let key = "shokujodxRun".into();
    let Some(want) = js_sys::Reflect::get(w, &key).ok().and_then(|v| v.as_string()) else {
        return;
    };
    let _ = js_sys::Reflect::delete_property(w, &key);
    // The buttons of some windows, for the tests.
    if want == "picture: next" {
        if let Some(w) = st.wizard.as_mut() {
            w.go_on();
        }
        return;
    }
    if let Some(id) = want.strip_prefix("help: ") {
        st.open_help(id, None);
        return;
    }
    if let Some(name) = want.strip_prefix("show: ") {
        st.show_link(name);
        return;
    }
    if let Some(name) = want.strip_prefix("try: ") {
        st.try_it(name);
        return;
    }
    if want == "lesson: do it" || want == "lesson: next" {
        st.lesson_does_it(ctx, want.ends_with("next"));
        return;
    }
    if let Some(id) = want.strip_prefix("lesson: ") {
        st.start_lesson(id, 0);
        return;
    }
    if let Some(code) = want.strip_prefix("language: ") {
        let mut s = st.settings.clone();
        s.language = code.into();
        st.set_settings(s);
        return;
    }
    if let Some(name) = want.strip_prefix("sample: ") {
        st.open_sample(name);
        return;
    }
    if let Some(what) = want.strip_prefix("all data: ") {
        super::data::act_on_all(st, what);
        return;
    }
    let all = crate::ribbon::all_commands().into_iter().map(|(c, ..)| c);
    let all = all.chain(crate::ribbon::file_commands().into_iter().map(|(c, _)| c));
    let info = crate::ribbon::SelInfo::of(st);
    let mut list = Vec::new();
    for c in all {
        let id = format!("{c:?}");
        if id == want {
            st.message.clear();
            st.run(c, ctx);
            return;
        }
        list.push((id, c.meta().1, st.can(c, &info)));
    }
    let list = serde_json::to_string(&list).unwrap_or_default();
    let _ = js_sys::Reflect::set(w, &"shokujodxCommands".into(), &list.into());
}

fn probe(st: &mut AppState, ctx: &eframe::egui::Context) {
    if !*PROBE.get_or_init(|| param("probe").is_some() || param("touch").is_some()) {
        return;
    }
    if let Some(w) = web_sys::window() {
        commands(st, ctx, &w);
    }
    let (touching, middle, pointer) = ctx.input(|i| {
        (
            i.any_touches(),
            i.multi_touch().map(|t| t.center_pos),
            i.pointer.latest_pos(),
        )
    });
    let rect = ctx.content_rect();
    let stitches = st.shown_plan().plan.stitches.records.len();
    // The middle of each object on the screen (points), for a test to tap.
    let d = st.doc.design();
    let middles: Vec<[f32; 2]> = st.canvas_rect.map_or_else(Vec::new, |r| {
        let map = crate::manipulate::ViewMap::new(r, st.view, d);
        d.objects()
            .iter()
            .filter_map(|o| d.bbox_of(&[o.id]))
            .map(|b| {
                let p = map.to_screen(b.center());
                [p.x, p.y]
            })
            .collect()
    });
    let state = serde_json::json!({
        "tool": st.tool.label(),
        "message": st.message,
        "notice": st.notice.as_ref().map(|n| format!("{}: {}", n.title, n.lines.join(" "))),
        "recovery": st.recovery.len(),
        "plan_waits": st.plan_waits,
        "stitches": stitches,
        "kiosk": st.kiosk.is_some(),
        "waits": super::work::asking(),
        "lesson": st.lesson.as_ref().map(crate::lesson::Lesson::at_now),
        "language": crate::i18n::current(),
        "font": st.letter_font.label(),
        "look": st.show_thread_look,
        "zoom": st.view.zoom,
        "cx": st.view.center.x,
        "cy": st.view.center.y,
        "gesture": st.touch_gesture,
        "simple": st.settings.simple_mode,
        "text_scale": st.settings.text_scale,
        "undo": st.doc.undo_len(),
        "objects": st.doc.design().objects().len(),
        "kinds": st.doc.design().objects().iter().map(|o| o.type_name()).collect::<Vec<_>>(),
        "lettering": st.lettering_dialog.as_ref().map(|d| d.text.clone()),
        "selected": st.selection.len(),
        "middles": middles,
        "touching": touching,
        "middle": middle.map(|p| [p.x, p.y]),
        "pointer": pointer.map(|p| [p.x, p.y]),
        "canvas": st.canvas_rect.map(|r| [r.min.x, r.min.y, r.max.x, r.max.y]),
        "egui": [ctx.zoom_factor(), ctx.pixels_per_point(), rect.width(), rect.height()],
    });
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &"shokujodxView".into(), &state.to_string().into());
    }
}
