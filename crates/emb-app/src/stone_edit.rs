//! The Edit Stones tool (P34 Milestone 2, ADR 0363): select single stones of
//! any rhinestone object, also of a run or a fill, and move, turn, change or
//! remove them. The object keeps its line or its shape.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Stroke};
use emb_geom::Point;
use emb_model::bling::{PlacedStone, StoneChange};
use emb_model::{BlingLayout, MergeKey, ObjectId, ObjectKind};

use crate::a11y::Named;
use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::manipulate::ViewMap;

/// A selected stone: its object, and where the layout puts it.
pub type StoneId = (ObjectId, Point);

#[derive(Debug, Default)]
pub struct StoneUi {
    /// The Cutting Template window (`stone_template.rs`).
    pub template: crate::stone_template::TemplateWindow,
    /// The Stone Lettering window (`stone_text.rs`).
    pub text: crate::stone_text::TextWindow,
    selected: Vec<StoneId>,
    drag: Option<Drag>,
    count: u64,
}

#[derive(Debug, Clone, Copy)]
enum Drag {
    /// The stones move; the last place of the pointer in the design.
    Move { last: Point },
    /// A box on the screen; Shift adds to the selection.
    Box { from: Pos2, add: bool },
}

impl StoneUi {
    /// Another design comes in front: the selected stones and the question of
    /// the template are of the other one.
    pub fn design_changed(&mut self) {
        self.selected.clear();
        self.drag = None;
        self.template.design_changed();
    }
}

/// The placed stones have the places of the same calculation, so the noise is
/// small.
fn same(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-6
}

/// Stones by their place: a box can select 20,000 of them.
struct StoneSet<'a>(HashMap<(ObjectId, i64, i64), Vec<&'a Point>>);

impl<'a> StoneSet<'a> {
    const CELL_MM: f64 = 1e-3;

    fn new(ids: &'a [StoneId]) -> StoneSet<'a> {
        let mut map: HashMap<_, Vec<&Point>> = HashMap::with_capacity(ids.len());
        for (o, p) in ids {
            let (x, y) = Self::key(*p);
            map.entry((*o, x, y)).or_default().push(p);
        }
        StoneSet(map)
    }

    fn key(p: Point) -> (i64, i64) {
        let k = |v: f64| (v / Self::CELL_MM).floor() as i64;
        (k(p.x), k(p.y))
    }

    fn has(&self, s: &PlacedStone) -> bool {
        let (x, y) = Self::key(s.laid);
        (-1..=1).any(|dy| {
            (-1..=1).any(|dx| {
                let cell = self.0.get(&(s.object, x.saturating_add(dx), y.saturating_add(dy)));
                cell.is_some_and(|c| c.iter().any(|p| same(**p, s.laid)))
            })
        })
    }
}

impl AppState {
    /// The selected stones that are still in the design.
    pub fn selected_stones(&self) -> Vec<PlacedStone> {
        if self.stone_ui.selected.is_empty() {
            return Vec::new();
        }
        let sel = StoneSet::new(&self.stone_ui.selected);
        (self.placed_stones().iter()).filter(|s| sel.has(s)).cloned().collect()
    }

    /// The stones that the tool can change: of shown objects with no lock.
    fn free_stones(&self) -> Vec<PlacedStone> {
        let d = self.doc.design();
        let free: HashSet<ObjectId> = (d.objects().iter())
            .filter(|o| !o.locked && self.view_filter.shows(o))
            .map(|o| o.id)
            .collect();
        (self.placed_stones().iter())
            .filter(|s| free.contains(&s.object))
            .cloned()
            .collect()
    }

    /// Selects some stones that are not round, for the pictures of the windows.
    #[cfg(test)]
    pub fn select_stones_for_pictures(&mut self) {
        let shaped = (self.placed_stones().iter())
            .filter(|s| !s.stone.shape.is_round())
            .skip(40)
            .take(6)
            .map(|s| (s.object, s.laid))
            .collect();
        self.stone_ui.selected = shaped;
    }

