//! Objects dragged from one design to another one (P30 Milestone 6, ADR
//! 0319): to the other view, or to the tab of a design.
//!
//! A drag of the Select tool that leaves its canvas for the other view or
//! for a tab takes its move back: its design is as before the drag, and the
//! objects hang on the pointer ([`Carry`]). The release puts a copy in the
//! other design; with Shift, the objects move there. A touch screen has no
//! Shift: buttons ask after the release.
//!
//! This is the one place that changes a design that is not the active one,
//! and it does it by the id of the design.

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Modifiers, Order, Pos2, Rect, Shape, Stroke, vec2};
use emb_geom::{Point, Transform};
use emb_model::{Design, ObjectId};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::manipulate::{DragOp, ViewMap};

/// The objects that hang on the pointer over another design.
#[derive(Clone)]
pub struct Carry {
    /// The design that the objects are of.
    from: u64,
    /// The design under the pointer.
    to: u64,
    ids: Vec<ObjectId>,
    /// The place of the press, in the coordinates of `from`.
    start: Point,
    /// The pointer over the other view; `None` over a tab: the objects keep
    /// their place.
    over_view: bool,
    pos: Pos2,
    moves: bool,
    touch: bool,
    /// The outlines of the objects, in the coordinates of `from`.
    lines: Arc<Vec<Vec<Point>>>,
}

/// What the carried objects need in [`crate::beside::Beside`].
#[derive(Default)]
pub struct Carrying {
    pub now: Option<Carry>,
    /// A drop on a touch screen that waits for Copy or Move.
    pub ask: Option<Carry>,
    /// The places of the tabs of the designs in this frame.
    pub tabs: Vec<Rect>,
    /// The new objects in the design that comes to the front.
    landed: Option<(u64, Vec<ObjectId>)>,
    /// The moves from one design to another one.
    moved: Vec<Moved>,
}

/// A move: an undo step in each of two designs.
struct Moved {
    from: u64,
    ids: Vec<ObjectId>,
    to: u64,
    new: Vec<ObjectId>,
}

/// The way of the objects of `a` to the design `b`: the size in mm and the
/// direction on the screen stay. `ends`: the place in `a` that goes to the
/// place in `b`; `None`: the place on the screen stays too.
fn way(a: &Design, b: &Design, ends: Option<(Point, Point)>) -> Transform {
    let to_screen = a.rotation_transform();
    let back = b.rotation_transform().inverse().unwrap_or(Transform::IDENTITY);
    let t = to_screen.then(back);
    match ends {
        Some((p, q)) => {
            let d = q - t.apply(p);
            t.then(Transform::translate(d.x, d.y))
        }
        None => t,
    }
}

impl AppState {
    /// One frame of a drag with the pointer at `pos`: `true` if the objects
    /// hang on the pointer over another design now, and the drag does not
    /// move them in their own one.
    pub(crate) fn carry_over(&mut self, ctx: &egui::Context, pos: Pos2, mods: Modifiers) -> bool {
        let before = self.beside.carrying.now.take();
        let Some(DragOp::Move { originals, start, key }) = &self.drag else {
            return false;
        };
        if self.lesson.is_some() || self.kiosk.is_some() {
            return false;
        }
        // (A window can lie over the view.)
        if ctx.layer_id_at(pos).is_some_and(|l| l.order != Order::Background) {
            return false;
        }
        let view = self.beside.pair.as_ref().and_then(|p| {
            let rect = p.rects[usize::from(!p.second)]?;
            rect.contains(pos).then_some(p.other)
        });
        let tab = || {
            let i = self.beside.carrying.tabs.iter().position(|r| r.contains(pos))?;
            self.tabs.get(i)?.as_ref().map(|s| s.doc_id)
        };
        let Some(to) = view.or_else(tab) else { return false };
        let ids: Vec<ObjectId> = originals.iter().map(|o| o.id).collect();
        let (start, key) = (*start, key.clone());
        // The move or the copy in its own design goes back.
        if self.drag_step.take().is_some() {
            self.doc.cancel_merge(&key);
        }
        self.dragged_copy = None;
        let d = self.doc.design();
        let lines = match before {
            Some(b) if b.ids == ids => b.lines,
            _ => Arc::new(crate::ghost::outlines(d, &d.with_inserted(&ids))),
        };
        let moves = mods.shift && !mods.command && !mods.alt;
        ctx.set_cursor_icon(if moves { CursorIcon::Move } else { CursorIcon::Copy });
        self.beside.carrying.now = Some(Carry {
            from: self.doc_id,
            to,
            ids,
            start,
            over_view: view.is_some(),
            pos,
            moves,
            touch: ctx.input(|i| i.any_touches()),
            lines,
        });
        true
    }

