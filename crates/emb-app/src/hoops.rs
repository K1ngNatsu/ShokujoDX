//! Hoop placement (P7 Milestone 1, ADR 0032): the hoop angle, manual
//! placement or auto centering, auto hoop, My hoops (the hoops that the
//! user has, and their own hoops), auto start and end of the design, and
//! the hoop template.

use std::path::PathBuf;

use eframe::egui;
use emb_geom::Point;
use emb_model::{Anchor, HoopCatalog, HoopPreset, HoopSelection, HoopShape, MergeKey, Rotation};

use crate::app::AppState;
use crate::file::Notice;

/// The width and the height of the design in the frame of its hoop (with
/// the design rotation and the hoop angle), or `None` for an empty design.
fn size_in_hoop(d: &emb_model::Design) -> Option<(f64, f64)> {
    let e = d.extents()?;
    let out = d.output_transform();
    let corners = [e.min, e.max, Point::new(e.min.x, e.max.y), Point::new(e.max.x, e.min.y)];
    emb_geom::BBox::from_points(corners.map(|p| out.apply(p))).map(|b| (b.width(), b.height()))
}
use crate::i18n::tr;

/// The step of the Turn hoop buttons, in degrees.
pub const HOOP_STEP_DEG: f64 = 15.0;

/// The user's own hoops: `hoops.toml` next to the settings file.
pub fn user_hoops_path() -> Option<PathBuf> {
    crate::workspace::settings_path()?
        .parent()
        .map(|d| d.join("hoops.toml"))
}

/// The state of the My hoops and Hoop options windows.
#[derive(Debug, Clone, Default)]
pub struct HoopWindows {
    pub my_hoops: bool,
    pub options: bool,
    /// The hoop in the form of the My hoops window, and the id of the user
    /// hoop that it changes (`None`: a new hoop).
    pub form: Option<(HoopPreset, Option<String>)>,
    pub form_error: Option<String>,
}

/// The places on the design box that a start or end point can use, with
/// their names.
pub(crate) const BOX_PLACES: [((f64, f64), &str); 9] = [
    ((0.0, 0.0), "Top left"),
    ((0.5, 0.0), "Top"),
    ((1.0, 0.0), "Top right"),
    ((0.0, 0.5), "Left"),
    ((0.5, 0.5), "Center of the design"),
    ((1.0, 0.5), "Right"),
    ((0.0, 1.0), "Bottom left"),
    ((0.5, 1.0), "Bottom"),
    ((1.0, 1.0), "Bottom right"),
];

fn anchor_name(a: Option<Anchor>) -> String {
    match a {
        None => tr("Off").into(),
        Some(Anchor::HoopCenter) => tr("Hoop center").into(),
        Some(Anchor::Point { .. }) => tr("A point").into(),
        Some(Anchor::DesignBox { x, y }) => BOX_PLACES
            .iter()
            .find(|((px, py), _)| *px == x && *py == y)
            .map_or_else(|| tr("A place on the design").into(), |(_, n)| tr(n).to_string()),
    }
}

/// A new hoop for the form.
pub(crate) fn blank_hoop() -> HoopPreset {
    HoopPreset {
        id: String::new(),
        name: tr("My hoop").into(),
        brand: None,
        width_mm: 150.0,
        height_mm: 150.0,
        shape: HoopShape::Rectangle,
        corner_radius_mm: None,
        max_stitch_length_mm: None,
        positions: Vec::new(),
        cap: false,
    }
}

impl AppState {
    /// Adds the user's own hoops to the hoop list.
    pub fn add_user_hoops(&mut self, user: HoopCatalog) {
        for h in &user.hoops {
            if self.hoops.get(&h.id).is_none() {
                self.hoops.hoops.push(h.clone());
            }
        }
        self.user_hoops = user;
    }

    /// The hoops of the Hoop list on the Hoop tab, in groups with their
    /// headings: the user's favorite hoops (My Hoops), the hoops of the
    /// machine of the design (in the order of the machine), then the other
    /// hoops. Empty groups are not in the list.
    pub fn hoop_menu(&self) -> Vec<(&'static str, Vec<&HoopPreset>)> {
        let mine = &self.settings.my_hoops;
        let machine: Vec<String> = self
            .doc
            .design()
            .machine
            .as_deref()
            .and_then(|m| self.machines.get(m))
            .map(|m| m.hoops.clone())
            .unwrap_or_default();
        let favorites: Vec<&HoopPreset> = self.hoops.hoops.iter().filter(|h| mine.contains(&h.id)).collect();
        let of_machine: Vec<&HoopPreset> = machine
            .iter()
            .filter(|id| !mine.contains(id))
            .filter_map(|id| self.hoops.get(id))
            .collect();
        let others: Vec<&HoopPreset> = self
            .hoops
            .hoops
            .iter()
            .filter(|h| !mine.contains(&h.id) && !machine.contains(&h.id))
            .collect();
        [
            (tr("My Hoops"), favorites),
            (tr("Hoops of this machine"), of_machine),
            (tr("Other hoops"), others),
        ]
        .into_iter()
        .filter(|(_, list)| !list.is_empty())
        .collect()
    }

    /// Returns `true` if the hoop goes on the machine of the design: it is
    /// in the list of the machine, or it is one of the user's own hoops.
    pub fn hoop_fits_machine(&self, hoop: &str) -> bool {
        let machine = self.doc.design().machine.as_deref().and_then(|m| self.machines.get(m));
        machine.is_none_or(|m| m.hoops.iter().any(|h| h == hoop)) || self.user_hoops.get(hoop).is_some()
    }

