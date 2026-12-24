//! The pictures of the README (`docs/readme`): the program window and the
//! pictures of the gallery. Test code only: nothing of this file is in the
//! program that users get.
//!
//! ```text
//! cargo test --release -p emb-app -- --ignored write_readme_pictures --nocapture
//! ```
//!
//! The program makes each picture itself (the painter of `pictures.rs` for
//! the windows, `emb_render` for the stitches), so the pictures can be
//! made again for each release with no screen. Look at them before a
//! commit.

use std::path::{Path, PathBuf};

use eframe::egui::{Pos2, Rect, Vec2};
use emb_geom::{BBox, Path as Shape, Point};
use emb_model::{
    Baseline, Design, Document, FillParams, Justify, Lettering, ObjectKind, ProductKind, Rgb, SatinGeometry,
    SatinParams,
};

use crate::app::{AppState, EmbApp};
use crate::pictures::{Studio, base};

/// The size of the program window in the pictures, in points.
const WINDOW: Vec2 = Vec2::new(1600.0, 900.0);
/// The zoom of the program picture and the design point at the middle of
/// the canvas: the top half of the patch, where the 3D look shows the
/// threads (at the zoom that fits the patch, they are small in the
/// README).
const PROGRAM_ZOOM: f64 = 2.5;
const PROGRAM_CENTER: (f64, f64) = (0.0, -16.0);
/// The size of the sew-out animation (pixels on its longest side: a third
/// of the width of the README), its number of frames and the time of a
/// frame and of the last frame, ms: about 6 s of sewing in small steps
/// (the GIF has only the pixels that change, so a frame is small).
const GIF_PX: f64 = 280.0;
const GIF_FRAMES: usize = 48;
const GIF_FRAME_MS: u32 = 120;
const GIF_LAST_MS: u32 = 2500;
/// The fabric of the stitch pictures: a natural cotton.
const FABRIC: Rgb = Rgb(236, 230, 216);

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/readme")
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// A fill with no holes and the default settings.
fn fill(outer: Shape) -> ObjectKind {
    ObjectKind::Fill {
        outer,
        holes: vec![],
        params: FillParams::default(),
    }
}

/// A satin ring from radius `inner` to `outer` round the origin.
fn ring(inner: f64, outer: f64) -> ObjectKind {
    ObjectKind::Satin {
        geometry: SatinGeometry {
            rail_a: Shape::ellipse(Point::ZERO, outer, outer),
            rail_b: Shape::ellipse(Point::ZERO, inner, inner),
            rungs: vec![],
        },
        params: SatinParams::default(),
    }
}

/// Lettering in the embroidery font `family`, centered at `at`.
fn lettering(text: &str, family: &str, height: f64, at: Point) -> Lettering {
    let font = emb_letter::bundled::embroidery(family).expect("a bundled embroidery font");
    let mut l = Lettering::new(text, emb_letter::LetterSource::font_ref(&font), height, at);
    l.justify = Justify::Center;
    emb_letter::relayout(&mut l, &font);
    l
}

/// The club patch of the README, 98 mm across: a navy disc, a tree of the
/// clipart, lettering on the arcs at the top and at the bottom (Geo Slab,
/// 8 mm: in the size range of the font), and a gold satin ring that sews
/// last over the edge of the disc.
fn patch() -> Design {
    use emb_model::family::{Item, Kind, family};
    let mut d = Design::new("Pine Ridge patch");
    let navy = d.add_thread("Navy", Rgb(25, 40, 100));
    let white = d.add_thread("White", Rgb(245, 245, 245));
    let gold = d.add_thread("Gold", Rgb(230, 170, 40));
    d.add_object(navy, fill(Shape::ellipse(Point::ZERO, 46.0, 46.0)));
    let tree = family(Kind::Clipart, "Tree")
        .and_then(|f| f.presets().into_iter().find(|x| x.name() == "Tall tree"))
        .expect("the tree of the clipart");
    let Item::Clipart(tree) = tree else {
        unreachable!("a clipart family")
    };
    let objects: Vec<emb_model::DesignObject> = tree.objects().iter().map(|o| (**o).clone()).collect();
    let ids = d.paste_objects(&objects, &tree.threads);
    d.transform_objects(&ids, &emb_geom::Transform::scale(0.8, 0.8));
    d.center_objects_at(&ids, p(0.0, 1.0));
    let font = emb_letter::bundled::embroidery("Geo Slab").expect("a bundled embroidery font");
    for (text, clockwise, radius) in [("PINE RIDGE", true, 32.0), ("EST. 2026", false, 41.0)] {
        let mut l = Lettering::new(text, emb_letter::LetterSource::font_ref(&font), 8.0, Point::ZERO);
        l.justify = Justify::Center;
        l.letter_spacing_mm = 0.8;
        l.baseline = Baseline::Circle {
            radius_mm: radius,
            clockwise,
        };
        emb_letter::relayout(&mut l, &font);
        d.add_object(white, ObjectKind::Lettering(Box::new(l)));
    }
    d.add_object(gold, ring(44.0, 49.0));
    d
}

