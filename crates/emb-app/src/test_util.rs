//! Test harness: runs the canvas headless and sends real pointer and key events.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use emb_geom::Point;
use emb_model::{HoopCatalog, MachineCatalog, ObjectId};

use crate::app::AppState;
use crate::canvas;
use crate::manipulate::ViewMap;

pub const SCREEN: Vec2 = Vec2::new(1000.0, 700.0);

/// The canvas of the harness: all of the screen.
pub fn screen_rect() -> Rect {
    Rect::from_min_size(Pos2::ZERO, SCREEN)
}

/// A touch of finger `id` (as eframe sends on a touch screen).
pub fn touch(id: u64, phase: egui::TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(id),
        phase,
        pos,
        force: None,
    }
}

/// The events of a frame that tell the program that the screen is a touch
/// screen (a finger that touches and stops at once).
pub fn touch_screen() -> Vec<Event> {
    vec![
        touch(0, egui::TouchPhase::Start, Pos2::ZERO),
        touch(0, egui::TouchPhase::Cancel, Pos2::ZERO),
    ]
}

/// The names (or values) and places of the widgets for a screen reader in
/// the output of a frame (menus included). The context must have the
/// screen reader tree on (`Context::enable_accesskit`).
pub fn reader_nodes(out: &egui::FullOutput) -> Vec<(String, Rect)> {
    let Some(update) = &out.platform_output.accesskit_update else {
        return Vec::new();
    };
    update
        .nodes
        .iter()
        .filter_map(|(_, n)| {
            let b = n.bounds()?;
            let rect = Rect::from_min_max(Pos2::new(b.x0 as f32, b.y0 as f32), Pos2::new(b.x1 as f32, b.y1 as f32));
            Some((n.label().or(n.value())?.to_string(), rect))
        })
        .collect()
}

/// The side panels in the dock are in their columns (`app::SIDE_GROUPS`,
/// ADR 0246): the panels of each side in one place, the two sides in
/// different places, and the panel of each column there.
pub fn side_groups(dock: &egui_dock::DockState<crate::app::Tab>) -> bool {
    let mut places = Vec::new();
    for side in [crate::app::Side::Right, crate::app::Side::Left] {
        let docked: Vec<_> = side.panels().iter().filter_map(|t| dock.find_tab(t)).collect();
        let column = side.panels()[0];
        if dock.find_tab(&column).is_none()
            || !docked
                .iter()
                .all(|p| (p.surface, p.node) == (docked[0].surface, docked[0].node))
        {
            return false;
        }
        places.push((docked[0].surface, docked[0].node));
    }
    places[0] != places[1]
}

/// A context after one empty frame, so it has its fonts. On macOS,
/// `Context::format_shortcut` reads the fonts (to show ⌘ and ⌥), and a new
/// context has none until its first frame.
pub fn ready_context() -> egui::Context {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(RawInput::default(), |_| {});
    out.textures_delta.clear();
    ctx
}

pub struct Harness {
    pub ctx: egui::Context,
    pub st: AppState,
}

impl Harness {
    pub fn new() -> Self {
        // The tests of the harness are on the reference machine.
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.start_on_machine("husqvarna_topaz20", None);
        st.add_sample_objects();
        st.selection.clear();
        let mut h = Harness {
            ctx: egui::Context::default(),
            st,
        };
        h.frame(vec![]); // The first frame fits the view.
        h
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        self.run(events);
    }

    /// One frame with `events`, and what it gives out.
    fn run(&mut self, events: Vec<Event>) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let st = &mut self.st;
        let mut out = self.ctx.run_ui(input, |ui| {
            // As in the app: shortcuts first, then the canvas.
            st.handle_shortcuts(&ui.ctx().clone());
            egui::CentralPanel::no_frame().show(ui, |ui| canvas::show(ui, st));
            crate::palette::window(&ui.ctx().clone(), st);
        });
        out.textures_delta.clear();
        out
    }

    pub fn map(&self) -> ViewMap {
        ViewMap::new(
            Rect::from_min_size(Pos2::ZERO, SCREEN),
            self.st.view,
            self.st.doc.design(),
        )
    }

    pub fn screen(&self, p: Point) -> Pos2 {
        self.map().to_screen(p)
    }

    /// Press at `from`, move in steps to `to`, release.
    pub fn drag(&mut self, button: PointerButton, from: Pos2, to: Pos2, mods: Modifiers) {
        let ev = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: mods,
        };
        self.frame(vec![Event::ModifiersChanged(mods), Event::PointerMoved(from)]);
        self.frame(vec![ev(from, true)]);
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            self.frame(vec![Event::PointerMoved(from + (to - from) * t)]);
        }
        self.frame(vec![ev(to, false)]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    }

    /// Two fingers on a touch screen: from `a.0` and `b.0` to `a.1` and
    /// `b.1` in steps, then up. As eframe does on a touch screen, the first
    /// finger also moves and presses the pointer.
    pub fn pinch(&mut self, a: (Pos2, Pos2), b: (Pos2, Pos2)) {
        use egui::TouchPhase;
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![
            Event::PointerMoved(a.0),
            button(a.0, true),
            touch(0, TouchPhase::Start, a.0),
            touch(1, TouchPhase::Start, b.0),
        ]);
        // egui starts a gesture of two fingers in the frame after they are
        // down; real fingers move in small steps from there.
        self.frame(vec![touch(0, TouchPhase::Move, a.0), touch(1, TouchPhase::Move, b.0)]);
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            let (pa, pb) = (a.0 + (a.1 - a.0) * t, b.0 + (b.1 - b.0) * t);
            self.frame(vec![
                Event::PointerMoved(pa),
                touch(0, TouchPhase::Move, pa),
                touch(1, TouchPhase::Move, pb),
            ]);
        }
        self.frame(vec![touch(1, TouchPhase::End, b.1)]);
        self.frame(vec![
            button(a.1, false),
            touch(0, TouchPhase::End, a.1),
            Event::PointerGone,
        ]);
        self.frame(vec![]);
    }

    pub fn click(&mut self, button: PointerButton, at: Pos2) {
        let ev = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
    }

    pub fn id(&self, i: usize) -> ObjectId {
        self.st.doc.design().objects()[i].id
    }

    pub fn center_of(&self, id: ObjectId) -> Point {
        self.st.doc.design().bbox_of(&[id]).unwrap().center()
    }
}

