//! The stitch type of an object, for Select By Type (P26 Milestone 6, ADR
//! 0286): each line type, column type, fill type and other kind of object.

use crate::{ColumnPattern, FillPattern, ObjectKind, RunPass, RunStyle, RunningParams};

/// A group of stitch types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TypeGroup {
    /// Lines that sew as a line.
    Line,
    /// Lines that sew as a column along the line.
    Border,
    Column,
    Fill,
    /// Lettering, appliqué, stitches of a machine file, artwork...
    Other,
}

impl TypeGroup {
    pub const ALL: [TypeGroup; 5] = [
        TypeGroup::Line,
        TypeGroup::Border,
        TypeGroup::Column,
        TypeGroup::Fill,
        TypeGroup::Other,
    ];
}

/// A stitch type: its group and its name in the program (English; the user
/// interface translates it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StitchType {
    pub group: TypeGroup,
    pub name: &'static str,
}

/// The names of the line types, in menu order.
const LINES: [&str; 11] = [
    "Running",
    "Bean stitch",
    "Backstitch",
    "Stem stitch",
    "Sculpture run",
    "Manual",
    "Redwork",
    "Branching",
    "Motif run",
    "Ripple",
    "Cutwork",
];

fn line_name(p: &RunningParams) -> &'static str {
    if p.cut {
        return "Cutwork";
    }
    if p.ripple.is_some() {
        return "Ripple";
    }
    if p.motif.is_some() {
        return "Motif run";
    }
    match (p.style, p.pass) {
        (RunStyle::Backstitch, _) => "Backstitch",
        (RunStyle::Stemstitch, _) => "Stem stitch",
        (RunStyle::Sculpture, _) => "Sculpture run",
        (RunStyle::Manual, _) => "Manual",
        (RunStyle::Run, RunPass::Redwork) => "Redwork",
        (RunStyle::Run, RunPass::Branch) => "Branching",
        (RunStyle::Run, RunPass::Once | RunPass::Backtrack | RunPass::Repeat) if p.repeats >= 3 => "Bean stitch",
        (RunStyle::Run, RunPass::Once | RunPass::Backtrack | RunPass::Repeat) => "Running",
    }
}

impl StitchType {
    pub fn of(kind: &ObjectKind) -> StitchType {
        let (group, name) = match kind {
            ObjectKind::Running { params, .. } => match &params.border {
                Some(b) => (TypeGroup::Border, b.column.pattern.name()),
                None => (TypeGroup::Line, line_name(params)),
            },
            ObjectKind::Satin { params, .. } => (TypeGroup::Column, params.pattern.name()),
            ObjectKind::Fill { params, .. } => (TypeGroup::Fill, params.pattern.name()),
            ObjectKind::Stitches { .. }
            | ObjectKind::Applique { .. }
            | ObjectKind::Lettering(_)
            | ObjectKind::Vector { .. }
            | ObjectKind::CrossStitch(_)
            | ObjectKind::Bling(_)
            | ObjectKind::Sketch(_) => (TypeGroup::Other, kind.type_name()),
        };
        StitchType { group, name }
    }

    /// All stitch types of the program, in menu order.
    pub fn all() -> Vec<StitchType> {
        let of = |group: TypeGroup| move |name: &'static str| StitchType { group, name };
        let columns = || ColumnPattern::ALL.iter().map(ColumnPattern::name);
        let other = ObjectKind::TYPE_NAMES
            .into_iter()
            .filter(|n| !["Running", "Satin", "Fill"].contains(n));
        (LINES.into_iter().map(of(TypeGroup::Line)))
            .chain(columns().map(of(TypeGroup::Border)))
            .chain(columns().map(of(TypeGroup::Column)))
            .chain(
                FillPattern::all()
                    .iter()
                    .map(FillPattern::name)
                    .map(of(TypeGroup::Fill)),
            )
            .chain(other.map(of(TypeGroup::Other)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;

    use super::*;
    use crate::{FillParams, LineBorder, SatinParams};

    #[test]
    fn each_type_of_the_program_is_in_the_list_one_time() {
        let all = StitchType::all();
        for (i, t) in all.iter().enumerate() {
            assert!(!all[..i].contains(t), "{t:?}");
        }
        let line = |params: RunningParams| ObjectKind::Running {
            path: Path::new(),
            params,
        };
        let has = |kind: &ObjectKind| {
            let t = StitchType::of(kind);
            assert!(all.contains(&t), "{t:?}");
            t
        };
        let mut seen = std::collections::HashSet::new();
        for pattern in FillPattern::all() {
            seen.insert(has(&ObjectKind::Fill {
                outer: Path::new(),
                holes: Vec::new(),
                params: FillParams {
                    pattern,
                    ..Default::default()
                },
            }));
        }
        for pattern in ColumnPattern::ALL {
            let params = SatinParams {
                pattern,
                ..Default::default()
            };
            seen.insert(has(&line(RunningParams {
                border: Some(LineBorder::new(3.0, pattern)),
                ..Default::default()
            })));
            seen.insert(has(&ObjectKind::Satin {
                geometry: crate::SatinGeometry {
                    rail_a: Path::new(),
                    rail_b: Path::new(),
                    rungs: Vec::new(),
                },
                params,
            }));
        }
        let styles = [
            RunStyle::Run,
            RunStyle::Backstitch,
            RunStyle::Stemstitch,
            RunStyle::Manual,
            RunStyle::Sculpture,
        ];
        let passes = [
            RunPass::Once,
            RunPass::Backtrack,
            RunPass::Repeat,
            RunPass::Redwork,
            RunPass::Branch,
        ];
        for style in styles {
            for pass in passes {
                for repeats in [1, 3] {
                    seen.insert(has(&line(RunningParams {
                        style,
                        pass,
                        repeats,
                        ..Default::default()
                    })));
                }
            }
        }
        for params in [
            RunningParams {
                cut: true,
                ..Default::default()
            },
            RunningParams {
                motif: Some(crate::MotifRun::new(Default::default())),
                ..Default::default()
            },
            RunningParams {
                ripple: Some(Default::default()),
                ..Default::default()
            },
        ] {
            seen.insert(has(&line(params)));
        }
        let missing: Vec<_> = (all.iter())
            .filter(|t| t.group != TypeGroup::Other && !seen.contains(t))
            .collect();
        assert!(missing.is_empty(), "no object has these types: {missing:?}");
    }
}
