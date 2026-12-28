//! Two designs side by side, and both can be changed (P30 Milestone 6, ADR
//! 0318).
//!
//! One design is the active one, as before: its state is in the fields of
//! [`AppState`], and each window, panel and command works on it. The design
//! in the other view waits in its tab ([`crate::tabs::DocSlot`]), and what
//! its view shows waits in [`ViewState`]. To draw the other view, the two
//! change places for the time of the drawing ([`AppState::with_other`]), and
//! nothing of the active design is within reach then.
//!
//! A press in the other view makes it the active one. The change goes
//! through [`AppState::switch_tab`], the one door from one design to another:
//! it ends the windows, the drags and the previews of the design before.

use std::sync::Arc;

use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke};

use crate::a11y::Named;
use crate::app::{AppState, Tab};
use crate::canvas::MeshLook;
use crate::i18n::{fill, tr};
use crate::tabs::DocSlot;

/// The two views in the program (see the module text).
#[derive(Default)]
pub struct Beside {
    pub pair: Option<Pair>,
    /// The design (`doc_id`) that becomes the active one at the start of a
    /// next frame, when no field has the keyboard ([`AppState::beside_tick`]).
    pending: Option<u64>,
    /// The frames that it waited.
    waited: u32,
    /// The design on the canvas in the last frame.
    seen: Option<u64>,
    /// The last pass where a field had the keyboard.
    focus_pass: Option<u64>,
    /// A press in the other view made it the active one, and the button is
    /// still down: a click does no more, but a drag of an object works.
    pub entering: bool,
    /// The drag that began with that press has started.
    pub entered_drag: bool,
    /// The canvas draws the view that is not the active one: it takes no
    /// input for the tools.
    pub watching: bool,
    /// The view that is drawn now (`true`: the second one).
    drawing: Option<bool>,
    /// Objects that a drag takes to another design.
    pub carrying: crate::carry::Carrying,
    /// A clipart item that was dropped on the other view, and the place on
    /// the screen: it goes in when that view is the active one.
    clipart: Option<(std::path::PathBuf, Pos2)>,
    /// The stitches of the view that is not the active one, from the last
    /// frame: they change seldom.
    mesh: Option<(MeshKey, Arc<egui::Mesh>)>,
}

/// What the mesh of the stitches of a view comes from.
struct MeshKey {
    rect: Rect,
    view: crate::canvas::CanvasView,
    segments: Segments,
    jumps: bool,
    look: MeshLook,
    light: emb_render::thread3d::Lighting,
    limit: usize,
}

type Segments = Arc<Vec<(emb_render::Segment, Color32)>>;

impl MeshKey {
    fn same(&self, o: &MeshKey) -> bool {
        Arc::ptr_eq(&self.segments, &o.segments)
            && (self.rect, self.view, self.jumps, self.look) == (o.rect, o.view, o.jumps, o.look)
            && (self.light, self.limit) == (o.light, o.limit)
    }
}

/// The mesh of the stitches `segments` for the canvas. The one of the view
/// that is not the active one stays until something of it changes.
pub(crate) fn plan_mesh(
    st: &mut AppState,
    rect: Rect,
    segments: &Segments,
    look: MeshLook,
    table: &emb_render::thread3d::ShadeTable,
) -> Arc<egui::Mesh> {
    let key = MeshKey {
        rect,
        view: st.view,
        segments: segments.clone(),
        jumps: st.show_jumps,
        look,
        light: table.lighting,
        limit: st.mesh_limit(),
    };
    let make = |k: &MeshKey| {
        Arc::new(crate::canvas::fitted_mesh_with(k.rect, &k.view, &k.segments, k.jumps, k.look, table, k.limit).0)
    };
    if !st.beside.watching {
        return make(&key);
    }
    match &st.beside.mesh {
        Some((k, mesh)) if k.same(&key) => mesh.clone(),
        _ => {
            let mesh = make(&key);
            st.beside.mesh = Some((key, mesh.clone()));
            mesh
        }
    }
}

/// How the two views lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Side by side.
    Row,
    /// One over the other.
    Column,
    /// A small screen: one view at a time, each a tab.
    One,
}

/// The most frames that a change of the active design waits for a field.
const FIELD_FRAMES: u32 = 8;

/// A view has at least this width and height, in points.
const VIEW_MIN: f32 = 300.0;

/// The layout of two views in a region of this size.
pub fn layout_for(size: egui::Vec2) -> Layout {
    let (row, column) = (size.x >= 2.0 * VIEW_MIN, size.y >= 2.0 * VIEW_MIN);
    match (row, column) {
        (true, true) if size.x < size.y => Layout::Column,
        (true, _) => Layout::Row,
        (false, true) => Layout::Column,
        (false, false) => Layout::One,
    }
}

/// Two open designs, each in its view.
pub struct Pair {
    /// The design (`doc_id`) in the view that is not the active one.
    pub other: u64,
    /// The active design is in the second view (right or below).
    pub second: bool,
    /// What the other view shows (see [`ViewState`]).
    pub(crate) rest: Box<ViewState>,
    /// The places of the two canvases in the last frame.
    pub rects: [Option<Rect>; 2],
    /// The part of the region that the first view has.
    pub share: f32,
    /// The layout in the dock now, and the view whose tab was put in front.
    laid: Option<Layout>,
    below: bool,
    front: Option<bool>,
}

impl Pair {
    /// The second view for the session file; `tab`: its place in the list.
    pub(crate) fn entry(&self, tab: usize) -> crate::backup::BesideEntry {
        crate::backup::BesideEntry {
            tab,
            second: self.second,
            share: self.share,
            options: self.rest.options,
        }
    }
}

/// What a view of a design has of its own: the View options, the stitch
/// player, the tilt view, and the pictures made for its canvas. The fields
/// have the names of the fields of [`AppState`] that they change places with
/// ([`AppState::exchange_views`]).
pub(crate) struct ViewState {
    /// The View options as the settings keep them for this view.
    options: crate::viewtools::ViewOptions,
    show_through: bool,
    show_high_thread: bool,
    show_travel: bool,
    player: crate::player::Player,
    tilt: crate::tilt::TiltView,
    parts_view: crate::parts_view::PartsView,
    pub(crate) fit_requested: bool,
    canvas_rect: Option<Rect>,
    pan_jump: Option<(egui::Vec2, u8)>,
    pan_raw: bool,
    plan_waits: bool,
    plan_change: (u64, std::time::Instant),
    density_cache: Option<crate::density::DensityCache>,
    check_cache: crate::checks::CheckCache,
    stone_cache: crate::bling::StoneCache,
    fabric_tex: Option<crate::viewtools::FabricTexture>,
    product_tex: Option<crate::product::ProductTexture>,
    product_bad: Option<usize>,
    product_extras: crate::product::Extras,
    fit_product: bool,
    stitch_edit: crate::stitch_edit::StitchEdit,
    info_cache: Option<(
        u64,
        f64,
        crate::workspace::Units,
        std::sync::Arc<crate::info::DesignInfo>,
    )>,
}

impl ViewState {
    /// A new view with the View options `options`.
    fn new(options: crate::viewtools::ViewOptions) -> Self {
        ViewState {
            options,
            show_through: false,
            show_high_thread: false,
            show_travel: false,
            player: Default::default(),
            tilt: Default::default(),
            parts_view: Default::default(),
            fit_requested: true,
            canvas_rect: None,
            pan_jump: None,
            pan_raw: false,
            plan_waits: false,
            plan_change: (0, std::time::Instant::now()),
            density_cache: None,
            check_cache: Default::default(),
            stone_cache: Default::default(),
            fabric_tex: None,
            product_tex: None,
            product_bad: None,
            product_extras: Default::default(),
            fit_product: false,
            stitch_edit: Default::default(),
            info_cache: None,
        }
    }
}

/// The work on the active design that shows on its canvas. It waits here
/// while the other view is drawn, so that nothing of it shows there.
struct Aside {
    hovered: Option<emb_model::ObjectId>,
    drag: Option<crate::manipulate::DragOp>,
    drag_step: Option<(emb_model::MergeKey, emb_geom::Transform)>,
    zoom_to: Option<emb_geom::BBox>,
    tool: crate::draw::Tool,
    draw: crate::draw::DrawState,
    reshape: crate::reshape::ReshapeState,
    measure: Option<(emb_geom::Point, emb_geom::Point)>,
    guide_menu: Option<crate::guides::CanvasMenu>,
    guide_edit: Option<crate::guides::GuideEdit>,
    ref_line: Option<crate::copying::RefLine>,
    ghost: Option<crate::ghost::Ghost>,
    hoopings_ui: crate::hooping::HoopingUi,
    save_picture: crate::save_picture::SavePicture,
    sketch: Option<crate::sketch::SketchEdit>,
    quicker_dialog: Option<crate::quicker::QuickerDialog>,
    lettering_dialog: Option<crate::lettering::LetteringDialog>,
    pick: Option<crate::lettering::Pick>,
    cursor_mm: Option<emb_geom::Point>,
    mods: egui::Modifiers,
    edge_since: Option<f64>,
    touch_gesture: bool,
}

