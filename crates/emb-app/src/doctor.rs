//! Help > Sew-out Problem (P19 Part 1 Milestone 4, ADR 0382): the user tells
//! what the sew-out looks like, and the program looks for its causes in the
//! open design.
//!
//! - [`Problem`]: what a user sees, in their words.
//! - [`findings`]: the causes in the design, each with its objects. They come
//!   from the settings of the objects, the fabric, the plan and the checks of
//!   Design info (`info.rs`): nothing is tested two times.
//! - [`Fix`]: a correction of the settings, as one undo step. A locked or a
//!   hidden object does not change.
//! - [`Problem::elsewhere`]: the causes that no program can see (the needle,
//!   the backing, the tension).

use std::collections::HashMap;

use eframe::egui::{self, RichText};
use emb_geom::{BBox, Point};
use emb_model::{
    Design, DesignObject, Fabric, FabricChange, FillParams, FillPattern, ObjectId, ObjectKind, SatinParams, StitchKind,
    Underlay, UnderlayWeight,
};

use crate::app::AppState;
use crate::canvas_options::Check;
use crate::dock::FitScreen;
use crate::i18n::{fill, tr};
use crate::ribbon::Cmd;
use crate::workspace::units;

/// What the user sees on the fabric or at the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Problem {
    Pucker,
    Gaps,
    Outlines,
    ShowsThrough,
    Sinks,
    Narrow,
    Stiff,
    ThreadBreaks,
    Loops,
    Snags,
    Threads,
    Unravels,
    SmallText,
    Slow,
}

impl Problem {
    pub const ALL: [Problem; 14] = [
        Problem::Pucker,
        Problem::Gaps,
        Problem::Outlines,
        Problem::ShowsThrough,
        Problem::Sinks,
        Problem::Narrow,
        Problem::Stiff,
        Problem::ThreadBreaks,
        Problem::Loops,
        Problem::Snags,
        Problem::Threads,
        Problem::Unravels,
        Problem::SmallText,
        Problem::Slow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Problem::Pucker => tr("The fabric has waves or folds round the design"),
            Problem::Gaps => tr("There is a gap between a fill and its border"),
            Problem::Outlines => tr("The outlines are not in their place"),
            Problem::ShowsThrough => tr("The fabric shows between the stitches"),
            Problem::Sinks => tr("The stitches sink into the fabric"),
            Problem::Narrow => tr("Columns are too thin, or a circle is an oval"),
            Problem::Stiff => tr("The design is stiff, or needles break"),
            Problem::ThreadBreaks => tr("The top thread breaks"),
            Problem::Loops => tr("Loops, or the bobbin thread shows on top"),
            Problem::Snags => tr("Long stitches are loose and catch"),
            Problem::Threads => tr("Threads show between the parts"),
            Problem::Unravels => tr("The stitches come undone"),
            Problem::SmallText => tr("Small letters are not clear"),
            Problem::Slow => tr("It takes too long to sew"),
        }
    }

    /// The causes that are not in the design.
    pub fn elsewhere(self) -> &'static [&'static str] {
        match self {
            Problem::Pucker => &[
                "The backing is too light. Use a cut-away backing for fabric that stretches.",
                "The fabric was stretched in the hoop. Hoop it tight, but do not pull it.",
                "The tension of the top thread is too high.",
            ],
            Problem::Gaps => &[
                "The fabric moved in the hoop. Hoop it tight, with a backing that is larger than the hoop.",
                "The backing is too light for the number of stitches.",
            ],
            Problem::Outlines => &[
                "The fabric moved in the hoop. Hoop it tight, with a backing that is larger than the hoop.",
                "Something stopped the frame: a part of the garment under it, or the wall behind the machine.",
                "The machine sews too fast for a large frame. Make it slower.",
            ],
            Problem::ShowsThrough => &[
                "The thread is thinner than the usual 40 weight. Make the density higher for it.",
                "The color of the thread is far from the color of the fabric. An underlay or a thread near the color of the fabric helps.",
            ],
            Problem::Sinks => {
                &["No topping on the fabric. Put a water-soluble film on top of towels, fleece and knits."]
            }
            Problem::Narrow => &[
                "The backing is too light, so the stitches pull the fabric together.",
                "The tension of the top thread is too high.",
            ],
            Problem::Stiff => &[
                "The needle is too thin or has a bent tip. Use a new needle that fits the fabric.",
                "Too many layers of backing.",
            ],
            Problem::ThreadBreaks => &[
                "The needle is old, or its eye is too small for the thread. Put a new needle in.",
                "The thread is not in all its guides, or it catches on the spool.",
                "The tension of the top thread is too high.",
                "Old or dry thread breaks easily. Try another spool.",
            ],
            Problem::Loops => &[
                "The thread is not between the tension disks. Lift the presser foot and thread the machine again.",
                "The bobbin is in the wrong way, or lint is under its spring.",
                "The tension is wrong. On the back of a satin column, the bobbin thread is the middle third.",
            ],
            Problem::Snags => &["The tension of the top thread is too low."],
            Problem::Threads => &[
                "The machine does not trim, or its trimmer is off. Cut the threads by hand after the sew-out.",
                "Some machines trim only after a number of jumps. Look at the settings of the machine.",
            ],
            Problem::Unravels => &[
                "The thread was cut too near to the fabric.",
                "The machine cuts before the lock stitches are complete.",
            ],
            Problem::SmallText => &[
                "The needle and the thread are too thick. For letters under 5 mm use a 60 weight thread and a 65/9 needle.",
                "The fabric has pile or a coarse knit. Use a topping.",
            ],
            Problem::Slow => &["The speed of the machine is set low, or the machine slows down at long stitches."],
        }
    }
}

/// A correction of a cause.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fix {
    /// The spacing that suits the fabric.
    Spacing,
    /// The underlay that suits the fabric.
    Underlay,
    /// No lighter pull compensation than the one of the fabric.
    Pull,
    /// This much more pull compensation, mm.
    MorePull(f64),
    /// Satin stitches split at the standard length.
    Split,
    /// A light underlay (small letters).
    LightUnderlay,
    /// Lock stitches at the start and the end.
    Locks,
    /// Trims at gaps longer than this, mm.
    TrimGap(f64),
    /// The outline sews just after this object.
    After(ObjectId),
}

