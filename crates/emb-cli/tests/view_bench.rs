//! The pictures of the reference set of the 3D view (P18 view plan,
//! Milestone 1, ADR 0122): the hash of each picture of `emb-cli
//! view-bench`. A change of a hash is a change of the look of the view.
//!
//! The test writes each picture that changed to `target/tmp/view-bench`,
//! so you can look at it (`emb-cli view-compare` puts it next to the
//! picture before). To accept a change:
//! `INSTA_UPDATE=always cargo test -p emb-cli --test view_bench`, then say
//! why the look changed in the commit message (as for the golden
//! snapshots, CLAUDE.md rule 7).

use std::collections::BTreeMap;
use std::path::Path;

use emb_cli::view;

#[test]
fn the_pictures_of_the_reference_set() {
    let snap = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/view_bench__pictures.snap");
    // `<design>-<zoom> <width>x<height> <hash>` on each line.
    let old: BTreeMap<String, String> = std::fs::read_to_string(&snap)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.to_string(), w.nth(1)?.to_string()))
        })
        .collect();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("view-bench");
    let (mut lines, mut changed) = (Vec::new(), Vec::new());
    let measures = view::REFERENCE
        .iter()
        .map(|r| view::run(r, false))
        .chain(view::fabrics());
    for m in measures {
        assert!(
            m.shots.len() >= 2 * view::ZOOMS.len() || m.name.starts_with("fabric-"),
            "{}",
            m.name
        );
        for s in &m.shots {
            let h = format!("{:016x}", s.hash);
            lines.push(format!("{} {}x{} {h}", s.name, s.picture.width, s.picture.height));
            if old.get(&s.name) != Some(&h) {
                std::fs::create_dir_all(&out).unwrap();
                let path = out.join(format!("{}.png", s.name));
                std::fs::write(&path, s.picture.png()).unwrap();
                changed.push(path.display().to_string());
            }
        }
    }
    if !changed.is_empty() {
        eprintln!("The pictures that changed:\n{}", changed.join("\n"));
    }
    insta::assert_snapshot!("pictures", lines.join("\n"));
}

/// The exit test of Milestone 3 of the view (ADR 0124): the surface of the
/// reference set has the heights of a sew-out.
#[test]
fn the_surface_has_the_heights_of_a_sew_out() {
    use emb_geom::{BBox, Point};
    let laid = |name: &str| {
        let d = emb_cli::corpus::build(name).unwrap();
        let out = d.output_transform();
        (view::lay_design(&d), out)
    };
    let area = |out: &emb_geom::Transform, x: f64, y: f64, w: f64, h: f64| {
        BBox::from_center_size(out.apply(Point::new(x, y)), w, h)
    };
    // A border on a fill is higher than the fill.
    let (l, out) = laid("view-fill-border");
    let border = l.max_height_in(area(&out, 15.6, 15.6, 2.0, 2.0));
    let fill = l.max_height_in(area(&out, 0.0, 0.0, 16.0, 16.0));
    assert!(border > fill + 0.1, "border {border}, fill {fill}");
    // A satin with underlay is higher than one with none (the middle of
    // each column).
    let (l, out) = laid("view-underlay");
    let none = l.mean_height_in(area(&out, -40.0, 0.0, 2.0, 30.0));
    let double = l.mean_height_in(area(&out, -25.0, 0.0, 2.0, 30.0));
    assert!(double > none + 0.05, "with underlay {double}, with none {none}");
    // Puff is the highest of the set.
    let (l, _) = laid("view-puff");
    let all = BBox::new(Point::new(-200.0, -200.0), Point::new(200.0, 200.0));
    let puff = l.max_height_in(all);
    assert!(puff > emb_render::strand::FOAM_MM, "{puff}");
    for r in view::REFERENCE.iter().filter(|r| r.name != "view-puff") {
        let h = laid(r.name).0.max_height_in(all);
        // P21 Milestone 6: the puff letters have no column on top of
        // another now, so puff is the foam and one layer of thread (it was
        // more than 0.5 mm above the stones).
        assert!(h < puff - 0.3, "{}: {h} (puff {puff})", r.name);
    }
}

