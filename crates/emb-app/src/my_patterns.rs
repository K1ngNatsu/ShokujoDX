//! The My Patterns window (P31 Milestones 2 and 3, ADR 0321 and 0322): the
//! split patterns and the carving stamps of the user, made from the selected
//! artwork, and the settings of the tiles.

use std::path::PathBuf;

use eframe::egui;
use emb_geom::Point;
use emb_model::split::Tiling;
use emb_model::{ColumnPattern, FillPattern, ObjectId, ObjectKind, SplitPattern, Stamp};

use crate::app::AppState;
use crate::i18n::tr;
use crate::item_pictures;
use crate::stitch_control::{Fields, folded, keep, length_field};
use crate::user_items::{self, UserItem};

/// The state of the window.
#[derive(Debug, Clone)]
pub struct MyPatternsWindow {
    pub open: bool,
    /// The file of the selected item. (Not its place in the list: the list
    /// is read again and sorted by name.) `None`: the first one.
    selected: Option<PathBuf>,
    /// The file that the first click on Delete named.
    asked: Option<PathBuf>,
    name: String,
    /// The width of the tile of a new pattern, mm (0: as drawn).
    size_mm: f64,
    /// The areas of the artwork sew as satin, not as lines.
    satin: bool,
    /// The window shows the stamps, not the patterns.
    stamps: bool,
}

impl MyPatternsWindow {
    /// Opens the window with the stamps.
    pub fn show_stamps(&mut self) {
        self.open = true;
        self.stamps = true;
        self.selected = None;
    }

    /// Opens the window with the split patterns.
    pub fn show_patterns(&mut self) {
        self.open = true;
        self.stamps = false;
        self.selected = None;
    }
}

impl Default for MyPatternsWindow {
    fn default() -> Self {
        MyPatternsWindow {
            open: false,
            selected: None,
            asked: None,
            name: String::new(),
            size_mm: 0.0,
            satin: true,
            stamps: false,
        }
    }
}

/// Lines, and outlines of areas, in mm.
pub type Drawing = (Vec<Vec<Point>>, Vec<Vec<Point>>);

impl AppState {
    /// The lines and the outlines of the areas of the objects `ids`.
    pub fn drawing_of(&self, ids: &[ObjectId]) -> Drawing {
        let d = self.doc.design();
        let (mut lines, mut areas) = (Vec::new(), Vec::new());
        for id in ids {
            let Some(o) = d.object(*id) else { continue };
            let open_vector = matches!(&o.kind, ObjectKind::Vector { style, .. } if style.fill.is_none());
            if matches!(o.kind, ObjectKind::Running { .. }) || open_vector {
                for l in o.kind.paths().flat_map(|p| p.flatten(0.05)) {
                    let mut pts = l.points;
                    if l.closed
                        && let Some(&first) = pts.first()
                    {
                        pts.push(first);
                    }
                    lines.push(pts);
                }
            } else if let Some(r) = emb_model::shaping::area_of(&o.kind) {
                areas.extend(emb_model::split::outlines_of(&r));
            }
        }
        (lines, areas)
    }

    /// A pattern from the selected artwork. `size_mm`: the width of the tile
    /// (0: as drawn); `satin`: the areas sew as satin, else their outlines
    /// are lines.
    pub fn pattern_from_selection(&self, name: &str, size_mm: f64, satin: bool) -> Result<SplitPattern, String> {
        let (mut lines, mut areas) = self.drawing_of(&self.sel());
        if !satin {
            lines.extend(areas.drain(..).map(|mut a| {
                a.extend(a.first().copied());
                a
            }));
        }
        let b = emb_geom::BBox::from_points(lines.iter().chain(&areas).flatten().copied()).ok_or(tr(
            "Select the artwork of the pattern first: lines, fills, columns or vector shapes.",
        ))?;
        let size = if size_mm > 0.0 {
            size_mm
        } else {
            b.width().max(b.height() / 10.0)
        };
        SplitPattern::from_drawing(name, &lines, &areas, size).ok_or_else(|| {
            tr("This artwork has too much detail or a wrong size for a tile (0.5 to 200 mm). Select less, or simplify it.")
                .into()
        })
    }

