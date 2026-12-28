//! The Keyboard designs window (P4 Milestone 6, ADR 0020): type with a
//! keyboard design collection (a design for each key), and map the
//! selected objects to a key of your own collection.
//!
//! Collections: the built-in ones (from Block Sans; P32, ADR 0346), and the user's
//! `.embkdc` files in the `keyboard` folder next to the settings file.

use crate::workspace::Length;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use emb_geom::Point;
use emb_letter::keyboard::Picture;
use emb_model::keyboard::FILE_EXTENSION;
use emb_model::{KeyboardCollection, ObjectKind, Rgb};

use crate::app::AppState;
use crate::i18n::tr;

#[derive(Debug, Clone)]
pub struct KeyboardWindow {
    pub open: bool,
    /// The index of the collection in the list.
    pub selected: usize,
    pub text: String,
    pub height_mm: f64,
    pub spacing_mm: f64,
    /// The key for Map selection.
    pub key: String,
    /// Map selection: the objects are drawn for this capital height (`None`:
    /// their height becomes the capital height).
    pub drawn_mm: Option<f64>,
    /// The key that the fields of the distance and the baseline show: the
    /// collection, the key, the distance and how far it goes below the
    /// baseline.
    pub place: Option<(PathBuf, char, f64, f64)>,
    /// The name of a new collection.
    pub new_name: String,
    /// The collections, read when the window opens and after a change of
    /// their files (not on each frame: the built-in one takes some time).
    pub cache: Option<Collections>,
}

/// The collections of the window (with their files).
pub type Collections = Arc<Vec<(KeyboardCollection, Option<PathBuf>)>>;

impl Default for KeyboardWindow {
    fn default() -> Self {
        KeyboardWindow {
            open: false,
            selected: 0,
            text: "ABC".into(),
            height_mm: 25.0,
            spacing_mm: 1.0,
            key: "A".into(),
            drawn_mm: None,
            place: None,
            new_name: String::new(),
            cache: None,
        }
    }
}

/// The folder of the user's collections.
pub fn collections_dir() -> Option<PathBuf> {
    crate::workspace::settings_path()?.parent().map(|d| d.join("keyboard"))
}

/// The name of the built-in collection (data; it shows through `tr`).
pub(crate) const BUILT_IN: &str = "Shadow (built in)";
/// The built-in collections of letters with a drawing (P32).
pub(crate) const PICTURES: [(&str, Picture, [Rgb; 3]); 3] = [
    (
        "Blocks (built in)",
        Picture::Block,
        [Rgb(30, 70, 180), Rgb(200, 25, 40), Rgb(200, 25, 40)],
    ),
    (
        "Medals (built in)",
        Picture::Medal,
        [Rgb(25, 35, 90), Rgb(250, 235, 200), Rgb(200, 150, 40)],
    ),
    (
        "Flowers (built in)",
        Picture::Flower,
        [Rgb(110, 50, 140), Rgb(240, 130, 170), Rgb(30, 130, 60)],
    ),
];

/// The name of a collection as it shows: the built-in name in the language
/// of the program.
fn shown_name(k: &KeyboardCollection) -> String {
    let ours = std::iter::once(BUILT_IN)
        .chain(PICTURES.map(|p| p.0))
        .find(|n| *n == k.name);
    ours.map_or_else(|| k.name.clone(), |n| tr(n).to_string())
}

/// The built-in collection and the user's (with their files).
pub fn collections() -> Vec<(KeyboardCollection, Option<PathBuf>)> {
    let mut all = Vec::new();
    if let Some(f) = emb_letter::bundled::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY) {
        all.push((
            emb_letter::keyboard::shadow_collection(&f, BUILT_IN, Rgb(25, 35, 90), Rgb(180, 140, 40)),
            None,
        ));
        all.extend(PICTURES.map(|(name, look, [letter, a, b])| {
            (
                emb_letter::keyboard::picture_collection(&f, name, look, letter, [a, b]),
                None,
            )
        }));
    }
    if let Some(Ok(rd)) = collections_dir().map(emb_geom::fs::read_dir) {
        let mut user: Vec<(KeyboardCollection, Option<PathBuf>)> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(FILE_EXTENSION))
            .filter_map(|p| {
                let k = KeyboardCollection::from_json(&emb_geom::fs::read_to_string(&p).ok()?).ok()?;
                Some((k, Some(p)))
            })
            .collect();
        user.sort_by_key(|(k, _)| k.name.to_lowercase());
        all.extend(user);
    }
    all
}