/// Lettering in a few of the fonts: a script font, a block font and two
/// scripts that need text shaping.
fn lettering_sample() -> Design {
    let mut d = Design::new("Lettering");
    let red = d.add_thread("Red", Rgb(200, 30, 45));
    let navy = d.add_thread("Navy", Rgb(25, 40, 100));
    let green = d.add_thread("Green", Rgb(30, 120, 70));
    let purple = d.add_thread("Purple", Rgb(110, 60, 160));
    d.add_object(
        red,
        ObjectKind::Lettering(Box::new(lettering("Embroidery", "Pacifico", 22.0, p(0.0, 0.0)))),
    );
    d.add_object(
        navy,
        ObjectKind::Lettering(Box::new(lettering("VARSITY 26", "Varsity", 16.0, p(0.0, 30.0)))),
    );
    for (t, (family, style), text, x) in [
        (
            green,
            emb_letter::bundled::ARABIC,
            "\u{0633}\u{0644}\u{0627}\u{0645}",
            -28.0,
        ),
        (
            purple,
            emb_letter::bundled::DEVANAGARI,
            "\u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947}",
            28.0,
        ),
    ] {
        let font = emb_letter::bundled::font(family, style).expect("a bundled font");
        let mut l = Lettering::new(text, font.font_ref(), 14.0, p(x, 56.0));
        l.justify = Justify::Center;
        emb_letter::relayout(&mut l, &font);
        d.add_object(t, ObjectKind::Lettering(Box::new(l)));
    }
    d
}

/// A flat logo for Picture to Design: a navy disc with a white mountain, a
/// gold sun and a green hill, in a gold ring, on a clear background (as a
/// PNG file of a logo).
fn logo_picture() -> emb_model::Backdrop {
    let ppm = 8.0;
    let (min, max) = (p(-36.0, -36.0), p(36.0, 36.0));
    let mut img = image::RgbaImage::from_pixel(
        ((max.x - min.x) * ppm) as u32,
        ((max.y - min.y) * ppm) as u32,
        image::Rgba([0, 0, 0, 0]),
    );
    let mut paint = |paths: &[Shape], c: Rgb| {
        let rings: Vec<Vec<Point>> = paths.iter().flat_map(|s| s.flatten(0.02)).map(|l| l.points).collect();
        for (x, y, px) in img.enumerate_pixels_mut() {
            let q = p(min.x + (f64::from(x) + 0.5) / ppm, min.y + (f64::from(y) + 0.5) / ppm);
            if emb_geom::region::rings_contain(&rings, q) {
                *px = image::Rgba([c.0, c.1, c.2, 255]);
            }
        }
    };
    paint(
        &[
            Shape::ellipse(Point::ZERO, 34.0, 34.0),
            Shape::ellipse(Point::ZERO, 30.0, 30.0),
        ],
        Rgb(230, 170, 40),
    );
    paint(&[Shape::ellipse(Point::ZERO, 30.0, 30.0)], Rgb(25, 40, 100));
    paint(&[Shape::ellipse(p(11.0, -12.0), 6.0, 6.0)], Rgb(230, 170, 40));
    paint(
        &[Shape::polygon(&[
            p(-25.0, 14.0),
            p(-6.0, -15.0),
            p(3.0, -2.0),
            p(10.0, -8.0),
            p(26.0, 14.0),
        ])],
        Rgb(245, 245, 245),
    );
    paint(
        &[Shape::polygon(&[
            p(-27.0, 13.0),
            p(27.0, 13.0),
            p(19.0, 22.0),
            p(0.0, 28.0),
            p(-19.0, 22.0),
        ])],
        Rgb(40, 130, 70),
    );
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a PNG in memory");
    let size = ((max.x - min.x) * ppm) as u32;
    emb_model::Backdrop::new("logo.png", png, (size, size), Point::ZERO, max.x - min.x)
}