impl AppState {
    fn set_aside(&mut self) -> Aside {
        use std::mem::take;
        Aside {
            hovered: self.hovered.take(),
            drag: self.drag.take(),
            drag_step: self.drag_step.take(),
            zoom_to: self.zoom_to.take(),
            tool: std::mem::replace(&mut self.tool, crate::draw::Tool::Select),
            draw: take(&mut self.draw),
            reshape: take(&mut self.reshape),
            measure: self.measure.take(),
            guide_menu: self.guide_menu.take(),
            guide_edit: self.guide_edit.take(),
            ref_line: self.ref_line.take(),
            ghost: self.ghost.take(),
            hoopings_ui: take(&mut self.hoopings_ui),
            save_picture: take(&mut self.save_picture),
            sketch: self.sketch.take(),
            quicker_dialog: self.quicker_dialog.take(),
            lettering_dialog: self.lettering_dialog.take(),
            pick: self.pick.take(),
            cursor_mm: self.cursor_mm.take(),
            mods: self.mods,
            edge_since: self.edge_since.take(),
            touch_gesture: take(&mut self.touch_gesture),
        }
    }

    fn put_back(&mut self, a: Aside) {
        self.hovered = a.hovered;
        self.drag = a.drag;
        self.drag_step = a.drag_step;
        self.zoom_to = a.zoom_to;
        self.tool = a.tool;
        self.draw = a.draw;
        self.reshape = a.reshape;
        self.measure = a.measure;
        self.guide_menu = a.guide_menu;
        self.guide_edit = a.guide_edit;
        self.ref_line = a.ref_line;
        self.ghost = a.ghost;
        self.hoopings_ui = a.hoopings_ui;
        self.save_picture = a.save_picture;
        self.sketch = a.sketch;
        self.quicker_dialog = a.quicker_dialog;
        self.lettering_dialog = a.lettering_dialog;
        self.pick = a.pick;
        self.cursor_mm = a.cursor_mm;
        self.mods = a.mods;
        self.edge_since = a.edge_since;
        self.touch_gesture = a.touch_gesture;
    }

    /// The View options of this view and of the program: the split view, the
    /// overview and the drawing of vectors belong to the program, not to a
    /// view.
    fn options_of_view(&self, of: crate::viewtools::ViewOptions) -> crate::viewtools::ViewOptions {
        crate::viewtools::ViewOptions {
            split: self.show_split,
            overview: self.show_overview,
            draw_vectors: self.draw_vectors,
            ..of
        }
    }

    /// Changes the state of the view on the screen with `v`.
    fn exchange_views(&mut self, v: &mut ViewState) {
        // The Stitches option of a view with the player is the one of before
        // the player (`view_options`).
        let now = self.view_options();
        let ViewState {
            options,
            show_through,
            show_high_thread,
            show_travel,
            player,
            tilt,
            parts_view,
            fit_requested,
            canvas_rect,
            pan_jump,
            pan_raw,
            plan_waits,
            plan_change,
            density_cache,
            check_cache,
            stone_cache,
            fabric_tex,
            product_tex,
            product_bad,
            product_extras,
            fit_product,
            stitch_edit,
            info_cache,
        } = v;
        macro_rules! swap {
            ($($f:ident),*) => { $(std::mem::swap(&mut self.$f, $f);)* };
        }
        swap!(
            show_through,
            show_high_thread,
            show_travel,
            player,
            tilt,
            parts_view,
            fit_requested,
            canvas_rect,
            pan_jump,
            pan_raw,
            plan_waits,
            plan_change,
            density_cache,
            check_cache,
            stone_cache,
            fabric_tex,
            product_tex,
            product_bad,
            product_extras,
            fit_product,
            stitch_edit,
            info_cache
        );
        let next = self.options_of_view(std::mem::replace(options, now));
        self.apply_view_options(next);
        if self.player.shown {
            self.show_plan = true;
        }
        // The settings are not written here: the drawing of the other view
        // brings the options of the active view back at once.
        self.settings.view = next;
    }

    /// The tab of the design `doc_id`.
    pub fn tab_of_doc(&self, doc_id: u64) -> Option<usize> {
        (0..self.tabs.len()).find(|i| match &self.tabs[*i] {
            Some(s) => s.doc_id == doc_id,
            None => *i == self.active_tab && self.doc_id == doc_id,
        })
    }

    /// The design in the view that is not the active one.
    pub fn other_doc(&self) -> Option<u64> {
        self.beside.pair.as_ref().map(|p| p.other)
    }

    /// `text` with the name of the active design, while two show.
    pub(crate) fn with_design_name(&self, text: String) -> String {
        match self.beside.pair {
            Some(_) => format!("{}: {text}", self.tab_title(self.active_tab).0),
            None => text,
        }
    }

    /// The name of the design `doc_id`.
    pub fn doc_name(&self, doc_id: u64) -> String {
        self.tab_of_doc(doc_id)
            .map_or_else(String::new, |i| self.tab_title(i).0)
    }

    /// Runs `f` with the design and the view of the other view in place of
    /// the active ones, and with none of the work on the active design (a
    /// tool, a drag, a window). `f` draws: it does not change the design.
    pub(crate) fn with_other<R>(&mut self, f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
        let mut pair = self.beside.pair.take()?;
        let Some((i, mut slot)) = self
            .tab_of_doc(pair.other)
            .and_then(|i| Some((i, self.tabs[i].take()?)))
        else {
            self.beside.pair = Some(pair);
            return None;
        };
        let here = self.active_tab;
        let settings = self.settings.view;
        let aside = self.set_aside();
        self.exchange_slot(&mut slot);
        self.exchange_views(&mut pair.rest);
        self.tabs[here] = Some(slot);
        self.active_tab = i;
        self.beside.watching = true;
        let r = f(self);
        self.beside.watching = false;
        self.active_tab = here;
        let mut slot = self.tabs[here].take().expect("the slot of the active design");
        self.exchange_views(&mut pair.rest);
        self.exchange_slot(&mut slot);
        self.tabs[i] = Some(slot);
        self.put_back(aside);
        self.settings.view = settings;
        self.beside.pair = Some(pair);
        Some(r)
    }

    /// Changes the design on the screen with the one of `s`. Only for the
    /// drawing of the other view: a change of the active design goes through
    /// [`AppState::switch_tab`].
    fn exchange_slot(&mut self, s: &mut DocSlot) {
        let DocSlot {
            doc,
            file_path,
            view,
            view_history,
            selection,
            seq_collapsed,
            current_thread,
            stitch_cache,
            plan_view,
            backdrop_tex,
            view_filter,
            cursor,
            doc_id,
            convert_job,
            before_after,
        } = s;
        macro_rules! swap {
            ($($f:ident),*) => { $(std::mem::swap(&mut self.$f, $f);)* };
        }
        swap!(
            doc,
            file_path,
            view,
            view_history,
            selection,
            seq_collapsed,
            current_thread,
            stitch_cache,
            plan_view,
            backdrop_tex,
            view_filter,
            cursor,
            doc_id,
            convert_job,
            before_after
        );
    }

    /// The design of the other view is the active one now (`switch_tab` put
    /// it there): the views change places, and `left` is in the other view.
    pub(crate) fn entered_other(&mut self, left: u64) {
        let Some(mut p) = self.beside.pair.take() else { return };
        let written = self.settings.view;
        self.exchange_views(&mut p.rest);
        // The machine and the prices can be other ones now.
        self.info_cache = None;
        // The settings keep the options of the active view.
        let next = std::mem::replace(&mut self.settings.view, written);
        if next != written {
            let mut s = self.settings.clone();
            s.view = next;
            self.set_settings(s);
        }
        p.other = left;
        p.second = !p.second;
        self.beside.pair = Some(p);
    }

    /// Opens or closes the second view (View > Views > Other Design).
    pub fn show_other_design(&mut self) {
        if self.beside.pair.is_some() {
            self.close_pair();
            return;
        }
        let Some(tab) = (0..self.tab_count()).find(|i| *i != self.active_tab) else {
            self.message = tr(
                "Open a second design first (File > Open or New). For two views of one design, use View > Zoom > Views > New View.",
            )
            .into();
            return;
        };
        self.open_pair(tab);
    }

