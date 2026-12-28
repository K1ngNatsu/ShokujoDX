//! The chart tools of cross stitch (P34 Milestone 4, ADR 0366): lines, boxes
//! and circles, the flood fill, the block, text on the grid, and the lock of a
//! color. The grid is the one of `cross.rs`.

use eframe::egui::{self, Color32, CursorIcon, Shape, Stroke};
use emb_model::cross::{CrossStitch, Part};
use emb_model::cross_tools::{self, At, Block, NoFlood};
use emb_model::{Design, ObjectId, ThreadId};

use crate::app::AppState;
use crate::draw::{Tool, thread_for_new};
use crate::i18n::{fill, tr};
use crate::manipulate::ViewMap;

/// What the shape tool draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridShape {
    #[default]
    Line,
    Box,
    Circle,
}

/// The state of the chart tools.
#[derive(Debug, Clone)]
pub struct ChartUi {
    shape: GridShape,
    filled: bool,
    /// The flood tool makes backstitch round the area, and no crosses in it.
    around: bool,
    /// The cell where the drag started.
    from: Option<At>,
    /// The selected box of the block tool and its grid.
    block: Option<(CrossStitch, At, At)>,
    /// The drag moves the block, and does not make a new box.
    moves: bool,
    /// The copy that the next click puts on the grid.
    stamp: Option<Block>,
    pub text: String,
    /// The cells of one dot of a letter, on each side.
    pub dot: i32,
}

impl Default for ChartUi {
    fn default() -> Self {
        ChartUi {
            shape: GridShape::Line,
            filled: false,
            around: false,
            from: None,
            block: None,
            moves: false,
            stamp: None,
            text: "ABC".into(),
            dot: 1,
        }
    }
}

impl ChartUi {
    /// Another design comes in front: the box was in the other one. A copy
    /// stays, so it can go in this design.
    pub fn end(&mut self) {
        (self.from, self.block, self.moves) = (None, None, false);
    }
}

fn in_box(p: At, a: At, b: At) -> bool {
    (a.0.min(b.0)..=a.0.max(b.0)).contains(&p.0) && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1)
}

/// The end of a drag with Shift: a square, or a line at a step of 45°.
fn even(a: At, b: At, shape: GridShape) -> At {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = dx.abs().max(dy.abs());
    if shape == GridShape::Line && dx.abs().min(dy.abs()) * 2 < n {
        return if dx.abs() > dy.abs() { (b.0, a.1) } else { (a.0, b.1) };
    }
    let side = |d: i32| if d < 0 { -n } else { n };
    (a.0 + side(dx), a.1 + side(dy))
}

impl AppState {
    /// `true` if the color of the tools is locked on the grid; it says so.
    pub fn cross_color_locked(&mut self, grid: &CrossStitch) -> bool {
        let d = self.doc.design();
        // With no color chosen, the tools use the first one (`thread_for_new`).
        let color = (self.current_thread.filter(|t| d.thread(*t).is_some())).or(d.threads.first().map(|t| t.id));
        let locked = color.is_some_and(|t| d.cross_colors(grid).contains(&(t, true)));
        if locked {
            self.message = tr("This color is locked on the grid. Open its lock in the property bar first.").into();
        }
        locked
    }

    /// Makes one change of the grid with the current color as one undo step.
    /// `f` gives the objects that have the new cells; with none of them,
    /// nothing changes.
    fn cross_change(&mut self, label: &'static str, f: impl FnOnce(&mut Design, ThreadId) -> Vec<ObjectId>) -> bool {
        // On a copy first: a change of nothing makes no undo step.
        let mut test = self.doc.design().clone();
        let thread = thread_for_new(&mut test, self.current_thread);
        let ids = f(&mut test, thread);
        let ids: Vec<ObjectId> = ids.into_iter().filter(|id| test.object(*id).is_some()).collect();
        // The mirror of an even block is the same block.
        if ids.is_empty() || test.same_content(self.doc.design()) {
            return false;
        }
        self.doc.edit(label, |d| *d = test);
        self.selection.set_all(ids);
        true
    }

