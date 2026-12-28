//! Vector objects in the app (ADR 0024, P6 Milestone 1): drawing them on
//! the canvas, their Object Properties, Convert (vectors to embroidery and
//! back), import of SVG paths as vectors, and the export of the object
//! outlines as SVG.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::workspace::Length;
use eframe::egui::{self, Pos2, Rect, Shape, Stroke};
use emb_geom::Path;
use emb_letter::satin_columns::convert;
use emb_model::vector::{from_vector, rebuild, to_vector};
use emb_model::{ConvertTo, CurrentProperties, DesignObject, ObjectId, ObjectKind, Rgb, VectorStyle};

use crate::app::AppState;
use crate::background::{Go, Task};
use crate::canvas::color32;
use crate::file::Notice;
use crate::i18n::{fill, tr};

/// How strong dimmed vectors show (View > Dim vectors).
const DIM: f32 = 0.35;

/// The window of a Convert to Satin that runs shows after this time, in
/// seconds: a short conversion shows no window.
const JOB_WINDOW_AFTER_S: f64 = 0.3;

/// Draws the vector objects under the stitches: the fill (even-odd) and
/// the stroke at its real width.
pub fn draw(painter: &egui::Painter, rect: Rect, st: &AppState) {
    if !st.show_vectors {
        return;
    }
    let d = st.doc.design();
    let rot = d.rotation_transform();
    let view = &st.view;
    let alpha = if st.dim_vectors { DIM } else { 1.0 };
    for o in d.objects() {
        let ObjectKind::Vector { path, style } = &o.kind else {
            continue;
        };
        if !st.view_filter.shows(o) {
            continue;
        }
        let lines = path.flatten(view.tolerance());
        let screen = |pts: &[emb_geom::Point]| -> Vec<Pos2> {
            pts.iter().map(|p| view.to_screen(rect, rot.apply(*p))).collect()
        };
        if let Some(fill) = style.fill {
            // Open subpaths fill as if closed (as in SVG).
            let rings: Vec<Vec<Pos2>> = lines.iter().map(|pl| screen(&pl.points)).collect();
            let mesh = match style.shown_gradient() {
                Some(g) => {
                    // The gradient on the screen.
                    let q = |x, y| {
                        let q = view.to_screen(rect, rot.apply(emb_geom::Point::new(x, y)));
                        emb_geom::Point::new(f64::from(q.x), f64::from(q.y))
                    };
                    let (o, u, v) = (q(0.0, 0.0), q(1000.0, 0.0), q(0.0, 1000.0));
                    let (u, v) = ((u - o) * 1e-3, (v - o) * 1e-3);
                    let mut g = g.clone();
                    g.transform(&emb_geom::Transform {
                        a: u.x,
                        b: u.y,
                        c: v.x,
                        d: v.y,
                        e: o.x,
                        f: o.y,
                    });
                    crate::art_gradient::mesh(&rings, &g, alpha, rect)
                }
                None => crate::applique::scanline_mesh(&rings, color32(fill).gamma_multiply(alpha), rect),
            };
            painter.add(Shape::mesh(mesh));
        }
        if let Some(stroke) = style.stroke {
            let width = (style.stroke_mm * view.scale()) as f32;
            let s = Stroke::new(width.max(1.0), color32(stroke).gamma_multiply(alpha));
            for pl in &lines {
                let pts = screen(&pl.points);
                painter.add(if pl.closed {
                    Shape::closed_line(pts, s)
                } else {
                    Shape::line(pts, s)
                });
            }
        }
    }
}

/// Object Properties of a vector object.
pub fn properties(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, path: &Path, style: &VectorStyle) {
    ui.weak(tr(
        "Artwork: it sews nothing, and machine files leave it out. Convert makes embroidery from it.",
    ));
    let n = path.subpaths().len();
    ui.label(crate::i18n::fill("{} path{}", &[&n, &(if n == 1 { "" } else { "s" })]));
    let mut s = style.clone();
    ui.horizontal(|ui| {
        let mut on = s.fill.is_some();
        if ui.checkbox(&mut on, tr("Fill")).changed() {
            s.fill = on.then(|| style.stroke.unwrap_or(Rgb(128, 128, 128)));
            s.gradient = None;
        }
        if s.gradient.is_none()
            && let Some(c) = s.fill.as_mut()
        {
            color_button(ui, c);
        }
    });
    if s.fill.is_some() {
        crate::art_gradient::ui(ui, &mut s, path);
    }
    ui.horizontal(|ui| {
        let mut on = s.stroke.is_some();
        if ui.checkbox(&mut on, tr("Line")).changed() {
            s.stroke = on.then(|| style.fill.unwrap_or(Rgb(0, 0, 0)));
        }
        if let Some(c) = s.stroke.as_mut() {
            color_button(ui, c);
            ui.add(
                crate::workspace::drag(&mut s.stroke_mm)
                    .range(0.05..=10.0)
                    .clamp_existing_to_range(false)
                    .speed(0.02)
                    .length(),
            )
            .on_hover_text(tr("The width of the line."));
        }
    });
    if s != *style {
        st.doc.edit_merged(
            tr("Change artwork"),
            emb_model::MergeKey::new(format!("{}:vector", id.0)),
            |d| {
                if let Some(ObjectKind::Vector { style, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                    *style = s;
                }
            },
        );
    }
    ui.separator();
    ui.label(tr("Convert to embroidery"));
    ui.horizontal_wrapped(|ui| {
        for to in ConvertTo::ALL {
            if ui.button(tr(to.name())).on_hover_text(convert_help(to)).clicked() {
                st.convert_vectors(to);
            }
        }
    });
}

/// A color swatch that opens a color picker.
pub(crate) fn color_button(ui: &mut egui::Ui, c: &mut Rgb) {
    crate::color_pick::button(ui, c);
}

pub fn convert_help(to: ConvertTo) -> &'static str {
    match to {
        ConvertTo::Fill => tr(
            "Each closed shape becomes a fill, with its holes. A selected satin column or line is made again as a fill of its shape. A selected sketch: each closed region becomes a fill that follows the sketch.",
        ),
        ConvertTo::Satin => tr(
            "Each line becomes a satin column along it; each closed shape becomes a turning column along its length, and a shape with one hole a ring column. A shape that one column does not sew well becomes a column for each of its strokes. A selected fill is made again from its shape in the same way. A selected sketch: each closed region becomes a satin that follows the sketch.",
        ),
        ConvertTo::Outline => tr(
            "All paths become one running-stitch line. A selected fill or satin column becomes a line round its shape. A selected sketch: a run along each of its curves, which follows the sketch.",
        ),
    }
}

