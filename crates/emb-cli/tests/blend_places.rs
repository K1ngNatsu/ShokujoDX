//! Where the thread of a density that changes goes (P31, ADR 0329): with each
//! turn and mirror of the shape, over all sections of a fill of columns, over
//! the cut of a hooping; and the density of a fill between two lines.

use emb_geom::{BBox, Path, Point, Transform, math};
use emb_model::object::Accordion;
use emb_model::{
    BlendThreads, ColumnPattern, Design, DirectionLine, FillParams, FillPattern, HoopCatalog, HoopingLayout, ObjectId,
    ObjectKind, Rgb, RowShare, StitchKind, Underlay, blend, hooping, project,
};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn design(kind: ObjectKind) -> (Design, ObjectId) {
    let mut d = Design::new("a");
    let t = d.add_thread("a", Rgb(200, 30, 30));
    let id = d.add_object(t, kind);
    (d, id)
}

/// The stitches of the design.
fn lines(d: &Design) -> Vec<(Point, Point)> {
    let s = emb_stitch::build_plan(d, &Default::default(), &mut Default::default()).stitches;
    (s.records.windows(2))
        .filter(|w| w.iter().all(|r| r.kind == StitchKind::Stitch))
        .map(|w| (w[0].pos, w[1].pos))
        .collect()
}

/// The middle and the length of all thread.
fn middle(d: &Design) -> (Point, f64) {
    let (mut m, mut all) = (Point::ZERO, 0.0);
    for (a, b) in lines(d) {
        let l = a.distance(b);
        m += a.midpoint(b) * l;
        all += l;
    }
    (m * (1.0 / all.max(1e-9)), all)
}

fn wave(y: f64) -> Vec<Point> {
    (0..=40)
        .map(|i| {
            let t = f64::from(i) / 40.0;
            p(-25.0 + 50.0 * t, y + 4.0 * math::sin(t * 6.0))
        })
        .collect()
}

/// Each type with a density, with real guide lines.
fn types() -> Vec<(String, FillParams)> {
    let mut all: Vec<FillPattern> = FillPattern::all();
    all.push(FillPattern::Florentine { guide: wave(0.0) });
    all.push(FillPattern::Guided {
        guides: vec![wave(0.0)],
    });
    all.push(FillPattern::Guided {
        guides: vec![wave(-10.0), vec![p(-25.0, 9.0), p(25.0, 12.0)]],
    });
    all.push(FillPattern::Columns {
        column: ColumnPattern::Satin,
    });
    let mut out: Vec<(String, FillParams)> = all
        .into_iter()
        .map(|q| {
            let guides = match &q {
                FillPattern::Guided { guides } => guides.len(),
                FillPattern::Florentine { guide } => guide.len().min(1),
                _ => 0,
            };
            (
                format!("{} ({guides} guides)", q.name()),
                FillParams::default().with_pattern(q),
            )
        })
        .collect();
    let mut along = FillParams::default().with_pattern(FillPattern::Columns {
        column: ColumnPattern::Satin,
    });
    along.direction = Some(DirectionLine {
        points: vec![p(-24.0, 2.0), p(0.0, -3.0), p(24.0, 2.0)],
        angle_deg: 80.0,
        rest_angle_deg: None,
    });
    out.push(("Satin along a line".into(), along));
    out.retain(|(_, q)| q.has_density_profile());
    out
}