    fn paint_cells(&mut self, grid: &CrossStitch, label: &'static str, cells: &[At]) {
        if self.cross_color_locked(grid) {
            return;
        }
        let part = self.cross.part;
        let cells: Vec<(i32, i32, Part)> = cells.iter().map(|&(c, r)| (c, r, part)).collect();
        if !self.cross_change(label, |d, t| d.cross_paint(grid, t, &cells).into_iter().collect()) {
            self.message = tr("Nothing changed: these cells are locked, or they have this color.").into();
            return;
        }
        self.current_thread = (self.selection.single())
            .and_then(|id| self.doc.design().object(id))
            .map(|o| o.thread)
            .or(self.current_thread);
    }

    fn cross_flood(&mut self, grid: &CrossStitch, at: At) {
        let cells = match self.doc.design().cross_flood(grid, at) {
            Ok(c) => c,
            Err(NoFlood::Open) => {
                self.message = tr("This area is open. Close it with crosses or backstitch lines, then fill it.").into();
                return;
            }
            Err(NoFlood::Locked) => {
                self.message = tr("This color is locked on the grid. Open its lock in the property bar first.").into();
                return;
            }
        };
        if !self.cross.chart.around {
            return self.paint_cells(grid, tr("Fill cells"), &cells);
        }
        if self.cross_color_locked(grid) {
            return;
        }
        let lines = cross_tools::outline(&cells);
        self.cross_change(tr("Outline cells"), |d, t| {
            (lines.iter())
                .filter_map(|[a, b]| d.cross_add_line(grid, t, *a, *b))
                .last()
                .into_iter()
                .collect()
        });
    }

    /// The selected box, if it is on the grid that the tools use now. (An
    /// object of another grid can be selected since: its box does not show.)
    fn cross_box(&self) -> Option<(CrossStitch, At, At)> {
        let b = self.cross.chart.block.as_ref();
        b.filter(|(g, ..)| g.same_grid(&self.cross_grid())).cloned()
    }

    pub fn has_cross_block(&self) -> bool {
        self.tool == Tool::CrossBlock && self.cross_box().is_some()
    }

    /// Takes the open cells of the selected box out.
    pub fn delete_cross_block(&mut self) -> bool {
        let Some((grid, a, b)) = self.cross_box() else {
            return false;
        };
        let mut test = self.doc.design().clone();
        if test.cross_clear_block(&grid, a, b) {
            self.doc.edit(tr("Delete cells"), |d| *d = test);
        }
        true
    }

    /// Puts what `change` makes of the open cells of the box in their place, `by`
    /// cells away. The box goes with them.
    fn change_block(&mut self, label: &'static str, by: At, change: impl Fn(&Block) -> Block) {
        let Some((grid, a, b)) = self.cross_box() else {
            return;
        };
        let block = change(&self.doc.design().cross_block(&grid, a, b, false));
        let at = (a.0.min(b.0).saturating_add(by.0), a.1.min(b.1).saturating_add(by.1));
        if !block.is_empty() {
            let mut in_the_way = false;
            self.cross_change(label, |d, _| {
                let ids = d.cross_replace_block(&grid, a, b, &block, at);
                in_the_way = ids.is_none();
                ids.unwrap_or_default()
            });
            if in_the_way {
                self.message = tr("A locked color is in the way. The cells stay where they are.").into();
                return;
            }
        }
        let end = (at.0 + block.cols - 1, at.1 + block.rows - 1);
        self.cross.chart.block = Some((grid, at, end));
    }

    /// Mirrors or turns the copy at the pointer, else the selected box.
    fn turn_block(&mut self, label: &'static str, change: fn(&Block) -> Block) {
        match &mut self.cross.chart.stamp {
            Some(s) => *s = change(s),
            None => self.change_block(label, (0, 0), change),
        }
    }

    fn copy_block(&mut self) {
        let Some((grid, a, b)) = self.cross_box() else {
            return;
        };
        let block = self.doc.design().cross_block(&grid, a, b, true);
        if block.is_empty() {
            self.message = tr("The box has no cross stitch.").into();
            return;
        }
        self.cross.chart.stamp = Some(block);
        self.message = tr("Click where the copy goes. Esc: no more copies.").into();
    }

