//! The Effects sections of Object Properties (P5 Milestone 6): hand stitch,
//! cording, corners, auto jump, fractional and auto spacing, accordion
//! spacing (preset and custom profiles), jagged edge, trapunto and pull
//! compensation for each side and as a percent.

use crate::workspace::Length;
use std::ops::RangeInclusive;

use eframe::egui;
use emb_model::{
    Accordion, Cord, Corner, FillParams, HandLook, LineBorder, MergeKey, ObjectId, ObjectKind, RunningParams,
    SatinParams,
};

use crate::app::AppState;
use crate::i18n::tr;
use crate::stitch_types::column_params;
use crate::words;

/// What the slider of an effect shows: the key of its undo step, its
/// label and tooltip, its range and its unit.
struct Effect<'a> {
    key: &'a str,
    label: &'a str,
    help: &'a str,
    range: RangeInclusive<f64>,
    suffix: &'a str,
}

/// The room for the value of a slider, screen points.
const VALUE_WIDTH: f32 = 72.0;

/// A slider for an effect. A drag is one undo step.
fn slider(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    effect: Effect,
    value: f64,
    set: impl FnOnce(&mut ObjectKind, f64),
) {
    let Effect {
        key,
        label,
        help,
        range,
        suffix,
    } = effect;
    let mut v = value;
    ui.horizontal(|ui| {
        ui.label(label).on_hover_text(help);
        // A long label in an inner part: the slider gets shorter, so the
        // value stays in the panel.
        let left = ui.available_width() - VALUE_WIDTH;
        let width = &mut ui.spacing_mut().slider_width;
        *width = left.clamp(30.0, width.max(30.0));
        let resp = ui.add(
            crate::workspace::slider(&mut v, range)
                .clamping(egui::SliderClamping::Edits)
                .unit_decimals(suffix, 2),
        );
        if resp.changed() {
            st.doc.edit_merged(
                crate::i18n::fill("Change {}", &[&crate::i18n::in_sentence(label)]),
                MergeKey::new(format!("{}:fx:{key}", id.0)),
                |d| {
                    if let Some(o) = d.object_mut(id) {
                        set(&mut o.kind, v);
                    }
                },
            );
            if !crate::number_field::dragging(&resp) {
                st.doc.end_merge();
            }
        }
        if resp.drag_stopped() {
            st.doc.end_merge();
        }
    });
}

/// A checkbox for an effect: one undo step.
fn check(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    label: &str,
    help: &str,
    value: bool,
    set: impl FnOnce(&mut ObjectKind, bool),
) {
    let mut v = value;
    if ui.checkbox(&mut v, label).on_hover_text(help).changed() {
        st.doc.edit(format!("{} {}", label, if v { "on" } else { "off" }), |d| {
            if let Some(o) = d.object_mut(id) {
                set(&mut o.kind, v);
            }
        });
    }
}

fn fill_params(k: &mut ObjectKind) -> Option<&mut FillParams> {
    match k {
        ObjectKind::Fill { params, .. } => Some(params),
        _ => None,
    }
}

fn run_params(k: &mut ObjectKind) -> Option<&mut RunningParams> {
    match k {
        ObjectKind::Running { params, .. } => Some(params),
        _ => None,
    }
}

/// Gives an object an accordion profile, in its column or fill settings.
fn set_accordion(k: &mut ObjectKind, a: Option<Accordion>) {
    if let ObjectKind::Fill { params, .. } = k {
        params.set_accordion(a);
    } else if let Some(c) = column_params(k) {
        c.accordion = a;
    }
}

/// The accordion spacing, or for a layer of a blend where its density is.
fn spacing_profile(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, a: Option<&Accordion>, share: bool) {
    if !share {
        accordion_ui(ui, st, id, &a.cloned());
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Layer of a blend"));
        if ui
            .small_button(tr("Blends…"))
            .on_hover_text(tr("The Blends window has the density of this layer."))
            .clicked()
        {
            st.blends.open = true;
        }
        if ui
            .small_button(tr("All Rows"))
            .on_hover_text(tr(
                "The object sews all its rows again, not only the rows of its layer.",
            ))
            .clicked()
        {
            st.doc.edit(tr("Sew all rows"), |d| {
                if let Some(o) = d.object_mut(id) {
                    o.kind.set_share(None);
                }
            });
        }
    });
}

