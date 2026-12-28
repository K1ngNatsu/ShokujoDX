//! Design information and the warnings list (roadmap P3, Milestone 4; spec
//! UX rule 6).
//!
//! - The numbers come from the stitch plan: size, stitches, colors, trims,
//!   stops, jumps, the sew time, and for each color its stitches and the
//!   length of thread on the fabric.
//! - The checks look at each object: stitches outside the hoop field or the
//!   safety margin, density too high, stitches too short, many trims, no
//!   stitches. A click on a warning selects the object and shows it.
//! - The stitch objects (a machine file opened as stitches) also get the
//!   checks of a machine file (P22 Milestone 5, ADR 0172; `fix_stitches`).

use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};
use emb_geom::{BBox, Point};
use emb_model::{HoopSelection, ObjectId, ObjectKind, Rgb, StitchKind};

use crate::app::AppState;
use crate::canvas::color32;
use crate::canvas_options::Check;
use crate::i18n::{fill, tr};

/// Rows or columns closer than this are "too dense" (mm).
pub const DENSE_MM: f64 = 0.25;
/// More trims than this inside one object give a warning.
pub const MANY_TRIMS: usize = 4;
/// What the thread use is (the tooltip of the column and the Options).
pub const THREAD_USE_HELP: &str = "An estimate from the stitches: the thread on the front, the part that the tension pulls to the back, the thickness of the fabric at each needle point and a tail at each start and trim. The tension, the thread and the fabric change it.";
/// The most places of thread build-up in the warnings.
pub const MAX_BUILD_UP: usize = 20;
/// An object with more travel than this on top of sewn stitches gets a
/// warning, mm (P22 Milestone 1, ADR 0167).
pub const TRAVEL_ON_STITCHES_MM: f64 = 2.0;
/// Free-standing lace and puff are dense by design (ADR 0178): a satin on
/// the mesh of lace has about 5 layers of thread, and a puff column cuts
/// and covers its foam with dense stitches and end stitches (3 to 4 layers
/// at its end, about 8 where two meet). The limit of build-up is this many
/// layers higher in a lace design and at a puff object.
pub const DENSE_BY_DESIGN: f64 = 3.0;
/// An object with a piece of travel on the fabric longer than this gets a
/// warning, mm. A short travel stitch to the next part is normal: about
/// 3 mm between the parts of small letters (the tutorial of Japanese
/// lettering at 5 mm), 7.5 to 20 mm in the faults of the corpus.
pub const TRAVEL_ON_FABRIC_MM: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Blocks the export (a stitch outside the hoop field).
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    /// The check of a warning, for its switch (ADR 0312). `None`: an error.
    pub check: Option<Check>,
    pub object: Option<ObjectId>,
    pub text: String,
    /// Where to look, in canvas coordinates.
    pub at: Option<Point>,
}

/// One color block of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorInfo {
    pub name: String,
    pub color: Rgb,
    pub stitches: usize,
    /// Length of the stitches on the fabric, in mm.
    pub length_mm: f64,
    /// The top thread that the color uses, in mm (`emb_model::thread_use`).
    pub thread_mm: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DesignInfo {
    /// The warnings about a danger that the user switched off (ADR 0312).
    pub quiet: Vec<Issue>,
    pub size: Option<(f64, f64)>,
    pub objects: usize,
    pub stitches: usize,
    pub jumps: usize,
    pub trims: usize,
    pub stops: usize,
    /// The thread changes of a multi-needle machine (ADR 0063): the design
    /// has more threads than the machine has needles.
    pub thread_changes: usize,
    pub colors: Vec<ColorInfo>,
    /// The number of different threads (a thread that sews two times is
    /// one), for the quote (ADR 0064).
    pub threads: usize,
    /// Sew time in minutes (see `SewTimes`).
    pub minutes: Option<f64>,
    /// The top and bobbin thread of the design, and its cost if the
    /// Options have prices.
    pub top_mm: f64,
    pub bobbin_mm: f64,
    pub cost: Option<String>,
    /// The most layers of thread of the density map.
    pub max_layers: Option<f64>,
    /// The number of threads to buy for the order (ADR 0066), if the user
    /// has a thread stock.
    pub to_buy: Option<usize>,
    /// The travel of the plan that shows (P22 Milestone 1, ADR 0167), in
    /// the coordinates of the plan.
    pub travel: emb_stitch::shown_travel::ShownTravel,
    pub issues: Vec<Issue>,
}

impl DesignInfo {
    pub fn errors(&self) -> usize {
        self.issues.iter().filter(|i| i.severity == Severity::Error).count()
    }
}

impl AppState {
    /// In open-field mode: the hoops that a design of `w` × `h` mm fits
    /// (inside the safety margin, straight or turned 90°), smallest first,
    /// at most four (spec, "Open-field mode").
    pub fn hoops_that_fit(&self, w: f64, h: f64) -> Vec<String> {
        let m = self.margin_mm;
        let mut fits: Vec<&emb_model::HoopPreset> = self.hoops.fitting(w, h, m);
        for t in self.hoops.fitting(h, w, m) {
            if !fits.iter().any(|f| f.id == t.id) {
                fits.push(t);
            }
        }
        fits.retain(|f| f.positions.is_empty());
        fits.sort_by(|a, b| (a.width_mm * a.height_mm).total_cmp(&(b.width_mm * b.height_mm)));
        fits.into_iter().take(4).map(|f| f.name.clone()).collect()
    }

