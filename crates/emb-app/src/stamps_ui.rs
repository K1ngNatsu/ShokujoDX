//! Carving stamps (P31 Milestone 3, ADR 0322): their settings in Object
//! Properties, for fills and for satin, and the stamps of the user.

use eframe::egui;
use emb_geom::Point;
use emb_model::{MergeKey, ObjectId, Stamp, StampPlacement};

use crate::app::AppState;
use crate::i18n::tr;
use crate::item_pictures::{self, COLUMNS};
use crate::user_items;
use crate::words;
use crate::workspace::Length;

impl AppState {
    /// The lines of the selected objects, the outlines of areas too.
    fn selected_lines(&self, ids: &[ObjectId]) -> Vec<Vec<Point>> {
        let (mut lines, areas) = self.drawing_of(ids);
        lines.extend(areas.into_iter().map(|mut a| {
            a.extend(a.first().copied());
            a
        }));
        lines
    }

    /// A stamp from the selected objects.
    pub fn stamp_from_selection(&self, name: &str) -> Result<Stamp, String> {
        let lines = self.selected_lines(&self.sel());
        if lines.is_empty() {
            return Err(tr("Select the drawing of the stamp first: lines, fills, columns or vector shapes.").into());
        }
        // (The name is checked when the file is written.)
        let name = if name.trim().is_empty() { "Stamp" } else { name.trim() };
        Stamp::from_drawing(name, &lines).map(|p| p.stamp).ok_or_else(too_much)
    }

    /// Puts the stamp in the middle of the objects `ids` that can have one.
    /// One undo step; returns the number of objects.
    pub fn apply_stamp(&mut self, ids: &[ObjectId], stamp: &Stamp) -> usize {
        let d = self.doc.design();
        let places: Vec<(ObjectId, Point, f64)> = (ids.iter())
            .filter_map(|id| {
                let o = d.object(*id).filter(|o| !o.locked && o.kind.takes_stamps())?;
                let b = o.control_bbox()?;
                Some((*id, b.center(), (b.width().min(b.height()) * 0.6).max(5.0)))
            })
            .collect();
        if places.is_empty() {
            self.message = tr("Select fills or satin columns to press the stamp into.").into();
            return 0;
        }
        self.doc
            .edit(crate::i18n::fill("Stamp {}", &[&crate::i18n::tr(&stamp.name)]), |d| {
                for (id, center, size_mm) in &places {
                    if let Some(list) = d.object_mut(*id).and_then(|o| o.kind.stamps_mut()) {
                        list.push(StampPlacement {
                            stamp: stamp.clone(),
                            center: *center,
                            size_mm: *size_mm,
                            angle_deg: 0.0,
                        });
                    }
                }
            });
        places.len()
    }

    /// The object under the drawing that is pressed into it: the largest
    /// selected one that can have stamps. The other objects are the drawing.
    fn carve_target(&self) -> Option<(ObjectId, Vec<ObjectId>)> {
        let d = self.doc.design();
        let ids = self.sel();
        let size = |id: &ObjectId| {
            let o = d.object(*id).filter(|o| !o.locked && o.kind.takes_stamps())?;
            o.control_bbox().map(|b| b.width() * b.height())
        };
        let (area, target) = (ids.iter().filter_map(|i| Some((size(i)?, *i)))).max_by(|a, b| a.0.total_cmp(&b.0))?;
        let rest: Vec<ObjectId> = ids.into_iter().filter(|i| *i != target).collect();
        (area > 0.0 && !rest.is_empty()).then_some((target, rest))
    }

