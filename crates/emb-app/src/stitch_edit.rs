//! Edit the stitches of stitch objects (P26 Milestone 3, ADR 0283): in the
//! Stitch List, and the Stitch Count window. (On the canvas: Reshape, see
//! `reshape`.)
//!
//! - The Stitch List shows the plan. A stitch of a stitch object is a needle
//!   point of its path ([`places`]): the list selects such stitches, deletes
//!   them, and moves one of them. The stitches of the other objects come
//!   from their shape and settings, so the list only shows them.
//! - Stitch Count gives stitch objects a new number of stitches
//!   (`emb_art::stitch_count`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eframe::egui;
use emb_art::stitch_count::{Restitch, factor_for};
use emb_geom::Point;
use emb_geom::nodes::{NodeId, NodePath};
use emb_model::{Design, MergeKey, ObjectId, ObjectKind, StitchKind};
use emb_stitch::StitchPlan;

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::workspace::{Length, drag};

/// A needle point of a stitch object.
pub type Place = (ObjectId, NodeId);

/// How far the search of a needle point looks over needle points that the
/// plan does not have.
const LOOK_AHEAD: usize = 64;

/// The needle point of each stitch record of the plan that is one of a
/// stitch object.
pub fn places(plan: &StitchPlan, d: &Design) -> HashMap<usize, Place> {
    let t = d.output_transform();
    let mut out = HashMap::new();
    // The needle points of each stitch object, and the next one to find.
    let mut lists: HashMap<ObjectId, (Vec<(NodeId, Point)>, usize)> = HashMap::new();
    for span in &plan.spans {
        let Some(ObjectKind::Stitches { path, .. }) = d.object(span.object).filter(|o| !o.locked).map(|o| &o.kind)
        else {
            continue;
        };
        let (points, next) = lists.entry(span.object).or_insert_with(|| {
            let np = NodePath::from_path(path);
            (np.nodes().map(|(n, p)| (n, t.apply(p))).collect(), 0)
        });
        if *next >= points.len() {
            *next = 0;
        }
        for i in span.records.clone() {
            let Some(r) = plan.stitches.records.get(i).filter(|r| r.kind == StitchKind::Stitch) else {
                continue;
            };
            let same = |p: &(NodeId, Point)| p.1.distance(r.pos) < 1e-6;
            let from = (*next).min(points.len());
            let to = (from + LOOK_AHEAD).min(points.len());
            if let Some(k) = points[from..to].iter().position(same) {
                out.insert(i, (span.object, points[from + k].0));
                *next = from + k + 1;
            } else if from > 0 && same(&points[from - 1]) {
                // A part of one needle point sews two stitches at it.
                out.insert(i, (span.object, points[from - 1].0));
            }
        }
    }
    out
}

/// The part of the Stitch List that edits.
#[derive(Debug, Clone)]
pub struct StitchEdit {
    /// Show only the stitches of a length from `from_mm` to `to_mm`.
    pub filter: bool,
    pub from_mm: f64,
    pub to_mm: f64,
    /// The selected needle points, and the state of the design they are of.
    pub picked: HashSet<Place>,
    pub state: u64,
    /// The record of the last click, for a range with Shift.
    pub anchor: Option<usize>,
    /// [`places`] of the plan of a state of the design.
    places: Option<(u64, Arc<HashMap<usize, Place>>)>,
}

impl Default for StitchEdit {
    fn default() -> Self {
        StitchEdit {
            filter: false,
            from_mm: 0.0,
            to_mm: 0.5,
            picked: HashSet::new(),
            state: 0,
            anchor: None,
            places: None,
        }
    }
}

impl StitchEdit {
    /// `true` if the list shows a stitch of this length.
    pub fn shows(&self, length_mm: f64) -> bool {
        // (The list shows two decimals: 0.500001 mm is in a range to 0.5.)
        !self.filter || (length_mm >= self.from_mm - 0.005 && length_mm < self.to_mm + 0.005)
    }
}

