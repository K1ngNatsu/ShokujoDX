//! The data of a lay for the graphics card (P35 Milestone 1, the trial,
//! ADR 0370): the laid threads with the heights of their middle lines, what
//! is not thread, the loft of a quilt, and the numbers of the light.
//!
//! This module only reads: the view of the processor does not use it. It
//! has no dependency on a graphics library (the engine crates have none);
//! `emb-app/src/card_view.rs` draws the data.

use emb_geom::{BBox, Point};
use emb_model::ThreadKind;

use super::{
    CORD_PITCH, CORD_TWIST, GAP_DARK, GAP_DEPTH_MM, GAP_RADIUS_MM, HOLE_DEPTH_MM, LOFT_RISE_MM, Laid, PLY_PITCH_MM,
    ROOM_DARK, ROOM_MIN, ROOM_RADIUS_MM, SHADOW_MAX_MM, SHADOW_SOFT_MM, Surface, VARY_BRIGHTNESS, VARY_WIDTH,
    distance_out, material, round_rise,
};
use crate::fabric::{PILE_HIDE, PILE_PRESS, PILE_PRESS_FROM, PILE_RADIUS_MM, PILE_SOFT_MM};
use crate::thread3d::Lighting;

/// A laid thread, as [`Laid::surface`] draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardThread<'a> {
    /// The first needle point.
    pub a: Point,
    /// The direction (a unit vector) and the length, mm.
    pub dir: (f64, f64),
    pub len: f64,
    /// Half the width with the small change of this thread, mm.
    pub half: f64,
    /// The color with the small change of this thread.
    pub color: [u8; 3],
    /// What it is ([`material`]).
    pub material: u8,
    /// The vector of two times its angle, times 127.
    pub axis: [i8; 2],
    /// The heights of its middle line, at equal distances from end to end.
    pub z: &'a [f32],
    /// The length of one turn of its plies, mm.
    pub pitch: f64,
    /// A part of a cord: the length of the cord before it, mm.
    pub cord_at: Option<f64>,
    /// The record of the plan at its end.
    pub record: u32,
    /// The area that it covers.
    pub bbox: BBox,
}

impl Laid {
    /// The laid threads in sew order.
    pub fn card_threads(&self) -> impl ExactSizeIterator<Item = CardThread<'_>> {
        self.strands.iter().map(|s| {
            let shade = 1.0 + VARY_BRIGHTNESS * f64::from(s.vary[1]);
            CardThread {
                a: s.a,
                dir: s.dir,
                len: s.len,
                half: s.half * (1.0 + VARY_WIDTH * f64::from(s.vary[0])),
                color: [s.color.0, s.color.1, s.color.2]
                    .map(|c| (f64::from(c) * shade).round().clamp(0.0, 255.0) as u8),
                material: s.material,
                axis: s.axis,
                z: &self.z[s.start..s.start + s.n],
                pitch: if s.cord_at.is_some() {
                    CORD_PITCH * s.half
                } else {
                    PLY_PITCH_MM
                },
                cord_at: s.cord_at,
                record: s.record,
                bbox: s.bbox,
            }
        })
    }

    /// `true` if the lay has something that is not thread.
    pub fn has_pieces(&self) -> bool {
        !self.pieces.is_empty()
    }

    /// The surface of the pieces alone (no thread) in `area` at `px_per_mm`.
    pub fn pieces_surface(&self, area: BBox, px_per_mm: f64) -> Surface {
        let side = |mm: f64| ((mm * px_per_mm).ceil() as u32).clamp(1, 16_384);
        let (w, h) = (side(area.width()), side(area.height()));
        // No shadows: only the heights, the colors and the materials are used.
        let light = Lighting {
            shadows: false,
            ..Lighting::default()
        };
        self.raster(area.min, (0, 0), px_per_mm, w, h, &light, None, Some(&[]), 0)
    }

    /// How much the batting of a quilt with the loft `loft_mm` lifts the
    /// fabric in `area` (`w` × `h` places at `px_per_mm`, row by row), mm.
    pub fn loft_in(&self, area: BBox, px_per_mm: f64, w: usize, h: usize, loft_mm: f64) -> Vec<f32> {
        let mut free = vec![true; w * h];
        for s in &self.strands {
            let steps = (s.len * px_per_mm * 2.0).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let t = s.len * k as f64 / steps as f64;
                let x = (s.a.x + s.dir.0 * t - area.min.x) * px_per_mm;
                let y = (s.a.y + s.dir.1 * t - area.min.y) * px_per_mm;
                if x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64 {
                    free[y as usize * w + x as usize] = false;
                }
            }
        }
        distance_out(&free, w, h)
            .into_iter()
            .map(|d| (loft_mm * round_rise(f64::from(d) / px_per_mm / LOFT_RISE_MM)) as f32)
            .collect()
    }
}

