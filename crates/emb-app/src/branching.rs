//! Branching (P26 Milestone 5, ADR 0285): lines alone become one network of
//! lines at once; with satin columns or fills the window asks for the
//! overlap, and then the objects sew as one (`emb_model::branch`).

use eframe::egui;
use emb_model::branch::{BranchError, MAX_OBJECTS, MAX_OVERLAP_MM, can_branch};
use emb_model::{ObjectId, ObjectKind, RunPass, StitchKind};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::workspace::{Length, drag};

/// The objects cannot come together in the sew order (`Design::together`).
pub fn covered_text() -> &'static str {
    tr(
        "These objects cannot sew as one: an object that is not selected lies between them, and it would go under them or on top. Change the sew order first.",
    )
}

impl AppState {
    /// Adds to the message that `n` selected objects stay as they were.
    pub fn tell_not_joined(&mut self, n: usize) {
        if n > 0 {
            let text = fill(
                "Not joined: {}. An object that is not selected would go under them or on top.",
                &[&n],
            );
            self.message = format!("{} {text}", self.message).trim().to_string();
        }
    }

    /// The selected objects that Branching joins: lines, columns and fills
    /// of the thread of the first one, that are not locked.
    pub fn branch_objects(&self) -> Vec<ObjectId> {
        let d = self.doc.design();
        let objects = d.objects_of(self.selection.ids());
        let thread = objects.iter().find(|o| can_branch(o)).map(|o| o.thread);
        (objects.iter())
            .filter(|o| can_branch(o) && Some(o.thread) == thread)
            .map(|o| o.id)
            .collect()
    }

    /// The command Branching.
    pub fn start_branching(&mut self) {
        let d = self.doc.design();
        let shape = |id: &ObjectId| {
            d.object(*id)
                .is_some_and(|o| matches!(o.kind, ObjectKind::Fill { .. } | ObjectKind::Satin { .. }))
        };
        if self.branch_objects().iter().any(shape) {
            self.branching = true;
        } else {
            self.make_network(RunPass::Branch);
        }
    }

    /// Makes the selected objects one branched object: one undo step.
    pub fn make_branched(&mut self, overlap_mm: f64) {
        let ids = self.selected();
        // (With an error the design and its history stay as they are.)
        let made = (self.doc).try_edit(tr("Branching"), |d| d.branch_objects(&ids, overlap_mm));
        let made = match made {
            Ok(made) => made,
            Err(e) => {
                self.message = match e {
                    BranchError::TooFew => tr("Select two or more lines, satin columns or fills of the same thread."),
                    BranchError::Covered => covered_text(),
                }
                .into();
                return;
            }
        };
        self.selection.set_all(made.ids.iter().copied());
        let trims = self.trims_inside(&made.ids);
        let mut text = match trims {
            0 => fill(
                "{} objects sew as one now, with no trim between them.",
                &[&made.ids.len()],
            ),
            1 => fill(
                "{} objects sew as one now. 1 trim stays: a way is long.",
                &[&made.ids.len()],
            ),
            n => fill(
                "{} objects sew as one now. {} trims stay: some ways are long.",
                &[&made.ids.len(), &n],
            ),
        };
        if made.reordered > 0 {
            text.push(' ');
            text.push_str(tr(
                "Some objects that lie on each other sew in another order now: look at the design.",
            ));
        }
        if made.left > 0 {
            text.push(' ');
            text.push_str(&fill(
                "Not changed: {} (another thread, locked, or not a line, column or fill).",
                &[&made.left],
            ));
        }
        self.message = text;
        self.tell_not_joined(made.covered);
        self.tell_lost_functions(made.lost);
    }

