//! Lettering in the Reshape tool (P4 Milestone 3, ADR 0017): move, turn,
//! scale and kern single letters, change the shape of one letter, and
//! change the baseline.
//!
//! - Each letter has a diamond on its baseline. Drag it to move the letter.
//!   Shift+drag: change the space before the letter (kerning); the letters
//!   after it on the line move too. Click it to select the letter.
//! - The selected letter shows its box, a turn handle (a circle above the
//!   box), a size handle (a square at the top right corner) and the nodes
//!   of its parts (see `reshape`). A letter with changed nodes keeps its new
//!   shape; Object Properties can reset it.
//! - An arc baseline has a handle at the center of its circle, a circle
//!   baseline a handle on the circle: drag it to change the radius. A path
//!   baseline shows its nodes: drag them to change the path.
//!
//! Each drag is one undo step (see `manipulate` for the method).

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Stroke, Vec2};
use emb_geom::nodes::{NodeId, NodePath};
use emb_geom::{Point, Transform, math};
use emb_model::baseline::MIN_RADIUS_MM;
use emb_model::{Baseline, LetterEdit, Lettering, MergeKey, ObjectId, ObjectKind};

use crate::app::AppState;
use crate::i18n::tr;
use crate::manipulate::{DragOp, ViewMap};

/// Hit distance for the handles, in screen points.
const HIT: f32 = 7.0;
const DIAMOND: f32 = 5.0;

/// What a drag on a letter changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetterDrag {
    Move,
    Kern,
    Turn,
    Size,
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// The diamond of a letter (index in `Lettering::letters`).
    Letter(usize),
    Turn(usize),
    Size(usize),
    /// The radius handle of an arc or circle baseline.
    Radius,
    /// The handle at the side of an oval: its other radius.
    Side,
    /// A node of a path baseline.
    BaselineNode(NodeId),
}

/// Runs `f` with the selected lettering object.
fn with_target<R>(st: &AppState, f: impl FnOnce(ObjectId, &Lettering) -> R) -> Option<R> {
    let id = st.selection.single()?;
    match &st.doc.design().object(id)?.kind {
        ObjectKind::Lettering(l) => Some(f(id, l)),
        _ => None,
    }
}

/// The selected letter of the selected lettering object.
pub fn selected_letter(st: &AppState) -> Option<usize> {
    let (id, i) = st.reshape.letter?;
    (st.selection.single() == Some(id)).then_some(i)
}

/// The status bar text of the Reshape tool on lettering.
pub fn prompt(st: &AppState) -> Option<&'static str> {
    if st.tool != crate::draw::Tool::Reshape {
        return None;
    }
    // Lettering from shapes has no kerning: its letters stay at their
    // places (ADR 0182).
    with_target(st, |_, l| match (selected_letter(st).is_some(), l.shapes.is_some()) {
        (true, false) => tr(
            "Drag the circle to turn the letter, the square to scale it, its nodes to change its \
             shape. Diamonds: drag to move a letter, Shift+drag to kern.",
        ),
        (false, false) => tr(
            "Click a diamond to select a letter. Drag it to move the letter, Shift+drag to kern \
             (the letters after it move too).",
        ),
        (true, true) => tr(
            "Drag the circle to turn the letter, the square to scale it, its nodes to change its \
             shape. Diamonds: drag to move a letter.",
        ),
        (false, true) => tr("Click a diamond to select a letter. Drag it to move the letter."),
    })
}

/// The diamond of letter `i`: its anchor on the baseline, in the design.
fn anchor(l: &Lettering, i: usize) -> Option<Point> {
    let letter = l.letters.get(i)?;
    // The underline is a letter with no text: it has no handle.
    if letter.text.is_empty() {
        return None;
    }
    let c = letter.center;
    l.letter_point(i, Point::new(c.x, 0.0))
}

/// The corners of the box of letter `i`, in the design.
fn letter_box(l: &Lettering, i: usize) -> Option<[Point; 4]> {
    let c = l.letters.get(i)?.center;
    let (w, h) = (2.0 * c.x, 2.0 * c.y);
    let p = |x: f64, y: f64| l.letter_point(i, Point::new(x, y));
    Some([p(0.0, 0.0)?, p(w, 0.0)?, p(w, h)?, p(0.0, h)?])
}

