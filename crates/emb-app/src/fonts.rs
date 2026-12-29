//! The Fonts window (P4 Milestone 2): find a font, see a preview and its
//! size range, use it for the selected lettering, and convert a TrueType
//! font to an embroidery font (ADR 0016).

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use emb_geom::{BBox, Point};
use emb_model::{FontKind, FontRef, Letter, LetterStitch, Lettering, ObjectKind};

use crate::app::AppState;
use crate::background::{Go, Task};
use crate::i18n::tr;
use crate::lettering::{FontEntry, kind_name, relayout};

/// The text of the preview.
pub const PREVIEW_TEXT: &str = "AaBbCc Gg 123";

/// A font made ready for the preview.
#[derive(Debug, Clone)]
struct Preview {
    font: FontRef,
    letters: Vec<Letter>,
    range: Option<(f64, f64)>,
    /// Above this capital height the letters of the font sew as fills
    /// (ADR 0120), in mm.
    fills_from: Option<f64>,
    notes: String,
    /// The quality of an embroidery font (ADR 0115).
    quality: Option<emb_letter::quality::Quality>,
    /// The letters of a special font (P32, ADR 0342) as a design: with their
    /// threads and their foam.
    special: Option<(emb_letter::special::Special, emb_model::Design)>,
}

/// The form to make a special font (P32, ADR 0342).
#[derive(Debug, Clone)]
struct SpecialForm {
    source: FontRef,
    look: emb_letter::special::Look,
    name: String,
}

/// The form to convert a TrueType font.
#[derive(Debug, Clone)]
struct ConvertForm {
    source: FontRef,
    name: String,
    stitch: LetterStitch,
    /// Route the letters (few trims, ADR 0113). It takes longer.
    route: bool,
    /// How the columns are found (P32, ADR 0341).
    finder: emb_letter::stroke::Finder,
    /// The scripts that the font has besides Latin, and if the new font gets
    /// them (P32, ADR 0343).
    scripts: Vec<(emb_letter::scripts::Script, bool)>,
}

/// The steps of a conversion.
const STEP_LETTERS: usize = 0;
const STEP_ENDS: usize = 1;
const STEP_ROUTE: usize = 2;
const STEP_SCORE: usize = 3;

/// What the conversion does now, and how far it is (0 to 1; `None`:
/// not known).
fn progress_of(go: &Go) -> (&'static str, Option<f32>) {
    use std::sync::atomic::Ordering::Relaxed;
    match go.step.load(Relaxed) {
        STEP_LETTERS => (tr("Making the letters…"), None),
        STEP_ENDS => (tr("Making the ends of the columns…"), None),
        STEP_ROUTE => {
            let (done, all) = (go.done.load(Relaxed), go.total.load(Relaxed).max(1));
            (
                tr("Finding the sew order of the letters…"),
                Some(done as f32 / all as f32),
            )
        }
        _ => (tr("Measuring the quality…"), None),
    }
}

/// Converts `font` to an embroidery font, as the Convert button does: the
/// letters of `chars`; with `route` (and not for fill letters), the ends
/// of the columns reach the corners of the outline and each letter gets
/// its sew order with few trims, as the fonts of the program have (ADR
/// 0113, 0116); with the stitch type Auto, a letter that is better as a
/// fill becomes a fill (ADR 0119), and each letter gets its fill letter
/// for large lettering (ADR 0120); then the quality score. `Err` if the
/// user stopped it.
pub fn convert_font(
    font: &emb_letter::Font,
    name: &str,
    stitch: LetterStitch,
    route: bool,
    chars: &[char],
    progress: &Go,
) -> Result<emb_letter::EmbFont, String> {
    use std::sync::atomic::Ordering::Relaxed;
    let step = |n| {
        progress.step.store(n, Relaxed);
        emb_geom::progress::told();
    };
    let stopped = || -> Result<(), String> {
        if progress.stop.load(Relaxed) {
            Err(tr("The conversion was stopped.").to_string())
        } else {
            Ok(())
        }
    };
    step(STEP_LETTERS);
    let mut f = emb_letter::embfont::convert(font, name, "", stitch, chars);
    stopped()?;
    if route && !f.fill {
        step(STEP_ENDS);
        f.extend_ends(font);
        stopped()?;
        progress.total.store(f.letters_to_route(), Relaxed);
        step(STEP_ROUTE);
        f.route_until(&progress.done, &progress.stop, Some(font));
        stopped()?;
    }
    let scored = !f.fill && (route || stitch == LetterStitch::Auto);
    if scored {
        step(STEP_SCORE);
        if stitch == LetterStitch::Auto {
            f.choose_fills(font, &[]);
            // The fill letters for large lettering (ADR 0120).
            f.add_fill_letters(font);
        }
    }
    // The coordinates of the file (P21 Milestone 6: rounded when the font is
    // done, not before the tuning of the ends). As the font tool: after the
    // choice of the fill letters and before the score (the audit of P21:
    // the app rounded before that choice).
    f.round_letters();
    if scored {
        f.measure_quality(font);
    }
    Ok(f)
}

#[derive(Debug, Default)]
pub struct FontsWindow {
    pub open: bool,
    filter: String,
    /// Show one kind only.
    kind: Option<FontKind>,
    /// Show only the embroidery fonts for small text (P11 Milestone 2).
    small_text: bool,
    /// Show only the fill fonts (ADR 0117).
    pub large_text: bool,
    /// The list is in the order of the quality scores, the best first
    /// (ADR 0115); else in the order of the font library.
    pub by_quality: bool,
    selected: Option<FontRef>,
    preview: Option<Preview>,
    /// The letters of the preview sewn (ADR 0130), for a font, the dark
    /// mode and a width of the preview.
    sewn: Option<(FontRef, bool, u32, Option<Texture>)>,
    form: Option<ConvertForm>,
    special: Option<SpecialForm>,
    /// A conversion that runs in the background.
    job: Option<Receiver<Result<PathBuf, String>>>,
    /// The letters of a conversion that the background makes; the file is
    /// written here, and its path goes to `job`.
    converting: Option<Converting>,
    /// The progress of the conversion that runs.
    progress: Go,
    /// The notes of a conversion of an Ink/Stitch font (its license and
    /// what the converter could not keep).
    notes: Option<Receiver<Vec<String>>>,
}

/// See [`FontsWindow::converting`].
#[derive(Debug)]
struct Converting {
    made: Receiver<Result<emb_letter::EmbFont, String>>,
    dir: PathBuf,
    /// To [`FontsWindow::job`].
    saved: Sender<Result<PathBuf, String>>,
}

impl FontsWindow {
    /// Writes the file of a font that the background converted.
    fn save_converted(&mut self) {
        let Some(c) = self.converting.take() else { return };
        match c.made.try_recv() {
            Ok(font) => {
                let save = |f| {
                    emb_geom::fs::create_dir_all(&c.dir).map_err(|e| format!("{}: {e}", c.dir.display()))?;
                    save_font(&c.dir, f)
                };
                c.saved.send(font.and_then(save)).ok();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => self.converting = Some(c),
            // The background stopped with an error: `job` sees it, as
            // `saved` goes.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
        }
    }

    /// The pictures of the letters are made again (the letters changed).
    pub fn forget_pictures(&mut self) {
        self.preview = None;
        self.sewn = None;
    }

    /// Shows the details of `font` (as a click in the list does).
    pub fn select(&mut self, font: FontRef) {
        self.selected = Some(font);
        self.form = None;
        self.special = None;
    }

    /// Shows the form to make a special font from the embroidery font `font`.
    pub fn open_special(&mut self, font: FontRef) {
        let look = emb_letter::special::Look::Edge;
        self.special = Some(SpecialForm {
            name: format!("{} {}", font.family, tr(look.name())),
            source: font.clone(),
            look,
        });
        self.selected = Some(font);
    }

    /// Shows the form to convert the TrueType font `font` (as the button
    /// Convert to embroidery font does).
    pub fn open_convert(&mut self, font: FontRef) {
        self.form = Some(ConvertForm {
            name: font.label(),
            source: font.clone(),
            stitch: LetterStitch::Auto,
            route: true,
            finder: Default::default(),
            scripts: Vec::new(),
        });
        self.selected = Some(font);
    }
}

/// Writes the font `f`, which the user made, in the folder `dir`. A font that
/// is converted again takes the place of the one before. Another font of the
/// user with its name stays, and the new one gets a number (ADR 0328).
fn save_font(dir: &std::path::Path, mut f: emb_letter::EmbFont) -> Result<PathBuf, String> {
    f.own = true;
    let r = FontRef::embroidery(&f.family, &f.style);
    let other = crate::assets::files_in(crate::assets::AssetKind::Fonts, dir)
        .iter()
        .filter_map(|p| emb_letter::EmbFont::load_header(p).ok())
        .any(|h| FontRef::embroidery(&h.family, &h.style).same(&r) && h.notes != f.notes);
    if other {
        let made = crate::incoming::add_font(dir, f)?;
        return made.path.ok_or_else(|| made.name.clone());
    }
    let path = font_file(dir, &f.family, &f.style);
    f.save(&path)?;
    Ok(path)
}

/// A file in `dir` for the embroidery font `family` `style`: the name of
/// the font, with a number if the file of another font has that name. A font
/// that is converted again gets its file again.
fn font_file(dir: &std::path::Path, family: &str, style: &str) -> PathBuf {
    let stem = file_name(family);
    let mut n = 1;
    loop {
        let name = if n == 1 { stem.clone() } else { format!("{stem}-{n}") };
        let path = dir.join(format!("{name}.{}", emb_letter::embfont::FILE_EXTENSION));
        let taken = emb_geom::fs::there(&path)
            && emb_letter::embfont::EmbFont::load(&path).map_or(true, |f| f.family != family || f.style != style);
        if !taken {
            return path;
        }
        n += 1;
    }
}

/// A file name from a font name: letters (of each script), digits, '-' and
/// '_' only.
pub fn file_name(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            // Two names in Japanese were one file (the review of 2026-12-21).
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "font".into() } else { s }
}

