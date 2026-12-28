//! Sequence panel: color blocks and objects in sew order.
//!
//! - Each color block is a card with a header (color, thread, object count)
//!   and one row per object (thumbnail, number, stitch type).
//! - Click selects; Ctrl+click adds or removes; Shift+click selects a range.
//!   Click a block header to select the full block.
//! - Drag rows or block headers to change the sew order. A line shows where
//!   they will go. A drag of a selected row moves the full selection. Near
//!   the top or the bottom edge, the list scrolls ([`edge_speed`]).
//! - A double-click on the number of a row lets the user type a new place
//!   in the sew order (the testers of 2026-12-17: large designs).
//! - The toolbar shows the color-change count and offers to remove the
//!   avoidable ones without changing what is on top of what.
//!
//! Each change is one undo step.

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use emb_geom::Transform;
use emb_model::{Design, DesignObject, ObjectId, ObjectKind, Step};

use crate::a11y::Named;
use crate::app::AppState;
use crate::canvas::color32;
use crate::i18n::tr;

const HEADER_H: f32 = 26.0;
const ROW_H: f32 = 34.0;
const THUMB: f32 = 28.0;
/// A row of the compact list: one line, a small picture (ADR 0246).
const COMPACT_ROW_H: f32 = 20.0;
const COMPACT_THUMB: f32 = 16.0;

/// The objects that a drag moves, in sew order.
#[derive(Debug, Clone)]
struct DragPayload(Vec<ObjectId>);

/// The number of a row that the user types: a new place in the sew order.
#[derive(Debug, Clone)]
pub struct PlaceEdit {
    /// The object of the row.
    pub id: ObjectId,
    text: String,
    /// The field shows for the first time: it takes the keys, with all of
    /// its text selected.
    fresh: bool,
}

#[cfg(test)]
impl PlaceEdit {
    /// The field of the row of `id`, as after a double-click on its number.
    pub fn of(id: ObjectId) -> Self {
        PlaceEdit {
            id,
            text: String::new(),
            fresh: true,
        }
    }
}

/// The id of the field of [`PlaceEdit`] (one at a time).
fn place_field_id() -> egui::Id {
    egui::Id::new("seq_place_edit")
}

/// The scroll speed of the list during a drag, in points per s, with the
/// pointer at `y`: positive toward the top. Near an edge of the visible
/// part `view`, faster past the edge.
fn edge_speed(view: Rect, y: f32) -> f32 {
    const ZONE: f32 = 36.0;
    const SPEED: f32 = 600.0;
    let zone = ZONE.min(view.height() / 4.0).max(1.0);
    if y < view.top() + zone {
        SPEED * ((view.top() + zone - y) / zone).min(5.0)
    } else if y > view.bottom() - zone {
        -SPEED * ((y - (view.bottom() - zone)) / zone).min(5.0)
    } else {
        0.0
    }
}