    /// The hoop that the design needs on the machine `machine`: `None` when
    /// its hoop goes on that machine (in the list of the machine, or one of
    /// the user's hoops) or it is in open field. Else the smallest hoop of
    /// the machine that holds the design, or the largest if none holds it;
    /// the first hoop for an empty design. A flat hoop stays a flat hoop and
    /// a cap frame a cap frame, and a hoop of more than one position is not
    /// taken.
    pub fn hoop_for_machine(&self, machine: &str) -> Option<String> {
        let m = self.machines.get(machine)?;
        let d = self.doc.design();
        let HoopSelection::Preset { id } = &d.hoop.selection else {
            return None;
        };
        if m.hoops.iter().any(|h| h == id) || self.user_hoops.get(id).is_some() {
            return None;
        }
        let cap = self.hoops.get(id).is_some_and(|h| h.cap);
        let all: Vec<&HoopPreset> = m.hoops.iter().filter_map(|h| self.hoops.get(h)).collect();
        let same: Vec<&HoopPreset> = all
            .iter()
            .copied()
            .filter(|h| h.cap == cap && h.positions.is_empty())
            .collect();
        let list = if same.is_empty() { all } else { same };
        let area = |h: &&HoopPreset| h.width_mm * h.height_mm;
        let pick = match size_in_hoop(d) {
            Some((w, h)) => list
                .iter()
                .filter(|p| p.fits(w, h, self.margin_mm))
                .min_by(|a, b| area(a).total_cmp(&area(b)))
                .or_else(|| list.iter().max_by(|a, b| area(a).total_cmp(&area(b)))),
            None => list.first(),
        };
        pick.map(|h| h.id.clone())
    }

    /// Turns the hoop by `delta` degrees (clockwise on the screen).
    pub fn turn_hoop(&mut self, delta: f64) {
        let a = self.doc.design().hoop.angle_deg + delta;
        self.set_hoop_angle(a, None);
    }

    /// Sets the hoop angle, from −180° to 180°. With `key`, one drag is one
    /// undo step. The design turns with the hoop if the settings say so
    /// (ADR 0243).
    pub fn set_hoop_angle(&mut self, deg: f64, key: Option<MergeKey>) {
        let mut a = deg.rem_euclid(360.0);
        if a > 180.0 {
            a -= 360.0;
        }
        let a = (a * 10.0).round() / 10.0;
        let with_design = self.settings.hoop_turns_design;
        let turn = |d: &mut emb_model::Design| d.turn_hoop(a, with_design);
        match key {
            Some(k) => self.doc.edit_merged(tr("Turn hoop"), k, turn),
            None => self.doc.edit(tr("Turn hoop"), turn),
        }
        self.message = crate::i18n::fill("Hoop angle {}°", &[&a]);
    }

    /// The hoops that Auto hoop can choose: My hoops, else the hoops of the
    /// machine, else all hoops. Not multi-position hoops: one machine file
    /// sews in one position (they are for Hoop > Auto Layout).
    pub(crate) fn auto_hoop_candidates(&self) -> Vec<&HoopPreset> {
        let single = |h: &&HoopPreset| h.positions.is_empty();
        let mine: Vec<&HoopPreset> = self
            .settings
            .my_hoops
            .iter()
            .filter_map(|id| self.hoops.get(id))
            .filter(single)
            .collect();
        if !mine.is_empty() {
            return mine;
        }
        let machine = self.doc.design().machine.as_deref().and_then(|m| self.machines.get(m));
        let of_machine: Vec<&HoopPreset> = machine
            .map(|m| {
                m.hoops
                    .iter()
                    .filter_map(|id| self.hoops.get(id))
                    .filter(single)
                    .collect()
            })
            .unwrap_or_default();
        if !of_machine.is_empty() {
            return of_machine;
        }
        self.hoops.hoops.iter().filter(single).collect()
    }

    /// Selects the smallest hoop that the design fits (inside the safety
    /// margin), with the hoop center at the center of the design. If the
    /// design fits a smaller hoop when it turns 90°, it turns.
    pub fn auto_hoop(&mut self) {
        let d = self.doc.design();
        let Some(e) = d.extents() else {
            self.message = tr("The design is empty.").into();
            return;
        };
        // The size of the design in the hoop frame, for a design rotation.
        let size = |r: Rotation| {
            let mut t = d.clone();
            t.rotation = r;
            t.hoop.center = e.center();
            let out = t.output_transform();
            let corners = [e.min, e.max, Point::new(e.min.x, e.max.y), Point::new(e.max.x, e.min.y)];
            emb_geom::BBox::from_points(corners.map(|p| out.apply(p))).map_or((0.0, 0.0), |b| (b.width(), b.height()))
        };
        // The rotation now, and the other way up (a quarter turn toward upright).
        let other = match d.rotation {
            Rotation::Deg0 => Rotation::Deg90,
            Rotation::Deg90 => Rotation::Deg0,
            Rotation::Deg180 => Rotation::Deg270,
            Rotation::Deg270 => Rotation::Deg180,
        };
        let turns = [d.rotation, other];
        let sizes = turns.map(size);
        let mut best: Option<(&HoopPreset, usize)> = None;
        for h in self.auto_hoop_candidates() {
            for (k, (w, ht)) in sizes.iter().enumerate() {
                if !h.fits(*w, *ht, self.margin_mm) {
                    continue;
                }
                let area = h.width_mm * h.height_mm;
                let better = best.is_none_or(|(b, bk)| {
                    let ba = b.width_mm * b.height_mm;
                    area < ba || (area == ba && k < bk)
                });
                if better {
                    best = Some((h, k));
                }
            }
        }
        let Some((hoop, k)) = best else {
            self.message = crate::i18n::fill(
                "The design ({}) is larger than all hoops that Auto hoop can use.",
                &[&crate::workspace::units().fmt_size(sizes[0].0, sizes[0].1, 0)],
            );
            return;
        };
        let (id, name) = (hoop.id.clone(), hoop.name.clone());
        let rotation = turns[k];
        self.doc.edit(tr("Auto Hoop"), |d| {
            d.hoop.selection = HoopSelection::Preset { id };
            d.hoop.center = e.center();
            d.rotation = rotation;
        });
        self.fit_requested = true;
        self.message = if k == 1 {
            crate::i18n::fill("Auto hoop: {}, with the design turned 90°", &[&name])
        } else {
            crate::i18n::fill("Auto hoop: {}", &[&name])
        };
    }