    /// Does `change` with the selected stones. With `key`, it goes in the
    /// undo step of the same key.
    pub fn change_stones(&mut self, change: StoneChange, key: Option<&str>) -> bool {
        let stones = self.selected_stones();
        if stones.is_empty() {
            return false;
        }
        let mut objects: Vec<(ObjectId, Vec<Point>)> = Vec::new();
        for s in &stones {
            match objects.iter_mut().find(|(o, _)| *o == s.object) {
                Some((_, v)) => v.push(s.laid),
                None => objects.push((s.object, vec![s.laid])),
            }
        }
        // An object with no stones goes.
        let all = self.placed_stones();
        let empty: Vec<ObjectId> = (objects.iter())
            .filter(|(o, v)| change == StoneChange::Remove && all.iter().filter(|s| s.object == *o).count() == v.len())
            .map(|(o, _)| *o)
            .collect();
        let label = match &change {
            StoneChange::Move(_) => tr("Move stones"),
            StoneChange::Stone(_) => tr("Change stones"),
            StoneChange::Turn(_) => tr("Turn stones"),
            StoneChange::Remove => tr("Remove stones"),
            StoneChange::Reset => tr("Put stones back"),
        };
        let run = |d: &mut emb_model::Design| {
            for (id, places) in &objects {
                if let Some(ObjectKind::Bling(b)) = d.object_mut(*id).map(|o| &mut o.kind) {
                    b.edit_stones(places, &change);
                }
            }
            for id in &empty {
                d.remove_object(*id);
            }
        };
        match key {
            Some(k) => self.doc.edit_merged(label, MergeKey::new(k.to_string()), run),
            None => self.doc.edit(label, run),
        }
        match &change {
            StoneChange::Remove => self.stone_ui.selected.clear(),
            // Single stones have their places in the layout.
            StoneChange::Move(by) => {
                let d = self.doc.design();
                for (id, p) in &mut self.stone_ui.selected {
                    if let Some(ObjectKind::Bling(b)) = d.object(*id).map(|o| &o.kind)
                        && matches!(b.layout, BlingLayout::Stones { .. })
                    {
                        *p += *by;
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// The arrow keys: moves the selected stones by `dx` and `dy` on the
    /// screen.
    pub fn nudge_stones(&mut self, dx: f64, dy: f64) -> bool {
        let inv = self.doc.design().rotation_transform().inverse().unwrap_or_default();
        let by = inv.apply_vector(Point::new(dx, dy));
        let key = format!("stones-nudge-{}", self.stone_ui.count);
        self.change_stones(StoneChange::Move(by), Some(&key))
    }

    /// The keys of the tool: Delete and Backspace remove, Esc clears the
    /// selection, and with no selection it ends the tool.
    pub fn stone_key(&mut self, key: egui::Key) -> bool {
        match key {
            egui::Key::Delete | egui::Key::Backspace => self.change_stones(StoneChange::Remove, None),
            egui::Key::Escape => {
                if self.stone_ui.drag.is_some() || !self.stone_ui.selected.is_empty() {
                    self.stone_ui.drag = None;
                    self.stone_ui.selected.clear();
                } else {
                    self.set_tool(crate::draw::Tool::Select);
                }
                true
            }
            _ => false,
        }
    }

    pub fn has_selected_stones(&self) -> bool {
        self.tool == crate::draw::Tool::EditStones && !self.selected_stones().is_empty()
    }

    pub(crate) fn select_stone(&mut self, s: &PlacedStone, add: bool) {
        let sel = &mut self.stone_ui.selected;
        let at = sel.iter().position(|(o, p)| *o == s.object && same(*p, s.laid));
        match (at, add) {
            (Some(i), true) => {
                sel.remove(i);
            }
            (None, true) => sel.push((s.object, s.laid)),
            (_, false) => *sel = vec![(s.object, s.laid)],
        }
        self.stone_ui.count += 1;
        self.selection.set(s.object);
    }
}

/// The top stone at `p` (a place in the design), `tol` mm round it.
fn stone_at(stones: &[PlacedStone], p: Point, tol: f64) -> Option<&PlacedStone> {
    (stones.iter().rev())
        .filter(|s| s.at.distance(p) <= s.radius + tol)
        .min_by(|a, b| {
            let d = |s: &PlacedStone| (s.at.distance(p) / s.radius.max(0.1) * 100.0).round();
            d(a).total_cmp(&d(b))
        })
}

pub fn tool_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    let shift = ui.input(|i| i.modifiers.shift);
    let tol = 3.0 / st.view.scale();
    let at = |pos: Pos2| map.to_design(pos);
    if let Some(pos) = response.hover_pos()
        && st.stone_ui.drag.is_none()
    {
        let over = stone_at(&st.free_stones(), at(pos), tol).is_some();
        ui.ctx()
            .set_cursor_icon(if over { CursorIcon::Move } else { CursorIcon::Default });
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let stones = st.free_stones();
        st.stone_ui.drag = Some(match stone_at(&stones, at(origin), tol) {
            Some(s) => {
                let selected = (st.stone_ui.selected.iter()).any(|(o, p)| *o == s.object && same(*p, s.laid));
                if !selected {
                    st.select_stone(s, shift);
                }
                st.stone_ui.count += 1;
                Drag::Move { last: at(origin) }
            }
            None => Drag::Box {
                from: origin,
                add: shift,
            },
        });
    }
    if let Some(pos) = ui.input(|i| i.pointer.latest_pos())
        && let Some(Drag::Move { last }) = st.stone_ui.drag
        && response.dragged_by(egui::PointerButton::Primary)
    {
        let by = at(pos) - last;
        if by != Point::ZERO {
            let key = format!("stones-drag-{}", st.stone_ui.count);
            st.change_stones(StoneChange::Move(by), Some(&key));
            st.stone_ui.drag = Some(Drag::Move { last: at(pos) });
        }
    }
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        let end = ui.input(|i| i.pointer.latest_pos());
        match st.stone_ui.drag.take() {
            Some(Drag::Move { .. }) => {
                st.doc.end_merge();
                st.stone_ui.count += 1;
            }
            Some(Drag::Box { from, add }) => {
                if !add {
                    st.stone_ui.selected.clear();
                }
                let area = Rect::from_two_pos(from, end.unwrap_or(from));
                let old = StoneSet::new(&st.stone_ui.selected);
                let new: Vec<StoneId> = (st.free_stones().iter())
                    .filter(|s| area.contains(map.to_screen(s.at)) && !old.has(s))
                    .map(|s| (s.object, s.laid))
                    .collect();
                st.stone_ui.selected.extend(new);
                st.stone_ui.count += 1;
            }
            None => {}
        }
        return;
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        match stone_at(&st.free_stones(), at(pos), tol).cloned() {
            Some(s) => st.select_stone(&s, shift),
            None if !shift => st.stone_ui.selected.clear(),
            None => {}
        }
    }
}

/// The outline of each selected stone, and the box of a drag.
pub fn draw_overlay(painter: &egui::Painter, ui: &egui::Ui, st: &AppState, map: &ViewMap, accent: Color32) {
    for s in st.selected_stones() {
        let c = map.to_screen(s.at);
        let r = c.distance(map.to_screen(s.at + Point::new(s.radius, 0.0)));
        if !painter.clip_rect().expand(r).contains(c) {
            continue;
        }
        if s.stone.shape.is_round() {
            painter.circle_stroke(c, r, Stroke::new(4.0, Color32::WHITE));
            painter.circle_stroke(c, r, Stroke::new(2.0, accent));
            continue;
        }
        let n = crate::bling::outline_points(r);
        let ring: Vec<Pos2> = s.outline_of(n).into_iter().map(|p| map.to_screen(p)).collect();
        painter.add(egui::Shape::closed_line(ring.clone(), Stroke::new(4.0, Color32::WHITE)));
        painter.add(egui::Shape::closed_line(ring, Stroke::new(2.0, accent)));
    }
    if let Some(Drag::Box { from, .. }) = st.stone_ui.drag
        && let Some(to) = ui.input(|i| i.pointer.latest_pos())
    {
        let r = Rect::from_two_pos(from, to);
        painter.rect(
            r,
            0.0,
            accent.gamma_multiply(0.12),
            Stroke::new(1.0, accent),
            egui::StrokeKind::Middle,
        );
    }
}

/// The property bar of the tool.
pub fn bar(ui: &mut egui::Ui, st: &mut AppState) {
    let stones = st.selected_stones();
    let Some(first) = stones.first() else {
        ui.label(tr("Click a stone, or drag a box round stones. Shift: more stones."));
        return;
    };
    ui.label(fill("{} selected", &[&stones.len()]));
    let mut stone = (*first.stone).clone();
    let mut mine = st.settings.my_stones.clone();
    let key = format!("stones-kind-{}", st.stone_ui.count);
    if crate::bling::stone_ui(ui, "edit_stone", &mut stone, &mut mine) {
        st.change_stones(StoneChange::Stone(stone), Some(&key));
    }
    if mine != st.settings.my_stones {
        let mut s = st.settings.clone();
        s.my_stones = mine;
        st.set_settings(s);
    }
    if stones.iter().any(|s| !s.stone.shape.is_round()) {
        // No label: in German the last button was past the end of the bar on a
        // screen of 1366 points.
        // The angle of the first stone; the others turn by the same amount.
        let was = first.angle_deg.rem_euclid(360.0);
        let mut deg = was;
        let field = crate::workspace::drag(&mut deg)
            .range(0.0..=360.0)
            .clamp_existing_to_range(false)
            .max_decimals(1)
            .suffix("°");
        let field = ui
            .add(field)
            .on_hover_text(tr("The angle of the stone. More stones turn by the same amount."));
        if field.changed() && deg != was {
            let key = format!("stones-turn-{}", st.stone_ui.count);
            st.change_stones(StoneChange::Turn(deg - was), Some(&key));
        }
        if field.drag_stopped() {
            st.doc.end_merge();
        }
    }
    if ui
        .button(egui_phosphor::regular::TRASH)
        .named(tr("Remove"))
        .on_hover_text(tr("Take the selected stones out (Delete)."))
        .clicked()
    {
        st.change_stones(StoneChange::Remove, None);
    }
    let changed = stones.iter().any(|s| s.changed);
    if ui
        .add_enabled(changed, egui::Button::new(tr("Put Back")))
        .on_hover_text(tr("The selected stones are again as their run or fill puts them."))
        .clicked()
    {
        st.change_stones(StoneChange::Reset, None);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, Modifiers, PointerButton};
    use emb_geom::Path;
    use emb_model::{Bling, Rgb, Stone, StoneShape};

    use super::*;
    use crate::draw::Tool;
    use crate::test_util::Harness;

    /// A run of 10 stones from (0, 0) to (30, 0).
    fn run(locked: bool) -> (Harness, ObjectId) {
        let mut h = Harness::empty();
        let id = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Stones", Rgb(0, 0, 0));
            let path = Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 0.0));
            let b = Bling::new(Stone::default(), BlingLayout::Run { path });
            let id = d.add_object(t, ObjectKind::Bling(Box::new(b)));
            d.object_mut(id).unwrap().locked = locked;
            id
        });
        h.st.set_tool(Tool::EditStones);
        h.frame(Vec::new());
        (h, id)
    }

