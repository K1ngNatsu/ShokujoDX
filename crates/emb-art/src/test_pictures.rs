//! Synthetic test pictures of the picture tools (ADR 0193): logos as a
//! picture program saves them. The background is clear, and the color
//! under the clear is black (alpha 0, color (0, 0, 0)). The edges are
//! soft: a pixel at the edge has the alpha of the part of it that the
//! shape covers.

use image::{Rgba, RgbaImage};

pub const YELLOW: [u8; 3] = [207, 196, 0];
pub const GREEN: [u8; 3] = [47, 75, 33];
pub const WHITE: [u8; 3] = [255, 255, 255];

/// The part of a pixel that a shape covers, from the signed distance `d`
/// of the pixel center to the edge of the shape (negative inside), in pixels.
fn cover(d: f64) -> f64 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// A black logo on a clear background, `w` × `h` px: a ring (radius 30 px,
/// hole radius 18 px) with its center at (40, h / 2), and a bar 12 px high
/// from x = 90 to the right edge of the picture. A pixel at the edge of
/// the art has a gray shade from 0 to 40, so the picture has more than 32
/// colors, as an exported logo has.
pub fn black_logo(w: u32, h: u32) -> RgbaImage {
    let cy = f64::from(h) / 2.0;
    RgbaImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        let r = (fx - 40.0).hypot(fy - cy);
        let ring = (r - 30.0).max(18.0 - r);
        let bar = (90.0 - fx).max((fy - cy).abs() - 6.0);
        let c = cover(ring.min(bar));
        if c <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let shade = if c < 1.0 { ((x * 7 + y * 13) % 41) as u8 } else { 0 };
        Rgba([shade, shade, shade, (c * 255.0).round() as u8])
    })
}

/// A round badge, `s` × `s` px: clear corners, a yellow-green outer ring
/// (from 90 % to 100 % of the radius) that touches the four edges, a dark
/// green band (70 % to 90 %), a yellow-green inner ring (62 % to 70 %) and
/// a white center. The outer edge is soft.
pub fn badge(s: u32) -> RgbaImage {
    let c = f64::from(s) / 2.0;
    RgbaImage::from_fn(s, s, |x, y| {
        let r = (f64::from(x) + 0.5 - c).hypot(f64::from(y) + 0.5 - c) / c;
        let alpha = cover((r - 1.0) * c);
        if alpha <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let [cr, cg, cb] = match r {
            r if r > 0.9 => YELLOW,
            r if r > 0.7 => GREEN,
            r if r > 0.62 => YELLOW,
            _ => WHITE,
        };
        Rgba([cr, cg, cb, (alpha * 255.0).round() as u8])
    })
}

/// The color of the pixel `(x, y)` if it is opaque.
pub fn color_at(img: &RgbaImage, x: u32, y: u32) -> Option<[u8; 3]> {
    let p = img.get_pixel(x, y);
    (p[3] >= 128).then_some([p[0], p[1], p[2]])
}