    /// Sets the start or the end point of the design.
    pub fn set_start_end(&mut self, end: bool, a: Option<Anchor>) {
        self.doc.edit(if end { "Auto end" } else { "Auto start" }, |d| {
            if end {
                d.start_end.end = a;
            } else {
                d.start_end.start = a;
            }
        });
    }

    /// The sheets of the hoop template. `None` in open-field mode.
    pub fn hoop_template_pages(&mut self) -> Option<Vec<emb_render::page::Page>> {
        let d = self.doc.design();
        let HoopSelection::Preset { id } = &d.hoop.selection else {
            return None;
        };
        let hoop = self.hoops.get(id)?.clone();
        let name = d.name.clone();
        let rings = |margin: f64| -> Vec<Vec<Point>> {
            hoop.outline(Point::ZERO, margin)
                .map(|p| p.flatten(0.2).into_iter().map(|pl| pl.points).collect())
                .unwrap_or_default()
        };
        let plan = self.plan_view().plan.clone();
        let spans = plan.spans.iter().map(|s| (s.object, s.records.clone()));
        let marks = emb_render::strand::marks(self.doc.design(), spans);
        let segments = emb_render::strand::segments_with_cords(&plan.stitches, &marks);
        let spec = emb_render::template::TemplateSpec {
            name,
            hoop_name: format!(
                "{} ({})",
                hoop.name,
                crate::workspace::units().fmt_size_plain(hoop.width_mm, hoop.height_mm)
            ),
            field: rings(0.0),
            safe: rings(self.margin_mm),
            segments,
            paper: self.settings.output.paper,
        };
        Some(emb_render::template::hoop_template(&spec))
    }

    /// Saves the hoop template as a PDF file.
    pub fn hoop_template_dialog(&mut self) {
        let Some(pages) = self.hoop_template_pages() else {
            self.message = tr("Select a hoop first: the template shows the hoop field.").into();
            return;
        };
        let title = crate::i18n::fill("{} hoop template", &[&self.doc.design().name]);
        let Some(p) = crate::dialog::FileDialog::new()
            .set_title(tr("Print hoop template (PDF)"))
            .add_filter("PDF", &["pdf"])
            .set_directory(self.dialog_dir())
            .set_file_name(format!("{title}.pdf"))
            .save_file()
        else {
            return;
        };
        let mut pages = pages;
        self.report().stamp(&mut pages);
        let n = pages.len();
        match emb_geom::file::write(&p, emb_render::pdf::write(&pages, &title)) {
            Ok(()) => {
                self.message = crate::i18n::fill(
                    "Hoop template written to {} ({} sheet{}). Print it at 100 %.",
                    &[&(p.display()), &n, &(if n == 1 { "" } else { "s" })],
                )
            }
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot write file".into(),
                    lines: vec![p.display().to_string(), e.to_string()],
                })
            }
        }
    }

    /// Writes the user's own hoops to their file.
    pub(crate) fn save_user_hoops(&mut self) {
        // Tests do not write to the settings folder.
        if !self.save_settings {
            return;
        }
        let Some(p) = user_hoops_path() else { return };
        let text = format!(
            "# My hoops (Hoop > My Hoops). Each size is the sewable field in mm.\n\n{}",
            self.user_hoops.to_toml_string()
        );
        let r = p
            .parent()
            .map_or(Ok(()), emb_geom::fs::create_dir_all)
            .and_then(|_| emb_geom::file::write(&p, text));
        if let Err(e) = r {
            self.message = format!("{}: {e}", p.display());
        }
    }

    /// Adds or changes a hoop of the user. Returns the error if the hoop is not valid.
    pub fn save_user_hoop(&mut self, mut h: HoopPreset, replaces: Option<String>) -> Result<(), String> {
        if h.shape != HoopShape::RoundedRectangle {
            h.corner_radius_mm = None;
        }
        if h.shape == HoopShape::Circle {
            h.height_mm = h.width_mm;
        }
        h.name = h.name.trim().to_string();
        h.id = match &replaces {
            Some(id) => id.clone(),
            None => {
                let slug: String = h
                    .name
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let base = format!("my_{}", slug.trim_matches('_'));
                let mut id = base.clone();
                let mut n = 2;
                while self.hoops.get(&id).is_some() {
                    id = format!("{base}_{n}");
                    n += 1;
                }
                id
            }
        };
        let mut user = self.user_hoops.clone();
        match user.hoops.iter_mut().find(|u| u.id == h.id) {
            Some(u) => *u = h.clone(),
            None => user.hoops.push(h.clone()),
        }
        user.validate().map_err(|e| e.to_string())?;
        match self.hoops.hoops.iter_mut().find(|u| u.id == h.id) {
            Some(u) => *u = h.clone(),
            None => self.hoops.hoops.push(h.clone()),
        }
        self.user_hoops = user;
        // The checks of the design use the size of the hoop.
        self.info_cache = None;
        let mut s = self.settings.clone();
        if !s.my_hoops.contains(&h.id) {
            s.my_hoops.push(h.id.clone());
        }
        self.set_settings(s);
        self.save_user_hoops();
        self.message = crate::i18n::fill("Saved the hoop \"{}\"", &[&h.name]);
        Ok(())
    }

    /// Deletes a hoop of the user. A design that uses it shows no hoop. A
    /// hoop of one of the user's machines stays: the machine would not load
    /// at the next start (the review of 2026-12-21).
    pub fn delete_user_hoop(&mut self, id: &str) {
        let uses = |m: &&emb_model::MachineProfile| m.hoops.iter().any(|h| h == id);
        if let Some(m) = self.user_machines.machines.iter().find(uses) {
            self.message = crate::i18n::fill(
                "Your machine {} uses this hoop. Take the hoop out of the machine first (Hoop > My Machines).",
                &[&m.name],
            );
            return;
        }
        self.user_hoops.hoops.retain(|h| h.id != id);
        self.hoops.hoops.retain(|h| h.id != id);
        self.info_cache = None;
        let mut s = self.settings.clone();
        s.my_hoops.retain(|h| h != id);
        self.set_settings(s);
        self.save_user_hoops();
    }

    /// Adds the hoop to My hoops, or takes it out.
    pub fn toggle_my_hoop(&mut self, id: &str) {
        let mut s = self.settings.clone();
        if let Some(i) = s.my_hoops.iter().position(|h| h == id) {
            s.my_hoops.remove(i);
        } else {
            s.my_hoops.push(id.to_string());
        }
        self.set_settings(s);
    }
}