    fn places(h: &Harness) -> Vec<Point> {
        h.st.placed_stones().iter().map(|s| s.at).collect()
    }

    #[test]
    fn a_click_a_drag_and_the_keys_change_one_stone() {
        let (mut h, id) = run(false);
        let start = places(&h);
        let map = h.map();
        let at = |x: f64, y: f64| map.to_screen(Point::new(x, y));
        h.click(PointerButton::Primary, at(start[3].x, 0.3));
        assert_eq!(h.st.selected_stones().len(), 1);
        // A drag is one undo step; the run stays a run.
        h.drag(
            PointerButton::Primary,
            at(start[3].x, 0.0),
            at(start[3].x, 8.0),
            Modifiers::NONE,
        );
        let now = places(&h);
        assert_eq!(now.len(), 10);
        assert!((now[3].y - 8.0).abs() < 0.3, "{:?}", now[3]);
        assert!((0..10).all(|i| i == 3 || now[i] == start[i]));
        h.st.undo();
        assert_eq!(places(&h), start);
        h.st.redo();
        // The arrow keys, and Delete.
        h.key(Key::ArrowDown);
        assert!(places(&h)[3].y > now[3].y);
        h.key(Key::Delete);
        assert_eq!(places(&h).len(), 9);
        assert!(h.st.selected_stones().is_empty());
        let ObjectKind::Bling(b) = &h.st.doc.design().object(id).unwrap().kind else {
            panic!()
        };
        assert!(matches!(b.layout, BlingLayout::Run { .. }));
        // Esc: the tool ends.
        h.key(Key::Escape);
        assert_eq!(h.st.tool, Tool::Select);
    }