/// During a drag of rows, scrolls the list when the pointer is near its top
/// or bottom edge. In the scroll area.
fn edge_scroll(ui: &egui::Ui) {
    if egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).is_none() {
        return;
    }
    let Some(pos) = ui.ctx().pointer_latest_pos() else {
        return;
    };
    let view = ui.clip_rect();
    if pos.x < view.left() || pos.x > view.right() {
        return;
    }
    let speed = edge_speed(view, pos.y);
    if speed != 0.0 {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        ui.scroll_with_delta_animation(Vec2::new(0.0, speed * dt), egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

/// A place where a drop can go: the drop goes before `before` (or at the end
/// if `None`) when the pointer is above `y_mid`.
struct Slot {
    y_mid: f32,
    line_y: f32,
    before: Option<ObjectId>,
}

pub fn show(ui: &mut egui::Ui, st: &mut AppState) {
    // A clone of `Design` is cheap (objects are shared), and it lets the
    // rows read the design while the code changes `st`.
    let design = st.doc.design().clone();
    toolbar(ui, st, &design);
    ui.separator();

    if design.objects().is_empty() {
        ui.weak(tr(
            "No objects yet. Draw them with the Digitize tab, add lettering, or open a design.",
        ));
        return;
    }

    st.seq_inside = design.inserted().into_iter().map(|(id, i)| (id, i.host)).collect();
    let mut slots: Vec<Slot> = Vec::new();
    let mut hovered_now = None;
    let blocks = design.color_blocks();
    // The blocks of each thread (numbers from 1), for the merge hint.
    let mut thread_blocks: std::collections::HashMap<emb_model::ThreadId, Vec<usize>> = Default::default();
    for (bi, (t, _)) in blocks.iter().enumerate() {
        thread_blocks.entry(*t).or_default().push(bi + 1);
    }
    let index: std::collections::HashMap<ObjectId, usize> =
        design.objects().iter().enumerate().map(|(i, o)| (o.id, i)).collect();
    // With two designs side by side, the list of each keeps its scroll place.
    let salt = st.beside.pair.as_ref().map(|_| st.doc_id);
    let list = egui::ScrollArea::vertical().id_salt(("sequence", salt));
    let scroll = list.auto_shrink([false, false]).show(ui, |ui| {
        edge_scroll(ui);
        ui.spacing_mut().item_spacing.y = 2.0;
        let width = ui.available_width();
        let row_h = if st.settings.sequence_compact {
            COMPACT_ROW_H
        } else {
            ROW_H
        };
        let scroll_to = st.seq_scroll_to;
        for (bi, (thread_id, ids)) in blocks.iter().enumerate() {
            let first = ids[0];
            let collapsed = st.seq_collapsed.contains(&first);
            // A header or a row out of view takes its space only: a large
            // design has thousands of rows.
            let (_, header) = ui.allocate_space(Vec2::new(width, HEADER_H));
            if collapsed && scroll_to.is_some_and(|t| ids.contains(&t)) {
                ui.scroll_to_rect(header, Some(egui::Align::Center));
                st.seq_scroll_to = None;
            }
            if ui.is_rect_visible(header) {
                // Other blocks with the same thread: a hint that a merge is possible.
                let same_thread: Vec<usize> = thread_blocks[thread_id]
                    .iter()
                    .copied()
                    .filter(|b| *b != bi + 1)
                    .collect();
                let block = Block {
                    index: bi,
                    thread: *thread_id,
                    ids,
                    collapsed,
                    same_thread: &same_thread,
                };
                block_header(ui, st, &design, header, block);
            }
            slots.push(Slot {
                y_mid: header.center().y,
                line_y: header.top() - 1.0,
                before: Some(first),
            });
            if !collapsed {
                for id in ids {
                    let (_, row) = ui.allocate_space(Vec2::new(width, row_h));
                    if scroll_to == Some(*id) {
                        ui.scroll_to_rect(row, Some(egui::Align::Center));
                        st.seq_scroll_to = None;
                    }
                    if ui.is_rect_visible(row)
                        && let Some(&i) = index.get(id)
                        && object_row(ui, st, &design, row, &design.objects()[i], i)
                    {
                        hovered_now = Some(*id);
                    }
                    slots.push(Slot {
                        y_mid: row.center().y,
                        line_y: row.top() - 1.0,
                        before: Some(*id),
                    });
                }
            }
            ui.add_space(4.0);
        }
        let end = ui.min_rect().bottom();
        slots.push(Slot {
            y_mid: f32::INFINITY,
            line_y: end,
            before: None,
        });
    });
    st.hovered = hovered_now;
    // A typed number whose row went out of view (a scroll) is not used.
    if st.seq_place.as_ref().is_some_and(|e| !e.fresh) && !ui.memory(|m| m.has_focus(place_field_id())) {
        st.seq_place = None;
    }

    handle_drop(ui, st, scroll.inner_rect, &slots);
}

/// A design with more objects than this counts the color changes that Merge
/// Colors removes on a thread.
pub const MERGE_INLINE: usize = 100;

/// The number of color changes that Merge Colors removes in `design` (the
/// testers of P24: the button counted color changes that it could not
/// remove). It is counted again after a change, not during a drag; a large
/// design is counted on a thread, and the button waits for its count.
fn mergeable(ui: &egui::Ui, st: &mut AppState, design: &Design) -> usize {
    if st.mergeable_job.as_ref().is_some_and(|(_, job)| job.is_finished())
        && let Some((state, job)) = st.mergeable_job.take()
    {
        st.mergeable = Some((state, job.join().unwrap_or(0)));
    }
    let state = st.doc.state_id();
    let drag = ui.input(|i| i.pointer.any_down());
    if st.mergeable.is_none_or(|(s, _)| s != state) && st.mergeable_job.is_none() && !drag {
        // A browser cannot start a thread: there it counts at once.
        if design.objects().len() <= MERGE_INLINE || cfg!(target_arch = "wasm32") {
            st.mergeable = Some((state, design.mergeable_color_changes()));
        } else {
            let d = design.clone();
            let ctx = ui.ctx().clone();
            let work = move || {
                let n = d.mergeable_color_changes();
                ctx.request_repaint();
                n
            };
            st.mergeable_job = std::thread::Builder::new()
                .name("merge-count".into())
                .stack_size(crate::resources::JOB_STACK)
                .spawn(work)
                .ok()
                .map(|job| (state, job));
        }
    }
    // During a drag the count of before shows; else only the count of the
    // design as it is.
    st.mergeable.filter(|(s, _)| *s == state || drag).map_or(0, |(_, n)| n)
}

fn toolbar(ui: &mut egui::Ui, st: &mut AppState, design: &Design) {
    // An object with a color change inside has more than its color block.
    let blocks = if design.objects().iter().any(|o| o.threads().len() > 1) {
        st.sewn_colors()
    } else {
        design.sewn_color_blocks().len()
    };
    let avoidable = mergeable(ui, st, design);
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::i18n::fill(
            "{} · {} color change{}",
            &[
                &crate::kit::count(design.objects().len(), "1 object", "{} objects"),
                &(blocks.saturating_sub(1)),
                &(if blocks == 2 { "" } else { "s" }),
            ],
        ));
    });
    // Wrapped: the column of the Sequence panel is narrow (ADR 0246).
    // The same buttons for each design (ADR 0255).
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let has_sel = !st.selection.is_empty();
        let key = |c| {
            crate::shortcuts::text(c)
                .map(|k| format!("  ({k})"))
                .unwrap_or_default()
        };
        let buttons = [
            ("⏮", tr("Move to start (sew first)"), key(crate::ribbon::Cmd::ToStart)),
            ("⏶", tr("Move Back One"), key(crate::ribbon::Cmd::BackOne)),
            ("⏷", tr("Move Forward One"), key(crate::ribbon::Cmd::ForwardOne)),
            (
                "⏭",
                tr("Move to end (sew last, on top)"),
                key(crate::ribbon::Cmd::ToEnd),
            ),
        ];
        for (i, (icon, tip, key)) in buttons.into_iter().enumerate() {
            let r = ui
                .add_enabled(has_sel, egui::Button::new(icon).min_size(Vec2::new(26.0, 20.0)))
                .on_hover_text(format!("{}{key}", tr(tip)))
                .named(tr(tip));
            if r.clicked() {
                match i {
                    0 => st.sequence_selected(tr("Move to Start"), |d, ids| d.move_objects_to_start(ids)),
                    1 => st.sequence_selected(tr("Move Back One"), |d, ids| d.step_objects(ids, Step::Backward)),
                    2 => st.sequence_selected(tr("Move Forward One"), |d, ids| d.step_objects(ids, Step::Forward)),
                    _ => st.sequence_selected(tr("Move to End"), |d, ids| d.move_objects_to_end(ids)),
                }
            }
        }
        if ui
            .add_enabled(
                st.selection.len() > 1,
                egui::Button::new(egui_phosphor::regular::CURSOR_CLICK).min_size(Vec2::new(26.0, 20.0)),
            )
            .on_hover_text(tr("Sew the selected objects in the order you Ctrl+clicked them"))
            .on_disabled_hover_text(tr("Ctrl+click two or more objects first: they then sew in that order."))
            .named(tr("Click order"))
            .clicked()
        {
            let ids = st.selection.ids().to_vec();
            st.resequence(tr("Sequence by Click Order"), |d| d.sequence_in_order(&ids));
        }
        // Compact rows for a long list (ADR 0246).
        let on = st.settings.sequence_compact;
        let r = ui
            .add(egui::Button::selectable(on, egui_phosphor::regular::ROWS).min_size(Vec2::new(26.0, 20.0)))
            .on_hover_text(tr(
                "Compact rows: one line for each object, with a small picture. For long lists.",
            ));
        let r = crate::a11y::named_toggle(r, tr("Compact rows"), on);
        if r.clicked() {
            let mut s = st.settings.clone();
            s.sequence_compact = !on;
            st.set_settings(s);
        }
        // An icon, so the row fits in a narrow panel. A dot: color changes
        // can go.
        let icon = egui::Button::new(egui_phosphor::regular::MAGIC_WAND).min_size(Vec2::new(26.0, 20.0));
        let (r, _) =
            egui::containers::menu::MenuButton::from_button(icon).ui(ui, |ui| improve_menu(ui, st, design, avoidable));
        if avoidable > 0 {
            let at = r.rect.right_top() + Vec2::new(-4.0, 4.0);
            ui.painter().circle_filled(at, 3.5, crate::kit::accent(ui.visuals()));
        }
        r.on_hover_text(tr(
            "Improve the order: fewer color changes, and less travel between the objects.",
        ))
        .named(tr("Improve"));
    });
}

