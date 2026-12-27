//! Machine and screen setup: sew times for each machine, the trims of DST
//! and TAP files for each machine (P10 Milestone 6), and the screen
//! calibration (so that 100 % zoom shows the real size). See
//! `docs/design/p3-plan.md` (Milestone 8).

use crate::workspace::Length;
use std::collections::BTreeMap;

use eframe::egui::{self, Color32, Sense, Stroke, Vec2};
use emb_model::{FilePart, FileSettings, MachineProfile, SewTimes};
use serde::{Deserialize, Serialize};

use crate::i18n::tr;

/// The user's trim code for a machine (Machine settings): the number of
/// jumps that make a trim and the move of each, for DST and TAP files.
/// `None`: the value of the machine profile.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrimSettings {
    pub jumps: Option<u32>,
    pub jump_mm: Option<f64>,
}

/// The machine profile with the trim code that the user set for it.
pub fn machine_with(m: &MachineProfile, trims: &BTreeMap<String, TrimSettings>) -> MachineProfile {
    let mut m = m.clone();
    if let Some(t) = trims.get(&m.id) {
        if t.jumps.is_some() {
            m.trim_jumps = t.jumps;
        }
        if t.jump_mm.is_some() {
            m.trim_jump_mm = t.jump_mm;
        }
    }
    m
}

use crate::app::AppState;
use crate::workspace::Settings;

impl AppState {
    /// The machine profile for machine files: the profile of `machine` with
    /// the user's trim code.
    pub fn machine_for_files(&self, machine: Option<&str>) -> Option<MachineProfile> {
        Some(machine_with(self.machines.get(machine?)?, &self.settings.trims))
    }

    /// The sew times of a machine: the ones the user set, else the machine
    /// defaults. `None` for no machine or an unknown one.
    pub fn sew_times_of(&self, machine: Option<&str>) -> Option<SewTimes> {
        let m = self.machines.get(machine?)?;
        Some(
            self.settings
                .sew_times
                .get(&m.id)
                .copied()
                .unwrap_or_else(|| m.sew_times()),
        )
    }
}

/// The field of the part of the bobbin thread for a fabric or a machine
/// (`id`), with a button to take it away.
pub fn bobbin_share_ui(ui: &mut egui::Ui, shares: &mut BTreeMap<String, f64>, id: &str, usual: f64) {
    use emb_model::thread_use::BOBBIN_SHARES;
    ui.horizontal(|ui| {
        let mut percent = (shares.get(id).copied().unwrap_or(usual) * 100.0).round();
        let r = ui
            .add(
                crate::workspace::drag(&mut percent)
                    .range(BOBBIN_SHARES.start() * 100.0..=BOBBIN_SHARES.end() * 100.0)
                    .clamp_existing_to_range(false)
                    .max_decimals(0)
                    .suffix(" %"),
            )
            .on_hover_text(tr(
                "The part of the back of a satin column where the bobbin thread shows. Measure it on a sew-out: about a third is good tension. The thread use and its cost are more exact with it.",
            ));
        if r.changed() {
            shares.insert(id.to_string(), percent / 100.0);
        }
        if shares.contains_key(id) && ui.small_button(tr("Reset")).clicked() {
            shares.remove(id);
        }
    });
}

/// The borer of a multi-needle machine (ADR 0334): its needle bar, and the
/// offset of its knife in the file.
fn borer_part(ui: &mut egui::Ui, m: &MachineProfile, f: &mut FileSettings) {
    let tip = tr(
        "The needle bar that has the borer. The program puts no thread on it and gives it the cut lines of Specialty > Cutwork with the kit Borer.",
    );
    ui.horizontal(|ui| {
        ui.label(tr("Borer (test)")).on_hover_text(tip);
        let count = m.needles.unwrap_or(1).min(emb_model::needles::MAX_NEEDLES);
        let text = |n: Option<u8>| match n {
            Some(n) => crate::i18n::fill("Needle {}", &[&n]),
            None => tr("None").to_string(),
        };
        egui::ComboBox::from_id_salt("borer_needle")
            .selected_text(text(f.borer_needle))
            .show_ui(ui, |ui| {
                for n in std::iter::once(None).chain((1..=count).map(Some)) {
                    ui.selectable_value(&mut f.borer_needle, n, text(n));
                }
            })
            .response
            .on_hover_text(tip);
    });
    if f.borer_needle.is_none() {
        f.borer_offset_mm = 0.0;
    }
    if f.borer_needle.is_some() && m.formats.iter().any(|e| FilePart::BorerOffset.in_format(e)) {
        ui.indent("borer_offset", |ui| {
            ui.horizontal(|ui| {
                let tip = tr(
                    "How far the DST and TBF file moves the frame to the front for the knife. Keep 0 if the machine adds the offset (often 12 mm): see the settings of the borer in its manual.",
                );
                ui.label(tr("Offset in the file")).on_hover_text(tip);
                ui.add(
                    crate::workspace::drag(&mut f.borer_offset_mm)
                        .range(emb_model::file_settings::BORER_OFFSET_RANGE)
                        .clamp_existing_to_range(false)
                        .speed(0.1)
                        .max_decimals(1)
                        .length(),
                )
                .on_hover_text(tip);
            });
        });
    }
}

