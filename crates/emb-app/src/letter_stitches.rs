//! The stitch types of lettering (P27 Milestone 6, ADR 0295): all column
//! types for the satin parts of the letters and the fill types that need no
//! place in the design for their fill parts. The text stays text.

use std::ops::RangeInclusive;

use eframe::egui;
use emb_model::{ColumnPattern, FillParams, FillPattern, Motif, SatinParams, SplitPattern};

use crate::app::AppState;
use crate::i18n::tr;
use crate::stitch_control::{Fields, column_fields, folded, length_field, rows_fields};
use crate::words;
use crate::workspace::Length;

/// The fill types that lettering can use: not those with guides, a center
/// or lines at a place of the design, and not those for more than one color.
/// Contour goes from one end of a shape to the other: a letter has more ends.
pub fn fill_types() -> Vec<FillPattern> {
    FillPattern::all()
        .into_iter()
        .filter(|p| {
            !matches!(
                p,
                FillPattern::Florentine { .. }
                    | FillPattern::Contour
                    | FillPattern::UserSplit { .. }
                    | FillPattern::Laydown { .. }
                    | FillPattern::Tartan { .. }
                    | FillPattern::Gradient { .. }
                    | FillPattern::Circular { .. }
                    | FillPattern::Guided { .. }
            )
        })
        .collect()
}

/// A slider with its name, and the word for its value after it.
struct Row<'a> {
    label: &'a str,
    help: &'a str,
    range: RangeInclusive<f64>,
    word: Option<fn(f64) -> &'static str>,
    /// `None`: a length; else the unit after the number.
    suffix: Option<&'a str>,
}

fn row(ui: &mut egui::Ui, f: &mut Fields, r: Row<'_>, v: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, r.label).on_hover_text(r.help);
        let slider = crate::workspace::slider(v, r.range).clamping(egui::SliderClamping::Edits);
        let slider = match r.suffix {
            None => slider.length_decimals(2),
            Some(s) => slider.suffix(s).max_decimals(2),
        };
        let resp = ui.add(slider);
        if let Some(word) = r.word {
            words::after_slider(ui, &resp, word(*v));
        }
        f.number(&resp);
    });
}

fn motif_ui(ui: &mut egui::Ui, st: &mut AppState, m: &Motif) {
    crate::panels::motif_row(ui, st, m);
}

/// The list of split patterns, with their pictures.
fn split_ui(ui: &mut egui::Ui, f: &mut Fields, salt: &str, now: &mut SplitPattern, scale: &mut f64) {
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Pattern")).on_hover_text(tr(words::SPLIT_PATTERN_HELP));
        egui::ComboBox::from_id_salt(salt)
            .selected_text(crate::i18n::tr(&now.name))
            .height(360.0)
            .show_ui(ui, |ui| {
                egui::Grid::new(salt).spacing([6.0, 6.0]).show(ui, |ui| {
                    for (i, p) in emb_model::split::split_patterns().into_iter().enumerate() {
                        let on = p.name == now.name;
                        let picture = |painter: &egui::Painter, rect, ink| {
                            crate::item_pictures::pattern(painter, rect, &p, 4.0, ink)
                        };
                        if crate::item_pictures::cell(ui, on, &p.name, picture).clicked() && !on {
                            *now = p.clone();
                            f.click(true);
                        }
                        if i % crate::item_pictures::COLUMNS == crate::item_pictures::COLUMNS - 1 {
                            ui.end_row();
                        }
                    }
                });
            });
    });
    let size = Row {
        label: tr("Pattern size"),
        help: "",
        range: 0.5..=4.0,
        word: None,
        suffix: Some(" ×"),
    };
    row(ui, f, size, scale);
}

fn layers_ui(ui: &mut egui::Ui, f: &mut Fields, layers: &mut u32) {
    let mut v = f64::from(*layers);
    let r = Row {
        label: tr("Layers"),
        help: "",
        range: 1.0..=5.0,
        word: None,
        suffix: Some(""),
    };
    row(ui, f, r, &mut v);
    *layers = v.round().clamp(1.0, 5.0) as u32;
}

