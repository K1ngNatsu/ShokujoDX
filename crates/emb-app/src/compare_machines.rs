//! The Compare Machines window (P28 Milestone 6, ADR 0278): the run time
//! of the open design, for one piece and for its order, on each machine of
//! the user.

use eframe::egui;
use emb_model::MachineProfile;
use emb_model::quote::{RunTime, duration_text, run_time};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The design on one machine.
#[derive(Debug, Clone, PartialEq)]
pub struct OnMachine {
    pub id: String,
    pub name: String,
    pub stitches_per_minute: u32,
    /// The time to sew one piece, in minutes.
    pub piece_minutes: f64,
    pub order: RunTime,
    /// The thread changes by hand: more threads than needles, or each color
    /// change of a machine with one needle.
    pub thread_changes: usize,
    /// A hoop of the machine is large enough for the design.
    pub fits: bool,
}

impl AppState {
    /// The machines to compare: the user's machines, and each machine with
    /// times that the user set.
    fn machines_to_compare(&self) -> Vec<&MachineProfile> {
        let mut v = crate::machine_list::your_machines(self);
        for id in self.settings.sew_times.keys() {
            if let Some(m) = self.machines.get(id)
                && !v.iter().any(|x| x.id == m.id)
            {
                v.push(m);
            }
        }
        v
    }

    /// The design on each machine, the fastest order first; the machines
    /// that have no hoop for it are last. Empty for a design with no
    /// stitches.
    pub fn compare_machines(&mut self) -> Vec<OnMachine> {
        let plan = self.plan_view().plan.clone();
        let options = self.plan_options();
        let s = &plan.stitches;
        if s.stitch_count() == 0 {
            return Vec::new();
        }
        let d = self.doc.design();
        let quantity = self.order().total_quantity();
        let size = s.extents().map(|b| (b.width(), b.height()));
        let mut out: Vec<OnMachine> = self
            .machines_to_compare()
            .into_iter()
            .filter_map(|m| {
                let t = self.sew_times_of(Some(&m.id))?;
                // Other trims and stops in its files (ADR 0333): its own plan.
                let opts = emb_stitch::PlanOptions::for_machine(m).with_hoop(d, &self.hoops);
                // The trims of the cut lines depend on the machine.
                let borer = d.threads.iter().any(|t| t.borer);
                let own = (opts.file != options.file || (borer && opts.borer != options.borer))
                    .then(|| emb_stitch::build_plan(d, &opts, &mut Default::default()));
                let s = own.as_ref().map_or(s, |p| &p.stitches);
                // The times of a machine with one needle have its color
                // changes already; only more changes count as stops.
                let needles = emb_model::needles::plan_for(d, s, m, self.settings.needles.get(&m.id));
                let changes = needles.as_ref().map_or(0, |p| p.changes.len());
                let piece = t.minutes_of(s, changes);
                Some(OnMachine {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    stitches_per_minute: t.stitches_per_minute,
                    piece_minutes: piece,
                    order: run_time(&t, piece, quantity),
                    thread_changes: match needles {
                        Some(_) => changes,
                        None => s.color_count().saturating_sub(1),
                    },
                    fits: size.is_none_or(|(w, h)| {
                        m.hoops
                            .iter()
                            .filter_map(|id| self.hoops.get(id))
                            .any(|hp| hp.fits(w, h, 0.0) || hp.fits(h, w, 0.0))
                    }),
                })
            })
            .collect();
        out.sort_by(|a, b| b.fits.cmp(&a.fits).then(a.order.minutes.total_cmp(&b.order.minutes)));
        out
    }
}

/// The Compare Machines window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_compare {
        return;
    }
    let mut open = true;
    let rows = st.compare_machines();
    let quantity = st.order().total_quantity();
    let now = st.doc.design().machine.clone();
    let window = crate::kit::Window::new(tr("Compare Machines")).id(egui::Id::new("Compare Machines"));
    crate::dock::docked(window, ctx, egui::Id::new("Compare Machines"), st.canvas_rect)
        .open(&mut open)
        .default_width(640.0)
        .show(ctx, |ui| {
            if rows.is_empty() {
                ui.label(tr("The design has no stitches."));
                return;
            }
            egui::ScrollArea::both()
                .max_height(crate::dock::list_height(st.canvas_rect, 360.0))
                .show(ui, |ui| {
                    table(ui, &rows, quantity, now.as_deref());
                });
            ui.add_space(4.0);
            ui.weak(tr(
                "Your machines, with the stitches of the design as it is now. The times of a machine are in Hoop > Machine Settings, the quantity is in Order Details.",
            ));
        });
    st.show_compare &= open;
}