impl AppState {
    /// [`places`] of the plan on the screen, made once for each plan.
    pub fn stitch_places(&mut self) -> Arc<HashMap<usize, Place>> {
        let view = self.shown_plan();
        let (state, plan) = (view.state, view.plan.clone());
        if let Some((s, m)) = &self.stitch_edit.places
            && *s == state
        {
            return m.clone();
        }
        // The plan of an older state: the places are of the design now.
        let m = Arc::new(if state == self.doc.state_id() {
            places(&plan, self.doc.design())
        } else {
            HashMap::new()
        });
        if state == self.doc.state_id() {
            self.stitch_edit.places = Some((state, m.clone()));
        }
        m
    }

    /// The needle points that the Stitch List has selected. A change of the
    /// design by another command (Undo too) ends the selection.
    pub fn picked_stitches(&mut self) -> &HashSet<Place> {
        let state = self.doc.state_id();
        if self.stitch_edit.state != state {
            self.stitch_edit.picked.clear();
            self.stitch_edit.anchor = None;
            self.stitch_edit.state = state;
        }
        &self.stitch_edit.picked
    }

    /// Deletes the stitches that the Stitch List has selected, in all their
    /// objects: one undo step. An object with no stitch left goes.
    pub fn delete_picked_stitches(&mut self) {
        let mut gone: HashMap<ObjectId, HashSet<NodeId>> = HashMap::new();
        for (id, n) in self.picked_stitches() {
            gone.entry(*id).or_default().insert(*n);
        }
        if gone.is_empty() {
            return;
        }
        let n = self.doc.edit(tr("Delete Stitches"), |d| {
            let mut n = 0;
            for (id, nodes) in &gone {
                let Some(o) = d.object_mut(*id) else { continue };
                n += emb_model::stitch_points::delete_points(&mut o.kind, nodes);
                if emb_model::stitch_points::point_count(o) == 0 {
                    d.remove_object(*id);
                }
            }
            n
        });
        let all: Vec<ObjectId> = self.selected();
        if all.iter().any(|id| self.doc.design().object(*id).is_none()) {
            self.selection.clear();
        }
        if n > 1 {
            self.message = fill("{} stitches deleted.", &[&n]);
        }
        self.picked_stitches();
    }

    /// Moves the needle point `place` to `to` (design coordinates).
    fn move_stitch(&mut self, place: Place, to: Point) {
        let (id, n) = place;
        let key = MergeKey::new(format!("stitch-{}-{}-{}", id.0, n.sub, n.idx));
        self.doc.edit_merged(tr("Move Stitch"), key, |d| {
            if let Some(ObjectKind::Stitches { path, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                let mut np = NodePath::from_path(path);
                np.move_node(n, to);
                *path = np.to_path();
            }
        });
        // The selection stays: this command knows its needle point.
        self.stitch_edit.state = self.doc.state_id();
    }

    /// The Reshape tool with the stitches that the Stitch List has
    /// selected, if they are of one object.
    fn reshape_picked(&mut self) {
        let Some(id) = self.picked_stitches().iter().next().map(|p| p.0) else {
            return;
        };
        let nodes = self.stitch_edit.picked.iter().map(|p| (0, p.1)).collect();
        self.selection.set(id);
        crate::reshape::edit_nodes(self);
        self.select_nodes(nodes);
    }

    /// A click on the row of the record `i`; `shown` are the rows of the
    /// list.
    pub fn pick_stitch(&mut self, i: usize, shown: &[usize], places: &HashMap<usize, Place>, mods: egui::Modifiers) {
        self.picked_stitches();
        let e = &mut self.stitch_edit;
        if mods.shift
            && let Some(a) = e.anchor
        {
            let (lo, hi) = (a.min(i), a.max(i));
            if !mods.command {
                e.picked.clear();
            }
            let range = shown.iter().filter(|r| (lo..=hi).contains(*r));
            e.picked.extend(range.filter_map(|r| places.get(r)));
            return;
        }
        e.anchor = Some(i);
        let place = places.get(&i);
        if !mods.command {
            e.picked.clear();
            e.picked.extend(place);
        } else if let Some(p) = place
            && !e.picked.remove(p)
        {
            e.picked.insert(*p);
        }
    }
}

/// The length filter of the Stitch List.
pub fn filter_row(ui: &mut egui::Ui, st: &mut AppState) {
    let e = &mut st.stitch_edit;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut e.filter, tr("Length")).on_hover_text(tr(
            "Show only the stitches in a range of lengths, for example the very short ones.",
        ));
        ui.add_enabled_ui(e.filter, |ui| {
            ui.add(
                drag(&mut e.from_mm)
                    .range(0.0..=100.0)
                    .speed(0.05)
                    .max_decimals(2)
                    .length(),
            );
            ui.label("–");
            ui.add(
                drag(&mut e.to_mm)
                    .range(0.0..=100.0)
                    .speed(0.05)
                    .max_decimals(2)
                    .length(),
            );
        });
        if e.to_mm < e.from_mm {
            e.to_mm = e.from_mm;
        }
    });
}