/// The My hoops and Hoop options windows.
pub fn windows(ctx: &egui::Context, st: &mut AppState) {
    my_hoops_window(ctx, st);
    options_window(ctx, st);
}

fn shape_name(s: HoopShape) -> &'static str {
    match s {
        HoopShape::Rectangle => tr("Rectangle"),
        HoopShape::RoundedRectangle => tr("Rounded rectangle"),
        HoopShape::Oval => tr("Oval"),
        HoopShape::Circle => tr("Circle"),
    }
}

fn my_hoops_window(ctx: &egui::Context, st: &mut AppState) {
    let mut open = st.hoop_windows.my_hoops;
    if !open {
        return;
    }
    let mut toggle: Option<String> = None;
    let mut edit: Option<HoopPreset> = None;
    let mut delete: Option<String> = None;
    crate::dock::docked(
        crate::kit::Window::new(tr("My Hoops")).id(egui::Id::new("My Hoops")),
        ctx,
        egui::Id::new("My Hoops"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(true)
    .default_width(520.0)
    .show(ctx, |ui| {
        ui.label(tr(
            "Mark the hoops that you have. Auto hoop and the hoop list use them first.",
        ));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            if crate::kit::on_phone(ctx) {
                // A name, and what the columns say in a line under it.
                for h in &st.hoops.hoops {
                    let mut mine = st.settings.my_hoops.contains(&h.id);
                    if ui.checkbox(&mut mine, &h.name).changed() {
                        toggle = Some(h.id.clone());
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(24.0);
                        let size = crate::workspace::units().fmt_size_plain(h.width_mm, h.height_mm);
                        ui.weak(format!("{size} · {}", shape_name(h.shape)));
                        if st.user_hoops.get(&h.id).is_some() {
                            if ui.small_button(tr("Edit")).clicked() {
                                edit = Some(h.clone());
                            }
                            if ui.small_button(tr("Delete")).clicked() {
                                delete = Some(h.id.clone());
                            }
                        }
                    });
                }
                return;
            }
            egui::Grid::new("my_hoops").striped(true).num_columns(6).show(ui, |ui| {
                ui.strong(tr("I have it"));
                ui.strong(tr("Hoop"));
                ui.strong(tr("Field"));
                ui.strong(tr("Shape"));
                ui.end_row();
                for h in &st.hoops.hoops {
                    let mut mine = st.settings.my_hoops.contains(&h.id);
                    if ui.checkbox(&mut mine, "").changed() {
                        toggle = Some(h.id.clone());
                    }
                    ui.label(&h.name);
                    ui.label(crate::workspace::units().fmt_size_plain(h.width_mm, h.height_mm));
                    ui.label(shape_name(h.shape));
                    if st.user_hoops.get(&h.id).is_some() {
                        crate::kit::row(ui, |ui| {
                            if ui.small_button(tr("Edit")).clicked() {
                                edit = Some(h.clone());
                            }
                            if ui.small_button(tr("Delete")).clicked() {
                                delete = Some(h.id.clone());
                            }
                        });
                    } else {
                        ui.weak(tr("Built in"));
                    }
                    ui.end_row();
                }
            });
        });
        ui.separator();
        if st.hoop_windows.form.is_none() && ui.button(tr("New hoop…")).clicked() {
            st.hoop_windows.form = Some((blank_hoop(), None));
            st.hoop_windows.form_error = None;
        }
        hoop_form(ui, st);
    });
    if let Some(id) = toggle {
        st.toggle_my_hoop(&id);
    }
    if let Some(h) = edit {
        let id = h.id.clone();
        st.hoop_windows.form = Some((h, Some(id)));
        st.hoop_windows.form_error = None;
    }
    if let Some(id) = delete {
        st.delete_user_hoop(&id);
    }
    st.hoop_windows.my_hoops = open;
}