/// How an SVG file comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtworkImport {
    /// Fills and lines.
    Objects,
    /// Every shape as a running-stitch line.
    Lines,
    /// Vector objects with no stitches.
    Vectors,
}

/// The new kinds of `kind` for Convert to `to` (`None`: it stays). A linked
/// object changes in place, so its link stays: one object for one, with no
/// columns of strokes (`Design::convert_linked`; the audit of P24: more
/// columns stopped the whole command).
fn converted(
    kind: &ObjectKind,
    linked: bool,
    to: ConvertTo,
    current: &CurrentProperties,
    width: f64,
) -> Option<Vec<ObjectKind>> {
    if linked {
        one_for_one(kind, to, current, width).map(|k| vec![k])
    } else {
        convert(kind, to, current, width)
    }
}

/// The one new kind of `kind` for Convert to `to`, or `None` if Convert
/// makes more than one or none.
fn one_for_one(kind: &ObjectKind, to: ConvertTo, current: &CurrentProperties, width: f64) -> Option<ObjectKind> {
    let mut v = match kind {
        ObjectKind::Vector { path, .. } => from_vector(path, to, current, width),
        k => rebuild(k, to, current)?,
    };
    (v.len() == 1).then(|| v.remove(0))
}

/// An object that Convert changes: the object as it was when Convert
/// started, whether it is linked, and the color of a vector.
#[derive(Clone)]
struct Todo {
    object: Arc<DesignObject>,
    linked: bool,
    color: Option<Rgb>,
    /// The fills of a straight gradient, one for each color (ADR 0360).
    layers: Option<Vec<(Rgb, ObjectKind)>>,
    /// A vector with a gradient that becomes one color.
    flat: bool,
}

/// What Convert gives for each object, in the order of its list: the new
/// kinds (`None`: the object stays).
type Made = Vec<Option<Vec<ObjectKind>>>;

/// Convert to Satin in the background: the kind of each object, and whether
/// it is linked. `None`: the user stopped it.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SatinTask {
    todo: Vec<(ObjectKind, bool)>,
    current: CurrentProperties,
    width: f64,
}

impl Task for SatinTask {
    const NAME: &'static str = "convert-to-satin";
    type Out = Option<Made>;

    fn run(self, go: &Go) -> Option<Made> {
        let mut made = Vec::with_capacity(self.todo.len());
        for (kind, linked) in &self.todo {
            if go.stop.load(Ordering::Relaxed) {
                return None;
            }
            made.push(converted(kind, *linked, ConvertTo::Satin, &self.current, self.width));
            go.done.fetch_add(1, Ordering::Relaxed);
            emb_geom::progress::told();
        }
        Some(made)
    }

    fn stopped() -> Option<Option<Made>> {
        Some(None)
    }
}

/// The settings of a Convert, from when it started.
struct Setup {
    to: ConvertTo,
    current: CurrentProperties,
    width: f64,
    /// The selected sketches that made their own objects.
    sketches: usize,
    /// The selection had fills (for the message when nothing is made).
    fills: bool,
}

/// A Convert to Satin that runs on a thread (ADR 0189, amendment of
/// 2026-12-11). The columns of the strokes of a shape take up to 0.1 s,
/// so many shapes stopped the screen; a window shows the progress and a
/// Stop button.
pub struct ConvertJob {
    /// The design (tab) of the objects: the result goes only there.
    doc_id: u64,
    setup: Setup,
    todo: Vec<Todo>,
    /// The objects that are done.
    done: Arc<AtomicUsize>,
    stop: StopFlag,
    /// The time (egui) from which the window shows.
    window_from: Option<f64>,
    result: Receiver<Option<Made>>,
}

impl ConvertJob {
    /// Stops the job: the objects stay as they are.
    pub fn stop(&self) {
        self.stop.0.store(true, Ordering::Relaxed);
    }
}

/// The stop flag of a job: a job that goes (its tab closed, its design
/// replaced) stops its thread.
struct StopFlag(Arc<AtomicBool>);

impl Drop for StopFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl AppState {
    /// Makes embroidery objects from the selected vectors, in their place
    /// in the sew order. The new objects take the thread nearest to the
    /// vector color. Selected fills, satin columns and lines are made again
    /// from their shapes as the new kind, in their thread
    /// (`emb_model::vector::rebuild`). For Satin, a shape that one column
    /// does not sew well becomes a column for each of its strokes
    /// (`emb_letter::satin_columns`, P24 Milestone 4): that runs on a thread
    /// (`ConvertJob`, `poll_convert_job`). One undo step.
    pub fn convert_vectors(&mut self, to: ConvertTo) {
        if self.convert_job.is_some() {
            self.message = tr("Convert to Satin is working. Wait for it, or click Stop.").into();
            return;
        }
        // (The layers of a blend change together.)
        let Some(ids) = self.with_all_layers(self.sel()) else {
            return;
        };
        // Selected sketches make embroidery of their regions or curves,
        // linked to them (as in sketch mode; v0.3 plan, sketch updates).
        let sketches = self.convert_sketches(to);
        let fills = self.selected_count(|k| matches!(k, ObjectKind::Fill { .. })) > 0;
        let design = self.doc.design();
        let todo: Vec<Todo> = ids
            .into_iter()
            .filter_map(|id| design.objects().iter().find(|o| o.id == id))
            .filter_map(|o| {
                let color = match &o.kind {
                    ObjectKind::Vector { style, .. } => to.color(style),
                    // The objects made from a sketch follow it (ADR 0076),
                    // and a selected sketch makes its own objects above.
                    _ if sketches > 0 || design.sketch_for(o.id).is_some() => return None,
                    _ => None,
                };
                let linked = design.is_linked(o.id);
                let (mut layers, mut flat) = (None, false);
                if let ObjectKind::Vector { path, style } = &o.kind
                    && style.shown_gradient().is_some()
                {
                    if to == ConvertTo::Fill && !linked {
                        layers = emb_model::gradient::convert(path, style, &design.current);
                    }
                    flat = layers.is_none();
                }
                Some(Todo {
                    object: o.clone(),
                    linked,
                    color,
                    layers,
                    flat,
                })
            })
            .collect();
        let setup = Setup {
            to,
            current: design.current.clone(),
            width: self.settings.defaults.column_width_mm,
            sketches,
            fills,
        };
        if to == ConvertTo::Satin && !todo.is_empty() {
            // The columns of strokes take time: in the background, with Stop.
            let go = Go::default();
            let task = SatinTask {
                todo: todo.iter().map(|t| (t.object.kind.clone(), t.linked)).collect(),
                current: setup.current.clone(),
                width: setup.width,
            };
            // With no thread (the system has none to give), it converts
            // here.
            let Ok(result) = crate::background::start(task, &go, || ()) else {
                let made = todo
                    .iter()
                    .map(|t| converted(&t.object.kind, t.linked, to, &setup.current, setup.width))
                    .collect();
                self.finish_convert(setup, todo, made);
                return;
            };
            self.convert_job = Some(ConvertJob {
                doc_id: self.doc_id,
                setup,
                todo,
                done: go.done,
                stop: StopFlag(go.stop),
                window_from: None,
                result,
            });
            return;
        }
        let made = todo
            .iter()
            .map(|t| match &t.layers {
                Some(l) => Some(l.iter().map(|x| x.1.clone()).collect()),
                None => converted(&t.object.kind, t.linked, to, &setup.current, setup.width),
            })
            .collect();
        self.finish_convert(setup, todo, made);
    }