/// The light of the whole design at the zoom of 16 pixels for each mm and
/// at the levels halved from it (8, 4 and 2 pixels for each mm).
fn levels(name: &str) -> Vec<emb_render::sheen::Light> {
    let d = emb_cli::corpus::build(name).unwrap();
    let laid = view::lay_design(&d);
    // A design with no fabric (lace) on a dark backdrop: the mean light of
    // a picture with transparent pixels is not the light of its area.
    let fabric = d.background.zip(emb_cli::picture_look(&d, false).fabric).or(Some((
        emb_model::Rgb(40, 40, 44),
        emb_render::fabric::FabricLook::new(emb_render::fabric::Weave::Felt),
    )));
    let plan = emb_cli::plan(&d, &emb_cli::plan_options(&d, None).unwrap());
    let all = emb_render::bounds(&emb_render::segments(&plan.stitches))
        .unwrap()
        .expand(2.4);
    let mut s = laid.surface(all, 16.0);
    let mut out = Vec::new();
    for _ in 0..4 {
        out.push(emb_render::sheen::light_values(&s, &Default::default(), fabric.clone()));
        s = s.half();
    }
    out
}

/// The exit test of Milestone 4 of the view (ADR 0125): the mean light of
/// each area of each design of the reference set is the same within 3 % at
/// each zoom level (the light before the tone curve).
#[test]
fn the_zoom_levels_keep_the_light() {
    for name in view::REFERENCE.iter().map(|r| r.name) {
        // Cross stitch on Aida: the crosses cover the middles of the blocks
        // of the cloth, so the fabric that shows is the darker grooves; at a
        // small zoom a pixel has the mean of all of its fabric (ADR 0128).
        let limit = if name == "view-cross-stitch" { 0.04 } else { 0.03 };
        let l = levels(name);
        for (k, small) in l.iter().enumerate().skip(1) {
            let big = l[0].smaller(1 << k);
            assert_eq!((big.width, big.height), (small.width, small.height));
            for gy in 0..4u32 {
                for gx in 0..4u32 {
                    let (x0, x1) = (gx * small.width / 4, (gx + 1) * small.width / 4);
                    let (y0, y1) = (gy * small.height / 4, (gy + 1) * small.height / 4);
                    let (a, b) = (big.mean(x0, y0, x1, y1), small.mean(x0, y0, x1, y1));
                    let rel = (b - a) / a.max(0.01);
                    assert!(
                        rel.abs() < limit,
                        "{name}, level {k}, area {gx},{gy}: {a:.4} and {b:.4}"
                    );
                }
            }
        }
    }
}

/// The exit test of Milestone 4 of the view: the eight satin columns of the
/// reference set have eight brightness values (at least 0.5 % apart), and a
/// column whose stitches go across the light is lighter than one whose
/// stitches go toward it. The photo of the sew-out gives their order. The
/// columns whose stitches go toward the light are near the weakest part of
/// the highlight, so their values are near (less than 1 % apart for some
/// twists of the fibers).
#[test]
fn the_eight_satin_angles_have_eight_brightness_values() {
    use emb_geom::Point;
    let d = emb_cli::corpus::build("view-satin-angles").unwrap();
    let laid = view::lay_design(&d);
    let plan = emb_cli::plan(&d, &emb_cli::plan_options(&d, None).unwrap());
    let all = emb_render::bounds(&emb_render::segments(&plan.stitches))
        .unwrap()
        .expand(2.4);
    let s = laid.surface(all, 8.0);
    let fabric = d.background.zip(emb_cli::picture_look(&d, false).fabric);
    let l = emb_render::sheen::light_values(&s, &Default::default(), fabric.clone());
    let out = d.output_transform();
    let values: Vec<f64> = (0..8)
        .map(|k| {
            let c = out.apply(Point::new(
                -45.0 + 30.0 * f64::from(k % 4),
                -15.0 + 30.0 * f64::from(k / 4),
            ));
            let (x, y) = (((c.x - s.area.min.x) * 8.0) as u32, ((c.y - s.area.min.y) * 8.0) as u32);
            l.mean(x - 10, y - 10, x + 10, y + 10)
        })
        .collect();
    let mut sorted = values.clone();
    sorted.sort_by(f64::total_cmp);
    for p in sorted.windows(2) {
        assert!(p[1] > p[0] * 1.005, "{values:?}");
    }
    // The column at 0° has its stitches across the light (from the top
    // left), the column at 90° has them toward it.
    assert!(values[0] > 1.2 * values[4], "{values:?}");
}