impl AppState {
    /// Gives the selected lettering objects the font, as one undo step.
    /// Returns the number of objects that changed.
    pub fn use_font_for_selection(&mut self, font: &FontRef) -> usize {
        let ids = self.sel();
        let mut changed = Vec::new();
        for id in ids {
            let Some(ObjectKind::Lettering(l)) = self.doc.design().object(id).map(|o| o.kind.clone()) else {
                continue;
            };
            // Lettering from shapes has no font (ADR 0182).
            if l.from_shapes() {
                continue;
            }
            let mut n = (*l).clone();
            n.font = font.clone();
            if relayout(self, &mut n) {
                // The middle of the text stays in its place (ADR 0249).
                let moved = l.middle().and_then(|m| n.keep_middle(m));
                let old = self.fonts.get(&l.font);
                changed.push((id, n, moved, old));
            }
        }
        if changed.is_empty() {
            return 0;
        }
        let count = changed.len();
        let new = self.fonts.get(font);
        self.doc.edit(tr("Change font"), |d| {
            for (id, mut n, moved, old) in changed {
                // The threads and the foam of the font (P32, ADR 0340).
                if let Some(new) = &new {
                    let own = d.object(id).and_then(|o| d.thread(o.thread)).map(|t| t.color);
                    emb_letter::special::set_up(d, &mut n, own, new.source(), old.as_ref().map(|f| f.source()));
                }
                if let Some(o) = d.object_mut(id) {
                    o.kind = ObjectKind::Lettering(Box::new(n));
                    crate::lettering::move_ends(o, moved);
                }
            }
        });
        self.letter_font = font.clone();
        count
    }

    fn preview_of(&mut self, font: &FontRef) -> Option<Preview> {
        let any = self.fonts.get(font)?;
        let src = any.source();
        let l = Lettering::new(PREVIEW_TEXT, font.clone(), 10.0, Point::new(0.0, 0.0));
        let letters = emb_letter::layout(&l, src);
        let (notes, quality, fills_from) = match &any {
            emb_letter::AnyFont::Embroidery(e) => (e.notes.clone(), e.quality, e.fill_letters.map(|f| f.from_mm)),
            emb_letter::AnyFont::TrueType(t) => (t.copyright().unwrap_or_default(), None, None),
        };
        let range = src.size_range(LetterStitch::Auto);
        let special = src.special().map(|kind| {
            // At the smallest height of the font: its edges have the same
            // width at each height.
            let height = range.map_or(30.0, |(lo, _)| lo);
            let text = match kind {
                emb_letter::special::Special::Monogram => {
                    let right = char::from_u32(emb_letter::special::RIGHT_FORMS + 2).unwrap_or('C');
                    format!("aB{right}")
                }
                _ => PREVIEW_TEXT.to_string(),
            };
            let mut l = Lettering::new(&text, font.clone(), height, Point::new(0.0, 0.0));
            relayout(self, &mut l);
            let mut d = emb_model::Design::new("");
            emb_letter::special::set_up(&mut d, &mut l, None, src, None);
            let first = d.add_thread("", emb_model::Rgb(0, 0, 0));
            d.add_object(first, ObjectKind::Lettering(Box::new(l)));
            (kind, d)
        });
        Some(Preview {
            font: font.clone(),
            letters,
            range,
            fills_from,
            notes,
            quality,
            special,
        })
    }
}

/// The outline of a letter part as rings (filled even-odd): a fill, or a
/// satin column between its rails.
pub(crate) fn part_rings(part: &ObjectKind) -> Vec<Vec<Point>> {
    let ring =
        |path: &emb_geom::Path| -> Vec<Vec<Point>> { path.flatten(0.05).into_iter().map(|pl| pl.points).collect() };
    match part {
        ObjectKind::Satin { geometry, .. } => {
            let (a, b) = (ring(&geometry.rail_a), ring(&geometry.rail_b));
            let closed = geometry.rail_a.flatten(0.05).first().is_some_and(|p| p.closed);
            if closed {
                a.into_iter().chain(b).collect()
            } else {
                let mut r: Vec<Point> = a.into_iter().flatten().collect();
                r.extend(b.into_iter().flatten().rev());
                vec![r]
            }
        }
        ObjectKind::Fill { outer, holes, .. } => ring(outer).into_iter().chain(holes.iter().flat_map(ring)).collect(),
        ObjectKind::Applique { pieces, .. } => pieces
            .iter()
            .flat_map(|p| std::iter::once(&p.outer).chain(&p.holes))
            .flat_map(ring)
            .collect(),
        // The lines of an outline font: closed runs that are a stroke, not the
        // travel of a route.
        ObjectKind::Running { path, params } if params.border.is_some() || params.repeats >= 3 => {
            let half = params.border.as_ref().map_or(0.4, |b| b.width_mm / 2.0);
            let line = path
                .flatten(0.05)
                .into_iter()
                .filter(|p| p.closed && p.points.len() >= 3);
            line.flat_map(|p| {
                let area = [emb_geom::region::Region::new(p.points, Vec::new())];
                let side = |by| emb_geom::region::offset(&area, by, emb_geom::region::Join::Miter);
                [side(half), side(-half)]
            })
            .flatten()
            .map(|r| r.outer)
            .collect()
        }
        _ => Vec::new(),
    }
}

/// A texture of the window (it has no text form for `Debug`).
#[derive(Clone)]
struct Texture(egui::TextureHandle);

impl std::fmt::Debug for Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Texture")
    }
}

/// The letters `letters` sewn in `thread` on `fabric`, with the surface of
/// the 3D look (ADR 0130), at most `w` × `h` pixels.
fn sewn_letters(
    p: &Preview,
    thread: emb_model::Rgb,
    fabric: emb_model::Rgb,
    w: f64,
    h: f64,
) -> Option<emb_render::raster::Picture> {
    let mut d = match &p.special {
        Some((_, d)) => d.clone(),
        None => emb_model::Design::new(""),
    };
    match d.objects().first().map(|o| o.thread) {
        Some(first) => {
            if let Some(t) = d.threads.iter_mut().find(|t| t.id == first) {
                t.color = thread;
            }
        }
        None => {
            let t = d.add_thread("", thread);
            for part in p.letters.iter().flat_map(|l| l.parts.iter()) {
                d.add_object(t, part.clone());
            }
        }
    }
    let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
    if plan.stitches.stitch_count() == 0 {
        return None;
    }
    let segs = emb_render::segments(&plan.stitches);
    let b = emb_render::picture::area_of(&segs, &[], 0.6)?;
    let ppm = (w / b.width().max(1e-3)).min(h / b.height().max(1e-3)).min(20.0);
    let e = emb_render::picture::Embroidery::of_design(
        &d,
        &plan.stitches,
        plan.spans.iter().map(|s| (s.object, s.records.clone())),
        None,
    );
    Some(e.picture(
        b,
        ppm,
        &emb_render::raster::Look::three_d(None),
        Some(fabric),
        emb_render::picture::FULL_DETAIL,
        &|_| true,
    ))
}

/// The shapes of the letters, as screen rings (each part alone).
fn draw_letters(painter: &egui::Painter, rect: Rect, letters: &[Letter], color: Color32) {
    let Some(bb) = letters
        .iter()
        .flat_map(|l| l.parts.iter())
        .filter_map(ObjectKind::control_bbox)
        .reduce(BBox::union)
    else {
        return;
    };
    let pad = 8.0;
    let s = ((rect.width() - 2.0 * pad) as f64 / bb.width().max(1e-6))
        .min((rect.height() - 2.0 * pad) as f64 / bb.height().max(1e-6));
    let off = Vec2::new(
        (rect.width() - (bb.width() * s) as f32) / 2.0,
        (rect.height() - (bb.height() * s) as f32) / 2.0,
    );
    let to = |p: Point| rect.min + off + Vec2::new(((p.x - bb.min.x) * s) as f32, ((p.y - bb.min.y) * s) as f32);
    for part in letters.iter().flat_map(|l| l.parts.iter()) {
        let rings: Vec<Vec<Pos2>> = part_rings(part)
            .into_iter()
            .map(|r| r.into_iter().map(to).collect())
            .collect();
        painter.add(Shape::mesh(crate::applique::scanline_mesh(&rings, color, rect)));
    }
}

/// The Fonts window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    st.fonts_window.save_converted();
    // A finished conversion.
    let result = st.fonts_window.job.as_ref().and_then(|rx| match rx.try_recv() {
        Ok(r) => Some(r),
        Err(std::sync::mpsc::TryRecvError::Empty) => None,
        // The thread stopped because of an error.
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(tr(
            "The font could not be converted because of an error.",
        )
        .to_string())),
    });
    if let Some(result) = result {
        st.fonts_window.job = None;
        let notes = st.fonts_window.notes.take().and_then(|n| n.try_recv().ok());
        match result.and_then(|path| st.fonts.add_user_font(&path)) {
            Ok(r) => {
                st.message = crate::i18n::fill("Embroidery font {} is ready.", &[&(r.label())]);
                if let Some(lines) = notes {
                    st.notice = Some(crate::file::Notice {
                        title: tr("Ink/Stitch font converted").into(),
                        lines,
                    });
                }
                st.fonts_window.selected = Some(r.clone());
                st.fonts_window.preview = None;
                st.fonts_window.sewn = None;
                st.fonts_window.kind = None;
            }
            Err(e) => st.message = crate::i18n::fill("The font was not converted: {}", &[&e]),
        }
    }
    if st.fonts_window.job.is_some() {
        ctx.request_repaint_after(crate::clock::Duration::from_millis(200));
    }
    if !st.fonts_window.open {
        return;
    }
    st.fonts.start_scan();
    let mut open = true;
    crate::dock::docked(
        crate::kit::Window::new(tr("Fonts")).id(egui::Id::new("Fonts")),
        ctx,
        egui::Id::new("Fonts"),
        st.canvas_rect,
    )
    .open(&mut open)
    .default_size([620.0, 420.0])
    .show(ctx, |ui| {
        crate::kit::row(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.fonts_window.filter)
                    .hint_text(tr("Search"))
                    .desired_width(180.0),
            );
            let w = &mut st.fonts_window;
            crate::kit::choice(
                ui,
                &mut w.kind,
                &[
                    (None, tr("All"), ""),
                    (Some(FontKind::Embroidery), tr("Embroidery"), ""),
                    (Some(FontKind::TrueType), tr("TrueType"), ""),
                ],
            );
            ui.checkbox(&mut w.small_text, tr("For small text"))
                .on_hover_text(tr("Embroidery fonts for letters from 4 mm high."));
            ui.checkbox(&mut w.large_text, tr("For large text")).on_hover_text(tr(
                "Fill fonts: the letters sew as fills, not as satin columns. For letters from 15 mm high.",
            ));
            if !st.fonts.scanned {
                ui.weak(tr("Finding the fonts of this computer…"));
            }
        });
        crate::kit::row(ui, |ui| {
            let w = &mut st.fonts_window;
            ui.label(tr("Sort by"));
            crate::kit::choice(
                ui,
                &mut w.by_quality,
                &[
                    (false, tr("Name"), ""),
                    (
                        true,
                        tr("Quality"),
                        tr(
                            "The embroidery fonts with the best quality score first. The score says how well the letters \
                 of a font sew.",
                        ),
                    ),
                ],
            );
            if ui
                .button(tr("More Fonts…"))
                .on_hover_text(tr(
                    "Open the page of the program on the internet. The font packages there have more \
                     embroidery fonts. Add a package with File > My Assets > Import a package.",
                ))
                .clicked()
            {
                crate::update::open_releases_page(st);
            }
            crate::web::font_buttons(ui);
            if ui
                .add_enabled(st.fonts_window.job.is_none(), egui::Button::new(tr("Ink/Stitch Font…")))
                .on_hover_text(tr(
                    "Convert a lettering font of Ink/Stitch to an embroidery font: choose its folder (with \
                     font.json). Check that the license of the font lets you use it.",
                ))
                .clicked()
            {
                let dialog = crate::dialog::FileDialog::new()
                    .set_title(tr("Folder of an Ink/Stitch font"))
                    .set_directory(st.dialog_dir());
                crate::dialog::open_folder_then(dialog, st, start_inkstitch_convert);
            }
        });
        ui.separator();
        if crate::kit::on_phone(ctx) {
            ui.scope(|ui| {
                ui.set_max_height(230.0);
                list(ui, st);
            });
            ui.separator();
            details(ui, st);
        } else {
            ui.columns(2, |cols| {
                list(&mut cols[0], st);
                details(&mut cols[1], st);
            });
        }
    });
    st.fonts_window.open = open;
}

