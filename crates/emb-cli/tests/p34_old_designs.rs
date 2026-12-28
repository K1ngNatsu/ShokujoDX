//! A check for phase P34: random designs with only the settings of before the
//! phase (round stones, artwork in one color, cross stitch, and stitches with
//! them) have the same project text, stones, stitches, machine file, outlines,
//! template and pictures. The test writes one line for each random design (the
//! hashes) and compares the lines with a file of an earlier commit:
//! `EMB_OLD_DESIGNS=<file> cargo test --release -p emb-cli --test p34_old_designs -- --ignored --nocapture`
//! (the file is written if it is not there; make it with the commit before
//! your change).

use std::hash::{Hash, Hasher};

use emb_geom::{BBox, Path, Point, Transform};
use emb_model::bling::{BlingFill, STONE_SIZES};
use emb_model::cross::{CrossStitch, Part};
use emb_model::{Bling, BlingLayout, Design, FillParams, ObjectKind, Rgb, RunningParams, Stone, VectorStyle, project};

/// A small random number maker with a fixed start (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn n(&mut self, n: usize) -> usize {
        ((self.next() >> 11) % n as u64) as usize
    }
    fn f(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn p(&mut self, r: f64) -> Point {
        Point::new(self.f(-r, r), self.f(-r, r))
    }
    fn path(&mut self) -> Path {
        let c = self.p(25.0);
        match self.n(4) {
            0 => Path::ellipse(c, self.f(2.0, 20.0), self.f(2.0, 20.0)),
            1 => Path::rect(BBox::from_center_size(c, self.f(3.0, 40.0), self.f(3.0, 40.0))),
            2 => {
                let points: Vec<Point> = (0..3 + self.n(5)).map(|_| self.p(30.0)).collect();
                Path::polygon(&points)
            }
            _ => (0..1 + self.n(4)).fold(Path::new().move_to(c), |p, _| p.line_to(self.p(30.0))),
        }
    }
    fn color(&mut self) -> Rgb {
        Rgb(self.n(256) as u8, self.n(256) as u8, self.n(256) as u8)
    }
    fn kind(&mut self) -> ObjectKind {
        match self.n(7) {
            0..=2 => {
                let stone = Stone {
                    ss: STONE_SIZES[self.n(STONE_SIZES.len())].0,
                    color: self.color(),
                    name: ["Crystal", "Gold", ""][self.n(3)].into(),
                    ..Stone::default()
                };
                let layout = match self.n(3) {
                    0 => BlingLayout::Stones {
                        points: (0..1 + self.n(20)).map(|_| self.p(30.0)).collect(),
                    },
                    1 => BlingLayout::Run { path: self.path() },
                    _ => BlingLayout::Fill {
                        outer: self.path(),
                        holes: (0..self.n(2)).map(|_| self.path()).collect(),
                        fill: match self.n(2) {
                            0 => BlingFill::Rings,
                            _ => BlingFill::Rows {
                                angle_deg: self.f(0.0, 180.0),
                            },
                        },
                    },
                };
                let mut b = Bling::new(stone, layout);
                b.gap_mm = self.f(0.1, 2.0);
                b.remove_overlaps = self.n(4) > 0;
                ObjectKind::Bling(Box::new(b))
            }
            3 => {
                let c = self.color();
                let style = match self.n(3) {
                    0 => VectorStyle::stroked(c),
                    _ => VectorStyle::filled(c),
                };
                ObjectKind::Vector {
                    path: self.path(),
                    style,
                }
            }
            4 => {
                let mut x = CrossStitch::new(self.p(5.0), self.f(1.0, 3.0));
                for _ in 0..self.n(40) {
                    let part = Part::all()[self.n(Part::all().len())];
                    x.set(self.n(14) as i32, self.n(14) as i32, part);
                }
                x.add_line([0, 0], [self.n(9) as i32 + 1, 2]);
                ObjectKind::CrossStitch(Box::new(x))
            }
            5 => ObjectKind::Fill {
                outer: self.path(),
                holes: Vec::new(),
                params: FillParams::default(),
            },
            _ => ObjectKind::Running {
                path: self.path(),
                params: RunningParams::default(),
            },
        }
    }
}

