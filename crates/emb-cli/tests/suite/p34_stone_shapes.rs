//! Rhinestones of each shape, with a direction, in the flat picture, in the 3D
//! look, near and tilted (the second review of P34): the stones have the same
//! place, size, turn and color in each of them.

use emb_geom::{BBox, Point};
use emb_model::{Bling, BlingLayout, Design, ObjectKind, Rgb, Rotation, Stone, StoneShape};
use emb_render::picture::design_picture;
use emb_render::raster::Picture;
use emb_render::surface::lay;
use emb_render::tilt::{Camera, Relief, project};

const PPM: f64 = 20.0;

/// One stone, turned by 25°, in a design that is turned by `rotation`.
fn one(shape: StoneShape, rotation: Rotation) -> Design {
    let mut d = Design::new("shape");
    d.rotation = rotation;
    d.background = Some(Rgb(250, 250, 250));
    let t = d.add_thread("T", Rgb(0, 0, 0));
    let stone = Stone {
        color: Rgb(200, 20, 40),
        ..Stone::default().with_shape(shape)
    };
    let mut b = Bling::new(
        stone,
        BlingLayout::Stones {
            points: vec![Point::new(3.0, 2.0)],
        },
    );
    b.turn_deg = 25.0;
    d.add_object(t, ObjectKind::Bling(Box::new(b)));
    d
}

/// The middle and the size of the red pixels, in pixels.
fn red(p: &Picture) -> (Point, BBox, usize) {
    let mut b: Option<BBox> = None;
    let (mut sum, mut n) = (Point::ZERO, 0);
    for (i, c) in p.rgba.chunks(4).enumerate() {
        if i32::from(c[0]) - i32::from(c[1]) > 40 && c[3] > 128 {
            let q = Point::new((i as u32 % p.width) as f64, (i as u32 / p.width) as f64);
            match &mut b {
                Some(b) => b.include(q),
                None => b = Some(BBox::new(q, q)),
            }
            sum += q;
            n += 1;
        }
    }
    (sum * (1.0 / n.max(1) as f64), b.expect("a stone"), n)
}

fn pictures(d: &Design) -> Vec<Picture> {
    let plan = emb_cli::plan(d, &emb_cli::plan_options(d, None).unwrap());
    let mut out: Vec<Picture> = [true, false]
        .into_iter()
        .map(|flat| {
            let look = emb_cli::picture_look(d, flat);
            design_picture(d, &plan.stitches, [], None, PPM, 2.0, d.background, &look)
        })
        .collect();
    let pieces = emb_render::strand::pieces(d);
    let laid = lay(&[], &pieces);
    let at = d.output_transform().apply(Point::new(3.0, 2.0));
    let area = BBox::from_center_size(at, 10.0, 10.0);
    let preset = emb_model::FabricCatalog::builtin().of(d);
    let fabric = Some((Rgb(250, 250, 250), emb_render::fabric::FabricLook::of(&preset, d)));
    let surface = laid.surface_on(area, PPM, &Default::default(), None);
    let relief = Relief::of(&surface, &Default::default(), fabric.clone());
    for tilt_deg in [0.0, 50.0] {
        let camera = Camera {
            center: at,
            px_per_mm: PPM,
            turn_deg: 0.0,
            tilt_deg,
            lift: 1.0,
        };
        out.push(project(
            &relief,
            &camera,
            surface.width,
            surface.height,
            [250, 250, 250, 255],
        ));
    }
    out
}

#[test]
fn a_stone_is_the_same_in_each_view() {
    for shape in StoneShape::ALL {
        for rotation in [Rotation::Deg0, Rotation::Deg90] {
            let d = one(shape, rotation);
            let all = pictures(&d);
            let want = {
                let s = &d.stones()[0];
                let to_out = d.output_transform();
                BBox::from_points(s.outline().into_iter().map(|p| to_out.apply(p))).unwrap()
            };
            let middle = |p: &Picture| {
                let (m, b, _) = red(p);
                (m.x - b.center().x, m.y - b.center().y)
            };
            let flat = red(&all[0]);
            // The height comes from the widest place of the stone, not from
            // the middle of its box (a drop, a heart).
            if !shape.is_round() {
                let s = &emb_render::sheet::stones_of(&d).0[0];
                let deep = emb_model::stone_shape::depth(s.outline.as_deref().unwrap());
                assert!((s.half.unwrap() - deep).abs() < 1e-6 && deep > 0.6, "{shape:?}: {deep}");
            }
            for (k, p) in all.iter().enumerate() {
                let what = format!("{shape:?} at {rotation:?}, view {k}");
                let (_, b, n) = red(p);
                // Tilted by 50°, a stone is less high: 0.64 of it.
                let low = if k == 3 { 50f64.to_radians().cos() } else { 1.0 };
                assert!((b.width() / PPM - want.width()).abs() < 0.25, "{what}: {b:?} {want:?}");
                // Its side shows, too: it is not more than 2 mm thick.
                let side = if k == 3 { 2.0 * 50f64.to_radians().sin() } else { 0.0 };
                let more = b.height() / PPM - want.height() * low;
                assert!((-0.25..0.25 + side).contains(&more), "{what}: {b:?} {want:?}");
                let part = n as f64 / flat.2 as f64;
                // (A side in the light is near white, and not in the count.)
                let right = if k == 3 { 0.4..1.7 } else { 0.8..1.1 };
                assert!(right.contains(&(part / low)), "{what}: {part}");
                // The heavy side (the tip of a drop, a heart) is at the same side.
                // (Tilted, the light sides move the middle of the count.)
                let (a, c) = (middle(&all[0]), middle(p));
                if k == 3 {
                    continue;
                }
                assert!(
                    (a.0 - c.0).abs() < 0.3 * PPM && (a.1 - c.1).abs() < 0.3 * PPM,
                    "{what}: {a:?} {c:?}"
                );
            }
        }
    }
}

/// Writes one picture of all to the file `EMB_STONE_PICTURE`, to look at it: a
/// row for each shape with the flat picture, the 3D look, and tilted.
#[test]
#[ignore = "writes a picture to look at"]
fn write_the_stone_picture() {
    const SIDE: u32 = 220;
    let file = std::env::var("EMB_STONE_PICTURE").expect("a file");
    let (width, height) = (4 * SIDE, SIDE * StoneShape::ALL.len() as u32);
    let mut rgba = vec![255; (4 * width * height) as usize];
    for (row, shape) in (0..).zip(StoneShape::ALL) {
        for (col, p) in (0..).zip(pictures(&one(shape, Rotation::Deg0))) {
            let w = 4 * p.width.min(SIDE) as usize;
            for y in 0..p.height.min(SIDE) {
                let from = (4 * y * p.width) as usize;
                let to = (4 * ((row * SIDE + y) * width + col * SIDE)) as usize;
                rgba[to..to + w].copy_from_slice(&p.rgba[from..from + w]);
            }
        }
    }
    let all = Picture { width, height, rgba };
    std::fs::write(file, all.png()).unwrap();
}
