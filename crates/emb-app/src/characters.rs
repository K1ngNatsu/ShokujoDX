//! The Characters window (P27 Milestone 7, ADR 0296): all characters of a
//! font, with a search. A click puts a character in the text at the cursor:
//! in the Lettering window if it is open, else in the selected lettering.
//! With neither, the click opens the Lettering window with the character.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui;
use emb_letter::characters::{self, Group};
use emb_model::{FontRef, ObjectId, ObjectKind};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::lettering::NameSample;

/// The most characters in the list of the last ones.
const MAX_RECENT: usize = 24;
/// The size of a cell of the list, in points.
const CELL: egui::Vec2 = egui::vec2(40.0, 40.0);
/// New pictures of characters in one frame, at most.
const PICTURES_PER_FRAME: usize = 24;

/// The Characters window.
#[derive(Debug, Clone, Default)]
pub struct CharactersWindow {
    pub open: bool,
    pub query: String,
    pub group: Group,
    /// The font whose characters are here.
    font: Option<FontRef>,
    all: Vec<char>,
    pictures: HashMap<char, Option<Arc<NameSample>>>,
}

/// The text of the user where the cursor was last: the target of a
/// character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caret {
    /// `None`: the Lettering window; else the lettering object.
    pub object: Option<ObjectId>,
    field: egui::Id,
    /// The part of the text of a badge (0: the full text).
    pub part: BadgeField,
    /// The characters before the cursor, and those that are selected.
    pub at: usize,
    pub selected: usize,
}

/// The fields of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeField {
    /// One field with all the text.
    #[default]
    All,
    Top,
    Middle,
    Bottom,
}

fn caret_id() -> egui::Id {
    egui::Id::new("lettering_caret")
}

/// Remembers the place of the cursor in the text field `r` while the user
/// types in it.
pub fn remember(ctx: &egui::Context, r: &egui::Response, object: Option<ObjectId>, part: BadgeField) {
    if !r.has_focus() {
        return;
    }
    let state = egui::text_edit::TextEditState::load(ctx, r.id);
    if let Some(c) = state.and_then(|s| s.cursor.char_range()) {
        let (a, b) = (usize::from(c.primary.index), usize::from(c.secondary.index));
        let caret = Caret {
            object,
            field: r.id,
            part,
            at: a.min(b),
            selected: a.abs_diff(b),
        };
        ctx.data_mut(|d| d.insert_temp(caret_id(), caret));
    }
}

/// Puts `c` in `text` for `caret` (`None`, or a caret of another text: at
/// the end), and the cursor after it.
pub fn put_in(ctx: &egui::Context, text: &mut String, object: Option<ObjectId>, badge: bool, c: char) {
    let caret = ctx
        .data(|d| d.get_temp::<Caret>(caret_id()))
        .filter(|k| k.object == object && badge == (k.part != BadgeField::All));
    let insert = |s: &mut String, at: usize, selected: usize| -> usize {
        let chars: Vec<char> = s.chars().collect();
        let at = at.min(chars.len());
        let end = (at + selected).min(chars.len());
        *s = chars[..at].iter().chain([&c]).chain(&chars[end..]).collect();
        at + 1
    };
    let part = match (badge, caret) {
        (false, _) => BadgeField::All,
        (true, Some(k)) => k.part,
        (true, None) => BadgeField::Top,
    };
    let (at, selected) = caret.map_or((usize::MAX - 1, 0), |k| (k.at, k.selected));
    let after = if part == BadgeField::All {
        insert(text, at, selected)
    } else {
        let (mut top, mut middle, mut bottom) = crate::letter_control::badge_parts(text);
        let field = match part {
            BadgeField::Middle => &mut middle,
            BadgeField::Bottom => &mut bottom,
            _ => &mut top,
        };
        let after = insert(field, at, selected);
        *text = crate::letter_control::badge_text(&top, &middle, &bottom);
        after
    };
    if let Some(mut k) = caret {
        (k.at, k.selected) = (after, 0);
        ctx.data_mut(|d| d.insert_temp(caret_id(), k));
        if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, k.field) {
            let cursor = egui::text::CCursor::new(after);
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(cursor)));
            state.store(ctx, k.field);
        }
    }
}

impl AppState {
    /// Opens the Characters window.
    pub fn open_characters(&mut self) {
        self.characters_window.open = true;
    }

    /// The selected lettering that has a text.
    fn text_object(&self) -> Option<ObjectId> {
        let id = self.selection.single()?;
        match &self.doc.design().object(id)?.kind {
            ObjectKind::Lettering(l) if !l.from_shapes() => Some(id),
            _ => None,
        }
    }

