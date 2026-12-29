//! The probe of the audit of P34: random stones, letters, gradients and cross
//! stitch, with values out of each range. Run it by hand:
//! `cargo test --release -p emb-cli --test probes p34_probe -- --ignored --nocapture`.

use emb_geom::{BBox, Path, Point, Transform};
use emb_model::bling::{BlingFill, STONE_SIZES, StoneChange, TemplateFiles};
use emb_model::cross::{CrossStitch, Part};
use emb_model::cross_tools as tools;
use emb_model::gradient::{Gradient, GradientStop};
use emb_model::stone_font::{StoneFont, StoneText, TextSide};
use emb_model::{Bling, BlingLayout, Design, ObjectKind, Rgb, Stone, StoneShape, VectorStyle, project};

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn n(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn f(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * (self.next() % 100_000) as f64 / 100_000.0
    }
    /// A value of the range, and sometimes a wild one that a file can have.
    fn wild(&mut self, a: f64, b: f64) -> f64 {
        const ODD: [f64; 9] = [0.0, -1.0, 1e-12, 1e6, -1e6, 9e4, f64::MAX, f64::MIN, 1e-300];
        if self.n(12) == 0 {
            ODD[self.n(ODD.len())]
        } else {
            self.f(a, b)
        }
    }
    fn p(&mut self, r: f64) -> Point {
        Point::new(self.f(-r, r), self.f(-r, r))
    }
    fn path(&mut self) -> Path {
        match self.n(5) {
            0 => Path::ellipse(self.p(30.0), self.f(0.1, 25.0), self.f(0.1, 25.0)),
            1 => Path::rect(BBox::from_center_size(
                self.p(30.0),
                self.f(0.0, 40.0),
                self.f(0.0, 40.0),
            )),
            2 => {
                let n = self.n(3);
                (0..n).fold(Path::new().move_to(self.p(20.0)), |p, _| p.line_to(self.p(20.0)))
            }
            3 => {
                let points: Vec<Point> = (0..3 + self.n(6)).map(|_| self.p(30.0)).collect();
                Path::polygon(&points)
            }
            _ => {
                let p = self.p(20.0);
                Path::new().move_to(p).line_to(p).line_to(p)
            }
        }
    }
    fn stone(&mut self) -> Stone {
        let shape = StoneShape::ALL[self.n(StoneShape::ALL.len())];
        let mut s = Stone::default().with_shape(shape);
        s.ss = if self.n(10) == 0 {
            self.n(100_000) as u32
        } else {
            STONE_SIZES[self.n(8)].0
        };
        s.width_mm = self.wild(1.0, 8.0);
        s.length_mm = self.wild(1.0, 8.0);
        s.color = Rgb(self.n(4) as u8, 0, 9);
        s.name = ["Crystal", "", "a/b:*", "赤"][self.n(4)].into();
        s
    }
    fn bling(&mut self) -> Bling {
        let layout = match self.n(4) {
            0 => BlingLayout::Stones {
                points: (0..self.n(12)).map(|_| self.p(40.0)).collect(),
            },
            1 => BlingLayout::Run { path: self.path() },
            2 => BlingLayout::Fill {
                outer: self.path(),
                holes: (0..self.n(2)).map(|_| self.path()).collect(),
                fill: if self.n(2) == 0 {
                    BlingFill::Rings
                } else {
                    BlingFill::Rows {
                        angle_deg: self.wild(0.0, 180.0),
                    }
                },
            },
            _ => {
                let text: String = (0..self.n(9))
                    .map(|_| ['A', 'q', ' ', '\n', 'Ä', '漢', '8', '&'][self.n(8)])
                    .collect();
                let mut t = StoneText::new(text, self.p(40.0));
                t.font = StoneFont::ALL[self.n(2)];
                t.rows = if self.n(9) == 0 {
                    self.next() as u32
                } else {
                    t.font.rows()[self.n(3)]
                };
                t.width_percent = self.wild(80.0, 150.0);
                t.slant_deg = self.wild(0.0, 25.0);
                t.space = self.wild(0.0, 3.0);
                t.angle_deg = self.wild(-180.0, 180.0);
                t.mirror = self.n(2) == 0;
                t.side = [TextSide::Left, TextSide::Center, TextSide::Right][self.n(3)];
                BlingLayout::Text(t)
            }
        };
        let mut b = Bling::new(self.stone(), layout);
        b.gap_mm = self.wild(0.0, 2.0);
        b.turn_deg = self.wild(-180.0, 180.0);
        b.remove_overlaps = self.n(3) > 0;
        b
    }
}

