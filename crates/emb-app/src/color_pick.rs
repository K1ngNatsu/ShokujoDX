//! The color box: one box for each color of the program (ADR 0255).
//!
//! A click on a color opens it. It has the threads of the design, a search
//! in the thread chart, and a free color. The places that give a thread to
//! objects use [`thread_box`]; a place with a plain color (a fabric, a
//! product, a guide) uses [`button`].

use std::sync::Arc;

use eframe::egui::{self, Color32, Id, Response, Sense, Vec2, ecolor::HsvaGamma};
use emb_model::{Rgb, ThreadChart, ThreadId, ThreadLook, colorway::chart_look};

use crate::app::AppState;
use crate::canvas::color32;
use crate::i18n::tr;

/// The size of the free color square (points).
const FREE_W: f32 = 220.0;
const FREE_H: f32 = 120.0;

/// What the color box shows: made again when the design or the chart
/// changes.
#[derive(Clone, Default)]
struct Palette {
    threads: Vec<(ThreadId, String, Rgb)>,
    chart: Option<Arc<ThreadChart>>,
}

fn palette_id() -> Id {
    Id::new("color_pick_palette")
}

/// Gives the threads of the design and the chart to the color boxes of
/// this frame. The boxes are in windows that have no access to the program
/// state.
pub fn publish(ctx: &egui::Context, st: &AppState) {
    let old = ctx.data(|d| d.get_temp::<Arc<Palette>>(palette_id()));
    let threads: Vec<_> = st
        .doc
        .design()
        .threads
        .iter()
        .map(|t| (t.id, t.name.clone(), t.color))
        .collect();
    let same_chart = |p: &Palette| match (&p.chart, st.chart()) {
        (Some(a), Some(b)) => **a == *b,
        (a, b) => a.is_none() && b.is_none(),
    };
    if old.as_ref().is_some_and(|p| p.threads == threads && same_chart(p)) {
        return;
    }
    let chart = match &old {
        Some(p) if same_chart(p) => p.chart.clone(),
        _ => st.chart().cloned().map(Arc::new),
    };
    let new = Arc::new(Palette { threads, chart });
    ctx.data_mut(|d| d.insert_temp(palette_id(), new));
}

/// What the user picked in a color box.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// A thread of the design.
    Thread(ThreadId),
    /// A thread of the chart.
    Chart(ThreadLook),
    /// A free color.
    Color(Rgb),
}

/// A color as a small square that takes clicks.
pub fn swatch(ui: &mut egui::Ui, color: Rgb, size: f32, selected: bool, name: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let v = ui.visuals();
    let stroke = if selected {
        egui::Stroke::new(2.0, v.selection.stroke.color)
    } else if resp.hovered() || resp.has_focus() {
        egui::Stroke::new(1.0, v.text_color())
    } else {
        egui::Stroke::new(1.0, v.weak_text_color())
    };
    let p = ui.painter();
    p.rect_filled(rect, 3.0, color32(color));
    p.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Outside);
    crate::a11y::named(resp, name)
}

/// The color box of the button `resp`. `now`: the color that it has.
/// `threads`: also show the threads of the design. `live`: a free color
/// goes out in each frame of a drag; else a button at the end gives it.
pub fn color_box(resp: &Response, now: Rgb, threads: bool, live: bool) -> Option<Pick> {
    let id = resp.id.with("color_box");
    let mut out = None;
    // The pictures of the windows show the box of the first color.
    #[cfg(test)]
    if resp.ctx.data_mut(|d| d.remove_temp::<bool>(open_first())).is_some() {
        egui::Popup::open_id(&resp.ctx, id);
    }
    egui::Popup::from_toggle_button_response(resp)
        .id(id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(FREE_W + 8.0);
            out = contents(ui, id, now, threads, live);
            if out.is_some() && !(live && matches!(out, Some(Pick::Color(_)))) {
                ui.close();
            }
        });
    out
}