    /// The font of the text that gets the characters.
    fn characters_font(&self) -> FontRef {
        if let Some(d) = &self.lettering_dialog {
            return d.font.clone();
        }
        let of = |id| match &self.doc.design().object(id)?.kind {
            ObjectKind::Lettering(l) => Some(l.font.clone()),
            _ => None,
        };
        self.text_object()
            .and_then(of)
            .unwrap_or_else(|| self.letter_font.clone())
    }

    /// Puts `c` in the text at the cursor, and in the list of the last
    /// characters.
    pub fn put_character(&mut self, ctx: &egui::Context, c: char) {
        let recent = &self.settings.recent_characters;
        let list: String = std::iter::once(c)
            .chain(recent.chars().filter(|&x| x != c))
            .take(MAX_RECENT)
            .collect();
        self.settings.recent_characters = list;
        if self.lettering_dialog.is_none() {
            if let Some(id) = self.text_object() {
                self.put_in_object(ctx, id, c);
                return;
            }
            self.start_lettering();
        }
        if let Some(d) = &mut self.lettering_dialog {
            put_in(ctx, &mut d.text, None, d.badge, c);
        }
    }

    fn put_in_object(&mut self, ctx: &egui::Context, id: ObjectId, c: char) {
        let Some(ObjectKind::Lettering(l)) = self.doc.design().object(id).map(|o| &o.kind) else {
            return;
        };
        let l = (**l).clone();
        let mut n = l.clone();
        let badge = n.baseline.is_badge() && !n.direction.is_stacked();
        put_in(ctx, &mut n.text, Some(id), badge, c);
        crate::lettering::change_lettering(self, id, &l, n, false, false);
    }
}

/// The name of a character for its tooltip and for the search, or "" if
/// the program has none.
pub fn name(c: char) -> String {
    let own = match c {
        '€' => tr("Euro"),
        '£' => tr("Pound"),
        '¥' => tr("Yen"),
        '$' => tr("Dollar"),
        '¢' => tr("Cent"),
        '&' => tr("And sign"),
        '@' => tr("At sign"),
        '#' => tr("Number sign"),
        '№' => tr("Number sign"),
        '%' | '‰' => tr("Percent"),
        '©' => tr("Copyright"),
        '®' => tr("Registered"),
        '™' => tr("Trademark"),
        '°' => tr("Degree"),
        '♥' | '♡' | '❤' => tr("Heart"),
        '★' | '☆' | '*' => tr("Star"),
        '♦' | '◆' | '◇' => tr("Diamond"),
        '♣' => tr("Club"),
        '♠' => tr("Spade"),
        '♪' | '♫' => tr("Music note"),
        '✓' | '✔' => tr("Check mark"),
        '•' | '·' => tr("Bullet"),
        '–' | '—' | '-' => tr("Dash"),
        '…' => tr("Three dots"),
        '"' | '\'' | '‘' | '’' | '‚' | '“' | '”' | '„' | '«' | '»' | '‹' | '›' => {
            tr("Quotation mark")
        }
        '(' | ')' | '[' | ']' | '{' | '}' => tr("Bracket"),
        '¿' | '?' => tr("Question mark"),
        '¡' | '!' => tr("Exclamation mark"),
        '+' | '−' | '×' | '÷' | '=' | '±' => tr("Math sign"),
        '←' | '→' | '↑' | '↓' | '↔' => tr("Arrow"),
        '¼' | '½' | '¾' | '⅓' | '⅔' | '⅛' | '⅜' | '⅝' | '⅞' => tr("Fraction"),
        '§' => tr("Section sign"),
        '¶' => tr("Paragraph sign"),
        _ => "",
    };
    if !own.is_empty() {
        return own.to_string();
    }
    let accent = match characters::accent(c) {
        Some('\u{300}') => tr("Grave accent"),
        Some('\u{301}') => tr("Acute accent"),
        Some('\u{302}') => tr("Circumflex"),
        Some('\u{303}') => tr("Tilde"),
        Some('\u{308}') => tr("Umlaut"),
        Some('\u{30A}') => tr("Ring"),
        Some('\u{327}') => tr("Cedilla"),
        Some('\u{328}') => tr("Ogonek"),
        Some('\u{30C}') => tr("Caron"),
        Some('\u{304}') => tr("Macron"),
        Some('\u{306}') => tr("Breve"),
        Some('\u{307}') => tr("Dot"),
        Some('\u{30B}') => tr("Double acute accent"),
        _ => return String::new(),
    };
    format!("{} · {accent}", characters::base(c))
}

