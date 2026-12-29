//! Artwork files (P34 Milestone 1, ADR 0361): the size of each file that the
//! program writes, a drawing of a CAD program, and damaged files.

use emb_geom::{BBox, Path, Point};
use emb_model::gradient::{Gradient, GradientStop};
use emb_model::{Design, ObjectKind, Rgb, VectorStyle, project};

const CAD: &[u8] = include_bytes!("../../../../tests/corpus/artwork/cad-drawing.dxf");

/// The sample of the tests of `emb_formats::cgm`, 150 × 110 mm or so.
const CGM: &[u8] = include_bytes!("../../../../tests/corpus/artwork/cgm-shapes.cgm");

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// The box of the flat path of an object.
fn box_of(k: &ObjectKind) -> BBox {
    let points = k.paths().flat_map(|p| p.flatten(0.001)).flat_map(|l| l.points);
    BBox::from_points(points).unwrap()
}

fn artwork() -> Design {
    let mut d = Design::new("art");
    let t = d.add_thread("Red", Rgb(200, 0, 0));
    let shape = Path::rect(BBox::new(p(-40.0, -20.0), p(40.0, 20.0)));
    let mut style = VectorStyle::filled(Rgb(0, 0, 0));
    let place = Gradient::place_over(&shape, false, 30.0).unwrap();
    let stop = |at, r, b| GradientStop {
        at,
        color: Rgb(r, 0, b),
    };
    style.set_gradient(Gradient::new(place, &[stop(0.0, 255, 0), stop(1.0, 0, 255)]));
    d.add_object(t, ObjectKind::Vector { path: shape, style });
    let round = Path::ellipse(p(10.0, 40.0), 12.0, 7.0);
    let style = VectorStyle::stroked(Rgb(0, 0, 0));
    d.add_object(t, ObjectKind::Vector { path: round, style });
    d
}