impl Fix {
    pub fn label(self) -> String {
        match self {
            Fix::Spacing => tr("Use the normal density").into(),
            Fix::Underlay => tr("Use the underlay of the fabric").into(),
            Fix::Pull => tr("Use the pull compensation of the fabric").into(),
            Fix::MorePull(v) => fill("Add {} of pull compensation", &[&units().fmt_dec(v, 1)]),
            Fix::Split => fill(
                "Split them at {}",
                &[&units().fmt_dec(emb_model::object::SATIN_SPLIT_MM, 0)],
            ),
            Fix::LightUnderlay => tr("Use a light underlay").into(),
            Fix::Locks => tr("Add lock stitches").into(),
            Fix::TrimGap(v) => fill("Trim at gaps over {}", &[&units().fmt_dec(v, 0)]),
            Fix::After(_) => tr("Sew it just after the fill").into(),
        }
    }
}

/// A cause in the design.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub text: String,
    pub objects: Vec<ObjectId>,
    /// Where to look, if no object has the cause (canvas coordinates).
    pub at: Option<Point>,
    pub fix: Option<Fix>,
    /// The command that helps, if the program cannot correct it alone.
    pub go: Option<Cmd>,
}

fn found(text: String, objects: Vec<ObjectId>) -> Finding {
    Finding {
        text,
        objects,
        at: None,
        fix: None,
        go: None,
    }
}

impl Finding {
    fn fix(mut self, fix: Fix) -> Finding {
        self.fix = Some(fix);
        self
    }

    fn go(mut self, cmd: Cmd) -> Finding {
        self.go = Some(cmd);
        self
    }
}

/// The stitches between a fill and its outline that let the fabric move.
const FAR_STITCHES: usize = 2500;
/// A stitch longer than this is loose on the fabric, mm.
const LOOSE_MM: f64 = 8.0;
/// Letters lower than this need a light underlay, mm.
const SMALL_LETTERS_MM: f64 = 6.0;
/// The most pull compensation that the corrections give, mm.
const MOST_PULL_MM: f64 = 0.8;
/// The step of [`Fix::MorePull`].
const PULL_STEP_MM: f64 = 0.1;

/// The usual settings on the fabric of the design.
struct Normal {
    fabric: Fabric,
    satin: SatinParams,
    fill: FillParams,
}

impl Normal {
    fn of(fabric: Fabric) -> Normal {
        let change = FabricChange::new(&Fabric::base(), &fabric);
        let (mut satin, mut fill) = (SatinParams::default(), FillParams::default());
        change.satin(&mut satin);
        change.fill(&mut fill);
        Normal { fabric, satin, fill }
    }
}

/// The parts of a text that sew: columns, and fills. (A text has the settings
/// of both, but most fonts have no fills.)
fn sews(l: &emb_model::Lettering) -> (bool, bool) {
    let any = |f: fn(&ObjectKind) -> bool| l.parts().any(f);
    (
        any(|p| matches!(p, ObjectKind::Satin { .. })),
        any(|p| matches!(p, ObjectKind::Fill { .. })),
    )
}

/// The settings of an object that the checks read: of its columns and of
/// its fills, if it has them.
fn params(kind: &ObjectKind) -> (Option<&SatinParams>, Option<&FillParams>) {
    match kind {
        ObjectKind::Satin { params, .. } => (Some(params), None),
        ObjectKind::Fill { params, .. } => (None, Some(params)),
        ObjectKind::Applique { params, .. } => (Some(&params.cover_satin), None),
        ObjectKind::Lettering(l) => {
            let (satin, fill) = sews(l);
            (satin.then_some(&l.satin), fill.then_some(&l.fill))
        }
        _ => (None, None),
    }
}

fn params_mut(kind: &mut ObjectKind) -> (Option<&mut SatinParams>, Option<&mut FillParams>) {
    match kind {
        ObjectKind::Satin { params, .. } => (Some(params), None),
        ObjectKind::Fill { params, .. } => (None, Some(params)),
        ObjectKind::Applique { params, .. } => (Some(&mut params.cover_satin), None),
        ObjectKind::Lettering(l) => {
            let (satin, fill) = sews(l);
            (satin.then_some(&mut l.satin), fill.then_some(&mut l.fill))
        }
        _ => (None, None),
    }
}

/// A column whose thread covers the fabric: its spacing is a density.
fn solid_satin(p: &SatinParams) -> bool {
    p.pattern.has_satin_top() && !p.puff && p.accordion.is_none() && p.share.is_none() && p.repeats <= 1
}

/// A fill whose rows cover the fabric.
fn solid_fill(p: &FillParams) -> bool {
    p.pattern.has_rows()
        && !matches!(p.pattern, FillPattern::Gradient { .. })
        && p.accordion.is_none()
        && p.share.is_none()
}

/// How strong an underlay is: 0 (none) to 3. `None`: the layers are the
/// choice of the user.
fn strength(u: &Underlay) -> Option<u8> {
    match u {
        Underlay::None => Some(0),
        Underlay::Light => Some(1),
        Underlay::Auto => Some(2),
        Underlay::Heavy | Underlay::Double => Some(3),
        Underlay::Lace | Underlay::Custom(_) => None,
    }
}

/// The spacing `now` is much less than the `normal` one.
fn dense(now: f64, normal: f64) -> bool {
    now < 0.75 * normal
}

/// The spacing `now` is clearly more than the `normal` one.
fn open(now: f64, normal: f64) -> bool {
    now > 1.2 * normal
}

/// Letters that sew well with a light underlay or with none: more of it
/// makes them thick.
fn small_letters(kind: &ObjectKind) -> bool {
    matches!(kind, ObjectKind::Lettering(l) if l.height_mm < SMALL_LETTERS_MM)
}

/// The objects whose settings are `bad`.
fn objects_with(
    d: &Design,
    bad: impl Fn(&DesignObject, Option<&SatinParams>, Option<&FillParams>) -> bool,
) -> Vec<ObjectId> {
    d.objects()
        .iter()
        .filter(|o| {
            let (s, f) = params(&o.kind);
            bad(o, s, f)
        })
        .map(|o| o.id)
        .collect()
}

fn too_dense(d: &Design, n: &Normal) -> Option<Finding> {
    let ids = objects_with(d, |_, s, f| {
        s.is_some_and(|p| solid_satin(p) && dense(p.spacing_mm, n.satin.spacing_mm))
            || f.is_some_and(|p| solid_fill(p) && dense(p.spacing_mm, n.fill.spacing_mm))
    });
    let normal = units().fmt_dec(n.fill.spacing_mm, 2);
    (!ids.is_empty()).then(|| {
        found(
            some(
                ids.len(),
                tr("1 object is too dense: the normal distance is {}."),
                tr("{} objects are too dense: the normal distance is {}."),
                &normal,
            ),
            ids,
        )
        .fix(Fix::Spacing)
    })
}

