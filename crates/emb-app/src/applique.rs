//! Appliqué in the app: the properties section, Convert to appliqué,
//! Combine appliqué and the fabric display. See `docs/design/p3-plan.md`
//! (Milestone 7) and `emb_model::applique`.

use crate::workspace::Length;
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke};
use emb_geom::{Point, Transform};
use emb_model::{AppliqueParams, AppliquePiece, Cover, MergeKey, ObjectId, ObjectKind, TackDown, outline_edges};

use crate::app::AppState;
use crate::canvas::{CanvasView, color32};
use crate::i18n::tr;
use crate::words;

use emb_model::DEFAULT_FABRIC_COLOR as DEFAULT_FABRIC;

impl AppState {
    /// Changes the selected fills and closed vectors into appliqué objects
    /// (the outline and the holes stay), with the current appliqué
    /// properties. A linked object stays linked (`Design::convert_linked`).
    pub fn convert_to_applique(&mut self) {
        let d = self.doc.design();
        let params = d.current.applique.clone();
        let current = d.current.clone();
        let to_applique = move |k: &ObjectKind| -> Option<ObjectKind> {
            let fill = match k {
                ObjectKind::Vector { path, .. } => {
                    emb_model::vector::from_vector(path, emb_model::ConvertTo::Fill, &current, 0.0)
                        .into_iter()
                        .next()?
                }
                other => other.clone(),
            };
            let ObjectKind::Fill { outer, holes, .. } = fill else {
                return None;
            };
            let pieces = outer
                .subpaths()
                .into_iter()
                .enumerate()
                .map(|(i, o)| AppliquePiece::new(o, if i == 0 { holes.clone() } else { Vec::new() }))
                .collect();
            Some(ObjectKind::Applique {
                pieces,
                params: params.clone(),
            })
        };
        let ids: Vec<ObjectId> = self
            .selection
            .in_sew_order(d)
            .into_iter()
            .filter(|id| d.object(*id).and_then(|o| to_applique(&o.kind)).is_some())
            .collect();
        if ids.is_empty() {
            self.message = tr("Select a fill or a closed vector to change into appliqué.").into();
            return;
        }
        self.doc.edit(tr("Convert to appliqué"), |d| {
            for id in ids.iter().copied() {
                if d.is_linked(id) {
                    let _ = d.convert_linked(id, None, &to_applique);
                } else if let Some(o) = d.object_mut(id)
                    && let Some(k) = to_applique(&o.kind)
                {
                    o.kind = k;
                }
            }
        });
        let n = self.doc.blend_news().now(&ids).len();
        self.message = crate::i18n::fill(
            "{} objects are appliqué now. Set the fabric color in Object Properties.",
            &[&n],
        );
    }

    /// Makes one appliqué object of the selection (`Design::applique_from`,
    /// ADR 0087): the areas become one fabric, and a selected border that
    /// covers an edge is the cover of that edge.
    pub fn applique_from_selection(&mut self) {
        let ids = self.selection.in_sew_order(self.doc.design());
        let params = self.doc.design().current.applique.clone();
        match self
            .doc
            .try_edit(tr("Appliqué from Selection"), |d| d.applique_from(&ids, &params))
        {
            Ok(id) => {
                self.selection.set(id);
                let (own_cover, open) = match self.doc.design().object(id).map(|o| &o.kind) {
                    Some(ObjectKind::Applique { pieces, params }) => {
                        (params.cover, pieces.iter().any(|pc| !pc.open_edges.is_empty()))
                    }
                    _ => (true, false),
                };
                self.message = match (own_cover, open) {
                    (false, _) => tr("Appliqué made. The selected border is its cover, and sews after it."),
                    (true, true) => {
                        tr("Appliqué made. The selected border covers some edges; the other edges get a cover.")
                    }
                    _ => tr("Appliqué made. Back to Original puts the objects back."),
                }
                .into();
            }
            Err(e) => self.message = e.to_string(),
        }
    }

    /// Puts back the objects that the selected appliqué replaced.
    pub fn applique_back_to_original(&mut self) {
        let d = self.doc.design();
        let Some(id) = self
            .selection
            .in_sew_order(d)
            .into_iter()
            .find(|id| d.applique_origin(*id).is_some())
        else {
            self.message = tr("Select an appliqué object made with Appliqué from Selection.").into();
            return;
        };
        let at = d.index_of(id).unwrap_or(0);
        let n = d.applique_origin(id).map_or(0, |o| o.originals.len());
        self.doc.edit(tr("Back to Original"), |d| d.back_to_original(id));
        let d = self.doc.design();
        let back: Vec<ObjectId> = d.objects().iter().skip(at).take(n).map(|o| o.id).collect();
        self.selection.set_all(back);
        self.message = crate::i18n::fill("{} objects are back in place of the appliqué.", &[&n]);
    }

    /// Joins the selected appliqué objects into one, at the place of the
    /// first in sew order: all placement lines sew first, then all
    /// tack-downs, then all covers, with one stop for each step.
    pub fn combine_applique(&mut self) {
        let d = self.doc.design();
        let objs: Vec<_> = self
            .selection
            .in_sew_order(d)
            .into_iter()
            .filter_map(|id| d.object(id).cloned())
            .filter(|o| matches!(o.kind, ObjectKind::Applique { .. }))
            .collect();
        if objs.len() < 2 {
            self.message = tr("Select two or more appliqué objects to combine.").into();
            return;
        }
        let first = objs[0].id;
        let colors = objs.iter().any(|o| o.thread != objs[0].thread);
        let pieces: Vec<AppliquePiece> = (objs.iter())
            .flat_map(|o| emb_model::applique_pieces::pieces_with_fabric_of(o, &objs[0]))
            .collect();
        let others: Vec<ObjectId> = objs[1..].iter().map(|o| o.id).collect();
        let n = pieces.len();
        let lost = self.doc.edit(tr("Combine Appliqué"), |d| {
            let lost = d.join_functions(first, &others);
            if let Some(ObjectKind::Applique { pieces: p, .. }) = d.object_mut(first).map(|o| &mut o.kind) {
                *p = pieces;
            }
            for id in &others {
                d.remove_object(*id);
            }
            lost
        });
        self.selection.set(first);
        self.message = if colors {
            crate::i18n::fill(
                "{} pieces in one appliqué object. It sews in the thread of the first object.",
                &[&n],
            )
        } else {
            crate::i18n::fill(
                "{} pieces in one appliqué object: each step sews for all pieces, with one stop.",
                &[&n],
            )
        };
        self.tell_lost_functions(lost);
    }
}

/// The area of a click of Fill with Fabric, which a thread looks for.
pub struct FabricJob {
    /// The state of the design of the click (`Document::state_id`).
    state: u64,
    new_object: bool,
    result: std::sync::mpsc::Receiver<Option<AppliquePiece>>,
}

/// A click of Fill with Fabric waits this long for its area. Then the program
/// goes on, and the piece comes when the area is found.
const FABRIC_WAIT: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 60_000 } else { 100 });

impl AppState {
    /// Fill with Fabric: the area round `p` that lines enclose becomes a
    /// piece of the selected appliqué, or of a new one (ADR 0305).
    pub fn fabric_fill(&mut self, p: Point, new_object: bool) {
        self.start_fabric_fill(p, new_object, FABRIC_WAIT);
    }

    fn start_fabric_fill(&mut self, p: Point, new_object: bool, wait: std::time::Duration) {
        // (One at a time: a second click waits for nothing.)
        if self.fabric_job.is_some() {
            return;
        }
        let lines = self.border_lines(None);
        let (tx, result) = std::sync::mpsc::channel();
        let work = move || {
            let _ = tx.send(emb_model::applique_pieces::enclosed_piece(&lines, p));
        };
        // (A browser has no threads.)
        if cfg!(target_arch = "wasm32") {
            work();
        } else if let Err(e) = std::thread::Builder::new()
            .name("fabric-fill".into())
            .stack_size(crate::resources::JOB_STACK)
            .spawn(work)
        {
            self.message = e.to_string();
            return;
        }
        let done = crate::background::receive(&result, wait);
        match done {
            Ok(piece) => self.put_fabric(piece, new_object),
            Err(_) => {
                self.message = tr("Looking for the lines round this place…").into();
                self.fabric_job = Some(FabricJob {
                    state: self.doc.state_id(),
                    new_object,
                    result,
                });
            }
        }
    }