#[test]
fn each_file_that_we_write_has_the_real_size() {
    let dir = std::env::temp_dir().join(format!("emb-artwork-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let from = dir.join("art.embproj");
    project::save(&artwork(), &from).unwrap();
    for ext in ["svg", "pdf", "eps", "dxf", "emf"] {
        let bytes = emb_cli::write_artwork(&from, ext).unwrap();
        let r = emb_formats::artwork::import_artwork(ext, &bytes, true).unwrap();
        let boxes: Vec<BBox> = r.objects.iter().map(|o| box_of(&o.kind)).collect();
        assert_eq!(boxes.len(), 2, "{ext}");
        for (w, h) in [(80.0, 40.0), (24.0, 14.0)] {
            assert!(
                boxes
                    .iter()
                    .any(|b| (b.width() - w).abs() < 0.03 && (b.height() - h).abs() < 0.03),
                "{ext}: {w} × {h} in {boxes:?}"
            );
        }
        // The shapes are at their places to each other.
        let gap = boxes[0].center() - boxes[1].center();
        assert!((gap.length() - p(10.0, 40.0).length()).abs() < 0.03, "{ext}: {gap:?}");
    }
    assert!(emb_cli::write_artwork(&from, "xyz").is_err());
    std::fs::remove_dir_all(dir).ok();
}

/// A drawing that a CAD program wrote, in cm: it has layers, a layer that is
/// off, a spline, hatches, blocks that are turned and mirrored, a dimension
/// and an arc that is seen from below. The numbers are the ones of the script
/// that drew it.
#[test]
fn a_drawing_of_a_cad_program() {
    let r = emb_formats::artwork::import_artwork("dxf", CAD, true).unwrap();
    let find = |name: &str, w: f64, h: f64| {
        let n = (r.objects.iter())
            .filter(|o| o.name.as_deref() == Some(name))
            .map(|o| (o, box_of(&o.kind)))
            .find(|(_, b)| (b.width() - w).abs() < 0.02 && (b.height() - h).abs() < 0.02);
        n.unwrap_or_else(|| panic!("no shape of {w} × {h} mm on {name}"))
    };
    // The triangle of three lines on the layer `cut` (red), in cm: 5 × 3.
    let (o, a) = find("cut", 50.0, 30.0);
    assert!(
        matches!(&o.kind, ObjectKind::Vector { path, style } if path.is_closed() && style.stroke == Some(Rgb(255, 0, 0)))
    );
    // The circle with a color of its own, at (8, 2).
    let (o, b) = find("cut", 20.0, 20.0);
    assert_eq!(o.color, Rgb(0, 0, 255));
    assert!((b.center().x - a.min.x - 80.0).abs() < 1e-6 && (a.max.y - b.center().y - 20.0).abs() < 1e-6);
    // The ellipse, the line with a half circle, the arc and its mirror.
    find("0", 40.0, 20.0);
    find("0", 40.0, 20.0);
    find("cut", 10.0, 10.0);
    // The block with a filled circle of 2 cm, twice as wide, turned by 30°.
    let (o, _) = (r.objects.iter())
        .map(|o| (o, box_of(&o.kind)))
        .find(|(o, b)| {
            matches!(&o.kind, ObjectKind::Vector { style, .. } if style.fill.is_some())
                && b.width() > 30.0
                && b.height() > 20.0
                && b.width() < 40.0
        })
        .expect("the block");
    // Half axes of 20 and 10 mm at 30°: 2·√(20²·cos² + 10²·sin²).
    let w = 2.0 * (300.0_f64 + 25.0).sqrt();
    assert!((box_of(&o.kind).width() - w).abs() < 0.03);
    assert!(r.warnings.iter().any(|w| w.contains("MLINE")), "{:?}", r.warnings);
}

/// Cut and changed copies of files give a drawing or a message, in a short
/// time, and each number is a number.
#[test]
fn damaged_artwork() {
    let dir = std::env::temp_dir().join(format!("emb-artwork-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let from = dir.join("art.embproj");
    project::save(&artwork(), &from).unwrap();
    let mut files: Vec<(&str, Vec<u8>)> = ["svg", "pdf", "eps", "dxf"]
        .map(|e| (e, emb_cli::write_artwork(&from, e).unwrap()))
        .to_vec();
    std::fs::remove_dir_all(dir).ok();
    files.push(("dxf", CAD.to_vec()));
    files.push(("cgm", CGM.to_vec()));
    files.push((
        "plt",
        b"IN;IP0,0,4000,4000;SC0,100,0,100;SP1;PU10,10;PD90,10,90,90;PU;SP2;CI20;PA5,5;PM0;PD50,5;AA50,50,90;PM2;FP;EP;\
          SC;BZ0,0,5,5,9,9;PE<=abcdef;LBtext\x03;WG100,0,90;"
            .to_vec(),
    ));
    let mut seed = 3u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for (ext, bytes) in &files {
        for k in 0..60 {
            let mut b = bytes.clone();
            if k % 3 == 0 {
                b.truncate(next() % b.len());
            }
            for _ in 0..1 + next() % 12 {
                if b.is_empty() {
                    break;
                }
                let i = next() % b.len();
                // Digits often: the numbers of the text formats become large.
                b[i] = if k % 2 == 0 {
                    b"9e-0.;,"[next() % 7]
                } else {
                    next() as u8
                };
            }
            let start = std::time::Instant::now();
            for vectors in [true, false] {
                if let Ok(r) = emb_formats::artwork::import_artwork(ext, &b, vectors) {
                    for o in &r.objects {
                        assert!(
                            o.kind
                                .paths()
                                .flat_map(|p| p.points())
                                .all(|p| p.x.is_finite() && p.y.is_finite())
                        );
                        if let ObjectKind::Vector { style, .. } = &o.kind {
                            assert!(style.gradient.as_ref().is_none_or(Gradient::is_sound));
                        }
                    }
                    let d = r.to_design("x");
                    assert_eq!(project::out_of_range(&d, None), None, "{ext} #{k}");
                }
            }
            assert!(start.elapsed().as_secs() < 20, "{ext} #{k} took {:?}", start.elapsed());
        }
    }
}
