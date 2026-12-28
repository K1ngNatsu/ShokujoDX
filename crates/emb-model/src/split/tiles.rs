//! Patterns with areas of satin, distances between the tiles, and patterns
//! made from artwork (P31 Milestone 2, ADR 0321).
//!
//! [`Tiles`] says where the needle goes in along a row. A row is a straight
//! line: `u` is the place along it and `v` the place of the row across the
//! rows, both from the origin of the tiles, in mm.

use emb_geom::region::{Region, ring_signed_area};
use emb_geom::{BBox, Point};
use serde::{Deserialize, Serialize};

use super::SplitPattern;

/// The artwork of a tile. The points are parts of the tile: (0, 0) is one
/// corner, (1, 1) the opposite corner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplitArt {
    /// The height of the tile at scale 1, in mm.
    pub height_mm: f64,
    /// Lines: the rows get a needle point where they cross one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Vec<Point>>,
    /// Outlines of the satin areas (even-odd): the rows go over them with no
    /// needle point.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub satin: Vec<Vec<Point>>,
}

/// Distances between the tiles. Between them is a plain fill.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tiling {
    /// Distance from a tile to the next one along the rows, mm.
    #[serde(skip_serializing_if = "is_zero")]
    pub gap_x_mm: f64,
    /// Distance across the rows, mm.
    #[serde(skip_serializing_if = "is_zero")]
    pub gap_y_mm: f64,
    /// Each row of tiles moves by this part of a tile (with its distance)
    /// against the row before, in percent.
    #[serde(skip_serializing_if = "is_zero")]
    pub offset_percent: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Tiling {
    /// The widest distance between tiles, mm.
    pub const MAX_GAP_MM: f64 = 50.0;

    pub fn is_standard(&self) -> bool {
        *self == Tiling::default()
    }
}

/// The sizes of a tile, mm.
pub const TILE_MM: std::ops::RangeInclusive<f64> = 0.5..=200.0;
/// The most lines and outlines of the artwork of a tile.
pub const MAX_LINES: usize = 400;
/// The most points of the artwork of a tile.
pub const MAX_POINTS: usize = 8000;
/// The most rows of a tile, and the most needle points of a row of it.
pub const MAX_ROWS: usize = 2000;
/// Needle points of a pattern are not nearer than this, mm.
const NEAR_MM: f64 = 0.5;
/// Satin wider than this gets needle points, mm.
pub const MAX_SATIN_MM: f64 = 7.0;
/// Rows until the needle points of the plain fill repeat.
const STAGGERS: i64 = 4;
/// The rows of the sample of a pattern from artwork are this far apart, mm.
const SAMPLE_MM: f64 = 0.4;
/// The stitch length of the plain fill of that sample, mm.
const SAMPLE_STITCH_MM: f64 = 3.0;

impl SplitPattern {
    /// A pattern of rows only, as the built-in ones.
    pub fn from_rows(name: impl Into<String>, width_mm: f64, rows: Vec<Vec<f64>>) -> SplitPattern {
        SplitPattern {
            name: name.into(),
            width_mm,
            rows,
            art: None,
            tiling: Tiling::default(),
        }
    }

    /// A pattern from artwork. `rows` gets a sample, for a program that does
    /// not know artwork.
    pub fn from_art(name: impl Into<String>, width_mm: f64, art: SplitArt) -> SplitPattern {
        let mut p = SplitPattern::from_rows(name, width_mm, Vec::new());
        let n = (art.height_mm / SAMPLE_MM).round().clamp(1.0, MAX_ROWS as f64) as usize;
        p.art = Some(art);
        let tiles = Tiles::new(&p, 1.0);
        p.rows = (0..n)
            .map(|k| {
                let mut us = Vec::new();
                let v = (k as f64 + 0.5) * SAMPLE_MM;
                tiles.points(
                    k as i64,
                    v,
                    SAMPLE_MM,
                    SAMPLE_STITCH_MM,
                    (0.0, width_mm - 1e-6),
                    &mut us,
                );
                us.into_iter().map(|u| u / width_mm).collect()
            })
            .collect();
        p
    }

