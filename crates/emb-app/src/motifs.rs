//! The Motifs window (P5 Milestone 4): the motif library (built-in motifs
//! and the user's `.embmotif` files in the `motifs` folder next to the
//! settings file), use a motif for the selection, create a motif from the
//! selected objects, rename and delete the user's motifs.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Sense, Stroke, Vec2};
use emb_geom::Point;
use emb_model::motif::FILE_EXTENSION;
use emb_model::{ColumnPattern, FillParams, FillPattern, Motif, MotifRun, ObjectId, ObjectKind, SatinParams};

use crate::app::AppState;
use crate::i18n::tr;

#[derive(Debug, Clone, Default)]
pub struct MotifsWindow {
    pub open: bool,
    /// The selected motif (`None`: the first one).
    selected: Option<MotifKey>,
    /// The file that the first click on Delete named.
    asked: Option<PathBuf>,
    /// The name of a new motif, or the new name of the selected one.
    pub name: String,
    /// The motifs, and when their files were read (egui time): not read in
    /// each frame.
    list: Option<(f64, std::sync::Arc<MotifList>)>,
    /// The files of the user that do not show, for a note.
    unread: Vec<String>,
    /// The tool that places one motif.
    pub place: crate::motif_ui::PlaceMotif,
}

/// A motif of the list: its file, or its name for one of the program. (Not
/// its place: the list is read again, and it is sorted.)
type MotifKey = (Option<PathBuf>, String);

fn key_of((m, path): &(Motif, Option<PathBuf>)) -> MotifKey {
    let name = if path.is_some() { String::new() } else { m.name.clone() };
    (path.clone(), name)
}

/// Motifs, each with its file (a built-in motif has none).
type MotifList = Vec<(Motif, Option<PathBuf>)>;

/// The Motifs window reads the files again after this time, in seconds.
const REREAD_S: f64 = 2.0;

/// The folder of the user's motifs.
pub fn motifs_dir() -> Option<PathBuf> {
    crate::workspace::settings_path()?.parent().map(|d| d.join("motifs"))
}

/// The built-in motifs and the user's (with their files).
pub fn library() -> Vec<(Motif, Option<PathBuf>)> {
    let mut all: Vec<(Motif, Option<PathBuf>)> = emb_model::motif::builtin().into_iter().map(|m| (m, None)).collect();
    if let Some(dir) = motifs_dir() {
        // A file from another person must be in the limits (P31).
        let user = crate::user_items::list_in::<Motif>(&dir);
        all.extend(user.into_iter().map(|(m, p)| (m, Some(p))));
    }
    all
}

/// The motifs for a list: the files are not read in each frame.
pub fn cached(ctx: &egui::Context) -> std::sync::Arc<MotifList> {
    let now = ctx.input(|i| i.time);
    let id = egui::Id::new("motif library");
    if let Some((at, l)) = ctx.data(|d| d.get_temp::<(f64, std::sync::Arc<MotifList>)>(id))
        && (0.0..REREAD_S).contains(&(now - at))
    {
        return l;
    }
    let l = std::sync::Arc::new(library());
    ctx.data_mut(|d| d.insert_temp(id, (now, l.clone())));
    l
}

/// A file name from a motif name.
pub(crate) fn file_name(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{stem}.{FILE_EXTENSION}")
}

/// The motif of an object, if it uses one.
pub fn motif_of(k: &ObjectKind) -> Option<&Motif> {
    match k {
        ObjectKind::Running { params, .. } => params.motif.as_ref().map(|m| &m.motif),
        ObjectKind::Satin { params, .. } if matches!(params.pattern, ColumnPattern::Motif { .. }) => {
            params.motif.as_ref()
        }
        ObjectKind::Fill { params, .. } => match &params.pattern {
            FillPattern::Motif { motif, .. } => Some(motif),
            _ => None,
        },
        ObjectKind::Lettering(l) => match (&l.satin.pattern, &l.fill.pattern) {
            (ColumnPattern::Motif { .. }, _) => l.satin.motif.as_ref(),
            (_, FillPattern::Motif { motif, .. }) => Some(motif),
            _ => None,
        },
        _ => None,
    }
}

