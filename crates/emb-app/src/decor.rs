//! Decoration windows (P5 Milestone 7): Blends (two-color blend and multi
//! blend layers) and Borders (decorative frames round the selection or the
//! design). The Buttonholes window is in `buttonholes`.

use crate::workspace::Length;
use eframe::egui;
use emb_geom::BBox;
use emb_model::decor::{blend_densities, blend_profile, frame_objects, frames};
use emb_model::{BlendRecord, ObjectId, ObjectKind, ThreadId};

use crate::app::AppState;
use crate::i18n::tr;
use crate::stitch_types::column_params;

/// The kinds of border in the Border window (ADR 0253; before, each had a
/// command and a window of its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderKind {
    /// A satin border round the outline of the objects.
    Plain,
    /// A border of the list, round the box of the objects.
    Decorative,
    /// A border that follows its objects (a border trace, ADR 0025).
    Linked,
}

/// The window states.
#[derive(Debug, Clone)]
pub struct DecorWindows {
    pub blends: bool,
    pub buttonholes: bool,
    /// The Border window, and the kind of border that it shows.
    pub borders: bool,
    pub border_kind: BorderKind,
    /// The thread of the second color of a new blend.
    pub blend_thread: Option<ThreadId>,
    pub buttonhole: crate::buttonholes::ButtonholeWindow,
    /// The index of the frame in the list.
    pub frame: usize,
    pub frame_margin_mm: f64,
    /// Another shape for the border (`None`: its own; P17 Milestone 8).
    pub frame_shape: Option<emb_model::FrameShape>,
    /// The size of the stitch of the border, as a factor.
    pub frame_scale: f64,
    /// The text of the search of the Borders window.
    pub frame_search: String,
    /// The stitches of the borders, for their pictures.
    pub frame_pictures: crate::item_pictures::FramePictures,
}

impl Default for DecorWindows {
    fn default() -> Self {
        DecorWindows {
            blends: false,
            buttonholes: false,
            borders: false,
            border_kind: BorderKind::Plain,
            blend_thread: None,
            buttonhole: Default::default(),
            frame: 0,
            frame_margin_mm: 4.0,
            frame_shape: None,
            frame_scale: 1.0,
            frame_search: String::new(),
            frame_pictures: Default::default(),
        }
    }
}

/// The accordion profile slot of a fill or a satin column.
fn profile_of(k: &mut ObjectKind) -> Option<&mut Option<emb_model::Accordion>> {
    if let ObjectKind::Fill { params, .. } = k {
        return Some(&mut params.accordion);
    }
    match k {
        ObjectKind::Satin { .. } => column_params(k).map(|c| &mut c.accordion),
        _ => None,
    }
}

fn blendable(k: &ObjectKind) -> bool {
    matches!(k, ObjectKind::Fill { .. } | ObjectKind::Satin { .. })
}

impl AppState {
    /// Opens the Border window. For objects with a linked border, it shows
    /// that border.
    pub fn open_borders(&mut self) {
        self.decor.borders = true;
        if self.selected_trace().is_some() {
            self.decor.border_kind = BorderKind::Linked;
        }
    }

    /// The multi blend that the selection is in: its group and its layers
    /// in sew order.
    pub fn selected_blend(&self) -> Option<(u32, Vec<ObjectId>)> {
        let d = self.doc.design();
        let g = self
            .selection
            .ids()
            .iter()
            .filter_map(|id| d.object(*id)?.group)
            .find(|g| d.blends.iter().any(|b| b.group == *g))?;
        let layers = d
            .objects()
            .iter()
            .filter(|o| o.group == Some(g))
            .map(|o| o.id)
            .collect();
        Some((g, layers))
    }