    /// Uses the pattern `p` for the objects `ids` that can have one: fills
    /// of rows and columns. One undo step; returns the number of objects.
    pub fn apply_split_pattern(&mut self, ids: &[ObjectId], p: &SplitPattern) -> usize {
        let d = self.doc.design();
        let ids: Vec<ObjectId> = (ids.iter().copied())
            .filter(|id| d.object(*id).is_some_and(|o| !o.locked && takes_pattern(&o.kind)))
            .collect();
        if ids.is_empty() {
            self.message = tr("Select fills or satin columns to use the pattern.").into();
            return 0;
        }
        self.doc
            .edit(crate::i18n::fill("Pattern {}", &[&crate::i18n::tr(&p.name)]), |d| {
                for id in &ids {
                    if let Some(o) = d.object_mut(*id) {
                        set_pattern(&mut o.kind, p);
                    }
                }
            });
        ids.len()
    }
}

fn takes_pattern(k: &ObjectKind) -> bool {
    match k {
        ObjectKind::Fill { .. } | ObjectKind::Satin { .. } => true,
        ObjectKind::Running { params, .. } => params.border.is_some(),
        _ => false,
    }
}

pub fn set_pattern(k: &mut ObjectKind, p: &SplitPattern) {
    if let ObjectKind::Fill { params, .. } = k {
        params.set_split_pattern(p);
    } else if let Some(c) = crate::stitch_types::column_params(k) {
        if !matches!(c.pattern, ColumnPattern::ProgramSplit { .. }) {
            *c = c.with_type(ColumnPattern::ProgramSplit { scale: 1.0 });
        }
        c.split_pattern = Some(p.clone());
    }
}

/// The pattern of an object, if it uses one.
fn pattern_of(k: &mut ObjectKind) -> Option<&mut SplitPattern> {
    if let ObjectKind::Fill { params, .. } = k {
        return match &mut params.pattern {
            FillPattern::ProgramSplit { pattern, .. } | FillPattern::FlexiSplit { pattern, .. } => Some(pattern),
            _ => None,
        };
    }
    let c = crate::stitch_types::column_params(k)?;
    matches!(c.pattern, ColumnPattern::ProgramSplit { .. })
        .then(|| c.split_pattern.get_or_insert_with(SplitPattern::default))
}

/// The patterns of the program and of the user as pictures, for a list.
/// Returns the pattern that the user clicked.
pub fn grid(ui: &mut egui::Ui, salt: &str, current: &str) -> Option<SplitPattern> {
    let mut pick = None;
    let mine = user_items::cached::<SplitPattern>(ui.ctx());
    let mut cells = |ui: &mut egui::Ui, salt: String, all: &[&SplitPattern]| {
        egui::Grid::new(salt).spacing([6.0, 6.0]).show(ui, |ui| {
            for (i, p) in all.iter().enumerate() {
                let on = p.name == current;
                let picture = |painter: &egui::Painter, rect, ink| item_pictures::pattern(painter, rect, p, 4.0, ink);
                if item_pictures::cell(ui, on, &p.name, picture).clicked() && !on {
                    pick = Some((*p).clone());
                }
                if (i + 1) % item_pictures::columns(ui) == 0 {
                    ui.end_row();
                }
            }
        });
    };
    if !mine.is_empty() {
        ui.strong(tr("My Patterns"));
        cells(
            ui,
            format!("{salt} mine"),
            &mine.iter().map(|(p, _)| p).collect::<Vec<_>>(),
        );
        ui.separator();
    }
    let all = emb_model::split::split_patterns();
    cells(ui, salt.into(), &all.iter().collect::<Vec<_>>());
    pick
}