    /// Takes the area of Fill with Fabric when its thread has it. A change of
    /// the design since the click ends the job.
    pub fn poll_fabric_fill(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.fabric_job else { return };
        let done = job.result.try_recv();
        if matches!(done, Err(std::sync::mpsc::TryRecvError::Empty)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let (same, new_object) = (job.state == self.doc.state_id(), job.new_object);
        self.fabric_job = None;
        match done {
            Ok(piece) if same => self.put_fabric(piece, new_object),
            _ => self.message = tr("The design changed. Click the area again.").into(),
        }
    }

    fn put_fabric(&mut self, piece: Option<AppliquePiece>, new_object: bool) {
        let Some(mut piece) = piece else {
            self.message = tr(
                "Click inside an area that lines close all round. Gaps of 0.8 mm or less close; Close Gaps \
                 closes larger ones.",
            )
            .into();
            return;
        };
        let d = self.doc.design();
        let host = self
            .sel()
            .first()
            .copied()
            .filter(|_| !new_object && self.sel().len() == 1);
        let host = host.filter(|id| {
            d.object(*id).is_some_and(|o| {
                !o.locked && self.view_filter.shows(o) && matches!(o.kind, ObjectKind::Applique { .. })
            })
        });
        if host.is_some_and(|id| self.refuse_linked(&[id])) {
            return;
        }
        let d = self.doc.design();
        if let Some(ObjectKind::Applique { pieces, .. }) = host.and_then(|id| d.object(id)).map(|o| &o.kind) {
            let same = |q: &AppliquePiece| {
                let near = |a: Point, b: Point| a.distance(b) < 1.0;
                match (q.outer.control_bbox(), piece.outer.control_bbox()) {
                    (Some(a), Some(b)) => near(a.min, b.min) && near(a.max, b.max),
                    _ => false,
                }
            };
            if pieces
                .iter()
                .any(|q| same(q) && q.middle().distance(piece.middle()) < 1.0)
            {
                self.message = tr("This area has a piece of the selected appliqué already.").into();
                return;
            }
            // The fabric of the object, if it has one for all its pieces.
            if let Some(q) = pieces.first()
                && pieces.iter().all(|o| (o.picture, o.fabric) == (q.picture, q.fabric))
            {
                (piece.picture, piece.fabric) = (q.picture, q.fabric);
            }
        }
        // The fabric sews before what is in the area and on its edge, which
        // stay on it.
        let at = first_on(self.doc.design(), &piece, host);
        let mut new = self.doc.design().clone();
        let params = match host.and_then(|id| new.object(id)).map(|o| &o.kind) {
            Some(ObjectKind::Applique { params, .. }) => params.clone(),
            _ => new.current.applique.clone(),
        };
        if let Some(id) = host
            && let Some(n) = new.add_applique_piece(id, piece.clone(), at)
        {
            self.doc.edit(tr("Fill with Fabric"), |d| *d = new);
            self.message = crate::i18n::fill(
                "Piece {} of the appliqué added. Click the next area, or press Esc.",
                &[&n],
            );
            return;
        }
        let current = host
            .and_then(|id| new.object(id))
            .map(|o| o.thread)
            .or(self.current_thread);
        let id = self.doc.edit(tr("Fill with Fabric"), |d| {
            let t = crate::draw::thread_for_new(d, current);
            d.insert_object(
                at,
                t,
                ObjectKind::Applique {
                    pieces: vec![piece],
                    params,
                },
            )
        });
        self.current_thread = self.doc.design().object(id).map(|o| o.thread);
        self.selection.set(id);
        if host.is_some() {
            self.message = tr(
                "An object in this area sews before the selected appliqué: the piece is a new appliqué under it, \
                 with its own stops.",
            )
            .into();
            return;
        }
        self.message =
            tr("Appliqué added. Each click in another area adds a piece to it. Shift+click starts a new one.").into();
    }

    /// Merge Fabric Pieces: see `emb_model::applique_pieces::merged_pieces`.
    pub fn merge_fabric_pieces(&mut self) {
        let d = self.doc.design();
        let ids: Vec<ObjectId> = self
            .selection
            .in_sew_order(d)
            .into_iter()
            .filter(|id| {
                d.object(*id).is_some_and(|o| {
                    !o.locked && self.view_filter.shows(o) && matches!(o.kind, ObjectKind::Applique { .. })
                })
            })
            .collect();
        if ids.is_empty() {
            self.message = tr("Select an appliqué with two or more pieces, or more than one appliqué.").into();
            return;
        }
        if self.refuse_linked(&ids) {
            return;
        }
        let mut new = self.doc.design().clone();
        let threads: Vec<_> = (ids.iter())
            .filter_map(|id| Some((*id, new.object(*id)?.thread)))
            .collect();
        let covered = new.together(&ids).left.len();
        let Some((id, n, lost)) = new.merge_applique_pieces(&ids) else {
            if covered > 0 {
                self.message = crate::branching::covered_text().into();
                return;
            }
            self.message = tr("No pieces of one layer touch: there is nothing to merge.").into();
            return;
        };
        self.doc.edit(tr("Merge Fabric Pieces"), |d| *d = new);
        self.selection.set(id);
        self.message = crate::i18n::fill("Pieces of the appliqué now: {}.", &[&n]);
        let d = self.doc.design();
        let thread = d.object(id).map(|o| o.thread);
        if (threads.iter()).any(|(o, t)| d.object(*o).is_none() && Some(*t) != thread) {
            self.message += &format!(" {}", tr("All of it sews in the thread of the first object."));
        }
        self.tell_lost_functions(lost);
        self.tell_not_joined(covered);
    }
}

/// The place in the sew order of the first object with stitches on the edge
/// of `piece` or in it (not `host`); the end of the list if there is none.
/// An object that sews inside another one counts at the place of that one.
fn first_on(d: &emb_model::Design, piece: &AppliquePiece, host: Option<ObjectId>) -> usize {
    let end = d.objects().len();
    let rings: Vec<_> = piece.outer.flatten(0.05).into_iter().map(|l| l.points).collect();
    let Some(ring) = rings.first() else { return end };
    let area = emb_geom::region::Region::new(ring.clone(), Vec::new());
    let near = |p: Point| {
        area.contains(p) || (0..ring.len()).any(|i| p.distance_to_segment(ring[i], ring[(i + 1) % ring.len()]) < 0.5)
    };
    let on = |o: &emb_model::DesignObject| {
        if Some(o.id) == host || !o.kind.sews() {
            return false;
        }
        // Cross stitch has no lines: the middle of its box.
        if o.kind.paths().next().is_none() {
            return o.kind.control_bbox().is_some_and(|b| near(b.center()));
        }
        o.kind.paths().flat_map(|p| p.flatten(0.1)).any(|l| {
            l.segments().any(|(a, b)| {
                // (A long line has points on the edge between its ends.)
                let n = ((a.distance(b) / 2.0).ceil() as usize).clamp(1, 500);
                (0..=n).any(|k| near(a.lerp(b, k as f64 / n as f64)))
            })
        })
    };
    let inside = d.inserted();
    let place = |id: ObjectId| {
        let mut top = id;
        while let Some(i) = inside.get(&top) {
            top = i.host;
        }
        d.index_of(top)
    };
    (d.objects().iter())
        .filter(|o| on(o))
        .filter_map(|o| place(o.id))
        .min()
        .unwrap_or(end)
}

/// A plain-language word for a value, and the help text of the setting.
pub(crate) type Word = (fn(f64) -> &'static str, &'static str);

/// The steps of an appliqué, its cover and its fabric: of an appliqué object,
/// and of the letters of an appliqué font (P32, ADR 0340), with the pieces
/// `pieces`. Returns `true` while a slider is dragged.
pub fn steps_ui(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    pieces: &[AppliquePiece],
    p: &mut AppliqueParams,
) -> bool {
    let mut drag = false;
    let mut slider =
        |ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, word: Option<Word>| {
            // Wrapped: the word after the slider can be long in a translation.
            ui.horizontal_wrapped(|ui| {
                let l = crate::kit::field(ui, label);
                if let Some((_, help)) = word {
                    l.on_hover_text(help);
                }
                let r = ui.add(
                    crate::workspace::slider(v, range)
                        .clamping(egui::SliderClamping::Edits)
                        .length_decimals(2),
                );
                if let Some((w, _)) = word
                    && !w(*v).is_empty()
                {
                    crate::words::after_slider(ui, &r, w(*v));
                }
                drag |= crate::number_field::dragging(&r);
            });
        };
    ui.strong(tr("Steps"));
    ui.checkbox(&mut p.placement, tr("1. Placement line, then stop"))
        .on_hover_text(tr(
            "A line that shows where to put the fabric. The machine stops after it.",
        ));
    if p.placement {
        slider(
            ui,
            tr("Placement line outside"),
            &mut p.placement_outside_mm,
            -3.0..=5.0,
            Some((
                |_| "",
                tr(
                    "How far the placement line is outside the outline: 0 is on it. More, and you see the line round \
                    the fabric piece that you put on.",
                ),
            )),
        );
    }
    let mut cut = p.cut_line.is_some();
    if ui
        .checkbox(&mut cut, tr("Cutting line, then stop"))
        .on_hover_text(tr(
            "A line on the fabric, before the tack-down. The machine stops after it: cut the fabric along the line. \
             Then the tack-down holds the cut edge.",
        ))
        .changed()
    {
        p.cut_line = cut.then(emb_model::CutLine::default);
        // The stop to cut is after this line.
        p.trim_stop |= cut;
    }
    if let Some(c) = &mut p.cut_line {
        slider(
            ui,
            tr("Cutting line outside"),
            &mut c.outside_mm,
            -3.0..=5.0,
            Some((
                |_| "",
                tr("How far the cutting line is outside the outline: 0 is on it."),
            )),
        );
    }
    if no_room_for_line(ui, st, id, pieces, p) {
        ui.weak(tr(
            "A small piece, a narrow part or a hole has no room for its placement or cutting line: that line is \
             left out.",
        ));
    }
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("2. Tack-down"));
        egui::ComboBox::from_id_salt("tack_down")
            .selected_text(tack_name(p.tack_down))
            .show_ui(ui, |ui| {
                for t in [TackDown::Run, TackDown::Zigzag, TackDown::None] {
                    ui.selectable_value(&mut p.tack_down, t, tack_name(t));
                }
            })
            .response
            .on_hover_text(tr(
                "Stitches that hold the fabric. A zigzag holds fabric that frays better.",
            ));
    });
    if p.tack_down != TackDown::None {
        slider(ui, tr("Inside the outline"), &mut p.tack_inset_mm, 0.0..=3.0, None);
    }
    if p.tack_down == TackDown::Zigzag {
        slider(ui, tr("Zigzag width"), &mut p.tack_width_mm, 0.5..=3.0, None);
        slider(
            ui,
            tr("Zigzag spacing"),
            &mut p.tack_spacing_mm,
            0.5..=4.0,
            Some((words::density, tr(words::DENSITY_HELP))),
        );
    }
    ui.checkbox(&mut p.trim_stop, tr("Stop to cut the fabric"))
        .on_hover_text(tr(
            "The machine stops after the tack-down (or after the cutting line), so you can cut away the fabric outside it.",
        ));
    ui.checkbox(&mut p.frame_out, tr("Frame out at the stops"))
        .on_hover_text(tr(
            "Before each stop, the machine cuts the thread and moves the frame out to you, so that you can put the \
             fabric on or cut it. Then it goes back to the exact place.",
        ));
    if p.frame_out {
        frame_place_ui(ui, st);
    }
    ui.horizontal(|ui| {
        ui.checkbox(&mut p.cover, tr("3. Cover"))
            .on_hover_text(tr("Stitches over the cut edge of the fabric."));
        if p.cover {
            let now = p.cover_kind();
            egui::ComboBox::from_id_salt("applique_cover")
                .selected_text(tr(now.name()))
                .show_ui(ui, |ui| {
                    for k in Cover::ALL {
                        let r = ui.selectable_label(k == now, tr(k.name()));
                        if r.on_hover_text(cover_help(k)).clicked() {
                            set_cover(p, k);
                        }
                    }
                })
                .response
                .on_hover_text(cover_help(now));
        }
    });
    if p.cover {
        let kind = p.cover_kind();
        let edge = p.cover_edge.is_some();
        let width = if edge { tr("Prong length") } else { tr("Cover width") };
        slider(ui, width, &mut p.cover_width_mm, 1.0..=8.0, None);
        slider(ui, tr("Outside the outline"), &mut p.cover_outside_mm, 0.0..=3.0, None);
        if edge {
            slider(
                ui,
                tr("Prong spacing"),
                &mut p.cover_prong_mm,
                1.0..=8.0,
                Some((
                    words::open_spacing,
                    tr("The distance from one stitch into the fabric to the next."),
                )),
            );
        } else {
            let open = kind == Cover::Zigzag;
            slider(
                ui,
                tr("Density"),
                &mut p.cover_satin.spacing_mm,
                if open { 0.4..=4.0 } else { 0.2..=1.0 },
                Some((
                    if open { words::open_spacing } else { words::density },
                    tr(words::DENSITY_HELP),
                )),
            );
            slider(
                ui,
                tr("Pull compensation"),
                &mut p.cover_satin.pull_compensation_mm,
                0.0..=1.0,
                Some((words::pull, tr(words::PULL_HELP))),
            );
        }
        if !edge {
            ui.checkbox(&mut p.cover_corners, tr("Turn at the corners"))
                .on_hover_text(tr(
                    "The stitches go straight across the edge and turn into each corner. Off: they lean along the \
                     sides of a sharp corner.",
                ));
        }
        if let emb_model::ColumnPattern::Raised { layers } = &mut p.cover_satin.pattern
            && !edge
        {
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Layers of satin"));
                let mut n = *layers;
                if ui
                    .add(
                        crate::workspace::drag(&mut n)
                            .range(2..=5)
                            .clamp_existing_to_range(false),
                    )
                    .changed()
                {
                    *layers = n;
                }
            });
        }
    }
    // A picture of the fabric takes the place of the color.
    if pieces.iter().any(|pc| pc.picture.is_none()) {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Fabric color"))
                .on_hover_text(tr("The color of the appliqué fabric, for the display."));
            let mut c = p.fabric.unwrap_or(DEFAULT_FABRIC);
            if crate::color_pick::button(ui, &mut c).changed() {
                p.fabric = Some(c);
            }
            if p.fabric.is_some() && ui.small_button(tr("None")).clicked() {
                p.fabric = None;
            }
        });
    }
    // The weave of the appliqué fabric in the 3D look (ADR 0128).
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Fabric surface")).on_hover_text(tr(
            "The weave of the appliqué fabric, for the 3D look. Twill is the usual fabric of appliqué.",
        ));
        let now = p.fabric_weave();
        egui::ComboBox::from_id_salt("applique_weave")
            .selected_text(tr(now.label()))
            .show_ui(ui, |ui| {
                for w in emb_model::Weave::ALL {
                    if ui.selectable_label(w == now, tr(w.label())).clicked() {
                        p.weave = Some(w);
                    }
                }
            });
    });
    drag
}