    /// Makes a two-color blend of the selected fill or satin column: the
    /// object goes from dense to open, and a copy in `second` above it from
    /// open to dense. The two are one group (a multi blend). One undo step.
    pub fn make_blend(&mut self, second: ThreadId) -> bool {
        let d = self.doc.design();
        let Some(o) = self
            .selection
            .single()
            .and_then(|id| d.object(id))
            .filter(|o| blendable(&o.kind))
            .cloned()
        else {
            self.message = tr("Select one fill or satin column to blend.").into();
            return false;
        };
        if d.thread(second).is_none() {
            self.message = tr("Choose the second color.").into();
            return false;
        }
        let ids = self.doc.edit(tr("Color blend"), |d| {
            let g = d.new_group_id();
            let i = d.index_of(o.id).unwrap_or(d.objects().len());
            let mut top = o.kind.clone();
            if let Some(slot) = profile_of(&mut top) {
                *slot = Some(blend_profile(10.0, 100.0));
            }
            // The top layer has no underlay: the bottom layer has it.
            match &mut top {
                ObjectKind::Fill { params, .. } => params.underlay = emb_model::Underlay::None,
                ObjectKind::Satin { params, .. } => params.underlay = emb_model::Underlay::None,
                _ => {}
            }
            let new = d.insert_object(i + 1, second, top);
            if let Some(obj) = d.object_mut(o.id) {
                obj.group = Some(g);
                if let Some(slot) = profile_of(&mut obj.kind) {
                    *slot = Some(blend_profile(100.0, 10.0));
                }
            }
            if let Some(obj) = d.object_mut(new) {
                obj.group = Some(g);
            }
            d.replace_inserted(&[o.id], &[o.id, new]);
            d.blends.push(BlendRecord { group: g });
            vec![o.id, new]
        });
        self.selection.set_all(ids);
        true
    }

    /// Adds a layer on top of the selected blend: a copy of its top layer,
    /// from open to dense. One undo step.
    pub fn add_blend_layer(&mut self) {
        let Some((g, layers)) = self.selected_blend() else {
            return;
        };
        let Some(&top) = layers.last() else { return };
        let Some(o) = self.doc.design().object(top).cloned() else {
            return;
        };
        let new = self.doc.edit(tr("Add blend layer"), |d| {
            let i = d.index_of(top).map_or(d.objects().len(), |i| i + 1);
            let mut kind = o.kind.clone();
            if let Some(slot) = profile_of(&mut kind) {
                *slot = Some(blend_profile(10.0, 60.0));
            }
            let id = d.insert_object(i, o.thread, kind);
            if let Some(obj) = d.object_mut(id) {
                obj.group = Some(g);
            }
            d.replace_inserted(&[top], &[top, id]);
            id
        });
        self.selection.set(new);
    }
}

