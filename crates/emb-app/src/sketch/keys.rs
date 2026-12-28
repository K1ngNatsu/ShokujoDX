//! The keys of sketch mode (ADR 0232): one letter or digit chooses a
//! command of the Sketch tab, as its button does. These keys work only in
//! sketch mode. `handle_keys` reads them before the keys of the program
//! (ADR 0071), so in a sketch H is the Horizontal constraint, and out of
//! it H is Mirror Left-Right as before. The user changes them in the
//! Sketch Keys window; `Settings::sketch_keys` keeps them (`None`: the
//! defaults).

use std::collections::BTreeMap;

use super::*;
use crate::ribbon::{Cmd, SketchCmd};

/// The commands that can have a key, by their id in the settings, in the
/// order of the Sketch Keys window.
pub const KEYED: &[(&str, SketchCmd)] = {
    use SketchCmd::Tool;
    use SketchTool as T;
    &[
        ("select", Tool(T::Select)),
        ("line", Tool(T::Line)),
        ("spline", Tool(T::Spline)),
        ("rectangle", Tool(T::Rectangle)),
        ("center-rectangle", Tool(T::RectCenter)),
        ("three-point-rectangle", Tool(T::Rect3)),
        ("center-three-point-rectangle", Tool(T::RectCenter3)),
        ("slot", Tool(T::Slot)),
        ("circle", Tool(T::Circle)),
        ("tangent-circle", Tool(T::TangentCircle)),
        ("three-point-arc", Tool(T::Arc3)),
        ("center-arc", Tool(T::ArcCenter)),
        ("tangent-arc", Tool(T::ArcTangent)),
        ("polygon", Tool(T::Polygon)),
        ("point", Tool(T::Point)),
        ("fillet", Tool(T::Fillet)),
        ("chamfer", Tool(T::Chamfer)),
        ("move", Tool(T::Move)),
        ("copy", Tool(T::Copy)),
        ("rotate", Tool(T::Rotate)),
        ("scale", Tool(T::Scale)),
        ("stretch", Tool(T::Stretch)),
        ("trim", Tool(T::Trim)),
        ("extend", Tool(T::Extend)),
        ("split", Tool(T::Split)),
        ("offset", Tool(T::Offset)),
        ("mirror", Tool(T::Mirror)),
        ("rectangular-pattern", Tool(T::RectPattern)),
        ("circular-pattern", Tool(T::CircularPattern)),
        ("dimension", Tool(T::Dimension)),
        ("coincident", Tool(T::Constrain(Kind::Coincident))),
        ("horizontal", Tool(T::Constrain(Kind::Horizontal))),
        ("vertical", Tool(T::Constrain(Kind::Vertical))),
        ("parallel", Tool(T::Constrain(Kind::Parallel))),
        ("perpendicular", Tool(T::Constrain(Kind::Perpendicular))),
        ("collinear", Tool(T::Constrain(Kind::Collinear))),
        ("tangent", Tool(T::Constrain(Kind::Tangent))),
        ("equal", Tool(T::Constrain(Kind::Equal))),
        ("concentric", Tool(T::Constrain(Kind::Concentric))),
        ("midpoint", Tool(T::Constrain(Kind::Midpoint))),
        ("on-curve", Tool(T::Constrain(Kind::OnCurve))),
        ("symmetric", Tool(T::Constrain(Kind::Symmetric))),
        ("fix", Tool(T::Constrain(Kind::Fix))),
        ("auto-dimension", SketchCmd::AutoDimension),
        ("parameters", SketchCmd::Parameters),
        ("relax", SketchCmd::Relax),
        ("relax-mode", SketchCmd::RelaxMode),
        ("construction", SketchCmd::Construction),
        ("centerline", SketchCmd::Centerline),
        ("center-point", SketchCmd::CenterPoint),
        ("regions", Tool(T::Regions)),
        ("finish", SketchCmd::Finish),
    ]
};

/// The keys of a new user: the first letter of the command where it is
/// free.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("line", "L"),
    ("rectangle", "R"),
    ("circle", "C"),
    ("three-point-arc", "A"),
    ("polygon", "G"),
    ("point", "P"),
    ("fillet", "F"),
    ("move", "M"),
    ("trim", "T"),
    ("extend", "E"),
    ("offset", "O"),
    ("dimension", "D"),
    ("horizontal", "H"),
    ("vertical", "V"),
    ("construction", "X"),
];

