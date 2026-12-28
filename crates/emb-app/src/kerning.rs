//! The Kerning window (P27 Milestone 1, ADR 0291): the kerning table of the
//! user for a font. The table is a file in the folder `kerning` of the
//! user's fonts, not a change of the font. Lettering in the font that is in
//! the design is laid out again, as one undo step.

use std::path::PathBuf;

use eframe::egui;
use emb_letter::kerning::{self, KerningTable};
use emb_model::{FontRef, Lettering, MergeKey, ObjectId, ObjectKind};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The folder of the kerning tables, in the folder of the user's fonts.
pub const KERNING_DIR: &str = "kerning";

/// The Kerning window.
#[derive(Debug, Clone, Default)]
pub struct KerningWindow {
    pub open: bool,
    /// The table that the window shows (its font is the font of the
    /// window).
    table: Option<KerningTable>,
    /// The two letters of the field for a new pair.
    pair: String,
    percent: f64,
    /// The fonts with a table, for **Copy from**.
    others: Vec<FontRef>,
    /// The table changed and is not in its file yet (a field is in a drag).
    dirty: bool,
    message: Option<String>,
}

impl AppState {
    /// The folder of the kerning tables. The font library reads it from now
    /// on.
    fn kerning_dir(&mut self) -> Result<PathBuf, String> {
        if let Some(d) = &self.fonts.kerning_dir {
            return Ok(d.clone());
        }
        // The tests do not write in the folders of the user.
        if cfg!(test) {
            return Err(String::new());
        }
        let dir = self.alphabets_dir()?.join(KERNING_DIR);
        self.fonts.kerning_dir = Some(dir.clone());
        Ok(dir)
    }

    /// Opens the Kerning window for the font of the selected lettering, or
    /// for the font of the last lettering.
    pub fn open_kerning(&mut self) {
        let font = self
            .kerning_lettering()
            .map_or_else(|| self.letter_font.clone(), |(_, l)| l.font.clone());
        self.kerning_window.open = true;
        self.kerning_window.message = None;
        self.show_kerning_of(&font);
    }

    /// The first selected lettering in a font.
    fn kerning_lettering(&self) -> Option<(ObjectId, &Lettering)> {
        let d = self.doc.design();
        self.selection.ids().iter().find_map(|id| match &d.object(*id)?.kind {
            ObjectKind::Lettering(l) if !l.from_shapes() => Some((*id, &**l)),
            _ => None,
        })
    }

    pub fn show_kerning_of(&mut self, font: &FontRef) {
        let dir = self.kerning_dir().ok();
        let w = &mut self.kerning_window;
        w.table = Some(
            dir.as_ref()
                .and_then(|d| kerning::table_in(d, font))
                .unwrap_or_else(|| KerningTable::new(font.clone())),
        );
        w.others = dir.map(|d| tables(&d)).unwrap_or_default();
        w.dirty = false;
    }

