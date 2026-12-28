//! Picture to design (P6 Milestone 7, guided smart design; ADR 0029): the
//! steps of the Picture to design wizard after the background is removed,
//! as pure functions, so the app and the test corpus use the same code.
//!
//! 1. [`resample`]: the picture at the detail the user chooses (a pixel
//!    size in mm). Transparent pixels do not bleed their color into the
//!    edge.
//! 2. Color reduction (`reduce`), then [`merge_colors`]: the colors the
//!    user keeps, drops or merges into another color.
//! 3. [`digitize`]: each color area is traced (`autotrace`) and becomes
//!    embroidery as its color says ([`SmartStitch`]); the colors sew in
//!    the order given, and the areas of one color from the nearest one on.
//!    Fills grow by half the overlap amount, so areas that touch overlap
//!    and the fabric does not show between them when the stitches pull.
//!
//! P12 Milestone 2 (ADR 0053), in [`digitize`]:
//!
//! - **Layers.** A small hole of an area that only colors that sew later
//!   fill (a detail inside the area) is no hole: the area sews over it and
//!   the detail sews on top. So a fill does not break into parts round
//!   each detail, and no gap opens there when the stitches pull.
//! - **Fill angles.** Each fill sews along the long axis of its area (from
//!   the second moments of its area); a round area keeps the angle of the
//!   current fill settings. A fill that touches a fill made before it gets
//!   an angle at least [`ANGLE_APART_DEG`] from it, so their edge shows.
//! - **Small areas.** Auto makes an area smaller than `small_mm2` a satin,
//!   or a run along its middle if it is narrower than [`RUN_MAX_MM`]; a
//!   small fill (if satin is not possible, or the color is a fill) has no
//!   underlay. Specks smaller than the speck size of Simplify go into the
//!   color round them before this.
//!
//! P12 Milestone 3 (ADR 0054): **line art.** With Auto, a thin, long, dark
//! area (an outline of a drawing: at most [`LINE_MAX_MM`] wide, at least
//! [`LINE_RATIO`] times as long as wide, lightness at most [`LINE_DARK_L`])
//! is a run along its middle (narrower than [`LINE_RUN_MAX_MM`]) or a narrow
//! satin, with any number of holes. The lines sew after all areas, on top
//! of them; for the layers, they count as the last color. A long area of
//! any color narrower than [`LINE_RUN_MAX_MM`] is a run too, in its place.
//!
//! ADR 0194: a satin area sews as Convert to Satin sews a shape
//! (`emb_letter::satin_columns::convert`): one column if one column sews it
//! well, else a column for each stroke with the steps of lettering from
//! shapes (the split, the ends, the route with travel runs), if they cover
//! the area. The objects of an area are in the order of their route; add
//! them with the start points of `satin_columns::route_starts`, so the
//! first column sews in the direction of its route.
//!
//! ADR 0195: **small text.** [`ThinParts`] measures the thin parts of flat
//! art, and the wizard takes its detail from them ([`ThinParts::detail`]),
//! so the letters of small text and the gaps between them stay apart. With
//! Auto, the lines of letters of a color (`text_lines`) sew as lettering
//! from shapes, and they are not line art.

use std::collections::HashMap;

use emb_geom::region::{self, Join, Region};
use emb_geom::{BBox, Path, Point, Transform, math};
use emb_model::{ConvertTo, CurrentProperties, Functions, ObjectKind, Rgb, TrimMode, Underlay, VectorStyle};
use image::{Rgba, RgbaImage, imageops::FilterType};

use crate::autotrace::{self, Area, TraceSettings};
use crate::click::{self, ClickStitch};
use crate::reduce::{NONE, Reduced};

/// Tolerance to flatten an area outline, in mm.
const FLATTEN_MM: f64 = 0.05;
/// Auto tries a satin only on an area with this many holes or fewer (a
/// ring has one, a letter B two). An area of a noisy picture can have
/// hundreds of holes (specks of other colors): it is no column, and the
/// satin finder takes seconds on it.
const SATIN_MAX_HOLES: usize = 2;
/// Fills that touch sew at angles at least this far apart, in degrees.
pub const ANGLE_APART_DEG: f64 = 30.0;
/// A small area narrower than this is a run along its middle, in mm (a
/// satin column this narrow does not cover).
pub const RUN_MAX_MM: f64 = 0.8;
/// A line of line art narrower than this is a run, in mm; a wider one a
/// satin. A satin this narrow is wider than the drawn line (its pull
/// compensation and the thread), a run is near it.
pub const LINE_RUN_MAX_MM: f64 = 1.0;
/// A run of a line this wide or wider is a triple (bean) run, in mm.
pub const BEAN_MIN_MM: f64 = 0.6;
/// An area is long (it has a long axis) if it is this many times as long
/// as wide (as the square root of the ratio of its second moments).
const LONG_RATIO: f64 = 1.3;
/// The cells of the grid that finds the details in a hole, mm.
const DETAIL_CELL_MM: f64 = 5.0;
/// Line art: an area at most this wide, mm...
pub const LINE_MAX_MM: f64 = 2.0;
/// ...this many times as long as wide or more...
pub const LINE_RATIO: f64 = 8.0;
/// ...and as dark as this or darker (CIELAB lightness, 0 to 100).
pub const LINE_DARK_L: f64 = 40.0;

/// The wizard works on the picture at most this many pixels on its long
/// side, so each step stays quick (ADR 0029).
pub const WORK_PX: u32 = 1200;

/// The long side of a design from a picture is at most this, mm: a very
/// tall picture at a normal width made a design of hundreds of metres and
/// millions of stitches (audit of P11 and P12).
pub const MAX_SIDE_MM: f64 = 1000.0;

/// `width_mm` for a picture of `w` × `h` pixels, made smaller if the long
/// side of the design is more than [`MAX_SIDE_MM`].
pub fn fit_width(width_mm: f64, w: u32, h: u32) -> f64 {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    width_mm.min(MAX_SIDE_MM).min(MAX_SIDE_MM * w / h)
}

/// The picture the wizard works on: at most [`WORK_PX`] on its long side.
pub fn work_picture(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= WORK_PX {
        return img.clone();
    }
    // At least 1: a very tall, thin picture is made smaller too.
    resample(
        img,
        ((f64::from(w) * f64::from(WORK_PX) / f64::from(w.max(h))).round() as u32).max(1),
    )
}

/// The work picture of a picture file, as [`work_picture`] of the decoded
/// file gives it, with less memory (ADR 0077): the decoder uses at most
/// `max_bytes`, and the file is made smaller before it is converted.
pub fn decode_work(data: &[u8], max_bytes: u64) -> Result<RgbaImage, String> {
    let (mut img, smaller) = crate::decode_fit_info(data, WORK_PX, max_bytes, true)?;
    if smaller {
        // Each pixel clear or opaque, as `resample` makes them.
        for p in img.pixels_mut() {
            if p[3] >= 128 {
                p[3] = 255;
            } else {
                *p = Rgba([0, 0, 0, 0]);
            }
        }
    }
    Ok(img)
}

/// The settings of the Simplify step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimplifySpec {
    /// The size of one pixel of the simplified picture, in mm.
    pub pixel_mm: f64,
    pub colors: usize,
    /// Specks smaller than this take the color round them, in mm².
    pub speck_mm2: f64,
    pub clean_edges: bool,
    /// The radius of a median against noise, in pixels of the simplified
    /// picture (0: none).
    pub denoise: u32,
    /// Edge-preserving smoothing before the color reduction: the passes of
    /// `adjust::smooth` on the simplified picture (0: none).
    pub smooth: u32,
}

/// The size in pixels of the simplified picture of a picture `w` × `h`
/// pixels that is `width_mm` wide: pixels of `pixel_mm`, never more pixels
/// than the picture has, and at least 8 across.
pub fn detail_px(w: u32, h: u32, width_mm: f64, pixel_mm: f64) -> (u32, u32) {
    let target = (width_mm / pixel_mm.max(0.01)).round() as u32;
    let px = target.clamp(8.min(w), w.max(1));
    let ph = ((f64::from(h) * f64::from(px) / f64::from(w.max(1))).round() as u32).max(1);
    (px, ph)
}

/// The finest detail that the wizard chooses for flat art, mm (ADR 0195).
pub const AUTO_DETAIL_MIN_MM: f64 = 0.15;
/// The detail of the wizard when the user has not set it, and the
/// coarsest detail that it chooses for flat art, mm.
pub const AUTO_DETAIL_MAX_MM: f64 = 0.4;
/// The details that [`auto_detail`] tries, coarse to fine, mm.
const AUTO_DETAILS: [f64; 5] = [AUTO_DETAIL_MAX_MM, 0.3, 0.25, 0.2, AUTO_DETAIL_MIN_MM];
/// A part of flat art is thin at a detail if it is narrower than this many
/// pixels of the detail: the simplified picture loses its shape, or joins
/// it to its neighbor (letters and the gaps between them).
pub const THIN_PART_PX: f64 = 2.5;
/// [`auto_detail`] takes the coarsest detail at which the thin parts are
/// at most this part of the art (see [`ThinParts::share`]).
pub const THIN_SHARE: f64 = 0.03;
/// A picture with more than this part in parts one pixel wide (see
/// [`ThinParts::noise`]) is noisy (grain, a gradient, a busy photo that
/// has few colors): its thin parts are noise, and [`auto_detail`] keeps
/// [`AUTO_DETAIL_MAX_MM`].
pub const NOISE_SHARE: f64 = 0.01;
/// A pixel this far from each main color (CIELAB ΔE) is on a soft edge
/// between two colors (see [`ThinParts`]).
const EDGE_DELTA_E: f64 = 15.0;
/// Specks of this many pixels of the simplified picture go: the speck size
/// that goes with a detail (2 mm² at 0.4 mm).
pub const SPECK_PX: f64 = 12.5;

/// The detail and the speck size that the wizard chooses for flat art
/// `img` with the main colors `colors` (`reduce::main_colors`), `mm_per_px`
/// mm a pixel: see [`ThinParts::detail`].
pub fn auto_detail(img: &RgbaImage, colors: &[Rgb], mm_per_px: f64) -> (f64, f64) {
    ThinParts::of(img, colors).detail(mm_per_px)
}

/// The part of `img` (flat art with the main colors `colors`) that is in
/// parts narrower than `width_px` pixels: see [`ThinParts::share`].
pub fn thin_share(img: &RgbaImage, colors: &[Rgb], width_px: f64) -> f64 {
    ThinParts::of(img, colors).share(width_px)
}

/// The thin parts of flat art (ADR 0195), made once for a picture: the
/// wizard keeps them while the design width changes. Each opaque pixel is
/// of its nearest main color, or on a soft edge if it is far from each
/// ([`EDGE_DELTA_E`]); each clear pixel is clear. The width of the part at
/// a pixel is the shorter of its runs of pixels of its label in its row and
/// in its column (a stroke at 45° is √2 times as wide as it is). The
/// strokes of small letters and the gaps between them are thin; the
/// corners of a large shape are not.
pub struct ThinParts {
    /// The width at each pixel that is not on a soft edge, in pixels, from
    /// the thinnest.
    widths: Vec<f32>,
    /// The number of pixels of the art (not clear, not on a soft edge): the
    /// shares are parts of it, so a clear margin round the art does not
    /// change them.
    art: usize,
    /// The part of these pixels that are one pixel wide in their row or
    /// column ([`ThinParts::noise`]).
    noise: f64,
}

/// A clear pixel and a pixel on a soft edge, in the labels of
/// [`ThinParts`].
const CLEAR: u8 = u8::MAX;
const EDGE: u8 = u8::MAX - 1;

impl ThinParts {
    /// The parts of `img` with the main colors `colors`.
    pub fn of(img: &RgbaImage, colors: &[Rgb]) -> ThinParts {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let raw = labels(img, colors);
        let noise = noise_share(&raw, w, h);
        let label = settle_edges(&raw, w, h);
        let mut widths: Vec<f32> = vec![f32::MAX; w * h];
        // The lines of each direction (a start pixel, a step and a length),
        // each cut into runs of one label: the length of a run at each of
        // its pixels.
        let (wi, hi) = (w as isize, h as isize);
        let rows = (0..hi).map(|y| (0, y, 1, 0));
        let columns = (0..wi).map(|x| (x, 0, 0, 1));
        let mut line: Vec<usize> = Vec::new();
        for (x0, y0, dx, dy) in rows.chain(columns) {
            line.clear();
            let (mut x, mut y) = (x0, y0);
            while (0..wi).contains(&x) && (0..hi).contains(&y) {
                line.push(y as usize * w + x as usize);
                (x, y) = (x + dx, y + dy);
            }
            let mut a = 0;
            while a < line.len() {
                let l = label[line[a]];
                let b = (a..line.len()).find(|&i| label[line[i]] != l).unwrap_or(line.len());
                let len = (b - a) as f32;
                for &q in &line[a..b] {
                    widths[q] = widths[q].min(len);
                }
                a = b;
            }
        }
        let art = label.iter().filter(|&&l| l != EDGE && l != CLEAR).count();
        let mut widths: Vec<f32> = widths
            .into_iter()
            .zip(&label)
            .filter(|(_, l)| **l != EDGE)
            .map(|(v, _)| v)
            .collect();
        widths.sort_by(f32::total_cmp);
        ThinParts { widths, art, noise }
    }

    /// The pixels in parts narrower than `width_px` pixels (of a color or
    /// clear, not on a soft edge), as a part of the pixels of the art.
    pub fn share(&self, width_px: f64) -> f64 {
        if self.art == 0 {
            return 0.0;
        }
        let thin = self.widths.partition_point(|&v| f64::from(v) < width_px);
        thin as f64 / self.art as f64
    }

    /// The pixels (not on a soft edge) that are one pixel wide, as a part of
    /// the pixels of the art: both neighbors across, in a row or in a
    /// column, have another label (a stripe one pixel wide, a pixel alone).
    /// A neighbor on a soft edge does not count.
    pub fn noise(&self) -> f64 {
        self.noise
    }