    /// Shows the design of tab `tab` in a second view.
    pub fn open_pair(&mut self, tab: usize) {
        let Some(other) = self.tabs.get(tab).and_then(Option::as_ref).map(|s| s.doc_id) else {
            return;
        };
        self.beside.pair = Some(Pair {
            other,
            second: false,
            rest: Box::new(ViewState::new(self.view_options())),
            rects: [None; 2],
            share: 0.5,
            laid: None,
            below: self.panels_below,
            front: None,
        });
        self.fit_requested = true;
    }

    /// The two views of the last time (the active design is in front again).
    pub(crate) fn restore_pair(&mut self, other: u64, e: &crate::backup::BesideEntry) {
        let Some(tab) = self.tab_of_doc(other).filter(|i| *i != self.active_tab) else {
            return;
        };
        let fit = self.fit_requested;
        self.open_pair(tab);
        self.fit_requested = fit;
        let options = self.options_of_view(e.options);
        if let Some(p) = &mut self.beside.pair {
            p.second = e.second;
            *p.rest = ViewState::new(options);
            // The place of each view comes back too.
            p.rest.fit_requested = false;
            if e.share.is_finite() {
                p.share = e.share.clamp(0.1, 0.9);
            }
        }
    }

    /// The most vertices of the stitches of one view: all views of a frame
    /// go in one buffer of the graphics card
    /// ([`crate::canvas::MAX_MESH_VERTICES`]).
    pub(crate) fn mesh_limit(&self) -> usize {
        crate::canvas::MAX_MESH_VERTICES / if self.beside.pair.is_some() { 2 } else { 1 }
    }

    /// One view again: the active design stays on the screen, and the other
    /// one stays open in its tab.
    pub fn close_pair(&mut self) {
        self.beside.pair = None;
        self.beside.pending = None;
        self.beside.entering = false;
        self.beside.clipart = None;
        self.beside.mesh = None;
    }

    /// Closes the second view (`second`) or the first one.
    pub fn close_view(&mut self, second: bool) {
        if let Some(p) = &self.beside.pair
            && p.second == second
            && let Some(i) = self.tab_of_doc(p.other)
        {
            self.switch_tab(i);
        }
        self.close_pair();
    }

    /// Shows the design of tab `i` in the second view (`second`) or in the
    /// first one. One design does not show in both.
    pub fn show_in_view(&mut self, second: bool, i: usize) {
        let Some(p) = &self.beside.pair else { return };
        let (active, other) = (p.second == second, p.other);
        let id = match self.tabs.get(i) {
            Some(Some(s)) => s.doc_id,
            Some(None) => self.doc_id,
            None => return,
        };
        let in_other_view = if active { other } else { self.doc_id };
        if id == in_other_view {
            self.message = fill(
                "{} shows in the other view already. For two views of one design, use View > Zoom > Views > New View.",
                &[&self.tab_title(i).0],
            );
        } else if active {
            self.switch_tab(i);
        } else if id != other
            && let Some(p) = &mut self.beside.pair
        {
            p.other = id;
            p.rest.fit_requested = true;
            p.rest.player = Default::default();
        }
    }

    /// Asks for the design `doc_id` as the active one: at the next frame, or
    /// a few frames later when a field has the keyboard now
    /// ([`AppState::beside_tick`]).
    pub fn ask_design(&mut self, doc_id: u64) {
        if self.beside.pending.replace(doc_id) != Some(doc_id) {
            self.beside.waited = 0;
        }
    }

    /// At the start of a frame: makes the design that a press asked for the
    /// active one. A field that has the keyboard gives it up first, and gets
    /// the frames in which it writes its text (egui tells it for two frames
    /// that it lost the keyboard): the text goes to the design that it was
    /// typed for.
    pub(crate) fn beside_tick(&mut self, ctx: &egui::Context) {
        let pass = ctx.cumulative_pass_nr();
        let focused = ctx.memory(|m| m.focused());
        if focused.is_some() {
            self.beside.focus_pass = Some(pass);
        }
        // The kiosk and a lesson have one view.
        if self.beside.pair.is_some() && (self.kiosk.is_some() || self.lesson.is_some()) {
            self.close_pair();
        }
        if let Some(p) = &self.beside.pair
            && (p.other == self.doc_id || self.tab_of_doc(p.other).is_none())
        {
            self.close_pair();
        }
        let Some(want) = self.beside.pending else { return };
        // (A field that takes the keyboard again in each frame does not hold
        // the change up for ever.)
        self.beside.waited += 1;
        let waits = self.beside.waited <= FIELD_FRAMES;
        if let Some(id) = focused.filter(|_| waits) {
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.request_repaint();
            return;
        }
        if waits && self.beside.focus_pass.is_some_and(|p| pass <= p + 2) {
            ctx.request_repaint();
            return;
        }
        self.beside.pending = None;
        if let Some(i) = self.tab_of_doc(want) {
            self.switch_tab(i);
        }
        self.landed();
        if let Some((path, pos)) = self.beside.clipart.take()
            && let Some(rect) = self.canvas_rect
        {
            let at = crate::manipulate::ViewMap::new(rect, self.view, self.doc.design()).to_design(pos);
            self.insert_clipart(&path, Some(at));
        }
    }

    /// A press of a tab: at once, or after a field wrote its text.
    pub(crate) fn press_tab(&mut self, ctx: &egui::Context, i: usize) {
        let pass = ctx.cumulative_pass_nr();
        let typed = ctx.memory(|m| m.focused()).is_some() || self.beside.focus_pass.is_some_and(|p| pass <= p + 2);
        match self.tabs.get(i).and_then(Option::as_ref).map(|s| s.doc_id) {
            Some(id) if typed => {
                self.ask_design(id);
                ctx.request_repaint();
            }
            _ => self.switch_tab(i),
        }
    }

    /// The button of the side panels is on the view at their side.
    pub(crate) fn has_side_handle(&self) -> bool {
        match self.beside.pair {
            Some(_) => self.beside.drawing == Some(true),
            None => !self.other_view,
        }
    }

    /// The canvas of the active design: another design than in the frame
    /// before, while a button is down, takes nothing of that press (a key can
    /// change the tab in a drag).
    pub(crate) fn see_design(&mut self, down: bool) {
        let before = self.beside.seen.replace(self.doc_id);
        if before.is_some_and(|b| b != self.doc_id) && down && !self.beside.entering {
            self.beside.entering = true;
            self.beside.entered_drag = true;
        }
    }

    /// The button of the press that made this view the active one is up.
    pub(crate) fn entering_done(&mut self) {
        self.beside.entering = false;
        self.beside.entered_drag = false;
    }
}

/// The canvas or the tilt view of the design on the screen.
fn canvas(ui: &mut egui::Ui, st: &mut AppState) {
    if st.tilt.on_canvas {
        crate::tilt::canvas(ui, st);
    } else {
        crate::canvas::show(ui, st);
    }
}

/// The first view (the canvas tab) or the second one.
pub fn pane(ui: &mut egui::Ui, st: &mut AppState, second: bool) {
    let Some(p) = &st.beside.pair else {
        if second {
            ui.weak(tr(
                "Use View > Zoom > Views > Other Design to show a second design here.",
            ));
        } else {
            canvas(ui, st);
        }
        return;
    };
    let active = p.second == second;
    // One view at a time: the view that comes to the front is the active one.
    if !active && p.laid == Some(Layout::One) && st.beside.pending.is_none() {
        let id = p.other;
        st.ask_design(id);
        ui.ctx().request_repaint();
    }
    ui.push_id(("beside", second), |ui| {
        header(ui, st, second, active);
        let rect = ui.available_rect_before_wrap();
        st.beside.drawing = Some(second);
        if active {
            canvas(ui, st);
        } else {
            let pressed = ui.rect_contains_pointer(rect)
                && ui.input(|i| {
                    i.pointer.button_pressed(PointerButton::Primary)
                        || i.pointer.button_pressed(PointerButton::Secondary)
                });
            if pressed && let Some(id) = st.other_doc() {
                st.ask_design(id);
                st.beside.entering = true;
                st.beside.entered_drag = false;
                ui.ctx().request_repaint();
            }
            st.with_other(|st| {
                let other_view = std::mem::replace(&mut st.other_view, true);
                canvas(ui, st);
                st.other_view = other_view;
            });
        }
        st.beside.drawing = None;
        // The frame of the active view.
        let stroke = if active {
            Stroke::new(3.0, ui.visuals().selection.bg_fill)
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        };
        ui.painter()
            .with_clip_rect(rect)
            .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
        if let Some(p) = &mut st.beside.pair {
            p.rects[usize::from(second)] = Some(rect);
        }
    });
}

