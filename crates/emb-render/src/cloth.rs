//! The picture of a fabric on a surface (P29, ADR 0301): behind the design
//! and on the pieces of appliqué.
//!
//! A [`Cloth`] is the decoded picture at zoom levels, each half as large as
//! the one before, so a small view has the mean color of each pixel and no
//! moiré. A [`ClothMap`] says where it lies: the picture repeats after its
//! real width and height. The decoded pictures are kept in a cache
//! ([`Cloth::shared`]), so the canvas, the pieces and the sheets decode a
//! picture one time.

use std::sync::{Arc, Mutex, OnceLock};

use emb_geom::{Point, Transform};
use emb_model::fabric_picture::MAX_FABRIC_PX;
use emb_model::{AppliquePiece, Design, FabricPicture, Rgb};

use crate::light::{to_linear, to_srgb};
use crate::raster::Picture;

/// The most bytes of the decoded pictures in the cache. The last picture
/// always stays.
const CACHE_BYTES: usize = 400 * 1024 * 1024;

/// One zoom level: its size and its colors, row by row.
#[derive(Debug)]
struct Level {
    w: usize,
    h: usize,
    rgb: Vec<[u8; 3]>,
}

impl Level {
    /// The level with half the texels on each side: each one has the mean
    /// of the area that it covers (in linear light), so the mean color of
    /// the picture stays, also for an odd number of texels.
    fn half(&self) -> Level {
        // The texels of `n` under each of `n / 2`, with their parts.
        let under = |n: usize| -> Vec<Vec<(usize, f64)>> {
            let m = n.div_ceil(2);
            let step = n as f64 / m as f64;
            (0..m)
                .map(|k| {
                    let (a, b) = (k as f64 * step, (k + 1) as f64 * step);
                    (a as usize..n)
                        .map(|i| (i, (b.min((i + 1) as f64) - a.max(i as f64)) / step))
                        .take_while(|(_, part)| *part > 0.0)
                        .collect()
                })
                .collect()
        };
        let (cols, rows) = (under(self.w), under(self.h));
        let mut rgb = Vec::with_capacity(cols.len() * rows.len());
        for row in &rows {
            for col in &cols {
                let mut sum = [0.0; 3];
                for (y, py) in row {
                    for (x, px) in col {
                        for (s, v) in sum.iter_mut().zip(self.rgb[y * self.w + x]) {
                            *s += to_linear(v) * px * py;
                        }
                    }
                }
                rgb.push(sum.map(to_srgb));
            }
        }
        Level {
            w: cols.len(),
            h: rows.len(),
            rgb,
        }
    }
}

/// A decoded picture of a fabric.
#[derive(Debug)]
pub struct Cloth {
    levels: Vec<Level>,
}

impl Cloth {
    /// Decodes the bytes of a picture (`None`: it is no picture, or it is
    /// larger than a picture of a fabric can be).
    fn decode(data: &[u8]) -> Option<Cloth> {
        let mut r = image::ImageReader::new(std::io::Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4 * MAX_FABRIC_PX);
        limits.max_image_height = Some(4 * MAX_FABRIC_PX);
        limits.max_alloc = Some(256 * 1024 * 1024);
        r.limits(limits);
        let img = r.decode().ok()?;
        let long = img.width().max(img.height());
        let img = if long > MAX_FABRIC_PX {
            img.thumbnail(MAX_FABRIC_PX, MAX_FABRIC_PX)
        } else {
            img
        };
        // A clear part of a picture shows white.
        let rgb: Vec<[u8; 3]> = (img.to_rgba8().pixels())
            .map(|p| {
                let a = u32::from(p[3]);
                [p[0], p[1], p[2]].map(|v| ((u32::from(v) * a + 255 * (255 - a)) / 255) as u8)
            })
            .collect();
        let (w, h) = (img.width() as usize, img.height() as usize);
        if w == 0 || h == 0 {
            return None;
        }
        let mut levels = vec![Level { w, h, rgb }];
        while let Some(l) = levels.last()
            && l.w.max(l.h) > 1
        {
            let next = l.half();
            levels.push(next);
        }
        Some(Cloth { levels })
    }