    /// Esc and Delete of the chart tools. `true` if the key was used.
    pub fn chart_key(&mut self, key: egui::Key) -> bool {
        let c = &mut self.cross.chart;
        match key {
            egui::Key::Escape if c.from.take().is_some() => c.moves = false,
            egui::Key::Escape if c.stamp.take().is_some() => {}
            egui::Key::Escape if self.tool == Tool::CrossBlock && c.block.take().is_some() => {}
            egui::Key::Escape => self.set_tool(Tool::Select),
            egui::Key::Delete | egui::Key::Backspace if self.tool == Tool::CrossBlock => {
                return self.delete_cross_block();
            }
            _ => return false,
        }
        true
    }
}

/// The cells of the shape from `a` to `b`.
fn shape_cells(c: &ChartUi, a: At, b: At, shift: bool) -> Vec<At> {
    let b = if shift { even(a, b, c.shape) } else { b };
    match c.shape {
        GridShape::Line => cross_tools::line(a, b),
        GridShape::Box => cross_tools::rect(a, b, c.filled),
        GridShape::Circle => cross_tools::ellipse(a, b, c.filled),
    }
}

/// The text of the tool, with its first letter at `at`.
fn text_at(c: &ChartUi, at: At) -> Vec<At> {
    (cross_tools::text_cells(&c.text, c.dot).into_iter())
        .map(|(x, y)| (x.saturating_add(at.0), y.saturating_add(at.1)))
        .collect()
}

/// Canvas input of the chart tools.
pub fn tool_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    let grid = st.cross_grid();
    let cell = |p: egui::Pos2| grid.cell_at(map.to_design(p)).map(|(c, r, _)| (c, r));
    let here = ui.input(|i| i.pointer.latest_pos()).and_then(cell);
    let clicked = (response.clicked().then(|| response.interact_pointer_pos()).flatten()).and_then(cell);
    match st.tool {
        Tool::CrossFlood => {
            if let Some(at) = clicked {
                st.cross_flood(&grid, at);
            }
            return;
        }
        Tool::CrossText => {
            if let Some(at) = clicked {
                let cells = text_at(&st.cross.chart, at);
                if cells.is_empty() {
                    st.message = tr("Type the text in the property bar first.").into();
                } else {
                    st.paint_cells(&grid, tr("Text on the grid"), &cells);
                }
            }
            return;
        }
        Tool::CrossBlock if st.cross.chart.stamp.is_some() => {
            if let (Some(at), Some(block)) = (clicked, st.cross.chart.stamp.clone())
                && !st.cross_change(tr("Paste cells"), |d, _| d.cross_place(&grid, &block, at))
            {
                st.message = tr("Nothing changed: these cells are locked, or they have this color.").into();
            }
            return;
        }
        _ => {}
    }
    let block = st.tool == Tool::CrossBlock;
    let selected = |st: &AppState, p: At| {
        let b = st.cross.chart.block.as_ref();
        b.is_some_and(|(g, a, b)| g.same_grid(&grid) && in_box(p, *a, *b))
    };
    if block && response.hovered() {
        let over = here.is_some_and(|p| selected(st, p));
        ui.ctx()
            .set_cursor_icon(if over { CursorIcon::Move } else { CursorIcon::Crosshair });
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        let from = ui.input(|i| i.pointer.press_origin()).and_then(cell);
        st.cross.chart.from = from;
        st.cross.chart.moves = block && from.is_some_and(|p| selected(st, p));
    }
    let shift = ui.input(|i| i.modifiers.shift);
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        let Some((from, to)) = st.cross.chart.from.take().zip(here) else {
            return;
        };
        if !block {
            let cells = shape_cells(&st.cross.chart, from, to, shift);
            st.paint_cells(&grid, tr("Draw cells"), &cells);
        } else if st.cross.chart.moves {
            st.cross.chart.moves = false;
            let by = (to.0 - from.0, to.1 - from.1);
            if by != (0, 0) {
                st.change_block(tr("Move cells"), by, Block::clone);
            }
        } else {
            st.cross.chart.block = Some((grid.same_grid_empty(), from, to));
        }
        return;
    }
    if let Some(at) = clicked {
        if block {
            // A click out of the box takes it away.
            if !selected(st, at) {
                st.cross.chart.block = None;
            }
        } else {
            let cells = shape_cells(&st.cross.chart, at, at, false);
            st.paint_cells(&grid, tr("Draw cells"), &cells);
        }
    }
}