    /// Presses the other selected objects into the largest one, where they
    /// are drawn. The objects of the drawing go away; an object that has no
    /// lines for the drawing stays, and the message names it.
    pub fn carve_selection(&mut self) -> Result<(), String> {
        let (target, rest) = self
            .carve_target()
            .ok_or(tr("Select a fill or a satin column, and the drawing on top of it."))?;
        let d = self.doc.design();
        let has_lines = |id: &ObjectId| {
            d.object(*id).is_some_and(|o| !o.locked) && self.selected_lines(&[*id]).iter().any(|l| l.len() > 1)
        };
        let (rest, stay): (Vec<ObjectId>, Vec<ObjectId>) = rest.into_iter().partition(has_lines);
        if rest.is_empty() {
            return Err(
                tr("The drawing on top has no lines: carve with lines, fills, columns or vector shapes.").into(),
            );
        }
        let mut names: Vec<&str> = (stay.iter())
            .filter_map(|id| d.object(*id).map(|o| tr(o.kind.type_name())))
            .collect();
        names.dedup();
        let stay = names.join(", ");
        let mut place = Stamp::from_drawing("Drawing", &self.selected_lines(&rest)).ok_or_else(too_much)?;
        place.stamp.name = tr("Drawing").into();
        self.doc.edit(tr("Carve Drawing"), |d| {
            if let Some(list) = d.object_mut(target).and_then(|o| o.kind.stamps_mut()) {
                list.push(place);
            }
            for id in rest {
                d.remove_object(id);
            }
        });
        self.selection.set(target);
        self.message = tr("The drawing is a carving stamp now. Pattern Layout moves, sizes and turns it.").into();
        if !stay.is_empty() {
            self.message += " ";
            self.message += &crate::i18n::fill("Not used, so still there: {}", &[&stay]);
        }
        Ok(())
    }
}

fn too_much() -> String {
    tr("This drawing has too much detail for a stamp. Select less, or simplify it.").into()
}

/// The stamps of the program and of the user as pictures, for a list.
/// Returns the stamp that the user clicked.
fn grid(ui: &mut egui::Ui) -> Option<Stamp> {
    let mut pick = None;
    let mine = user_items::cached::<Stamp>(ui.ctx());
    let mut cells = |ui: &mut egui::Ui, salt: &str, all: &[&Stamp]| {
        egui::Grid::new(salt).spacing([6.0, 6.0]).show(ui, |ui| {
            for (i, s) in all.iter().enumerate() {
                let picture = |painter: &egui::Painter, rect, ink| item_pictures::stamp(painter, rect, s, ink);
                if item_pictures::cell(ui, false, &s.name, picture).clicked() {
                    pick = Some((*s).clone());
                }
                if i % COLUMNS == COLUMNS - 1 {
                    ui.end_row();
                }
            }
        });
    };
    if !mine.is_empty() {
        ui.strong(tr("My Stamps"));
        cells(ui, "stamp_grid mine", &mine.iter().map(|(s, _)| s).collect::<Vec<_>>());
        ui.separator();
    }
    let all = emb_model::split::stamps();
    cells(ui, "stamp_grid", &all.iter().collect::<Vec<_>>());
    pick
}