/// The distances between the tiles of the pattern of an object.
pub fn tiles_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId) {
    let Some(mut kind) = st.doc.design().object(id).map(|o| o.kind.clone()) else {
        return;
    };
    let Some(p) = pattern_of(&mut kind) else { return };
    let mut t = p.tiling;
    let mut f = Fields::default();
    folded(ui, tr("Distance of the tiles"), "tiles").show(ui, |ui| {
        tiling_fields(ui, &mut f, &mut t);
    });
    keep(st, id, tr("Change Distance of the Tiles"), "tiling", f, |k| {
        if let ObjectKind::Fill { params, .. } = k {
            let before = params.pattern.defaults().1;
            if let FillPattern::ProgramSplit { pattern, .. } | FillPattern::FlexiSplit { pattern, .. } =
                &mut params.pattern
            {
                pattern.tiling = t;
            }
            if params.stitch_length_mm == before {
                params.stitch_length_mm = params.pattern.defaults().1;
            }
        } else if let Some(p) = pattern_of(k) {
            p.tiling = t;
        }
    });
}

/// The fields of the distances between tiles.
pub fn tiling_fields(ui: &mut egui::Ui, f: &mut Fields, t: &mut Tiling) {
    let help = tr("Between the tiles, the rows sew as a plain fill.");
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Along the rows")).on_hover_text(help);
        length_field(ui, f, &mut t.gap_x_mm, 0.0..=Tiling::MAX_GAP_MM, help);
    });
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Across the rows")).on_hover_text(help);
        length_field(ui, f, &mut t.gap_y_mm, 0.0..=Tiling::MAX_GAP_MM, help);
    });
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Shift of each row of tiles")).on_hover_text(tr(
            "Each row of tiles moves by this part of a tile against the row before. 50 %: like bricks.",
        ));
        f.number(
            &ui.add(
                crate::workspace::drag(&mut t.offset_percent)
                    .range(-100.0..=100.0)
                    .clamp_existing_to_range(false)
                    .max_decimals(0)
                    .suffix(" %"),
            ),
        );
    });
}

/// What the user did in the window with the items of one kind.
#[derive(Default)]
struct Clicks {
    use_it: bool,
    create: bool,
    rename: bool,
    delete: bool,
}

/// The selected item.
fn item_of<'a, T>(mine: &'a user_items::Items<T>, w: &MyPatternsWindow) -> Option<&'a (T, PathBuf)> {
    mine.iter().find(|(_, p)| w.selected.as_ref() == Some(p))
}

/// The list of the items of the user, and the button that uses one.
fn list<T: UserItem>(
    ui: &mut egui::Ui,
    w: &mut MyPatternsWindow,
    mine: &user_items::Items<T>,
    can_use: bool,
    draw: impl Fn(&egui::Painter, egui::Rect, &T, egui::Color32),
) -> Clicks {
    let mut c = Clicks::default();
    if w.selected.is_none() {
        w.selected = mine.first().map(|(_, p)| p.clone());
    }
    let any = item_of(mine, w).is_some();
    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
        egui::Grid::new(T::FOLDER).spacing([6.0, 6.0]).show(ui, |ui| {
            for (i, (item, path)) in mine.iter().enumerate() {
                let r = item_pictures::cell(
                    ui,
                    w.selected.as_ref() == Some(path),
                    item.name(),
                    |painter, rect, ink| draw(painter, rect, item, ink),
                );
                if r.clicked() {
                    w.selected = Some(path.clone());
                    w.name = item.name().to_string();
                }
                c.use_it |= r.double_clicked();
                if (i + 1) % item_pictures::columns(ui) == 0 {
                    ui.end_row();
                }
            }
        });
    });
    c.use_it |= crate::kit::main_button(ui, can_use && any, tr("Use for the Selection"))
        .on_hover_text(tr(
            "The selected fills and satin columns get it. The design keeps a copy of it.",
        ))
        .clicked();
    ui.separator();
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Name"));
        ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(180.0));
    });
    c
}

/// The buttons that make, rename and delete an item.
fn buttons(ui: &mut egui::Ui, w: &mut MyPatternsWindow, c: &mut Clicks, can_make: bool, any: bool, help: &str) {
    crate::kit::row(ui, |ui| {
        c.create = ui
            .add_enabled(can_make, egui::Button::new(tr("Make from Selection")))
            .on_hover_text(help)
            .clicked();
        c.rename = ui.add_enabled(any, egui::Button::new(tr("Rename"))).clicked();
        let file = w.selected.clone().filter(|_| any);
        let help = tr("Delete the selected one from your folder. Designs keep their copy.");
        c.delete = user_items::delete_button(ui, &mut w.asked, file.as_deref(), help);
    });
}

