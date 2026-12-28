//! The gradients of vector artwork in the app (P34 Milestone 1, ADR 0360):
//! how the canvas draws them, and their part of Object Properties.

use eframe::egui::{self, Color32, Mesh, Pos2, Rect};
use emb_geom::{Path, Point};
use emb_model::VectorStyle;
use emb_model::gradient::{Gradient, GradientShape, GradientStop, MAX_STOPS};

use crate::a11y::Named;
use crate::canvas::color32;
use crate::i18n::tr;

/// A round gradient has this many rings between its center and its edge,
/// each with the colors from ring to ring.
const RINGS: usize = 12;

/// The area of `rings` (even-odd) with the colors of the gradient `g`, both
/// in screen points. Each line of the screen is cut where the gradient has a
/// color of its own.
pub fn mesh(rings: &[Vec<Pos2>], g: &Gradient, alpha: f32, clip: Rect) -> Mesh {
    let mut mesh = Mesh::default();
    let at = |x: f32, y: f32| g.place(Point::new(f64::from(x), f64::from(y)));
    let color = |t: f64| color32(g.color(t)).gamma_multiply(alpha);
    let mut cuts: Vec<f32> = Vec::new();
    crate::applique::scanlines(rings, clip, |r| {
        let y = r.center().y;
        cuts.clear();
        cuts.push(r.left());
        match g.shape {
            GradientShape::Linear { from, to } => {
                let d = to - from;
                if d.x.abs() > 1e-9 {
                    for s in &g.stops {
                        // Where the line of this color crosses the row.
                        let along = s.at * d.length_sq() - (f64::from(y) - from.y) * d.y;
                        cuts.push((from.x + along / d.x) as f32);
                    }
                }
            }
            GradientShape::Radial { center, u, v } => {
                // Along the row, place² = low² + (k·(x − mid))².
                let det = u.cross(v);
                let (p, q) = (v.y / det, -u.y / det);
                let k = (p * p + q * q).sqrt();
                let dy = f64::from(y) - center.y;
                let (a, b) = (-v.x / det * dy, u.x / det * dy);
                let mid = -(a * p + b * q) / (k * k);
                let low2 = (a + p * mid).powi(2) + (b + q * mid).powi(2);
                let levels = (0..=RINGS).map(|i| i as f64 / RINGS as f64);
                for t in levels.chain(g.stops.iter().map(|s| s.at)) {
                    let w = ((t * t - low2).max(0.0)).sqrt() / k;
                    cuts.push((center.x + mid - w) as f32);
                    cuts.push((center.x + mid + w) as f32);
                }
            }
        }
        cuts.push(r.right());
        cuts.retain(|x| (r.left()..=r.right()).contains(x));
        cuts.sort_by(f32::total_cmp);
        for w in cuts.windows(2).filter(|w| w[1] - w[0] > 1e-3) {
            // The colors a little inside the piece: two colors can be at one
            // place.
            let e = (w[1] - w[0]) * 1e-3;
            let (ca, cb) = (color(at(w[0] + e, y)), color(at(w[1] - e, y)));
            quad(&mut mesh, Rect::from_x_y_ranges(w[0]..=w[1], r.y_range()), ca, cb);
        }
    });
    mesh
}

