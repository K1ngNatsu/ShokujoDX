//! Scripts and agents change the settings of P34 (the second review): the
//! shape of a stone, single stones, stone letters, gradients and the cells of
//! cross stitch, also with wrong values. A script gives a design that opens
//! again, or an error; it never stops the program.

use std::collections::BTreeMap;

use emb_cli::{Input, run_script};
use emb_geom::{BBox, Path, Point};
use emb_model::cross::{CrossStitch, Part};
use emb_model::stone_font::StoneText;
use emb_model::{Bling, BlingLayout, Design, ObjectKind, Rgb, Stone, StoneShape, VectorStyle, project};

/// 1: a stone run, 2: stone letters, 3: a vector, 4: cross stitch.
fn design() -> Design {
    let mut d = Design::new("s");
    let t = d.add_thread("T", Rgb(200, 0, 0));
    let path = Path::new().move_to(Point::ZERO).line_to(Point::new(60.0, 0.0));
    let run = Bling::new(Stone::default(), BlingLayout::Run { path });
    d.add_object(t, ObjectKind::Bling(Box::new(run)));
    let text = BlingLayout::Text(StoneText::new("AB", Point::ZERO));
    d.add_object(t, ObjectKind::Bling(Box::new(Bling::new(Stone::default(), text))));
    d.add_object(
        t,
        ObjectKind::Vector {
            path: Path::rect(BBox::from_center_size(Point::ZERO, 40.0, 20.0)),
            style: VectorStyle::filled(Rgb(1, 2, 3)),
        },
    );
    let mut x = CrossStitch::new(Point::ZERO, 2.0);
    x.set(0, 0, Part::Full);
    d.add_object(t, ObjectKind::CrossStitch(Box::new(x)));
    d
}

fn run(src: &str) -> Result<Design, String> {
    let input = Input::Design(Box::new(design()));
    let out = run_script(src, input, "s", &BTreeMap::new(), None)?;
    let d = out.design;
    // What comes out can be saved, opens again and does its work.
    let text = project::to_string(&d);
    let back = project::from_str(&text).unwrap_or_else(|e| panic!("{src}: {e}"));
    assert_eq!(back.stones(), d.stones(), "{src}");
    let _ = emb_cli::plan(&back, &emb_cli::plan_options(&back, None)?);
    Ok(d)
}

/// A script that changes the settings `p` of object number `n`.
fn change(n: usize, body: &str) -> Result<Design, String> {
    run(&format!(
        "let o = objects()[{n}]; let p = settings(o); {body}; set_settings(o, p);"
    ))
}

fn bling(d: &Design, n: usize) -> &Bling {
    match &d.objects()[n].kind {
        ObjectKind::Bling(b) => b,
        _ => panic!("no stones"),
    }
}

