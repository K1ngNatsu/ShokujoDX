//! The outlines of a change before it is made (P30 Milestones 3 and 4, ADR
//! 0314): the reference line and the arrangements.
//!
//! The preview makes the change in a copy of the design with the function
//! that the button uses, and draws the outlines of the objects that it gives.
//! So the preview is the result. The outlines are made again only when the
//! design, the selection or a value changes.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use eframe::egui::{self, Color32, Pos2, Shape, Stroke};
use emb_geom::Point;
use emb_model::{Design, ObjectId};

use crate::app::AppState;
use crate::manipulate::ViewMap;

/// The tolerance of the outlines, in mm.
const FLAT_MM: f64 = 0.1;
/// With more points than this, each object shows as its box.
const MAX_POINTS: usize = 120_000;

/// The window waits this long for a change on a thread, so a fast one shows
/// in the same frame.
const WAIT: Duration = Duration::from_millis(25);

/// What a preview is made from: the design (another tab can have the same
/// state and ids), its state, the selection and the values.
type Key = (u64, u64, Vec<ObjectId>, String);

/// A design with a change: its new objects and the number of its copies.
#[derive(Debug, Clone)]
pub struct Made {
    pub design: Design,
    pub ids: Vec<ObjectId>,
    pub copies: usize,
}

/// A change that is made on a thread.
#[derive(Debug)]
pub struct GhostJob {
    key: Key,
    result: Receiver<(Made, Vec<Vec<Point>>)>,
}

/// A preview with what it was made from.
#[derive(Debug, Clone)]
pub struct Ghost {
    key: Key,
    /// The outlines in design coordinates.
    pub lines: Vec<Vec<Point>>,
    /// The preview shows in this frame (its window is open).
    shown: bool,
    /// The design of a preview from a thread: the button puts it in.
    made: Option<Arc<Made>>,
}

/// The outlines of the objects `ids`, or their boxes if there are too many.
pub fn outlines(d: &Design, ids: &[ObjectId]) -> Vec<Vec<Point>> {
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut n = 0;
    let objects: Vec<_> = ids.iter().filter_map(|id| d.object(*id)).collect();
    for o in &objects {
        for path in o.kind.paths() {
            for l in path.flatten(FLAT_MM) {
                let mut pts = l.points;
                if l.closed
                    && let Some(&p) = pts.first()
                {
                    pts.push(p);
                }
                n += pts.len();
                lines.push(pts);
            }
        }
        if n > MAX_POINTS {
            return objects
                .iter()
                .filter_map(|o| o.control_bbox())
                .map(|b| {
                    let (x, y) = (Point::new(b.max.x, b.min.y), Point::new(b.min.x, b.max.y));
                    vec![b.min, x, b.max, y, b.min]
                })
                .collect();
        }
    }
    lines
}

impl AppState {
    fn preview_key(&self, values: String) -> Key {
        (self.doc_id, self.doc.state_id(), self.selection.ids().to_vec(), values)
    }

    /// Shows what `change` makes in this frame. `values` has all that it
    /// reads other than the design and the selection.
    pub fn show_preview(&mut self, values: String, change: impl FnOnce(&mut Design) -> Vec<ObjectId>) {
        let key = self.preview_key(values);
        if let Some(p) = self.ghost.as_mut().filter(|p| p.key == key) {
            p.shown = true;
            return;
        }
        let mut d = self.doc.design().clone();
        let ids = change(&mut d);
        self.ghost = Some(Ghost {
            key,
            lines: outlines(&d, &ids),
            shown: true,
            made: None,
        });
    }

    /// As [`AppState::show_preview`] for a change that can take seconds: it
    /// runs on a thread, one at a time, and the canvas shows no preview until
    /// it is ready. `true`: the preview is there.
    pub fn show_slow_preview(
        &mut self,
        ctx: &egui::Context,
        values: String,
        change: impl Fn(&mut Design) -> (Vec<ObjectId>, usize) + Clone + Send + 'static,
    ) -> bool {
        let key = self.preview_key(values);
        if let Some(p) = self.ghost.as_mut().filter(|p| p.key == key) {
            p.shown = true;
            return true;
        }
        self.ghost = None;
        // In a browser the frame waits for the change: not in a drag.
        if cfg!(target_arch = "wasm32") && ctx.input(|i| i.pointer.any_down()) {
            return false;
        }
        let mut wait = Duration::ZERO;
        if self.ghost_job.is_none() {
            let d = self.doc.design().clone();
            let run = move |mut design: Design| {
                let (ids, copies) = change(&mut design);
                let lines = outlines(&design, &ids);
                (Made { design, ids, copies }, lines)
            };
            let (tx, result) = channel();
            let (run2, d2, tx2) = (run.clone(), d.clone(), tx.clone());
            let thread = std::thread::Builder::new().spawn(move || {
                // The window can be gone.
                let _ = tx.send(run(d));
            });
            if thread.is_err() {
                let _ = tx2.send(run2(d2));
            }
            drop(tx2);
            self.ghost_job = Some(GhostJob {
                key: key.clone(),
                result,
            });
            wait = WAIT;
        }
        let Some(job) = &self.ghost_job else { return false };
        match crate::background::receive(&job.result, wait) {
            Err(RecvTimeoutError::Timeout) => {}
            got => {
                // An old one, or one that broke: the next frame starts again
                // only for other values.
                let same = job.key == key;
                self.ghost_job = None;
                if same {
                    let (made, lines) = got.map_or((None, Vec::new()), |(m, l)| (Some(Arc::new(m)), l));
                    self.ghost = Some(Ghost {
                        key,
                        lines,
                        shown: true,
                        made,
                    });
                    return true;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(50));
        false
    }

    /// The change that the preview from a thread shows now, for the design as
    /// it is.
    pub fn made_preview(&self, values: String) -> Option<Arc<Made>> {
        let p = self.ghost.as_ref()?;
        p.made.clone().filter(|_| p.key == self.preview_key(values))
    }

    /// The preview goes when no window asked for it since the last frame.
    pub fn drop_old_preview(&mut self) {
        if let Some(p) = &mut self.ghost
            && !std::mem::take(&mut p.shown)
        {
            self.ghost = None;
        }
    }
}

/// Draws the preview over the canvas.
pub fn draw(painter: &egui::Painter, map: &ViewMap, st: &AppState, color: Color32) {
    let Some(p) = &st.ghost else { return };
    let clip = painter.clip_rect();
    for l in &p.lines {
        let pts: Vec<Pos2> = l.iter().map(|q| map.to_screen(*q)).collect();
        if egui::Rect::from_points(&pts).intersects(clip) {
            painter.add(Shape::line(pts, Stroke::new(1.5, color)));
        }
    }
}