    /// Uses `table` for its font: the lettering of the design in this font
    /// is laid out again (with `change`, after a change of its own). The
    /// steps of one drag (`merging`) are one undo step; the file is written
    /// at the end of it.
    fn use_kerning(&mut self, table: KerningTable, merging: bool, change: impl Fn(ObjectId, &mut Lettering)) {
        self.fonts.set_kerning(&table);
        let font = self.fonts.get(&table.font);
        let ids: Vec<(ObjectId, Lettering)> = self
            .doc
            .design()
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) if !l.from_shapes() && l.font.same(&table.font) => Some((o.id, (**l).clone())),
                _ => None,
            })
            .collect();
        let mut new = Vec::new();
        if let Some(font) = &font {
            for (id, old) in ids {
                let mut n = old.clone();
                change(id, &mut n);
                emb_letter::relayout(&mut n, font.source());
                let moved = old.middle().and_then(|m| n.keep_middle(m));
                if n.letters != old.letters || n.edits != old.edits {
                    new.push((id, n, moved));
                }
            }
        }
        let key = MergeKey::new("kerning-table");
        if !new.is_empty() {
            self.doc.edit_merged(tr("Change kerning"), key.clone(), |d| {
                for (id, n, moved) in new {
                    if let Some(o) = d.object_mut(id) {
                        o.kind = ObjectKind::Lettering(Box::new(n));
                        crate::lettering::move_ends(o, moved);
                    }
                }
            });
        }
        self.kerning_window.dirty = merging;
        if !merging {
            self.doc.end_merge_of(&key);
            let saved = self.kerning_dir().and_then(|d| table.save_in(&d).map(|()| d));
            match saved {
                Ok(d) => self.kerning_window.others = tables(&d),
                Err(e) => self.kerning_window.message = Some(e),
            }
        }
        self.kerning_window.table = Some(table);
    }

    /// Puts the kerning by hand of the selected lettering in the table of
    /// its font, and takes it off the letters: the text looks the same, and
    /// each other text in the font gets the same pairs.
    pub fn kerning_from_lettering(&mut self) {
        let Some((id, l)) = self.kerning_lettering() else {
            return;
        };
        let l = l.clone();
        if self.kerning_window.table.as_ref().is_none_or(|t| !t.font.same(&l.font)) {
            self.show_kerning_of(&l.font);
        }
        let Some(mut t) = self.kerning_window.table.clone() else {
            return;
        };
        let before = t.clone();
        let pairs = t.take_from(&l);
        if pairs.is_empty() {
            self.kerning_window.message = Some(
                tr("The selected lettering has no kerning by hand. Reshape tool: Shift+drag the diamond of a letter.")
                    .into(),
            );
            return;
        }
        self.use_kerning(t.clone(), false, |x, n| {
            if x == id {
                t.keep_letters(&before, n);
            }
        });
        let list: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{b}")).collect();
        self.kerning_window.message = Some(fill("In the table now: {}", &[&list.join(", ")]));
    }

    /// Adds the pairs of the table of the font `from` to the table of the
    /// window. A pair that is in both takes the value of `from`.
    fn copy_kerning(&mut self, from: &FontRef) {
        let other = self.kerning_dir().ok().and_then(|d| kerning::table_in(&d, from));
        let (Some(other), Some(mut t)) = (other, self.kerning_window.table.clone()) else {
            return;
        };
        t.pairs.extend(other.pairs);
        self.use_kerning(t, false, |_, _| {});
    }
}

/// The fonts that have a table in `dir`, by name.
fn tables(dir: &std::path::Path) -> Vec<FontRef> {
    let mut v: Vec<FontRef> = emb_geom::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| KerningTable::load(&e.path()).ok())
        .map(|t| t.font)
        .collect();
    v.sort_by_key(FontRef::label);
    v
}

/// The two letters of `text`, with no spaces round them if there are more
/// than two characters.
fn typed_pair(text: &str) -> Option<(char, char)> {
    kerning::pair_of(text).or_else(|| kerning::pair_of(text.trim()))
}