    /// The design information of the stitch plan that shows (cached; its
    /// texts are in the units of the program).
    pub fn design_info(&mut self) -> Arc<DesignInfo> {
        let state = self.shown_plan().state;
        let margin = self.margin_mm;
        let units = crate::workspace::units();
        if self.take_checks() {
            self.info_cache = None;
        }
        if let Some((s, m, u, info)) = &self.info_cache
            && *s == state
            && *m == margin
            && *u == units
        {
            return info.clone();
        }
        let info = Arc::new(self.compute_info());
        self.info_cache = Some((state, margin, units, info.clone()));
        info
    }

    fn compute_info(&mut self) -> DesignInfo {
        let file_checks = self.stitch_checks();
        let file_opts = self.file_check_options();
        let opts = self.plan_options();
        let plan = self.shown_plan().plan.clone();
        let density = self.density_map();
        let d = self.doc.design();
        let s = &plan.stitches;
        let recs = &s.records;
        let mut info = DesignInfo {
            size: s.extents().map(|b| (b.width(), b.height())),
            objects: d.objects().len(),
            stitches: s.stitch_count(),
            ..DesignInfo::default()
        };
        let times = self.sew_times_of(d.machine.as_deref());

        // Counts and colors.
        let thread = |i: usize| s.threads.get(i);
        let mut block = 0;
        let mut colors = vec![ColorInfo {
            name: thread(0).map_or("Thread 1".into(), |t| t.name.clone()),
            color: thread(0).map_or(emb_render::FALLBACK_COLOR, |t| t.color),
            stitches: 0,
            length_mm: 0.0,
            thread_mm: 0.0,
        }];
        let mut prev: Option<(StitchKind, Point)> = None;
        for r in recs {
            match r.kind {
                StitchKind::Stitch => {
                    colors[block].stitches += 1;
                    if let Some((StitchKind::Stitch, p)) = prev {
                        colors[block].length_mm += p.distance(r.pos);
                    }
                }
                StitchKind::Jump | StitchKind::FrameOut => info.jumps += 1,
                StitchKind::Trim => info.trims += 1,
                StitchKind::Stop => info.stops += 1,
                StitchKind::Slow | StitchKind::Fast => {}
                StitchKind::ColorChange => {
                    block += 1;
                    colors.push(ColorInfo {
                        name: thread(block).map_or(format!("Thread {}", block + 1), |t| t.name.clone()),
                        color: thread(block).map_or(emb_render::FALLBACK_COLOR, |t| t.color),
                        stitches: 0,
                        length_mm: 0.0,
                        thread_mm: 0.0,
                    });
                }
                StitchKind::End => {}
            }
            prev = Some((r.kind, r.pos));
        }
        // Thread use, on the fabric of the design (P11 Milestone 1).
        let sewing = self.catalogs().sewing(d);
        let thread = emb_model::thread_use::thread_use(s, sewing);
        for (c, u) in colors.iter_mut().zip(&thread.colors) {
            c.thread_mm = u.top_mm;
        }
        info.top_mm = thread.top_mm;
        info.bobbin_mm = thread.bobbin_mm;
        let prices = &self.settings.thread_prices;
        info.cost = prices.is_set().then(|| prices.cost_text(&thread));
        if info.stitches > 0 {
            info.colors = colors;
        }
        info.threads = emb_model::quote::thread_count(s);
        if !self.settings.thread_stock.is_empty() {
            let quantity = d.order.as_ref().map_or(1, |o| o.total_quantity());
            let buy = emb_model::stock::threads_to_buy(
                &self.settings.thread_stock,
                s,
                sewing,
                quantity,
                self.settings.thread_prices.spool_m,
            );
            info.to_buy = Some(buy.len());
        }
        let needles = self.catalogs().needle_plan(d, s);
        info.thread_changes = needles.as_ref().map_or(0, |p| p.changes.len());
        if let Some(p) = needles.as_ref().filter(|p| !p.changes.is_empty()) {
            info.issues.push(Issue {
                severity: Severity::Warning,
                check: Some(Check::Needles),
                object: None,
                text: crate::i18n::fill(
                    "The design has more threads than the machine has needles: {} thread changes. See Hoop > Needles.",
                    &[&p.changes.len()],
                ),
                at: None,
            });
        }
        info.minutes = times.map(|t| {
            t.minutes(
                info.stitches,
                info.colors.len().saturating_sub(1),
                info.trims,
                info.stops + info.thread_changes,
            )
        });

        // Checks for each object.
        let hoop = match &d.hoop.selection {
            HoopSelection::Preset { id } => self.hoops.get(id),
            HoopSelection::OpenField => None,
        };
        let back = d.from_hoop_transform();
        let machine = d.machine.as_deref().and_then(|m| self.machines.get(m));
        if let Some(p) = machine.zip(hoop).and_then(|(m, h)| m.knife_out(s, h)) {
            info.issues.push(Issue {
                severity: Severity::Warning,
                check: Some(Check::BorerOut),
                object: None,
                text: crate::export::knife_out(),
                at: Some(back.apply(p)),
            });
        }
        let mut seen = std::collections::HashSet::new();
        for span in &plan.spans {
            let id = span.object;
            // An object with another one inside it has two spans or more: its
            // stitches count together, and each fault shows one time.
            if !seen.insert(id) {
                continue;
            }
            let own: Vec<&[emb_model::StitchRecord]> = (plan.spans.iter())
                .filter(|s| s.object == id)
                .map(|s| &recs[s.records.clone()])
                .collect();
            let r = &recs[span.records.clone()];
            let mut issue = |check: Option<Check>, text: String, at: Option<Point>| {
                info.issues.push(Issue {
                    severity: if check.is_some() {
                        Severity::Warning
                    } else {
                        Severity::Error
                    },
                    check,
                    object: Some(id),
                    text,
                    at,
                });
            };
            let all = || own.iter().flat_map(|r| r.iter());
            let stitches = all().filter(|x| x.kind == StitchKind::Stitch);
            if let Some(h) = hoop {
                if let Some(p) = stitches.clone().find(|x| !h.contains(x.pos, 0.0)) {
                    issue(
                        None,
                        tr("Stitches outside the hoop field").into(),
                        Some(back.apply(p.pos)),
                    );
                } else if let Some(p) = stitches.clone().find(|x| !h.contains(x.pos, self.margin_mm)) {
                    issue(
                        Some(Check::HoopMargin),
                        crate::i18n::fill(
                            "Stitches outside the {} safety margin",
                            &[&crate::workspace::units().fmt_dec(self.margin_mm, 0)],
                        ),
                        Some(back.apply(p.pos)),
                    );
                }
            }
            let short: Vec<Point> = own
                .iter()
                .flat_map(|r| r.windows(2))
                .filter(|w| w[0].kind == StitchKind::Stitch && w[1].kind == StitchKind::Stitch)
                .filter(|w| {
                    let len = w[0].pos.distance(w[1].pos);
                    len > 1e-6 && len < opts.check_shortest_mm() - 1e-9
                })
                .map(|w| w[1].pos)
                .collect();
            if let Some(&p) = short.first() {
                issue(
                    Some(Check::ShortStitches),
                    crate::i18n::fill(
                        "Stitches shorter than {}: {} (thread breaks)",
                        &[
                            &crate::workspace::units().fmt_dec(opts.check_shortest_mm(), 1),
                            &short.len(),
                        ],
                    ),
                    Some(back.apply(p)),
                );
            }
            // Appliqué trims between its rings at each step, and lettering between
            // its letters; another start does not help.
            let applique = d
                .object(id)
                .is_some_and(|o| matches!(o.kind, ObjectKind::Applique { .. } | ObjectKind::Lettering(_)));
            let trims = all().filter(|x| x.kind == StitchKind::Trim).count();
            if trims > MANY_TRIMS && !applique {
                issue(
                    Some(Check::ManyTrims),
                    crate::i18n::fill(
                        "{} trims in one object (slow to sew; try another start or end point)",
                        &[&trims],
                    ),
                    r.first().map(|x| back.apply(x.pos)),
                );
            }
            if let Some(text) = d.object(id).and_then(|o| match &o.kind {
                ObjectKind::Lettering(l) => l.size_warning(),
                _ => None,
            }) {
                issue(Some(Check::LetterSize), text, r.first().map(|x| back.apply(x.pos)));
            }
            if let Some(text) = d.object(id).and_then(|o| match &o.kind {
                ObjectKind::Lettering(l) => l.missing_warning(),
                _ => None,
            }) {
                issue(Some(Check::MissingLetters), text, r.first().map(|x| back.apply(x.pos)));
            }
            let dense = d.object(id).and_then(|o| match &o.kind {
                ObjectKind::Fill { params, .. } => {
                    Some((tr("Density too high: rows {} apart (normal {})"), params.spacing_mm))
                }
                ObjectKind::Satin { params, .. } => {
                    Some((tr("Density too high: stitches {} apart (normal {})"), params.spacing_mm))
                }
                _ => None,
            });
            if let Some((what, spacing)) = dense.filter(|(_, s)| *s < DENSE_MM) {
                issue(
                    Some(Check::Density),
                    crate::i18n::fill(
                        what,
                        &[
                            &crate::workspace::units().fmt_dec(spacing, 2),
                            &crate::workspace::units().fmt_dec(0.4, 2),
                        ],
                    ),
                    r.first().map(|x| back.apply(x.pos)),
                );
            }
        }
        // Travel that shows (P22 Milestone 1, ADR 0167): on top of sewn
        // stitches, and long travel on the fabric. Lace is all thread.
        info.travel = emb_stitch::shown_travel::shown_travel(&plan);
        if !emb_stitch::lace::is_lace(d, &self.fabrics) {
            use emb_stitch::shown_travel::Shows;
            for o in info.travel.by_object() {
                let (id, on_stitches) = (o.object, o.on_stitches_mm);
                let longest = |shows: Shows| {
                    match shows {
                        Shows::OnStitches => o.longest_on_stitches,
                        Shows::OnFabric => o.longest_on_fabric,
                    }
                    .map(|i| &info.travel.pieces[i])
                };
                let at = |p: &emb_stitch::shown_travel::ShownPiece| Some(back.apply(p.from.lerp(p.to, 0.5)));
                if on_stitches > TRAVEL_ON_STITCHES_MM {
                    info.issues.push(Issue {
                        severity: Severity::Warning,
                        check: Some(Check::Travel),
                        object: Some(id),
                        text: fill(
                            "Travel shows on top of sewn stitches: {}; View > Travel That Shows marks it",
                            &[&crate::workspace::units().fmt_dec(on_stitches, 0)],
                        ),
                        at: longest(Shows::OnStitches).and_then(at),
                    });
                }
                if let Some(p) = longest(Shows::OnFabric).filter(|p| p.length() >= TRAVEL_ON_FABRIC_MM) {
                    info.issues.push(Issue {
                        severity: Severity::Warning,
                        check: Some(Check::Travel),
                        object: Some(id),
                        text: fill(
                            "Travel shows on the fabric: {} in one piece; View > Travel That Shows marks it",
                            &[&crate::workspace::units().fmt_dec(p.length(), 0)],
                        ),
                        at: at(p),
                    });
                }
            }
        }
        stitch_object_issues(&mut info, &file_checks, &file_opts);
        for w in &plan.warnings {
            let at = w.object.and_then(|id| d.bbox_of(&[id])).map(|b| b.center());
            info.issues.push(Issue {
                severity: Severity::Warning,
                check: Some(Check::NoStitches),
                object: w.object,
                text: crate::i18n::fill("No stitches: {}", &[&crate::i18n::tr(&w.message)]),
                at,
            });
        }
        // A cap frame: the order from the center out (ADR 0050).
        if let HoopSelection::Preset { id } = &d.hoop.selection
            && self.hoops.get(id).is_some_and(|h| h.cap)
            && d.objects().len() > 1
        {
            let ids: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
            if emb_stitch::order::cap_order(d) != ids {
                info.issues.push(Issue {
                    severity: Severity::Warning,
                    check: Some(Check::CapOrder),
                    object: None,
                    text: tr(
                        "Cap frame: the sew order is not from the center out; Arrange > Sew Order > Cap Order makes it",
                    )
                    .into(),
                    at: None,
                });
            }
        }
        // Free-standing lace: each part holds to the others (ADR 0048).
        if emb_stitch::lace::is_lace(d, &self.fabrics) {
            for part in emb_stitch::lace::loose_parts(d, &plan) {
                info.issues.push(Issue {
                    severity: Severity::Warning, check: Some(Check::LooseLace),
                    object: Some(part.object),
                    text: crate::i18n::fill(
                        "Loose lace part: {} of thread that touches no other part; it falls off when the stabilizer washes away",
                        &[&crate::workspace::units().fmt_dec(part.length_mm, 0)],
                    ),
                    at: Some(part.center),
                });
            }
        }
        // Build-up of all objects together (the density map).
        if let Some(m) = &density {
            info.max_layers = Some(m.max_layers());
            let lace = emb_stitch::lace::is_lace(d, &self.fabrics);
            let base = self.settings.density_limit;
            // The places over each limit, with the area over that limit: a
            // place of lace or of puff has the higher limit (ADR 0178), and
            // its area over that limit counts, not the area over the limit
            // of other places (the audit of 2026-11-26).
            let mut spots: Vec<(emb_render::density::HotSpot, f64)> = Vec::new();
            for limit in [base, base + DENSE_BY_DESIGN] {
                spots.extend(
                    m.hot_spots(limit)
                        .into_iter()
                        .filter(|s| build_up_limit(d, lace, base, back.apply(s.peak)) == limit)
                        .map(|s| (s, limit)),
                );
            }
            spots.sort_by(|a, b| b.0.max_layers.total_cmp(&a.0.max_layers));
            for (spot, limit) in spots
                .iter()
                .map(|(s, limit)| (s, *limit))
                .filter(|(s, limit)| s.max_layers > *limit)
                .take(MAX_BUILD_UP)
            {
                info.issues.push(Issue {
                    severity: Severity::Warning,
                    check: Some(Check::BuildUp),
                    object: None,
                    text: crate::i18n::fill(
                        "Thread builds up: {} layers on {} (limit {}); View > Density Map shows it",
                        &[
                            &format!("{:.1}", spot.max_layers),
                            &crate::workspace::units().fmt_area_dec(spot.area_mm2, 0),
                            &format!("{limit:.1}"),
                        ],
                    ),
                    at: Some(back.apply(spot.peak)),
                });
            }
        }
        info.issues.sort_by_key(|i| i.severity);
        // The warnings that the user switched off: a danger for the machine
        // or the design stays in a list of its own (ADR 0312).
        let off = &self.settings.quiet_checks;
        if !off.is_empty() {
            let is_off = |i: &Issue| i.check.is_some_and(|c| off.contains(&c));
            let (quiet, shown): (Vec<Issue>, Vec<Issue>) = info.issues.drain(..).partition(is_off);
            info.issues = shown;
            info.quiet = quiet
                .into_iter()
                .filter(|i| i.check.is_some_and(Check::danger))
                .collect();
        }
        info
    }