fn turn_handle(l: &Lettering, i: usize) -> Option<Point> {
    let c = l.letters.get(i)?.center;
    l.letter_point(i, Point::new(c.x, 2.6 * c.y))
}

fn size_handle(l: &Lettering, i: usize) -> Option<Point> {
    letter_box(l, i).map(|b| b[2])
}

/// The radius handle: the center of an arc, a point on a circle.
fn radius_handle(l: &Lettering) -> Option<Point> {
    let p = match l.baseline {
        Baseline::Arc { .. } => l.baseline.center()?,
        Baseline::Circle { .. } | Baseline::Oval { .. } | Baseline::Badge { .. } => l.baseline.frame(0.0, 0.0, 0.5).0,
        _ => return None,
    };
    Some(l.placement.apply(p))
}

/// The tilt of an oval baseline.
fn tilt(b: &Baseline) -> Transform {
    match b {
        Baseline::Oval { tilt_deg, .. } if tilt_deg.is_finite() => Transform::rotate_deg(*tilt_deg),
        _ => Transform::IDENTITY,
    }
}

/// The handle at the right side of an oval or a badge.
fn side_handle(l: &Lettering) -> Option<Point> {
    let (rx, _) = l.baseline.radii()?;
    let p = tilt(&l.baseline).apply(Point::new(rx.max(MIN_RADIUS_MM), 0.0));
    Some(l.placement.apply(p))
}

/// The path of a path baseline, in the design.
fn baseline_nodes(l: &Lettering) -> Option<NodePath> {
    match &l.baseline {
        Baseline::Path { path } => Some(NodePath::from_path(&path.transformed(&l.placement))),
        _ => None,
    }
}

fn hit(st: &AppState, map: &ViewMap, pos: Pos2) -> Option<Hit> {
    let sel = selected_letter(st);
    let reach = st.reach(HIT);
    with_target(st, |_, l| {
        let mut points: Vec<(Hit, Option<Point>)> = Vec::new();
        if let Some(i) = sel {
            points.push((Hit::Turn(i), turn_handle(l, i)));
            points.push((Hit::Size(i), size_handle(l, i)));
        }
        points.push((Hit::Radius, radius_handle(l)));
        points.push((Hit::Side, side_handle(l)));
        if let Some(np) = baseline_nodes(l) {
            points.extend(np.nodes().map(|(n, p)| (Hit::BaselineNode(n), Some(p))));
        }
        // The last letter is on top.
        points.extend((0..l.letters.len()).rev().map(|i| (Hit::Letter(i), anchor(l, i))));
        let on_screen = points.into_iter().filter_map(|(h, p)| Some((h, map.to_screen(p?))));
        crate::canvas::nearest(pos, reach, on_screen)
    })
    .flatten()
}

/// Handles canvas input on the handles of a selected lettering object.
/// Returns `true` if it used the input (the Reshape tool then does nothing
/// more with it).
pub fn handle_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, map: &ViewMap) -> bool {
    let Some(id) = with_target(st, |id, _| id) else {
        return false;
    };
    let mods = ui.input(|i| i.modifiers);
    let hover = response.hover_pos().and_then(|p| hit(st, map, p));
    if st.drag.is_none() && hover.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        && let Some(h) = hit(st, map, origin)
        && let Some(original) = with_target(st, |_, l| Box::new(l.clone()))
    {
        st.drag_counter += 1;
        let key = MergeKey::new(format!("letter-{}", st.drag_counter));
        let start = map.to_design(origin);
        let letter = |letter: usize, what: LetterDrag| DragOp::Letter {
            id,
            letter,
            what,
            start,
            original: original.clone(),
            key: key.clone(),
        };
        st.drag = Some(match h {
            Hit::Letter(i) => {
                st.reshape.letter = Some((id, i));
                st.select_nodes(Default::default());
                // Lettering from shapes has no kerning: Shift+drag moves.
                let kern = mods.shift && original.shapes.is_none();
                letter(i, if kern { LetterDrag::Kern } else { LetterDrag::Move })
            }
            Hit::Turn(i) => letter(i, LetterDrag::Turn),
            Hit::Size(i) => letter(i, LetterDrag::Size),
            Hit::Radius | Hit::Side => DragOp::Baseline {
                id,
                node: None,
                side: h == Hit::Side,
                original,
                key,
            },
            Hit::BaselineNode(n) => DragOp::Baseline {
                id,
                node: Some(n),
                side: false,
                original,
                key,
            },
        });
        return true;
    }
    let ours = matches!(st.drag, Some(DragOp::Letter { .. } | DragOp::Baseline { .. }));
    if ours {
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            st.drag_letter_to(map.to_design(pos), mods.shift);
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            st.drag = None;
            st.doc.end_merge();
        }
        return true;
    }
    if let Some(h) = hover {
        if response.clicked()
            && let Hit::Letter(i) = h
        {
            st.reshape.letter = Some((id, i));
            st.select_nodes(Default::default());
        }
        return response.clicked() || response.double_clicked();
    }
    false
}