/// The accordion spacing: off, a preset, or a custom profile with points.
fn accordion_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, current: &Option<Accordion>) {
    let presets = Accordion::presets();
    let name = match current {
        None => tr("Off").to_string(),
        Some(a) => presets
            .iter()
            .find(|(_, p)| p == a)
            .map_or(tr("Custom").to_string(), |(n, _)| tr(n).to_string()),
    };
    let custom = (current.as_ref()).is_some_and(|a| presets.iter().all(|(_, p)| p != a));
    let mut pick: Option<Option<Accordion>> = None;
    ui.horizontal(|ui| {
        ui.label(tr("Accordion spacing"))
            .on_hover_text(tr(words::ACCORDION_HELP));
        egui::ComboBox::from_id_salt("accordion")
            .selected_text(&name)
            .show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), tr("Off")).clicked() {
                    pick = Some(None);
                }
                for (n, p) in &presets {
                    if ui.selectable_label(current.as_ref() == Some(p), tr(n)).clicked() {
                        pick = Some(Some(p.clone()));
                    }
                }
                if ui.selectable_label(custom, tr("Custom")).clicked() && !custom {
                    // Start from the current profile, or a plain one.
                    let start = current.clone().unwrap_or(Accordion {
                        points: vec![(0.0, 1.0), (1.0, 1.0)],
                    });
                    pick = Some(Some(Accordion {
                        // A point in the middle makes it custom.
                        points: {
                            let mut pts = start.points.clone();
                            let mid = start.factor(0.5);
                            if !pts.iter().any(|p| p.0 == 0.5) {
                                pts.push((0.5, mid + 0.5));
                                pts.sort_by(|a, b| a.0.total_cmp(&b.0));
                            }
                            pts
                        },
                    }));
                }
            });
    });
    if let Some(a) = pick {
        st.doc.edit(tr("Change accordion spacing"), |d| {
            if let Some(o) = d.object_mut(id) {
                set_accordion(&mut o.kind, a);
            }
        });
    }
    // The points of a custom profile.
    if custom && let Some(a) = current {
        let mut points = a.points.clone();
        let mut changed = false;
        let mut stop = false;
        let mut remove = None;
        for (i, (t, f)) in points.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                let r1 = ui.add(
                    crate::workspace::drag(t)
                        .range(0.0..=1.0)
                        .clamp_existing_to_range(false)
                        .speed(0.01)
                        .prefix(tr("at ")),
                );
                let r2 = ui.add(
                    crate::workspace::drag(f)
                        .range(1.0..=10.0)
                        .clamp_existing_to_range(false)
                        .speed(0.05)
                        .prefix("× "),
                );
                changed |= r1.changed() || r2.changed();
                stop |= r1.drag_stopped() || r2.drag_stopped() || r1.lost_focus() || r2.lost_focus();
                if a.points.len() > 2 && ui.small_button(tr("Remove")).clicked() {
                    remove = Some(i);
                }
            });
        }
        let add = ui
            .small_button(tr("Add point"))
            .on_hover_text(tr("A new point halfway along the longest gap."))
            .clicked();
        if let Some(i) = remove {
            points.remove(i);
            changed = true;
            stop = true;
        }
        if add {
            let i = (1..points.len())
                .max_by(|&i, &j| (points[i].0 - points[i - 1].0).total_cmp(&(points[j].0 - points[j - 1].0)))
                .unwrap_or(1);
            let t = (points[i - 1].0 + points[i].0) / 2.0;
            points.insert(i, (t, a.factor(t)));
            changed = true;
            stop = true;
        }
        if changed {
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
            st.doc.edit_merged(
                tr("Change accordion profile"),
                MergeKey::new(format!("{}:fx:acc", id.0)),
                |d| {
                    if let Some(o) = d.object_mut(id) {
                        set_accordion(&mut o.kind, Some(Accordion { points }));
                    }
                },
            );
        }
        if stop {
            st.doc.end_merge();
        }
    }
}

