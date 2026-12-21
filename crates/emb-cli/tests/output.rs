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
        picture: false,
        svg: true,
        paper: emb_render::page::Paper::A4,
        fabric: Some("towel".into()),
        barcode: emb_render::barcode::BarcodeKind::Code128,
        stone_template: true,
        stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
    };
    let (files, data) = output(&input, &out_dir, None, &o).unwrap();
    assert_eq!(files.len(), 5, "{files:?}");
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
    // Today the file has the default needles 1, 2.
    assert_eq!(
        emb_formats::read_needles("u01", &std::fs::read(&file).unwrap()),
        plan.blocks
    );
}

#[test]
fn output_does_not_write_over_its_artwork() {
    let dir = temp_dir("output-same-folder");
    let svg = dir.join("logo.svg");
    let art = include_bytes!("../../../tests/corpus/svg/two-color-patch.svg");
    std::fs::write(&svg, art).unwrap();
    let o = OutputOptions {
        formats: vec!["dst".into()],
        worksheet: false,
        approval: false,
        picture: false,
        svg: true,
        paper: emb_render::page::Paper::A4,
        fabric: None,
        barcode: emb_render::barcode::BarcodeKind::None,
        stone_template: false,
        stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
        flat_picture: false,
        picture_dpi: emb_cli::DEFAULT_DPI,
        clear_picture: false,
        sewout_gif: false,
    };
    let _ = output(&svg, &dir, None, &o);
    // Today the file is the stitch picture.
    assert_eq!(std::fs::read(&svg).unwrap(), art);
}