/// The cells and boxes in progress.
pub fn draw_overlay(painter: &egui::Painter, ui: &egui::Ui, st: &AppState, map: &ViewMap, grid: &CrossStitch) {
    let accent = crate::kit::accent(ui.visuals());
    let c = &st.cross.chart;
    let s = |x: i32, y: i32| map.to_screen(grid.at(f64::from(x), f64::from(y)));
    let quad = |a: At, b: At| {
        let (p, q) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0) + 1, a.1.max(b.1) + 1));
        vec![s(p.0, p.1), s(q.0, p.1), s(q.0, q.1), s(p.0, q.1)]
    };
    let ring = |a: At, b: At, color: Color32| {
        painter.add(Shape::convex_polygon(
            quad(a, b),
            color.gamma_multiply(0.12),
            Stroke::new(1.5, color),
        ));
    };
    let ink = |t: Option<ThreadId>| {
        t.and_then(|t| st.doc.design().thread(t))
            .map_or(accent, |t| crate::canvas::color32(t.color))
    };
    // Cells in one mesh: a large shape has many of them.
    let cells = |all: &mut dyn Iterator<Item = At>, color: Color32| {
        let mut mesh = egui::Mesh::default();
        let color = color.gamma_multiply(0.6);
        for (x, y) in all {
            let q = quad((x, y), (x, y));
            if !q.iter().any(|p| map.rect.contains(*p)) {
                continue;
            }
            let k = mesh.vertices.len() as u32;
            q.into_iter().for_each(|p| mesh.colored_vertex(p, color));
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k, k + 2, k + 3);
        }
        painter.add(Shape::mesh(mesh));
    };
    let hover = (ui.input(|i| i.pointer.latest_pos()))
        .filter(|p| map.rect.contains(*p))
        .and_then(|p| grid.cell_at(map.to_design(p)))
        .map(|(c, r, _)| (c, r));
    if let Some((g, a, b)) = &c.block
        && st.tool == Tool::CrossBlock
        && g.same_grid(grid)
    {
        ring(*a, *b, accent);
    }
    let Some(at) = hover else { return };
    let shift = ui.input(|i| i.modifiers.shift);
    let place = |b: &Block, to: At| {
        for p in &b.parts {
            let color = crate::canvas::color32(p.thread.color);
            cells(&mut p.cells.iter().map(|c| (c.col + to.0, c.row + to.1)), color);
            for l in &p.lines {
                let q = l.map(|h| map.to_screen(grid.half_point([h[0] + 2 * to.0, h[1] + 2 * to.1])));
                painter.line_segment(q, Stroke::new(2.0, color));
            }
        }
        ring(to, (to.0 + b.cols - 1, to.1 + b.rows - 1), accent);
    };
    match (st.tool, c.from, &c.stamp) {
        (Tool::CrossBlock, None, Some(b)) => place(b, at),
        (Tool::CrossBlock, Some(from), _) if c.moves => {
            if let Some((g, a, b)) = &c.block {
                let to = (a.0.min(b.0) + at.0 - from.0, a.1.min(b.1) + at.1 - from.1);
                place(&st.doc.design().cross_block(g, *a, *b, false), to);
            }
        }
        (Tool::CrossBlock, Some(from), _) => ring(from, at, accent),
        (Tool::CrossText, ..) => cells(&mut text_at(c, at).into_iter(), ink(st.current_thread)),
        (Tool::CrossShape, from, _) => {
            let from = from.unwrap_or(at);
            cells(&mut shape_cells(c, from, at, shift).into_iter(), ink(st.current_thread));
            if from != at {
                let to = if shift { even(from, at, c.shape) } else { at };
                let size = format!("{} × {}", (to.0 - from.0).abs() + 1, (to.1 - from.1).abs() + 1);
                let pos = map.to_screen(grid.at(f64::from(at.0) + 1.0, f64::from(at.1) + 1.0));
                painter.text(
                    pos + egui::vec2(8.0, 4.0),
                    egui::Align2::LEFT_TOP,
                    size,
                    egui::FontId::proportional(13.0),
                    ui.visuals().strong_text_color(),
                );
            }
        }
        _ => ring(at, at, ink(st.current_thread)),
    }
}