    /// The detail and the speck size for the picture at `mm_per_px` mm a
    /// pixel: the coarsest of [`AUTO_DETAILS`] at which the parts narrower
    /// than [`THIN_PART_PX`] pixels of the detail are at most [`THIN_SHARE`]
    /// of the art, and specks of [`SPECK_PX`] pixels of it. A logo with small text gets a finer detail, so that its
    /// letters and the gaps between them stay apart; a logo of large shapes
    /// and a noisy picture ([`NOISE_SHARE`]) keep [`AUTO_DETAIL_MAX_MM`].
    pub fn detail(&self, mm_per_px: f64) -> (f64, f64) {
        let d = if self.noise > NOISE_SHARE {
            AUTO_DETAIL_MAX_MM
        } else {
            AUTO_DETAILS
                .into_iter()
                .find(|&d| self.share(THIN_PART_PX * d / mm_per_px.max(1e-9)) <= THIN_SHARE)
                .unwrap_or(AUTO_DETAIL_MIN_MM)
        };
        (d, SPECK_PX * d * d)
    }
}

/// The label of each pixel of `img`: the index of its nearest main color
/// in `colors`, [`EDGE`] if that is [`EDGE_DELTA_E`] or farther, [`CLEAR`]
/// for a clear pixel.
fn labels(img: &RgbaImage, colors: &[Rgb]) -> Vec<u8> {
    let mut label = vec![CLEAR; (img.width() * img.height()) as usize];
    if colors.is_empty() || colors.len() >= usize::from(EDGE) {
        return label;
    }
    let labs: Vec<emb_model::Lab> = colors.iter().map(|&c| emb_model::Lab::of(c)).collect();
    // The label of each color, by a key of 5 bits a channel.
    let mut nearest = vec![CLEAR; 1 << 15];
    for (k, p) in img.pixels().enumerate() {
        if p[3] < 128 {
            continue;
        }
        let key = (usize::from(p[0] >> 3) << 10) | (usize::from(p[1] >> 3) << 5) | usize::from(p[2] >> 3);
        if nearest[key] == CLEAR {
            let lab = emb_model::Lab::of(Rgb(p[0] & 0xf8 | 4, p[1] & 0xf8 | 4, p[2] & 0xf8 | 4));
            nearest[key] = (0..labs.len())
                .min_by(|&a, &b| labs[a].distance(lab).total_cmp(&labs[b].distance(lab)))
                .filter(|&i| labs[i].distance(lab) < EDGE_DELTA_E)
                .map_or(EDGE, |i| i as u8);
        }
        label[k] = nearest[key];
    }
    label
}

/// See [`ThinParts::noise`]: a part of the pixels of the art (not clear,
/// not on a soft edge), as [`ThinParts::share`], so a clear margin round
/// the art does not change it.
fn noise_share(label: &[u8], w: usize, h: usize) -> f64 {
    let (mut all, mut thin) = (0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            if label[k] == EDGE {
                continue;
            }
            if label[k] != CLEAR {
                all += 1;
            }
            let other = |q: Option<usize>| q.is_some_and(|q| label[q] != label[k] && label[q] != EDGE);
            let across_x = other((x > 0).then(|| k - 1)) && other((x + 1 < w).then(|| k + 1));
            let across_y = other((y > 0).then(|| k - w)) && other((y + 1 < h).then(|| k + w));
            if across_x || across_y {
                thin += 1;
            }
        }
    }
    if all == 0 { 0.0 } else { thin as f64 / all as f64 }
}

/// The labels with the soft edges settled: each pixel takes the label that
/// five or more of the nine pixels round it have (a sliver one pixel wide
/// of a third color between two colors goes), and a pixel on a soft edge
/// with no such label takes the most common label round it, so that the
/// widths of the parts count their soft edges. Labels on a soft edge do
/// not vote.
fn settle_edges(label: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = label.to_vec();
    // The labels round a pixel and their counts (at most nine).
    let mut count: Vec<(u8, u8)> = Vec::with_capacity(9);
    for y in 0..h {
        for x in 0..w {
            count.clear();
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    let l = label[yy * w + xx];
                    if l == EDGE {
                        continue;
                    }
                    match count.iter_mut().find(|(c, _)| *c == l) {
                        Some((_, n)) => *n += 1,
                        None => count.push((l, 1)),
                    }
                }
            }
            let (best, n) = count
                .iter()
                .copied()
                .max_by_key(|&(l, n)| (n, std::cmp::Reverse(l)))
                .unwrap_or((EDGE, 0));
            let k = y * w + x;
            if n >= 5 || (label[k] == EDGE && n > 0) {
                out[k] = best;
            }
        }
    }
    out
}

/// The Simplify step: the picture after the background step (`content`,
/// `width_mm` wide) resampled to the detail, smoothed and color-reduced;
/// with `chart` (thread colors), to threads of the chart.
pub fn simplify(content: &RgbaImage, width_mm: f64, spec: &SimplifySpec, chart: Option<&[Rgb]>) -> Reduced {
    let (px, _) = detail_px(content.width(), content.height(), width_mm, spec.pixel_mm);
    let small = crate::adjust::smooth(
        &crate::adjust::median(&resample(content, px), spec.denoise),
        spec.smooth,
    );
    let px_mm = width_mm / f64::from(px.max(1));
    crate::reduce::reduce_with(
        &small,
        &crate::reduce::ReduceSpec {
            colors: spec.colors,
            min_speck_px: (spec.speck_mm2 / (px_mm * px_mm)).round() as usize,
            clean_edges: spec.clean_edges,
        },
        chart,
    )
}

/// The picture `width_px` pixels wide (the height follows). Colors are
/// averaged with their transparency (premultiplied), and each pixel ends
/// clear or opaque.
pub fn resample(img: &RgbaImage, width_px: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || width_px == 0 || width_px == w {
        return img.clone();
    }
    let height_px = ((f64::from(h) * f64::from(width_px) / f64::from(w)).round() as u32).max(1);
    resample_to(img, width_px, height_px)
}

/// As [`resample`], to `width_px` × `height_px` pixels.
fn resample_to(img: &RgbaImage, width_px: u32, height_px: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || width_px == 0 || height_px == 0 || (width_px, height_px) == (w, h) {
        return img.clone();
    }
    let filter = if width_px < w {
        FilterType::Triangle
    } else {
        FilterType::Nearest
    };
    let pre = RgbaImage::from_fn(w, h, |x, y| {
        let p = img.get_pixel(x, y);
        let a = u16::from(p[3]);
        let m = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        Rgba([m(p[0]), m(p[1]), m(p[2]), p[3]])
    });
    let mut out = image::imageops::resize(&pre, width_px, height_px, filter);
    for p in out.pixels_mut() {
        let a = u16::from(p[3]);
        if a >= 128 {
            for c in 0..3 {
                p[c] = ((u16::from(p[c]) * 255 + a / 2) / a).min(255) as u8;
            }
            p[3] = 255;
        } else {
            *p = Rgba([0, 0, 0, 0]);
        }
    }
    out
}

/// The stitch step traces the edges of flat art on a grid of this many mm a
/// pixel (ADR 0197), or on the pixels of the picture if they are larger...
pub const EDGE_MM: f64 = 0.05;
/// ...with at most this many pixels.
const EDGE_MAX_PIXELS: u64 = 16_000_000;

/// The picture, the transform to mm and the settings that [`digitize`]
/// takes for the simplified picture `r` (from [`simplify`] of `content`,
/// pixels of `r` to mm by `to_mm`), ADR 0197. For flat art (a picture with
/// main colors, `reduce::main_colors`), `r` on a finer grid of `content`:
/// [`EDGE_MM`] a pixel or the pixels of the picture. Each pixel of the fine
/// grid takes one of the colors of `r` round it (its own pixel of `r` and
/// the ones next to it): the nearest to its color in the picture. So `r`
/// decides the colors and the areas (the specks and the noise that the
/// Simplify step removed stay out), and the picture decides where their
/// edges are. Else (a photo, or a picture no finer than `r`): `r` as it is.
pub fn with_edges(
    content: &RgbaImage,
    r: &Reduced,
    to_mm: &Transform,
    spec: &SmartSpec,
) -> (Reduced, Transform, SmartSpec) {
    let same = || (r.clone(), *to_mm, *spec);
    let (rw, rh) = (r.width, r.height);
    if rw == 0 || rh == 0 || content.width() < 2 * rw {
        return same();
    }
    let mm_per_px = to_mm.apply_vector(Point::new(1.0, 0.0)).distance(Point::ZERO);
    let budget = ((EDGE_MAX_PIXELS as f64 / (f64::from(rw) * f64::from(rh)))
        .sqrt()
        .floor())
    .max(1.0);
    let k = (mm_per_px / EDGE_MM)
        .round()
        .min(f64::from(content.width() / rw))
        .min(budget)
        .max(1.0) as u32;
    if k < 2 {
        return same();
    }
    if crate::reduce::main_colors(content, MAIN_COLORS_MAX).is_none() {
        return same();
    }
    let (w, h) = (rw * k, rh * k);
    let fine = resample_to(content, w, h);
    let labs: Vec<emb_model::Lab> = r.palette.iter().map(|&c| emb_model::Lab::of(c)).collect();
    let coarse = |x: i64, y: i64| -> Option<u16> {
        ((0..i64::from(rw)).contains(&x) && (0..i64::from(rh)).contains(&y))
            .then(|| r.labels[(y * i64::from(rw) + x) as usize])
    };
    let mut labels = vec![NONE; (w * h) as usize];
    // Pixels with more than one color round them: the edges.
    let mut edge = vec![false; labels.len()];
    let mut near: Vec<u16> = Vec::with_capacity(9);
    for (k_px, p) in fine.pixels().enumerate() {
        let (x, y) = ((k_px as u32 % w) / k, (k_px as u32 / w) / k);
        near.clear();
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(l) = coarse(i64::from(x) + dx, i64::from(y) + dy)
                    && !near.contains(&l)
                {
                    near.push(l);
                }
            }
        }
        let own = r.labels[(y * rw + x) as usize];
        labels[k_px] = if near.len() < 2 {
            own
        } else {
            edge[k_px] = true;
            if p[3] < 128 {
                if near.contains(&NONE) { NONE } else { own }
            } else {
                let lab = emb_model::Lab::of(Rgb(p[0], p[1], p[2]));
                near.iter()
                    .copied()
                    .filter(|&l| l != NONE)
                    .min_by(|&a, &b| {
                        labs[a as usize]
                            .distance(lab)
                            .total_cmp(&labs[b as usize].distance(lab))
                    })
                    .unwrap_or(own)
            }
        };
    }
    // A pixel at an edge that two or fewer of its eight neighbors share
    // (a sliver of a third color between two colors, a pixel of noise)
    // takes the most common color round it.
    let before = labels.clone();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let k_px = (y * w + x) as usize;
            if !edge[k_px] {
                continue;
            }
            let mut count: Vec<(u16, u8)> = Vec::with_capacity(8);
            for (dx, dy) in [
                (-1i64, -1i64),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let l = before[((i64::from(y) + dy) * i64::from(w) + i64::from(x) + dx) as usize];
                match count.iter_mut().find(|(c, _)| *c == l) {
                    Some((_, n)) => *n += 1,
                    None => count.push((l, 1)),
                }
            }
            let own = count.iter().find(|(c, _)| *c == before[k_px]).map_or(0, |c| c.1);
            if own <= 2
                && let Some(&(l, _)) = count.iter().max_by_key(|&&(l, n)| (n, std::cmp::Reverse(l)))
            {
                labels[k_px] = l;
            }
        }
    }
    // The small holes that the picture shows and the grid of the detail
    // lost (the counters of small letters) get labels of their own: the
    // palette a second time after the colors (ADR 0198).
    let n = r.palette.len();
    let holes = lost_holes(&fine, &labels, w, &r.palette, &labs, mm_per_px / f64::from(k));
    let mut palette = r.palette.clone();
    let mut spec = *spec;
    if !holes.is_empty() && 2 * n + 1 < usize::from(NONE) {
        // The palette a second time, and one color for the holes of no
        // palette color (clear, or a color that the Simplify step left out).
        palette.extend_from_within(..n);
        palette.push(Rgb(255, 255, 255));
        for (pixels, color) in holes {
            let label = n as u16 + color.unwrap_or(n as u16);
            for p in pixels {
                labels[p] = label;
            }
        }
        spec.counters_from = Some(n as u16);
    }
    let r_fine = Reduced {
        width: w,
        height: h,
        palette,
        labels,
    };
    let f = 1.0 / f64::from(k);
    spec.trace.min_area_px = spec.trace.min_area_px.saturating_mul((k * k) as usize);
    (r_fine, Transform::scale(f, f).then(*to_mm), spec)
}

/// A hole that [`with_edges`] gives back is at least this large, mm²...
const COUNTER_MIN_MM2: f64 = 0.04;
/// ...and at least this wide (two times its area over its edge), mm.
const COUNTER_MIN_WIDTH_MM: f64 = 0.08;
/// A pixel whose color is this near to the color of its label in each
/// channel (0 to 255) has the color of its label (the noise of flat art)...
const COUNTER_NEAR_RGB: i32 = 16;
/// ...and so has a pixel nearer than this (ΔE).
const COUNTER_DELTA_E: f64 = 20.0;

/// A hole that the picture shows and the labels do not have: its pixels,
/// and its nearest palette color if that is not the color round it
/// (`None`: no palette color, or clear).
type LostHole = (Vec<usize>, Option<u16>);