/// Uses the motif `m` for satin columns.
fn motif_columns(p: &mut SatinParams, m: &Motif) {
    if !matches!(p.pattern, ColumnPattern::Motif { .. }) {
        *p = SatinParams {
            pull_compensation_mm: p.pull_compensation_mm,
            ..SatinParams::with_pattern(ColumnPattern::Motif { aspect: 1.0 })
        };
    }
    p.motif = Some(m.clone());
}

/// Uses the motif `m` for a fill.
fn motif_fill(p: &mut FillParams, m: &Motif) {
    if let FillPattern::Motif { motif, .. } = &mut p.pattern {
        *motif = m.clone();
        return;
    }
    *p = p.with_pattern(FillPattern::Motif {
        motif: m.clone(),
        length_mm: 6.0,
        height_mm: 4.0,
        stagger: 0.5,
        gradient: 1.0,
        globe: false,
        more: Default::default(),
    });
}

/// Uses the motif `m` for lettering: for its fills if they have motifs
/// already or if the letters have no columns, else for its columns.
fn motif_letters(l: &mut emb_model::Lettering, m: &Motif) {
    let columns = l.parts().any(|p| matches!(p, ObjectKind::Satin { .. }));
    let on_columns = matches!(l.satin.pattern, ColumnPattern::Motif { .. });
    let on_fills = matches!(l.fill.pattern, FillPattern::Motif { .. });
    if on_columns || (columns && !on_fills) {
        motif_columns(&mut l.satin, m);
    }
    if on_fills || !columns {
        motif_fill(&mut l.fill, m);
    }
    l.apply_params();
}

impl AppState {
    /// Uses `m` for the objects `ids`: lines become motif runs, satin
    /// columns motif columns, fills motif fills. Sizes that the objects
    /// have stay. One undo step; returns the number of objects changed.
    pub fn apply_motif(&mut self, ids: &[ObjectId], m: &Motif) -> usize {
        let d = self.doc.design();
        let targets: Vec<ObjectId> = ids
            .iter()
            .copied()
            .filter(|id| {
                matches!(
                    d.object(*id).map(|o| &o.kind),
                    Some(
                        ObjectKind::Running { .. }
                            | ObjectKind::Satin { .. }
                            | ObjectKind::Fill { .. }
                            | ObjectKind::Lettering(_)
                    )
                )
            })
            .collect();
        if targets.is_empty() {
            self.message = tr("Select lines, satin columns or fills to use the motif.").into();
            return 0;
        }
        self.doc
            .edit(crate::i18n::fill("Motif {}", &[&crate::i18n::tr(&m.name)]), |d| {
                for id in &targets {
                    let Some(o) = d.object_mut(*id) else { continue };
                    match &mut o.kind {
                        ObjectKind::Running { params, .. } => {
                            let mut r = params.motif.take().unwrap_or_else(|| MotifRun {
                                fit_curves: true,
                                ..MotifRun::new(m.clone())
                            });
                            r.motif = m.clone();
                            params.motif = Some(r);
                            params.ripple = None;
                        }
                        ObjectKind::Satin { params, .. } => motif_columns(params, m),
                        ObjectKind::Fill { params, .. } => motif_fill(params, m),
                        ObjectKind::Lettering(l) => motif_letters(l, m),
                        _ => {}
                    }
                }
            });
        self.doc.blend_news().now(&targets).len()
    }