/// The part Machine Files of the Machine Settings window (ADR 0333): what a
/// file of the machine `m` has at its start and its end, its trims and its
/// codes. A setting that its files cannot hold does not show.
fn files_part(ui: &mut egui::Ui, m: &MachineProfile, f: &mut FileSettings) {
    let holds = |p: FilePart| p.in_format(&m.default_format);
    // The codes of the writer: for each format that the machine reads.
    let any = |p: FilePart| m.formats.iter().any(|e| p.in_format(e));
    let name = m.default_format.to_uppercase();
    ui.weak(crate::i18n::fill(
        "For the {} files of this machine. The stitches on the canvas, the time and the sheets follow.",
        &[&name],
    ));
    let count = |ui: &mut egui::Ui, label: &str, tip: &str, n: &mut u8| {
        ui.label(label).on_hover_text(tip);
        ui.add(
            crate::workspace::drag(n)
                .range(0..=emb_model::file_settings::MAX_EMPTY)
                .clamp_existing_to_range(false),
        )
        .on_hover_text(tip);
        ui.end_row();
    };
    let grid = |id: &str| egui::Grid::new(id).num_columns(2).spacing([12.0, 6.0]);
    let jump_tip = tr("Jumps with no move. Some machines use them as a command: see the manual of the machine.");
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("At the start")).strong());
    if holds(FilePart::Stops) {
        ui.checkbox(&mut f.start_stop, tr("Stop before the first stitch"))
            .on_hover_text(tr(
                "The machine goes to the first stitch and stops, so that you can check the place.",
            ));
    }
    grid("file_start").show(ui, |ui| {
        if holds(FilePart::Jumps) {
            count(ui, tr("Empty jumps"), jump_tip, &mut f.start_jumps);
        }
        count(
            ui,
            tr("Empty stitches"),
            tr("More needle points in the hole of the first stitch, so that the machine catches the thread."),
            &mut f.start_stitches,
        );
    });
    if holds(FilePart::Stops) || holds(FilePart::Jumps) || any(FilePart::EndMark) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("At the end")).strong());
    }
    if holds(FilePart::Jumps) {
        grid("file_end").show(ui, |ui| count(ui, tr("Empty jumps"), jump_tip, &mut f.end_jumps));
    }
    if holds(FilePart::Stops) {
        ui.checkbox(&mut f.end_stop, tr("Stop before the end code"))
            .on_hover_text(tr(
                "Some machines need a stop there, else they start the design again at once.",
            ));
    }
    if any(FilePart::EndMark) {
        ui.checkbox(&mut f.end_mark, tr("DST: the byte 1A after the end code"))
            .on_hover_text(tr(
                "Many DST files have this byte. Try it if your machine does not find the end of a file.",
            ));
    }
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("In the design")).strong());
    if holds(FilePart::NoTrims) {
        ui.checkbox(&mut f.no_trims, tr("No trims")).on_hover_text(tr(
            "For a machine with no trimmer: the file has no code to cut the thread, and you cut the threads by hand. Cut lines keep their trims. In a DST or TAP file, a long jump can still be a trim for the machine: see the number of jumps for a trim.",
        ));
        if f.no_trims {
            ui.indent("end_trim", |ui| {
                ui.checkbox(&mut f.end_trim, tr("But a trim at the end"));
            });
        }
    }
    if any(FilePart::ColorStop) {
        ui.checkbox(&mut f.color_stop, tr("Stop at a color change (TBF, U01)"))
            .on_hover_text(tr(
                "The file has a stop in place of the code that changes the needle, and you change the thread. The program then gives the colors no needles.",
            ));
    }
    if any(FilePart::Speeds) {
        ui.checkbox(&mut f.no_speeds, tr("No codes for slow and fast (U01)"))
            .on_hover_text(tr(
                "For a machine that does not know these codes. Sew slowly then does nothing.",
            ));
    }
    if holds(FilePart::Borer) && m.needles.is_some_and(|n| n > 1) {
        borer_part(ui, m, f);
    }
    ui.horizontal(|ui| {
        let tip = tr(
            "The program leaves out shorter stitches: they can break the thread. Lock stitches are not shorter than this too.",
        );
        ui.label(tr("Shortest stitch")).on_hover_text(tip);
        let mut mm = m.shortest_stitch_mm();
        let r = ui.add(
            crate::workspace::drag(&mut mm)
                .range(emb_model::file_settings::SHORTEST_RANGE)
                .clamp_existing_to_range(false)
                .speed(0.01)
                .max_decimals(2)
                .length(),
        );
        if r.on_hover_text(tip).changed() {
            f.shortest_mm = Some(mm).filter(|v| *v != m.min_stitch_length_mm);
        }
    });
    let not: Vec<&str> = [
        (FilePart::Stops, tr("stops at the start and the end")),
        (FilePart::Jumps, tr("empty jumps")),
        (
            FilePart::NoTrims,
            tr("a design with no trims (the machine trims at the jumps)"),
        ),
    ]
    .into_iter()
    .filter(|(p, _)| !holds(*p))
    .map(|(_, text)| text)
    .collect();
    if !not.is_empty() {
        ui.weak(crate::i18n::fill(
            "A {} file cannot hold: {}.",
            &[&name, &not.join(", ")],
        ));
    }
    if !f.is_standard() && ui.button(tr("Reset the machine files")).clicked() {
        *f = FileSettings::default();
    }
}