    /// The end of a drag: `true` if the objects went to another design (or
    /// the buttons of a touch screen ask how).
    pub(crate) fn drop_carried(&mut self) -> bool {
        let Some(c) = self.beside.carrying.now.take() else {
            return false;
        };
        self.drag = None;
        self.drag_step = None;
        if c.touch {
            self.beside.carrying.ask = Some(c);
        } else {
            self.put_carried(&c);
        }
        true
    }

    /// Puts the objects of `c` in their other design: one undo step there,
    /// and for a move one in their own design.
    fn put_carried(&mut self, c: &Carry) {
        if self.doc_id != c.from {
            return;
        }
        let ends = if c.over_view {
            let place = self.with_other(|st| {
                let rect = st.canvas_rect?;
                Some(ViewMap::new(rect, st.view, st.doc.design()).to_design(c.pos))
            });
            let Some(q) = place.flatten() else { return };
            Some((c.start, q))
        } else {
            None
        };
        let from = self.doc.design().clone();
        let ids = from.with_inserted(&c.ids);
        // An object that sews inside a selected one can be locked: it stays,
        // so all of them stay, and the other design gets copies.
        let locked = c.moves && ids.iter().any(|id| from.object(*id).is_some_and(|o| o.locked));
        let moves = c.moves && !locked;
        let Some(i) = self.tab_of_doc(c.to) else { return };
        let name = self.doc_name(c.to);
        let Some(slot) = self.tabs[i].as_mut() else { return };
        let t = way(&from, slot.doc.design(), ends);
        let label = if moves {
            tr("Move from Another Design")
        } else {
            tr("Copy from Another Design")
        };
        slot.doc.end_merge();
        let threads = slot.doc.design().threads.len();
        let new = slot.doc.edit(label, |d| d.copies_from(&from, &c.ids, &t));
        // Too large for that design, or out of range: its notice says why
        // when it is in front (`show_refused_change`).
        if slot.doc.is_refused() {
            self.ask_design(c.to);
            return;
        }
        if new.is_empty() {
            return;
        }
        let colors = slot.doc.design().threads.len() - threads;
        slot.selection.set_all(new.clone());
        self.message = if moves {
            fill("Moved {} object(s) to {}", &[&new.len(), &name])
        } else {
            fill("Copied {} object(s) to {}", &[&new.len(), &name])
        };
        if colors > 0 {
            self.message += " ";
            self.message += &fill("New thread colors there: {}.", &[&colors]);
        }
        if locked {
            self.message += " ";
            self.message += tr("One of them is locked, so they did not move: these are copies.");
        }
        if moves {
            self.doc.end_merge();
            self.doc.edit(tr("Move to Another Design"), |d| {
                for id in &ids {
                    d.remove_object(*id);
                }
            });
            self.selection.clear();
            self.beside.carrying.moved.push(Moved {
                from: c.from,
                ids,
                to: c.to,
                new: new.clone(),
            });
        }
        self.beside.carrying.landed = Some((c.to, new));
        self.ask_design(c.to);
    }

    /// The design that got objects is in front: says if they are out of its
    /// hoop.
    pub(crate) fn landed(&mut self) {
        let Some((to, new)) = self.beside.carrying.landed.take() else {
            return;
        };
        if to == self.doc_id && new.iter().any(|id| self.outside_margin(*id)) {
            self.message += " ";
            self.message += tr("They are outside the hoop of this design.");
        }
    }