/// The numbers of the surface and of its light, with the names that the
/// program of the graphics card gives them. So each number has one place.
pub fn card_constants() -> Vec<(&'static str, f64)> {
    let mut out = vec![
        ("GAP_RADIUS_MM", GAP_RADIUS_MM),
        ("GAP_DARK", GAP_DARK),
        ("GAP_DEPTH_MM", GAP_DEPTH_MM),
        ("ROOM_RADIUS_MM", ROOM_RADIUS_MM),
        ("ROOM_DARK", ROOM_DARK),
        ("ROOM_MIN", ROOM_MIN),
        ("SHADOW_MAX_MM", SHADOW_MAX_MM),
        ("SHADOW_SOFT_MM", SHADOW_SOFT_MM),
        ("HOLE_DEPTH_MM", HOLE_DEPTH_MM),
        ("CORD_TWIST", CORD_TWIST),
        ("PILE_RADIUS_MM", PILE_RADIUS_MM),
        ("PILE_PRESS", PILE_PRESS),
        ("PILE_PRESS_FROM", PILE_PRESS_FROM),
        ("PILE_SOFT_MM", PILE_SOFT_MM),
        ("PILE_HIDE", PILE_HIDE),
        ("STONE", f64::from(material::STONE)),
        ("THREAD", f64::from(material::THREAD)),
        ("METALLIC", f64::from(super::thread_material(ThreadKind::Metallic))),
        ("GLOW", f64::from(super::thread_material(ThreadKind::Glow))),
    ];
    out.push(("FACE", crate::tilt::FACE));
    out.extend(crate::sheen::card_constants());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strand::Strand;
    use crate::surface::lay;

    fn strand(a: (f64, f64), b: (f64, f64)) -> Strand {
        Strand {
            cord: None,
            a: Point::new(a.0, a.1),
            b: Point::new(b.0, b.1),
            color: emb_model::Rgb(120, 60, 60),
            kind: ThreadKind::Metallic,
            weight: 40,
            lift_mm: 0.0,
            record: 7,
        }
    }

    #[test]
    fn the_threads_of_the_card_are_the_laid_stitches() {
        // (A stitch lies beside the one just before it, so another one is
        // between the two that cross.)
        let laid = lay(
            &[
                strand((0.0, 0.0), (3.0, 0.0)),
                strand((9.0, 5.0), (9.0, 6.0)),
                strand((1.5, -1.5), (1.5, 1.5)),
            ],
            &[],
        );
        let threads: Vec<_> = laid.card_threads().collect();
        assert_eq!(threads.len(), 3);
        let (first, second) = (threads[0], threads[2]);
        assert_eq!((first.a, first.record), (Point::ZERO, 7));
        assert!((first.len - 3.0).abs() < 1e-9 && first.cord_at.is_none());
        assert_eq!(first.material, material::THREAD + 3);
        // At its needle points a stitch is on the fabric, and the last one
        // is higher in its middle: it lies on the first one.
        assert_eq!(first.z[0], 0.0);
        let mid = |t: &CardThread| t.z[t.z.len() / 2];
        assert!(mid(&second) > mid(&first) + 0.05, "{} {}", mid(&second), mid(&first));
        // The width and the color change by a small part only.
        assert!((first.half / 0.2 - 1.0).abs() < 0.2, "{}", first.half);
        assert!((i32::from(first.color[0]) - 120).abs() <= 6);
    }

    #[test]
    fn the_loft_is_zero_at_the_stitches() {
        let laid = lay(&[strand((0.0, 5.0), (10.0, 5.0))], &[]);
        let area = BBox::new(Point::ZERO, Point::new(10.0, 10.0));
        let loft = laid.loft_in(area, 4.0, 40, 40, 2.0);
        assert_eq!(loft[20 * 40 + 20], 0.0);
        assert!((loft[39 * 40 + 20] - 2.0).abs() < 0.01, "{}", loft[39 * 40 + 20]);
        assert!(loft.iter().all(|v| (0.0..=2.0).contains(v)));
    }

    #[test]
    fn each_number_of_the_card_has_one_name() {
        let mut names: Vec<_> = card_constants().into_iter().map(|c| c.0).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
    }
}
