//! Samples of the stitch types and the effects (P19 Part 1 Milestone 5, ADR
//! 0381): one small design for each, made in code as the start designs of
//! the tutorials (`samples.rs`, ADR 0080).
//!
//! - The help shows the picture of a sample next to its text
//!   (`![Tatami](sample:try-tatami)`): the program makes the picture from
//!   the stitches when the topic shows ([`Pictures`]), so it takes no space
//!   in the program and is never old (P19 Part 1 Milestone 1).
//! - **Try It** (a click on the picture, or a link) opens the sample in a
//!   new tab with its object selected and Object Properties in front.
//! - **Help > Samples** ([`window`]) shows them all.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, RichText, Vec2};
use emb_geom::{BBox, Path, Point};
use emb_model::{
    Accordion, ColumnPattern, Corner, Design, FillParams, FillPattern, LineBorder, ObjectKind, Rgb, RunStyle,
    RunningParams, SatinGeometry, SatinParams, ThreadId,
};

use crate::app::AppState;
use crate::dock::FitScreen;
use crate::i18n::tr;

/// A sample: its name (in a `sample:` link), its English title and its
/// group.
pub struct Sample {
    pub name: &'static str,
    pub title: &'static str,
    pub group: Group,
}

/// The groups of the Samples window, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Lines,
    Columns,
    Fills,
    Effects,
    Lettering,
    Specialty,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Lines,
        Group::Columns,
        Group::Fills,
        Group::Effects,
        Group::Lettering,
        Group::Specialty,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Lines => tr("Lines"),
            Group::Columns => tr("Columns"),
            Group::Fills => tr("Fills"),
            Group::Effects => tr("Effects"),
            Group::Lettering => tr("Lettering"),
            Group::Specialty => tr("Specialty"),
        }
    }
}

const fn s(name: &'static str, title: &'static str, group: Group) -> Sample {
    Sample { name, title, group }
}

/// The samples, in the order of the window.
pub static ALL: &[Sample] = &[
    s("try-run", "Run", Group::Lines),
    s("try-bean", "Bean stitch", Group::Lines),
    s("try-backstitch", "Backstitch", Group::Lines),
    s("try-stem", "Stem stitch", Group::Lines),
    s("try-sculpture", "Sculpture run", Group::Lines),
    s("try-motif-run", "Motif run", Group::Lines),
    s("try-ripple", "Ripple", Group::Lines),
    s("try-cord", "Cord", Group::Lines),
    s("try-satin", "Satin", Group::Columns),
    s("try-zigzag", "Zigzag", Group::Columns),
    s("try-e-stitch", "E stitch", Group::Columns),
    s("try-raised", "Raised satin", Group::Columns),
    s("try-column-tatami", "Tatami column", Group::Columns),
    s("try-square-column", "Square teeth", Group::Columns),
    s("try-coil", "Coil", Group::Columns),
    s("try-column-contour", "Contour column", Group::Columns),
    s("try-column-string", "String column", Group::Columns),
    s("try-motif-column", "Motif column", Group::Columns),
    s("try-column-split", "Program split column", Group::Columns),
    s("try-tatami", "Tatami", Group::Fills),
    s("try-satin-fill", "Satin fill", Group::Fills),
    s("try-square", "Square", Group::Fills),
    s("try-double-square", "Double square", Group::Fills),
    s("try-contour", "Contour", Group::Fills),
    s("try-offset", "Offset", Group::Fills),
    s("try-spiral", "Spiral", Group::Fills),
    s("try-island-coil", "Island coil", Group::Fills),
    s("try-radial", "Radial", Group::Fills),
    s("try-maze", "Maze", Group::Fills),
    s("try-florentine", "Florentine", Group::Fills),
    s("try-string", "String", Group::Fills),
    s("try-cross-fill", "Cross stitch fill", Group::Fills),
    s("try-stipple", "Stipple", Group::Fills),
    s("try-motif-fill", "Motif fill", Group::Fills),
    s("try-program-split", "Program split", Group::Fills),
    s("try-flexi-split", "Flexi split", Group::Fills),
    s("try-user-split", "User split", Group::Fills),
    s("try-laydown", "Laydown", Group::Fills),
    s("try-tartan", "Tartan", Group::Fills),
    s("try-gradient", "Gradient", Group::Fills),
    s("try-meander", "Meander", Group::Fills),
    s("try-circular", "Circular", Group::Fills),
    s("try-guided", "Guided", Group::Fills),
    s("try-mesh", "Lace mesh", Group::Fills),
    s("try-rows", "Brick rows", Group::Effects),
    s("try-pattern-satin", "Pattern with satin", Group::Effects),
    s("try-stamp", "Carving stamp", Group::Effects),
    s("try-lean", "Lean", Group::Effects),
    s("try-auto-spacing", "Auto spacing", Group::Effects),
    s("try-corners", "Corners", Group::Effects),
    s("try-jagged", "Jagged edge", Group::Effects),
    s("try-fade", "Fade out", Group::Effects),
    s("try-bands", "Bands", Group::Effects),
    s("try-blend", "Color blend", Group::Effects),
    s("try-lettering", "Lettering", Group::Lettering),
    s("try-arc", "Text on an arc", Group::Lettering),
    s("try-badge-text", "Badge text", Group::Lettering),
    s("try-monogram", "Monogram", Group::Lettering),
    s("try-applique", "Appliqué", Group::Specialty),
    s("try-buttonhole", "Buttonhole", Group::Specialty),
    s("try-puff", "Puff (3D foam)", Group::Specialty),
    s("try-lace", "Free-standing lace", Group::Specialty),
    s("try-quilting", "Quilting", Group::Specialty),
    s("try-cutwork", "Cutwork", Group::Specialty),
    s("try-cross-stitch", "Cross stitch", Group::Specialty),
    s("try-rhinestones", "Rhinestones", Group::Specialty),
];

