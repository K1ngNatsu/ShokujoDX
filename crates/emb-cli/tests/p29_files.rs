//! P29 Milestone 4 (ADR 0304): the frame goes out to the operator before the
//! stops of an appliqué, in each machine format, in turned hoops and in the
//! positions of a hoop.

use emb_geom::{BBox, Path, Point};
use emb_model::hooping::HoopingLayout;
use emb_model::{
    AppliqueParams, AppliquePiece, Design, HoopCatalog, HoopSelection, ObjectKind, Rgb, Rotation, StitchDesign,
    StitchKind, StitchRecord,
};
use emb_stitch::{PlanOptions, StitchCache, build_plan};

fn applique(d: &mut Design, b: BBox, frame_out: bool) {
    let t = d
        .threads
        .first()
        .map(|t| t.id)
        .unwrap_or_else(|| d.add_thread("navy", Rgb(0, 0, 80)));
    d.add_object(
        t,
        ObjectKind::Applique {
            pieces: vec![AppliquePiece::new(Path::rect(b), Vec::new())],
            params: AppliqueParams {
                frame_out,
                ..Default::default()
            },
        },
    );
}

fn plan(d: &Design) -> StitchDesign {
    build_plan(d, &PlanOptions::default(), &mut StitchCache::default()).stitches
}

/// The last place before each stop or color change of a file, and the first
/// needle point after it.
fn stops(s: &StitchDesign) -> Vec<(Point, Point)> {
    let first = s.records.iter().position(|r| r.kind == StitchKind::Stitch).unwrap_or(0);
    let r = &s.records[first..];
    let halts = |r: &StitchRecord| matches!(r.kind, StitchKind::Stop | StitchKind::ColorChange);
    (0..r.len())
        .filter(|&i| halts(&r[i]))
        .filter_map(|i| {
            let before = r[..i].iter().rev();
            let mut moves = before.filter(|r| matches!(r.kind, StitchKind::Stitch | StitchKind::Jump));
            let next = r[i..].iter().find(|r| r.kind == StitchKind::Stitch)?;
            Some((moves.next()?.pos, next.pos))
        })
        .collect()
}

const FORMATS: [&str; 10] = ["dst", "exp", "jef", "xxx", "tbf", "tap", "u01", "pes", "pec", "vp3"];

#[test]
fn the_frame_goes_out_in_each_format_that_can_have_it() {
    for (rotation, angle) in [
        (Rotation::Deg0, 0.0),
        (Rotation::Deg90, 0.0),
        (Rotation::Deg180, 90.0),
        (Rotation::Deg0, -90.0),
        (Rotation::Deg270, 33.0),
    ] {
        let mut d = Design::new("out");
        applique(&mut d, BBox::new(Point::new(-12.0, -9.0), Point::new(17.0, 21.0)), true);
        d.hoop.selection = HoopSelection::Preset {
            id: "medium_130x180".into(),
        };
        d.hoop.angle_deg = angle;
        d.rotation = rotation;
        let hoop = HoopCatalog::builtin().get("medium_130x180").unwrap().clone();
        let to = hoop.frame_out_place(None);
        // The back of the machine, in the hoop as it is on the machine.
        assert_eq!(to, Point::new(0.0, 5.0 - hoop.height_mm / 2.0));
        let mut plain = d.clone();
        plain.edit_params(|p| p.frame_out = false);
        let (with, without) = (plan(&d), plan(&plain));
        assert!(without.records.iter().all(|r| r.kind != StitchKind::FrameOut));
        for ext in FORMATS {
            let write = |s: &StitchDesign| emb_formats::write_machine(ext, s, "out", "20000101000000").unwrap();
            let back = emb_formats::read_machine(ext, &write(&with)).unwrap();
            let old = emb_formats::read_machine(ext, &write(&without)).unwrap();
            // The files count from their first stitch or from the middle.
            let first = |s: &StitchDesign| s.records.iter().find(|r| r.kind == StitchKind::Stitch).unwrap().pos;
            let move_by = first(&with) - first(&back);
            let (new_stops, old_stops) = (stops(&back), stops(&old));
            assert_eq!((new_stops.len(), old_stops.len()), (2, 2), "{ext}");
            let says = !emb_formats::design_notes(ext, &d).is_empty();
            assert_eq!(says, ["pes", "pec", "vp3"].contains(&ext), "{ext}");
            assert!(emb_formats::design_notes(ext, &plain).is_empty());
            for ((at, next), planned) in new_stops.iter().zip(stops_of_plan(&with)) {
                let at = *at + move_by;
                if says {
                    assert!(at.distance(to) > 20.0, "{ext}: stays where it is");
                } else {
                    assert!(at.distance(to) < 0.11, "{ext}: {at:?}");
                }
                // The way back is exact.
                assert!((*next + move_by).distance(planned) < 0.11, "{ext}");
            }
            // It gives the same needle points, and no other one.
            let points = |s: &StitchDesign| s.records.iter().filter(|r| r.kind == StitchKind::Stitch).count();
            assert_eq!(points(&back), points(&with), "{ext}: {}", points(&old));
        }
    }
}

