//! Color reduction ("prepare colors"): a picture with a small number of
//! colors, ready to trace or to digitize by hand.
//!
//! 1. The colors are counted in a histogram (5 bits for each channel).
//! 2. K-means in Lab color space on the histogram finds the colors. It
//!    starts with the most common color, then each time the color farthest
//!    from the colors so far (weighted by its count), so the result is the
//!    same each time.
//!    With a thread chart ([`reduce_with`], P12 Milestone 3), each color
//!    found goes to the nearest thread of the chart; colors that go to one
//!    thread are one color, and each pixel takes the nearest of the threads.
//! 3. Specks (connected areas of one color smaller than a size) take the
//!    color that is most common round them.
//! 4. Clean edges: a pixel with six or more neighbors of one other color
//!    takes that color.
//!
//! [`main_colors`] finds the colors of flat art (a logo, a drawing): the
//! colors of the inside of its shapes (pixels with three or four
//! neighbors of a similar color), with a part of the picture, and far
//! enough apart to look different in thread. The shades that a picture
//! program makes at the edges of a shape (antialiasing: a band of one
//! pixel) and the noise of a JPEG file are no main colors; a line two
//! pixels wide has a main color. [`reduce_flat`] reduces flat art to its main colors,
//! so each shade goes to the nearest main color and makes no thin area of
//! its own along an edge (the owner's report of 2026-12-10; ADR 0193).
//!
//! Transparent pixels (alpha < 128) have no color ([`NONE`]).

use std::collections::BTreeMap;

use emb_model::{Lab, Rgb, ThreadChart};
use image::{Rgba, RgbaImage};

/// The label of a transparent pixel.
pub const NONE: u16 = u16::MAX;
/// K-means stops after this many rounds.
const MAX_ROUNDS: usize = 30;
/// Two colors nearer than this (Lab distance) are one main color: in
/// thread they look the same.
pub const MAIN_APART: f64 = 12.0;
/// A main color has at least this part of the opaque pixels as inner
/// pixels (see [`main_colors`]).
pub const MAIN_SHARE: f64 = 0.002;
/// Two pixels nearer than this (Lab distance) have a similar color, for
/// the inner pixels of [`main_colors`].
const SIMILAR: f64 = MAIN_APART / 2.0;
/// Flat art: at least this part of the opaque pixels is nearer than
/// [`MAIN_APART`] to a main color.
pub const FLAT_SHARE: f64 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReduceSpec {
    /// The number of colors, 1 to 32.
    pub colors: usize,
    /// Areas of one color with fewer pixels than this take the color round
    /// them (clear counts as a color, but a clear area at the edge stays).
    /// 0: keep all.
    pub min_speck_px: usize,
    pub clean_edges: bool,
}

impl Default for ReduceSpec {
    fn default() -> Self {
        ReduceSpec {
            colors: 4,
            min_speck_px: 16,
            clean_edges: true,
        }
    }
}

/// A picture with a few colors: a color index for each pixel.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reduced {
    pub width: u32,
    pub height: u32,
    /// The colors, the most common first.
    pub palette: Vec<Rgb>,
    /// The index in `palette` of each pixel, row by row; [`NONE`] where the
    /// picture is transparent.
    #[serde(with = "emb_geom::packed")]
    pub labels: Vec<u16>,
}

impl Reduced {
    /// The picture in its palette colors.
    pub fn to_image(&self) -> RgbaImage {
        RgbaImage::from_fn(self.width, self.height, |x, y| {
            match self.labels[(y * self.width + x) as usize] {
                NONE => Rgba([0, 0, 0, 0]),
                l => {
                    let c = self.palette[l as usize];
                    Rgba([c.0, c.1, c.2, 255])
                }
            }
        })
    }

    /// The number of pixels of each color.
    pub fn counts(&self) -> Vec<usize> {
        let mut n = vec![0; self.palette.len()];
        for &l in &self.labels {
            if l != NONE {
                n[l as usize] += 1;
            }
        }
        n
    }
}

