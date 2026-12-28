//! Stone Lettering (P34 Milestone 3, ADR 0365): the window that makes a text of
//! rhinestones, and the same fields in Object Properties.

use eframe::egui;
use emb_geom::{BBox, Point};
use emb_model::stone_font::{MAX_LETTERS, SLANT_DEG, StoneFont, StoneText, TextSide, WIDTH_PERCENT};
use emb_model::{Bling, BlingLayout, ObjectKind};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The window: the object that it makes.
#[derive(Debug, Default)]
pub struct TextWindow {
    pub open: bool,
    made: Option<Bling>,
    focus: bool,
}

/// The name of a font, and what it is for.
fn font_name(f: StoneFont) -> (&'static str, &'static str) {
    match f {
        StoneFont::Line => (
            tr("Line letters"),
            tr("One line of stones along each stroke of the letters."),
        ),
        StoneFont::Grid => (tr("Grid letters"), tr("Square letters: the stones stand on a grid.")),
    }
}

/// "32 mm (10 rows)".
fn height_label(b: &Bling, rows: u32) -> String {
    let mm = crate::workspace::units().fmt_dec(b.height_of_rows(rows), 1);
    fill("{} ({} rows)", &[&mm, &rows])
}

/// The fields of the text of `b`. `true` after a change. Another text, font or
/// height has other stones: the changes of single stones go.
pub fn fields(ui: &mut egui::Ui, b: &mut Bling, focus: bool) -> bool {
    let step = b.clone();
    let BlingLayout::Text(t) = &mut b.layout else {
        return false;
    };
    let before = t.clone();
    let r = ui.add(
        egui::TextEdit::multiline(&mut t.text)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .char_limit(MAX_LETTERS)
            .hint_text(tr("Type the text. Enter: new line.")),
    );
    if focus {
        r.request_focus();
    }
    let missing = t.missing();
    if !missing.is_empty() {
        let list: String = missing.iter().collect();
        ui.colored_label(
            ui.visuals().warn_fg_color,
            fill("The font does not have these letters: {}", &[&list]),
        );
    }
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Font"));
        let all = StoneFont::ALL.map(|f| {
            let (name, tip) = font_name(f);
            (f, name, tip)
        });
        if crate::kit::choice(ui, &mut t.font, &all) {
            t.rows = t.font.nearest_rows(f64::from(t.rows));
        }
    });
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Height"));
        egui::ComboBox::from_id_salt("stone text height")
            .selected_text(height_label(&step, t.rows))
            .show_ui(ui, |ui| {
                for &rows in t.font.rows() {
                    ui.selectable_value(&mut t.rows, rows, height_label(&step, rows));
                }
            })
            .response
            .on_hover_text(tr(
                "The height of a capital letter. At these heights the letters are good with this stone.",
            ));
    });
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Width"));
        // The stones of the grid cannot go nearer.
        let least = if t.font == StoneFont::Grid {
            100.0
        } else {
            WIDTH_PERCENT.0
        };
        ui.add(
            crate::workspace::drag(&mut t.width_percent)
                .range(least..=WIDTH_PERCENT.1)
                .clamp_existing_to_range(false)
                .max_decimals(0)
                .suffix(" %"),
        )
        .on_hover_text(tr("Wider or narrower letters. The stones keep their distance."));
        ui.label(tr("Slant"));
        ui.add(
            crate::workspace::drag(&mut t.slant_deg)
                .range(SLANT_DEG.0..=SLANT_DEG.1)
                .clamp_existing_to_range(false)
                .max_decimals(0)
                .suffix("°"),
        );
    });
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Letter spacing"));
        ui.add(
            crate::workspace::drag(&mut t.space)
                .range(0.0..=20.0)
                .speed(0.05)
                .clamp_existing_to_range(false)
                .max_decimals(1),
        )
        .on_hover_text(tr("More space between the letters. 1 is the space of one stone."));
        if t.text.trim_end().contains('\n') {
            crate::kit::choice(
                ui,
                &mut t.side,
                &[
                    (TextSide::Left, tr("Left"), ""),
                    (TextSide::Center, tr("Center"), ""),
                    (TextSide::Right, tr("Right"), ""),
                ],
            );
        }
    });
    let changed = *t != before;
    if changed {
        b.edits.clear();
    }
    changed
}