    /// A pattern from drawings in mm: open and closed `lines`, and the
    /// outlines of `areas` that sew as satin. The tile is the box round them.
    /// `None`: nothing to draw, or more than a tile can have.
    pub fn from_drawing(name: &str, lines: &[Vec<Point>], areas: &[Vec<Point>], size_mm: f64) -> Option<SplitPattern> {
        let b = BBox::from_points(lines.iter().chain(areas).flatten().copied())?;
        let (w, h) = (b.width(), b.height());
        if !(w.is_finite() && h.is_finite()) || w.max(h) < 1e-6 || !size_mm.is_finite() {
            return None;
        }
        // A line that is level or upright has a tile with some height.
        let (w, h) = (w.max(h / 10.0), h.max(w / 10.0));
        let to = |l: &Vec<Point>| -> Vec<Point> {
            l.iter()
                .map(|p| Point::new((p.x - b.min.x) / w, (p.y - b.min.y) / h))
                .collect()
        };
        let art = SplitArt {
            height_mm: size_mm * h / w,
            lines: lines.iter().filter(|l| l.len() >= 2).map(to).collect(),
            satin: areas.iter().filter(|l| l.len() >= 3).map(to).collect(),
        };
        let p = SplitPattern::from_art(name, size_mm, art);
        p.is_sound().then_some(p)
    }

    /// Returns `true` if the pattern has artwork or distances between its
    /// tiles (P31): a plain fill sews in a part of it.
    pub fn has_plain_fill(&self) -> bool {
        self.art.is_some() || !self.tiling.is_standard()
    }

    /// The numbers and the counts of the pattern are in their limits. A
    /// pattern of a file from another person must be.
    pub fn is_sound(&self) -> bool {
        let points = |all: &[Vec<Point>]| all.iter().map(Vec::len).sum::<usize>();
        let real = |all: &[Vec<Point>]| all.iter().flatten().all(|p| p.x.abs() <= 10.0 && p.y.abs() <= 10.0);
        TILE_MM.contains(&self.width_mm)
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= super::MAX_NAME
            && (1..=MAX_ROWS).contains(&self.rows.len())
            && self.rows.iter().map(Vec::len).sum::<usize>() <= 20 * MAX_ROWS
            && self.rows.iter().flatten().all(|f| (0.0..=1.0).contains(f))
            && (self.rows.iter().any(|r| !r.is_empty()) || self.art.is_some())
            && self.tiling_is_sound()
            && self.art.as_ref().is_none_or(|a| {
                TILE_MM.contains(&a.height_mm)
                    && a.lines.len() + a.satin.len() <= MAX_LINES
                    && a.lines.len() + a.satin.len() > 0
                    && points(&a.lines) + points(&a.satin) <= MAX_POINTS
                    && real(&a.lines)
                    && real(&a.satin)
            })
    }

    pub(crate) fn tiling_is_sound(&self) -> bool {
        let gap = |v: f64| (0.0..=Tiling::MAX_GAP_MM).contains(&v);
        let t = &self.tiling;
        gap(t.gap_x_mm) && gap(t.gap_y_mm) && t.offset_percent.abs() <= 100.0
    }
}

/// A pattern at its scale, ready to give the needle points of the rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Tiles {
    rows: Vec<Vec<f64>>,
    width: f64,
    art: Option<SplitArt>,
    gap: (f64, f64),
    /// Of a tile and its distance, 0 to 1.
    offset: f64,
}