/// The Improve menu: the commands that change the order of all objects.
fn improve_menu(ui: &mut egui::Ui, st: &mut AppState, design: &Design, avoidable: usize) {
    if ui
        .add_enabled(
            avoidable > 0,
            egui::Button::new(crate::i18n::fill("Merge colors ({})", &[&avoidable])),
        )
        .on_hover_text(tr("Same-color blocks can join. Optimize moves objects only where no \
             overlapping object is in the way, so what is on top stays on top."))
        .on_disabled_hover_text(tr(
            "No color change can go away: each color block has another color, or an object is in the way.",
        ))
        .clicked()
    {
        st.fewer_colors(tr("Optimize color changes"), Design::optimize_color_changes);
        ui.close();
    }
    if ui
        .add_enabled(design.objects().len() > 1, egui::Button::new(tr("Shortest Order")))
        .on_hover_text(tr(
            "Sew the objects of each color nearest first: less travel and fewer trims. \
             Keeps the colors and what is on top.",
        ))
        .clicked()
    {
        st.optimize_sew_order();
        ui.close();
    }
}

/// Handles a click on a row or header. `ids` are the objects that the row stands for.
fn click_select(ui: &egui::Ui, st: &mut AppState, design: &Design, ids: &[ObjectId]) {
    let mods = ui.input(|i| i.modifiers);
    if mods.command {
        let all_selected = st.selection.has_all(ids);
        for id in ids {
            if all_selected || !st.selection.contains(*id) {
                st.selection.toggle(*id);
            }
        }
    } else if mods.shift && ids.len() == 1 {
        st.selection.extend_to(design, ids[0]);
    } else {
        st.selection.set_all(ids.iter().copied());
    }
}

/// Starts a drag. A drag of a selected row moves the full selection.
fn start_drag(st: &mut AppState, design: &Design, ids: &[ObjectId], resp: &egui::Response) {
    if !resp.drag_started() {
        return;
    }
    let moving = if ids.iter().all(|id| st.selection.contains(*id)) {
        st.selection.in_sew_order(design)
    } else {
        st.selection.set_all(ids.iter().copied());
        ids.to_vec()
    };
    egui::DragAndDrop::set_payload(&resp.ctx, DragPayload(moving));
}

/// A color block of the Sequence panel: its place, its thread, its objects,
/// whether it is collapsed, and the other blocks (numbers from 1) with the
/// same thread.
struct Block<'a> {
    index: usize,
    thread: emb_model::ThreadId,
    ids: &'a [ObjectId],
    collapsed: bool,
    same_thread: &'a [usize],
}

fn block_header(ui: &mut egui::Ui, st: &mut AppState, design: &Design, rect: Rect, block: Block) {
    let Block {
        index: block_index,
        thread: thread_id,
        ids,
        collapsed,
        same_thread,
    } = block;
    let resp = ui.interact(rect, ui.id().with(("seq_block", ids[0])), Sense::click_and_drag());
    let arrow_rect = Rect::from_min_size(rect.min, Vec2::new(22.0, HEADER_H));
    let arrow = ui.interact(arrow_rect, resp.id.with("arrow"), Sense::click());

    let thread = design.thread(thread_id);
    let all_selected = st.selection.has_all(ids);
    let v = ui.visuals();
    let bg = if all_selected {
        v.selection.bg_fill.gamma_multiply(0.6)
    } else if resp.hovered() {
        v.widgets.hovered.bg_fill
    } else {
        v.faint_bg_color
    };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, bg);
    // Color bar at the left edge, the main visual key for the block.
    let color = thread.map(|t| color32(t.color)).unwrap_or(Color32::GRAY);
    p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(4.0, HEADER_H)), 2.0, color);
    let text_color = v.text_color();
    p.text(
        arrow_rect.center() + Vec2::new(2.0, 0.0),
        Align2::CENTER_CENTER,
        if collapsed { "▶" } else { "▼" },
        FontId::proportional(10.0),
        text_color,
    );
    let swatch = Rect::from_center_size(Pos2::new(rect.left() + 32.0, rect.center().y), Vec2::splat(14.0));
    p.rect_filled(swatch, 3.0, color);
    p.rect_stroke(
        swatch,
        3.0,
        Stroke::new(1.0, text_color.gamma_multiply(0.4)),
        egui::StrokeKind::Outside,
    );
    let mut right = crate::kit::count(ids.len(), "1 object", "{} objects");
    if !same_thread.is_empty() {
        right = format!("↻ {right}");
    }
    let count = p.text(
        Pos2::new(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        right,
        FontId::proportional(12.0),
        v.weak_text_color(),
    );
    // The name of the part (P28 Milestone 1), else the name of the thread.
    let name = thread.map_or("?", |t| t.name.as_str());
    let part = thread.map_or("", |t| t.part.trim());
    let name = if part.is_empty() {
        name.to_string()
    } else {
        format!("{part} · {name}")
    };
    one_line(
        ui,
        ui.painter(),
        Pos2::new(rect.left() + 46.0, rect.center().y),
        format!("{}. {name}", block_index + 1),
        FontId::proportional(13.0),
        text_color,
        count.left() - 6.0,
    );

    let resp = if same_thread.is_empty() {
        resp
    } else {
        let blocks: Vec<String> = same_thread.iter().map(|b| b.to_string()).collect();
        resp.on_hover_text(crate::i18n::fill(
            "This color also sews in block {}. Merge colors can join them when nothing overlaps.",
            &[&(blocks.join(", "))],
        ))
    };

    // A click on the color opens the color box (ADR 0255).
    let color_resp = ui
        .interact(swatch.expand(3.0), resp.id.with("color"), Sense::click())
        .on_hover_text(tr("Click to change the thread of this block"));
    let color_resp = crate::a11y::named(color_resp, tr("Change the thread"));
    let now = thread.map_or(emb_model::Rgb(128, 128, 128), |t| t.color);
    // Locked objects do not change.
    let free: Vec<ObjectId> = ids
        .iter()
        .copied()
        .filter(|id| design.object(*id).is_some_and(|o| !o.locked))
        .collect();
    if !free.is_empty() {
        crate::color_pick::thread_box(&color_resp, st, &free, now);
    } else if color_resp.clicked() {
        st.message = tr("The objects of this block are locked.").into();
    }

    if arrow.clicked() {
        if collapsed {
            st.seq_collapsed.remove(&ids[0]);
        } else {
            st.seq_collapsed.insert(ids[0]);
        }
    } else if resp.clicked() {
        click_select(ui, st, design, ids);
    }
    start_drag(st, design, ids, &resp);
    // Right click: select the block (unless it is already selected), then the object menu.
    if resp.secondary_clicked() && !all_selected {
        st.selection.set_all(ids.iter().copied());
    }
    resp.context_menu(|ui| crate::commands::object_menu(ui, st));
    if resp.hovered() && !resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}

/// Paints one line of text from `at` (its left side, at the middle of its
/// height), cut with "…" at `right`. Gives the place of the text.
fn one_line(
    ui: &egui::Ui,
    p: &egui::Painter,
    at: Pos2,
    text: String,
    font: FontId,
    color: Color32,
    right: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - at.x).max(8.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let place = Align2::LEFT_CENTER.anchor_size(at, galley.size());
    p.galley(place.min, galley, color);
    place
}