/// The fields of the chart tools in the property bar.
pub fn bar(ui: &mut egui::Ui, st: &mut AppState) {
    match st.tool {
        Tool::CrossShape => {
            let c = &mut st.cross.chart;
            crate::kit::choice(
                ui,
                &mut c.shape,
                &[
                    (GridShape::Line, tr("Line"), ""),
                    (GridShape::Box, tr("Box"), tr("Shift: a square.")),
                    (GridShape::Circle, tr("Circle"), tr("Shift: a circle. Else an oval.")),
                ],
            );
            if c.shape != GridShape::Line {
                ui.checkbox(&mut c.filled, tr("Filled"));
            }
        }
        Tool::CrossFlood => {
            crate::kit::choice(
                ui,
                &mut st.cross.chart.around,
                &[
                    (
                        false,
                        tr("Fill"),
                        tr("Click a closed area to fill it, or an area of one color to give it the current color."),
                    ),
                    (
                        true,
                        tr("Outline"),
                        tr("Click a closed area, or an area of one color: backstitch lines go round it."),
                    ),
                ],
            );
        }
        Tool::CrossText => {
            let c = &mut st.cross.chart;
            ui.add(
                egui::TextEdit::singleline(&mut c.text)
                    .desired_width(140.0)
                    .char_limit(100)
                    .hint_text(tr("Text")),
            );
            ui.label(tr("Cells for each dot"));
            ui.add(
                crate::workspace::drag(&mut c.dot)
                    .range(1..=20)
                    .clamp_existing_to_range(false),
            )
            .on_hover_text(tr("1: capital letters are 7 cells high. 2: 14 cells, and so on."));
            let missing: String = emb_model::pixel_font::missing(&c.text).into_iter().collect();
            if !missing.is_empty() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    fill("The font does not have these letters: {}", &[&missing]),
                );
            }
        }
        Tool::CrossBlock => {
            let (on, stamp) = (st.has_cross_block(), st.cross.chart.stamp.is_some());
            let button = |ui: &mut egui::Ui, on: bool, icon: &str, name: &str| {
                let r = ui.add_enabled(on, egui::Button::new(icon));
                crate::a11y::named(r, name).on_hover_text(name).clicked()
            };
            use egui_phosphor::regular as ph;
            // In a turned design, the columns of the grid go across the screen.
            let u = st.doc.design().rotation_transform().apply_vector(st.cross_grid().u);
            let mut mirrors: [fn(&Block) -> Block; 2] = [Block::mirrored_across, Block::mirrored_down];
            if u.x.abs() < u.y.abs() {
                mirrors.reverse();
            }
            if button(ui, on, ph::COPY, tr("Copy: click where the copies go")) {
                st.copy_block();
            }
            if button(ui, on || stamp, ph::FLIP_HORIZONTAL, tr("Mirror left and right")) {
                st.turn_block(tr("Mirror cells"), mirrors[0]);
            }
            if button(ui, on || stamp, ph::FLIP_VERTICAL, tr("Mirror top and bottom")) {
                st.turn_block(tr("Mirror cells"), mirrors[1]);
            }
            if button(ui, on || stamp, ph::ARROW_CLOCKWISE, tr("Turn by 90°")) {
                st.turn_block(tr("Turn cells"), Block::turned);
            }
            if button(ui, on && !stamp, ph::TRASH, tr("Delete the cells in the box")) {
                st.delete_cross_block();
            }
        }
        _ => {}
    }
}