/// The program with `design`, the surface of the 3D look on (the quality
/// Best when the thread look shows) and its tiles made at once.
fn program_with(design: Design) -> EmbApp {
    let mut app = EmbApp::for_test(base("en"));
    let st = app.state();
    st.doc = Document::new(design);
    st.selection.clear();
    st.settings.look.set_quality(crate::viewtools::Quality::Best);
    st.stitch_tiles.sync = true;
    st.fit_requested = true;
    app
}

/// The stitch picture of the design of `st` with the 3D look in `area`
/// (all of the design if `None`), at `ppm` pixels for each mm, on the
/// fabric of the design (in its color, else [`FABRIC`]).
fn stitch_picture(st: &mut AppState, area: Option<BBox>, ppm: f64) -> emb_render::raster::Picture {
    let design = st.doc.design().clone();
    let plan = st.plan_view().plan.clone();
    let ground = st.ground_of(&design);
    let look = crate::viewtools::LookSettings {
        three_d: true,
        ..Default::default()
    }
    .picture_look(Some(st.fabric_look(&design)));
    let spans = plan.spans.iter().map(|s| (s.object, s.records.clone()));
    let background = design.background.unwrap_or(FABRIC);
    match area {
        Some(b) => emb_render::picture::Embroidery::of_design(&design, &plan.stitches, spans, ground).picture(
            b,
            ppm,
            &look,
            Some(background),
            emb_render::picture::FULL_DETAIL,
            &|_| true,
        ),
        None => emb_render::picture::design_picture(
            &design,
            &plan.stitches,
            spans,
            ground,
            ppm,
            2.0,
            Some(background),
            &look,
        ),
    }
}

/// The sew-out of the design of `st` as an animation ([`GIF_PX`],
/// [`GIF_FRAMES`]) on the fabric color.
fn sew_out(st: &mut AppState) -> Vec<u8> {
    let design = st.doc.design().clone();
    let plan = st.plan_view().plan.clone();
    let look = emb_render::raster::Look {
        lighting: Some(Default::default()),
        fabric: None,
    };
    let e = emb_render::picture::Embroidery::of_design(
        &design,
        &plan.stitches,
        plan.spans.iter().map(|s| (s.object, s.records.clone())),
        st.ground_of(&design),
    );
    let segments = emb_render::segments(&plan.stitches);
    let b = emb_render::picture::area_of(&segments, &emb_render::sheet::picture_areas(&design), 2.0)
        .expect("the design has stitches");
    let frames = e.sewing(b, GIF_PX / b.width().max(b.height()), &look, Some(FABRIC), GIF_FRAMES);
    emb_render::picture::gif(&frames, GIF_FRAME_MS, GIF_LAST_MS).unwrap()
}

fn save_png(picture: &emb_render::raster::Picture, name: &str) {
    let path = out_dir().join(name);
    crate::pictures::write_png(&path, picture.width, picture.height, &picture.rgba).expect("the picture is written");
    println!("{name}: {} × {}", picture.width, picture.height);
}