/// The hand-stitch effect of an object and the parts of its look.
fn hand_of(k: &mut ObjectKind) -> Option<(&mut f64, &mut HandLook)> {
    match k {
        ObjectKind::Running { params, .. } => Some((&mut params.hand_mm, &mut *params.hand_look)),
        ObjectKind::Fill { params, .. } => Some((&mut params.hand_mm, &mut *params.hand_look)),
        k => column_params(k).map(|c| (&mut c.hand_mm, &mut *c.hand_look)),
    }
}

fn hand_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, value: f64, look: &HandLook) {
    slider(
        ui,
        st,
        id,
        Effect {
            key: "hand",
            label: tr("Hand stitch"),
            help: tr(words::HAND_HELP),
            range: 0.0..=1.5,
            suffix: " mm",
        },
        value,
        |k, v| {
            if let Some((mm, _)) = hand_of(k) {
                *mm = v;
            }
        },
    );
    crate::stitch_control::folded(ui, tr("Hand look"), "fx_hand").show(ui, |ui| {
        type Set = fn(&mut HandLook, f64);
        let parts: [(&str, &str, &str, f64, f64, &str, Set); 3] = [
            (
                "hand_along",
                tr("Along the stitches"),
                tr("Needle points move along the stitches by up to this much: long and short stitches, uneven ends."),
                look.along_mm,
                HandLook::MAX_MM,
                " mm",
                |h, v| h.along_mm = v,
            ),
            (
                "hand_across",
                tr("Across the stitches"),
                tr("Needle points move across the stitches by up to this much: the stitches get different angles."),
                look.across_mm,
                HandLook::MAX_MM,
                " mm",
                |h, v| h.across_mm = v,
            ),
            (
                "hand_thick",
                tr("Thicker stitches"),
                tr("This part of the stitches sews three times, so it looks like a thicker thread. It adds stitches."),
                look.thick_percent,
                100.0,
                " %",
                |h, v| h.thick_percent = v,
            ),
        ];
        for (key, label, help, value, max, suffix, set) in parts {
            let effect = Effect {
                key,
                label,
                help,
                range: 0.0..=max,
                suffix,
            };
            slider(ui, st, id, effect, value, |k, v| {
                if let Some((_, h)) = hand_of(k) {
                    set(h, v);
                }
            });
        }
        ui.horizontal(|ui| {
            let help = tr("Each number gives another random look with the same settings.");
            ui.label(tr("Variant")).on_hover_text(help);
            let mut n = look.look;
            let r = ui.add(crate::workspace::drag(&mut n).range(0..=HandLook::MAX_LOOK));
            let next = ui.button(tr("Next")).on_hover_text(help).clicked();
            if next {
                n = if n >= HandLook::MAX_LOOK { 0 } else { n + 1 };
            }
            if n != look.look {
                let key = MergeKey::new(format!("{}:fx:hand_look", id.0));
                st.doc.edit_merged(tr("Change the hand look"), key, |d| {
                    if let Some((_, h)) = d.object_mut(id).and_then(|o| hand_of(&mut o.kind)) {
                        h.look = n;
                    }
                });
            }
            if next || r.drag_stopped() || r.lost_focus() {
                st.doc.end_merge();
            }
        });
    });
}

/// The two amounts of a jagged edge.
fn jagged_of(k: &mut ObjectKind) -> Option<(&mut f64, &mut Option<f64>)> {
    if let ObjectKind::Fill { params, .. } = k {
        return Some((&mut params.jagged_mm, &mut params.jagged_b_mm));
    }
    column_params(k).map(|c| (&mut c.jagged_mm, &mut c.jagged_b_mm))
}