#[test]
fn a_script_changes_each_new_setting() {
    for (name, shape) in [
        ("oval", StoneShape::Oval),
        ("navette", StoneShape::Navette),
        ("drop", StoneShape::Drop),
        ("square", StoneShape::Square),
        ("rectangle", StoneShape::Rectangle),
        ("triangle", StoneShape::Triangle),
        ("hexagon", StoneShape::Hexagon),
        ("star", StoneShape::Star),
        ("heart", StoneShape::Heart),
    ] {
        let d = change(
            0,
            &format!(r#"p.stone.shape = "{name}"; p.stone.width_mm = 3; p.stone.length_mm = 5.5; p.turn_deg = 30"#),
        )
        .unwrap();
        let b = bling(&d, 0);
        assert_eq!((b.stone.shape, b.stone.width_mm, b.turn_deg), (shape, 3.0, 30.0));
        assert!(d.stones().iter().any(|s| s.stone.shape == shape));
    }
    // Single stones.
    let n = design().stones().len();
    let d = change(0, r#"p.edits = [#{ at: [0, 0], removed: true }]"#).unwrap();
    assert_eq!(d.stones().len(), n - 1);
    let d = change(0, r#"p.edits = [#{ at: [0, 0], by: [0, -9.5] }]"#).unwrap();
    assert!(d.stones().iter().any(|s| s.at == Point::new(0.0, -9.5)));
    // Letters.
    let d = change(
        1,
        r#"let t = p.layout; t.text = "ROSE"; t.rows = 7; t.font = "grid"; t.slant_deg = 10; p.layout = t"#,
    )
    .unwrap();
    let BlingLayout::Text(t) = &bling(&d, 1).layout else {
        panic!("no letters");
    };
    assert_eq!((t.text.as_str(), t.rows, t.slant_deg), ("ROSE", 7, 10.0));
    // A gradient.
    let d = change(
        2,
        r##"p.gradient = #{ shape: "linear", from: [-20, 0], to: [20, 0],
            stops: [#{ at: 0, color: "#ff0000" }, #{ at: 1, color: "#0000ff" }] }"##,
    )
    .unwrap();
    let ObjectKind::Vector { style, .. } = &d.objects()[2].kind else {
        panic!("no vector");
    };
    let g = style.shown_gradient().expect("a gradient");
    assert_eq!(g.color_at(Point::new(-20.0, 0.0)), Rgb(255, 0, 0));
    // The cells of cross stitch.
    let d = change(3, r#"p.lines = [[[4, 0], [0, 0]], [[2, 2], [2, 2]]]; p.cells = [[4, 2, p.cells[0][2]], p.cells[0], [4, 2, p.cells[0][2]]]"#).unwrap();
    let ObjectKind::CrossStitch(x) = &d.objects()[3].kind else {
        panic!("no cross stitch");
    };
    // In the order of the grid, each cell one time.
    let at: Vec<_> = x.cells.iter().map(|c| (c.col, c.row)).collect();
    assert_eq!(at, [(0, 0), (4, 2)]);
    assert_eq!(x.lines, [[[0, 0], [4, 0]]]);
}

/// Wrong values: an error, or a design with sound values.
#[test]
fn wrong_values_in_a_script_do_no_harm() {
    let wrong = [
        "1e300", "-1e300", "0.0/0.0", "1.0/0.0", "-5", "0", "\"x\"", "()", "[]", "#{}", "1e-300", "9000000",
    ];
    let fields = [
        (0, "p.stone.width_mm"),
        (0, "p.stone.length_mm"),
        (0, "p.stone.shape"),
        (0, "p.stone.ss"),
        (0, "p.stone.color"),
        (0, "p.gap_mm"),
        (0, "p.turn_deg"),
        (0, "p.rows_at"),
        (0, "p.rings_turn"),
        (0, "p.edits"),
        (1, "p.layout.rows"),
        (1, "p.layout.text"),
        (1, "p.layout.font"),
        (1, "p.layout.width_percent"),
        (1, "p.layout.slant_deg"),
        (1, "p.layout.space"),
        (1, "p.layout.angle_deg"),
        (1, "p.layout.at"),
        (1, "p.layout.side"),
        (2, "p.gradient"),
        (2, "p.stroke_mm"),
        (3, "p.cells"),
        (3, "p.lines"),
        (3, "p.u"),
        (3, "p.origin"),
    ];
    let (mut refused, mut taken) = (0, 0);
    for shape in ["round", "drop"] {
        for (n, field) in fields {
            for v in wrong {
                let first = if n == 0 {
                    format!(r#"p.stone.shape = "{shape}"; "#)
                } else {
                    String::new()
                };
                match change(n, &format!("{first}{field} = {v}")) {
                    Ok(_) => taken += 1,
                    Err(e) => {
                        assert!(!e.is_empty());
                        refused += 1;
                    }
                }
            }
        }
    }
    for body in [
        "p.edits = [#{ at: [1e300, 0] }]",
        "p.edits = [#{ at: [0, 0], by: [0.0/0.0, 0] }]",
        "p.edits = [#{ at: [0, 0], turn_deg: 1e300 }]",
        "p.rows_at = [1e300, 0]",
        "p.rings_turn = #{ deg: 1e300 }",
    ] {
        assert!(change(0, body).is_err(), "{body}");
    }
    for stops in [
        "[]",
        r##"[#{ at: 5, color: "#ff0000" }, #{ at: -3, color: "#00ff00" }]"##,
        r##"[#{ at: 0.0/0.0, color: "#ff0000" }]"##,
        r##"[#{ at: 0, color: "red" }]"##,
    ] {
        let _ = change(
            2,
            &format!("p.gradient = #{{ shape: \"linear\", from: [0, 0], to: [0, 0], stops: {stops} }}"),
        );
    }
    let many = r#"p.edits = []; for k in 0..900 { p.edits.push(#{ at: [k * 0.1, 0], removed: true }) }"#;
    change(0, many).unwrap();
    assert!(refused > 200 && taken > 50, "{refused} refused, {taken} taken");
}