/// The Machine settings window: the sew times of the machine of the design,
/// and the trims of its DST and TAP files.
pub fn sew_time_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_sew_times {
        return;
    }
    let mut open = true;
    let machine = st
        .doc
        .design()
        .machine
        .as_deref()
        .and_then(|m| st.machines.get(m))
        .cloned();
    let mut s = st.settings.clone();
    let mut file = machine.as_ref().map(|m| (m.id.clone(), m.file.clone()));
    let unfold = st.unfold_machine_files.take();
    crate::dock::docked(
        crate::kit::Window::new(tr("Machine Settings")).id(egui::Id::new("Machine Settings")),
        ctx,
        egui::Id::new("Machine Settings"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .show(ctx, |ui| {
        // With the machine files open, the window is taller than a small
        // screen.
        let height = (ui.ctx().content_rect().height() - 90.0).max(200.0);
        egui::ScrollArea::vertical()
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                let Some(m) = machine else {
                    ui.label(tr("Select a machine for the design first (Hoop > Machine and Hoop)."));
                    return;
                };
                ui.label(crate::i18n::fill(
            "Times for {}. The sew time on the worksheet and in Design info, and the run time of a quote, use them.",
            &[&m.name],
        ));
                let mut t = s.sew_times.get(&m.id).copied().unwrap_or_else(|| m.sew_times());
                egui::Grid::new("sew_times")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(tr("Speed"));
                        ui.add(
                            crate::workspace::drag(&mut t.stitches_per_minute)
                                .range(50..=2000)
                                .clamp_existing_to_range(false)
                                .suffix(" stitches/min"),
                        );
                        ui.end_row();
                        for (label, v, help) in [
                            (
                                tr("Color change"),
                                &mut t.color_change_s,
                                tr("Time to change the thread. A multi-needle machine needs only a few seconds."),
                            ),
                            (tr("Trim"), &mut t.trim_s, tr("Time for one trim.")),
                            (
                                tr("Stop"),
                                &mut t.stop_s,
                                tr("Time for a stop, for example to put on appliqué fabric."),
                            ),
                        ] {
                            ui.label(label).on_hover_text(help);
                            ui.add(
                                crate::workspace::drag(v)
                                    .range(0.0..=600.0)
                                    .clamp_existing_to_range(false)
                                    .speed(0.5)
                                    .suffix(" s"),
                            );
                            ui.end_row();
                        }
                        // The run time of an order (Output > Quote, ADR 0064).
                        ui.label(tr("Heads"))
                            .on_hover_text(tr("The pieces that the machine sews at a time."));
                        ui.add(
                            crate::workspace::drag(&mut t.heads)
                                .range(1..=emb_model::machine::MAX_HEADS)
                                .clamp_existing_to_range(false),
                        );
                        ui.end_row();
                        for (label, v, help) in [
                            (
                                tr("Hoop one piece"),
                                &mut t.hoop_s,
                                tr("Time to hoop one piece, and to take it out of the hoop after it sews."),
                            ),
                            (
                                tr("Frame change"),
                                &mut t.frame_change_s,
                                tr("Time to take the hoops off the machine and put the next hoops on."),
                            ),
                        ] {
                            ui.label(label).on_hover_text(help);
                            ui.add(
                                crate::workspace::drag(v)
                                    .range(0.0..=3600.0)
                                    .clamp_existing_to_range(false)
                                    .speed(0.5)
                                    .suffix(" s"),
                            );
                            ui.end_row();
                        }
                    });
                ui.checkbox(
                    &mut t.hoop_while_sewing,
                    tr("Hoop the next pieces while the machine sews"),
                )
                .on_hover_text(tr(
                    "You have a second set of hoops. The run time of an order uses this.",
                ));
                ui.horizontal(|ui| {
                    ui.label(tr("Bobbin thread on the back"));
                    bobbin_share_ui(
                        ui,
                        &mut s.bobbin_shares.machines,
                        &m.id,
                        emb_model::thread_use::BOBBIN_SHARE,
                    );
                });
                if t != m.sew_times() {
                    s.sew_times.insert(m.id.clone(), t);
                } else {
                    s.sew_times.remove(&m.id);
                }
                if s.sew_times.contains_key(&m.id) && ui.button(tr("Reset the times to the machine defaults")).clicked()
                {
                    s.sew_times.remove(&m.id);
                }
                ui.separator();
                ui.strong(tr("Trims in DST and TAP files"));
                ui.label(tr(
                    "These formats have no trim code: a few short jumps tell the machine to cut the thread. \
                 Change them only if your machine does not cut, or cuts too often.",
                ));
                let base = machine_with(&m, &BTreeMap::new());
                let mut t = s.trims.get(&m.id).copied().unwrap_or_default();
                let mut jumps = t.jumps.or(base.trim_jumps).unwrap_or(3);
                let mut jump_mm = t.jump_mm.or(base.trim_jump_mm).unwrap_or(0.4);
                egui::Grid::new("trims")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(tr("Jumps for a trim"));
                        if ui
                            .add(
                                crate::workspace::drag(&mut jumps)
                                    .range(emb_model::machine::TRIM_JUMPS_RANGE)
                                    .clamp_existing_to_range(false),
                            )
                            .changed()
                        {
                            t.jumps = Some(jumps);
                        }
                        ui.end_row();
                        ui.label(tr("Length of each jump"));
                        if ui
                            .add(
                                crate::workspace::drag(&mut jump_mm)
                                    .range(emb_model::machine::TRIM_JUMP_MM_RANGE)
                                    .clamp_existing_to_range(false)
                                    .speed(0.1)
                                    .fixed_decimals(1)
                                    .length(),
                            )
                            .changed()
                        {
                            t.jump_mm = Some(jump_mm);
                        }
                        ui.end_row();
                    });
                if t == TrimSettings::default() {
                    s.trims.remove(&m.id);
                } else {
                    s.trims.insert(m.id.clone(), t);
                }
                if s.trims.contains_key(&m.id) && ui.button(tr("Reset the trims to the machine defaults")).clicked() {
                    s.trims.remove(&m.id);
                }
                ui.separator();
                let width = ui.available_width();
                egui::CollapsingHeader::new(egui::RichText::new(tr("Machine Files")).strong())
                    .id_salt("machine files")
                    .open(unfold)
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        if let Some((_, f)) = &mut file {
                            files_part(ui, &m, f);
                        }
                    });
            });
    });
    st.set_settings(s);
    if let Some((id, f)) = file {
        st.set_machine_file(&id, f);
    }
    if !open {
        st.show_sew_times = false;
    }
}

