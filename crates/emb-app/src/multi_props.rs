//! Object Properties for several selected objects (ADR 0242; the testers of
//! 2026-12-17).
//!
//! - The panel shows the stitch settings of the first object of a kind
//!   (runs, satin columns, fills or appliqués) in the selection. A change
//!   goes to all selected objects of that kind, in the same undo step.
//! - With objects of more kinds, "Settings of" selects the kind.
//! - Only the settings that the user changes go to the others: each object
//!   keeps its other values. A part of the settings that an object does not
//!   have (the width of a border on a plain run) does not change it.
//! - The places in the design in the settings (the center of a radial fill,
//!   guide lines, stamps, a direction line) stay the places of each object.
//! - Lettering (P27): the settings of the letters go to the other texts, and
//!   these are laid out again. The text, the baseline, the place and the
//!   changes of single letters stay ([`LETTERING`]).
//! - The Stitch type row runs the Convert commands on the selection.

use eframe::egui;
use emb_model::{Design, ObjectId, ObjectKind};
use serde_json::Value;

use crate::app::AppState;
use crate::i18n::tr;

/// The kinds of objects whose stitch settings the panel edits together.
fn kind_of(kind: &ObjectKind) -> Option<&'static str> {
    match kind {
        ObjectKind::Running { .. }
        | ObjectKind::Satin { .. }
        | ObjectKind::Fill { .. }
        | ObjectKind::Applique { .. }
        | ObjectKind::Lettering(_) => Some(kind.type_name()),
        _ => None,
    }
}

/// The settings of lettering that go to other lettering.
const LETTERING: [&str; 26] = [
    "font",
    "height_mm",
    "letter_spacing_mm",
    "spacing_table",
    "line_spacing",
    "justify",
    "width_percent",
    "slant_deg",
    "upright",
    "fit",
    "envelope",
    "order",
    "line_order",
    "connection",
    "trim_over_mm",
    "kerning",
    "stitch",
    "satin",
    "fill",
    "applique",
    "mitre_corners",
    "bold",
    "italic",
    "underline",
    "flourish",
    "direction",
];

/// Gives the lettering objects `others` the changes of the lettering `lead`
/// from `before` to now, and lays them out again. Each keeps its middle. A
/// text whose font is not on this computer stays as it is.
fn copy_lettering(st: &mut AppState, before: &ObjectKind, lead: ObjectId, others: &[ObjectId]) {
    let settings = |k: &ObjectKind| match k {
        ObjectKind::Lettering(l) => {
            // The letters are large, and they are not settings.
            let mut l = (**l).clone();
            l.letters.clear();
            let mut v = serde_json::to_value(&l).ok()?;
            v.as_object_mut()?.retain(|k, _| LETTERING.contains(&k.as_str()));
            Some(v)
        }
        _ => None,
    };
    let now = st.doc.design().object(lead).and_then(|o| settings(&o.kind));
    let (Some(old), Some(now)) = (settings(before), now) else {
        return;
    };
    let list = changes(&old, &now);
    if list.is_empty() {
        return;
    }
    let mut new = Vec::new();
    for id in others {
        let Some(ObjectKind::Lettering(l)) = st.doc.design().object(*id).map(|o| &o.kind) else {
            continue;
        };
        let l = (**l).clone();
        let mut bare = l.clone();
        bare.letters.clear();
        let Ok(mut v) = serde_json::to_value(&bare) else {
            continue;
        };
        for c in &list {
            apply(&mut v, c);
        }
        let Ok(mut n) = serde_json::from_value::<emb_model::Lettering>(v) else {
            continue;
        };
        if !crate::lettering::relayout(st, &mut n) || n == l {
            continue;
        }
        let moved = l.middle().and_then(|m| n.keep_middle(m));
        // The threads of the colors of another font (P32, ADR 0340).
        let fonts = (n.font != l.font).then(|| (st.fonts.get(&n.font), st.fonts.get(&l.font)));
        new.push((*id, n, moved, fonts));
    }
    if new.is_empty() {
        return;
    }
    st.doc.amend(|d| {
        for (id, mut n, moved, fonts) in new {
            if let Some((Some(new), old)) = &fonts {
                let own = d.object(id).and_then(|o| d.thread(o.thread)).map(|t| t.color);
                emb_letter::special::set_up(d, &mut n, own, new.source(), old.as_ref().map(|f| f.source()));
            }
            if let Some(o) = d.object_mut(id) {
                o.kind = ObjectKind::Lettering(Box::new(n));
                crate::lettering::move_ends(o, moved);
            }
        }
    });
}