/// The appliqué section of Object Properties. A drag of a slider is one undo step.
pub fn properties(
    ui: &mut egui::Ui,
    st: &mut AppState,
    id: ObjectId,
    pieces: &[AppliquePiece],
    params: &AppliqueParams,
) {
    let mut p = params.clone();
    let drag = steps_ui(ui, st, id, pieces, &mut p);

    let mut new_pieces = pieces.to_vec();
    fabric_picture_ui(ui, st, id, &mut new_pieces);
    // Layers of fabric and the color of each piece (P10 Milestone 6).
    if pieces.len() > 1 {
        ui.separator();
        ui.strong(tr("Layers")).on_hover_text(tr(
            "A piece on layer 2 or more goes on the fabric of the layers before it. Each layer sews its \
             placement line and tack-down in turn; the covers come last.",
        ));
        for (k, pc) in new_pieces.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                crate::kit::field(ui, crate::i18n::fill("Piece {}", &[&(k + 1)]));
                let mut layer = pc.layer + 1;
                if ui
                    .add(
                        crate::workspace::drag(&mut layer)
                            .range(1..=emb_model::applique::MAX_LAYERS)
                            .clamp_existing_to_range(false)
                            .prefix("layer "),
                    )
                    .changed()
                {
                    pc.layer = layer.clamp(1, emb_model::applique::MAX_LAYERS) - 1;
                }
                let mut c = st.doc.design().piece_color(pc, &p);
                if crate::color_pick::button(ui, &mut c)
                    .on_hover_text(tr("The fabric color of this piece"))
                    .changed()
                {
                    pc.fabric = Some(c);
                    // A color takes the place of a picture.
                    pc.picture = None;
                }
                if pc.fabric.is_some() && ui.small_button(tr("Object color")).clicked() {
                    pc.fabric = None;
                }
            });
            if st.doc.design().fabric_pictures.is_empty() {
                continue;
            }
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                fabric_fit_ui(ui, st, ("piece fabric", id.0, k), &mut pc.picture);
            });
        }
    }
    // Partial appliqué: edges with no cover.
    if p.cover {
        ui.separator();
        ui.strong(tr("Edges with cover")).on_hover_text(tr(
            "Clear an edge where another object covers the fabric edge (partial appliqué). \
             The edges are numbered from the first point of the outline.",
        ));
        for (k, pc) in new_pieces.iter_mut().enumerate() {
            let n = outline_edges(&pc.outer, 0.05).len();
            ui.horizontal_wrapped(|ui| {
                if pieces.len() > 1 {
                    ui.weak(crate::i18n::fill("Piece {}:", &[&(k + 1)]));
                }
                for e in 0..n {
                    let mut on = !pc.open_edges.contains(&e);
                    if ui.checkbox(&mut on, (e + 1).to_string()).changed() {
                        if on {
                            pc.open_edges.retain(|x| *x != e);
                        } else {
                            pc.open_edges.push(e);
                            pc.open_edges.sort_unstable();
                        }
                    }
                }
            });
        }
    }

    if p != *params || new_pieces != pieces {
        st.doc.edit_merged(
            tr("Change appliqué"),
            MergeKey::new(format!("{}:applique", id.0)),
            |d| {
                if let Some(ObjectKind::Applique { pieces, params }) = d.object_mut(id).map(|o| &mut o.kind) {
                    *params = p;
                    *pieces = new_pieces;
                }
            },
        );
        // A drag in the color box of the fabric is one undo step too.
        if !drag && !ui.input(|i| i.pointer.any_down()) {
            st.doc.end_merge();
        }
    }
}

