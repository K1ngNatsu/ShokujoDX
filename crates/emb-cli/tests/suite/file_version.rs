//! The file version of a design with each setting that is new since version
//! 0.9.0 (ADR 0281). `EMB_VERSION_FILES=<folder>` writes the design of each
//! case as a file of version 1, to open it with the older program:
//! `EMB_VERSION_FILES=out/versions cargo test -p emb-cli --test suite file_version`.

use emb_geom::{BBox, Path, Point};
use emb_model::object::{
    ColumnPattern, CornerLimits, DensityStep, DirectionLine, FillPattern, Sculpt, TieWhen, UnderlayLayer,
};
use emb_model::{
    Cover, Design, FunctionKind, LineBorder, ObjectId, ObjectKind, Rgb, RowEnds, RowOffsets, RunStyle, RunningParams,
    SatinGeometry, SatinParams, StitchFunction, StitchPlace, TrimMode, Underlay, project,
};

/// The objects of the design of all cases, by their numbers.
const RUN: u64 = 1;
const BORDER: u64 = 2;
const SATIN: u64 = 3;
const FILL: u64 = 4;
const COLUMNS: u64 = 5;
const APPLIQUE: u64 = 6;

fn line(y: f64) -> Path {
    Path::new()
        .move_to(Point::new(-30.0, y))
        .line_to(Point::new(0.0, y - 8.0))
        .line_to(Point::new(30.0, y))
}

fn base() -> Design {
    let mut d = Design::new("version");
    // Ways with no trim, for the connectors.
    d.trim_gap_mm = Some(15.0);
    let t = d.add_thread("Blue", Rgb(20, 60, 140));
    d.add_thread("Red", Rgb(200, 20, 40));
    let rect = |x: f64, w: f64, h: f64| Path::rect(BBox::from_center_size(Point::new(x, 0.0), w, h));
    let arc = Path::new().move_to(Point::new(-30.0, -40.0)).cubic_to(
        Point::new(-30.0, -60.0),
        Point::new(30.0, -60.0),
        Point::new(30.0, -40.0),
    );
    let run = RunningParams {
        style: RunStyle::Sculpture,
        ..Default::default()
    };
    d.add_object(t, ObjectKind::Running { path: arc, params: run });
    let border = RunningParams {
        border: Some(LineBorder::new(3.0, ColumnPattern::Satin)),
        ..Default::default()
    };
    d.add_object(
        t,
        ObjectKind::Running {
            path: line(-25.0),
            params: border,
        },
    );
    d.add_object(
        t,
        ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&line(-15.0), 4.0),
            params: SatinParams::default(),
        },
    );
    for (x, pattern) in [
        (-15.0, FillPattern::Tatami),
        (
            15.0,
            FillPattern::Columns {
                column: ColumnPattern::Satin,
            },
        ),
    ] {
        let mut params = emb_model::FillParams {
            pattern,
            ..Default::default()
        };
        params.underlay = Underlay::Custom(vec![UnderlayLayer::edge_walk(0.4)]);
        d.add_object(
            t,
            ObjectKind::Fill {
                outer: rect(x, 24.0, 12.0),
                // (A hole in a fill of columns sews in another way since P25,
                // ADR 0261: only the cases that need the parts have it.)
                holes: if x < 0.0 { vec![rect(x, 5.0, 4.0)] } else { Vec::new() },
                params,
            },
        );
    }
    let down = emb_geom::Transform::translate(0.0, 30.0);
    let piece = emb_model::AppliquePiece::new(rect(0.0, 30.0, 10.0).transformed(&down), Vec::new());
    d.add_object(
        t,
        ObjectKind::Applique {
            pieces: vec![piece],
            params: Default::default(),
        },
    );
    d
}