/// The mark that opens the box of the next color that draws.
#[cfg(test)]
pub fn open_first() -> Id {
    Id::new("color_pick_open_first")
}

/// A color button for a place with a plain color: the response tells of a
/// change, as the color button of egui.
pub fn button(ui: &mut egui::Ui, color: &mut Rgb) -> Response {
    let size = ui.spacing().interact_size.y;
    let mut resp = swatch(ui, *color, size, false, tr("Change the color"));
    let threads = ui.ctx().data(|d| d.get_temp::<Arc<Palette>>(palette_id()));
    let picked = match color_box(&resp, *color, true, true) {
        Some(Pick::Thread(t)) => threads.and_then(|p| p.threads.iter().find(|x| x.0 == t).map(|x| x.2)),
        Some(Pick::Chart(look)) => Some(look.color),
        Some(Pick::Color(c)) => Some(c),
        None => None,
    };
    if let Some(c) = picked.filter(|c| c != color) {
        *color = c;
        resp.mark_changed();
    }
    resp
}

fn contents(ui: &mut egui::Ui, id: Id, now: Rgb, threads: bool, live: bool) -> Option<Pick> {
    let palette = ui
        .data(|d| d.get_temp::<Arc<Palette>>(palette_id()))
        .unwrap_or_default();
    let mut out = None;
    if threads && !palette.threads.is_empty() {
        ui.strong(tr("Threads of the design"));
        ui.horizontal_wrapped(|ui| {
            for (t, name, color) in &palette.threads {
                if swatch(ui, *color, 20.0, *color == now, name)
                    .on_hover_text(name)
                    .clicked()
                {
                    out = Some(Pick::Thread(*t));
                }
            }
        });
        ui.add_space(6.0);
    }
    if let Some(chart) = &palette.chart {
        ui.strong(&chart.name)
            .on_hover_text(tr("The Threads panel changes the chart."));
        let query_id = id.with("query");
        let mut query = ui.data(|d| d.get_temp::<String>(query_id)).unwrap_or_default();
        let field = ui.add(
            egui::TextEdit::singleline(&mut query)
                .hint_text(tr("Search: name or code"))
                .desired_width(f32::INFINITY),
        );
        if field.changed() {
            ui.data_mut(|d| d.insert_temp(query_id, query.clone()));
        }
        let hits = chart.search(&query);
        if hits.is_empty() {
            ui.weak(tr("No thread has this name or code."));
        }
        egui::ScrollArea::vertical()
            .id_salt("color_box_chart")
            .auto_shrink([false, true])
            .max_height(140.0)
            .show_rows(ui, 20.0, hits.len(), |ui, rows| {
                for &k in &hits[rows] {
                    let t = &chart.threads[k];
                    let text = match &t.code {
                        Some(c) => format!("{c}  {}", t.name),
                        None => t.name.clone(),
                    };
                    let row = ui
                        .horizontal(|ui| {
                            let s = swatch(ui, t.color, 16.0, false, &text);
                            s | ui.selectable_label(t.color == now, &text)
                        })
                        .inner;
                    if row.clicked() {
                        out = Some(Pick::Chart(chart_look(chart, k)));
                    }
                }
            });
        ui.add_space(6.0);
    }
    ui.strong(tr("Any color"));
    let free_id = id.with("free");
    // A free color that is not given yet, with the color that it began from.
    let mut free = ui
        .data(|d| d.get_temp::<(Rgb, HsvaGamma)>(free_id))
        .filter(|(from, h)| *from == now || (live && rgb(*h) == now))
        .map_or_else(|| HsvaGamma::from(color32(now)), |(_, h)| h);
    if free_color(ui, &mut free) {
        ui.data_mut(|d| d.insert_temp(free_id, (now, free)));
        if live {
            out = Some(Pick::Color(rgb(free)));
        }
    }
    if !live && crate::kit::button(ui, tr("Use This Color")).clicked() {
        out = Some(Pick::Color(rgb(free)));
    }
    out
}