    /// Takes the result of a Convert to Satin that runs when it is there
    /// (with `wait`, waits for it). Returns `true` while it runs.
    pub fn poll_convert_job(&mut self, wait: bool) -> bool {
        let Some(job) = &self.convert_job else {
            return false;
        };
        // Each tab keeps its job (`DocSlot::convert_job`), so the job here
        // is of this design; a design put in its place stops it.
        if job.doc_id != self.doc_id {
            self.convert_job = None;
            return false;
        }
        // A window that previews its result as one merged step (the
        // Lettering window, Clean Up and others): the result waits, so its
        // Cancel can still take that step back.
        if self.previewing() && !wait {
            return true;
        }
        let made = if wait {
            job.result.recv().ok()
        } else {
            match job.result.try_recv() {
                Ok(m) => Some(m),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => None,
            }
        };
        let Some(job) = self.convert_job.take() else {
            return false;
        };
        // No result: the thread stopped with an error (not the Stop button).
        let Some(made) = made else {
            self.message = tr("Convert to Satin failed. The objects did not change.").into();
            return false;
        };
        let Some(made) = made else {
            self.message = tr("Convert to Satin stopped. The objects did not change.").into();
            return false;
        };
        // The objects must be as they were when the job started.
        let d = self.doc.design();
        if !job
            .todo
            .iter()
            .all(|t| d.objects().iter().any(|o| Arc::ptr_eq(o, &t.object)))
        {
            self.message = tr("The objects changed while Convert to Satin worked. Use it again.").into();
            return false;
        }
        self.finish_convert(job.setup, job.todo, made);
        false
    }

    /// Puts the new kinds of Convert in the places of their objects, as one
    /// undo step.
    fn finish_convert(&mut self, setup: Setup, todo: Vec<Todo>, made: Made) {
        let Setup {
            to,
            current,
            width,
            sketches,
            fills,
        } = setup;
        let work: Vec<(Todo, Vec<ObjectKind>)> = todo
            .into_iter()
            .zip(made)
            .filter_map(|(t, kinds)| kinds.filter(|k| !k.is_empty()).map(|k| (t, k)))
            .collect();
        if work.is_empty() {
            if sketches == 0 && to == ConvertTo::Satin && fills {
                self.message = tr(
                    "No satin column sews the selected fills well, so they stay as they are. The satin stitch type of a fill sews it at one angle.",
                )
                .into();
            } else if sketches == 0 {
                self.message = match to {
                    ConvertTo::Fill => tr("Select vectors with closed shapes, satin columns or lines first."),
                    ConvertTo::Satin => tr("Select vectors or fills first."),
                    ConvertTo::Outline => tr("Select vectors, fills or satin columns first."),
                }
                .into();
            }
            return;
        }
        let flat = work.iter().filter(|w| w.0.flat).count();
        let one = move |k: &ObjectKind| {
            let mut new = one_for_one(k, to, &current, width)?;
            new.take_share(k);
            Some(new)
        };
        let new = self.doc.try_edit(
            fill("Convert to {}", &[&crate::i18n::in_sentence(tr(to.name()))]),
            |d| {
                let mut work = work;
                // A blend whose new objects cannot share rows is one object.
                let full = |(_, kinds): &&(Todo, Vec<ObjectKind>)| !kinds.iter().all(ObjectKind::takes_blend);
                let blends: Vec<u32> = work.iter().filter(full).filter_map(|w| w.0.object.blend).collect();
                let of_them = |w: &&(Todo, Vec<ObjectKind>)| w.0.object.blend.is_some_and(|b| blends.contains(&b));
                let ids: Vec<ObjectId> = work.iter().filter(of_them).map(|w| w.0.object.id).collect();
                let gone = d.join_blends(&ids);
                work.retain(|w| !gone.contains(&w.0.object.id));
                // Else the columns of each layer have its part of the rows.
                for (t, kinds) in work.iter_mut().filter(|w| !ids.contains(&w.0.object.id)) {
                    kinds.iter_mut().for_each(|k| k.take_share(&t.object.kind));
                }
                let mut new = Vec::new();
                for (t, kinds) in work {
                    let id = t.object.id;
                    let thread = t.color.map(|c| nearest_thread(d, c));
                    if t.linked {
                        d.convert_linked(id, thread, &one)?;
                        new.push(id);
                        continue;
                    }
                    // The columns of strokes keep the direction of their
                    // route (ADR 0194).
                    let starts = emb_letter::satin_columns::route_starts(&kinds);
                    let ids = crate::actions::replace_with(d, id, kinds);
                    for (nid, start) in ids.iter().zip(starts) {
                        if let Some(o) = d.object_mut(*nid) {
                            if let Some(t) = thread {
                                o.thread = t;
                            }
                            if start.is_some() {
                                o.start = start;
                            }
                        }
                    }
                    // The fills of a gradient: a thread for each, one group.
                    if let Some(layers) = &t.layers {
                        let group = t.object.group.unwrap_or_else(|| d.new_group_id());
                        for (nid, (color, _)) in ids.iter().zip(layers) {
                            let thread = nearest_thread(d, *color);
                            if let Some(o) = d.object_mut(*nid) {
                                (o.thread, o.group) = (thread, Some(group));
                            }
                        }
                    }
                    new.extend(ids);
                }
                Ok::<_, emb_model::ShapeError>(new)
            },
        );
        let Ok(new) = new else {
            self.message = crate::i18n::fill(
                "A linked object cannot become more than one {}: unlink it first (Artwork > Combine Shapes > Unlink).",
                &[&crate::i18n::in_sentence(tr(to.name()))],
            );
            return;
        };
        self.message = crate::i18n::fill("{} embroidery objects made.", &[&(new.len())]);
        if flat > 0 {
            self.message += " ";
            self.message += &fill(
                "{} gradient(s) became one color: only a straight gradient becomes a fill of its colors.",
                &[&flat],
            );
        }
        self.selection.set_all(new);
    }