/// The stitch settings of an object, as JSON.
fn params(kind: &ObjectKind) -> Option<Value> {
    match kind {
        ObjectKind::Running { params, .. } => serde_json::to_value(params).ok(),
        ObjectKind::Satin { params, .. } => serde_json::to_value(params).ok(),
        ObjectKind::Fill { params, .. } => serde_json::to_value(params).ok(),
        ObjectKind::Applique { params, .. } => serde_json::to_value(params).ok(),
        _ => None,
    }
}

/// Sets the stitch settings of an object from JSON. Returns `false` (and
/// changes nothing) if the JSON is not settings of the kind.
fn set_params(kind: &mut ObjectKind, v: Value) -> bool {
    fn set<T: serde::de::DeserializeOwned>(to: &mut T, v: Value) -> bool {
        serde_json::from_value(v).map(|p| *to = p).is_ok()
    }
    match kind {
        ObjectKind::Running { params, .. } => set(params, v),
        ObjectKind::Satin { params, .. } => set(params, v),
        ObjectKind::Fill { params, .. } => set(params, v),
        ObjectKind::Applique { params, .. } => set(params, v),
        _ => false,
    }
}

/// The keys of the stitch settings that are places in the design (design
/// coordinates). They stay the places of each object. Not "points": the
/// points of an accordion profile and of a motif are settings (the points
/// of a direction line are in "direction"; the audit of 2026-12-17).
const PLACES: [&str; 8] = [
    "center",
    "target",
    "guide",
    "guides",
    "stamps",
    "direction",
    "rungs",
    "whole",
];

/// A change of the stitch settings: the keys to the value, and the new
/// value (`None`: the key is not there any more).
type Change = (Vec<String>, Option<Value>);

/// The changes from `before` to `after`, at the deepest keys that both
/// have (the places in the design are not changes).
fn changes(before: &Value, after: &Value) -> Vec<Change> {
    fn walk(a: &Value, b: &Value, path: &mut Vec<String>, out: &mut Vec<Change>) {
        let no_layout = Value::Object(Default::default());
        match (a, b) {
            (Value::Object(a), Value::Object(b)) => {
                for (k, vb) in b {
                    if PLACES.contains(&k.as_str()) {
                        continue;
                    }
                    path.push(k.clone());
                    match a.get(k) {
                        Some(va) => walk(va, vb, path, out),
                        // A standard layout is not in the settings: its
                        // values change one by one, so the others keep
                        // their centers (P31).
                        None if path.as_slice() == ["layout"] => walk(&no_layout, vb, path, out),
                        None => out.push((path.clone(), Some(without_places(vb)))),
                    }
                    path.pop();
                }
                for k in a.keys() {
                    if !b.contains_key(k) && k == "layout" && path.is_empty() {
                        path.push(k.clone());
                        walk(&a[k], &no_layout, path, out);
                        path.pop();
                    } else if !b.contains_key(k) && !PLACES.contains(&k.as_str()) {
                        let mut p = path.clone();
                        p.push(k.clone());
                        out.push((p, None));
                    }
                }
            }
            _ if a != b => out.push((path.clone(), Some(without_places(b)))),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(before, after, &mut Vec::new(), &mut out);
    out
}

/// `v` with no places in the design: a part of the settings that goes to
/// another object (a new pattern of a fill) has the default places (the
/// middle of the shape for the center of a radial fill).
fn without_places(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| !PLACES.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), without_places(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(without_places).collect()),
        other => other.clone(),
    }
}