    /// The needle points of the selected objects in sew order.
    fn selection_points(&self) -> Vec<Point> {
        let d = self.doc.design();
        let mut needle = Point::ZERO;
        let mut pts = Vec::new();
        for id in self.sel() {
            let Some(o) = d.object(id) else { continue };
            let entry = emb_stitch::object::entry_for(o, needle).unwrap_or(needle);
            if let Ok(s) = emb_stitch::stitch_object(o, entry) {
                for r in s.runs {
                    pts.extend(r.points);
                }
                if let Some(&last) = pts.last() {
                    needle = last;
                }
            }
        }
        pts
    }

    /// Saves the stitches of the selected objects as a new motif named
    /// `name` in the user's motifs folder. Returns its file.
    pub fn create_motif(&mut self, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(tr("Type a name for the motif.").into());
        }
        if library().iter().any(|(m, _)| m.name.eq_ignore_ascii_case(name)) {
            return Err(crate::i18n::fill(
                "A motif named {} is already in the library.",
                &[&name],
            ));
        }
        let m =
            Motif::from_points(name, &self.selection_points()).ok_or(tr("Select the objects of the motif first."))?;
        if !m.is_sound() {
            return Err(tr("This is too much for a motif. Select less, or a simpler object.").into());
        }
        let dir = motifs_dir().ok_or(tr("No folder for motifs."))?;
        emb_geom::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(file_name(name));
        // "a/b" and "a_b" have the same file name.
        if emb_geom::fs::there(&path) {
            return Err(crate::i18n::fill(
                "A motif named {} is already in the library.",
                &[&name],
            ));
        }
        emb_geom::file::write(&path, serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        Ok(path)
    }
}

/// Renames the file `old` to `new`, if no other file has that name (`false`
/// then). A change of only the case of the letters is one file on Windows
/// and on a Mac, and it is no other file.
pub(crate) fn rename_file(old: &std::path::Path, new: &std::path::Path) -> std::io::Result<bool> {
    if old == new {
        return Ok(true);
    }
    let same = matches!(
        (emb_geom::fs::canonicalize(old), emb_geom::fs::canonicalize(new)),
        (Ok(a), Ok(b)) if a == b
    );
    if emb_geom::fs::there(new) && !same {
        return Ok(false);
    }
    emb_geom::fs::rename(old, new).map(|_| true)
}

/// Renames the motif in `path` (the file follows the name). A name that
/// another motif file has is refused.
fn rename(path: &std::path::Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr("Type the new name.").into());
    }
    let mut m: Motif = crate::user_items::read(path).ok_or(tr("The file cannot be read."))?;
    m.name = name.to_string();
    let new = path.with_file_name(file_name(name));
    let text = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
    if !rename_file(path, &new).map_err(|e| e.to_string())? {
        return Err(crate::i18n::fill(
            "A motif named {} is already in the library.",
            &[&name],
        ));
    }
    emb_geom::file::write(&new, text).map_err(|e| e.to_string())?;
    Ok(new)
}

/// Draws the motif repeated three times in `size`.
pub fn preview(ui: &mut egui::Ui, m: &Motif, size: Vec2, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = m.height();
    let (lo, hi) = m.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    let repeat = (rect.width() as f64 - 8.0) / 3.0;
    let scale = (repeat).min((rect.height() as f64 - 8.0) / h);
    let mid = (lo + hi) / 2.0;
    let y0 = rect.center().y as f64;
    let pts: Vec<egui::Pos2> = (0..3)
        .flat_map(|k| {
            m.points.iter().map(move |p| {
                egui::pos2(
                    (rect.left() as f64 + 4.0 + (f64::from(k) + p.x) * repeat) as f32,
                    (y0 + (p.y - mid) * scale) as f32,
                )
            })
        })
        .collect();
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.5, color)));
    resp
}