    /// After an undo or a redo with the name `label`: a move between two
    /// designs that is there in only one of them has lost its objects, and
    /// the user must know where they are.
    pub(crate) fn tell_half_move(&mut self, label: &str) {
        let has = |id: u64, objects: &[ObjectId]| {
            let docs = self.open_docs();
            let doc = docs.iter().find(|(k, ..)| *k == id);
            doc.is_some_and(|(_, d, _)| objects.iter().any(|o| d.design().object(*o).is_some()))
        };
        let undone = label == tr("Move from Another Design");
        let redone = label == tr("Move to Another Design");
        let lost = self.beside.carrying.moved.iter().rev().find(|m| {
            let here = (undone && m.to == self.doc_id) || (redone && m.from == self.doc_id);
            here && !has(m.from, &m.ids) && !has(m.to, &m.new)
        });
        let Some(m) = lost else { return };
        let other = if m.to == self.doc_id { m.from } else { m.to };
        let name = self.doc_name(other);
        self.message = if name.is_empty() {
            if undone {
                tr("The moved objects are in no open design now: their other design is closed. Redo brings them back.")
            } else {
                tr("The moved objects are in no open design now: their other design is closed. Undo brings them back.")
            }
            .into()
        } else if undone {
            fill(
                "The moved objects are in none of the two designs now. Undo in {} too, and they are there again.",
                &[&name],
            )
        } else {
            fill(
                "The moved objects are in none of the two designs now. Redo in {} too, and they are there again.",
                &[&name],
            )
        };
    }
}

/// Draws the objects on the pointer over the other design, the mark that says
/// what the release does, and the buttons after a drop on a touch screen.
/// After the dock, so it lies over both views.
pub fn show(ctx: &egui::Context, st: &mut AppState) {
    if let Some(c) = st.beside.carrying.now.clone() {
        // The button went up over another window, or the drag ended.
        if st.drag.is_none() || st.doc_id != c.from {
            st.beside.carrying.now = None;
            return;
        }
        draw(ctx, st, &c);
        let name = st.doc_name(c.to);
        let text = if c.touch {
            name
        } else if c.moves {
            fill("Move to {}", &[&name])
        } else {
            fill("Copy to {} (Shift: move)", &[&name])
        };
        mark(ctx, c.pos, &text, c.moves);
    }
    let Some(c) = st.beside.carrying.ask.clone() else {
        return;
    };
    let rect = st.beside.pair.as_ref().and_then(|p| p.rects[usize::from(!p.second)]);
    let Some(rect) = rect.filter(|_| c.over_view).or(st.canvas_rect) else {
        st.beside.carrying.ask = None;
        return;
    };
    if st.doc_id != c.from || st.drag.is_some() || st.tab_of_doc(c.to).is_none() {
        st.beside.carrying.ask = None;
        return;
    }
    draw(ctx, st, &c);
    let labels = [tr("Copy Here"), tr("Move Here"), tr("Cancel")];
    egui::Area::new(egui::Id::new("carry_ask"))
        .order(Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(rect.center_bottom() - vec2(0.0, 16.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.spacing_mut().button_padding = vec2(14.0, 10.0);
                ui.horizontal(|ui| {
                    for (k, label) in labels.iter().enumerate() {
                        if ui.button(*label).clicked() {
                            st.beside.carrying.ask = None;
                            if k < 2 {
                                st.put_carried(&Carry {
                                    moves: k == 1,
                                    ..c.clone()
                                });
                            }
                        }
                    }
                });
            });
        });
}

/// The outlines of the objects of `c` in the other view.
fn draw(ctx: &egui::Context, st: &mut AppState, c: &Carry) {
    if !c.over_view {
        return;
    }
    let a = st.doc.design().clone();
    let Some(Some((map, t))) = st.with_other(|st| {
        let map = ViewMap::new(st.canvas_rect?, st.view, st.doc.design());
        let t = way(&a, st.doc.design(), Some((c.start, map.to_design(c.pos))));
        Some((map, t))
    }) else {
        return;
    };
    let accent = ctx.global_style().visuals.selection.stroke.color;
    let painter = ctx
        .layer_painter(egui::LayerId::new(Order::Middle, egui::Id::new("carry lines")))
        .with_clip_rect(map.rect);
    for l in c.lines.iter() {
        let pts: Vec<Pos2> = l.iter().map(|p| map.to_screen(t.apply(*p))).collect();
        painter.add(Shape::line(pts, Stroke::new(1.5, accent)));
    }
}

/// The mark at the pointer.
fn mark(ctx: &egui::Context, pos: Pos2, text: &str, moves: bool) {
    let painter = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, egui::Id::new("carry mark")));
    let glyph = if moves {
        egui_phosphor::regular::ARROW_BEND_UP_RIGHT
    } else {
        egui_phosphor::regular::COPY
    };
    let galley = painter.layout_no_wrap(format!("{glyph} {text}"), FontId::proportional(14.0), Color32::WHITE);
    let screen = ctx.content_rect();
    let mut rect = Rect::from_min_size(pos + vec2(16.0, 18.0), galley.size() + vec2(12.0, 8.0));
    // On the screen, also at its edge.
    let over = (rect.max - screen.max).max(egui::Vec2::ZERO);
    rect = rect.translate(-over);
    painter.rect_filled(rect, 4.0, Color32::from_black_alpha(215));
    painter.galley(rect.min + vec2(6.0, 4.0), galley, Color32::WHITE);
}