fn quad(mesh: &mut Mesh, r: Rect, left: Color32, right: Color32) {
    let k = mesh.vertices.len() as u32;
    for (p, c) in [
        (r.left_top(), left),
        (r.right_top(), right),
        (r.left_bottom(), left),
        (r.right_bottom(), right),
    ] {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(k, k + 1, k + 2);
    mesh.add_triangle(k + 2, k + 1, k + 3);
}

/// The gradient in Object Properties of a vector with a fill.
pub fn ui(ui: &mut egui::Ui, s: &mut VectorStyle, path: &Path) {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Flat,
        Straight,
        Round,
    }
    let was = match &s.gradient {
        None => Kind::Flat,
        Some(g) if g.is_round() => Kind::Round,
        Some(_) => Kind::Straight,
    };
    let mut kind = was;
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Fill color"));
        crate::kit::choice(
            ui,
            &mut kind,
            &[
                (Kind::Flat, tr("Solid"), tr("One color.")),
                (
                    Kind::Straight,
                    tr("Straight"),
                    tr("The colors go along a line. Convert to Fill makes a fill for each color, which mix."),
                ),
                (
                    Kind::Round,
                    tr("Round"),
                    tr("The colors go from the middle to the edge. Artwork only: Convert makes one color from it."),
                ),
            ],
        );
    });
    if kind != was {
        let from = s.fill.unwrap_or(emb_model::Rgb(128, 128, 128));
        let before = s.gradient.take();
        if kind != Kind::Flat {
            // The colors of before; from a flat color to white.
            let white = emb_model::Rgb(255, 255, 255);
            let stops = before.map(|g| g.stops).unwrap_or_else(|| {
                vec![
                    GradientStop { at: 0.0, color: from },
                    GradientStop { at: 1.0, color: white },
                ]
            });
            let place = Gradient::place_over(path, kind == Kind::Round, 0.0);
            s.set_gradient(place.and_then(|p| Gradient::new(p, &stops)));
        }
        return;
    }
    let Some(g) = &s.gradient else { return };
    let mut n = g.clone();
    if !n.is_round() {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Angle"));
            let mut deg = n.angle_deg().round();
            let field = crate::workspace::drag(&mut deg)
                .range(0.0..=360.0)
                .clamp_existing_to_range(false)
                .suffix("°");
            if ui
                .add(field)
                .on_hover_text(tr("0°: from left to right; 90°: down."))
                .changed()
                && let Some(p) = Gradient::place_over(path, false, deg)
            {
                n.shape = p;
            }
        });
    }
    let (mut remove, count) = (None, n.stops.len());
    for i in 0..count {
        let lo = if i > 0 { n.stops[i - 1].at } else { 0.0 };
        let hi = n.stops.get(i + 1).map_or(1.0, |s| s.at);
        ui.horizontal(|ui| {
            crate::vectors::color_button(ui, &mut n.stops[i].color);
            let mut at = (n.stops[i].at * 1000.0).round() / 10.0;
            let field = crate::workspace::drag(&mut at)
                .range(lo * 100.0..=hi * 100.0)
                .clamp_existing_to_range(false)
                .max_decimals(1)
                .suffix(" %");
            if ui
                .add(field)
                .on_hover_text(tr("The place of the color on the gradient."))
                .changed()
            {
                n.stops[i].at = (at / 100.0).clamp(lo, hi);
            }
            if count > 2
                && ui
                    .small_button("×")
                    .on_hover_text(tr("Remove this color"))
                    .named(tr("Remove this color"))
                    .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        n.stops.remove(i);
    }
    crate::kit::row(ui, |ui| {
        let more = egui::Button::new(tr("Add a Color"));
        if ui
            .add_enabled(count < MAX_STOPS, more)
            .on_hover_text(tr("A color in the middle of the widest gap."))
            .clicked()
        {
            let gap = |i: &usize| n.stops[*i].at - n.stops[*i - 1].at;
            let i = (1..n.stops.len()).max_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap_or(0);
            if i > 0 {
                let at = (n.stops[i - 1].at + n.stops[i].at) / 2.0;
                let color = n.color(at);
                n.stops.insert(i, GradientStop { at, color });
            }
        }
        if ui
            .button(tr("Reverse"))
            .on_hover_text(tr("The colors go the other way."))
            .clicked()
        {
            n.stops.reverse();
            for s in &mut n.stops {
                s.at = 1.0 - s.at;
            }
        }
        if ui
            .button(tr("Fit to Shape"))
            .on_hover_text(tr("The gradient goes over the whole shape again."))
            .clicked()
            && let Some(p) = Gradient::place_over(path, n.is_round(), n.angle_deg())
        {
            n.shape = p;
        }
    });
    if n != *g {
        s.set_gradient(Some(n));
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;
    use emb_model::Rgb;

    use super::*;

    /// The color of the mesh at a point, from its quads.
    fn color_at(m: &Mesh, p: Pos2) -> Option<[f32; 3]> {
        m.vertices.as_chunks::<4>().0.iter().find_map(|v| {
            let r = Rect::from_min_max(v[0].pos, v[3].pos);
            let t = (p.x - r.left()) / r.width();
            let mix = |a: u8, b: u8| f32::from(a) * (1.0 - t) + f32::from(b) * t;
            let (a, b) = (v[0].color, v[1].color);
            r.contains(p)
                .then(|| [mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b())])
        })
    }

    #[test]
    fn the_mesh_has_the_colors_of_the_gradient() {
        let ring = vec![vec![
            pos2(0.0, 0.0),
            pos2(200.0, 0.0),
            pos2(200.0, 100.0),
            pos2(0.0, 100.0),
        ]];
        let s = |at, r, g, b| GradientStop {
            at,
            color: Rgb(r, g, b),
        };
        // A jump from red to green in the middle.
        let stops = [
            s(0.0, 255, 0, 0),
            s(0.5, 255, 0, 0),
            s(0.5, 0, 255, 0),
            s(1.0, 0, 0, 255),
        ];
        for shape in [
            GradientShape::Linear {
                from: Point::new(20.0, 10.0),
                to: Point::new(170.0, 80.0),
            },
            GradientShape::Radial {
                center: Point::new(90.0, 40.0),
                u: Point::new(80.0, 20.0),
                v: Point::new(-10.0, 50.0),
            },
        ] {
            let g = Gradient::new(shape, &stops).unwrap();
            let m = mesh(&ring, &g, 1.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0)));
            assert!(m.vertices.len() < 100 * 4 * 40);
            for (x, y) in [
                (5.0, 5.5),
                (80.0, 40.5),
                (100.0, 50.5),
                (150.0, 20.5),
                (190.0, 95.5),
                (30.0, 80.5),
            ] {
                let want = g.color_at(Point::new(x, y));
                let have = color_at(&m, pos2(x as f32, y as f32)).expect("inside");
                for (a, b) in have.iter().zip([want.0, want.1, want.2]) {
                    assert!((a - f32::from(b)).abs() < 12.0, "{shape:?} {x} {y}: {have:?} {want:?}");
                }
            }
        }
    }
}