/// The object as objects of one thread each: lettering in more threads is one
/// lettering for each of them, or the parts that sew where a thread must sew
/// two times (ADR 0297).
fn colored_kinds(o: &emb_model::DesignObject) -> Vec<(emb_model::ThreadId, ObjectKind)> {
    match &o.kind {
        ObjectKind::Lettering(l) if l.named_threads().any(|t| t != o.thread) => {
            let pieces = l.color_pieces(o.thread).map(|v| {
                v.into_iter()
                    .map(|(t, l)| (t, ObjectKind::Lettering(Box::new(l))))
                    .collect()
            });
            pieces.unwrap_or_else(|| emb_stitch::object::sewn_parts(o))
        }
        k => vec![(o.thread, k.clone())],
    }
}

impl AppState {
    /// Adds the typed text of the window in the middle of the hoop, as one
    /// group (one undo step).
    pub fn type_keyboard(&mut self, k: &KeyboardCollection) {
        let w = self.keyboard_window.clone();
        let (objs, missing) = emb_letter::keyboard::type_text(k, &w.text, w.height_mm, w.spacing_mm, Point::ZERO);
        if objs.is_empty() {
            self.message = crate::i18n::fill("{} has none of these keys.", &[&shown_name(k)]);
            return;
        }
        let b = objs
            .iter()
            .filter_map(|(_, o)| o.control_bbox())
            .reduce(emb_geom::BBox::union)
            .unwrap_or(emb_geom::BBox::new(Point::ZERO, Point::ZERO));
        let c = self.doc.design().hoop.center;
        let t = emb_geom::Transform::translate(c.x - b.center().x, c.y - b.center().y);
        let ids = self.doc.edit(tr("Keyboard Designs"), |d| {
            let g = d.new_group_id();
            objs.into_iter()
                .map(|(color, mut kind)| {
                    kind.transform(&t);
                    let thread = d.thread_for_color(color);
                    let id = d.add_object(thread, kind);
                    if let Some(o) = d.object_mut(id) {
                        o.group = Some(g);
                    }
                    id
                })
                .collect::<Vec<_>>()
        });
        self.selection.set_all(ids);
        if !missing.is_empty() {
            self.message = crate::i18n::fill(
                "{} has no design for: {}",
                &[
                    &shown_name(k),
                    &(missing.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")),
                ],
            );
        }
    }

    /// Maps the selected objects (with their colors) to `key` in the
    /// collection file `path`, and saves it.
    pub fn map_selection_to_key(&mut self, path: &std::path::Path, key: char) -> Result<(), String> {
        let d = self.doc.design();
        let objs: Vec<(Rgb, ObjectKind)> = self
            .sel()
            .iter()
            .filter_map(|id| d.object(*id))
            .flat_map(colored_kinds)
            .map(|(t, kind)| (d.thread(t).map_or(Rgb(0, 0, 0), |t| t.color), d.with_plain_fabric(kind)))
            .collect();
        if objs.is_empty() {
            return Err(tr("Select the objects of the key design first.").into());
        }
        let mut k = KeyboardCollection::from_json(&emb_geom::fs::read_to_string(path).map_err(|e| e.to_string())?)?;
        let design = emb_letter::keyboard::key_drawn_for(&objs, k.height_mm, self.keyboard_window.drawn_mm)
            .ok_or(tr("The selection has no size."))?;
        k.keys.insert(key.to_string(), design);
        emb_geom::file::write(path, k.to_json()).map_err(|e| e.to_string())?;
        self.keyboard_window.cache = None;
        self.keyboard_window.place = None;
        if !k.damaged.is_empty() {
            self.message = crate::i18n::fill(
                "{} had damaged keys. They are not in the file now: {}",
                &[&k.name, &k.damaged.join(" ")],
            );
        }
        Ok(())
    }

    /// Sets the distance from `key` to the next one, and how far its design
    /// goes below the baseline, in the collection file `path` (P32).
    pub fn place_key(&mut self, path: &std::path::Path, key: char, advance: f64, below: f64) -> Result<(), String> {
        let mut k = KeyboardCollection::from_json(&emb_geom::fs::read_to_string(path).map_err(|e| e.to_string())?)?;
        let design = (k.keys.get_mut(&key.to_string()))
            .ok_or_else(|| crate::i18n::fill("{} has no design for: {}", &[&k.name, &key]))?;
        design.advance_mm = advance;
        emb_letter::keyboard::set_below_baseline(design, below);
        emb_geom::file::write(path, k.to_json()).map_err(|e| e.to_string())?;
        self.keyboard_window.cache = None;
        self.keyboard_window.place = None;
        if !k.damaged.is_empty() {
            self.message = crate::i18n::fill(
                "{} had damaged keys. They are not in the file now: {}",
                &[&k.name, &k.damaged.join(" ")],
            );
        }
        Ok(())
    }

    /// A new empty collection file. Returns its path.
    pub fn new_keyboard_collection(&mut self, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(tr("Type a name for the collection.").into());
        }
        let dir = collections_dir().ok_or(tr("No folder for collections."))?;
        emb_geom::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = dir.join(format!("{file}.{FILE_EXTENSION}"));
        if emb_geom::fs::there(&path) {
            return Err(crate::i18n::fill("A collection named {} is there already.", &[&name]));
        }
        emb_geom::file::write(&path, KeyboardCollection::new(name, 25.0).to_json()).map_err(|e| e.to_string())?;
        self.keyboard_window.cache = None;
        Ok(path)
    }
}