/// `true` if the placement or the cutting line leaves out a piece or a hole
/// (`AppliqueParams::loses_line`), kept until the object changes.
fn no_room_for_line(ui: &egui::Ui, st: &AppState, id: ObjectId, pieces: &[AppliquePiece], p: &AppliqueParams) -> bool {
    let revision = st.doc.design().object(id).map_or(0, |o| o.revision);
    let cut = p.cut_line.map(|c| c.outside_mm.to_bits());
    let state = (revision, p.placement, p.placement_outside_mm.to_bits(), cut);
    let key = egui::Id::new("applique line with no room");
    if let Some((of, lost)) = ui.data(|d| d.get_temp::<((u64, bool, u64, Option<u64>), bool)>(key))
        && of == state
    {
        return lost;
    }
    let lost = p.loses_line(pieces);
    ui.data_mut(|d| d.insert_temp(key, (state, lost)));
    lost
}

/// The place where the frame goes out to, for the full design (ADR 0304).
/// The fields count from the middle of the hoop to the right and to the back.
fn frame_place_ui(ui: &mut egui::Ui, st: &mut AppState) {
    let d = st.doc.design();
    let own = d.frame_out;
    let hoop = st.plan_options().hoop;
    let back = hoop.as_ref().map(|h| h.frame_out_place(None));
    let (mut at, mut changed, mut done) = (own, false, false);
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Needle place")).on_hover_text(tr(
            "Where the needle is over the hoop when the frame is out, for the full design. Auto: the middle of the \
             back of the hoop, so the frame comes as far to you as it can. It never goes outside the hoop.",
        ));
        let mut auto = own.is_none();
        if ui.checkbox(&mut auto, tr("Auto")).changed() {
            at = (!auto).then(|| back.unwrap_or(emb_geom::Point::ZERO));
            (changed, done) = (true, true);
        }
        if let Some(p) = &mut at {
            // (On the machine, Y is down in the file: the back is less than 0.)
            let mut to_back = 0.0 - p.y;
            for (v, tip) in [
                (&mut p.x, tr("To the right of the middle of the hoop.")),
                (
                    &mut to_back,
                    tr("To the back of the machine from the middle of the hoop."),
                ),
            ] {
                let r = ui
                    .add(
                        crate::workspace::drag(v)
                            .range(-2000.0..=2000.0)
                            .clamp_existing_to_range(false)
                            .speed(1.0)
                            .length(),
                    )
                    .on_hover_text(tip);
                changed |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }
            p.y = 0.0 - to_back;
        }
    });
    if let (Some(h), Some(p)) = (&hoop, own)
        && h.frame_out_place(own).distance(p) > 0.05
    {
        ui.weak(tr(
            "This place is outside the hoop: the frame goes to the nearest place in it.",
        ));
    } else if hoop.is_none() {
        ui.weak(tr(
            "With no hoop, the frame stays inside the box of the design. Choose a hoop to move it out.",
        ));
    }
    if changed && at != own {
        let key = MergeKey::new("frame_out".to_string());
        st.doc
            .edit_merged(tr("Change the place of the frame"), key, |d| d.frame_out = at);
    }
    if done {
        st.doc.end_merge();
    }
}

/// The help text of a kind of cover.
fn cover_help(k: Cover) -> &'static str {
    match k {
        Cover::Satin => tr("A satin border over the cut edge of the fabric."),
        Cover::Zigzag => tr("An open zigzag over the cut edge: soft, for fabric that does not fray much."),
        Cover::EStitch => tr("A line next to the edge, with a stitch into the fabric at each step."),
        Cover::Blanket => {
            tr("As the E stitch, with more thread: each part sews two or three times. It looks as if made by hand.")
        }
        Cover::Raised => tr("Satin over a lower layer of satin, so the border stands up."),
    }
}

/// Changes the cover. An edge stitch goes next to the edge, and a column
/// goes over it: a distance that the user did not change follows.
fn set_cover(p: &mut AppliqueParams, k: Cover) {
    let usual = |edge: bool| {
        if edge {
            EDGE_OUTSIDE_MM
        } else {
            AppliqueParams::default().cover_outside_mm
        }
    };
    let was = p.cover_edge.is_some();
    p.set_cover_kind(k);
    if p.cover_outside_mm == usual(was) {
        p.cover_outside_mm = usual(p.cover_edge.is_some());
    }
}

/// How far the line of an edge stitch is outside the edge of the fabric, mm.
const EDGE_OUTSIDE_MM: f64 = 0.4;

/// The picture of the fabric for all the pieces of the object (P29, ADR
/// 0301); each piece has its own under Layers.
fn fabric_picture_ui(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, pieces: &mut [AppliquePiece]) {
    let Some(first) = pieces.first().map(|p| p.picture) else {
        return;
    };
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Fabric picture")).on_hover_text(tr(
            "A photo of the fabric, at its real size. The canvas, the 3D look and the approval sheet show it.",
        ));
        if pieces.iter().all(|p| p.picture == first) {
            let mut fit = first;
            fabric_fit_ui(ui, st, ("object fabric", id.0), &mut fit);
            if fit != first {
                for p in pieces.iter_mut() {
                    p.picture = fit;
                }
            }
        } else if ui
            .button(tr("One for All"))
            .on_hover_text(tr(
                "The pieces have different fabrics. Give all of them the fabric of the first piece.",
            ))
            .clicked()
        {
            for p in pieces.iter_mut() {
                p.picture = first;
            }
        }
    });
}