impl Tiles {
    /// Wrong numbers (a file changed by hand) become numbers that sew.
    pub fn new(p: &SplitPattern, scale: f64) -> Tiles {
        let scale = if scale.is_finite() {
            scale.clamp(0.1, 100.0)
        } else {
            1.0
        };
        let mm = |v: f64| if v.is_finite() { (v * scale).max(0.5) } else { 0.5 };
        let gap = |v: f64| {
            if v.is_finite() {
                v.clamp(0.0, Tiling::MAX_GAP_MM)
            } else {
                0.0
            }
        };
        let width = mm(p.width_mm);
        let art = p.art.as_ref().map(|a| {
            let h = mm(a.height_mm);
            let to = |all: &[Vec<Point>]| -> Vec<Vec<Point>> {
                all.iter()
                    .take(MAX_LINES)
                    .map(|l| {
                        l.iter()
                            .take(MAX_POINTS)
                            .map(|q| Point::new(q.x * width, q.y * h))
                            .filter(|q| q.is_finite())
                            .collect()
                    })
                    .collect()
            };
            // In mm, not in parts of the tile.
            SplitArt {
                height_mm: h,
                lines: to(&a.lines),
                satin: to(&a.satin),
            }
        });
        let o = p.tiling.offset_percent / 100.0;
        Tiles {
            rows: p.rows.clone(),
            width,
            art,
            gap: (gap(p.tiling.gap_x_mm), gap(p.tiling.gap_y_mm)),
            offset: if o.is_finite() { o.rem_euclid(1.0) } else { 0.0 },
        }
    }

    /// From a tile to the next one: along the rows and across them, mm.
    pub fn pitch(&self, spacing: f64) -> (f64, f64) {
        let h = match &self.art {
            Some(a) => a.height_mm + self.gap.1,
            None => self.period(spacing) as f64 * spacing,
        };
        (self.width + self.gap.0, h)
    }

    /// The rows of a tile and of the distance to the next one.
    fn period(&self, spacing: f64) -> i64 {
        let gap = (self.gap.1 / spacing.max(0.05)).round() as i64;
        (self.rows.len() as i64 + gap).max(1)
    }