#[test]
#[ignore = "a long probe; run it by hand in a release build"]
fn probe_p34_stones() {
    let mut r = Lcg(7);
    let dir = std::env::temp_dir().join(format!("emb-p34-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut stones, mut slow, mut refused) = (0, (0.0f64, 0), 0);
    let n = std::env::var("EMB_PROBE_N")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3000);
    for i in 0..n {
        let start = std::time::Instant::now();
        let mut d = Design::new("p");
        let t = d.add_thread("T", Rgb(0, 0, 0));
        for _ in 0..1 + r.n(4) {
            let b = r.bling();
            d.add_object(t, ObjectKind::Bling(Box::new(b)));
        }
        let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
        // A file with a value out of its range does not open. In memory it
        // must only not stop the program.
        if project::from_str(&project::to_string(&d)).is_err() {
            let _ = (d.stones(), d.stone_template(0.3));
            refused += 1;
            let s = start.elapsed().as_secs_f64();
            if s > 0.5 {
                println!(
                    "{i}: refused, {s:.2} s {:?}",
                    d.objects().iter().map(|o| &o.kind).collect::<Vec<_>>()
                );
            }
            continue;
        }
        if std::env::var_os("EMB_PROBE_SHOW").is_some() {
            println!(
                "DOING {i} {:?}",
                d.objects().iter().map(|o| &o.kind).collect::<Vec<_>>()
            );
        }
        // Change stones, move the object, change them back.
        for id in &ids {
            let change = match r.n(5) {
                0 => StoneChange::Move(r.p(5.0)),
                1 => StoneChange::Remove,
                2 => StoneChange::Turn(r.wild(-90.0, 90.0)),
                3 => StoneChange::Reset,
                _ => StoneChange::Stone(r.stone()),
            };
            if let Some(ObjectKind::Bling(b)) = d.object_mut(*id).map(|o| &mut o.kind) {
                let places: Vec<Point> = b.laid().iter().step_by(3).map(|s| s.laid).collect();
                let k = b.edit_stones(&places, &change);
                assert_eq!(k, places.len(), "{i} {change:?} {b:?}");
            }
        }
        let before = d.stones();
        assert!(before.iter().all(|s| s.at.x.is_finite() && s.at.y.is_finite()), "{i}");
        // A turn and a mirror move each stone as it is.
        let all_move = ids.iter().all(|id| match &d.object(*id).unwrap().kind {
            ObjectKind::Bling(b) => b.edits.is_empty() && !matches!(b.layout, BlingLayout::Fill { .. }),
            _ => false,
        });
        let m = [
            Transform::rotate_deg(r.f(0.0, 360.0)),
            Transform::scale(-1.0, 1.0),
            Transform::scale(1.0, -1.0),
        ][r.n(3)];
        let mut moved = d.clone();
        moved.transform_objects(&ids, &m);
        let after = moved.stones();
        if all_move && before.iter().all(|s| s.at.length() < 1e4) {
            assert_eq!(before.len(), after.len(), "{i} {m:?}");
            for (a, b) in before.iter().zip(&after) {
                assert!(m.apply(a.at).distance(b.at) < 1e-3, "{i}: {:?} {:?} {m:?}", a.at, b.at);
                let far = (a.outline().iter())
                    .map(|p| m.apply(*p))
                    .map(|p| b.outline().iter().map(|q| q.distance(p)).fold(f64::MAX, f64::min))
                    .fold(0.0, f64::max);
                assert!(
                    far < 0.05 * a.radius.max(1.0) + 0.01,
                    "{i}: {far} {} {:?} {m:?}",
                    a.stone.file_label(),
                    d.objects()
                );
            }
        }
        // Scaled to nearly nothing and back, or flat.
        let mut flat = d.clone();
        flat.transform_objects(
            &ids,
            &Transform::scale(r.wild(0.1, 3.0).clamp(-50.0, 50.0), r.f(0.1, 3.0)),
        );
        assert!(flat.stones().iter().all(|s| s.at.x.is_finite()), "{i}");
        // The file gives the same design, or says that it is out of range.
        let text = project::to_string(&d);
        if let Ok(back) = project::from_str(&text) {
            assert!(back.same_content(&d), "{i}");
            assert_eq!(back.stones(), before, "{i}");
        }
        // Single stones are the same stones.
        let mut single = d.clone();
        single.to_single_stones(&ids);
        let s = single.stones();
        assert_eq!(s.len(), before.len(), "{i}");
        if let Some(t) = d.stone_template(0.3) {
            assert_eq!(t.holes.len(), before.len(), "{i}");
            for how in [TemplateFiles::Colors, TemplateFiles::Stones] {
                let parts = t.parts(how);
                assert_eq!(parts.iter().map(|p| p.1.holes.len()).sum::<usize>(), t.holes.len());
                let mut names: Vec<String> = parts.iter().map(|p| p.0.to_lowercase()).collect();
                names.sort();
                names.dedup();
                assert_eq!(names.len(), parts.len(), "{i}");
            }
            if i % 20 == 0 && t.holes.len() < 5000 {
                for ext in ["svg", "dxf", "pdf"] {
                    let paper = emb_render::page::Paper::A4;
                    emb_cli::write_stone_templates(&d, &dir.join(format!("t.{ext}")), 0.3, TemplateFiles::One, paper)
                        .unwrap();
                }
            }
        }
        stones += before.len();
        let s = start.elapsed().as_secs_f64();
        if s > 1.0 {
            println!("{i}: {s:.2} s, {} stones", before.len());
        }
        if s > slow.0 {
            slow = (s, i);
        }
    }
    std::fs::remove_dir_all(dir).ok();
    println!(
        "{n} designs ({refused} refused), {stones} stones; the slowest {:.2} s (number {})",
        slow.0, slow.1
    );
}

#[test]
#[ignore = "a long probe; run it by hand in a release build"]
fn probe_p34_artwork() {
    let mut r = Lcg(11);
    for i in 0..3000 {
        let shapes: Vec<(Path, VectorStyle, String)> = (0..r.n(5))
            .map(|k| {
                let path = r.path();
                let mut style = match r.n(3) {
                    0 => VectorStyle::stroked(Rgb(r.n(256) as u8, 0, 0)),
                    _ => VectorStyle::filled(Rgb(0, r.n(256) as u8, 0)),
                };
                if let Some(place) = Gradient::place_over(&path, r.n(2) == 0, r.wild(0.0, 360.0)) {
                    let stops: Vec<GradientStop> = (0..r.n(20))
                        .map(|_| GradientStop {
                            at: r.wild(0.0, 1.0),
                            color: Rgb(r.n(256) as u8, 9, 9),
                        })
                        .collect();
                    style.set_gradient(Gradient::new(place, &stops));
                }
                (path, style, format!("shape {k} <&>)("))
            })
            .collect();
        let mut d = Design::new("a");
        let t = d.add_thread("T", Rgb(0, 0, 0));
        for (path, style, name) in &shapes {
            let (path, style) = (path.clone(), style.clone());
            let id = d.add_object(t, ObjectKind::Vector { path, style });
            d.object_mut(id).unwrap().name = Some(name.clone());
        }
        let text = project::to_string(&d);
        if let Ok(b) = project::from_str(&text) {
            assert!(b.same_content(&d), "{i}");
        }
        for ext in ["svg", "pdf", "eps", "dxf", "emf"] {
            let Some(bytes) = emb_formats::artwork_out::write(ext, &shapes) else {
                continue;
            };
            // Our own reader takes it, and damaged copies do not stop it.
            let _ = emb_formats::artwork::import_artwork(ext, &bytes, true);
            if i % 5 == 0 && !bytes.is_empty() {
                let mut bad = bytes.clone();
                for _ in 0..1 + r.n(8) {
                    let k = r.n(bad.len());
                    bad[k] = r.n(256) as u8;
                }
                bad.truncate(r.n(bad.len()) + 1);
                let _ = emb_formats::artwork::import_artwork(ext, &bad, true);
            }
        }
    }
}

#[test]
#[ignore = "a long probe; run it by hand in a release build"]
fn probe_p34_cross() {
    let mut r = Lcg(5);
    for i in 0..2000 {
        let mut d = Design::new("c");
        let threads = [Rgb(200, 0, 0), Rgb(0, 200, 0), Rgb(0, 0, 200)].map(|c| d.add_thread("T", c));
        let g = CrossStitch::new(Point::new(3.0, 4.0), 2.0);
        for step in 0..30 {
            let at = |r: &mut Lcg| (r.n(20) as i32 - 10, r.n(20) as i32 - 10);
            let (a, b, t) = (at(&mut r), at(&mut r), threads[r.n(3)]);
            let part = Part::all()[r.n(11)];
            let with =
                |c: Vec<tools::At>| -> Vec<(i32, i32, Part)> { c.into_iter().map(|(x, y)| (x, y, part)).collect() };
            let locked = |d: &Design| -> Vec<(i32, i32, Option<Part>)> {
                let mut v: Vec<_> = (d.objects().iter())
                    .filter(|o| o.locked)
                    .filter_map(|o| match &o.kind {
                        ObjectKind::CrossStitch(x) => Some(x.cells.iter().map(|c| (c.col, c.row, Some(c.part)))),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                v.sort();
                v
            };
            let before = locked(&d);
            match r.n(10) {
                0 => drop(d.cross_paint(&g, t, &with(tools::line(a, b)))),
                1 => drop(d.cross_paint(&g, t, &with(tools::rect(a, b, r.n(2) == 0)))),
                2 => drop(d.cross_paint(&g, t, &with(tools::ellipse(a, b, r.n(2) == 0)))),
                3 => {
                    if let Ok(c) = d.cross_flood(&g, a) {
                        for [p, q] in tools::outline(&c) {
                            d.cross_add_line(&g, t, p, q);
                        }
                        d.cross_paint(&g, t, &with(c));
                    }
                }
                4 => {
                    let k = [
                        tools::Block::turned,
                        tools::Block::mirrored_across,
                        tools::Block::mirrored_down,
                    ][r.n(3)];
                    let block = k(&d.cross_block(&g, a, b, false));
                    let _ = d.cross_replace_block(&g, a, b, &block, at(&mut r));
                }
                5 => drop(d.cross_place(&g, &d.cross_block(&g, a, b, true), at(&mut r))),
                6 => drop(d.cross_clear_block(&g, a, b)),
                7 => drop(d.cross_erase(&g, &tools::rect(a, b, true))),
                8 => drop(d.cross_paint(&g, t, &with(tools::text_cells("Ab", 1)))),
                _ => {
                    d.lock_cross_color(&g, t, r.n(2) == 0);
                    continue;
                }
            }
            assert_eq!(locked(&d), before, "{i} {step}: a locked cell changed");
            // A cell has one color, the cells are in order, and no object is
            // empty.
            let mut seen = std::collections::HashSet::new();
            for o in d.objects() {
                let ObjectKind::CrossStitch(x) = &o.kind else { continue };
                assert!(!x.is_empty(), "{i} {step}");
                assert!(
                    x.cells.windows(2).all(|w| (w[0].row, w[0].col) < (w[1].row, w[1].col)),
                    "{i} {step}"
                );
                assert!(
                    x.cells.iter().all(|c| seen.insert((c.col, c.row))),
                    "{i} {step}: two colors in a cell"
                );
            }
        }
        let text = project::to_string(&d);
        assert!(project::from_str(&text).unwrap().same_content(&d));
        let _ = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
    }
}