/// The fabric of a piece: its picture and its turn.
fn fabric_fit_ui(
    ui: &mut egui::Ui,
    st: &mut AppState,
    salt: impl std::hash::Hash + std::fmt::Debug,
    fit: &mut Option<emb_model::FabricFit>,
) {
    let now = fit.map(|f| f.picture);
    if let Some(new) = crate::fabric_pictures::choose(ui, st, salt, now) {
        *fit = new.map(|picture| emb_model::FabricFit {
            picture,
            ..fit.unwrap_or(emb_model::FabricFit::new(picture))
        });
    }
    if let Some(f) = fit {
        ui.add(
            crate::workspace::drag(&mut f.angle_deg)
                .range(-360.0..=360.0)
                .clamp_existing_to_range(false)
                .speed(1.0)
                .suffix("°"),
        )
        .on_hover_text(tr("Turn the fabric under the piece."));
    }
}

fn tack_name(t: TackDown) -> &'static str {
    match t {
        TackDown::Run => tr("Running line"),
        TackDown::Zigzag => tr("Zigzag"),
        TackDown::None => tr("None"),
    }
}

/// Fills rings (even-odd) with `color` by horizontal screen lines, so any
/// shape with holes fills without a triangulation.
pub fn scanline_mesh(rings: &[Vec<Pos2>], color: Color32, clip: Rect) -> Mesh {
    let mut mesh = Mesh::default();
    scanlines(rings, clip, |r| mesh.add_colored_rect(r, color));
    mesh
}

/// As [`scanline_mesh`], with the texture `texture`: `uv` gives its place at
/// a point of the screen.
fn cloth_mesh(rings: &[Vec<Pos2>], texture: egui::TextureId, clip: Rect, uv: impl Fn(Pos2) -> Pos2) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    scanlines(rings, clip, |r| {
        let k = mesh.vertices.len() as u32;
        for pos in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: uv(pos),
                color: Color32::WHITE,
            });
        }
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 2, k + 1, k + 3);
    });
    mesh
}