/// The Blends window: make a two-color blend, or edit the layers of the
/// selected blend (color, density at the start and the end, order).
fn blends_window(ctx: &egui::Context, st: &mut AppState) {
    let mut open = st.decor.blends;
    let blend = st.selected_blend();
    let threads = st.doc.design().threads.clone();
    crate::dock::docked(
        crate::kit::Window::new(tr("Blends")).id(egui::Id::new("Blends")),
        ctx,
        egui::Id::new("Blends"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(360.0)
    .show(ctx, |ui| {
        let Some((g, layers)) = blend else {
            ui.label(tr("Select one fill or satin column to blend two colors."))
                .on_hover_text(tr(crate::words::BLEND_HELP));
            // A thread of another design, or one that went, is no choice.
            let mut second = st
                .decor
                .blend_thread
                .filter(|id| threads.iter().any(|t| t.id == *id))
                .or_else(|| threads.get(1).map(|t| t.id));
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Second color"));
                egui::ComboBox::from_id_salt("blend_second")
                    .selected_text(
                        second
                            .and_then(|id| threads.iter().find(|t| t.id == id))
                            .map_or(tr("(choose)").to_string(), |t| t.name.clone()),
                    )
                    .show_ui(ui, |ui| {
                        for t in &threads {
                            ui.selectable_value(&mut second, Some(t.id), &t.name);
                        }
                    });
            });
            st.decor.blend_thread = second;
            let can = second.is_some()
                && st
                    .selection
                    .single()
                    .and_then(|id| st.doc.design().object(id))
                    .is_some_and(|o| blendable(&o.kind));
            if crate::kit::main_button(ui, can, tr("Make Color Blend")).clicked()
                && let Some(t) = second
            {
                st.make_blend(t);
            }
            return;
        };
        ui.label(crate::i18n::fill(
            "Blend with {} layers (first sews first).",
            &[&(layers.len())],
        ));
        let mut action: Option<(usize, &str)> = None;
        for (i, id) in layers.iter().enumerate() {
            let Some(o) = st.doc.design().object(*id).cloned() else {
                continue;
            };
            let mut kind = o.kind.clone();
            let (a0, b0) = blend_densities(profile_of(&mut kind).and_then(|s| s.as_ref()));
            let (mut a, mut b) = (a0, b0);
            let mut thread = o.thread;
            ui.separator();
            ui.horizontal(|ui| {
                ui.strong(crate::i18n::fill("Layer {}", &[&(i + 1)]));
                egui::ComboBox::from_id_salt(("blend_thread", i))
                    .selected_text(threads.iter().find(|t| t.id == thread).map_or("", |t| t.name.as_str()))
                    .show_ui(ui, |ui| {
                        for t in &threads {
                            ui.selectable_value(&mut thread, t.id, &t.name);
                        }
                    });
                if i > 0 && ui.small_button(tr("Up")).clicked() {
                    action = Some((i, "up"));
                }
                if i + 1 < layers.len() && ui.small_button(tr("Down")).clicked() {
                    action = Some((i, "down"));
                }
                if layers.len() > 2 && ui.small_button(tr("Remove")).clicked() {
                    action = Some((i, "remove"));
                }
            });
            let (ra, rb) = ui
                .horizontal(|ui| {
                    ui.label(tr("Density from"));
                    let ra = ui.add(
                        crate::workspace::slider(&mut a, 5.0..=100.0)
                            .clamping(egui::SliderClamping::Edits)
                            .suffix(" %")
                            .fixed_decimals(0),
                    );
                    ui.label(tr("to"));
                    let rb = ui.add(
                        crate::workspace::slider(&mut b, 5.0..=100.0)
                            .clamping(egui::SliderClamping::Edits)
                            .suffix(" %")
                            .fixed_decimals(0),
                    );
                    (ra, rb)
                })
                .inner;
            if thread != o.thread {
                st.doc.edit(tr("Change blend color"), |d| {
                    if let Some(obj) = d.object_mut(*id) {
                        obj.thread = thread;
                    }
                });
            }
            // Only a real change is an edit (a slider can report a change
            // when it first shows a value).
            if (ra.changed() || rb.changed()) && ((a - a0).abs() > 1e-6 || (b - b0).abs() > 1e-6) {
                st.doc.edit_merged(
                    tr("Change blend density"),
                    emb_model::MergeKey::new(format!("{}:blend", id.0)),
                    |d| {
                        if let Some(slot) = d.object_mut(*id).and_then(|o| profile_of(&mut o.kind)) {
                            *slot = Some(blend_profile(a, b));
                        }
                    },
                );
            }
            if ra.drag_stopped() || rb.drag_stopped() || ra.lost_focus() || rb.lost_focus() {
                st.doc.end_merge();
            }
        }
        ui.separator();
        if ui.button(tr("Add layer")).clicked() {
            action = Some((0, "add"));
        }
        if let Some((i, what)) = action {
            match what {
                "add" => st.add_blend_layer(),
                "remove" => {
                    let id = layers[i];
                    st.doc.edit(tr("Remove blend layer"), |d| {
                        d.remove_object(id);
                    });
                }
                _ => {
                    let j = if what == "up" { i - 1 } else { i + 1 };
                    let (a, b) = (layers[i], layers[j]);
                    st.doc.edit(tr("Move blend layer"), |d| {
                        // Next to each other: moving one to the other's place swaps them.
                        if let Some(ib) = d.index_of(b) {
                            d.move_object(a, ib);
                        }
                    });
                }
            }
            let _ = g;
        }
    });
    st.decor.blends = open;
}