fn list(ui: &mut egui::Ui, st: &mut AppState) {
    let filter = st.fonts_window.filter.to_lowercase();
    let kind = st.fonts_window.kind;
    let large = st.fonts_window.large_text;
    let mut entries: Vec<FontEntry> = (st.fonts.entries.iter())
        .filter(|e| kind.is_none_or(|k| e.font.kind == k) && (e.fill || !large))
        .filter(|e| e.font.label().to_lowercase().contains(&filter))
        .cloned()
        .collect();
    if st.fonts_window.small_text {
        entries.retain(|e| is_small_text(st, &e.font));
    }
    if st.fonts_window.by_quality {
        by_quality(&mut entries);
    }
    // Only the rows that show: a computer can have more than a thousand
    // fonts.
    let area = egui::ScrollArea::vertical()
        .id_salt("font_list")
        .auto_shrink([false, true]);
    let mut budget = crate::lettering::SAMPLES_PER_FRAME;
    let mut pending = false;
    area.show_rows(ui, crate::lettering::FONT_CARD, entries.len(), |ui, range| {
        for e in &entries[range] {
            let f = &e.font;
            let on = st.fonts_window.selected.as_ref().is_some_and(|s| s.same(f));
            let sample = st.fonts.sample(&f.family, f.kind, &mut budget);
            pending |= sample.is_none();
            // The font is open now: the sample has it.
            // (A page reads one font in a frame.)
            let read = !crate::web::ON || st.fonts.is_loaded(f);
            let wait = !read && budget == 0;
            let small = sample.is_some() && !wait && is_small_text(st, f);
            if !read && st.fonts.is_loaded(f) {
                budget = 0;
            }
            pending |= wait;
            let about = about_font(e, small);
            let label = f.label();
            let r = crate::lettering::font_card(ui, &label, sample.flatten().as_deref(), on, Some(&about));
            if r.clicked() {
                st.fonts_window.select(f.clone());
            }
        }
    });
    if pending {
        ui.ctx().request_repaint();
    }
}

/// The line under a font of the list: its name, how well it sews, and the
/// letters that it is for.
fn about_font(e: &FontEntry, small: bool) -> String {
    let mut parts = vec![e.font.label()];
    match e.score {
        Some(score) => parts.push(quality_name(score).into()),
        None => parts.push(kind_name(e.font.kind).into()),
    }
    if small {
        parts.push(tr("for small text").into());
    }
    if e.fill {
        parts.push(tr("for large text").into());
    }
    parts.join("  ·  ")
}

/// A quality score in two words (ADR 0255).
pub fn quality_name(score: u8) -> &'static str {
    if score >= emb_letter::quality::BUNDLE {
        tr("best quality")
    } else if score >= emb_letter::quality::LIMIT {
        tr("good quality")
    } else {
        tr("some faults")
    }
}

/// Puts the fonts in the order of their quality scores, the best first; the
/// fonts with no score (the TrueType fonts) come last. The fill fonts (ADR
/// 0117) come after the fonts with satin letters: their score has other
/// measures, and it is high for each of them. Fonts with the same score
/// keep their order.
fn by_quality(fonts: &mut [FontEntry]) {
    fonts.sort_by_key(|e| {
        (
            e.score.is_none(),
            e.fill,
            std::cmp::Reverse(e.score.map_or(-1, i32::from)),
        )
    });
}

/// What a quality score says, in one sentence (ADR 0115).
pub fn quality_text(score: u8) -> &'static str {
    if score >= emb_letter::quality::BUNDLE {
        tr("The letters sew well.")
    } else if score >= emb_letter::quality::LIMIT {
        tr("The letters sew well. Some have small faults: look at the test sheet before you sew much text.")
    } else {
        tr("Below the limit of the program: some letters have parts with no stitches.")
    }
}

/// The quality of an embroidery font: the score, what it says, and the
/// measures behind it (`fill`: the measures of a fill font, ADR 0117).
fn quality_ui(ui: &mut egui::Ui, q: &emb_letter::quality::Quality, fill: bool) {
    let color = if q.passes() {
        ui.visuals().text_color()
    } else {
        ui.visuals().warn_fg_color
    };
    crate::kit::row(ui, |ui| {
        ui.colored_label(color, crate::i18n::fill("Quality: {}", &[&quality_name(q.score)]))
            .on_hover_text(crate::i18n::fill("Quality score: {} of 100", &[&q.score]));
        ui.add(
            egui::ProgressBar::new(f32::from(q.score) / 100.0)
                .desired_width(90.0)
                .desired_height(8.0),
        );
    });
    ui.add(egui::Label::new(quality_text(q.score)).wrap());
    let pct = |v: f64| format!("{:.0}", v * 100.0);
    let measures = if fill {
        crate::i18n::fill(
            "The stitches cover {} % of the shapes of the letters. At the smallest size, {} % of the \
             area of the letters is too narrow for a fill.",
            &[&pct(q.coverage), &pct(q.narrow)],
        )
    } else {
        crate::i18n::fill(
            "The stitches cover {} % of the shapes of the letters. At the smallest size, {} % of the \
             columns are too narrow. At the largest size, {} % of the columns have stitches that are \
             too long.",
            &[&pct(q.coverage), &pct(q.narrow), &pct(q.long)],
        )
    };
    ui.add(egui::Label::new(egui::RichText::new(measures).small().weak()).wrap());
    if !fill {
        // The other measures of the score (ADR 0119).
        let mut more = crate::i18n::fill(
            "The stitches outside the shapes are {} % of the area of the letters. {} % of the area has two \
             layers of stitches.",
            &[&pct(q.outside), &pct(q.overlap)],
        );
        if q.fills > 0.0 {
            more.push(' ');
            more.push_str(&crate::i18n::fill(
                "{} % of the letters are fills: columns do not sew them well.",
                &[&pct(q.fills)],
            ));
        }
        ui.add(egui::Label::new(egui::RichText::new(more).small().weak()).wrap());
    }
}

/// True for an embroidery font for small text.
fn is_small_text(st: &mut AppState, f: &FontRef) -> bool {
    f.kind == FontKind::Embroidery
        && matches!(st.fonts.get(f), Some(emb_letter::AnyFont::Embroidery(e)) if e.small_text)
}