/// The line over a view: its design, and the button that closes the view.
fn header(ui: &mut egui::Ui, st: &mut AppState, second: bool, active: bool) {
    let id = if active {
        st.doc_id
    } else {
        st.other_doc().unwrap_or_default()
    };
    let (name, modified) = st.tab_of_doc(id).map(|i| st.tab_title(i)).unwrap_or_default();
    let text = if modified { format!("● {name}") } else { name };
    let mut choose = None;
    let mut close = false;
    ui.horizontal(|ui| {
        let glyph = if active {
            egui_phosphor::regular::PENCIL_SIMPLE
        } else {
            egui_phosphor::regular::EYE
        };
        let tip = if active {
            tr("This design is the active one: the panels, the windows and the keys work on it.")
        } else {
            tr("Click in this view to work on this design.")
        };
        let mark = egui::RichText::new(glyph).size(15.0);
        let mark = if active { mark.strong() } else { mark.weak() };
        ui.label(mark).on_hover_text(tip);
        let label = egui::RichText::new(text);
        let label = if active { label.strong() } else { label.weak() };
        egui::ComboBox::from_id_salt("beside design")
            .selected_text(label)
            .truncate()
            .width((ui.available_width() - 40.0).clamp(80.0, 260.0))
            .show_ui(ui, |ui| {
                for i in 0..st.tab_count() {
                    let here = st.tab_of_doc(id) == Some(i);
                    if ui.selectable_label(here, st.tab_title(i).0).clicked() && !here {
                        choose = Some(i);
                    }
                }
            })
            .response
            .on_hover_text(tr("The design of this view"));
        close = ui
            .small_button("×")
            .on_hover_text(tr("Close this view. Its design stays open in its tab."))
            .named(tr("Close this view"))
            .clicked();
    });
    if let Some(i) = choose {
        st.show_in_view(second, i);
    }
    if close {
        st.close_view(second);
    }
}

/// The name of the active design, over a panel that works on it.
pub fn name_line(ui: &mut egui::Ui, st: &AppState) {
    if st.beside.pair.is_none() {
        return;
    }
    let name = st.doc_name(st.doc_id);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(egui_phosphor::regular::PENCIL_SIMPLE).strong());
        ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
    });
}

/// Puts the second view in the dock, and takes it out.
pub fn sync(dock: &mut egui_dock::DockState<Tab>, st: &mut AppState) {
    let Some(p) = &mut st.beside.pair else {
        if let Some(at) = dock.find_tab(&Tab::Other) {
            dock.remove_tab(at);
        }
        return;
    };
    // The region of the two views: it is the same in each layout.
    let region = match (p.laid, p.rects) {
        (Some(Layout::Row | Layout::Column), [Some(a), Some(b)]) => {
            let u = a.union(b);
            let part = match p.laid {
                Some(Layout::Row) => (b.left() + a.right()) / 2.0 - u.left(),
                _ => (b.top() + a.bottom()) / 2.0 - u.top(),
            };
            let all = if p.laid == Some(Layout::Row) {
                u.width()
            } else {
                u.height()
            };
            if all > 0.0 {
                p.share = (part / all).clamp(0.1, 0.9);
            }
            Some(u)
        }
        (Some(_), [a, b]) => a.or(b),
        (None, _) => st.canvas_rect,
    };
    let mut want = region.map_or(Layout::Row, |r| layout_for(r.size()));
    if p.below != st.panels_below {
        // The dock of the other side of the screen (ADR 0186): the places of
        // before are of another layout.
        p.below = st.panels_below;
        p.rects = [None; 2];
        p.laid = None;
        want = if st.panels_below { Layout::Column } else { Layout::Row };
    }
    let found = dock.find_tab(&Tab::Other);
    if p.laid != Some(want) || found.is_none() {
        if let Some(at) = found {
            dock.remove_tab(at);
        }
        let Some(at) = dock.find_tab(&Tab::Canvas) else { return };
        match want {
            Layout::Row => {
                dock[at.surface].split_right(at.node, p.share, vec![Tab::Other]);
            }
            Layout::Column => {
                dock[at.surface].split_below(at.node, p.share, vec![Tab::Other]);
            }
            Layout::One => dock[at.surface][at.node].append_tab(Tab::Other),
        }
        p.laid = Some(want);
        p.rects = [None; 2];
        p.front = None;
    }
    if want == Layout::One && p.front != Some(p.second) {
        p.front = Some(p.second);
        if let Some(at) = dock.find_tab(if p.second { &Tab::Other } else { &Tab::Canvas }) {
            let _ = dock.set_active_tab(at);
        }
    }
}