impl Harness {
    /// One frame with no input; the widgets for a screen reader (see
    /// `reader_nodes`).
    pub fn reader_nodes(&mut self) -> Vec<(String, Rect)> {
        self.ctx.enable_accesskit();
        reader_nodes(&self.run(vec![]))
    }

    /// The place of the widget with the name `start…` (see `reader_nodes`).
    pub fn widget(&mut self, start: &str) -> Option<Rect> {
        self.reader_nodes()
            .into_iter()
            .find(|(l, _)| l.starts_with(start))
            .map(|(_, r)| r)
    }

    /// A harness with an empty design (no sample objects).
    pub fn empty() -> Self {
        let mut h = Self::new();
        h.st.new_design();
        h.frame(vec![]);
        h
    }

    /// A key with modifiers, down and up. The Find a command window draws too.
    pub fn press(&mut self, modifiers: Modifiers, key: Key) {
        let ev = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![Event::ModifiersChanged(modifiers), ev(true)]);
        self.frame(vec![ev(false), Event::ModifiersChanged(Modifiers::NONE)]);
    }

    pub fn key(&mut self, key: Key) {
        let ev = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
    }
}

/// Logos as a picture program saves them, for the picture tools (ADR
/// 0193): a clear background whose color under the clear is black, and
/// soft edges (an edge pixel has the alpha of the part that the shape
/// covers).
pub mod logos {
    use image::{Rgba, RgbaImage};

    pub const YELLOW: emb_model::Rgb = emb_model::Rgb(207, 196, 0);
    pub const GREEN: emb_model::Rgb = emb_model::Rgb(47, 75, 33);

    fn cover(d: f64) -> f64 {
        (0.5 - d).clamp(0.0, 1.0)
    }

    /// A black logo, 200 × 100 px: a ring (radius 40 px, hole radius 24 px)
    /// with its center at (50, 50), and a bar 16 px high from x = 110 to the
    /// right edge. An edge pixel has a gray shade from 0 to 40 (more than 32
    /// colors, as an exported logo has).
    pub fn black() -> RgbaImage {
        RgbaImage::from_fn(200, 100, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let r = (fx - 50.0).hypot(fy - 50.0);
            let ring = (r - 40.0).max(24.0 - r);
            let bar = (110.0 - fx).max((fy - 50.0).abs() - 8.0);
            let c = cover(ring.min(bar));
            if c <= 0.0 {
                return Rgba([0, 0, 0, 0]);
            }
            let shade = if c < 1.0 { ((x * 7 + y * 13) % 41) as u8 } else { 0 };
            Rgba([shade, shade, shade, (c * 255.0).round() as u8])
        })
    }

    /// A round badge, 200 × 200 px: clear corners, a yellow-green outer
    /// ring (90 % to 100 % of the radius) that touches the four edges, a
    /// dark green band (70 % to 90 %), a yellow-green inner ring (62 % to
    /// 70 %) and a white center. The outer edge is soft.
    pub fn badge() -> RgbaImage {
        RgbaImage::from_fn(200, 200, |x, y| {
            let r = (f64::from(x) + 0.5 - 100.0).hypot(f64::from(y) + 0.5 - 100.0) / 100.0;
            let alpha = cover((r - 1.0) * 100.0);
            if alpha <= 0.0 {
                return Rgba([0, 0, 0, 0]);
            }
            let c = match r {
                r if r > 0.9 => YELLOW,
                r if r > 0.7 => GREEN,
                r if r > 0.62 => YELLOW,
                _ => emb_model::Rgb(255, 255, 255),
            };
            Rgba([c.0, c.1, c.2, (alpha * 255.0).round() as u8])
        })
    }

    /// A harness with `img` as the backdrop, 100 mm wide, its top-left
    /// corner at (0, 0), and no design rotation.
    pub fn harness(img: &RgbaImage) -> super::Harness {
        let mut h = super::Harness::empty();
        let png = emb_art::encode_png(img).unwrap();
        h.st.doc.edit("Add backdrop", |d| {
            let mut b = emb_model::Backdrop::new("logo.png", png, img.dimensions(), emb_geom::Point::ZERO, 100.0);
            b.origin = emb_geom::Point::ZERO;
            d.backdrop = Some(b);
            d.rotation = Default::default();
        });
        h
    }
}

/// Adds a filled square of 20 mm with its left side at `x`.
pub fn rect_at(h: &mut Harness, x: f64) -> emb_model::ObjectId {
    use emb_geom::{BBox, Path, Point};
    h.st.doc.edit("Add", |d| {
        let t = d.thread_for_color(emb_model::Rgb(200, 0, 0));
        d.add_object(
            t,
            emb_model::ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0))),
                holes: Vec::new(),
                params: Default::default(),
            },
        )
    })
}