fn jagged_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, a: f64, b: Option<f64>) {
    slider(
        ui,
        st,
        id,
        Effect {
            key: "jagged",
            label: tr("Jagged edge"),
            help: tr(words::JAGGED_HELP),
            range: 0.0..=5.0,
            suffix: " mm",
        },
        a,
        |k, v| {
            if let Some((a, _)) = jagged_of(k) {
                *a = v;
            }
        },
    );
    check(
        ui,
        st,
        id,
        tr("Other jagged edge for side B"),
        tr(words::JAGGED_SIDES_HELP),
        b.is_some(),
        |k, v| {
            if let Some((a, b)) = jagged_of(k) {
                *b = v.then_some(*a);
            }
        },
    );
    if let Some(b) = b {
        slider(
            ui,
            st,
            id,
            Effect {
                key: "jaggedb",
                label: tr("Jagged side B"),
                help: tr(words::JAGGED_SIDES_HELP),
                range: 0.0..=5.0,
                suffix: " mm",
            },
            b,
            |k, v| {
                if let Some((_, b)) = jagged_of(k) {
                    *b = Some(v);
                }
            },
        );
    }
}

/// The cord of a line with cording: its size, its color and its name, and
/// the zigzag over it.
fn cord_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, p: &RunningParams) {
    let cord = &p.cord;
    let sizes = [
        (
            "cord_width",
            tr("Cord width"),
            tr("The width of the cord. The zigzag goes over the cord, and its needle points are beside it."),
            cord.width_mm,
            Cord::WIDTHS_MM,
        ),
        (
            "cord_hold",
            tr("Zigzag spacing"),
            tr("The distance between the stitches that hold the cord down."),
            cord.hold_spacing_mm,
            Cord::HOLD_SPACINGS_MM,
        ),
    ];
    for (k, (key, label, help, value, range)) in sizes.into_iter().enumerate() {
        let effect = Effect {
            key,
            label,
            help,
            range,
            suffix: " mm",
        };
        slider(ui, st, id, effect, value, |o, v| {
            if let Some(r) = run_params(o) {
                *[&mut r.cord.width_mm, &mut r.cord.hold_spacing_mm][k] = v;
            }
        });
    }
    let mut change: Option<Cord> = None;
    let mut done = false;
    ui.horizontal(|ui| {
        let help = tr("The color of the cord in the views and on the worksheet. A cord is not a thread: it does not change the colors of the design.");
        ui.label(tr("Cord color")).on_hover_text(help);
        let mut c = cord.color;
        crate::color_pick::button(ui, &mut c);
        if c != cord.color {
            change = Some(Cord { color: c, ..(**cord).clone() });
        }
    });
    ui.horizontal(|ui| {
        let help = tr("The name of the cord on the worksheet, for example its product and number.");
        ui.label(tr("Cord name")).on_hover_text(help);
        let mut name = cord.name.clone();
        let r = ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .char_limit(Cord::MAX_NAME)
                    .desired_width(130.0),
            )
            .on_hover_text(help);
        if r.changed() {
            change = Some(Cord {
                name,
                ..(**cord).clone()
            });
        }
        done = r.lost_focus();
    });
    if let Some(c) = change {
        let key = MergeKey::new(format!("{}:fx:cord", id.0));
        st.doc.edit_merged(tr("Change the cord"), key, |d| {
            if let Some(r) = d.object_mut(id).and_then(|o| run_params(&mut o.kind)) {
                *r.cord = c;
            }
        });
    }
    if done {
        st.doc.end_merge();
    }
    if let Some(c) = st.doc.design().cord_of(id) {
        ui.label(crate::i18n::fill(
            "Length of the cord: {}",
            &[&emb_geom::units::current().fmt_trim(c.length_mm(), 0)],
        ))
        .on_hover_text(tr("On the design. Cut the cord longer than this, for its ends."));
    }
}

/// Effects of a plain running line: hand stitch and cording.
pub fn running_effects(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, p: &RunningParams) {
    crate::stitch_control::folded(ui, tr("Effects"), "fx_run").show(ui, |ui| {
        // The needle points of a manual line are the points of the line.
        if p.style != emb_model::RunStyle::Manual && !p.cording {
            crate::stitch_control::curve_gap_ui(ui, st, id, p);
        }
        hand_ui(ui, st, id, p.hand_mm, &p.hand_look);
        check(ui, st, id, tr("Cording"), tr(words::CORDING_HELP), p.cording, |k, v| {
            if let Some(r) = run_params(k) {
                r.cording = v;
            }
        });
        if p.cording {
            cord_ui(ui, st, id, p);
        }
    });
}