type Case = (&'static str, u64, Box<dyn Fn(&mut Design)>);

fn cases() -> Vec<Case> {
    let mut all: Vec<Case> = Vec::new();
    macro_rules! case {
        ($name:expr, $version:expr, $f:expr) => {
            all.push(($name, $version, Box::new($f)))
        };
    }
    fn run(d: &mut Design, id: u64) -> &mut RunningParams {
        match &mut d.object_mut(ObjectId(id)).unwrap().kind {
            ObjectKind::Running { params, .. } => params,
            _ => panic!(),
        }
    }
    fn satin(d: &mut Design) -> &mut SatinParams {
        match &mut d.object_mut(ObjectId(SATIN)).unwrap().kind {
            ObjectKind::Satin { params, .. } => params,
            _ => panic!(),
        }
    }
    fn fill(d: &mut Design, id: u64) -> &mut emb_model::FillParams {
        match &mut d.object_mut(ObjectId(id)).unwrap().kind {
            ObjectKind::Fill { params, .. } => params,
            _ => panic!(),
        }
    }
    fn hole(d: &mut Design) {
        if let ObjectKind::Fill { holes, .. } = &mut d.object_mut(ObjectId(COLUMNS)).unwrap().kind {
            holes.push(Path::rect(BBox::from_center_size(Point::new(15.0, 0.0), 5.0, 4.0)));
        }
    }
    fn functions(d: &mut Design) -> &mut emb_model::Functions {
        &mut d.object_mut(ObjectId(FILL)).unwrap().functions
    }
    fn function(d: &mut Design, kind: FunctionKind) {
        let place = StitchPlace {
            at: Point::new(-15.0, 4.0),
            along: 0.6,
            under: false,
        };
        let o = d.object_mut(ObjectId(FILL)).unwrap();
        o.stitch_functions.push(StitchFunction::new(place, kind));
    }
    case!("nothing new", 1, |_| {});
    // P25.
    case!("curve gap", 2, |d| {
        run(d, RUN).style = RunStyle::Run;
        run(d, RUN).curve_gap_mm = 0.02;
    });
    case!("sculpture pattern", 2, |d| run(d, RUN).sculpt =
        Some(Sculpt::with_length(1.5)));
    case!("corner limits", 2, |d| {
        if let Some(b) = &mut run(d, BORDER).border {
            b.limits = CornerLimits {
                mitre: 1.0,
                ..Default::default()
            };
        }
    });
    case!("spacing table", 2, |d| {
        satin(d).auto_spacing = true;
        satin(d).spacing_table = vec![DensityStep {
            width_mm: 3.0,
            percent: 150.0,
        }];
    });
    case!("spacing for the thread", 2, |d| satin(d).thread_percent = 130.0);
    case!("repeats", 2, |d| satin(d).repeats = 3);
    case!("short stitch distance", 2, |d| satin(d).short_distance_mm = 0.8);
    case!("short stitch length", 2, |d| {
        satin(d).short_distance_mm = 0.8;
        satin(d).short_percent = 35.0;
    });
    case!("satin of a border", 2, |d| {
        if let Some(b) = &mut run(d, BORDER).border {
            b.column.repeats = 3;
        }
    });
    case!("satin of a cover", 2, |d| {
        if let ObjectKind::Applique { params, .. } = &mut d.object_mut(ObjectId(APPLIQUE)).unwrap().kind {
            params.cover_satin.repeats = 3;
        }
    });
    case!("stitch length of the underlay", 2, |d| {
        satin(d).underlay = Underlay::Custom(vec![UnderlayLayer::CenterWalk { stitch_mm: 1.0 }]);
    });
    case!("own underlay, standard length", 1, |d| {
        satin(d).underlay = Underlay::Custom(vec![UnderlayLayer::CENTER_WALK]);
    });
    case!("underlay by section", 2, |d| fill(d, FILL).underlay_by_section = true);
    case!("row offsets", 2, |d| {
        fill(d, FILL).row_offsets = Some(RowOffsets::Step {
            forward_percent: 50.0,
            back_percent: 50.0,
        });
    });
    case!("random needle points", 2, |d| fill(d, FILL).row_random_percent = 40.0);
    case!("row ends", 2, |d| fill(d, FILL).row_ends = RowEnds::Slanted);
    case!("pull at the other end", 2, |d| fill(d, FILL).pull_b_mm = Some(1.0));
    case!("pull in percent", 2, |d| fill(d, FILL).pull_percent = 8.0);
    case!("overlap of parts", 2, |d| {
        hole(d);
        fill(d, COLUMNS).section_overlap_mm = 1.5;
    });
    case!("travel margin", 2, |d| fill(d, FILL).travel_margin_mm = 1.5);
    case!("standard travel margin", 1, |d| fill(d, FILL).travel_margin_mm = 0.3);
    case!("angle away from the line", 2, |d| {
        hole(d);
        fill(d, COLUMNS).direction = Some(DirectionLine {
            points: vec![Point::new(4.0, -5.0), Point::new(8.0, 5.0)],
            angle_deg: 90.0,
            rest_angle_deg: Some(70.0),
        });
    });
    case!("always a travel stitch", 2, |d| functions(d).trim = TrimMode::Run);
    case!("always a jump", 2, |d| functions(d).trim = TrimMode::Jump);
    case!("lock stitches at each object", 2, |d| functions(d).ties.when =
        TieWhen::Always);
    case!("number of lock stitches", 2, |d| functions(d).ties.stitches = 8);
    case!("length of the travel stitches", 2, |d| d.travel_stitch_mm = Some(1.0));
    // P26.
    case!("a stop at a stitch", 2, |d| function(
        d,
        FunctionKind::Stop { note: "x".into() }
    ));
    case!("a color at a stitch", 2, |d| {
        let thread = d.threads[1].id;
        function(d, FunctionKind::Color { thread });
    });
    case!("needle out", 2, |d| function(d, FunctionKind::NeedleOut));
    case!("a trim at a stitch", 1, |d| function(d, FunctionKind::Trim));
    case!("empty stitches", 1, |d| function(
        d,
        FunctionKind::EmptyStitches { count: 3 }
    ));
    case!("empty jumps", 1, |d| function(d, FunctionKind::EmptyJumps { count: 3 }));
    case!("an object inside", 2, |d| function(
        d,
        FunctionKind::Object { id: ObjectId(COLUMNS) }
    ));
    // P33.
    case!("a borer", 2, |d| {
        d.make_borer(&[ObjectId(RUN)], 1.0);
    });
    // P29.
    fn applique(d: &mut Design) -> &mut emb_model::AppliqueParams {
        match &mut d.object_mut(ObjectId(APPLIQUE)).unwrap().kind {
            ObjectKind::Applique { params, .. } => params,
            _ => panic!(),
        }
    }
    fn open_side(d: &mut Design) {
        if let ObjectKind::Applique { pieces, .. } = &mut d.object_mut(ObjectId(APPLIQUE)).unwrap().kind {
            pieces[0].open_edges = vec![0];
        }
    }
    case!("offset of the placement line", 2, |d| applique(d)
        .placement_outside_mm = 1.5);
    case!("offset of no placement line", 1, |d| {
        applique(d).placement = false;
        applique(d).placement_outside_mm = 1.5;
    });
    case!("cutting line", 2, |d| applique(d).cut_line = Some(Default::default()));
    case!("frame out", 2, |d| applique(d).frame_out = true);
    case!("place of the frame, not used", 1, |d| d.frame_out =
        Some(Point::new(0.0, -40.0)));
    case!("zigzag cover", 2, |d| applique(d).set_cover_kind(Cover::Zigzag));
    case!("raised cover", 2, |d| applique(d).set_cover_kind(Cover::Raised));
    case!("E stitch cover", 2, |d| applique(d).set_cover_kind(Cover::EStitch));
    case!("blanket stitch cover", 2, |d| applique(d)
        .set_cover_kind(Cover::Blanket));
    case!("corners of a satin cover", 2, |d| applique(d).cover_corners = true);
    case!("no cover, with a new kind", 1, |d| {
        applique(d).set_cover_kind(Cover::Blanket);
        applique(d).cover = false;
    });
    case!("settings of no cover", 1, |d| {
        applique(d).cover = false;
        applique(d).cover_satin.repeats = 3;
        applique(d).cover_corners = true;
    });
    case!("corners of a cover with an open side", 1, |d| {
        applique(d).cover_corners = true;
        open_side(d);
    });
    case!("open side", 1, open_side);
    case!("frame out with nothing that sews", 1, |d| {
        let p = applique(d);
        (p.placement, p.tack_down, p.cover) = (false, emb_model::applique::TackDown::None, false);
        p.frame_out = true;
    });
    // P31.
    fn set(d: &mut Design, p: emb_model::FillPattern) -> &mut emb_model::FillParams {
        let f = fill(d, FILL);
        *f = f.with_pattern(p);
        f
    }
    fn split(d: &mut Design) -> &mut emb_model::SplitPattern {
        set(
            d,
            emb_model::FillPattern::ProgramSplit {
                pattern: Default::default(),
                scale: 1.0,
            },
        );
        match &mut fill(d, FILL).pattern {
            emb_model::FillPattern::ProgramSplit { pattern, .. } => pattern,
            _ => panic!(),
        }
    }
    let here = Some(Point::new(-14.0, 1.0));
    case!("center of a spiral", 2, move |d| set(d, emb_model::FillPattern::Spiral)
        .set_center(here));
    case!("center of a radial fill", 1, move |d| set(
        d,
        emb_model::FillPattern::Radial { center: None }
    )
    .set_center(here));
    case!("hole of a radial fill", 2, |d| set(
        d,
        emb_model::FillPattern::Radial { center: None }
    )
    .layout
    .hole_mm = 3.0);
    case!("size of the rings", 2, |d| set(d, emb_model::FillPattern::Offset)
        .layout
        .size_percent = 50.0);
    case!("a layout that a tatami does not use", 1, |d| fill(d, FILL)
        .layout
        .size_percent = 50.0);
    case!("distance of the tiles", 2, |d| split(d).tiling.gap_x_mm = 3.0);
    case!("a pattern with satin", 2, |d| *split(d) =
        emb_model::SplitPattern::builtin("Satin Dots").unwrap());
    fn stamp() -> emb_model::StampPlacement {
        emb_model::StampPlacement {
            stamp: emb_model::Stamp::builtin("Circle").unwrap(),
            center: Point::new(-15.0, 0.0),
            size_mm: 6.0,
            angle_deg: 0.0,
        }
    }
    case!("stamp on a tatami", 1, |d| fill(d, FILL).stamps.push(stamp()));
    case!("stamp on a satin fill", 2, |d| {
        let f = set(
            d,
            emb_model::FillPattern::Columns {
                column: ColumnPattern::Satin,
            },
        );
        f.stamps.push(stamp());
        f.stamps_on_satin = true;
    });
    case!("stamp of before on a satin fill", 1, |d| set(
        d,
        emb_model::FillPattern::Columns {
            column: ColumnPattern::Satin
        }
    )
    .stamps
    .push(stamp()));
    fn motif(more: emb_model::MotifMore) -> emb_model::FillPattern {
        emb_model::FillPattern::Motif {
            motif: emb_model::Motif::default(),
            length_mm: 6.0,
            height_mm: 4.0,
            stagger: 0.5,
            gradient: 1.0,
            globe: true,
            more,
        }
    }
    fn motifs(d: &mut Design, more: emb_model::MotifMore) {
        set(d, motif(more));
    }
    case!("motif fill of before", 1, |d| motifs(d, Default::default()));
    case!("return rows", 2, |d| motifs(
        d,
        emb_model::MotifMore {
            second: emb_model::Motif::builtin("Wave"),
            ..Default::default()
        }
    ));
    case!("motifs that fit", 2, |d| motifs(
        d,
        emb_model::MotifMore {
            fit: true,
            ..Default::default()
        }
    ));
    case!("perspective", 2, |d| motifs(
        d,
        emb_model::MotifMore {
            warp: Some(emb_model::Warp::new(emb_model::WarpKind::Perspective)),
            ..Default::default()
        }
    ));
    case!("motif run of before", 1, |d| run(d, RUN).motif =
        Some(emb_model::MotifRun::new(emb_model::Motif::default())));
    case!("motifs that grow", 2, |d| run(d, RUN).motif =
        Some(emb_model::MotifRun {
            end_percent: 200.0,
            ..emb_model::MotifRun::new(emb_model::Motif::default())
        }));
    case!("motifs that fit curves", 2, |d| run(d, RUN).motif =
        Some(emb_model::MotifRun {
            fit_curves: true,
            ..emb_model::MotifRun::new(emb_model::Motif::default())
        }));
    case!("even density", 2, |d| {
        set(d, emb_model::FillPattern::Contour).even_density = true;
    });
    case!("even density of a type that has none", 1, |d| fill(d, FILL)
        .even_density = true);
    // P31 Milestone 6.
    case!("cording as before", 1, |d| run(d, RUN).cording = true);
    case!("the color and the name of a cord", 1, |d| {
        let p = run(d, RUN);
        p.cording = true;
        p.cord.color = Rgb(1, 2, 3);
        p.cord.name = "Red cord".into();
    });
    case!("the width of a cord", 2, |d| {
        let p = run(d, RUN);
        p.cording = true;
        p.cord.width_mm = 3.0;
    });
    case!("a cord of a line with no cording", 1, |d| run(d, RUN).cord.width_mm =
        3.0);
    case!("the same jagged edge", 1, |d| fill(d, FILL).jagged_b_mm = Some(0.0));
    case!("another jagged edge", 2, |d| fill(d, FILL).jagged_b_mm = Some(1.0));
    fn half() -> Option<Box<emb_model::RowShare>> {
        Some(Box::new(emb_model::RowShare::of_layers(&[[50.0; 5]])[0]))
    }
    case!("a layer of a blend", 2, |d| fill(d, FILL).share = half());
    case!("a layer of a blend of a column", 2, |d| satin(d).share = half());
    case!("a layer of a type with no rows", 1, |d| {
        set(d, emb_model::FillPattern::Maze).share = half();
    });
    case!("a density profile of a type that had none", 2, |d| {
        let p = set(d, emb_model::FillPattern::Offset);
        p.accordion = Some(emb_model::Accordion::presets()[0].1.clone());
        p.curve_profile = true;
    });
    case!("an old profile that does nothing", 1, |d| {
        set(d, emb_model::FillPattern::Offset).accordion = Some(emb_model::Accordion::presets()[0].1.clone());
    });
    case!("another jagged edge of a column", 2, |d| satin(d).jagged_b_mm =
        Some(1.0));
    case!("hand look", 2, |d| run(d, RUN).hand_look.along_mm = 0.8);
    case!("thicker stitches", 2, |d| fill(d, FILL).hand_look.thick_percent = 30.0);
    case!("hand look of a column", 2, |d| satin(d).hand_look.across_mm = 0.2);
    case!("the variant of a look with no effect", 1, |d| fill(d, FILL)
        .hand_look
        .look = 4);
    case!("the variant of the hand stitch", 2, |d| {
        let p = fill(d, FILL);
        p.hand_mm = 0.3;
        p.hand_look.look = 4;
    });
    // P28 and P33: nothing that changes the stitches.
    case!("status and words", 1, |d| {
        d.status = Some(emb_model::order::DesignStatus::Approved);
        d.tags = vec!["club".into()];
    });
    case!("part of a thread", 1, |d| d.threads[0].part = "Border".into());
    // P34: artwork sews nothing, and stones have a template.
    fn stones(d: &mut Design, f: impl FnOnce(&mut emb_model::Bling)) {
        let points = vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
        let layout = emb_model::BlingLayout::Stones { points };
        let mut b = emb_model::Bling::new(emb_model::Stone::default(), layout);
        f(&mut b);
        let t = d.objects()[0].thread;
        d.add_object(t, ObjectKind::Bling(Box::new(b)));
    }
    case!("round stones", 1, |d| stones(d, |_| {}));
    case!("a turn of round stones", 1, |d| stones(d, |b| b.turn_deg = 20.0));
    case!("stones of another shape", 2, |d| stones(d, |b| b.stone =
        b.stone.with_shape(emb_model::StoneShape::Navette)));
    case!("a stone changed by hand", 2, |d| stones(d, |b| {
        b.edit_stones(&[Point::ZERO], &emb_model::bling::StoneChange::Turn(10.0));
    }));
    case!("a gradient of artwork", 1, |d| {
        let path = Path::rect(BBox::from_center_size(Point::ZERO, 10.0, 10.0));
        let mut style = emb_model::VectorStyle::filled(emb_model::Rgb(9, 9, 9));
        let stop = |at, r| emb_model::gradient::GradientStop {
            at,
            color: emb_model::Rgb(r, 0, 0),
        };
        let place = emb_model::gradient::Gradient::place_over(&path, false, 0.0).unwrap();
        style.set_gradient(emb_model::gradient::Gradient::new(
            place,
            &[stop(0.0, 0), stop(1.0, 200)],
        ));
        let t = d.objects()[0].thread;
        d.add_object(t, ObjectKind::Vector { path, style });
    });
    all
}

/// Pictures do not change the stitches: an older program opens the design (ADR
/// 0281, 0300, 0301).
#[test]
fn pictures_of_the_user_give_version_1() {
    let version = |d: &Design| {
        let value: serde_json::Value = serde_json::from_str(&project::to_string(d)).unwrap();
        value["version"].as_u64().unwrap()
    };
    let backdrop = || emb_model::Backdrop::new("a.png", vec![1; 16], (4, 4), Point::ZERO, 50.0);
    let mut d = base();
    d.add_backdrop(backdrop());
    assert_eq!(version(&d), 1, "one picture, as before");
    d.add_backdrop(backdrop());
    assert_eq!(version(&d), 1);
    d.fabric_pictures.push(emb_model::FabricPicture {
        id: 1,
        name: "linen".into(),
        data: std::sync::Arc::new(vec![1u8; 16]),
        pixels: (4, 4),
        width_mm: 20.0,
        color: Rgb(200, 190, 180),
    });
    d.set_background_picture(Some(1));
    assert_eq!(version(&d), 1);
}

#[test]
fn a_new_setting_gives_version_2_and_no_other_design_does() {
    let folder = std::env::var_os("EMB_VERSION_FILES").map(std::path::PathBuf::from);
    if let Some(f) = &folder {
        std::fs::create_dir_all(f).unwrap();
    }
    let plain = emb_stitch::build_plan(&base(), &Default::default(), &mut Default::default()).stitches;
    for (name, version, change) in cases() {
        let mut d = base();
        change(&mut d);
        let text = project::to_string(&d);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], version, "{name}");
        assert!(project::from_str(&text).unwrap().same_content(&d), "{name}");
        let sewn = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default()).stitches;
        // Each case with version 2 does something, or the test shows nothing.
        // Stones sew nothing: they have their template.
        assert!(
            version == 1 || sewn.records != plain.records || !d.stones().is_empty(),
            "{name}: the same stitches"
        );
        if let Some(f) = &folder {
            let old = text.replacen("\"version\": 2", "\"version\": 1", 1);
            std::fs::write(f.join(format!("{version} {name}.embproj")), old).unwrap();
        }
    }
}