fn rgb(h: HsvaGamma) -> Rgb {
    let c = Color32::from(h);
    Rgb(c.r(), c.g(), c.b())
}

/// The square of the strength and the brightness, the bar of the hues, and
/// the code of the color. Returns `true` after a change.
fn free_color(ui: &mut egui::Ui, c: &mut HsvaGamma) -> bool {
    let mut changed = false;
    let at = |h: f32, s: f32, v: f32| Color32::from(HsvaGamma { h, s, v, a: 1.0 });
    // Over 16 steps in each direction the colors between them are exact
    // enough for the eye.
    const N: u32 = 16;
    let grid = |rect: egui::Rect, rows: u32, color: &dyn Fn(f32, f32) -> Color32| {
        let mut mesh = egui::Mesh::default();
        let n = N * 2;
        for y in 0..=rows {
            for x in 0..=n {
                let (u, w) = (x as f32 / n as f32, y as f32 / rows as f32);
                mesh.colored_vertex(rect.lerp_inside(egui::vec2(u, w)), color(u, w));
                if x < n && y < rows {
                    let i = y * (n + 1) + x;
                    mesh.add_triangle(i, i + 1, i + n + 1);
                    mesh.add_triangle(i + 1, i + n + 1, i + n + 2);
                }
            }
        }
        egui::Shape::mesh(mesh)
    };
    let place = |r: &Response| {
        let p = r.interact_pointer_pos()?;
        let u = ((p.x - r.rect.left()) / r.rect.width()).clamp(0.0, 1.0);
        let w = ((p.y - r.rect.top()) / r.rect.height()).clamp(0.0, 1.0);
        Some((u, w))
    };

    let (rect, square) = ui.allocate_exact_size(egui::vec2(FREE_W, FREE_H), Sense::click_and_drag());
    if let Some((u, w)) = place(&square) {
        (c.s, c.v) = (u, 1.0 - w);
        changed = true;
    }
    let h = c.h;
    ui.painter().add(grid(rect, N, &|u, w| at(h, u, 1.0 - w)));
    let mark = rect.lerp_inside(egui::vec2(c.s, 1.0 - c.v));
    let ring = egui::Stroke::new(1.5, crate::kit::text_on(Color32::from(*c)));
    ui.painter().circle_stroke(mark, 5.0, ring);
    crate::a11y::named(square, tr("Strength and brightness"));

    let (rect, bar) = ui.allocate_exact_size(egui::vec2(FREE_W, 16.0), Sense::click_and_drag());
    if let Some((u, _)) = place(&bar) {
        c.h = u;
        changed = true;
    }
    ui.painter().add(grid(rect, 1, &|u, _| at(u, 1.0, 1.0)));
    let x = rect.left() + rect.width() * c.h;
    ui.painter()
        .vline(x, rect.y_range(), egui::Stroke::new(3.0, Color32::BLACK));
    ui.painter()
        .vline(x, rect.y_range(), egui::Stroke::new(1.0, Color32::WHITE));
    crate::a11y::named(bar, tr("Hue"));

    ui.horizontal(|ui| {
        swatch(ui, rgb(*c), 20.0, false, tr("The new color"));
        let code_id = ui.id().with("color code");
        let mut code = ui
            .data(|d| d.get_temp::<String>(code_id))
            .unwrap_or_else(|| rgb(*c).to_hex());
        let r = ui
            .add(egui::TextEdit::singleline(&mut code).desired_width(80.0))
            .on_hover_text(tr("The code of the color, for example #C81E2D"));
        if r.changed()
            && let Some(new) = Rgb::from_hex(&format!("#{}", code.trim().trim_start_matches('#')))
        {
            *c = HsvaGamma::from(color32(new));
            changed = true;
        }
        // The text that the user types stays until the field loses the focus.
        // (`has_focus` reads the memory of egui: not in the closure, which
        // has its lock.)
        let typing = r.has_focus();
        ui.data_mut(|d| {
            if typing {
                d.insert_temp(code_id, code);
            } else {
                d.remove_temp::<String>(code_id);
            }
        });
    });
    changed
}