/// The corner type of a line with a width, and for mitre corners of a
/// closed line where the stitches start to turn before a corner (ADR 0192;
/// an open line does not use it).
pub fn corner_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, b: &LineBorder) {
    let mut c = b.corner;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(tr("Corners")).on_hover_text(tr(words::CORNER_HELP));
        for (v, name) in [
            (Corner::Mitre, tr("Mitre")),
            (Corner::Cap, tr("Cap")),
            (Corner::Lap, tr("Lap")),
        ] {
            changed |= ui.selectable_value(&mut c, v, name).changed();
        }
    });
    if changed {
        st.doc.edit(tr("Change corners"), |d| {
            if let Some(r) = d.object_mut(id).and_then(|o| run_params(&mut o.kind))
                && let Some(b) = r.border.as_mut()
            {
                b.corner = c;
            }
        });
    }
    crate::stitch_control::corner_limits_ui(ui, st, id, b);
    let closed = st.doc.design().object(id).is_some_and(|o| match &o.kind {
        ObjectKind::Running { path, .. } => path.subpaths().len() == 1 && path.is_closed(),
        _ => false,
    });
    if b.corner == Corner::Mitre && closed {
        slider(
            ui,
            st,
            id,
            Effect {
                key: "turn",
                label: tr("Corner turn"),
                help: tr(words::CORNER_TURN_HELP),
                range: 0.0..=LineBorder::MAX_TURN,
                suffix: "×",
            },
            b.corner_turn,
            |k, v| {
                if let Some(b) = run_params(k).and_then(|r| r.border.as_mut()) {
                    b.corner_turn = v;
                }
            },
        );
    }
}

/// Effects of a column (satin column or line with a width).
pub fn column_effects(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, p: &SatinParams) {
    crate::stitch_control::folded(ui, tr("Effects"), "fx_col").show(ui, |ui| {
        let set = |f: fn(&mut SatinParams, f64)| {
            move |k: &mut ObjectKind, v: f64| {
                if let Some(c) = column_params(k) {
                    f(c, v);
                }
            }
        };
        check(
            ui,
            st,
            id,
            tr("Auto jump"),
            tr(words::AUTO_JUMP_HELP),
            p.auto_jump,
            |k, v| {
                if let Some(c) = column_params(k) {
                    c.auto_jump = v;
                }
            },
        );
        slider(
            ui,
            st,
            id,
            Effect {
                key: "frac",
                label: tr("Spacing measured at"),
                help: tr(words::FRACTIONAL_HELP),
                range: 0.0..=1.0,
                suffix: tr(" of the width"),
            },
            p.spacing_at,
            set(|c, v| c.spacing_at = v),
        );
        check(
            ui,
            st,
            id,
            tr("Auto spacing"),
            tr(words::AUTO_SPACING_HELP),
            p.auto_spacing,
            |k, v| {
                if let Some(c) = column_params(k) {
                    c.auto_spacing = v;
                }
            },
        );
        let share = p.share.is_some() && p.pattern.has_shared_rows();
        spacing_profile(ui, st, id, p.accordion.as_ref(), share);
        jagged_ui(ui, st, id, p.jagged_mm, p.jagged_b_mm);
        hand_ui(ui, st, id, p.hand_mm, &p.hand_look);
        slider(
            ui,
            st,
            id,
            Effect {
                key: "pct",
                label: tr("Pull compensation"),
                help: tr(words::PULL_PERCENT_HELP),
                range: 0.0..=30.0,
                suffix: tr(" % of the width"),
            },
            p.pull_percent,
            set(|c, v| c.pull_percent = v),
        );
        check(
            ui,
            st,
            id,
            tr("Other pull for rail B"),
            tr(words::PULL_SIDES_HELP),
            p.pull_b_mm.is_some(),
            |k, v| {
                if let Some(c) = column_params(k) {
                    c.pull_b_mm = v.then_some(c.pull_compensation_mm);
                }
            },
        );
        if let Some(b) = p.pull_b_mm {
            slider(
                ui,
                st,
                id,
                Effect {
                    key: "pullb",
                    label: tr("Rail B pull"),
                    help: tr(words::PULL_SIDES_HELP),
                    range: 0.0..=1.0,
                    suffix: " mm",
                },
                b,
                set(|c, v| c.pull_b_mm = Some(v)),
            );
        }
    });
}