/// The colors of the grid with their locks.
pub fn lock_menu(ui: &mut egui::Ui, st: &mut AppState) {
    let grid = st.cross_grid();
    let colors = st.doc.design().cross_colors(&grid);
    if colors.is_empty() {
        return;
    }
    let locked = colors.iter().filter(|c| c.1).count();
    use egui_phosphor::regular as ph;
    let icon = if locked > 0 { ph::LOCK } else { ph::LOCK_OPEN };
    let menu = ui.menu_button(format!("{icon} {locked}/{}", colors.len()), |ui| {
        ui.weak(tr("A locked color keeps its cells."));
        for (t, on) in colors {
            let Some(thread) = st.doc.design().thread(t).cloned() else {
                continue;
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 2.0, crate::canvas::color32(thread.color));
                let mut lock = on;
                if ui.checkbox(&mut lock, &thread.name).changed() {
                    let label = if lock { tr("Lock Color") } else { tr("Unlock Color") };
                    st.doc.edit(label, |d| d.lock_cross_color(&grid, t, lock));
                }
            });
        }
    });
    crate::a11y::named(menu.response, tr("Lock colors")).on_hover_text(tr(
        "Lock colors of the grid: no tool changes the cells of a locked color.",
    ));
}

#[cfg(test)]
mod tests {
    use eframe::egui::PointerButton;
    use emb_geom::Point;
    use emb_model::{ObjectKind, Rgb};

    use super::*;
    use crate::test_util::Harness;

    /// A grid of 2 mm with its corner at (0, 0), and a red and a blue thread.
    fn start(tool: Tool) -> (Harness, CrossStitch, [ThreadId; 2]) {
        let mut h = Harness::empty();
        let t = h.st.doc.edit("t", |d| {
            d.hoop.center = Point::ZERO;
            [
                d.add_thread("Red", Rgb(200, 0, 0)),
                d.add_thread("Blue", Rgb(0, 0, 200)),
            ]
        });
        h.st.settings.defaults.cross_cell_mm = 2.0;
        h.st.current_thread = Some(t[0]);
        h.st.set_tool(tool);
        let g = h.st.cross_grid();
        (h, g, t)
    }

    fn drag(h: &mut Harness, g: &CrossStitch, a: At, b: At) {
        let at = |p: At| g.at(f64::from(p.0) + 0.5, f64::from(p.1) + 0.5);
        let map = h.map();
        let (a, b) = (map.to_screen(at(a)), map.to_screen(at(b)));
        h.drag(PointerButton::Primary, a, b, egui::Modifiers::NONE);
    }

    fn click(h: &mut Harness, g: &CrossStitch, p: At) {
        let pos = h.map().to_screen(g.at(f64::from(p.0) + 0.5, f64::from(p.1) + 0.5));
        h.click(PointerButton::Primary, pos);
    }

    /// The cells of each thread.
    fn cells(h: &Harness, t: ThreadId) -> Vec<At> {
        let of = |o: &emb_model::DesignObject| match &o.kind {
            ObjectKind::CrossStitch(x) if o.thread == t => x.cells.iter().map(|c| (c.col, c.row)).collect(),
            _ => Vec::new(),
        };
        h.st.doc.design().objects().iter().flat_map(|o| of(o)).collect()
    }

    #[test]
    fn a_ring_a_fill_and_its_outline() {
        let (mut h, g, [red, blue]) = start(Tool::CrossShape);
        h.st.cross.chart.shape = GridShape::Circle;
        let undo = h.st.doc.undo_len();
        drag(&mut h, &g, (-4, -4), (4, 4));
        assert_eq!(h.st.doc.undo_len(), undo + 1, "one undo step");
        assert_eq!(
            cells(&h, red).len(),
            cross_tools::ellipse((-4, -4), (4, 4), false).len()
        );
        // Fill it in blue.
        h.st.current_thread = Some(blue);
        h.st.set_tool(Tool::CrossFlood);
        click(&mut h, &g, (0, 0));
        let all = cross_tools::ellipse((-4, -4), (4, 4), true).len();
        assert_eq!(cells(&h, red).len() + cells(&h, blue).len(), all);
        // The outside is open.
        let undo = h.st.doc.undo_len();
        click(&mut h, &g, (-6, -6));
        assert_eq!(h.st.doc.undo_len(), undo);
        assert!(!h.st.message.is_empty());
        // Backstitch round the blue area.
        h.st.cross.chart.around = true;
        click(&mut h, &g, (0, 0));
        let lines: usize = (h.st.doc.design().objects().iter())
            .map(|o| match &o.kind {
                ObjectKind::CrossStitch(x) => x.lines.len(),
                _ => 0,
            })
            .sum();
        assert!(lines >= 4, "{lines}");
    }