fn hash(v: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// The hashes of all that comes out of `d`, with a name for each.
fn hashes(d: &Design, picture: bool) -> String {
    let text = project::to_string(d);
    let opts = emb_cli::plan_options(d, None).unwrap();
    let plan = emb_cli::plan(d, &opts);
    let stones: Vec<String> = (d.stones().iter())
        .map(|s| {
            format!(
                "{:x} {:x} {:x} {:?} {}",
                (s.at.x + 0.0).to_bits(),
                (s.at.y + 0.0).to_bits(),
                s.radius.to_bits(),
                s.color,
                s.overlaps
            )
        })
        .collect();
    let mut out = format!(
        "text {:x} stones {:x} plan {:x} dst {:x} outlines {:x}",
        hash(&text),
        hash(&stones),
        emb_cli::fingerprint(&plan.stitches),
        hash(emb_formats::write_machine("dst", &plan.stitches, "x", "2026-01-01")),
        hash(emb_render::svg::outlines(d)),
    );
    if let Some(t) = d.stone_template(0.3) {
        out += &format!(
            " svg {:x} dxf {:x}",
            hash(emb_formats::stones::svg(&t)),
            hash(emb_formats::stones::dxf(&t))
        );
    }
    let mut data = emb_render::sheet::SheetData::from_stitches("x", &plan.stitches);
    data.set_not_thread(d);
    data.process_steps = emb_render::sheet::process_steps(d, "x");
    let pages = emb_render::sheet::production(&data, emb_render::page::Paper::A4);
    out += &format!(" sheet {:x}", hash(emb_render::pdf::write(&pages, "x")));
    if picture {
        for flat in [true, false] {
            let look = emb_cli::picture_look(d, flat);
            let spans = plan.spans.iter().map(|s| (s.object, s.records.clone()));
            let pic = emb_render::picture::design_picture(d, &plan.stitches, spans, None, 4.0, 2.0, None, &look);
            out += &format!(" {} {:x}", if flat { "flat" } else { "3d" }, hash(pic.png()));
        }
    }
    out
}

#[test]
#[ignore = "a comparison with an earlier commit; run it by hand in a release build"]
fn old_designs_are_the_same() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let mut lines = String::new();
    for i in 0..1500 {
        let mut d = Design::new("old");
        for _ in 0..1 + r.n(4) {
            let c = r.color();
            d.add_thread("T", c);
        }
        for _ in 0..1 + r.n(5) {
            let t = d.threads[r.n(d.threads.len())].id;
            let k = r.kind();
            d.add_object(t, k);
        }
        lines += &format!("{i} {}\n", hashes(&d, i % 5 == 0));
        // Turned, mirrored and scaled.
        let ids: Vec<_> = d.objects().iter().map(|o| o.id).collect();
        let t = match r.n(4) {
            0 => Transform::rotate_deg(r.f(0.0, 360.0)),
            1 => Transform::scale(-1.0, 1.0),
            2 => Transform::scale(r.f(0.5, 1.8), r.f(0.5, 1.8)),
            _ => Transform::translate(r.f(-9.0, 9.0), r.f(-9.0, 9.0)),
        };
        d.transform_objects(&ids, &t);
        let back = project::from_str(&project::to_string(&d)).unwrap();
        lines += &format!("{i}b {}\n", hashes(&back, false));
    }
    let Some(file) = std::env::var_os("EMB_OLD_DESIGNS") else {
        println!("{} designs; EMB_OLD_DESIGNS is not set", lines.lines().count());
        return;
    };
    match std::fs::read_to_string(&file) {
        Err(_) => std::fs::write(&file, &lines).unwrap(),
        Ok(old) => {
            let other: Vec<_> = (old.lines().zip(lines.lines())).filter(|(a, b)| a != b).collect();
            for (a, b) in other.iter().take(20) {
                println!("- {a}\n+ {b}");
            }
            println!("{} designs, {} other ones", lines.lines().count(), other.len());
            assert_eq!(old.lines().count(), lines.lines().count());
            assert!(other.is_empty());
        }
    }
}
