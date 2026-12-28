//! The Cutwork window (P11 Milestone 8, ADR 0051): the selected lines
//! become cut lines for the four cutting needles of a kit. The engine work
//! is in `emb_model::cutwork`. With the borer of a multi-needle machine
//! (P33 Milestone 2, ADR 0334; a test), they stay one color block.

use eframe::egui;
use emb_model::ObjectKind;
use emb_model::cutwork::{CutBrand, DEFAULT_PENETRATION_MM, needle_name};

use crate::app::AppState;
use crate::i18n::tr;

/// The window state.
#[derive(Debug, Clone)]
pub struct CutworkWindow {
    pub open: bool,
    /// The kit; `None`: from the brand of the machine (else Bernina).
    pub brand: Option<CutBrand>,
    pub penetration_mm: f64,
    /// Cut lines for a borer. `None`: if the machine has one.
    pub borer: Option<bool>,
}

impl Default for CutworkWindow {
    fn default() -> Self {
        CutworkWindow {
            open: false,
            brand: None,
            penetration_mm: DEFAULT_PENETRATION_MM,
            borer: None,
        }
    }
}

impl AppState {
    /// The cutwork kit: the one set in the window, or the one of the brand
    /// of the machine of the design, or Bernina.
    pub fn cutwork_brand(&self) -> CutBrand {
        self.cutwork
            .brand
            .or_else(|| {
                let m = self.doc.design().machine.as_deref()?;
                let brand = self.machines.get(m)?.brand.clone()?;
                CutBrand::of_machine(&brand)
            })
            .unwrap_or(CutBrand::Bernina)
    }

    /// The window makes cut lines for a borer: as the user says, or the
    /// machine of the design has one.
    pub fn cutwork_borer(&self) -> bool {
        self.cutwork.borer.unwrap_or_else(|| self.borer_bar().is_some())
    }

    /// The needle bar with the borer, if the machine of the design has one
    /// that the files of its format can use.
    fn borer_bar(&self) -> Option<u8> {
        let m = self.doc.design().machine.as_deref()?;
        self.machines.get(m)?.borer()
    }

    /// Makes cut lines of the borer from the selected lines. One undo step.
    fn make_borer(&mut self, ids: &[emb_model::ObjectId]) -> usize {
        let pen = self.cutwork.penetration_mm;
        let (made, lost) = self.doc.edit(tr("Cut Lines for the Borer"), |d| d.make_borer(ids, pen));
        self.message = crate::i18n::fill("Cut lines for the borer: {}.", &[&made.len()]);
        if lost > 0 {
            let text = crate::i18n::fill(
                "Color changes at stitches that went: {}. The borer has no thread.",
                &[&lost],
            );
            self.message = format!("{} {text}", self.message);
        }
        made.len()
    }

    /// Makes cut lines of the selected lines. One undo step.
    pub fn make_cutwork(&mut self) -> usize {
        let d = self.doc.design();
        let ids: Vec<_> = self
            .selection
            .in_sew_order(d)
            .into_iter()
            .filter(|id| (d.object(*id)).is_some_and(|o| !o.locked && matches!(o.kind, ObjectKind::Running { .. })))
            .collect();
        if ids.is_empty() {
            self.message = tr("Select the lines to cut.").into();
            return 0;
        }
        if self.cutwork_borer() {
            return self.make_borer(&ids);
        }
        let (brand, pen) = (self.cutwork_brand(), self.cutwork.penetration_mm);
        let new = self.doc.edit(tr("Cutwork"), |d| d.make_cutwork(&ids, brand, pen));
        self.message = crate::i18n::fill("Cut lines for {} needles.", &[&new.len()]);
        let n = new.len();
        self.selection.set_all(new);
        n
    }
}