    /// The trims between the first and the last stitch of the objects.
    fn trims_inside(&mut self, ids: &[ObjectId]) -> usize {
        let plan = self.plan_view().plan.clone();
        let own = || plan.spans.iter().filter(|s| ids.contains(&s.object));
        let first = own().map(|s| s.records.start).min();
        let last = own().map(|s| s.records.end).max();
        let (Some(first), Some(last)) = (first, last) else {
            return 0;
        };
        let records = plan.stitches.records.get(first..last).unwrap_or_default();
        records.iter().filter(|r| r.kind == StitchKind::Trim).count()
    }
}

/// The Branching window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.branching {
        return;
    }
    let mut open = true;
    crate::dock::docked(
        crate::kit::Window::new(tr("Branching")).id(egui::Id::new("Branching")),
        ctx,
        egui::Id::new("Branching"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(340.0)
    .show(ctx, |ui| {
        ui.label(tr(
            "The selected lines, satin columns and fills of one thread sew as one, with no trims: each one starts and ends where it joins another one. They become a group, and you can still change each one.",
        ));
        ui.separator();
        let n = st.branch_objects().len();
        let mm = &mut st.settings.editing.branch_overlap_mm;
        egui::Grid::new("branching").num_columns(2).show(ui, |ui| {
            ui.label(tr("Objects"));
            ui.label(n.min(MAX_OBJECTS).to_string());
            ui.end_row();
            let tip = tr("How far the end of a column, or a fill, goes under or over the object that it joins, so no gap opens there. 0: the shapes do not change.");
            ui.label(tr("Overlap")).on_hover_text(tip);
            ui.add(drag(mm).range(0.0..=MAX_OVERLAP_MM).speed(0.05).max_decimals(2).length())
                .on_hover_text(tip);
            ui.end_row();
        });
        if n < 2 {
            ui.weak(tr("Select two or more lines, satin columns or fills of the same thread."));
        } else if n > MAX_OBJECTS {
            ui.weak(fill("Only the first {} objects join.", &[&MAX_OBJECTS]));
        }
        ui.separator();
        if crate::kit::main_button(ui, n > 1, tr("Join"))
            .on_hover_text(tr("Make one branched object. One undo step."))
            .clicked()
        {
            let mm = st.settings.editing.branch_overlap_mm;
            st.make_branched(mm);
            st.branching = false;
        }
    });
    if !open {
        st.branching = false;
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};
    use emb_model::{SatinGeometry, SatinParams};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn columns_and_fills_become_one() {
        let mut h = Harness::empty();
        let p = Point::new;
        let column = |a: Point, b: Point| ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&Path::new().move_to(a).line_to(b), 4.0),
            params: SatinParams::default(),
        };
        let ids = h.st.doc.edit("test", |d| {
            let t = d.add_thread("a", emb_model::Rgb(1, 2, 3));
            let u = d.add_thread("b", emb_model::Rgb(9, 2, 3));
            [
                d.add_object(t, column(p(0.0, 0.0), p(0.0, 30.0))),
                d.add_object(t, column(p(25.0, 0.0), p(25.0, 30.0))),
                d.add_object(t, column(p(2.0, 15.0), p(23.0, 15.0))),
                d.add_object(u, column(p(40.0, 0.0), p(40.0, 30.0))),
            ]
        });
        h.st.selection.set_all(ids);
        assert!(h.st.trims_inside(&ids[..3]) > 0);
        h.st.start_branching();
        assert!(h.st.branching, "the window asks for the overlap");
        h.frame(vec![]);
        let steps = h.st.doc.undo_len();
        h.st.make_branched(1.0);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        assert!(h.st.message.contains("no trim"), "{}", h.st.message);
        assert!(h.st.message.contains("Not changed: 1"), "{}", h.st.message);
        // One of the uprights is cut where the bar joins it.
        assert_eq!(h.st.doc.design().objects().len(), 5);
        assert_eq!(h.st.selected().len(), 4);
        let made = h.st.selected();
        assert_eq!(h.st.trims_inside(&made), 0);
        // Again, with the parts: nothing gets longer.
        let area = |h: &Harness| -> f64 {
            let d = h.st.doc.design();
            let areas = made
                .iter()
                .filter_map(|id| emb_model::shaping::area_of(&d.object(*id)?.kind));
            areas.flatten().map(|r| r.area()).sum()
        };
        let before = area(&h);
        h.st.make_branched(1.0);
        assert_eq!(h.st.trims_inside(&made), 0);
        assert!((area(&h) - before).abs() < 0.5, "{before} {}", area(&h));
        h.st.undo();
        h.st.undo();
        assert_eq!(h.st.doc.design().objects().len(), 4);
        // Lines alone: at once, as before.
        h.st.branching = false;
        let line = |x: f64| ObjectKind::Running {
            path: Path::new().move_to(p(x, 60.0)).line_to(p(x + 10.0, 60.0)),
            params: Default::default(),
        };
        let two = h.st.doc.edit("test", |d| {
            let t = d.threads[0].id;
            [d.add_object(t, line(0.0)), d.add_object(t, line(10.0))]
        });
        h.st.selection.set_all(two);
        h.st.start_branching();
        assert!(!h.st.branching);
        assert_eq!(h.st.doc.design().objects().len(), 5);
        // Lines with a width sew as columns.
        h.st.undo();
        h.st.doc.edit("test", |d| {
            for id in two {
                if let Some(ObjectKind::Running { path, params }) = d.object_mut(id).map(|o| &mut o.kind) {
                    params.border = Some(emb_model::LineBorder::new(3.0, emb_model::ColumnPattern::Satin));
                    *path = match id == two[0] {
                        true => Path::new().move_to(p(0.0, 60.0)).line_to(p(60.0, 60.0)),
                        false => Path::new().move_to(p(30.0, 62.0)).line_to(p(30.0, 100.0)),
                    };
                }
            }
        });
        h.st.selection.set_all(two);
        h.st.make_branched(1.0);
        assert_eq!(h.st.trims_inside(&two), 0, "{}", h.st.message);
        h.st.undo();
        // One object alone.
        h.st.selection.set(ids[3]);
        let steps = h.st.doc.undo_len();
        h.st.make_branched(1.0);
        assert!(h.st.message.contains("two or more"));
        assert_eq!(h.st.doc.undo_len(), steps, "no empty undo step");
    }

    /// An object that would go from the top to the bottom does not join, and
    /// the program says so: also lines alone.
    #[test]
    fn what_lies_on_top_stays_on_top() {
        let p = Point::new;
        let square = |x: f64, r: f64| ObjectKind::Fill {
            outer: Path::rect(emb_geom::BBox::new(p(x - r, -r), p(x + r, r))),
            holes: Vec::new(),
            params: Default::default(),
        };
        let line = |a: Point, b: Point| ObjectKind::Running {
            path: Path::new().move_to(a).line_to(b),
            params: Default::default(),
        };
        let lines = [
            line(p(0.0, 0.0), p(20.0, 0.0)),
            line(p(10.0, -5.0), p(10.0, 5.0)),
            line(p(0.0, 1.0), p(20.0, 1.0)),
        ];
        for kinds in [[square(0.0, 10.0), square(12.0, 6.0), square(12.0, 3.0)], lines] {
            let mut h = Harness::empty();
            let ids = h.st.doc.edit("test", |d| {
                let t = d.add_thread("a", emb_model::Rgb(200, 0, 0));
                let u = d.add_thread("b", emb_model::Rgb(0, 0, 200));
                let [a, b, c] = kinds;
                [d.add_object(t, a), d.add_object(u, b), d.add_object(t, c)]
            });
            h.st.selection.set_all([ids[0], ids[2]]);
            let steps = h.st.doc.undo_len();
            h.st.start_branching();
            if h.st.branching {
                h.st.make_branched(1.0);
            }
            assert_eq!(h.st.message, covered_text());
            assert_eq!(h.st.doc.undo_len(), steps);
            let order: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
            assert_eq!(order, ids);
        }
    }
}