/// The sample `name`, if it is one of this file.
pub fn sample(name: &str) -> Option<&'static Sample> {
    ALL.iter().find(|s| s.name == name)
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

const NAVY: Rgb = Rgb(25, 45, 110);
const RED: Rgb = Rgb(200, 35, 50);
const GOLD: Rgb = Rgb(230, 165, 35);
const TEAL: Rgb = Rgb(20, 130, 135);
const WHITE: Rgb = Rgb(245, 245, 240);

/// The wave of the line samples.
fn wave() -> Path {
    Path::new()
        .move_to(p(-18.0, 4.0))
        .cubic_to(p(-8.0, -16.0), p(8.0, 20.0), p(18.0, -4.0))
}

/// A short line, so the stitches of the run types show in the picture.
fn short_wave() -> Path {
    wave().transformed(&emb_geom::Transform::scale(0.4, 0.4))
}

/// The column samples: a gentle curve, `width` wide.
fn column(width: f64) -> SatinGeometry {
    let line = Path::new()
        .move_to(p(-18.0, 3.0))
        .cubic_to(p(-8.0, -8.0), p(8.0, 10.0), p(18.0, -3.0));
    SatinGeometry::from_centerline(&line, width)
}

/// The shape of the fill samples: a leaf that shows how rows and rings
/// follow a shape.
fn leaf() -> Path {
    Path::new()
        .move_to(p(-18.0, 6.0))
        .cubic_to(p(-14.0, -14.0), p(6.0, -16.0), p(18.0, -8.0))
        .cubic_to(p(14.0, 12.0), p(-6.0, 16.0), p(-18.0, 6.0))
        .close()
}

fn heart() -> Path {
    Path::new()
        .move_to(p(0.0, 13.0))
        .cubic_to(p(-22.0, 0.0), p(-18.0, -20.0), p(0.0, -9.0))
        .cubic_to(p(18.0, -20.0), p(22.0, 0.0), p(0.0, 13.0))
        .close()
}

fn area(outer: Path, params: FillParams) -> ObjectKind {
    ObjectKind::Fill {
        outer,
        holes: Vec::new(),
        params,
    }
}

fn pattern(pattern: FillPattern) -> FillParams {
    FillParams::default().with_pattern(pattern)
}

fn line(path: Path, params: RunningParams) -> ObjectKind {
    ObjectKind::Running { path, params }
}

/// Text in the embroidery font `family`, in the middle of the design.
fn text(
    text: &str,
    family: &str,
    height: f64,
    y: f64,
    set: impl FnOnce(&mut emb_model::Lettering),
) -> Option<ObjectKind> {
    let font = emb_letter::bundled::embroidery(family)?;
    let mut l = emb_model::Lettering::new(text, emb_letter::LetterSource::font_ref(&font), height, p(0.0, y));
    l.justify = emb_model::Justify::Center;
    set(&mut l);
    emb_letter::relayout(&mut l, &font);
    Some(ObjectKind::Lettering(Box::new(l)))
}

/// Adds layers of one object (the colors of a tartan, the bands of a
/// column) in one group.
pub(crate) fn group(d: &mut Design, layers: impl IntoIterator<Item = (ThreadId, ObjectKind)>) {
    let g = d.new_group_id();
    for (t, kind) in layers {
        let id = d.add_object(t, kind);
        if let Some(o) = d.object_mut(id) {
            o.group = Some(g);
        }
    }
}