    /// Selects the object of an issue and zooms to it.
    pub fn show_issue(&mut self, issue: &Issue) {
        if let Some(id) = issue.object
            && self.doc.design().object(id).is_some()
        {
            self.selection.set(id);
            self.zoom_to_selection();
        } else if let Some(p) = issue.at {
            self.zoom_to = Some(BBox::from_center_size(p, 30.0, 30.0));
        }
    }
}

/// The warnings of the checks of a machine file for the stitch objects
/// (ADR 0172): for each object and fault, the number and the first place.
/// Short stitches are in the checks of each object.
fn stitch_object_issues(
    info: &mut DesignInfo,
    checks: &[crate::fix_stitches::RunCheck],
    opts: &emb_stitch::PlanOptions,
) {
    use emb_art::file_check::Fault;
    for run in checks {
        // (object, kind of warning) -> (number, length, first place)
        let mut groups: std::collections::BTreeMap<(ObjectId, u8), (usize, f64, Point)> = Default::default();
        for f in &run.check.found {
            let kind = match f.fault {
                Fault::Short => continue,
                Fault::Long => 0,
                Fault::SameThread => 1,
                Fault::LongJump => 2,
                Fault::ShortPiece => 3,
                Fault::NoLockStart | Fault::NoLockEnd => 4,
                Fault::TravelShows => 5,
            };
            let Some(id) = run.object(f.record) else { continue };
            let g = groups.entry((id, kind)).or_insert((0, 0.0, f.at));
            g.0 += 1;
            g.1 += f.length_mm;
        }
        for ((id, kind), (n, length, at)) in groups {
            let check = match kind {
                0 => Check::LongStitches,
                1 => Check::SameThread,
                2 => Check::LongJumps,
                3 => Check::ShortPieces,
                4 => Check::Locks,
                _ => Check::Travel,
            };
            let text = match kind {
                0 => fill(
                    "Stitches longer than {}: {} (Stitches > Fix Stitches splits them)",
                    &[&crate::workspace::units().fmt_dec(opts.max_stitch_mm, 1), &n],
                ),
                1 => tr("A color change to the same thread (Stitches > Fix Stitches joins the blocks)").into(),
                2 => fill(
                    "Jumps longer than {} with no trim: {} (Stitches > Fix Stitches trims them)",
                    &[&crate::workspace::units().fmt_dec(opts.trim_mm, 1), &n],
                ),
                3 => fill(
                    "Pieces too short for the trimmer: {} (the stitches can pull out)",
                    &[&n],
                ),
                4 => fill(
                    "Starts and ends with no lock stitches: {} (Stitches > Fix Stitches adds them)",
                    &[&n],
                ),
                // Each travel run that the check finds (`file_check::SHOWS_MM`
                // or more): Fix Stitches lists the same.
                _ => fill(
                    "Travel in the stitches of the file shows on top of sewn stitches: {}",
                    &[&crate::workspace::units().fmt_dec(length, 0)],
                ),
            };
            info.issues.push(Issue {
                severity: Severity::Warning,
                check: Some(check),
                object: Some(id),
                text,
                at: Some(at),
            });
        }
    }
}