/// The Kerning window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.kerning_window.open {
        return;
    }
    let Some(table) = st.kerning_window.table.clone() else {
        st.kerning_window.open = false;
        return;
    };
    let mut open = true;
    let mut font = table.font.clone();
    let mut new = table.clone();
    let (mut drag, mut take, mut copy) = (false, false, None);
    let window = crate::kit::Window::new(tr("Kerning")).id(egui::Id::new("Kerning"));
    crate::dock::docked(window, ctx, egui::Id::new("Kerning"), st.canvas_rect)
        .open(&mut open)
        .default_width(340.0)
        .show(ctx, |ui| {
            ui.add(
                egui::Label::new(tr(
                    "The space between two letters, for all lettering in this font. The values are in percent of the height of the letters and add to the kerning of the font.",
                ))
                .wrap(),
            );
            crate::lettering::font_picker(ui, st, &mut font, "kerning");
            let w = &mut st.kerning_window;
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("New pair"))
                    .on_hover_text(tr("Two letters, for example AV. Large and small letters are different pairs."));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut w.pair)
                        .desired_width(48.0)
                        .hint_text("AV"),
                );
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                percent(ui, &mut w.percent);
                let pair = typed_pair(&w.pair);
                let add = ui.add_enabled(pair.is_some() && w.percent != 0.0, egui::Button::new(tr("Add Pair")));
                if let Some((a, b)) = pair
                    && (add.clicked() || (enter && w.percent != 0.0))
                {
                    new.set(a, b, w.percent);
                    w.pair.clear();
                    r.request_focus();
                }
            });
            ui.separator();
            if new.pairs.is_empty() {
                ui.weak(tr("The table has no pairs yet."));
            } else {
                egui::ScrollArea::vertical()
                    .max_height(crate::dock::list_height(st.canvas_rect, 260.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| drag |= pair_rows(ui, &mut new));
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let selected = st.kerning_lettering().is_some();
                take = ui
                    .add_enabled(selected, egui::Button::new(tr("Take from Lettering")))
                    .on_hover_text(tr(
                        "Put the kerning by hand of the selected lettering in the table of its font. The lettering looks the same.",
                    ))
                    .on_disabled_hover_text(tr("Select lettering first."))
                    .clicked();
                let others: Vec<FontRef> =
                    st.kerning_window.others.iter().filter(|f| !f.same(&table.font)).cloned().collect();
                ui.add_enabled_ui(!others.is_empty(), |ui| {
                    egui::ComboBox::from_id_salt("kerning_copy")
                        .selected_text(tr("Copy from Font"))
                        .show_ui(ui, |ui| {
                            for f in others {
                                if ui.selectable_label(false, f.label()).clicked() {
                                    copy = Some(f);
                                }
                            }
                        })
                        .response
                        .on_hover_text(tr("Add the pairs of the table of another font."))
                        .on_disabled_hover_text(tr("No other font has a table."));
                });
            });
            if let Some(m) = &st.kerning_window.message {
                ui.add(egui::Label::new(m).wrap());
            }
        });
    let burst = crate::number_field::in_burst(ctx);
    if new != table || (st.kerning_window.dirty && !drag && !burst) {
        st.kerning_window.message = None;
        st.use_kerning(new, drag || burst, |_, _| {});
    }
    if take {
        st.kerning_from_lettering();
    } else if let Some(f) = copy {
        st.copy_kerning(&f);
    } else if !font.same(&table.font) {
        st.kerning_window.message = None;
        st.show_kerning_of(&font);
    }
    st.kerning_window.open &= open;
}

/// The field of a change in percent of the height.
fn percent(ui: &mut egui::Ui, v: &mut f64) -> egui::Response {
    ui.add(
        crate::workspace::drag(v)
            .range(-50.0..=50.0)
            .clamp_existing_to_range(false)
            .speed(0.1)
            .max_decimals(1)
            .suffix(" %"),
    )
}

/// The pairs of the table. Returns `true` while a field is dragged.
fn pair_rows(ui: &mut egui::Ui, t: &mut KerningTable) -> bool {
    let mut drag = false;
    let mut set = None;
    for (key, value) in &t.pairs {
        let Some((a, b)) = kerning::pair_of(key) else { continue };
        ui.horizontal(|ui| {
            crate::kit::field(ui, egui_pair(a, b));
            let mut v = *value;
            let r = percent(ui, &mut v);
            drag |= crate::number_field::dragging(&r);
            if v != *value {
                set = Some((a, b, v));
            }
            let trash = ui.small_button(egui_phosphor::regular::TRASH);
            if crate::a11y::named(trash, tr("Remove"))
                .on_hover_text(tr("Remove"))
                .clicked()
            {
                set = Some((a, b, 0.0));
            }
        });
    }
    if let Some((a, b, v)) = set {
        t.set(a, b, v);
    }
    drag
}

/// A pair as text: a space shows as an open box.
fn egui_pair(a: char, b: char) -> String {
    [a, b]
        .iter()
        .map(|c| if c.is_whitespace() { '\u{2423}' } else { *c })
        .collect()
}

#[cfg(test)]
mod tests {
    use emb_geom::Point;

    use super::*;
    use crate::lettering::LetteringDialog;
    use crate::test_util::Harness;

    fn widths(st: &AppState) -> Vec<f64> {
        st.doc
            .design()
            .objects()
            .iter()
            .map(|o| o.kind.control_bbox().unwrap().width())
            .collect()
    }

