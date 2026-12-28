//! The probe of the independent review of P29 (`docs/design/roadmap.md`,
//! "Audit of P29"): many large pictures in a design, with undo, the limits,
//! the recovery files, a template and the picture in the library.
//! `P29_PICTURES=<number> cargo test --release -p emb-app p29_probe --
//! --nocapture` tries more and larger pictures and shows the times.

use std::sync::Arc;
use std::time::Instant;

use emb_geom::{BBox, Path, Point};
use emb_model::{AppliqueParams, AppliquePiece, Backdrop, FabricFit, ObjectKind, Rgb};

use crate::backup::{Backups, STALE_S, find_recoverable};
use crate::test_util::Harness;

/// A picture with all its pixels different, as a photo.
fn photo(side: u32, seed: u32) -> Vec<u8> {
    let mut v = seed.wrapping_mul(7919) | 1;
    let img = image::RgbImage::from_fn(side, side, |_, _| {
        v = v.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let b = v.to_le_bytes();
        image::Rgb([b[1], b[2], b[3]])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&img)
        .unwrap();
    out
}

#[test]
fn many_large_pictures_with_undo_recovery_template_and_library() {
    let large = std::env::var("P29_PICTURES").ok().and_then(|v| v.parse::<u32>().ok());
    let (n, side) = large.map_or((6, 200), |n| (n.min(60), 2400));
    let tell = |what: &str, start: Instant| {
        if large.is_some() {
            println!("{what}: {:?}", start.elapsed());
        }
    };
    let root = std::env::temp_dir().join(format!("p29-pictures-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let mut h = Harness::empty();
    let start = Instant::now();
    for k in 0..n {
        h.st.import_bitmap_bytes(photo(side, k), &format!("{k}.jpg"));
    }
    let fabric = h.st.add_fabric_bytes(&photo(side, 999), "linen.jpg").unwrap();
    tell("load", start);
    h.st.doc.edit("Add", |d| {
        let t = d.add_thread("red", Rgb(200, 0, 0));
        let square = Path::rect(BBox::new(Point::ZERO, Point::new(40.0, 40.0)));
        let mut piece = AppliquePiece::new(square, Vec::new());
        piece.picture = Some(FabricFit::new(fabric));
        d.set_background_picture(Some(fabric));
        d.name = "pictures".into();
        let (pieces, params) = (vec![piece], AppliqueParams::default());
        d.add_object(t, ObjectKind::Applique { pieces, params })
    });
    let d = h.st.doc.design();
    assert_eq!(d.backdrops().len(), n as usize);
    let bytes: usize = d.backdrops().iter().map(|b| b.data.len()).sum();
    if large.is_some() {
        println!("{} MB of pictures", bytes / 1_000_000);
    }

    // Undo steps share the bytes.
    let data: Vec<_> = d.backdrops().iter().map(|b| b.data.clone()).collect();
    let owners = Arc::strong_count(&data[0]);
    let start = Instant::now();
    for k in 0..100 {
        h.st.doc
            .edit("Move", |d| d.hoop.center = Point::new(f64::from(k % 9) + 1.0, 0.0));
    }
    tell("100 edits", start);
    assert!(Arc::strong_count(&data[0]) <= owners + 100);
    for _ in 0..100 {
        h.st.doc.undo();
    }
    let same = |d: &emb_model::Design| d.backdrops().iter().zip(&data).all(|(b, x)| Arc::ptr_eq(&b.data, x));
    assert!(same(h.st.doc.design()), "no copy of the bytes");
    let start = Instant::now();
    h.frame(vec![]);
    tell("the first frame", start);
    assert_eq!(h.st.backdrop_tex.len(), 1, "one new picture in each frame");
    for _ in 0..n {
        h.frame(vec![]);
    }
    assert_eq!(h.st.backdrop_tex.len(), n as usize);
    let pixels: usize = (h.st.backdrop_tex.iter())
        .map(|t| t.texture.size().iter().product::<usize>())
        .sum();
    assert!(pixels < 200_000_000, "{pixels}");
    let start = Instant::now();
    h.frame(vec![]);
    tell("the next frame", start);

    // The recovery files.
    h.st.backups = Backups::new(Some(root.clone()));
    let start = Instant::now();
    h.st.write_backups(1_000).unwrap();
    tell("the backup", start);
    let content = h.st.doc.design().clone();
    let mut other = Harness::empty();
    other.st.backups = Backups::new(Some(root.clone()));
    let own = other.st.backups.session_dir();
    other.st.recovery = find_recoverable(&root, own.as_deref(), 1_000 + STALE_S + 1);
    // (The harness has a design with samples too.)
    let ours = other.st.recovery.iter().position(|r| r.entry.name == "pictures");
    other.st.recover(ours.unwrap());
    assert!(other.st.doc.design().same_content(&content));

    // A template has the fabrics and no backdrop.
    let file = root.join("t.embtemplate");
    let t = emb_model::template::from_design(&content, "T", true);
    emb_model::template::save(&t, &file).unwrap();
    let t = emb_model::template::load(&file).unwrap();
    assert!(t.backdrops().is_empty());
    assert!(t.background_fabric().is_some() && t.pieces_with_fabric(fabric) == 1);
    let t = emb_model::template::from_design(&content, "T", false);
    assert_eq!(t.background_fabric().map(|p| p.id), Some(fabric));

    // The library makes its picture.
    let file = root.join("a.embproj");
    emb_model::project::save(&content, &file).unwrap();
    let start = Instant::now();
    let thumb = crate::start::thumbnail(&file).unwrap();
    tell("the picture of the library", start);
    let colors: std::collections::HashSet<_> = thumb.pixels.iter().map(|c| c.to_array()).collect();
    assert!(colors.len() > 5, "stitches and fabric: {}", colors.len());
    std::fs::remove_dir_all(&root).ok();
}

/// The limit of all pictures together, with the bytes of the fabrics.
#[test]
fn the_total_limit_refuses_a_picture_and_says_why() {
    let mut h = Harness::empty();
    let part = emb_model::fabric_picture::MAX_PICTURE_BYTES / 2 - 1000;
    let big = |name: &str| Backdrop::new(name, vec![0; part], (100, 100), Point::ZERO, 50.0);
    h.st.doc.edit("Add", |d| {
        d.add_backdrop(big("a"));
        d.add_backdrop(big("b"));
    });
    assert_eq!(h.st.doc.design().backdrops().len(), 2);
    let steps = h.st.doc.undo_len();
    h.st.message = "before".into();
    h.st.import_bitmap_bytes(photo(120, 3), "c.jpg");
    assert_eq!((h.st.doc.undo_len(), h.st.message.as_str()), (steps, "before"));
    assert!(h.st.add_fabric_bytes(&photo(120, 4), "d.jpg").is_none());
    h.st.show_refused_change();
    let lines = h.st.notice.take().unwrap().lines.join(" ");
    assert!(lines.contains("too large") && lines.contains("512 MB"), "{lines}");
    // Replace makes room.
    h.st.doc.edit("Remove", |d| d.remove_backdrop());
    h.st.import_bitmap_bytes(photo(120, 3), "c.jpg");
    assert_eq!(h.st.doc.design().backdrops().len(), 2);
}