/// The colors of a picture as they are, if it has `max_colors` or fewer
/// (a picture that is already reduced, or flat artwork). The palette has
/// the most common color first. `None` if it has more colors.
pub fn exact(img: &RgbaImage, max_colors: usize) -> Option<Reduced> {
    let mut count: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    for p in img.pixels().filter(|p| p[3] >= 128) {
        *count.entry([p[0], p[1], p[2]]).or_default() += 1;
        if count.len() > max_colors {
            return None;
        }
    }
    let mut colors: Vec<([u8; 3], usize)> = count.into_iter().collect();
    // Most common first; equal counts in color order, so the result is the same each time.
    colors.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let index: BTreeMap<[u8; 3], u16> = colors.iter().enumerate().map(|(i, c)| (c.0, i as u16)).collect();
    let labels = img
        .pixels()
        .map(|p| if p[3] >= 128 { index[&[p[0], p[1], p[2]]] } else { NONE })
        .collect();
    Some(Reduced {
        width: img.width(),
        height: img.height(),
        palette: colors.iter().map(|(c, _)| Rgb(c[0], c[1], c[2])).collect(),
        labels,
    })
}

/// A thread of `chart` for each color of `palette`. Two colors
/// [`MAIN_APART`] or more apart get two threads, also when one thread is
/// the nearest to both (the orange sky and the brown hills of a badge took
/// one brown thread of a small chart, ADR 0193); two colors nearer than
/// that can share a thread. The colors get their threads one by one: next
/// is the color that loses the most if it does not get its nearest free
/// thread now (the most from its nearest free thread to its second
/// nearest), so a color with no good second thread keeps the thread. If
/// the chart has no free thread for a color, its nearest thread.
pub fn match_threads(palette: &[Rgb], chart: &ThreadChart) -> Vec<Option<usize>> {
    let threads: Vec<Lab> = chart.threads.iter().map(|t| Lab::of(t.color)).collect();
    let colors: Vec<Lab> = palette.iter().map(|c| Lab::of(*c)).collect();
    let n = palette.len();
    // The nearest threads of each color, the nearest first. Other colors
    // take at most n - 1 threads, so the two nearest free threads are in
    // the n + 1 nearest.
    let keep = (n + 1).min(threads.len());
    let by = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    let near: Vec<Vec<(f64, usize)>> = colors
        .iter()
        .map(|c| {
            let mut v: Vec<(f64, usize)> = threads.iter().enumerate().map(|(k, t)| (c.distance(*t), k)).collect();
            if keep < v.len() {
                v.select_nth_unstable_by(keep, by);
                v.truncate(keep);
            }
            v.sort_by(by);
            v
        })
        .collect();
    let mut out: Vec<Option<usize>> = vec![None; n];
    let mut done = vec![false; n];
    for _ in 0..n {
        // The color that loses the most if it waits: (color, its nearest
        // free thread, the loss).
        let mut next: Option<(usize, Option<usize>, f64)> = None;
        for i in (0..n).filter(|&i| !done[i]) {
            let taken: Vec<usize> = (0..n)
                .filter(|&j| done[j] && colors[j].distance(colors[i]) >= MAIN_APART)
                .filter_map(|j| out[j])
                .collect();
            let mut free = near[i].iter().filter(|(_, k)| !taken.contains(k));
            let best = free.next().copied();
            let second = free.next().map_or(f64::INFINITY, |s| s.0);
            // A color with only one free thread loses all if it waits.
            let loss = best.map_or(0.0, |b| second - b.0);
            if next.is_none_or(|(_, _, l)| loss > l) {
                next = Some((i, best.map(|b| b.1), loss));
            }
        }
        let Some((i, pick, _)) = next else { break };
        out[i] = pick.or_else(|| chart.nearest(palette[i]));
        done[i] = true;
    }
    out
}

/// One histogram bin: the sum of its colors and its count.
#[derive(Debug, Clone, Copy, Default)]
struct Bin {
    sum: [f64; 3],
    count: f64,
}

impl Bin {
    fn rgb(&self) -> Rgb {
        let c = |i: usize| (self.sum[i] / self.count).round().clamp(0.0, 255.0) as u8;
        Rgb(c(0), c(1), c(2))
    }
}

fn key(p: &Rgba<u8>) -> u16 {
    (u16::from(p[0] >> 3) << 10) | (u16::from(p[1] >> 3) << 5) | u16::from(p[2] >> 3)
}