    /// Recognize outlines: each selected stitch object becomes a fill of
    /// the area that its stitches cover (`emb_art::recognize`), in its
    /// thread, with the current fill settings. The stitch engine then makes
    /// it again at any size with its density. One undo step.
    pub fn recognize_outlines(&mut self) {
        let ids: Vec<ObjectId> = self.sel();
        if self.refuse_linked(&ids) {
            return;
        }
        let design = self.doc.design();
        let fill = design.current.fill.clone();
        let work: Vec<(ObjectId, ObjectKind)> = ids
            .iter()
            .filter_map(|id| design.object(*id))
            .filter_map(|o| {
                let ObjectKind::Stitches { path, .. } = &o.kind else {
                    return None;
                };
                let stitches: Vec<(emb_geom::Point, emb_geom::Point)> = path
                    .subpaths()
                    .iter()
                    .flat_map(|s| {
                        let pts: Vec<emb_geom::Point> = s.points().collect();
                        pts.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
                    })
                    .collect();
                let areas = emb_art::recognize::outlines(&stitches);
                if areas.is_empty() {
                    return None;
                }
                let outers: Vec<emb_geom::Path> = areas.iter().map(|a| a.outer.clone()).collect();
                Some((
                    o.id,
                    ObjectKind::Fill {
                        outer: emb_geom::Path::joined(&outers),
                        holes: areas.iter().flat_map(|a| a.holes.clone()).collect(),
                        params: fill.clone(),
                    },
                ))
            })
            .collect();
        if work.is_empty() {
            self.message = tr("Select stitch objects (from a machine file or a photo stitch) first.").into();
            return;
        }
        let new = self.doc.edit(tr("Recognize Outlines"), |d| {
            work.into_iter()
                .flat_map(|(id, k)| crate::actions::replace_with(d, id, vec![k]))
                .collect::<Vec<_>>()
        });
        self.message = crate::i18n::fill("{} stitch objects became fills.", &[&(new.len())]);
        self.selection.set_all(new);
    }

    /// Changes the selected embroidery objects into vectors (their outlines
    /// in the thread color). Linked objects change in place and stay
    /// linked. One undo step.
    pub fn convert_to_vectors(&mut self) {
        let Some(ids) = self.with_all_layers(self.sel()) else {
            return;
        };
        let design = self.doc.design();
        let color_of = |t| design.thread(t).map_or(Rgb(0, 0, 0), |t| t.color);
        let work: Vec<(ObjectId, Vec<ObjectKind>, Rgb)> = ids
            .into_iter()
            .filter_map(|id| design.object(id))
            .map(|o| {
                (
                    o.id,
                    emb_model::vector::object_vectors(o, &color_of),
                    color_of(o.thread),
                )
            })
            .filter(|w| !w.1.is_empty())
            .collect();
        if work.is_empty() {
            self.message = tr("Select embroidery objects first (not stitches from a machine file).").into();
            return;
        }
        let linked: Vec<ObjectId> = work.iter().map(|w| w.0).filter(|id| design.is_linked(*id)).collect();
        let new = self.doc.try_edit(tr("Convert to vector"), |d| {
            let gone = d.join_blends(&work.iter().map(|w| w.0).collect::<Vec<_>>());
            let mut new = Vec::new();
            for (id, k, color) in work.into_iter().filter(|w| !gone.contains(&w.0)) {
                if linked.contains(&id) {
                    d.convert_linked(id, None, &|k: &ObjectKind| to_vector(k, color))?;
                    new.push(id);
                } else {
                    new.extend(crate::actions::replace_with(d, id, k));
                }
            }
            Ok::<_, emb_model::ShapeError>(new)
        });
        let Ok(new) = new else {
            self.message =
                tr("The border of a border trace cannot change: unlink it first (Artwork > Combine Shapes > Unlink).")
                    .into();
            return;
        };
        self.selection.set_all(new);
    }

    /// Makes a running line along the middle of each selected satin column
    /// (and of each line that sews as a column), with the current line
    /// settings, in its thread and place. One undo step.
    pub fn convert_to_center_lines(&mut self) {
        let Some(ids) = self.with_all_layers(self.sel()) else {
            return;
        };
        let design = self.doc.design();
        let line = design.current.running.clone();
        let make = |k: &ObjectKind| emb_model::vector::center_line(k, &line);
        let work: Vec<(ObjectId, ObjectKind, bool)> = (ids.into_iter())
            .filter_map(|id| design.object(id))
            .filter_map(|o| Some((o.id, make(&o.kind)?, design.is_linked(o.id))))
            .collect();
        if work.is_empty() {
            self.message = tr("Select a satin column first.").into();
            return;
        }
        let new = self.doc.try_edit(tr("To Center Line"), |d| {
            let mut new = Vec::new();
            for (id, k, linked) in work {
                if linked {
                    d.convert_linked(id, None, &make)?;
                    new.push(id);
                } else {
                    new.extend(crate::actions::replace_with(d, id, vec![k]));
                }
            }
            Ok::<_, emb_model::ShapeError>(new)
        });
        match new {
            Ok(new) => {
                let new = self.doc.blend_news().now(&new);
                let n = new.len();
                self.selection.set_all(new);
                self.message = crate::i18n::fill("Made {} lines along the middle of columns.", &[&n]);
            }
            Err(_) => {
                self.message = tr(
                    "The border of a border trace cannot change: unlink it first (Artwork > Combine Shapes > Unlink).",
                )
                .into();
            }
        }
    }

