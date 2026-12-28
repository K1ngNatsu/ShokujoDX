//! Rhinestones in the app (P9 Milestone 3, ADR 0039): the stone tools,
//! the stones on the canvas, Object Properties and Convert to rhinestones.

use crate::workspace::Length;
use std::cell::RefCell;
use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, Stroke};
use emb_geom::Point;
use emb_model::bling::{BlingFill, BlingLayout, LaidStone, PlacedStone, STONE_COLORS, STONE_SIZES, Stone};
use emb_model::{Bling, ObjectId, ObjectKind, Rgb, StoneShape};

use crate::a11y::Named;
use crate::app::AppState;
use crate::canvas::color32;
use crate::draw::{Tool, thread_for_new};
use crate::i18n::tr;
use crate::manipulate::ViewMap;

/// The stones of the design, made again only when a rhinestone object
/// changes (a key of their ids and revisions).
#[derive(Default)]
pub struct StoneCache(RefCell<Option<(u64, Arc<Vec<PlacedStone>>)>>);

impl std::fmt::Debug for StoneCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoneCache")
    }
}

fn bling_of(kind: &ObjectKind) -> Option<&Bling> {
    match kind {
        ObjectKind::Bling(b) => Some(b),
        _ => None,
    }
}

impl AppState {
    /// All stones of the design (`Design::stones`), from the cache.
    pub fn placed_stones(&self) -> Arc<Vec<PlacedStone>> {
        use std::hash::{Hash, Hasher};
        let d = self.doc.design();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for o in d.objects().iter().filter(|o| matches!(o.kind, ObjectKind::Bling(_))) {
            (o.id, o.revision).hash(&mut h);
        }
        let key = h.finish();
        if let Some((k, s)) = self.stone_cache.0.borrow().as_ref()
            && *k == key
        {
            return s.clone();
        }
        let s = Arc::new(d.stones());
        *self.stone_cache.0.borrow_mut() = Some((key, s.clone()));
        s
    }

    /// Changes the selected objects into rhinestones (see [`ToStones`]).
    /// One undo step.
    pub fn convert_to_stones(&mut self, how: ToStones) {
        let d = self.doc.design();
        let defaults = self.settings.defaults.clone();
        let current = d.current.clone();
        let make = move |k: &ObjectKind| -> Option<ObjectKind> {
            let area = emb_model::shaping::takes_part(k) || matches!(k, ObjectKind::Lettering(_));
            if how != ToStones::Outline && !area {
                return None;
            }
            let Some(ObjectKind::Vector { path, .. }) = emb_model::vector::to_vector(k, Rgb(0, 0, 0)) else {
                return None;
            };
            let layout = match how {
                ToStones::Outline => BlingLayout::Run { path },
                ToStones::CenterLine => BlingLayout::Run {
                    path: center_lines(&path, &current)?,
                },
                ToStones::Fill => BlingLayout::Fill {
                    outer: path,
                    holes: Vec::new(),
                    fill: defaults.stone_fill,
                },
            };
            Some(ObjectKind::Bling(Box::new(Bling {
                gap_mm: defaults.stone_gap_mm,
                ..Bling::new(defaults.stone.clone(), layout)
            })))
        };
        let ids: Vec<ObjectId> = self
            .selection
            .in_sew_order(d)
            .into_iter()
            .filter(|id| d.object(*id).and_then(|o| make(&o.kind)).is_some())
            .collect();
        if ids.is_empty() {
            self.message = match how {
                ToStones::Outline => tr("Select objects with an outline or a line to change into a rhinestone run."),
                _ => tr("Select a fill, a satin, an appliqué, lettering or a closed vector."),
            }
            .into();
            return;
        }
        if self.refuse_linked(&ids) {
            return;
        }
        self.doc.edit(tr("Convert to rhinestones"), |d| {
            for id in ids.iter().copied() {
                if let Some(o) = d.object_mut(id)
                    && let Some(k) = make(&o.kind)
                {
                    o.kind = k;
                }
            }
        });
        let n = self.doc.blend_news().now(&ids).len();
        self.message = crate::i18n::fill(
            "{} objects are rhinestones now. Set the stone in Object Properties.",
            &[&n],
        );
    }
}

/// What Convert to rhinestones makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToStones {
    /// A run along the outlines (and along lines).
    Outline,
    /// A run along the center lines of the areas (narrow shapes and
    /// lettering: one line of stones in each stroke).
    CenterLine,
    /// A fill of the areas.
    Fill,
}