fn too_open(d: &Design, n: &Normal) -> Option<Finding> {
    let ids = objects_with(d, |_, s, f| {
        s.is_some_and(|p| solid_satin(p) && open(p.spacing_mm, n.satin.spacing_mm))
            || f.is_some_and(|p| solid_fill(p) && open(p.spacing_mm, n.fill.spacing_mm))
    });
    let normal = units().fmt_dec(n.fill.spacing_mm, 2);
    (!ids.is_empty()).then(|| {
        found(
            some(
                ids.len(),
                tr("1 object is open: the normal distance is {}."),
                tr("{} objects are open: the normal distance is {}."),
                &normal,
            ),
            ids,
        )
        .fix(Fix::Spacing)
    })
}

/// `one` for one object, else `many` with the number, and `value` in both.
fn some(n: usize, one: &'static str, many: &'static str, value: &str) -> String {
    if n == 1 {
        fill(one, &[&value])
    } else {
        fill(many, &[&n, &value])
    }
}

/// Objects with less underlay than the fabric needs (`more` false: with
/// more).
fn underlay(d: &Design, n: &Normal, more: bool) -> Option<Finding> {
    let want = strength(&n.fabric.underlay.underlay())?;
    let off = |u: &Underlay| strength(u).is_some_and(|s| if more { s > want } else { s < want });
    let ids = objects_with(d, |o, s, f| {
        (more || !small_letters(&o.kind))
            && (s.is_some_and(|p| p.pattern.has_satin_top() && !p.puff && off(&p.underlay))
                || f.is_some_and(|p| solid_fill(p) && off(&p.underlay)))
    });
    let text = if more {
        crate::kit::count(
            ids.len(),
            "1 object has a heavier underlay than the fabric needs.",
            "{} objects have a heavier underlay than the fabric needs.",
        )
    } else {
        crate::kit::count(
            ids.len(),
            "1 object has less underlay than the fabric needs.",
            "{} objects have less underlay than the fabric needs.",
        )
    };
    (!ids.is_empty()).then(|| found(text, ids).fix(Fix::Underlay))
}

fn low_pull(d: &Design, n: &Normal) -> Option<Finding> {
    let ids = objects_with(d, |_, s, f| {
        s.is_some_and(|p| {
            // (A percent of the width is pull compensation too.)
            p.pattern.has_satin_top()
                && p.pull_percent <= 0.0
                && p.pull_compensation_mm < n.satin.pull_compensation_mm - 0.01
        }) || f.is_some_and(|p| solid_fill(p) && p.pull_compensation_mm < n.fill.pull_compensation_mm - 0.01)
    });
    (!ids.is_empty()).then(|| {
        found(
            crate::kit::count(
                ids.len(),
                "1 object has less pull compensation than the fabric needs.",
                "{} objects have less pull compensation than the fabric needs.",
            ),
            ids,
        )
        .fix(Fix::Pull)
    })
}

/// The sew-out shows that the stitches pull in: all solid objects can get
/// more.
fn more_pull(d: &Design, fills_only: bool) -> Option<Finding> {
    let ids = objects_with(d, |_, s, f| {
        (!fills_only && s.is_some_and(|p| p.pattern.has_satin_top() && p.pull_compensation_mm < MOST_PULL_MM - 0.01))
            || f.is_some_and(|p| solid_fill(p) && p.pull_compensation_mm < MOST_PULL_MM - 0.01)
    });
    (!ids.is_empty()).then(|| {
        found(
            crate::kit::count(
                ids.len(),
                "The stitches pull the fabric in: 1 object can be a little wider.",
                "The stitches pull the fabric in: {} objects can be a little wider.",
            ),
            ids,
        )
        .fix(Fix::MorePull(PULL_STEP_MM))
    })
}

fn no_fabric(d: &Design) -> Option<Finding> {
    // (The stitches of a machine file do not follow the fabric.)
    let follows = |o: &std::sync::Arc<DesignObject>| params(&o.kind) != (None, None);
    (d.fabric.is_none() && d.objects().iter().any(follows)).then(|| {
        found(
            tr("The design has no fabric: its density, underlay and pull are for cotton.").into(),
            Vec::new(),
        )
        .go(Cmd::Fabric)
    })
}

fn no_laydown(d: &Design, n: &Normal) -> Option<Finding> {
    let laydown = |o: &DesignObject| matches!(&o.kind, ObjectKind::Fill { params, .. } if matches!(params.pattern, FillPattern::Laydown { .. }));
    (n.fabric.underlay == UnderlayWeight::Heavy && !d.objects().iter().any(|o| laydown(o))).then(|| {
        found(
            tr("The fabric has pile, and the design has no laydown to hold it down.").into(),
            Vec::new(),
        )
        .go(Cmd::Laydown)
    })
}

/// A line or a column that goes round a fill and sews long after it.
fn far_outlines(d: &Design, stitches: &HashMap<ObjectId, usize>) -> Vec<Finding> {
    let boxes: Vec<Option<BBox>> = d.objects().iter().map(|o| d.bbox_of(&[o.id])).collect();
    let line = |k: &ObjectKind| matches!(k, ObjectKind::Running { .. } | ObjectKind::Satin { .. });
    let mut out = Vec::new();
    for (j, outline) in d.objects().iter().enumerate().filter(|(_, o)| line(&o.kind)) {
        let Some(b) = boxes[j] else { continue };
        // The last fill under the outline with its size.
        let near = |a: f64, b: f64| (a - b).abs() <= 6.0_f64.min(0.25 * a.max(b)).max(1.5);
        let same = |f: BBox| {
            f.center().distance(b.center()) < 3.0 && near(f.width(), b.width()) && near(f.height(), b.height())
        };
        let host = (0..j)
            .rev()
            .find(|&i| matches!(d.objects()[i].kind, ObjectKind::Fill { .. }) && boxes[i].is_some_and(same));
        let Some(i) = host else { continue };
        let between = &d.objects()[i + 1..j];
        let n: usize = between.iter().filter_map(|o| stitches.get(&o.id)).sum();
        if n < FAR_STITCHES {
            continue;
        }
        let f = found(
            fill(
                "An outline sews {} stitches after its fill: the fabric can move before it.",
                &[&n],
            ),
            vec![outline.id],
        );
        // It can go nearer only if nothing between them is under it, and no
        // group comes apart.
        let free = outline.group.is_none()
            && boxes[i + 1..j].iter().flatten().all(|o| !o.intersects(&b))
            && d.objects()[i].group.is_none();
        out.push(if free { f.fix(Fix::After(d.objects()[i].id)) } else { f });
    }
    out
}