/// Applies `change` to the settings `target`. Returns `false` if the target
/// does not have the part of the settings of the change.
fn apply(target: &mut Value, change: &Change) -> bool {
    let (keys, value) = change;
    if keys.is_empty() {
        // The settings are one value (not used by the kinds of now).
        return match value {
            Some(v) => {
                *target = v.clone();
                true
            }
            None => false,
        };
    }
    let (last, parents) = keys.split_last().expect("keys");
    let mut t = target;
    // A standard layout is not in the settings (P31).
    if parents.first().is_some_and(|k| k == "layout")
        && let Some(map) = t.as_object_mut()
        && map.contains_key("pattern")
    {
        map.entry("layout").or_insert_with(|| Value::Object(Default::default()));
    }
    for k in parents {
        match t.get_mut(k.as_str()) {
            Some(next) if next.is_object() => t = next,
            _ => return false,
        }
    }
    let Some(map) = t.as_object_mut() else { return false };
    match value {
        Some(v) => {
            map.insert(last.clone(), v.clone());
        }
        None => {
            map.remove(last.as_str());
        }
    }
    true
}

/// Gives the objects `others` the changes of the stitch settings of the
/// object `lead` from `before` (its kind before the change) to now. The
/// others must be of the kind of `lead`. Returns the number of objects
/// that changed.
pub fn copy_changes(d: &mut Design, before: &ObjectKind, lead: ObjectId, others: &[ObjectId]) -> usize {
    let Some(after) = d.object(lead).and_then(|o| params(&o.kind)) else {
        return 0;
    };
    let Some(before) = params(before) else { return 0 };
    let list = changes(&before, &after);
    if list.is_empty() {
        return 0;
    }
    let lead_kind = d.object(lead).map(|o| o.kind.type_name());
    let mut changed = 0;
    for id in others {
        let Some(o) = d.object(*id) else { continue };
        if Some(o.kind.type_name()) != lead_kind {
            continue;
        }
        let Some(mut v) = params(&o.kind) else { continue };
        let old = v.clone();
        for c in &list {
            apply(&mut v, c);
        }
        if v == old {
            continue;
        }
        let mut kind = o.kind.clone();
        if set_params(&mut kind, v)
            && let Some(o) = d.object_mut(*id)
        {
            o.kind = kind;
            changed += 1;
        }
    }
    changed
}

/// The stitch type that all the selected objects have now, for the Stitch
/// type row. `None`: a mix, or no stitch type.
fn type_now(st: &AppState) -> Option<emb_model::ConvertTo> {
    let d = st.doc.design();
    let mut types = st
        .selection
        .ids()
        .iter()
        .filter_map(|id| d.object(*id))
        .map(|o| match o.kind {
            ObjectKind::Fill { .. } => Some(emb_model::ConvertTo::Fill),
            ObjectKind::Satin { .. } => Some(emb_model::ConvertTo::Satin),
            ObjectKind::Running { .. } => Some(emb_model::ConvertTo::Outline),
            _ => None,
        });
    let first = types.next()??;
    types.all(|t| t == Some(first)).then_some(first)
}

/// The Stitch type row: Fill, Satin and Outline, with the present one lit.
/// A click runs the Convert command. Objects that cannot change (lettering,
/// stitches) have no row (ADR 0255).
pub fn stitch_type_row(ui: &mut egui::Ui, st: &mut AppState) {
    use emb_model::ConvertTo;
    let s = crate::ribbon::SelInfo::of(st);
    let now = type_now(st);
    let types = [
        (ConvertTo::Fill, tr("Fill")),
        (ConvertTo::Satin, tr("Satin")),
        (ConvertTo::Outline, tr("Outline")),
    ];
    let can = |st: &AppState, to| st.can(crate::ribbon::Cmd::Convert(to), &s);
    if now.is_none() && !types.iter().any(|(to, _)| can(st, *to)) {
        return;
    }
    let mut run = None;
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Stitch type")).on_hover_text(tr(
            "Make the selected objects again as fills, satin columns or running-stitch outlines (as Convert in the Artwork tab).",
        ));
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, (to, name)) in types.into_iter().enumerate() {
            let on = now == Some(to);
            let cmd = crate::ribbon::Cmd::Convert(to);
            let r = crate::kit::segment(ui, name, on, i == 0, i == 2, on || can(st, to));
            if r.on_hover_text(cmd.meta().2).clicked() && !on {
                run = Some(cmd);
            }
        }
    });
    if let Some(cmd) = run {
        st.run(cmd, ui.ctx());
    }
}