/// The holes that the picture `img` shows on the fine grid `labels` (`w`
/// pixels wide, colors from `palette` with the CIELAB colors `labs`,
/// `px_mm` mm a pixel), and that the labels do not have (ADR 0198). A
/// hole is a connected part (pixel sides) of the pixels that are clear or
/// whose color is far from the color of their label
/// ([`COUNTER_NEAR_RGB`], [`COUNTER_DELTA_E`]), if all the pixels round it
/// have one label (not clear) and it does not touch the edge of the grid.
/// Its pixels are those that are more than half as far from that color as
/// its farthest pixel (the middle of a soft edge), at least
/// [`COUNTER_MIN_MM2`] and [`COUNTER_MIN_WIDTH_MM`] (not a pixel of noise
/// or a thin line).
fn lost_holes(
    img: &RgbaImage,
    labels: &[u16],
    w: u32,
    palette: &[Rgb],
    labs: &[emb_model::Lab],
    px_mm: f64,
) -> Vec<LostHole> {
    let n = labels.len();
    let w = w as usize;
    // How far the color of each pixel is from the color of its label (ΔE;
    // clear is farther than all colors); 0 if near.
    const CLEAR: f32 = 1000.0;
    let mut far = vec![0.0f32; n];
    for (k, p) in img.pixels().enumerate().take(n) {
        let own = labels[k];
        if own == NONE {
            continue;
        }
        if p[3] < 128 {
            far[k] = CLEAR;
            continue;
        }
        let c = palette[own as usize];
        let rgb_far = [(p[0], c.0), (p[1], c.1), (p[2], c.2)]
            .iter()
            .any(|&(a, b)| (i32::from(a) - i32::from(b)).abs() > COUNTER_NEAR_RGB);
        if rgb_far {
            let d = emb_model::Lab::of(Rgb(p[0], p[1], p[2])).distance(labs[own as usize]);
            if d > COUNTER_DELTA_E {
                far[k] = d as f32;
            }
        }
    }
    let mut seen = vec![false; n];
    // The pixels of the hole that is checked: the number of the hole + 1.
    let mut mark = vec![0u32; n];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    let mut number = 0u32;
    let sides = |k: usize| -> [Option<usize>; 4] {
        let (x, y) = (k % w, k / w);
        [
            (x > 0).then(|| k - 1),
            (x + 1 < w).then(|| k + 1),
            (y > 0).then(|| k - w),
            (k + w < n).then(|| k + w),
        ]
    };
    for start in 0..n {
        if far[start] == 0.0 || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut part, mut around, mut closed) = (Vec::new(), None, true);
        while let Some(k) = stack.pop() {
            part.push(k);
            for side in sides(k) {
                let Some(j) = side else {
                    closed = false;
                    continue;
                };
                if far[j] > 0.0 {
                    if !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                    continue;
                }
                match around {
                    None => around = Some(labels[j]),
                    Some(a) if a != labels[j] => closed = false,
                    _ => {}
                }
            }
        }
        let Some(own) = around.filter(|&a| closed && a != NONE) else {
            continue;
        };
        // The pixels past the middle of the soft edge.
        let Some(&top) = part.iter().max_by(|&&a, &&b| far[a].total_cmp(&far[b])) else {
            continue;
        };
        let half = far[top] / 2.0;
        number += 1;
        let pixels: Vec<usize> = part.into_iter().filter(|&k| far[k] > half).collect();
        for &k in &pixels {
            mark[k] = number;
        }
        let edge = pixels
            .iter()
            .map(|&k| sides(k).iter().filter(|j| j.is_none_or(|j| mark[j] != number)).count())
            .sum::<usize>();
        let area = pixels.len() as f64 * px_mm * px_mm;
        let width = 2.0 * pixels.len() as f64 / edge.max(1) as f64 * px_mm;
        if area < COUNTER_MIN_MM2 || width < COUNTER_MIN_WIDTH_MM {
            continue;
        }
        // Its color: the nearest palette color to its farthest pixel.
        let color = if far[top] == CLEAR {
            None
        } else {
            let p = img.get_pixel((top % w) as u32, (top / w) as u32);
            let lab = emb_model::Lab::of(Rgb(p[0], p[1], p[2]));
            (0..labs.len())
                .min_by(|&a, &b| labs[a].distance(lab).total_cmp(&labs[b].distance(lab)))
                .map(|b| b as u16)
                .filter(|&b| b != own)
        };
        out.push((pixels, color));
    }
    out
}

/// The most main colors that [`with_edges`] looks for: more is not flat art.
const MAIN_COLORS_MAX: usize = 16;

/// What a color of the picture becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum SmartStitch {
    /// Satin for narrow areas, else fill.
    #[default]
    Auto,
    Fill,
    Satin,
    Outline,
    /// A vector shape with no stitches.
    Artwork,
}

impl SmartStitch {
    pub const ALL: [SmartStitch; 5] = [
        SmartStitch::Auto,
        SmartStitch::Fill,
        SmartStitch::Satin,
        SmartStitch::Outline,
        SmartStitch::Artwork,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SmartStitch::Auto => "Auto (satin if narrow)",
            SmartStitch::Fill => "Fill",
            SmartStitch::Satin => "Satin",
            SmartStitch::Outline => "Outline",
            SmartStitch::Artwork => "Artwork only (no stitches)",
        }
    }
}

/// The choice for one color of the reduced picture.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ColorChoice {
    /// `false`: the color is left out (as the background).
    pub keep: bool,
    /// The color takes the place of this one (an index in the palette).
    pub merge_into: Option<u16>,
    pub stitch: SmartStitch,
}

impl Default for ColorChoice {
    fn default() -> Self {
        ColorChoice {
            keep: true,
            merge_into: None,
            stitch: SmartStitch::Auto,
        }
    }
}

/// The color that each palette color becomes after the merges, or `None`
/// if it is left out. A chain of merges is followed; a loop stops.
pub fn final_colors(choices: &[ColorChoice]) -> Vec<Option<u16>> {
    let n = choices.len();
    (0..n)
        .map(|i| {
            let mut c = i;
            let mut way = vec![i];
            while let Some(t) = choices[c].merge_into.map(usize::from).filter(|&t| t < n && t != c) {
                // Colors that go into each other become the first of them.
                if let Some(k) = way.iter().position(|&w| w == t) {
                    c = way[k..].iter().copied().min().unwrap_or(c);
                    break;
                }
                way.push(t);
                c = t;
            }
            choices[c].keep.then_some(c as u16)
        })
        .collect()
}

/// The picture with the merges and the left-out colors of `choices` (the
/// palette stays, so the color indexes stay).
pub fn merge_colors(r: &Reduced, choices: &[ColorChoice]) -> Reduced {
    let to = final_colors(choices);
    Reduced {
        labels: r
            .labels
            .iter()
            .map(|&l| match to.get(l as usize) {
                Some(Some(c)) => *c,
                Some(None) => NONE,
                None => l,
            })
            .collect(),
        ..r.clone()
    }
}

/// Settings of [`digitize`].
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SmartSpec {
    pub trace: TraceSettings,
    /// Fills grow by half of this, so areas that touch overlap by this, in mm.
    pub overlap_mm: f64,
    /// Auto makes a satin of an area narrower than this, in mm.
    pub satin_max_mm: f64,
    /// A detail inside an area up to this size sews on top of the area,
    /// which has no hole there, in mm². 0: each detail is a hole.
    pub layer_max_mm2: f64,
    /// Auto makes an area smaller than this a satin or a run, and a fill
    /// this small has no underlay, in mm².
    pub small_mm2: f64,
    /// Each fill along the long axis of its area, fills that touch
    /// [`ANGLE_APART_DEG`] apart; `false`: the angle of the current fill
    /// settings.
    pub fill_angles: bool,
    /// Auto sews thin, long, dark areas (outlines) as lines, last.
    pub line_art: bool,
    /// Auto sews lines of letters as lettering from shapes (ADR 0195).
    pub text: bool,
    /// The palette colors from this index on are the holes that
    /// [`with_edges`] gave back (the colors before it a second time): they
    /// stay holes in letters of lines of text and in artwork, and take the
    /// color round them elsewhere (ADR 0198). `None`: no such holes.
    pub counters_from: Option<u16>,
}

impl Default for SmartSpec {
    fn default() -> Self {
        SmartSpec {
            trace: TraceSettings::default(),
            overlap_mm: 0.3,
            satin_max_mm: 5.0,
            layer_max_mm2: 25.0,
            small_mm2: 4.0,
            fill_angles: true,
            line_art: true,
            text: true,
            counters_from: None,
        }
    }
}

/// One object of the design, with its palette color.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SmartObject {
    pub color: u16,
    pub kind: ObjectKind,
}

/// The machine functions of the objects that [`digitize`] makes: travel
/// hidden under the colors that sew later, in place of a trim, where it can
/// (ADR 0082).
pub fn functions() -> Functions {
    Functions {
        trim: TrimMode::Hidden,
        ..Functions::default()
    }
}

/// The embroidery for the picture `r` (pixels to mm by `to_mm`): the colors
/// in `order` (palette indexes; colors not in it are left out), each as its
/// choice says.
pub fn digitize(
    r: &Reduced,
    to_mm: &Transform,
    choices: &[ColorChoice],
    order: &[u16],
    spec: &SmartSpec,
    current: &CurrentProperties,
) -> Vec<SmartObject> {
    digitize_until(r, to_mm, choices, order, spec, current, &|| false).unwrap_or_default()
}

/// As [`digitize`], with stop points after the trace and before each area:
/// when `stop` gives `true`, the work stops and the result is `None` (a
/// background job whose result is not wanted any more, ADR 0081).
pub fn digitize_until(
    r: &Reduced,
    to_mm: &Transform,
    choices: &[ColorChoice],
    order: &[u16],
    spec: &SmartSpec,
    current: &CurrentProperties,
    stop: &dyn Fn() -> bool,
) -> Option<Vec<SmartObject>> {
    let mut merged = merge_colors(r, choices);
    let (mut map, traced) = autotrace::trace_map(&merged, &spec.trace);
    if stop() {
        return None;
    }
    let mm_per_px = to_mm.apply_vector(Point::new(1.0, 0.0)).distance(Point::ZERO);
    let mut areas: Vec<Area> = traced.iter().map(|a| a.transformed(to_mm)).collect();
    let rank: HashMap<u16, usize> = order.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    let color_of = |c: u16| r.palette.get(c as usize).copied().unwrap_or(Rgb(0, 0, 0));
    let auto = |a: &Area| {
        choices
            .get(a.color as usize)
            .is_some_and(|c| c.stitch == SmartStitch::Auto)
    };
    // Lines of letters of a color with Auto: lettering from shapes, and no
    // line art (ADR 0195).
    let find_text = |areas: &[Area]| {
        if spec.text {
            let eligible: Vec<bool> = areas.iter().map(&auto).collect();
            text_lines(areas, &eligible, mm_per_px, spec.satin_max_mm)
        } else {
            vec![None; areas.len()]
        }
    };
    let mut text = find_text(&areas);
    // The holes that the edges gave back stay in letters and artwork; the
    // others take the color round them, and the picture is traced again
    // (ADR 0198).
    if let Some(from) = spec.counters_from {
        let fill = counters_to_fill(&map, &areas, &text, choices, from);
        if !fill.is_empty() {
            let w = merged.width.max(1) as usize;
            for (k, l) in merged.labels.iter_mut().enumerate() {
                if let Some(c) = map.at((k % w) as u32, (k / w) as u32).and_then(|a| fill.get(&a)) {
                    *l = *c;
                }
            }
            let (m, traced) = autotrace::trace_map(&merged, &spec.trace);
            if stop() {
                return None;
            }
            map = m;
            areas = traced.iter().map(|a| a.transformed(to_mm)).collect();
            text = find_text(&areas);
        }
    }
    let line: Vec<bool> = areas
        .iter()
        .zip(&text)
        .map(|(a, t)| spec.line_art && t.is_none() && auto(a) && is_line(a, color_of(a.color), mm_per_px))
        .collect();
    // The place of each area in the sew order: lines after all colors.
    let area_rank: Vec<Option<usize>> = areas
        .iter()
        .zip(&line)
        .map(|(a, &l)| rank.get(&a.color).map(|&k| if l { k + order.len() } else { k }))
        .collect();
    let over = layered_holes(&areas, &area_rank, mm_per_px, spec.layer_max_mm2);
    let mut near: HashMap<usize, Vec<usize>> = HashMap::new();
    for (a, b) in map.touching() {
        near.entry(a).or_default().push(b);
        near.entry(b).or_default().push(a);
    }
    // The fill angle of each area that is a fill so far (by map index).
    let mut angles: HashMap<usize, f64> = HashMap::new();
    let mut out = Vec::new();
    let mut lines = Vec::new();
    let mut pen: Option<Point> = None;
    // The lines of text that gave no letters.
    let mut no_letters: Vec<usize> = Vec::new();
    // The area `i` with the holes that details on top fill sewn over.
    let kept = |i: usize| {
        let mut a = areas[i].clone();
        let keep: Vec<(Path, f64)> = std::mem::take(&mut a.holes)
            .into_iter()
            .zip(std::mem::take(&mut a.hole_px))
            .zip(&over[i])
            .filter(|(_, over)| !**over)
            .map(|(h, _)| h)
            .collect();
        (a.holes, a.hole_px) = keep.into_iter().unzip();
        a
    };
    for &c in order {
        let Some(choice) = choices.get(c as usize) else {
            continue;
        };
        let mut todo: Vec<(usize, Point)> = areas
            .iter()
            .enumerate()
            .filter(|(_, a)| a.color == c)
            .filter_map(|(i, a)| Some((i, a.outer.control_bbox()?.center())))
            .collect();
        while !todo.is_empty() {
            if stop() {
                return None;
            }
            let k = pen.map_or(0, |p| {
                (0..todo.len())
                    .min_by(|&i, &j| todo[i].1.distance(p).total_cmp(&todo[j].1.distance(p)))
                    .unwrap_or(0)
            });
            let (i, center) = todo.remove(k);
            pen = Some(center);
            // A line of letters sews as lettering where its first letter
            // comes; its other letters are done with it.
            if let Some(t) = text[i].filter(|t| !no_letters.contains(t)) {
                let members: Vec<usize> = (0..areas.len()).filter(|&j| text[j] == Some(t)).collect();
                match text_lettering(&members.iter().map(|&j| kept(j)).collect::<Vec<_>>()) {
                    Some(kinds) => {
                        todo.retain(|(j, _)| text[*j] != Some(t));
                        if let Some(last) = members.last().and_then(|&j| areas[j].outer.control_bbox()) {
                            pen = Some(last.center());
                        }
                        out.extend(kinds.into_iter().map(|kind| SmartObject { color: c, kind }));
                        continue;
                    }
                    // Its letters sew as areas.
                    None => no_letters.push(t),
                }
            }
            let a = kept(i);
            let color = color_of(c);
            if line[i] {
                let kinds = if a.width_px * mm_per_px < LINE_RUN_MAX_MM {
                    center_run(&a, mm_per_px, current)
                } else {
                    let c = columns(&a, current);
                    if c.is_empty() {
                        click::objects(&a.outer, &a.holes, ClickStitch::Satin, current)
                    } else {
                        c
                    }
                };
                if !kinds.is_empty() {
                    lines.extend(kinds.into_iter().map(|kind| SmartObject { color: c, kind }));
                    continue;
                }
            }
            let mut kinds = area_objects(&a, choice.stitch, color, spec, mm_per_px, current);
            if spec.fill_angles {
                for kind in &mut kinds {
                    if let ObjectKind::Fill { params, .. } = kind {
                        let taken: Vec<f64> = near
                            .get(&a.index)
                            .into_iter()
                            .flatten()
                            .filter_map(|b| angles.get(b).copied())
                            .collect();
                        params.angle_deg = choose_angle(long_axis_deg(&a).unwrap_or(params.angle_deg), &taken);
                        angles.insert(a.index, params.angle_deg);
                    }
                }
            }
            for kind in kinds {
                out.push(SmartObject { color: c, kind });
            }
        }
    }
    out.extend(lines);
    Some(out)
}