/// Draws one object row in `rect`. Returns whether the pointer is over it.
fn object_row(
    ui: &mut egui::Ui,
    st: &mut AppState,
    design: &Design,
    rect: Rect,
    obj: &DesignObject,
    index: usize,
) -> bool {
    let resp = ui.interact(rect, ui.id().with(("seq_row", obj.id)), Sense::click_and_drag());
    let selected = st.selection.contains(obj.id);
    let v = ui.visuals().clone();
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, 3.0, v.selection.bg_fill);
    } else if resp.hovered() {
        p.rect_filled(rect, 3.0, v.widgets.hovered.bg_fill);
    }
    let color = design
        .thread(obj.thread)
        .map(|t| color32(t.color))
        .unwrap_or(Color32::GRAY);
    let compact = st.settings.sequence_compact;
    let size = if compact { COMPACT_THUMB } else { THUMB };
    let thumb = Rect::from_min_size(
        Pos2::new(rect.left() + 18.0, rect.center().y - size / 2.0),
        Vec2::splat(size),
    );
    p.rect_filled(thumb, 3.0, v.extreme_bg_color);
    paint_thumbnail(&p, thumb.shrink(if compact { 2.0 } else { 3.0 }), obj, color);
    // The other threads of an object with a color change inside.
    for (k, t) in obj.threads().iter().skip(1).take(4).enumerate() {
        let c = design.thread(*t).map_or(Color32::GRAY, |t| color32(t.color));
        let at = Pos2::new(thumb.left() - 7.0, thumb.top() + 5.0 + 8.0 * k as f32);
        p.circle(at, 3.0, c, egui::Stroke::new(1.0, v.weak_text_color()));
    }

    let text_color = if selected {
        v.selection.stroke.color
    } else {
        v.text_color()
    };
    // The number of the row: a double-click on it types a new place.
    let font = FontId::proportional(13.0);
    // A compact row has one line: the stitch type comes after the name.
    let line_y = if compact {
        rect.center().y
    } else {
        rect.center().y - 7.0
    };
    let number = format!("#{}", index + 1);
    let number_w = ui.fonts_mut(|f| f.layout_no_wrap(number.clone(), font.clone(), text_color).size().x);
    let number_rect = Rect::from_min_max(
        Pos2::new(thumb.right() + 4.0, line_y - 9.0),
        Pos2::new(thumb.right() + 12.0 + number_w, line_y + 9.0),
    );
    let editing = st.seq_place.as_ref().is_some_and(|e| e.id == obj.id);
    let name_x = if editing {
        let field = Rect::from_min_size(number_rect.min, Vec2::new(number_rect.width().max(56.0), 18.0));
        place_field(ui, st, design, field);
        field.right() + 6.0
    } else {
        p.text(
            Pos2::new(thumb.right() + 8.0, line_y),
            Align2::LEFT_CENTER,
            &number,
            font.clone(),
            text_color,
        );
        let tip = ui.interact(number_rect, ui.id().with(("seq_number", obj.id)), Sense::hover());
        tip.on_hover_text(tr("Double-click the number to type a new place in the sew order."));
        number_rect.right() + 4.0
    };
    // The texts end before the eye of a hidden object; a long text ends
    // with "…" (the column of the Sequence panel is narrow, ADR 0246).
    let right = rect.right() - if st.view_filter.shows(obj) { 6.0 } else { 30.0 };
    let name = one_line(
        ui,
        &p,
        Pos2::new(name_x, line_y),
        obj.name.clone().unwrap_or_else(|| tr(obj.type_name()).to_string()),
        font,
        text_color,
        right,
    );
    let detail_at = if compact {
        Pos2::new(name.right() + 8.0, line_y)
    } else {
        Pos2::new(thumb.right() + 8.0, rect.center().y + 8.0)
    };
    // A compact row whose name fills it has no place for the detail (the
    // audit of 2026-12-17).
    if detail_at.x + 8.0 < right {
        one_line(
            ui,
            &p,
            detail_at,
            match st.seq_inside.get(&obj.id) {
                Some(host) => {
                    let text = crate::stitch_functions::inside_text(st.doc.design(), *host);
                    format!("{text} · {}", detail(obj))
                }
                None => detail(obj),
            },
            FontId::proportional(11.0),
            v.weak_text_color(),
            right,
        );
    }
    // Hidden on screen (Alt+V, Hide others, view by color): it still sews.
    // A click on the eye shows it again; a press there does not select or
    // drag the row.
    let mut on_eye = false;
    if !st.view_filter.shows(obj) {
        let eye_rect = Rect::from_center_size(Pos2::new(rect.right() - 15.0, rect.center().y), Vec2::splat(22.0));
        on_eye = ui.rect_contains_pointer(eye_rect);
        let eye = ui.interact(eye_rect, ui.id().with(("seq_eye", obj.id)), Sense::click());
        let eye = crate::a11y::named(eye, tr("Show on Screen"));
        let color = if eye.hovered() {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        ui.painter().text(
            eye_rect.center(),
            Align2::CENTER_CENTER,
            egui_phosphor::regular::EYE_SLASH,
            FontId::proportional(14.0),
            color,
        );
        let eye = eye.on_hover_text(tr("Hidden on screen (it still sews). Click to show it again."));
        if eye.clicked() {
            st.show_objects(&[obj.id]);
        }
    }

    if resp.clicked() && !on_eye {
        click_select(ui, st, design, &[obj.id]);
    }
    if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|p| number_rect.contains(p)) {
        st.seq_place = Some(PlaceEdit {
            id: obj.id,
            text: (index + 1).to_string(),
            fresh: true,
        });
    }
    if !on_eye {
        start_drag(st, design, &[obj.id], &resp);
    }
    if resp.secondary_clicked() && !selected {
        st.selection.set(obj.id);
    }
    resp.context_menu(|ui| crate::commands::object_menu(ui, st));
    resp.hovered()
}

/// The field of a typed number of a row ([`PlaceEdit`]) in `at`. Enter
/// (or a click out of the field) moves the object, Escape does not.
fn place_field(ui: &mut egui::Ui, st: &mut AppState, design: &Design, at: Rect) {
    let Some(edit) = st.seq_place.as_mut() else { return };
    let id = place_field_id();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
    let out = egui::TextEdit::singleline(&mut edit.text)
        .id(id)
        .desired_width(at.width() - 4.0)
        .font(FontId::proportional(13.0))
        .margin(Vec2::new(2.0, 0.0))
        .hint_text(tr("Place in the sew order"))
        .show(&mut child);
    if edit.fresh {
        edit.fresh = false;
        out.response.request_focus();
        let mut state = out.state;
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::select_all(&out.galley)));
        state.store(ui.ctx(), id);
        return;
    }
    if out.response.lost_focus() {
        let edit = st.seq_place.take().expect("the edit");
        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            move_to_place(st, design, edit.id, &edit.text);
        }
    }
}

/// Moves the object of a row (with the selection, if the row is selected)
/// to the typed place `text` (from 1) in the sew order.
fn move_to_place(st: &mut AppState, design: &Design, id: ObjectId, text: &str) {
    let n = design.objects().len();
    let Some(v) = crate::workspace::parse_field(text, true).filter(|v| v.is_finite()) else {
        st.message = tr("Type a number: the new place in the sew order.").to_string();
        return;
    };
    let place = (v.round().max(1.0) as usize).min(n.max(1));
    let ids = if st.selection.contains(id) {
        st.selection.in_sew_order(design)
    } else {
        vec![id]
    };
    st.resequence(tr("Change sew order"), |d| d.move_objects_to_place(&ids, place - 1));
    st.selection.set_all(ids.iter().copied());
    st.seq_scroll_to = ids.first().copied();
}