/// With trims at gaps over `near` mm, the design has more trims than it has
/// now: a thread goes across such a gap. (The plan is made again: only it knows
/// which ways a trim can take. The trim distance does not change the stitches
/// of a machine file.)
fn has_open_gap(d: &Design, plan: &emb_stitch::StitchPlan, options: &emb_stitch::PlanOptions, near: f64) -> bool {
    let trims = |p: &emb_stitch::StitchPlan| p.stitches.records.iter().filter(|r| r.kind == StitchKind::Trim).count();
    let mut closer = d.clone();
    closer.trim_gap_mm = Some(near);
    let made = emb_stitch::build_plan(&closer, options, &mut Default::default());
    trims(&made) > trims(plan)
}

/// The causes of `problem` in the open design.
pub fn findings(st: &mut AppState, problem: Problem) -> Vec<Finding> {
    let info = st.design_info();
    let plan = st.shown_plan().plan.clone();
    let n = Normal::of(st.fabrics.of(st.doc.design()));
    let d = st.doc.design();
    // (The trim distance of the design, if it has one.)
    let options = st.plan_options().for_design(d);
    let trim_mm = options.trim_mm;
    let mut stitches: HashMap<ObjectId, usize> = HashMap::new();
    let mut loose: Vec<ObjectId> = Vec::new();
    for s in &plan.spans {
        let r = &plan.stitches.records[s.records.clone()];
        *stitches.entry(s.object).or_default() += r.iter().filter(|r| r.kind == StitchKind::Stitch).count();
        let long = |w: &[emb_model::StitchRecord]| {
            w.iter().all(|r| r.kind == StitchKind::Stitch) && w[0].pos.distance(w[1].pos) > LOOSE_MM
        };
        if !loose.contains(&s.object) && r.windows(2).any(long) {
            loose.push(s.object);
        }
    }
    // The checks of Design info, also the ones that are switched off.
    let of_check = |check: Check| {
        info.issues
            .iter()
            .chain(&info.quiet)
            .filter(move |i| i.check == Some(check))
            .map(|i| Finding {
                at: i.at,
                ..found(i.text.clone(), i.object.into_iter().collect())
            })
            .collect::<Vec<_>>()
    };
    // Fix Stitches is for the stitches of a machine file only.
    let has_stitch_objects = d
        .objects()
        .iter()
        .any(|o| matches!(o.kind, ObjectKind::Stitches { .. }));
    let with = |mut v: Vec<Finding>, go: Cmd| {
        if has_stitch_objects {
            v.iter_mut().for_each(|f| f.go = Some(go));
        }
        v
    };
    let mut out: Vec<Finding> = Vec::new();
    match problem {
        Problem::Pucker => {
            out.extend(no_fabric(d));
            out.extend(too_dense(d, &n));
            out.extend(underlay(d, &n, true));
            out.extend(of_check(Check::BuildUp));
        }
        Problem::Gaps => {
            out.extend(no_fabric(d));
            out.extend(low_pull(d, &n));
            out.extend(more_pull(d, true));
            out.extend(underlay(d, &n, false));
            out.extend(far_outlines(d, &stitches));
        }
        Problem::Outlines => {
            out.extend(far_outlines(d, &stitches));
            out.extend(underlay(d, &n, false));
            out.extend(too_dense(d, &n));
            out.extend(low_pull(d, &n));
        }
        Problem::ShowsThrough => {
            out.extend(too_open(d, &n));
            out.extend(underlay(d, &n, false));
            out.extend(no_fabric(d));
        }
        Problem::Sinks => {
            out.extend(no_fabric(d));
            out.extend(no_laydown(d, &n));
            out.extend(underlay(d, &n, false));
            out.extend(too_open(d, &n));
        }
        Problem::Narrow => {
            out.extend(no_fabric(d));
            out.extend(low_pull(d, &n));
            out.extend(more_pull(d, false));
            out.extend(underlay(d, &n, false));
        }
        Problem::Stiff => {
            out.extend(too_dense(d, &n));
            out.extend(of_check(Check::BuildUp));
            out.extend(underlay(d, &n, true));
        }
        Problem::ThreadBreaks => {
            out.extend(with(of_check(Check::ShortStitches), Cmd::FixStitches));
            out.extend(too_dense(d, &n));
            out.extend(of_check(Check::BuildUp));
        }
        Problem::Loops => {
            out.extend(of_check(Check::ShortStitches));
            out.extend(too_dense(d, &n));
        }
        Problem::Snags => {
            if !loose.is_empty() {
                let split = |id: &ObjectId| {
                    let of = d.object(*id).map(|o| params(&o.kind).0);
                    matches!(of, Some(Some(p)) if !p.puff && (p.auto_jump || p.split_mm > emb_model::object::SATIN_SPLIT_MM))
                };
                let text = some(
                    loose.len(),
                    tr("1 object has stitches longer than {}."),
                    tr("{} objects have stitches longer than {}."),
                    &units().fmt_dec(LOOSE_MM, 0),
                );
                let all = loose.iter().all(split);
                let f = found(text, loose);
                out.push(if all { f.fix(Fix::Split) } else { f });
            }
            out.extend(with(of_check(Check::LongStitches), Cmd::FixStitches));
        }
        Problem::Threads => {
            const NEAR_MM: f64 = 2.0;
            if trim_mm > NEAR_MM + 0.1 && has_open_gap(d, &plan, &options, NEAR_MM) {
                let text = fill(
                    "Gaps up to {} have no trim: a thread goes across them.",
                    &[&units().fmt_dec(trim_mm, 1)],
                );
                out.push(found(text, Vec::new()).fix(Fix::TrimGap(NEAR_MM)));
            }
            out.extend(of_check(Check::Travel));
            out.extend(with(of_check(Check::LongJumps), Cmd::FixStitches));
        }
        Problem::Unravels => {
            let ids: Vec<ObjectId> = d
                .objects()
                .iter()
                .filter(|o| {
                    let f = &o.functions;
                    !matches!(o.kind, ObjectKind::Stitches { .. }) && o.kind.sews() && !(f.tie_in && f.tie_off)
                })
                .map(|o| o.id)
                .collect();
            if !ids.is_empty() {
                let text = crate::kit::count(
                    ids.len(),
                    "1 object has no lock stitches at its start or end.",
                    "{} objects have no lock stitches at their start or end.",
                );
                out.push(found(text, ids).fix(Fix::Locks));
            }
            out.extend(with(of_check(Check::Locks), Cmd::FixStitches));
            out.extend(of_check(Check::ShortPieces));
        }
        Problem::SmallText => {
            out.extend(of_check(Check::LetterSize));
            let small = |o: &DesignObject| match &o.kind {
                ObjectKind::Lettering(l) => {
                    l.height_mm < SMALL_LETTERS_MM && strength(&l.satin.underlay).is_some_and(|s| s > 1)
                }
                _ => false,
            };
            let ids: Vec<ObjectId> = d.objects().iter().filter(|o| small(o)).map(|o| o.id).collect();
            if !ids.is_empty() {
                let text = tr("The underlay is too heavy for letters this small.").into();
                out.push(found(text, ids).fix(Fix::LightUnderlay));
            }
            out.extend(too_dense(d, &n));
        }
        Problem::Slow => {
            let changes = d.avoidable_color_changes();
            if changes > 0 {
                let text = fill("{} color changes are not necessary.", &[&changes]);
                out.push(found(text, Vec::new()).go(Cmd::QuickerToSew));
            }
            if info.trims > 20 {
                let text = fill("The design has {} trims.", &[&info.trims]);
                out.push(found(text, Vec::new()).go(Cmd::QuickerToSew));
            }
            out.extend(of_check(Check::ManyTrims));
            out.extend(too_dense(d, &n));
        }
    }
    out
}