/// Effects of a fill.
pub fn fill_effects(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, p: &FillParams) {
    crate::stitch_control::folded(ui, tr("Effects"), "fx_fill").show(ui, |ui| {
        check(
            ui,
            st,
            id,
            tr("Trapunto"),
            tr(words::TRAPUNTO_HELP),
            p.trapunto,
            |k, v| {
                if let Some(f) = fill_params(k) {
                    f.trapunto = v;
                }
            },
        );
        if p.has_density_profile() {
            spacing_profile(ui, st, id, p.active_accordion(), p.active_share().is_some());
        }
        jagged_ui(ui, st, id, p.jagged_mm, p.jagged_b_mm);
        hand_ui(ui, st, id, p.hand_mm, &p.hand_look);
    });
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};
    use emb_model::{FillPattern, SatinGeometry};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn effects_sections_draw_open_with_no_edit() {
        let mut h = Harness::empty();
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            [
                d.add_object(
                    t,
                    ObjectKind::Running {
                        path: Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 0.0)),
                        params: RunningParams {
                            hand_mm: 0.3,
                            cording: true,
                            ..RunningParams::default()
                        },
                    },
                ),
                d.add_object(
                    t,
                    ObjectKind::Satin {
                        geometry: SatinGeometry::from_centerline(
                            &Path::new()
                                .move_to(Point::new(0.0, 10.0))
                                .line_to(Point::new(30.0, 10.0)),
                            4.0,
                        ),
                        params: SatinParams {
                            pull_b_mm: Some(0.3),
                            jagged_b_mm: Some(0.3),
                            accordion: Some(Accordion {
                                points: vec![(0.0, 1.0), (0.4, 3.0), (1.0, 1.0)],
                            }),
                            ..SatinParams::default()
                        },
                    },
                ),
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer: Path::rect(emb_geom::BBox::new(Point::new(0.0, 20.0), Point::new(30.0, 40.0))),
                        holes: Vec::new(),
                        params: FillParams {
                            trapunto: true,
                            accordion: Accordion::presets().first().map(|(_, a)| a.clone()),
                            pattern: FillPattern::Tatami,
                            ..FillParams::default()
                        },
                    },
                ),
            ]
        });
        let before = h.st.doc.undo_len();
        for id in ids {
            h.st.selection.set(id);
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
                    ..Default::default()
                };
                let st = &mut h.st;
                let mut out = h.ctx.run_ui(input, |ui| {
                    // Open every Effects section.
                    crate::stitch_control::open_folded(ui.ctx());
                    egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, st));
                });
                out.textures_delta.clear();
            }
        }
        assert_eq!(h.st.doc.undo_len(), before);
    }

    /// A density profile that the user chooses sews also on a curved fill.
    #[test]
    fn a_profile_on_a_curved_fill_is_on() {
        let (_, fade) = Accordion::presets().swap_remove(0);
        for (pattern, on) in [
            (FillPattern::Contour, true),
            (FillPattern::Spiral, true),
            (FillPattern::Tatami, false),
        ] {
            let mut kind = ObjectKind::Fill {
                outer: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(30.0, 20.0))),
                holes: Vec::new(),
                params: FillParams::default().with_pattern(pattern.clone()),
            };
            set_accordion(&mut kind, Some(fade.clone()));
            let ObjectKind::Fill { params, .. } = &kind else {
                unreachable!()
            };
            assert_eq!(params.curve_profile, on, "{pattern:?}");
            assert_eq!(params.active_accordion(), Some(&fade), "{pattern:?}");
        }
    }
}