/// The design of the sample `name`.
pub fn design(name: &str) -> Option<Design> {
    let title = sample(name)?.title;
    let mut d = Design::new(title);
    d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("cotton"), true);
    let kind = match name {
        "try-run" => (NAVY, line(short_wave(), RunningParams::default())),
        "try-bean" => (
            NAVY,
            line(
                short_wave(),
                RunningParams {
                    repeats: 3,
                    ..Default::default()
                },
            ),
        ),
        "try-backstitch" | "try-stem" | "try-sculpture" => {
            let style = match name {
                "try-backstitch" => RunStyle::Backstitch,
                "try-stem" => RunStyle::Stemstitch,
                _ => RunStyle::Sculpture,
            };
            let params = RunningParams {
                style,
                ..Default::default()
            };
            (NAVY, line(short_wave(), params))
        }
        "try-motif-run" => {
            let motif = Some(emb_model::MotifRun::new(emb_model::Motif::builtin("Heart")?));
            let params = RunningParams {
                motif,
                ..Default::default()
            };
            (RED, line(wave(), params))
        }
        "try-ripple" => {
            let ripple = Some(emb_model::Ripple {
                lines: 8,
                end_percent: 15.0,
                ..Default::default()
            });
            let params = RunningParams {
                ripple,
                ..Default::default()
            };
            (RED, line(heart(), params))
        }
        "try-cord" => {
            let params = RunningParams {
                cording: true,
                cord: Box::new(emb_model::Cord {
                    width_mm: 2.0,
                    ..Default::default()
                }),
                ..Default::default()
            };
            (GOLD, line(wave(), params))
        }
        "try-satin" => (RED, satin(4.0, ColumnPattern::Satin)),
        "try-zigzag" => (RED, satin(5.0, ColumnPattern::Zigzag)),
        "try-e-stitch" => (RED, satin(4.0, ColumnPattern::EStitch)),
        "try-raised" => (RED, satin(5.0, ColumnPattern::Raised { layers: 2 })),
        "try-column-tatami" => (RED, satin(8.0, ColumnPattern::Tatami { stitch_mm: 3.5 })),
        "try-square-column" => (RED, satin(4.0, ColumnPattern::Square)),
        "try-coil" => (RED, satin(5.0, ColumnPattern::Coil)),
        "try-column-contour" => (RED, satin(7.0, ColumnPattern::Contour { stitch_mm: 2.0 })),
        "try-column-string" => (RED, satin(6.0, ColumnPattern::String { chord_mm: 4.0 })),
        "try-motif-column" => {
            let params = SatinParams {
                motif: emb_model::Motif::builtin("Diamond"),
                ..SatinParams::with_pattern(ColumnPattern::Motif { aspect: 1.0 })
            };
            let geometry = column(4.5);
            (RED, ObjectKind::Satin { geometry, params })
        }
        "try-column-split" => (RED, satin(9.0, ColumnPattern::ProgramSplit { scale: 1.0 })),
        "try-tatami" => (TEAL, area(leaf(), FillParams::default())),
        "try-satin-fill" => {
            let params = FillParams {
                angle_deg: 80.0,
                ..pattern(FillPattern::Columns {
                    column: ColumnPattern::Satin,
                })
            };
            let bean = Path::ellipse(p(0.0, 0.0), 18.0, 5.0);
            (TEAL, area(bean, params))
        }
        "try-square" => (TEAL, area(leaf(), pattern(FillPattern::Square))),
        "try-double-square" => (
            TEAL,
            area(leaf(), pattern(FillPattern::DoubleSquare { angle_deg: 90.0 })),
        ),
        "try-contour" => {
            let params = FillParams {
                angle_deg: -10.0,
                ..pattern(FillPattern::Contour)
            };
            (TEAL, area(leaf(), params))
        }
        "try-offset" => (TEAL, area(leaf(), pattern(FillPattern::Offset))),
        "try-spiral" => (TEAL, area(leaf(), pattern(FillPattern::Spiral))),
        "try-island-coil" => (TEAL, area(leaf(), pattern(FillPattern::IslandCoil))),
        "try-radial" => (TEAL, area(leaf(), pattern(FillPattern::Radial { center: None }))),
        "try-maze" => (TEAL, area(leaf(), pattern(FillPattern::Maze))),
        "try-florentine" => {
            let guide = vec![p(-20.0, 0.0), p(-10.0, -5.0), p(0.0, 0.0), p(10.0, 5.0), p(20.0, 0.0)];
            let params = FillParams {
                angle_deg: 0.0,
                ..pattern(FillPattern::Florentine { guide })
            };
            (TEAL, area(leaf(), params))
        }
        "try-string" => {
            // (At the usual 1.5 mm, 7 layers of thread meet in the curves.)
            let params = FillParams {
                spacing_mm: 2.0,
                ..pattern(FillPattern::String)
            };
            (TEAL, area(leaf(), params))
        }
        "try-cross-fill" => {
            let cross = FillPattern::CrossStitch {
                cell_mm: 2.5,
                style: Default::default(),
                passes: 1,
            };
            (TEAL, area(heart(), pattern(cross)))
        }
        "try-stipple" => (
            TEAL,
            area(leaf(), pattern(FillPattern::Stipple { style: RunStyle::Run })),
        ),
        "try-motif-fill" => {
            let hearts = FillPattern::Motif {
                motif: emb_model::Motif::builtin("Heart")?,
                length_mm: 6.0,
                height_mm: 4.0,
                stagger: 0.5,
                gradient: 1.0,
                globe: false,
                more: Default::default(),
            };
            let params = FillParams {
                angle_deg: 0.0,
                ..pattern(hearts)
            };
            (TEAL, area(leaf(), params))
        }
        "try-program-split" | "try-pattern-satin" => {
            let (tiles, color) = if name == "try-pattern-satin" {
                ("Satin Flowers", RED)
            } else {
                ("Diamond", TEAL)
            };
            let params = FillParams {
                angle_deg: 0.0,
                ..pattern(FillPattern::ProgramSplit {
                    pattern: emb_model::SplitPattern::builtin(tiles)?,
                    scale: 1.0,
                })
            };
            (color, area(leaf(), params))
        }
        "try-flexi-split" => {
            let params = FillParams {
                angle_deg: 90.0,
                ..pattern(FillPattern::FlexiSplit {
                    pattern: emb_model::SplitPattern::builtin("Zigzag")?,
                    scale: 1.0,
                })
            };
            (TEAL, area(leaf(), params))
        }
        "try-user-split" => {
            let lines = [-9.0, 0.0, 9.0]
                .map(|x| vec![p(x - 5.0, -16.0), p(x + 5.0, 16.0)])
                .to_vec();
            let params = FillParams {
                angle_deg: 0.0,
                ..pattern(FillPattern::UserSplit { lines })
            };
            (TEAL, area(leaf(), params))
        }
        "try-laydown" => {
            d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("towel"), true);
            d.background = Some(Rgb(200, 216, 232));
            let params = FillParams {
                spacing_mm: 2.0,
                ..pattern(FillPattern::Laydown {
                    layers: 2,
                    angle_deg: 90.0,
                })
            };
            let pale = d.add_thread("Light Blue", Rgb(200, 216, 232));
            let box_ = Path::rounded_rect(BBox::new(p(-18.0, -12.0), p(18.0, 12.0)), 5.0);
            d.add_object(pale, area(box_, params));
            (NAVY, text("Anna", "Block Sans", 11.0, 5.5, |_| {})?)
        }
        "try-tartan" => {
            let sett = emb_model::Sett::parse("K4 R24 K4 G16 Y2 G16", 0.25, true).ok()?;
            let threads: Vec<ThreadId> = sett
                .colors
                .iter()
                .map(|c| {
                    let (name, rgb) = emb_model::tartan::code_color(c);
                    d.add_thread(name, rgb)
                })
                .collect();
            let base = FillParams {
                angle_deg: 0.0,
                ..Default::default()
            };
            let layers = emb_model::tartan::tartan_layers(&base, &sett);
            let square = Path::rounded_rect(BBox::new(p(-18.0, -13.0), p(18.0, 13.0)), 4.0);
            let layers = layers.into_iter().map(|l| area(square.clone(), l));
            group(&mut d, threads.into_iter().zip(layers));
            return Some(d);
        }
        "try-gradient" => {
            let threads = [
                ("Violet", Rgb(110, 50, 150)),
                ("Pink", Rgb(230, 100, 150)),
                ("Yellow", Rgb(245, 200, 60)),
            ]
            .map(|(n, c)| d.add_thread(n, c));
            let base = FillParams {
                angle_deg: 0.0,
                ..Default::default()
            };
            let layers = emb_model::tartan::gradient_layers(&base, None, &[0.0, 0.5, 1.0]);
            let layers = layers.into_iter().map(|l| area(heart(), l));
            group(&mut d, threads.into_iter().zip(layers));
            return Some(d);
        }
        "try-meander" => {
            let tile = emb_model::MeanderTile::Hexagon;
            (TEAL, area(leaf(), pattern(FillPattern::Meander { tile })))
        }
        "try-circular" => (TEAL, area(leaf(), pattern(FillPattern::Circular { center: None }))),
        "try-guided" => {
            let guides = vec![
                vec![p(-20.0, -12.0), p(20.0, -14.0)],
                vec![p(-20.0, 10.0), p(-8.0, 4.0), p(4.0, 12.0), p(20.0, 4.0)],
            ];
            (TEAL, area(leaf(), pattern(FillPattern::Guided { guides })))
        }
        "try-mesh" => (
            TEAL,
            area(
                leaf(),
                FillParams {
                    spacing_mm: 2.5,
                    ..pattern(FillPattern::Mesh { angle_deg: 90.0 })
                },
            ),
        ),
        "try-rows" => {
            let params = FillParams {
                angle_deg: 0.0,
                row_offsets: Some(emb_model::RowOffsets::List {
                    offsets_percent: vec![0.0, 50.0],
                }),
                ..Default::default()
            };
            (TEAL, area(leaf(), params))
        }
        "try-stamp" => {
            let params = FillParams {
                angle_deg: 0.0,
                stamps: vec![emb_model::StampPlacement {
                    stamp: emb_model::Stamp::builtin("Heart")?,
                    center: p(0.0, 0.0),
                    size_mm: 18.0,
                    angle_deg: 0.0,
                }],
                ..Default::default()
            };
            (TEAL, area(leaf(), params))
        }
        "try-lean" => {
            let params = SatinParams {
                lean_deg: 25.0,
                ..Default::default()
            };
            (
                RED,
                ObjectKind::Satin {
                    geometry: column(6.0),
                    params,
                },
            )
        }
        "try-auto-spacing" | "try-jagged" | "try-fade" => {
            let straight = |a: f64, b: f64| SatinGeometry {
                rail_a: Path::new().move_to(p(-18.0, -a / 2.0)).line_to(p(18.0, -b / 2.0)),
                rail_b: Path::new().move_to(p(-18.0, a / 2.0)).line_to(p(18.0, b / 2.0)),
                rungs: Vec::new(),
            };
            let (geometry, params) = match name {
                "try-auto-spacing" => (
                    straight(1.5, 7.0),
                    SatinParams {
                        auto_spacing: true,
                        ..Default::default()
                    },
                ),
                "try-jagged" => (
                    straight(8.0, 8.0),
                    SatinParams {
                        jagged_mm: 2.0,
                        ..Default::default()
                    },
                ),
                _ => (
                    straight(8.0, 8.0),
                    SatinParams {
                        accordion: Accordion::presets()
                            .into_iter()
                            .find(|(n, _)| *n == "Fade out")
                            .map(|(_, a)| a),
                        underlay: emb_model::Underlay::None,
                        ..Default::default()
                    },
                ),
            };
            (RED, ObjectKind::Satin { geometry, params })
        }
        "try-corners" => {
            let t = d.add_thread("Red", RED);
            for (i, corner) in [Corner::Mitre, Corner::Cap, Corner::Lap].into_iter().enumerate() {
                let x = -18.0 + 12.5 * i as f64;
                let path = Path::new()
                    .move_to(p(x, 9.0))
                    .line_to(p(x, -7.0))
                    .line_to(p(x + 9.0, -7.0));
                let mut border = LineBorder {
                    corner,
                    ..LineBorder::new(4.0, ColumnPattern::Satin)
                };
                // (Two columns meet at a corner: with the usual underlay the
                // thread builds up there.)
                border.column.underlay = emb_model::Underlay::Light;
                let params = RunningParams {
                    border: Some(border),
                    ..Default::default()
                };
                d.add_object(t, line(path, params));
            }
            return Some(d);
        }
        "try-bands" => {
            let threads = [("Red", RED), ("White", WHITE), ("Blue", NAVY)].map(|(n, c)| d.add_thread(n, c));
            let layers = threads.into_iter().enumerate().map(|(index, t)| {
                let params = SatinParams {
                    band: Some(emb_model::ColumnBand {
                        index: index as u32,
                        count: 3,
                        overlap_mm: 0.3,
                    }),
                    ..Default::default()
                };
                let geometry = column(9.0);
                (t, ObjectKind::Satin { geometry, params })
            });
            group(&mut d, layers);
            return Some(d);
        }
        "try-blend" => {
            let blend = emb_model::blend::blends().into_iter().find(|b| b.name == "Dawn")?;
            let t = d.add_thread("Red", RED);
            let params = FillParams {
                angle_deg: 0.0,
                ..Default::default()
            };
            let id = d.add_object(t, area(heart(), params));
            d.apply_blend(id, &blend, Default::default())?;
            d.remove_unused_threads();
            return Some(d);
        }
        "try-lettering" => (NAVY, text("Anna", "Pacifico", 14.0, 6.0, |_| {})?),
        "try-arc" => {
            let arc = emb_model::Baseline::Arc {
                radius_mm: 24.0,
                clockwise: true,
            };
            (NAVY, text("STITCH", "Block Sans", 9.0, 2.0, |l| l.baseline = arc)?)
        }
        "try-badge-text" => {
            let badge = emb_model::Baseline::Badge {
                rx_mm: 24.0,
                ry_mm: 24.0,
                middle_percent: 100.0,
            };
            let kind = text("RIVER CLUB\nFC\n2026", "Block Sans", 8.0, 0.0, |l| l.baseline = badge)?;
            (NAVY, kind)
        }
        "try-monogram" => {
            let font = emb_letter::bundled::embroidery("Block Sans")?;
            let all = emb_model::MonogramTemplate::builtin(&emb_letter::LetterSource::font_ref(&font));
            let mut spec = all.into_iter().next()?.spec;
            spec.height_mm = 22.0;
            let made = emb_letter::monogram::build("ABC", &spec, &font, Point::ZERO)?;
            crate::monogram::add_monogram(&mut d, "ABC", &spec, made, Point::ZERO, None, &font);
            return Some(d);
        }
        "try-applique" => {
            let kind = ObjectKind::Applique {
                pieces: vec![emb_model::AppliquePiece::new(heart(), Vec::new())],
                params: emb_model::AppliqueParams {
                    fabric: Some(Rgb(235, 190, 200)),
                    ..Default::default()
                },
            };
            (RED, kind)
        }
        "try-buttonhole" => {
            let t = d.add_thread("Navy", NAVY);
            let spec = emb_model::ButtonholeSpec {
                shape: emb_model::ButtonholeShape::Keyhole,
                length_mm: 24.0,
                ..Default::default()
            }
            .scaled();
            let kinds = emb_model::buttonhole::buttonhole(&spec, p(0.0, 0.0), 0.0);
            group(&mut d, kinds.into_iter().map(|k| (t, k)));
            return Some(d);
        }
        "try-puff" => {
            let kind = text("UP", "Block Sans", 20.0, 9.0, |l| {
                l.satin.puff = true;
                l.satin.spacing_mm = emb_model::object::PUFF_SPACING_MM;
            })?;
            (RED, kind)
        }
        "try-lace" => {
            let mut lace = emb_model::lace::ornament();
            lace.name = title.into();
            return Some(lace);
        }
        "try-quilting" => {
            d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("quilt"), true);
            d.background = Some(Rgb(236, 226, 205));
            let red = d.add_thread("Red", RED);
            let params = FillParams {
                trapunto: true,
                ..Default::default()
            };
            let small = heart().transformed(&emb_geom::Transform::scale(0.7, 0.7));
            let id = d.add_object(red, area(small, params));
            let spec = emb_model::quilt::EchoSpec {
                distance_mm: 3.0,
                spacing_mm: 4.0,
                rows: 3,
            };
            let echo = d.echo_path(&[id], &spec).ok()?;
            let cream = d.add_thread("Cream", Rgb(200, 180, 140));
            d.add_object(cream, line(echo, RunningParams::default()));
            return Some(d);
        }
        "try-cutwork" => {
            let navy = d.add_thread("Navy", NAVY);
            let circle = Path::ellipse(p(0.0, 0.0), 13.0, 13.0);
            let run = || line(circle.clone(), RunningParams::default());
            d.add_object(navy, run());
            let cut = d.add_object(navy, run());
            d.make_cutwork(&[cut], emb_model::cutwork::CutBrand::Husqvarna, 1.0);
            let params = RunningParams {
                border: Some(LineBorder::new(3.0, ColumnPattern::Satin)),
                ..Default::default()
            };
            d.add_object(navy, line(circle, params));
            return Some(d);
        }
        "try-cross-stitch" => {
            use emb_model::cross::{CrossStitch, Part};
            d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("aida"), true);
            let red = d.add_thread("Red", RED);
            const HEART: [&str; 10] = [
                "..XXX...XXX..",
                ".XXXXX.XXXXX.",
                "XXXXXXXXXXXXX",
                "XXXXXXXXXXXXX",
                ".XXXXXXXXXXX.",
                "..XXXXXXXXX..",
                "...XXXXXXX...",
                "....XXXXX....",
                ".....XXX.....",
                "......X......",
            ];
            let cell = emb_model::Weave::Aida.default_mm();
            let grid = CrossStitch::new(p(-6.5 * cell, -5.0 * cell), cell);
            let cells: Vec<(i32, i32, Part)> = HEART
                .iter()
                .enumerate()
                .flat_map(|(r, row)| {
                    row.char_indices()
                        .filter(|(_, c)| *c == 'X')
                        .map(move |(c, _)| (c as i32, r as i32, Part::Full))
                })
                .collect();
            d.cross_paint(&grid, red, &cells);
            return Some(d);
        }
        "try-rhinestones" => {
            use emb_model::bling::{Bling, BlingLayout, STONE_COLORS, Stone};
            d.background = Some(Rgb(40, 40, 48));
            let t = d.add_thread("White", WHITE);
            let (color_name, color) = STONE_COLORS[0];
            let stone = Stone {
                ss: 10,
                color,
                name: color_name.into(),
                ..Stone::default()
            };
            let bling = Bling::new(stone, BlingLayout::Run { path: heart() });
            d.add_object(t, ObjectKind::Bling(Box::new(bling)));
            return Some(d);
        }
        _ => return None,
    };
    let (color, kind) = kind;
    let thread = match color {
        NAVY => "Navy",
        RED => "Red",
        GOLD => "Gold",
        _ => "Teal",
    };
    let t = d.add_thread(thread, color);
    d.add_object(t, kind);
    Some(d)
}