/// The buttons and the fields for the selected stitches of the Stitch List.
/// `shown` are the records in the list.
pub fn edit_row(ui: &mut egui::Ui, st: &mut AppState, shown: &[usize], places: &HashMap<usize, Place>) {
    if places.is_empty() {
        if st.stitch_edit.filter {
            ui.weak(tr(
                "Only the stitches of stitch objects (a machine file) change here. The others follow their shape.",
            ));
        }
        return;
    }
    let n = st.picked_stitches().len();
    let ids: HashSet<ObjectId> = st.stitch_edit.picked.iter().map(|p| p.0).collect();
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(tr("Select All"))
            .on_hover_text(tr(
                "Select all the stitches in the list that can change. Ctrl or Shift and a click on a row: more stitches.",
            ))
            .clicked()
        {
            st.stitch_edit.picked = shown.iter().filter_map(|i| places.get(i).copied()).collect();
        }
        if ui
            .add_enabled(n > 0, egui::Button::new(tr("Delete")))
            .on_hover_text(tr(
                "Delete the selected stitches in one step. The thread goes straight from the stitch before to the stitch after.",
            ))
            .clicked()
        {
            st.delete_picked_stitches();
        }
        if ui
            .add_enabled(ids.len() == 1, egui::Button::new(tr("On Canvas")))
            .on_hover_text(tr("Move the selected stitches on the canvas with the Reshape tool."))
            .on_disabled_hover_text(tr("Select stitches of one object first."))
            .clicked()
        {
            st.reshape_picked();
        }
        ui.weak(fill("{} selected", &[&n]));
    });
    // One stitch: its place and its length.
    let one = (n == 1).then(|| st.stitch_edit.picked.iter().next().copied()).flatten();
    let Some(place) = one else { return };
    let plan = st.shown_plan().plan.clone();
    let recs = &plan.stitches.records;
    let anchor = st.stitch_edit.anchor.filter(|i| places.get(i) == Some(&place));
    let Some(i) = anchor.or_else(|| places.iter().filter(|(_, p)| **p == place).map(|(i, _)| *i).min()) else {
        return;
    };
    let (Some(at), Some(before)) = (recs.get(i).map(|r| r.pos), i.checked_sub(1).map(|j| recs[j].pos)) else {
        return;
    };
    let mut to = at;
    ui.horizontal_wrapped(|ui| {
        ui.label("X");
        ui.add(
            drag(&mut to.x)
                .speed(0.05)
                .range(-5000.0..=5000.0)
                .max_decimals(2)
                .length(),
        );
        ui.label("Y");
        ui.add(
            drag(&mut to.y)
                .speed(0.05)
                .range(-5000.0..=5000.0)
                .max_decimals(2)
                .length(),
        );
        let mut len = at.distance(before);
        if len > 1e-6 {
            ui.label(tr("Length"));
            let field = drag(&mut len).speed(0.05).range(0.05..=100.0).max_decimals(2).length();
            if ui
                .add(field)
                .on_hover_text(tr("The length of the stitch: the needle point moves along it."))
                .changed()
            {
                to = before + (at - before) * (len / at.distance(before));
            }
        }
    });
    if to != at
        && let Some(inv) = st.doc.design().output_transform().inverse()
    {
        st.move_stitch(place, inv.apply(to));
    }
}