    /// Runs a shaping command on the selection (one undo step) and selects
    /// the result. Nothing changes if the command cannot run.
    pub fn shape_selection(&mut self, op: emb_model::ShapeOp) {
        let ids = self.sel();
        let opts = self.shaping;
        let colors = self.doc.design().color_functions();
        // Try on a copy first, so a failed command makes no undo step.
        let new = match self.doc.try_edit(op.name(), |d| d.shape(&ids, op, opts)) {
            Ok(new) => new,
            Err(e) => {
                self.message = e.to_string();
                return;
            }
        };
        self.message = crate::i18n::fill("{}: {} objects.", &[&tr(op.name()), &(new.len())]);
        self.selection.set_all(new);
        self.tell_lost_functions(colors.saturating_sub(self.doc.design().color_functions()));
    }

    /// Asks for a file name and writes the object outlines: SVG, PDF, EPS,
    /// DXF or EMF, by the type of the file.
    pub fn export_outlines_dialog(&mut self) {
        if emb_render::svg::outlines(self.doc.design()).is_none() {
            self.message = tr("The design has no shapes to write.").into();
            return;
        }
        let name = crate::i18n::fill("{} outlines.svg", &[&self.doc.design().name]);
        let Some(p) = crate::dialog::FileDialog::new()
            .set_title(tr("Export Outlines"))
            .add_filter(tr("SVG vector file"), &["svg"])
            .add_filter(tr("PDF document"), &["pdf"])
            .add_filter(tr("EPS vector file"), &["eps"])
            .add_filter(tr("DXF drawing (lines only)"), &["dxf"])
            .add_filter(tr("EMF Windows metafile"), &["emf"])
            .set_directory(self.dialog_dir())
            .set_file_name(name)
            .save_file()
        else {
            return;
        };
        self.export_outlines_to(&p);
    }

    /// Writes the object outlines to `p`, in the form of its type (SVG if it
    /// has another one).
    pub fn export_outlines_to(&mut self, p: &std::path::Path) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
        let Some(bytes) = outlines_as(self.doc.design(), ext.as_deref().unwrap_or("svg")) else {
            self.message = tr("The design has no shapes to write.").into();
            return;
        };
        match emb_geom::file::write(p, bytes) {
            Ok(()) => self.message = crate::i18n::fill("Outlines written to {}", &[&(p.display())]),
            Err(e) => {
                self.notice = Some(Notice {
                    title: "Cannot write file".into(),
                    lines: vec![p.display().to_string(), e.to_string()],
                })
            }
        }
    }
}

/// The outlines of the objects as a file of the type `ext`. `None` if there
/// are none.
pub fn outlines_as(design: &emb_model::Design, ext: &str) -> Option<Vec<u8>> {
    match ext {
        "pdf" | "eps" | "dxf" | "emf" => emb_formats::artwork_out::write(ext, &emb_render::svg::outline_shapes(design)),
        _ => emb_render::svg::outlines(design).map(String::into_bytes),
    }
}

/// The thread of the design with the color nearest to `c`; a new thread
/// if none is near ([`emb_model::Design::nearest_thread`]).
pub(crate) fn nearest_thread(d: &mut emb_model::Design, c: Rgb) -> emb_model::ThreadId {
    d.nearest_thread(c)
}