/// The first needle point after each stop of the plan.
fn stops_of_plan(s: &StitchDesign) -> Vec<Point> {
    (0..s.records.len())
        .filter(|&i| s.records[i].kind == StitchKind::Stop)
        .filter_map(|i| s.records[i..].iter().find(|r| r.kind == StitchKind::Stitch))
        .map(|r| r.pos)
        .collect()
}

trait EditParams {
    fn edit_params(&mut self, f: impl Fn(&mut AppliqueParams));
}

impl EditParams for Design {
    fn edit_params(&mut self, f: impl Fn(&mut AppliqueParams)) {
        for id in self.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            if let ObjectKind::Applique { params, .. } = &mut self.object_mut(id).unwrap().kind {
                f(params);
            }
        }
    }
}

/// In each hooping, also of a hoop with positions and of one that turns, the
/// frame stays in the field that the machine sews.
#[test]
fn the_frame_stays_in_the_field_of_each_hooping() {
    let hoops = HoopCatalog::builtin();
    let mut seen = 0;
    let with_positions = hoops.hoops.iter().filter(|h| !h.positions.is_empty());
    let plain = hoops.hoops.iter().filter(|h| h.id == "medium_130x180");
    for hoop in with_positions.chain(plain) {
        for rotation in [Rotation::Deg0, Rotation::Deg90] {
            for own in [None, Some(Point::new(30.0, 300.0)), Some(Point::new(-1000.0, 40.0))] {
                let mut d = Design::new("big");
                for (x, y) in [(-90.0, -30.0), (60.0, 20.0), (-20.0, -10.0)] {
                    applique(
                        &mut d,
                        BBox::new(Point::new(x, y), Point::new(x + 40.0, y + 30.0)),
                        true,
                    );
                }
                d.rotation = rotation;
                d.frame_out = own;
                let Some(l) = HoopingLayout::auto(&d, hoop, 5.0, 5.0) else {
                    continue;
                };
                d.hooping = Some(l.clone());
                for (k, h) in d.hoopings_of(&hoops).unwrap().iter().enumerate() {
                    let field = l.hoopings[k].hoop_of(hoop);
                    let s = plan(&h.design);
                    let outs: Vec<Point> = (s.records.iter())
                        .filter(|r| r.kind == StitchKind::FrameOut)
                        .map(|r| r.pos)
                        .collect();
                    for p in &outs {
                        assert!(field.contains(*p, 4.99), "{} {k} {own:?}: {p:?}", hoop.id);
                        assert_eq!(*p, field.frame_out_place(own));
                    }
                    let halts = s.records.iter().filter(|r| r.kind == StitchKind::Stop).count();
                    assert!(outs.len() >= halts.min(1), "{}", hoop.id);
                    seen += outs.len();
                }
            }
        }
    }
    assert!(seen > 50, "{seen}");
}

fn all_off() -> emb_cli::OutputOptions {
    emb_cli::OutputOptions {
        formats: Vec::new(),
        worksheet: false,
        approval: false,
        colorways: false,
        films: false,
        picture: false,
        svg: false,
        paper: emb_render::page::Paper::A4,
        fabric: None,
        barcode: emb_render::barcode::BarcodeKind::None,
        stone_template: false,
        stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
        pattern: false,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
        replace: false,
    }
}