/// The Stitch Count window.
#[derive(Debug, Clone, Default)]
pub struct StitchCountWindow {
    pub open: bool,
    /// The number of stitches that the user wants.
    target: usize,
    /// The objects of the window and their stitches, for a state of the
    /// design.
    made: Option<(u64, Vec<ObjectId>, Arc<Vec<Restitch>>)>,
    /// The change of the density for a target.
    factor: Option<(usize, f64)>,
}

impl AppState {
    /// The selected stitch objects; all the stitch objects if nothing is
    /// selected.
    pub fn stitch_objects(&self) -> Vec<ObjectId> {
        let ids = self.selected();
        self.doc
            .design()
            .objects()
            .iter()
            .filter(|o| ids.is_empty() || ids.contains(&o.id))
            .filter(|o| matches!(o.kind, ObjectKind::Stitches { .. }) && !o.locked)
            .map(|o| o.id)
            .collect()
    }

    /// Gives the stitch objects `ids` near `target` stitches together: one
    /// undo step. Returns the new number.
    pub fn set_stitch_count(&mut self, ids: &[ObjectId], list: &[Restitch], factor: f64) -> usize {
        let kinds: Vec<ObjectKind> = list.iter().map(|r| r.at(factor)).collect();
        self.doc.edit(tr("Stitch Count"), |d| {
            for (id, kind) in ids.iter().zip(kinds) {
                if let Some(o) = d.object_mut(*id) {
                    o.kind = kind;
                }
            }
        });
        list.iter().map(|r| r.count_at(factor)).sum()
    }
}