/// The window of a Convert to Satin that runs: the progress and Stop. It
/// shows when the job takes more than [`JOB_WINDOW_AFTER_S`].
pub fn convert_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.poll_convert_job(false) {
        return;
    }
    let Some(job) = &mut st.convert_job else {
        return;
    };
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    let now = ctx.input(|i| i.time);
    if now < *job.window_from.get_or_insert(now + JOB_WINDOW_AFTER_S) {
        return;
    }
    let (done, total) = (job.done.load(Ordering::Relaxed), job.todo.len());
    let id = egui::Id::new("Convert to Satin");
    let mut stop = false;
    crate::dock::docked(
        crate::kit::Window::new(tr("Convert to Satin")).id(id),
        ctx,
        id,
        st.canvas_rect,
    )
    .resizable(false)
    .show(ctx, |ui| {
        ui.label(fill(
            "Making the columns: {} of {} objects",
            &[&done.min(total), &total],
        ));
        ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32));
        stop = ui
            .button(tr("Stop"))
            .on_hover_text(tr("Stop and keep the objects as they are."))
            .clicked();
    });
    if stop {
        job.stop();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn outlines_go_to_each_type_of_file() {
        let d = emb_cli::corpus::build("two-color-patch").unwrap();
        for (ext, start) in [
            ("svg", &b"<?xml"[..]),
            ("pdf", b"%PDF-"),
            ("eps", b"%!PS-Adobe"),
            ("dxf", b"0\n"),
            ("emf", &[1, 0, 0, 0]),
        ] {
            let bytes = super::outlines_as(&d, ext).unwrap();
            let head = String::from_utf8_lossy(&bytes[..20]);
            assert!(
                bytes.starts_with(start) || head.trim_start().starts_with('0'),
                "{ext}: {head}"
            );
            assert!(emb_formats::artwork::import_artwork(ext, &bytes, true).is_ok(), "{ext}");
            assert!(super::outlines_as(&emb_model::Design::new("x"), ext).is_none(), "{ext}");
        }
    }

    #[test]
    fn outlines_as_emf_read_back() {
        let d = emb_cli::corpus::build("two-color-patch").unwrap();
        let n = emb_render::svg::outline_shapes(&d).len();
        assert!(n > 0);
        let back = emb_formats::emf::import_emf(&super::outlines_as(&d, "emf").unwrap(), true).unwrap();
        assert_eq!(back.objects.len(), n, "{:?}", back.warnings);
    }

    use eframe::egui::{Modifiers, PointerButton};
    use emb_geom::Point;

    use super::*;
    use crate::draw::Tool;
    use crate::test_util::Harness;

    const LOGO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="40mm" viewBox="0 0 60 40">
        <path id="ring" fill="#c00000" fill-rule="evenodd" d="M0,0 H40 V40 H0 Z M10,10 H30 V30 H10 Z"/>
        <path id="line" fill="none" stroke="#0000c0" stroke-width="1" d="M45,0 L60,40"/></svg>"##;

    fn vectors(h: &Harness) -> Vec<ObjectId> {
        h.st.doc
            .design()
            .objects()
            .iter()
            .filter(|o| matches!(o.kind, ObjectKind::Vector { .. }))
            .map(|o| o.id)
            .collect()
    }

    #[test]
    fn import_as_vectors_then_convert_and_undo() {
        let mut h = Harness::empty();
        h.st.import_svg_as(LOGO, "logo.svg", ArtworkImport::Vectors);
        let ids = vectors(&h);
        assert_eq!(ids.len(), 2);
        assert!(h.st.doc.design().sewn_color_blocks().is_empty(), "artwork sews nothing");
        let start = h.st.doc.design().clone();
        // The ring to a fill with its hole, in the red thread.
        h.st.selection.set(ids[0]);
        h.st.convert_vectors(ConvertTo::Fill);
        let d = h.st.doc.design();
        let fill = d.object(h.st.selection.ids()[0]).unwrap();
        assert!(matches!(&fill.kind, ObjectKind::Fill { holes, .. } if holes.len() == 1));
        assert_eq!(d.thread(fill.thread).unwrap().color, Rgb(0xc0, 0, 0));
        assert_eq!(d.index_of(fill.id), Some(0), "in the place of the vector");
        // The line to a satin column, in the blue thread.
        h.st.selection.set(ids[1]);
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(!h.st.poll_convert_job(true));
        let d = h.st.doc.design();
        let col = d.object(h.st.selection.ids()[0]).unwrap();
        assert!(matches!(col.kind, ObjectKind::Satin { .. }));
        assert_eq!(d.thread(col.thread).unwrap().color, Rgb(0, 0, 0xc0));
        assert!(vectors(&h).is_empty());
        // And back: the fill becomes a vector again.
        h.st.selection.set(d.objects()[0].id);
        h.st.convert_to_vectors();
        assert_eq!(vectors(&h).len(), 1);
        for _ in 0..3 {
            h.st.undo();
        }
        assert!(h.st.doc.design().same_content(&start));
    }

    /// P34 Milestone 1: a straight gradient becomes a fill for each color.
    #[test]
    fn a_gradient_converts_to_a_group_of_fills() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40"><defs>
            <linearGradient id="a"><stop offset="0" stop-color="#e02020"/><stop offset="1" stop-color="#2040c0"/></linearGradient>
            <radialGradient id="b"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#208040"/></radialGradient></defs>
            <rect width="40" height="40" fill="url(#a)"/><circle cx="75" cy="20" r="20" fill="url(#b)"/></svg>"##;
        let mut h = Harness::empty();
        h.st.import_svg_as(svg, "a.svg", ArtworkImport::Vectors);
        let ids = vectors(&h);
        assert_eq!(ids.len(), 2);
        let start = h.st.doc.design().clone();
        h.st.selection.set_all(ids.clone());
        h.st.convert_vectors(ConvertTo::Fill);
        let d = h.st.doc.design();
        let fills: Vec<_> = (d.objects().iter())
            .filter(|o| matches!(o.kind, ObjectKind::Fill { .. }))
            .collect();
        assert_eq!(fills.len(), 3, "two colors, and one for the round gradient");
        assert!(fills[0].group.is_some() && fills[0].group == fills[1].group);
        assert_eq!(fills[2].group, None);
        assert_ne!(fills[0].thread, fills[1].thread);
        for f in &fills[..2] {
            let ObjectKind::Fill { params, .. } = &f.kind else {
                unreachable!()
            };
            assert!(matches!(params.pattern, emb_model::FillPattern::Gradient { .. }));
        }
        assert!(h.st.message.contains("one color"), "{}", h.st.message);
        assert_eq!(h.st.selection.len(), 3);
        h.st.doc.undo();
        assert!(h.st.doc.design().same_content(&start));
        // A satin has one color.
        h.st.selection.set(ids[0]);
        h.st.convert_vectors(ConvertTo::Outline);
        assert!(h.st.message.contains("one color"), "{}", h.st.message);
    }

    #[test]
    fn a_ring_fill_converts_to_a_ring_column_in_its_thread() {
        let mut h = Harness::empty();
        let (fill, line) = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            let square = |a: f64| Path::rect(emb_geom::BBox::new(Point::new(-a, -a), Point::new(a, a)));
            let fill = d.add_object(
                t,
                ObjectKind::Fill {
                    outer: square(20.0),
                    holes: vec![square(15.0)],
                    params: Default::default(),
                },
            );
            let line = d.add_object(
                t,
                ObjectKind::Running {
                    path: square(30.0),
                    params: Default::default(),
                },
            );
            (fill, line)
        });
        let s = crate::ribbon::SelInfo::of(&h.st);
        let to_satin = crate::ribbon::Cmd::Convert(ConvertTo::Satin);
        assert!(!h.st.can(to_satin, &s), "nothing selected");
        h.st.selection.set(fill);
        let s = crate::ribbon::SelInfo::of(&h.st);
        assert!(h.st.can(to_satin, &s));
        assert!(!h.st.can(crate::ribbon::Cmd::Convert(ConvertTo::Fill), &s));
        let steps = h.st.doc.undo_len();
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(!h.st.poll_convert_job(true));
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        let d = h.st.doc.design();
        let col = d.object(h.st.selection.ids()[0]).unwrap();
        assert!(matches!(&col.kind, ObjectKind::Satin { geometry, .. } if geometry.rail_b.is_closed()));
        assert_eq!(d.thread(col.thread).unwrap().color, Rgb(200, 0, 0));
        assert_eq!(d.index_of(col.id), Some(0), "in the place of the fill");
        // A line does not become a satin (its outline type does that).
        h.st.selection.set(line);
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(!h.st.poll_convert_job(true));
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        assert!(h.st.message.contains("Select vectors or fills"), "{}", h.st.message);
    }

    #[test]
    fn a_fill_of_more_strokes_converts_to_a_column_for_each_stroke() {
        // P24 Milestone 4: a T that one column does not sew well becomes a
        // column for each of its strokes, in its thread and its place, as
        // one undo step (it stayed a fill before).
        let mut h = Harness::empty();
        let t_shape = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            let points: Vec<Point> = [
                (0.0, 0.0),
                (24.0, 0.0),
                (24.0, 4.0),
                (14.0, 4.0),
                (14.0, 24.0),
                (10.0, 24.0),
                (10.0, 4.0),
                (0.0, 4.0),
            ]
            .iter()
            .map(|&(x, y)| Point::new(x, y))
            .collect();
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::polygon(&points),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            )
        });
        let start = h.st.doc.design().clone();
        h.st.selection.set(t_shape);
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(!h.st.poll_convert_job(true));
        let d = h.st.doc.design();
        let made = h.st.selection.ids();
        let columns = made
            .iter()
            .filter(|id| matches!(d.object(**id).map(|o| &o.kind), Some(ObjectKind::Satin { .. })))
            .count();
        assert!(columns >= 2, "{columns} columns: {}", h.st.message);
        assert!(
            made.iter()
                .all(|id| d.thread(d.object(*id).unwrap().thread).unwrap().color == Rgb(200, 0, 0))
        );
        assert!(
            !d.objects().iter().any(|o| matches!(o.kind, ObjectKind::Fill { .. })),
            "the fill is replaced"
        );
        h.st.undo();
        assert!(h.st.doc.design().same_content(&start));
    }

    /// Convert to Satin runs on a thread (the audit of P24): Stop leaves the
    /// objects as they are, a second Convert waits for the first, and a
    /// result for objects that changed meanwhile is not used.
    #[test]
    fn convert_to_satin_runs_on_a_thread_and_stops() {
        let mut h = Harness::empty();
        // 30 shapes of a T: each one becomes the columns of its strokes.
        let ts = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            (0..30)
                .map(|i| {
                    let x = f64::from(i % 6) * 30.0;
                    let y = f64::from(i / 6) * 30.0;
                    let points: Vec<Point> = [
                        (0.0, 0.0),
                        (24.0, 0.0),
                        (24.0, 4.0),
                        (14.0, 4.0),
                        (14.0, 24.0),
                        (10.0, 24.0),
                        (10.0, 4.0),
                        (0.0, 4.0),
                    ]
                    .iter()
                    .map(|&(px, py)| Point::new(x + px, y + py))
                    .collect();
                    d.add_object(
                        t,
                        ObjectKind::Fill {
                            outer: Path::polygon(&points),
                            holes: Vec::new(),
                            params: Default::default(),
                        },
                    )
                })
                .collect::<Vec<_>>()
        });
        let start = h.st.doc.design().clone();
        let steps = h.st.doc.undo_len();
        h.st.selection.set_all(ts.clone());
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(h.st.convert_job.is_some());
        let s = crate::ribbon::SelInfo::of(&h.st);
        assert!(
            !h.st.can(crate::ribbon::Cmd::Convert(ConvertTo::Satin), &s),
            "one at a time"
        );
        h.st.convert_job.as_ref().unwrap().stop();
        assert!(!h.st.poll_convert_job(true));
        assert!(h.st.convert_job.is_none());
        assert!(h.st.message.contains("stopped"), "{}", h.st.message);
        assert!(h.st.doc.design().same_content(&start));
        assert_eq!(h.st.doc.undo_len(), steps, "no undo step");
        // A change of the objects while it runs: the result is not used.
        h.st.convert_vectors(ConvertTo::Satin);
        h.st.doc.edit("Move", |d| {
            d.transform_objects(&ts[..1], &emb_geom::Transform::translate(1.0, 0.0))
        });
        let moved = h.st.doc.design().clone();
        assert!(!h.st.poll_convert_job(true));
        assert!(h.st.message.contains("changed"), "{}", h.st.message);
        assert!(h.st.doc.design().same_content(&moved));
        // With no change, it ends as one undo step.
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(!h.st.poll_convert_job(true));
        let d = h.st.doc.design();
        assert!(!d.objects().iter().any(|o| matches!(o.kind, ObjectKind::Fill { .. })));
        assert_eq!(h.st.doc.undo_len(), steps + 2, "the move and the convert");

        // The audit of 2026-12-11. A window that previews its result as one
        // merged step (Quicker to Sew): the result waits until the window
        // closes, so its Cancel takes back only its own step.
        h.st.undo();
        h.st.selection.set_all(ts.clone());
        h.st.convert_vectors(ConvertTo::Satin);
        h.st.open_quicker();
        assert!(h.st.previewing());
        let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        while std::time::Instant::now() < until {
            assert!(h.st.poll_convert_job(false), "the result waits");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let d = h.st.quicker_dialog.take().unwrap();
        h.st.close_quicker(d, false);
        assert!(!h.st.poll_convert_job(true));
        let d = h.st.doc.design();
        assert!(!d.objects().iter().any(|o| matches!(o.kind, ObjectKind::Fill { .. })));
        assert!(h.st.doc.undo_label().is_some_and(|l| l.starts_with("Convert to")));

        // Each design tab keeps its job: another tab can convert.
        h.st.undo();
        h.st.selection.set_all(ts.clone());
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(h.st.convert_job.is_some());
        let tab = h.st.active_tab;
        h.st.open_tab();
        assert!(h.st.convert_job.is_none(), "the new tab has no job");
        h.st.switch_tab(tab);
        assert!(h.st.convert_job.is_some());
        assert!(!h.st.poll_convert_job(true));
        let d = h.st.doc.design();
        assert!(!d.objects().iter().any(|o| matches!(o.kind, ObjectKind::Fill { .. })));
    }

    /// The audit of P24: a linked piece in the selection converts one object
    /// for one and keeps its link; the other objects get their columns (the
    /// whole command stopped before).
    #[test]
    fn a_linked_piece_converts_one_for_one_with_the_others() {
        let mut h = Harness::empty();
        let t: Vec<Point> = [
            (0.0, 0.0),
            (24.0, 0.0),
            (24.0, 4.0),
            (14.0, 4.0),
            (14.0, 24.0),
            (10.0, 24.0),
            (10.0, 4.0),
            (0.0, 4.0),
        ]
        .iter()
        .map(|&(x, y)| Point::new(x, y))
        .collect();
        let (piece, other) = h.st.doc.edit("Add", |d| {
            let red = d.add_thread("Red", Rgb(200, 0, 0));
            let vector = |pts: &[Point]| ObjectKind::Vector {
                path: Path::polygon(pts),
                style: emb_model::VectorStyle::filled(Rgb(200, 0, 0)),
            };
            let back = d.add_object(red, vector(&t));
            let square: Vec<Point> = [(20.0, -2.0), (26.0, -2.0), (26.0, 2.0), (20.0, 2.0)]
                .iter()
                .map(|&(x, y)| Point::new(x, y))
                .collect();
            let front = d.add_object(red, vector(&square));
            let options = emb_model::ShapeOptions {
                linked: true,
                ..Default::default()
            };
            let new = d.shape(&[back, front], emb_model::ShapeOp::Flatten, options).unwrap();
            let moved: Vec<Point> = t.iter().map(|&q| q + Point::new(60.0, 0.0)).collect();
            (new[0], d.add_object(red, vector(&moved)))
        });
        assert!(h.st.doc.design().is_linked(piece));
        h.st.selection.set_all(vec![piece, other]);
        h.st.convert_vectors(ConvertTo::Satin);
        assert!(!h.st.poll_convert_job(true));
        let d = h.st.doc.design();
        assert!(d.is_linked(piece), "{}", h.st.message);
        assert!(
            !matches!(d.object(piece).unwrap().kind, ObjectKind::Vector { .. }),
            "the piece converts"
        );
        let columns = d
            .objects()
            .iter()
            .filter(|o| {
                matches!(o.kind, ObjectKind::Satin { .. }) && o.kind.control_bbox().is_some_and(|b| b.min.x > 50.0)
            })
            .count();
        assert!(columns >= 2, "{columns} columns: {}", h.st.message);
    }

    #[test]
    fn draw_artwork_makes_vectors() {
        let mut h = Harness::empty();
        h.st.draw_vectors = true;
        h.st.set_tool(Tool::Rectangle);
        let (a, b) = (h.screen(Point::new(-10.0, -10.0)), h.screen(Point::new(10.0, 10.0)));
        h.drag(PointerButton::Primary, a, b, Modifiers::NONE);
        let ids = vectors(&h);
        assert_eq!(ids.len(), 1);
        let d = h.st.doc.design();
        let Some(ObjectKind::Vector { style, .. }) = d.object(ids[0]).map(|o| &o.kind) else {
            panic!("not a vector")
        };
        assert!(style.fill.is_some());
        // Convert works on the shape that was drawn.
        h.st.convert_vectors(ConvertTo::Outline);
        assert!(matches!(
            h.st.doc.design().objects()[0].kind,
            ObjectKind::Running { .. }
        ));
    }

    #[test]
    fn shaping_is_one_undo_step_and_a_failure_makes_none() {
        let mut h = Harness::empty();
        let a = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Red", Rgb(200, 0, 0));
            let sq = |x: f64| ObjectKind::Fill {
                outer: Path::rect(emb_geom::BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0))),
                holes: Vec::new(),
                params: Default::default(),
            };
            vec![
                d.add_object(t, sq(0.0)),
                d.add_object(t, sq(10.0)),
                d.add_object(t, sq(100.0)),
            ]
        });
        let start = h.st.doc.design().clone();
        let steps = h.st.doc.undo_len();
        // The far square does not touch the others: nothing is left.
        h.st.selection.set_all([a[0], a[2]]);
        h.st.shape_selection(emb_model::ShapeOp::Intersect);
        assert_eq!(h.st.doc.undo_len(), steps);
        assert!(h.st.message.contains("Nothing is left"), "{}", h.st.message);
        h.st.selection.set_all([a[0], a[1]]);
        h.st.shape_selection(emb_model::ShapeOp::Weld);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        assert_eq!(h.st.doc.design().objects().len(), 2);
        assert_eq!(h.st.selection.len(), 1);
        h.st.undo();
        assert!(h.st.doc.design().same_content(&start));
    }

    #[test]
    fn convert_needs_objects_of_another_kind() {
        let mut h = Harness::new();
        // Fills do not convert to fills.
        let fills: Vec<ObjectId> =
            h.st.doc
                .design()
                .objects()
                .iter()
                .filter(|o| matches!(o.kind, ObjectKind::Fill { .. }))
                .map(|o| o.id)
                .collect();
        assert!(!fills.is_empty());
        h.st.selection.set_all(fills);
        let n = h.st.doc.undo_len();
        h.st.convert_vectors(ConvertTo::Fill);
        assert_eq!(h.st.doc.undo_len(), n);
        assert!(!h.st.message.is_empty());
    }
}