/// `m:ss` for minutes.
pub fn time_text(minutes: f64) -> String {
    let secs = (minutes * 60.0).round() as i64;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// The Design information panel.
pub fn panel(ui: &mut egui::Ui, st: &mut AppState) {
    let info = st.design_info();
    let u = st.settings.units;
    let fabric = st.fabric_name();
    // The price and the run time of the order of the Quote window.
    let quoted = st.current_quote();
    let price_set = st.price_list().is_set();
    let currency = st.settings.thread_prices.currency.clone();
    let order = st.doc.design().order.as_ref().map(|o| {
        [o.number.trim(), o.customer.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    });
    let order = order.filter(|s| !s.is_empty());
    let status = st.doc.design().status;
    let fits = match (&st.doc.design().hoop.selection, info.size) {
        (HoopSelection::OpenField, Some((w, h))) => {
            let names = st.hoops_that_fit(w, h);
            Some(if names.is_empty() {
                tr("none").to_string()
            } else {
                names.join(", ")
            })
        }
        _ => None,
    };
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("design_info")
            .num_columns(2)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                let mut row = |k: &str, v: String| {
                    ui.label(k);
                    // A long value goes on more lines at the edge of the
                    // panel (some are long in a translation).
                    ui.add(egui::Label::new(v).wrap());
                    ui.end_row();
                };
                row(
                    tr("Size"),
                    info.size
                        .map(|(w, h)| format!("{} × {}", u.fmt(w), u.fmt(h)))
                        .unwrap_or_else(|| "—".into()),
                );
                if let Some(f) = fits {
                    row(tr("Hoops it fits"), f);
                }
                row(tr("Objects"), info.objects.to_string());
                row(tr("Stitches"), info.stitches.to_string());
                row(tr("Colors"), info.colors.len().to_string());
                row(tr("Color changes"), info.colors.len().saturating_sub(1).to_string());
                row(tr("Trims"), info.trims.to_string());
                row(tr("Jumps"), info.jumps.to_string());
                if info.travel.travel_mm > 0.0 {
                    row(
                        tr("Travel that shows"),
                        fill(
                            "{} on stitches, {} on the fabric",
                            &[&u.fmt(info.travel.on_stitches_mm()), &u.fmt(info.travel.on_fabric_mm())],
                        ),
                    );
                }
                if info.stops > 0 {
                    row(tr("Stops"), info.stops.to_string());
                }
                row(
                    tr("Sew time"),
                    info.minutes
                        .map(|m| crate::i18n::fill("about {}", &[&time_text(m)]))
                        .unwrap_or_else(|| tr("select a machine").into()),
                );
                row(tr("Fabric"), fabric);
                if info.stitches > 0 {
                    let len = emb_model::thread_use::length_text;
                    row(tr("Top thread"), crate::i18n::fill("about {}", &[&len(info.top_mm)]));
                    row(
                        tr("Bobbin thread"),
                        crate::i18n::fill("about {}", &[&len(info.bobbin_mm)]),
                    );
                    if let Some(c) = &info.cost {
                        row(tr("Thread cost"), c.clone());
                    }
                }
                if let Some(s) = status {
                    row(tr("Status"), tr(s.label()).into());
                }
                if let Some(o) = &order {
                    row(tr("Customer order"), o.clone());
                }
                if let Some(n) = info.to_buy {
                    row(
                        tr("Threads to buy"),
                        if n == 0 {
                            tr("none (Output > Thread Stock)").to_string()
                        } else {
                            fill("{} (Output > Thread Stock)", &[&n])
                        },
                    );
                }
                if let Some((q, run)) = &quoted {
                    if price_set {
                        row(
                            tr("Price"),
                            fill(
                                "{} for each piece ({} pieces)",
                                &[&emb_model::quote::money_text(&currency, q.each), &q.quantity],
                            ),
                        );
                    }
                    if let Some(r) = run.filter(|r| r.quantity > 1) {
                        row(
                            tr("Run time"),
                            if r.heads == 1 {
                                fill(
                                    "about {} for {} pieces on one head",
                                    &[&emb_model::quote::duration_text(r.minutes), &r.quantity],
                                )
                            } else {
                                fill(
                                    "about {} for {} pieces on {} heads",
                                    &[&emb_model::quote::duration_text(r.minutes), &r.quantity, &r.heads],
                                )
                            },
                        );
                    }
                }
                if let Some(l) = info.max_layers {
                    row(
                        tr("Density"),
                        crate::i18n::fill(
                            "up to {} layers of thread (limit {})",
                            &[&format!("{l:.1}"), &format!("{:.1}", st.settings.density_limit)],
                        ),
                    );
                }
            });
        if !info.colors.is_empty() {
            ui.separator();
            ui.strong(tr("Colors in sew order"));
            egui::Grid::new("design_colors")
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    ui.weak("");
                    ui.weak(tr("Thread"));
                    ui.weak(tr("Stitches"));
                    ui.weak(tr("Thread on fabric"));
                    ui.weak(tr("Top thread")).on_hover_text(tr(THREAD_USE_HELP));
                    ui.end_row();
                    // A row out of view takes its height only (a design can
                    // have hundreds of color blocks).
                    let row_h = ui.text_style_height(&egui::TextStyle::Body).max(14.0);
                    for (i, c) in info.colors.iter().enumerate() {
                        let probe = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), row_h));
                        if !ui.is_rect_visible(probe) {
                            ui.allocate_space(egui::vec2(14.0, row_h));
                            ui.end_row();
                            continue;
                        }
                        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, color32(c.color));
                        ui.label(format!("{}. {}", i + 1, c.name));
                        ui.label(c.stitches.to_string());
                        ui.label(if c.length_mm >= u.long_mm() {
                            u.fmt_long(c.length_mm)
                        } else {
                            u.fmt(c.length_mm)
                        });
                        ui.label(emb_model::thread_use::length_text(c.thread_mm));
                        ui.end_row();
                    }
                });
        }
        ui.separator();
        crate::output::notes_ui(ui, st);
        ui.separator();
        // The warnings in the status bar open this tab at its warnings.
        if std::mem::take(&mut st.scroll_to_warnings) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        warnings_list(ui, st, &info);
    });
}