fn satin(width: f64, pattern: ColumnPattern) -> ObjectKind {
    ObjectKind::Satin {
        geometry: column(width),
        params: SatinParams::with_pattern(pattern),
    }
}

// ---- The pictures ----

/// The width and the height of the picture of a sample, in pixels.
pub const PICTURE: [u32; 2] = [320, 240];

/// The picture of the design `d` in the thread look, `width` pixels wide,
/// in the form of [`PICTURE`].
pub fn picture_of(d: &Design, width: u32) -> Option<emb_render::raster::Picture> {
    let b = d.extents()?.expand(2.5);
    let form = f64::from(PICTURE[0]) / f64::from(PICTURE[1]);
    let w = b.width().max(b.height() * form).max(1.0);
    let b = BBox::from_center_size(b.center(), w, w / form);
    let fabrics = emb_model::FabricCatalog::builtin();
    let plan = emb_stitch::build_plan(d, &emb_stitch::PlanOptions::default(), &mut Default::default());
    let ground = Some(emb_render::fabric::Ground::of(&fabrics.of(d), d));
    let spans = plan.spans.iter().map(|s| (s.object, s.records.clone()));
    let look = crate::output::sheet_look(d, &fabrics, false);
    let background = Some(d.background.unwrap_or(Rgb(250, 249, 246)));
    let work = emb_render::picture::Embroidery::of_design(d, &plan.stitches, spans, ground);
    let k = f64::from(width) / w;
    Some(work.picture(b, k, &look, background, emb_render::picture::FULL_DETAIL, &|_| true))
}