    /// The decoded picture of `data`, from the cache.
    pub fn shared(data: &Arc<Vec<u8>>) -> Option<Arc<Cloth>> {
        type Entry = (Arc<Vec<u8>>, Option<Arc<Cloth>>);
        static CACHE: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(i) = cache.iter().position(|(d, _)| Arc::ptr_eq(d, data)) {
            // The last used one is the last in the list.
            let e = cache.remove(i);
            let cloth = e.1.clone();
            cache.push(e);
            return cloth;
        }
        // The same picture from another file (a hooping, a second tab).
        let cloth = match cache.iter().find(|(d, _)| d == data) {
            Some((_, c)) => c.clone(),
            None => Cloth::decode(data).map(Arc::new),
        };
        cache.push((data.clone(), cloth.clone()));
        let bytes = |e: &Entry| e.0.len() + e.1.as_ref().map_or(0, |c| c.bytes());
        while cache.len() > 1 && cache.iter().map(bytes).sum::<usize>() > CACHE_BYTES {
            cache.remove(0);
        }
        cloth
    }

    fn bytes(&self) -> usize {
        self.levels.iter().map(|l| l.rgb.len() * 3).sum()
    }

    /// The mean color of the picture.
    pub fn mean(&self) -> Rgb {
        self.levels.last().map_or(Rgb(255, 255, 255), |l| {
            let c = l.rgb[0];
            Rgb(c[0], c[1], c[2])
        })
    }

    /// The largest zoom level with sides of at most `max_side` texels, for
    /// a texture of the canvas.
    pub fn picture(&self, max_side: u32) -> Picture {
        let fits = |l: &&Level| l.w.max(l.h) <= max_side.max(1) as usize;
        let l = self
            .levels
            .iter()
            .find(fits)
            .unwrap_or(&self.levels[self.levels.len() - 1]);
        Picture {
            width: l.w as u32,
            height: l.h as u32,
            rgba: l.rgb.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        }
    }

    /// The color (linear light) at (`u`, `v`) of the picture (0 to 1, and
    /// again after that) of a square of `size` widths of the picture.
    fn color(&self, u: f64, v: f64, size: f64) -> [f64; 3] {
        // The level whose texels are not smaller than the square.
        let mut k = 0;
        while k + 1 < self.levels.len() && 1.5 / self.levels[k].w as f64 <= size {
            k += 1;
        }
        let l = &self.levels[k];
        let (x, y) = ((u - u.floor()) * l.w as f64 - 0.5, (v - v.floor()) * l.h as f64 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |dx: i64, dy: i64| {
            let xi = (x0 as i64 + dx).rem_euclid(l.w as i64) as usize;
            let yi = (y0 as i64 + dy).rem_euclid(l.h as i64) as usize;
            l.rgb[yi * l.w + xi].map(to_linear)
        };
        let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
        [0, 1, 2].map(|j| {
            let (top, low) = (a[j] + (b[j] - a[j]) * fx, c[j] + (d[j] - c[j]) * fx);
            top + (low - top) * fy
        })
    }
}

/// A picture of a fabric at its place.
#[derive(Debug, Clone)]
pub struct ClothMap {
    pub cloth: Arc<Cloth>,
    /// From a point to the picture, mm from its top left corner.
    to_picture: Transform,
    /// The size of the picture, mm.
    size: (f64, f64),
}

impl PartialEq for ClothMap {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.cloth, &o.cloth) && self.to_picture == o.to_picture && self.size == o.size
    }
}

impl ClothMap {
    /// The picture `p`, where `to_middle` takes a point to its place from
    /// the middle of the picture.
    fn new(p: &FabricPicture, to_middle: Transform) -> Option<ClothMap> {
        let size = (p.width_mm, p.height_mm());
        Some(ClothMap {
            cloth: Cloth::shared(&p.data)?,
            to_picture: to_middle.then(Transform::translate(size.0 / 2.0, size.1 / 2.0)),
            size,
        })
    }