impl AppState {
    /// Adds the frame of the Borders window round the selection (or the
    /// whole design). It sews last. One undo step; the frame is one group.
    pub fn add_frame(&mut self) -> bool {
        let w = self.decor.clone();
        let all = frames();
        let Some(frame) = all.get(w.frame).map(|f| f.with(w.frame_shape, w.frame_scale)) else {
            return false;
        };
        let d = self.doc.design();
        let ids = self.sel();
        let boxed: Vec<BBox> = if ids.is_empty() {
            d.objects().iter().filter_map(|o| o.control_bbox()).collect()
        } else {
            ids.iter().filter_map(|id| d.object(*id)?.control_bbox()).collect()
        };
        let b = boxed
            .into_iter()
            .reduce(BBox::union)
            .unwrap_or_else(|| BBox::from_center_size(d.hoop.center, 60.0, 40.0));
        let thread = ids
            .first()
            .and_then(|id| d.object(*id))
            .map(|o| o.thread)
            .or_else(|| d.threads.first().map(|t| t.id));
        let kinds = frame_objects(&frame, &b, w.frame_margin_mm);
        let new = self
            .doc
            .edit(crate::i18n::fill("Border {}", &[&crate::i18n::tr(&frame.name)]), |d| {
                let t = thread.unwrap_or_else(|| d.add_thread("Thread", emb_model::Rgb(30, 30, 30)));
                let g = d.new_group_id();
                kinds
                    .into_iter()
                    .map(|k| {
                        let id = d.add_object(t, k);
                        if let Some(o) = d.object_mut(id) {
                            o.group = Some(g);
                            o.name = Some(frame.name.clone());
                        }
                        id
                    })
                    .collect::<Vec<_>>()
            });
        self.selection.set_all(new);
        true
    }
}

fn borders_window(ctx: &egui::Context, st: &mut AppState) {
    let mut open = st.decor.borders;
    let mut add = false;
    crate::dock::docked(
        crate::kit::Window::new(tr("Border")).id(egui::Id::new("Borders")),
        ctx,
        egui::Id::new("Borders"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(300.0)
    .show(ctx, |ui| {
        crate::kit::choice(
            ui,
            &mut st.decor.border_kind,
            &[
                (
                    BorderKind::Plain,
                    tr("Plain"),
                    tr("A satin border that follows the outline of the objects."),
                ),
                (
                    BorderKind::Decorative,
                    tr("Decorative"),
                    tr("Decorative borders (satin, runs, blanket, rope, motifs) round the selection or the whole design."),
                ),
                (
                    BorderKind::Linked,
                    tr("Linked"),
                    tr("A border that stays linked: it changes when its objects move or change shape. It can cut a gap out of the objects under it."),
                ),
            ],
        );
        ui.add_space(4.0);
        match st.decor.border_kind {
            BorderKind::Plain => crate::artwork::plain_border_ui(ui, st),
            BorderKind::Decorative => add = decorative_ui(ui, st),
            BorderKind::Linked => crate::artwork::linked_border_ui(ui, st),
        }
    });
    st.decor.borders = open;
    if add {
        st.add_frame();
    }
}

/// The decorative borders of the Border window: the list with pictures,
/// the shape, the size and the space. `true`: add the border.
fn decorative_ui(ui: &mut egui::Ui, st: &mut AppState) -> bool {
    let all = frames();
    {
        let w = &mut st.decor;
        ui.add(
            egui::TextEdit::singleline(&mut w.frame_search)
                .hint_text(tr("Search"))
                .desired_width(180.0),
        );
        let search = w.frame_search.trim().to_lowercase();
        let found: Vec<usize> = (0..all.len())
            .filter(|&i| {
                search.is_empty()
                    || all[i].name.to_lowercase().contains(&search)
                    || tr(&all[i].name).to_lowercase().contains(&search)
                    || tr(all[i].shape.name()).to_lowercase().contains(&search)
            })
            .collect();
        // The pictures: the stitches of each border round a small box. Some
        // are made in each frame, so the window opens at once.
        let mut budget = crate::item_pictures::FramePictures::IN_A_FRAME;
        let mut waiting = false;
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            egui::Grid::new("frames").spacing([6.0, 6.0]).show(ui, |ui| {
                for (k, &i) in found.iter().enumerate() {
                    let f = &all[i];
                    let lines = w.frame_pictures.get(f).or_else(|| {
                        if budget == 0 {
                            waiting = true;
                            return None;
                        }
                        budget -= 1;
                        Some(w.frame_pictures.make(f))
                    });
                    let clicked = crate::item_pictures::cell(ui, w.frame == i, &f.name, |painter, rect, ink| {
                        if let Some(lines) = &lines {
                            crate::item_pictures::border(painter, rect, lines, ink);
                        }
                    })
                    .clicked();
                    if clicked {
                        w.frame = i;
                    }
                    if k % crate::item_pictures::COLUMNS == crate::item_pictures::COLUMNS - 1 {
                        ui.end_row();
                    }
                }
            });
            if found.is_empty() {
                ui.weak(tr("No border has this text in its name."));
            }
        });
        if waiting {
            ui.ctx().request_repaint();
        }
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Shape")).on_hover_text(tr(
                "Each border has a shape of its own. Choose another shape to make a border of your own.",
            ));
            let own = all.get(w.frame).map_or("", |f| f.shape.name());
            egui::ComboBox::from_id_salt("frame_shape")
                .selected_text(w.frame_shape.map_or_else(
                    || crate::i18n::fill("As the border ({})", &[&tr(own)]),
                    |s| tr(s.name()).to_string(),
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut w.frame_shape, None, tr("As the border"));
                    for s in emb_model::FrameShape::ALL {
                        ui.selectable_value(&mut w.frame_shape, Some(s), tr(s.name()));
                    }
                });
        });
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Size of the stitches")).on_hover_text(tr(
                "The width of a satin border, the gap of two lines, or the size of the motifs: 100 % is the size of the border.",
            ));
            let mut pct = w.frame_scale * 100.0;
            ui.add(
                crate::workspace::slider(&mut pct, 50.0..=200.0)
                    .clamping(egui::SliderClamping::Always)
                    .fixed_decimals(0)
                    .suffix(" %"),
            );
            w.frame_scale = pct / 100.0;
        });
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Space round the objects"));
            ui.add(
                crate::workspace::slider(&mut w.frame_margin_mm, 0.0..=20.0)
                    .clamping(egui::SliderClamping::Edits)
                    .length(),
            );
        });
        ui.separator();
        crate::kit::main_button(ui, true, tr("Add Border"))
            .on_hover_text(tr(
                "Round the selection, or round the whole design if nothing is selected.",
            ))
            .clicked()
    }
}