/// A key that a sketch command can have: a letter or a digit.
pub fn usable(k: egui::Key) -> bool {
    let n = k.name();
    n.len() == 1 && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// The key of a text: one letter (either case) or one digit.
pub fn parse(text: &str) -> Option<egui::Key> {
    let t = text.trim().to_ascii_uppercase();
    egui::Key::from_name(&t).filter(|k| usable(*k))
}

/// The id of a command in the settings.
#[cfg(test)]
pub fn id_of(c: SketchCmd) -> Option<&'static str> {
    KEYED.iter().find(|(_, x)| *x == c).map(|(id, _)| *id)
}

/// The defaults as the settings keep them.
pub fn default_map() -> BTreeMap<String, String> {
    DEFAULTS.iter().map(|(id, k)| (id.to_string(), k.to_string())).collect()
}

/// The keys of the settings `map` (`None`: the defaults): each command
/// with its key, in the order of [`KEYED`]. A key that two commands have
/// goes to the first; an id or a key that the program does not know is
/// left out.
pub fn table(map: Option<&BTreeMap<String, String>>) -> Vec<(SketchCmd, egui::Key)> {
    let defaults = default_map();
    let map = map.unwrap_or(&defaults);
    let mut out: Vec<(SketchCmd, egui::Key)> = Vec::new();
    for (id, c) in KEYED {
        if let Some(k) = map.get(*id).and_then(|t| parse(t))
            && !out.iter().any(|(_, x)| *x == k)
        {
            out.push((*c, k));
        }
    }
    out
}

/// The commands of `map` whose key another command has before them.
pub fn shadowed(map: &BTreeMap<String, String>) -> Vec<&'static str> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for (id, _) in KEYED {
        if let Some(k) = map.get(*id).and_then(|t| parse(t)) {
            if seen.contains(&k) {
                out.push(*id);
            } else {
                seen.push(k);
            }
        }
    }
    out
}

fn keys_id() -> egui::Id {
    egui::Id::new("sketch_keys")
}

/// Keeps the keys of the settings for the frame, so the tooltips and the
/// keyboard help show them (`key_of`).
pub fn publish(ctx: &egui::Context, map: Option<&BTreeMap<String, String>>) {
    let t = table(map);
    ctx.data_mut(|d| d.insert_temp(keys_id(), t));
}

/// The keys of the sketch commands, as the last [`publish`] gave them.
pub fn published(ctx: &egui::Context) -> Vec<(SketchCmd, egui::Key)> {
    ctx.data(|d| d.get_temp(keys_id())).unwrap_or_else(|| table(None))
}

/// The key of the sketch command `c`, as the last [`publish`] gave it.
pub fn key_of(ctx: &egui::Context, c: SketchCmd) -> Option<egui::Key> {
    published(ctx).into_iter().find(|(x, _)| *x == c).map(|(_, k)| k)
}

/// `true` if `key` is a key of a sketch command (the settings of the
/// frame), so in sketch mode it is not the key of another tool.
pub fn is_sketch_key(ctx: &egui::Context, key: egui::Key) -> bool {
    published(ctx).iter().any(|(_, k)| *k == key)
}

/// The sketch commands of the keys that the user pressed in this frame,
/// in their order, taken from the input. A key with a modifier (Shift,
/// Alt, Ctrl or Command) is not a sketch key: Alt+V is Hide. A key that
/// repeats while it is held is taken and does nothing, so a key that
/// switches a setting (X, Construction) does not switch it again and
/// again (the audit of 2026-12-15).
pub(super) fn take(ctx: &egui::Context, table: &[(SketchCmd, egui::Key)]) -> Vec<SketchCmd> {
    ctx.input_mut(|i| {
        let mut out = Vec::new();
        let mut altgr = crate::shortcuts::typed_with_altgr(i).into_iter();
        i.events.retain(|ev| {
            let sign = altgr.next().unwrap_or(false);
            let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = ev
            else {
                return true;
            };
            let Some((c, _)) = table.iter().find(|(_, k)| k == key) else {
                return true;
            };
            if sign || !modifiers.is_none() {
                return true;
            }
            if !repeat {
                out.push(*c);
            }
            false
        });
        out
    })
}