/// The length of the calibration line in mm: 100 mm, or 4 in when the
/// units of the program are inches (ADR 0187).
pub fn calibration_line_mm() -> f64 {
    crate::workspace::units().whole(100.0)
}

/// The screen calibration part of the Options window: a line that must be
/// 100 mm (or 4 in) long on the screen.
pub fn calibration_ui(ui: &mut egui::Ui, s: &mut Settings) {
    let units = crate::workspace::units();
    // Half the line on a phone, which is not wide enough for it.
    let room = f64::from(ui.available_width()) - 4.0;
    let mut line_mm = calibration_line_mm();
    if line_mm * crate::canvas::POINTS_PER_MM * s.screen_calibration > room {
        line_mm /= 2.0;
    }
    let line_text = units.fmt_trim(line_mm, 0);
    ui.strong(tr("Screen calibration"));
    ui.label(crate::i18n::fill(
        "Hold a ruler to the screen. Change the value until the line is {} long, or type the length you measure.",
        &[&line_text],
    ));
    let points = line_mm * crate::canvas::POINTS_PER_MM * s.screen_calibration;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(points as f32 + 2.0, 18.0), Sense::hover());
    let y = rect.center().y;
    let color = ui.visuals().text_color();
    let (a, b) = (rect.left() + 1.0, rect.left() + 1.0 + points as f32);
    ui.painter()
        .line_segment([egui::pos2(a, y), egui::pos2(b, y)], Stroke::new(2.0, color));
    for x in [a, b] {
        ui.painter().line_segment(
            [egui::pos2(x, y - 7.0), egui::pos2(x, y + 7.0)],
            Stroke::new(1.5, color),
        );
    }
    ui.painter().text(
        rect.center() - Vec2::new(0.0, 2.0),
        egui::Align2::CENTER_BOTTOM,
        line_text,
        egui::FontId::proportional(11.0),
        Color32::GRAY,
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Scale"));
        ui.add(
            crate::workspace::drag(&mut s.screen_calibration)
                .range(0.5..=2.0)
                .clamp_existing_to_range(false)
                .speed(0.002)
                .fixed_decimals(3),
        );
        // A measure of each line (the units change the line).
        let id = ui.id().with(("measured", units));
        let mut measured: f64 = ui.data_mut(|d| *d.get_temp_mut_or(id, line_mm));
        ui.label(tr("Measured"));
        ui.add(
            crate::workspace::drag(&mut measured)
                .range(20.0..=400.0)
                .clamp_existing_to_range(false)
                .length(),
        );
        ui.data_mut(|d| d.insert_temp(id, measured));
        if ui.button(tr("Apply")).clicked() {
            s.screen_calibration = calibrated(s.screen_calibration, measured, line_mm);
            ui.data_mut(|d| d.insert_temp(id, line_mm));
        }
        if ui.button(tr("Reset")).clicked() {
            s.screen_calibration = 1.0;
        }
    });
}