/// The width, the height and the pixels of a picture, if there is one.
type Pixels = Option<(u32, u32, Vec<u8>)>;

/// The pictures of the samples that a window asked for. One thread makes
/// them, one after the other, so no frame waits.
#[derive(Default)]
struct Pictures {
    done: HashMap<String, Option<egui::TextureHandle>>,
    queue: VecDeque<String>,
    job: Option<(String, Receiver<Pixels>)>,
}

/// The picture of the sample (or start design) `name`: `None` while it is
/// made, `Some(None)` if there is none.
pub fn texture(ctx: &egui::Context, name: &str) -> Option<Option<egui::TextureHandle>> {
    let id = egui::Id::new("sample pictures");
    let all = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<std::sync::Arc<egui::mutex::Mutex<Pictures>>>(id)
            .clone()
    });
    let mut all = all.lock();
    if let Some((of, rx)) = &all.job {
        let made = match rx.try_recv() {
            Ok(image) => Some(image),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
        };
        if let Some(image) = made {
            let texture = image.map(|(w, h, rgba)| {
                let i = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                ctx.load_texture(format!("sample {of}"), i, egui::TextureOptions::LINEAR)
            });
            let of = of.clone();
            all.done.insert(of, texture);
            all.job = None;
        }
    }
    let known = all.done.get(name).cloned();
    if known.is_none() && crate::samples::waits(name) {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        return None;
    }
    let asked = all.queue.iter().any(|q| q == name) || all.job.as_ref().is_some_and(|(q, _)| q == name);
    if known.is_none() && !asked {
        all.queue.push_back(name.to_string());
    }
    if all.job.is_none()
        && let Some(next) = all.queue.pop_front()
    {
        let rx = make(ctx, &next);
        all.job = Some((next, rx));
    }
    if all.job.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
    known
}