/// The Stitch Count window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.stitch_count.open {
        st.stitch_count.made = None;
        return;
    }
    let ids = st.stitch_objects();
    let state = st.doc.state_id();
    if !matches!(&st.stitch_count.made, Some((s, i, _)) if *s == state && *i == ids) {
        let d = st.doc.design();
        let list: Vec<Restitch> = ids.iter().filter_map(|id| Restitch::of(&d.object(*id)?.kind)).collect();
        st.stitch_count.target = list.iter().map(Restitch::count).sum();
        st.stitch_count.factor = None;
        st.stitch_count.made = Some((state, ids.clone(), Arc::new(list)));
    }
    let Some((_, _, list)) = st.stitch_count.made.clone() else {
        return;
    };
    let mut open = true;
    crate::dock::docked(
        crate::kit::Window::new(tr("Stitch Count")).id(egui::Id::new("StitchCount")),
        ctx,
        egui::Id::new("StitchCount"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(340.0)
    .show(ctx, |ui| {
        let count = |f: f64| list.iter().map(|r| r.count_at(f)).sum::<usize>();
        let now: usize = list.iter().map(Restitch::count).sum();
        if ids.is_empty() {
            ui.label(tr("Select stitch objects: a machine file opened as stitches has them."));
            return;
        }
        ui.label(tr(
            "Give stitches of a machine file another density. The rows of fills and the stitches of columns get closer or farther apart; runs, underlay and lock stitches stay.",
        ));
        ui.separator();
        let (least, most) = (
            count(emb_art::stitch_count::FACTOR.0),
            count(emb_art::stitch_count::FACTOR.1),
        );
        let w = &mut st.stitch_count;
        egui::Grid::new("stitch_count").num_columns(2).show(ui, |ui| {
            ui.label(tr("Stitches now"));
            ui.label(now.to_string());
            ui.end_row();
            ui.label(tr("Stitches wanted"));
            ui.add_enabled(
                least < most,
                drag(&mut w.target).range(least..=most.max(least)).speed(20.0),
            );
            ui.end_row();
            ui.label(tr("Change"));
            let mut percent = 100.0 * w.target as f64 / now.max(1) as f64;
            let field = drag(&mut percent)
                .range(1.0..=1000.0)
                .speed(0.5)
                .max_decimals(1)
                .suffix(" %");
            if ui.add_enabled(least < most, field).changed() {
                w.target = ((percent / 100.0 * now as f64).round() as usize).clamp(least, most);
            }
            ui.end_row();
        });
        if least >= most {
            ui.weak(tr("These stitches have no fill rows and no columns: their number cannot change."));
            return;
        }
        let factor = match w.factor {
            Some((t, f)) if t == w.target => f,
            _ => {
                let f = factor_for(&list, w.target);
                w.factor = Some((w.target, f));
                f
            }
        };
        let new = count(factor);
        ui.weak(fill(
            "{} stitches, {} % of the density of the rows. From {} to {} are possible.",
            &[&new, &((factor * 100.0).round() as i64), &least, &most],
        ));
        ui.separator();
        if crate::kit::main_button(ui, new != now, tr("Apply"))
            .on_hover_text(tr("Make the stitches again with the new density. One undo step."))
            .clicked()
        {
            let n = st.set_stitch_count(&ids, &list, factor);
            st.message = fill("{} stitches before, {} now.", &[&now, &n]);
            st.stitch_count.open = false;
        }
    });
    if !open {
        st.stitch_count.open = false;
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, Modifiers, PointerButton};

    use super::*;
    use crate::draw::Tool;
    use crate::test_util::Harness;

    /// A design with one stitch object of a zigzag of `n` stitches in rows.
    fn stitches(n: usize) -> (Harness, ObjectId) {
        let mut h = Harness::empty();
        let mut path = emb_geom::Path::new().move_to(Point::new(-60.0, -40.0));
        for k in 1..n {
            let row = k / 60;
            let col = if row % 2 == 0 { k % 60 } else { 59 - k % 60 };
            path = path.line_to(Point::new(-60.0 + 2.0 * col as f64, -40.0 + 0.4 * row as f64));
        }
        let id = h.st.doc.edit("test", |d| {
            let t = d.add_thread("t", emb_model::Rgb(200, 0, 0));
            d.add_object(t, ObjectKind::Stitches { path, trims: vec![] })
        });
        h.st.selection.set(id);
        h.frame(vec![]);
        (h, id)
    }

    fn count(h: &Harness, id: ObjectId) -> usize {
        emb_model::stitch_points::point_count(h.st.doc.design().object(id).unwrap())
    }

    fn path(h: &Harness, id: ObjectId) -> Vec<Point> {
        let o = h.st.doc.design().object(id).unwrap();
        o.kind.paths().next().unwrap().points().collect()
    }

    #[test]
    fn a_box_selects_needle_points_that_move_and_go_together() {
        let (mut h, id) = stitches(600);
        h.st.set_tool(Tool::Reshape);
        h.frame(vec![]);
        let before = path(&h, id);
        // The box starts at a free place outside of the stitches.
        let (a, b) = (Point::new(-64.0, -44.0), Point::new(-49.0, -39.3));
        let (a, b) = (h.screen(a), h.screen(b));
        h.drag(PointerButton::Primary, a, b, Modifiers::NONE);
        let nodes = h.st.selected_nodes();
        let inside = before.iter().filter(|p| p.x < -49.0 && p.y < -39.3).count();
        assert!(inside > 6);
        assert_eq!(nodes.len(), inside);
        let steps = h.st.doc.undo_len();
        // A drag of one of them moves all of them.
        let from = h.screen(before[2]);
        let to = h.screen(before[2] + Point::new(0.0, -5.0));
        h.drag(PointerButton::Primary, from, to, Modifiers::NONE);
        assert_eq!(h.st.doc.undo_len(), steps + 1, "one step");
        let moved = path(&h, id);
        let n = before.iter().zip(&moved).filter(|(a, b)| a.distance(**b) > 1.0).count();
        assert_eq!(n, inside);
        assert_eq!(h.st.selected_nodes().len(), inside, "they stay selected");
        // The arrow keys too.
        h.key(Key::ArrowRight);
        assert!(path(&h, id)[2].x > moved[2].x);
        // Delete: one step.
        let steps = h.st.doc.undo_len();
        h.key(Key::Delete);
        assert_eq!(count(&h, id), 600 - inside);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        h.st.undo();
        assert_eq!(count(&h, id), 600);
        // All of them: the object stays.
        h.st.select_nodes((0..600).map(|idx| (0, NodeId { sub: 0, idx })).collect());
        assert!(!h.st.delete_node());
        assert_eq!(count(&h, id), 600);
        // Esc: no node, then the Select tool.
        h.key(Key::Escape);
        assert!(!h.st.has_selected_nodes());
        assert_eq!(h.st.tool, Tool::Reshape);
    }

    #[test]
    fn nodes_of_a_shape_move_together() {
        let mut h = Harness::new();
        let id = h.id(0);
        h.st.selection.set(id);
        h.st.set_tool(Tool::Reshape);
        let np = |h: &Harness| NodePath::from_path(h.st.doc.design().object(id).unwrap().kind.paths().next().unwrap());
        let old = np(&h);
        let all: Vec<NodeId> = old.nodes().map(|n| n.0).collect();
        h.st.select_nodes(all[..2].iter().map(|n| (0, *n)).collect());
        assert!(h.st.nudge_nodes(1.0, 0.0));
        let new = np(&h);
        for (k, n) in all.iter().enumerate() {
            let d = new.node(*n).unwrap() - old.node(*n).unwrap();
            assert!((d.x - if k < 2 { 1.0 } else { 0.0 }).abs() < 1e-9, "{k}: {d:?}");
        }
        // More nodes than can go: those that can go, go, and the text says it.
        h.st.select_nodes(all.iter().map(|n| (0, *n)).collect());
        h.st.delete_node();
        assert!(np(&h).nodes().count() >= 3);
    }

    #[test]
    fn the_list_filters_selects_and_deletes() {
        let (mut h, id) = stitches(300);
        // Three short stitches.
        h.st.doc.edit("test", |d| {
            let ObjectKind::Stitches { path, .. } = &mut d.object_mut(id).unwrap().kind else {
                panic!()
            };
            let mut np = NodePath::from_path(path);
            for k in [40, 100, 200] {
                let p = np.subs[0].nodes[k];
                np.move_node(NodeId { sub: 0, idx: k + 1 }, p + Point::new(0.2, 0.0));
            }
            *path = np.to_path();
        });
        h.frame(vec![]);
        let places = h.st.stitch_places();
        let all: HashSet<Place> = places.values().copied().collect();
        assert_eq!(all.len(), 300);
        let plan = h.st.shown_plan().plan.clone();
        let recs = &plan.stitches.records;
        h.st.stitch_edit.filter = true;
        h.st.stitch_edit.to_mm = 0.3;
        let shown: Vec<usize> = (1..recs.len())
            .filter(|&i| recs[i].kind == StitchKind::Stitch)
            .filter(|&i| h.st.stitch_edit.shows(recs[i].pos.distance(recs[i - 1].pos)))
            .filter(|i| places.contains_key(i))
            .collect();
        assert!(shown.len() >= 3, "{shown:?}");
        let short: Vec<usize> = shown[shown.len() - 3..].to_vec();
        h.st.pick_stitch(short[0], &shown, &places, Modifiers::NONE);
        h.st.pick_stitch(short[2], &shown, &places, Modifiers::SHIFT);
        assert_eq!(h.st.picked_stitches().len(), 3);
        h.st.pick_stitch(short[1], &shown, &places, Modifiers::COMMAND);
        assert_eq!(h.st.picked_stitches().len(), 2);
        let steps = h.st.doc.undo_len();
        h.st.delete_picked_stitches();
        assert_eq!(count(&h, id), 298);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        assert!(h.st.picked_stitches().is_empty());
        // A change by another command ends the selection.
        h.st.stitch_edit.picked.insert((id, NodeId { sub: 0, idx: 3 }));
        h.st.undo();
        assert!(h.st.picked_stitches().is_empty());
        // Move one stitch; the selection stays.
        let p = (id, NodeId { sub: 0, idx: 3 });
        h.st.stitch_edit.picked.insert(p);
        h.st.move_stitch(p, Point::new(1.0, 2.0));
        h.st.move_stitch(p, Point::new(1.5, 2.0));
        assert_eq!(path(&h, id)[3], Point::new(1.5, 2.0));
        assert_eq!(h.st.picked_stitches().len(), 1);
        // All the stitches: the object goes.
        h.st.stitch_edit.picked = (0..300).map(|idx| (id, NodeId { sub: 0, idx })).collect();
        h.st.delete_picked_stitches();
        assert!(h.st.doc.design().object(id).is_none());
    }

    #[test]
    fn the_places_are_right_in_a_rotated_hoop_with_ties_and_trims() {
        let (mut h, id) = stitches(200);
        h.st.doc.edit("test", |d| {
            d.hoop.angle_deg = 90.0;
            let o = d.object_mut(id).unwrap();
            o.functions.tie_in = true;
            o.functions.tie_off = true;
            if let ObjectKind::Stitches { path, trims } = &mut o.kind {
                path.cmds.push(emb_geom::PathCmd::MoveTo(Point::new(30.0, 30.0)));
                path.cmds.push(emb_geom::PathCmd::MoveTo(Point::new(35.0, 30.0)));
                path.cmds.push(emb_geom::PathCmd::LineTo(Point::new(35.0, 32.0)));
                trims.push(1);
            }
        });
        let d = h.st.doc.design().clone();
        let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        let m = places(&plan, &d);
        let np = NodePath::from_path(d.object(id).unwrap().kind.paths().next().unwrap());
        let found: HashSet<NodeId> = m.values().map(|p| p.1).collect();
        assert_eq!(found.len(), 203, "each needle point has a row");
        for (i, (_, n)) in &m {
            let p = d.output_transform().apply(np.node(*n).unwrap());
            assert!(p.distance(plan.stitches.records[*i].pos) < 1e-6);
        }
    }

    #[test]
    fn stitch_count_is_one_step() {
        let (mut h, id) = stitches(3000);
        h.st.stitch_count.open = true;
        h.frame(vec![]);
        let ids = h.st.stitch_objects();
        assert_eq!(ids, [id]);
        let list = vec![Restitch::of(&h.st.doc.design().object(id).unwrap().kind).unwrap()];
        let f = factor_for(&list, 4000);
        let steps = h.st.doc.undo_len();
        let n = h.st.set_stitch_count(&ids, &list, f);
        assert!(n.abs_diff(4000) < 80, "{n}");
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        assert_eq!(count(&h, id), n + 1);
        h.st.undo();
        assert_eq!(count(&h, id), 3000);
        h.frame(vec![]);
    }

    /// The times of the edit of a file of 20,000 stitches (the exit test of
    /// the milestone): `cargo test --release -p emb-app -- --ignored
    /// probe_edit_speed --nocapture`.
    #[test]
    #[ignore = "a probe of times"]
    fn probe_edit_speed() {
        let (mut h, id) = stitches(20_000);
        let time = |name: &str, n: usize, f: &mut dyn FnMut()| {
            let t = std::time::Instant::now();
            for _ in 0..n {
                f();
            }
            println!("{name}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
        };
        time("frame, Select", 20, &mut || h.frame(vec![]));
        h.st.set_tool(Tool::Reshape);
        time("frame, Reshape", 20, &mut || h.frame(vec![]));
        let half: HashSet<(usize, NodeId)> = (0..10_000).map(|idx| (0, NodeId { sub: 0, idx })).collect();
        h.st.select_nodes(half);
        time("frame, 10,000 selected", 20, &mut || h.frame(vec![]));
        time("move of 10,000 and a frame", 20, &mut || {
            h.st.nudge_nodes(0.1, 0.0);
            h.frame(vec![]);
        });
        time("delete of 10,000 and a frame", 1, &mut || {
            h.st.delete_node();
            h.frame(vec![]);
        });
        h.st.undo();
        h.frame(vec![]);
        h.st.stitch_edit.places = None;
        time("the places of the list", 1, &mut || {
            h.st.stitch_places();
        });
        let ctx = egui::Context::default();
        time("frame of the list", 20, &mut || {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| crate::functions::stitch_list(ui, &mut h.st));
            });
            out.textures_delta.clear();
        });
        let mut r = None;
        time("the parts for Stitch Count", 1, &mut || {
            r = Restitch::of(&h.st.doc.design().object(id).unwrap().kind);
        });
        let r = r.unwrap();
        time("a new target", 1, &mut || {
            factor_for(std::slice::from_ref(&r), 24_000);
        });
    }

    /// The numbers of the nodes are other nodes after another command, so no
    /// node is selected then: Delete removed other nodes.
    #[test]
    fn selected_nodes_end_with_another_change() {
        let mut h = Harness::new();
        let id = h.id(0);
        h.st.selection.set(id);
        h.st.set_tool(Tool::Reshape);
        let nodes: Vec<NodeId> = {
            let o = h.st.doc.design().object(id).unwrap();
            NodePath::from_path(o.kind.paths().next().unwrap())
                .nodes()
                .map(|n| n.0)
                .collect()
        };
        let two = |h: &mut Harness| h.st.select_nodes(nodes[..2].iter().map(|n| (0, *n)).collect());
        two(&mut h);
        assert!(
            h.st.nudge_nodes(1.0, 0.0) && h.st.has_selected_nodes(),
            "a move keeps them"
        );
        h.st.undo();
        assert!(!h.st.has_selected_nodes());
        let kind = |h: &Harness| h.st.doc.design().object(id).unwrap().kind.clone();
        let before = kind(&h);
        assert!(!h.st.delete_node());
        assert!(h.st.selected_node().is_none() && h.st.selected_nodes().is_empty());
        two(&mut h);
        h.st.doc.edit("Reverse", |d| {
            let o = d.object_mut(id).unwrap();
            for p in o.kind.paths_mut() {
                *p = p.reversed();
            }
        });
        assert!(!h.st.nudge_nodes(1.0, 0.0) && !h.st.delete_node());
        h.st.undo();
        assert_eq!(kind(&h), before);
    }

    /// The nudges of some nodes are one undo step, those of others another.
    #[test]
    fn nudges_of_other_nodes_are_another_step() {
        let mut h = Harness::new();
        let id = h.id(0);
        h.st.selection.set(id);
        h.st.set_tool(Tool::Reshape);
        let steps = h.st.doc.undo_len();
        for (idx, n) in [(0, 1), (0, 1), (1, 2)] {
            h.st.select_nodes(HashSet::from([(0, NodeId { sub: 0, idx })]));
            h.st.nudge_nodes(1.0, 0.0);
            assert_eq!(h.st.doc.undo_len(), steps + n);
        }
    }
}