/// The warnings with click-to-select.
pub fn warnings_list(ui: &mut egui::Ui, st: &mut AppState, info: &DesignInfo) {
    if info.issues.is_empty() {
        ui.strong(tr("No warnings"));
    } else {
        ui.strong(crate::i18n::fill("Warnings ({})", &[&(info.issues.len())]));
        ui.weak(tr("Click a warning to select the object."));
        issue_rows(ui, st, &info.issues);
    }
    if !info.quiet.is_empty() {
        egui::CollapsingHeader::new(crate::i18n::fill(
            "Switched off, but a danger ({})",
            &[&info.quiet.len()],
        ))
        .id_salt("quiet_warnings")
        .show(ui, |ui| issue_rows(ui, st, &info.quiet));
    }
}

/// The rows of [`warnings_list`]. A right click on a row switches its check
/// off or on.
fn issue_rows(ui: &mut egui::Ui, st: &mut AppState, issues: &[Issue]) {
    let mut picked = None;
    let mut switch = None;
    let d = st.doc.design();
    let index: std::collections::HashMap<emb_model::ObjectId, usize> =
        d.objects().iter().enumerate().map(|(i, o)| (o.id, i)).collect();
    // The rows are one line high (long texts are cut, with all of the text
    // on hover), so a row out of view takes the height of the first row only.
    let mut row_h = None;
    for (i, issue) in issues.iter().enumerate() {
        if let Some(h) = row_h {
            let probe = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), h));
            if !ui.is_rect_visible(probe) {
                ui.allocate_space(egui::vec2(ui.available_width(), h));
                continue;
            }
        }
        let (mark, color) = match issue.severity {
            Severity::Error => ("⛔", Color32::from_rgb(220, 60, 50)),
            Severity::Warning => ("⚠", Color32::from_rgb(230, 150, 20)),
        };
        let name = issue.object.and_then(|id| index.get(&id)).map(|&n| {
            let o = &d.objects()[n];
            format!(
                "#{} {}",
                n + 1,
                o.name.clone().unwrap_or_else(|| tr(o.type_name()).to_string())
            )
        });
        let text = match name {
            Some(n) => format!("{n}: {}", issue.text),
            None => issue.text.clone(),
        };
        let r = ui.horizontal(|ui| {
            ui.label(RichText::new(mark).color(color));
            ui.add(egui::Button::new(text.as_str()).frame(false).truncate())
                .on_hover_text(text)
        });
        row_h.get_or_insert(r.response.rect.height());
        if r.inner.clicked() {
            picked = Some(i);
        }
        if let Some(check) = issue.check {
            r.inner.context_menu(|ui| {
                ui.weak(check.label());
                let off = st.settings.quiet_checks.contains(&check);
                let text = if off {
                    tr("Switch This Warning On")
                } else {
                    tr("Switch This Warning Off")
                };
                if ui
                    .button(text)
                    .on_hover_text(tr("For all designs. Options > Checks and Prices has all switches."))
                    .clicked()
                {
                    switch = Some(check);
                    ui.close();
                }
            });
        }
    }
    if let Some(check) = switch {
        let mut s = st.settings.clone();
        if !s.quiet_checks.remove(&check) {
            s.quiet_checks.insert(check);
        }
        st.set_settings(s);
    }
    if let Some(i) = picked {
        st.show_issue(&issues[i]);
    }
}