/// The center lines of the closed shapes of `path` (even-odd), as one
/// path; `None` if there are none.
pub fn center_lines(path: &emb_geom::Path, current: &emb_model::CurrentProperties) -> Option<emb_geom::Path> {
    let subs: Vec<emb_geom::Path> = path.subpaths().into_iter().map(emb_geom::Path::closed).collect();
    let lines: Vec<emb_geom::Path> = emb_geom::region::nest(&subs)
        .iter()
        .flat_map(|(o, hs)| emb_art::click::objects(o, hs, emb_art::click::ClickStitch::CenterLine, current))
        .filter_map(|k| match k {
            ObjectKind::Running { path, .. } => Some(path),
            _ => None,
        })
        .collect();
    (!lines.is_empty()).then(|| emb_geom::Path::joined(&lines))
}

/// The Stone tool: each click puts a stone. The stones go into the
/// selected object of single stones (with the same stone), else into a new
/// one.
pub fn tool_input(response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    if !response.clicked() {
        return;
    }
    let Some(pos) = response.interact_pointer_pos() else {
        return;
    };
    let p = st.snap(map, map.to_design(pos));
    add_stone(st, p);
}

/// Adds a single stone at `p` (see [`tool_input`]).
pub fn add_stone(st: &mut AppState, p: Point) {
    let stone = st.settings.defaults.stone.clone();
    let target = st.selection.single().filter(|id| {
        st.doc
            .design()
            .object(*id)
            .and_then(|o| bling_of(&o.kind))
            .is_some_and(|b| matches!(b.layout, BlingLayout::Stones { .. }) && b.stone == stone)
    });
    let current = st.current_thread;
    let id = st.doc.edit(tr("Add rhinestone"), |d| match target {
        Some(id) => {
            if let Some(ObjectKind::Bling(b)) = d.object_mut(id).map(|o| &mut o.kind)
                && let BlingLayout::Stones { points } = &mut b.layout
            {
                points.push(p);
            }
            id
        }
        None => {
            let t = thread_for_new(d, current);
            d.add_object(
                t,
                ObjectKind::Bling(Box::new(Bling::new(stone, BlingLayout::Stones { points: vec![p] }))),
            )
        }
    });
    st.selection.set(id);
    st.message = tr("Stone added. Click for the next one, or press Esc.").into();
}

/// The points of the outline of a stone with a radius of `r` points on the
/// screen. With 64 points, a frame with 20,000 small hearts took 0.1 s.
pub fn outline_points(r: f32) -> usize {
    match r {
        r if r < 4.0 => 12,
        r if r < 12.0 => 24,
        _ => 64,
    }
}

/// Draws the stones: a disk in the stone color with a light spot, and a
/// red ring where stones overlap.
pub fn draw(painter: &egui::Painter, rect: Rect, st: &AppState) {
    let stones = st.placed_stones();
    if stones.is_empty() {
        return;
    }
    let design = st.doc.design();
    let t = design.rotation_transform();
    let scale = st.view.scale() as f32;
    let shown = |id: ObjectId| design.object(id).is_some_and(|o| st.view_filter.shows(o));
    let accent = Color32::from_rgb(80, 160, 255);
    for s in stones.iter().filter(|s| shown(s.object)) {
        let c = st.view.to_screen(rect, t.apply(s.at));
        let r = s.radius as f32 * scale;
        if !rect.expand(r).contains(c) {
            continue;
        }
        let width = (r * 0.08).clamp(0.5, 1.5);
        let shaped = !s.stone.shape.is_round();
        // The outline on the screen, `more` points larger.
        let ring = |more: f32| -> Vec<egui::Pos2> {
            let k = 1.0 + more / r.max(0.1);
            (s.outline_of(outline_points(r)).into_iter())
                .map(|p| c + (st.view.to_screen(rect, t.apply(p)) - c) * k)
                .collect()
        };
        if shaped {
            paint_stone(painter, &ring(0.0), s.color, rect, width);
        } else {
            painter.circle(c, r, color32(s.color), Stroke::new(width, edge_of(s.color)));
        }
        if r > 3.0 && !shaped {
            painter.circle_filled(
                c + egui::vec2(-r * 0.3, -r * 0.3),
                r * 0.25,
                Color32::from_white_alpha(150),
            );
        }
        let mark = |more: f32, stroke: Stroke| {
            if shaped {
                painter.add(egui::Shape::closed_line(ring(more), stroke));
            } else {
                painter.circle_stroke(c, r + more, stroke);
            }
        };
        if s.overlaps {
            mark(1.5, Stroke::new(2.0, Color32::from_rgb(230, 40, 40)));
        }
        if st.selection.contains(s.object) {
            mark(1.0, Stroke::new(1.5, accent));
        }
    }
}

/// A choice of stone: size and color. Returns `true` if it changed.
/// The most stones in the user's palette.
pub const MAX_MY_STONES: usize = 24;