/// The angle of `p` about `c`, in degrees.
fn angle(c: Point, p: Point) -> f64 {
    let d = p - c;
    math::to_degrees(math::atan2(d.y, d.x))
}

impl AppState {
    /// Applies a letter or baseline drag at design point `p`. Shift turns in
    /// steps of 15 degrees.
    fn drag_letter_to(&mut self, p: Point, shift: bool) {
        let (id, mut n, label, key, layout) = match self.drag.clone() {
            Some(DragOp::Letter {
                id,
                letter,
                what,
                start,
                original,
                key,
            }) => {
                let mut n = *original;
                let Some(l) = n.letters.get(letter).cloned() else {
                    return;
                };
                let Some(inv) = l.frame.then(n.placement).inverse() else {
                    return;
                };
                let e0 = n.edit(l.index).cloned().unwrap_or(LetterEdit::new(l.index));
                let Some(pivot) = n.letter_point(letter, l.center) else {
                    return;
                };
                let mirrored = n.placement.a * n.placement.d - n.placement.b * n.placement.c < 0.0;
                let label = match what {
                    LetterDrag::Move => {
                        let d = inv.apply_vector(p - start);
                        n.change_letter(letter, |e| e.offset = e0.offset + d);
                        tr("Move letter")
                    }
                    LetterDrag::Kern => {
                        let d = inv.apply_vector(p - start);
                        n.edit_mut(l.index).kern_mm = e0.kern_mm + d.x;
                        n.prune_edits();
                        tr("Kern letters")
                    }
                    LetterDrag::Turn => {
                        let mut delta = angle(pivot, p) - angle(pivot, start);
                        if mirrored {
                            delta = -delta;
                        }
                        let mut deg = (e0.rotate_deg + delta + 180.0).rem_euclid(360.0) - 180.0;
                        if shift {
                            deg = (deg / 15.0).round() * 15.0;
                        }
                        n.change_letter(letter, |e| e.rotate_deg = deg);
                        tr("Turn letter")
                    }
                    LetterDrag::Size => {
                        let d0 = start.distance(pivot);
                        if d0 < 1e-6 {
                            return;
                        }
                        let s = (e0.scale * p.distance(pivot) / d0).clamp(0.1, 10.0);
                        n.change_letter(letter, |e| e.scale = s);
                        tr("Scale letter")
                    }
                };
                (id, n, label, key, what == LetterDrag::Kern)
            }
            Some(DragOp::Baseline {
                id,
                node,
                side,
                original,
                key,
            }) => {
                let mut n = *original;
                let Some(inv) = n.placement.inverse() else { return };
                let q = inv.apply(p);
                let turned = tilt(&n.baseline).inverse().map_or(q, |t| t.apply(q));
                match (&mut n.baseline, node) {
                    (Baseline::Arc { radius_mm, clockwise }, None) => {
                        *radius_mm = if *clockwise { q.y } else { -q.y }.max(MIN_RADIUS_MM);
                    }
                    (Baseline::Circle { radius_mm, .. }, None) => *radius_mm = q.length().max(MIN_RADIUS_MM),
                    (Baseline::Oval { rx_mm, ry_mm, .. } | Baseline::Badge { rx_mm, ry_mm, .. }, None) => {
                        if side {
                            *rx_mm = turned.x.abs().max(MIN_RADIUS_MM);
                        } else {
                            *ry_mm = turned.y.abs().max(MIN_RADIUS_MM);
                        }
                        // Shift: a circle.
                        if shift {
                            let v = if side { *rx_mm } else { *ry_mm };
                            (*rx_mm, *ry_mm) = (v, v);
                        }
                    }
                    (Baseline::Path { path }, Some(node)) => {
                        let mut np = NodePath::from_path(path);
                        np.move_node(node, q);
                        *path = np.to_path();
                    }
                    _ => return,
                }
                (id, n, tr("Change baseline"), key, true)
            }
            _ => return,
        };
        if layout && !crate::lettering::relayout(self, &mut n) {
            self.message = crate::i18n::fill("{} is not on this computer: choose another font.", &[&(n.font.label())]);
            return;
        }
        self.doc.edit_merged(label, key, |d| {
            if let Some(o) = d.object_mut(id) {
                o.kind = ObjectKind::Lettering(Box::new(n));
            }
        });
    }
}