/// The thread stays at its place of the shape: a turn or a mirror does not
/// put the dense side on the other side. (The review of P31: guided and
/// Florentine fills did, up to 15 mm.)
#[test]
fn the_density_turns_with_the_shape() {
    let mut turns: Vec<(String, Transform)> = (1..24)
        .map(|k| (format!("turn {}", k * 15), Transform::rotate_deg(f64::from(k) * 15.0)))
        .collect();
    for (x, y) in [(-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (1.3, 0.8), (-0.8, 1.2)] {
        turns.push((format!("scale {x} {y}"), Transform::scale(x, y)));
    }
    let mut n = 0;
    for (name, params) in types() {
        for angle_deg in [0.0, 45.0] {
            for share in [true, false] {
                let mut params = FillParams {
                    angle_deg,
                    underlay: Underlay::None,
                    ..params.clone()
                };
                if share {
                    params.share = Some(Box::new(RowShare::of_layers(&[[100.0, 60.0, 20.0, 0.0, 0.0]])[0]));
                } else {
                    params.set_accordion(Some(Accordion {
                        points: vec![(0.0, 1.0), (1.0, 8.0)],
                    }));
                }
                let (d, id) = design(ObjectKind::Fill {
                    outer: Path::ellipse(p(0.0, 0.0), 22.0, 16.0),
                    holes: Vec::new(),
                    params,
                });
                let (from, _) = middle(&d);
                // The rows of motifs and of an open zigzag are far apart, so
                // a few rows are a coarse measure. A turn moves the grid of
                // the motifs.
                let off = |turn: &str| match &name {
                    // The ends of its middle line go to other places of the
                    // edge.
                    n if n.starts_with("Contour") && turn.starts_with("scale") => 4.0,
                    n if n.starts_with("Motif") => 5.5,
                    n if n.contains("igzag") => 2.5,
                    _ => 2.0,
                };
                for (turn, t) in &turns {
                    let mut e = d.clone();
                    e.transform_objects(&[id], t);
                    let (to, _) = middle(&e);
                    let want = t.apply(from);
                    assert!(
                        to.distance(want) < off(turn),
                        "{name}, angle {angle_deg}, blend {share}, {turn}: {:.1} mm off",
                        to.distance(want)
                    );
                    n += 1;
                }
            }
        }
    }
    assert!(n > 1000, "{n}");
}

fn star() -> Path {
    let pts: Vec<Point> = (0..10)
        .map(|i| {
            let (s, c) = math::sin_cos_deg(f64::from(i) * 36.0);
            p(c, s) * if i % 2 == 0 { 25.0 } else { 10.0 }
        })
        .collect();
    Path::polygon(&pts)
}

/// The mean height of the stitches of each fifth of the star.
fn thread_by_height(d: &Design) -> [f64; 5] {
    let mut out = [0.0; 5];
    for (a, b) in lines(d) {
        let k = ((a.midpoint(b).y + 24.0) / 48.0 * 5.0).clamp(0.0, 4.9) as usize;
        out[k] += a.distance(b);
    }
    out
}

/// A star is five sections or more. The density goes over the star one time,
/// not over each of its points; a design of before sews as before.
#[test]
fn the_density_goes_one_time_over_all_sections() {
    let fill = |column: bool| {
        let q = if column {
            FillPattern::Columns {
                column: ColumnPattern::Satin,
            }
        } else {
            FillPattern::FlexiSplit {
                pattern: Default::default(),
                scale: 1.0,
            }
        };
        let params = FillParams {
            angle_deg: 0.0,
            underlay: Underlay::None,
            ..FillParams::default().with_pattern(q)
        };
        ObjectKind::Fill {
            outer: star(),
            holes: Vec::new(),
            params,
        }
    };
    for column in [true, false] {
        let (full, id) = design(fill(column));
        let all = thread_by_height(&full);
        let part = |set: &dyn Fn(&mut FillParams)| {
            let mut d = full.clone();
            if let ObjectKind::Fill { params, .. } = &mut d.object_mut(id).unwrap().kind {
                set(params);
            }
            let own = thread_by_height(&d);
            let parts: [f64; 5] = std::array::from_fn(|i| own[i] / all[i].max(1e-9));
            parts
        };
        let falls = |v: &[f64; 5]| v.windows(2).all(|w| w[1] < w[0] + 0.02);
        let share = part(&|q| {
            q.share = Some(Box::new(RowShare::of_layers(&[[100.0, 75.0, 50.0, 25.0, 0.0]])[0]));
        });
        assert!(
            falls(&share) && share[0] > 0.75 && share[4] < 0.25,
            "{column} {share:?}"
        );
        let fade = || {
            Some(Accordion {
                points: vec![(0.0, 1.0), (1.0, 8.0)],
            })
        };
        let new = part(&|q| q.set_accordion(fade()));
        assert!(falls(&new) && new[0] > 0.5 && new[4] < 0.33, "{column} {new:?}");
        // A profile of before starts again in each section.
        let old = part(&|q| q.accordion = fade());
        assert!(!falls(&old), "{column} {old:?}");
    }
}

/// A new version of the file only where 0.9.0 sews the profile in another way.
#[test]
fn a_profile_on_rows_keeps_the_version() {
    for (name, params) in types() {
        let mut new = params.clone();
        new.set_accordion(Some(Accordion::presets()[0].1.clone()));
        let kind = |params: &FillParams| ObjectKind::Fill {
            outer: star(),
            holes: Vec::new(),
            params: params.clone(),
        };
        let version = |q: &FillParams| {
            let v: serde_json::Value = serde_json::from_str(&project::to_string(&design(kind(q)).0)).unwrap();
            v["version"].as_u64().unwrap()
        };
        let mut old = params.clone();
        old.accordion = new.accordion.clone();
        let same = lines(&design(kind(&old)).0) == lines(&design(kind(&new)).0);
        assert_eq!(version(&new) == version(&params), same, "{name}");
        // The setting is there only where it does something, and it does no
        // harm where a file has it.
        assert_eq!(new.curve_profile, !same, "{name}");
        let mut forced = old.clone();
        forced.curve_profile = true;
        assert_eq!(version(&forced), version(&new), "{name}");
        // Another type takes the profile along, with the setting it needs.
        let turned = new.with_pattern(FillPattern::Contour);
        assert!(turned.active_accordion().is_some(), "{name}");
        assert!(!turned.with_pattern(FillPattern::Tatami).curve_profile, "{name}");
    }
}

/// The part of a blend in each hooping has the rows that the whole has there.
#[test]
fn a_curved_blend_goes_on_over_the_cut_of_a_hooping() {
    let hoops = HoopCatalog::builtin();
    let hoop = hoops.get("topaz20_crown").unwrap();
    let mut n = 0;
    for (name, params) in types() {
        if !params.has_curve_profile() {
            continue;
        }
        let params = FillParams {
            angle_deg: 90.0,
            underlay: Underlay::None,
            ..params
        };
        let (mut d, id) = design(ObjectKind::Fill {
            outer: Path::rect(BBox::from_center_size(p(0.0, 0.0), 340.0, 60.0)),
            holes: Vec::new(),
            params,
        });
        let ids = d
            .apply_blend(id, &blend::blends()[0], BlendThreads::OfTheBlend)
            .unwrap();
        for id in &ids[1..] {
            d.remove_object(*id);
        }
        if let ObjectKind::Fill { params, .. } = &mut d.object_mut(ids[0]).unwrap().kind {
            params.underlay = Underlay::None;
        }
        // The thread in strips of 20 mm.
        let strips = |all: &[(Point, Point)]| {
            let mut out = [0.0; 17];
            for (a, b) in all {
                out[((a.midpoint(*b).x + 170.0) / 20.0).clamp(0.0, 16.9) as usize] += a.distance(*b);
            }
            out
        };
        let whole = strips(&lines(&d));
        let most = whole.iter().copied().fold(0.0, f64::max);
        d.hooping = HoopingLayout::auto(&d, hoop, hooping::DEFAULT_OVERLAP_MM, hooping::DEFAULT_MARGIN_MM);
        let views = d.hoopings(hoop);
        assert!(views.len() > 1);
        let mut parts = Vec::new();
        for v in &views {
            // Only the fill, not the marks of the hooping.
            let mut o = v.design.clone();
            let marks: Vec<ObjectId> = (o.objects().iter())
                .filter(|o| !matches!(o.kind, ObjectKind::Fill { .. }))
                .map(|o| o.id)
                .collect();
            for m in marks {
                o.remove_object(m);
            }
            let back = o.from_hoop_transform();
            parts.extend(lines(&o).into_iter().map(|(a, b)| (back.apply(a), back.apply(b))));
        }
        let cut = strips(&parts);
        for (k, (a, b)) in whole.iter().zip(&cut).enumerate() {
            // The parts overlap at the cut (strip 8), and each has its own
            // travel along the edge.
            assert!(
                k == 8 || (a - b).abs() < most * 0.25,
                "{name}, strip {k}: {b:.0} mm of {a:.0} mm\n{whole:.0?}\n{cut:.0?}"
            );
        }
        n += 1;
    }
    assert!(n >= 8, "{n}");
}

fn arc(r: f64, from: f64, to: f64) -> Vec<Point> {
    (0..=60)
        .map(|i| {
            let (s, c) = math::sin_cos_deg(from + (to - from) * f64::from(i) / 60.0);
            p(c, s) * r
        })
        .collect()
}

/// The layers of thread in each cell of 3 mm that is inside `ring`.
fn layers(d: &Design, ring: &[Point], spacing: f64) -> Vec<f64> {
    const CELL: f64 = 3.0;
    let mut long = std::collections::BTreeMap::new();
    for (a, b) in lines(d) {
        let n = (a.distance(b) / 0.05).ceil().max(1.0) as usize;
        for i in 0..n {
            let q = a.lerp(b, (i as f64 + 0.5) / n as f64);
            *long
                .entry(((q.x / CELL).floor() as i64, (q.y / CELL).floor() as i64))
                .or_insert(0.0) += a.distance(b) / n as f64;
        }
    }
    let mut out = Vec::new();
    for x in -20..20_i64 {
        for y in -20..20_i64 {
            let o = p(x as f64, y as f64) * CELL;
            let inside = |i: usize| {
                let q = o + p((i % 5) as f64, (i / 5) as f64) * (CELL / 4.0);
                emb_geom::region::ring_contains(ring, q)
            };
            if (0..25).all(inside) {
                out.push(long.get(&(x, y)).copied().unwrap_or(0.0) * spacing / (CELL * CELL));
            }
        }
    }
    out
}

/// No place between two lines has more than about one layer: also where the
/// lines cross, and in a ring that is nearly closed.
#[test]
fn a_fill_between_lines_has_one_layer() {
    for (name, a, b) in [
        (
            "crossing",
            vec![p(-25.0, -10.0), p(25.0, 10.0)],
            vec![p(-25.0, 10.0), p(25.0, -10.0)],
        ),
        ("C", arc(25.0, 200.0, 520.0), arc(10.0, 200.0, 520.0)),
        ("half ring", arc(25.0, 180.0, 380.0), arc(10.0, 180.0, 380.0)),
        (
            "U",
            vec![p(-20.0, -20.0), p(-20.0, 20.0), p(20.0, 20.0), p(20.0, -20.0)],
            vec![p(-10.0, -20.0), p(-10.0, 10.0), p(10.0, 10.0), p(10.0, -20.0)],
        ),
        (
            "plain",
            vec![p(-25.0, -10.0), p(25.0, -10.0)],
            vec![p(-25.0, 10.0), p(25.0, 10.0)],
        ),
    ] {
        let mut ring = a.clone();
        ring.extend(b.iter().rev());
        let params = FillParams {
            even_density: true,
            underlay: Underlay::None,
            ..FillParams::default().with_pattern(FillPattern::Guided { guides: vec![a, b] })
        };
        let spacing = params.spacing_mm;
        let (d, _) = design(ObjectKind::Fill {
            outer: Path::polygon(&ring),
            holes: Vec::new(),
            params,
        });
        let l = layers(&d, &ring, spacing);
        assert!(l.len() > 20, "{name}");
        let (least, most) = l
            .iter()
            .fold((f64::INFINITY, 0.0_f64), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(least > 0.7 && most < 1.6, "{name}: {least:.2} to {most:.2} layers");
    }
}