/// The Motifs window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.motifs_window.open {
        return;
    }
    let now = ctx.input(|i| i.time);
    let all = match &st.motifs_window.list {
        Some((at, l)) if (0.0..REREAD_S).contains(&(now - at)) => l.clone(),
        _ => {
            let l = std::sync::Arc::new(library());
            st.motifs_window.list = Some((now, l.clone()));
            let unread = |d: PathBuf| crate::user_items::unread_in::<Motif>(&d);
            st.motifs_window.unread = motifs_dir().map(unread).unwrap_or_default();
            l
        }
    };
    let mut w = st.motifs_window.clone();
    if w.selected.is_none() {
        w.selected = all.first().map(key_of);
    }
    let mut open = true;
    let (mut use_it, mut create, mut do_rename, mut delete) = (false, false, false, false);
    let mut families = false;
    let mut place = false;
    let has_selection = !st.selection.is_empty();
    // The motif that the selected object uses, if it has one.
    let in_use: Option<String> = st
        .selection
        .single()
        .and_then(|id| st.doc.design().object(id))
        .and_then(|o| motif_of(&o.kind))
        .map(|m| m.name.clone());
    crate::dock::docked(
        crate::kit::Window::new(tr("Motifs")).id(egui::Id::new("Motifs")),
        ctx,
        egui::Id::new("Motifs"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(420.0)
    .show(ctx, |ui| {
        if let Some(name) = &in_use {
            ui.label(crate::i18n::fill("The selected object uses: {}", &[&tr(name)]));
        }
        let accent = ui.visuals().selection.bg_fill;
        let ink = ui.visuals().text_color();
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            egui::Grid::new("motif_grid").spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, item) in all.iter().enumerate() {
                    let (m, path) = item;
                    let is_selected = w.selected == Some(key_of(item));
                    ui.vertical(|ui| {
                        let color = if is_selected { accent } else { ink };
                        let r = preview(ui, m, Vec2::new(90.0, 36.0), color);
                        let label = if path.is_some() {
                            crate::i18n::fill("{} (yours)", &[&m.name])
                        } else {
                            tr(&m.name).to_string()
                        };
                        let l = ui.selectable_label(is_selected, label);
                        if r.clicked() || l.clicked() {
                            w.selected = Some(key_of(item));
                            w.name = m.name.clone();
                        }
                        if r.double_clicked() || l.double_clicked() {
                            use_it = true;
                        }
                    });
                    if (i + 1) % crate::item_pictures::columns(ui) == 0 {
                        ui.end_row();
                    }
                }
            });
        });
        if !w.unread.is_empty() {
            let names = w.unread.join(", ");
            ui.add(egui::Label::new(crate::i18n::fill("Files that cannot be read: {}", &[&names])).wrap());
        }
        ui.separator();
        crate::kit::row(ui, |ui| {
            use_it |= crate::kit::main_button(ui, has_selection, tr("Use for the Selection"))
                .on_hover_text(tr(
                    "Lines become motif runs, satin columns motif columns, fills motif fills.",
                ))
                .clicked();
            families = ui
                .button(tr("Families…"))
                .on_hover_text(tr(
                    "Make a motif of your own from a family: choose the family and change its numbers.",
                ))
                .clicked();
        });
        place = ui
            .button(tr("Place with a Click"))
            .on_hover_text(crate::draw::Tool::PlaceMotif.tooltip())
            .clicked();
        crate::kit::row(ui, |ui| {
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(160.0));
            create |= ui
                .add_enabled(has_selection, egui::Button::new(tr("Create from selection")))
                .on_hover_text(tr(
                    "The stitches of the selected objects become a motif. The left and right middle of \
                         their box are its reference points.",
                ))
                .clicked();
        });
        let user = (w.selected.clone().and_then(|k| k.0)).filter(|p| all.iter().any(|(_, f)| f.as_ref() == Some(p)));
        crate::kit::row(ui, |ui| {
            do_rename |= ui
                .add_enabled(user.is_some(), egui::Button::new(tr("Rename")))
                .clicked();
            let help = tr("Delete the selected motif of yours from the library. Designs keep their copy.");
            delete |= crate::user_items::delete_button(ui, &mut w.asked, user.as_deref(), help);
        });
    });
    let selected = all.iter().find(|i| w.selected == Some(key_of(i))).cloned();
    st.motifs_window = MotifsWindow { open, ..w.clone() };
    if families {
        st.families_window.show(emb_model::family::Kind::Motif);
    }
    if place && let Some((m, _)) = &selected {
        st.place_motif(m);
    }
    if use_it && let Some((m, _)) = &selected {
        let ids = st.sel();
        let n = st.apply_motif(&ids, m);
        if n > 0 {
            st.message = crate::i18n::fill("{} used for {} objects.", &[&crate::i18n::tr(&m.name), &n]);
        }
    }
    if create {
        match st.create_motif(&w.name) {
            Ok(path) => {
                st.message = crate::i18n::fill("Motif {} added to the library.", &[&(w.name.trim())]);
                st.motifs_window.selected = Some((Some(path), String::new()));
                st.motifs_window.list = None;
            }
            Err(e) => st.message = e,
        }
    }
    if let Some((_, Some(path))) = &selected {
        if do_rename || delete {
            st.motifs_window.list = None;
        }
        if do_rename {
            st.message = match rename(path, &w.name) {
                Ok(new) => {
                    st.motifs_window.selected = Some((Some(new), String::new()));
                    crate::i18n::fill("Renamed to {}.", &[&w.name.trim()])
                }
                Err(e) => e,
            };
        }
        if delete {
            st.message = match emb_geom::fs::remove_file(path) {
                Ok(()) => {
                    st.motifs_window.selected = None;
                    tr("Motif deleted.").into()
                }
                Err(e) => e.to_string(),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{FillParams, RunningParams, SatinGeometry};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn a_motif_for_a_line_a_column_and_a_fill_in_one_step() {
        let mut h = Harness::empty();
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            [
                d.add_object(
                    t,
                    ObjectKind::Running {
                        path: Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 0.0)),
                        params: RunningParams::default(),
                    },
                ),
                d.add_object(
                    t,
                    ObjectKind::Satin {
                        geometry: SatinGeometry::from_centerline(
                            &Path::new()
                                .move_to(Point::new(0.0, 10.0))
                                .line_to(Point::new(30.0, 10.0)),
                            5.0,
                        ),
                        params: SatinParams::default(),
                    },
                ),
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer: Path::rect(emb_geom::BBox::new(Point::new(0.0, 20.0), Point::new(30.0, 40.0))),
                        holes: Vec::new(),
                        params: FillParams::default(),
                    },
                ),
            ]
        });
        let heart = Motif::builtin("Heart").unwrap();
        assert_eq!(h.st.apply_motif(&ids, &heart), 3);
        assert_eq!(h.st.doc.undo_len(), 2);
        let d = h.st.doc.design();
        for id in ids {
            let o = d.object(id).unwrap();
            assert_eq!(
                motif_of(&o.kind).map(|m| m.name.as_str()),
                Some("Heart"),
                "{}",
                o.type_name()
            );
            let s = emb_stitch::stitch_object(o, Point::ZERO).unwrap();
            assert!(s.runs.iter().map(|r| r.points.len()).sum::<usize>() > 20);
        }
        // Object Properties shows the motif settings and changes nothing.
        for id in ids {
            h.st.selection.set(id);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
                ..Default::default()
            };
            let st = &mut h.st;
            let mut out = h.ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, st));
            });
            out.textures_delta.clear();
        }
        assert_eq!(h.st.doc.undo_len(), 2);
    }

    #[test]
    fn create_rename_and_delete_a_motif() {
        let dir = std::env::temp_dir().join(format!("emb-motifs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let m = Motif::from_points(
            "Zig",
            &[Point::new(0.0, 0.0), Point::new(2.0, -2.0), Point::new(4.0, 0.0)],
        )
        .unwrap();
        let path = dir.join(file_name("Zig"));
        std::fs::write(&path, serde_json::to_string(&m).unwrap()).unwrap();
        let new = rename(&path, "Zag zig").unwrap();
        assert!(!path.exists() && new.exists());
        let back: Motif = serde_json::from_str(&std::fs::read_to_string(&new).unwrap()).unwrap();
        assert_eq!(back.name, "Zag zig");
        assert_eq!(back.points, m.points);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(file_name("A/B:c"), "A_B_c.embmotif");
    }

    #[test]
    fn the_window_draws() {
        let mut h = Harness::empty();
        h.st.motifs_window.open = true;
        let before = h.st.doc.undo_len();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
            ..Default::default()
        };
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(input, |ui| window(ui.ctx(), st));
        out.textures_delta.clear();
        assert!(h.st.motifs_window.open);
        assert_eq!(h.st.doc.undo_len(), before);
    }

    #[test]
    fn rename_keeps_all_motifs() {
        let dir = std::env::temp_dir().join(format!("emb-motifs-rename-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let make = |name: &str, x: f64| {
            let m =
                Motif::from_points(name, &[Point::new(0.0, 0.0), Point::new(x, -2.0), Point::new(4.0, 0.0)]).unwrap();
            let p = dir.join(file_name(name));
            std::fs::write(&p, serde_json::to_string(&m).unwrap()).unwrap();
            p
        };
        let (a, b) = (make("A", 1.0), make("B", 3.0));
        let b_text = std::fs::read_to_string(&b).unwrap();
        let _ = rename(&a, "B");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), b_text);
        let s = make("star", 2.0);
        let new = rename(&s, "Star").unwrap();
        assert!(new.exists()); // now, on Windows: the file is gone
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The list is read again and sorted: the selected motif is its file,
    /// not its place.
    #[test]
    fn delete_is_for_the_selected_motif() {
        let dir = std::env::temp_dir().join(format!("emb-motif-names-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let wave = Motif::builtin("Wave").unwrap();
        for n in ["Alpha", "Beta"] {
            crate::user_items::save_in(&dir, wave.clone(), n).unwrap();
        }
        let files = || crate::user_items::list_in::<Motif>(&dir);
        let mut h = Harness::empty();
        h.ctx.enable_accesskit();
        h.st.motifs_window.open = true;
        let frame = |h: &mut Harness, events: Vec<egui::Event>| {
            // (Not the folder of the user.)
            let list: MotifList = files().into_iter().map(|(m, p)| (m, Some(p))).collect();
            let now = h.ctx.input(|i| i.time);
            h.st.motifs_window.list = Some((now, std::sync::Arc::new(list)));
            let input = egui::RawInput {
                screen_rect: Some(crate::test_util::screen_rect()),
                events,
                ..Default::default()
            };
            let st = &mut h.st;
            let mut out = h.ctx.run_ui(input, |ui| window(ui.ctx(), st));
            out.textures_delta.clear();
            crate::test_util::reader_nodes(&out)
        };
        let click = |h: &mut Harness, name: &str| {
            frame(h, vec![]);
            let nodes = frame(h, vec![]);
            let at = nodes.iter().find(|(n, _)| n == name);
            let at = at.unwrap_or_else(|| panic!("no {name} in {nodes:?}")).1.center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(h, vec![egui::Event::PointerMoved(at)]);
            frame(h, vec![button(true)]);
            frame(h, vec![button(false)]);
        };
        click(&mut h, "Alpha (yours)");
        h.st.motifs_window.name = "Zulu".into();
        click(&mut h, "Rename");
        let names = || -> Vec<String> { files().into_iter().map(|(m, _)| m.name).collect() };
        assert_eq!(names(), ["Beta", "Zulu"], "{}", h.st.message);
        click(&mut h, "Delete");
        assert_eq!(names().len(), 2, "it asks first");
        click(&mut h, "Click again to delete");
        assert_eq!(names(), ["Beta"], "{}", h.st.message);
        std::fs::remove_dir_all(&dir).ok();
    }
}