/// The limit of build-up at `at` (design coordinates): `base`, or
/// [`DENSE_BY_DESIGN`] more in a lace design and at a puff object (a puff
/// satin, or a part of lettering with puff).
pub fn build_up_limit(d: &emb_model::Design, lace: bool, base: f64, at: Point) -> f64 {
    let near = |k: &ObjectKind| k.control_bbox().is_some_and(|b| b.expand(1.0).contains(at));
    let puff = d.objects().iter().any(|o| match &o.kind {
        ObjectKind::Satin { params, .. } => params.puff && near(&o.kind),
        ObjectKind::Lettering(l) => l.satin.puff && l.letters.iter().flat_map(|x| &x.parts).any(near),
        _ => false,
    });
    if lace || puff { base + DENSE_BY_DESIGN } else { base }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{FillParams, HoopCatalog, MachineCatalog, RunningParams};

    use super::*;

    #[test]
    fn open_field_lists_the_hoops_that_the_design_fits() {
        let st = state();
        // The 120 × 120 hoop first, then larger ones; four at most.
        let names = st.hoops_that_fit(70.0, 70.0);
        assert_eq!(names.len(), 4);
        assert!(names[0].starts_with("Small 100 x 100"), "{names:?}");
        // 250 × 150 fits only turned in the 160 × 260 hoop, and straight in some others.
        let tall = st.hoops_that_fit(250.0, 150.0);
        assert!(tall.iter().any(|n| n.starts_with("Long 160 x 260")), "{tall:?}");
        assert!(st.hoops_that_fit(1000.0, 1000.0).is_empty());
    }

    fn state() -> AppState {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        // The test is on the reference machine.
        st.start_on_machine("husqvarna_topaz20", None);
        st.add_sample_objects();
        st
    }

    #[test]
    fn a_cap_frame_asks_for_the_cap_order() {
        let mut st = state();
        st.doc.edit("Cap frame", |d| {
            d.hoop.selection = HoopSelection::Preset {
                id: "cap_360x75".into(),
            };
            let old: Vec<ObjectId> = d.objects().iter().map(|o| o.id).collect();
            for id in old {
                d.remove_object(id);
            }
            let t = d.threads[0].id;
            for x in [60.0, 0.0, -30.0] {
                d.add_object(
                    t,
                    ObjectKind::Running {
                        path: Path::new()
                            .move_to(Point::new(x, 0.0))
                            .line_to(Point::new(x + 5.0, 0.0)),
                        params: RunningParams::default(),
                    },
                );
            }
        });
        let cap = |st: &mut AppState| st.design_info().issues.iter().any(|i| i.text.starts_with("Cap frame"));
        assert!(cap(&mut st));
        st.cap_sew_order();
        assert!(!cap(&mut st), "{:?}", st.design_info().issues);
        let xs: Vec<f64> = st
            .doc
            .design()
            .objects()
            .iter()
            .map(|o| o.control_bbox().unwrap().min.x)
            .collect();
        assert_eq!(xs, [0.0, -30.0, 60.0]);
    }

    #[test]
    fn a_lace_template_has_no_loose_part_and_a_loose_line_shows() {
        let mut st = state();
        st.new_from_lace(0);
        assert_eq!(st.doc.design().fabric.as_deref(), Some(emb_model::lace::FABRIC));
        let loose = |st: &mut AppState| {
            st.design_info()
                .issues
                .iter()
                .filter(|i| i.text.starts_with("Loose lace part"))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert!(loose(&mut st).is_empty());
        let t = st.doc.design().threads[0].id;
        let id = st.doc.edit("Add", |d| {
            d.add_object(
                t,
                ObjectKind::Running {
                    path: Path::new()
                        .move_to(Point::new(70.0, 0.0))
                        .line_to(Point::new(80.0, 0.0)),
                    params: RunningParams::default(),
                },
            )
        });
        let issues = loose(&mut st);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].object, Some(id));
        // A click selects the loose part.
        st.show_issue(&issues[0]);
        assert!(st.selection.contains(id));
    }

    /// Lace and puff are dense by design (ADR 0178): their limit of
    /// build-up is higher; other designs keep the limit of the settings.
    #[test]
    fn lace_and_puff_have_a_higher_limit_of_build_up() {
        let builds_up = |st: &mut AppState| {
            st.design_info()
                .issues
                .iter()
                .filter(|i| i.text.starts_with("Thread builds up"))
                .map(|i| i.text.clone())
                .collect::<Vec<_>>()
        };
        let mut st = state();
        let base = st.settings.density_limit;
        // The ornament: three satins no longer start on one point over the
        // mesh (12.7 layers before); the places where satins meet over the
        // mesh are under the limit of lace.
        st.new_from_lace(0);
        let d = st.doc.design().clone();
        assert_eq!(build_up_limit(&d, true, base, Point::ZERO), base + DENSE_BY_DESIGN);
        let lace = builds_up(&mut st);
        assert_eq!(lace, Vec::<String>::new());
        // Puff letters with points (two puff columns meet at the top of
        // "A", "V" and "M": up to 8 layers).
        st.new_design();
        let font = emb_letter::bundled::embroidery("Block Sans").unwrap();
        st.doc.edit("Puff", |d| {
            let t = d.add_thread("Red", Rgb(200, 30, 40));
            let mut l = emb_model::Lettering::new("AVM", emb_letter::LetterSource::font_ref(&font), 30.0, Point::ZERO);
            l.satin.puff = true;
            l.satin.spacing_mm = emb_model::object::PUFF_SPACING_MM;
            emb_letter::relayout(&mut l, &font);
            d.add_object(t, ObjectKind::Lettering(Box::new(l)));
        });
        assert_eq!(builds_up(&mut st), Vec::<String>::new());
        // The same letters with no puff: the limit of the settings at them.
        let d = st.doc.design().clone();
        let at = d.objects()[0].control_bbox().unwrap().center();
        assert_eq!(build_up_limit(&d, false, base, at), base + DENSE_BY_DESIGN);
        let id = d.objects()[0].id;
        st.doc.edit("No puff", |d| {
            if let Some(ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
                l.satin.puff = false;
            }
        });
        let d = st.doc.design().clone();
        assert_eq!(build_up_limit(&d, false, base, at), base);
    }

    #[test]
    fn numbers_of_the_sample() {
        let mut st = state();
        let info = st.design_info();
        let plan = st.plan_view().plan.clone();
        assert_eq!(info.stitches, plan.stitches.stitch_count());
        assert_eq!(info.colors.len(), 4, "red, white, gold, red");
        assert_eq!(info.colors.iter().map(|c| c.stitches).sum::<usize>(), info.stitches);
        assert!(info.colors.iter().all(|c| c.length_mm > 0.0));
        assert!(info.minutes.unwrap() > 0.0);
        assert!(info.issues.is_empty(), "{:?}", info.issues);
        // Cached: the same Arc until the design changes.
        assert!(Arc::ptr_eq(&info, &st.design_info()));
    }

    #[test]
    fn checks_find_problems() {
        let mut st = state();
        st.doc.edit("Add", |d| {
            let t = d.threads[0].id;
            // Far outside the 200 mm wide field.
            d.add_object(
                t,
                ObjectKind::Running {
                    path: Path::new()
                        .move_to(Point::new(200.0, 0.0))
                        .line_to(Point::new(220.0, 0.0)),
                    params: RunningParams::default(),
                },
            );
            // Very dense fill.
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(-90.0, -60.0), Point::new(-80.0, -50.0))),
                    holes: vec![],
                    params: FillParams {
                        spacing_mm: 0.15,
                        ..FillParams::default()
                    },
                },
            );
            // No area: no stitches.
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(1.0, 0.0)),
                    holes: vec![],
                    params: FillParams::default(),
                },
            );
        });
        let info = st.design_info();
        let texts: Vec<&str> = info.issues.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(info.issues[0].severity, Severity::Error, "{texts:?}");
        assert!(texts[0].contains("outside the hoop"));
        assert!(texts.iter().any(|t| t.contains("Density too high")), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("No stitches")), "{texts:?}");
        assert_eq!(info.errors(), 1);

        let issue = info.issues[0].clone();
        st.show_issue(&issue);
        assert_eq!(st.selection.single(), issue.object);
        assert!(st.zoom_to.is_some());
    }

    #[test]
    fn times() {
        assert_eq!(time_text(0.5), "0:30");
        assert_eq!(time_text(75.25), "1:15:15");
    }

    /// The warnings in the status bar open the tab at its warnings (the
    /// testers of 2026-12-17: the tab opened at its top).
    #[test]
    fn the_status_bar_opens_the_tab_at_the_warnings() {
        let mut st = state();
        st.doc.edit("Add", |d| {
            let t = d.threads[0].id;
            d.add_object(
                t,
                ObjectKind::Fill {
                    outer: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(1.0, 0.0)),
                    holes: vec![],
                    params: FillParams::default(),
                },
            );
        });
        assert!(!st.design_info().issues.is_empty());
        let ctx = egui::Context::default();
        // The scroll goes to its place at once (no animation).
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0));
        let frame = |st: &mut AppState| {
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                egui::CentralPanel::default().show(ui, |ui| panel(ui, st));
            });
            out.textures_delta.clear();
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("Warnings (") => Some(t.pos.y),
                _ => None,
            })
        };
        frame(&mut st);
        // egui does not paint a text out of view.
        assert_eq!(frame(&mut st), None, "the warnings are below the tab at first");
        st.scroll_to_warnings = true;
        let mut y = None;
        for _ in 0..3 {
            y = frame(&mut st);
        }
        assert!(!st.scroll_to_warnings, "the panel took the flag");
        let y = y.expect("the heading of the warnings shows");
        // At the top of the tab, or as high as the end of the list lets it go.
        assert!(y < screen.bottom() - 40.0, "the warnings show: {y}");
    }

    #[test]
    fn panel_draws() {
        let mut st = state();
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| panel(ui, &mut st));
            });
            out.textures_delta.clear();
        }
    }

    /// Each fault of an object with another one inside shows one time.
    #[test]
    fn an_object_in_two_pieces_has_each_fault_once() {
        let mut h = crate::test_util::Harness::empty();
        let square = |r: f64, spacing_mm: f64| ObjectKind::Fill {
            outer: emb_geom::Path::rect(emb_geom::BBox::new(Point::new(-r, -r), Point::new(r, r))),
            holes: Vec::new(),
            params: emb_model::FillParams {
                spacing_mm,
                ..Default::default()
            },
        };
        let host = h.st.doc.edit("t", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let host = d.add_object(t, square(10.0, 0.15));
            let guest = d.add_object(t, square(2.0, 0.4));
            d.insert_into(host, emb_model::StitchPlace::at(Point::ZERO), &[guest]);
            host
        });
        let plan = h.st.plan_view().plan.clone();
        assert_eq!(plan.spans.iter().filter(|s| s.object == host).count(), 2);
        let info = h.st.design_info();
        let dense = info.issues.iter().filter(|i| i.text.contains("too high"));
        assert_eq!(dense.count(), 1, "{:?}", info.issues);
    }
}