/// The work for the picture of a sample. The design goes with it: the worker
/// of a page has no fonts to make its letters.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PictureTask {
    design: Design,
}

impl crate::background::Task for PictureTask {
    const NAME: &'static str = "sample-picture";
    type Out = Pixels;

    fn run(self, _: &crate::background::Go) -> Self::Out {
        picture_of(&self.design, PICTURE[0]).map(|p| (p.width, p.height, p.rgba))
    }
}

/// Makes the picture of `name` in the background.
fn make(ctx: &egui::Context, name: &str) -> Receiver<Pixels> {
    let ctx = ctx.clone();
    // With no design or no thread, the channel closes: there is no picture.
    crate::samples::design(name)
        .map(|d| PictureTask {
            design: crate::preview::without_pictures(&d),
        })
        .and_then(|t| crate::background::start(t, &Default::default(), move || ctx.request_repaint()).ok())
        .unwrap_or_else(|| channel().1)
}

/// The picture of the sample `name`, `width` points wide. A click opens the
/// sample: returns `true`.
pub fn picture_button(ui: &mut egui::Ui, name: &str, title: &str, width: f32) -> bool {
    let size = Vec2::new(width, width * PICTURE[1] as f32 / PICTURE[0] as f32);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let resp = crate::a11y::named(resp, &crate::i18n::fill("Try It: {}", &[&title]));
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let v = ui.visuals();
    let stroke = if resp.hovered() || resp.has_focus() {
        egui::Stroke::new(2.0, v.selection.stroke.color)
    } else {
        v.widgets.noninteractive.bg_stroke
    };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, v.extreme_bg_color);
    match texture(ui.ctx(), name) {
        Some(Some(t)) => {
            egui::Image::new((t.id(), size)).corner_radius(4.0).paint_at(ui, rect);
        }
        Some(None) => {}
        None => {
            let font = egui::FontId::proportional(16.0);
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "…",
                font,
                v.weak_text_color(),
            );
        }
    }
    ui.painter().rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
    resp.on_hover_text(tr("Try It: open this sample in a new tab and change its settings"))
        .clicked()
}