fn details(ui: &mut egui::Ui, st: &mut AppState) {
    let Some(sel) = st.fonts_window.selected.clone() else {
        ui.weak(tr("Select a font to see a preview."));
        return;
    };
    if st.fonts_window.preview.as_ref().is_none_or(|p| !p.font.same(&sel)) {
        st.fonts_window.preview = st.preview_of(&sel);
    }
    if st.fonts.want(&sel) {
        ui.weak(crate::lettering::no_font(st, &sel));
        return;
    }
    let Some(p) = st.fonts_window.preview.clone() else {
        ui.weak(tr("This font cannot be read."));
        return;
    };
    ui.strong(sel.label());
    ui.weak(match sel.kind {
        FontKind::Embroidery => tr("Embroidery font: the letters are ready-made embroidery objects."),
        FontKind::TrueType => tr("TrueType font: the letters are made from the outlines."),
    });
    if is_small_text(st, &sel) {
        ui.label(tr("For small text: letters from 4 mm high."));
    }
    if st.fonts.is_tuned(&sel) {
        ui.label(tr("Tuned: each letter of this font was checked."));
    }
    let fill = st.fonts.is_fill(&sel);
    if fill {
        ui.label(tr(
            "Fill font: the letters sew as fills. For large text and for heavy letters.",
        ));
    }
    if let Some((kind, _)) = &p.special {
        ui.add(egui::Label::new(special_text(*kind)).wrap());
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 90.0), egui::Sense::hover());
    let back = ui.visuals().extreme_bg_color;
    ui.painter().rect_filled(rect, 4.0, back);
    // The letters sewn (ADR 0130); their outlines while they are not.
    let dark = ui.visuals().dark_mode;
    let width = rect.width().round() as u32;
    let fw = &mut st.fonts_window;
    if fw
        .sewn
        .as_ref()
        .is_none_or(|(f, d, w, _)| !f.same(&sel) || *d != dark || *w != width)
    {
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let text = ui.visuals().text_color();
        let (w, h) = (
            f64::from(rect.width() - 16.0) * ppp,
            f64::from(rect.height() - 12.0) * ppp,
        );
        let rgb = |c: Color32| emb_model::Rgb(c.r(), c.g(), c.b());
        let texture = sewn_letters(&p, rgb(text), rgb(back), w, h).map(|pic| {
            let image = egui::ColorImage::from_rgba_unmultiplied([pic.width as usize, pic.height as usize], &pic.rgba);
            Texture(crate::resources::load_texture(
                ui.ctx(),
                "font-preview",
                image,
                egui::TextureOptions::LINEAR,
            ))
        });
        fw.sewn = Some((sel.clone(), dark, width, texture));
    }
    match fw.sewn.as_ref().and_then(|(_, _, _, t)| t.clone()) {
        Some(Texture(t)) => {
            let ppp = ui.ctx().pixels_per_point();
            let size = t.size_vec2() / ppp;
            let r = Rect::from_center_size(rect.center(), size);
            ui.painter().image(
                t.id(),
                r,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => draw_letters(ui.painter(), rect, &p.letters, ui.visuals().text_color()),
    }
    if let Some((lo, hi)) = p.range {
        ui.label(crate::i18n::fill(
            "Size range: {} (capital height)",
            &[&crate::workspace::units().fmt_range(lo, hi, 0)],
        ));
    }
    if let Some(from) = p.fills_from {
        ui.add(
            egui::Label::new(crate::i18n::fill(
                "Up to {} the letters sew as satin columns, above it as fills.",
                &[&crate::workspace::units().fmt_dec(from, 0)],
            ))
            .wrap(),
        );
    }
    match &p.quality {
        Some(q) => quality_ui(ui, q, fill),
        None if sel.kind == FontKind::Embroidery && p.special.is_none() => {
            ui.weak(tr(
                "No quality score: this version of the program did not convert the font.",
            ));
        }
        None => {}
    }
    if !p.notes.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(&p.notes).small().weak()).wrap());
    }
    ui.separator();
    let has_lettering = st.sel().into_iter().any(|id| {
        st.doc
            .design()
            .object(id)
            .is_some_and(|o| matches!(o.kind, ObjectKind::Lettering(_)))
    });
    if crate::kit::main_button(ui, has_lettering, tr("Use for the Selected Lettering"))
        .on_disabled_hover_text(tr("Select a lettering object first."))
        .clicked()
    {
        let n = st.use_font_for_selection(&sel);
        st.message = crate::i18n::fill(
            "{} uses {}.",
            &[
                &(if n == 1 { tr("1 object") } else { tr("The objects") }),
                &(sel.label()),
            ],
        );
    }
    if ui
        .button(tr("Test Sheet…"))
        .on_hover_text(tr(
            "Make a new design with all letters of this font at its smallest, middle and largest size.",
        ))
        .clicked()
    {
        st.open_font_sheet(Some(sel.clone()));
    }
    if sel.kind == FontKind::TrueType {
        convert_ui(ui, st, &sel);
    } else if p.special.is_none() {
        special_ui(ui, st, &sel);
    }
}

/// What a special font is for (P32, ADR 0342).
fn special_text(kind: emb_letter::special::Special) -> &'static str {
    use emb_letter::special::Special;
    match kind {
        Special::Outline => tr("Outline font: the letters are lines along their edge."),
        Special::TwoColor => {
            tr("Two-color font: lettering in it has a second thread, Letter color 1 in the properties.")
        }
        Special::Foam => tr("Foam font: wide columns for a sheet of foam. Lettering in it has the setting for foam."),
        Special::Applique => tr(
            "Appliqué font: the letters are fabric with a satin cover. The machine stops to put and to cut the fabric.",
        ),
        Special::Monogram => {
            tr("Monogram font: three letters make a circle or a diamond. Use it in the Monogram window.")
        }
    }
}

/// The form to make a special font from the embroidery font `sel` (P32, ADR
/// 0342).
fn special_ui(ui: &mut egui::Ui, st: &mut AppState, sel: &FontRef) {
    use emb_letter::special::Look;
    if st.fonts_window.job.is_some() {
        crate::kit::row(ui, |ui| {
            ui.spinner();
            ui.label(tr("Making the letters…"));
        });
        return;
    }
    let Some(form) = st.fonts_window.special.as_mut().filter(|f| f.source.same(sel)) else {
        if ui
            .button(tr("Make a Special Font…"))
            .on_hover_text(tr(
                "Make a font with an outline, two colors, foam, appliqué or the forms of a monogram from the letters of this font.",
            ))
            .clicked()
        {
            st.fonts_window.open_special(sel.clone());
        }
        return;
    };
    ui.strong(tr("Make a special font"));
    crate::kit::row(ui, |ui| {
        ui.label(tr("Look"));
        let before = form.look;
        egui::ComboBox::from_id_salt("special_look")
            .selected_text(tr(form.look.name()))
            .show_ui(ui, |ui| {
                for l in Look::ALL {
                    ui.selectable_value(&mut form.look, l, tr(l.name()));
                }
            });
        // The name goes with the look until the user writes one.
        if form.look != before && form.name == format!("{} {}", sel.family, tr(before.name())) {
            form.name = format!("{} {}", sel.family, tr(form.look.name()));
        }
    });
    crate::kit::row(ui, |ui| {
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut form.name);
    });
    let form = form.clone();
    let name = form.name.trim().to_string();
    let taken = st
        .fonts
        .entries
        .iter()
        .any(|e| e.font.kind == FontKind::Embroidery && e.font.family.trim().eq_ignore_ascii_case(&name));
    if taken {
        ui.colored_label(ui.visuals().warn_fg_color, tr("There is a font with this name."));
    }
    let Some(dir) = crate::lettering::user_fonts_dir() else {
        ui.weak(tr("There is no folder for user fonts."));
        return;
    };
    crate::kit::row(ui, |ui| {
        if crate::kit::main_button(ui, !name.is_empty() && !taken, tr("Make the Font")).clicked() {
            start_special(st, &form, dir);
        }
        if crate::kit::button(ui, tr("Cancel")).clicked() {
            st.fonts_window.special = None;
        }
    });
}

/// Makes the special font of `form` in the folder `dir`, in a thread.
fn start_special(st: &mut AppState, form: &SpecialForm, dir: PathBuf) {
    let Some(emb_letter::AnyFont::Embroidery(font)) = st.fonts.get(&form.source) else {
        st.message = tr("The font cannot be read.").into();
        return;
    };
    let (tx, rx) = channel();
    st.fonts_window.job = Some(rx);
    st.fonts_window.special = None;
    let (look, name) = (form.look, form.name.trim().to_string());
    crate::background::spawn(move || {
        let run = || -> Result<PathBuf, String> {
            let f = emb_letter::special::make(&font, look, &name)?;
            emb_geom::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            save_font(&dir, f)
        };
        tx.send(run()).ok();
    });
}

fn convert_ui(ui: &mut egui::Ui, st: &mut AppState, sel: &FontRef) {
    if st.fonts_window.job.is_some() {
        crate::kit::row(ui, |ui| {
            ui.spinner();
            ui.label(tr("Converting…"));
        });
        let (what, part) = progress_of(&st.fonts_window.progress);
        ui.label(what);
        if let Some(part) = part {
            ui.add(egui::ProgressBar::new(part).desired_width(220.0).show_percentage());
        }
        if ui
            .button(tr("Stop"))
            .on_hover_text(tr("Stop the conversion. No font is made."))
            .clicked()
        {
            st.fonts_window
                .progress
                .stop
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        return;
    }
    let Some(form) = st.fonts_window.form.as_mut().filter(|f| f.source.same(sel)) else {
        if ui
            .button(tr("Convert to embroidery font…"))
            .on_hover_text(tr("Make an embroidery font from this font, with a size range."))
            .clicked()
        {
            let source = st.fonts.get(sel);
            st.fonts_window.open_convert(sel.clone());
            if let (Some(f), Some(any)) = (st.fonts_window.form.as_mut(), source) {
                let src = any.source();
                f.scripts = emb_letter::scripts::Script::ALL
                    .into_iter()
                    .filter(|s| s.letters().iter().all(|c| src.letter(*c).is_some()))
                    .map(|s| (s, false))
                    .collect();
            }
        }
        return;
    };
    ui.strong(tr("Convert to embroidery font"));
    crate::kit::row(ui, |ui| {
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut form.name);
    });
    crate::kit::row(ui, |ui| {
        ui.label(tr("Stitch type"));
        crate::kit::choice(
            ui,
            &mut form.stitch,
            &[
                (LetterStitch::Auto, tr("Automatic"), ""),
                (LetterStitch::Satin, tr("Satin"), ""),
                (LetterStitch::Fill, tr("Fill"), ""),
            ],
        );
    });
    ui.add_enabled(
        form.stitch != LetterStitch::Fill,
        egui::Checkbox::new(&mut form.route, tr("Few trims")),
    )
    .on_hover_text(tr(
        "Find the sew order of each letter with the fewest trims: the needle goes from one stroke to the next \
         one under the stitches, and the columns reach the corners. The conversion takes longer: some seconds on a fast computer, \
         a minute or more on a slow one.",
    ))
    .on_disabled_hover_text(tr("A fill letter is one fill: it needs no sew order."));
    if !form.scripts.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Also the letters of"));
            for (s, on) in &mut form.scripts {
                ui.checkbox(on, tr(s.name())).on_hover_text(tr(
                    "A test: people who read this script have not checked its letters yet. Look at the test sheet before you sew.",
                ));
            }
        });
    }
    if form.stitch != LetterStitch::Fill {
        strokes_ui(ui, &mut form.finder);
    }
    ui.add(
        egui::Label::new(
            egui::RichText::new(tr(
                "Check that the license of the font lets you change it. An OFL font with a Reserved \
                 Font Name needs a new name.",
            ))
            .small()
            .weak(),
        )
        .wrap(),
    );
    let form = form.clone();
    let Some(dir) = crate::lettering::user_fonts_dir() else {
        ui.weak(tr("There is no folder for user fonts."));
        return;
    };
    crate::kit::row(ui, |ui| {
        if crate::kit::main_button(ui, !form.name.trim().is_empty(), tr("Convert")).clicked() {
            start_convert(st, form, dir);
        }
        if crate::kit::button(ui, tr("Cancel")).clicked() {
            st.fonts_window.form = None;
        }
    });
}