/// The exit test of Milestone 6 of the view (ADR 0127): on a towel with no
/// topping the pile hides a part of the lettering (the edges of its columns
/// most), and the topping keeps all of it on top. (The 8 mm lettering is
/// bold, so it loses about as much as the 20 mm lettering; a line loses
/// more: `surface::tests::a_pile_hides_a_line_more_than_a_wide_column`.)
#[test]
fn thin_stitches_sink_into_a_towel_with_no_topping() {
    use emb_geom::BBox;
    use emb_render::fabric::Ground;
    let d = emb_cli::corpus::build("view-towel").unwrap();
    let laid = view::lay_design(&d);
    let preset = emb_model::FabricCatalog::builtin().of(&d);
    let with = Ground::of(&preset, &d);
    assert!(with.topping, "the towel names a topping");
    let bare = Ground {
        topping: false,
        ..with.clone()
    };
    let out = d.output_transform();
    // The part of the area of an object that threads cover, at 16 pixels
    // for each mm.
    let cover = |g: &Ground, object: usize| {
        let b = d.bbox_of(&[d.objects()[object].id]).unwrap();
        let b = BBox::from_points([out.apply(b.min), out.apply(b.max)]).unwrap();
        let s = laid.surface_on(b, 16.0, &Default::default(), Some(g));
        let n: usize = s.tiles.iter().map(|t| t.cover.len()).sum();
        s.tiles
            .iter()
            .flat_map(|t| t.cover.iter())
            .map(|c| f64::from(*c) / 255.0)
            .sum::<f64>()
            / n as f64
    };
    let lost = |object: usize| 1.0 - cover(&bare, object) / cover(&with, object);
    let (large, thin) = (lost(0), lost(1));
    eprintln!(
        "the pile hides {:.0} % of the large lettering, {:.0} % of the thin one",
        100.0 * large,
        100.0 * thin
    );
    assert!(thin > 0.12 && large > 0.08, "{thin} {large}");
    // A fabric with no pile: the topping changes nothing.
    let cotton = Ground::new(emb_render::fabric::Weave::Plain, 0.25, false);
    let plain = Ground {
        topping: true,
        ..cotton.clone()
    };
    let b = d.bbox_of(&[d.objects()[1].id]).unwrap();
    let b = BBox::from_points([out.apply(b.min), out.apply(b.max)]).unwrap();
    assert_eq!(
        laid.surface_on(b, 8.0, &Default::default(), Some(&cotton)),
        laid.surface_on(b, 8.0, &Default::default(), Some(&plain))
    );
}

#[test]
fn a_column_with_the_base_settings_shows_on_its_outline() {
    // P24 Milestone 2: the fabric pulls the stitches in by the pull
    // compensation of the base settings, so a satin column (Convert to
    // Satin on a shape of 3 mm × 20 mm) shows its thread to its outline
    // and not past it.
    use emb_geom::{BBox, Point};
    let d = columns(&[emb_model::Rgb(200, 30, 30)]);
    let l = view::lay_design(&d);
    let out = d.output_transform();
    let strip = |y0: f64, y1: f64| {
        let (a, b) = (out.apply(Point::new(-8.0, y0)), out.apply(Point::new(8.0, y1)));
        BBox::new(
            Point::new(a.x.min(b.x), a.y.min(b.y)),
            Point::new(a.x.max(b.x), a.y.max(b.y)),
        )
    };
    for side in [-1.0, 1.0] {
        let inside = l.max_height_in(strip(side * 1.3, side * 1.45));
        let outside = l.max_height_in(strip(side * 1.6, side * 1.85));
        assert!(inside > 0.05, "side {side}: no thread inside the outline ({inside})");
        assert_eq!(outside, 0.0, "side {side}: thread past the outline");
    }
}

/// A design with one satin column for each thread of `colors` (Convert to
/// Satin on a shape of 3 mm × 20 mm, the base settings), the column `k`
/// with its middle at y = 10 k mm.
fn columns(colors: &[emb_model::Rgb]) -> emb_model::Design {
    use emb_geom::{BBox, Path, Point};
    use emb_model::vector::{ConvertTo, rebuild};
    let mut d = emb_model::Design::new("columns");
    for (k, c) in colors.iter().enumerate() {
        let thread = d.add_thread(format!("thread {k}"), *c);
        let y = 10.0 * k as f64;
        let fill = emb_model::ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(-10.0, y - 1.5), Point::new(10.0, y + 1.5))),
            holes: Vec::new(),
            params: Default::default(),
        };
        let made = rebuild(&fill, ConvertTo::Satin, &Default::default()).expect("a column");
        assert!(made.iter().all(|k| matches!(k, emb_model::ObjectKind::Satin { .. })));
        for kind in made {
            d.add_object(thread, kind);
        }
    }
    d
}