/// The form that adds or changes a hoop of the user.
fn hoop_form(ui: &mut egui::Ui, st: &mut AppState) {
    let Some((mut h, replaces)) = st.hoop_windows.form.clone() else {
        return;
    };
    ui.strong(if replaces.is_some() {
        tr("Change hoop")
    } else {
        tr("New hoop")
    });
    ui.label(tr(
        "The size is the sewable field (where the needle can go), not the frame.",
    ));
    let units = st.settings.units;
    crate::kit::form(ui, egui::Grid::new("hoop_form").num_columns(2), |ui| {
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut h.name);
        ui.end_row();
        ui.label(tr("Shape"));
        egui::ComboBox::from_id_salt("hoop_shape")
            .selected_text(shape_name(h.shape))
            .show_ui(ui, |ui| {
                for s in [
                    HoopShape::Rectangle,
                    HoopShape::RoundedRectangle,
                    HoopShape::Oval,
                    HoopShape::Circle,
                ] {
                    ui.selectable_value(&mut h.shape, s, shape_name(s));
                }
            });
        ui.end_row();
        ui.label(if h.shape == HoopShape::Circle {
            tr("Diameter")
        } else {
            tr("Width")
        });
        crate::workspace::length_value(ui, &mut h.width_mm, units, 10.0, 2000.0);
        ui.end_row();
        if h.shape != HoopShape::Circle {
            ui.label(tr("Height"));
            crate::workspace::length_value(ui, &mut h.height_mm, units, 10.0, 2000.0);
            ui.end_row();
        }
        if h.shape == HoopShape::RoundedRectangle {
            let mut r = h.corner_radius_mm.unwrap_or(10.0);
            ui.label(tr("Corner radius"));
            crate::workspace::length_value(ui, &mut r, units, 0.5, 500.0);
            h.corner_radius_mm = Some(r);
            ui.end_row();
        }
    });
    // A multi-position hoop: the field of each position and its center from the hoop center.
    ui.label(tr("Positions (a multi-position hoop; none for a normal hoop):"));
    let mut remove = None;
    let phone = crate::kit::on_phone(ui.ctx());
    let names = [
        tr("Center right"),
        tr("Center down"),
        tr("Width"),
        tr("Height"),
        tr("Half turn"),
    ];
    if phone {
        for (i, p) in h.positions.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let values = [
                    (&mut p.x_mm, -1000.0),
                    (&mut p.y_mm, -1000.0),
                    (&mut p.width_mm, 10.0),
                    (&mut p.height_mm, 10.0),
                ];
                for (name, (v, least)) in names.iter().zip(values) {
                    ui.weak(*name);
                    crate::workspace::length_value(ui, v, units, least, if least < 0.0 { 1000.0 } else { 2000.0 });
                }
                ui.checkbox(&mut p.half_turn, names[4]);
                if ui.small_button(tr("Remove")).clicked() {
                    remove = Some(i);
                }
            });
        }
    }
    let rows = if phone { &mut [][..] } else { &mut h.positions[..] };
    egui::Grid::new("hoop_positions").num_columns(5).show(ui, |ui| {
        if !rows.is_empty() {
            for name in names {
                ui.weak(name);
            }
            ui.end_row();
        }
        for (i, p) in rows.iter_mut().enumerate() {
            crate::workspace::length_value(ui, &mut p.x_mm, units, -1000.0, 1000.0);
            crate::workspace::length_value(ui, &mut p.y_mm, units, -1000.0, 1000.0);
            crate::workspace::length_value(ui, &mut p.width_mm, units, 10.0, 2000.0);
            crate::workspace::length_value(ui, &mut p.height_mm, units, 10.0, 2000.0);
            ui.checkbox(&mut p.half_turn, "").on_hover_text(tr(
                "The hoop goes on the machine turned by half a turn in this position. The machine file of the \
                 position is turned too, so its stitches land at the right place.",
            ));
            if ui.small_button(tr("Remove")).clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        h.positions.remove(i);
    }
    let (mut add, mut add_turned) = (false, false);
    crate::kit::row(ui, |ui| {
        add = ui.button(tr("Add position")).clicked();
        add_turned = ui
            .add_enabled(!h.positions.is_empty(), egui::Button::new(tr("Add turned position")))
            .on_hover_text(tr(
                "Adds the place of the last position after half a turn of the hoop: on the other side of the middle, \
                 with Half turn on.",
            ))
            .on_disabled_hover_text(tr("Add a position first."))
            .clicked();
    });
    if add_turned && let Some(p) = h.positions.last() {
        h.positions.push(p.turned());
    }
    if add {
        let next = h.positions.last().copied().map_or(
            emb_model::HoopPosition {
                x_mm: 0.0,
                y_mm: 0.0,
                width_mm: h.width_mm,
                height_mm: h.height_mm,
                half_turn: false,
            },
            |p| emb_model::HoopPosition {
                x_mm: p.x_mm + p.width_mm / 2.0,
                ..p
            },
        );
        h.positions.push(next);
    }
    let mut close = false;
    crate::kit::row(ui, |ui| {
        if crate::kit::main_button(ui, true, tr("Save")).clicked() {
            match st.save_user_hoop(h.clone(), replaces.clone()) {
                Ok(()) => close = true,
                Err(e) => st.hoop_windows.form_error = Some(e),
            }
        }
        if crate::kit::button(ui, tr("Cancel")).clicked() {
            close = true;
        }
    });
    if let Some(e) = &st.hoop_windows.form_error {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    st.hoop_windows.form = if close { None } else { Some((h, replaces)) };
    if close {
        st.hoop_windows.form_error = None;
    }
}

fn options_window(ctx: &egui::Context, st: &mut AppState) {
    let mut open = st.hoop_windows.options;
    if !open {
        return;
    }
    crate::dock::docked(
        crate::kit::Window::new(tr("Hoop Options")).id(egui::Id::new("Hoop Options")),
        ctx,
        egui::Id::new("Hoop Options"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .show(ctx, |ui| {
        let d = st.doc.design();
        let (auto_center, angle, se, units) = (d.hoop.auto_center, d.hoop.angle_deg, d.start_end, st.settings.units);
        ui.strong(tr("Placement"));
        let mut ac = auto_center;
        ui.radio_value(&mut ac, false, tr("Manual: the hoop stays where you put it"));
        ui.radio_value(
            &mut ac,
            true,
            tr("Auto centering: the hoop center follows the center of the design"),
        );
        if ac != auto_center {
            st.doc.edit(tr("Hoop placement"), |d| d.hoop.auto_center = ac);
        }
        ui.checkbox(&mut st.show_hoop, tr("Show the hoop"));

        ui.add_space(6.0);
        ui.strong(tr("Hoop angle"));
        let mut with_design = st.settings.hoop_turns_design;
        if ui
            .checkbox(&mut with_design, tr("Turn the design with the hoop"))
            .on_hover_text(tr(
                "On: the design turns with the hoop and keeps its place in the hoop; the machine file does not change. Off: only the hoop turns, to fit a design on a slant; the machine file turns the stitches back.",
            ))
            .changed()
        {
            let mut s = st.settings.clone();
            s.hoop_turns_design = with_design;
            st.set_settings(s);
        }
        ui.label(if with_design {
            tr("The hoop and the design turn together. The picture behind the design does not turn.")
        } else {
            tr("Turn the hoop to fit a design on a slant. The machine file turns the stitches back.")
        });
        crate::kit::row(ui, |ui| {
            if ui.button(format!("⟲ {HOOP_STEP_DEG}°")).clicked() {
                st.turn_hoop(-HOOP_STEP_DEG);
            }
            let mut a = angle;
            let r = ui.add(
                crate::workspace::drag(&mut a)
                    .range(-180.0..=180.0)
                    .clamp_existing_to_range(false)
                    .speed(0.5)
                    .suffix("°"),
            );
            if r.changed() {
                st.set_hoop_angle(a, Some(MergeKey::new("hoop_angle")));
            }
            if r.drag_stopped() || r.lost_focus() {
                st.doc.end_merge();
            }
            if ui.button(format!("⟳ {HOOP_STEP_DEG}°")).clicked() {
                st.turn_hoop(HOOP_STEP_DEG);
            }
            if ui
                .add_enabled(angle != 0.0, egui::Button::new(tr("Straight")))
                .clicked()
            {
                st.set_hoop_angle(0.0, None);
            }
        });

        ui.add_space(6.0);
        ui.strong(tr("Auto start and end"));
        ui.label(tr(
            "The needle goes to the start point before the first stitch, and to the end point \
                 after the last trim. No stitch sews there.",
        ));
        ui.weak(tr(
            "VP3 files have no jumps: there the start point sets only where the first object \
                 starts, and the needle stays at the last stitch.",
        ));
        egui::Grid::new("start_end").num_columns(2).show(ui, |ui| {
            for (end, a) in [(false, se.start), (true, se.end)] {
                ui.label(if end { "End" } else { "Start" });
                crate::kit::row(ui, |ui| {
                    let mut pick: Option<Option<Anchor>> = None;
                    egui::ComboBox::from_id_salt(("start_end", end))
                        .selected_text(anchor_name(a))
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(a.is_none(), tr("Off")).clicked() {
                                pick = Some(None);
                            }
                            for ((x, y), name) in BOX_PLACES {
                                let v = Anchor::DesignBox { x, y };
                                if ui.selectable_label(a == Some(v), tr(name)).clicked() {
                                    pick = Some(Some(v));
                                }
                            }
                            if ui
                                .selectable_label(a == Some(Anchor::HoopCenter), tr("Hoop center"))
                                .clicked()
                            {
                                pick = Some(Some(Anchor::HoopCenter));
                            }
                            let is_point = matches!(a, Some(Anchor::Point { .. }));
                            if ui.selectable_label(is_point, tr("A point")).clicked() && !is_point {
                                let c = st.doc.design().hoop.center;
                                pick = Some(Some(Anchor::Point { point: c }));
                            }
                        });
                    // A point: its place from the hoop center, as the canvas
                    // shows it (the design rotation turns about the hoop center).
                    if let Some(Anchor::Point { point }) = a {
                        let d = st.doc.design();
                        let (c, rot) = (d.hoop.center, d.rotation_transform());
                        let v = rot.apply(point) - c;
                        let (mut x, mut y) = (v.x, v.y);
                        let rx = crate::workspace::length_value(ui, &mut x, units, -1000.0, 1000.0);
                        let ry = crate::workspace::length_value(ui, &mut y, units, -1000.0, 1000.0);
                        if rx.changed() || ry.changed() {
                            let inv = rot.inverse().unwrap_or(emb_geom::Transform::IDENTITY);
                            let p = Anchor::Point {
                                point: inv.apply(c + Point::new(x, y)),
                            };
                            let key = MergeKey::new(if end { "end_point" } else { "start_point" });
                            st.doc.edit_merged(tr("Auto start and end"), key, |d| {
                                if end {
                                    d.start_end.end = Some(p);
                                } else {
                                    d.start_end.start = Some(p);
                                }
                            });
                        }
                        ui.weak(tr("from the hoop center"));
                    }
                    if let Some(v) = pick {
                        st.set_start_end(end, v);
                    }
                });
                ui.end_row();
            }
        });
    });
    st.hoop_windows.options = open;
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};
    use emb_model::{ObjectKind, Rgb};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn the_hoop_list_shows_the_hoops_of_the_machine_first() {
        let mut h = Harness::new();
        let names = |h: &Harness| -> Vec<(String, Vec<String>)> {
            h.st.hoop_menu()
                .into_iter()
                .map(|(t, l)| (t.to_string(), l.iter().map(|x| x.id.clone()).collect()))
                .collect()
        };
        let machine = h.st.machines.get("husqvarna_topaz20").unwrap().hoops.clone();
        let groups = names(&h);
        assert_eq!(groups.len(), 2, "no favorites yet");
        assert_eq!(groups[0].1, machine, "in the order of the machine");
        assert!(groups[1].1.iter().all(|id| !machine.contains(id)));
        assert_eq!(groups[0].1.len() + groups[1].1.len(), h.st.hoops.hoops.len());
        // A favorite of the machine is only in My Hoops.
        h.st.settings.my_hoops = vec![machine[0].clone()];
        let groups = names(&h);
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].1, [machine[0].clone()]);
        assert_eq!(groups[1].1, machine[1..]);
    }

    fn add_box(h: &mut Harness, w: f64, ht: f64) {
        h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::from_center_size(Point::new(500.0, 40.0), w, ht)),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            );
        });
    }

    #[test]
    fn auto_hoop_takes_the_smallest_hoop_and_turns_the_design() {
        let mut h = Harness::empty();
        // The Topaz 20 has the 260 × 200 (200 mm across) and the 120 × 120 hoops.
        add_box(&mut h, 100.0, 80.0);
        h.st.auto_hoop();
        let d = h.st.doc.design();
        assert_eq!(
            d.hoop.selection,
            HoopSelection::Preset {
                id: "topaz20_splendid_square".into()
            }
        );
        assert_eq!(d.hoop.center, Point::new(500.0, 40.0));
        // 240 × 180 fits the 200 × 260 field only turned 90°.
        let mut h = Harness::empty();
        add_box(&mut h, 240.0, 180.0);
        h.st.auto_hoop();
        let d = h.st.doc.design();
        assert_eq!(
            d.hoop.selection,
            HoopSelection::Preset {
                id: "topaz20_crown".into()
            }
        );
        assert_eq!(d.rotation, Rotation::Deg90);
        // My hoops win over the hoops of the machine.
        let mut s = h.st.settings.clone();
        s.my_hoops = vec!["extra_large_360x200".into()];
        h.st.set_settings(s);
        h.st.auto_hoop();
        let d = h.st.doc.design();
        assert_eq!(
            d.hoop.selection,
            HoopSelection::Preset {
                id: "extra_large_360x200".into()
            }
        );
        assert_eq!(d.rotation, Rotation::Deg0, "{:?}", d.rotation);
        // Too large for all of them.
        let mut h = Harness::empty();
        add_box(&mut h, 400.0, 400.0);
        h.st.auto_hoop();
        assert!(h.st.message.contains("larger than all hoops"), "{}", h.st.message);
    }

    #[test]
    fn auto_hoop_leaves_out_multi_position_hoops() {
        let mut h = Harness::empty();
        add_box(&mut h, 100.0, 80.0);
        h.st.add_user_hoops(emb_model::HoopCatalog {
            hoops: vec![emb_cli::corpus::test_position_hoop()],
        });
        let mut s = h.st.settings.clone();
        s.my_hoops = vec![emb_cli::corpus::TEST_POSITION_HOOP.into(), "square_200x200".into()];
        h.st.set_settings(s);
        h.st.auto_hoop();
        assert_eq!(
            h.st.doc.design().hoop.selection,
            HoopSelection::Preset {
                id: "square_200x200".into()
            }
        );
    }

    #[test]
    fn the_back_mark_turns_with_the_hoop() {
        let mut h = Harness::empty();
        let c = h.st.doc.design().hoop.center;
        // Upright: the back of the machine is at the top of the view.
        let (back, dir) = h.st.hoop_back().unwrap();
        assert!(back.distance(c + Point::new(0.0, -130.0)) < 1e-9, "{back:?}");
        assert!(dir.distance(Point::new(0.0, -1.0)) < 1e-9);
        // The top of the design sews toward the back mark: the design point
        // in that direction is at the back of the hoop frame.
        h.st.set_hoop_angle(90.0, None);
        let (back, dir) = h.st.hoop_back().unwrap();
        assert!((back.distance(c) - 130.0).abs() < 1e-9);
        let q =
            h.st.doc
                .design()
                .output_transform()
                .apply(c + Point::new(dir.x, dir.y) * 50.0);
        assert!(q.distance(Point::new(0.0, -50.0)) < 1e-9, "{q:?}");
    }

    #[test]
    fn a_turned_hoop_checks_the_turned_field() {
        let mut h = Harness::empty();
        // The hoop turns alone (a design on a slant).
        h.st.settings.hoop_turns_design = false;
        add_box(&mut h, 250.0, 20.0);
        let id = h.st.doc.design().objects()[0].id;
        h.st.auto_hoop();
        assert!(!h.st.outside_margin(id));
        // At 45° the long box does not fit the hoop.
        h.st.set_hoop_angle(45.0, None);
        assert!(h.st.outside_margin(id));
        // Zoom to hoop shows all of the turned hoop.
        let b = h.st.hoop_box().unwrap();
        assert!(b.width() > 300.0 && b.height() > 300.0, "{b:?}");
        h.st.turn_hoop(-45.0);
        assert_eq!(h.st.doc.design().hoop.angle_deg, 0.0);
        // The angle stays from −180 to 180.
        h.st.set_hoop_angle(270.0, None);
        assert_eq!(h.st.doc.design().hoop.angle_deg, -90.0);
    }

    /// The design turns with the hoop (the owner's request of 2026-12-17,
    /// ADR 0243): on the canvas it turns, in the machine file it does not,
    /// and one undo puts both back.
    #[test]
    fn the_design_turns_with_the_hoop_by_default() {
        let mut h = Harness::empty();
        assert!(h.st.settings.hoop_turns_design);
        add_box(&mut h, 40.0, 20.0);
        h.st.auto_hoop();
        let machine = h.st.plan_view().plan.stitches.extents().unwrap();
        let on_canvas = h.st.doc.design().extents().unwrap();
        h.st.set_hoop_angle(30.0, None);
        let turned = h.st.plan_view().plan.stitches.extents().unwrap();
        assert!((turned.width() - machine.width()).abs() < 0.5, "{machine:?} {turned:?}");
        assert!(
            (turned.height() - machine.height()).abs() < 0.5,
            "{machine:?} {turned:?}"
        );
        let e = h.st.doc.design().extents().unwrap();
        // 40 × 20 mm turned 30°: 44.6 × 37.3 mm.
        assert!(
            e.height() > on_canvas.height() + 10.0,
            "the design turns on the canvas: {e:?}"
        );
        assert_eq!(h.st.doc.undo_label(), Some("Turn hoop"));
        h.st.undo();
        assert_eq!(h.st.doc.design().hoop.angle_deg, 0.0);
        assert_eq!(h.st.doc.design().extents(), Some(on_canvas));
    }

    #[test]
    fn the_stitches_on_the_canvas_follow_the_turned_hoop() {
        let mut h = Harness::empty();
        // The hoop turns alone (a design on a slant).
        h.st.settings.hoop_turns_design = false;
        add_box(&mut h, 40.0, 20.0);
        h.st.auto_hoop();
        let before = h.st.plan_view().segments.clone();
        h.st.set_hoop_angle(30.0, None);
        let plan = h.st.plan_view().plan.clone();
        // In the machine file the stitches are turned back by 30°.
        let ext = plan.stitches.extents().unwrap();
        assert!(ext.width() > 40.0 && ext.height() > 20.0, "{ext:?}");
        // On the canvas they stay where the objects are.
        let after = h.st.plan_view().segments.clone();
        let bbox = |s: &[(emb_render::Segment, egui::Color32)]| {
            BBox::from_points(s.iter().flat_map(|(g, _)| [g.a, g.b])).unwrap()
        };
        let (a, b) = (bbox(&before), bbox(&after));
        assert!(a.center().distance(b.center()) < 1.0, "{a:?} {b:?}");
        assert!((a.width() - b.width()).abs() < 1.0);
    }

    /// A hoop that does not go on a new machine changes to a hoop of the
    /// machine that holds the design (a Husqvarna hoop on a Tajima machine
    /// was on the worksheet of the multi-needle tutorial).
    #[test]
    fn a_new_machine_gets_a_hoop_that_goes_on_it() {
        let mut h = Harness::empty();
        h.st.start_on_machine("husqvarna_topaz20", None);
        let tajima = h.st.machines.get("tajima").unwrap().clone();
        assert_eq!(h.st.hoop_for_machine("tajima").as_ref(), tajima.hoops.first());
        add_box(&mut h, 75.0, 75.0);
        let id =
            h.st.hoop_for_machine("tajima")
                .expect("the hoop of the Topaz is not for the Tajima");
        assert!(tajima.hoops.contains(&id));
        let hoop = h.st.hoops.get(&id).unwrap();
        assert!(!hoop.cap && hoop.positions.is_empty(), "{id}");
        assert!(hoop.fits(75.0, 75.0, h.st.margin_mm), "{id}");
        // A smaller hoop of the machine does not hold the design.
        let area = hoop.width_mm * hoop.height_mm;
        for other in tajima.hoops.iter().filter_map(|x| h.st.hoops.get(x)) {
            if other.width_mm * other.height_mm < area && !other.cap && other.positions.is_empty() {
                assert!(!other.fits(75.0, 75.0, h.st.margin_mm), "{}", other.id);
            }
        }
        // A hoop of the machine and open field stay.
        h.st.doc
            .edit("Hoop", |d| d.hoop.selection = HoopSelection::Preset { id: id.clone() });
        assert_eq!(h.st.hoop_for_machine("tajima"), None);
        h.st.doc.edit("Hoop", |d| d.hoop.selection = HoopSelection::OpenField);
        assert_eq!(h.st.hoop_for_machine("tajima"), None);
        // A cap frame stays a cap frame.
        h.st.start_on_machine("tajima", Some("cap_360x75"));
        let cap = h.st.hoop_for_machine("happy");
        assert!(
            cap.is_none() || h.st.hoops.get(cap.as_deref().unwrap()).unwrap().cap,
            "{cap:?}"
        );
    }

    #[test]
    fn user_hoops_join_the_list_and_my_hoops() {
        let mut h = Harness::empty();
        let mut hoop = blank_hoop();
        hoop.name = "Magnetic 180".into();
        hoop.width_mm = 180.0;
        hoop.height_mm = 130.0;
        h.st.save_user_hoop(hoop, None).unwrap();
        let id = "my_magnetic_180";
        assert!(h.st.hoops.get(id).is_some());
        assert!(h.st.settings.my_hoops.contains(&id.to_string()));
        assert!(h.st.hoop_fits_machine(id));
        // A second hoop with the same name gets its own id.
        let mut again = blank_hoop();
        again.name = "Magnetic 180".into();
        h.st.save_user_hoop(again, None).unwrap();
        assert!(h.st.hoops.get("my_magnetic_180_2").is_some());
        // A bad size is refused.
        let mut bad = blank_hoop();
        bad.width_mm = 0.0;
        assert!(h.st.save_user_hoop(bad, None).is_err());
        // A multi-position hoop: positions inside the field are taken.
        let mut multi = blank_hoop();
        multi.name = "Two positions".into();
        multi.width_mm = 300.0;
        multi.positions = vec![
            emb_model::HoopPosition {
                x_mm: -75.0,
                y_mm: 0.0,
                width_mm: 150.0,
                height_mm: 150.0,
                half_turn: false,
            },
            emb_model::HoopPosition {
                x_mm: 75.0,
                y_mm: 0.0,
                width_mm: 150.0,
                height_mm: 150.0,
                half_turn: false,
            },
        ];
        h.st.save_user_hoop(multi.clone(), None).unwrap();
        assert_eq!(h.st.hoops.get("my_two_positions").unwrap().positions.len(), 2);
        multi.positions[1].x_mm = 100.0;
        assert!(h.st.save_user_hoop(multi, None).is_err());
        h.st.delete_user_hoop(id);
        assert!(h.st.hoops.get(id).is_none());
        assert!(!h.st.settings.my_hoops.contains(&id.to_string()));
    }

    #[test]
    fn the_template_has_the_hoop_at_full_size() {
        let mut h = Harness::empty();
        add_box(&mut h, 60.0, 40.0);
        h.st.auto_hoop();
        let pages = h.st.hoop_template_pages().unwrap();
        assert_eq!(pages.len(), 1);
        let has_stitches = pages[0]
            .ops
            .iter()
            .any(|o| matches!(o, emb_render::page::Op::Stitches { .. }));
        assert!(has_stitches);
    }

    #[test]
    fn the_windows_draw_and_do_not_change_the_design() {
        let mut h = Harness::new();
        h.st.doc.edit("Start", |d| {
            d.start_end.start = Some(Anchor::Point {
                point: Point::new(5.0, 5.0),
            });
            d.start_end.end = Some(Anchor::DESIGN_CENTER);
            d.hoop.angle_deg = 15.0;
        });
        h.st.hoop_windows.options = true;
        h.st.hoop_windows.my_hoops = true;
        h.st.hoop_windows.form = Some((blank_hoop(), None));
        let state = h.st.doc.state_id();
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| windows(ui.ctx(), &mut h.st));
            out.textures_delta.clear();
            h.frame(vec![]);
        }
        assert_eq!(h.st.doc.state_id(), state);
        assert!(h.st.hoop_windows.form.is_some());
    }
}