/// All decoration windows.
pub fn windows(ctx: &egui::Context, st: &mut AppState) {
    if st.decor.blends {
        blends_window(ctx, st);
    }
    if st.decor.buttonholes {
        crate::buttonholes::window(ctx, st);
    }
    if st.decor.borders {
        borders_window(ctx, st);
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};
    use emb_model::FillParams;

    use super::*;
    use crate::test_util::Harness;

    fn fill(h: &mut Harness) -> (ObjectId, ThreadId) {
        h.st.doc.edit("Add", |d| {
            let a = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let b = d.add_thread("Gold", emb_model::Rgb(230, 170, 30));
            let id = d.add_object(
                a,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::ZERO, Point::new(40.0, 30.0))),
                    holes: Vec::new(),
                    params: FillParams::default(),
                },
            );
            (id, b)
        })
    }

    fn draw(h: &mut Harness) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
            ..Default::default()
        };
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(input, |ui| windows(ui.ctx(), st));
        out.textures_delta.clear();
    }

    /// Puts `guest` into a new fill round it.
    fn put_inside(h: &mut Harness, guest: ObjectId) -> ObjectId {
        h.st.doc.edit("in", |d| {
            let b = d.bbox_of(&[guest]).unwrap().expand(5.0);
            let host = d.add_object(
                d.objects()[0].thread,
                ObjectKind::Fill {
                    outer: emb_geom::Path::rect(b),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            );
            let at = emb_model::StitchPlace::at(b.center());
            assert_eq!(d.insert_into(host, at, &[guest]), 1);
            host
        })
    }

    #[test]
    fn a_blend_inside_an_object_stays_there() {
        let mut h = Harness::empty();
        let (guest, second) = fill(&mut h);
        let host = put_inside(&mut h, guest);
        h.st.selection.set(guest);
        assert!(h.st.make_blend(second));
        h.st.add_blend_layer();
        let inside = h.st.doc.design().inserted();
        assert_eq!(inside.len(), 3);
        assert!(inside.values().all(|i| i.host == host));
    }

    #[test]
    fn a_two_color_blend_and_more_layers() {
        let mut h = Harness::empty();
        let (id, second) = fill(&mut h);
        h.st.selection.set(id);
        assert!(h.st.make_blend(second));
        let (_, layers) = h.st.selected_blend().unwrap();
        assert_eq!(layers.len(), 2);
        let d = h.st.doc.design();
        let dens = |id: ObjectId| {
            let mut k = d.object(id).unwrap().kind.clone();
            blend_densities(profile_of(&mut k).and_then(|s| s.as_ref()))
        };
        assert_eq!(dens(layers[0]), (100.0, 10.0));
        assert_eq!(dens(layers[1]), (10.0, 100.0));
        assert_eq!(d.object(layers[1]).unwrap().thread, second);
        assert_eq!(d.blends.len(), 1);
        h.st.add_blend_layer();
        assert_eq!(h.st.selected_blend().unwrap().1.len(), 3);
        // The window draws for a blend and for a plain fill, with no edit.
        h.st.decor.blends = true;
        let before = h.st.doc.undo_len();
        draw(&mut h);
        assert_eq!(h.st.doc.undo_len(), before, "{:?}", h.st.doc.undo_label());
        h.st.selection.clear();
        draw(&mut h);
        assert_eq!(h.st.doc.undo_len(), before);
        let mut labels = Vec::new();
        while let Some(l) = h.st.doc.undo_label().map(str::to_string) {
            labels.push(l);
            h.st.doc.undo();
        }
        assert_eq!(labels.len(), 3, "{labels:?}");
    }

    #[test]
    fn a_border_round_the_selection() {
        let mut h = Harness::empty();
        let (id, _) = fill(&mut h);
        h.st.selection.set(id);
        h.st.decor.frame = frames().iter().position(|f| f.name == "Hearts").unwrap();
        assert!(h.st.add_frame());
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 2);
        let b = d.objects()[1].control_bbox().unwrap();
        assert!(b.min.x < -4.0 && b.max.x > 44.0, "{b:?}");
        h.st.decor.borders = true;
        h.st.decor.border_kind = BorderKind::Decorative;
        draw(&mut h);
        // The window makes the pictures of some borders in each frame.
        let made = |h: &Harness| {
            frames()
                .iter()
                .filter(|f| h.st.decor.frame_pictures.get(f).is_some())
                .count()
        };
        let first = made(&h);
        assert!(
            (1..=crate::item_pictures::FramePictures::IN_A_FRAME).contains(&first),
            "{first}"
        );
        for _ in 0..20 {
            draw(&mut h);
        }
        assert_eq!(made(&h), frames().len());
        // A search, another shape and another size: the border of the
        // list with the shape and the size of the window.
        h.st.decor.frame_search = "no border has this name".into();
        draw(&mut h);
        h.st.decor.frame_search = "greek".into();
        draw(&mut h);
        h.st.decor.frame = frames().iter().position(|f| f.name == "Greek key").unwrap();
        h.st.decor.frame_shape = Some(emb_model::FrameShape::Octagon);
        h.st.decor.frame_scale = 1.5;
        h.st.selection.set(id);
        assert!(h.st.add_frame());
        let d = h.st.doc.design();
        let last = d.objects().last().unwrap();
        let ObjectKind::Running { params, .. } = &last.kind else {
            panic!()
        };
        let run = params.motif.as_ref().unwrap();
        assert_eq!(run.motif.name, "Key");
        assert!((run.length_mm - 9.0).abs() < 1e-9 && (run.height_mm - 4.5).abs() < 1e-9);
    }

    #[test]
    fn a_blend_uses_a_thread_of_the_design() {
        let mut h = Harness::empty();
        let id = crate::test_util::rect_at(&mut h, 0.0);
        h.st.selection.set(id);
        // The window keeps such an id after a tab change and leaves the button on.
        h.st.make_blend(emb_model::ThreadId(999));
        assert!(emb_model::project::checked_string(h.st.doc.design()).is_ok());
    }
}