/// The carving stamps of an object: add, size, turn, move and remove.
pub fn section(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId) {
    let Some(o) = st.doc.design().object(id).filter(|o| o.kind.takes_stamps()) else {
        return;
    };
    let stamps = o.kind.stamps().to_vec();
    let middle = o.control_bbox().map(|b| b.center()).unwrap_or_default();
    ui.separator();
    ui.strong(tr("Carving stamps")).on_hover_text(tr(words::STAMP_HELP));
    let mut remove = None;
    for (i, s) in stamps.iter().enumerate() {
        ui.horizontal(|ui| {
            crate::kit::field(ui, crate::i18n::tr(&s.stamp.name));
            if ui.small_button(tr("Remove")).clicked() {
                remove = Some(i);
            }
        });
        let fields = [
            (tr("Size"), s.size_mm, 2.0..=150.0, " mm"),
            (tr("Turn"), s.angle_deg, -180.0..=180.0, "°"),
            (tr("Right"), s.center.x - middle.x, -150.0..=150.0, " mm"),
            (tr("Down"), s.center.y - middle.y, -150.0..=150.0, " mm"),
        ];
        for (k, (label, value, range, suffix)) in fields.into_iter().enumerate() {
            let mut v = value;
            ui.horizontal(|ui| {
                crate::kit::field(ui, label);
                let resp = ui.add(
                    crate::workspace::slider(&mut v, range)
                        .clamping(egui::SliderClamping::Edits)
                        .unit_decimals(suffix, 1),
                );
                if resp.changed() {
                    st.doc.edit_merged(
                        tr("Change stamp"),
                        MergeKey::new(format!("{}:stamp:{i}:{k}", id.0)),
                        |d| {
                            if let Some(list) = d.object_mut(id).and_then(|o| o.kind.stamps_mut())
                                && let Some(s) = list.get_mut(i)
                            {
                                match k {
                                    0 => s.size_mm = v,
                                    1 => s.angle_deg = v,
                                    2 => s.center.x = middle.x + v,
                                    _ => s.center.y = middle.y + v,
                                }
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
    }
    if let Some(i) = remove {
        st.doc.edit(tr("Remove stamp"), |d| {
            if let Some(list) = d.object_mut(id).and_then(|o| o.kind.stamps_mut())
                && i < list.len()
            {
                list.remove(i);
            }
        });
    }
    let mut add = None;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("add_stamp")
            .selected_text(tr("Add a stamp…"))
            .height(360.0)
            .show_ui(ui, |ui| add = grid(ui));
        if ui
            .small_button(tr("Families…"))
            .on_hover_text(tr(
                "Make a stamp of your own from a family: choose the family and change its numbers.",
            ))
            .clicked()
        {
            st.families_window.show(emb_model::family::Kind::Stamp);
        }
        if ui
            .small_button(tr("Mine…"))
            .on_hover_text(tr("My Stamps: make a stamp from an object or a drawing."))
            .clicked()
        {
            st.my_patterns.show_stamps();
        }
    });
    if let Some(stamp) = add {
        st.apply_stamp(&[id], &stamp);
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};
    use emb_model::{ColumnPattern, FillParams, FillPattern, ObjectKind, RunningParams, SatinGeometry, SatinParams};

    use super::*;
    use crate::test_util::Harness;

    fn sewn(h: &Harness) -> Vec<emb_model::StitchRecord> {
        emb_stitch::build_plan(h.st.doc.design(), &Default::default(), &mut Default::default())
            .stitches
            .records
    }

    /// A stamp from a drawing, kept as a file, presses into a tatami, a
    /// satin fill, a flexi split, a column and a line with a width.
    #[test]
    fn a_stamp_of_the_user_works_on_fills_and_on_satin() {
        let mut h = Harness::empty();
        let line = |x: f64| {
            Path::new()
                .move_to(Point::new(x, 0.0))
                .line_to(Point::new(x + 3.0, 5.0))
        };
        let drawing = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Running {
                    path: line(100.0),
                    params: RunningParams::default(),
                },
            )
        });
        h.st.selection.set(drawing);
        let stamp = h.st.stamp_from_selection("Mine").unwrap();
        let dir = std::env::temp_dir().join(format!("emb-my-stamps-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        user_items::save_in(&dir, stamp, "Mine").unwrap();
        let stamp = user_items::list_in::<Stamp>(&dir).remove(0).0;
        std::fs::remove_dir_all(&dir).ok();

        let fill = |p: FillPattern| ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::ZERO, Point::new(9.0, 30.0))),
            holes: Vec::new(),
            params: FillParams {
                angle_deg: 0.0,
                ..FillParams::default().with_pattern(p)
            },
        };
        let middle = Path::new().move_to(Point::ZERO).line_to(Point::new(0.0, 30.0));
        let kinds = [
            fill(FillPattern::Tatami),
            fill(FillPattern::Columns {
                column: ColumnPattern::Satin,
            }),
            fill(FillPattern::FlexiSplit {
                pattern: Default::default(),
                scale: 1.0,
            }),
            ObjectKind::Satin {
                geometry: SatinGeometry::from_centerline(&middle, 6.0),
                params: SatinParams::default(),
            },
            ObjectKind::Satin {
                geometry: SatinGeometry::from_centerline(&middle, 6.0),
                params: SatinParams::with_pattern(ColumnPattern::ProgramSplit { scale: 1.0 }),
            },
            ObjectKind::Running {
                path: middle,
                params: RunningParams {
                    border: Some(emb_model::LineBorder::new(6.0, ColumnPattern::Satin)),
                    ..Default::default()
                },
            },
        ];
        for (i, kind) in kinds.into_iter().enumerate() {
            let id = h.st.doc.edit("Add", |d| {
                for o in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
                    d.remove_object(o);
                }
                let t = d.threads[0].id;
                d.add_object(t, kind)
            });
            let before = sewn(&h);
            assert_eq!(h.st.apply_stamp(&[id], &stamp), 1, "{i}");
            assert_ne!(sewn(&h), before, "{i}: the stamp does nothing");
            let k = &h.st.doc.design().object(id).unwrap().kind;
            assert_eq!(k.layout_parts(), [emb_model::LayoutPart::Stamp(0)], "{i}");
            // The file of the design has the stamp.
            let text = emb_model::project::to_string(h.st.doc.design());
            let back = emb_model::project::from_str(&text).unwrap();
            assert_eq!(back.object(id).unwrap().kind, *k);
        }
    }

    /// An object with no lines for the drawing stays, and a drawing of only
    /// such objects says why.
    #[test]
    fn carving_keeps_what_it_did_not_use() {
        let mut h = Harness::empty();
        let line = Path::new()
            .move_to(Point::new(5.0, 5.0))
            .line_to(Point::new(20.0, 20.0));
        let [target, drawn, stitches] = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            [
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::ZERO, Point::new(60.0, 60.0))),
                    holes: Vec::new(),
                    params: FillParams::default(),
                },
                ObjectKind::Running {
                    path: line.clone(),
                    params: RunningParams::default(),
                },
                ObjectKind::Stitches {
                    path: line.clone(),
                    trims: Vec::new(),
                },
            ]
            .map(|k| d.add_object(t, k))
        });
        h.st.selection.set_all(vec![target, stitches]);
        let err = h.st.carve_selection().unwrap_err();
        assert!(err.contains("no lines"), "{err}");
        h.st.selection.set_all(vec![target, drawn, stitches]);
        h.st.carve_selection().unwrap();
        let d = h.st.doc.design();
        assert!(d.object(stitches).is_some() && d.object(drawn).is_none());
        let name = d.object(stitches).unwrap().kind.type_name();
        assert!(h.st.message.contains(name), "{}", h.st.message);
    }

    /// The drawing presses in where it is, and one undo brings all back.
    #[test]
    fn a_drawing_on_a_fill_becomes_a_stamp_in_its_place() {
        let mut h = Harness::empty();
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let rect = |a, b, c, e| Path::rect(BBox::new(Point::new(a, b), Point::new(c, e)));
            [rect(0.0, 0.0, 40.0, 40.0), rect(5.0, 8.0, 15.0, 13.0)].map(|outer| {
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer,
                        holes: Vec::new(),
                        params: FillParams::default(),
                    },
                )
            })
        });
        h.st.selection.set_all(ids.to_vec());
        h.st.carve_selection().unwrap();
        let d = h.st.doc.design();
        assert!(d.object(ids[1]).is_none());
        let lines = d.object(ids[0]).unwrap().kind.stamps()[0].lines();
        let b = BBox::from_points(lines.into_iter().flatten()).unwrap();
        assert!(b.min.distance(Point::new(5.0, 8.0)) < 1e-9 && b.max.distance(Point::new(15.0, 13.0)) < 1e-9);
        h.st.undo();
        assert_eq!(h.st.doc.design().objects().len(), 2);
        h.st.selection.set(ids[0]);
        assert!(h.st.carve_selection().is_err());
    }
}