/// The type of the columns, its settings, and the jagged edge.
pub fn column_type_ui(ui: &mut egui::Ui, st: &mut AppState, p: &mut SatinParams) -> Fields {
    let mut f = Fields::default();
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Column type")).on_hover_text(tr(words::COLUMN_HELP));
        egui::ComboBox::from_id_salt("letter_column_type")
            .selected_text(tr(p.pattern.name()))
            .show_ui(ui, |ui| {
                for t in ColumnPattern::ALL {
                    let on = p.pattern.same_type(&t);
                    let r = ui
                        .selectable_label(on, tr(t.name()))
                        .on_hover_text(words::column_help(&t));
                    if r.clicked() && !on {
                        *p = with_column_type(p, t);
                        f.click(true);
                    }
                }
            })
            .response
            .on_hover_text(words::column_help(&p.pattern));
    });
    let dense = (tr("Density"), 0.2..=1.5, words::density as fn(f64) -> &'static str);
    let open = |label| (label, 0.5..=5.0, words::open_spacing as fn(f64) -> &'static str);
    let (label, range, word) = match p.pattern {
        ColumnPattern::Zigzag | ColumnPattern::String { .. } => open(tr("Spacing")),
        ColumnPattern::EStitch => open(tr("Prong spacing")),
        ColumnPattern::Square => open(tr("Tooth width")),
        ColumnPattern::Coil => open(tr("Loop spacing")),
        // Satin letters have dense stitches: the range of the panel before.
        ColumnPattern::Satin => (dense.0, 0.2..=1.0, dense.2),
        _ => dense,
    };
    // The motif sets its own length from the width of the column.
    if !matches!(p.pattern, ColumnPattern::Motif { .. }) {
        let help = if p.pattern.is_open() {
            tr(words::SPACING_HELP)
        } else {
            tr(words::DENSITY_HELP)
        };
        let r = Row {
            label,
            help,
            range,
            word: Some(word),
            suffix: None,
        };
        row(ui, &mut f, r, &mut p.spacing_mm);
    }
    let pull = Row {
        label: tr("Pull compensation"),
        help: tr(words::PULL_HELP),
        range: 0.0..=1.0,
        word: Some(words::pull),
        suffix: None,
    };
    row(ui, &mut f, pull, &mut p.pull_compensation_mm);
    match &mut p.pattern {
        ColumnPattern::Tatami { stitch_mm } | ColumnPattern::Contour { stitch_mm } => {
            let r = Row {
                label: tr("Stitch length"),
                help: tr(words::LENGTH_HELP),
                range: 1.0..=7.0,
                word: Some(words::length),
                suffix: None,
            };
            row(ui, &mut f, r, stitch_mm);
        }
        ColumnPattern::String { chord_mm } => {
            let r = Row {
                label: tr("Chord length"),
                help: tr(words::CHORD_HELP),
                range: 1.0..=12.0,
                word: Some(words::width),
                suffix: None,
            };
            row(ui, &mut f, r, chord_mm);
        }
        ColumnPattern::Raised { layers } => layers_ui(ui, &mut f, layers),
        ColumnPattern::Motif { aspect } => {
            let r = Row {
                label: tr("Motif length"),
                help: "",
                range: 0.3..=4.0,
                word: None,
                suffix: Some(" ×"),
            };
            row(ui, &mut f, r, aspect);
            motif_ui(ui, st, &p.motif.clone().unwrap_or_default());
        }
        ColumnPattern::ProgramSplit { scale } => {
            let mut now = p.split_pattern.clone().unwrap_or_default();
            let before = now.name.clone();
            split_ui(ui, &mut f, "letter_column_split", &mut now, scale);
            if now.name != before {
                p.split_pattern = Some(now);
            }
        }
        _ => {}
    }
    let more = folded(ui, tr("Edges and repeats"), "letter_column_more").show(ui, |ui| {
        let mut f = Fields::default();
        ui.horizontal(|ui| {
            let tip = tr(words::JAGGED_HELP);
            crate::kit::field(ui, tr("Jagged edge")).on_hover_text(tip);
            length_field(ui, &mut f, &mut p.jagged_mm, 0.0..=5.0, tip);
        });
        f.join(column_fields(ui, p, None));
        f
    });
    f.join(more.body_returned.unwrap_or_default());
    f
}

/// The settings `p` with the column type `t`: its spacing and underlay; the
/// pull compensation, the split length and the jagged edge stay.
pub fn with_column_type(p: &SatinParams, t: ColumnPattern) -> SatinParams {
    SatinParams {
        pull_compensation_mm: p.pull_compensation_mm,
        split_mm: p.split_mm,
        jagged_mm: p.jagged_mm,
        ..SatinParams::with_pattern(t)
    }
}

/// The type of the fills of the letters, its settings, and the rows.
pub fn fill_type_ui(ui: &mut egui::Ui, st: &mut AppState, p: &mut FillParams) -> Fields {
    let mut f = Fields::default();
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Fill type")).on_hover_text(tr(words::FILL_HELP));
        egui::ComboBox::from_id_salt("letter_fill_type")
            .selected_text(tr(p.pattern.name()))
            .show_ui(ui, |ui| {
                for t in fill_types() {
                    let on = p.pattern.same_type(&t);
                    let r = ui
                        .selectable_label(on, tr(t.name()))
                        .on_hover_text(words::fill_help(&t));
                    if r.clicked() && !on {
                        *p = p.with_pattern(t);
                        f.click(true);
                    }
                }
            })
            .response
            .on_hover_text(words::fill_help(&p.pattern));
    });
    let open = p.pattern.is_open();
    if !matches!(p.pattern, FillPattern::CrossStitch { .. }) {
        let motif = matches!(p.pattern, FillPattern::Motif { .. });
        let r = Row {
            label: match p.pattern {
                FillPattern::Motif { .. } => tr("Row spacing"),
                FillPattern::IslandCoil => tr("Ring width"),
                FillPattern::Meander { .. } => tr("Tile size"),
                FillPattern::Mesh { .. } => tr("Hole size"),
                _ if open => tr("Spacing"),
                _ => tr("Density"),
            },
            help: tr(words::DENSITY_HELP),
            range: match open {
                _ if motif => 1.0..=30.0,
                true => 0.5..=8.0,
                false => 0.2..=1.0,
            },
            word: Some(if open { words::open_spacing } else { words::density }),
            suffix: None,
        };
        row(ui, &mut f, r, &mut p.spacing_mm);
    }
    let turns = !matches!(
        p.pattern,
        FillPattern::Offset
            | FillPattern::Spiral
            | FillPattern::IslandCoil
            | FillPattern::Radial { .. }
            | FillPattern::Maze
            | FillPattern::String
            | FillPattern::CrossStitch { .. }
            | FillPattern::Stipple { .. }
    );
    if turns {
        let r = Row {
            label: tr("Angle"),
            help: tr(words::ANGLE_HELP),
            range: 0.0..=179.0,
            word: None,
            suffix: Some("°"),
        };
        row(ui, &mut f, r, &mut p.angle_deg);
    }
    match &mut p.pattern {
        FillPattern::CrossStitch { cell_mm, .. } => {
            let r = Row {
                label: tr("Cross size"),
                help: "",
                range: 1.0..=8.0,
                word: None,
                suffix: None,
            };
            row(ui, &mut f, r, cell_mm);
        }
        FillPattern::Columns {
            column: ColumnPattern::Raised { layers },
        } => layers_ui(ui, &mut f, layers),
        FillPattern::Motif {
            motif,
            length_mm,
            height_mm,
            ..
        } => {
            for (label, v) in [(tr("Motif length"), length_mm), (tr("Motif height"), height_mm)] {
                let r = Row {
                    label,
                    help: "",
                    range: 1.0..=30.0,
                    word: None,
                    suffix: None,
                };
                row(ui, &mut f, r, v);
            }
            motif_ui(ui, st, &motif.clone());
        }
        FillPattern::ProgramSplit { pattern, scale } | FillPattern::FlexiSplit { pattern, scale } => {
            split_ui(ui, &mut f, "letter_fill_split", pattern, scale);
        }
        _ => {}
    }
    if p.pattern.has_rows() {
        let more = folded(ui, tr("Rows"), "letter_rows").show(ui, |ui| rows_fields(ui, p));
        f.join(more.body_returned.unwrap_or_default());
    }
    f
}