/// Puts `fix` on the objects `ids`. Returns `true` if something changed.
fn apply(d: &mut Design, fix: Fix, ids: &[ObjectId], n: &Normal) -> bool {
    match fix {
        Fix::TrimGap(v) => {
            let changed = d.trim_gap_mm != Some(v);
            d.trim_gap_mm = Some(v);
            return changed;
        }
        Fix::After(host) => {
            let at = |d: &Design, id: ObjectId| d.objects().iter().position(|o| o.id == id);
            let next = at(d, host).and_then(|i| d.objects().get(i + 1)).map(|o| o.id);
            return next.is_some_and(|b| !ids.contains(&b)) && d.move_objects_before(ids, next);
        }
        _ => {}
    }
    let normal = n.fabric.underlay.underlay();
    let mut changed = false;
    for id in ids {
        let Some(o) = d.object_mut(*id) else { continue };
        let before = o.clone();
        if fix == Fix::Locks {
            o.functions.tie_in = true;
            o.functions.tie_off = true;
            changed |= !o.same_content(&before);
            continue;
        }
        let (satin, fill) = params_mut(&mut o.kind);
        if let Some(p) = satin {
            match fix {
                Fix::Spacing
                    if solid_satin(p)
                        && (dense(p.spacing_mm, n.satin.spacing_mm) || open(p.spacing_mm, n.satin.spacing_mm)) =>
                {
                    p.spacing_mm = n.satin.spacing_mm;
                }
                Fix::Underlay if strength(&p.underlay).is_some() => p.underlay = normal.clone(),
                Fix::LightUnderlay => p.underlay = Underlay::Light,
                Fix::Pull => p.pull_compensation_mm = p.pull_compensation_mm.max(n.satin.pull_compensation_mm),
                Fix::MorePull(v) => add_pull(&mut p.pull_compensation_mm, &mut p.pull_b_mm, v),
                Fix::Split => {
                    p.auto_jump = false;
                    p.split_mm = p.split_mm.min(emb_model::object::SATIN_SPLIT_MM);
                }
                _ => {}
            }
        }
        if let Some(p) = fill {
            match fix {
                Fix::Spacing
                    if solid_fill(p)
                        && (dense(p.spacing_mm, n.fill.spacing_mm) || open(p.spacing_mm, n.fill.spacing_mm)) =>
                {
                    p.spacing_mm = n.fill.spacing_mm;
                }
                Fix::Underlay if strength(&p.underlay).is_some() => p.underlay = normal.clone(),
                Fix::LightUnderlay => p.underlay = Underlay::Light,
                Fix::Pull => p.pull_compensation_mm = p.pull_compensation_mm.max(n.fill.pull_compensation_mm),
                Fix::MorePull(v) => add_pull(&mut p.pull_compensation_mm, &mut p.pull_b_mm, v),
                _ => {}
            }
        }
        if let ObjectKind::Lettering(l) = &mut o.kind {
            l.apply_params();
        }
        changed |= !o.same_content(&before);
    }
    changed
}

/// Adds `v` to the pull of both sides, to [`MOST_PULL_MM`] at most (a side
/// that has more keeps it).
fn add_pull(a: &mut f64, b: &mut Option<f64>, v: f64) {
    for side in std::iter::once(a).chain(b.as_mut()) {
        // (To 0.01 mm: 0.2 + 0.1 is not 0.30000000000000004 in the field.)
        *side = side.max(((*side + v).min(MOST_PULL_MM) * 100.0).round() / 100.0);
    }
}

/// The window: the problem that shows, and the list of the causes with the
/// state of the design that it is of.
#[derive(Debug, Clone, Default)]
pub struct Doctor {
    pub open: bool,
    pub problem: Option<Problem>,
    list: Option<Listed>,
    /// The corrections that were made on this page, with the design that
    /// they changed (`AppState::doc_id`) and its number of undo steps after
    /// them.
    done: Vec<(u64, usize, String)>,
}

#[derive(Debug, Clone)]
struct Listed {
    doc: u64,
    state: u64,
    problem: Problem,
    findings: Vec<Finding>,
}

impl Doctor {
    /// The corrections of this page in the design `doc` with `steps` undo
    /// steps: not the ones that Undo took back.
    fn done_in(&self, doc: u64, steps: usize) -> Vec<String> {
        let of_it = self.done.iter().filter(|(d, at, _)| *d == doc && *at <= steps);
        of_it.map(|(.., label)| label.clone()).collect()
    }
}

impl AppState {
    pub fn open_doctor(&mut self) {
        self.doctor = Doctor {
            open: true,
            ..Default::default()
        };
    }

    /// Corrects a cause as one undo step. The locked and the hidden objects
    /// stay, with a message.
    pub fn doctor_fix(&mut self, f: &Finding) {
        let Some(fix) = f.fix else { return };
        let d = self.doc.design();
        let free = |id: &ObjectId| d.object(*id).is_some_and(|o| !o.locked && self.view_filter.shows(o));
        let ids: Vec<ObjectId> = f.objects.iter().copied().filter(|id| free(id)).collect();
        let kept = f.objects.len() - ids.len();
        let n = Normal::of(self.fabrics.of(d));
        let mut trial = d.clone();
        let changed = (ids.is_empty() == f.objects.is_empty()) && apply(&mut trial, fix, &ids, &n);
        if changed {
            self.doc.edit(tr("Sew-out Problem"), |d| {
                apply(d, fix, &ids, &n);
            });
            let steps = self.doc.undo_len();
            // (What Undo took back does not come back with this step.)
            self.doctor.done.retain(|(d, at, _)| *d != self.doc_id || *at < steps);
            self.doctor.done.push((self.doc_id, steps, fix.label()));
        }
        self.message = match (changed, kept) {
            (true, 0) => tr("The design is corrected. Undo takes it back.").into(),
            (true, k) => crate::kit::count(
                k,
                "Corrected, but 1 locked or hidden object stays as it is.",
                "Corrected, but {} locked or hidden objects stay as they are.",
            ),
            (false, 0) => tr("Nothing changed.").into(),
            (false, _) => tr("The objects are locked or hidden. Unlock or show them first.").into(),
        };
    }

