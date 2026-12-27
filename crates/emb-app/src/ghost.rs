//! The outlines of a change before it is made (P30 Milestones 3 and 4, ADR
//! 0314): the reference line and the arrangements.
//!
//! The preview makes the change in a copy of the design with the function
//! that the button uses, and draws the outlines of the objects that it gives.
//! So the preview is the result. The outlines are made again only when the
//! design, the selection or a value changes.

use eframe::egui::{self, Color32, Pos2, Shape, Stroke};
use emb_geom::Point;
use emb_model::{Design, ObjectId};

use crate::app::AppState;
use crate::manipulate::ViewMap;

/// The tolerance of the outlines, in mm.
const FLAT_MM: f64 = 0.1;
/// With more points than this, each object shows as its box.
const MAX_POINTS: usize = 120_000;

/// A preview with what it was made from.
#[derive(Debug, Clone, PartialEq)]
pub struct Ghost {
    /// The state of the design, the selection and the values.
    key: (u64, Vec<ObjectId>, String),
    /// The outlines in design coordinates.
    pub lines: Vec<Vec<Point>>,
    /// The number of objects.
    pub objects: usize,
    /// The preview shows in this frame (its window is open).
    shown: bool,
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
    /// Shows what `change` makes in this frame. `values` has all that it
    /// reads other than the design and the selection.
    pub fn show_preview(&mut self, values: String, change: impl FnOnce(&mut Design) -> Vec<ObjectId>) {
        let key = (self.doc.state_id(), self.selection.ids().to_vec(), values);
        if let Some(p) = &mut self.ghost
            && p.key == key
        {
            p.shown = true;
            return;
        }
        let mut d = self.doc.design().clone();
        let ids = change(&mut d);
        self.ghost = Some(Ghost {
            key,
            lines: outlines(&d, &ids),
            objects: ids.len(),
            shown: true,
        });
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