fn table(ui: &mut egui::Ui, rows: &[OnMachine], quantity: u32, now: Option<&str>) {
    egui::Grid::new("compare_machines")
        .num_columns(6)
        .striped(true)
        .spacing([14.0, 6.0])
        .show(ui, |ui| {
            for head in [
                tr("Machine").to_string(),
                tr("Speed").to_string(),
                tr("Heads").to_string(),
                tr("One piece").to_string(),
                format!("{quantity}{}", crate::kit::pieces(quantity)),
                tr("Pieces per hour").to_string(),
            ] {
                ui.strong(head);
            }
            ui.end_row();
            for r in rows {
                ui.vertical(|ui| {
                    // A long name is on one line; the table scrolls.
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    if now == Some(r.id.as_str()) {
                        ui.strong(&r.name).on_hover_text(tr("The machine of the design"));
                    } else {
                        ui.label(&r.name);
                    }
                    if !r.fits {
                        ui.weak(tr("The design is larger than its hoops."));
                    }
                    if r.thread_changes > 0 {
                        ui.weak(fill("{} thread changes by hand", &[&r.thread_changes]));
                    }
                });
                ui.label(fill("{}/min", &[&r.stitches_per_minute]));
                ui.label(r.order.heads.to_string());
                ui.label(duration_text(r.piece_minutes));
                ui.label(duration_text(r.order.minutes));
                ui.label(format!("{:.1}", r.order.pieces_per_hour));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn the_table_has_the_times_of_the_user_and_the_quote_agrees() {
        let mut h = Harness::new();
        let st = &mut h.st;
        let mut o = st.order();
        o.quantity = 24;
        st.set_order(o);
        // A machine with heads that is only in the settings.
        let id = st
            .machines
            .machines
            .iter()
            .find(|m| Some(&m.id) != st.doc.design().machine.as_ref())
            .unwrap()
            .id
            .clone();
        let mut s = st.settings.clone();
        s.sew_times.insert(
            id.clone(),
            emb_model::SewTimes {
                heads: 6,
                stitches_per_minute: 1000,
                ..Default::default()
            },
        );
        st.set_settings(s);
        let rows = st.compare_machines();
        let r = rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!((r.order.heads, r.order.cycles, r.order.quantity), (6, 4, 24));
        // The machine of the design has the run time of the quote.
        let now = st.doc.design().machine.clone().unwrap();
        let quote = st.current_quote().unwrap().1.unwrap();
        let r = rows.iter().find(|r| r.id == now).unwrap();
        assert!((r.order.minutes - quote.minutes).abs() < 1e-9, "{r:?} {quote:?}");
        // In order: the machines with a hoop, the fastest first.
        let key = |r: &OnMachine| (u8::from(!r.fits), r.order.minutes);
        assert!(rows.windows(2).all(|w| key(&w[0]) <= key(&w[1])));
    }

    /// Finding 11 of the audit of P28.
    #[test]
    fn a_machine_with_one_needle_has_its_thread_changes() {
        let mut h = Harness::new();
        let st = &mut h.st;
        let colors = st.plan_view().plan.stitches.color_count();
        assert!(colors > 1);
        let now = st.doc.design().machine.clone().unwrap();
        let rows = st.compare_machines();
        let r = rows.iter().find(|r| r.id == now).unwrap();
        assert_eq!(r.thread_changes, colors - 1);
    }

    /// The cut lines of a borer have no trims on a machine that has one: its
    /// time is the same, also when another machine is open (ADR 0334).
    #[test]
    fn a_design_with_a_borer_has_the_plan_of_each_machine() {
        let mut h = Harness::empty();
        let st = &mut h.st;
        let mut s = st.settings.clone();
        s.sew_times.insert("tajima".into(), emb_model::SewTimes::default());
        st.set_settings(s);
        st.doc.edit("Add", |d| {
            let t = d.add_thread("Black", emb_model::Rgb(0, 0, 0));
            let ids: Vec<_> = (0..4)
                .map(|k| {
                    let c = emb_geom::Point::new(20.0 * f64::from(k), 0.0);
                    let path = emb_geom::Path::ellipse(c, 3.0, 3.0);
                    let params = emb_model::RunningParams::default();
                    d.add_object(t, emb_model::ObjectKind::Running { path, params })
                })
                .collect();
            d.make_borer(&ids, 1.0);
            // The machine with no borer leaves the cuts out: a design of cuts
            // only has no stitches there.
            let path = emb_geom::Path::ellipse(emb_geom::Point::new(0.0, 0.0), 5.0, 5.0);
            let params = emb_model::RunningParams::default();
            d.add_object(t, emb_model::ObjectKind::Running { path, params });
        });
        let file = emb_model::FileSettings {
            borer_needle: Some(4),
            ..Default::default()
        };
        st.set_machine_file("tajima", file);
        let mut minutes = |machine: &str| {
            st.doc.edit("Machine", |d| d.machine = Some(machine.into()));
            let rows = st.compare_machines();
            rows.iter().find(|r| r.id == "tajima").unwrap().piece_minutes
        };
        assert_eq!(minutes("generic_pes"), minutes("tajima"));
    }

    #[test]
    fn a_design_with_no_stitches_has_no_table() {
        let mut h = Harness::new();
        h.st.doc.edit("Clear", |d| {
            let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
            for id in ids {
                d.remove_object(id);
            }
        });
        assert!(h.st.compare_machines().is_empty());
        h.st.show_compare = true;
        let ctx = egui::Context::default();
        let st = &mut h.st;
        let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), st));
        out.textures_delta.clear();
        assert!(st.show_compare);
    }
}