    /// Selects the objects of a cause and shows them.
    fn doctor_show(&mut self, f: &Finding) {
        if !f.objects.is_empty() {
            self.selection.set_all(f.objects.iter().copied());
            self.zoom_to_selection();
        } else if let Some(p) = f.at {
            self.zoom_to = Some(BBox::from_center_size(p, 30.0, 30.0));
        }
    }

    /// The causes for the page that shows: made again when the design
    /// changes. `None` while its stitches are made.
    fn doctor_list(&mut self, problem: Problem) -> Option<Vec<Finding>> {
        let (doc, state) = (self.doc_id, self.doc.state_id());
        let fresh = |l: &Listed| (l.doc, l.state, l.problem) == (doc, state, problem);
        if !self.doctor.list.as_ref().is_some_and(fresh) {
            if self.shown_plan().state != state {
                return None;
            }
            let findings = findings(self, problem);
            self.doctor.list = Some(Listed {
                doc,
                state,
                problem,
                findings,
            });
        }
        self.doctor.list.as_ref().map(|l| l.findings.clone())
    }
}

/// The most causes of a page: a design with many places of build-up has a
/// long list in Design info.
const MOST: usize = 12;

/// The Sew-out Problem window (Help > Sew-out Problem).
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.doctor.open {
        return;
    }
    let mut open = true;
    let mut choose = None;
    let mut act: Option<(Finding, Act)> = None;
    let mut help = false;
    let empty = st.doc.design().objects().is_empty();
    let problem = st.doctor.problem;
    let list = problem.filter(|_| !empty).map(|p| st.doctor_list(p));
    let done = st.doctor.done_in(st.doc_id, st.doc.undo_len());
    crate::kit::Window::new(tr("Sew-out Problem"))
        .id(egui::Id::new("Sew-out Problem"))
        .open(&mut open)
        .default_size([460.0, 480.0])
        .resizable(true)
        .fit_screen(ctx)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                let Some(problem) = problem else {
                    ui.label(tr(
                        "What is wrong with the sew-out? The program looks for the cause in the open design.",
                    ));
                    ui.add_space(4.0);
                    for p in Problem::ALL {
                        let w = ui.available_width();
                        let b = egui::Button::new(p.label()).wrap().min_size(egui::vec2(w, 28.0));
                        let left = egui::Layout::top_down(egui::Align::Min).with_cross_justify(true);
                        if ui.with_layout(left, |ui| ui.add(b)).inner.clicked() {
                            choose = Some(Some(p));
                        }
                    }
                    return;
                };
                if ui.button(tr("← All Problems")).clicked() {
                    choose = Some(None);
                }
                ui.label(RichText::new(problem.label()).size(16.0).strong());
                for d in &done {
                    ui.weak(format!("✔ {d}"));
                }
                ui.add_space(4.0);
                ui.strong(tr("In the design"));
                match &list {
                    None => {
                        ui.label(tr(
                            "Open the design that you sewed: the program then looks for the cause in it.",
                        ));
                    }
                    Some(None) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(tr("The program looks at the design …"));
                        });
                    }
                    Some(Some(l)) if l.is_empty() => {
                        ui.label(tr("No cause in the design. See the causes below."));
                    }
                    Some(Some(l)) => {
                        for f in l.iter().take(MOST) {
                            ui.group(|ui| {
                                ui.set_width(ui.available_width());
                                ui.add(egui::Label::new(&f.text).wrap());
                                crate::kit::row(ui, |ui| {
                                    if let Some(fix) = f.fix
                                        && ui.button(fix.label()).clicked()
                                    {
                                        act = Some((f.clone(), Act::Fix));
                                    }
                                    if let Some(cmd) = f.go
                                        && ui.button(cmd.button_text()).on_hover_text(cmd.meta().2).clicked()
                                    {
                                        act = Some((f.clone(), Act::Go(cmd)));
                                    }
                                    if (!f.objects.is_empty() || f.at.is_some())
                                        && ui
                                            .button(tr("Show"))
                                            .on_hover_text(tr("Select the objects and move the view to them"))
                                            .clicked()
                                    {
                                        act = Some((f.clone(), Act::Show));
                                    }
                                });
                            });
                        }
                        if l.len() > MOST {
                            ui.weak(fill("And {} more: see Design info.", &[&(l.len() - MOST)]));
                        }
                    }
                }
                ui.add_space(6.0);
                ui.strong(tr("Not in the design"));
                for t in problem.elsewhere() {
                    ui.horizontal_top(|ui| {
                        ui.label("•");
                        ui.add(egui::Label::new(tr(t)).wrap());
                    });
                }
                ui.add_space(4.0);
                if ui.link(tr("More in the help: Questions and problems")).clicked() {
                    help = true;
                }
            });
        });
    if let Some(p) = choose {
        st.doctor.problem = p;
        st.doctor.done.clear();
    }
    if help {
        st.open_help("troubleshooting", None);
    }
    match act {
        Some((f, Act::Fix)) => st.doctor_fix(&f),
        Some((f, Act::Show)) => st.doctor_show(&f),
        Some((_, Act::Go(cmd))) => {
            let s = crate::ribbon::SelInfo::of(st);
            match st.why_not(cmd, &s) {
                None => st.run(cmd, ctx),
                Some(why) => st.message = why.into(),
            }
        }
        None => {}
    }
    if !open {
        st.doctor.open = false;
    }
}

#[derive(Clone, Copy)]
enum Act {
    Fix,
    Show,
    Go(Cmd),
}