fn group_name(g: Group) -> &'static str {
    match g {
        Group::All => tr("All characters"),
        Group::Letters => tr("Letters"),
        Group::Accents => tr("Letters with accents"),
        Group::Numbers => tr("Numbers"),
        Group::Punctuation => tr("Punctuation"),
        Group::Symbols => tr("Symbols"),
        Group::EastAsian => tr("Japanese, Chinese, Korean"),
    }
}

impl CharactersWindow {
    /// The characters that the window shows.
    fn shown(&self) -> Vec<char> {
        let of_group: Vec<char> = self.all.iter().copied().filter(|&c| self.group.has(c)).collect();
        characters::find(&of_group, &self.query, name)
    }
}

/// The button that opens the window, next to a text field.
pub fn button(ui: &mut egui::Ui, st: &mut AppState) {
    let tip = tr("All characters of the font: accents, symbols and more. A click puts one in the text at the cursor.");
    if ui.button(tr("Characters…")).on_hover_text(tip).clicked() {
        st.open_characters();
    }
}

/// One character as a button. `None`: the picture is not made yet, or the
/// character has none.
fn cell(ui: &mut egui::Ui, c: char, picture: Option<&NameSample>) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(CELL, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let v = ui.style().interact(&r);
        ui.painter().rect_filled(rect, v.corner_radius, v.weak_bg_fill);
        match picture {
            Some(s) => crate::lettering::paint_sample(ui, rect.shrink(7.0), s, v.text_color(), true),
            None => {
                let font = egui::FontId::proportional(20.0);
                ui.painter()
                    .text(rect.center(), egui::Align2::CENTER_CENTER, c, font, v.text_color());
            }
        }
    }
    let n = name(c);
    let code = format!("U+{:04X}", u32::from(c));
    let text = if n.is_empty() {
        format!("{c}  {code}")
    } else {
        format!("{c}  {code}  {n}")
    };
    crate::a11y::named(r, &text).on_hover_text(text)
}