/// The stone picker: the size, the color, any color, and the user's own
/// stones (`mine`, P10 Milestone 6: keep the stone, pick one, remove one).
pub fn stone_ui(ui: &mut egui::Ui, salt: &str, stone: &mut Stone, mine: &mut Vec<Stone>) -> bool {
    let mut changed = false;
    if !stone.shape.is_round() {
        changed |= shape_size_ui(ui, stone);
    } else {
        egui::ComboBox::from_id_salt((salt, "size"))
            .selected_text(format!(
                "SS{} ({})",
                stone.ss,
                crate::workspace::units().fmt_dec(stone.diameter_mm(), 1)
            ))
            .show_ui(ui, |ui| {
                for (ss, mm) in STONE_SIZES {
                    changed |= ui
                        .selectable_value(
                            &mut stone.ss,
                            ss,
                            format!("SS{ss} ({})", crate::workspace::units().fmt_dec(mm, 1)),
                        )
                        .changed();
                }
            })
            .response
            .on_hover_text(tr("The stone size: SS (stone size) number and diameter"));
    }
    egui::ComboBox::from_id_salt((salt, "color"))
        .selected_text(stone.name.clone())
        .show_ui(ui, |ui| {
            for (name, rgb) in STONE_COLORS {
                let on = stone.name == name && stone.color == rgb;
                let resp = ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 6.0, color32(rgb));
                    ui.selectable_label(on, name)
                });
                if resp.inner.clicked() {
                    stone.name = name.into();
                    stone.color = rgb;
                    changed = true;
                }
            }
        });
    if crate::color_pick::button(ui, &mut stone.color)
        .on_hover_text(tr("Any stone color"))
        .changed()
    {
        if !STONE_COLORS.iter().any(|(_, rgb)| *rgb == stone.color) {
            stone.name = format!("Color {}", stone.color.to_hex());
        }
        changed = true;
    }
    egui::ComboBox::from_id_salt((salt, "shape"))
        .selected_text(stone.shape.name())
        .show_ui(ui, |ui| {
            for shape in StoneShape::ALL {
                let on = stone.shape == shape;
                let resp = ui.horizontal(|ui| {
                    stone_icon(ui, &stone.with_shape(shape), 14.0);
                    ui.selectable_label(on, shape.name())
                });
                if resp.inner.clicked() && !on {
                    *stone = stone.with_shape(shape);
                    changed = true;
                }
            }
        })
        .response
        .on_hover_text(tr("The shape of the stone, seen from above"));
    let mut remove = None;
    egui::ComboBox::from_id_salt((salt, "mine"))
        .selected_text(tr("My stones"))
        .show_ui(ui, |ui| {
            if mine.is_empty() {
                ui.weak(tr("No stones yet. Keep the stone that you use often."));
            }
            for (i, s) in mine.iter().enumerate() {
                ui.horizontal(|ui| {
                    stone_icon(ui, s, 12.0);
                    if ui.selectable_label(s == stone, s.label()).clicked() {
                        *stone = s.clone();
                        changed = true;
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text(tr("Remove from my stones"))
                        .named(tr("Remove from my stones"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            ui.separator();
            let kept = mine.contains(stone);
            if ui
                .add_enabled(
                    !kept && mine.len() < MAX_MY_STONES,
                    egui::Button::new(tr("Keep this stone")),
                )
                .on_hover_text(tr("Put the stone (size and color) in my stones, for all designs."))
                .clicked()
            {
                mine.push(stone.clone());
            }
        })
        .response
        .on_hover_text(tr("Your own stones: sizes and colors that you use often"));
    if let Some(i) = remove {
        mine.remove(i);
    }
    changed
}

/// The width and the length of a stone that is not round.
fn shape_size_ui(ui: &mut egui::Ui, stone: &mut Stone) -> bool {
    use emb_model::stone_shape::SHAPE_MM;
    let one = stone.shape.has_one_size();
    let mut changed = false;
    let mut field = |ui: &mut egui::Ui, v: &mut f64, help: &str| {
        let field = crate::workspace::drag(v)
            .range(SHAPE_MM.0..=SHAPE_MM.1)
            .speed(0.05)
            .max_decimals(2)
            .clamp_existing_to_range(false)
            .length();
        changed |= ui.add(field).on_hover_text(help).changed();
    };
    let help = if one {
        tr("The size of the stone, from side to side")
    } else {
        tr("The width of the stone")
    };
    field(ui, &mut stone.width_mm, help);
    if !one {
        ui.label("×");
        field(ui, &mut stone.length_mm, tr("The length of the stone, from its tip"));
    }
    changed
}

/// A small picture of a stone, `size` points high at most.
pub fn stone_icon(ui: &mut egui::Ui, stone: &Stone, size: f32) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let ring = stone.outline();
    let most = ring.iter().map(|p| p.x.abs().max(p.y.abs())).fold(1e-6, f64::max);
    let k = size / 2.0 / most as f32;
    let ring: Vec<egui::Pos2> = (ring.iter())
        .map(|p| r.center() + egui::vec2(p.x as f32, p.y as f32) * k)
        .collect();
    paint_stone(ui.painter(), &ring, stone.color, r, 0.8);
}

/// Paints a stone of a preview: `r` is its radius on the screen, and a mm has
/// `k` points there.
pub fn paint_small(painter: &egui::Painter, s: &LaidStone, c: egui::Pos2, r: f32, k: f64, clip: Rect) {
    if s.stone.shape.is_round() {
        painter.circle(c, r, color32(s.stone.color), Stroke::new(0.5, edge_of(s.stone.color)));
        return;
    }
    let (sin, cos) = emb_geom::math::sin_cos_deg(s.angle_deg);
    let ring: Vec<egui::Pos2> = (s.stone.outline().iter())
        .map(|p| {
            c + egui::vec2(
                ((p.x * cos - p.y * sin) * k) as f32,
                ((p.x * sin + p.y * cos) * k) as f32,
            )
        })
        .collect();
    paint_stone(painter, &ring, s.stone.color, clip, 0.5);
}

/// Paints the outline `ring` of a stone (points of the screen).
fn paint_stone(painter: &egui::Painter, ring: &[egui::Pos2], color: Rgb, clip: Rect, width: f32) {
    let mesh = crate::applique::scanline_mesh(&[ring.to_vec()], color32(color), clip);
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::closed_line(
        ring.to_vec(),
        Stroke::new(width, edge_of(color)),
    ));
}

/// The color of the edge of a stone: a dark stone gets a light edge, so it
/// shows on a dark fabric.
fn edge_of(c: Rgb) -> Color32 {
    let light = u32::from(c.0) + u32::from(c.1) + u32::from(c.2) > 240;
    if light {
        color32(c).gamma_multiply(0.55)
    } else {
        Color32::from_gray(150)
    }
}

/// The turn of the stones of an object, for a shape with a direction.
fn turn_ui(ui: &mut egui::Ui, b: &mut Bling) -> bool {
    let help = match b.layout {
        BlingLayout::Run { .. }
        | BlingLayout::Fill {
            fill: BlingFill::Rings, ..
        } => tr("The turn of the stones on their line. At 0° their tips point along the line."),
        _ => tr("The turn of the stones. At 0° their tips point up, across the rows."),
    };
    let mut deg = b.turn_deg;
    let field = crate::workspace::drag(&mut deg)
        .range(-180.0..=180.0)
        .clamp_existing_to_range(false)
        .max_decimals(1)
        .suffix("°");
    let changed = ui.add(field).on_hover_text(help).changed();
    if changed {
        b.turn_deg = deg;
    }
    changed
}

pub fn gap_ui(ui: &mut egui::Ui, gap: &mut f64) -> bool {
    ui.label(tr("Gap"));
    ui.add(
        crate::workspace::drag(gap)
            .range(0.0..=10.0)
            .speed(0.05)
            .max_decimals(2)
            .clamp_existing_to_range(false)
            .length(),
    )
    .on_hover_text(tr("The space between the edges of two stones next to each other"))
    .changed()
}

fn fill_ui(ui: &mut egui::Ui, fill: &mut BlingFill) -> bool {
    let mut changed = false;
    let rows = matches!(fill, BlingFill::Rows { .. });
    if ui.selectable_label(rows, tr("Rows")).clicked() && !rows {
        *fill = BlingFill::Rows { angle_deg: 0.0 };
        changed = true;
    }
    if ui.selectable_label(!rows, tr("Rings")).clicked() && rows {
        *fill = BlingFill::Rings;
        changed = true;
    }
    if let BlingFill::Rows { angle_deg } = fill {
        changed |= ui
            .add(
                crate::workspace::drag(angle_deg)
                    .range(0.0..=179.0)
                    .clamp_existing_to_range(false)
                    .suffix("°"),
            )
            .on_hover_text(tr(
                "The angle of the rows; each other row moves half a stone (a honeycomb)",
            ))
            .changed();
    }
    changed
}

/// The clearance of the template holes. Returns `true` if it changed.
pub fn clearance_ui(ui: &mut egui::Ui, mm: &mut f64) -> bool {
    ui.label(tr("Template holes +"));
    ui.add(
        crate::workspace::drag(mm)
            .range(0.0..=3.0)
            .speed(0.01)
            .max_decimals(2)
            .clamp_existing_to_range(false)
            .length(),
    )
    .on_hover_text(tr(
        "How much larger a hole of the template is than its stone. Thick or soft template \
         material needs more; 0.2 to 0.4 mm is usual.",
    ))
    .changed()
}

impl AppState {
    /// Adds the sewn template marks (or puts them back at the corners of
    /// the stones). One undo step.
    pub fn add_template_marks(&mut self) {
        let Ok(id) = self
            .doc
            .try_edit(tr("Template Marks"), |d| d.add_template_marks().ok_or(()))
        else {
            self.message = tr("The design has no rhinestones.").into();
            return;
        };
        self.selection.set(id);
        self.message = tr(
            "The last color sews four crosses: the marks to put the rhinestone template in place. \
                        Pull them out after the press.",
        )
        .into();
    }

    /// Writes the template `t` to `p` (SVG, DXF or PDF by the extension).
    pub fn write_stone_template(&self, t: &emb_model::bling::StoneTemplate, p: &std::path::Path) -> Result<(), String> {
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let name = self.doc.design().name.clone();
        let bytes = match ext.as_str() {
            "dxf" => emb_formats::stones::dxf(t).into_bytes(),
            "pdf" => {
                let spec = emb_render::stone_sheet::StoneSheetSpec {
                    name: name.clone(),
                    paper: self.settings.output.paper,
                    clearance_mm: self.settings.output.stone_clearance_mm,
                };
                let mut pages = emb_render::stone_sheet::pages(t, &spec);
                self.report().stamp(&mut pages);
                emb_render::pdf::write(&pages, &name)
            }
            _ => emb_formats::stones::svg(t).into_bytes(),
        };
        emb_geom::file::write(p, bytes).map_err(|e| format!("{}: {e}", p.display()))
    }
}

/// The property bar of the stone tools: the stone, the gap, and the fill.
pub fn bar(
    ui: &mut egui::Ui,
    stone: &mut Stone,
    mine: &mut Vec<Stone>,
    gap: &mut f64,
    fill: &mut BlingFill,
    tool: Tool,
) {
    stone_ui(ui, "bar_stone", stone, mine);
    if tool != Tool::Stone {
        gap_ui(ui, gap);
    }
    if tool == Tool::StoneFill {
        fill_ui(ui, fill);
    }
}

/// Object Properties of a rhinestone object.
pub fn properties(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, b: &Bling) {
    let all = b.laid().len();
    let placed = st.placed_stones();
    let here: Vec<&PlacedStone> = placed.iter().filter(|s| s.object == id).collect();
    let overlaps = here.iter().filter(|s| s.overlaps).count();
    ui.label(crate::i18n::fill(
        "{} stones{}{}",
        &[
            &(here.len()),
            &(if all > here.len() {
                crate::i18n::fill(
                    " ({} left out: they overlap stones before them)",
                    &[&(all - here.len())],
                )
            } else {
                String::new()
            }),
            &(if overlaps > 0 {
                crate::i18n::fill("; {} overlap other stones (red)", &[&overlaps])
            } else {
                String::new()
            }),
        ],
    ));
    let mut n = b.clone();
    let mut changed = false;
    let mut mine = st.settings.my_stones.clone();
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Stone"));
        changed |= stone_ui(ui, "props_stone", &mut n.stone, &mut mine);
    });
    if mine != st.settings.my_stones {
        let mut s = st.settings.clone();
        s.my_stones = mine;
        st.set_settings(s);
    }
    if matches!(n.layout, BlingLayout::Text(_)) {
        changed |= crate::stone_text::fields(ui, &mut n, false);
    }
    if !n.stone.shape.is_round() {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Turn"));
            changed |= turn_ui(ui, &mut n);
        });
    }
    if !matches!(n.layout, BlingLayout::Stones { .. }) {
        ui.horizontal(|ui| changed |= gap_ui(ui, &mut n.gap_mm));
    }
    if let BlingLayout::Fill { fill, .. } = &mut n.layout {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Fill"));
            changed |= fill_ui(ui, fill);
        });
    }
    changed |= ui
        .checkbox(&mut n.remove_overlaps, tr("Remove Overlaps"))
        .on_hover_text(tr(
            "Leave out the stones that overlap stones placed before them (earlier in the sew order).",
        ))
        .changed();
    if changed && n != *b {
        if b.changed_stones() > 0 && n.edits.is_empty() {
            st.message =
                tr("The letters have new stones: the changes of single stones went. Undo brings them back.").into();
        }
        st.doc.edit_merged(
            tr("Change rhinestones"),
            emb_model::MergeKey::new(format!("{}:bling", id.0)),
            |d| {
                if let Some(o) = d.object_mut(id) {
                    o.kind = ObjectKind::Bling(Box::new(n));
                }
            },
        );
        if !ui.input(|i| i.pointer.any_down()) {
            st.doc.end_merge();
        }
    }
    if b.changed_stones() > 0 {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::fill("{} stones changed by hand", &[&b.changed_stones()]));
            if ui
                .button(tr("Put All Back"))
                .on_hover_text(tr("All stones are again as the run or the fill puts them."))
                .clicked()
            {
                st.doc.edit(tr("Put stones back"), |d| {
                    if let Some(ObjectKind::Bling(b)) = d.object_mut(id).map(|o| &mut o.kind) {
                        b.put_all_back();
                    }
                });
            }
        });
    }
    if ui
        .button(tr("Edit Stones"))
        .on_hover_text(Tool::EditStones.tooltip())
        .clicked()
    {
        st.set_tool(Tool::EditStones);
    }
    ui.separator();
    ui.weak(if matches!(b.layout, BlingLayout::Stones { .. } | BlingLayout::Text(_)) {
        tr("Rhinestones sew nothing. Edit Stones moves, turns and removes single stones.")
    } else {
        tr("Rhinestones sew nothing. Reshape changes the line or the shape; the stones follow. Edit Stones changes single stones.")
    });
}