/// The Keyboard designs window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.keyboard_window.open {
        st.keyboard_window.cache = None;
        return;
    }
    let all = st
        .keyboard_window
        .cache
        .get_or_insert_with(|| Arc::new(collections()))
        .clone();
    let mut w = st.keyboard_window.clone();
    w.selected = w.selected.min(all.len().saturating_sub(1));
    let mut open = true;
    let (mut add, mut map, mut create, mut place) = (false, false, false, false);
    crate::dock::docked(
        crate::kit::Window::new(tr("Keyboard Designs")).id(egui::Id::new("Keyboard Designs")),
        ctx,
        egui::Id::new("Keyboard Designs"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(380.0)
    .show(ctx, |ui| {
        crate::kit::row(ui, |ui| {
            ui.label(tr("Collection"));
            egui::ComboBox::from_id_salt("kdc")
                .selected_text(all.get(w.selected).map_or(String::new(), |(k, _)| shown_name(k)))
                .show_ui(ui, |ui| {
                    for (i, (k, _)) in all.iter().enumerate() {
                        ui.selectable_value(
                            &mut w.selected,
                            i,
                            crate::i18n::fill("{} ({} keys)", &[&shown_name(k), &k.keys.len()]),
                        );
                    }
                });
        });
        crate::kit::row(ui, |ui| {
            ui.label(tr("Text"));
            ui.add(egui::TextEdit::singleline(&mut w.text).desired_width(200.0));
        });
        crate::kit::row(ui, |ui| {
            ui.label(tr("Height"));
            ui.add(
                crate::workspace::drag(&mut w.height_mm)
                    .range(5.0..=200.0)
                    .clamp_existing_to_range(false)
                    .speed(0.2)
                    .length(),
            );
            ui.label(tr("Spacing"));
            ui.add(
                crate::workspace::drag(&mut w.spacing_mm)
                    .range(-10.0..=30.0)
                    .clamp_existing_to_range(false)
                    .speed(0.05)
                    .length(),
            );
        });
        add = crate::kit::main_button(ui, !w.text.trim().is_empty(), tr("Add to the Design")).clicked();
        ui.separator();
        ui.strong(tr("Your collections"));
        let editable = all.get(w.selected).is_some_and(|(_, p)| p.is_some());
        crate::kit::row(ui, |ui| {
            ui.label(tr("Key"));
            ui.add(egui::TextEdit::singleline(&mut w.key).desired_width(30.0).char_limit(1));
            map = ui
                .add_enabled(
                    editable && !w.key.is_empty(),
                    egui::Button::new(tr("Map the selection to this key")),
                )
                .on_hover_text(tr(
                    "The selected objects, in their colors, become the design of this key.",
                ))
                .on_disabled_hover_text(tr("Choose one of your collections (or make a new one) first."))
                .clicked();
        });
        let mine = all.get(w.selected).and_then(|(k, p)| p.as_ref().map(|p| (k, p)));
        if let Some((k, path)) = mine {
            crate::kit::row(ui, |ui| {
                let mut drawn = w.drawn_mm.is_some();
                ui.checkbox(&mut drawn, tr("Drawn for the capital height"))
                    .on_hover_text(tr(
                        "On: the design keeps its size next to the other keys, for example a small letter. Off: its height becomes the height of a capital.",
                    ));
                if drawn {
                    let mm = w.drawn_mm.get_or_insert(w.height_mm);
                    ui.add(crate::workspace::drag(mm).range(5.0..=200.0).speed(0.2).length());
                } else {
                    w.drawn_mm = None;
                }
            });
            // The distance and the baseline of the key, at the height of the
            // collection.
            if let Some(c) = w.key.chars().next()
                && let Some(design) = k.key(c)
            {
                if w.place.as_ref().is_none_or(|(p, key, ..)| p != path || *key != c) {
                    let below = emb_letter::keyboard::below_baseline(design);
                    let round = |v: f64| (v * 100.0).round() / 100.0;
                    w.place = Some((path.clone(), c, round(design.advance_mm), round(below)));
                }
                if let Some((_, _, advance, below)) = &mut w.place {
                    crate::kit::row(ui, |ui| {
                        ui.label(tr("Distance to the next key"));
                        ui.add(crate::workspace::drag(advance).range(0.0..=1000.0).speed(0.05).length());
                        ui.label(tr("Below the baseline"));
                        ui.add(crate::workspace::drag(below).range(-500.0..=500.0).speed(0.05).length());
                        place = ui
                            .button(tr("Save the Place"))
                            .on_hover_text(crate::i18n::fill(
                                "The lengths are for a capital height of {}.",
                                &[&crate::workspace::units().fmt(k.height_mm)],
                            ))
                            .clicked();
                    });
                }
            }
        }
        crate::kit::row(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut w.new_name)
                    .hint_text(tr("New collection name"))
                    .desired_width(160.0),
            );
            create = ui.button(tr("New collection")).clicked();
        });
    });
    w.open = open;
    st.keyboard_window = w.clone();
    if add && let Some((k, _)) = all.get(w.selected) {
        st.type_keyboard(k);
    }
    if map && let (Some((_, Some(path))), Some(c)) = (all.get(w.selected), w.key.chars().next()) {
        st.message = match st.map_selection_to_key(path, c) {
            Ok(()) => crate::i18n::fill("The selection is now the design of \"{}\".", &[&c]),
            Err(e) => e,
        };
    }
    if place && let Some((path, c, advance, below)) = w.place.clone() {
        st.message = match st.place_key(&path, c, advance, below) {
            Ok(()) => crate::i18n::fill("The place of \"{}\" is saved.", &[&c]),
            Err(e) => e,
        };
    }
    if create {
        match st.new_keyboard_collection(&w.new_name) {
            Ok(p) => {
                let i = st
                    .keyboard_window
                    .cache
                    .get_or_insert_with(|| Arc::new(collections()))
                    .iter()
                    .position(|(_, q)| q.as_deref() == Some(p.as_path()));
                st.keyboard_window.selected = i.unwrap_or(0);
                st.keyboard_window.new_name.clear();
                st.message = crate::i18n::fill("New collection {}", &[&(p.display())]);
            }
            Err(e) => st.message = e,
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    #[test]
    fn type_with_the_built_in_collection() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let all = collections();
        st.keyboard_window.text = "AB".into();
        st.type_keyboard(&all[0].0);
        let d = st.doc.design();
        assert!(d.objects().len() >= 4);
        assert_eq!(d.threads.len(), 2, "letter and shadow");
        let g = d.objects()[0].group;
        assert!(g.is_some() && d.objects().iter().all(|o| o.group == g));
        st.undo();
        assert!(st.doc.design().objects().is_empty());
    }

    #[test]
    fn map_objects_to_a_key() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let dir = std::env::temp_dir().join(format!("emb-kdc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mine.embkdc");
        std::fs::write(&path, KeyboardCollection::new("Mine", 20.0).to_json()).unwrap();
        st.keyboard_window.text = "A".into();
        st.type_keyboard(&collections()[0].0);
        st.select_all();
        st.map_selection_to_key(&path, 'Z').unwrap();
        let k = KeyboardCollection::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let z = k.key('Z').unwrap();
        assert!(z.objects.len() >= 2 && z.advance_mm > 10.0);
        let colors: std::collections::BTreeSet<_> = z.objects.iter().map(|o| o.color.to_hex()).collect();
        assert_eq!(colors.len(), 2, "the key keeps both colors");
        // The place of a key: the distance and the baseline (P32).
        st.place_key(&path, 'Z', 33.0, 4.0).unwrap();
        assert!(st.place_key(&path, '?', 33.0, 4.0).is_err());
        let k = KeyboardCollection::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let z = k.key('Z').unwrap();
        assert_eq!(z.advance_mm, 33.0);
        assert!((emb_letter::keyboard::below_baseline(z) - 4.0).abs() < 1e-9);
        // Lettering with a red second letter: a key with both colors (P27).
        let f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        let mut l = emb_model::Lettering::new("HI", emb_letter::LetterSource::font_ref(&f), 15.0, Point::ZERO);
        let id = st.doc.edit("letters", |d| {
            let own = d.add_thread("Own", Rgb(1, 2, 3));
            l.edit_mut(1).thread = Some(d.add_thread("Red", Rgb(200, 20, 40)));
            emb_letter::relayout(&mut l, &f);
            d.add_object(own, ObjectKind::Lettering(Box::new(l)))
        });
        st.selection.set(id);
        st.map_selection_to_key(&path, 'Y').unwrap();
        let k = KeyboardCollection::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let of = |k: &KeyboardCollection| -> Vec<Rgb> { k.key('Y').unwrap().objects.iter().map(|o| o.color).collect() };
        assert_eq!(of(&k), [Rgb(1, 2, 3), Rgb(200, 20, 40)]);
        st.keyboard_window.text = "Y".into();
        st.doc.edit("clear", |d| drop(d.remove_object(id)));
        let before = st.doc.design().objects().len();
        st.type_keyboard(&k);
        let d = st.doc.design();
        let typed: Vec<Rgb> = (d.objects()[before..].iter())
            .flat_map(|o| o.sew_threads())
            .map(|t| d.thread(t).unwrap().color)
            .collect();
        assert_eq!(typed, of(&k));
        std::fs::remove_dir_all(dir).ok();
    }

    /// The next save of a file with damaged keys says which keys go (the
    /// review of P32).
    #[test]
    fn damaged_keys_are_said_at_the_next_save() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let dir = std::env::temp_dir().join(format!("emb-kdc-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mine.embkdc");
        std::fs::write(&path, KeyboardCollection::new("Mine", 20.0).to_json()).unwrap();
        st.keyboard_window.text = "A".into();
        st.type_keyboard(&collections()[0].0);
        st.select_all();
        for c in ['X', 'Z'] {
            st.map_selection_to_key(&path, c).unwrap();
        }
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        v["keys"]["X"]["advance_mm"] = serde_json::json!(1e300);
        std::fs::write(&path, v.to_string()).unwrap();
        let k = KeyboardCollection::from_json(&v.to_string()).unwrap();
        assert_eq!((k.damaged.as_slice(), k.keys.len()), (&["X".to_string()][..], 1));
        st.message.clear();
        st.place_key(&path, 'Z', 33.0, 4.0).unwrap();
        assert!(
            st.message.contains("damaged") && st.message.ends_with('X'),
            "{}",
            st.message
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_window_draws() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.keyboard_window.open = true;
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| window(ui.ctx(), &mut st));
            out.textures_delta.clear();
        }
        assert!(st.keyboard_window.open);
    }

    #[test]
    fn the_window_reads_the_collections_once() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.keyboard_window.open = true;
        let ctx = egui::Context::default();
        let frame = |st: &mut AppState| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| window(ui.ctx(), st));
            out.textures_delta.clear();
        };
        frame(&mut st);
        let first = st.keyboard_window.cache.clone().expect("read on the first frame");
        frame(&mut st);
        assert!(
            Arc::ptr_eq(&first, st.keyboard_window.cache.as_ref().unwrap()),
            "not read again"
        );
        // A change of the files reads them again.
        st.keyboard_window.cache = Some(first.clone());
        let dir = std::env::temp_dir().join(format!("emb-kdc-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mine.embkdc");
        std::fs::write(&path, KeyboardCollection::new("Mine", 20.0).to_json()).unwrap();
        st.keyboard_window.text = "A".into();
        st.type_keyboard(&first[0].0);
        st.select_all();
        st.map_selection_to_key(&path, 'Z').unwrap();
        assert!(st.keyboard_window.cache.is_none());
        // Closed, the window keeps nothing.
        st.keyboard_window.open = false;
        st.keyboard_window.cache = Some(first);
        frame(&mut st);
        assert!(st.keyboard_window.cache.is_none());
        std::fs::remove_dir_all(dir).ok();
    }
}