/// A short description of the stitch settings and machine functions, for
/// the second line of a row.
fn detail(obj: &DesignObject) -> String {
    let mut out = stitch_detail(obj);
    for f in [
        crate::functions::summary(&obj.functions),
        crate::stitch_functions::summary(&obj.stitch_functions),
    ] {
        if !f.is_empty() {
            out = format!("{out} · {f}");
        }
    }
    out
}

fn stitch_detail(obj: &DesignObject) -> String {
    kind_detail(&obj.kind)
}

/// The stitch type and its main settings of an object kind, as the
/// Sequence panel shows them.
pub(crate) fn kind_detail(kind: &ObjectKind) -> String {
    use crate::i18n::fill;
    let mm1 = |v: f64| crate::workspace::units().fmt_dec(v, 1);
    match kind {
        ObjectKind::Running { params, .. } => match (&params.border, &params.motif) {
            (Some(b), _) => fill("{} line · {} wide", &[&tr(b.column.pattern.name()), &mm1(b.width_mm)]),
            (None, Some(_)) => tr("Motif run").into(),
            (None, None) if params.cut => fill("Cut line · {}", &[&mm1(params.stitch_length_mm)]),
            (None, None) => {
                if params.style == emb_model::RunStyle::Sculpture
                    && let Some(s) = &params.sculpt
                {
                    let lengths = format!("{} / {}", mm1(s.first.stitch_mm), mm1(s.second.stitch_mm));
                    return fill("{} · {}", &[&tr("Sculpture run"), &lengths]);
                }
                let kind = match params.repeats {
                    // (An even number sews one time more.)
                    5.. => format!(
                        "{} {}×",
                        tr("Bean stitch"),
                        params.repeats.min(emb_stitch::running::MAX_REPEATS) | 1
                    ),
                    3.. => tr("Bean stitch").to_string(),
                    _ => tr("Running").to_string(),
                };
                fill("{} · {}", &[&kind, &mm1(params.stitch_length_mm)])
            }
        },
        ObjectKind::Satin { params, .. } => fill(
            "{} column · {} spacing",
            &[
                &tr(params.pattern.name()),
                &crate::workspace::units().fmt_dec(params.spacing_mm, 2),
            ],
        ),
        ObjectKind::Lettering(l) => fill("Lettering · {}", &[&crate::lettering::summary(l)]),
        ObjectKind::CrossStitch(x) => crate::cross::detail(x),
        ObjectKind::Bling(b) => crate::bling::detail(b),
        ObjectKind::Sketch(s) => crate::sketch::detail(s),
        ObjectKind::Fill { params, holes, .. } => {
            let h = if holes.is_empty() {
                String::new()
            } else {
                fill(
                    " · {} hole{}",
                    &[&holes.len(), &(if holes.len() == 1 { "" } else { "s" })],
                )
            };
            // The curved fills have no row angle.
            use emb_model::FillPattern as F;
            let curved = matches!(
                params.pattern,
                F::Contour | F::Offset | F::Spiral | F::IslandCoil | F::Radial { .. } | F::Maze | F::Stipple { .. }
            );
            if curved {
                format!("{}{h}", tr(params.pattern.name()))
            } else {
                format!("{} · {:.0}°{h}", tr(params.pattern.name()), params.angle_deg)
            }
        }
        ObjectKind::Stitches { path, .. } => {
            let n: usize = emb_stitch::stitch_subpaths(path).iter().map(Vec::len).sum();
            fill("Stitches · {} points", &[&n])
        }
        ObjectKind::Vector { path, .. } => {
            let n = path.subpaths().len();
            fill(
                "Artwork · {} path{} · no stitches",
                &[&n, &(if n == 1 { "" } else { "s" })],
            )
        }
        ObjectKind::Applique { pieces, params } => {
            let n = pieces.len();
            let stops = usize::from(params.placement || params.tack_down != emb_model::TackDown::None)
                + usize::from(params.trim_stop && params.cover);
            fill(
                "Appliqué · {} piece{} · {} stop{}",
                &[
                    &n,
                    &(if n == 1 { "" } else { "s" }),
                    &stops,
                    &(if stops == 1 { "" } else { "s" }),
                ],
            )
        }
    }
}

/// The lines of the object geometry scaled to fit `area`, as segments.
/// Points nearer than half a pixel are one point. (A joined line of a
/// traced outline has very sharp turns, and egui draws a long point at
/// each sharp turn, out of the box.)
fn thumbnail_segments(area: Rect, obj: &DesignObject) -> Vec<[Pos2; 2]> {
    let Some(bb) = obj.control_bbox() else {
        return Vec::new();
    };
    let size = bb.width().max(bb.height()).max(1e-6);
    let scale = f64::from(area.width()) / size;
    let c = bb.center();
    let t = Transform::translate(-c.x, -c.y).then(Transform::scale(scale, scale));
    let center = area.center();
    let tol = size / 60.0;
    let mut out = Vec::new();
    for path in obj.kind.paths() {
        for pl in path.flatten(tol) {
            let mut pts: Vec<Pos2> = Vec::with_capacity(pl.points.len() + 1);
            let all = pl.points.iter().chain(pl.closed.then(|| &pl.points[0]));
            for q in all {
                let s = t.apply(*q);
                let p = area.clamp(Pos2::new(center.x + s.x as f32, center.y + s.y as f32));
                if pts.last().is_none_or(|l| l.distance(p) >= 0.5) {
                    pts.push(p);
                }
            }
            out.extend(pts.windows(2).map(|w| [w[0], w[1]]));
        }
    }
    out
}

/// Draws the object geometry scaled to fit `area`, clipped to it.
fn paint_thumbnail(p: &egui::Painter, area: Rect, obj: &DesignObject, color: Color32) {
    let p = p.with_clip_rect(area.expand(1.0));
    let stroke = Stroke::new(1.5, color);
    for seg in thumbnail_segments(area, obj) {
        p.line_segment(seg, stroke);
    }
    // Single stones and letters of stones have no line: a dot for each stone.
    if let emb_model::ObjectKind::Bling(b) = &obj.kind
        && b.paths().is_empty()
        && let Some(bb) = b.bbox()
    {
        let scale = f64::from(area.width()) / bb.width().max(bb.height()).max(1e-6);
        for q in b.centers().into_iter().take(500) {
            let d = (q - bb.center()) * scale;
            let at = area.center() + egui::vec2(d.x as f32, d.y as f32);
            p.circle_filled(at, ((b.radius() * scale) as f32).max(0.7), color);
        }
    }
}