/// Makes, renames or deletes a file. Returns the message.
fn files<T: UserItem>(
    ctx: &egui::Context,
    c: &Clicks,
    name: &str,
    selected: Option<&(T, PathBuf)>,
    now: &mut Option<PathBuf>,
    make: impl FnOnce() -> Result<T, String>,
) -> Option<String> {
    // The item that was made or renamed is the selected one.
    let mut select = |p: PathBuf| *now = Some(p);
    let done = if c.create {
        let made = make().and_then(|item| {
            let dir = user_items::dir::<T>().ok_or(tr("There is no folder for your files."))?;
            user_items::save_in(&dir, item, name)
        });
        made.map(&mut select)
            .map(|()| crate::i18n::fill("{} is in My Assets.", &[&name.trim()]))
    } else if c.rename {
        let new = user_items::rename::<T>(&selected?.1, name).map(&mut select);
        new.map(|()| crate::i18n::fill("Renamed to {}.", &[&name.trim()]))
    } else if c.delete {
        let (item, path) = selected?;
        let gone = emb_geom::fs::remove_file(path).map_err(|e| e.to_string());
        if gone.is_ok() {
            *now = None;
        }
        gone.map(|()| crate::i18n::fill("{} deleted.", &[&item.name()]))
    } else {
        return None;
    };
    user_items::forget::<T>(ctx);
    Some(done.unwrap_or_else(|e| e))
}

