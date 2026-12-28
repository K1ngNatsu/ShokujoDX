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
    crate::kit::row(ui, |ui| {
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
    crate::kit::row(ui, |ui| {
        ui.label(tr("Borer (test)")).on_hover_text(tip);
        let count = m.needle_count();
        let text = |n: Option<u8>| match n {
            Some(n) => crate::i18n::fill("Needle {}", &[&n]),
            None => tr("None").to_string(),
        };
        egui::ComboBox::from_id_salt("borer_needle")
            .selected_text(text(f.borer_needle))
            .show_ui(ui, |ui| {
                for n in std::iter::once(None).chain((1..=count).map(Some)) {
                    if ui.selectable_value(&mut f.borer_needle, n, text(n)).clicked() && n.is_some() {
                        // With a stop at each color change, the file never
                        // selects the needle bar of the borer.
                        f.color_stop = false;
                    }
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
            crate::kit::row(ui, |ui| {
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
                "The machine goes to the first stitch and stops, so that you can check the place. In a DST, TAP or EXP file a stop is one more entry in the needle sequence: see Hoop > Needles.",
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
            "For a machine with no trimmer: the file has no code to cut the thread, and you cut the threads by hand. Cut lines keep their trims, and there is a trim before the frame moves out. In a DST or TAP file, a long jump can still be a trim for the machine: see the number of jumps for a trim.",
        ));
        if f.no_trims {
            ui.indent("end_trim", |ui| {
                ui.checkbox(&mut f.end_trim, tr("But a trim at the end"));
            });
        }
    }
    if any(FilePart::ColorStop) {
        let r = ui
            .checkbox(&mut f.color_stop, tr("Stop at a color change (TBF, U01)"))
            .on_hover_text(tr(
                "The file has a stop in place of the code that changes the needle, and you change the thread. The program then gives the colors no needles, and the machine cannot use a borer.",
            ));
        if r.changed() && f.color_stop {
            (f.borer_needle, f.borer_offset_mm) = (None, 0.0);
        }
    }
    if any(FilePart::Speeds) {
        ui.checkbox(&mut f.no_speeds, tr("No codes for slow and fast (U01)"))
            .on_hover_text(tr(
                "For a machine that does not know these codes. Sew slowly then does nothing.",
            ));
    }
    if holds(FilePart::Borer) && m.needle_count() > 1 {
        borer_part(ui, m, f);
    }
    crate::kit::row(ui, |ui| {
        let tip = tr(
            "The program leaves out shorter stitches on a line: they can break the thread. Lock stitches get this length. Narrow satin and cut lines keep their shorter stitches.",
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
    let mut again = false;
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
                crate::kit::row(ui, |ui| {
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
                let files = egui::CollapsingHeader::new(egui::RichText::new(tr("Machine Files")).strong())
                    .id_salt("machine files")
                    .open(unfold)
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        if let Some((_, f)) = &mut file {
                            files_part(ui, &m, f);
                        }
                    });
                if unfold == Some(true) {
                    // The part that a link opens is under the others: go to it,
                    // until all of it is there.
                    files.header_response.scroll_to_me(Some(egui::Align::TOP));
                    again = files.openness < 1.0;
                }
            });
    });
    st.set_settings(s);
    if let Some((id, f)) = file {
        st.set_machine_file(&id, f);
    }
    if again {
        st.unfold_machine_files = unfold;
        ctx.request_repaint();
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
    use crate::canvas_options::{Check, Quiet};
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
        assert_eq!(
            crate::export::format_notes(d, &h.st.machines, ["pes"], &Default::default()).len(),
            2
        );
        assert!(crate::export::format_notes(d, &h.st.machines, ["dst"], &Default::default()).is_empty());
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
        // Not in machines.toml: 0.9.0 would show no machine of the user.
        assert_eq!(h.st.settings.machine_files[&id], no_trims());
        let keys = |text: &str| -> Vec<String> {
            let v: toml::Table = toml::from_str(text).unwrap();
            let list = v["machine"].as_array().unwrap();
            list.iter()
                .flat_map(|m| m.as_table().unwrap().keys().cloned())
                .collect()
        };
        let own = toml::to_string(&h.st.user_machines).unwrap();
        assert!(!keys(&own).contains(&"file".to_string()), "{own}");
        assert_eq!(h.st.machines.get(&id).unwrap().file, no_trims());
        h.st.use_machine_files();
        assert_eq!(h.st.machines.get(&id).unwrap().file, no_trims());
        let text = h.st.export_machine_text(&id).unwrap();
        assert!(!keys(&text).contains(&"file".to_string()) && text.contains("file_settings"));
        assert_eq!(h.st.import_machines_text(&text), Ok(1));
        let new = h.st.user_machines.machines.last().unwrap().id.clone();
        assert!(new != id && h.st.machines.get(&new).unwrap().file == no_trims());
        // An edit of the machine keeps them, and a delete takes them away.
        let edit = h.st.user_machines.get(&new).unwrap().clone();
        h.st.save_user_machine(edit, Some(&new)).unwrap();
        assert_eq!(h.st.machines.get(&new).unwrap().file, no_trims());
        h.st.delete_user_machine(&new);
        assert!(!h.st.settings.machine_files.contains_key(&new));
        // A machine with the settings in its own table (a file of a test
        // version) gives them to the settings of the program.
        let mut old = h.st.user_machines.clone();
        old.machines[0].id = "older".into();
        old.machines[0].file = no_trims();
        h.st.add_user_machines(old);
        h.st.use_machine_files();
        assert!(h.st.user_machines.machines[0].file.is_standard());
        assert_eq!(h.st.machines.get("older").unwrap().file, no_trims());
        // A copy of a library machine has the settings that the user gave it.
        h.st.set_machine_file("generic", no_trims());
        let copy = crate::machine_list::copy_for_user(h.st.machines.get("generic").unwrap());
        assert_eq!(copy.file, no_trims());
    }

    /// Each path that writes or sends machine files tells what the files do not
    /// have: here the cut lines of a borer that the machine does not have.
    #[test]
    fn each_output_path_gives_the_notes() {
        let (note, said) = notes_of_each_path("tajima", &["dst"], Quiet::new());
        assert_eq!(note.len(), 1, "{note:?}");
        for (path, text) in said {
            assert!(text.contains(&note[0]), "{path}: {text}");
        }
    }

    /// With each switch off, a danger (the cut lines that are not there) is
    /// on each path, and only the other notes go (ADR 0312).
    #[test]
    fn a_danger_is_on_each_output_path_with_the_switches_off() {
        let (all, said) = notes_of_each_path("generic_pes", &["pes"], Quiet::new());
        assert_eq!(all.len(), 2, "{all:?}");
        for (path, text) in said {
            assert!(all.iter().all(|n| text.contains(n)), "{path}: {text}");
        }
        let (danger, said) = notes_of_each_path("generic_pes", &["pes"], Check::ALL.into());
        assert_eq!(danger.len(), 1, "{danger:?}");
        let gone = all.iter().find(|n| **n != danger[0]).unwrap();
        for (path, text) in said {
            assert!(text.contains(&danger[0]), "{path}: {text}");
            assert!(!text.contains(gone), "{path}: {text}");
        }
    }

    /// The knife that leaves the hoop: with each switch off, Design Info has
    /// it in the folded list, and each file tells it, also with one hoop.
    #[test]
    fn a_knife_out_of_the_hoop_is_never_silent() {
        let mut h = Harness::empty();
        h.st.doc.edit("Design", |d| {
            d.machine = Some("tajima".into());
            d.hoop.selection = emb_model::HoopSelection::Preset {
                id: "medium_130x180".into(),
            };
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let at = d.hoop.center + emb_geom::Point::new(0.0, -80.0);
            let ring = |r: f64| emb_model::ObjectKind::Running {
                path: emb_geom::Path::ellipse(at, r, r),
                params: Default::default(),
            };
            d.add_object(t, ring(8.0));
            let hole = d.add_object(t, ring(3.0));
            d.make_borer(&[hole], 1.0);
        });
        let file = |mm: f64| FileSettings {
            borer_needle: Some(10),
            borer_offset_mm: mm,
            ..Default::default()
        };
        let knife = crate::export::knife_out();
        h.st.set_machine_file("tajima", file(0.0));
        assert!(!h.st.output_notes(["dst"]).contains(&knife));
        h.st.set_machine_file("tajima", file(12.0));
        let has = |v: &[crate::info::Issue]| v.iter().any(|i| i.check == Some(Check::BorerOut));
        assert!(has(&h.st.design_info().issues));
        let mut s = h.st.settings.clone();
        s.quiet_checks = Check::ALL.into();
        h.st.set_settings(s);
        let info = h.st.design_info();
        assert!(!has(&info.issues) && has(&info.quiet));
        // Send to USB, the email and the hoopings; the export window.
        assert!(h.st.output_notes(["dst"]).contains(&knife));
        assert!(h.st.export_report().warnings.iter().any(|w| w.text == knife));
        // The jobs.
        let dir = std::env::temp_dir().join(format!("emb-knife-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        h.st.queue_output_to(&dir, "all", false, true).unwrap();
        h.st.wait_jobs();
        let said = h.st.jobs.jobs.last().unwrap().lines.join(" ");
        let project = dir.join("in.embproj");
        std::fs::write(&project, emb_model::project::to_string(h.st.doc.design())).unwrap();
        let library = h.st.library_send_notes(&[project]);
        std::fs::remove_dir_all(&dir).ok();
        assert!(said.contains(&knife), "{said}");
        assert!(library.contains(&knife), "{library:?}");
    }

    /// The notes for the files `exts` of a design with a cut line of a borer
    /// and a thread out of the needle, and what each path that writes or sends
    /// files says of it, with the warnings `off`.
    fn notes_of_each_path(machine: &str, exts: &[&str], off: Quiet) -> (Vec<String>, Vec<(&'static str, String)>) {
        use crate::lettering::LetteringDialog;
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut h = Harness::empty();
        let mut s = h.st.settings.clone();
        s.quiet_checks = off;
        h.st.set_settings(s);
        let circle = |r: f64| emb_model::ObjectKind::Running {
            path: emb_geom::Path::ellipse(emb_geom::Point::ZERO, r, r),
            params: Default::default(),
        };
        h.st.add_lettering(LetteringDialog::new(
            emb_geom::Point::new(0.0, 20.0),
            "NAME",
            emb_model::FontRef::embroidery("Block Sans", ""),
            10.0,
        ));
        h.st.doc.edit("Design", |d| {
            d.machine = Some(machine.into());
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let line = d.add_object(t, circle(8.0));
            d.object_mut(line).unwrap().stitch_functions = vec![emb_model::StitchFunction::new(
                emb_model::StitchPlace::at(emb_geom::Point::new(8.0, 0.0)),
                emb_model::FunctionKind::NeedleOut,
            )];
            let hole = d.add_object(t, circle(3.0));
            d.make_borer(&[hole], 1.0);
        });
        let notes = h.st.output_notes(exts);
        let dir = std::env::temp_dir().join(format!("emb-notes-{}-{run}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let project = dir.join("in.embproj");
        std::fs::write(&project, emb_model::project::to_string(h.st.doc.design())).unwrap();
        // The lines of the last job.
        let lines = |st: &mut AppState| {
            st.wait_jobs();
            let j = st.jobs.jobs.last().unwrap();
            j.lines.join(" ")
        };
        let mut said: Vec<(&'static str, String)> = Vec::new();
        // Send to USB: the design, and designs of the library.
        let drive = crate::send::Drive {
            mount: dir.clone(),
            label: "STICK".into(),
            free: u64::MAX,
            total: u64::MAX,
        };
        let target = crate::send::SendTarget {
            label: "STICK".into(),
            mount: dir.clone(),
            folder: "usb".into(),
        };
        assert!(h.st.send_files_to(&target, &drive, None));
        said.push(("send", lines(&mut h.st)));
        assert!(h.st.send_files_to(&target, &drive, Some(std::slice::from_ref(&project))));
        said.push(("send from the library", lines(&mut h.st)));
        // Batch Output, and Output Design of all and of a part.
        let profile = crate::output::OutputProfile::default();
        h.st.queue_batch(vec![project.clone()], dir.join("batch"), profile, None);
        said.push(("batch", lines(&mut h.st)));
        let part = crate::parts::Part::Selection;
        let ids: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        h.st.selection.set_all(ids);
        h.st.queue_output_part(&dir.join("part"), "part", part).unwrap();
        said.push(("output of a part", lines(&mut h.st)));
        std::fs::create_dir_all(dir.join("out")).unwrap();
        h.st.queue_output_to(&dir.join("out"), "all", false, true).unwrap();
        said.push(("output", lines(&mut h.st)));
        // The email.
        h.st.make_email(&|_, _| true);
        said.push(("email", h.st.message.clone()));
        // Team Names.
        let text = h.st.doc.design().objects()[0].id;
        h.st.doc.edit("Names", |d| {
            let mut t = emb_model::TeamNames {
                columns: vec![emb_model::TeamColumn {
                    object: text,
                    title: "Name".into(),
                    max_width_mm: None,
                    shown_height_mm: None,
                    file_only: false,
                }],
                rows: Vec::new(),
            };
            t.import_text("Anna\nLee", false);
            d.team_names = Some(t);
        });
        h.st.notice = None;
        h.st.team_save_each(&dir.join("team")).unwrap();
        said.push((
            "team names",
            h.st.notice.take().map_or(String::new(), |n| n.lines.join(" ")),
        ));
        // An order of the kiosk: also of the locked one, which shows the notes
        // when it is open again (P32).
        let plain = h.st.doc.design().clone();
        let template = dir.join("eyelet.embproj");
        let mut with_hole = plain.clone();
        with_hole.team_names = None;
        emb_model::template::save(&emb_model::template::from_design(&with_hole, "Eyelet", true), &template).unwrap();
        h.st.open_kiosk();
        h.st.kiosk_template(&template);
        let c = &mut h.st.kiosk.as_mut().unwrap().choice;
        (c.text, c.height_mm) = ("Anna".into(), 12.0);
        // Each note one time, also after more orders.
        for _ in 0..2 {
            h.st.kiosk_order(&dir.join("orders")).unwrap();
        }
        let told = h.st.notice.take().map_or(Vec::new(), |n| n.lines);
        for l in &told {
            assert_eq!(told.iter().filter(|m| *m == l).count(), 1, "{l}");
        }
        said.push(("kiosk", told.join(" ")));
        h.st.close_kiosk();
        h.st.doc.edit("Back", |d| *d = plain);
        // Output Hoopings, also of a name sheet.
        h.st.team_window.open = false;
        h.st.doc.edit("Hoop", |d| {
            d.hoop.selection = emb_model::HoopSelection::Preset {
                id: "medium_130x180".into(),
            };
            let t = d.team_names.as_mut().unwrap();
            t.import_text("Mia\nNoah\nEmma\nLena\nOtto\nIda\nBen\nPaul\nMax\nTom\nEva\nZoe", false);
        });
        let source = h.st.doc.design().clone();
        h.st.team_layout().unwrap();
        assert!(h.st.doc.design().hooping.is_some(), "more than one hooping");
        h.st.run_output_hoopings(&dir.join("names"), "names", false);
        said.push(("name sheet", h.st.message.clone()));
        h.st.start_design(source);
        h.st.doc.edit("Hoopings", |d| {
            let one = emb_model::hooping::Hooping {
                center: emb_geom::Point::ZERO,
                turned: false,
                position: None,
            };
            d.hooping = Some(emb_model::hooping::HoopingLayout {
                hoop: "medium_130x180".into(),
                hoopings: vec![one],
                splits: Vec::new(),
                overlap_mm: 0.5,
                join_mm: 0.0,
                margin_mm: 0.0,
                marks: false,
            });
        });
        h.st.run_output_hoopings(&dir.join("hoopings"), "h", false);
        said.push(("hoopings", h.st.message.clone()));
        std::fs::remove_dir_all(&dir).ok();
        (notes, said)
    }

    /// The number of needles that the user set decides if the borer is there.
    #[test]
    fn the_needles_of_the_user_and_the_borer() {
        let mut h = Harness::new();
        h.st.doc.edit("Machine", |d| d.machine = Some("tajima".into()));
        let file = FileSettings {
            borer_needle: Some(10),
            ..Default::default()
        };
        h.st.set_machine_file("tajima", file);
        let bar = |st: &AppState| st.machines.get("tajima").unwrap().borer();
        assert_eq!(bar(&h.st), Some(10));
        for (count, borer) in [(Some(6), None), (None, Some(10))] {
            let mut s = h.st.settings.clone();
            let setup = emb_model::NeedleSetup {
                count,
                ..Default::default()
            };
            s.needles.insert("tajima".into(), setup);
            h.st.set_settings(s);
            assert_eq!((bar(&h.st), h.st.plan_options().borer), (borer, borer.is_some()));
        }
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