/// The new scale when the line of `line_mm` measures `measured` mm.
pub fn calibrated(scale: f64, measured: f64, line_mm: f64) -> f64 {
    (scale * line_mm / measured.max(1.0)).clamp(0.5, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn the_part_of_the_bobbin_changes_the_thread_use() {
        let mut h = crate::test_util::Harness::new();
        let id = h.st.doc.design().machine.clone().unwrap();
        let before = h.st.design_info();
        let mut s = h.st.settings.clone();
        s.bobbin_shares.machines.insert(id, 0.6);
        h.st.set_settings(s);
        let after = h.st.design_info();
        assert!(after.bobbin_mm > before.bobbin_mm && after.top_mm < before.top_mm);
        // The worksheet has the same numbers.
        let plan = h.st.plan_view().plan.clone();
        let d = crate::output::sheet_data(h.st.doc.design(), &plan.stitches, h.st.catalogs(), Vec::new());
        assert!((d.bobbin_mm - after.bobbin_mm).abs() < 1e-6);
    }

    #[test]
    fn sew_times_from_the_machine_or_the_user() {
        let mut h = Harness::new();
        let id = h.st.doc.design().machine.clone();
        let t = h.st.sew_times_of(id.as_deref()).unwrap();
        assert_eq!(t.stitches_per_minute, 800, "the Topaz 20 speed");
        let before = h.st.design_info().minutes.unwrap();
        let mut s = h.st.settings.clone();
        s.sew_times.insert(
            id.clone().unwrap(),
            SewTimes {
                stitches_per_minute: 400,
                ..t
            },
        );
        h.st.set_settings(s);
        assert_eq!(h.st.sew_times_of(id.as_deref()).unwrap().stitches_per_minute, 400);
        assert!(h.st.sew_times_of(None).is_none());
        // The info uses the user times at once; it is longer at half speed.
        assert!(h.st.design_info().minutes.unwrap() > before);
    }

    fn no_trims() -> FileSettings {
        FileSettings {
            no_trims: true,
            end_stop: true,
            ..Default::default()
        }
    }

    /// The settings of the machine files are in the plan of the canvas, the
    /// info, the time, the sheets and each file (ADR 0333).
    #[test]
    fn the_machine_files_are_right_in_each_output() {
        let mut h = Harness::new();
        h.st.doc
            .edit("Machine", |d| d.machine = Some("tajima_tmex_c1201".into()));
        let before = h.st.design_info();
        assert!(before.trims > 0);
        let old = h.st.design_send_files().unwrap()[0].bytes.clone();
        h.st.set_machine_file("tajima_tmex_c1201", no_trims());
        let info = h.st.design_info();
        assert_eq!((info.trims, info.stops), (0, before.stops + 1));
        assert!(h.st.export_report().trims == 0);
        let t = h.st.sew_times_of(Some("tajima_tmex_c1201")).unwrap();
        let less = (before.trims as f64 * t.trim_s - t.stop_s) / 60.0;
        assert!((before.minutes.unwrap() - info.minutes.unwrap() - less).abs() < 1e-6);
        let plan = h.st.plan_view().plan.clone();
        let sheet = crate::output::sheet_data(h.st.doc.design(), &plan.stitches, h.st.catalogs(), Vec::new());
        assert_eq!((sheet.trims, sheet.minutes), (0, info.minutes));
        // Send, email, Export and Output Design write the same file.
        let new = h.st.design_send_files().unwrap()[0].bytes.clone();
        assert_ne!(new, old);
        let records = |b: &[u8]| b[512..].to_vec();
        let mail = h.st.email_files().unwrap();
        let dst = mail.iter().find(|(n, _)| n.ends_with(".dst")).unwrap();
        assert_eq!(records(&dst.1), records(&new));
        let made = crate::output::make_files(
            h.st.doc.design(),
            &plan,
            h.st.catalogs(),
            &Default::default(),
            std::path::Path::new("x"),
            "x",
            crate::output::Project::Leave,
        )
        .unwrap();
        let file = made.iter().find(|(p, _)| p.extension().is_some_and(|e| e == "dst"));
        assert_eq!(records(file.unwrap().1.as_ref().unwrap()), records(&new));
        let folder = std::env::temp_dir().join(format!("emb-machine-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let p = folder.join("x.dst");
        h.st.export_to(&p, crate::export::Format::Dst).unwrap();
        assert_eq!(records(&std::fs::read(p).unwrap()), records(&new));
        std::fs::remove_dir_all(folder).ok();
        // A PES file of this machine has a note.
        let d = h.st.doc.design();
        assert_eq!(crate::export::format_notes(d, &h.st.machines, ["pes"]).len(), 2);
        assert!(crate::export::format_notes(d, &h.st.machines, ["dst"]).is_empty());
        // The standard settings give the file of before.
        h.st.set_machine_file("tajima_tmex_c1201", FileSettings::default());
        assert!(h.st.settings.machine_files.is_empty());
        assert_eq!(h.st.design_send_files().unwrap()[0].bytes[512..], old[512..]);
    }

    /// The plan of each open design follows, also after an undo to a state
    /// from before the change, and the design is not changed by it.
    #[test]
    fn a_change_of_the_machine_files_makes_all_plans_again() {
        let mut h = Harness::new();
        let id = "tajima_tmex_c1201";
        h.st.doc.edit("Machine", |d| d.machine = Some(id.into()));
        h.st.doc.mark_saved();
        let trims = |st: &mut AppState| st.plan_view().plan.stitches.trim_count();
        let n = trims(&mut h.st);
        h.st.doc.edit("Name", |d| d.name = "x".into());
        assert_eq!(trims(&mut h.st), n);
        h.st.set_machine_file(id, no_trims());
        assert_eq!(trims(&mut h.st), 0);
        h.st.doc.undo();
        assert_eq!(trims(&mut h.st), 0);
        assert!(!h.st.doc.is_modified());
        // The settings come back from the file of the settings.
        let text = serde_json::to_string(&h.st.settings).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.machine_files[id], no_trims());
        assert!(
            !serde_json::to_string(&Settings::default())
                .unwrap()
                .contains("machine_files")
        );
    }

    /// The settings of a machine of the user are in its profile and in the
    /// file that Export writes.
    #[test]
    fn a_machine_of_the_user_keeps_its_file_settings() {
        let mut h = Harness::new();
        let lib = h.st.machines.get("generic").unwrap().clone();
        let mine = crate::machine_list::copy_for_user(&lib);
        let id = h.st.save_user_machine(mine, None).unwrap();
        h.st.set_machine_file(&id, no_trims());
        assert!(h.st.settings.machine_files.is_empty() && h.st.user_machines_changed);
        assert_eq!(h.st.machines.get(&id).unwrap().file, no_trims());
        h.st.use_machine_files();
        assert_eq!(h.st.machines.get(&id).unwrap().file, no_trims());
        let text = h.st.export_machine_text(&id).unwrap();
        assert_eq!(h.st.import_machines_text(&text), Ok(1));
        let new = h.st.user_machines.machines.last().unwrap();
        assert!(new.id != id && new.file == no_trims());
        // A copy of a library machine has the settings that the user gave it.
        h.st.set_machine_file("generic", no_trims());
        let copy = crate::machine_list::copy_for_user(h.st.machines.get("generic").unwrap());
        assert_eq!(copy.file, no_trims());
    }

    #[test]
    fn calibration() {
        assert!((calibrated(1.0, 90.0, 100.0) - 100.0 / 90.0).abs() < 1e-12);
        assert_eq!(calibrated(1.0, 10.0, 100.0), 2.0);
        // The line is 4 in when the units are inches, and a measure in
        // inches makes the same scale.
        assert_eq!(calibration_line_mm(), 100.0);
        crate::workspace::set_units(crate::workspace::Units::Inch);
        let line = calibration_line_mm();
        crate::workspace::set_units(crate::workspace::Units::Mm);
        assert!((line - 101.6).abs() < 1e-9);
        let measured = crate::workspace::parse_length("3.9 in", crate::workspace::Units::Mm).unwrap();
        assert!((calibrated(1.0, measured, line) - 4.0 / 3.9).abs() < 1e-12);
        crate::canvas::set_calibration(1.25);
        let v = crate::canvas::CanvasView::default();
        assert!((v.scale() - 1.25 * crate::canvas::POINTS_PER_MM).abs() < 1e-12);
        crate::canvas::set_calibration(1.0);
    }

    /// With the machine files open, the window is not taller than a small
    /// screen.
    #[test]
    fn machine_settings_fit_a_small_screen() {
        let mut h = Harness::new();
        h.st.doc.edit("Machine", |d| d.machine = Some("tajima".into()));
        h.st.show_sew_times = true;
        h.st.unfold_machine_files = Some(true);
        let size = egui::vec2(1024.0, 600.0);
        let st = &mut h.st;
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(10.0),
                ..Default::default()
            };
            let mut out = h.ctx.run_ui(input, |ui| sew_time_window(&ui.ctx().clone(), st));
            out.textures_delta.clear();
        }
        let r = h
            .ctx
            .memory(|m| m.area_rect(egui::Id::new("Machine Settings")))
            .unwrap();
        assert!(r.height() > 300.0 && r.height() <= size.y, "{r:?}");
    }

    #[test]
    fn windows_draw() {
        let mut h = Harness::new();
        h.st.show_sew_times = true;
        h.st.unfold_machine_files = Some(true);
        let before = h.st.settings.clone();
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(Default::default(), |ui| {
            sew_time_window(&ui.ctx().clone(), st);
            let mut s = st.settings.clone();
            calibration_ui(ui, &mut s);
        });
        out.textures_delta.clear();
        assert!(h.st.show_sew_times);
        assert!(h.st.settings == before, "drawing the window changes nothing");
    }
}