    /// The needle points of row `k` at `v`, between `lo` and `hi`, in order.
    /// `spacing`: from row to row; `stitch`: the stitch length of the plain
    /// fill.
    pub fn points(&self, k: i64, v: f64, spacing: f64, stitch: f64, (lo, hi): (f64, f64), out: &mut Vec<f64>) {
        if !(lo < hi && (hi - lo).is_finite()) || !v.is_finite() {
            return;
        }
        let w = self.width;
        // In one tile: the needle points, and the parts of the satin.
        let (mut own, mut satin): (Vec<f64>, Vec<(f64, f64)>) = (Vec::new(), Vec::new());
        let tile_row;
        // The rows of a pattern of rows have their needle points only where
        // the tile says; the other rows are plain.
        let mut plain_tile = true;
        match &self.art {
            None => {
                let period = self.period(spacing);
                tile_row = k.div_euclid(period);
                if let Some(row) = self.rows.get(k.rem_euclid(period) as usize) {
                    own.extend(row.iter().map(|f| f * w));
                    plain_tile = false;
                }
            }
            Some(SplitArt {
                height_mm: h,
                lines,
                satin: areas,
            }) => {
                let pitch = h + self.gap.1;
                tile_row = (v / pitch).floor() as i64;
                let y = v - tile_row as f64 * pitch;
                if y <= *h {
                    let crossings = |l: &[Point], closed: bool, out: &mut Vec<f64>| {
                        let n = l.len();
                        for i in 0..if closed { n } else { n.saturating_sub(1) } {
                            let (a, b) = (l[i], l[(i + 1) % n]);
                            if (a.y > y) != (b.y > y) {
                                out.push(a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y));
                            }
                        }
                    };
                    for l in lines {
                        crossings(l, false, &mut own);
                    }
                    let mut xs = Vec::new();
                    for a in areas {
                        crossings(a, true, &mut xs);
                    }
                    xs.sort_by(f64::total_cmp);
                    satin = (xs.as_chunks::<2>().0.iter())
                        .filter(|c| c[1] - c[0] > NEAR_MM)
                        .map(|c| (c[0], c[1]))
                        .collect();
                }
            }
        }
        let pitch = w + self.gap.0;
        let shift = tile_row as f64 * self.offset;
        let shift = shift.rem_euclid(1.0) * pitch;
        let n0 = ((lo - shift) / pitch).floor() as i64 - 1;
        let n1 = ((hi - shift) / pitch).ceil() as i64;
        // (An object is at most some meters large; `object::too_large`.)
        let n1 = n1.min(n0 + 200_000);
        // The needle points of the pattern; the ends of the satin first.
        let mut fixed: Vec<f64> = Vec::new();
        let mut free: Vec<(f64, f64)> = Vec::new();
        for n in n0..=n1 {
            let x = n as f64 * pitch + shift;
            for (a, b) in &satin {
                let parts = ((b - a) / MAX_SATIN_MM).ceil().max(1.0) as i32;
                fixed.extend((0..=parts).map(|i| x + a + (b - a) * f64::from(i) / f64::from(parts)));
                free.push((x + a, x + b));
            }
            if !plain_tile {
                free.push((x, x + w));
            }
        }
        let ends = fixed.len();
        for n in n0..=n1 {
            let x = n as f64 * pitch + shift;
            for u in &own {
                let u = x + u;
                // A line in the satin is a needle point too: the user drew it.
                if !fixed[..ends].iter().any(|f| (f - u).abs() < NEAR_MM) {
                    fixed.push(u);
                }
            }
        }
        fixed.sort_by(f64::total_cmp);
        let first = out.len();
        for u in fixed {
            if u >= lo && u <= hi && (out.len() == first || u - out[out.len() - 1] >= NEAR_MM) {
                out.push(u);
            }
        }
        // The plain fill in the rest, on one grid for the whole object.
        if self.art.is_none() && self.gap.0 <= 0.0 && !plain_tile {
            return;
        }
        let stitch = if stitch.is_finite() {
            stitch.max(0.5)
        } else {
            SAMPLE_STITCH_MM
        };
        let marks: Vec<f64> = out[first..].to_vec();
        let phase = k.rem_euclid(STAGGERS) as f64 / STAGGERS as f64;
        let g0 = (lo / stitch - phase).ceil() as i64;
        let g1 = ((hi / stitch - phase).floor() as i64).min(g0 + 1_000_000);
        let (mut i, mut j) = (0, 0);
        for g in g0..=g1 {
            let u = (g as f64 + phase) * stitch;
            while i < free.len() && free[i].1 < u {
                i += 1;
            }
            let in_free = free[i..].iter().take(4).any(|(a, b)| u > *a && u < *b);
            while j < marks.len() && marks[j] < u - NEAR_MM {
                j += 1;
            }
            let near = marks.get(j).is_some_and(|m| (m - u).abs() <= NEAR_MM);
            if !in_free && !near {
                out.push(u);
            }
        }
        out[first..].sort_by(f64::total_cmp);
    }
}