#[cfg(test)]
mod timing {
    use eframe::egui::{Event, Modifiers, PointerButton};
    use emb_geom::Point;

    use super::*;
    use crate::test_util::Harness;

    /// An SVG like a logo: a large curved shape behind, 36 circles in front.
    fn logo() -> Vec<u8> {
        let mut circles = String::new();
        for i in 0..6 {
            for j in 0..6 {
                let (cx, cy) = (20.0 + 12.0 * f64::from(i), 20.0 + 12.0 * f64::from(j));
                circles.push_str(&format!("M{},{} a5,5 0 1,0 10,0 a5,5 0 1,0 -10,0 Z ", cx - 5.0, cy));
            }
        }
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
            <path fill="#2040a0" d="M5,50 C5,10 95,10 95,50 C95,90 5,90 5,50 Z"/>
            <path fill="#e0a020" d="{circles}"/></svg>"##
        )
        .into_bytes()
    }

    #[test]
    #[ignore]
    fn linked_drag_timing() {
        let mut h = Harness::empty();
        h.st.import_svg_as(&logo(), "logo.svg", ArtworkImport::Vectors);
        h.st.select_all();
        h.st.convert_vectors(ConvertTo::Fill);
        h.st.select_all();
        h.st.shape_selection(emb_model::ShapeOp::Flatten);
        let top = h.st.doc.design().objects()[1].id;
        h.st.selection.set(top);
        h.st.show_plan = true;
        let c = h.st.doc.design().bbox_of(&[top]).unwrap().center();
        let from = h.screen(c);
        h.frame(vec![Event::PointerMoved(from)]);
        h.frame(vec![Event::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        for i in 1..=5 {
            let t0 = crate::clock::Instant::now();
            h.frame(vec![Event::PointerMoved(
                from + eframe::egui::vec2(2.0 * i as f32, 0.0),
            )]);
            let frame = t0.elapsed();
            // The parts of the frame: the cut again, and the stitch plan.
            let d = h.st.doc.design().clone();
            let t1 = crate::clock::Instant::now();
            let mut d2 = d.clone();
            d2.linked_objects_moved(&[top], &emb_geom::Transform::translate(0.1, 0.0));
            let cut = t1.elapsed();
            let t2 = crate::clock::Instant::now();
            let _ = emb_stitch::build_plan(&d2, &Default::default(), &mut Default::default());
            let plan = t2.elapsed();
            println!("frame {i}: {frame:?} (cut {cut:?}, plan from scratch {plan:?})");
            if i == 5 {
                for o in d2.objects() {
                    let t3 = crate::clock::Instant::now();
                    let st = emb_stitch::stitch_object(o, Point::ZERO);
                    println!(
                        "  object {:?} {}: {:?}, {} runs",
                        o.id,
                        o.type_name(),
                        t3.elapsed(),
                        st.map_or(0, |s| s.runs.len())
                    );
                }
            }
        }
        let _ = Point::ZERO;
    }
}