/// The areas of `map` with a hole that [`with_edges`] gave back (a palette
/// color from `from` on, ADR 0198) that take the color round them, each
/// with that color: all but the holes in an area that is a letter of a
/// line of text (`text` of the traced areas `areas`) or artwork, whose own
/// color does not go into that area by the `choices`.
fn counters_to_fill(
    map: &autotrace::AreaMap,
    areas: &[Area],
    text: &[Option<usize>],
    choices: &[ColorChoice],
    from: u16,
) -> HashMap<usize, u16> {
    let to = final_colors(choices);
    let keep: std::collections::HashSet<usize> = areas
        .iter()
        .zip(text)
        .filter(|(a, t)| {
            t.is_some()
                || choices
                    .get(a.color as usize)
                    .is_some_and(|c| c.stitch == SmartStitch::Artwork)
        })
        .map(|(a, _)| a.index)
        .collect();
    let mut round: HashMap<usize, Vec<usize>> = HashMap::new();
    for (a, b) in map.touching() {
        round.entry(a).or_default().push(b);
        round.entry(b).or_default().push(a);
    }
    let mut out = HashMap::new();
    for i in 0..map.len() {
        let c = map.color(i);
        if c < from || c == NONE {
            continue;
        }
        let Some(&e) = round.get(&i).and_then(|r| r.first()) else {
            continue;
        };
        let outside = map.color(e);
        let merged_in = to.get(usize::from(c - from)).copied().flatten() == Some(outside);
        if round[&i].len() == 1 && keep.contains(&e) && !merged_in {
            continue;
        }
        out.insert(i, outside);
    }
    out
}

/// A letter of text is at least this high, mm: smaller text is below the
/// detail of a picture.
const TEXT_MIN_MM: f64 = 2.0;
/// ...at most this high, mm...
const TEXT_MAX_MM: f64 = 60.0;
/// ...its strokes are at most this part of its height (a letter is strokes,
/// a round blob is not)...
const TEXT_STROKE_MAX: f64 = 0.35;
/// ...and it is at most this many times as wide as high (one letter, or two
/// that touch: two wide letters, as "mm", are almost three; ADR 0200).
const TEXT_WIDE_MAX: f64 = 3.0;
/// Two letters of a line overlap in height by at least this part of the
/// lower one...
const TEXT_OVERLAP: f64 = 0.5;
/// ...their heights are at most this many times apart...
const TEXT_HEIGHT_RATIO: f64 = 2.0;
/// ...their strokes too...
const TEXT_STROKE_RATIO: f64 = 1.8;
/// ...and the gap between them is at most this part of the higher one (the
/// space between two words).
const TEXT_GAP: f64 = 0.8;
/// A line of text has at least this many letters...
const TEXT_MIN_LETTERS: usize = 3;
/// ...or it is a word of this many letters (ADR 0200) in the color of a
/// line of text of the picture...
const TEXT_PAIR: usize = 2;
/// ...whose bottoms are at most this part of the higher letter apart (on
/// one baseline).
const TEXT_PAIR_BASELINE: f64 = 0.1;
/// The strokes of each letter of a pair, and of the letters of a line on
/// average, are at least this part of their height: the thin lines of a
/// drawing and the long areas of its hair are not letters (ADR 0209).
const TEXT_STROKE_MIN: f64 = 0.1;
/// Lines at a slant of at most this many degrees are found (ADR 0203)...
const TEXT_SLANT: f64 = 45.0;
/// ...in frames turned in steps of this many degrees...
const TEXT_SLANT_STEP: f64 = 5.0;
/// ...and a chain of them is a line at a slant if it has at least this many
/// letters...
const TEXT_SLANT_LETTERS: usize = 4;
/// ...whose centers are at most this part of their height from one
/// straight line.
const TEXT_SLANT_FIT: f64 = 0.25;
/// The letters of a line are on average at least this part of their height
/// wide: parallel strokes (hatching) are not text.
const TEXT_WIDE_MIN: f64 = 0.3;
/// A mark (the dot of an i, an accent) is at most this part of the height
/// of the letters of its line, and it is over or under one of them.
const TEXT_MARK: f64 = 0.6;

/// The lines of text in `areas` (in mm; only the `eligible` areas): for
/// each area, the number of its line, or `None` if it is not a letter of a
/// line (ADR 0195, 0200). A letter is an area of strokes ([`TEXT_MIN_MM`]
/// to [`TEXT_MAX_MM`] high, [`TEXT_STROKE_MAX`], [`TEXT_WIDE_MAX`]) at most
/// `stroke_max_mm` wide (the widest satin: wider letters sew as fills); two
/// letters of one color are neighbors on a line if their heights overlap
/// ([`TEXT_OVERLAP`]), their sizes are near ([`TEXT_HEIGHT_RATIO`],
/// [`TEXT_STROKE_RATIO`]) and the gap between them is small ([`TEXT_GAP`]);
/// a chain of neighbors is a line if it has [`TEXT_MIN_LETTERS`] letters or
/// more that are wide enough ([`TEXT_WIDE_MIN`]) and have strokes wide
/// enough ([`TEXT_STROKE_MIN`]), or if it is a pair on one baseline in the
/// color of such a line ([`TEXT_PAIR_BASELINE`]). Small areas over or
/// under a letter of a line are its marks ([`TEXT_MARK`]). A line can
/// curve (the text round a badge): each pair of neighbors is checked.
fn text_lines(areas: &[Area], eligible: &[bool], mm_per_px: f64, stroke_max_mm: f64) -> Vec<Option<usize>> {
    struct Cand {
        i: usize,
        b: BBox,
        stroke: f64,
    }
    let boxes: Vec<Option<BBox>> = areas.iter().map(|a| a.outer.control_bbox()).collect();
    let cands: Vec<Cand> = (0..areas.len())
        .filter(|&i| eligible[i] && areas[i].holes.len() <= SATIN_MAX_HOLES)
        .filter_map(|i| {
            let b = boxes[i]?;
            let (w, h) = (b.width(), b.height());
            let stroke = areas[i].width_px * mm_per_px;
            ((TEXT_MIN_MM..=TEXT_MAX_MM).contains(&h)
                && stroke <= TEXT_STROKE_MAX * h
                && stroke <= stroke_max_mm
                && w <= TEXT_WIDE_MAX * h)
                .then_some(Cand { i, b, stroke })
        })
        .collect();
    let near = |a: &Cand, b: &Cand| {
        let (ha, hb) = (a.b.height(), b.b.height());
        let overlap = a.b.max.y.min(b.b.max.y) - a.b.min.y.max(b.b.min.y);
        let gap = (b.b.min.x - a.b.max.x).max(a.b.min.x - b.b.max.x);
        areas[a.i].color == areas[b.i].color
            && overlap >= TEXT_OVERLAP * ha.min(hb)
            && ha.max(hb) <= TEXT_HEIGHT_RATIO * ha.min(hb)
            && a.stroke.max(b.stroke) <= TEXT_STROKE_RATIO * a.stroke.min(b.stroke).max(1e-9)
            && gap <= TEXT_GAP * ha.max(hb)
    };
    // Chains of neighbors (union-find, with no recursion).
    let mut parent: Vec<usize> = (0..cands.len()).collect();
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    for a in 0..cands.len() {
        for b in a + 1..cands.len() {
            if near(&cands[a], &cands[b]) {
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                parent[ra] = rb;
            }
        }
    }
    let mut chains: HashMap<usize, Vec<usize>> = HashMap::new();
    for k in 0..cands.len() {
        let r = root(&mut parent, k);
        chains.entry(r).or_default().push(k);
    }
    let rings: Vec<Vec<Point>> = cands
        .iter()
        .map(|c| {
            areas[c.i]
                .outer
                .flatten(FLATTEN_MM)
                .into_iter()
                .flat_map(|l| l.points)
                .collect()
        })
        .collect();
    // The letters are wide enough along the line through their centers
    // (ADR 0203: hatching at a slant has boxes as wide as letters).
    let wide_enough = |chain: &[usize]| {
        let centers: Vec<Point> = chain.iter().map(|&k| cands[k].b.center()).collect();
        let u = line_direction(&centers);
        let v = Point::new(-u.y, u.x);
        chain
            .iter()
            .map(|&k| {
                let span = |d: Point| {
                    let (lo, hi) = rings[k]
                        .iter()
                        .map(|p| p.dot(d))
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
                    hi - lo
                };
                span(u) / span(v).max(1e-9)
            })
            .sum::<f64>()
            / chain.len() as f64
            >= TEXT_WIDE_MIN
    };
    // The strokes of the letters are on average wide enough for their
    // height (ADR 0209: large areas of hair, side by side, passed all the
    // other checks).
    let strokes_enough = |chain: &[usize]| {
        chain
            .iter()
            .map(|&k| cands[k].stroke / cands[k].b.height().max(1e-9))
            .sum::<f64>()
            / chain.len() as f64
            >= TEXT_STROKE_MIN
    };
    let chains: Vec<Vec<usize>> = chains
        .into_values()
        .filter(|c| c.len() >= TEXT_PAIR && wide_enough(c) && strokes_enough(c))
        .collect();
    // Lines at a slant (ADR 0203). A line at a slant takes its letters from
    // the lines and pairs above if it is longer than each of them (a line
    // at a small slant is the same line).
    let info: Vec<(u16, f64)> = cands.iter().map(|c| (areas[c.i].color, c.stroke)).collect();
    let mut chain_of = vec![usize::MAX; cands.len()];
    for (n, c) in chains.iter().enumerate() {
        for &k in c {
            chain_of[k] = n;
        }
    }
    let mut lost = vec![false; chains.len()];
    let mut slanted = Vec::new();
    for s in slanted_lines(&rings, &info).into_iter().filter(|s| strokes_enough(s)) {
        let touched: Vec<usize> = s.iter().map(|&k| chain_of[k]).filter(|&n| n != usize::MAX).collect();
        if touched.iter().all(|&n| chains[n].len() < s.len()) {
            for n in touched {
                lost[n] = true;
            }
            slanted.push(s);
        }
    }
    let mut chains: Vec<Vec<usize>> = chains
        .into_iter()
        .zip(lost)
        .filter_map(|(c, lost)| (!lost).then_some(c))
        .collect();
    chains.extend(slanted);
    chains.sort_by_key(|c| cands[c[0]].i);
    // A pair is a word only on the baseline, with the strokes of letters,
    // and in the color of a line of text.
    let line_colors: Vec<u16> = chains
        .iter()
        .filter(|c| c.len() >= TEXT_MIN_LETTERS)
        .map(|c| areas[cands[c[0]].i].color)
        .collect();
    chains.retain(|c| {
        let [a, b] = c[..] else { return true };
        let (a, b) = (&cands[a], &cands[b]);
        let h = a.b.height().max(b.b.height());
        (a.b.max.y - b.b.max.y).abs() <= TEXT_PAIR_BASELINE * h
            && [a, b].iter().all(|c| c.stroke >= TEXT_STROKE_MIN * c.b.height())
            && line_colors.contains(&areas[a.i].color)
    });
    let mut out = vec![None; areas.len()];
    let mut n = 0;
    for chain in chains {
        for &k in &chain {
            out[cands[k].i] = Some(n);
        }
        // The marks: small areas of the color over or under a letter.
        let mut heights: Vec<f64> = chain.iter().map(|&k| cands[k].b.height()).collect();
        heights.sort_by(f64::total_cmp);
        let h = heights[heights.len() / 2];
        let color = areas[cands[chain[0]].i].color;
        for (j, a) in areas.iter().enumerate() {
            let Some(m) = boxes[j] else { continue };
            if out[j].is_some() || !eligible[j] || a.color != color || m.width().max(m.height()) > TEXT_MARK * h {
                continue;
            }
            let c = m.center();
            let on = chain.iter().any(|&k| {
                let b = &cands[k].b;
                c.x >= b.min.x - 0.2 * h && c.x <= b.max.x + 0.2 * h && c.y >= b.min.y - h && c.y <= b.max.y + 0.5 * h
            });
            if on {
                out[j] = Some(n);
            }
        }
        n += 1;
    }
    out
}

/// The direction of the straight line of least squares through `points` (a
/// unit vector to the right; along the X axis for one point or a cluster).
fn line_direction(points: &[Point]) -> Point {
    let m = points.iter().fold(Point::ZERO, |s, &p| s + p) * (1.0 / points.len().max(1) as f64);
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for p in points {
        let d = *p - m;
        (sxx, sxy, syy) = (sxx + d.x * d.x, sxy + d.x * d.y, syy + d.y * d.y);
    }
    let half = (sxx - syy) / 2.0;
    let most = (sxx + syy) / 2.0 + (half * half + sxy * sxy).sqrt();
    let dir = if sxy.abs() > 1e-12 {
        Point::new(sxy, most - sxx)
    } else if sxx >= syy {
        Point::new(1.0, 0.0)
    } else {
        Point::new(0.0, 1.0)
    };
    let u = dir.normalized().unwrap_or(Point::new(1.0, 0.0));
    if u.x < 0.0 { -u } else { u }
}