/// The outlines of regions, for [`SplitPattern::from_drawing`].
pub fn outlines_of(regions: &[Region]) -> Vec<Vec<Point>> {
    regions
        .iter()
        .flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
        .filter(|r| ring_signed_area(r).abs() > 1e-6)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square_art() -> SplitPattern {
        let p = |x, y| Point::new(x, y);
        SplitPattern::from_art(
            "Box",
            10.0,
            SplitArt {
                height_mm: 8.0,
                lines: vec![vec![p(0.0, 0.0), p(0.0, 1.0)]],
                satin: vec![vec![p(0.25, 0.25), p(0.75, 0.25), p(0.75, 0.75), p(0.25, 0.75)]],
            },
        )
    }

    fn row(p: &SplitPattern, k: i64) -> Vec<f64> {
        let mut out = Vec::new();
        Tiles::new(p, 1.0).points(k, (k as f64 + 0.5) * 0.4, 0.4, 3.0, (0.0, 40.0), &mut out);
        out
    }

    /// The satin has a needle point at its two ends and none between.
    #[test]
    fn satin_has_no_needle_points_and_the_fill_has() {
        let p = square_art();
        assert!(p.is_sound());
        let r = row(&p, 10);
        for n in 0..4 {
            let x = f64::from(n) * 10.0;
            assert!(!r.iter().any(|u| *u > x + 2.5 + 1e-6 && *u < x + 7.5 - 1e-6), "{r:?}");
            assert!(r.iter().any(|u| (u - x - 2.5).abs() < 1e-9), "{r:?}");
        }
        // Above the satin: a plain fill with stitches of 3 mm, and a little
        // more next to a line.
        let r = row(&p, 1);
        assert!(
            r.windows(2)
                .all(|w| w[1] - w[0] <= 3.0 + NEAR_MM && w[1] - w[0] >= 0.5 - 1e-9),
            "{r:?}"
        );
    }

    #[test]
    fn distances_and_an_offset_move_the_tiles() {
        let mut p = square_art();
        p.tiling = Tiling {
            gap_x_mm: 2.0,
            gap_y_mm: 4.0,
            offset_percent: 50.0,
        };
        assert_eq!(Tiles::new(&p, 1.0).pitch(0.4), (12.0, 12.0));
        let r = row(&p, 10);
        assert!(r.iter().any(|u| (u - 14.5).abs() < 1e-9), "{r:?}");
        // The next row of tiles is 12 mm on, and half a tile to the side.
        let r = row(&p, 40);
        assert!(r.iter().any(|u| (u - 8.5).abs() < 1e-9), "{r:?}");
        // Between the rows of tiles there is a plain fill.
        let r = row(&p, 25);
        assert!(r.windows(2).all(|w| w[1] - w[0] <= 3.0 + NEAR_MM), "{r:?}");
    }

    /// Distances for a pattern of rows: its rows are as before in a tile.
    #[test]
    fn a_pattern_of_rows_keeps_its_rows() {
        let mut p = SplitPattern::builtin("Diamond").unwrap();
        let w = p.width_mm;
        let own = |r: &[f64], from: f64| -> Vec<i64> {
            (r.iter().filter(|u| **u >= from && **u < from + w))
                .map(|u| ((u - from) * 1e6).round() as i64)
                .collect()
        };
        let before = row(&p, 3);
        p.tiling.gap_x_mm = 6.0;
        let after = row(&p, 3);
        assert_eq!(own(&before, w), own(&after, w + 6.0));
        assert!(
            after.iter().any(|u| *u > w + 1.0 && *u < w + 5.0),
            "a plain fill between"
        );
        p.tiling = Tiling {
            gap_y_mm: 4.0,
            ..Tiling::default()
        };
        let n = p.rows.len() as i64;
        assert_eq!(row(&p, 3), before);
        assert_eq!(row(&p, 3 + n + 10), before);
    }

    #[test]
    fn a_wrong_pattern_does_no_harm() {
        let mut p = square_art();
        for bad in [f64::NAN, f64::INFINITY, -1e300, 0.0, 1e300] {
            p.width_mm = bad;
            assert!(!p.is_sound());
            p.tiling.gap_x_mm = bad;
            p.tiling.offset_percent = bad;
            p.art.as_mut().unwrap().height_mm = bad;
            p.art.as_mut().unwrap().lines[0][0] = Point::new(bad, bad);
            assert!(row(&p, 3).len() < 200);
        }
        assert!(SplitPattern::from_drawing("x", &[], &[], 8.0).is_none());
        let many = vec![vec![Point::ZERO, Point::new(1.0, 1.0)]; MAX_LINES + 1];
        assert!(SplitPattern::from_drawing("x", &many, &[], 8.0).is_none());
    }

    /// A wide area of satin gets needle points: no stitch is longer than a
    /// satin stitch can be.
    #[test]
    fn wide_satin_gets_needle_points() {
        let p = |x, y| Point::new(x, y);
        let art = SplitArt {
            height_mm: 8.0,
            lines: vec![],
            satin: vec![vec![p(0.1, 0.1), p(0.9, 0.1), p(0.9, 0.9), p(0.1, 0.9)]],
        };
        let r = row(&SplitPattern::from_art("Wide", 29.0, art), 10);
        assert!(r.len() > 2);
        // (The area is 23.2 mm wide: three stitches would be too long.)
        assert!(r.windows(2).all(|w| w[1] - w[0] <= 7.0 + NEAR_MM), "{r:?}");
    }
}