// ---- Try It ----

impl AppState {
    /// Opens the sample `name` in a new tab, with its object selected and
    /// its settings in front. The Help window closes, and **Help > Help**
    /// opens it again at its topic.
    pub fn try_it(&mut self, name: &str) {
        // In a page its font can be on its way: until then, the open design
        // is the design of the user.
        if self.sample_must_wait(name, true) {
            return;
        }
        if !self.open_sample(name) || sample(name).is_none() {
            return;
        }
        self.set_tool(crate::draw::Tool::Select);
        // The settings are of the object on top: the first object of the
        // sample can be the ground of it (a laydown, a quilt).
        let d = self.doc.design();
        let last = d.objects().last().map(|o| (o.id, o.group));
        if let Some((id, group)) = last {
            let ids: Vec<_> = d
                .objects()
                .iter()
                .filter(|o| o.id == id || (group.is_some() && o.group == group))
                .map(|o| o.id)
                .collect();
            self.selection.set_all(ids);
        }
        self.focus_properties = true;
        if self.help.open {
            self.help.open = false;
            self.help.again = true;
            self.message =
                tr("Change the settings in Object Properties and see what they do. Help > Help shows the topic again.")
                    .into();
        } else {
            self.message = tr("Change the settings in Object Properties and see what they do.").into();
        }
    }
}

/// The Samples window (Help > Samples).
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_samples {
        return;
    }
    let mut open = true;
    let mut go: Option<&'static str> = None;
    crate::kit::Window::new(tr("Samples"))
        .id(egui::Id::new("Samples"))
        .open(&mut open)
        .default_size([720.0, 540.0])
        .resizable(true)
        .fit_screen(ctx)
        .show(ctx, |ui| {
            ui.label(tr(
                "Click a sample to open it in a new tab. Your own design stays as it is.",
            ));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for g in Group::ALL {
                    ui.add_space(4.0);
                    ui.label(RichText::new(g.label()).size(16.0).strong());
                    ui.add_space(2.0);
                    if let Some(name) = cells(ui, ALL.iter().filter(|s| s.group == g).map(|s| (s.name, s.title))) {
                        go = Some(name);
                    }
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr("The start designs of the tutorials"))
                        .size(16.0)
                        .strong(),
                );
                ui.add_space(2.0);
                let shown = crate::samples::SAMPLES.iter().filter(|(n, _)| !EMPTY.contains(n));
                if let Some(name) = cells(ui, shown.copied()) {
                    go = Some(name);
                }
            });
        });
    if let Some(name) = go {
        st.show_samples = false;
        st.try_it(name);
    }
    if !open {
        st.show_samples = false;
    }
}