/// The thread of `d` with the color `color`: one that is there, else the
/// thread of the chart with exactly this color (with its name and code),
/// else a new thread with the name of the color.
fn thread_of_chart(d: &mut emb_model::Design, color: Rgb, chart: Option<&ThreadChart>) -> ThreadId {
    let from = d.threads.len();
    let id = d.thread_for_color(color);
    name_new_threads(d, from, chart);
    id
}

/// The thread of `d` that has the picked color.
fn known_thread(d: &emb_model::Design, pick: &Pick) -> Option<ThreadId> {
    match pick {
        Pick::Thread(t) => Some(*t),
        Pick::Chart(look) => d.threads.iter().find(|t| ThreadLook::of(t) == *look).map(|t| t.id),
        Pick::Color(c) => d.threads.iter().find(|t| t.color == *c && !t.borer).map(|t| t.id),
    }
}

/// The thread of the picked color: a thread of `d`, or a new one.
pub fn thread_of_pick(d: &mut emb_model::Design, pick: Pick, chart: Option<&ThreadChart>) -> ThreadId {
    if let Some(t) = known_thread(d, &pick) {
        return t;
    }
    match pick {
        Pick::Chart(look) => {
            let id = d.add_thread(look.name.clone(), look.color);
            let i = d.colorway;
            d.set_colorway_look(i, id, look);
            id
        }
        Pick::Color(c) => thread_of_chart(d, c, chart),
        Pick::Thread(t) => t,
    }
}

/// Gives the threads of `d` from the number `from` on the name and the code
/// of the thread of the chart with exactly their color.
pub fn name_new_threads(d: &mut emb_model::Design, from: usize, chart: Option<&ThreadChart>) {
    let Some(chart) = chart else { return };
    let new: Vec<_> = d.threads.iter().skip(from).map(|t| (t.id, t.color)).collect();
    for (id, color) in new {
        if let Some(k) = chart.threads.iter().position(|t| t.color == color) {
            let i = d.colorway;
            d.set_colorway_look(i, id, chart_look(chart, k));
        }
    }
}

impl AppState {
    /// Gives the objects `ids` the picked thread, as one undo step. A color
    /// that the design does not have becomes a new thread. The thread is
    /// also the thread of the next objects.
    pub fn give_thread(&mut self, ids: &[emb_model::ObjectId], pick: Pick) {
        let d = self.doc.design();
        let known = known_thread(d, &pick);
        if let Some(t) = known {
            self.current_thread = Some(t);
            // No change: no undo step, and the design stays saved.
            if ids.iter().filter_map(|id| d.object(*id)).all(|o| o.thread == t) {
                return;
            }
        }
        let label = if ids.is_empty() {
            tr("Add thread")
        } else {
            tr("Change thread")
        };
        let chart = self.chart().cloned();
        let thread = self.doc.edit(label, |d| {
            let t = known.unwrap_or_else(|| thread_of_pick(d, pick, chart.as_ref()));
            for id in ids {
                if let Some(o) = d.object_mut(*id) {
                    o.thread = t;
                }
            }
            t
        });
        self.current_thread = Some(thread);
    }
}