/// Objects over the other view, for the pictures of the windows: with the
/// mark, or with the buttons of a touch screen.
#[cfg(test)]
pub(crate) fn hang_for_pictures(st: &mut AppState, ask: bool) {
    let to = st.other_doc().expect("two views");
    let d = st.doc.design();
    let o = &d.objects()[0];
    let c = Carry {
        from: st.doc_id,
        to,
        ids: vec![o.id],
        start: o.control_bbox().expect("a place").center(),
        over_view: true,
        pos: Pos2::new(900.0, 420.0),
        moves: false,
        touch: ask,
        lines: Arc::new(crate::ghost::outlines(d, &[o.id])),
    };
    if ask {
        st.beside.carrying.ask = Some(c);
    } else {
        st.drag = Some(DragOp::Move {
            originals: vec![(**o).clone()],
            start: c.start,
            key: emb_model::MergeKey(String::new()),
        });
        st.beside.carrying.now = Some(c);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Key, PointerButton, TouchPhase};
    use emb_model::{Rgb, StitchPlace};

    use super::*;
    use crate::beside::tests::{Two, objects};
    use crate::test_util::touch;

    /// Presses at `from`, goes to `to` with `mods`, and does not release.
    fn carry(t: &mut Two, from: Pos2, to: Pos2, mods: Modifiers) {
        t.frame(vec![Event::PointerMoved(from)]);
        t.button(from, true);
        t.frame(vec![Event::PointerMoved(from + vec2(10.0, 0.0))]);
        t.mods(mods);
        for k in 1..=5 {
            t.frame(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 5.0))]);
        }
    }

    fn drop(t: &mut Two, to: Pos2) {
        t.button(to, false);
        t.mods(Modifiers::NONE);
        for _ in 0..3 {
            t.frame(vec![]);
        }
    }

    #[test]
    fn a_drag_to_the_other_view_copies() {
        let mut t = Two::new();
        // The other design has other colors with the same numbers.
        t.second(|d| {
            for th in &mut d.threads {
                th.color = Rgb(1, 2, 3);
                th.name = format!("Other {}", th.name);
            }
        });
        let ([a, b], steps) = (t.designs(), t.steps());
        let p = t.at(false, 0);
        let q = t.rect(true).center() + vec2(30.0, 20.0);
        carry(&mut t, p, q, Modifiers::NONE);
        assert!(t.st().beside.carrying.now.as_ref().is_some_and(|c| !c.moves));
        assert_eq!(t.designs(), [a.clone(), b.clone()], "nothing changes before the drop");
        assert_eq!(t.steps(), steps, "no undo step");
        let center = t.st().doc.design().objects()[0].control_bbox().unwrap().center();
        let to = t.view_point(true, q);
        let (thread, size) = {
            let d = t.st().doc.design();
            let o = &d.objects()[0];
            (d.thread(o.thread).unwrap().clone(), o.control_bbox().unwrap())
        };
        drop(&mut t, q);
        let [a2, b2] = t.designs();
        assert_eq!(a2, a, "a copy leaves its design");
        assert_eq!(objects(&b2), objects(&b) + 1);
        assert_eq!(t.steps(), [steps[0], steps[1] + 1]);
        // The other design is in front with the copy selected.
        let st = t.st();
        assert_eq!(st.active_tab, 1);
        let id = st.selection.single().unwrap();
        let d = st.doc.design();
        let o = d.object(id).unwrap();
        assert_eq!(d.thread(o.thread).unwrap().color, thread.color);
        assert_eq!(d.thread(o.thread).unwrap().name, thread.name);
        let b = o.control_bbox().unwrap();
        assert!((b.width() - size.width()).abs() < 1e-9 && (b.height() - size.height()).abs() < 1e-9);
        assert!(b.center().distance(to) < 1.0, "{:?} {to:?} {center:?}", b.center());
        assert!(st.message.starts_with("Copied 1 object(s) to"), "{}", st.message);
        assert!(st.message.contains("New thread colors there: 1"), "{}", st.message);
        st.undo();
        assert_eq!(t.steps(), steps);
    }

    #[test]
    fn shift_moves_and_each_design_has_one_step() {
        let mut t = Two::new();
        let ([a, b], steps) = (t.designs(), t.steps());
        let p = t.at(false, 0);
        let q = t.rect(true).center();
        carry(&mut t, p, q, Modifiers::SHIFT);
        drop(&mut t, q);
        let [a2, b2] = t.designs();
        assert_eq!((objects(&a2), objects(&b2)), (objects(&a) - 1, objects(&b) + 1));
        assert_eq!(t.steps(), [steps[0] + 1, steps[1] + 1]);
        // Undo in the one that got them: they are nowhere, and it says so.
        t.st().undo();
        assert_eq!(t.designs()[1]["objects"], b["objects"]);
        assert!(t.st().message.contains("Undo in"), "{}", t.st().message);
        t.st().switch_tab(0);
        t.st().undo();
        assert_eq!(t.designs()[0]["objects"], a["objects"], "there again");
        assert!(!t.st().message.contains("none of the two"), "{}", t.st().message);
        // Redo here only: the same words, the other way round.
        t.st().redo();
        assert!(t.st().message.contains("Redo in"), "{}", t.st().message);
        t.st().switch_tab(1);
        t.st().redo();
        assert!(!t.st().message.contains("none of the two"), "{}", t.st().message);
        assert_eq!(
            t.designs().map(|d| d["objects"].clone()),
            [a2, b2].map(|d| d["objects"].clone())
        );
        // The other design is closed: the message names what helps.
        t.st().switch_tab(0);
        t.st().close_tab();
        t.st().undo();
        assert!(t.st().message.contains("closed"), "{}", t.st().message);
    }

    #[test]
    fn a_drag_to_a_tab_keeps_the_place() {
        let mut t = Two::new();
        t.st().close_pair();
        t.frame(vec![]);
        t.frame(vec![]);
        let place = t.st().doc.design().objects()[0].control_bbox().unwrap();
        let rect = t.st().canvas_rect.unwrap();
        let p = {
            let st = t.st();
            ViewMap::new(rect, st.view, st.doc.design()).to_screen(place.center())
        };
        let tab = t.st().beside.carrying.tabs[1].center();
        let [a, b] = t.designs();
        carry(&mut t, p, tab, Modifiers::NONE);
        assert!(t.st().beside.carrying.now.is_some());
        drop(&mut t, tab);
        let [a2, b2] = t.designs();
        assert_eq!((a2, objects(&b2)), (a, objects(&b) + 1));
        assert_eq!(t.st().active_tab, 1);
        let id = t.st().selection.single().unwrap();
        assert_eq!(t.st().doc.design().object(id).unwrap().control_bbox().unwrap(), place);
    }

    #[test]
    fn the_objects_keep_their_direction_on_the_screen() {
        let mut t = Two::new();
        t.second(|d| {
            d.rotation = emb_model::Rotation::Deg90;
            d.hoop.center = Point::new(12.0, -7.0);
        });
        let p = t.at(false, 0);
        let q = t.rect(true).center();
        let on_screen = |d: &Design, id: ObjectId| {
            let t = d.rotation_transform();
            let pts: Vec<Point> = (d.object(id).unwrap().kind.paths().flat_map(|p| p.points()))
                .map(|p| t.apply(p))
                .collect();
            pts.iter().map(|p| *p - pts[0]).collect::<Vec<_>>()
        };
        let id = t.st().doc.design().objects()[0].id;
        let before = on_screen(t.st().doc.design(), id);
        carry(&mut t, p, q, Modifiers::NONE);
        let to = t.view_point(true, q);
        drop(&mut t, q);
        let id = t.st().selection.single().unwrap();
        let after = on_screen(t.st().doc.design(), id);
        for (a, b) in before.iter().zip(&after) {
            assert!(a.distance(*b) < 1e-6, "{a:?} {b:?}");
        }
        let c = t.st().doc.design().object(id).unwrap().control_bbox().unwrap().center();
        assert!(c.distance(to) < 1.0, "{c:?} {to:?}");
    }

    #[test]
    fn esc_and_the_way_back_change_nothing() {
        let mut t = Two::new();
        let (before, steps) = (t.designs(), t.steps());
        let p = t.at(false, 0);
        let q = t.rect(true).center();
        carry(&mut t, p, q, Modifiers::NONE);
        t.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        drop(&mut t, q);
        assert_eq!((t.designs(), t.steps(), t.st().active_tab), (before.clone(), steps, 0));
        // Back to its own view: a move as always, one step.
        carry(&mut t, p, q, Modifiers::NONE);
        t.frame(vec![Event::PointerMoved(p + vec2(20.0, 0.0))]);
        assert!(t.st().beside.carrying.now.is_none());
        drop(&mut t, p + vec2(20.0, 0.0));
        assert_eq!(
            (t.designs()[1].clone(), t.steps()),
            (before[1].clone(), [steps[0] + 1, steps[1]])
        );
        t.st().undo();
        assert_eq!(t.designs()[0]["objects"], before[0]["objects"]);
    }

    #[test]
    fn a_locked_object_inside_stays_and_the_message_says_so() {
        let mut t = Two::new();
        let d = t.st().doc.design();
        let (host, guest) = (d.objects()[0].id, d.objects()[1].id);
        let at = d.object(host).unwrap().control_bbox().unwrap().center();
        t.st().doc.edit("t", |d| {
            assert_eq!(d.insert_into(host, StitchPlace::at(at), &[guest]), 1);
            d.object_mut(guest).unwrap().locked = true;
        });
        t.frame(vec![]);
        let [a, b] = t.designs();
        t.st().selection.set(host);
        let i = t.st().doc.design().index_of(host).unwrap();
        let p = t.at(false, i);
        let q = t.rect(true).center();
        carry(&mut t, p, q, Modifiers::SHIFT);
        let ids = t.st().beside.carrying.now.as_ref().unwrap().ids.clone();
        assert_eq!(ids, [host]);
        drop(&mut t, q);
        let [a2, b2] = t.designs();
        assert_eq!((a2, objects(&b2)), (a, objects(&b) + 2), "the object inside comes too");
        assert!(t.st().message.contains("locked"), "{}", t.st().message);
    }

    #[test]
    fn out_of_the_hoop_is_told() {
        let mut t = Two::new();
        let p = t.at(false, 0);
        let q = t.rect(true).left_top() + vec2(45.0, 45.0);
        carry(&mut t, p, q, Modifiers::NONE);
        drop(&mut t, q);
        assert!(t.st().message.contains("outside the hoop"), "{}", t.st().message);
    }

    /// A finger has no Shift: the drop asks.
    #[test]
    fn a_touch_screen_asks_for_copy_or_move() {
        for moves in [false, true] {
            let mut t = Two::new();
            let [a, b] = t.designs();
            let p = t.at(false, 0);
            let q = t.rect(true).center();
            let press = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            t.frame(vec![
                Event::PointerMoved(p),
                touch(0, TouchPhase::Start, p),
                press(p, true),
            ]);
            for k in 1..=6 {
                let at = p + (q - p) * (k as f32 / 6.0);
                t.frame(vec![Event::PointerMoved(at), touch(0, TouchPhase::Move, at)]);
            }
            t.frame(vec![touch(0, TouchPhase::End, q), press(q, false), Event::PointerGone]);
            t.frame(vec![]);
            t.frame(vec![]);
            assert_eq!(t.designs(), [a.clone(), b.clone()], "nothing before the answer");
            let button = t.widget(if moves { "Move Here" } else { "Copy Here" }).center();
            t.click(button);
            t.frame(vec![]);
            let [a2, b2] = t.designs();
            assert_eq!(objects(&b2), objects(&b) + 1);
            assert_eq!(objects(&a2), objects(&a) - usize::from(moves));
            assert_eq!(t.st().active_tab, 1);
        }
    }

    /// A drop that the other design refuses (too far out) changes nothing,
    /// also not for a move, and its notice shows there.
    #[test]
    fn a_refused_drop_leaves_both_designs() {
        let mut t = Two::new();
        t.st().with_other(|st| st.view.center = Point::new(1e9, 0.0));
        t.st().with_other(|st| st.fit_requested = false);
        let (before, steps) = (t.designs(), t.steps());
        let p = t.at(false, 0);
        let q = t.rect(true).center();
        carry(&mut t, p, q, Modifiers::SHIFT);
        assert!(t.view_point(true, q).x > 1e8);
        drop(&mut t, q);
        assert_eq!((t.designs(), t.steps()), (before, steps));
        assert_eq!(t.st().active_tab, 1);
        assert!(!t.st().message.starts_with("Moved"), "{}", t.st().message);
        assert!(t.st().beside.carrying.moved.is_empty());
        assert!(t.st().asks() || !t.st().message.is_empty(), "it says why");
    }
}