/// The lines at a slant (ADR 0203) of the letters with the outlines `rings`
/// (in mm) and the color and stroke width of each, `info`: the chains of
/// letters as indexes. In frames turned in steps of [`TEXT_SLANT_STEP`] up
/// to [`TEXT_SLANT`], the letters are compared as in a line (their extents
/// along the frame and across it). A chain of one frame is a line if it has
/// [`TEXT_SLANT_LETTERS`] or more letters that are wide enough
/// ([`TEXT_WIDE_MIN`]) and whose centers are at most [`TEXT_SLANT_FIT`] of
/// their height from one straight line, which is at most one step from the
/// frame. The longer chains (then the smaller
/// slants) are taken first, and a letter is in one line only.
fn slanted_lines(rings: &[Vec<Point>], info: &[(u16, f64)]) -> Vec<Vec<usize>> {
    let n = rings.len();
    let steps = (TEXT_SLANT / TEXT_SLANT_STEP).round() as i32;
    // (letters, slant in steps, fit) of each chain that is a line.
    let mut found: Vec<(Vec<usize>, i32, f64)> = Vec::new();
    for step in (-steps..=steps).filter(|&s| s != 0) {
        let deg = f64::from(step) * TEXT_SLANT_STEP;
        let u = Point::new(math::cos(deg.to_radians()), math::sin(deg.to_radians()));
        let v = Point::new(-u.y, u.x);
        // The extents of each letter along u and v.
        let ext: Vec<[(f64, f64); 2]> = rings
            .iter()
            .map(|r| {
                let span = |d: Point| {
                    r.iter()
                        .map(|p| p.dot(d))
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)))
                };
                [span(u), span(v)]
            })
            .collect();
        let len = |e: (f64, f64)| e.1 - e.0;
        let letter = |k: usize| {
            let [w, h] = [len(ext[k][0]), len(ext[k][1])];
            rings[k].len() >= 3 && info[k].1 <= TEXT_STROKE_MAX * h && w <= TEXT_WIDE_MAX * h
        };
        let near = |a: usize, b: usize| {
            let ((ca, sa), (cb, sb)) = (info[a], info[b]);
            let ([ua, va], [ub, vb]) = (ext[a], ext[b]);
            let (ha, hb) = (len(va), len(vb));
            let overlap = va.1.min(vb.1) - va.0.max(vb.0);
            let gap = (ub.0 - ua.1).max(ua.0 - ub.1);
            ca == cb
                && sa.max(sb) <= TEXT_STROKE_RATIO * sa.min(sb).max(1e-9)
                && overlap >= TEXT_OVERLAP * ha.min(hb)
                && ha.max(hb) <= TEXT_HEIGHT_RATIO * ha.min(hb)
                && gap <= TEXT_GAP * ha.max(hb)
        };
        let live: Vec<usize> = (0..n).filter(|&k| letter(k)).collect();
        let mut parent: Vec<usize> = (0..n).collect();
        let root = |parent: &mut Vec<usize>, mut k: usize| {
            while parent[k] != k {
                parent[k] = parent[parent[k]];
                k = parent[k];
            }
            k
        };
        for (x, &a) in live.iter().enumerate() {
            for &b in &live[x + 1..] {
                if near(a, b) {
                    let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                    parent[ra] = rb;
                }
            }
        }
        let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
        for &k in &live {
            let r = root(&mut parent, k);
            groups.entry(r).or_default().push(k);
        }
        for mut chain in groups.into_values().filter(|c| c.len() >= TEXT_SLANT_LETTERS) {
            let wide = chain
                .iter()
                .map(|&k| len(ext[k][0]) / len(ext[k][1]).max(1e-9))
                .sum::<f64>()
                / chain.len() as f64;
            if wide < TEXT_WIDE_MIN {
                continue;
            }
            // The centers in the frame, and the straight line of least
            // squares through them.
            let cs: Vec<(f64, f64)> = chain
                .iter()
                .map(|&k| ((ext[k][0].0 + ext[k][0].1) / 2.0, (ext[k][1].0 + ext[k][1].1) / 2.0))
                .collect();
            let m = cs.len() as f64;
            let (mx, my) = cs.iter().fold((0.0, 0.0), |(x, y), c| (x + c.0 / m, y + c.1 / m));
            let (sxx, sxy) = cs.iter().fold((0.0, 0.0), |(a, b), c| {
                (a + (c.0 - mx) * (c.0 - mx), b + (c.0 - mx) * (c.1 - my))
            });
            let slope = if sxx > 1e-12 { sxy / sxx } else { 0.0 };
            let mut hs: Vec<f64> = chain.iter().map(|&k| len(ext[k][1])).collect();
            hs.sort_by(f64::total_cmp);
            let h = hs[hs.len() / 2];
            let fit = cs
                .iter()
                .map(|c| (c.1 - my - slope * (c.0 - mx)).abs())
                .fold(0.0, f64::max)
                / h;
            // The line goes along the frame (hatching across it is in
            // a line too, at the turn of a frame).
            if fit <= TEXT_SLANT_FIT && slope.abs() <= math::tan(TEXT_SLANT_STEP.to_radians()) {
                chain.sort_unstable();
                found.push((chain, step.abs(), fit));
            }
        }
    }
    found.sort_by(|a, b| {
        b.0.len()
            .cmp(&a.0.len())
            .then(a.1.cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
            .then(a.0.cmp(&b.0))
    });
    let mut used = vec![false; n];
    let mut out = Vec::new();
    for (chain, ..) in found {
        if chain.iter().all(|&k| !used[k]) {
            for &k in &chain {
                used[k] = true;
            }
            out.push(chain);
        }
    }
    out
}

/// The lettering from shapes of the areas of a line of text (in mm, ADR
/// 0195): the steps of Lettering from Shapes (`emb_letter::shape_letters`:
/// the letters with their marks, the split into strokes, the stroke finder,
/// the ends and the route). `None` if no letter is made.
fn text_lettering(areas: &[Area]) -> Option<Vec<ObjectKind>> {
    let shapes: Vec<Vec<Vec<Point>>> = areas
        .iter()
        .map(|a| {
            std::iter::once(&a.outer)
                .chain(&a.holes)
                .flat_map(|p| p.flatten(FLATTEN_MM))
                .map(|l| l.points)
                .filter(|r| r.len() >= 3)
                .collect()
        })
        .collect();
    let groups = emb_letter::shape_letters::find_letters(&shapes);
    let made = emb_letter::shape_letters::make_letters(
        &groups,
        &std::sync::atomic::AtomicBool::new(false),
        &std::sync::atomic::AtomicUsize::new(0),
    )?;
    let kinds: Vec<ObjectKind> = groups
        .iter()
        .zip(made)
        .filter(|(_, letters)| !letters.letters.is_empty())
        .map(|(g, letters)| {
            let mut l = emb_model::Lettering::of_shapes(letters, g.origin);
            emb_letter::relayout_shapes(&mut l);
            ObjectKind::Lettering(Box::new(l))
        })
        .collect();
    (!kinds.is_empty()).then_some(kinds)
}

/// A run along the middle of an area: a triple (bean) run if the area is
/// [`BEAN_MIN_MM`] wide or more, so the line is as wide as it is drawn.
fn center_run(a: &Area, mm_per_px: f64, current: &CurrentProperties) -> Vec<ObjectKind> {
    let mut kinds = click::objects(&a.outer, &a.holes, ClickStitch::CenterLine, current);
    if a.width_px * mm_per_px >= BEAN_MIN_MM {
        for k in &mut kinds {
            if let ObjectKind::Running { params, .. } = k {
                params.repeats = 3;
            }
        }
    }
    kinds
}

/// A long area narrower than [`LINE_RUN_MAX_MM`], of any color.
fn is_thin_line(a: &Area, mm_per_px: f64) -> bool {
    let width = a.width_px * mm_per_px;
    let length = a.pixels as f64 * mm_per_px * mm_per_px / width.max(1e-9);
    width < LINE_RUN_MAX_MM && length >= LINE_RATIO * width
}

/// Line art (see the module notes): a thin, long, dark area.
fn is_line(a: &Area, color: Rgb, mm_per_px: f64) -> bool {
    let width = a.width_px * mm_per_px;
    let length = a.pixels as f64 * mm_per_px * mm_per_px / width.max(1e-9);
    width <= LINE_MAX_MM && length >= LINE_RATIO * width && emb_model::Lab::of(color).l <= LINE_DARK_L
}

/// For each area (in mm) and each of its holes: `true` if the area sews
/// over the hole, because the hole is at most `max_mm2` and the areas in it
/// fill it (by their pixels) and sew later (by the `rank` of each area in the sew order;
/// `None`: left out). A hole with an area that sews earlier, that is left
/// out, or with clear pixels stays a hole.
fn layered_holes(areas: &[Area], rank: &[Option<usize>], mm_per_px: f64, max_mm2: f64) -> Vec<Vec<bool>> {
    let cell = |p: Point| {
        (
            (p.x / DETAIL_CELL_MM).floor() as i64,
            (p.y / DETAIL_CELL_MM).floor() as i64,
        )
    };
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, a) in areas.iter().enumerate() {
        grid.entry(cell(a.inside)).or_default().push(i);
    }
    let px_mm2 = mm_per_px * mm_per_px;
    areas
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let Some(ra) = rank[i] else {
                return vec![false; a.holes.len()];
            };
            a.holes
                .iter()
                .zip(&a.hole_px)
                .map(|(h, &px)| {
                    let Some(ring) = h.flatten(FLATTEN_MM).into_iter().next().map(|p| p.points) else {
                        return false;
                    };
                    let hole_mm2 = px * px_mm2;
                    let Some(bb) = BBox::from_points(ring.iter().copied()) else {
                        return false;
                    };
                    if max_mm2 <= 0.0 || hole_mm2 > max_mm2 || hole_mm2 <= 0.0 {
                        return false;
                    }
                    let ((x0, y0), (x1, y1)) = (cell(bb.min), cell(bb.max));
                    let mut filled = 0.0;
                    for cx in x0..=x1 {
                        for cy in y0..=y1 {
                            for &b in grid.get(&(cx, cy)).into_iter().flatten() {
                                let d = &areas[b];
                                if !bb.contains(d.inside) || !region::ring_contains(&ring, d.inside) {
                                    continue;
                                }
                                if rank[b].is_none_or(|rb| rb <= ra) {
                                    return false;
                                }
                                filled += d.pixels as f64 * px_mm2;
                            }
                        }
                    }
                    // Areas under 4 pixels are not traced.
                    filled >= 0.95 * hole_mm2
                })
                .collect()
        })
        .collect()
}

/// The direction of the long axis of an area in mm, in degrees in
/// (-90, 90] (as the fill angle: 0 along X), or `None` if the area is about
/// as long as it is wide.
fn long_axis_deg(a: &Area) -> Option<f64> {
    let rings = rings(a);
    let o = *rings.first()?.first()?;
    // Area, first and second moments (outline +, holes -), about `o`.
    let (mut m, mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, ring) in rings.iter().enumerate() {
        let signed = region::ring_signed_area(ring);
        let f = if (signed > 0.0) == (i == 0) { 1.0 } else { -1.0 };
        let n = ring.len();
        for k in 0..n {
            let (p, q) = (ring[k] - o, ring[(k + 1) % n] - o);
            let c = f * (p.x * q.y - q.x * p.y);
            m += c / 2.0;
            sx += (p.x + q.x) * c / 6.0;
            sy += (p.y + q.y) * c / 6.0;
            sxx += (p.x * p.x + p.x * q.x + q.x * q.x) * c / 12.0;
            syy += (p.y * p.y + p.y * q.y + q.y * q.y) * c / 12.0;
            sxy += (p.x * q.y + 2.0 * p.x * p.y + 2.0 * q.x * q.y + q.x * p.y) * c / 24.0;
        }
    }
    if m.abs() < 1e-9 {
        return None;
    }
    let (cx, cy) = (sx / m, sy / m);
    let (vxx, vyy, vxy) = (sxx / m - cx * cx, syy / m - cy * cy, sxy / m - cx * cy);
    let half = (vxx - vyy) / 2.0;
    let root = (half * half + vxy * vxy).sqrt();
    let (l1, l2) = ((vxx + vyy) / 2.0 + root, (vxx + vyy) / 2.0 - root);
    if l2 > 0.0 && l1 < LONG_RATIO * LONG_RATIO * l2 {
        return None;
    }
    Some(normal_deg(math::to_degrees(math::atan2(2.0 * vxy, vxx - vyy)) / 2.0))
}

/// An angle as a fill angle: in (-90, 90].
fn normal_deg(a: f64) -> f64 {
    let a = (a + 90.0).rem_euclid(180.0) - 90.0;
    if a <= -90.0 { a + 180.0 } else { a }
}

/// The fill angle nearest to `wanted` that is at least [`ANGLE_APART_DEG`]
/// from each angle of `taken` (fills that touch); if none is, the one
/// farthest from them.
fn choose_angle(wanted: f64, taken: &[f64]) -> f64 {
    let apart = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(180.0);
        d.min(180.0 - d)
    };
    let least = |a: f64| taken.iter().map(|&t| apart(a, t)).fold(f64::INFINITY, f64::min);
    let tries = [0.0, 30.0, -30.0, 45.0, -45.0, 60.0, -60.0, 90.0].map(|d| normal_deg(wanted + d));
    tries
        .iter()
        .copied()
        .find(|&a| least(a) >= ANGLE_APART_DEG - 1e-9)
        .unwrap_or_else(|| {
            tries
                .into_iter()
                .max_by(|&a, &b| least(a).total_cmp(&least(b)))
                .unwrap_or(wanted)
        })
}

/// The rings of an area in mm: the outline, then the holes.
fn rings(a: &Area) -> Vec<Vec<Point>> {
    std::iter::once(&a.outer)
        .chain(&a.holes)
        .filter_map(|p| p.flatten(FLATTEN_MM).into_iter().next())
        .map(|pl| pl.points)
        .filter(|r| r.len() >= 3)
        .collect()
}

/// The mean width of an area (from the distance map of its pixels, so a
/// ragged edge does not make it narrow) and its length (its area over the
/// width), in mm; `mm_per_px` is the size of a picture pixel.
fn width_and_length(a: &Area, mm_per_px: f64) -> (f64, f64) {
    let width = a.width_px * mm_per_px;
    let area = a.pixels as f64 * mm_per_px * mm_per_px;
    if width <= 0.0 {
        return (0.0, 0.0);
    }
    (width, area / width)
}