/// Reduces the colors of `img` (see the module notes).
pub fn reduce(img: &RgbaImage, spec: &ReduceSpec) -> Reduced {
    reduce_with(img, spec, None)
}

/// The histogram of the opaque pixels of `img` (5 bits for each channel).
fn histogram(img: &RgbaImage) -> BTreeMap<u16, Bin> {
    let mut hist: BTreeMap<u16, Bin> = BTreeMap::new();
    for p in img.pixels().filter(|p| p[3] >= 128) {
        let b = hist.entry(key(p)).or_default();
        for c in 0..3 {
            b.sum[c] += f64::from(p[c]);
        }
        b.count += 1.0;
    }
    hist
}

/// The main colors of `img` if it is flat art, the most common first (see
/// the module notes): the colors of the histogram with inner pixels (an
/// opaque pixel with three or four neighbors nearer than [`SIMILAR`] to
/// its color) for at least [`MAIN_SHARE`] of the opaque pixels, each at
/// least [`MAIN_APART`] from the colors before it. `None` if the picture
/// is not flat art (less than [`FLAT_SHARE`] of its opaque pixels near a
/// main color: a photo), if it has more than `max` main colors, or if it
/// has no opaque pixel.
pub fn main_colors(img: &RgbaImage, max: usize) -> Option<Vec<Rgb>> {
    let hist = histogram(img);
    let total: f64 = hist.values().map(|b| b.count).sum();
    if total <= 0.0 {
        return None;
    }
    let keys: Vec<u16> = hist.keys().copied().collect();
    let bins: Vec<Bin> = hist.values().copied().collect();
    let labs: Vec<Lab> = bins.iter().map(|b| Lab::of(b.rgb())).collect();
    // The bin of each pixel (`u32::MAX`: clear), and the inner pixels of each bin.
    let mut index = vec![u32::MAX; 1 << 15];
    for (i, &k) in keys.iter().enumerate() {
        index[k as usize] = i as u32;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let bin: Vec<u32> = img
        .pixels()
        .map(|p| if p[3] >= 128 { index[key(p) as usize] } else { u32::MAX })
        .collect();
    let mut inner = vec![0.0f64; bins.len()];
    for y in 0..h {
        for x in 0..w {
            let i = bin[y * w + x];
            if i == u32::MAX {
                continue;
            }
            let near = [
                (x > 0).then(|| y * w + x - 1),
                (x + 1 < w).then(|| y * w + x + 1),
                (y > 0).then(|| (y - 1) * w + x),
                (y + 1 < h).then(|| (y + 1) * w + x),
            ]
            .into_iter()
            .flatten()
            .filter(|&q| bin[q] != u32::MAX && labs[bin[q] as usize].distance(labs[i as usize]) < SIMILAR)
            .count();
            if near >= 3 {
                inner[i as usize] += 1.0;
            }
        }
    }
    let mut order: Vec<usize> = (0..bins.len()).collect();
    order.sort_by(|&a, &b| {
        inner[b]
            .total_cmp(&inner[a])
            .then(bins[b].count.total_cmp(&bins[a].count))
            .then(keys[a].cmp(&keys[b]))
    });
    let mut mains: Vec<usize> = Vec::new();
    for i in order {
        if inner[i] < MAIN_SHARE * total {
            break;
        }
        if mains.iter().all(|&m| labs[m].distance(labs[i]) >= MAIN_APART) {
            if mains.len() == max {
                return None;
            }
            mains.push(i);
        }
    }
    let near: f64 = (0..bins.len())
        .filter(|&i| mains.iter().any(|&m| labs[m].distance(labs[i]) < MAIN_APART))
        .map(|i| bins[i].count)
        .sum();
    (!mains.is_empty() && near >= FLAT_SHARE * total).then(|| mains.iter().map(|&m| bins[m].rgb()).collect())
}

/// Reduces flat art to its main colors ([`main_colors`], at most `max`),
/// with the speck and edge settings of `spec` (its number of colors is not
/// used). `None` if the picture is not flat art.
pub fn reduce_flat(img: &RgbaImage, spec: &ReduceSpec, max: usize) -> Option<Reduced> {
    let mains = main_colors(img, max)?;
    Some(reduce_from(img, spec, None, Some(&mains)))
}

/// As [`reduce`]; with `chart` (the colors of a thread chart), the colors
/// are threads of the chart.
pub fn reduce_with(img: &RgbaImage, spec: &ReduceSpec, chart: Option<&[Rgb]>) -> Reduced {
    reduce_from(img, spec, chart, None)
}

/// As [`reduce_with`]; with `seeds`, k-means starts from these colors (one
/// color for each seed) in place of the colors that it chooses.
fn reduce_from(img: &RgbaImage, spec: &ReduceSpec, chart: Option<&[Rgb]>, seeds: Option<&[Rgb]>) -> Reduced {
    let (w, h) = img.dimensions();
    let k = spec.colors.clamp(1, 32);
    // 1. Histogram.
    let hist = histogram(img);
    let keys: Vec<u16> = hist.keys().copied().collect();
    let bins: Vec<Bin> = hist.values().copied().collect();
    let labs: Vec<Lab> = bins.iter().map(|b| Lab::of(b.rgb())).collect();
    // 2. K-means on the bins.
    let mut centers: Vec<Lab> = Vec::new();
    if let Some(seeds) = seeds.filter(|s| !s.is_empty() && !bins.is_empty()) {
        centers.extend(seeds.iter().map(|c| Lab::of(*c)));
    } else if let Some(first) = (0..bins.len()).max_by(|&a, &b| bins[a].count.total_cmp(&bins[b].count).then(b.cmp(&a)))
    {
        centers.push(labs[first]);
    }
    while seeds.is_none() && centers.len() < k.min(bins.len()) {
        let score = |i: usize| {
            let d = centers
                .iter()
                .map(|c| c.distance(labs[i]))
                .fold(f64::INFINITY, f64::min);
            d * bins[i].count.sqrt()
        };
        let Some(next) = (0..bins.len()).max_by(|&a, &b| score(a).total_cmp(&score(b)).then(b.cmp(&a))) else {
            break;
        };
        if score(next) <= 0.0 {
            break;
        }
        centers.push(labs[next]);
    }
    let nearest = |centers: &[Lab], l: Lab| {
        (0..centers.len())
            .min_by(|&a, &b| centers[a].distance(l).total_cmp(&centers[b].distance(l)))
            .unwrap_or(0)
    };
    let mut assign: Vec<usize> = labs.iter().map(|l| nearest(&centers, *l)).collect();
    let mut means: Vec<Bin> = Vec::new();
    for _ in 0..MAX_ROUNDS {
        means = vec![Bin::default(); centers.len()];
        for (i, b) in bins.iter().enumerate() {
            let m = &mut means[assign[i]];
            for c in 0..3 {
                m.sum[c] += b.sum[c];
            }
            m.count += b.count;
        }
        for (c, m) in centers.iter_mut().zip(&means) {
            if m.count > 0.0 {
                *c = Lab::of(m.rgb());
            }
        }
        let next: Vec<usize> = labs.iter().map(|l| nearest(&centers, *l)).collect();
        if next == assign {
            break;
        }
        assign = next;
    }
    // The threads of the chart in place of the colors found.
    let mut threads: Option<Vec<Rgb>> = None;
    if let Some(chart) = chart.filter(|c| !c.is_empty()) {
        let chart_labs: Vec<Lab> = chart.iter().map(|c| Lab::of(*c)).collect();
        let mut picks: Vec<usize> = centers
            .iter()
            .zip(&means)
            .filter(|(_, m)| m.count > 0.0)
            .map(|(c, _)| nearest(&chart_labs, *c))
            .collect();
        picks.sort_unstable();
        picks.dedup();
        centers = picks.iter().map(|&i| chart_labs[i]).collect();
        assign = labs.iter().map(|l| nearest(&centers, *l)).collect();
        means = vec![Bin::default(); centers.len()];
        for (i, b) in bins.iter().enumerate() {
            means[assign[i]].count += b.count;
        }
        threads = Some(picks.iter().map(|&i| chart[i]).collect());
    }
    // The palette, the most common color first, with no empty colors.
    let mut order: Vec<usize> = (0..means.len()).filter(|&i| means[i].count > 0.0).collect();
    order.sort_by(|&a, &b| means[b].count.total_cmp(&means[a].count).then(a.cmp(&b)));
    let palette: Vec<Rgb> = order
        .iter()
        .map(|&i| threads.as_ref().map_or_else(|| means[i].rgb(), |t| t[i]))
        .collect();
    let mut remap = vec![NONE; means.len()];
    for (new, &old) in order.iter().enumerate() {
        remap[old] = new as u16;
    }
    let bin_label: BTreeMap<u16, u16> = keys.iter().zip(&assign).map(|(k, a)| (*k, remap[*a])).collect();
    let mut labels: Vec<u16> = img
        .pixels()
        .map(|p| if p[3] >= 128 { bin_label[&key(p)] } else { NONE })
        .collect();
    // 3 and 4.
    if spec.min_speck_px > 1 {
        for _ in 0..4 {
            if !merge_specks(&mut labels, w, h, spec.min_speck_px) {
                break;
            }
        }
    }
    if spec.clean_edges {
        labels = clean_edges(&labels, w, h);
    }
    Reduced {
        width: w,
        height: h,
        palette,
        labels,
    }
}

/// Gives each connected area smaller than `min` pixels the color most
/// common round it. Returns `true` if a pixel changed.
/// Clear counts as a color here (audit of P11 and P12): a small clear
/// area inside the picture (a hole of one or a few pixels, which made fills
/// with hundreds of holes) takes the color round it, and a small area of
/// color in the clear goes; a clear area that touches the edge of the
/// picture stays (it is the background).
fn merge_specks(labels: &mut [u16], w: u32, h: u32, min: usize) -> bool {
    let (w, h) = (w as usize, h as usize);
    let mut seen = vec![false; labels.len()];
    let mut changed = false;
    let mut stack = Vec::new();
    for start in 0..labels.len() {
        if seen[start] {
            continue;
        }
        let l = labels[start];
        let mut area = Vec::new();
        let mut round: BTreeMap<u16, usize> = BTreeMap::new();
        let mut at_edge = false;
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            area.push(i);
            let (x, y) = (i % w, i / w);
            at_edge |= x == 0 || y == 0 || x + 1 == w || y + 1 == h;
            let mut near = |j: usize| {
                if labels[j] == l {
                    if !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                } else {
                    *round.entry(labels[j]).or_default() += 1;
                }
            };
            if x > 0 {
                near(i - 1);
            }
            if x + 1 < w {
                near(i + 1);
            }
            if y > 0 {
                near(i - w);
            }
            if y + 1 < h {
                near(i + w);
            }
        }
        if area.len() < min
            && !(l == NONE && at_edge)
            && let Some((&to, _)) = round.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        {
            for i in area {
                labels[i] = to;
            }
            changed = true;
        }
    }
    changed
}