/// The stones of `b` in a box.
fn preview(ui: &mut egui::Ui, b: &Bling) {
    let width = crate::kit::picture_width(ui, 380.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 130.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let stones = b.laid();
    let Some(all) = BBox::from_points(stones.iter().map(|s| s.at)).map(|a| a.expand(b.radius())) else {
        return;
    };
    let room = rect.shrink(8.0);
    let k = (f64::from(room.width()) / all.width()).min(f64::from(room.height()) / all.height());
    let at =
        |p: Point| room.center() + egui::vec2(((p.x - all.center().x) * k) as f32, ((p.y - all.center().y) * k) as f32);
    let r = (b.radius() * k) as f32;
    for s in &stones {
        crate::bling::paint_small(&painter, s, at(s.at), r, k, rect);
    }
}

impl AppState {
    /// Opens or closes the window. It starts with the stone of the tools.
    pub fn toggle_stone_text(&mut self) {
        let w = &mut self.stone_ui.text;
        w.open = !w.open;
        w.focus = w.open;
        if w.made.is_none() {
            let defaults = &self.settings.defaults;
            let text = StoneText::new("Rose", Point::ZERO);
            let mut b = Bling::new(defaults.stone.clone(), BlingLayout::Text(text));
            b.gap_mm = defaults.stone_gap_mm;
            w.made = Some(b);
        }
    }

    /// Adds the text of the window in the middle of the view.
    fn add_stone_text(&mut self, b: Bling) {
        let current = self.current_thread;
        let inv = self.doc.design().rotation_transform().inverse();
        let to = inv.unwrap_or(emb_geom::Transform::IDENTITY).apply(self.view.center);
        let id = self.doc.edit(tr("Add Stone Lettering"), |d| {
            let t = crate::draw::thread_for_new(d, current);
            let id = d.add_object(t, ObjectKind::Bling(Box::new(b)));
            d.center_objects_at(&[id], to);
            id
        });
        self.selection.set(id);
        self.message = tr("Added the letters. Change them in Object Properties.").into();
    }
}

pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.stone_ui.text.open {
        return;
    }
    let Some(mut b) = st.stone_ui.text.made.take() else {
        return;
    };
    let focus = std::mem::take(&mut st.stone_ui.text.focus);
    let mut open = true;
    let mut add = false;
    let id = egui::Id::new("Stone Lettering");
    let window = crate::kit::Window::new(tr("Stone Lettering")).id(id);
    crate::dock::docked(window, ctx, id, st.canvas_rect)
        .open(&mut open)
        .default_width(400.0)
        .show(ctx, |ui| {
            fields(ui, &mut b, focus);
            let mut mine = st.settings.my_stones.clone();
            ui.horizontal_wrapped(|ui| {
                crate::kit::field(ui, tr("Stone"));
                crate::bling::stone_ui(ui, "text_stone", &mut b.stone, &mut mine);
            });
            if mine != st.settings.my_stones {
                let mut s = st.settings.clone();
                s.my_stones = mine;
                st.set_settings(s);
            }
            ui.horizontal(|ui| crate::bling::gap_ui(ui, &mut b.gap_mm));
            preview(ui, &b);
            let n = b.centers().len();
            let size = b.bbox().map_or(String::new(), |a| {
                crate::workspace::units().fmt_size(a.width(), a.height(), 0)
            });
            ui.weak(fill("{} stones, {}", &[&n, &size]));
            add = crate::kit::main_button(ui, n > 0, tr("Add to the Design")).clicked();
        });
    if add {
        st.add_stone_text(b.clone());
    }
    st.stone_ui.text.made = Some(b);
    st.stone_ui.text.open = open && !add;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn bling(h: &Harness) -> Bling {
        match &h.st.doc.design().objects()[0].kind {
            ObjectKind::Bling(b) => (**b).clone(),
            k => panic!("{k:?}"),
        }
    }

    #[test]
    fn letters_go_in_the_design_and_keep_their_text() {
        let mut h = Harness::empty();
        h.st.settings.defaults.stone.ss = 6;
        h.st.toggle_stone_text();
        assert!(h.st.stone_ui.text.open);
        let b = h.st.stone_ui.text.made.clone().unwrap();
        h.st.add_stone_text(b);
        let b = bling(&h);
        assert_eq!(b.stone.ss, 6);
        assert!(matches!(&b.layout, BlingLayout::Text(t) if t.text == "Rose"));
        let mid = b.bbox().unwrap().center();
        assert!(mid.distance(h.st.view.center) < 1e-6);
        assert!(h.st.placed_stones().iter().all(|s| !s.overlaps));
        // One undo step.
        h.st.doc.undo();
        assert!(h.st.doc.design().objects().is_empty());
    }

    #[test]
    fn a_stone_of_a_letter_can_change() {
        let mut h = Harness::empty();
        h.st.toggle_stone_text();
        let b = h.st.stone_ui.text.made.clone().unwrap();
        h.st.add_stone_text(b);
        let mut b = bling(&h);
        let first = b.laid()[0].laid;
        let n = b.laid().len();
        assert_eq!(b.edit_stones(&[first], &emb_model::bling::StoneChange::Remove), 1);
        assert_eq!(b.laid().len(), n - 1);
        // To Single Stones keeps the places.
        let id = h.st.doc.design().objects()[0].id;
        h.st.doc.edit("t", |d| d.to_single_stones(&[id]));
        assert_eq!(h.st.placed_stones().len(), n);
    }
}