/// The My Patterns window: the split patterns and the stamps of the user.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.my_patterns.open {
        return;
    }
    let mut w = st.my_patterns.clone();
    let mut open = true;
    let mut carve = false;
    let has_selection = !st.selection.is_empty();
    let patterns = user_items::cached::<SplitPattern>(ctx);
    let stamps = user_items::cached::<Stamp>(ctx);
    let shown = crate::dock::docked(
        crate::kit::Window::new(tr("My Patterns")).id(egui::Id::new("My Patterns")),
        ctx,
        egui::Id::new("My Patterns"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(400.0)
    .show(ctx, |ui| {
        crate::kit::row(ui, |ui| {
            for (stamps, name) in [(false, tr("Split patterns")), (true, tr("Carving stamps"))] {
                if ui.selectable_label(w.stamps == stamps, name).clicked() && w.stamps != stamps {
                    w.stamps = stamps;
                    w.selected = None;
                    w.name.clear();
                }
            }
        });
        let n = if w.stamps { stamps.len() } else { patterns.len() };
        if n == 0 {
            ui.label(if w.stamps {
                tr("No stamps yet. Draw one (lines, fills or vector shapes), select it, type a name and use Make from Selection.")
            } else {
                tr("No patterns yet. Draw one tile (lines, fills or vector shapes), select it, type a name and use Make from Selection.")
            });
        }
        if w.stamps {
            let mut c = list(ui, &mut w, &stamps, has_selection, |painter, rect, s, ink| {
                item_pictures::stamp(painter, rect, s, ink)
            });
            let help = tr("The lines of the selected objects, and the outlines of their areas, become a stamp.");
            let any = item_of(&stamps, &w).is_some();
            buttons(ui, &mut w, &mut c, has_selection, any, help);
            carve = ui
                .add_enabled(has_selection, egui::Button::new(tr("Carve into the Fill")))
                .on_hover_text(tr(
                    "Select a fill or a satin column and a drawing on it: the drawing presses into the largest object, where it is.",
                ))
                .clicked();
            ui.weak(tr("My Assets exports them as files, to share them."));
            return c;
        }
        let mut c = list(ui, &mut w, &patterns, has_selection, |painter, rect, p, ink| {
            item_pictures::pattern(painter, rect, p, 4.0, ink)
        });
        crate::kit::row(ui, |ui| {
            crate::kit::field(ui, tr("Width of the tile"))
                .on_hover_text(tr("0: the size of the artwork. The height follows."));
            let mut f = Fields::default();
            length_field(ui, &mut f, &mut w.size_mm, 0.0..=*emb_model::split::TILE_MM.end(), "");
        });
        crate::kit::row(ui, |ui| {
            crate::kit::field(ui, tr("Areas"));
            ui.selectable_value(&mut w.satin, true, tr("Satin"))
                .on_hover_text(tr("The areas of the artwork sew as satin; the rows round them are a plain fill."));
            ui.selectable_value(&mut w.satin, false, tr("Outline"))
                .on_hover_text(tr("The rows get needle points on the outlines of the areas."));
        });
        let help = tr("The selected artwork becomes one tile. Lines become lines of needle points in the fill.");
        let any = item_of(&patterns, &w).is_some();
        buttons(ui, &mut w, &mut c, has_selection, any, help);
        ui.weak(tr("My Assets exports them as files, to share them."));
        c
    });
    w.open = open;
    let c = shown.and_then(|r| r.inner).unwrap_or_default();
    let ids = st.sel();
    let mut now = w.selected.clone();
    let (used, message) = if w.stamps {
        let item = item_of(&stamps, &w);
        let n = match item {
            Some((s, _)) if c.use_it => st.apply_stamp(&ids, s),
            _ => 0,
        };
        let made = || st.stamp_from_selection(&w.name);
        (
            item.filter(|_| n > 0).map(|(s, _)| (s.name.clone(), n)),
            files(ctx, &c, &w.name, item, &mut now, made),
        )
    } else {
        let item = item_of(&patterns, &w);
        let n = match item {
            Some((p, _)) if c.use_it => st.apply_split_pattern(&ids, p),
            _ => 0,
        };
        let made = || st.pattern_from_selection(&w.name, w.size_mm, w.satin);
        (
            item.filter(|_| n > 0).map(|(p, _)| (p.name.clone(), n)),
            files(ctx, &c, &w.name, item, &mut now, made),
        )
    };
    if let Some((name, n)) = used {
        st.message = crate::i18n::fill("{} used for {} objects.", &[&name, &n]);
    }
    if let Some(m) = message {
        st.message = m;
    }
    if carve && let Err(e) = st.carve_selection() {
        st.message = e;
    }
    w.selected = now;
    st.my_patterns = w;
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};
    use emb_model::{FillParams, RunningParams};

    use super::*;
    use crate::test_util::Harness;

    /// A drawing becomes a pattern in the folder, goes to another computer
    /// in a package, and the design that uses it has it all.
    #[test]
    fn a_pattern_of_the_user_is_an_asset_and_can_be_shared() {
        use crate::assets::{AssetKind, PackageFavorites, package_files};
        let mut h = Harness::empty();
        h.st.save_settings = false;
        let b = |x: f64, y: f64, w: f64, h: f64| BBox::new(Point::new(x, y), Point::new(x + w, y + h));
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let fill = |b| ObjectKind::Fill {
                outer: Path::rect(b),
                holes: Vec::new(),
                params: FillParams::default(),
            };
            [
                d.add_object(t, fill(b(2.0, 2.0, 4.0, 4.0))),
                d.add_object(
                    t,
                    ObjectKind::Running {
                        path: Path::new().move_to(Point::ZERO).line_to(Point::new(0.0, 8.0)),
                        params: RunningParams::default(),
                    },
                ),
                d.add_object(t, fill(b(20.0, 0.0, 40.0, 40.0))),
            ]
        });
        h.st.selection.set_all(ids[..2].to_vec());
        let p = h.st.pattern_from_selection("Mine", 12.0, true).unwrap();
        let art = p.art.as_ref().unwrap();
        assert_eq!((art.lines.len(), art.satin.len()), (1, 1));
        assert!((p.width_mm - 12.0).abs() < 1e-9 && (art.height_mm - 16.0).abs() < 1e-9);
        let outline = h.st.pattern_from_selection("Mine", 12.0, false).unwrap();
        assert!(outline.art.unwrap().satin.is_empty());

        let base = std::env::temp_dir().join(format!("emb-my-patterns-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        let (a, z) = (base.join("a"), base.join("z"));
        user_items::save_in(&a, p, "Mine").unwrap();
        let files = package_files(&[(AssetKind::Patterns, a)], &PackageFavorites::default());
        let zip = crate::share::zip(&files);
        h.st.import_package(&zip, &[(AssetKind::Patterns, z.clone())]).unwrap();
        let there = user_items::list_in::<SplitPattern>(&z);
        assert_eq!(there.len(), 1);
        std::fs::remove_dir_all(&base).ok();

        // The design has the pattern: it opens with no folder and sews it.
        assert_eq!(h.st.apply_split_pattern(&[ids[2]], &there[0].0), 1);
        let text = emb_model::project::to_string(h.st.doc.design());
        let d = emb_model::project::from_str(&text).unwrap();
        let sewn = |d: &emb_model::Design| {
            emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default()).stitches
        };
        assert_eq!(sewn(&d).records, sewn(h.st.doc.design()).records);
        let ObjectKind::Fill { params, .. } = &d.object(ids[2]).unwrap().kind else {
            panic!()
        };
        assert!(matches!(&params.pattern, FillPattern::ProgramSplit { pattern, .. } if *pattern == there[0].0));
    }

    /// The names and places of the widgets of the window after `events`.
    fn draw(h: &mut Harness, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
        h.ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(crate::test_util::screen_rect()),
            events,
            ..Default::default()
        };
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(input, |ui| window(ui.ctx(), st));
        out.textures_delta.clear();
        crate::test_util::reader_nodes(&out)
    }

    /// Rename changes the order of the list: Delete is for the same item,
    /// and it asks first (the review of P31: it deleted the item that came
    /// to the old place, with no question).
    #[test]
    fn delete_after_a_rename_is_for_the_same_pattern() {
        let dir = std::env::temp_dir().join(format!("emb-pattern-names-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        for n in ["Alpha", "Beta", "Gamma"] {
            user_items::save_in(&dir, SplitPattern::builtin("Diamond").unwrap(), n).unwrap();
        }
        let names = || -> Vec<String> {
            let all = user_items::list_in::<SplitPattern>(&dir);
            all.into_iter().map(|(p, _)| p.name).collect()
        };
        let mut h = Harness::empty();
        h.st.my_patterns.open = true;
        // (The tests do not read the folder of the user.)
        let put = |h: &mut Harness| {
            let list = std::sync::Arc::new(user_items::list_in::<SplitPattern>(&dir));
            let now = h.ctx.input(|i| i.time);
            let id = egui::Id::new(("user items", <SplitPattern as UserItem>::FOLDER));
            h.ctx.data_mut(|d| d.insert_temp(id, (now, list)));
        };
        let click = |h: &mut Harness, name: &str| {
            let mut nodes = Vec::new();
            for _ in 0..2 {
                put(h);
                nodes = draw(h, vec![]);
            }
            let at = nodes.iter().find(|(n, _)| n == name);
            let at = at.unwrap_or_else(|| panic!("no {name} in {nodes:?}")).1.center();
            for (pressed, moved) in [(true, true), (true, false), (false, false)] {
                let e = if moved {
                    egui::Event::PointerMoved(at)
                } else {
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    }
                };
                put(h);
                draw(h, vec![e]);
            }
        };
        click(&mut h, "Alpha");
        h.st.my_patterns.name = "Zulu".into();
        click(&mut h, "Rename");
        assert_eq!(names(), ["Beta", "Gamma", "Zulu"], "{}", h.st.message);
        click(&mut h, "Delete");
        assert_eq!(names().len(), 3, "it asks first");
        // Another item: the question is over.
        click(&mut h, "Beta");
        click(&mut h, "Zulu");
        click(&mut h, "Delete");
        assert_eq!(names().len(), 3);
        click(&mut h, "Click again to delete");
        assert_eq!(names(), ["Beta", "Gamma"], "{}", h.st.message);
        // Nothing of the others goes with one more click.
        click(&mut h, "Delete");
        assert_eq!(names().len(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }
}