/// The Characters window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.characters_window.open {
        return;
    }
    let font = st.characters_font();
    let any = st.fonts.get(&font);
    if st.characters_window.font.as_ref().is_none_or(|f| !f.same(&font)) {
        let w = &mut st.characters_window;
        w.pictures.clear();
        w.all = any.as_ref().map(|f| f.source().characters()).unwrap_or_default();
        // A font that is not loaded yet is looked for again.
        w.font = any.as_ref().map(|_| font.clone());
    }
    let mut open = true;
    let mut picked = None;
    let window = crate::kit::Window::new(tr("Characters")).id(egui::Id::new("Characters"));
    crate::dock::docked(window, ctx, egui::Id::new("Characters"), st.canvas_rect)
        .open(&mut open)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.weak(font.label());
            let w = &mut st.characters_window;
            crate::kit::row(ui, |ui| {
                crate::kit::field(ui, tr("Search")).on_hover_text(tr(
                    "Type a letter to see it with all its accents, a name such as heart or euro, or a code such as U+00E9.",
                ));
                ui.add(egui::TextEdit::singleline(&mut w.query).desired_width(150.0));
                crate::kit::next_line(ui);
                egui::ComboBox::from_id_salt("characters_group")
                    .selected_text(group_name(w.group))
                    .show_ui(ui, |ui| {
                        for g in Group::ALL {
                            // Only the groups that the font has.
                            if g == Group::All || w.all.iter().any(|&c| g.has(c)) {
                                ui.selectable_value(&mut w.group, g, group_name(g));
                            }
                        }
                    });
            });
            let mut budget = PICTURES_PER_FRAME;
            let mut one = |ui: &mut egui::Ui, w: &mut CharactersWindow, c: char| {
                if !w.pictures.contains_key(&c) && budget > 0 {
                    budget -= 1;
                    let made = any
                        .as_ref()
                        .and_then(|f| crate::lettering::name_sample(f, c.encode_utf8(&mut [0; 4])));
                    w.pictures.insert(c, made.map(Arc::new));
                }
                let picture = w.pictures.get(&c).cloned().flatten();
                if !w.pictures.contains_key(&c) {
                    ui.ctx().request_repaint();
                }
                if cell(ui, c, picture.as_deref()).clicked() {
                    picked = Some(c);
                }
            };
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            let columns = (((ui.available_width() - 14.0) / (CELL.x + 4.0)).floor() as usize).max(1);
            let recent: Vec<char> = st
                .settings
                .recent_characters
                .chars()
                .filter(|c| w.all.binary_search(c).is_ok())
                .take(columns)
                .collect();
            if !recent.is_empty() {
                ui.weak(tr("Used last"));
                crate::kit::row(ui, |ui| {
                    for c in recent {
                        one(ui, w, c);
                    }
                });
                ui.separator();
            }
            let shown = w.shown();
            if shown.is_empty() {
                ui.weak(if w.all.is_empty() {
                    tr("This font is not on this computer.")
                } else {
                    tr("The font has no such character.")
                });
                return;
            }
            ui.weak(fill("{} characters", &[&shown.len()]));
            egui::ScrollArea::vertical()
                .max_height(crate::dock::list_height(st.canvas_rect, 320.0))
                .auto_shrink([false, true])
                .show_rows(ui, CELL.y, shown.len().div_ceil(columns), |ui, rows| {
                    for row in rows {
                        crate::kit::row(ui, |ui| {
                            for &c in shown.iter().skip(row * columns).take(columns) {
                                one(ui, w, c);
                            }
                        });
                    }
                });
        });
    if !open {
        st.characters_window.open = false;
    }
    if let Some(c) = picked {
        st.put_character(ctx, c);
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Point;
    use emb_model::Lettering;

    use super::*;
    use crate::test_util::Harness;

    /// The done-when of P27 Milestone 7: each character of a font goes in
    /// a text with no keyboard.
    #[test]
    fn each_character_of_a_font_goes_in_with_a_click() {
        let mut h = Harness::empty();
        let ctx = egui::Context::default();
        let font = h.st.fonts.default_font().unwrap();
        let mut l = Lettering::new("ab", font.source().font_ref(), 15.0, Point::ZERO);
        emb_letter::relayout(&mut l, font.source());
        let id = h.st.doc.edit("add", |d| {
            let t = d.add_thread("Blue", emb_model::Rgb(1, 2, 3));
            d.add_object(t, ObjectKind::Lettering(Box::new(l)))
        });
        h.st.selection.set(id);
        let all = font.source().characters();
        assert!(all.len() > 90);
        for (k, &c) in all.iter().enumerate().take(120) {
            h.st.put_character(&ctx, c);
            let Some(ObjectKind::Lettering(l)) = h.st.doc.design().object(id).map(|o| &o.kind) else {
                panic!()
            };
            assert_eq!(l.text.chars().last(), Some(c), "no cursor: at the end");
            assert_eq!(l.letters.len(), 3 + k, "{c:?} is a letter");
        }
        assert_eq!(h.st.settings.recent_characters.chars().count(), MAX_RECENT);
        assert_eq!(
            h.st.settings.recent_characters.chars().next(),
            Some(all[119.min(all.len() - 1)])
        );
        // Each click is one undo step.
        let text = |st: &AppState| match st.doc.design().object(id).map(|o| &o.kind) {
            Some(ObjectKind::Lettering(l)) => l.text.clone(),
            _ => String::new(),
        };
        let before = text(&h.st);
        h.st.put_character(&ctx, 'x');
        assert_ne!(text(&h.st), before);
        h.st.doc.undo();
        assert_eq!(text(&h.st), before);
    }

    #[test]
    fn a_character_goes_to_the_cursor_and_over_the_selection() {
        let ctx = egui::Context::default();
        let caret = |part, at, selected| Caret {
            object: None,
            field: egui::Id::new("t"),
            part,
            at,
            selected,
        };
        let set = |k: Caret| ctx.data_mut(|d| d.insert_temp(caret_id(), k));
        let mut t = "añb\nc".to_string();
        set(caret(BadgeField::All, 2, 0));
        put_in(&ctx, &mut t, None, false, 'é');
        put_in(&ctx, &mut t, None, false, 'è');
        assert_eq!(t, "añéèb\nc", "one after the other");
        set(caret(BadgeField::All, 1, 3));
        put_in(&ctx, &mut t, None, false, 'X');
        assert_eq!(t, "aXb\nc");
        // A cursor after the end, and one of another text.
        set(caret(BadgeField::All, 99, 9));
        put_in(&ctx, &mut t, None, false, '!');
        assert_eq!(t, "aXb\nc!");
        set(caret(BadgeField::All, 0, 0));
        put_in(&ctx, &mut t, Some(ObjectId(7)), false, '?');
        assert_eq!(t, "aXb\nc!?");
        // The bottom of a badge.
        let mut t = "TOP\nMID\nLOW".to_string();
        set(caret(BadgeField::Bottom, 1, 0));
        put_in(&ctx, &mut t, None, true, '★');
        assert_eq!(t, "TOP\nMID\nL★OW");
    }
}