/// The color box of `resp` for the objects `ids`.
pub fn thread_box(resp: &Response, st: &mut AppState, ids: &[emb_model::ObjectId], now: Rgb) {
    if let Some(pick) = color_box(resp, now, true, false) {
        st.give_thread(ids, pick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn a_picked_color_is_one_undo_step() {
        let mut h = Harness::new();
        h.st.add_sample_objects();
        let start = h.st.doc.design().clone();
        let id = h.st.doc.design().objects()[0].id;
        let look = chart_look(h.st.chart().unwrap(), 3);
        h.st.give_thread(&[id], Pick::Chart(look.clone()));
        let d = h.st.doc.design();
        let t = d.thread(d.object(id).unwrap().thread).unwrap();
        assert_eq!(ThreadLook::of(t), look);
        assert_eq!(d.threads.len(), start.threads.len() + 1);
        // The same pick again: no new thread and no undo step.
        let state = h.st.doc.state_id();
        h.st.give_thread(&[id], Pick::Chart(look));
        assert_eq!(h.st.doc.state_id(), state);
        h.st.undo();
        assert!(h.st.doc.design().same_content(&start));
        // A free color.
        h.st.give_thread(&[id], Pick::Color(Rgb(1, 2, 3)));
        let d = h.st.doc.design();
        assert_eq!(d.thread(d.object(id).unwrap().thread).unwrap().color, Rgb(1, 2, 3));
    }

    /// A small window with the color of the first object and a plain color.
    struct Boxes {
        ctx: egui::Context,
        st: AppState,
        plain: Rgb,
    }

    impl Boxes {
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
            self.ctx.enable_accesskit();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0))),
                events,
                ..Default::default()
            };
            let (st, plain) = (&mut self.st, &mut self.plain);
            let mut out = self.ctx.run_ui(input, |ui| {
                publish(&ui.ctx().clone(), st);
                let id = st.doc.design().objects()[0].id;
                let d = st.doc.design();
                let now = d.thread(d.objects()[0].thread).unwrap().color;
                let r = swatch(ui, now, 18.0, false, "of the object");
                thread_box(&r, st, &[id], now);
                button(ui, plain);
            });
            out.textures_delta.clear();
            crate::test_util::reader_nodes(&out)
        }

        fn click(&mut self, name: &str) {
            self.frame(vec![]);
            let nodes = self.frame(vec![]);
            let at = nodes
                .iter()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("no {name}: {nodes:?}"))
                .1
                .center();
            for pressed in [true, false] {
                self.frame(vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
    }

    /// A field that keeps only a color gives the thread of the chart.
    #[test]
    fn a_color_of_the_chart_has_the_name_and_the_code() {
        let mut h = Harness::new();
        let look = chart_look(h.st.chart().unwrap(), 5);
        let id = h.st.doc.design().objects()[0].id;
        h.st.give_thread(&[id], Pick::Color(look.color));
        let d = h.st.doc.design();
        assert_eq!(ThreadLook::of(d.thread(d.object(id).unwrap().thread).unwrap()), look);
    }

    /// The box opens and its parts work. (Before, the field of the code
    /// asked for the focus under the lock of egui, and the program stopped.)
    #[test]
    fn the_color_box_opens_and_gives_a_color() {
        let mut st = crate::test_util::Harness::new().st;
        let (name, color) = {
            let t = &st.chart().unwrap().threads[2];
            let text = t.code.as_ref().map_or(t.name.clone(), |c| format!("{c}  {}", t.name));
            (text, t.color)
        };
        st.selection.clear();
        let mut b = Boxes {
            ctx: egui::Context::default(),
            st,
            plain: Rgb(200, 30, 45),
        };
        b.click("of the object");
        b.click(&name);
        let d = b.st.doc.design();
        assert_eq!(d.thread(d.objects()[0].thread).unwrap().color, color);
        // A plain color, with a typed code.
        b.click(tr("Change the color"));
        b.click(&Rgb(200, 30, 45).to_hex());
        let all = egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        b.frame(vec![all]);
        b.frame(vec![egui::Event::Text("#0A64C8".into())]);
        b.frame(vec![]);
        assert_eq!(b.plain, Rgb(10, 100, 200));
    }

    #[test]
    fn a_free_color_goes_there_and_back() {
        for c in [Rgb(200, 30, 45), Rgb(0, 0, 0), Rgb(255, 255, 255), Rgb(12, 200, 90)] {
            let back = rgb(HsvaGamma::from(color32(c)));
            for (a, b) in [(c.0, back.0), (c.1, back.1), (c.2, back.2)] {
                assert!(a.abs_diff(b) <= 1, "{c:?} {back:?}");
            }
        }
    }
}