#[test]
#[ignore = "writes the files of docs/readme; run it by hand in a release build"]
fn write_readme_pictures() {
    std::fs::create_dir_all(out_dir()).unwrap();
    let mut studio = Studio::new();

    // The program: the patch in the 3D view with no object outlines
    // (View > Artwork), its top lettering selected.
    let mut app = program_with(patch());
    app.state().show_thread_look = true;
    app.state().show_artwork = false;
    let top = app
        .state()
        .doc
        .design()
        .objects()
        .iter()
        .find(|o| matches!(o.kind, ObjectKind::Lettering(_)))
        .map(|o| o.id);
    if let Some(id) = top {
        app.state().selection.set(id);
    }
    // The first frame fits the view to the patch; then the zoom.
    studio.shot(&mut app, WINDOW);
    app.state().view.zoom = PROGRAM_ZOOM;
    app.state().view.center = p(PROGRAM_CENTER.0, PROGRAM_CENTER.1);
    let shot = studio.shot(&mut app, WINDOW);
    shot.picture.save(&out_dir().join("program.png")).unwrap();
    println!("program.png");

    // A close view of the threads: the start of the top lettering and the
    // ring.
    let st = app.state();
    st.selection.clear();
    let close = stitch_picture(st, Some(BBox::new(p(-41.0, -40.0), p(-9.0, -14.5))), 20.0);
    save_png(&close, "close-up.png");

    // The sew-out as an animation.
    let gif = sew_out(st);
    std::fs::write(out_dir().join("sew-out.gif"), &gif).unwrap();
    println!("sew-out.gif: {} KB", gif.len() / 1024);

    // The patch on the left chest of a gray T-shirt.
    st.set_product(ProductKind::ALL[0]);
    st.doc.edit("Shirt color", |d| {
        if let Some(v) = d.product.as_mut() {
            v.color = Rgb(150, 152, 158);
        }
    });
    let design = st.doc.design().clone();
    let plan = st.plan_view().plan.clone();
    let machines = st.machines.clone();
    let pictures = crate::product::pictures_of_design(&design, &plan, &machines, &st.settings.look, 1.3);
    if let Some((_, product)) = pictures.first() {
        save_png(product, "product.png");
    }

    // Lettering.
    let mut app = program_with(lettering_sample());
    let letters = stitch_picture(app.state(), None, 7.0);
    save_png(&letters, "lettering.png");

    // Picture to Design at its Finish step.
    let mut app = EmbApp::for_test(base("en"));
    let st = app.state();
    st.doc = Document::new(Design::new("Logo"));
    // On a khaki fabric (the wizard takes the fabric color of the design).
    st.doc.edit("Add backdrop", |d| {
        d.backdrop = Some(logo_picture());
        d.background = Some(Rgb(205, 190, 155));
    });
    st.open_wizard();
    if let Some(w) = st.wizard.as_mut() {
        w.step = crate::wizard::Step::Finish;
    }
    for _ in 0..3 {
        studio.shot(&mut app, WINDOW);
        if let Some(w) = app.state().wizard.as_mut() {
            w.wait_for_job();
        }
    }
    let shot = studio.shot(&mut app, WINDOW);
    let window = shot
        .windows
        .iter()
        .copied()
        .reduce(Rect::union)
        .expect("the wizard shows");
    // Only the window: no cut parts of the program round it.
    let screen = Rect::from_min_size(Pos2::ZERO, WINDOW);
    shot.picture
        .crop(window.intersect(screen))
        .save(&out_dir().join("picture-to-design.png"))
        .unwrap();
    println!("picture-to-design.png");

    // Sketch mode with the badge sketch of the corpus, zoomed to the
    // sketch (the fit of the view also shows the hoop of the design).
    let badge = emb_cli::corpus::build("sketch-badge").expect("the corpus design");
    let mut app = program_with(badge);
    studio.shot(&mut app, WINDOW);
    let st = app.state();
    let sketch = st
        .doc
        .design()
        .objects()
        .iter()
        .find(|o| matches!(o.kind, ObjectKind::Sketch(_)))
        .map(|o| o.id)
        .expect("the badge has a sketch");
    st.open_sketch(sketch);
    st.zoom_to_selection();
    // The message of the start of the mode would be over the sketch.
    st.message.clear();
    let shot = studio.shot(&mut app, WINDOW);
    shot.picture.save(&out_dir().join("sketch.png")).unwrap();
    println!("sketch.png");
}