fn diamond(painter: &egui::Painter, at: Pos2, r: f32, fill: Color32, stroke: Stroke) {
    let pts = vec![
        at + Vec2::new(0.0, -r),
        at + Vec2::new(r, 0.0),
        at + Vec2::new(0.0, r),
        at + Vec2::new(-r, 0.0),
    ];
    painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
}

/// Draws the baseline, the letter diamonds and the handles of the selected letter.
pub fn draw_overlay(painter: &egui::Painter, map: &ViewMap, st: &AppState, accent: Color32) {
    let sel = selected_letter(st);
    with_target(st, |_, l| {
        let thin = Stroke::new(1.0, accent.gamma_multiply(0.7));
        let line = Stroke::new(1.5, accent);
        // The baseline.
        let ring = match &l.baseline {
            Baseline::Straight => None,
            Baseline::Arc { radius_mm, .. } | Baseline::Circle { radius_mm, .. } => {
                let r = radius_mm.max(MIN_RADIUS_MM);
                let half = std::f64::consts::PI * r;
                Some(l.baseline.polyline(-half, half, 0.0, 1.0))
            }
            Baseline::Oval { rx_mm, ry_mm, .. } | Baseline::Badge { rx_mm, ry_mm, .. } => {
                let (rx, ry, t) = (rx_mm.max(MIN_RADIUS_MM), ry_mm.max(MIN_RADIUS_MM), tilt(&l.baseline));
                let ring = (0..=128).map(|i| {
                    let (s, c) = math::sin_cos_deg(360.0 * f64::from(i) / 128.0);
                    t.apply(Point::new(rx * s, -ry * c))
                });
                Some(ring.collect())
            }
            Baseline::Path { path } => Some(path.flatten(0.05).into_iter().flat_map(|p| p.points).collect()),
        };
        if let Some(points) = ring {
            let pts: Vec<Pos2> = points.iter().map(|p| map.to_screen(l.placement.apply(*p))).collect();
            painter.add(egui::Shape::line(pts, thin));
        }
        if let Some(c) = l.baseline.center() {
            let c = map.to_screen(l.placement.apply(c));
            painter.line_segment([c - Vec2::X * 5.0, c + Vec2::X * 5.0], thin);
            painter.line_segment([c - Vec2::Y * 5.0, c + Vec2::Y * 5.0], thin);
        }
        for h in [radius_handle(l), side_handle(l)].into_iter().flatten() {
            let s = map.to_screen(h);
            painter.circle_filled(s, 5.0, accent);
            painter.circle_stroke(s, 5.0, Stroke::new(1.5, Color32::WHITE));
        }
        if let Some(np) = baseline_nodes(l) {
            for (_, p) in np.nodes() {
                let r = Rect::from_center_size(map.to_screen(p), Vec2::splat(8.0));
                painter.rect_filled(r, 0.0, Color32::WHITE);
                painter.rect_stroke(r, 0.0, line, egui::StrokeKind::Inside);
            }
        }
        // The selected letter: box, turn and size handles.
        if let Some(i) = sel
            && let (Some(b), Some(t), Some(s)) = (letter_box(l, i), turn_handle(l, i), size_handle(l, i))
        {
            let pts: Vec<Pos2> = b.iter().map(|p| map.to_screen(*p)).collect();
            painter.add(egui::Shape::closed_line(pts, thin));
            let (t, top) = (map.to_screen(t), map.to_screen(b[2].midpoint(b[3])));
            painter.line_segment([top, t], thin);
            painter.circle_filled(t, 5.0, Color32::WHITE);
            painter.circle_stroke(t, 5.0, line);
            let r = Rect::from_center_size(map.to_screen(s), Vec2::splat(9.0));
            painter.rect_filled(r, 0.0, Color32::WHITE);
            painter.rect_stroke(r, 0.0, line, egui::StrokeKind::Inside);
        }
        for i in 0..l.letters.len() {
            if let Some(a) = anchor(l, i) {
                let fill = if sel == Some(i) { accent } else { Color32::WHITE };
                diamond(painter, map.to_screen(a), DIAMOND, fill, line);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Modifiers, PointerButton};
    use emb_geom::BBox;
    use emb_model::FontRef;

    use super::*;
    use crate::draw::Tool;
    use crate::lettering::LetteringDialog;
    use crate::test_util::Harness;

    /// "Anna" in Block Sans at 20 mm, selected, in the Reshape tool.
    fn anna() -> (Harness, ObjectId) {
        let mut h = Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 10.0),
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            20.0,
        ));
        let id = h.id(0);
        h.st.zoom_to = Some(BBox::new(Point::new(-40.0, -20.0), Point::new(40.0, 20.0)));
        h.frame(vec![]);
        h.st.set_tool(Tool::Reshape);
        h.st.selection.set(id);
        h.frame(vec![]);
        (h, id)
    }

    fn lettering(h: &Harness, id: ObjectId) -> Lettering {
        match &h.st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            _ => panic!(),
        }
    }

    fn letter_center(l: &Lettering, i: usize) -> Point {
        l.letters[i]
            .parts
            .iter()
            .filter_map(|p| p.control_bbox())
            .reduce(BBox::union)
            .unwrap()
            .center()
    }

    /// The two handles of an oval change its two radii, also when it is
    /// tilted; Shift makes a circle.
    #[test]
    fn the_handles_of_an_oval_change_its_radii() {
        let (mut h, id) = anna();
        let font = h.st.fonts.get(&FontRef::embroidery("Block Sans", "")).unwrap();
        h.st.doc.edit("oval", |d| {
            if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
                l.placement = Transform::IDENTITY;
                l.baseline = Baseline::Oval {
                    rx_mm: 25.0,
                    ry_mm: 12.0,
                    clockwise: true,
                    tilt_deg: 90.0,
                };
                emb_letter::relayout(l, font.source());
            }
        });
        h.frame(vec![]);
        let radii = |h: &Harness| lettering(h, id).baseline.radii().unwrap();
        // The side of the oval is under its middle now, 25 mm down.
        let side = side_handle(&lettering(&h, id)).unwrap();
        assert!(side.distance(Point::new(0.0, 25.0)) < 1e-9);
        let (from, to) = (h.screen(side), h.screen(Point::new(4.0, 18.0)));
        h.drag(PointerButton::Primary, from, to, Modifiers::NONE);
        let (rx, ry) = radii(&h);
        assert!((rx - 18.0).abs() < 0.5 && ry == 12.0, "{rx} {ry}");
        let top = radius_handle(&lettering(&h, id)).unwrap();
        let (from, to) = (h.screen(top), h.screen(Point::new(15.0, 0.0)));
        h.drag(PointerButton::Primary, from, to, Modifiers::SHIFT);
        let (rx, ry) = radii(&h);
        assert!((ry - 15.0).abs() < 0.5 && rx == ry, "{rx} {ry}");
        h.st.undo();
        h.st.undo();
        assert_eq!(radii(&h), (25.0, 12.0));
    }

    #[test]
    fn drag_a_letter_moves_only_that_letter() {
        let (mut h, id) = anna();
        let before = lettering(&h, id);
        let from = h.screen(anchor(&before, 1).unwrap());
        h.drag(
            PointerButton::Primary,
            from,
            from + Vec2::new(0.0, 40.0),
            Modifiers::NONE,
        );
        let after = lettering(&h, id);
        assert_eq!(h.st.reshape.letter, Some((id, 1)), "the letter is selected");
        let dy = letter_center(&after, 1).y - letter_center(&before, 1).y;
        assert!(dy > 3.0, "{dy}");
        assert!(letter_center(&after, 2).distance(letter_center(&before, 2)) < 1e-6);
        assert!(after.edit(1).is_some_and(|e| e.offset.y > 3.0));
        h.st.undo();
        assert_eq!(lettering(&h, id), before, "one undo step");
    }

    #[test]
    fn shift_drag_kerns_the_letters_after() {
        let (mut h, id) = anna();
        let before = lettering(&h, id);
        let from = h.screen(anchor(&before, 2).unwrap());
        h.drag(
            PointerButton::Primary,
            from,
            from + Vec2::new(40.0, 0.0),
            Modifiers::SHIFT,
        );
        let after = lettering(&h, id);
        let k = after.edit(2).unwrap().kern_mm;
        assert!(k > 3.0, "{k}");
        for i in 2..4 {
            let dx = letter_center(&after, i).x - letter_center(&before, i).x;
            assert!((dx - k).abs() < 1e-6, "{i} {dx} {k}");
        }
        assert!(letter_center(&after, 1).distance(letter_center(&before, 1)) < 1e-6);
    }

    /// The audit of 2026-12-14: lettering from shapes has no kerning (its
    /// letters stay at their places), so Shift+drag moves only the letter,
    /// as a drag does.
    #[test]
    fn shift_drag_moves_a_letter_of_shapes() {
        let mut h = Harness::empty();
        let f = emb_letter::bundled::font("Lato", "Bold").unwrap();
        let s = 15.0 / f.cap_height;
        let mut x = -20.0;
        let mut shapes: Vec<Vec<Vec<Point>>> = Vec::new();
        for c in "Anna".chars() {
            let g = f.glyph(c).unwrap();
            let rings = f.contours(g).into_iter();
            shapes.push(
                rings
                    .map(|r| r.into_iter().map(|p| Point::new(x + p.x * s, p.y * s)).collect())
                    .collect(),
            );
            x += f.advance(g) * s;
        }
        let groups = emb_letter::shape_letters::find_letters(&shapes);
        let stop = std::sync::atomic::AtomicBool::new(false);
        let made = emb_letter::shape_letters::make_letters(&groups, &stop, &Default::default()).unwrap();
        let mut l = Lettering::of_shapes(made[0].clone(), groups[0].origin);
        emb_letter::relayout_shapes(&mut l);
        let id = h.st.doc.edit("add", |d| {
            d.add_object(emb_model::ThreadId(0), ObjectKind::Lettering(Box::new(l)))
        });
        h.st.zoom_to = Some(BBox::new(Point::new(-40.0, -20.0), Point::new(40.0, 20.0)));
        h.frame(vec![]);
        h.st.set_tool(Tool::Reshape);
        h.st.selection.set(id);
        h.frame(vec![]);
        let before = lettering(&h, id);
        let from = h.screen(anchor(&before, 2).unwrap());
        h.drag(
            PointerButton::Primary,
            from,
            from + Vec2::new(40.0, 0.0),
            Modifiers::SHIFT,
        );
        let after = lettering(&h, id);
        assert!(after.edits.iter().all(|e| e.kern_mm == 0.0), "{:?}", after.edits);
        assert!(letter_center(&after, 2).x > letter_center(&before, 2).x + 3.0);
        assert!(letter_center(&after, 3).distance(letter_center(&before, 3)) < 1e-6);
    }

    #[test]
    fn turn_and_size_handles() {
        let (mut h, id) = anna();
        h.st.reshape.letter = Some((id, 0));
        let l = lettering(&h, id);
        let pivot = l.letter_point(0, l.letters[0].center).unwrap();
        // Turn: the handle above the letter to the right of the middle.
        let t = turn_handle(&l, 0).unwrap();
        let to = Point::new(pivot.x + pivot.distance(t), pivot.y);
        h.drag(PointerButton::Primary, h.screen(t), h.screen(to), Modifiers::NONE);
        let deg = lettering(&h, id).edit(0).unwrap().rotate_deg;
        assert!((deg - 90.0).abs() < 2.0, "{deg}");
        h.st.undo();
        // Size: the corner twice as far from the middle.
        let s = size_handle(&l, 0).unwrap();
        let to = pivot + (s - pivot) * 2.0;
        h.drag(PointerButton::Primary, h.screen(s), h.screen(to), Modifiers::NONE);
        let scale = lettering(&h, id).edit(0).unwrap().scale;
        assert!((scale - 2.0).abs() < 0.05, "{scale}");
    }

    #[test]
    fn reshape_one_letter_and_keep_it() {
        let (mut h, id) = anna();
        h.st.reshape.letter = Some((id, 1));
        h.frame(vec![]);
        let l = lettering(&h, id);
        let k = l.paths_of_letter(1).start;
        let path =
            h.st.doc
                .design()
                .object(id)
                .unwrap()
                .kind
                .paths()
                .nth(k)
                .unwrap()
                .clone();
        let (_, node) = NodePath::from_path(&path).nodes().next().unwrap();
        let from = h.screen(node);
        h.drag(
            PointerButton::Primary,
            from,
            from + Vec2::new(25.0, 0.0),
            Modifiers::NONE,
        );
        let after = lettering(&h, id);
        let moved = after.letters[1].parts.clone();
        assert_ne!(moved, l.letters[1].parts, "the node moved");
        assert_eq!(after.letters[0].parts, l.letters[0].parts);
        assert!(after.edit(1).is_some_and(|e| e.shape.is_some()));
        // A new layout (here: a change of the last letter) keeps the shape.
        let mut n = after.clone();
        n.retarget_edits("Anne");
        n.text = "Anne".into();
        assert!(crate::lettering::relayout(&mut h.st, &mut n));
        let near = n.letters[1].parts.iter().zip(&moved).all(|(a, b)| {
            a.paths()
                .flat_map(|p| p.points().collect::<Vec<_>>())
                .zip(b.paths().flat_map(|p| p.points().collect::<Vec<_>>()))
                .all(|(x, y)| x.distance(y) < 1e-6)
        });
        assert!(near, "the changed letter stays changed");
    }

    #[test]
    fn diamonds_follow_the_envelope() {
        let (mut h, id) = anna();
        let flat = lettering(&h, id);
        let mut l = flat.clone();
        l.envelope = emb_model::Envelope {
            shape: emb_model::EnvelopeShape::ArchOver,
            amount: 0.5,
        };
        assert!(crate::lettering::relayout(&mut h.st, &mut l));
        let b = l.envelope_box.unwrap();
        for i in 0..l.letters.len() {
            let (a, f) = (anchor(&l, i).unwrap(), anchor(&flat, i).unwrap());
            // Arch over moves the baseline up by half the height times sin(pi u).
            let u = (a.x - l.placement.e - b.min.x) / b.width();
            let up = 0.5 * 20.0 * (std::f64::consts::PI * u).sin();
            assert!((f.y - a.y - up).abs() < 1e-6, "letter {i}: {a:?} {f:?} {up}");
        }
        assert!(
            anchor(&l, 1).unwrap().y < anchor(&l, 0).unwrap().y - 2.0,
            "the middle bows up"
        );
    }

    #[test]
    fn circle_radius_handle() {
        let (mut h, id) = anna();
        h.st.doc.edit("Circle", |d| {
            if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
                l.baseline = Baseline::Circle {
                    radius_mm: 15.0,
                    clockwise: true,
                };
            }
        });
        let mut l = lettering(&h, id);
        assert!(crate::lettering::relayout(&mut h.st, &mut l));
        h.st.doc.edit("Layout", |d| {
            d.object_mut(id).unwrap().kind = ObjectKind::Lettering(Box::new(l.clone()));
        });
        h.frame(vec![]);
        let from = radius_handle(&l).unwrap();
        let center = l.placement.apply(Point::ZERO);
        let to = center + (from - center) * 1.5;
        h.drag(PointerButton::Primary, h.screen(from), h.screen(to), Modifiers::NONE);
        let r = lettering(&h, id).baseline.radius().unwrap();
        assert!((r - 22.5).abs() < 0.5, "{r}");
    }
}