/// A fabric of 10 mm squares, blue and yellow.
fn squares(d: &mut Design) -> u32 {
    let rgba = (0..40 * 40u32)
        .flat_map(|i| match (i % 40 < 20) == (i / 40 < 20) {
            true => [20, 60, 220, 255],
            false => [250, 220, 20, 255],
        })
        .collect();
    let picture = emb_render::raster::Picture {
        width: 40,
        height: 40,
        rgba,
    };
    d.add_fabric_picture(emb_model::FabricPicture {
        id: 0,
        name: "squares".into(),
        data: std::sync::Arc::new(picture.png()),
        pixels: (40, 40),
        width_mm: 20.0,
        color: Rgb(135, 140, 120),
    })
}

/// How many pixels of a picture have each color of [`squares`].
fn blue_and_yellow(picture: &emb_render::raster::Picture) -> (usize, usize) {
    let (mut blue, mut yellow) = (0, 0);
    for p in picture.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] == 255) {
        let [r, g, b] = [p[0], p[1], p[2]].map(i32::from);
        blue += usize::from(b > r + 80);
        yellow += usize::from(r > b + 80 && g > b + 60);
    }
    (blue, yellow)
}

/// Lettering in more threads (P27) on a piece: the sheets have the fabric,
/// the colors of the plan and the number of the piece.
#[test]
fn letters_in_threads_of_their_own_are_on_the_sheets_with_the_fabric() {
    let mut d = Design::new("letters on fabric");
    applique(
        &mut d,
        BBox::new(Point::new(-45.0, -20.0), Point::new(45.0, 20.0)),
        true,
    );
    let id = squares(&mut d);
    let first = d.objects()[0].id;
    if let Some(ObjectKind::Applique { pieces, .. }) = d.object_mut(first).map(|o| &mut o.kind) {
        pieces[0].picture = Some(emb_model::FabricFit::new(id));
    }
    let f = emb_letter::bundled::embroidery("Block Sans").unwrap();
    let mut l = emb_model::Lettering::new("HUM", emb_letter::LetterSource::font_ref(&f), 20.0, Point::ZERO);
    let own = d.add_thread("White", Rgb(255, 255, 255));
    l.edit_mut(1).thread = Some(d.add_thread("Red", Rgb(230, 10, 10)));
    emb_letter::relayout(&mut l, &f);
    let text = d.add_object(own, ObjectKind::Lettering(Box::new(l)));
    let to = Point::ZERO - d.object(text).unwrap().control_bbox().unwrap().center();
    d.transform_objects(&[text], &emb_geom::Transform::translate(to.x, to.y));
    let dir = std::env::temp_dir().join(format!("p29-letters-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("letters.embproj");
    std::fs::write(&file, emb_model::project::to_string(&d)).unwrap();
    let options = emb_cli::OutputOptions {
        worksheet: true,
        approval: true,
        pattern: true,
        ..all_off()
    };
    let (files, data) = emb_cli::output(&file, &dir.join("out"), None, &options).unwrap();
    assert!(files.iter().any(|f| f.ends_with("letters pattern.pdf")));
    let plan = emb_cli::plan(&d, &emb_cli::plan_options(&d, None).unwrap());
    let colors: Vec<_> = plan.stitches.threads.iter().map(|t| t.color).collect();
    assert_eq!(data.colors.iter().map(|c| c.color).collect::<Vec<_>>(), colors);
    assert!(colors.contains(&Rgb(230, 10, 10)) && colors.contains(&Rgb(255, 255, 255)));
    assert_eq!(data.fabric_pieces.iter().map(|p| p.number).collect::<Vec<_>>(), [1]);
    let (picture, _) = data.picture.expect("the picture of the approval sheet");
    let (blue, yellow) = blue_and_yellow(&picture);
    let count = |f: fn(i32, i32, i32) -> bool| {
        let px = picture.rgba.as_chunks::<4>().0.iter();
        px.filter(|p| f(i32::from(p[0]), i32::from(p[1]), i32::from(p[2])))
            .count()
    };
    let red = count(|r, g, b| r > g + 80 && r > b + 80);
    let all = picture.rgba.len() / 4;
    assert!(
        blue > all / 10 && yellow > all / 10 && red > all / 100,
        "{blue} {yellow} {red} of {all}"
    );
    match std::env::var("P29_LETTERS_OUT") {
        Ok(out) => std::fs::rename(&dir, out).unwrap(),
        Err(_) => std::fs::remove_dir_all(&dir).unwrap(),
    }
}

/// The box of the approval sheet shows the fabric behind the design, at the
/// size and the place that it has under the stitches.
#[test]
fn the_approval_sheet_shows_the_fabric_behind_the_design() {
    use emb_render::page::{Op, Paper};
    let mut d = Design::new("fabric");
    applique(
        &mut d,
        BBox::new(Point::new(-30.0, -30.0), Point::new(30.0, 30.0)),
        false,
    );
    let id = squares(&mut d);
    d.set_background_picture(Some(id));
    let stitches = emb_cli::plan(&d, &emb_cli::plan_options(&d, None).unwrap()).stitches;
    let mut data = emb_render::sheet::SheetData::from_stitches("fabric", &stitches);
    data.set_background(&d);
    let e = emb_render::picture::Embroidery::of_design(&d, &stitches, std::iter::empty(), None);
    data.set_picture(&e, &emb_cli::picture_look(&d, false));
    let pages = emb_render::sheet::approval(&data, Paper::A4);
    let images: Vec<_> = (pages[0].ops.iter())
        .filter_map(|o| match o {
            Op::Image { rect, picture } => Some((rect, picture)),
            _ => None,
        })
        .collect();
    let (area, cloth) = images[0];
    let (blue, yellow) = blue_and_yellow(cloth);
    let all = cloth.rgba.len() / 4;
    assert!(
        blue > all * 2 / 5 && yellow > all * 2 / 5,
        "{blue} and {yellow} of {all}"
    );
    // The middle of the picture of the fabric is at the middle of the design
    // (at real size on this sheet): a corner of four squares.
    let middle = images[1].0.center();
    let at = |x: f64, y: f64| {
        let q = middle + Point::new(x, y) - area.min;
        let k = f64::from(cloth.width) / area.width();
        let i = ((q.y * k) as usize * cloth.width as usize + (q.x * k) as usize) * 4;
        cloth.rgba[i + 2] > cloth.rgba[i]
    };
    assert_eq!(
        [
            at(-5.0, -5.0),
            at(5.0, -5.0),
            at(-5.0, 5.0),
            at(5.0, 5.0),
            at(15.0, 5.0)
        ],
        [true, false, false, true, false]
    );
}

/// The approval sheet and the picture show the picture of the fabric of a
/// piece, with both of its colors (Milestone 2).
#[test]
fn the_sheets_show_the_fabric_of_a_piece() {
    let mut d = Design::new("fabric");
    applique(
        &mut d,
        BBox::new(Point::new(-30.0, -30.0), Point::new(30.0, 30.0)),
        false,
    );
    let id = squares(&mut d);
    let object = d.objects()[0].id;
    let Some(ObjectKind::Applique { pieces, .. }) = d.object_mut(object).map(|o| &mut o.kind) else {
        panic!("an appliqué")
    };
    pieces[0].picture = Some(emb_model::FabricFit::new(id));
    let dir = std::env::temp_dir().join(format!("p29-sheets-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("fabric.embproj");
    std::fs::write(&file, emb_model::project::to_string(&d)).unwrap();
    let options = emb_cli::OutputOptions {
        approval: true,
        picture: true,
        ..all_off()
    };
    let (_, data) = emb_cli::output(&file, &dir.join("out"), None, &options).unwrap();
    let (picture, _) = data.picture.expect("the picture of the approval sheet");
    let (blue, yellow) = blue_and_yellow(&picture);
    let all = picture.rgba.len() / 4;
    // Each color has about half of the fabric.
    assert!(blue > all / 4 && yellow > all / 4, "{blue} and {yellow} of {all}");
    match std::env::var("P29_OUT") {
        Ok(out) => std::fs::rename(&dir, out).unwrap(),
        Err(_) => std::fs::remove_dir_all(&dir).unwrap(),
    }
}