    /// The fabric behind `design`, in output coordinates: it stays in its
    /// place on the canvas when the hoop moves or turns.
    pub fn behind(design: &Design) -> Option<ClothMap> {
        ClothMap::new(design.background_fabric()?, design.from_hoop_transform())
    }

    /// The fabric of the piece `pc` of `design`, in the coordinates that
    /// `to_out` takes the points of the design to.
    pub fn of_piece(design: &Design, pc: &AppliquePiece, to_out: &Transform) -> Option<ClothMap> {
        let fit = pc.picture?;
        let p = design.fabric_picture(fit.picture)?;
        let m = pc.middle() + fit.offset;
        let t = (to_out.inverse()?)
            .then(Transform::translate(-m.x, -m.y))
            .then(Transform::rotate_deg(-fit.angle_deg));
        ClothMap::new(p, t)
    }

    /// The fabric after its surface moved by `t`.
    pub fn moved(&self, t: &Transform) -> ClothMap {
        ClothMap {
            to_picture: t.inverse().unwrap_or(Transform::IDENTITY).then(self.to_picture),
            ..self.clone()
        }
    }

    /// The place of `p` on the picture: 0 to 1 is the first repeat.
    pub fn uv(&self, p: Point) -> (f64, f64) {
        let q = self.to_picture.apply(p);
        (q.x / self.size.0, q.y / self.size.1)
    }

    /// The color (linear light) of the square of `size` mm round `p`.
    pub fn color(&self, p: Point, size: f64) -> [f64; 3] {
        let (u, v) = self.uv(p);
        let scale = self.to_picture.apply_vector(Point::new(1.0, 0.0)).length();
        self.cloth.color(u, v, size * scale / self.size.0)
    }