/// A pixel with six or more of its eight neighbors in one other color
/// takes that color.
fn clean_edges(labels: &[u16], w: u32, h: u32) -> Vec<u16> {
    let (w, h) = (w as i64, h as i64);
    let mut out = labels.to_vec();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if labels[i] == NONE {
                continue;
            }
            let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < w && ny < h {
                    let l = labels[(ny * w + nx) as usize];
                    if l != NONE && l != labels[i] {
                        *counts.entry(l).or_default() += 1;
                    }
                }
            }
            if let Some((&l, _)) = counts.iter().find(|(_, n)| **n >= 6) {
                out[i] = l;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 40 × 20: the left half red, the right half blue, with small changes
    /// of color, one 2 × 2 white speck and a transparent corner pixel.
    fn picture() -> RgbaImage {
        RgbaImage::from_fn(40, 20, |x, y| {
            if (x, y) == (0, 0) {
                return Rgba([0, 0, 0, 0]);
            }
            if (5..7).contains(&x) && (5..7).contains(&y) {
                return Rgba([255, 255, 255, 255]);
            }
            let n = ((x * 7 + y * 13) % 9) as u8;
            if x < 20 {
                Rgba([200 + n, 20 + n, 30, 255])
            } else {
                Rgba([20, 40 + n, 200 - n, 255])
            }
        })
    }

    #[test]
    fn two_colors_with_no_speck() {
        let r = reduce(
            &picture(),
            &ReduceSpec {
                colors: 2,
                min_speck_px: 8,
                clean_edges: true,
            },
        );
        assert_eq!(r.palette.len(), 2);
        let red = r.labels[(10 * 40 + 10) as usize];
        let blue = r.labels[(10 * 40 + 30) as usize];
        assert_ne!(red, blue);
        assert!(
            r.palette[red as usize].0 > 190 && r.palette[blue as usize].2 > 180,
            "{:?}",
            r.palette
        );
        // The white speck took the red color round it.
        assert_eq!(r.labels[(5 * 40 + 5) as usize], red);
        assert_eq!(r.labels[0], NONE);
        let img = r.to_image();
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        assert_eq!(r.counts().iter().sum::<usize>(), 40 * 20 - 1);
    }

    #[test]
    fn more_colors_keep_the_speck_and_the_result_is_the_same_each_time() {
        let spec = ReduceSpec {
            colors: 3,
            min_speck_px: 0,
            clean_edges: false,
        };
        let a = reduce(&picture(), &spec);
        assert_eq!(a.palette.len(), 3);
        assert!(a.palette.contains(&Rgb(255, 255, 255)), "{:?}", a.palette);
        assert_eq!(a, reduce(&picture(), &spec));
        // A chart thread for each color.
        let chart = &ThreadChart::builtin()[0];
        assert!(match_threads(&a.palette, chart).iter().all(Option::is_some));
    }

    #[test]
    fn different_colors_get_different_threads() {
        // The orange sky and the brown hills of a badge: one brown thread
        // of the Brother chart is the nearest to both (ADR 0193).
        let chart = ThreadChart::builtin()
            .into_iter()
            .find(|c| c.name == "Brother PEC")
            .unwrap();
        let (orange, brown) = (Rgb(199, 110, 58), Rgb(153, 84, 44));
        let both = chart.nearest(orange);
        assert_eq!(both, chart.nearest(brown));
        let m = match_threads(&[orange, brown], &chart);
        assert_ne!(m[0], m[1]);
        // The chart has a second thread near the orange (ΔE 22), but the
        // second nearest thread of the brown is a light khaki (ΔE 33): the
        // brown keeps the thread, and the orange takes its second thread.
        assert_eq!(m[1], both, "{}", chart.threads[m[1].unwrap()].name);
        let distance = |c: Rgb, k: Option<usize>| Lab::of(c).distance(Lab::of(chart.threads[k.unwrap()].color));
        assert!(distance(orange, m[0]) < 25.0, "{}", chart.threads[m[0].unwrap()].name);
        let nearer = (0..chart.threads.len())
            .filter(|&k| Some(k) != both && distance(orange, Some(k)) < distance(orange, m[0]))
            .count();
        assert_eq!(nearer, 0, "the second nearest thread of the orange");
        // The order of the colors does not change the threads.
        let r = match_threads(&[brown, orange], &chart);
        assert_eq!((r[0], r[1]), (m[1], m[0]));
        // Two shades of one color can share a thread.
        let shade = Rgb(196, 108, 57);
        let m = match_threads(&[orange, shade], &chart);
        assert_eq!(m[0], m[1]);
        // More colors than threads: each color still gets a thread.
        let one = ThreadChart {
            threads: chart.threads[..1].to_vec(),
            ..chart.clone()
        };
        assert_eq!(match_threads(&[orange, brown], &one), vec![Some(0), Some(0)]);
    }

    #[test]
    fn fewer_colors_in_the_picture_than_asked() {
        let img = RgbaImage::from_pixel(5, 5, Rgba([10, 200, 10, 255]));
        let r = reduce(&img, &ReduceSpec::default());
        assert_eq!(r.palette.len(), 1);
    }

    #[test]
    fn exact_keeps_the_colors_of_a_reduced_picture() {
        let r = reduce(
            &picture(),
            &ReduceSpec {
                colors: 2,
                min_speck_px: 8,
                clean_edges: true,
            },
        );
        // The colors of the reduced picture, as they are.
        let e = exact(&r.to_image(), 32).unwrap();
        assert_eq!(e, r);
        // A gradient of 64 colors has too many.
        let gradient = RgbaImage::from_fn(64, 2, |x, _| Rgba([4 * x as u8, 0, 0, 255]));
        assert!(exact(&gradient, 32).is_none());
        assert_eq!(exact(&gradient, 64).unwrap().palette.len(), 64);
    }

    #[test]
    fn colors_from_a_thread_chart() {
        // Two reds that are near and a blue; the chart has one red.
        let img = RgbaImage::from_fn(30, 10, |x, _| match x / 10 {
            0 => Rgba([200, 30, 30, 255]),
            1 => Rgba([215, 45, 40, 255]),
            _ => Rgba([30, 40, 190, 255]),
        });
        let chart = [Rgb(205, 35, 35), Rgb(20, 40, 200), Rgb(250, 250, 250), Rgb(0, 0, 0)];
        let spec = ReduceSpec {
            colors: 3,
            min_speck_px: 0,
            clean_edges: false,
        };
        assert_eq!(reduce(&img, &spec).palette.len(), 3);
        let r = reduce_with(&img, &spec, Some(&chart));
        assert_eq!(r.palette, vec![Rgb(205, 35, 35), Rgb(20, 40, 200)]);
        assert_eq!(r.labels[0], r.labels[15]);
        assert_ne!(r.labels[0], r.labels[25]);
    }

    #[test]
    fn clear_specks_fill_and_color_specks_in_the_clear_go() {
        // Red with a clear pixel in it; a red pixel in the clear on the
        // right; the clear right part touches the edge and stays.
        let img = RgbaImage::from_fn(20, 10, |x, y| match (x, y) {
            (5, 5) => Rgba([0, 0, 0, 0]),
            (15, 5) => Rgba([200, 30, 30, 255]),
            (x, _) if x >= 10 => Rgba([0, 0, 0, 0]),
            _ => Rgba([200, 30, 30, 255]),
        });
        let r = reduce(
            &img,
            &ReduceSpec {
                colors: 2,
                min_speck_px: 4,
                clean_edges: false,
            },
        );
        assert_ne!(r.labels[5 * 20 + 5], NONE, "the hole fills");
        assert_eq!(r.labels[5 * 20 + 15], NONE, "the speck goes");
        assert_eq!(r.labels[19], NONE, "the clear background stays");
    }

    #[test]
    fn one_color() {
        let r = reduce(
            &picture(),
            &ReduceSpec {
                colors: 1,
                min_speck_px: 0,
                clean_edges: false,
            },
        );
        assert_eq!(r.palette.len(), 1);
        assert!(r.labels.iter().all(|&l| l == 0 || l == NONE));
    }

    #[test]
    fn flat_art_has_its_main_colors_and_no_thin_areas_of_edge_shades() {
        use crate::test_pictures::{GREEN, WHITE, YELLOW, badge, black_logo};
        // The soft edges of the black logo have 41 shades: they are no
        // main colors (the owner's report of 2026-12-10: four colors gave
        // thin areas of dark gray along the edges).
        let logo = black_logo(160, 80);
        assert!(exact(&logo, 32).is_none());
        assert_eq!(main_colors(&logo, 32), Some(vec![Rgb(0, 0, 0)]));
        let r = reduce_flat(&logo, &ReduceSpec::default(), 32).unwrap();
        assert_eq!(r.palette.len(), 1);
        assert!(r.labels.iter().all(|&l| l == 0 || l == NONE));
        // The badge: its three colors, the most common first.
        let colors = main_colors(&badge(120), 32).unwrap();
        let rgb = |c: [u8; 3]| Rgb(c[0], c[1], c[2]);
        assert_eq!(colors.len(), 3, "{colors:?}");
        for c in [GREEN, YELLOW, WHITE] {
            assert!(colors.contains(&rgb(c)), "{colors:?}");
        }
        assert_eq!(main_colors(&badge(120), 2), None, "more main colors than asked");
        // A photo (a smooth gradient of many colors) is not flat art.
        let photo = RgbaImage::from_fn(120, 120, |x, y| Rgba([(2 * x) as u8, (2 * y) as u8, 120, 255]));
        assert_eq!(main_colors(&photo, 32), None);
        assert!(reduce_flat(&photo, &ReduceSpec::default(), 32).is_none());
        assert_eq!(main_colors(&RgbaImage::new(4, 4), 32), None, "all clear");
    }
}