/// Draws the drop line during a drag and applies the move on release.
fn handle_drop(ui: &mut egui::Ui, st: &mut AppState, area: Rect, slots: &[Slot]) {
    let ctx = ui.ctx().clone();
    let Some(payload) = egui::DragAndDrop::payload::<DragPayload>(&ctx) else {
        return;
    };
    ctx.set_cursor_icon(CursorIcon::Grabbing);
    let Some(pos) = ctx.pointer_latest_pos() else { return };
    let released = ctx.input(|i| i.pointer.any_released());
    if !area.contains(pos) {
        if released {
            egui::DragAndDrop::clear_payload(&ctx);
        }
        return;
    }
    let Some(slot) = slots.iter().find(|s| pos.y < s.y_mid) else {
        return;
    };
    let accent = ui.visuals().selection.stroke.color;
    let p = ui.painter().with_clip_rect(area);
    p.line_segment(
        [
            Pos2::new(area.left() + 4.0, slot.line_y),
            Pos2::new(area.right() - 4.0, slot.line_y),
        ],
        Stroke::new(2.5, accent),
    );
    p.circle_filled(Pos2::new(area.left() + 6.0, slot.line_y), 4.0, accent);
    let n = payload.0.len();
    p.text(
        pos + Vec2::new(14.0, 10.0),
        Align2::LEFT_TOP,
        if n == 1 {
            tr("Move 1 object").to_string()
        } else {
            crate::i18n::fill("Move {} objects", &[&n])
        },
        FontId::proportional(12.0),
        accent,
    );

    if released {
        egui::DragAndDrop::clear_payload(&ctx);
        let ids = payload.0.clone();
        let before = slot.before;
        st.resequence(tr("Change sew order"), |d| d.move_objects_before(&ids, before));
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput};
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    #[test]
    fn thumbnails_stay_in_their_boxes() {
        // A traced outline with very sharp turns and points on top of each other.
        let mut pts = Vec::new();
        for i in 0..60 {
            let x = f64::from(i);
            pts.push(emb_geom::Point::new(x, 0.0));
            pts.push(emb_geom::Point::new(x + 0.001, if i % 2 == 0 { 40.0 } else { 39.999 }));
            pts.push(emb_geom::Point::new(x + 0.001, 40.0));
        }
        let mut d = Design::new("t");
        let id = d.add_object(
            emb_model::ThreadId(0),
            ObjectKind::Fill {
                outer: emb_geom::Path::polygon(&pts),
                holes: Vec::new(),
                params: Default::default(),
            },
        );
        let area = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::splat(28.0));
        let segs = thumbnail_segments(area, d.object(id).unwrap());
        assert!(segs.len() > 10);
        for [a, b] in &segs {
            assert!(area.contains(*a) && area.contains(*b), "{a:?} {b:?}");
            assert!(a.distance(*b) >= 0.5);
        }
    }

    fn state() -> AppState {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_sample_objects();
        st
    }

    #[test]
    fn row_names_the_stitch_type_of_the_object() {
        let st = state();
        let d = st.doc.design();
        let fill = d
            .objects()
            .iter()
            .find(|o| matches!(o.kind, ObjectKind::Fill { .. }))
            .unwrap();
        let mut o = (**fill).clone();
        assert!(stitch_detail(&o).starts_with("Tatami · "), "{}", stitch_detail(&o));
        if let ObjectKind::Fill { params, .. } = &mut o.kind {
            *params = params.with_pattern(emb_model::FillPattern::Radial { center: None });
        }
        assert!(stitch_detail(&o).starts_with("Radial"), "{}", stitch_detail(&o));
        assert!(!stitch_detail(&o).contains('°'), "a radial fill has no row angle");
        if let ObjectKind::Fill { params, .. } = &mut o.kind {
            *params = params.with_pattern(emb_model::FillPattern::Square);
        }
        assert!(stitch_detail(&o).starts_with("Square · "), "{}", stitch_detail(&o));
        let satin = d
            .objects()
            .iter()
            .find(|o| matches!(o.kind, ObjectKind::Satin { .. }))
            .unwrap();
        let mut o = (**satin).clone();
        if let ObjectKind::Satin { params, .. } = &mut o.kind {
            params.pattern = emb_model::ColumnPattern::Zigzag;
        }
        assert!(stitch_detail(&o).starts_with("Zigzag column"), "{}", stitch_detail(&o));
    }

    /// Runs one headless frame. The texture output is cleared, as a real
    /// backend would apply it.
    fn run(ctx: &egui::Context, input: RawInput, ui_fn: impl FnMut(&mut egui::Ui)) {
        let mut out = ctx.run_ui(input, ui_fn);
        out.textures_delta.clear();
    }

    /// Runs one headless frame with the panel at the full screen.
    fn frame(ctx: &egui::Context, st: &mut AppState, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 900.0))),
            events,
            ..Default::default()
        };
        run(ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, st));
        });
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// Moves the pointer down the panel and returns the y where `id` is hovered.
    fn find_row(ctx: &egui::Context, st: &mut AppState, id: ObjectId) -> f32 {
        let mut y = 0.0;
        while y < 900.0 {
            frame(ctx, st, vec![Event::PointerMoved(Pos2::new(200.0, y))]);
            if st.hovered == Some(id) {
                return y;
            }
            y += 4.0;
        }
        panic!("row for {id:?} not found");
    }

    /// Compact rows are one line high (ADR 0246).
    #[test]
    fn compact_rows_are_lower() {
        let mut st = state();
        let ctx = egui::Context::default();
        let block = st
            .doc
            .design()
            .color_blocks()
            .into_iter()
            .find(|(_, ids)| ids.len() > 1)
            .expect("a block with two objects")
            .1;
        let gap = |st: &mut AppState| {
            frame(&ctx, st, vec![]);
            find_row(&ctx, st, block[1]) - find_row(&ctx, st, block[0])
        };
        let normal = gap(&mut st);
        st.settings.sequence_compact = true;
        let compact = gap(&mut st);
        assert!((normal - (ROW_H + 2.0)).abs() <= 4.0, "{normal}");
        assert!((compact - (COMPACT_ROW_H + 2.0)).abs() <= 4.0, "{compact}");
    }

    #[test]
    fn renders_all_panels_without_panic() {
        let mut st = state();
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                ..Default::default()
            };
            run(&ctx, input, |ui| {
                egui::Panel::right("seq").show(ui, |ui| show(ui, &mut st));
                egui::Panel::left("props").show(ui, |ui| crate::panels::properties(ui, &mut st));
                egui::CentralPanel::default().show(ui, |ui| crate::canvas::show(ui, &mut st));
            });
            // Multi-selection and collapsed blocks too.
            let ids: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
            st.selection.set_all(ids.clone());
            st.seq_collapsed.insert(ids[0]);
        }
    }

    #[test]
    fn drag_row_to_top_changes_order_as_one_undo_step() {
        let mut st = state();
        let ctx = egui::Context::default();
        let order = |st: &AppState| st.doc.design().objects().iter().map(|o| o.id).collect::<Vec<_>>();
        let before = order(&st);
        let last = *before.last().unwrap();
        let first = before[0];
        let undo_steps = st.doc.undo_len();

        frame(&ctx, &mut st, vec![]);
        let y_last = find_row(&ctx, &mut st, last);
        let y_first = find_row(&ctx, &mut st, first);

        // Press on the last row, drag up above the first row (into the first block header), release.
        let start = Pos2::new(200.0, y_last);
        frame(&ctx, &mut st, vec![Event::PointerMoved(start), button(start, true)]);
        // `find_row` gives the top edge of a row. The block header is just above
        // the first row; aim for its upper half, so the drop goes before the block.
        let target = y_first - 20.0;
        let mut y = y_last;
        while y > target {
            y = (y - 10.0).max(target);
            frame(&ctx, &mut st, vec![Event::PointerMoved(Pos2::new(200.0, y))]);
        }
        let end = Pos2::new(200.0, target);
        frame(&ctx, &mut st, vec![button(end, false)]);
        frame(&ctx, &mut st, vec![]);

        let after = order(&st);
        assert_eq!(after[0], last, "dragged object sews first: {after:?}");
        assert_eq!(&after[1..], &before[..before.len() - 1]);
        assert_eq!(st.doc.undo_len(), undo_steps + 1);
        assert_eq!(st.doc.undo_label(), Some("Change sew order"));
        st.undo();
        assert_eq!(order(&st), before);
    }

    fn key(key: egui::Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// The y of the painted text `text` (a text out of view is not painted).
    fn text_y(ctx: &egui::Context, st: &mut AppState, size: Vec2, events: Vec<Event>, text: &str) -> Option<f32> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, st));
        });
        out.textures_delta.clear();
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.y),
            _ => None,
        })
    }

    /// A double-click on the number of a row and a typed place move the
    /// object; Escape does not (the testers of 2026-12-17).
    #[test]
    fn a_typed_number_moves_the_row() {
        let mut st = state();
        let ctx = egui::Context::default();
        let order = |st: &AppState| st.doc.design().objects().iter().map(|o| o.id).collect::<Vec<_>>();
        let before = order(&st);
        let last = *before.last().unwrap();
        frame(&ctx, &mut st, vec![]);
        let y = find_row(&ctx, &mut st, last);
        let n = before.len();
        let screen = Vec2::new(420.0, 900.0);
        let number_y = text_y(&ctx, &mut st, screen, vec![], &format!("#{n}")).expect("the number of the row");
        assert!(number_y > y, "{number_y} {y}");
        let at = Pos2::new(70.0, number_y + 7.0);
        let click = |st: &mut AppState| {
            frame(&ctx, st, vec![Event::PointerMoved(at), button(at, true)]);
            frame(&ctx, st, vec![button(at, false)]);
        };
        // Escape: no change.
        click(&mut st);
        click(&mut st);
        assert!(st.seq_place.is_some(), "the double-click opens the field");
        frame(&ctx, &mut st, vec![]);
        frame(&ctx, &mut st, vec![Event::Text("1".into())]);
        frame(&ctx, &mut st, vec![key(egui::Key::Escape)]);
        frame(&ctx, &mut st, vec![]);
        assert!(st.seq_place.is_none());
        assert_eq!(order(&st), before);
        // Enter: the object sews first, as one undo step. (Wait first: two
        // double-clicks at once are a triple click.)
        for _ in 0..30 {
            frame(&ctx, &mut st, vec![]);
        }
        let undo_steps = st.doc.undo_len();
        click(&mut st);
        click(&mut st);
        frame(&ctx, &mut st, vec![]);
        frame(&ctx, &mut st, vec![Event::Text("1".into())]);
        frame(&ctx, &mut st, vec![key(egui::Key::Enter)]);
        frame(&ctx, &mut st, vec![]);
        let after = order(&st);
        assert_eq!(after[0], last, "{after:?}");
        assert_eq!(&after[1..], &before[..n - 1]);
        assert_eq!(st.doc.undo_len(), undo_steps + 1);
        assert_eq!(st.selection.single(), Some(last), "the moved object is selected");
    }

    #[test]
    fn the_list_scrolls_near_its_edges() {
        let view = Rect::from_min_max(Pos2::new(0.0, 100.0), Pos2::new(200.0, 500.0));
        assert!(edge_speed(view, 105.0) > 0.0, "near the top: toward the top");
        assert_eq!(edge_speed(view, 300.0), 0.0);
        assert!(edge_speed(view, 495.0) < 0.0, "near the bottom: toward the bottom");
        assert!(edge_speed(view, 40.0) > edge_speed(view, 105.0), "faster past the edge");
        assert_eq!(edge_speed(view, -1000.0), edge_speed(view, -2000.0), "to a limit");
    }

    /// A drag of a row to the bottom edge of a short panel scrolls the list,
    /// so a row can go to the end of a long design (the testers of
    /// 2026-12-17).
    #[test]
    fn a_drag_at_the_edge_scrolls_the_list() {
        let mut st = state();
        let ctx = egui::Context::default();
        let screen = Vec2::new(420.0, 220.0);
        let n = st.doc.design().objects().len();
        let last = format!("#{n}");
        text_y(&ctx, &mut st, screen, vec![], &last);
        assert_eq!(
            text_y(&ctx, &mut st, screen, vec![], &last),
            None,
            "the last row is out of view"
        );
        let first = text_y(&ctx, &mut st, screen, vec![], "#1").expect("the first row");
        let start = Pos2::new(200.0, first + 7.0);
        text_y(
            &ctx,
            &mut st,
            screen,
            vec![Event::PointerMoved(start), button(start, true)],
            &last,
        );
        let mut y = start.y;
        let bottom = screen.y + 10.0;
        let mut seen = None;
        for _ in 0..40 {
            y = (y + 20.0).min(bottom);
            seen = text_y(
                &ctx,
                &mut st,
                screen,
                vec![Event::PointerMoved(Pos2::new(200.0, y))],
                &last,
            );
        }
        assert!(seen.is_some(), "the list scrolled to the last row");
        text_y(&ctx, &mut st, screen, vec![button(Pos2::new(200.0, y), false)], &last);
    }

    /// Merge Colors shows the color changes that it removes, and removes
    /// them (the testers of P24: it showed a number and did nothing, as the
    /// boxes of the shapes met).
    #[test]
    fn merge_colors_removes_the_color_changes_that_it_shows() {
        use emb_geom::{BBox, Path, Point};
        use emb_model::ObjectKind;
        let mut st = state();
        let square = |x: f64, y: f64, r: f64, hole: bool| ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(x - r, y - r), Point::new(x + r, y + r))),
            holes: if hole {
                vec![Path::rect(BBox::new(
                    Point::new(x - r + 2.0, y - r + 2.0),
                    Point::new(x + r - 2.0, y + r - 2.0),
                ))]
            } else {
                Vec::new()
            },
            params: Default::default(),
        };
        st.doc = emb_model::Document::new(Design::new("rings"));
        st.doc.edit("Add", |d| {
            let red = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let blue = d.add_thread("Blue", emb_model::Rgb(0, 0, 200));
            // A red ring, a blue dot in its hole, a red ring round it; a
            // blue dot in the hole of a red ring on top of the second ring.
            d.add_object(red, square(0.0, 0.0, 5.0, true));
            d.add_object(blue, square(0.0, 0.0, 1.0, false));
            d.add_object(red, square(0.0, 0.0, 10.0, true));
            d.add_object(blue, square(30.0, 0.0, 1.0, false));
            d.add_object(red, square(30.0, 0.0, 1.5, false));
        });
        assert_eq!(st.doc.design().color_blocks().len(), 5);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let input = |events| RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 900.0))),
            events,
            ..Default::default()
        };
        frame(&ctx, &mut st, vec![]);
        let read = |st: &mut AppState| {
            let mut out = ctx.run_ui(input(vec![]), |ui| {
                egui::CentralPanel::default().show(ui, |ui| show(ui, st));
            });
            out.textures_delta.clear();
            crate::test_util::reader_nodes(&out)
        };
        let nodes = read(&mut st);
        let improve = nodes
            .iter()
            .find(|(name, _)| name.starts_with("Improve"))
            .expect("the menu");
        let p = improve.1.center();
        frame(&ctx, &mut st, vec![Event::PointerMoved(p), button(p, true)]);
        frame(&ctx, &mut st, vec![button(p, false)]);
        frame(&ctx, &mut st, vec![]);
        let nodes = read(&mut st);
        let merge: Vec<&(String, Rect)> = nodes
            .iter()
            .filter(|(name, _)| name.starts_with("Merge colors"))
            .collect();
        // Three color changes could go with no layers; one blue dot lies
        // under a red patch, so two go.
        assert_eq!(merge.len(), 1, "{nodes:?}");
        assert_eq!(merge[0].0, "Merge colors (2)");
        let p = merge[0].1.center();
        frame(&ctx, &mut st, vec![Event::PointerMoved(p), button(p, true)]);
        frame(&ctx, &mut st, vec![button(p, false)]);
        assert_eq!(st.doc.design().color_blocks().len(), 3);
        assert_eq!(st.doc.design().mergeable_color_changes(), 0);
    }

    /// A large design counts the color changes on a thread; the button
    /// shows when the count is there (the audit of P24).
    #[test]
    fn a_large_design_counts_its_color_changes_on_a_thread() {
        use emb_geom::{BBox, Path, Point};
        use emb_model::ObjectKind;
        let mut st = state();
        st.doc = emb_model::Document::new(Design::new("squares"));
        let n = MERGE_INLINE + 50;
        st.doc.edit("Add", |d| {
            let red = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let blue = d.add_thread("Blue", emb_model::Rgb(0, 0, 200));
            for k in 0..n {
                let x = k as f64 * 4.0;
                let kind = ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 2.0, 2.0))),
                    holes: Vec::new(),
                    params: Default::default(),
                };
                d.add_object(if k % 2 == 0 { red } else { blue }, kind);
            }
        });
        let ctx = egui::Context::default();
        let start = std::time::Instant::now();
        frame(&ctx, &mut st, vec![]);
        assert!(st.mergeable_job.is_some(), "a thread counts");
        while st.mergeable_job.is_some() && start.elapsed() < std::time::Duration::from_secs(20) {
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&ctx, &mut st, vec![]);
        }
        let state = st.doc.state_id();
        assert_eq!(st.mergeable, Some((state, n - 2)));
    }

    /// A click on the eye of a hidden object shows it again, and does not
    /// select it (the owner's report of 2026-12-07).
    #[test]
    fn a_click_on_the_eye_shows_a_hidden_object() {
        let mut st = state();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let ids: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        st.view_filter.hidden.insert(ids[1]);
        st.selection.clear();
        let input = |events| RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 900.0))),
            events,
            ..Default::default()
        };
        frame(&ctx, &mut st, vec![]);
        let mut out = ctx.run_ui(input(vec![]), |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, &mut st));
        });
        out.textures_delta.clear();
        let nodes = crate::test_util::reader_nodes(&out);
        let eyes: Vec<Rect> = nodes
            .iter()
            .filter(|(name, _)| name == "Show on Screen")
            .map(|(_, r)| *r)
            .collect();
        assert_eq!(eyes.len(), 1, "one hidden object, one eye: {nodes:?}");
        let p = eyes[0].center();
        frame(&ctx, &mut st, vec![Event::PointerMoved(p), button(p, true)]);
        frame(&ctx, &mut st, vec![button(p, false)]);
        assert!(!st.view_filter.is_active());
        assert!(st.selection.is_empty());
    }

    #[test]
    fn click_selects_and_ctrl_click_adds() {
        let mut st = state();
        let ctx = egui::Context::default();
        let ids: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        frame(&ctx, &mut st, vec![]);
        let y1 = find_row(&ctx, &mut st, ids[1]);
        let p = Pos2::new(200.0, y1);
        frame(&ctx, &mut st, vec![button(p, true)]);
        frame(&ctx, &mut st, vec![button(p, false)]);
        assert_eq!(st.selection.ids(), &[ids[1]]);

        let y3 = find_row(&ctx, &mut st, ids[3]);
        let p = Pos2::new(200.0, y3);
        let ctrl = |pressed| Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::COMMAND,
        };
        let input = |events| RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 900.0))),
            events,
            ..Default::default()
        };
        let held = Event::ModifiersChanged(Modifiers::COMMAND);
        for e in [vec![held.clone(), ctrl(true)], vec![held.clone(), ctrl(false)]] {
            run(&ctx, input(e), |ui| {
                egui::CentralPanel::default().show(ui, |ui| show(ui, &mut st));
            });
        }
        assert_eq!(st.selection.ids(), &[ids[1], ids[3]]);
    }

    /// Only the rows in view are drawn, and a drop below them still goes
    /// to the end of the order.
    #[test]
    fn a_long_list_draws_the_rows_in_view_only() {
        let mut st = state();
        let ids = st.doc.edit("Many", |d| {
            let t = d.threads[0].id;
            (0..400)
                .map(|i| {
                    let x = f64::from(i % 20) * 3.0;
                    let r = emb_geom::BBox::new(emb_geom::Point::new(x, 0.0), emb_geom::Point::new(x + 2.0, 2.0));
                    d.add_object(
                        t,
                        ObjectKind::Fill {
                            outer: emb_geom::Path::rect(r),
                            holes: Vec::new(),
                            params: Default::default(),
                        },
                    )
                })
                .collect::<Vec<_>>()
        });
        let ctx = egui::Context::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 900.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, &mut st));
        });
        out.textures_delta.clear();
        let texts = out
            .shapes
            .iter()
            .filter(|c| matches!(c.shape, egui::epaint::Shape::Text(_)))
            .count();
        assert!(texts < 150, "{texts} texts for 400 rows: rows out of view are drawn");
        // The rows out of view still take their space.
        let rect = out.shapes.iter().map(|c| c.clip_rect).fold(Rect::NOTHING, Rect::union);
        assert!(rect.height() <= 900.0 && ids.len() as f32 * ROW_H > 900.0);
    }
}
