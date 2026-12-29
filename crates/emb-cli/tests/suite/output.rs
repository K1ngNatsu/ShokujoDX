//! Batch output with a fabric: the files, the sheet data and the saved project.

use emb_cli::{Input, OutputOptions, corpus, output, set_fabric};
use emb_model::{ObjectKind, Underlay, project};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("emb-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn output_with_a_fabric() {
    let dir = temp_dir("output");
    let name = corpus::NAMES[0];
    let input = dir.join(format!("{name}.embproj"));
    project::save(&corpus::build(name).unwrap(), &input).unwrap();
    let out_dir = dir.join("out");
    let o = OutputOptions {
        formats: vec!["vp3".into(), "dst".into()],
        worksheet: true,
        approval: false,
        colorways: true,
        films: true,
        picture: false,
        svg: true,
        paper: emb_render::page::Paper::A4,
        fabric: Some("towel".into()),
        barcode: emb_render::barcode::BarcodeKind::Code128,
        stone_template: true,
        stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
        stone_files: Default::default(),
        pattern: false,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
        replace: false,
    };
    let (files, data) = output(&input, &out_dir, None, &o).unwrap();
    assert_eq!(files.len(), 7, "{files:?}");
    assert!(files.iter().all(|f| f.is_file()));
    let svg = std::fs::read_to_string(out_dir.join(format!("{name}.svg"))).unwrap();
    assert!(svg.starts_with("<?xml") && svg.contains("<polyline"));
    assert_eq!(data.fabric.as_deref(), Some("Towel (terry)"));
    assert!(data.topping.is_some());
    let saved = project::load(&out_dir.join(format!("{name}.embproj"))).unwrap();
    assert_eq!(saved.fabric.as_deref(), Some("towel"));
    let heavy = saved.objects().iter().any(|o| match &o.kind {
        ObjectKind::Satin { params, .. } => params.underlay == Underlay::Heavy,
        ObjectKind::Fill { params, .. } => params.underlay == Underlay::Heavy,
        _ => false,
    });
    assert!(heavy, "the satin and fill objects have the towel underlay");

    // A design that says that it has no topping: the worksheet names none.
    let mut bare = corpus::build(name).unwrap();
    bare.no_topping = true;
    let bare_input = dir.join("bare.embproj");
    project::save(&bare, &bare_input).unwrap();
    let (_, data) = output(&bare_input, &out_dir, None, &o).unwrap();
    assert_eq!(data.topping, None);

    let bad = OutputOptions {
        fabric: Some("velvet".into()),
        ..o
    };
    let e = output(&input, &out_dir, None, &bad).unwrap_err();
    assert!(e.contains("unknown fabric") && e.contains("towel"), "{e}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn fabric_on_a_machine_file_is_an_error() {
    let mut i = Input::Stitches(emb_model::StitchDesign::default(), Vec::new());
    assert!(set_fabric(&mut i, "towel").is_err());
    assert!(emb_cli::fabric_list().contains("towel"));
}

#[test]
fn convert_writes_the_needles_of_the_design() {
    let mut d = corpus::build("two-color-patch").unwrap();
    d.machine = Some("barudan".into());
    let ids: Vec<_> = d.threads.iter().map(|t| t.id).collect();
    for (i, t) in ids.into_iter().enumerate() {
        d.set_needle_pin(t, Some(9 + i as u8));
    }
    let dir = temp_dir("convert-needles");
    let (proj, file) = (dir.join("a.embproj"), dir.join("a.u01"));
    project::save(&d, &proj).unwrap();
    let (s, _) = emb_cli::stitches(&Input::Design(Box::new(d.clone())), None).unwrap();
    let machines = emb_model::MachineCatalog::builtin();
    let plan = emb_model::needles::plan_for(&d, &s, machines.get("barudan").unwrap(), None).unwrap();
    let done = std::process::Command::new(env!("CARGO_BIN_EXE_emb-cli"))
        .arg("convert")
        .arg(&proj)
        .arg(&file)
        .output()
        .unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    assert_eq!(
        emb_formats::read_needles("u01", &std::fs::read(&file).unwrap()),
        plan.blocks
    );
}

#[test]
fn output_does_not_write_over_its_artwork() {
    let dir = temp_dir("output-same-folder");
    let svg = dir.join("logo.svg");
    let art = include_bytes!("../../../../tests/corpus/svg/two-color-patch.svg");
    std::fs::write(&svg, art).unwrap();
    let o = OutputOptions {
        formats: vec!["dst".into()],
        worksheet: false,
        approval: false,
        colorways: false,
        films: false,
        picture: false,
        svg: true,
        paper: emb_render::page::Paper::A4,
        fabric: None,
        barcode: emb_render::barcode::BarcodeKind::None,
        stone_template: false,
        stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
        stone_files: Default::default(),
        pattern: false,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
        replace: false,
    };
    let _ = output(&svg, &dir, None, &o);
    assert_eq!(std::fs::read(&svg).unwrap(), art);
}

/// The project of another design with the name of the output stays
/// (ADR 0250; the audit of 2026-12-23).
#[test]
fn output_does_not_write_over_the_project_of_another_design() {
    let dir = temp_dir("output-other-project");
    let svg = dir.join("logo.svg");
    std::fs::write(&svg, include_bytes!("../../../../tests/corpus/svg/two-color-patch.svg")).unwrap();
    let theirs = dir.join("logo.embproj");
    project::save(&corpus::build(corpus::NAMES[0]).unwrap(), &theirs).unwrap();
    let before = std::fs::read(&theirs).unwrap();
    let run = |args: &[&str]| {
        let done = std::process::Command::new(env!("CARGO_BIN_EXE_emb-cli"))
            .args(args)
            .args(["--dir", &dir.display().to_string()])
            .output()
            .unwrap();
        String::from_utf8_lossy(&done.stdout).into_owned()
    };
    let input = svg.display().to_string();
    let said = run(&["output", &input, "--format", "dst"]);
    assert!(said.contains("it stays"), "{said}");
    assert!(dir.join("logo.dst").is_file());
    assert_eq!(std::fs::read(&theirs).unwrap(), before);
    let said = run(&["output", &input, "--format", "dst", "--replace"]);
    assert!(!said.contains("it stays"), "{said}");
    assert_ne!(std::fs::read(&theirs).unwrap(), before);
    // The same output again is not another design.
    let said = run(&["output", &input, "--format", "dst"]);
    assert!(!said.contains("it stays"), "{said}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_script_does_not_write_over_the_project_of_another_design() {
    let dir = temp_dir("script-other-project");
    let script = dir.join("name.rhai");
    std::fs::write(&script, "set_notes(\"changed\");").unwrap();
    let input = dir.join("in").join("rose.embproj");
    std::fs::create_dir_all(dir.join("in")).unwrap();
    project::save(&corpus::build(corpus::NAMES[0]).unwrap(), &input).unwrap();
    let theirs = dir.join("rose.embproj");
    project::save(&corpus::build(corpus::NAMES[1]).unwrap(), &theirs).unwrap();
    let before = std::fs::read(&theirs).unwrap();
    let run = |more: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_emb-cli"))
            .arg("script")
            .args([&script, &input])
            .arg("--out")
            .arg(&dir)
            .args(more)
            .output()
            .unwrap()
    };
    let done = run(&[]);
    assert!(!done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
    assert_eq!(std::fs::read(&theirs).unwrap(), before);
    let done = run(&["--replace"]);
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    assert_ne!(std::fs::read(&theirs).unwrap(), before);
    std::fs::remove_dir_all(&dir).ok();
}

/// A design in hoopings gets a file for each hooping, turned and centered
/// (the audit of P33: `output` and `convert` wrote the plain design), also
/// if the layout has only one hooping.
#[test]
fn a_design_in_hoopings_has_a_file_for_each_hooping() {
    use emb_geom::{BBox, Path, Point};
    let dir = temp_dir("hoopings");
    let mut d = emb_model::Design::new("turn");
    let t = d.add_thread("Blue", emb_model::Rgb(0, 0, 200));
    d.add_object(
        t,
        ObjectKind::Fill {
            outer: Path::rect(BBox::from_center_size(Point::ZERO, 330.0, 340.0)),
            holes: Vec::new(),
            params: Default::default(),
        },
    );
    d.machine = Some("husqvarna_epic2".into());
    let hoop = emb_model::HoopCatalog::builtin()
        .get("husqvarna_majestic_turn")
        .unwrap()
        .clone();
    let mut l = emb_model::HoopingLayout::auto(&d, &hoop, 20.0, 5.0).unwrap();
    l.marks = false;
    let o = OutputOptions {
        formats: vec!["vp3".into()],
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
        stone_files: Default::default(),
        pattern: false,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
        replace: true,
    };
    let read = |p: &std::path::Path| emb_formats::vp3::read(&std::fs::read(p).unwrap()).unwrap();
    for one in [false, true] {
        let mut l = l.clone();
        if one {
            l.hoopings.remove(0);
            l.splits.clear();
        }
        d.hooping = Some(l.clone());
        let input = dir.join("turn.embproj");
        project::save(&d, &input).unwrap();
        let out_dir = dir.join(if one { "one" } else { "two" });
        let (files, _) = output(&input, &out_dir, None, &o).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let n = l.hoopings.len();
        assert_eq!(names[..n], ["turn_1.vp3", "turn_2.vp3"][..n], "{names:?}");
        assert!(!out_dir.join("turn.vp3").exists());
        let (made, notes) =
            emb_cli::convert(&Input::Design(Box::new(d.clone())), &out_dir.join("conv.dst"), None).unwrap();
        let outside = notes.iter().any(|w| w.contains("goes outside"));
        assert!(made.len() == n && outside == one, "{notes:?}");
        assert!(out_dir.join("conv_1.dst").is_file() && !out_dir.join("conv.dst").exists());
        for (k, h) in l.hoopings.iter().enumerate() {
            // Back on the fabric: the file of the right side is turned.
            let turned = h.half_turn(&hoop);
            let s = read(&files[k]);
            let b = s.extents().unwrap();
            assert!((b.height() - 340.0).abs() < 1.5, "{b:?}");
            if one {
                continue;
            }
            let x = [b.min.x, b.max.x].map(|x| h.center.x + if turned { -x } else { x });
            let (lo, hi) = (x[0].min(x[1]), x[0].max(x[1]));
            let want = if k == 0 { (-165.0, 0.5) } else { (-0.5, 165.0) };
            assert!((lo - want.0).abs() < 1.0 && (hi - want.1).abs() < 1.0, "{k}: {lo} {hi}");
        }
    }
    // A picture has all of the design, and a note says it.
    let (made, notes) = emb_cli::convert(&Input::Design(Box::new(d)), &dir.join("all.svg"), None).unwrap();
    assert!(made[0].0.ends_with("all.svg") && notes.iter().any(|w| w.contains("hoopings")));
    std::fs::remove_dir_all(&dir).ok();
}