/// The name of a command of the window.
fn name_of(c: SketchCmd) -> &'static str {
    Cmd::Sketch(c).meta().1
}

/// The state of the Sketch Keys window: the text of each field.
#[derive(Debug, Clone, Default)]
pub struct KeysUi {
    pub open: bool,
    pub texts: BTreeMap<&'static str, String>,
}

impl AppState {
    /// Opens or closes the Sketch Keys window.
    pub fn toggle_sketch_keys(&mut self) {
        let map = self.settings.sketch_keys.clone().unwrap_or_else(default_map);
        if let Some(e) = &mut self.sketch {
            e.keys.open = !e.keys.open;
            e.keys.texts = KEYED
                .iter()
                .map(|(id, _)| (*id, map.get(*id).cloned().unwrap_or_default()))
                .collect();
        }
    }

    /// Sets the keys of sketch mode (`None`: the defaults).
    pub fn set_sketch_keys(&mut self, map: Option<BTreeMap<String, String>>) {
        let map = map.filter(|m| *m != default_map());
        let mut s = self.settings.clone();
        s.sketch_keys = map;
        self.set_settings(s);
    }
}

/// The Sketch Keys window: a key for each command of the Sketch tab.
pub(super) fn keys_window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut ui_state) = st.sketch.as_ref().map(|e| e.keys.clone()) else {
        return;
    };
    if !ui_state.open {
        return;
    }
    let id = egui::Id::new("Sketch Keys");
    let mut open = true;
    let mut changed = false;
    let mut defaults = false;
    let height = crate::dock::list_height(st.canvas_rect, 520.0);
    crate::dock::docked(crate::kit::Window::new(tr("Sketch Keys")).id(id), ctx, id, st.canvas_rect)
        .open(&mut open)
        .resizable(false)
        .default_height(height)
        .show(ctx, |ui| {
            ui.weak(tr(
                "A letter or a digit for each command. These keys work only in sketch mode: there they come before the keys of the program.",
            ));
            let map: BTreeMap<String, String> = ui_state
                .texts
                .iter()
                .filter(|(_, t)| !t.trim().is_empty())
                .map(|(id, t)| (id.to_string(), t.trim().to_ascii_uppercase()))
                .collect();
            let shadowed = shadowed(&map);
            egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                egui::Grid::new("sketch_keys_grid").num_columns(2).striped(true).show(ui, |ui| {
                    for (kid, c) in KEYED {
                        ui.label(name_of(*c));
                        let text = ui_state.texts.entry(kid).or_default();
                        let bad = !text.trim().is_empty() && parse(text).is_none();
                        let r = crate::a11y::named(
                            ui.add(egui::TextEdit::singleline(text).desired_width(28.0).char_limit(1)),
                            &fill("The key of {}", &[&name_of(*c)]),
                        );
                        if r.changed() {
                            changed = true;
                        }
                        if bad {
                            ui.colored_label(ui.visuals().warn_fg_color, tr("A letter or a digit"));
                        } else if shadowed.contains(kid) {
                            ui.colored_label(ui.visuals().warn_fg_color, tr("Another command has this key"));
                        }
                        ui.end_row();
                    }
                });
            });
            ui.separator();
            if ui
                .button(tr("Default Keys"))
                .on_hover_text(tr("The keys that the program starts with."))
                .clicked()
            {
                defaults = true;
            }
        });
    if defaults {
        let m = default_map();
        ui_state.texts = KEYED
            .iter()
            .map(|(id, _)| (*id, m.get(*id).cloned().unwrap_or_default()))
            .collect();
        st.set_sketch_keys(None);
    } else if changed {
        let map: BTreeMap<String, String> = ui_state
            .texts
            .iter()
            .filter_map(|(id, t)| parse(t).map(|k| (id.to_string(), k.name().to_string())))
            .collect();
        st.set_sketch_keys(Some(map));
    }
    ui_state.open = open;
    if let Some(e) = &mut st.sketch {
        e.keys = ui_state;
    }
}