/// A short description for the Sequence panel.
pub fn detail(b: &Bling) -> String {
    let kind = match &b.layout {
        BlingLayout::Stones { .. } => tr("single stones"),
        BlingLayout::Run { .. } => tr("run"),
        BlingLayout::Fill { .. } => tr("fill"),
        BlingLayout::Text(t) => {
            let text = t.text.split_whitespace().collect::<Vec<_>>().join(" ");
            let what = crate::i18n::fill("letters \"{}\"", &[&text]);
            return crate::i18n::fill("Rhinestones · {} · {} · no stitches", &[&b.stone.label(), &what]);
        }
    };
    crate::i18n::fill("Rhinestones · {} · {} · no stitches", &[&b.stone.label(), &kind])
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, PointerButton};
    use emb_geom::{BBox, Path};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn the_run_tool_and_the_stone_tool() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::StoneRun);
        let map = h.map();
        for x in [0.0, 30.0] {
            h.click(PointerButton::Primary, map.to_screen(Point::new(x, 0.0)));
        }
        h.key(Key::Enter);
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 1);
        let b = bling_of(&d.objects()[0].kind).expect("a rhinestone run");
        assert!(matches!(b.layout, BlingLayout::Run { .. }));
        assert_eq!(h.st.placed_stones().len(), 10);
        // Single stones: two clicks, one object.
        h.st.set_tool(Tool::Stone);
        h.st.selection.clear();
        for x in [0.0, 10.0] {
            h.click(PointerButton::Primary, map.to_screen(Point::new(x, 20.0)));
        }
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 2);
        let b = bling_of(&d.objects()[1].kind).unwrap();
        assert!(matches!(&b.layout, BlingLayout::Stones { points } if points.len() == 2));
        // The rhinestones sew nothing.
        let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        assert_eq!(plan.stitches.stitch_count(), 0);
    }

    #[test]
    fn convert_makes_runs_and_fills() {
        let mut h = Harness::empty();
        let id = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(30.0, 20.0))),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            )
        });
        h.st.selection.set(id);
        h.st.convert_to_stones(ToStones::Fill);
        let d = h.st.doc.design();
        let b = bling_of(&d.objects()[0].kind).expect("rhinestones");
        assert!(matches!(b.layout, BlingLayout::Fill { .. }));
        let n = h.st.placed_stones().len();
        assert!(n > 30, "{n}");
        h.st.doc.undo();
        h.st.selection.set(id);
        h.st.convert_to_stones(ToStones::Outline);
        let d = h.st.doc.design();
        assert!(matches!(
            bling_of(&d.objects()[0].kind).unwrap().layout,
            BlingLayout::Run { .. }
        ));
        // About 100 mm round the box: 30 stones of 3.3 mm.
        let n = h.st.placed_stones().len();
        assert!((28..=31).contains(&n), "{n}");
        // A bar 3 mm wide: one line of stones along its middle.
        let bar = h.st.doc.edit("t", |d| {
            let t = d.threads[0].id;
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(0.0, 40.0), Point::new(40.0, 43.0))),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            )
        });
        h.st.selection.set(bar);
        h.st.convert_to_stones(ToStones::CenterLine);
        let s: Vec<PlacedStone> =
            h.st.placed_stones()
                .iter()
                .filter(|s| s.object == bar)
                .cloned()
                .collect();
        assert!(s.len() >= 10, "{}", s.len());
        assert!(s.iter().all(|s| (s.at.y - 41.5).abs() < 0.3), "{s:?}");
    }

    #[test]
    fn the_template_files_have_a_hole_for_each_stone() {
        let mut h = Harness::empty();
        add_stone(&mut h.st, Point::ZERO);
        add_stone(&mut h.st, Point::new(10.0, 0.0));
        let t = h.st.doc.design().stone_template(0.3).unwrap();
        let dir = std::env::temp_dir().join(format!("emb-stones-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["svg", "dxf", "pdf"] {
            let p = dir.join(format!("t.{ext}"));
            h.st.write_stone_template(&t, &p).unwrap();
            let text = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).to_string();
            match ext {
                "svg" => assert_eq!(text.matches("<circle").count(), 2),
                "dxf" => assert_eq!(text.matches("CIRCLE\r\n").count(), 2),
                _ => assert!(text.starts_with("%PDF")),
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn template_marks_sew_and_go_in_the_output() {
        let mut h = Harness::empty();
        add_stone(&mut h.st, Point::ZERO);
        add_stone(&mut h.st, Point::new(20.0, 0.0));
        h.st.add_template_marks();
        let d = h.st.doc.design();
        assert!(d.sewn_mark_centers().is_some());
        let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        assert!(plan.stitches.stitch_count() > 10, "the marks sew");
        let dir = std::env::temp_dir().join(format!("emb-mixed-{}", std::process::id()));
        let files = crate::output::write_files(
            d,
            &plan,
            h.st.catalogs(),
            &crate::output::OutputProfile::default(),
            &dir,
            "mixed",
            crate::output::Project::Write,
        )
        .unwrap();
        let names: Vec<String> = files
            .iter()
            .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert!(names.contains(&"mixed template.svg".to_string()), "{names:?}");
        assert!(names.contains(&"mixed template.pdf".to_string()));
        assert!(names.contains(&"mixed worksheet.pdf".to_string()));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A frame of a panel of its own, and its widgets for a screen reader.
    fn panel(
        h: &mut Harness,
        events: Vec<egui::Event>,
        mut show: impl FnMut(&mut egui::Ui, &mut AppState),
    ) -> Vec<(String, Rect)> {
        h.ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 900.0))),
            events,
            ..Default::default()
        };
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, st));
        });
        out.textures_delta.clear();
        crate::test_util::reader_nodes(&out)
    }

    /// Another font makes new stones: the changes of single stones go, and a
    /// message says it.
    #[test]
    fn new_stone_letters_say_that_the_changes_went() {
        for changed in [true, false] {
            let mut h = Harness::empty();
            let id = h.st.doc.edit("t", |d| {
                let t = d.add_thread("Stones", Rgb(0, 0, 0));
                let text = emb_model::stone_font::StoneText::new("Rose", Point::ZERO);
                let mut b = Bling::new(Stone::default(), BlingLayout::Text(text));
                if changed {
                    let at: Vec<Point> = b.laid().iter().take(2).map(|s| s.laid).collect();
                    b.edit_stones(&at, &emb_model::bling::StoneChange::Remove);
                }
                d.add_object(t, ObjectKind::Bling(Box::new(b)))
            });
            let now = |h: &Harness| {
                let o = h.st.doc.design().object(id).unwrap();
                bling_of(&o.kind).unwrap().clone()
            };
            let before = now(&h);
            let show = |ui: &mut egui::Ui, st: &mut AppState| {
                let b = bling_of(&st.doc.design().object(id).unwrap().kind).unwrap().clone();
                properties(ui, st, id, &b);
            };
            panel(&mut h, vec![], show);
            let nodes = panel(&mut h, vec![], show);
            let at = (nodes.iter().find(|(n, _)| n == tr("Grid letters")))
                .unwrap_or_else(|| panic!("{nodes:?}"))
                .1
                .center();
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                panel(&mut h, vec![egui::Event::PointerMoved(at), click], show);
            }
            assert_ne!(now(&h), before, "the click changed the font");
            assert_eq!(now(&h).changed_stones(), 0);
            let text = tr("The letters have new stones: the changes of single stones went. Undo brings them back.");
            assert_eq!(h.st.message == text, changed, "{}", h.st.message);
            h.st.undo();
            assert_eq!(now(&h), before);
        }
    }

    /// Copy and paste between two designs, with the clipboard of the program
    /// and with that of the system, a group, and Edit Stones in the copy.
    #[test]
    fn changed_stones_go_to_another_design_and_stay_in_a_group() {
        let mut h = Harness::empty();
        let area = Path::rect(BBox::from_center_size(Point::new(7.0, 3.0), 40.0, 25.0));
        let ids = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Stones", Rgb(9, 9, 9));
            let line = Path::new()
                .move_to(Point::new(-30.0, 30.0))
                .line_to(Point::new(30.0, 30.0));
            let fill = BlingLayout::Fill {
                outer: area,
                holes: vec![],
                fill: BlingFill::Rows { angle_deg: 0.0 },
            };
            [fill, BlingLayout::Run { path: line }].map(|layout| {
                let mut b = Bling::new(Stone::default(), layout);
                let at: Vec<Point> = b.laid().iter().map(|s| s.laid).collect();
                b.edit_stones(&at[2..5], &emb_model::bling::StoneChange::Remove);
                b.edit_stones(&at[6..7], &emb_model::bling::StoneChange::Move(Point::new(0.0, 0.4)));
                let id = d.add_object(t, ObjectKind::Bling(Box::new(b)));
                d.object_mut(id).unwrap().group = Some(1);
                id
            })
        });
        let n = h.st.placed_stones().len();
        let shape = |h: &Harness| {
            let s = h.st.placed_stones();
            let c = BBox::from_points(s.iter().map(|s| s.at)).unwrap().center();
            let mut v: Vec<(i64, i64)> = (s.iter())
                .map(|s| {
                    (
                        ((s.at.x - c.x) * 100.0).round() as i64,
                        ((s.at.y - c.y) * 100.0).round() as i64,
                    )
                })
                .collect();
            v.sort_unstable();
            v
        };
        let first = shape(&h);
        h.st.selection.set_all(ids);
        let ctx = h.ctx.clone();
        h.st.copy_selection(&ctx);
        let json = serde_json::to_string(h.st.clipboard.as_ref().unwrap()).unwrap();
        for system in [false, true] {
            h.st.open_tab();
            h.st.new_design();
            assert!(h.st.placed_stones().is_empty());
            let clip = system.then(|| crate::commands::Clipboard::from_json(&json).unwrap());
            h.st.paste(clip);
            assert_eq!(h.st.placed_stones().len(), n);
            assert_eq!(shape(&h), first);
            // The two are a group: they move together, with their changes.
            let d = h.st.doc.design();
            let groups: Vec<_> = d.objects().iter().map(|o| o.group).collect();
            assert!(groups.len() == 2 && groups[0].is_some() && groups[0] == groups[1]);
            let all: Vec<_> = d.objects().iter().map(|o| o.id).collect();
            h.st.selection.set_all(all);
            h.st.transform_selection("Move", |_| emb_geom::Transform::translate(1.3, 0.9));
            assert_eq!(shape(&h), first);
            h.st.rotate_selection(180.0);
            assert_eq!(h.st.placed_stones().len(), n);
            // One stone of the group in Edit Stones.
            h.st.set_tool(Tool::EditStones);
            let s = h.st.placed_stones()[0].clone();
            h.st.select_stone(&s, false);
            assert!(h.st.change_stones(emb_model::bling::StoneChange::Remove, None));
            assert_eq!(h.st.placed_stones().len(), n - 1);
            h.st.undo();
            assert_eq!(h.st.placed_stones().len(), n);
        }
    }

    /// An object that is linked to a sketch, a trace or other shapes does not
    /// become stones: the next change of the sketch would take them away.
    #[test]
    fn linked_objects_do_not_become_stones() {
        let mut h = Harness::empty();
        let rect = |x: f64| ObjectKind::Fill {
            outer: Path::rect(BBox::from_center_size(Point::new(x, 0.0), 30.0, 30.0)),
            holes: vec![],
            params: Default::default(),
        };
        let ids = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            [rect(0.0), rect(20.0)].map(|k| d.add_object(t, k))
        });
        let opts = emb_model::ShapeOptions {
            linked: true,
            ..Default::default()
        };
        h.st.doc
            .edit("t", |d| d.shape(&ids, emb_model::ShapeOp::Flatten, opts))
            .unwrap();
        let d = h.st.doc.design();
        let linked: Vec<_> = (d.objects().iter().map(|o| o.id))
            .filter(|id| d.is_linked(*id))
            .collect();
        assert!(!linked.is_empty());
        let before = d.clone();
        for id in linked {
            h.st.selection.set(id);
            for how in [ToStones::Outline, ToStones::CenterLine, ToStones::Fill] {
                h.st.convert_to_stones(how);
                assert!(h.st.doc.design().same_content(&before));
                assert_eq!(h.st.message, emb_model::ShapeError::AlreadyLinked.to_string());
            }
        }
    }

    /// The Sequence panel counts no color change for stones.
    #[test]
    fn the_sequence_panel_counts_no_color_for_stones() {
        let mut h = Harness::empty();
        h.st.doc.edit("t", |d| {
            let red = d.add_thread("Red", Rgb(200, 0, 0));
            let gold = d.add_thread("Gold", Rgb(200, 180, 0));
            let line = |y: f64| ObjectKind::Running {
                path: Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(20.0, y)),
                params: Default::default(),
            };
            d.add_object(red, line(0.0));
            let points = vec![Point::new(0.0, 9.0)];
            let b = Bling::new(Stone::default(), BlingLayout::Stones { points });
            d.add_object(gold, ObjectKind::Bling(Box::new(b)));
            d.add_object(red, line(20.0));
        });
        assert_eq!(h.st.doc.design().mergeable_color_changes(), 0);
        let nodes = panel(&mut h, vec![], crate::sequence_panel::show);
        let text = nodes
            .iter()
            .find(|(n, _)| n.contains("color change"))
            .map(|n| n.0.as_str());
        assert_eq!(text, Some("3 objects · 0 color changes"));
    }

    #[test]
    fn the_cache_follows_changes() {
        let mut h = Harness::empty();
        h.st.settings.defaults.stone.ss = 20;
        add_stone(&mut h.st, Point::ZERO);
        assert_eq!(h.st.placed_stones().len(), 1);
        add_stone(&mut h.st, Point::new(2.0, 0.0));
        let s = h.st.placed_stones();
        // The second stone overlaps the first one and is left out.
        assert_eq!(s.len(), 1);
        h.st.doc.undo();
        add_stone(&mut h.st, Point::new(10.0, 0.0));
        assert_eq!(h.st.placed_stones().len(), 2);
    }
}