/// Calls `add` for each part of a screen line that is in the rings
/// (even-odd).
pub(crate) fn scanlines(rings: &[Vec<Pos2>], clip: Rect, mut add: impl FnMut(Rect)) {
    let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
    for r in rings {
        for p in r {
            top = top.min(p.y);
            bottom = bottom.max(p.y);
        }
    }
    let (top, bottom) = (top.max(clip.top()), bottom.min(clip.bottom()));
    if top >= bottom {
        return;
    }
    const STEP: f32 = 1.0;
    let mut y = top.floor();
    let mut xs: Vec<f32> = Vec::new();
    while y < bottom {
        let yc = y + STEP / 2.0;
        xs.clear();
        for r in rings {
            let n = r.len();
            for i in 0..n {
                let (a, b) = (r[i], r[(i + 1) % n]);
                if (a.y <= yc) != (b.y <= yc) {
                    xs.push(a.x + (yc - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            let (x0, x1) = (pair[0].max(clip.left()), pair[1].min(clip.right()));
            if x1 > x0 {
                add(Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + STEP)));
            }
        }
        y += STEP;
    }
}

/// Draws the fabric of the appliqué objects under the stitches, and the
/// edges with no cover as dashed lines.
pub fn draw_fabric(painter: &egui::Painter, rect: Rect, st: &mut AppState) {
    let textures = &mut st.cloth_textures;
    let d = st.doc.design();
    let rot = d.rotation_transform();
    let view: &CanvasView = &st.view;
    let to_screen = |p: Point, t: &Transform| view.to_screen(rect, t.apply(p));
    for o in d.objects() {
        let Some((pieces, params)) = o.kind.applique_pieces() else {
            continue;
        };
        if !st.view_filter.shows(o) {
            continue;
        }
        // Each piece in its color, the bottom layer first.
        let mut sorted: Vec<&AppliquePiece> = pieces.iter().collect();
        sorted.sort_by_key(|pc| pc.layer);
        for pc in sorted {
            let fabric = color32(d.piece_color(pc, params)).gamma_multiply(0.85);
            let mut rings: Vec<Vec<Pos2>> = Vec::new();
            for path in std::iter::once(&pc.outer).chain(pc.holes.iter()) {
                for pl in path.flatten(view.tolerance()) {
                    rings.push(pl.points.iter().map(|p| to_screen(*p, &rot)).collect());
                }
            }
            // In view coordinates, as the screen shows them.
            let mesh = match emb_render::cloth::ClothMap::of_piece(d, pc, &rot) {
                Some(map) => {
                    let texture = textures.of(painter.ctx(), &map.cloth);
                    cloth_mesh(&rings, texture.id(), rect, |p| {
                        let (u, v) = map.uv(view.to_mm(rect, p));
                        Pos2::new(u as f32, v as f32)
                    })
                }
                None => scanline_mesh(&rings, fabric, rect),
            };
            painter.add(Shape::mesh(mesh));
            if params.cover {
                let edges = outline_edges(&pc.outer, view.tolerance());
                for e in &pc.open_edges {
                    if let Some(pts) = edges.get(*e) {
                        let pts: Vec<Pos2> = pts.iter().map(|p| to_screen(*p, &rot)).collect();
                        painter.extend(Shape::dashed_line(
                            &pts,
                            Stroke::new(1.5, Color32::from_gray(90)),
                            5.0,
                            4.0,
                        ));
                    }
                }
            }
        }
    }
}

/// Draws the cords under the stitches (the flat look; the surface of the
/// stitches has them too).
pub fn draw_cords(painter: &egui::Painter, rect: Rect, st: &AppState) {
    let d = st.doc.design();
    let rot = d.rotation_transform();
    let scale = st
        .view
        .to_screen(rect, Point::new(1.0, 0.0))
        .distance(st.view.to_screen(rect, Point::ZERO));
    for o in d.objects().iter().filter(|o| st.view_filter.shows(o)) {
        let Some(c) = d.cord_of(o.id) else { continue };
        let stroke = Stroke::new((c.cord.width_mm as f32 * scale).max(1.0), color32(c.cord.color));
        for l in &c.lines {
            let mut pts: Vec<Pos2> = l
                .points
                .iter()
                .map(|p| st.view.to_screen(rect, rot.apply(*p)))
                .collect();
            pts.dedup();
            painter.add(if l.closed {
                Shape::closed_line(pts, stroke)
            } else {
                Shape::line(pts, stroke)
            });
        }
    }
}

impl AppState {
    /// The appliqué pieces for the cutter file: of the selected appliqué
    /// objects, or of all of them when none is selected.
    pub fn cutter_pieces(&self) -> Vec<emb_formats::cutter::CutPiece> {
        let d = self.doc.design();
        let sel: Vec<_> = self
            .selection
            .ids()
            .iter()
            .copied()
            .filter(|id| d.object(*id).is_some_and(|o| o.has_fabric()))
            .collect();
        emb_formats::cutter::pieces_of(d, (!sel.is_empty()).then_some(sel.as_slice()))
    }

    /// Writes the cutter file (SVG or DXF, by the extension of `path`).
    pub fn write_cutter_file(&self, path: &std::path::Path) -> Result<usize, String> {
        let pieces = self.cutter_pieces();
        if pieces.is_empty() {
            return Err(tr("The design has no appliqué objects.").into());
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let text = match ext.as_str() {
            "dxf" => emb_formats::cutter::dxf(&pieces),
            _ => emb_formats::cutter::svg(&pieces),
        };
        emb_geom::file::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(pieces.len())
    }

    /// Writes the pattern sheet of the full design (ADR 0306). Returns the
    /// number of sheets and the numbers of the pieces that are too large.
    pub fn write_pattern_sheet(&self, path: &std::path::Path) -> Result<(usize, Vec<usize>), String> {
        let d = self.doc.design();
        let pieces = emb_render::pattern_sheet::pieces(d);
        if pieces.is_empty() {
            return Err(tr("The design has no appliqué objects.").into());
        }
        let name = crate::file::shown_name(&d.name);
        let (mut pages, large) = emb_render::pattern_sheet::pattern_sheets(&pieces, &name, self.settings.output.paper);
        if pages.is_empty() {
            return Err(tr("The pieces are too large to print.").into());
        }
        self.report().stamp(&mut pages);
        emb_geom::file::write(path, emb_render::pdf::write(&pages, &name))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((pages.len(), large))
    }

    /// Asks for a file and writes the pattern sheet.
    pub fn pattern_sheet_dialog(&mut self) {
        let name = format!("{} pattern.pdf", self.doc.design().name);
        let Some(p) = crate::dialog::FileDialog::new()
            .set_title(tr("Appliqué pattern sheet (PDF)"))
            .add_filter("PDF", &["pdf"])
            .set_directory(self.dialog_dir())
            .set_file_name(name)
            .save_file()
        else {
            return;
        };
        match self.write_pattern_sheet(&p) {
            Ok((n, large)) => {
                self.message = crate::i18n::fill("Sheets written to {}: {}. Print them at 100 %.", &[&p.display(), &n]);
                if !large.is_empty() {
                    let list = large.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
                    self.message += &format!(" {}", crate::i18n::fill("Too large to print: piece {}.", &[&list]));
                }
                if !self.settings.output.pattern_sheet {
                    self.message += &format!(
                        " {}",
                        tr("With the pattern sheet on in Output Design, the worksheet shows the same numbers.")
                    );
                }
            }
            Err(e) => {
                self.notice = Some(crate::file::Notice {
                    title: tr("Pattern sheet not written").into(),
                    lines: vec![e],
                })
            }
        }
    }

    /// Asks for a file and writes the cutter file of the appliqué pieces.
    pub fn cutter_file_dialog(&mut self) {
        let name = format!("{} cut.svg", self.doc.design().name);
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Appliqué cutter file"))
            .add_filter(tr("SVG (cutting machines)"), &["svg"])
            .add_filter(tr("DXF (cutter and laser programs)"), &["dxf"])
            .set_directory(self.dialog_dir())
            .set_file_name(name);
        crate::dialog::save_then(dialog, self, |st, p| st.cutter_file_to(&p));
    }

    fn cutter_file_to(&mut self, p: &std::path::Path) {
        match self.write_cutter_file(p) {
            Ok(n) => {
                self.message = crate::i18n::fill(
                    "Wrote the cut lines of {} appliqué piece{} to {} (real size)",
                    &[&n, &(if n == 1 { "" } else { "s" }), &(p.display())],
                )
            }
            Err(e) => {
                self.notice = Some(crate::file::Notice {
                    title: "Cutter file not written".into(),
                    lines: vec![e],
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};
    use emb_model::Rgb;

    use super::*;
    use crate::test_util::Harness;

    fn fill(h: &mut Harness, x: f64) -> ObjectId {
        h.st.doc.edit("Add", |d| {
            let t = d.add_thread("red", Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0))),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            )
        })
    }

    /// Lines of a window with 5 x 4 areas of 20 mm, with T joints and gaps
    /// of 0.5 mm.
    fn window(h: &mut Harness) {
        h.st.doc.edit("Add", |d| {
            let t = d.add_thread("red", Rgb(200, 0, 0));
            let mut line = |x0: f64, y0: f64, x1: f64, y1: f64| {
                let path = Path::new().move_to(Point::new(x0, y0)).line_to(Point::new(x1, y1));
                let params = Default::default();
                d.add_object(t, ObjectKind::Running { path, params });
            };
            for k in 0..=5 {
                let x = 20.0 * f64::from(k);
                line(x, if k % 5 == 0 { -1.0 } else { 0.5 }, x, 80.0);
            }
            for k in 0..=4 {
                let y = 20.0 * f64::from(k);
                line(0.0, y, 100.0, y);
            }
        });
    }

    fn pieces(h: &Harness, id: ObjectId) -> usize {
        match h.st.doc.design().object(id).map(|o| &o.kind) {
            Some(ObjectKind::Applique { pieces, .. }) => pieces.len(),
            _ => 0,
        }
    }

    #[test]
    fn one_click_for_each_area_makes_an_applique() {
        let mut h = Harness::empty();
        window(&mut h);
        let lines = h.st.doc.design().objects().len();
        let steps = h.st.doc.undo_len();
        for k in 0..20 {
            let at = Point::new(20.0 * f64::from(k % 5) + 7.0, 20.0 * f64::from(k / 5) + 12.0);
            h.st.fabric_fill(at, false);
            assert_eq!(h.st.doc.undo_len(), steps + k as usize + 1, "{}", h.st.message);
        }
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), lines + 1);
        // The fabric sews first, so the lines are on it.
        let id = d.objects()[0].id;
        assert_eq!(pieces(&h, id), 20);
        // The same area again, and a place outside: no change.
        h.st.fabric_fill(Point::new(6.0, 6.0), false);
        assert!(h.st.message.contains("already"), "{}", h.st.message);
        h.st.fabric_fill(Point::new(-20.0, 6.0), false);
        assert!(h.st.message.contains("close all round"), "{}", h.st.message);
        assert_eq!(h.st.doc.undo_len(), steps + 20);
        // Merge: one piece; again: nothing to do.
        h.st.selection.set(id);
        h.st.merge_fabric_pieces();
        assert_eq!(pieces(&h, id), 1, "{}", h.st.message);
        h.st.merge_fabric_pieces();
        assert_eq!(h.st.doc.undo_len(), steps + 21);
        h.st.doc.undo();
        assert_eq!(pieces(&h, id), 20);
        // Separate them: an object for each.
        h.st.selection.set(id);
        h.st.break_apart();
        assert_eq!(h.st.doc.design().objects().len(), lines + 20);
        h.st.merge_fabric_pieces();
        assert_eq!(h.st.doc.design().objects().len(), lines + 1, "{}", h.st.message);
    }

    /// A drawing with thousands of lines: the program does not wait for the
    /// area, and a change of the design in between makes no piece.
    #[test]
    fn a_long_look_for_the_area_does_not_stop_the_program() {
        let mut h = Harness::empty();
        window(&mut h);
        let wait = |h: &mut Harness| {
            for _ in 0..1000 {
                let ctx = h.ctx.clone();
                h.st.poll_fabric_fill(&ctx);
                if h.st.fabric_job.is_none() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("no result");
        };
        let start = |h: &mut Harness, x: f64| {
            let (tx, result) = std::sync::mpsc::channel();
            let lines = h.st.border_lines(None);
            h.st.fabric_job = Some(FabricJob {
                state: h.st.doc.state_id(),
                new_object: false,
                result,
            });
            // A click while it works does nothing.
            h.st.fabric_fill(Point::new(6.0, 6.0), false);
            let piece = emb_model::applique_pieces::enclosed_piece(&lines, Point::new(x, 6.0));
            (tx, piece)
        };
        let steps = h.st.doc.undo_len();
        let (tx, piece) = start(&mut h, 6.0);
        let ctx = h.ctx.clone();
        h.st.poll_fabric_fill(&ctx);
        assert!(h.st.fabric_job.is_some() && h.st.doc.undo_len() == steps);
        tx.send(piece).unwrap();
        wait(&mut h);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        assert_eq!(pieces(&h, h.st.sel()[0]), 1);
        let (tx, piece) = start(&mut h, 26.0);
        h.st.doc.edit("Name", |d| d.name = "new".into());
        tx.send(piece).unwrap();
        wait(&mut h);
        assert_eq!(h.st.doc.undo_len(), steps + 2, "{}", h.st.message);
        // With no time to wait the thread gives it later.
        h.st.start_fabric_fill(Point::new(46.0, 6.0), false, std::time::Duration::ZERO);
        wait(&mut h);
        assert_eq!(h.st.doc.undo_len(), steps + 3, "{}", h.st.message);
    }

    #[test]
    #[ignore = "measures the time"]
    fn time_of_fill_with_fabric_with_many_lines() {
        for n in [2000, 6000] {
            let mut h = Harness::empty();
            h.st.doc.edit("Add", |d| {
                let t = d.add_thread("red", Rgb(200, 0, 0));
                let mut v = 7u64;
                let mut next = || {
                    v = v.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    (v >> 33) as f64 / (1u64 << 31) as f64
                };
                for _ in 0..n {
                    let a = Point::new(300.0 * next() - 150.0, 300.0 * next() - 150.0);
                    let b = a + Point::new(50.0 * next() - 25.0, 50.0 * next() - 25.0);
                    let path = Path::new().move_to(a).line_to(b);
                    let params = Default::default();
                    d.add_object(t, ObjectKind::Running { path, params });
                }
            });
            for at in [
                Point::new(1.0, 2.0),
                Point::new(-33.0, 47.0),
                Point::new(5.0, 9.0),
                Point::new(149.0, 149.0),
            ] {
                let start = std::time::Instant::now();
                h.st.fabric_fill(at, false);
                println!("{n} lines at {at:?}: {:?} {}", start.elapsed(), h.st.message);
            }
        }
    }

    /// A new appliqué has the settings of Current Properties, as the other
    /// commands that make one.
    #[test]
    fn a_new_piece_of_fabric_has_the_current_settings() {
        let mut h = Harness::empty();
        window(&mut h);
        h.st.doc.edit("Current", |d| {
            d.current.applique.frame_out = true;
            d.current.applique.cover_width_mm = 5.0;
        });
        h.st.fabric_fill(Point::new(6.0, 6.0), false);
        let d = h.st.doc.design();
        let Some(ObjectKind::Applique { params, .. }) = d.object(h.st.sel()[0]).map(|o| &o.kind) else {
            panic!()
        };
        assert_eq!(*params, d.current.applique);
    }

    /// Merge and Combine keep the color of each piece, and say when a piece
    /// sews in another thread.
    #[test]
    fn merged_pieces_keep_their_colors_and_the_thread_is_told() {
        for combine in [false, true] {
            let mut h = Harness::empty();
            let ids = h.st.doc.edit("Add", |d| {
                let threads = [
                    d.add_thread("red", Rgb(200, 0, 0)),
                    d.add_thread("blue", Rgb(0, 0, 200)),
                ];
                [(0.0, 0), (20.0, 0), (60.0, 1)].map(|(x, k)| {
                    let outer = Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0)));
                    let params = AppliqueParams {
                        fabric: Some([Rgb(9, 9, 9), Rgb(80, 80, 80)][k]),
                        ..Default::default()
                    };
                    let pieces = vec![AppliquePiece::new(outer, Vec::new())];
                    d.add_object(threads[k], ObjectKind::Applique { pieces, params })
                })
            });
            h.st.selection.set_all(ids);
            if combine {
                h.st.combine_applique();
            } else {
                h.st.merge_fabric_pieces();
            }
            assert!(h.st.message.contains("thread of the first"), "{}", h.st.message);
            let d = h.st.doc.design();
            let Some(ObjectKind::Applique { pieces, params }) = d.object(ids[0]).map(|o| &o.kind) else {
                panic!()
            };
            let last = pieces.last().unwrap();
            assert!(last.middle().x > 50.0);
            assert_eq!(last.fabric_color(params), Rgb(80, 80, 80));
        }
    }

    #[test]
    fn a_new_appliqué_and_a_locked_one() {
        let mut h = Harness::empty();
        window(&mut h);
        let lines = h.st.doc.design().objects().len();
        h.st.fabric_fill(Point::new(6.0, 6.0), false);
        let first = h.st.sel()[0];
        h.st.fabric_fill(Point::new(26.0, 6.0), true);
        assert_eq!(h.st.doc.design().objects().len(), lines + 2, "Shift: a new object");
        // A locked appliqué gets no piece, and does not merge.
        h.st.selection.set(first);
        h.st.doc.edit("Lock", |d| d.object_mut(first).unwrap().locked = true);
        h.st.fabric_fill(Point::new(46.0, 6.0), false);
        assert_eq!(h.st.doc.design().objects().len(), lines + 3);
        assert_eq!(pieces(&h, first), 1);
        let steps = h.st.doc.undo_len();
        h.st.selection.set(first);
        h.st.merge_fabric_pieces();
        assert_eq!(h.st.doc.undo_len(), steps);
    }

    /// "HI" in two threads (P27) in the middle of the area round `at`.
    fn letters(h: &mut Harness, at: Point) -> ObjectId {
        let f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        let mut l = emb_model::Lettering::new("HI", emb_letter::LetterSource::font_ref(&f), 8.0, Point::ZERO);
        h.st.doc.edit("Letters", |d| {
            let own = d.add_thread("Own", Rgb(1, 2, 3));
            l.edit_mut(1).thread = Some(d.add_thread("Gold", Rgb(210, 170, 10)));
            emb_letter::relayout(&mut l, &f);
            let id = d.add_object(own, ObjectKind::Lettering(Box::new(l)));
            let to = at - d.object(id).unwrap().control_bbox().unwrap().center();
            d.transform_objects(&[id], &emb_geom::Transform::translate(to.x, to.y));
            id
        })
    }

    fn place(h: &Harness, id: ObjectId) -> usize {
        h.st.doc.design().index_of(id).unwrap()
    }

    /// Text that sews before the lines stays on the fabric of its area, also
    /// when the appliqué has a piece already (P27 with P29).
    #[test]
    fn letters_stay_on_the_fabric_of_their_area() {
        let mut h = Harness::empty();
        let text = letters(&mut h, Point::new(50.0, 10.0));
        window(&mut h);
        h.st.fabric_fill(Point::new(6.0, 6.0), false);
        let host = h.st.sel()[0];
        assert!(place(&h, host) > place(&h, text), "the text is not on this piece");
        let steps = h.st.doc.undo_len();
        h.st.fabric_fill(Point::new(42.0, 3.0), false);
        assert_eq!((pieces(&h, host), h.st.sel()), (2, vec![host]));
        assert!(place(&h, host) < place(&h, text), "the fabric is under the text");
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        // The letters keep their threads, and make no holes in the fabric.
        let d = h.st.doc.design();
        assert_eq!(d.object(text).unwrap().sew_threads().len(), 2);
        let Some(ObjectKind::Applique { pieces, .. }) = d.object(host).map(|o| &o.kind) else {
            panic!()
        };
        assert!(pieces.iter().all(|p| p.holes.is_empty()));
    }

    /// The appliqué lies on something, and the text of the new area sews
    /// before that: the piece is an appliqué of its own under the text.
    #[test]
    fn a_piece_under_letters_does_not_take_the_applique_under_other_objects() {
        let mut h = Harness::empty();
        let text = letters(&mut h, Point::new(50.0, 10.0));
        let under = fill(&mut h, 0.0);
        window(&mut h);
        let host = h.st.doc.edit("Add", |d| {
            let t = d.threads[0].id;
            let outer = Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(20.0, 20.0)));
            let params = AppliqueParams {
                frame_out: true,
                ..Default::default()
            };
            let pieces = vec![AppliquePiece::new(outer, Vec::new())];
            d.add_object(t, ObjectKind::Applique { pieces, params })
        });
        h.st.selection.set(host);
        h.st.fabric_fill(Point::new(42.0, 3.0), false);
        let new = h.st.sel()[0];
        assert!(new != host && pieces(&h, host) == 1 && pieces(&h, new) == 1);
        assert!(place(&h, new) < place(&h, text));
        assert!(place(&h, under) < place(&h, host), "the fill stays under its fabric");
        assert!(
            h.st.doc.design().object(new).unwrap().kind.frame_goes_out(),
            "the same steps"
        );
    }

    /// Merge Fabric Pieces keeps text on the side where it is.
    #[test]
    fn merge_keeps_letters_over_or_under_the_fabric() {
        // On the first piece; under the second one; on one and under the other.
        for (x, merges, text_on_top) in [(10.0, true, true), (30.0, true, false), (20.0, false, true)] {
            let mut h = Harness::empty();
            let add = |h: &mut Harness, x: f64| {
                h.st.doc.edit("Add", |d| {
                    let t = d.add_thread("red", Rgb(200, 0, 0));
                    let outer = Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0)));
                    let kind = ObjectKind::Applique {
                        pieces: vec![AppliquePiece::new(outer, Vec::new())],
                        params: Default::default(),
                    };
                    d.add_object(t, kind)
                })
            };
            // The text sews after the first piece and before the second.
            let a = add(&mut h, 0.0);
            let text = letters(&mut h, Point::new(x, 10.0));
            let b = add(&mut h, 20.0);
            h.st.selection.set_all([a, b]);
            let steps = h.st.doc.undo_len();
            h.st.merge_fabric_pieces();
            assert_eq!(h.st.doc.design().object(b).is_none(), merges, "{x}");
            assert_eq!(h.st.doc.undo_len(), steps + usize::from(merges));
            assert_eq!(place(&h, a) < place(&h, text), text_on_top, "{x}");
        }
    }

    #[test]
    fn applique_from_selection_and_back_to_original() {
        let mut h = Harness::empty();
        let a = fill(&mut h, 0.0);
        let border = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("navy", Rgb(0, 0, 90));
            d.add_object(
                t,
                ObjectKind::Running {
                    path: Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(20.0, 20.0))),
                    params: emb_model::RunningParams {
                        border: Some(emb_model::LineBorder {
                            width_mm: 3.0,
                            column: Default::default(),
                            corner: Default::default(),
                            corner_turn: emb_model::LineBorder::DEFAULT_TURN,
                            limits: emb_model::CornerLimits::default(),
                        }),
                        ..Default::default()
                    },
                },
            )
        });
        h.st.select_all();
        let s = crate::ribbon::SelInfo::of(&h.st);
        assert!(h.st.can(crate::ribbon::Cmd::AppliqueFromSelection, &s));
        assert!(!h.st.can(crate::ribbon::Cmd::BackToOriginal, &s));
        let steps = h.st.doc.undo_len();
        h.st.applique_from_selection();
        assert_eq!(h.st.doc.undo_len(), steps + 1, "one undo step");
        let d = h.st.doc.design();
        let id = d.objects()[0].id;
        assert!(matches!(&d.objects()[0].kind, ObjectKind::Applique { params, .. } if !params.cover));
        assert_eq!(d.objects()[1].id, border);
        assert!(h.st.selection.contains(id));
        let s = crate::ribbon::SelInfo::of(&h.st);
        assert!(h.st.can(crate::ribbon::Cmd::BackToOriginal, &s));
        h.st.applique_back_to_original();
        let d = h.st.doc.design();
        let ids: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
        assert_eq!(ids, vec![a, border]);
        assert!(h.st.selection.contains(a));
        h.st.doc.undo();
        assert!(
            h.st.doc.design().applique_origin(id).is_some(),
            "undo brings the appliqué back"
        );
    }

    #[test]
    fn convert_and_combine() {
        let mut h = Harness::empty();
        let a = fill(&mut h, 0.0);
        let b = fill(&mut h, 40.0);
        h.st.select_all();
        h.st.convert_to_applique();
        assert!(
            h.st.doc
                .design()
                .objects()
                .iter()
                .all(|o| matches!(o.kind, ObjectKind::Applique { .. }))
        );
        let steps = h.st.doc.undo_len();
        h.st.combine_applique();
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 1);
        assert_eq!(d.objects()[0].id, a);
        assert!(matches!(&d.objects()[0].kind, ObjectKind::Applique { pieces, .. } if pieces.len() == 2));
        assert!(d.object(b).is_none());
        // Two pieces: two stops in the plan, not four.
        let plan = h.st.plan_view().plan.clone();
        assert_eq!(plan.stops.len(), 2);
        // Break apart gives two objects again.
        h.st.select_all();
        h.st.break_apart();
        assert_eq!(h.st.doc.design().objects().len(), 2);
    }

    #[test]
    fn a_patch_with_a_hole_has_no_warnings() {
        let mut h = Harness::empty();
        h.st.doc.edit("Add", |d| {
            let t = d.add_thread("navy", Rgb(25, 35, 90));
            let c = d.hoop.center;
            d.add_object(
                t,
                ObjectKind::Applique {
                    pieces: vec![AppliquePiece::new(
                        Path::ellipse(c, 40.0, 28.0),
                        vec![Path::ellipse(c, 10.0, 10.0)],
                    )],
                    params: AppliqueParams::default(),
                },
            )
        });
        let info = h.st.design_info();
        assert!(info.issues.is_empty(), "{:?}", info.issues);
        assert_eq!(info.stops, 2);
    }

    #[test]
    fn scanlines_fill_a_ring_with_a_hole() {
        let outer = vec![
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 10.0),
            Pos2::new(0.0, 10.0),
        ];
        let hole = vec![
            Pos2::new(3.0, 3.0),
            Pos2::new(7.0, 3.0),
            Pos2::new(7.0, 7.0),
            Pos2::new(3.0, 7.0),
        ];
        let clip = Rect::from_min_max(Pos2::ZERO, Pos2::new(100.0, 100.0));
        let m = scanline_mesh(std::slice::from_ref(&outer), Color32::RED, clip);
        assert_eq!(m.vertices.len(), 10 * 4, "one rectangle for each line");
        let m = scanline_mesh(&[outer, hole], Color32::RED, clip);
        assert_eq!(m.vertices.len(), (6 + 4 * 2) * 4, "two rectangles where the hole is");
    }

    #[test]
    fn properties_draw_and_edit() {
        let mut h = Harness::empty();
        fill(&mut h, 0.0);
        h.st.select_all();
        h.st.convert_to_applique();
        let id = h.st.selection.single().unwrap();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, crate::test_util::SCREEN)),
            ..Default::default()
        };
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, st));
            let painter = ui.painter().clone();
            draw_fabric(&painter, Rect::from_min_size(Pos2::ZERO, crate::test_util::SCREEN), st);
        });
        out.textures_delta.clear();
        assert_eq!(h.st.doc.design().object(id).unwrap().type_name(), "Appliqué");
    }

    #[test]
    fn vectors_and_linked_fills_become_applique_and_stay() {
        let mut h = Harness::empty();
        let style = emb_model::VectorStyle::filled(Rgb(0, 120, 0));
        let ids = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("green", Rgb(0, 120, 0));
            let square = |x: f64| Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 20.0, 20.0)));
            vec![
                d.add_object(
                    t,
                    ObjectKind::Vector {
                        path: square(0.0),
                        style,
                    },
                ),
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer: square(40.0),
                        holes: Vec::new(),
                        params: Default::default(),
                    },
                ),
                d.add_object(
                    t,
                    ObjectKind::Fill {
                        outer: square(50.0),
                        holes: Vec::new(),
                        params: Default::default(),
                    },
                ),
            ]
        });
        // The two fills are flattened and linked: the back one is cut.
        h.st.doc.edit("Flatten", |d| {
            let opts = emb_model::ShapeOptions {
                linked: true,
                ..Default::default()
            };
            d.shape(&ids[1..], emb_model::ShapeOp::Flatten, opts).unwrap();
        });
        let d = h.st.doc.design();
        assert_eq!(d.shape_links.len(), 1);
        // The pieces of the cut: the back square and the front square.
        let piece = |orig: ObjectId| {
            d.shape_links[0]
                .cuts
                .iter()
                .find(|c| c.original.id == orig)
                .map(|c| c.pieces[0])
                .unwrap()
        };
        let (back, front) = (piece(ids[1]), piece(ids[2]));
        h.st.selection.set_all([ids[0], back]);
        h.st.convert_to_applique();
        let d = h.st.doc.design();
        assert!(matches!(d.object(ids[0]).unwrap().kind, ObjectKind::Applique { .. }));
        assert!(matches!(d.object(back).unwrap().kind, ObjectKind::Applique { .. }));
        // A move of the front square cuts again: the back piece stays appliqué.
        h.st.doc.edit("Move", |d| {
            d.transform_objects(&[front], &Transform::translate(5.0, 0.0));
        });
        let d = h.st.doc.design();
        assert_eq!(d.shape_links.len(), 1);
        assert!(
            matches!(d.object(back).unwrap().kind, ObjectKind::Applique { .. }),
            "{:?}",
            d.object(back).unwrap().kind
        );
    }

    #[test]
    fn the_cutter_file_has_the_pieces_of_the_selection_or_all() {
        let mut h = crate::test_util::Harness::new();
        let dir = std::env::temp_dir().join(format!("emb-cutter-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(
            h.st.write_cutter_file(&dir.join("none.svg")).is_err(),
            "no appliqué yet"
        );
        let ids: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        h.st.selection.set_all(vec![ids[0]]);
        h.st.convert_to_applique();
        assert_eq!(h.st.cutter_pieces().len(), 1);
        let n = h.st.write_cutter_file(&dir.join("cut.dxf")).unwrap();
        assert_eq!(n, 1);
        let text = std::fs::read_to_string(dir.join("cut.dxf")).unwrap();
        assert!(text.contains("POLYLINE"));
        h.st.write_cutter_file(&dir.join("cut.svg")).unwrap();
        assert!(std::fs::read_to_string(dir.join("cut.svg")).unwrap().contains("<path"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
