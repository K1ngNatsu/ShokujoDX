//! Decoration windows (P5 Milestone 7): Borders (decorative frames round the
//! selection or the design). The Buttonholes window is in `buttonholes`, the
//! Blends window in `blends_ui`.

use crate::workspace::Length;
use eframe::egui;
use emb_geom::BBox;
use emb_model::decor::{frame_objects, frames};

use crate::app::AppState;
use crate::i18n::tr;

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
    pub buttonholes: bool,
    /// The Border window, and the kind of border that it shows.
    pub borders: bool,
    pub border_kind: BorderKind,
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
            buttonholes: false,
            borders: false,
            border_kind: BorderKind::Plain,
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

impl AppState {
    /// Opens the Border window. For objects with a linked border, it shows
    /// that border.
    pub fn open_borders(&mut self) {
        self.decor.borders = true;
        if self.selected_trace().is_some() {
            self.decor.border_kind = BorderKind::Linked;
        }
    }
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
    crate::blends_ui::window(ctx, st);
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
    use emb_model::{FillParams, ObjectId, ObjectKind, ThreadId};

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
}