fn area_objects(
    a: &Area,
    how: SmartStitch,
    color: Rgb,
    spec: &SmartSpec,
    mm_per_px: f64,
    current: &CurrentProperties,
) -> Vec<ObjectKind> {
    let satin = || columns(a, current);
    let small = a.pixels as f64 * mm_per_px * mm_per_px < spec.small_mm2;
    // A thin, long line of any color: a satin this narrow sews wider than
    // the line, so a run along its middle.
    if how == SmartStitch::Auto && spec.line_art && is_thin_line(a, mm_per_px) {
        let run = center_run(a, mm_per_px, current);
        if !run.is_empty() {
            return run;
        }
    }
    if small && how == SmartStitch::Auto {
        let line = if a.width_px * mm_per_px < RUN_MAX_MM {
            center_run(a, mm_per_px, current)
        } else {
            satin()
        };
        if !line.is_empty() {
            return line;
        }
    }
    let mut kinds = area_kinds(a, how, color, spec, mm_per_px, current);
    // A small fill has no underlay: it would make a hard knot.
    if small {
        for k in &mut kinds {
            if let ObjectKind::Fill { params, .. } = k {
                params.underlay = Underlay::None;
            }
        }
    }
    kinds
}

/// The objects of an area as its stitch choice says.
fn area_kinds(
    a: &Area,
    how: SmartStitch,
    color: Rgb,
    spec: &SmartSpec,
    mm_per_px: f64,
    current: &CurrentProperties,
) -> Vec<ObjectKind> {
    let satin = || columns(a, current);
    match how {
        SmartStitch::Artwork => vec![ObjectKind::Vector {
            path: a.path(),
            style: VectorStyle::filled(color),
        }],
        SmartStitch::Outline => click::objects(&a.outer, &a.holes, ClickStitch::Outline, current),
        SmartStitch::Fill => vec![grown_fill(a, spec.overlap_mm, current)],
        SmartStitch::Satin => {
            let s = satin();
            if s.is_empty() {
                vec![grown_fill(a, spec.overlap_mm, current)]
            } else {
                s
            }
        }
        SmartStitch::Auto => {
            let (width, length) = width_and_length(a, mm_per_px);
            let s = if width <= spec.satin_max_mm && length >= 3.0 * width && a.holes.len() <= SATIN_MAX_HOLES {
                satin()
            } else {
                Vec::new()
            };
            if s.is_empty() {
                vec![grown_fill(a, spec.overlap_mm, current)]
            } else {
                s
            }
        }
    }
}

/// The satin columns of an area as Convert to Satin makes them (ADR 0189):
/// one column if one sews the area well, else the columns of its strokes
/// with the steps of lettering from shapes (the split, the ends, the route
/// with travel runs), if they cover the area. Empty if no column sews it.
fn columns(a: &Area, current: &CurrentProperties) -> Vec<ObjectKind> {
    let fill = ObjectKind::Fill {
        outer: a.outer.clone(),
        holes: a.holes.clone(),
        params: current.fill.clone(),
    };
    match emb_letter::satin_columns::convert(&fill, ConvertTo::Satin, current, 0.0) {
        // An area is one region: a fill in the result is a region with no
        // columns.
        Some(made) if !made.iter().any(|k| matches!(k, ObjectKind::Fill { .. })) => made,
        _ => Vec::new(),
    }
}