/// The Cutwork window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.cutwork.open {
        return;
    }
    let mut open = true;
    let mut run = false;
    let brand = st.cutwork_brand();
    let has = !st.selection.is_empty();
    let borer = st.cutwork_borer();
    let bar = st.borer_bar();
    let mut settings = false;
    crate::dock::docked(crate::kit::Window::new(tr("Cutwork"))
        .id(egui::Id::new("Cutwork")), ctx, egui::Id::new("Cutwork"), st.canvas_rect)
        .open(&mut open)
        .resizable(false)
        .default_width(360.0)
        .show(ctx, |ui| {
            ui.weak(if borer {
                tr("The selected lines become cut lines for the borer of a multi-needle machine: a knife on a needle bar that makes holes. They have no lock stitches and no trims.")
            } else { tr(
                "The selected lines become cut lines for the cutting needles of a cutwork kit. Each part of a line goes to the needle whose blade has its direction; each needle is a color, so the machine stops to change the needle.",
            ) });
            let w = &mut st.cutwork;
            let mut pick = brand;
            ui.horizontal(|ui| {
                ui.label(tr("Kit"));
                egui::ComboBox::from_id_salt("cut_brand")
                    .selected_text(if borer { tr("Borer (test)") } else { pick.name() })
                    .show_ui(ui, |ui| {
                        for b in CutBrand::ALL {
                            if ui.selectable_label(!borer && pick == b, b.name()).clicked() {
                                pick = b;
                                w.brand = Some(b);
                                w.borer = Some(false);
                            }
                        }
                        if ui.selectable_label(borer, tr("Borer (test)")).clicked() {
                            w.borer = Some(true);
                        }
                    });
            });
            if borer {
                ui.horizontal_wrapped(|ui| {
                    ui.label(match bar {
                        Some(n) => crate::i18n::fill("The borer is on needle {}.", &[&n]),
                        None => tr("The machine of the design has no borer in its settings: its files do not have these cut lines.").to_string(),
                    });
                    settings = ui.link(tr("Machine Settings")).clicked();
                });
            }
            let needles = pick.needles();
            for (i, n) in needles.iter().enumerate().filter(|_| !borer) {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 2.0, crate::canvas::color32(n.color));
                    ui.label(needle_name(i, n));
                });
            }
            crate::artwork::number(
                ui,
                tr("Cut spacing"),
                tr("The distance between two cuts of the needle along the line."),
                &mut w.penetration_mm,
                0.3..=3.0,
            );
            ui.weak(if borer {
                tr("A test: no borer has sewn a file of the program yet. Only DST, TBF and U01 files can use a borer. The program selects the needle bar as for a color; the machine must know that this bar has the borer. Test the file on scrap fabric first.")
            } else { tr(
                "Not tried on a machine yet: how each machine finds the cutting needles in its file is not public. Test the file on scrap fabric first.",
            ) });
            run = crate::kit::main_button(ui, has, tr("Make Cut Lines"))
                .clicked();
        });
    st.cutwork.open = open;
    if settings {
        st.show_sew_times = true;
        st.unfold_machine_files = Some(true);
    }
    if run {
        st.make_cutwork();
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};
    use emb_model::{Rgb, RunningParams};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn the_kit_follows_the_machine_and_the_lines_become_cut_lines() {
        let mut h = Harness::empty();
        let circle = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Black", Rgb(0, 0, 0));
            d.add_object(
                t,
                ObjectKind::Running {
                    path: Path::ellipse(Point::ZERO, 15.0, 15.0),
                    params: RunningParams::default(),
                },
            )
        });
        // The Topaz 20 is a Husqvarna Viking.
        h.st.doc
            .edit("Machine", |d| d.machine = Some("husqvarna_topaz20".into()));
        assert_eq!(h.st.cutwork_brand(), CutBrand::Husqvarna);
        h.st.cutwork.brand = Some(CutBrand::Brother);
        assert_eq!(h.st.cutwork_brand(), CutBrand::Brother);
        h.st.selection.set(circle);
        assert_eq!(h.st.make_cutwork(), 4);
        assert_eq!(h.st.doc.design().objects().len(), 4);
        h.st.doc.undo();
        assert_eq!(h.st.doc.design().objects().len(), 1);
    }

    /// A machine with a borer: the window takes this kit, the line stays at
    /// its place, and the borer has its needle bar (ADR 0334).
    #[test]
    fn the_borer_of_the_machine_cuts_the_lines() {
        let mut h = Harness::empty();
        let line = |r| ObjectKind::Running {
            path: Path::ellipse(Point::ZERO, r, r),
            params: RunningParams::default(),
        };
        let (hole, border) = h.st.doc.edit("Add", |d| {
            d.machine = Some("tajima".into());
            let t = d.add_thread("Black", Rgb(0, 0, 0));
            (d.add_object(t, line(4.0)), d.add_object(t, line(6.0)))
        });
        assert!(!h.st.cutwork_borer());
        h.st.set_machine_file(
            "tajima",
            emb_model::FileSettings {
                borer_needle: Some(1),
                ..Default::default()
            },
        );
        assert!(h.st.cutwork_borer());
        h.st.selection.set(hole);
        assert_eq!(h.st.make_cutwork(), 1);
        let d = h.st.doc.design();
        assert_eq!(d.objects().iter().map(|o| o.id).collect::<Vec<_>>(), [hole, border]);
        assert!(d.thread(d.object(hole).unwrap().thread).unwrap().borer);
        let plan = h.st.needle_plan().unwrap();
        assert_eq!(
            (plan.blocks, plan.loads),
            (vec![1, 2], vec![2]),
            "no thread on the borer"
        );
        // The format of the machine has no borer any more: the kit is the one
        // of a brand, and no text says that the borer has a needle bar.
        let mut other = h.st.machines.get("tajima").unwrap().clone();
        other.default_format = "pes".into();
        let was = std::mem::replace(
            h.st.machines.machines.iter_mut().find(|m| m.id == "tajima").unwrap(),
            other,
        );
        assert_eq!(h.st.machines.get("tajima").unwrap().file.borer_needle, Some(1));
        assert!(!h.st.cutwork_borer());
        assert_eq!(h.st.borer_bar(), None);
        *h.st.machines.machines.iter_mut().find(|m| m.id == "tajima").unwrap() = was;
        assert_eq!(h.st.borer_bar(), Some(1));
        // A locked line stays, with no undo step.
        h.st.doc.edit("Lock", |d| d.object_mut(border).unwrap().locked = true);
        let before = emb_model::project::to_string(h.st.doc.design());
        h.st.selection.set(border);
        assert_eq!(h.st.make_cutwork(), 0);
        assert_eq!(emb_model::project::to_string(h.st.doc.design()), before);
        // The windows draw.
        h.st.cutwork.open = true;
        h.st.show_sew_times = true;
        h.st.show_needles = true;
        h.st.unfold_machine_files = Some(true);
        let ctx = crate::test_util::ready_context();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let c = ui.ctx().clone();
                window(&c, &mut h.st);
                crate::setup::sew_time_window(&c, &mut h.st);
                crate::needles::window(&c, &mut h.st);
            });
            out.textures_delta.clear();
        }
        assert_eq!(h.st.machines.get("tajima").unwrap().file.borer_needle, Some(1));
    }
}