/// The settings for the columns of a conversion (P32, ADR 0341), folded: the
/// standard settings are right for most fonts.
fn strokes_ui(ui: &mut egui::Ui, f: &mut emb_letter::stroke::Finder) {
    use emb_letter::stroke::Finder;
    crate::kit::folded(ui, tr("Strokes"))
        .id_salt("convert_strokes")
        .show(ui, |ui| {
            ui.checkbox(&mut f.plain_serifs, tr("Serifs without columns")).on_hover_text(tr(
                "Small serifs are a part of the end of their stroke. Off: a serif gets a column of its own where the letter has room for one.",
            ));
            crate::kit::row(ui, |ui| {
                crate::kit::field(ui, tr("Break angle")).on_hover_text(tr(
                    "A stroke becomes two columns where it turns more than this angle. A small angle gives more columns, a large angle gives columns that go round the corner.",
                ));
                ui.add(
                    crate::workspace::drag(&mut f.break_deg)
                        .range(Finder::BREAK_DEG)
                        .speed(1.0)
                        .suffix("°"),
                );
            });
            ui.checkbox(&mut f.mitre, tr("Mitre corners")).on_hover_text(tr(
                "Two columns that break at a corner end on the line that halves the corner. Off: one column ends on the side of the other one.",
            ));
            crate::kit::row(ui, |ui| {
                crate::kit::field(ui, tr("Overlap")).on_hover_text(tr(
                    "How far a column goes into another one where they meet, as a part of its width. More overlap closes gaps that pull opens.",
                ));
                let mut percent = f.overlap * 100.0;
                let range = Finder::OVERLAP.start() * 100.0..=Finder::OVERLAP.end() * 100.0;
                if ui
                    .add(crate::workspace::drag(&mut percent).range(range).speed(0.5).suffix(" %"))
                    .changed()
                {
                    f.overlap = percent / 100.0;
                }
            });
            if *f != Finder::default() && ui.small_button(tr("Standard settings")).clicked() {
                *f = Finder::default();
            }
        });
}

/// Converts the font of Ink/Stitch in `folder` into the folder of user
/// fonts, in a thread (ADR 0136); the notes of the converter show in a
/// notice.
pub fn start_inkstitch_convert(st: &mut AppState, folder: PathBuf) {
    let Some(dir) = crate::lettering::user_fonts_dir() else {
        st.message = tr("There is no folder for user fonts.").into();
        return;
    };
    if !emb_letter::inkstitch::is_inkstitch_font(&emb_letter::inkstitch::font_folder(&folder)) {
        st.notice = Some(crate::file::Notice {
            title: "Not an Ink/Stitch font".into(),
            lines: vec![
                folder.display().to_string(),
                tr("The folder has no font.json of an Ink/Stitch font.").to_string(),
            ],
        });
        return;
    }
    let (tx, rx) = channel();
    st.fonts_window.job = Some(rx);
    st.fonts_window.form = None;
    st.fonts_window.progress = Go::default();
    let (ntx, nrx) = channel();
    st.fonts_window.notes = Some(nrx);
    crate::background::spawn(move || {
        let run = || -> Result<PathBuf, String> {
            let c = emb_letter::inkstitch::convert_inkstitch_font(&folder)?;
            emb_geom::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let mut made = crate::incoming::Imported::default();
            let font = crate::incoming::add_font(&dir, c.font)?;
            let path = font.path.clone().ok_or_else(|| font.name.clone())?;
            made.take(Ok(font));
            let mut lines = made.lines(crate::assets::AssetKind::Fonts);
            lines.push(crate::i18n::fill("License: {}", &[&c.license]));
            lines.extend(c.warnings);
            ntx.send(lines).ok();
            Ok(path)
        };
        tx.send(run()).ok();
    });
}

fn start_convert(st: &mut AppState, form: ConvertForm, dir: PathBuf) {
    let Some(emb_letter::AnyFont::TrueType(font)) = st.fonts.get(&form.source) else {
        st.message = tr("The font cannot be read.").into();
        return;
    };
    let font = font.with_finder(form.finder);
    let mut chars = emb_letter::embfont::default_chars();
    chars.extend(form.scripts.iter().filter(|(_, on)| *on).flat_map(|(s, _)| s.chars()));
    let task = ConvertTask {
        font: font.parcel(),
        name: form.name.trim().to_string(),
        stitch: form.stitch,
        route: form.route,
        chars,
    };
    st.fonts_window.form = None;
    let progress = Go::default();
    st.fonts_window.progress = progress.clone();
    match crate::background::start(task, &progress, || ()) {
        Ok(made) => {
            let (saved, rx) = channel();
            st.fonts_window.job = Some(rx);
            st.fonts_window.converting = Some(Converting { made, dir, saved });
        }
        Err(e) => st.message = e.to_string(),
    }
}

/// The conversion of a font of the computer in the background.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ConvertTask {
    font: emb_letter::FontParcel,
    name: String,
    stitch: LetterStitch,
    route: bool,
    chars: Vec<char>,
}

impl Task for ConvertTask {
    const NAME: &'static str = "convert-font";
    type Out = Result<emb_letter::EmbFont, String>;

    fn run(self, go: &Go) -> Self::Out {
        let font = emb_letter::Font::of_parcel(self.font).map_err(|e| e.to_string())?;
        convert_font(&font, &self.name, self.stitch, self.route, &self.chars, go)
    }

    fn stopped() -> Option<Self::Out> {
        Some(Err(tr("The conversion was stopped.").to_string()))
    }
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;
    use crate::lettering::LetteringDialog;