    /// The fabric in the box `area` of a page, where `to_design` takes a
    /// point of the page to the design.
    pub fn picture(&self, area: emb_geom::BBox, px_per_mm: f64, to_design: &Transform) -> Picture {
        let pixels = |mm: f64| ((mm * px_per_mm).ceil() as u32).clamp(1, 4096);
        let (width, height) = (pixels(area.width()), pixels(area.height()));
        let step = Point::new(area.width() / f64::from(width), area.height() / f64::from(height));
        let size = step.x * to_design.apply_vector(Point::new(1.0, 0.0)).length();
        let rgba = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let at = Point::new((f64::from(x) + 0.5) * step.x, (f64::from(y) + 0.5) * step.y);
                let [r, g, b] = self.rgb(to_design.apply(area.min + at), size);
                [r, g, b, 255]
            })
            .collect();
        Picture { width, height, rgba }
    }

    /// As [`ClothMap::color`], in the colors of the screen.
    pub fn rgb(&self, p: Point, size: f64) -> [u8; 3] {
        self.color(p, size).map(to_srgb)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use emb_geom::{BBox, Path};
    use emb_model::{FabricFit, Rotation};

    use super::*;

    /// A PNG of `w` × `h` pixels.
    pub(crate) fn png(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        Picture {
            width: w,
            height: h,
            rgba: (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .flat_map(|(x, y)| {
                    let c = f(x, y);
                    [c[0], c[1], c[2], 255]
                })
                .collect(),
        }
        .png()
    }

    /// A fabric 20 mm wide: its left half is red and its right half blue.
    pub(crate) fn halves(d: &mut Design) -> u32 {
        let data = png(40, 20, |x, _| if x < 20 { [200, 0, 0] } else { [0, 0, 200] });
        d.add_fabric_picture(FabricPicture {
            id: 0,
            name: "halves".into(),
            data: Arc::new(data),
            pixels: (40, 20),
            width_mm: 20.0,
            color: Rgb(100, 0, 100),
        })
    }

    #[test]
    fn a_fabric_behind_the_design_stays_when_the_hoop_moves() {
        let mut d = Design::new("c");
        let id = halves(&mut d);
        assert!(ClothMap::behind(&d).is_none());
        d.set_background_picture(Some(id));
        // At a place of the canvas, whatever the hoop does.
        for (center, angle) in [
            (Point::ZERO, 0.0),
            (Point::new(33.0, -8.0), 0.0),
            (Point::new(3.0, 5.0), 30.0),
        ] {
            d.hoop.center = center;
            d.hoop.angle_deg = angle;
            let m = ClothMap::behind(&d).unwrap();
            let at = |x: f64| m.rgb(d.hoop_transform().apply(Point::new(x, 1.0)), 0.1);
            assert_eq!((at(-5.0), at(5.0)), ([200, 0, 0], [0, 0, 200]));
            // The next repeats.
            assert_eq!(
                (at(15.0), at(-15.0), at(2015.0)),
                ([200, 0, 0], [0, 0, 200], [200, 0, 0])
            );
        }
    }

    #[test]
    fn a_fabric_goes_with_its_piece() {
        let mut d = Design::new("c");
        let id = halves(&mut d);
        let mut pc = AppliquePiece::new(
            Path::rect(BBox::new(Point::new(100.0, 0.0), Point::new(130.0, 30.0))),
            Vec::new(),
        );
        pc.picture = Some(FabricFit::new(id));
        let t = d.add_thread("red", Rgb(1, 1, 1));
        let o = d.add_object(
            t,
            emb_model::ObjectKind::Applique {
                pieces: vec![pc],
                params: Default::default(),
            },
        );
        // The color 5 mm to the left of the middle of the piece, seen in the
        // piece: `turn` is how far the piece turned.
        let left = |d: &Design| {
            let emb_model::ObjectKind::Applique { pieces, .. } = &d.object(o).unwrap().kind else {
                panic!("an appliqué")
            };
            let to_out = d.output_transform();
            let m = ClothMap::of_piece(d, &pieces[0], &to_out).unwrap();
            let edges = emb_model::outline_edges(&pieces[0].outer, 0.1);
            let u = (edges[0][1] - edges[0][0]).normalized().unwrap();
            m.rgb(to_out.apply(pieces[0].middle() - u * 5.0), 0.1)
        };
        assert_eq!(left(&d), [200, 0, 0]);
        let t = Transform::rotate_deg(75.0).then(Transform::translate(12.0, -40.0));
        d.transform_objects(&[o], &t);
        assert_eq!(left(&d), [200, 0, 0], "the piece turned");
        d.rotation = Rotation::Deg90;
        d.hoop.center = Point::new(5.0, 9.0);
        assert_eq!(left(&d), [200, 0, 0], "the design turned");
    }

    #[test]
    fn a_small_view_has_the_mean_color() {
        let mut d = Design::new("c");
        let id = halves(&mut d);
        d.set_background_picture(Some(id));
        let m = ClothMap::behind(&d).unwrap();
        let [r, g, b] = m.rgb(Point::new(-5.0, 0.0), 500.0);
        assert!(
            r.abs_diff(b) <= 1 && g == 0 && r > 130,
            "{r} {b}: the mean in linear light"
        );
        assert_eq!(m.cloth.mean(), Rgb(r, g, b));
        assert_eq!(m.cloth.picture(20).width, 20);
        assert_eq!(m.cloth.picture(4096).width, 40);
        // One decoded picture for all.
        assert!(Arc::ptr_eq(&ClothMap::behind(&d).unwrap().cloth, &m.cloth));
    }

    #[test]
    fn wrong_bytes_are_no_picture() {
        assert!(Cloth::shared(&Arc::new(b"no picture".to_vec())).is_none());
        let mut cut = png(40, 20, |_, _| [1, 2, 3]);
        cut.truncate(60);
        assert!(Cloth::shared(&Arc::new(cut)).is_none());
        // A header that says 60,000 × 60,000 pixels.
        let mut huge = png(4, 4, |_, _| [1, 2, 3]);
        huge[16..24].copy_from_slice(&[0, 0, 0xea, 0x60, 0, 0, 0xea, 0x60]);
        assert!(Cloth::shared(&Arc::new(huge)).is_none());
    }
}