/// The start designs with no stitches: they have no picture.
const EMPTY: [&str; 9] = [
    "first-steps",
    "logo-backdrop",
    "columns",
    "patch-picture",
    "lettering-start",
    "towel",
    "photo-apple",
    "sketch-start",
    "vector-logo",
];

/// Samples in rows that fit the width: the picture and the title under it.
/// Returns the one that was clicked.
fn cells(ui: &mut egui::Ui, list: impl Iterator<Item = (&'static str, &'static str)>) -> Option<&'static str> {
    const GAP: f32 = 10.0;
    let list: Vec<_> = list.collect();
    let room = ui.available_width() - 14.0;
    let wide = 132.0;
    let per_row = (((room + GAP) / (wide + GAP)).floor() as usize).max(2);
    let width = ((room + GAP) / per_row as f32 - GAP).clamp(60.0, 170.0);
    let mut go = None;
    for row in list.chunks(per_row) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (name, title) in row {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    let title = tr(title);
                    if picture_button(ui, name, title, width) {
                        go = Some(*name);
                    }
                    ui.add(egui::Label::new(RichText::new(title).size(12.5)).wrap());
                });
            }
        });
        ui.add_space(6.0);
    }
    go
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each sample is made, sews, has no error, and opens with a selection
    /// and its settings in front.
    #[test]
    fn each_sample_sews_and_opens() {
        for s in ALL {
            let d = design(s.name).unwrap_or_else(|| panic!("{} is not made", s.name));
            assert_eq!(d.name, s.title);
            assert!(!d.objects().is_empty(), "{}", s.name);
            let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
            let stones = d.objects().iter().any(|o| matches!(o.kind, ObjectKind::Bling(_)));
            assert!(plan.stitches.stitch_count() > 5 || stones, "{}", s.name);
            let b = d.extents().unwrap();
            assert!(b.width() < 130.0 && b.height() < 130.0, "{}: {b:?}", s.name);
        }
        let mut h = crate::test_util::Harness::new();
        for s in ALL {
            h.st.help.open = true;
            h.st.try_it(s.name);
            assert!(!h.st.selection.is_empty(), "{}", s.name);
            assert!(h.st.focus_properties && !h.st.help.open && h.st.help.again);
            // A sample is an example of good work: the check finds nothing.
            // (A tartan has a trim at each of its lines, by design.)
            let issues = h.st.design_info().issues.clone();
            assert!(issues.is_empty() || s.name == "try-tartan", "{}: {issues:?}", s.name);
            h.st.close_tab();
        }
        for (name, _) in crate::samples::SAMPLES {
            let empty = crate::samples::design(name)
                .unwrap()
                .objects()
                .iter()
                .all(|o| matches!(o.kind, ObjectKind::Vector { .. }));
            assert_eq!(empty, EMPTY.contains(name), "{name}");
        }
    }

    /// The picture of a sample has the form of the frame and shows thread.
    #[test]
    fn a_picture_shows_the_stitches() {
        let p = picture_of(&design("try-satin").unwrap(), 160).unwrap();
        assert_eq!((p.width, p.height), (160, 120));
        let red = p
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| c[0] > 120 && c[1] < 90)
            .count();
        assert!(red > 400, "{red}");
    }

    /// The pictures come from a thread, one after the other; a name that is
    /// no design has none.
    #[test]
    fn the_pictures_come_from_a_thread() {
        let ctx = crate::test_util::ready_context();
        let start = std::time::Instant::now();
        let names = ["try-run", "try-zigzag", "no such sample"];
        loop {
            let mut got = Vec::new();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                got = names
                    .iter()
                    .map(|n| texture(ui.ctx(), n).map(|t| t.is_some()))
                    .collect();
            });
            out.textures_delta.clear();
            if got == [Some(true), Some(true), Some(false)] {
                break;
            }
            assert!(start.elapsed().as_secs() < 100, "{got:?}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Writes the pictures of all samples to `target/samples`, to look at
    /// them.
    #[test]
    #[ignore]
    fn write_sample_pictures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/samples");
        std::fs::create_dir_all(&dir).unwrap();
        let start = std::time::Instant::now();
        let all: Vec<_> = ALL
            .iter()
            .map(|s| (s.name, picture_of(&design(s.name).unwrap(), PICTURE[0]).unwrap()))
            .collect();
        println!("{} pictures in {:?}", all.len(), start.elapsed());
        // One sheet: ten in a row.
        let (w, h) = (PICTURE[0], PICTURE[1]);
        let mut sheet = image::RgbaImage::new(w * 9, h * all.len().div_ceil(9) as u32);
        for (i, (name, p)) in all.iter().enumerate() {
            std::fs::write(dir.join(format!("{name}.png")), p.png()).unwrap();
            let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba.clone()).unwrap();
            image::imageops::replace(
                &mut sheet,
                &img,
                i64::from(i as u32 % 9 * w),
                i64::from(i as u32 / 9 * h),
            );
        }
        sheet.save(dir.join("all.png")).unwrap();
    }
}