    #[test]
    fn a_box_selects_stones_and_the_last_one_takes_its_object_away() {
        let (mut h, _) = run(false);
        let map = h.map();
        let at = |x: f64, y: f64| map.to_screen(Point::new(x, y));
        h.drag(PointerButton::Primary, at(-3.0, -5.0), at(8.0, 5.0), Modifiers::NONE);
        assert_eq!(h.st.selected_stones().len(), 3);
        h.drag(PointerButton::Primary, at(12.0, -5.0), at(18.0, 5.0), Modifiers::SHIFT);
        let n = h.st.selected_stones().len();
        assert!(n >= 4, "{n}");
        let drop = Stone::default().with_shape(StoneShape::Drop);
        assert!(h.st.change_stones(StoneChange::Stone(drop.clone()), None));
        assert!(h.st.change_stones(StoneChange::Turn(30.0), None));
        let s = h.st.selected_stones();
        assert!(s.len() == n && s.iter().all(|x| *x.stone == drop && (x.angle_deg - 120.0).abs() < 1e-9));
        assert!(h.st.change_stones(StoneChange::Reset, None));
        assert_eq!(h.st.placed_stones().iter().filter(|s| s.edited).count(), 0);
        h.drag(PointerButton::Primary, at(-3.0, -5.0), at(33.0, 5.0), Modifiers::NONE);
        assert_eq!(h.st.selected_stones().len(), 10);
        h.key(Key::Delete);
        assert!(h.st.doc.design().objects().is_empty());
        h.st.undo();
        assert_eq!(places(&h).len(), 10);
    }