    #[test]
    fn a_block_moves_copies_and_mirrors() {
        let (mut h, g, [red, _]) = start(Tool::CrossShape);
        drag(&mut h, &g, (0, 0), (3, 0));
        h.st.set_tool(Tool::CrossBlock);
        drag(&mut h, &g, (-1, -1), (4, 1));
        assert!(h.st.has_cross_block());
        drag(&mut h, &g, (1, 0), (1, 3));
        assert_eq!(cells(&h, red), [(0, 3), (1, 3), (2, 3), (3, 3)]);
        // Turned: the box is 3 cells wide now.
        let undo = h.st.doc.undo_len();
        h.st.cross.chart.block = Some((g.same_grid_empty(), (0, 3), (3, 3)));
        h.st.turn_block("t", Block::mirrored_across);
        assert_eq!(h.st.doc.undo_len(), undo, "the same cells: no undo step");
        h.st.cross.chart.block = Some((g.same_grid_empty(), (-1, 2), (4, 4)));
        h.st.turn_block("t", Block::turned);
        assert_eq!(cells(&h, red), [(0, 3), (0, 4), (0, 5), (0, 6)]);
        h.st.copy_block();
        click(&mut h, &g, (5, 2));
        click(&mut h, &g, (-7, 2));
        assert_eq!(cells(&h, red).len(), 12);
        // Esc: the copy goes, then the box, then the tool.
        for want in [Tool::CrossBlock, Tool::CrossBlock, Tool::Select] {
            h.st.draw_key(egui::Key::Escape);
            assert_eq!(h.st.tool, want);
        }
        assert!(!h.st.has_cross_block());
    }

    #[test]
    fn a_locked_color_stays_with_each_tool() {
        let (mut h, g, [red, blue]) = start(Tool::CrossShape);
        h.st.cross.chart.shape = GridShape::Box;
        h.st.cross.chart.filled = true;
        drag(&mut h, &g, (0, 0), (3, 3));
        h.st.doc.edit("t", |d| d.lock_cross_color(&g, red, true));
        // Its own color cannot draw.
        let undo = h.st.doc.undo_len();
        drag(&mut h, &g, (0, 0), (6, 3));
        assert_eq!(h.st.doc.undo_len(), undo);
        // Also with no color chosen: the first one is the locked one.
        for tool in [Tool::CrossShape, Tool::CrossStitch] {
            h.st.current_thread = None;
            h.st.set_tool(tool);
            drag(&mut h, &g, (5, 5), (6, 6));
        }
        assert_eq!(h.st.doc.undo_len(), undo);
        h.st.current_thread = Some(blue);
        for tool in [
            Tool::CrossShape,
            Tool::CrossFlood,
            Tool::CrossText,
            Tool::CrossStitch,
            Tool::CrossErase,
        ] {
            h.st.set_tool(tool);
            drag(&mut h, &g, (-1, 1), (2, 2));
            click(&mut h, &g, (1, 1));
        }
        h.st.set_tool(Tool::CrossBlock);
        drag(&mut h, &g, (0, 0), (3, 3));
        h.st.delete_cross_block();
        h.st.turn_block("t", Block::turned);
        assert_eq!(cells(&h, red).len(), 16);
        assert!(cells(&h, blue).iter().all(|c| !in_box(*c, (0, 0), (3, 3))));
    }