    /// The table of the user goes to a file, moves the letters of all the
    /// lettering in the font, and is one undo step; another font can take
    /// it.
    #[test]
    fn a_pair_changes_the_lettering_in_the_font_and_goes_to_another_font() {
        let dir = std::env::temp_dir().join(format!("emb-kerning-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut h = Harness::empty();
        h.st.fonts.kerning_dir = Some(dir.clone());
        let block = FontRef::embroidery("Block Sans", "");
        let lato = FontRef::new("Lato", "Bold");
        for (y, font) in [(0.0, &block), (30.0, &block), (60.0, &lato)] {
            h.st.add_lettering(LetteringDialog::new(Point::new(0.0, y), "HIH", font.clone(), 20.0));
        }
        h.st.selection.set(h.st.doc.design().objects()[0].id);
        h.st.open_kerning();
        assert!(h.st.kerning_window.table.as_ref().unwrap().font.same(&block));
        let before = widths(&h.st);
        let mut t = h.st.kerning_window.table.clone().unwrap();
        t.set('H', 'I', 20.0);
        h.st.use_kerning(t, false, |_, _| {});
        let after = widths(&h.st);
        for (k, want) in [4.0, 4.0, 0.0].iter().enumerate() {
            assert!((after[k] - before[k] - want).abs() < 1e-6, "{before:?} {after:?}");
        }
        assert!(kerning::table_in(&dir, &block).is_some());
        // One undo step for all of them.
        h.st.undo();
        assert_eq!(widths(&h.st), before);
        h.st.redo();
        // The kerning by hand of the Lato lettering goes into its table: the
        // text looks the same.
        let id = h.st.doc.design().objects()[2].id;
        let font = h.st.fonts.get(&lato).unwrap();
        h.st.doc.edit("kern", |d| {
            if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
                l.edit_mut(1).kern_mm = 3.0;
                emb_letter::relayout(l, font.source());
            }
        });
        let by_hand = widths(&h.st)[2];
        h.st.selection.set(id);
        h.st.kerning_from_lettering();
        assert_eq!(h.st.kerning_window.table.as_ref().unwrap().get('H', 'I'), 15.0);
        assert!((widths(&h.st)[2] - by_hand).abs() < 1e-6);
        match &h.st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => assert!(l.edits.is_empty()),
            _ => unreachable!(),
        }
        // Copy the table of Block Sans to Lato.
        h.st.copy_kerning(&block);
        assert_eq!(h.st.kerning_window.table.as_ref().unwrap().get('H', 'I'), 20.0);
        // A new library reads the tables with the fonts.
        let mut lib = crate::lettering::FontLibrary::default();
        lib.kerning_dir = Some(dir.clone());
        assert_eq!(
            lib.get(&lato).unwrap().source().pair_change('H', 'I'),
            0.2 * lib.get(&lato).unwrap().source().cap_height()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_window_draws() {
        let mut h = Harness::new();
        h.st.fonts.kerning_dir = Some(std::env::temp_dir().join("emb-kerning-none"));
        h.st.open_kerning();
        h.frame(Vec::new());
        h.frame(Vec::new());
        assert!(h.st.kerning_window.open);
    }

    /// The review of P27: Take from Lettering does not move the letters of the
    /// text, with a second same pair, and with its kerning off.
    #[test]
    fn take_from_lettering_moves_no_letter() {
        let dir = std::env::temp_dir().join(format!("emb-kerning-take-{}", std::process::id()));
        for kerning in [true, false] {
            let _ = std::fs::remove_dir_all(&dir);
            let mut h = Harness::empty();
            h.st.fonts.kerning_dir = Some(dir.clone());
            let block = FontRef::embroidery("Block Sans", "");
            let mut l = Lettering::new("AWAW", block.clone(), 20.0, emb_geom::Point::ZERO);
            l.kerning = kerning;
            l.edit_mut(3).kern_mm = -5.0;
            let font = h.st.fonts.get(&block).unwrap();
            emb_letter::relayout(&mut l, font.source());
            let id = h.st.doc.edit("add", |d| {
                let t = d.add_thread("Blue", emb_model::Rgb(20, 60, 140));
                d.add_object(t, ObjectKind::Lettering(Box::new(l)))
            });
            let left = |h: &Harness| -> Vec<f64> {
                let ObjectKind::Lettering(l) = &h.st.doc.design().object(id).unwrap().kind else {
                    panic!()
                };
                l.letters
                    .iter()
                    .map(|x| x.parts[0].control_bbox().unwrap().min.x)
                    .collect()
            };
            let before = left(&h);
            h.st.selection.set(id);
            h.st.kerning_from_lettering();
            assert_eq!(h.st.kerning_window.table.as_ref().unwrap().get('A', 'W'), -25.0);
            for (a, b) in before.iter().zip(left(&h)) {
                assert!((a - b).abs() < 0.01, "{kerning}: {before:?} {:?}", left(&h));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