    /// The review of P34: a single stone that went over another one was lost,
    /// and the drag stopped there.
    #[test]
    fn a_single_stone_goes_over_another_one() {
        let (mut h, id) = run(false);
        h.st.doc.edit("t", |d| d.to_single_stones(&[id]));
        let start = places(&h);
        let map = h.map();
        let at = |x: f64, y: f64| map.to_screen(Point::new(x, y));
        // The last stone goes on the one before, then the arrow key moves it on.
        h.drag(
            PointerButton::Primary,
            at(start[9].x, 0.0),
            at(start[8].x, 0.0),
            Modifiers::NONE,
        );
        assert_eq!(places(&h).len(), 10);
        assert_eq!(h.st.selected_stones().len(), 1);
        assert_eq!(h.st.placed_stones().iter().filter(|s| s.overlaps).count(), 2);
        h.st.nudge_stones(0.0, 9.0);
        assert!(places(&h).iter().any(|p| p.y > 8.0));
        assert!(h.st.placed_stones().iter().all(|s| !s.overlaps && !s.changed));
        h.key(Key::Delete);
        assert_eq!(places(&h).len(), 9);
    }

    #[test]
    fn a_box_round_twenty_thousand_stones_is_quick() {
        let mut h = Harness::empty();
        let n = 142;
        let points = (0..n * n)
            .map(|k| Point::new(f64::from(k % n) * 3.5, f64::from(k / n) * 3.5))
            .collect();
        let id = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Stones", Rgb(0, 0, 0));
            let b = Bling::new(Stone::default(), BlingLayout::Stones { points });
            d.add_object(t, ObjectKind::Bling(Box::new(b)))
        });
        h.st.stone_ui.selected = h.st.placed_stones().iter().map(|s| (id, s.laid)).collect();
        let start = std::time::Instant::now();
        assert_eq!(h.st.selected_stones().len(), 20_164);
        assert!(h.st.change_stones(StoneChange::Move(Point::new(0.5, 0.0)), None));
        assert!(h.st.change_stones(StoneChange::Turn(5.0), None));
        assert_eq!(h.st.selected_stones().len(), 20_164);
        // (It took 20 s in a debug build.)
        assert!(start.elapsed().as_secs_f64() < 5.0, "{:?}", start.elapsed());
    }

    #[test]
    fn a_locked_object_keeps_its_stones() {
        let (mut h, _) = run(true);
        let map = h.map();
        let at = |x: f64, y: f64| map.to_screen(Point::new(x, y));
        h.click(PointerButton::Primary, at(0.0, 0.0));
        h.drag(PointerButton::Primary, at(-3.0, -5.0), at(33.0, 5.0), Modifiers::NONE);
        assert!(h.st.selected_stones().is_empty());
    }
}