/// The luminance (linear light, before the tone curve) of the pixels of the
/// middle of the column `k` of [`columns`] at `ppm` pixels for each mm,
/// in the default light.
fn column_light(d: &emb_model::Design, laid: &emb_render::surface::Laid, k: usize, ppm: f64) -> Vec<f64> {
    use emb_geom::{BBox, Point};
    let out = d.output_transform();
    let y = 10.0 * k as f64;
    let (a, b) = (
        out.apply(Point::new(-8.0, y - 1.0)),
        out.apply(Point::new(8.0, y + 1.0)),
    );
    let area = BBox::new(
        Point::new(a.x.min(b.x), a.y.min(b.y)),
        Point::new(a.x.max(b.x), a.y.max(b.y)),
    );
    let s = laid.surface(area, ppm);
    let l = emb_render::sheen::light_values(&s, &Default::default(), None);
    l.rgba
        .iter()
        .filter(|p| p[3] > 0.99)
        .map(|p| 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
        .collect()
}

#[test]
fn round_threads_show_and_a_dark_thread_stays_dark() {
    // P24 Milestone 3: each thread is round, with a light band on its top
    // and dark sides, so a satin column shows each stitch; a black thread
    // shows black with a light line on each stitch (it was a mid gray: the
    // highlight lay on all of each thread). These columns have their
    // stitches in the direction that shines most. Before the milestone: the
    // black column 0.164, the white spread 0.195; after it 0.096 and 0.294.
    let d = columns(&[emb_model::Rgb(10, 10, 10), emb_model::Rgb(245, 245, 245)]);
    let laid = view::lay_design(&d);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let spread = |v: &[f64]| {
        let m = mean(v);
        (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64).sqrt() / m
    };
    let black = column_light(&d, &laid, 0, 8.0);
    let mut fine = column_light(&d, &laid, 0, 16.0);
    fine.sort_by(f64::total_cmp);
    let band = fine[fine.len() * 95 / 100];
    let white = column_light(&d, &laid, 1, 16.0);
    assert!(mean(&black) < 0.12, "the black column: {}", mean(&black));
    assert!(band > 2.5 * mean(&black), "the light band on black: {band}");
    assert!(spread(&white) > 0.25, "the white column: {}", spread(&white));
}

/// The round sides of a raised area (the report of 2026-12-09): a wide
/// satin with underlay is flat on top and darker at its round sides, as in
/// a sew-out; a satin with no underlay is flat to its edges, so its sides
/// are less dark.
#[test]
fn a_satin_with_underlay_is_darker_at_its_round_sides() {
    use emb_geom::{BBox, Point};
    let d = emb_cli::corpus::build("view-underlay").unwrap();
    let laid = view::lay_design(&d);
    let out = d.output_transform();
    let fabric = d.background.zip(emb_cli::picture_look(&d, false).fabric);
    // How much darker the sides of the column at `x` (6 mm wide) are than
    // its middle: the mean light 2.4 to 2.9 mm from the middle line on
    // each side, against the mean light 0.5 mm or less from it.
    let side_dark = |x: f64| {
        let area = BBox::from_center_size(out.apply(Point::new(x, 0.0)), 8.0, 20.0);
        let l = emb_render::sheen::light_values(&laid.surface(area, 16.0), &Default::default(), fabric.clone());
        let px = |mm: f64| ((mm + 4.0) * 16.0).round() as u32;
        let strip = |a: f64, b: f64| l.mean(px(a), 0, px(b), l.height);
        let sides = (strip(-2.9, -2.4) + strip(2.4, 2.9)) / 2.0;
        let middle = strip(-0.5, 0.5);
        println!("column at {x}: sides {sides:.4}, middle {middle:.4}");
        1.0 - sides / middle
    };
    let (none, double) = (side_dark(-40.0), side_dark(-25.0));
    assert!(double > 0.15, "with underlay {double:.3}");
    assert!(double > none + 0.1, "with underlay {double:.3}, with none {none:.3}");
}