/// A fill of the area, grown by half of `overlap_mm`.
fn grown_fill(a: &Area, overlap_mm: f64, current: &CurrentProperties) -> ObjectKind {
    let plain = || ObjectKind::Fill {
        outer: a.outer.clone(),
        holes: a.holes.clone(),
        params: current.fill.clone(),
    };
    if overlap_mm <= 0.0 {
        return plain();
    }
    let mut rs = rings(a).into_iter();
    let Some(outer) = rs.next() else { return plain() };
    let area = [Region {
        outer,
        holes: rs.collect(),
    }];
    let grown = region::offset(&area, overlap_mm / 2.0, Join::Round);
    if grown.is_empty() {
        return plain();
    }
    let outers: Vec<Path> = grown.iter().map(|g| Path::polygon(&g.outer)).collect();
    ObjectKind::Fill {
        outer: Path::joined(&outers),
        holes: grown
            .iter()
            .flat_map(|g| g.holes.iter().map(|h| Path::polygon(h)))
            .collect(),
        params: current.fill.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reduce::{ReduceSpec, reduce};

    /// White, with a big red disk and a thin blue bar.
    fn picture() -> RgbaImage {
        RgbaImage::from_fn(200, 100, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if (fx - 50.0).hypot(fy - 50.0) < 40.0 {
                Rgba([200, 20, 30, 255])
            } else if (110..190).contains(&x) && (45..55).contains(&y) {
                Rgba([20, 40, 200, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        })
    }

    #[test]
    fn resample_keeps_clear_edges_clean() {
        // Red on a clear background whose hidden color is green.
        let img = RgbaImage::from_fn(40, 40, |x, _| {
            if x < 20 {
                Rgba([200, 0, 0, 255])
            } else {
                Rgba([0, 255, 0, 0])
            }
        });
        let small = resample(&img, 10);
        assert_eq!(small.dimensions(), (10, 10));
        for p in small.pixels() {
            assert!(p[3] == 0 || (p[3] == 255 && p[1] == 0), "{p:?}");
        }
        assert_eq!(resample(&img, 40), img);
    }

    #[test]
    fn merges_and_left_out_colors() {
        let c = |keep, merge_into| ColorChoice {
            keep,
            merge_into,
            ..ColorChoice::default()
        };
        // 0 kept, 1 into 2, 2 into 0, 3 left out, 4 into 3 (left out), 5 into itself.
        let choices = [
            c(true, None),
            c(true, Some(2)),
            c(true, Some(0)),
            c(false, None),
            c(true, Some(3)),
            c(true, Some(5)),
        ];
        assert_eq!(
            final_colors(&choices),
            vec![Some(0), Some(0), Some(0), None, None, Some(5)]
        );
        // A loop stops.
        let looped = [c(true, Some(1)), c(true, Some(0))];
        assert_eq!(final_colors(&looped).len(), 2);
    }

    #[test]
    fn a_picture_becomes_a_fill_and_a_satin_in_order() {
        let r = reduce(
            &picture(),
            &ReduceSpec {
                colors: 3,
                ..ReduceSpec::default()
            },
        );
        let white = r.palette.iter().position(|c| c.0 > 240 && c.1 > 240).unwrap() as u16;
        let red = r.palette.iter().position(|c| c.0 > 150 && c.1 < 80).unwrap() as u16;
        let blue = r.palette.iter().position(|c| c.2 > 150 && c.0 < 80).unwrap() as u16;
        let mut choices = vec![ColorChoice::default(); r.palette.len()];
        choices[white as usize].keep = false;
        // 0.25 mm a pixel: the disk is 20 mm, the bar 20 x 2.5 mm.
        let t = Transform::scale(0.25, 0.25);
        let spec = SmartSpec::default();
        let current = CurrentProperties::default();
        let objs = digitize(&r, &t, &choices, &[blue, red, white], &spec, &current);
        assert_eq!(objs.len(), 2, "{objs:?}");
        assert!(matches!(objs[0].kind, ObjectKind::Satin { .. }) && objs[0].color == blue);
        let ObjectKind::Fill { outer, .. } = &objs[1].kind else {
            panic!("{:?}", objs[1].kind)
        };
        // The fill grew by half the overlap on each side.
        let width = |p: &Path| {
            emb_geom::BBox::from_points(p.flatten(0.01).into_iter().flat_map(|pl| pl.points))
                .unwrap()
                .width()
        };
        let w = width(outer);
        let plain = SmartSpec {
            overlap_mm: 0.0,
            ..spec
        };
        let objs0 = digitize(&r, &t, &choices, &[blue, red, white], &plain, &current);
        let ObjectKind::Fill { outer: outer0, .. } = &objs0[1].kind else {
            panic!("{:?}", objs0[1].kind)
        };
        let w0 = width(outer0);
        assert!((w - w0 - 0.3).abs() < 0.02 && (w0 - 20.0).abs() < 0.6, "{w} {w0}");
        // Merged into the red, the bar is part of a red area; as artwork, a vector.
        choices[blue as usize].merge_into = Some(red);
        let objs = digitize(&r, &t, &choices, &[red], &spec, &current);
        assert!(objs.iter().all(|o| o.color == red));
        choices[red as usize].stitch = SmartStitch::Artwork;
        let objs = digitize(&r, &t, &choices, &[red], &spec, &current);
        assert!(objs.iter().all(|o| matches!(o.kind, ObjectKind::Vector { .. })));
    }

    /// A clear picture with flat areas: `f` gives the color of a pixel.
    fn flat(w: u32, h: u32, f: impl Fn(u32, u32) -> Option<[u8; 3]>) -> Reduced {
        let img = RgbaImage::from_fn(w, h, |x, y| match f(x, y) {
            Some(c) => Rgba([c[0], c[1], c[2], 255]),
            None => Rgba([0, 0, 0, 0]),
        });
        crate::reduce::exact(&img, 8).unwrap()
    }

    fn holes(k: &ObjectKind) -> usize {
        match k {
            ObjectKind::Fill { holes, .. } => holes.len(),
            _ => usize::MAX,
        }
    }

    #[test]
    fn digitize_stops_at_its_stop_points() {
        let r = reduce(
            &picture(),
            &ReduceSpec {
                colors: 3,
                ..ReduceSpec::default()
            },
        );
        let order: Vec<u16> = (0..r.palette.len() as u16).collect();
        let choices = vec![ColorChoice::default(); r.palette.len()];
        let (t, spec, current) = (
            Transform::scale(0.25, 0.25),
            SmartSpec::default(),
            CurrentProperties::default(),
        );
        let asked = std::cell::Cell::new(0);
        let all = digitize_until(&r, &t, &choices, &order, &spec, &current, &|| {
            asked.set(asked.get() + 1);
            false
        })
        .unwrap();
        assert_eq!(all.len(), digitize(&r, &t, &choices, &order, &spec, &current).len());
        assert!(asked.get() >= 2, "after the trace and before each area");
        for n in 1..=2 {
            asked.set(0);
            let stopped = digitize_until(&r, &t, &choices, &order, &spec, &current, &|| {
                asked.set(asked.get() + 1);
                asked.get() >= n
            });
            assert!(stopped.is_none());
        }
    }

    #[test]
    fn small_details_sew_on_top_and_large_ones_stay_holes() {
        // 0.25 mm a pixel: a blue box 50 x 25 mm with a red square of 4 mm
        // (16 mm²) and a red square of 8 mm (64 mm²) in it.
        let r = flat(200, 100, |x, y| {
            let red =
                ((30..46).contains(&x) && (40..56).contains(&y)) || ((120..152).contains(&x) && (30..62).contains(&y));
            Some(if red { [200, 20, 20] } else { [20, 40, 200] })
        });
        let blue = r.palette.iter().position(|c| c.2 > 150).unwrap() as u16;
        let red = 1 - blue;
        let t = Transform::scale(0.25, 0.25);
        let choices = vec![ColorChoice::default(); 2];
        let current = CurrentProperties::default();
        let spec = SmartSpec::default();
        // Blue first: the small red square sews on it; the large one is a hole.
        let objs = digitize(&r, &t, &choices, &[blue, red], &spec, &current);
        assert_eq!(holes(&objs[0].kind), 1, "{:?}", objs[0].kind);
        // With no layers: two holes.
        let none = SmartSpec {
            layer_max_mm2: 0.0,
            ..spec
        };
        assert_eq!(
            holes(&digitize(&r, &t, &choices, &[blue, red], &none, &current)[0].kind),
            2
        );
        // Red first: a detail that sews before the area stays a hole.
        let objs = digitize(&r, &t, &choices, &[red, blue], &spec, &current);
        let b = objs.iter().find(|o| o.color == blue).unwrap();
        assert_eq!(holes(&b.kind), 2);
        // A clear hole (no color in it) stays a hole.
        let r = flat(200, 100, |x, y| {
            (!((30..46).contains(&x) && (40..56).contains(&y))).then_some([20, 40, 200])
        });
        let objs = digitize(&r, &t, &[ColorChoice::default()], &[0], &spec, &current);
        assert_eq!(holes(&objs[0].kind), 1);
    }

    fn angle(k: &ObjectKind) -> f64 {
        match k {
            ObjectKind::Fill { params, .. } => params.angle_deg,
            _ => panic!("{k:?}"),
        }
    }

    #[test]
    fn fills_sew_along_their_long_axis_and_touching_fills_differ() {
        let t = Transform::scale(0.25, 0.25);
        let current = CurrentProperties::default();
        let spec = SmartSpec::default();
        // A wide box (40 x 10 mm) and a tall one (10 x 20 mm) apart.
        let r = flat(300, 100, |x, y| {
            if (10..170).contains(&x) && (30..70).contains(&y) {
                Some([200, 20, 20])
            } else if (220..260).contains(&x) && (10..90).contains(&y) {
                Some([20, 40, 200])
            } else {
                None
            }
        });
        let choices = vec![
            ColorChoice {
                stitch: SmartStitch::Fill,
                ..ColorChoice::default()
            };
            2
        ];
        let objs = digitize(&r, &t, &choices, &[0, 1], &spec, &current);
        let red = objs.iter().find(|o| r.palette[o.color as usize].0 > 150).unwrap();
        let blue = objs.iter().find(|o| r.palette[o.color as usize].2 > 150).unwrap();
        assert!(angle(&red.kind).abs() < 1.0, "{}", angle(&red.kind));
        assert!((angle(&blue.kind) - 90.0).abs() < 1.0, "{}", angle(&blue.kind));
        // Two wide boxes that touch: the second is 30° or more from the first.
        let r = flat(200, 100, |x, y| {
            if !(10..190).contains(&x) || !(20..80).contains(&y) {
                None
            } else if y < 50 {
                Some([200, 20, 20])
            } else {
                Some([20, 40, 200])
            }
        });
        let objs = digitize(&r, &t, &choices, &[0, 1], &spec, &current);
        let (a, b) = (angle(&objs[0].kind), angle(&objs[1].kind));
        assert!(a.abs() < 1.0 && (b - a).abs() >= ANGLE_APART_DEG - 1e-6, "{a} {b}");
        // Off: the angle of the current fill settings.
        let off = SmartSpec {
            fill_angles: false,
            ..spec
        };
        let objs = digitize(&r, &t, &choices, &[0, 1], &off, &current);
        assert!(objs.iter().all(|o| angle(&o.kind) == current.fill.angle_deg));
        assert_eq!(choose_angle(10.0, &[0.0]), 40.0);
        assert_eq!(normal_deg(-90.0), 90.0);
        assert_eq!(normal_deg(135.0), -45.0);
    }

    /// The picture of `f` (a color or clear), as a picture file.
    fn art(w: u32, h: u32, f: impl Fn(u32, u32) -> Option<[u8; 3]>) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| match f(x, y) {
            Some(c) => Rgba([c[0], c[1], c[2], 255]),
            None => Rgba([0, 0, 0, 0]),
        })
    }

    #[test]
    fn the_counters_of_small_letters_come_back_in_letters_only() {
        // Four letters 6 mm high (a "P": a stem and a bowl with a counter
        // of 0.7 × 1.2 mm) on a line, and a block with a hole of the same
        // size under them, on a clear picture at 0.05 mm a pixel. At 0.3 mm
        // a pixel the Simplify step loses the holes (ADR 0198).
        let counter = |x: f64, y: f64, x0: f64, y0: f64| (x0..x0 + 0.7).contains(&x) && (y0..y0 + 1.2).contains(&y);
        let letter = |fx: f64, fy: f64, x0: f64| {
            let (x, y) = (fx - x0, fy - 2.0);
            (0.0..3.6).contains(&x) && (0.0..6.0).contains(&y) && (x < 1.4 || y < 3.6) && !counter(x, y, 2.15, 1.2)
        };
        let block =
            |fx: f64, fy: f64| (4.0..14.0).contains(&fx) && (10.0..15.0).contains(&fy) && !counter(fx, fy, 8.6, 12.0);
        let img = art(800, 320, |x, y| {
            let (fx, fy) = ((f64::from(x) + 0.5) / 20.0, (f64::from(y) + 0.5) / 20.0);
            let on = [2.0, 7.0, 12.0, 17.0].iter().any(|&x0| letter(fx, fy, x0)) || block(fx, fy);
            on.then_some([20, 20, 20])
        });
        let spec = SimplifySpec {
            pixel_mm: 0.3,
            colors: 1,
            speck_mm2: SPECK_PX * 0.09,
            clean_edges: true,
            denoise: 0,
            smooth: 1,
        };
        let r = simplify(&img, 40.0, &spec, None);
        let k = 40.0 / f64::from(r.width);
        let to_mm = Transform::scale(k, k);
        let (fine, fine_mm, fine_spec) = with_edges(&img, &r, &to_mm, &SmartSpec::default());
        // The palette a second time and one color for the clear holes.
        assert_eq!(fine_spec.counters_from, Some(1));
        assert_eq!(fine.palette.len(), 3);
        let px_mm = k * f64::from(r.width) / f64::from(fine.width);
        let holes_mm2 = fine.labels.iter().filter(|&&l| l == 2).count() as f64 * px_mm * px_mm;
        assert!((holes_mm2 - 5.0 * 0.84).abs() < 0.2 * 5.0 * 0.84, "{holes_mm2}");
        let current = CurrentProperties::default();
        let outlines = |objs: &[SmartObject]| -> (Vec<usize>, Vec<usize>) {
            let mut letters = Vec::new();
            let mut fill_holes = Vec::new();
            for o in objs {
                match &o.kind {
                    ObjectKind::Lettering(l) => {
                        letters.extend(l.shapes.iter().flat_map(|s| s.letters.iter().map(|l| l.outline.len())));
                    }
                    ObjectKind::Fill { holes, .. } => fill_holes.push(holes.len()),
                    _ => {}
                }
            }
            (letters, fill_holes)
        };
        // The letters have their counters; the block has no hole.
        let objs = digitize(&fine, &fine_mm, &[ColorChoice::default()], &[0], &fine_spec, &current);
        let (letters, fill_holes) = outlines(&objs);
        assert_eq!(letters, vec![2; 4], "{objs:?}");
        assert!(fill_holes.iter().all(|&h| h == 0), "{fill_holes:?}");
        // The grid of the detail has no counters.
        let objs = digitize(
            &r,
            &to_mm,
            &[ColorChoice::default()],
            &[0],
            &SmartSpec::default(),
            &current,
        );
        assert!(outlines(&objs).0.iter().all(|&n| n == 1));
        // A speck of 0.01 mm² is not a hole that comes back.
        let speck = art(800, 320, |x, y| {
            let (fx, fy) = ((f64::from(x) + 0.5) / 20.0, (f64::from(y) + 0.5) / 20.0);
            let solid = (4.0..14.0).contains(&fx) && (10.0..15.0).contains(&fy);
            let hole = (10.0..10.1).contains(&fx) && (11.0..11.1).contains(&fy);
            (solid && !hole).then_some([20, 20, 20])
        });
        let r = simplify(&speck, 40.0, &spec, None);
        let (_, _, s) = with_edges(&speck, &r, &Transform::scale(k, k), &SmartSpec::default());
        assert_eq!(s.counters_from, None);
    }

    #[test]
    fn the_edges_of_flat_art_come_from_the_picture() {
        // A black triangle 60 mm wide (0.1 mm a pixel) with corners at
        // (10, 25), (30, 5) and (50, 25) mm, and a red speck of 0.1 mm² on
        // the white, simplified at 0.4 mm a pixel (ADR 0197).
        let img = art(600, 300, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if (300..303).contains(&x) && (270..273).contains(&y) {
                Some([220, 20, 20])
            } else if fy < 250.0 && fy > 250.0 - (200.0 - (fx - 300.0).abs()) {
                Some([10, 10, 10])
            } else {
                Some([255, 255, 255])
            }
        });
        let spec = SimplifySpec {
            pixel_mm: 0.4,
            colors: 3,
            speck_mm2: 2.0,
            clean_edges: true,
            denoise: 0,
            smooth: 1,
        };
        let r = simplify(&img, 60.0, &spec, None);
        let k = 60.0 / f64::from(r.width);
        let to_mm = Transform::scale(k, k);
        let (fine, fine_mm, fine_spec) = with_edges(&img, &r, &to_mm, &SmartSpec::default());
        assert_eq!((fine.width, fine.height), (4 * r.width, 4 * r.height));
        // The colors stay; the hole labels come after them (ADR 0198).
        assert_eq!(fine.palette[..r.palette.len()], r.palette[..]);
        assert_eq!(fine_spec.trace.min_area_px, 16 * SmartSpec::default().trace.min_area_px);
        // The largest distance of the outline of the black area from the
        // sides of the triangle, in mm.
        let corners = [Point::new(10.0, 25.0), Point::new(30.0, 5.0), Point::new(50.0, 25.0)];
        let off = |r: &Reduced, t: &Transform| -> f64 {
            let black = autotrace::trace(r, &TraceSettings::default())
                .into_iter()
                .find(|a| r.palette[a.color as usize].0 < 100)
                .expect("the triangle");
            black
                .transformed(t)
                .outer
                .flatten(0.01)
                .iter()
                .flat_map(|pl| pl.points.clone())
                .map(|p| {
                    (0..3)
                        .map(|i| p.distance_to_segment(corners[i], corners[(i + 1) % 3]))
                        .fold(f64::MAX, f64::min)
                })
                .fold(0.0, f64::max)
        };
        let (coarse_off, fine_off) = (off(&r, &to_mm), off(&fine, &fine_mm));
        assert!(fine_off < 0.2, "{fine_off}");
        assert!(fine_off < 0.5 * coarse_off, "{fine_off} {coarse_off}");
        // The speck that Simplify removed does not come back.
        assert!(
            !r.labels
                .iter()
                .any(|&l| r.palette[l as usize].0 > 150 && r.palette[l as usize].1 < 100)
        );
        assert!(
            !fine
                .labels
                .iter()
                .any(|&l| fine.palette[l as usize].0 > 150 && fine.palette[l as usize].1 < 100)
        );
        // A picture as fine as its simplified picture stays as it is.
        let small = resample(&img, r.width);
        let (same, same_mm, _) = with_edges(&small, &r, &to_mm, &SmartSpec::default());
        assert_eq!((same.labels, same_mm), (r.labels.clone(), to_mm));
    }

    /// The areas of `img` (`width_mm` wide) at the detail and speck size `d`.
    fn areas_at(img: &RgbaImage, width_mm: f64, d: (f64, f64)) -> usize {
        let spec = SimplifySpec {
            pixel_mm: d.0,
            colors: 2,
            speck_mm2: d.1,
            clean_edges: true,
            denoise: 0,
            smooth: 0,
        };
        let r = simplify(img, width_mm, &spec, None);
        autotrace::trace_map(&r, &TraceSettings::default()).1.len()
    }

    #[test]
    fn the_detail_follows_the_thin_parts_of_flat_art() {
        // ADR 0195: twenty bars 1 mm wide and 6 mm high with gaps of
        // 0.4 mm (the letters of small text), at 0.1 mm a pixel. At the
        // detail of before (0.4 mm) the gaps go and the bars are one area;
        // the wizard chooses a finer detail, at which each bar is an area.
        let black = [10, 10, 10];
        let bars = art(300, 80, |x, y| {
            ((10..70).contains(&y) && x < 280 && x % 14 < 10).then_some(black)
        });
        let colors = crate::reduce::main_colors(&bars, 16).unwrap();
        let d = auto_detail(&bars, &colors, 0.1);
        assert!(d.0 < AUTO_DETAIL_MAX_MM, "{d:?}");
        assert_eq!(d.1, SPECK_PX * d.0 * d.0);
        assert_eq!(areas_at(&bars, 30.0, d), 20);
        assert!(areas_at(&bars, 30.0, (AUTO_DETAIL_MAX_MM, 2.0)) < 20);
        // Large shapes keep the detail of before.
        let blocks = art(300, 200, |x, y| {
            if x < 140 {
                Some([200, 30, 40])
            } else if y > 60 {
                Some([30, 60, 160])
            } else {
                None
            }
        });
        let colors = crate::reduce::main_colors(&blocks, 16).unwrap();
        assert_eq!(auto_detail(&blocks, &colors, 0.1), (AUTO_DETAIL_MAX_MM, 2.0));
        // A band of one-pixel stripes is noise, not detail: the same.
        let noisy = art(300, 200, |x, y| {
            let red = if (130..170).contains(&x) && y > 20 {
                x % 2 == 0
            } else {
                x < 150
            };
            Some(if red { [200, 30, 40] } else { [30, 60, 160] })
        });
        let colors = crate::reduce::main_colors(&noisy, 16).unwrap();
        assert!(ThinParts::of(&noisy, &colors).noise() > NOISE_SHARE);
        assert_eq!(auto_detail(&noisy, &colors, 0.1), (AUTO_DETAIL_MAX_MM, 2.0));
        // Also with a clear margin of 300 pixels round it (the audit of
        // 2026-12-11: the clear pixels made the noise a smaller part).
        let margin = 300;
        let framed = RgbaImage::from_fn(300 + 2 * margin, 200 + 2 * margin, |x, y| {
            match (x.checked_sub(margin), y.checked_sub(margin)) {
                (Some(x), Some(y)) if x < 300 && y < 200 => *noisy.get_pixel(x, y),
                _ => Rgba([0, 0, 0, 0]),
            }
        });
        let noise = ThinParts::of(&noisy, &colors).noise();
        let framed_noise = ThinParts::of(&framed, &colors).noise();
        assert!((framed_noise - noise).abs() < 1e-3, "{framed_noise} {noise}");
        assert_eq!(auto_detail(&framed, &colors, 0.1), (AUTO_DETAIL_MAX_MM, 2.0));
    }

    /// Block letters E, H, L, T, F side by side (each 16 × 24 pixels,
    /// strokes of 4 pixels, gaps of 8), from `x0`, `y0`: `Some` on a letter.
    fn block_letters(x: u32, y: u32, x0: u32, y0: u32) -> bool {
        let (Some(x), Some(y)) = (x.checked_sub(x0), y.checked_sub(y0)) else {
            return false;
        };
        let (k, lx) = (x / 24, x % 24);
        if k >= 5 || lx >= 16 || y >= 24 {
            return false;
        }
        let left = lx < 4;
        let (top, middle, bottom) = (y < 4, (10..14).contains(&y), y >= 20);
        match k {
            0 => left || top || middle || bottom,
            1 => left || lx >= 12 || middle,
            2 => left || bottom,
            3 => top || (6..10).contains(&lx),
            _ => left || top || middle,
        }
    }

    #[test]
    fn a_line_of_letters_sews_as_lettering() {
        // ADR 0195: five letters 6 mm high with strokes of 1 mm (0.25 mm a
        // pixel) in black are thin, long and dark: line art made each a run
        // along its middle. They are a line of text now: one lettering
        // object from the shapes, with a letter for each.
        let r = flat(140, 40, |x, y| block_letters(x, y, 10, 8).then_some([10, 10, 10]));
        let to_mm = Transform::scale(0.25, 0.25);
        let choices = vec![ColorChoice::default(); r.palette.len()];
        let order: Vec<u16> = (0..r.palette.len() as u16).collect();
        let current = CurrentProperties::default();
        let objs = digitize(&r, &to_mm, &choices, &order, &SmartSpec::default(), &current);
        let letterings: Vec<&emb_model::Lettering> = objs
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) => Some(&**l),
                _ => None,
            })
            .collect();
        assert_eq!(letterings.len(), 1, "{objs:?}");
        assert_eq!(objs.len(), 1);
        let l = letterings[0];
        assert!(l.from_shapes());
        assert_eq!(l.shapes.as_ref().unwrap().letters.len(), 5);
        // It sews, inside the letters (their box, with the pull).
        let mut d = emb_model::Design::new("");
        let t = d.add_thread("t", r.palette[0]);
        d.add_object(t, objs[0].kind.clone());
        let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        let b = plan.stitches.extents().unwrap();
        assert!(
            b.min.x > 2.0 && b.max.x < 31.0 && b.min.y > 1.5 && b.max.y < 8.5,
            "{b:?}"
        );
        // Off: the letters are areas, as before.
        let off = SmartSpec {
            text: false,
            ..SmartSpec::default()
        };
        let objs = digitize(&r, &to_mm, &choices, &order, &off, &current);
        assert!(objs.len() >= 5 && objs.iter().all(|o| !matches!(o.kind, ObjectKind::Lettering(_))));
    }

    /// The numbers of letters of the lettering objects of `digitize` with
    /// the default choices, 0.25 mm a pixel, from the fewest.
    fn letters_of(r: &Reduced, spec: &SmartSpec) -> Vec<usize> {
        let choices = vec![ColorChoice::default(); r.palette.len()];
        let order: Vec<u16> = (0..r.palette.len() as u16).collect();
        let to_mm = Transform::scale(0.25, 0.25);
        let mut counts: Vec<usize> = digitize(r, &to_mm, &choices, &order, spec, &CurrentProperties::default())
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) => Some(l.shapes.as_ref().map_or(0, |s| s.letters.len())),
                _ => None,
            })
            .collect();
        counts.sort_unstable();
        counts
    }

    #[test]
    fn short_words_and_wide_letters_are_text() {
        // ADR 0200. Letters 6 mm high with strokes of 1 mm.
        let black = [10, 10, 10];
        let spec = SmartSpec::default();
        // Two letters that touch ("mm": a comb of five stems, 2.5 times as
        // wide as high) between an E and an L: a line of three letters.
        // Before, the wide letter was not a letter, and the E and the L
        // had no neighbor.
        let comb = |x: u32, y: u32| (34..94).contains(&x) && (8..32).contains(&y) && (y < 12 || (x - 34) % 14 < 4);
        let r = flat(140, 40, |x, y| {
            let e = block_letters(x, y, 10, 8) && x < 26;
            let l = (102..118).contains(&x) && block_letters(x - 44, y, 10, 8);
            (e || comb(x, y) || l).then_some(black)
        });
        assert_eq!(letters_of(&r, &spec), [3]);
        // A word of two letters (H, L) on the baseline of nothing else: not
        // text, as the strokes of a drawing can be two such areas.
        let pair = |x: u32, y: u32, drop: u32| {
            (34..82).contains(&x) && block_letters(x, y.wrapping_sub(drop * u32::from(x >= 58)), 10, 50)
        };
        let r = flat(140, 90, |x, y| pair(x, y, 0).then_some(black));
        assert!(letters_of(&r, &spec).is_empty());
        // With a line of text of its color, it is a word.
        let r = flat(140, 90, |x, y| {
            (block_letters(x, y, 10, 8) || pair(x, y, 0)).then_some(black)
        });
        assert_eq!(letters_of(&r, &spec), [2, 5]);
        // Not on one baseline (the L 2 mm lower): not a word.
        let r = flat(140, 90, |x, y| {
            (block_letters(x, y, 10, 8) || pair(x, y, 8)).then_some(black)
        });
        assert_eq!(letters_of(&r, &spec), [5]);
        // Strokes wider than the widest satin sew as fills, not as lettering.
        let narrow = SmartSpec {
            satin_max_mm: 0.5,
            ..spec
        };
        let r = flat(140, 40, |x, y| block_letters(x, y, 10, 8).then_some(black));
        assert_eq!(letters_of(&r, &spec), [5]);
        assert!(letters_of(&r, &narrow).is_empty());
    }

    #[test]
    fn a_line_at_a_slant_is_text() {
        // ADR 0203. The five block letters on a line 35° up to the right:
        // the boxes of two neighbors overlap too little in height for a
        // line, and they were runs of line art.
        let black = [10, 10, 10];
        let spec = SmartSpec::default();
        let turned = |deg: f64, f: &dyn Fn(u32, u32) -> bool| {
            let (s, c) = (deg.to_radians().sin(), deg.to_radians().cos());
            flat(180, 140, |x, y| {
                // The point in the frame of the letters (turned back about
                // the middle of the picture).
                let (dx, dy) = (f64::from(x) - 90.0, f64::from(y) - 70.0);
                let (u, v) = (c * dx - s * dy + 70.0, s * dx + c * dy + 20.0);
                (u >= 0.0 && v >= 0.0 && f(u as u32, v as u32)).then_some(black)
            })
        };
        let letters = |x: u32, y: u32| block_letters(x, y, 10, 8);
        assert_eq!(letters_of(&turned(35.0, &letters), &spec), [5]);
        // Hatching at the same slant: narrow strokes, not letters.
        let hatch = |x: u32, y: u32| (8..32).contains(&y) && (10..130).contains(&x) && x % 14 < 4;
        assert!(letters_of(&turned(35.0, &hatch), &spec).is_empty());
        // A slope steeper than 45° is not a line of text.
        assert!(letters_of(&turned(60.0, &letters), &spec).is_empty());
    }

    #[test]
    fn parallel_strokes_are_not_text() {
        // Hatching: ten strokes 1 mm wide and 10 mm high in a row. They
        // are narrow (not letters), so they stay line art.
        let r = flat(160, 60, |x, y| {
            ((10..50).contains(&y) && (10..150).contains(&x) && x % 14 < 4).then_some([10, 10, 10])
        });
        let to_mm = Transform::scale(0.25, 0.25);
        let choices = vec![ColorChoice::default(); r.palette.len()];
        let order: Vec<u16> = (0..r.palette.len() as u16).collect();
        let objs = digitize(
            &r,
            &to_mm,
            &choices,
            &order,
            &SmartSpec::default(),
            &CurrentProperties::default(),
        );
        assert!(!objs.is_empty());
        assert!(
            objs.iter().all(|o| !matches!(o.kind, ObjectKind::Lettering(_))),
            "{objs:?}"
        );
    }

    #[test]
    fn long_strands_of_hair_are_not_text() {
        // ADR 0209: in a drawing, large areas of hair side by side passed
        // all the checks of a line of text (boxes as wide as letters, near
        // heights and strokes, small gaps) and sewed as lettering. Three
        // pink strands 25 mm high at a slant, with strokes of 2 mm: the
        // strokes of letters are wider for their height.
        let r = flat(280, 120, |x, y| {
            let (x, y) = (f64::from(x), f64::from(y));
            let near = (0..3).any(|k| {
                let a = Point::new(20.0 + 80.0 * f64::from(k), 10.0);
                emb_geom::Point::new(x, y).distance_to_segment(a, a + Point::new(56.0, 100.0)) < 4.0
            });
            near.then_some([240, 120, 180])
        });
        assert!(letters_of(&r, &SmartSpec::default()).is_empty());
    }

    #[test]
    fn a_shape_of_strokes_sews_as_columns_with_no_trim() {
        // The owner's request of 2026-12-10: the satins of the wizard come
        // from the engine of Convert to Satin (ADR 0194). A T of strokes
        // 3 mm wide (0.25 mm a pixel) is one area: its columns sew in the
        // order of their route, with travel under the columns, and no trim.
        let t = Transform::scale(0.25, 0.25);
        let current = CurrentProperties::default();
        let r = flat(120, 100, |x, y| {
            let bar = (10..106).contains(&x) && (10..22).contains(&y);
            let stem = (52..64).contains(&x) && (10..90).contains(&y);
            (bar || stem).then_some([20, 40, 200])
        });
        let objs = digitize(&r, &t, &[ColorChoice::default()], &[0], &SmartSpec::default(), &current);
        let satins = objs
            .iter()
            .filter(|o| matches!(o.kind, ObjectKind::Satin { .. }))
            .count();
        assert!(satins >= 2, "{objs:?}");
        // A travel run of the route, under the column that sews after it.
        assert!(
            objs.iter().any(|o| matches!(o.kind, ObjectKind::Running { .. })),
            "{objs:?}"
        );
        assert!(
            objs.iter()
                .all(|o| matches!(o.kind, ObjectKind::Satin { .. } | ObjectKind::Running { .. })),
            "{objs:?}"
        );
        // Added as the wizard adds them: with the start points of the
        // route and hidden travel.
        let kinds: Vec<ObjectKind> = objs.iter().map(|o| o.kind.clone()).collect();
        let starts = emb_letter::satin_columns::route_starts(&kinds);
        let mut d = emb_model::Design::new("");
        let thread = d.add_thread("t", r.palette[0]);
        for (k, s) in kinds.into_iter().zip(starts) {
            let id = d.add_object(thread, k);
            let o = d.object_mut(id).unwrap();
            o.start = s;
            o.functions = functions();
        }
        let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        let recs = &plan.stitches.records;
        let stitch = |r: &emb_model::StitchRecord| r.kind == emb_model::StitchKind::Stitch;
        let (first, last) = (
            recs.iter().position(stitch).unwrap(),
            recs.iter().rposition(stitch).unwrap(),
        );
        let trims = recs[first..last]
            .iter()
            .filter(|r| r.kind == emb_model::StitchKind::Trim)
            .count();
        assert_eq!(trims, 0);
        // The columns stay in the T.
        for o in &objs {
            if let ObjectKind::Satin { geometry, .. } = &o.kind {
                for p in geometry.rail_a.points().chain(geometry.rail_b.points()) {
                    let (x, y) = (p.x / 0.25, p.y / 0.25);
                    let near = |a: f64, b: f64, v: f64| v > a - 1.0 && v < b + 1.0;
                    let in_bar = near(10.0, 106.0, x) && near(10.0, 22.0, y);
                    let in_stem = near(52.0, 64.0, x) && near(10.0, 90.0, y);
                    assert!(in_bar || in_stem, "{p:?}");
                }
            }
        }
    }

    #[test]
    fn small_areas_are_satins_or_runs_and_small_fills_have_no_underlay() {
        let t = Transform::scale(0.25, 0.25);
        let current = CurrentProperties::default();
        let spec = SmartSpec::default();
        // A dot of 1.5 x 1.5 mm and a hair line 0.5 mm wide, 6 mm long.
        let r = flat(100, 60, |x, y| {
            if (10..16).contains(&x) && (10..16).contains(&y) {
                Some([200, 20, 20])
            } else if (40..64).contains(&x) && (30..32).contains(&y) {
                Some([20, 40, 200])
            } else {
                None
            }
        });
        let choices = vec![ColorChoice::default(); 2];
        let objs = digitize(&r, &t, &choices, &[0, 1], &spec, &current);
        let red = objs.iter().find(|o| r.palette[o.color as usize].0 > 150).unwrap();
        let blue = objs.iter().find(|o| r.palette[o.color as usize].2 > 150).unwrap();
        assert!(matches!(red.kind, ObjectKind::Satin { .. }), "{:?}", red.kind);
        assert!(matches!(blue.kind, ObjectKind::Running { .. }), "{:?}", blue.kind);
        // As fills, they have no underlay.
        let fills = vec![
            ColorChoice {
                stitch: SmartStitch::Fill,
                ..ColorChoice::default()
            };
            2
        ];
        for o in digitize(&r, &t, &fills, &[0, 1], &spec, &current) {
            let ObjectKind::Fill { params, .. } = &o.kind else {
                panic!("{:?}", o.kind)
            };
            assert_eq!(params.underlay, Underlay::None);
        }
    }

    #[test]
    fn line_art_is_lines_on_top_of_the_areas() {
        // 0.25 mm a pixel: a black outline 6 px (1.5 mm) wide round a yellow
        // box, a black line 2 px (0.5 mm) wide in the box, and a light blue
        // bar as wide as the outline.
        let r = flat(240, 120, |x, y| {
            let in_box = (10..150).contains(&x) && (10..110).contains(&y);
            let edge = in_box && (!(16..144).contains(&x) || !(16..104).contains(&y));
            if edge || ((40..120).contains(&x) && (60..62).contains(&y)) {
                Some([10, 10, 10])
            } else if in_box {
                Some([250, 210, 60])
            } else if (170..230).contains(&x) && (50..56).contains(&y) {
                Some([150, 200, 250])
            } else {
                None
            }
        });
        let black = r.palette.iter().position(|c| c.0 < 50).unwrap() as u16;
        let yellow = r.palette.iter().position(|c| c.2 < 100).unwrap() as u16;
        let blue = r.palette.iter().position(|c| c.2 > 200).unwrap() as u16;
        let t = Transform::scale(0.25, 0.25);
        let choices = vec![ColorChoice::default(); 3];
        let current = CurrentProperties::default();
        let spec = SmartSpec::default();
        // Black first in the list: the lines still sew last.
        let objs = digitize(&r, &t, &choices, &[black, yellow, blue], &spec, &current);
        let last_area = objs.iter().rposition(|o| o.color != black).unwrap();
        let first_line = objs.iter().position(|o| o.color == black).unwrap();
        assert!(first_line > last_area, "{objs:?}");
        // The outline is a satin, the thin line a run.
        let lines: Vec<&ObjectKind> = objs.iter().filter(|o| o.color == black).map(|o| &o.kind).collect();
        assert!(lines.iter().any(|k| matches!(k, ObjectKind::Satin { .. })), "{lines:?}");
        assert!(
            lines.iter().any(|k| matches!(k, ObjectKind::Running { .. })),
            "{lines:?}"
        );
        // The yellow sews under the thin line (no hole for it); the light
        // bar is no line: a satin before the lines.
        let y = objs.iter().find(|o| o.color == yellow).unwrap();
        assert_eq!(holes(&y.kind), 0);
        let bar = objs.iter().position(|o| o.color == blue).unwrap();
        assert!(matches!(objs[bar].kind, ObjectKind::Satin { .. }) && bar < first_line);
        // A thin line of any color (under 1 mm) is a run in its place;
        // 0.75 mm wide, a triple run.
        let thin = flat(100, 40, |x, y| {
            ((10..90).contains(&x) && (18..21).contains(&y)).then_some([150, 200, 250])
        });
        let objs = digitize(&thin, &t, &[ColorChoice::default()], &[0], &spec, &current);
        let ObjectKind::Running { params, .. } = &objs[0].kind else {
            panic!("{:?}", objs[0].kind)
        };
        assert_eq!(params.repeats, 3);
        // Off: the outline sews as an area in its place in the list.
        let off = SmartSpec {
            line_art: false,
            ..spec
        };
        let objs = digitize(&r, &t, &choices, &[black, yellow, blue], &off, &current);
        assert_eq!(objs[0].color, black);
    }

    #[test]
    fn the_long_side_of_a_design_is_at_most_a_metre() {
        // A strip 1 x 5000 pixels, 100 mm wide, would be 500 m tall.
        let w = fit_width(100.0, 1, 5000);
        assert!((w * 5000.0 - MAX_SIDE_MM).abs() < 1e-6, "{w}");
        assert_eq!(fit_width(100.0, 400, 300), 100.0);
        assert_eq!(fit_width(5000.0, 400, 300), MAX_SIDE_MM);
    }

    #[test]
    fn a_loop_of_merges_keeps_one_color() {
        let mut c = vec![ColorChoice::default(); 3];
        c[0].merge_into = Some(1);
        c[1].merge_into = Some(0);
        let to = final_colors(&c);
        assert!((0..2).any(|i| to[i] == Some(i as u16)), "{to:?}");
    }
}