/// The texts of the window that are in tables (`tr` shows them): for the
/// list of the texts to translate.
#[cfg(test)]
pub fn texts() -> impl Iterator<Item = &'static str> {
    Problem::ALL.into_iter().flat_map(|p| p.elsewhere().iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;
    use emb_geom::Path;
    use emb_model::{RunningParams, SatinGeometry};

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
        Path::rect(BBox::from_center_size(Point::new(x, y), w, h))
    }

    fn area(d: &mut Design, x: f64, w: f64, set: impl FnOnce(&mut FillParams)) -> ObjectId {
        let t = d.add_thread("Red", emb_model::Rgb(200, 30, 30));
        let mut params = FillParams::default();
        set(&mut params);
        let kind = ObjectKind::Fill {
            outer: rect(x, 0.0, w, w),
            holes: Vec::new(),
            params,
        };
        d.add_object(t, kind)
    }

    fn harness(d: Design) -> Harness {
        let mut h = Harness::new();
        h.st.doc = emb_model::Document::new(d);
        h
    }

    fn with_fix(h: &mut Harness, p: Problem, fix: Fix) -> Option<Finding> {
        findings(&mut h.st, p).into_iter().find(|f| f.fix == Some(fix))
    }

    /// A fill that is too dense is the cause of waves in the fabric; the
    /// correction is one undo step, and then the cause is gone.
    #[test]
    fn a_dense_fill_is_found_and_corrected() {
        let mut d = Design::new("t");
        d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("knit"), false);
        let dense = area(&mut d, 0.0, 20.0, |p| p.spacing_mm = 0.2);
        let good = area(&mut d, 40.0, 20.0, |_| {});
        let mut h = harness(d);
        let f = with_fix(&mut h, Problem::Pucker, Fix::Spacing).unwrap();
        assert_eq!(f.objects, [dense]);
        let steps = h.st.doc.undo_len();
        h.st.doctor_fix(&f);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        let normal = Normal::of(h.st.fabrics.of(h.st.doc.design()));
        let spacing = |h: &Harness, id| match &h.st.doc.design().object(id).unwrap().kind {
            ObjectKind::Fill { params, .. } => params.spacing_mm,
            _ => unreachable!(),
        };
        assert_eq!(spacing(&h, dense), normal.fill.spacing_mm);
        assert_eq!(spacing(&h, good), 0.4);
        assert_eq!(with_fix(&mut h, Problem::Pucker, Fix::Spacing), None);
        h.st.doc.undo();
        assert_eq!(spacing(&h, dense), 0.2);
        // Another tab has no corrections of this design.
        let done = |h: &Harness| h.st.doctor.done_in(h.st.doc_id, h.st.doc.undo_len()).len();
        assert_eq!(done(&h), 0, "undone");
        h.st.doc.redo();
        assert_eq!(done(&h), 1);
        h.st.new_design();
        assert_eq!(done(&h), 0);
    }

    /// A locked object stays, and a correction that changes nothing makes no
    /// undo step.
    #[test]
    fn a_locked_object_stays() {
        let mut d = Design::new("t");
        let a = area(&mut d, 0.0, 20.0, |p| p.spacing_mm = 0.2);
        d.object_mut(a).unwrap().locked = true;
        let mut h = harness(d);
        let f = with_fix(&mut h, Problem::Stiff, Fix::Spacing).unwrap();
        let steps = h.st.doc.undo_len();
        h.st.doctor_fix(&f);
        assert_eq!(h.st.doc.undo_len(), steps);
        assert!(h.st.message.contains("locked"), "{}", h.st.message);
    }

    /// An outline that sews long after its fill goes to just after it, but
    /// not past an object that is under it.
    #[test]
    fn a_late_outline_moves_to_its_fill() {
        for over in [false, true] {
            let mut d = Design::new("t");
            let host = area(&mut d, 0.0, 20.0, |_| {});
            area(&mut d, 60.0, 50.0, |_| {});
            if over {
                area(&mut d, 0.0, 6.0, |_| {});
            }
            let t = d.add_thread("Blue", emb_model::Rgb(30, 30, 200));
            let run = ObjectKind::Running {
                path: rect(0.0, 0.0, 20.0, 20.0),
                params: RunningParams::default(),
            };
            let line = d.add_object(t, run);
            let mut h = harness(d);
            let all = findings(&mut h.st, Problem::Outlines);
            let f = all.iter().find(|f| f.objects == [line]).unwrap();
            assert_eq!(f.fix, (!over).then_some(Fix::After(host)));
            if !over {
                h.st.doctor_fix(f);
                assert_eq!(h.st.doc.design().objects()[1].id, line);
                assert!(
                    findings(&mut h.st, Problem::Outlines)
                        .iter()
                        .all(|f| f.objects != [line])
                );
            }
        }
    }

    /// Loose satin, small letters with a heavy underlay, no lock stitches,
    /// and a towel with no laydown.
    #[test]
    fn the_other_causes_are_found() {
        let mut d = Design::new("t");
        d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("towel"), true);
        let t = d.add_thread("Red", emb_model::Rgb(200, 30, 30));
        let line = Path::new()
            .move_to(Point::new(-20.0, 0.0))
            .line_to(Point::new(20.0, 0.0));
        let wide = ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(&line, 11.0),
            params: SatinParams {
                split_mm: 12.0,
                underlay: Underlay::Heavy,
                ..Default::default()
            },
        };
        let wide = d.add_object(t, wide);
        d.object_mut(wide).unwrap().functions.tie_off = false;
        let mut h = harness(d);
        for (p, fix) in [(Problem::Snags, Fix::Split), (Problem::Unravels, Fix::Locks)] {
            let f = with_fix(&mut h, p, fix).unwrap_or_else(|| panic!("{p:?}"));
            assert_eq!(f.objects, [wide]);
            h.st.doctor_fix(&f);
            assert_eq!(with_fix(&mut h, p, fix), None, "{p:?}");
        }
        let sinks = findings(&mut h.st, Problem::Sinks);
        assert!(sinks.iter().any(|f| f.go == Some(Cmd::Laydown)));
        // Press by press the pull goes up to its limit, and then the offer
        // is gone.
        let pull = Fix::MorePull(PULL_STEP_MM);
        let mut n = 0;
        while let Some(f) = with_fix(&mut h, Problem::Narrow, pull) {
            h.st.doctor_fix(&f);
            n += 1;
            assert!(n < 10);
        }
        assert!(n > 2);
    }

    /// Every correction of every problem on every sample: it changes the
    /// design in one step, and no cause stays that the same correction
    /// cannot change.
    #[test]
    fn each_correction_does_something() {
        // (And the stones of each shape and the charts of P34.)
        let more = ["rhinestones", "cross-stitch", "cross-chart-tools"];
        let more = more.map(|n| (n, emb_cli::corpus::build(n).unwrap()));
        let samples = crate::try_it::ALL.iter();
        for (name, d) in samples
            .map(|s| (s.name, crate::try_it::design(s.name).unwrap()))
            .chain(more)
        {
            for p in Problem::ALL {
                let mut h = harness(d.clone());
                for _ in 0..12 {
                    let Some(f) = findings(&mut h.st, p).into_iter().find(|f| f.fix.is_some()) else {
                        break;
                    };
                    let steps = h.st.doc.undo_len();
                    h.st.doctor_fix(&f);
                    assert_eq!(h.st.doc.undo_len(), steps + 1, "{name} {p:?} {f:?}");
                }
                let left = findings(&mut h.st, p).into_iter().find(|f| f.fix.is_some());
                assert_eq!(left, None, "{name} {p:?}");
            }
        }
    }

    /// The stitches of a machine file do not follow the fabric or the trim
    /// distance: each correction and each command that the window offers can
    /// do something.
    #[test]
    fn a_machine_file_gets_no_empty_advice() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", emb_model::Rgb(200, 30, 30));
        let path = Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(3.0, 0.0))
            .line_to(Point::new(16.0, 0.0))
            .move_to(Point::new(19.0, 0.0))
            .line_to(Point::new(22.0, 0.0));
        let trims = Vec::new();
        d.add_object(t, ObjectKind::Stitches { path, trims });
        let mut h = harness(d);
        for p in Problem::ALL {
            for f in findings(&mut h.st, p) {
                assert_ne!(f.go, Some(Cmd::Fabric), "{p:?}");
                if f.fix.is_some() {
                    let plan = |h: &mut Harness| h.st.shown_plan().plan.stitches.clone();
                    let before = plan(&mut h);
                    h.st.doctor_fix(&f);
                    assert_ne!(plan(&mut h), before, "{p:?} {f:?}");
                    h.st.doc.undo();
                }
            }
        }
        // And a design with no machine file has no way to Fix Stitches.
        let mut h = harness(crate::try_it::design("try-satin").unwrap());
        for p in Problem::ALL {
            assert!(findings(&mut h.st, p).iter().all(|f| f.go != Some(Cmd::FixStitches)));
        }
    }

    /// Small letters need a light underlay also on a fabric that needs a
    /// heavy one: no page takes back the correction of another page.
    #[test]
    fn small_letters_keep_their_light_underlay() {
        let mut d = crate::try_it::design("try-lettering").unwrap();
        d.set_fabric(&emb_model::FabricCatalog::builtin(), Some("knit"), true);
        let id = d.objects()[0].id;
        if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
            l.height_mm = 5.0;
        }
        let mut h = harness(d);
        let f = with_fix(&mut h, Problem::SmallText, Fix::LightUnderlay).unwrap();
        h.st.doctor_fix(&f);
        for p in Problem::ALL {
            assert_eq!(with_fix(&mut h, p, Fix::Underlay), None, "{p:?}");
        }
    }

    /// Letters that sew as fills: their fills count, and the settings of the
    /// columns, which they do not have, stay.
    #[test]
    fn letters_with_fills_are_checked_by_their_fills() {
        let mut d = crate::try_it::design("try-lettering").unwrap();
        let id = d.objects()[0].id;
        let set = |d: &mut Design, satin: f64, fill: f64| {
            if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
                (l.satin.spacing_mm, l.fill.spacing_mm) = (satin, fill);
                l.apply_params();
            }
        };
        let spacing = |h: &Harness| match &h.st.doc.design().objects()[0].kind {
            ObjectKind::Lettering(l) => (l.satin.spacing_mm, l.fill.spacing_mm),
            _ => unreachable!(),
        };
        // Columns only: the fill settings do not count and do not change.
        set(&mut d, 0.4, 0.2);
        let mut h = harness(d.clone());
        assert_eq!(with_fix(&mut h, Problem::Stiff, Fix::Spacing), None);
        set(&mut d, 0.2, 0.2);
        let mut h = harness(d.clone());
        let f = with_fix(&mut h, Problem::Stiff, Fix::Spacing).unwrap();
        h.st.doctor_fix(&f);
        assert_eq!(spacing(&h), (0.4, 0.2));
        // Fills in place of the columns.
        if let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind {
            for p in l.parts_mut() {
                *p = ObjectKind::Fill {
                    outer: rect(0.0, 0.0, 10.0, 10.0),
                    holes: Vec::new(),
                    params: FillParams::default(),
                };
            }
        }
        let mut h = harness(d);
        let f = with_fix(&mut h, Problem::Stiff, Fix::Spacing).unwrap();
        h.st.doctor_fix(&f);
        assert_eq!(spacing(&h), (0.2, 0.4));
    }

    /// The advice to trim shorter gaps is only for a design with such a gap.
    #[test]
    fn a_design_with_no_open_gap_needs_no_trim() {
        for (gap, open) in [(0.8, false), (4.0, true)] {
            let mut d = Design::new("t");
            d.trim_gap_mm = Some(6.0);
            let t = d.add_thread("Red", emb_model::Rgb(200, 30, 30));
            for x in [0.0, 10.0 + gap] {
                let path = Path::new()
                    .move_to(Point::new(x, 0.0))
                    .line_to(Point::new(x + 10.0, 0.0));
                let params = emb_model::RunningParams::default();
                d.add_object(t, ObjectKind::Running { path, params });
            }
            let mut h = harness(d);
            let found = findings(&mut h.st, Problem::Threads);
            let trims = found.iter().any(|f| matches!(f.fix, Some(Fix::TrimGap(_))));
            assert_eq!(trims, open, "a gap of {gap} mm: {found:?}");
            if let Some(f) = found.iter().find(|_| open) {
                h.st.doctor_fix(f);
                assert_eq!(with_fix(&mut h, Problem::Threads, Fix::TrimGap(2.0)), None, "corrected");
            }
        }
    }

    /// A raised column over foam stays whole: a split presses the foam down.
    #[test]
    fn puff_is_not_split() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", emb_model::Rgb(200, 30, 30));
        let line = Path::new()
            .move_to(Point::new(-20.0, 0.0))
            .line_to(Point::new(20.0, 0.0));
        let params = SatinParams {
            split_mm: 12.0,
            puff: true,
            ..Default::default()
        };
        let geometry = SatinGeometry::from_centerline(&line, 10.0);
        d.add_object(t, ObjectKind::Satin { geometry, params });
        let mut h = harness(d);
        assert!(!findings(&mut h.st, Problem::Snags).is_empty());
        assert_eq!(with_fix(&mut h, Problem::Snags, Fix::Split), None);
    }

    /// The window: a click on a problem shows its page with the causes at
    /// the machine, also with no design.
    #[test]
    fn the_window_shows_the_causes() {
        let mut h = Harness::new();
        let ctx = crate::test_util::ready_context();
        h.st.open_doctor();
        for p in Problem::ALL {
            h.st.doctor.problem = Some(p);
            for _ in 0..2 {
                let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), &mut h.st));
                out.textures_delta.clear();
            }
            assert!(h.st.doctor.open);
            assert!(!p.elsewhere().is_empty());
        }
    }
}