/// Gives the change of `lead`, which was `before`, to the objects `others`. The
/// change can have made one object of a blend: that one is in the place of its
/// layers.
fn copy_to_others(st: &mut AppState, before: &ObjectKind, lead: ObjectId, others: &[ObjectId]) {
    let lead = st.doc.blend_news().now(&[lead])[0];
    let mut others = st.doc.blend_news().now(others);
    others.retain(|id| *id != lead);
    st.doc.amend(|d| copy_changes(d, before, lead, &others));
}

/// The stitch settings of several selected objects `ids` (in sew order).
pub fn section(ui: &mut egui::Ui, st: &mut AppState, ids: &[ObjectId]) {
    stitch_type_row(ui, st);
    let d = st.doc.design();
    // The selected objects by kind, in sew order.
    let mut groups: Vec<(&'static str, Vec<ObjectId>)> = Vec::new();
    let mut other = 0;
    for id in ids {
        match d.object(*id).and_then(|o| kind_of(&o.kind)) {
            Some(k) => match groups.iter_mut().find(|(g, _)| *g == k) {
                Some((_, list)) => list.push(*id),
                None => groups.push((k, vec![*id])),
            },
            None => other += 1,
        }
    }
    if groups.is_empty() {
        ui.weak(tr("Select one object to edit its stitch settings."));
        return;
    }
    let name = |(k, list): &(&str, Vec<ObjectId>)| format!("{} ({})", tr(k), list.len());
    let memory = ui.id().with("multi_props_kind");
    let kept = ui.data(|m| m.get_temp::<&'static str>(memory));
    let mut index = groups.iter().position(|(k, _)| Some(*k) == kept).unwrap_or(0);
    if groups.len() > 1 {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Settings of"));
            egui::ComboBox::from_id_salt("multi_props_kind")
                .selected_text(name(&groups[index]))
                .show_ui(ui, |ui| {
                    for (i, g) in groups.iter().enumerate() {
                        ui.selectable_value(&mut index, i, name(g));
                    }
                });
        });
        ui.data_mut(|m| m.insert_temp(memory, groups[index].0));
    }
    let group = groups[index].1.clone();
    let lead = group[0];
    let number = d.index_of(lead).map_or(0, |i| i + 1);
    ui.weak(crate::i18n::fill(
        "The values of #{} show. A change goes to all {} of these objects.",
        &[&number, &group.len()],
    ));
    if other > 0 {
        ui.weak(crate::i18n::fill(
            "{} selected objects have no stitch settings to edit together (stitches, artwork). Select one of them alone to edit it.",
            &[&other],
        ));
    }
    let Some(obj) = d.object(lead).cloned() else { return };
    let state = st.doc.state_id();
    crate::panels::stitch_settings(ui, st, lead, &obj);
    if st.doc.state_id() != state && group.len() > 1 {
        let others = &group[1..];
        if matches!(obj.kind, ObjectKind::Lettering(_)) {
            copy_lettering(st, &obj.kind, lead, others);
        } else {
            copy_to_others(st, &obj.kind, lead, others);
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point};
    use emb_model::{FillParams, FillPattern, RunningParams};

    use super::*;

    fn fill(d: &mut Design, x: f64, params: FillParams) -> ObjectId {
        let t = emb_model::ThreadId(0);
        d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 10.0, 10.0))),
                holes: vec![],
                params,
            },
        )
    }

    fn fill_params(d: &Design, id: ObjectId) -> FillParams {
        match &d.object(id).unwrap().kind {
            ObjectKind::Fill { params, .. } => params.clone(),
            _ => panic!("a fill"),
        }
    }

    /// Only the changed setting goes to the others; each keeps its other values.
    #[test]
    fn a_change_goes_to_the_others_and_they_keep_their_other_values() {
        let mut d = Design::new("t");
        let a = fill(&mut d, 0.0, FillParams::default());
        let b = fill(
            &mut d,
            20.0,
            FillParams {
                angle_deg: 30.0,
                ..FillParams::default()
            },
        );
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            params.spacing_mm = 0.55;
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 1);
        let pb = fill_params(&d, b);
        assert_eq!(pb.spacing_mm, 0.55, "the change");
        assert_eq!(pb.angle_deg, 30.0, "its own angle");
        // No change: nothing to give.
        let before = d.object(a).unwrap().kind.clone();
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 0);
    }

    /// The points of an accordion profile and of a motif are settings, not
    /// places: they go to the others (the audit of 2026-12-17).
    #[test]
    fn an_accordion_and_a_motif_go_to_the_others() {
        let mut d = Design::new("t");
        let a = fill(&mut d, 0.0, FillParams::default());
        let b = fill(&mut d, 20.0, FillParams::default());
        let (_, fade) = emb_model::Accordion::presets().swap_remove(0);
        let motif = FillPattern::Motif {
            motif: emb_model::Motif::default(),
            length_mm: 6.0,
            height_mm: 4.0,
            stagger: 0.5,
            gradient: 1.0,
            globe: false,
            more: Default::default(),
        };
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            params.accordion = Some(fade.clone());
            params.pattern = motif.clone();
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 1);
        let pb = fill_params(&d, b);
        assert_eq!(pb.accordion.as_ref(), Some(&fade));
        assert_eq!(pb.pattern, motif);
        // A new profile changes only the points of the accordion.
        let (_, fade_in) = emb_model::Accordion::presets().swap_remove(1);
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            params.accordion = Some(fade_in.clone());
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 1);
        assert_eq!(fill_params(&d, b).accordion, Some(fade_in));
    }

    /// A new pattern goes to the others with their own places: the center of
    /// a radial fill is not the center of the first object.
    /// P31: a hole goes to the others, and each keeps its own center.
    #[test]
    fn a_layout_goes_to_the_others_without_its_center() {
        let mut d = Design::new("t");
        let spiral = || FillParams::default().with_pattern(FillPattern::Spiral);
        let a = fill(&mut d, 0.0, spiral());
        let b = fill(&mut d, 20.0, spiral());
        let c = fill(&mut d, 40.0, spiral());
        let own = Some(Point::new(22.0, 3.0));
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(b).map(|o| &mut o.kind) {
            params.layout.center = own;
        }
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            params.layout.hole_mm = 6.0;
            params.layout.center = Some(Point::new(1.0, 1.0));
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b, c]), 2);
        assert_eq!(fill_params(&d, b).layout.hole_mm, 6.0);
        assert_eq!(fill_params(&d, b).layout.center, own);
        assert_eq!(fill_params(&d, c).layout.hole_mm, 6.0);
        assert_eq!(fill_params(&d, c).layout.center, None);
        // Reset Layout goes to the others too.
        let before = d.object(a).unwrap().kind.clone();
        d.object_mut(a).unwrap().kind.reset_layout();
        copy_changes(&mut d, &before, a, &[b, c]);
        assert_eq!(fill_params(&d, b).layout.hole_mm, 0.0);
        assert_eq!(fill_params(&d, b).layout.center, own);
    }

    #[test]
    fn places_in_the_design_stay_the_places_of_each_object() {
        let mut d = Design::new("t");
        let a = fill(&mut d, 0.0, FillParams::default());
        let b = fill(&mut d, 20.0, FillParams::default());
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            *params = params.with_pattern(FillPattern::Radial {
                center: Some(Point::new(5.0, 5.0)),
            });
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 1);
        assert_eq!(fill_params(&d, b).pattern, FillPattern::Radial { center: None });
        // A move of the center of the first object is not a change of the others.
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            *params = params.with_pattern(FillPattern::Radial {
                center: Some(Point::new(1.0, 1.0)),
            });
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 0);
        assert_eq!(fill_params(&d, b).pattern, FillPattern::Radial { center: None });
    }

    /// A border goes to all runs; the width of a border changes the runs
    /// with a border only.
    #[test]
    fn a_part_that_an_object_does_not_have_does_not_change_it() {
        let mut d = Design::new("t");
        let t = emb_model::ThreadId(0);
        let line = |x: f64| Path::new().move_to(Point::new(x, 0.0)).line_to(Point::new(x, 20.0));
        let run = |d: &mut Design, x: f64| {
            d.add_object(
                t,
                ObjectKind::Running {
                    path: line(x),
                    params: RunningParams::default(),
                },
            )
        };
        let a = run(&mut d, 0.0);
        let b = run(&mut d, 10.0);
        let border = |d: &Design, id: ObjectId| match &d.object(id).unwrap().kind {
            ObjectKind::Running { params, .. } => params.border.clone(),
            _ => None,
        };
        // A plain run and a run with a border (made as the Outline type does).
        let with_border = RunningParams {
            border: Some(serde_json::from_value(serde_json::json!({ "width_mm": 3.0 })).unwrap()),
            ..RunningParams::default()
        };
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Running { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            *params = with_border.clone();
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[b]), 1);
        assert!(border(&d, b).is_some(), "the border goes to the other run");
        let c = run(&mut d, 20.0);
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Running { params, .. }) = d.object_mut(a).map(|o| &mut o.kind)
            && let Some(bd) = params.border.as_mut()
        {
            bd.width_mm = 4.5;
        }
        assert_eq!(
            copy_changes(&mut d, &before, a, &[b, c]),
            1,
            "only the run with a border"
        );
        assert_eq!(border(&d, b).map(|bd| bd.width_mm), Some(4.5));
        assert!(border(&d, c).is_none());
    }

    /// The panel: the mouse wheel on a slider of the first fill changes all
    /// selected fills, in one undo step.
    #[test]
    fn the_panel_gives_a_change_to_all_selected_fills() {
        use eframe::egui::{Event, Modifiers, MouseWheelUnit, Pos2, RawInput, Rect, TouchPhase, Vec2};
        let mut st = AppState::new(
            emb_model::HoopCatalog::builtin(),
            emb_model::MachineCatalog::builtin(),
            String::new(),
        );
        let (a, b) = st.doc.edit("Add", |d| {
            (
                fill(d, 0.0, FillParams::default()),
                fill(
                    d,
                    20.0,
                    FillParams {
                        angle_deg: 30.0,
                        ..FillParams::default()
                    },
                ),
            )
        });
        st.selection.set_all([a, b]);
        let steps = st.doc.undo_len();
        let ctx = egui::Context::default();
        let label = tr("Pull compensation");
        let frame = |st: &mut AppState, t: f64, events: Vec<Event>| {
            let input = RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 2000.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, st));
            });
            out.textures_delta.clear();
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos),
                _ => None,
            })
        };
        frame(&mut st, 0.0, vec![]);
        let at = frame(&mut st, 0.1, vec![]).expect("the pull compensation slider of the first fill");
        // The slider is on the right of its label.
        let on_slider = Pos2::new(at.x + 200.0, at.y + 6.0);
        frame(&mut st, 0.2, vec![Event::PointerMoved(on_slider)]);
        frame(&mut st, 1.0, vec![Event::PointerMoved(on_slider)]);
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: Vec2::new(0.0, 3.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        };
        frame(&mut st, 1.1, vec![wheel]);
        frame(&mut st, 1.2, vec![]);
        let (pa, pb) = (fill_params(st.doc.design(), a), fill_params(st.doc.design(), b));
        assert!(
            pa.pull_compensation_mm > FillParams::default().pull_compensation_mm,
            "{pa:?}"
        );
        assert_eq!(
            pb.pull_compensation_mm, pa.pull_compensation_mm,
            "the change goes to the second fill"
        );
        assert_eq!(pb.angle_deg, 30.0, "the second fill keeps its angle");
        assert_eq!(st.doc.undo_len(), steps + 1, "one undo step for the turn");
        st.undo();
        assert_eq!(
            fill_params(st.doc.design(), b).pull_compensation_mm,
            FillParams::default().pull_compensation_mm
        );
    }

    #[test]
    fn other_kinds_do_not_change() {
        let mut d = Design::new("t");
        let a = fill(&mut d, 0.0, FillParams::default());
        let t = emb_model::ThreadId(0);
        let r = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(5.0, 0.0)),
                params: RunningParams::default(),
            },
        );
        let before = d.object(a).unwrap().kind.clone();
        if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(a).map(|o| &mut o.kind) {
            params.stitch_length_mm = 5.5;
        }
        assert_eq!(copy_changes(&mut d, &before, a, &[r]), 0);
    }

    /// P27: a change of a lettering goes to the other texts, which keep
    /// their text, their middle and their other settings.
    #[test]
    fn a_change_of_lettering_goes_to_the_other_texts() {
        let mut h = crate::test_util::Harness::empty();
        let font = h.st.fonts.default_font().unwrap();
        let mut add = |text: &str, x: f64| {
            let mut l = emb_model::Lettering::new(text, font.source().font_ref(), 15.0, Point::new(x, 0.0));
            l.letter_spacing_mm = x / 100.0;
            emb_letter::relayout(&mut l, font.source());
            h.st.doc.edit("add", |d| {
                let t = d.add_thread("Blue", emb_model::Rgb(1, 2, 3));
                d.add_object(t, ObjectKind::Lettering(Box::new(l)))
            })
        };
        let (a, b) = (add("Anna", 0.0), add("Bo", 100.0));
        let of = |st: &AppState, id| match &st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            _ => panic!(),
        };
        let (before, other) = (h.st.doc.design().object(a).unwrap().kind.clone(), of(&h.st, b));
        let mut n = of(&h.st, a);
        n.slant_deg = 20.0;
        n.flourish = Some(Default::default());
        n.satin = emb_model::SatinParams::with_pattern(emb_model::ColumnPattern::EStitch);
        n.text = "Anne".into();
        assert!(crate::lettering::relayout(&mut h.st, &mut n));
        h.st.doc.edit("change", |d| {
            d.object_mut(a).unwrap().kind = ObjectKind::Lettering(Box::new(n.clone()));
        });
        copy_lettering(&mut h.st, &before, a, &[b]);
        let got = of(&h.st, b);
        assert_eq!((got.text.as_str(), got.letter_spacing_mm), ("Bo", 1.0));
        assert_eq!((got.slant_deg, got.flourish), (20.0, n.flourish));
        assert_eq!(got.satin, n.satin);
        assert!(got.middle().unwrap().distance(other.middle().unwrap()) < 0.01);
        // One undo step for the two texts.
        h.st.doc.undo();
        assert_eq!(of(&h.st, b), other);
        assert_eq!(of(&h.st, a).text, "Anna");
    }

    /// The first selected object is a layer of a blend that goes with the new
    /// type (the blend is one object): the other objects get the type too.
    #[test]
    fn a_joined_blend_gives_its_type_to_the_others() {
        let mut h = crate::test_util::Harness::empty();
        let rect = |x: f64| ObjectKind::Fill {
            outer: Path::rect(BBox::from_center_size(Point::new(x, 0.0), 20.0, 20.0)),
            holes: vec![],
            params: FillParams::default(),
        };
        let (a, b) = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("a", emb_model::Rgb(200, 0, 0));
            (d.add_object(t, rect(0.0)), d.add_object(t, rect(50.0)))
        });
        h.st.selection.set(a);
        assert!(h.st.use_blend(&emb_model::blend::blends()[0], emb_model::BlendThreads::OfTheBlend));
        let layer = h.st.selected_blend().unwrap().1[1];
        let before = h.st.doc.design().object(layer).unwrap().kind.clone();
        h.st.doc.take_blend_news();
        crate::stitch_types::set_fill(&mut h.st, &[layer], FillPattern::Maze);
        assert!(h.st.doc.design().object(layer).is_none());
        copy_to_others(&mut h.st, &before, layer, &[b]);
        let all = h.st.doc.design().objects();
        assert_eq!(all.len(), 2);
        for o in all {
            let ObjectKind::Fill { params, .. } = &o.kind else {
                panic!("{}", o.kind.type_name());
            };
            assert_eq!(params.pattern, FillPattern::Maze);
        }
    }
}
