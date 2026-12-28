//! The settings that version 0.9.0 of the program does not know (ADR 0281).
//! It leaves out a setting that it does not know, with no word, so it sews
//! the object in another way. An object with one of them gives its file
//! version 2.
//!
//! A new setting of an object goes in this file, and in the table of ADR
//! 0281. A setting that does not change the stitches does not.

use crate::applique::TackDown;
use crate::{
    AppliqueParams, AppliquePiece, Design, DesignObject, FillParams, Functions, LineBorder, ObjectKind, RowEnds,
    RunningParams, SatinParams, StitchFunction, TrimMode, Underlay, UnderlayLayer,
};

/// `true` if version 0.9.0 sews `d` in another way because of a setting of the
/// design, not of an object: the length of the travel stitches (P25), and a
/// borer (P33, ADR 0334), whose cut lines it sews with a needle.
pub(crate) fn in_design(d: &Design) -> bool {
    d.travel_stitch_mm.is_some() || d.threads.iter().any(|t| t.borer)
}

/// `true` if version 0.9.0 cannot read the object, or sews it in another way.
pub(crate) fn in_object(o: &DesignObject) -> bool {
    o.stitch_functions.iter().any(StitchFunction::is_needed)
        || in_functions(&o.functions)
        || in_kind(&o.kind)
        || matches!(&o.kind, ObjectKind::Lettering(l) if l.needs_version_2(o.thread))
}

/// The connectors and the lock stitches (P25, ADR 0262).
fn in_functions(f: &Functions) -> bool {
    matches!(f.trim, TrimMode::Run | TrimMode::Jump) || !f.ties.is_standard()
}

fn in_kind(k: &ObjectKind) -> bool {
    match k {
        ObjectKind::Running { params, .. } => in_running(params),
        ObjectKind::Satin { params, .. } => in_satin(params),
        ObjectKind::Fill { params, .. } => in_fill(params),
        ObjectKind::Applique { pieces, params } => in_applique(params, pieces),
        ObjectKind::Lettering(l) => {
            let edited = l.edits.iter();
            in_satin(&l.satin)
                || l.applique.as_ref().is_some_and(|a| in_satin(&a.cover_satin))
                || in_fill(&l.fill)
                || l.letters.iter().any(|x| x.parts.iter().any(in_kind))
                || edited.clone().any(|e| e.underlay.as_ref().is_some_and(in_underlay))
                || edited
                    .filter_map(|e| e.shape.as_ref())
                    .any(|s| s.parts.iter().any(in_kind))
        }
        ObjectKind::Bling(b) => b.needs_version_2(),
        ObjectKind::Stitches { .. }
        | ObjectKind::Vector { .. }
        | ObjectKind::CrossStitch(_)
        | ObjectKind::Sketch(_) => false,
    }
}

/// The curve gap and the pattern of a sculpture run (P25, ADR 0257).
fn in_running(p: &RunningParams) -> bool {
    (p.motif.as_ref()).is_some_and(|m| m.fit_curves || m.end_percent != 100.0)
        || p.curve_gap_mm != 0.0
        || p.hand_look.is_active(p.hand_mm)
        || (p.cording && p.cord.changes_stitches())
        || p.sculpt.is_some()
        || p.border.as_ref().is_some_and(in_border)
}

/// The limits of the corners (P25, ADR 0261).
fn in_border(b: &LineBorder) -> bool {
    !b.limits.is_standard() || in_satin(&b.column)
}

/// The density, the repeats and the short stitches (P25, ADR 0260).
fn in_satin(p: &SatinParams) -> bool {
    if p.pattern.takes_stamps() && !p.stamps.is_empty() {
        return true;
    }
    let split = matches!(p.pattern, crate::ColumnPattern::ProgramSplit { .. });
    !p.spacing_table.is_empty()
        || (split
            && p.split_pattern
                .as_ref()
                .is_some_and(crate::SplitPattern::has_plain_fill))
        || p.thread_percent != 100.0
        || p.repeats != 1
        || (p.share.is_some() && p.pattern.has_shared_rows())
        || p.jagged_b_mm.is_some_and(|b| b != p.jagged_mm)
        || p.hand_look.is_active(p.hand_mm)
        || p.short_distance_mm != 0.0
        || p.short_percent != 0.0
        || in_underlay(&p.underlay)
}

/// The steps and the covers (P29, ADR 0303), and the frame out at the stops
/// (ADR 0304), where they change what sews: a step that is off has no
/// settings, an open side has no corners to turn at.
fn in_applique(p: &AppliqueParams, pieces: &[AppliquePiece]) -> bool {
    let closed = |c: &AppliquePiece| c.open_edges.is_empty() || !c.holes.is_empty();
    let cover = p.cover_edge.is_some() || (p.cover_corners && pieces.iter().any(closed)) || in_satin(&p.cover_satin);
    let stops = p.placement || p.cut_line.is_some() || p.tack_down != TackDown::None || p.cover;
    !pieces.is_empty()
        && ((p.placement && p.placement_outside_mm != 0.0)
            || p.cut_line.is_some()
            || (p.frame_out && stops)
            || (p.cover && cover))
}

/// The rows (P25, ADR 0259), the parts and the travel (ADR 0261), and the
/// underlay (ADR 0258).
fn in_fill(p: &FillParams) -> bool {
    p.underlay_by_section
        || p.row_offsets.is_some()
        || p.row_random_percent != 0.0
        || p.row_ends != RowEnds::Square
        || p.pull_b_mm.is_some()
        || p.active_share().is_some()
        || (p.curve_profile && p.accordion.is_some() && p.needs_curve_profile())
        || p.jagged_b_mm.is_some_and(|b| b != p.jagged_mm)
        || p.hand_look.is_active(p.hand_mm)
        || p.pull_percent != 0.0
        || p.has_part_settings()
        || in_underlay(&p.underlay)
        || in_layout(p)
        || (p.even_density && p.pattern.has_even_density())
        || (!p.pattern.takes_stamps() && !p.sewn_stamps().is_empty())
        || matches!(&p.pattern, crate::FillPattern::ProgramSplit { pattern, .. } | crate::FillPattern::FlexiSplit { pattern, .. }
            if pattern.has_plain_fill())
        || matches!(&p.pattern, crate::FillPattern::Motif { more, .. } if !more.is_standard())
}

/// The layout of the pattern (P31, ADR 0320). The center of a radial and of
/// a circular fill is not new.
fn in_layout(p: &FillParams) -> bool {
    use crate::FillPattern::{Circular, Radial};
    let mut active = p.active_layout();
    if matches!(p.pattern, Radial { .. } | Circular { .. }) {
        active.center = None;
    }
    !active.is_standard()
}

/// The length of the stitches of a layer (P25, ADR 0258).
fn in_underlay(u: &Underlay) -> bool {
    let Underlay::Custom(layers) = u else { return false };
    layers.iter().any(|l| match l {
        UnderlayLayer::CenterWalk { stitch_mm }
        | UnderlayLayer::EdgeWalk { stitch_mm, .. }
        | UnderlayLayer::Tatami { stitch_mm, .. } => *stitch_mm != 0.0,
        UnderlayLayer::Zigzag { .. } => false,
    })
}