    #[test]
    fn the_fonts_for_small_text_are_marked() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        // The test is on the reference machine.
        st.start_on_machine("husqvarna_topaz20", None);
        let entries: Vec<FontRef> = st.fonts.entries.iter().map(|e| e.font.clone()).collect();
        let small: Vec<String> = entries
            .iter()
            .filter(|f| is_small_text(&mut st, f))
            .map(|f| f.label())
            .collect();
        assert_eq!(small.len(), 4, "{small:?}");
        assert!(small.iter().any(|s| s.contains("Atkinson Hyperlegible")), "{small:?}");
        let bundled = entries.iter().filter(|f| f.kind == FontKind::Embroidery).count();
        assert!(bundled >= 30, "all bundled embroidery fonts are in the list: {bundled}");
    }

    #[test]
    fn the_fonts_have_quality_scores_and_sort_by_them() {
        let st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        // The fonts of the program (the font library can also have the
        // fonts of the user of this computer).
        let embroidery: Vec<FontRef> = emb_letter::bundled::EMBROIDERY
            .iter()
            .map(|(family, _)| FontRef::embroidery(family, ""))
            .collect();
        // Each bundled embroidery font has a score of the limit or more;
        // a TrueType font has none.
        for f in &embroidery {
            let score = st.fonts.score(f).unwrap_or_else(|| panic!("{}", f.label()));
            assert!(score >= emb_letter::quality::LIMIT, "{}: {score}", f.label());
        }
        assert_eq!(st.fonts.score(&FontRef::new("Lato", "Bold")), None);
        assert_eq!(st.fonts.score(&FontRef::embroidery("Varsity", "")), Some(98));
        // By quality: the best first, the fonts with no score last.
        let entry = |f: &FontRef| st.fonts.entries.iter().find(|e| e.font.same(f)).unwrap().clone();
        let mut all: Vec<FontEntry> = embroidery.iter().map(entry).collect();
        all.insert(3, entry(&FontRef::new("Lato", "Bold")));
        by_quality(&mut all);
        let all: Vec<FontRef> = all.into_iter().map(|e| e.font).collect();
        let scores: Vec<Option<u8>> = all.iter().map(|f| st.fonts.score(f)).collect();
        assert!(scores.last().unwrap().is_none());
        // The fill fonts are a group of their own after the fonts with
        // satin letters, the best first in each group.
        let first_fill = all.iter().position(|f| st.fonts.is_fill(f)).unwrap();
        assert_eq!(scores[0], scores[..first_fill].iter().flatten().max().copied());
        assert_eq!(first_fill, emb_letter::bundled::P17_EMBROIDERY);
        assert!(all[first_fill..all.len() - 1].iter().all(|f| st.fonts.is_fill(f)));
        for group in [&scores[..first_fill], &scores[first_fill..]] {
            assert!(group.windows(2).all(|w| w[0] >= w[1]), "{scores:?}");
        }
        // The three texts of a score.
        let texts = [quality_text(90), quality_text(70), quality_text(50)];
        assert!(texts[0] != texts[1] && texts[1] != texts[2]);
        assert!(texts[2].contains("limit"));
    }

    #[test]
    fn the_preview_has_the_quality_of_the_font() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let p = st.preview_of(&FontRef::embroidery("Block Sans", "")).unwrap();
        let q = p.quality.expect("a bundled embroidery font has a quality");
        assert_eq!(Some(q.score), st.fonts.score(&p.font));
        assert!(q.coverage > 0.95 && q.narrow < 0.1 && q.long < 0.1, "{q:?}");
        assert!(st.preview_of(&FontRef::new("Lato", "Bold")).unwrap().quality.is_none());
        // A font that the user converts gets its score, and the list has it.
        let dir = std::env::temp_dir().join(format!("emb-score-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = emb_letter::bundled::font("Lato", "Bold").unwrap();
        let chars: Vec<char> = "ABCabc123".chars().collect();
        let f = emb_letter::embfont::convert(&source, "My Sans", "", LetterStitch::Auto, &chars);
        assert!(f.quality.is_some());
        f.save(&dir.join("my-sans.embfont")).unwrap();
        // An alphabet made by hand has no score.
        emb_letter::EmbFont::empty("My Hand", "")
            .save(&dir.join("my-hand.embfont"))
            .unwrap();
        st.fonts.add_user_fonts(&dir);
        assert_eq!(
            st.fonts.score(&FontRef::embroidery("My Sans", "")),
            f.quality.map(|q| q.score)
        );
        assert_eq!(st.fonts.score(&FontRef::embroidery("My Hand", "")), None);
        std::fs::remove_dir_all(dir).ok();
    }

    /// The font packages of the repository (ADR 0115,
    /// `tools/make-embroidery-fonts.py`): each font reads, has its license
    /// text and a quality score of the limit or more, and is not a font of
    /// the program. The package of the fonts of earlier versions has the
    /// fonts that were below the limit when they left the program
    /// (`BELOW_LIMIT` of the tool: no limit for them).
    #[test]
    fn the_font_packages_have_fonts_above_the_limit() {
        use emb_letter::quality::LIMIT;
        let dir = std::path::Path::new("../../data/font-packages");
        let mut families: Vec<String> = Vec::new();
        for (name, count) in [
            // Forty fonts came into the program on 2026-12-07 (ADR 0185),
            // and the package of hand fonts had no font left.
            ("sans", 5),
            ("display", 9),
            ("serif", 3),
            ("script", 11),
            ("earlier", 1),
        ] {
            let path = dir.join(format!("shokujodx-fonts-{name}.zip"));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let files = crate::share::unzip(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            let readme = files.iter().find(|(n, _)| n == "README.txt").expect("README.txt");
            assert!(String::from_utf8_lossy(&readme.1).contains("Import a package"));
            let fonts: Vec<&(String, Vec<u8>)> = files.iter().filter(|(n, _)| n.ends_with(".embfont")).collect();
            assert_eq!(fonts.len(), count, "{name}");
            for (file, bytes) in fonts {
                let stem = file
                    .strip_prefix("fonts/")
                    .and_then(|f| f.strip_suffix(".embfont"))
                    .unwrap_or_else(|| panic!("{name}: {file}"));
                let font = emb_letter::EmbFont::from_json(&String::from_utf8_lossy(bytes))
                    .unwrap_or_else(|e| panic!("{name}: {file}: {e}"));
                assert_eq!(file_name(&font.family), stem, "{name}: {file}");
                assert!(font.letters.len() > 150, "{name}: {file}");
                let license = files
                    .iter()
                    .find(|(n, _)| *n == format!("fonts/{stem}-OFL.txt"))
                    .unwrap_or_else(|| panic!("{name}: no license text of {stem}"));
                assert!(String::from_utf8_lossy(&license.1).contains("SIL OPEN FONT LICENSE"));
                assert!(font.notes.contains("Converted from"), "{name}: {file}");
                let q = font.quality.unwrap_or_else(|| panic!("{name}: {file} has no score"));
                // A font keeps its place when a change of the converter
                // changes its score (ADR 0116): a font of a package can
                // have a score of BUNDLE or more, and a font of earlier
                // versions can have any score (after P21 the owner brought
                // back the three that had more than 85; Great Vibes, 75,
                // stays).
                if name == "earlier" {
                    assert!(emb_letter::bundled::EARLIER.contains(&font.family.as_str()), "{file}");
                } else {
                    assert!(q.score >= LIMIT, "{file}: {q:?}");
                }
                assert!(
                    emb_letter::bundled::embroidery(&font.family).is_none(),
                    "{} is a font of the program",
                    font.family
                );
                assert!(!families.contains(&font.family), "{} is in two packages", font.family);
                families.push(font.family.clone());
            }
        }
        assert_eq!(families.len(), 29);
        assert!(
            emb_letter::bundled::EARLIER
                .iter()
                .all(|f| families.iter().any(|x| x == f))
        );
    }

    /// The packages of P32: the special fonts (ADR 0342) and the fonts with
    /// Greek and Cyrillic letters (ADR 0343). Each reads, has its license text
    /// and what its kind needs.
    #[test]
    fn the_packages_of_special_fonts() {
        use emb_letter::LetterSource;
        use emb_letter::special::{RIGHT_FORMS, Special};
        let mut kinds = Vec::new();
        for (name, count) in [
            ("outline", 9),
            ("foam", 4),
            ("monogram", 2),
            ("greek-cyrillic", 2),
            ("hebrew", 2),
        ] {
            let path = format!("../../data/font-packages/shokujodx-fonts-{name}.zip");
            let files = crate::share::unzip(&std::fs::read(&path).unwrap()).unwrap();
            let fonts: Vec<_> = files.iter().filter(|(n, _)| n.ends_with(".embfont")).collect();
            assert_eq!(fonts.len(), count, "{name}");
            for (file, bytes) in fonts {
                let stem = file
                    .strip_prefix("fonts/")
                    .and_then(|f| f.strip_suffix(".embfont"))
                    .unwrap();
                let f = emb_letter::EmbFont::from_json(&String::from_utf8_lossy(bytes)).unwrap();
                assert_eq!((file_name(&f.family).as_str(), f.style.as_str()), (stem, ""), "{file}");
                assert!(
                    files.iter().any(|(n, _)| *n == format!("fonts/{stem}-OFL.txt")),
                    "{file}"
                );
                assert!(f.notes.contains("Converted from"), "{file}");
                assert!(emb_letter::bundled::embroidery(&f.family).is_none(), "{file}");
                match f.special() {
                    None => {
                        let script = match name {
                            "greek-cyrillic" => vec!['Ж'],
                            "hebrew" => emb_letter::scripts::Script::Hebrew.chars(),
                            _ => panic!("{file}"),
                        };
                        assert!(script.iter().all(|c| f.letter(*c).is_some()), "{file}");
                        assert!(f.letter('A').is_some() && f.letter('7').is_some(), "{file}");
                        assert!(f.notes.contains("are a test"), "{file}");
                    }
                    Some(Special::Monogram) => {
                        for c in ('A'..='Z').chain('a'..='z') {
                            assert!(f.letter(c).is_some(), "{file}: {c}");
                        }
                        assert!((0..26).all(|i| f.letters.contains_key(&char::from_u32(RIGHT_FORMS + i).unwrap())));
                    }
                    Some(kind) => {
                        assert!(f.letters.len() > 150, "{file}");
                        assert_eq!(f.colors().len(), usize::from(kind == Special::TwoColor), "{file}");
                    }
                }
                kinds.push(f.special());
            }
        }
        for k in [
            Special::Outline,
            Special::TwoColor,
            Special::Foam,
            Special::Applique,
            Special::Monogram,
        ] {
            assert!(kinds.contains(&Some(k)), "{k:?}");
        }
    }

    /// The letters of the special fonts at their smallest height (the review
    /// of P32): the letters with an edge have no holes where strokes meet; an
    /// accent of an appliqué font is no fabric, because its cover would cross
    /// itself; a shadow has not many more trims than its letter; a sheet of a
    /// font shows all its letters.
    #[test]
    fn the_letters_of_the_special_fonts_sew_well() {
        use emb_letter::{EmbFont, LetterSource, relayout, sheet, special};
        use emb_model::{Design, Lettering, ObjectKind, StitchKind};
        let mut fonts: Vec<EmbFont> = Vec::new();
        for name in ["outline", "foam", "monogram", "greek-cyrillic", "hebrew"] {
            let path = format!("../../data/font-packages/shokujodx-fonts-{name}.zip");
            for (_, b) in (crate::share::unzip(&std::fs::read(path).unwrap()).unwrap().iter())
                .filter(|(n, _)| n.ends_with(".embfont"))
            {
                fonts.push(EmbFont::from_json(&String::from_utf8_lossy(b)).unwrap());
            }
        }
        let get = |name: &str| fonts.iter().find(|f| f.family == name).unwrap();
        for name in ["Slab Two Color", "Block Two Color", "Varsity Two Color"] {
            let f = get(name);
            for c in ['W', 'X', 'V', 'A', 'M', 'ø'] {
                let l = &f.letters[&c];
                let body = |p: &(usize, &ObjectKind)| l.tuning.get(p.0).is_none_or(|t| t.color == 0);
                let mut parts = l.parts.iter().enumerate().filter(body).peekable();
                assert!(parts.peek().is_some(), "{name}: {c}");
                assert!(parts.all(|(_, p)| matches!(p, ObjectKind::Fill { .. })), "{name}: {c}");
            }
        }
        for name in ["Block Applique", "Slab Applique"] {
            let f = get(name);
            let fabric = |c: char| -> usize {
                let pieces = |p: &ObjectKind| match p {
                    ObjectKind::Applique { pieces, .. } => pieces.len(),
                    _ => 0,
                };
                f.letters[&c].parts.iter().map(pieces).sum()
            };
            for c in "ÀÁÂÃÅÈÉÑÒÓÕÙÚÝ".chars() {
                assert_eq!(fabric(c), 1, "{name}: {c}: the letter and not its accent");
                assert!(f.letters[&c].parts.len() > 1, "{name}: {c}: the accent sews");
            }
            assert_eq!(fabric('i'), 2, "{name}");
        }
        let trims = |f: &EmbFont| {
            let mut d = Design::new("t");
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let mut l = Lettering::new("HAMBURG", f.font_ref(), 20.0, Point::ZERO);
            relayout(&mut l, f);
            special::set_up(&mut d, &mut l, None, f, None);
            d.add_object(t, ObjectKind::Lettering(Box::new(l)));
            let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
            plan.stitches
                .records
                .iter()
                .filter(|r| r.kind == StitchKind::Trim)
                .count()
        };
        for name in ["Poster Shadow", "Retro Shadow", "Varsity Shadow"] {
            let n = trims(get(name));
            assert!(n <= 18, "{name}: {n} trims");
        }
        // Heights at which the inside of a satin outline stays open.
        assert!(get("Slab Outline").min_height_mm >= 28.0);
        let missing = |f: &EmbFont| -> String {
            let all = sheet::characters_of(&sheet::Characters::All, &f.characters());
            f.characters().into_iter().filter(|c| !all.contains(c)).collect()
        };
        for f in &fonts {
            assert_eq!(missing(f), "", "{}", f.family);
        }
        let spec = sheet::Spec {
            name: "",
            sizes: &[20.0],
            characters: &sheet::Characters::All,
            width_mm: 300.0,
        };
        for (name, c) in [
            ("Block Sans International", 'Ж'),
            ("Block Sans International", 'Ω'),
            ("Hebrew Sans", 'א'),
            ("Round Monogram", '\u{E102}'),
        ] {
            let s = sheet::sheet(get(name), None, &spec);
            let has = |k: &ObjectKind| matches!(k, ObjectKind::Lettering(l) if l.text.contains(c));
            assert!(s.objects.iter().any(has), "{name}: {c}");
        }
    }

    /// The families that the kiosk shows for the packages are those of the
    /// packages (P32, ADR 0347).
    #[test]
    fn the_list_of_the_packages_is_right() {
        let mut names: Vec<String> = Vec::new();
        for e in std::fs::read_dir("../../data/font-packages").unwrap().flatten() {
            let files = crate::share::unzip(&std::fs::read(e.path()).unwrap()).unwrap();
            for (file, bytes) in files.iter().filter(|(n, _)| n.ends_with(".embfont")) {
                // The family is at the start of the file.
                let head = String::from_utf8_lossy(&bytes[..200.min(bytes.len())]).into_owned();
                let family = head.split("\"family\":").nth(1).and_then(|t| t.split('"').nth(1));
                names.push(family.unwrap_or_else(|| panic!("{file}")).to_string());
            }
        }
        names.sort();
        assert_eq!(names, emb_letter::bundled::PACKAGED);
    }

    /// The Hebrew fonts (P32, ADR 0343): text from right to left with digits
    /// and Latin words in it, on a line and on an arc, as a monogram and in a
    /// list of names; and the vowel points, which they do not have, are said.
    #[test]
    fn hebrew_text_goes_from_right_to_left() {
        use emb_letter::monogram::build;
        use emb_letter::{AnyFont, EmbFont, LetterSource, relayout};
        use emb_model::{Lettering, MonogramSpec, MonogramStyle, ObjectKind};
        let bytes = std::fs::read("../../data/font-packages/shokujodx-fonts-hebrew.zip").unwrap();
        let files = crate::share::unzip(&bytes).unwrap();
        let fonts: Vec<EmbFont> = (files.iter().filter(|(n, _)| n.ends_with(".embfont")))
            .map(|(_, b)| EmbFont::from_json(&String::from_utf8_lossy(b)).unwrap())
            .collect();
        for f in fonts {
            let at = |l: &Lettering, i: usize| {
                let x = l.letters.iter().find(|x| x.index == i).unwrap();
                x.frame.apply(x.center)
            };
            let text = "שלום 2026 ABC";
            let mut l = Lettering::new(text, f.font_ref(), 20.0, Point::ZERO);
            relayout(&mut l, &f);
            assert_eq!(l.missing_warning(), None);
            let x = |i: usize| at(&l, i).x;
            assert!(x(0) > x(1) && x(1) > x(2) && x(2) > x(3), "the word");
            assert!(x(3) > x(8) && x(8) > x(7) && x(7) > x(6) && x(6) > x(5), "the number");
            assert!(x(5) > x(12) && x(12) > x(11) && x(11) > x(10), "the Latin word");
            // It sews in the order of reading: the first letter first.
            let mut d = emb_model::Design::new("Hebrew");
            let t = d.add_thread("Navy", emb_model::Rgb(20, 30, 90));
            let id = d.add_object(t, ObjectKind::Lettering(Box::new(l.clone())));
            let plan = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
            let stitches: Vec<f64> = (plan.stitches.records.iter())
                .filter(|r| r.kind == emb_model::StitchKind::Stitch)
                .map(|r| r.pos.x)
                .collect();
            let near = |v: f64, i: usize| {
                (0..13)
                    .filter(|k| ![4, 9].contains(k))
                    .all(|k| (v - x(i)).abs() <= (v - x(k)).abs())
            };
            let (first, last) = (stitches[0], stitches[stitches.len() - 1]);
            assert!(near(first, 0), "{}: starts at {first}", f.family);
            assert!(near(last, 12), "{}: ends at {last}", f.family);
            // On an arc: the same order round it, with no letter upside down.
            let mut arc = l.clone();
            crate::lettering::set_baseline(&mut arc, crate::lettering::BaselineKind::ArcOver);
            relayout(&mut arc, &f);
            assert_eq!(arc.letters.len(), l.letters.len());
            assert!(at(&arc, 0).x > at(&arc, 3).x && at(&arc, 3).x > at(&arc, 5).x && at(&arc, 5).x < at(&arc, 8).x);
            // A monogram: the first initial at the right, the middle one large.
            let mut spec = MonogramSpec::new(f.font_ref());
            spec.style = MonogramStyle::Classic;
            let m = build("אבג", &spec, &f, Point::ZERO).unwrap().letters;
            assert!(at(&m, 0).x > at(&m, 1).x && at(&m, 1).x > at(&m, 2).x);
            let high = |i: usize| {
                let x = m.letters.iter().find(|x| x.index == i).unwrap();
                x.parts
                    .iter()
                    .filter_map(|p| p.control_bbox())
                    .reduce(emb_geom::BBox::union)
                    .unwrap()
                    .height()
            };
            assert!(high(1) > 1.3 * high(0) && high(1) > 1.3 * high(2));
            // The names of a list.
            let tn = emb_model::TeamNames {
                columns: vec![emb_model::TeamColumn {
                    object: id,
                    max_width_mm: Some(40.0),
                    ..emb_model::TeamColumn::for_file("שם")
                }],
                rows: vec![emb_model::TeamRow {
                    values: vec!["נועה 7".into()],
                    quantity: 1,
                }],
            };
            let mut tn = tn;
            tn.columns[0].file_only = false;
            let of = AnyFont::Embroidery(std::sync::Arc::new(f.clone()));
            let row = emb_letter::teamnames::row_design(&d, &tn, &tn.rows[0], &mut |_| Some(of.clone())).unwrap();
            let ObjectKind::Lettering(n) = &row.objects()[0].kind else {
                panic!()
            };
            assert_eq!(n.text, "נועה 7");
            assert!(at(n, 0).x > at(n, 3).x && at(n, 3).x > at(n, 5).x);
            // No vowel points: the program says so, and the letters stay.
            let mut p = Lettering::new("שָׁלוֹם", f.font_ref(), 20.0, Point::ZERO);
            relayout(&mut p, &f);
            assert_eq!(p.letters.len(), 4);
            assert_eq!(p.missing_characters().len(), 3);
        }
    }

    /// Make a Special Font writes a font file of its own, and lettering in it
    /// gets the second thread.
    #[test]
    fn a_special_font_is_made_and_used() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let dir = std::env::temp_dir().join(format!("emb-special-font-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let block = FontRef::embroidery("Varsity", "");
        st.fonts_window.open_special(block);
        let form = st.fonts_window.special.clone().unwrap();
        assert_eq!(form.name, "Varsity Two colors, with an edge");
        start_special(&mut st, &form, dir.clone());
        let path = st.fonts_window.job.take().unwrap().recv().unwrap().unwrap();
        let r = st.fonts.add_user_font(&path).unwrap();
        let p = st.preview_of(&r).unwrap();
        assert_eq!(
            p.special.as_ref().map(|(k, _)| *k),
            Some(emb_letter::special::Special::TwoColor)
        );
        let pic = sewn_letters(&p, emb_model::Rgb(0, 0, 0), emb_model::Rgb(255, 255, 255), 300.0, 80.0);
        assert!(
            pic.is_some_and(|p| p.rgba.chunks(4).any(|c| c[0] > c[2].saturating_add(60))),
            "the second thread shows"
        );
        st.add_lettering(LetteringDialog::new(
            Point::new(0.0, 0.0),
            "AB",
            FontRef::embroidery("Block Sans", ""),
            45.0,
        ));
        let threads = st.doc.design().threads.len();
        assert_eq!(st.use_font_for_selection(&r), 1);
        assert_eq!(st.doc.design().threads.len(), threads + 1);
        // The test sheet has both threads of the font too.
        st.font_sheet_window.font = r.clone();
        st.make_font_sheet().unwrap();
        let d = st.doc.design();
        let two = d.objects().iter().any(|o| match &o.kind {
            emb_model::ObjectKind::Lettering(l) => l.font.same(&r) && l.named_threads().any(|t| t != o.thread),
            _ => false,
        });
        assert!(two, "a sheet in one thread");
        std::fs::remove_dir_all(dir).ok();
    }

    /// A font package goes into the fonts of the user with Import Package
    /// (My Assets), and its fonts are in the font list with their scores.
    #[test]
    fn a_font_package_adds_its_fonts() {
        use crate::assets::AssetKind;
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let dir = std::env::temp_dir().join(format!("emb-font-package-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bytes = std::fs::read("../../data/font-packages/shokujodx-fonts-serif.zip").unwrap();
        let summary = st.import_package(&bytes, &[(AssetKind::Fonts, dir.clone())]).unwrap();
        assert!(summary[0].contains(": 3 "), "{summary:?}");
        st.fonts.add_user_fonts(&dir);
        let zilla = FontRef::embroidery("Zilla Slab", "");
        assert!(st.fonts.score(&zilla).is_some_and(|s| s >= emb_letter::quality::LIMIT));
        let p = st.preview_of(&zilla).unwrap();
        assert!(p.letters.len() >= 10 && p.notes.contains("Zilla Slab"));
        // The license texts of the package do not go into the folder of
        // the fonts as fonts: only the font files are there.
        let files = crate::assets::files_in(AssetKind::Fonts, &dir);
        assert_eq!(files.len(), 3, "{files:?}");
        std::fs::remove_dir_all(dir).ok();
    }

    /// All the font packages in one zip file (`tools/join-font-packages.py`
    /// makes it for a release) go in with one import, and a package that the
    /// user has already comes one time. `EMB_ALL_FONTS=<file>` takes the file
    /// of the tool.
    #[test]
    fn a_package_of_all_the_fonts_goes_in() {
        use crate::assets::AssetKind;
        let one = std::fs::read("../../data/font-packages/shokujodx-fonts-serif.zip").unwrap();
        let all = std::env::var("EMB_ALL_FONTS").map_or_else(
            |_| {
                let mut files = vec![("README.txt".to_string(), b"ShokujoDX font package: All".to_vec())];
                for p in std::fs::read_dir("../../data/font-packages").unwrap().flatten() {
                    // (The Japanese fonts are 140 MB: the file of the tool
                    // has them.)
                    if !p.file_name().to_string_lossy().contains("japanese") {
                        let package = crate::share::unzip(&std::fs::read(p.path()).unwrap()).unwrap();
                        files.extend(package.into_iter().filter(|f| f.0 != "README.txt"));
                    }
                }
                crate::share::zip(&files)
            },
            |file| std::fs::read(file).unwrap(),
        );
        let fonts = if std::env::var("EMB_ALL_FONTS").is_ok() { 50 } else { 48 };
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let dir = std::env::temp_dir().join(format!("emb-all-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dirs = [(AssetKind::Fonts, dir.clone())];
        st.import_package(&one, &dirs).unwrap();
        let summary = st.import_package(&all, &dirs).unwrap();
        assert_eq!(
            crate::assets::files_in(AssetKind::Fonts, &dir).len(),
            fonts,
            "{summary:?}"
        );
        st.fonts.add_user_fonts(&dir);
        for name in ["Zilla Slab", "Great Vibes"] {
            assert!(st.fonts.score(&FontRef::embroidery(name, "")).is_some(), "{name}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_fill_fonts_show_with_the_filter_for_large_text() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        let fill = FontRef::embroidery("Slab Heavy Fill", "");
        assert!(st.fonts.is_fill(&fill) && !st.fonts.is_tuned(&fill));
        assert!(!st.fonts.is_fill(&FontRef::embroidery("Block Sans", "")));
        assert!(!st.fonts.is_fill(&FontRef::new("Lato", "Bold")));
        assert_eq!(st.fonts.entries.iter().filter(|e| e.fill).count(), 10);
        // The preview: fills, a range from 15 mm, a score.
        let p = st.preview_of(&fill).unwrap();
        assert!(
            p.letters
                .iter()
                .flat_map(|l| &l.parts)
                .all(|k| matches!(k, ObjectKind::Fill { .. }))
        );
        assert_eq!((p.range, p.fills_from), (Some((15.0, 300.0)), None));
        // A font with satin letters goes to 300 mm too: its letters are
        // fills above the largest size of its columns (ADR 0120).
        let block = st.preview_of(&FontRef::embroidery("Block Sans", "")).unwrap();
        let from = block.fills_from.expect("fill letters");
        assert!(
            block.range.is_some_and(|r| r.1 == 300.0 && r.0 < from && from < 300.0),
            "{:?}",
            block.range
        );
        assert!(
            p.quality
                .is_some_and(|q| q.score >= emb_letter::quality::BUNDLE && q.long == 0.0)
        );
        // The window with the filter draws only the fill fonts.
        st.fonts_window.open = true;
        st.fonts_window.large_text = true;
        st.fonts_window.select(fill.clone());
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| window(ui.ctx(), &mut st));
        out.textures_delta.clear();
        // Lettering in a fill font sews, and its letters are not fixed.
        st.add_lettering(LetteringDialog::new(Point::new(0.0, 0.0), "Ab", fill, 40.0));
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert!(l.letters.iter().all(|x| !x.fixed));
        assert!(st.plan_view().plan.stitches.stitch_count() > 500);
    }

    #[test]
    fn convert_routes_the_letters_and_can_stop() {
        use std::sync::atomic::Ordering::Relaxed;
        let font = emb_letter::bundled::font("Lato", "Bold").unwrap();
        let chars = ['H', 'E', 'i'];
        // With no route: the letters as the stroke finder made them.
        let plain = convert_font(&font, "Plain", LetterStitch::Auto, false, &chars, &Default::default()).unwrap();
        assert!(plain.letters.values().all(|l| !l.fixed));
        // With the route: each letter is fixed, "H" has travel runs and no
        // trim, and the font has a score.
        let progress = Go::default();
        let routed = convert_font(&font, "Routed", LetterStitch::Auto, true, &chars, &progress).unwrap();
        assert!(routed.letters.iter().all(|(c, l)| *c == ' ' || l.fixed));
        let h = &routed.letters[&'H'];
        assert!(
            h.parts.iter().any(|p| matches!(p, ObjectKind::Running { .. })),
            "travel runs"
        );
        assert_eq!((progress.done.load(Relaxed), progress.total.load(Relaxed)), (3, 3));
        assert_eq!(progress.step.load(Relaxed), STEP_SCORE);
        assert!(routed.quality.is_some());
        let trims = |f: &emb_letter::EmbFont| {
            let mut d = emb_model::Design::new("");
            let t = d.add_thread("Black", emb_model::Rgb(0, 0, 0));
            let mut l = Lettering::new("H", emb_letter::LetterSource::font_ref(f), 20.0, Point::ZERO);
            emb_letter::relayout(&mut l, f);
            d.add_object(t, ObjectKind::Lettering(Box::new(l)));
            emb_stitch::build_plan(&d, &emb_stitch::PlanOptions::default(), &mut Default::default())
                .stitches
                .trim_count()
        };
        assert!(trims(&routed) < trims(&plain), "{} {}", trims(&routed), trims(&plain));
        // These letters are good as columns: none of them became a fill.
        let fills = |f: &emb_letter::EmbFont| {
            f.letters
                .values()
                .flat_map(|l| l.parts.iter())
                .filter(|p| matches!(p, ObjectKind::Fill { .. }))
                .count()
        };
        assert_eq!((fills(&routed), fills(&plain)), (0, 0));
        // With Automatic, each letter has its fill letter for large
        // lettering; with Satin, the font has columns only.
        assert!(routed.fill_letters.is_some() && plain.fill_letters.is_some());
        assert!(
            routed.letters[&'H']
                .fill_parts
                .iter()
                .all(|p| matches!(p, ObjectKind::Fill { .. }))
        );
        assert!(!routed.letters[&'H'].fill_parts.is_empty());
        let satin = convert_font(&font, "Satin", LetterStitch::Satin, true, &chars, &Default::default()).unwrap();
        assert!(satin.fill_letters.is_none() && satin.letters[&'H'].fill_parts.is_empty());
        // A fill font has no route.
        let fill = convert_font(&font, "Fill", LetterStitch::Fill, true, &chars, &Default::default()).unwrap();
        assert!(fill.fill && fill.letters.values().all(|l| !l.fixed));
        // Stopped: no font.
        let progress = Go::default();
        progress.stop.store(true, Relaxed);
        assert!(convert_font(&font, "Stopped", LetterStitch::Auto, true, &chars, &progress).is_err());
        // The text of each step.
        for step in [STEP_LETTERS, STEP_ENDS, STEP_ROUTE, STEP_SCORE] {
            progress.step.store(step, Relaxed);
            assert!(!progress_of(&progress).0.is_empty());
        }
    }

    #[test]
    fn file_names() {
        assert_eq!(file_name("Block Sans"), "block-sans");
        assert_eq!(file_name("  é/x "), "é-x");
        assert_eq!(file_name("***"), "font");
    }

    #[test]
    fn previews_and_font_change_of_the_selection() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        // The test is on the reference machine.
        st.start_on_machine("husqvarna_topaz20", None);
        let block = FontRef::embroidery("Block Sans", "");
        let p = st.preview_of(&block).unwrap();
        assert!(p.letters.len() >= 10);
        assert!(p.range.is_some());
        assert!(p.notes.contains("Lato"));
        assert!(st.preview_of(&FontRef::new("Pacifico", "Regular")).is_some());

        st.add_lettering(LetteringDialog::new(Point::new(0.0, 0.0), "Max", block.clone(), 20.0));
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        let middle = |st: &AppState| match &st.doc.design().objects()[0].kind {
            ObjectKind::Lettering(l) => l.middle().unwrap(),
            _ => unreachable!(),
        };
        let before = middle(&st);
        let anton = FontRef::embroidery("Anton", "");
        assert_eq!(st.use_font_for_selection(&anton), 1);
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert!(l.font.same(&anton));
        assert!(l.range_mm.is_some());
        // The middle of the text stays in its place (ADR 0249).
        assert!(middle(&st).distance(before) < 1e-6);
        st.doc.undo();
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert!(l.font.same(&block));
        let mut small = (**l).clone();

        // Below the size range of the font: a warning in the design checks.
        // No warning of the object (the density map can list the joins of
        // the satin letters; ADR 0044).
        let issues = st.design_info().issues.clone();
        assert!(issues.iter().all(|i| i.object.is_none()), "{issues:#?}");
        small.height_mm = 4.0;
        assert!(relayout(&mut st, &mut small));
        st.doc.edit("Smaller", |d| {
            d.object_mut(id).unwrap().kind = ObjectKind::Lettering(Box::new(small))
        });
        let issues: Vec<String> = st.design_info().issues.iter().map(|i| i.text.clone()).collect();
        assert!(
            issues
                .iter()
                .any(|t| t.contains("smaller than the size range of Block Sans")),
            "{issues:?}"
        );
    }

    #[test]
    fn user_fonts_from_a_folder() {
        let dir = std::env::temp_dir().join(format!("emb-user-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let font = emb_letter::bundled::font("Pacifico", "Regular").unwrap();
        let f = emb_letter::embfont::convert(&font, "My Script", "", LetterStitch::Satin, &['A', 'b']);
        f.save(&dir.join("my-script.embfont")).unwrap();
        std::fs::write(dir.join("broken.embfont"), "{}").unwrap();
        let mut lib = crate::lettering::FontLibrary::default();
        lib.add_user_fonts(&dir);
        let r = FontRef::embroidery("My Script", "");
        assert!(lib.entries.iter().any(|e| e.font.same(&r)));
        let any = lib.get(&r).unwrap();
        assert!(any.source().letter('A').is_some() && any.source().letter('z').is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    /// The same font converted again takes the place of the one before, and an
    /// alphabet of the user with this name stays (ADR 0328).
    #[test]
    fn a_conversion_keeps_an_alphabet_of_the_user() {
        let dir = std::env::temp_dir().join(format!("emb-save-font-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let font = emb_letter::bundled::font("Pacifico", "Regular").unwrap();
        let make = |chars: &[char]| emb_letter::embfont::convert(&font, "Mine", "", LetterStitch::Satin, chars);
        let first = save_font(&dir, make(&['A'])).unwrap();
        assert_eq!(save_font(&dir, make(&['A', 'b'])).unwrap(), first);
        let mut own = emb_letter::EmbFont::empty("Mine", "");
        own.notes = "By hand".into();
        own.save(&first).unwrap();
        let new = save_font(&dir, make(&['A'])).unwrap();
        assert_ne!(new, first);
        let name = |p: &std::path::Path| emb_letter::EmbFont::load(p).unwrap().family;
        assert_eq!((name(&first), name(&new)), ("Mine".to_string(), "Mine 2".to_string()));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn two_fonts_do_not_have_one_file_name() {
        assert_ne!(file_name("メイリオ Regular"), file_name("游ゴシック Regular"));
    }
}