    /// Two grids at one place, of one cell size and of two: each tool changes
    /// only the grid of the selected object.
    #[test]
    fn each_tool_stays_on_its_grid() {
        for (cell, origin) in [
            (2.0, Point::new(0.7, 0.9)),
            (3.0, Point::ZERO),
            (2.0, Point::new(1.0, 0.0)),
        ] {
            let (mut h, g, [red, blue]) = start(Tool::CrossShape);
            let mut other = CrossStitch::new(origin, cell);
            other.set_all(
                &cross_tools::rect((-9, -9), (9, 9), true)
                    .iter()
                    .map(|c| (c.0, c.1, Part::Full))
                    .collect::<Vec<_>>(),
            );
            other.add_line([0, 0], [4, 0]);
            let mut mine = g.same_grid_empty();
            mine.set(0, 0, Part::Full);
            let [id, far] = h.st.doc.edit("t", |d| {
                [mine, other.clone()].map(|x| d.add_object(red, ObjectKind::CrossStitch(Box::new(x))))
            });
            let untouched = |h: &Harness, what: &str| {
                let o = h.st.doc.design().object(far).unwrap_or_else(|| panic!("{what}"));
                assert!(
                    o.kind == ObjectKind::CrossStitch(Box::new(other.clone())),
                    "{what}, {cell} mm"
                );
            };
            h.st.selection.set(id);
            h.st.cross.chart.shape = GridShape::Box;
            drag(&mut h, &g, (-3, -3), (3, 3));
            untouched(&h, "a box");
            h.st.current_thread = Some(blue);
            h.st.set_tool(Tool::CrossFlood);
            h.st.selection.set(id);
            click(&mut h, &g, (-2, 0));
            untouched(&h, "a fill");
            assert_eq!(
                cells(&h, blue).len(),
                24,
                "the far grid closes nothing and fills nothing"
            );
            h.st.cross.chart.around = true;
            click(&mut h, &g, (-2, 0));
            untouched(&h, "an outline");
            h.st.set_tool(Tool::CrossText);
            h.st.selection.set(id);
            click(&mut h, &g, (5, 5));
            untouched(&h, "a text");
            h.st.set_tool(Tool::CrossBlock);
            h.st.selection.set(id);
            drag(&mut h, &g, (-4, -4), (4, 4));
            drag(&mut h, &g, (0, 0), (2, 1));
            h.st.turn_block("t", Block::turned);
            h.st.turn_block("t", Block::mirrored_across);
            h.st.copy_block();
            click(&mut h, &g, (-9, 3));
            h.st.cross.chart.stamp = None;
            untouched(&h, "a box of cells");
            // The colors: a lock is for its grid.
            h.st.doc.edit("t", |d| d.lock_cross_color(&g, red, true));
            assert!(!h.st.doc.design().object(far).unwrap().locked);
            h.st.doc.edit("t", |d| d.lock_cross_color(&g, red, false));
            // The box of a grid does nothing when the other grid is chosen.
            assert!(h.st.has_cross_block());
            h.st.selection.set(far);
            assert!(!h.st.has_cross_block());
            let undo = h.st.doc.undo_len();
            h.key(egui::Key::Escape);
            h.st.set_tool(Tool::CrossBlock);
            assert!(!h.st.delete_cross_block());
            h.st.turn_block("t", Block::turned);
            h.st.copy_block();
            assert!(h.st.cross.chart.stamp.is_none());
            assert_eq!(h.st.doc.undo_len(), undo);
        }
    }

    /// An eraser that takes the last cell of its grid away does not go on in
    /// the grid below it.
    #[test]
    fn an_eraser_stays_on_its_grid() {
        let (mut h, g, [red, _]) = start(Tool::CrossErase);
        let mut other = CrossStitch::new(Point::new(0.7, 0.9), 2.0);
        other.set_all(
            &cross_tools::rect((-9, -9), (9, 9), true)
                .iter()
                .map(|c| (c.0, c.1, Part::Full))
                .collect::<Vec<_>>(),
        );
        let mut mine = g.same_grid_empty();
        mine.set(0, 0, Part::Full);
        let id = h.st.doc.edit("t", |d| {
            d.add_object(red, ObjectKind::CrossStitch(Box::new(other)));
            d.add_object(red, ObjectKind::CrossStitch(Box::new(mine)))
        });
        h.st.selection.set(id);
        drag(&mut h, &g, (-3, 0), (6, 0));
        assert!(h.st.doc.design().object(id).is_none());
        assert_eq!(cells(&h, red).len(), 19 * 19);
        // The next drag takes the grid that is there.
        drag(&mut h, &g, (-3, 0), (6, 0));
        assert!(cells(&h, red).len() < 19 * 19);
    }

    #[test]
    fn shift_makes_even_shapes() {
        assert_eq!(even((0, 0), (5, -3), GridShape::Box), (5, -5));
        assert_eq!(even((0, 0), (9, 2), GridShape::Line), (9, 0));
        assert_eq!(even((0, 0), (9, 7), GridShape::Line), (9, 9));
    }
}