/// A clipart item that is dropped on the other view goes in its design.
pub(crate) fn take_clipart(st: &mut AppState, path: &std::path::Path, pos: Pos2) {
    st.beside.clipart = Some((path.to_path_buf(), pos));
    let id = st.doc_id;
    st.ask_design(id);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Each field of `AppState` has a place in one of these lists. A new
    /// field does not compile here until somebody decides where it belongs
    /// (ADR 0318): can it hold an object, a thread or a picture of one design
    /// while another one is active?
    #[allow(dead_code)]
    fn each_field_has_its_place(st: AppState) {
        let AppState {
            // The design itself: `DocSlot` (`take_slot`, `put_slot`, `exchange_slot`).
            doc: _,
            file_path: _,
            view: _,
            view_history: _,
            selection: _,
            seq_collapsed: _,
            current_thread: _,
            stitch_cache: _,
            plan_view: _,
            backdrop_tex: _,
            view_filter: _,
            cursor: _,
            doc_id: _,
            convert_job: _,
            before_after: _,
            // What a view has of its own: `ViewState` (`exchange_views`).
            show_artwork: _,
            show_plan: _,
            show_jumps: _,
            show_needle_points: _,
            show_functions: _,
            show_density: _,
            show_thread_look: _,
            show_applique_fabric: _,
            show_stones: _,
            show_vectors: _,
            dim_vectors: _,
            show_hoop: _,
            show_through: _,
            show_high_thread: _,
            show_travel: _,
            player: _,
            tilt: _,
            parts_view: _,
            fit_requested: _,
            canvas_rect: _,
            pan_jump: _,
            pan_raw: _,
            plan_waits: _,
            plan_change: _,
            density_cache: _,
            check_cache: _,
            stone_cache: _,
            fabric_tex: _,
            product_tex: _,
            product_bad: _,
            product_extras: _,
            fit_product: _,
            stitch_edit: _,
            info_cache: _,
            // Work on the active design. A change of the design ends it
            // (`end_design_windows`, `reset_transient`).
            lettering_dialog: _,
            sketch: _,
            quicker_dialog: _,
            tags_text: _,
            cleanup_dialog: _,
            simplify_dialog: _,
            envelope_dialog: _,
            gaps_dialog: _,
            recognize_dialog: _,
            corner_dialog: _,
            hole_dialog: _,
            guide_edit: _,
            guide_menu: _,
            pick: _,
            monogram_window: _,
            ref_line: _,
            ghost: _,
            drag: _,
            drag_step: _,
            dragged_copy: _,
            wizard: _,
            seq_place: _,
            seq_scroll_to: _,
            fabric_dialog: _,
            template_dialog: _,
            cross: _,
            photo_editor: _,
            save_picture: _,
            draw: _,
            reshape: _,
            reshape_menu_hit: _,
            measure: _,
            hovered: _,
            zoom_to: _,
            stitch_list_shown: _,
            stitch_count: _,
            export: _,
            output: _,
            preview: _,
            hoopings_ui: _,
            // Windows with values for the next command. The command works on the
            // active design when the user runs it; the threads that these windows
            // keep go with the design.
            artwork: _,
            decor: _,
            column_bands: _,
            color_fills: _,
            quilting: _,
            cutwork: _,
            families_window: _,
            motifs_window: _,
            keyboard_window: _,
            team_window: _,
            swatch_window: _,
            fix_stitches: _,
            paste_special: _,
            arrange_values: _,
            shaping: _,
            picture: _,
            gap_settings: _,
            cleanup_settings: _,
            quicker_settings: _,
            letter_font: _,
            letter_height: _,
            scripts: _,
            copy_with_drag: _,
            reflect_copy: _,
            draw_vectors: _,
            branching: _,
            repeats_window: _,
            product_window: _,
            show_fabric_pictures: _,
            show_quote: _,
            show_order: _,
            show_sew_times: _,
            show_needles: _,
            show_compare: _,
            hoop_windows: _,
            send_dialog: _,
            // Kept with the id or the state (`Document::state_id`, unique in the
            // process) of its design: another design does not use it.
            mergeable: _,
            mergeable_job: _,
            fabric_job: _,
            shapes_job: _,
            outside_edit: _,
            last_copy: _,
            ghost_job: _,
            made_part: _,
            sketch_seen: _,
            sheet_product: _,
            sheet_picture: _,
            preview_cache: _,
            turntable: _,
            project_copies: _,
            output_files: _,
            stitch_tiles: _,
            lesson_doc: _,
            lesson_kept: _,
            backups: _,
            // Made again in each frame from the active design.
            seq_inside: _,
            cursor_mm: _,
            mods: _,
            edge_since: _,
            touch_gesture: _,
            canvas_shown: _,
            end_drag_next: _,
            hover_cmd: _,
            other_view: _,
            // A question that takes all input until it has its answer.
            confirm: _,
            notice: _,
            import_ask: _,
            template_ask: _,
            ask_machine: _,
            quit_queue: _,
            recovery: _,
            // The open designs and the two views.
            tabs: _,
            active_tab: _,
            beside: _,
            // Of the program, not of a design.
            hoops: _,
            machines: _,
            margin_mm: _,
            magnifier: _,
            pan_no_jump: _,
            message: _,
            toast: _,
            drag_counter: _,
            clipboard: _,
            focus_properties: _,
            close_now: _,
            tool: _,
            backdrop_bad: _,
            paste_key: _,
            settings: _,
            save_settings: _,
            settings_changed: _,
            settings_saved: _,
            show_options: _,
            options_page: _,
            updates: _,
            charts: _,
            chart_index: _,
            chart_query: _,
            focus_threads: _,
            focus_stitch_list: _,
            stitch_list_functions: _,
            focus_info: _,
            scroll_to_warnings: _,
            show_overview: _,
            fabrics: _,
            focus_styles: _,
            focus_canvas: _,
            focus_library: _,
            focus_clipart: _,
            reset_panels: _,
            touches: _,
            touch_seen: _,
            panels_below: _,
            side_hidden: _,
            focus_tab: _,
            open_tabs: _,
            bars: _,
            function_travel: _,
            cloth_textures: _,
            help: _,
            help_ask_pending: _,
            lesson: _,
            show_start: _,
            focus_start: _,
            start: _,
            kiosk: _,
            kiosk_config: _,
            kiosk_file: _,
            file_watch: _,
            assets_window: _,
            views: _,
            clipart: _,
            ribbon_widths: _,
            library_drawn: _,
            library: _,
            jobs: _,
            test_drives: _,
            user_hoops: _,
            user_machines: _,
            machine_window: _,
            unfold_machine_files: _,
            product_templates: _,
            about_window: _,
            split: _,
            show_split: _,
            charts_window: _,
            show_report: _,
            report_logo: _,
            show_stock: _,
            stock_window: _,
            chart_before_stock: _,
            show_scripts: _,
            fonts: _,
            shortcuts_window: _,
            palette: _,
            lang_override: _,
            last_cmd: _,
            font_filter: _,
            font_hover: _,
            fonts_window: _,
            alphabets_window: _,
            kerning_window: _,
            characters_window: _,
            font_sheet_window: _,
            alphabets_dir_override: _,
        } = st;
    }

    use eframe::egui::{Event, Key, Modifiers, Vec2, vec2};
    use emb_model::{HoopCatalog, MachineCatalog, ObjectId};

    use crate::app::EmbApp;
    use crate::manipulate::ViewMap;

    /// The number of the objects of a design from [`Two::designs`].
    pub(crate) fn objects(d: &serde_json::Value) -> usize {
        d["objects"].as_array().map_or(0, Vec::len)
    }

    /// The program with two designs side by side. Both have the same sample
    /// objects with the same numbers; the first one is the active one.
    pub(crate) struct Two {
        pub ctx: egui::Context,
        pub app: EmbApp,
        pub size: Vec2,
        time: f64,
    }

    impl Two {
        pub fn new() -> Self {
            Two::sized(vec2(1800.0, 1000.0))
        }

        pub fn sized(size: Vec2) -> Self {
            let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
            st.save_settings = false;
            st.start_on_machine("husqvarna_topaz20", None);
            st.add_sample_objects();
            st.selection.clear();
            let mut second = st.doc.design().clone();
            second.name = "Second".into();
            st.start_design(second);
            st.switch_tab(0);
            st.open_pair(1);
            let mut t = Two {
                ctx: crate::test_util::ready_context(),
                app: EmbApp::for_test(st),
                size,
                time: 10.0,
            };
            for _ in 0..4 {
                t.frame(vec![]);
            }
            t
        }

        pub fn st(&mut self) -> &mut AppState {
            self.app.state()
        }

        /// The modifier keys that are down in the frames from now on.
        pub fn mods(&mut self, mods: Modifiers) {
            self.frame(vec![Event::ModifiersChanged(mods)]);
        }

        /// Changes the second design before the test.
        pub fn second(&mut self, f: impl FnOnce(&mut emb_model::Design)) {
            let st = self.st();
            let mut d = st.tabs[1].as_ref().unwrap().doc.design().clone();
            f(&mut d);
            st.tabs[1].as_mut().unwrap().doc = emb_model::Document::new(d);
            self.frame(vec![]);
            self.frame(vec![]);
        }

        /// The place in a design under `pos` in its view.
        pub fn view_point(&mut self, second: bool, pos: Pos2) -> emb_geom::Point {
            let rect = self.rect(second);
            let of = |st: &AppState| ViewMap::new(rect, st.view, st.doc.design()).to_design(pos);
            let st = self.st();
            if st.beside.pair.as_ref().unwrap().second == second {
                of(st)
            } else {
                st.with_other(|st| of(st)).unwrap()
            }
        }

        /// The place of the widget with this name.
        pub fn widget(&mut self, name: &str) -> Rect {
            self.ctx.enable_accesskit();
            let out = self.run(vec![]);
            let nodes = crate::test_util::reader_nodes(&out);
            nodes
                .into_iter()
                .find(|n| n.0 == name)
                .unwrap_or_else(|| panic!("no {name}"))
                .1
        }

        pub fn frame(&mut self, events: Vec<Event>) {
            self.run(events);
        }

        fn run(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.time += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(input, |ui| app.draw(ui));
            out.textures_delta.clear();
            out
        }

        /// The place of a view.
        pub fn rect(&mut self, second: bool) -> Rect {
            self.st().beside.pair.as_ref().unwrap().rects[usize::from(second)].unwrap()
        }

        /// The place on the screen of the middle of object `i` in a view.
        pub fn at(&mut self, second: bool, i: usize) -> Pos2 {
            let rect = self.rect(second);
            let st = self.st();
            let active = st.beside.pair.as_ref().unwrap().second == second;
            let of = |st: &AppState| {
                let d = st.doc.design();
                let c = d.objects()[i].control_bbox().unwrap().center();
                ViewMap::new(rect, st.view, d).to_screen(c)
            };
            if active {
                of(st)
            } else {
                st.with_other(|st| of(st)).unwrap()
            }
        }

        pub fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        pub fn click(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(pos, true);
            self.button(pos, false);
            self.frame(vec![]);
            self.frame(vec![]);
        }

        pub fn drag(&mut self, from: Pos2, to: Pos2) {
            self.frame(vec![Event::PointerMoved(from)]);
            self.button(from, true);
            for k in 1..=8 {
                self.frame(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 8.0))]);
            }
            self.button(to, false);
            self.frame(vec![]);
            self.frame(vec![]);
        }

        /// The two designs by their tabs, as they are in a project file.
        pub fn designs(&mut self) -> [serde_json::Value; 2] {
            let docs = self.st().open_docs();
            [0, 1].map(|i| serde_json::to_value(docs[i].1.design()).unwrap())
        }

        pub fn steps(&mut self) -> [usize; 2] {
            let docs = self.st().open_docs();
            [docs[0].1.undo_len(), docs[1].1.undo_len()]
        }

        fn first(&mut self) -> ObjectId {
            self.st().doc.design().objects()[0].id
        }
    }

    #[test]
    fn two_designs_lie_side_by_side() {
        let mut t = Two::new();
        let (a, b) = (t.rect(false), t.rect(true));
        assert!(
            a.right() <= b.left() && a.width() > 300.0 && b.width() > 300.0,
            "{a:?} {b:?}"
        );
        assert!((a.width() - b.width()).abs() < 30.0, "{a:?} {b:?}");
        let [x, y] = t.designs();
        assert_eq!(x["objects"], y["objects"], "the same numbers: a mix-up shows");
        // The × of a view leaves its design open.
        t.st().close_view(false);
        t.frame(vec![]);
        assert_eq!((t.st().tab_count(), t.st().active_tab), (2, 1));
        assert!(t.st().beside.pair.is_none());
    }

    #[test]
    fn the_first_click_only_makes_the_view_active() {
        let mut t = Two::new();
        let id = t.first();
        t.st().selection.set(id);
        let (before, steps) = (t.designs(), t.steps());
        let p = t.at(true, 2);
        t.click(p);
        assert_eq!(t.st().active_tab, 1);
        assert!(t.st().beside.pair.as_ref().unwrap().second);
        assert!(t.st().selection.is_empty(), "the first click selects nothing");
        assert_eq!((t.designs(), t.steps()), (before.clone(), steps));
        // The next click selects.
        t.click(p);
        assert_eq!(t.st().selection.ids().len(), 1);
        // Back: the selection of the first design is as it was.
        let p = t.at(false, 1);
        t.click(p);
        assert_eq!(t.st().active_tab, 0);
        assert_eq!(t.st().selection.ids(), [id]);
        assert_eq!(t.designs(), before);
    }

    #[test]
    fn a_drag_in_the_other_view_moves_its_object_at_once() {
        let mut t = Two::new();
        let [a, b] = t.designs();
        let steps = t.steps();
        let p = t.at(true, 0);
        t.drag(p, p + vec2(40.0, 25.0));
        let [a2, b2] = t.designs();
        assert_eq!(a, a2, "the first design is the same");
        assert_ne!(b["objects"][0], b2["objects"][0]);
        assert_eq!(b["objects"][1], b2["objects"][1]);
        let now = t.steps();
        assert_eq!((now[0], now[1]), (steps[0], steps[1] + 1), "one undo step");
        t.st().undo();
        assert_eq!(t.designs(), [a, b]);
    }

    #[test]
    fn the_wheel_in_the_other_view_does_not_make_it_active() {
        let mut t = Two::new();
        let zoom = |t: &mut Two| {
            let here = t.st().view.zoom;
            (here, t.st().with_other(|st| st.view.zoom).unwrap())
        };
        let before = zoom(&mut t);
        let p = t.rect(true).center();
        t.frame(vec![Event::PointerMoved(p)]);
        for _ in 0..4 {
            t.frame(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: vec2(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
            }]);
        }
        let after = zoom(&mut t);
        assert_eq!(t.st().active_tab, 0);
        assert_eq!(before.0, after.0);
        assert!(after.1 > before.1 * 1.05, "{before:?} {after:?}");
    }

    #[test]
    fn each_view_has_its_own_view_options_and_player() {
        let mut t = Two::new();
        t.st().show_jumps = true;
        t.st().toggle_player();
        t.st().player.speed = 77.0;
        t.st().cursor = Some(5);
        t.frame(vec![]);
        let p = t.rect(true).center();
        t.click(p);
        let st = t.st();
        assert!(!st.show_jumps && !st.player.shown && st.cursor.is_none());
        assert!(
            !st.settings.view.jumps,
            "the settings have the options of the active view"
        );
        st.show_stones = false;
        t.frame(vec![]);
        let p = t.rect(false).center();
        t.click(p);
        let st = t.st();
        assert!(st.show_jumps && st.show_stones && st.player.shown && st.settings.view.jumps);
        assert_eq!((st.player.speed, st.cursor), (77.0, Some(5)));
        // The Stitches option of before the player comes back.
        st.close_player();
        assert!(st.show_plan);
    }

    #[test]
    fn one_design_does_not_show_two_times() {
        let mut t = Two::new();
        t.st().show_in_view(false, 1);
        assert!(t.st().message.contains("New View"), "{}", t.st().message);
        assert_eq!(t.st().active_tab, 0);
        t.st().show_in_view(true, 0);
        assert!(t.st().message.contains("New View"));
        // A press of its tab goes to its view.
        t.st().switch_tab(1);
        assert!(t.st().beside.pair.as_ref().unwrap().second);
        // A third design in the active view; then its close shows a design
        // that is not in the other view.
        t.st().new_design();
        t.frame(vec![]);
        let shown = |t: &mut Two| {
            (
                t.st().active_tab,
                t.st().other_doc().and_then(|o| t.app.state().tab_of_doc(o)),
            )
        };
        assert_eq!(shown(&mut t), (2, Some(0)));
        t.st().close_tab();
        assert_eq!(shown(&mut t), (1, Some(0)));
        // With one design left there is one view.
        t.st().close_tab();
        assert_eq!(shown(&mut t), (0, None));
        assert_eq!(t.st().tab_count(), 1);
        t.frame(vec![]);
        // One design: the command says what to do.
        t.st().show_other_design();
        assert!(t.st().message.contains("New View"));
        assert!(t.st().beside.pair.is_none());
    }

    #[test]
    fn the_layout_follows_the_room() {
        assert_eq!(layout_for(vec2(900.0, 700.0)), Layout::Row);
        assert_eq!(layout_for(vec2(700.0, 900.0)), Layout::Column);
        assert_eq!(layout_for(vec2(400.0, 900.0)), Layout::Column);
        assert_eq!(layout_for(vec2(900.0, 300.0)), Layout::Row);
        assert_eq!(layout_for(vec2(500.0, 500.0)), Layout::One);
        // On a tall screen, one over the other; the same when it turns.
        let mut t = Two::sized(vec2(650.0, 2000.0));
        t.frame(vec![]);
        let (a, b) = (t.rect(false), t.rect(true));
        assert!(a.bottom() <= b.top(), "{a:?} {b:?}");
        t.size = vec2(1800.0, 1000.0);
        for _ in 0..5 {
            t.frame(vec![]);
        }
        let (a, b) = (t.rect(false), t.rect(true));
        assert!(a.right() <= b.left(), "{a:?} {b:?}");
    }

    /// The line between the views moves with a drag, and stays where the
    /// user put it, also after a change of the active design and after the
    /// session comes back.
    #[test]
    fn the_line_between_the_views_moves() {
        let mut t = Two::new();
        let part = |t: &mut Two| t.rect(false).width() / (t.rect(false).width() + t.rect(true).width());
        assert!((part(&mut t) - 0.5).abs() < 0.03, "{}", part(&mut t));
        let (a, b) = (t.rect(false), t.rect(true));
        let line = Pos2::new((a.right() + b.left()) / 2.0, a.center().y);
        let before = t.designs();
        t.drag(line, line - vec2(120.0, 0.0));
        t.frame(vec![]);
        let moved = part(&mut t);
        assert!(moved < 0.42, "{moved}");
        t.st().switch_tab(1);
        t.frame(vec![]);
        t.frame(vec![]);
        assert!((part(&mut t) - moved).abs() < 0.01, "{} {moved}", part(&mut t));
        // The next start.
        let entry = t.st().beside.pair.as_ref().unwrap().entry(0);
        let other = t.st().other_doc().unwrap();
        t.st().close_pair();
        t.frame(vec![]);
        t.frame(vec![]);
        t.st().restore_pair(other, &entry);
        for _ in 0..4 {
            t.frame(vec![]);
        }
        assert!((part(&mut t) - moved).abs() < 0.02, "{} {moved}", part(&mut t));
        assert_eq!(t.designs(), before);
    }

    /// Each design keeps its hoop and its machine, and the panels follow the
    /// active one.
    #[test]
    fn each_design_has_its_own_hoop_and_machine() {
        let mut t = Two::new();
        t.second(|d| {
            d.machine = Some("brother_pr1055x".into());
            d.hoop.center = emb_geom::Point::new(10.0, 0.0);
        });
        let steps = t.steps();
        let a = t.st().doc.design().machine.clone();
        assert_ne!(a.as_deref(), Some("brother_pr1055x"));
        let q = t.rect(true).center();
        for (p, second) in [(q, true), (t.rect(false).center(), false), (q, true)] {
            t.click(p);
            t.frame(vec![]);
            t.frame(vec![]);
            let machine = t.st().doc.design().machine.clone();
            assert_eq!(machine.as_deref() == Some("brother_pr1055x"), second);
            assert_eq!(t.st().doc.design().hoop.center.x == 10.0, second);
        }
        assert_eq!(t.steps(), steps, "no change by looking");
    }

    #[test]
    fn a_small_screen_shows_one_view_at_a_time() {
        let mut t = Two::sized(vec2(560.0, 520.0));
        for _ in 0..4 {
            t.frame(vec![]);
        }
        assert_eq!(t.st().beside.pair.as_ref().unwrap().laid, Some(Layout::One));
        t.st().switch_tab(1);
        for _ in 0..4 {
            t.frame(vec![]);
        }
        assert_eq!(t.st().active_tab, 1, "the view in front is the active one");
        assert!(t.st().beside.pair.is_some());
    }

    /// Types in each field that Tab reaches, and presses in the other view
    /// with the text still in the field: a field writes its text when it
    /// loses the keyboard, and that is in the frame of the press or later.
    #[test]
    fn a_text_goes_to_the_design_that_it_was_typed_for() {
        let mut t = Two::new();
        let id = t.first();
        let steps = t.st().doc.undo_len();
        let mut fields = 0;
        let mut at = None;
        for _ in 0..400 {
            // The first design is in front, with an object selected.
            t.st().switch_tab(0);
            t.st().selection.set(id);
            t.frame(vec![]);
            if let Some(id) = at {
                t.ctx.memory_mut(|m| m.request_focus(id));
                t.frame(vec![]);
            }
            t.frame(vec![Event::Key {
                key: Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            t.frame(vec![]);
            at = t.ctx.memory(|m| m.focused());
            if !t.ctx.text_edit_focused() {
                continue;
            }
            t.frame(vec![Event::Text("7".into())]);
            let [a, b] = t.designs();
            let p = t.at(true, 0);
            t.click(p);
            for _ in 0..4 {
                t.frame(vec![]);
            }
            assert_eq!(t.st().active_tab, 1);
            let [a2, b2] = t.designs();
            assert_eq!(b2, b, "the other design got the text of field {fields}");
            fields += 1;
            assert!(a2 == a || t.steps()[0] <= steps + 2, "{fields}");
            // The same start for each field.
            t.st().switch_tab(0);
            while t.st().doc.undo_len() > steps {
                t.st().doc.undo();
            }
        }
        assert!(fields > 10, "only {fields} fields");
    }

    #[test]
    fn a_typed_place_in_the_sew_order_is_for_its_own_design() {
        let mut t = Two::new();
        let last = t.st().doc.design().objects().last().unwrap().id;
        t.st().seq_place = Some(crate::sequence_panel::PlaceEdit::of(last));
        t.frame(vec![]);
        t.frame(vec![]);
        t.frame(vec![Event::Text("1".into())]);
        let b = t.designs()[1].clone();
        let p = t.at(true, 0);
        t.click(p);
        for _ in 0..4 {
            t.frame(vec![]);
        }
        assert_eq!(t.st().active_tab, 1);
        assert_eq!(t.designs()[1], b);
        t.st().switch_tab(0);
        assert_eq!(t.st().doc.design().objects()[0].id, last, "the text is not lost");
    }

    /// Each command of the ribbon runs on the first design, its window shows,
    /// and then a press in the other view: the design there is the same, and
    /// so is the one that the press left, with all that comes in the frames
    /// after it (a preview, a job, a text).
    #[test]
    fn no_window_or_command_goes_on_in_the_other_design() {
        let mut ran = 0;
        for (cmd, ..) in crate::ribbon::all_commands() {
            if cmd.opens_dialog() || cmd == crate::ribbon::Cmd::Kiosk {
                continue;
            }
            let mut t = Two::new();
            let ctx = t.ctx.clone();
            let st = t.st();
            st.select_all();
            let can = st.can(cmd, &crate::ribbon::SelInfo::of(st));
            if !can {
                continue;
            }
            st.run(cmd, &ctx);
            t.frame(vec![]);
            t.frame(vec![]);
            if t.st().beside.pair.is_none() || t.st().active_tab != 0 || t.st().asks() {
                continue;
            }
            ran += 1;
            let b = t.designs()[1].clone();
            // (A window can lie over a part of the view.)
            let id = t.st().other_doc().unwrap();
            t.st().ask_design(id);
            for _ in 0..12 {
                if t.st().active_tab == 0 {
                    t.frame(vec![]);
                }
            }
            t.frame(vec![]);
            assert_eq!(t.st().active_tab, 1, "{cmd:?}");
            assert_eq!(t.designs()[1], b, "{cmd:?} changed the other design");
            let a = t.designs()[0].clone();
            t.frame(vec![Event::PointerMoved(Pos2::new(5.0, 5.0))]);
            t.st().poll_shapes_job(false);
            t.frame(vec![]);
            assert_eq!(t.designs(), [a, b], "{cmd:?}");
            assert_eq!(t.steps()[1], 0, "{cmd:?} left an empty undo step");
        }
        assert!(ran > 200, "only {ran} commands");
    }

    #[test]
    fn a_tab_change_in_a_drag_leaves_the_next_design() {
        let mut t = Two::new();
        let [_, b] = t.designs();
        let p = t.at(false, 0);
        t.frame(vec![Event::PointerMoved(p)]);
        t.button(p, true);
        t.frame(vec![Event::PointerMoved(p + vec2(20.0, 0.0))]);
        t.frame(vec![Event::PointerMoved(p + vec2(40.0, 0.0))]);
        assert!(t.st().drag.is_some());
        t.st().switch_tab(1);
        t.frame(vec![Event::PointerMoved(p + vec2(60.0, 0.0))]);
        t.frame(vec![Event::PointerMoved(p + vec2(80.0, 0.0))]);
        t.button(p + vec2(80.0, 0.0), false);
        t.frame(vec![]);
        assert_eq!(t.designs()[1], b);
        assert!(!t.st().beside.entering);
    }

    #[test]
    fn a_window_keeps_no_thread_of_the_other_design() {
        let mut t = Two::new();
        let st = t.st();
        st.artwork.trace_thread = Some(emb_model::ThreadId(2));
        st.decor.blend_thread = Some(emb_model::ThreadId(2));
        st.column_bands.threads = vec![Some(emb_model::ThreadId(2)); 2];
        st.color_fills.colors[0].0 = Some(emb_model::ThreadId(2));
        st.seq_scroll_to = Some(ObjectId(1));
        st.switch_tab(1);
        assert_eq!((st.artwork.trace_thread, st.decor.blend_thread), (None, None));
        assert!(st.column_bands.threads.iter().all(Option::is_none));
        assert!(st.color_fills.colors.iter().all(|c| c.0.is_none()));
        assert_eq!(st.seq_scroll_to, None);
    }

    #[test]
    fn before_and_after_stays_with_its_design() {
        let mut t = Two::new();
        t.st().toggle_before_after();
        t.frame(vec![]);
        t.st().switch_tab(1);
        assert!(t.st().before_after.is_none());
        t.st().switch_tab(0);
        assert!(t.st().before_after.is_some());
    }

    /// A small random generator, the same in each run.
    pub(crate) struct Rng(u64);

    impl Rng {
        pub fn new(seed: u64) -> Self {
            Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
        }

        pub fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as usize % n.max(1)
        }
    }

    /// Many random presses, drags, keys and commands in two designs, with
    /// random changes of the view. After each one, the design of the view
    /// that the action was not in is the same to the bit, with the same undo
    /// steps, selection and place.
    #[test]
    fn random_work_in_one_design_leaves_the_other_one() {
        let commands: Vec<_> = crate::ribbon::all_commands()
            .into_iter()
            .map(|c| c.0)
            .filter(|c| !c.opens_dialog())
            .collect();
        let state = |t: &mut Two, i: usize| {
            let json = t.designs()[i].clone();
            let steps = t.steps()[i];
            let st = t.st();
            let of = |st: &AppState| (st.selection.ids().to_vec(), st.view.zoom, st.view.center);
            let view = if st.active_tab == i {
                of(st)
            } else {
                st.with_other(|st| of(st)).unwrap()
            };
            (json, steps, view)
        };
        let (mut changed, mut ran, mut dropped) = ([0, 0], 0, 0);
        for seed in 1..=6 {
            let mut rng = Rng::new(seed);
            let mut t = Two::new();
            for step in 0..160 {
                // (New windows cover the views after a time.)
                if step % 40 == 39 || t.st().beside.pair.is_none() || t.st().tab_count() != 2 || t.st().asks() {
                    t = Two::new();
                }
                // The view of the action: for a key or a command, the active one.
                let active = t.st().active_tab;
                let kind = rng.below(10);
                let view = if kind < 5 { rng.below(2) } else { active };
                let other = 1 - view;
                let second = {
                    let p = t.st().beside.pair.as_ref().unwrap();
                    if view == active { p.second } else { !p.second }
                };
                if view != active {
                    // A window that shows its result on the design leaves it
                    // there at the change: that is of the design before.
                    t.st().end_design_windows();
                    t.frame(vec![]);
                }
                let before = (state(&mut t, other), state(&mut t, view));
                let n = t.designs()[view]["objects"].as_array().map_or(0, Vec::len);
                let rect = t.rect(second);
                let place = |rng: &mut Rng| {
                    let f = |rng: &mut Rng| 0.1 + 0.8 * rng.below(1000) as f32 / 1000.0;
                    rect.min + vec2(rect.width() * f(rng), rect.height() * f(rng))
                };
                let at = |t: &mut Two, rng: &mut Rng| {
                    if n > 0 && rng.below(4) > 0 {
                        let i = rng.below(n);
                        let p = t.at(second, i);
                        if rect.shrink(20.0).contains(p) {
                            return p;
                        }
                    }
                    place(rng)
                };
                // A window can lie over the place: it is of the active design,
                // and a button of it could open a file dialog of the system.
                let free = |t: &Two, p: Pos2| t.ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background);
                let mut what = format!("seed {seed} step {step} kind {kind}");
                // A drag to the other view: only it gets objects, in one step.
                if kind == 4 {
                    t.st().set_tool(crate::draw::Tool::Select);
                    let (p, to) = (at(&mut t, &mut rng), t.rect(!second).center());
                    if !free(&t, p) || !free(&t, to) {
                        continue;
                    }
                    t.drag(p, to);
                    let (now, own) = (state(&mut t, other), state(&mut t, view));
                    let old = |j: &serde_json::Value| j["objects"].as_array().cloned().unwrap_or_default();
                    let (was, is) = (old(&before.0.0), old(&now.0));
                    assert!(is.starts_with(&was), "{what}: the objects that were there changed");
                    assert_eq!(
                        now.1,
                        before.0.1 + usize::from(is.len() > was.len()),
                        "{what}: undo steps"
                    );
                    assert!(own.0 == before.1.0, "{what}: a copy changed its own design");
                    dropped += usize::from(is.len() > was.len());
                    continue;
                }
                match kind {
                    0 | 1 => {
                        let p = at(&mut t, &mut rng);
                        if free(&t, p) {
                            t.click(p);
                        }
                    }
                    2 | 3 => {
                        let (p, q) = (at(&mut t, &mut rng), place(&mut rng));
                        if free(&t, p) {
                            t.drag(p, q);
                        }
                    }
                    5 => {
                        if t.ctx.memory(|m| m.focused()).is_some() {
                            continue;
                        }
                        let key = [Key::ArrowLeft, Key::ArrowDown, Key::Delete, Key::Escape, Key::Enter][rng.below(5)];
                        t.frame(vec![Event::Key {
                            key,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        }]);
                    }
                    6 => {
                        if rng.below(3) > 0 {
                            t.st().undo()
                        } else {
                            t.st().redo()
                        }
                    }
                    _ => {
                        let cmd = commands[rng.below(commands.len())];
                        what += &format!(" {cmd:?}");
                        let ctx = t.ctx.clone();
                        let st = t.st();
                        if st.can(cmd, &crate::ribbon::SelInfo::of(st)) {
                            st.run(cmd, &ctx);
                            ran += 1;
                        }
                    }
                }
                t.frame(vec![]);
                t.frame(vec![]);
                if t.st().beside.pair.is_none() || t.st().tab_count() != 2 {
                    continue;
                }
                assert!(state(&mut t, other) == before.0, "{what}: the other design changed");
                changed[view] += usize::from(state(&mut t, view).0 != before.1.0);
            }
        }
        assert!(
            changed[0] > 25 && changed[1] > 25 && ran > 60 && dropped > 10,
            "{changed:?} {ran} {dropped}"
        );
    }

    /// The stitches of the other view stay from frame to frame, and each
    /// change of what they show makes them again.
    #[test]
    fn the_stitches_of_the_other_view_are_never_old() {
        let mut t = Two::new();
        let mesh = |t: &mut Two| {
            for _ in 0..40 {
                t.frame(vec![]);
                if t.st().with_other(|st| st.plan_waits) == Some(false) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            t.frame(vec![]);
            t.st().beside.mesh.as_ref().unwrap().1.clone()
        };
        let a = mesh(&mut t);
        assert!(Arc::ptr_eq(&a, &mesh(&mut t)), "kept");
        t.st().with_other(|st| st.view.zoom *= 1.5);
        let b = mesh(&mut t);
        assert_ne!(a.vertices, b.vertices, "zoom");
        t.st()
            .with_other(|st| st.doc.edit("t", |d| d.threads[0].color = emb_model::Rgb(9, 8, 7)));
        let c = mesh(&mut t);
        assert_ne!(b.vertices, c.vertices, "color");
        t.st().with_other(|st| st.undo());
        assert_eq!(mesh(&mut t).vertices, b.vertices, "undo");
        t.st().with_other(|st| st.cursor = Some(3));
        assert_ne!(mesh(&mut t).vertices, b.vertices, "player");
        // Both views go in one buffer.
        assert_eq!(t.st().mesh_limit() * 2, crate::canvas::MAX_MESH_VERTICES);
        t.st().close_pair();
        assert!(t.st().beside.mesh.is_none());
        assert_eq!(t.st().mesh_limit(), crate::canvas::MAX_MESH_VERTICES);
    }

    /// The kiosk and a lesson have one view.
    #[test]
    fn the_kiosk_and_a_lesson_have_one_view() {
        let mut t = Two::new();
        t.st().open_kiosk();
        t.frame(vec![]);
        t.frame(vec![]);
        assert!(t.st().beside.pair.is_none());
        let mut t = Two::new();
        t.st().start_lesson("tutorial-first-design", 0);
        t.frame(vec![]);
        t.frame(vec![]);
        assert!(t.st().lesson.is_some() && t.st().beside.pair.is_none());
        let s = crate::ribbon::SelInfo::of(t.st());
        assert!(!t.st().can(crate::ribbon::Cmd::OtherDesign, &s));
    }

    /// The time of a frame with two large designs, against one. Run it in
    /// the release build:
    /// `cargo test --release -p emb-app --bin emb-app -- --ignored --nocapture time_of_two`
    #[test]
    #[ignore = "a measurement"]
    fn time_of_two_large_designs() {
        let large = |shift: f64| {
            let mut d = emb_model::Design::new("Large");
            for k in 0..28 {
                let th = d.add_thread(format!("t{k}"), emb_model::Rgb(9 * k as u8, 90, 250 - 9 * k as u8));
                let (x, y) = (f64::from(k % 4) * 45.0 + shift, f64::from(k / 4) * 45.0);
                d.add_object(
                    th,
                    emb_model::ObjectKind::Fill {
                        outer: emb_geom::Path::rect(emb_geom::BBox::new(
                            emb_geom::Point::new(x, y),
                            emb_geom::Point::new(x + 60.0, y + 60.0),
                        )),
                        holes: Vec::new(),
                        params: Default::default(),
                    },
                );
            }
            d
        };
        for look in ["stitches", "thread", "3D"] {
            for pair in [false, true] {
                let mut t = Two::new();
                t.st().close_pair();
                let mut n = [0, 0];
                for (i, count) in n.iter_mut().enumerate() {
                    t.st().switch_tab(i);
                    t.st().doc = emb_model::Document::new(large(i as f64));
                    t.st().selection.clear();
                    *count = t.st().plan_view().plan.stitches.stitch_count();
                }
                let st = t.st();
                st.show_thread_look = look != "stitches";
                let mut s = st.settings.clone();
                s.look.three_d = look == "3D";
                s.look.surface = true;
                st.set_settings(s);
                st.switch_tab(0);
                if pair {
                    st.open_pair(1);
                }
                st.fit_requested = true;
                // The tiles of the 3D look come from threads.
                let start = std::time::Instant::now();
                while start.elapsed().as_secs_f64() < if look == "3D" { 12.0 } else { 0.5 } {
                    t.frame(vec![]);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let time = |t: &mut Two, what: &str, events: &dyn Fn(usize) -> Vec<Event>| {
                    let mut ms = Vec::new();
                    for k in 0..60 {
                        let at = std::time::Instant::now();
                        let out = t.run(events(k));
                        let shapes = t.ctx.tessellate(out.shapes, out.pixels_per_point);
                        ms.push(at.elapsed().as_secs_f64() * 1000.0);
                        drop(shapes);
                    }
                    ms.sort_by(f64::total_cmp);
                    let views = if pair { 2 } else { 1 };
                    println!(
                        "{look:9} views {views} {what:5} median {:6.2} ms, worst {:6.2} ms ({n:?})",
                        ms[30], ms[59]
                    );
                };
                time(&mut t, "still", &|_| vec![]);
                let c = t.st().canvas_rect.unwrap().center();
                t.frame(vec![Event::PointerMoved(c)]);
                time(&mut t, "zoom", &|k| {
                    vec![Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: vec2(0.0, if k % 20 < 10 { 1.0 } else { -1.0 }),
                        phase: egui::TouchPhase::Move,
                        modifiers: Modifiers::NONE,
                    }]
                });
                t.st().fit_requested = true;
                t.frame(vec![]);
                t.st().select_all();
                t.frame(vec![Event::PointerMoved(c)]);
                t.button(c, true);
                time(&mut t, "drag", &|k| vec![Event::PointerMoved(c + vec2(k as f32, 0.0))]);
                t.button(c, false);
            }
        }
    }
}
