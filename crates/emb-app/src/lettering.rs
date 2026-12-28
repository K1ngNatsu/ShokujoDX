//! Lettering in the app (ADR 0015, 0016): the font library (the bundled
//! embroidery and TrueType fonts, the user's embroidery fonts and the fonts
//! of the computer), the Lettering tool and its window, Object Properties
//! for lettering objects (with the baseline and the selected letter, ADR
//! 0017), and Lettering on line.
//!
//! The fonts of the computer are found in a background thread, so the app
//! starts with the bundled fonts and adds the others when the scan is done.

use crate::clock::{Duration, Instant};
use crate::workspace::Length;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use emb_geom::{BBox, Point, Transform};
use emb_letter::{AnyFont, EmbFont, Font};
use emb_model::{
    Baseline, EnvelopeShape, FontKind, FontRef, Justify, LetterConnection, LetterEdit, LetterOrder, LetterStitch,
    Lettering, MergeKey, ObjectId, ObjectKind, Underlay,
};

use crate::app::AppState;
use crate::i18n::tr;
use crate::manipulate::ViewMap;
use crate::words;

/// Font files larger than this are not read (large Asian fonts).
const MAX_FONT_BYTES: u64 = 50 * 1024 * 1024;
/// An embroidery font file larger than this is read in full only when the
/// font is used (a Japanese font with its kanji).
const LARGE_FONT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum FontSource {
    /// An index into `emb_letter::bundled::FILES`.
    Bundled(usize),
    /// A font file and the face in it.
    File(PathBuf, u32),
    /// An index into `emb_letter::bundled::EMBROIDERY`.
    EmbBundled(usize),
    /// An embroidery font file of the user.
    EmbFile(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontEntry {
    pub font: FontRef,
    pub source: FontSource,
    /// A tuned embroidery font (ADR 0113): the lists show it first.
    pub tuned: bool,
    /// A fill font (ADR 0117): all its letters sew as fills.
    pub fill: bool,
    /// The quality score of an embroidery font, 0 to 100 (ADR 0115).
    /// `None`: not measured (a TrueType font, an alphabet made by hand).
    pub score: Option<u8>,
}

/// The fonts that lettering can use.
#[derive(Debug)]
pub struct FontLibrary {
    pub entries: Vec<FontEntry>,
    loaded: HashMap<FontRef, AnyFont>,
    scan: Option<Receiver<Vec<FontEntry>>>,
    /// The fonts of the computer are in `entries`.
    pub scanned: bool,
    /// The name of each family in its own font, for the font lists
    /// (`None`: the font cannot show its name).
    samples: HashMap<(String, FontKind), Option<Arc<NameSample>>>,
    /// The folder of the letter corrections of the user (ADR 0112): an
    /// embroidery font takes the corrections of its family when it is
    /// read. `None`: no corrections.
    pub corrections_dir: Option<PathBuf>,
    /// The folder of the kerning tables of the user (ADR 0291): a font
    /// takes its table when it is read. `None`: no tables.
    pub kerning_dir: Option<PathBuf>,
    /// The fonts of the computer make the routes of their letters in a
    /// thread (P20 Milestone 4, ADR 0144), so typing stays quick; the
    /// tests make them when the letters are laid out.
    pub background_routes: bool,
    /// The routes of the fonts of the computer on the disk (ADR 0179),
    /// opened when the first such font is read (`None` in the tests: they do
    /// not write in the folders of the user).
    route_store: Option<Option<emb_letter::RouteStore>>,
    /// The number of routes of each font that the design has (see
    /// [`AppState::poll_routes`]).
    routes_seen: HashMap<FontRef, u64>,
    /// The font whose routes a worker makes now, with the letters.
    route_job: Option<(FontRef, Receiver<Routes>)>,
    route_glyphs: Vec<u16>,
    /// When `routes_changed` last reported fonts with new routes.
    routes_reported: Option<Instant>,
    /// The fonts whose file could not be read, and when: a font of the
    /// selected lettering is asked for in each frame.
    failed: Vec<(FontRef, Instant)>,
    /// The bundled fonts that a page must get first (ADR 0392).
    wanted: Vec<usize>,
    /// The files of fonts of the computer that a page must get first.
    wanted_files: Vec<PathBuf>,
    /// A font that is on its way, for the tests: as in a page.
    #[cfg(test)]
    pub coming: Option<FontRef>,
}

/// The letters of a font (glyphs) with their routes.
type Routes = Vec<(u16, Vec<ObjectKind>)>;

/// The routes of the letters `glyphs` of a font of the computer.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RouteTask {
    font: emb_letter::FontParcel,
    glyphs: Vec<u16>,
}

impl RouteTask {
    pub fn new(font: &Font, glyphs: Vec<u16>) -> RouteTask {
        RouteTask {
            font: font.parcel(),
            glyphs,
        }
    }
}

impl crate::background::Task for RouteTask {
    const NAME: &'static str = "letter-routes";
    type Out = Routes;

    fn run(self, _: &crate::background::Go) -> Self::Out {
        let Ok(font) = emb_letter::Font::of_parcel(self.font) else {
            return Vec::new();
        };
        self.glyphs
            .iter()
            .filter_map(|&g| Some((g, font.route(g)?.as_ref().clone())))
            .collect()
    }
}

/// A font whose file could not be read is tried again after this time.
const RETRY_FONT: std::time::Duration = std::time::Duration::from_secs(5);

/// While a route thread works, the lettering is laid out again at most one
/// time in this period: the layout of a long text takes up to 0.1 s on the
/// thread of the screen (the audit of P20: a text of 496 characters was
/// laid out 146 times while its routes were made).
const ROUTE_LAYOUT_EVERY: Duration = Duration::from_secs(1);

/// A font name in its own font: the outlines of the letters, each letter
/// (or part) filled alone, even-odd.
#[derive(Debug)]
pub struct NameSample {
    pub parts: Vec<Vec<Vec<Point>>>,
    pub bbox: BBox,
}

/// New samples that one frame of a font list makes, at most. (A page reads
/// a font in the frame, and slower.)
pub const SAMPLES_PER_FRAME: usize = if crate::web::ON { 1 } else { 6 };

/// The height of a row of the font list, in points.
const FONT_ROW: f32 = 26.0;

/// Applies the letter corrections of the user in `dir` to `font`. A
/// correction that does not apply leaves its letter as it is.
fn correct(mut font: EmbFont, dir: Option<&Path>) -> EmbFont {
    let file = dir.map(|d| emb_letter::correction::file_in(d, &font.family));
    if let Some(c) = file
        .filter(|f| emb_geom::fs::is_file(f))
        .and_then(|f| emb_letter::correction::Corrections::load(&f).ok())
        .filter(|c| c.family.eq_ignore_ascii_case(&font.family))
    {
        c.apply(&mut font);
    }
    font
}

/// `font` with the kerning table of the user in `dir`, if it has one.
fn with_kerning(font: AnyFont, dir: Option<&Path>) -> AnyFont {
    let table = dir.and_then(|d| emb_letter::kerning::table_in(d, &font.source().font_ref()));
    match table {
        Some(t) => with_pairs(font, t.changes()),
        None => font,
    }
}

/// `font` with the kerning pairs `pairs` of the user.
fn with_pairs(font: AnyFont, pairs: emb_letter::kerning::PairChanges) -> AnyFont {
    match font {
        AnyFont::TrueType(f) => AnyFont::TrueType(Arc::new(f.with_pairs(pairs))),
        AnyFont::Embroidery(mut f) => {
            Arc::make_mut(&mut f).pairs = pairs;
            AnyFont::Embroidery(f)
        }
    }
}

/// Reads a font. It gets the kerning table of the user in `kerning`, and an
/// embroidery font gets the letter corrections of the user in `corrections`.
fn load(source: &FontSource, corrections: Option<&Path>, kerning: Option<&Path>) -> Option<AnyFont> {
    Some(with_kerning(load_plain(source, corrections)?, kerning))
}

fn load_plain(source: &FontSource, corrections: Option<&Path>) -> Option<AnyFont> {
    Some(match source {
        FontSource::Bundled(i) => AnyFont::TrueType(Arc::new(
            Font::from_bytes(emb_letter::bundled::FILES.get(*i)?.1.to_vec(), 0).ok()?,
        )),
        FontSource::File(path, face) => {
            AnyFont::TrueType(Arc::new(Font::from_bytes(emb_geom::fs::read(path).ok()?, *face).ok()?))
        }
        FontSource::EmbBundled(i) => AnyFont::Embroidery(Arc::new(correct(
            EmbFont::from_json(&emb_letter::bundled::embroidery_text(*i)?).ok()?,
            corrections,
        ))),
        FontSource::EmbFile(path) => AnyFont::Embroidery(Arc::new(correct(EmbFont::load(path).ok()?, corrections))),
    })
}

/// `name` in the font `font`, or `None` if the font has fewer than half
/// of its characters.
pub fn name_sample(font: &AnyFont, name: &str) -> Option<NameSample> {
    let mut parts: Vec<Vec<Vec<Point>>> = Vec::new();
    match font {
        AnyFont::TrueType(f) => {
            let (mut x, mut prev, mut missing) = (0.0, None, 0);
            for c in name.chars() {
                let Some(g) = f.glyph(c) else {
                    missing += 1;
                    continue;
                };
                if let Some(p) = prev {
                    x += f.kerning(p, g);
                }
                let rings: Vec<Vec<Point>> = f
                    .contours(g)
                    .into_iter()
                    .map(|r| r.into_iter().map(|q| Point::new(q.x + x, q.y)).collect())
                    .collect();
                if !rings.is_empty() {
                    parts.push(rings);
                }
                x += f.advance(g);
                prev = Some(g);
            }
            if 2 * missing > name.chars().filter(|c| !c.is_whitespace()).count() {
                return None;
            }
        }
        AnyFont::Embroidery(e) => {
            let l = Lettering::new(name, font.source().font_ref(), 10.0, Point::ZERO);
            for letter in emb_letter::layout(&l, e.as_ref()) {
                parts.extend(letter.parts.iter().map(crate::fonts::part_rings));
            }
        }
    }
    let bbox = parts.iter().flatten().flatten().fold(None::<BBox>, |b, p| {
        Some(b.map_or(BBox::new(*p, *p), |b| b.union(BBox::new(*p, *p))))
    })?;
    (bbox.width() > 0.0 && bbox.height() > 0.0).then_some(NameSample { parts, bbox })
}

/// Draws the sample `s` in `inner`: as large as it fits, at the left side or
/// (`center`) in the middle.
pub fn paint_sample(ui: &egui::Ui, inner: egui::Rect, s: &NameSample, color: egui::Color32, center: bool) {
    // A long name gets smaller letters, so all of it shows.
    let scale = (f64::from(inner.height()) / s.bbox.height()).min(f64::from(inner.width()) / s.bbox.width());
    let mut at = inner.min;
    if center {
        at.x += (inner.width() - (s.bbox.width() * scale) as f32) / 2.0;
        at.y += (inner.height() - (s.bbox.height() * scale) as f32) / 2.0;
    }
    let to = |p: &Point| {
        egui::pos2(
            at.x + ((p.x - s.bbox.min.x) * scale) as f32,
            at.y + ((p.y - s.bbox.min.y) * scale) as f32,
        )
    };
    for part in &s.parts {
        let rings: Vec<Vec<egui::Pos2>> = part.iter().map(|r| r.iter().map(to).collect()).collect();
        ui.painter()
            .add(egui::Shape::mesh(crate::applique::scanline_mesh(&rings, color, inner)));
    }
}

/// A row of a font list: the name in its own font (`sample`), or as text.
fn font_row(ui: &mut egui::Ui, name: &str, sample: Option<&NameSample>, on: bool) -> egui::Response {
    font_card(ui, name, sample, on, None)
}

/// The height of a row of the Fonts window: the name in its own letters,
/// and a line of text under it.
pub const FONT_CARD: f32 = 46.0;

/// A font in a list: the name in its own font (`sample`), or as text, with
/// the line `about` under it. The name cuts off at the end of the row.
pub fn font_card(
    ui: &mut egui::Ui,
    name: &str,
    sample: Option<&NameSample>,
    on: bool,
    about: Option<&str>,
) -> egui::Response {
    let height = if about.is_some() { FONT_CARD } else { FONT_ROW };
    let size = egui::vec2(ui.available_width().max(160.0), height);
    let (whole, r) = ui.allocate_exact_size(size, egui::Sense::click());
    let rect = egui::Rect::from_min_size(whole.min, egui::vec2(whole.width(), FONT_ROW));
    let visuals = ui.style().interact_selectable(&r, on);
    if on || r.hovered() || r.has_focus() {
        ui.painter()
            .rect_filled(whole, visuals.corner_radius, visuals.weak_bg_fill);
    }
    let color = visuals.text_color();
    if let Some(about) = about {
        let font = egui::TextStyle::Small.resolve(ui.style());
        let quiet = if on { color } else { ui.visuals().weak_text_color() };
        let mut job = egui::text::LayoutJob::simple_singleline(about.to_owned(), font, quiet);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 12.0);
        let text = ui.ctx().fonts_mut(|f| f.layout_job(job));
        ui.painter()
            .galley(rect.left_bottom() + egui::vec2(6.0, 1.0), text, quiet);
    }
    match sample {
        Some(s) => {
            paint_sample(ui, rect.shrink2(egui::vec2(6.0, 4.0)), s, color, false);
        }
        None => {
            ui.painter().text(
                rect.left_center() + egui::vec2(6.0, 0.0),
                egui::Align2::LEFT_CENTER,
                name,
                egui::TextStyle::Body.resolve(ui.style()),
                color,
            );
        }
    }
    let name = name.to_string();
    r.widget_info(move || egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, &name));
    r.on_hover_text(name_tip(sample.is_some()))
}

fn name_tip(sample: bool) -> &'static str {
    if sample {
        tr("The name is in the font. The canvas shows your text in this font.")
    } else {
        tr("The canvas shows your text in this font.")
    }
}

impl Default for FontLibrary {
    fn default() -> Self {
        let mut entries: Vec<FontEntry> = (0..emb_letter::bundled::EMBROIDERY.len())
            .filter_map(bundled_entry)
            .collect();
        entries.extend(
            emb_letter::bundled::FILES
                .iter()
                .enumerate()
                .filter_map(|(i, (_, bytes))| {
                    let (family, style) = emb_letter::face_names(bytes, 0)?;
                    Some(FontEntry {
                        font: FontRef::new(&family, &style),
                        source: FontSource::Bundled(i),
                        tuned: false,
                        fill: false,
                        score: None,
                    })
                }),
        );
        let mut lib = FontLibrary {
            entries,
            loaded: HashMap::new(),
            scan: None,
            scanned: false,
            samples: HashMap::new(),
            // The tests do not read the files of the user.
            corrections_dir: user_fonts_dir()
                .filter(|_| !cfg!(test))
                .map(|d| d.join(CORRECTIONS_DIR)),
            kerning_dir: user_fonts_dir()
                .filter(|_| !cfg!(test))
                .map(|d| d.join(crate::kerning::KERNING_DIR)),
            background_routes: !cfg!(test),
            route_store: if cfg!(test) { Some(None) } else { None },
            routes_seen: HashMap::new(),
            route_job: None,
            route_glyphs: Vec::new(),
            routes_reported: None,
            failed: Vec::new(),
            wanted: Vec::new(),
            wanted_files: Vec::new(),
            #[cfg(test)]
            coming: None,
        };
        if let Some(dir) = user_fonts_dir() {
            lib.add_user_fonts(&dir);
        }
        lib.sort();
        lib
    }
}

/// The list entry of the bundled embroidery font `i` of
/// `emb_letter::bundled::EMBROIDERY`.
fn bundled_entry(i: usize) -> Option<FontEntry> {
    let (family, _) = emb_letter::bundled::EMBROIDERY.get(i)?;
    Some(FontEntry {
        font: FontRef::embroidery(family, ""),
        source: FontSource::EmbBundled(i),
        tuned: emb_letter::bundled::TUNED
            .iter()
            .any(|t| t.eq_ignore_ascii_case(family)),
        fill: i >= emb_letter::bundled::P17_EMBROIDERY,
        score: emb_letter::bundled::quality(family).map(|q| q.score),
    })
}

/// The route store of the fonts of the computer (ADR 0179): the folder
/// `routes` in the folder of the program. Its build is the version of the
/// program and the size and the time of its program file, so each build
/// (a new release, or a new build of a developer) starts a new store.
fn open_route_store() -> Option<emb_letter::RouteStore> {
    let dir = crate::workspace::settings_path()?.parent()?.join("routes");
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| emb_geom::fs::metadata(p).ok());
    let (len, time) = exe.map_or((0, 0), |m| {
        let time = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        (m.len(), time)
    });
    emb_letter::RouteStore::open(dir, &format!("{} {len} {time}", env!("CARGO_PKG_VERSION")))
}

/// In a page, the folder of the TrueType fonts that the user gave, in the
/// folder of the user's fonts (ADR 0392).
pub const COMPUTER_FONTS: &str = "computer";

/// The folder of the letter corrections, in the folder of the user's fonts.
pub const CORRECTIONS_DIR: &str = "corrections";

/// The folder of the user's embroidery fonts, next to the settings file.
pub fn user_fonts_dir() -> Option<PathBuf> {
    crate::workspace::settings_path()?.parent().map(|d| d.join("fonts"))
}

/// The fonts that come when a page needs them (ADR 0392, `web/parts.rs`).
#[cfg(target_arch = "wasm32")]
impl FontLibrary {
    /// The bundled fonts that must come, one time each.
    pub fn take_wanted(&mut self) -> Vec<usize> {
        let failed = &self.failed;
        let mut out = std::mem::take(&mut self.wanted);
        // A font that did not come is asked for again after some time.
        out.retain(|i| {
            let family = emb_letter::bundled::EMBROIDERY[*i].0;
            !failed
                .iter()
                .any(|(f, at)| f.family == family && at.elapsed() < RETRY_FONT)
        });
        out
    }

    /// The files of fonts of the computer that must come.
    pub fn take_wanted_files(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.wanted_files)
    }

    /// The fonts of the computer that the browser gave to the page: the
    /// name, the style and the file, which comes when the font is used.
    /// Returns the number of the new fonts.
    pub fn add_computer_list(&mut self, fonts: Vec<(FontRef, PathBuf)>) -> usize {
        let before = self.entries.len();
        for (font, path) in fonts {
            if !self.entries.iter().any(|e| e.font.same(&font)) {
                self.entries.push(FontEntry {
                    font,
                    source: FontSource::File(path, 0),
                    tuned: false,
                    fill: false,
                    score: None,
                });
            }
        }
        self.sort();
        self.entries.len() - before
    }

    /// Finds the fonts of the computer again (a page got a new font file).
    pub fn scan_again(&mut self) {
        self.scanned = false;
        self.samples.retain(|(_, k), _| *k != FontKind::TrueType);
        self.start_scan();
    }

    /// The bundled font `i` is here now.
    pub fn came(&mut self, i: usize) {
        let family = emb_letter::bundled::EMBROIDERY[i].0;
        self.failed.retain(|(f, _)| f.family != family);
        self.samples.remove(&(family.to_lowercase(), FontKind::Embroidery));
    }

    /// The bundled font `i` did not come (no internet).
    pub fn did_not_come(&mut self, i: usize) {
        let font = FontRef::embroidery(emb_letter::bundled::EMBROIDERY[i].0, "");
        self.failed.push((font, Instant::now()));
    }
}

impl FontLibrary {
    /// `true` if `font` could not be read or did not come a moment ago.
    pub fn did_not_load(&self, font: &FontRef) -> bool {
        self.failed
            .iter()
            .any(|(f, at)| f.same(font) && at.elapsed() < RETRY_FONT)
    }

    /// Starts to find the fonts of the computer (once).
    pub fn start_scan(&mut self) {
        if self.scanned || self.scan.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.scan = Some(rx);
        crate::background::spawn(move || {
            tx.send(scan(&font_dirs())).ok();
        });
    }

    /// `true` while the fonts of the computer are found.
    pub fn scanning(&self) -> bool {
        self.scan.is_some()
    }

    /// Takes the result of the scan when it is ready.
    pub fn poll(&mut self) {
        let Some(rx) = &self.scan else { return };
        if let Ok(found) = rx.try_recv() {
            for e in found {
                if !self.entries.iter().any(|x| x.font.same(&e.font)) {
                    self.entries.push(e);
                }
            }
            self.sort();
            self.scan = None;
            self.scanned = true;
        }
    }

    /// `true` for a tuned embroidery font.
    pub fn is_tuned(&self, font: &FontRef) -> bool {
        self.entries.iter().any(|e| e.tuned && e.font.same(font))
    }

    /// `true` for a font file whose letters make a monogram (P32): a usual word
    /// in it cannot be read.
    pub fn is_monogram(&self, font: &FontRef) -> bool {
        self.loaded
            .iter()
            .any(|(r, f)| r.same(font) && f.source().special() == Some(emb_letter::special::Special::Monogram))
    }

    /// `true` for a fill font (ADR 0117).
    pub fn is_fill(&self, font: &FontRef) -> bool {
        self.entries.iter().any(|e| e.fill && e.font.same(font))
    }

    /// The quality score of an embroidery font (ADR 0115), if it has one.
    #[cfg(test)]
    pub fn score(&self, font: &FontRef) -> Option<u8> {
        self.entries.iter().find(|e| e.font.same(font)).and_then(|e| e.score)
    }

    /// Embroidery fonts first (the tuned ones before the others), then by
    /// name.
    fn sort(&mut self) {
        self.entries.sort_by(|a, b| {
            let key = |e: &FontEntry| {
                (
                    e.font.kind != FontKind::Embroidery,
                    !e.tuned,
                    e.font.family.to_lowercase(),
                    e.font.style.clone(),
                )
            };
            key(a).cmp(&key(b))
        });
    }

    /// Adds the embroidery fonts in `dir` (and keeps them loaded).
    pub fn add_user_fonts(&mut self, dir: &Path) {
        let Ok(rd) = emb_geom::fs::read_dir(dir) else { return };
        for path in rd.flatten().map(|e| e.path()) {
            if path.extension().and_then(|e| e.to_str()) == Some(emb_letter::embfont::FILE_EXTENSION) {
                self.add_user_font(&path).ok();
            }
        }
    }

    /// Adds one embroidery font file. A font with the same name is replaced,
    /// but not a font of the program that was in a font package of an
    /// earlier version (ADR 0185): a converted font with its name is a copy
    /// from that package, and the program has the newer version.
    /// A large file (a Japanese font with its kanji, P20 Milestone 6) is
    /// read in full only when the font is used: the list gets its names.
    pub fn add_user_font(&mut self, path: &Path) -> Result<FontRef, String> {
        let large = emb_geom::fs::metadata(path).is_ok_and(|m| m.len() > LARGE_FONT_BYTES);
        let (r, tuned, fill, score, font) = if large {
            let h = EmbFont::load_header(path)?;
            (
                FontRef::embroidery(&h.family, &h.style),
                h.tuned,
                h.fill,
                h.quality.map(|q| q.score),
                None,
            )
        } else {
            let f = correct(EmbFont::load(path)?, self.corrections_dir.as_deref());
            let r = FontRef::embroidery(&f.family, &f.style);
            let package_copy = f.style.is_empty()
                && f.notes.starts_with("Converted from")
                && emb_letter::bundled::was_in_package(&f.family);
            if package_copy
                && self
                    .entries
                    .iter()
                    .any(|e| e.font.same(&r) && matches!(e.source, FontSource::EmbBundled(_)))
            {
                return Ok(r);
            }
            (r, f.tuned, f.fill, f.quality.map(|q| q.score), Some(f))
        };
        self.entries.retain(|e| !e.font.same(&r));
        self.loaded.retain(|k, _| !k.same(&r));
        self.entries.push(FontEntry {
            font: r.clone(),
            source: FontSource::EmbFile(path.to_path_buf()),
            tuned,
            fill,
            score,
        });
        if let Some(f) = font {
            let f = with_kerning(AnyFont::Embroidery(Arc::new(f)), self.kerning_dir.as_deref());
            self.loaded.insert(r.clone(), f);
        }
        self.sort();
        Ok(r)
    }

    /// Adds the TrueType or OpenType font file `path` as a font of the
    /// computer (the tutorial steps use a font that is not on each
    /// computer).
    #[cfg(test)]
    pub fn add_computer_font(&mut self, path: &Path) -> Result<FontRef, String> {
        let bytes = emb_geom::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (family, style) =
            emb_letter::face_names(&bytes, 0).ok_or_else(|| format!("{} is not a font", path.display()))?;
        let font = FontRef::new(&family, &style);
        self.entries.retain(|e| !e.font.same(&font));
        self.entries.push(FontEntry {
            font: font.clone(),
            source: FontSource::File(path.to_path_buf(), 0),
            tuned: false,
            fill: false,
            score: None,
        });
        self.sort();
        Ok(font)
    }

    /// Uses the kerning table `table` for its font from now on. The font
    /// keeps the routes of its letters.
    pub fn set_kerning(&mut self, table: &emb_letter::kerning::KerningTable) {
        if self.get(&table.font).is_none() {
            return;
        }
        for (r, f) in &mut self.loaded {
            if r.same(&table.font) {
                *f = with_pairs(f.clone(), table.changes());
            }
        }
    }

    /// Reads the font again when it is used next (after a change of its
    /// letter corrections).
    pub fn reload(&mut self, r: &FontRef) {
        self.loaded.retain(|k, _| !k.same(r));
        self.samples.remove(&(r.family.to_lowercase(), r.kind));
    }

    /// Removes a font (a deleted or renamed alphabet) from the lists. A font
    /// of the program with the name comes back in its place.
    pub fn forget(&mut self, r: &FontRef) {
        self.failed.retain(|(k, _)| !k.same(r));
        self.entries.retain(|e| !e.font.same(r));
        self.loaded.retain(|k, _| !k.same(r));
        self.samples.remove(&(r.family.to_lowercase(), r.kind));
        let bundled = (0..emb_letter::bundled::EMBROIDERY.len())
            .filter_map(bundled_entry)
            .find(|e| e.font.same(r));
        if let Some(e) = bundled {
            self.entries.push(e);
            self.sort();
        }
    }

    /// The font, read when it is first used. `None` if the computer does
    /// not have it.
    pub fn get(&mut self, r: &FontRef) -> Option<AnyFont> {
        if let Some((_, f)) = self.loaded.iter().find(|(k, _)| k.same(r)) {
            return Some(f.clone());
        }
        let e = self.entries.iter().find(|e| e.font.same(r))?.clone();
        self.failed.retain(|(_, at)| at.elapsed() < RETRY_FONT);
        if self.failed.iter().any(|(k, _)| k.same(r)) {
            return None;
        }
        if self.waits_for(&e.source) {
            return None;
        }
        let Some(font) = load(&e.source, self.corrections_dir.as_deref(), self.kerning_dir.as_deref()) else {
            self.failed.push((e.font, Instant::now()));
            return None;
        };
        if let AnyFont::TrueType(f) = &font
            && self.background_routes
        {
            f.set_route_mode(emb_letter::RouteMode::Background);
            if let Some(store) = self.route_store.get_or_insert_with(open_route_store) {
                f.set_route_store(store);
            }
        }
        self.loaded.insert(e.font, font.clone());
        Some(font)
    }

    /// `true` if the font is read already.
    pub fn is_loaded(&self, r: &FontRef) -> bool {
        self.loaded.iter().any(|(k, _)| k.same(r))
    }

    /// `true` if the font must come first: only in a page (ADR 0392). It is
    /// then one of the wanted fonts.
    fn waits_for(&mut self, source: &FontSource) -> bool {
        if let FontSource::File(path, _) = source {
            let waits = crate::web::ON && !emb_geom::fs::is_file(path);
            if waits && !self.wanted_files.contains(path) {
                self.wanted_files.push(path.clone());
            }
            return waits;
        }
        let FontSource::EmbBundled(i) = *source else {
            return false;
        };
        let waits = emb_letter::bundled::waits(i);
        if waits && !self.wanted.contains(&i) {
            self.wanted.push(i);
        }
        waits
    }

    /// The font is needed soon. `true` if it must come first.
    pub fn want(&mut self, font: &FontRef) -> bool {
        #[cfg(test)]
        if self.coming.as_ref().is_some_and(|f| f.same(font)) {
            return true;
        }
        let source = self
            .entries
            .iter()
            .find(|e| e.font.same(font))
            .map(|e| e.source.clone());
        source.is_some_and(|s| self.waits_for(&s))
    }

    /// In a page, the worker makes the routes that wait (a font has no
    /// thread there), some letters at a time.
    fn make_waiting_routes(&mut self) {
        if let Some((r, rx)) = &self.route_job {
            let made = match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                // With an error, these letters have no route.
                made => made.unwrap_or_default(),
            };
            if let Some((_, AnyFont::TrueType(f))) = self.loaded.iter().find(|(k, _)| k.same(r)) {
                f.give_routes(&self.route_glyphs, made.into_iter().collect());
            }
            self.route_job = None;
        }
        if !crate::web::ON {
            return;
        }
        for (r, f) in &self.loaded {
            let AnyFont::TrueType(f) = f else { continue };
            let glyphs = f.waiting();
            if glyphs.is_empty() {
                continue;
            }
            let task = RouteTask::new(f, glyphs.clone());
            if let Ok(rx) = crate::background::start(task, &Default::default(), || ()) {
                self.route_glyphs = glyphs;
                self.route_job = Some((r.clone(), rx));
            }
            return;
        }
    }

    /// The fonts that made new routes of letters since the last call, and
    /// `true` while a font makes routes.
    pub fn routes_changed(&mut self) -> (Vec<FontRef>, bool) {
        let busy = self
            .loaded
            .values()
            .any(|f| matches!(f, AnyFont::TrueType(t) if t.routing()));
        if busy && self.routes_reported.is_some_and(|t| t.elapsed() < ROUTE_LAYOUT_EVERY) {
            return (Vec::new(), true);
        }
        let mut changed = Vec::new();
        for (r, f) in &self.loaded {
            let AnyFont::TrueType(f) = f else { continue };
            let made = f.routes_made();
            if self.routes_seen.get(r).is_none_or(|&seen| seen != made) {
                self.routes_seen.insert(r.clone(), made);
                if made > 0 {
                    changed.push(r.clone());
                }
            }
        }
        if !changed.is_empty() {
            self.routes_reported = Some(Instant::now());
        }
        (changed, busy)
    }

    /// The next [`FontLibrary::routes_changed`] reports each font with
    /// routes. After an undo, a redo or a change of the active design, the
    /// design can have letters that were laid out before their routes were
    /// made (the audit of P20: the routes went into the edit after the
    /// typing, and an undo of that edit took them back).
    pub fn recheck_routes(&mut self) {
        self.routes_seen.clear();
        self.routes_reported = None;
    }

    /// The name of a family in its own font. `None` while it is not made
    /// yet: each call makes a new one only while `budget` is more than 0.
    /// A font that is not in use is read and then let go, so a long list
    /// does not keep all the fonts of the computer.
    pub fn sample(&mut self, family: &str, kind: FontKind, budget: &mut usize) -> Option<Option<Arc<NameSample>>> {
        let key = (family.to_lowercase(), kind);
        if let Some(s) = self.samples.get(&key) {
            return Some(s.clone());
        }
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let entries: Vec<&FontEntry> = self
            .entries
            .iter()
            .filter(|e| e.font.kind == kind && e.font.family.eq_ignore_ascii_case(family))
            .collect();
        let entry = entries
            .iter()
            .find(|e| e.font.style.eq_ignore_ascii_case("regular") || e.font.style.is_empty())
            .or(entries.first())
            .map(|e| (*e).clone());
        if let Some(e) = &entry
            && self.waits_for(&e.source)
        {
            // Its name shows as text until it is here.
            return Some(None);
        }
        let font = entry.and_then(|e| {
            self.loaded
                .iter()
                .find(|(k, _)| k.same(&e.font))
                .map(|(_, f)| f.clone())
                .or_else(|| load(&e.source, self.corrections_dir.as_deref(), None))
        });
        let sample = font.and_then(|f| name_sample(&f, family)).map(Arc::new);
        self.samples.insert(key, sample.clone());
        Some(sample)
    }

    /// The default font (a bundled embroidery font).
    pub fn default_font(&mut self) -> Option<AnyFont> {
        self.get(&FontRef::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY, ""))
    }

    /// Family `family` of kind `kind` in the style `style` if it has it,
    /// else its regular style, else its first style.
    pub fn font_of(&self, family: &str, kind: FontKind, style: &str) -> FontRef {
        let styles = self.styles(family, kind);
        let style = styles
            .iter()
            .find(|s| s.eq_ignore_ascii_case(style))
            .or_else(|| styles.iter().find(|s| s.eq_ignore_ascii_case("regular")))
            .or(styles.first())
            .cloned()
            .unwrap_or_default();
        FontRef {
            family: family.to_string(),
            style,
            kind,
        }
    }

    /// The families, embroidery fonts first, each with its kind.
    pub fn families(&self) -> Vec<(String, FontKind)> {
        let mut seen = std::collections::HashSet::new();
        self.entries
            .iter()
            .filter(|e| seen.insert((e.font.family.to_ascii_lowercase(), e.font.kind)))
            .map(|e| (e.font.family.clone(), e.font.kind))
            .collect()
    }

    pub fn styles(&self, family: &str, kind: FontKind) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.font.kind == kind && e.font.family.eq_ignore_ascii_case(family))
            .map(|e| e.font.style.clone())
            .collect()
    }
}

/// The folders where the operating system keeps fonts.
fn font_dirs() -> Vec<PathBuf> {
    if crate::web::ON {
        // A page sees only the fonts that the user gave it.
        return user_fonts_dir().map(|d| d.join(COMPUTER_FONTS)).into_iter().collect();
    }
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut v = Vec::new();
    if cfg!(windows) {
        v.extend(env("WINDIR").map(|w| w.join("Fonts")));
        v.extend(env("LOCALAPPDATA").map(|l| l.join("Microsoft").join("Windows").join("Fonts")));
    } else if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/System/Library/Fonts"));
        v.push(PathBuf::from("/Library/Fonts"));
        v.extend(env("HOME").map(|h| h.join("Library").join("Fonts")));
    } else {
        v.push(PathBuf::from("/usr/share/fonts"));
        v.push(PathBuf::from("/usr/local/share/fonts"));
        v.extend(env("HOME").map(|h| h.join(".local").join("share").join("fonts")));
        v.extend(env("HOME").map(|h| h.join(".fonts")));
    }
    v
}

/// The font faces in `dirs` and their subfolders.
pub fn scan(dirs: &[PathBuf]) -> Vec<FontEntry> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<FontEntry>) {
        let Ok(rd) = emb_geom::fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let path = entry.path();
            if emb_geom::fs::is_dir(&path) {
                if depth < 5 {
                    walk(&path, depth + 1, out);
                }
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                continue;
            }
            if entry.metadata().map_or(true, |m| m.len() > MAX_FONT_BYTES) {
                continue;
            }
            let Ok(bytes) = emb_geom::fs::read(&path) else { continue };
            for face in 0..emb_letter::face_count(&bytes).min(16) {
                if let Some((family, style)) = emb_letter::face_names(&bytes, face) {
                    out.push(FontEntry {
                        font: FontRef::new(&family, &style),
                        source: FontSource::File(path.clone(), face),
                        tuned: false,
                        fill: false,
                        score: None,
                    });
                }
            }
        }
    }
    let mut out = Vec::new();
    for d in dirs {
        walk(d, 0, &mut out);
    }
    out
}

/// The window that opens when the Lettering tool clicks on the canvas.
#[derive(Debug, Clone)]
pub struct LetteringDialog {
    /// The start of the baseline of the first line.
    pub at: Point,
    pub text: String,
    pub font: FontRef,
    pub height_mm: f64,
    focus: bool,
    /// The lettering object that the window changes (double-click); `None`:
    /// the window adds a new one.
    pub edit: Option<ObjectId>,
    /// Live preview (owner request, 2026-11-13): the object that the canvas
    /// shows while the window is open (the new object, or `edit`).
    shown: Option<ObjectId>,
    /// The text, the font and the height that the canvas shows.
    applied: Option<(String, FontRef, f64)>,
    /// The changes of the window are one undo step.
    key: MergeKey,
    /// The object `edit` when the window opened.
    original: Option<Box<Lettering>>,
    /// The same, for Cancel: `original` moves with a new font.
    first: Option<Box<Lettering>>,
    /// The middle of the text, until a click on the canvas gives it a
    /// place: a window that opens with the tool puts the text in the middle
    /// of the hoop (ADR 0255).
    center: Option<Point>,
    /// The Lettering tool opened the window: it closes with the tool.
    at_tool: bool,
    /// The corner of the canvas where the window opens: it changes when the
    /// letters would be under the window.
    corner: egui::Align2,
    /// The text has the three lines of a badge ([`Baseline::Badge`]).
    pub badge: bool,
    /// The font under the pointer in the font list: the canvas shows it.
    pub hover: Option<FontRef>,
    /// The note about characters that the font does not have, and the
    /// smallest height at which the characters of the text sew well (text
    /// with Japanese, Chinese or Korean characters, P20 Milestone 5), for
    /// the text and the font that they were made for.
    missing: Option<(String, FontRef, Option<String>, Option<f64>)>,
    /// The threads that the preview added for the colors of a font (P32):
    /// they go when another font comes.
    fresh: Vec<emb_model::ThreadId>,
}

/// Makes the merge keys of the Lettering windows different.
static NEXT_KEY: AtomicU64 = AtomicU64::new(0);

impl LetteringDialog {
    pub fn new(at: Point, text: &str, font: FontRef, height_mm: f64) -> LetteringDialog {
        LetteringDialog {
            at,
            text: text.to_string(),
            font,
            height_mm,
            focus: true,
            edit: None,
            shown: None,
            applied: None,
            key: MergeKey::new(format!("lettering-{}", NEXT_KEY.fetch_add(1, Ordering::Relaxed))),
            original: None,
            first: None,
            center: None,
            at_tool: false,
            corner: egui::Align2::LEFT_TOP,
            badge: false,
            hover: None,
            missing: None,
            fresh: Vec::new(),
        }
    }

    /// The window for an existing lettering object.
    pub fn for_object(id: ObjectId, l: &Lettering) -> LetteringDialog {
        LetteringDialog {
            edit: Some(id),
            shown: Some(id),
            badge: l.baseline.is_badge() && !l.direction.is_stacked(),
            applied: Some((l.text.clone(), l.font.clone(), l.height_mm)),
            original: Some(Box::new(l.clone())),
            first: Some(Box::new(l.clone())),
            ..LetteringDialog::new(l.placement.apply(Point::ZERO), &l.text, l.font.clone(), l.height_mm)
        }
    }
}

/// An object that a command waits for: the user clicks it on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// Lettering on line: the line for this lettering object.
    LineFor(ObjectId),
    /// Lettering on line: the lettering object for this line.
    LetteringFor(ObjectId),
    /// Copy Properties: the object to copy from (ADR 0092).
    PropertiesFrom,
}

impl Pick {
    pub fn prompt(self) -> &'static str {
        match self {
            Pick::LineFor(_) => tr("Click the line that becomes the baseline. Esc: cancel."),
            Pick::LetteringFor(_) => tr("Click the lettering to put on this line. Esc: cancel."),
            Pick::PropertiesFrom => tr("Click the object whose properties the selection gets. Esc: cancel."),
        }
    }
}

/// The shortest drag that sets the height of the letters (mm): a shorter
/// drag is a click.
const LEAST_BOX_MM: f64 = 2.0;

/// Canvas input of the Lettering tool (ADR 0255): a click puts the text
/// there (the start of its baseline); a drag of a box puts it on the lower
/// edge of the box, with letters as high as the box.
pub fn tool_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let at = st.snap(map, map.to_design(pos));
        st.place_lettering(at, None);
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        st.draw.box_start = Some(st.snap(map, map.to_design(origin)));
    }
    if response.drag_stopped_by(egui::PointerButton::Primary)
        && let (Some(start), Some(pos)) = (st.draw.box_start.take(), ui.input(|i| i.pointer.latest_pos()))
    {
        let end = st.snap(map, map.to_design(pos));
        let height = (end.y - start.y).abs();
        let at = Point::new(start.x.min(end.x), start.y.max(end.y));
        st.place_lettering(at, (height >= LEAST_BOX_MM).then_some(height));
    }
}

/// True for an embroidery font of an earlier version that is not in the
/// program now: its quality score was below the limit when it left the
/// program (ADR 0115; a font keeps its place, ADR 0116). It is in a font
/// package.
pub fn is_earlier_font(font: &FontRef) -> bool {
    font.kind == FontKind::Embroidery
        && emb_letter::bundled::EARLIER
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&font.family))
}

impl AppState {
    /// Lays out again the lettering whose font made the routes of its
    /// letters in the background (P20 Milestone 4, ADR 0144): the letters
    /// sew in the order of their routes, with fewer trims. The change is a
    /// part of the last edit (`Document::amend`): the edit that typed the
    /// letters. Returns `true` while a font makes routes (the program
    /// paints again soon).
    pub fn poll_routes(&mut self) -> bool {
        self.fonts.make_waiting_routes();
        let (fonts, busy) = self.fonts.routes_changed();
        if fonts.is_empty() {
            return busy;
        }
        let lettering: Vec<(ObjectId, Lettering)> = self
            .doc
            .design()
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) if fonts.iter().any(|f| f.same(&l.font)) => Some((o.id, (**l).clone())),
                _ => None,
            })
            .collect();
        let mut new = Vec::new();
        for (id, l) in lettering {
            let mut n = l.clone();
            if relayout(self, &mut n) && n.letters != l.letters {
                new.push((id, n));
            }
        }
        if !new.is_empty() {
            self.doc.amend(|d| {
                for (id, n) in new {
                    if let Some(o) = d.object_mut(id) {
                        o.kind = ObjectKind::Lettering(Box::new(n));
                    }
                }
            });
        }
        busy
    }
}

/// Why the program has no letters of `font` now.
pub fn no_font(st: &mut AppState, font: &FontRef) -> String {
    if st.fonts.want(font) {
        crate::i18n::fill("The font {} is on its way: one moment.", &[&font.label()])
    } else {
        crate::i18n::fill("{} is not on this computer: choose another font.", &[&font.label()])
    }
}

/// Makes the letters of `l` with its font. Returns `false` (and leaves the
/// letters as they are) if the computer does not have the font.
pub fn relayout(st: &mut AppState, l: &mut Lettering) -> bool {
    // Lettering from shapes needs no font (ADR 0182).
    if emb_letter::relayout_shapes(l) {
        return true;
    }
    match st.fonts.get(&l.font) {
        Some(font) => {
            emb_letter::relayout(l, font.source());
            true
        }
        None => false,
    }
}

impl AppState {
    /// Puts the selected lettering on the selected line: the line becomes
    /// the baseline of the lettering and is no longer an object.
    pub fn lettering_on_line(&mut self) {
        let d = self.doc.design();
        let objs: Vec<_> = self.selection.ids().iter().filter_map(|id| d.object(*id)).collect();
        // Lettering from shapes keeps the places of its letters: no baseline.
        if objs
            .iter()
            .any(|o| matches!(&o.kind, ObjectKind::Lettering(l) if l.from_shapes()))
        {
            self.message = tr("Lettering from shapes keeps the places of its letters: it cannot go on a line.").into();
            return;
        }
        let lettering = objs.iter().find_map(|o| match &o.kind {
            ObjectKind::Lettering(l) => Some((o.id, (**l).clone())),
            _ => None,
        });
        let line = objs.iter().find_map(|o| match &o.kind {
            ObjectKind::Running { path, .. } => Some((o.id, path.clone())),
            _ => None,
        });
        let pick = match (lettering, line, objs.len()) {
            (Some((id, _)), Some((line_id, _)), 2) => return self.put_on_line(id, line_id),
            (Some((id, _)), None, 1) => Pick::LineFor(id),
            (None, Some((line_id, _)), 1) => Pick::LetteringFor(line_id),
            _ => {
                self.message = tr("Select a lettering object (or a line), then use Lettering on line.").into();
                return;
            }
        };
        self.message = pick.prompt().into();
        self.pick = Some(pick);
    }

    /// A click on object `id` while a command waits for it. Returns `true`
    /// if the click was for the command.
    pub fn pick_clicked(&mut self, id: Option<ObjectId>) -> bool {
        let Some(pick) = self.pick else { return false };
        let kind = |st: &AppState, id: ObjectId| st.doc.design().object(id).map(|o| o.kind.clone());
        match (pick, id.and_then(|i| kind(self, i).map(|k| (i, k)))) {
            (Pick::LineFor(l), Some((line, ObjectKind::Running { .. }))) => {
                self.pick = None;
                self.put_on_line(l, line);
            }
            (Pick::LetteringFor(_), Some((_, ObjectKind::Lettering(l)))) if l.from_shapes() => {
                self.message =
                    tr("Lettering from shapes keeps the places of its letters: it cannot go on a line.").into()
            }
            (Pick::LetteringFor(line), Some((l, ObjectKind::Lettering(_)))) => {
                self.pick = None;
                self.put_on_line(l, line);
            }
            (Pick::PropertiesFrom, Some((src, _))) => {
                self.pick = None;
                self.copy_properties_from(src);
            }
            (Pick::PropertiesFrom, None) => self.message = tr("Click an object, or press Esc.").into(),
            (Pick::LineFor(_), _) => {
                self.message = tr("That is not a line. Click a running-stitch line, or press Esc.").into()
            }
            (Pick::LetteringFor(_), _) => {
                self.message = tr("That is not lettering. Click a lettering object, or press Esc.").into()
            }
        }
        true
    }

    /// Makes line `line_id` the baseline of lettering `id`; the line is no
    /// longer an object.
    pub fn put_on_line(&mut self, id: ObjectId, line_id: ObjectId) {
        let d = self.doc.design();
        let (Some(ObjectKind::Lettering(l)), Some(ObjectKind::Running { path, .. })) =
            (d.object(id).map(|o| &o.kind), d.object(line_id).map(|o| &o.kind))
        else {
            return;
        };
        if l.from_shapes() {
            return;
        }
        let (mut l, path) = ((**l).clone(), path.clone());
        let Some(inv) = l.placement.inverse() else { return };
        l.baseline = Baseline::Path {
            path: path.transformed(&inv),
        };
        if !relayout(self, &mut l) {
            self.message = no_font(self, &l.font);
            return;
        }
        self.doc.edit(tr("Lettering on Line"), |d| {
            if let Some(o) = d.object_mut(id) {
                o.kind = ObjectKind::Lettering(Box::new(l));
            }
            d.remove_object(line_id);
        });
        self.selection.set(id);
        self.message = tr("The line is now the baseline. Reshape tool: drag its nodes to change it.").into();
    }

    /// What right-click > Edit opens for the selection: the Monogram window
    /// for a monogram, the Lettering window for one lettering object.
    pub fn edit_target(&self) -> Option<EditTarget> {
        let d = self.doc.design();
        let ids = self.selection.ids();
        let objs: Vec<&emb_model::DesignObject> = ids.iter().filter_map(|id| d.object(*id)).collect();
        if objs
            .iter()
            .filter_map(|o| o.group)
            .any(|g| d.monograms.iter().any(|r| r.group == g))
        {
            return Some(EditTarget::Monogram);
        }
        // Lettering from shapes has no text to edit (ADR 0182).
        let mut letterings = objs
            .iter()
            .filter(|o| matches!(&o.kind, ObjectKind::Lettering(l) if !l.from_shapes()));
        match (letterings.next(), letterings.next()) {
            (Some(o), None) => Some(EditTarget::Lettering(o.id)),
            _ => None,
        }
    }

    /// Right-click > Edit: opens the window that edits the selection.
    /// Returns `false` if the selection has nothing to edit there.
    pub fn edit_selection(&mut self) -> bool {
        match self.edit_target() {
            Some(EditTarget::Monogram) => self.open_monogram(),
            Some(EditTarget::Lettering(id)) => self.edit_lettering(id),
            None => return false,
        }
        true
    }

    /// Opens the Lettering window for lettering object `id` (double-click).
    pub fn edit_lettering(&mut self, id: ObjectId) {
        // Lettering from shapes has no text or font to edit (ADR 0182).
        if let Some(ObjectKind::Lettering(l)) = self.doc.design().object(id).map(|o| &o.kind)
            && !l.from_shapes()
        {
            self.fonts.start_scan();
            let d = LetteringDialog::for_object(id, l);
            self.open_lettering_dialog(d);
        }
    }

    /// The Lettering tool: the window opens at once, and the text goes in
    /// the middle of the hoop until a click gives it a place (ADR 0255).
    pub fn start_lettering(&mut self) {
        self.set_tool(crate::draw::Tool::Lettering);
        if let Some(d) = self.lettering_dialog.as_mut().filter(|d| d.edit.is_none()) {
            // The font can be a new one (Letter with This Font of the
            // Alphabets window).
            d.font = self.letter_font.clone();
            return;
        }
        self.fonts.start_scan();
        let c = self.doc.design().hoop.center;
        let mut d = LetteringDialog::new(c, "", self.letter_font.clone(), self.letter_height);
        d.center = Some(c);
        d.at_tool = true;
        self.open_lettering_dialog(d);
    }

    /// **Badge Lettering**: a new badge in the middle of the hoop, or the
    /// text of the selected badge. Other selected lettering becomes a badge.
    pub fn badge_lettering(&mut self) {
        let selected = self
            .selection
            .single()
            .and_then(|id| match &self.doc.design().object(id)?.kind {
                ObjectKind::Lettering(l) if !l.from_shapes() => Some((id, (**l).clone())),
                _ => None,
            });
        if let Some((id, mut l)) = selected {
            if !l.baseline.is_badge() || l.direction.is_stacked() {
                l.direction = emb_model::TextDirection::Horizontal;
                set_baseline(&mut l, BaselineKind::Badge);
                if !relayout(self, &mut l) {
                    self.message = no_font(self, &l.font);
                    return;
                }
                self.doc.edit(tr("Badge Lettering"), |d| {
                    if let Some(o) = d.object_mut(id) {
                        o.kind = ObjectKind::Lettering(Box::new(l));
                    }
                });
            }
            self.edit_lettering(id);
            return;
        }
        self.fonts.start_scan();
        let c = self.doc.design().hoop.center;
        let hoop = self.hoop_outline(0.0).and_then(|p| p.control_bbox());
        let least = hoop.map_or(100.0, |b| b.width().min(b.height()));
        // The badge fits in the hoop: its radius is 4.5 times the height.
        let height = self.letter_height.min((least * 0.1).floor()).max(4.0);
        let mut d = LetteringDialog::new(c, "", self.letter_font.clone(), height);
        d.badge = true;
        self.open_lettering_dialog(d);
    }

    /// Puts the text of the Lettering window at `at` (the start of its
    /// baseline), with letters `height` high (`None`: as they are). Opens
    /// the window if it is not open.
    fn place_lettering(&mut self, at: Point, height: Option<f64>) {
        if self.lettering_dialog.as_ref().is_none_or(|d| d.edit.is_some()) {
            self.start_lettering();
        }
        let Some(d) = &mut self.lettering_dialog else { return };
        d.center = None;
        d.at = at;
        // The canvas shows the text again, at its new place.
        d.applied = None;
        d.focus = true;
        if let Some(h) = height {
            // A height to read: in steps of 0.1 mm.
            d.height_mm = (h.clamp(2.0, 300.0) * 10.0).round() / 10.0;
        }
    }

    /// Opens the Lettering window. A window that is open keeps its text.
    pub fn open_lettering_dialog(&mut self, d: LetteringDialog) {
        if let Some(old) = self.lettering_dialog.take() {
            self.finish_lettering(old, true);
        }
        self.lettering_dialog = Some(d);
    }

    /// Shows the text of the Lettering window on the canvas, in the font
    /// under the pointer in the font list or else in the font of the
    /// window. All the changes of one window are one undo step.
    pub fn preview_lettering(&mut self, d: &mut LetteringDialog) {
        // The last line of a badge can be empty.
        let text = if d.badge {
            d.text.clone()
        } else {
            d.text.trim_end_matches(['\n', '\r']).to_string()
        };
        let font = d.hover.clone().unwrap_or_else(|| d.font.clone());
        let state = (text.clone(), font.clone(), d.height_mm);
        if d.applied.as_ref() == Some(&state) {
            return;
        }
        // A new font (also the one under the pointer) or height keeps the
        // middle of the text that the canvas shows (ADR 0249).
        let same_text = d.applied.as_ref().is_some_and(|(t, _, _)| *t == text);
        let middle = d
            .shown
            .filter(|_| same_text)
            .and_then(|id| match self.doc.design().object(id).map(|o| &o.kind) {
                Some(ObjectKind::Lettering(l)) => l.middle(),
                _ => None,
            });
        // Text in the middle of the hoop stays there as it gets longer.
        let middle = d.center.or(middle);
        d.applied = Some(state);
        if text.trim().is_empty() {
            if d.edit.is_none() {
                self.take_back_lettering(d);
            }
            return;
        }
        if self.fonts.want(&font) {
            // The next frames ask again.
            d.applied = None;
            self.message = no_font(self, &font);
            return;
        }
        // A font that is not on this computer: the font of the object, or
        // for new lettering the default font.
        let any = match (self.fonts.get(&font), &d.original) {
            (Some(f), _) => Some(f),
            (None, Some(orig)) => self.fonts.get(&orig.font),
            (None, None) => self.fonts.default_font(),
        };
        let Some(any) = any else {
            self.message = no_font(self, &font);
            return;
        };
        let mut l = match &d.original {
            Some(orig) => {
                let mut n = (**orig).clone();
                n.retarget_edits(&text);
                n.text = text;
                n.height_mm = d.height_mm;
                n.font = any.source().font_ref();
                emb_letter::relayout(&mut n, any.source());
                n
            }
            None => {
                let mut l = Lettering::new(&text, any.source().font_ref(), d.height_mm, d.at);
                // New lettering suits the fabric of the design (ADR 0163).
                let change = self.doc.design().fabric_change(&self.fabrics);
                change.satin(&mut l.satin);
                change.fill(&mut l.fill);
                if d.badge {
                    l.baseline = badge_baseline(d.height_mm);
                }
                emb_letter::relayout(&mut l, any.source());
                l
            }
        };
        if l.letters.is_empty() {
            self.message = crate::i18n::fill("{} has none of these characters.", &[&(font.label())]);
            return;
        }
        let moved = middle.and_then(|m| l.keep_middle(m));
        // The next text starts from the new place.
        if let Some(v) = moved {
            match &mut d.original {
                Some(orig) => orig.move_by(v),
                None => d.at += v,
            }
        }
        // Another font brings its threads and its foam (P32, ADR 0340); the
        // threads of a font that was only looked at go again.
        let had = d.original.as_ref().map(|o| o.font.clone());
        let new_font = had.as_ref() != Some(&l.font);
        let before = had.filter(|_| new_font).and_then(|f| self.fonts.get(&f));
        let mut old = std::mem::take(&mut d.fresh);
        let mut new = Vec::new();
        let set_up = |dd: &mut emb_model::Design, t: emb_model::ThreadId| {
            if new_font {
                let own = dd.thread(t).map(|t| t.color);
                new = emb_letter::special::set_up(dd, &mut l, own, any.source(), before.as_ref().map(|b| b.source()));
            }
            ObjectKind::Lettering(Box::new(l))
        };
        let label = match d.edit {
            Some(_) => tr("Change lettering").to_string(),
            None => crate::i18n::fill("Draw {}", &[&crate::i18n::in_sentence(tr("Lettering"))]),
        };
        self.reshape.letter = None;
        match d.shown.filter(|id| self.doc.design().object(*id).is_some()) {
            Some(id) => self.doc.edit_merged(label, d.key.clone(), |dd| {
                let t = dd.object(id).map_or(emb_model::ThreadId(0), |o| o.thread);
                let kind = set_up(dd, t);
                if let Some(o) = dd.object_mut(id) {
                    o.kind = kind;
                    move_ends(o, moved);
                }
                dd.remove_unused_of(&old);
                old.retain(|t| dd.thread(*t).is_some());
            }),
            None if d.edit.is_none() => {
                let current = self.current_thread;
                let id = self.doc.edit_merged(label, d.key.clone(), |dd| {
                    let t = crate::draw::thread_for_new(dd, current);
                    let kind = set_up(dd, t);
                    dd.add_object(t, kind)
                });
                self.current_thread = self.doc.design().object(id).map(|o| o.thread);
                self.selection.set(id);
                d.shown = Some(id);
            }
            None => {}
        }
        old.extend(new);
        d.fresh = old;
    }

    /// Takes back what the window shows on the canvas, if it is still the
    /// last undo step.
    fn take_back_lettering(&mut self, d: &mut LetteringDialog) {
        if self.doc.is_merging(&d.key) {
            self.doc.end_merge();
            self.undo();
        }
        // Another change (a thread) came after the last preview: the text is
        // not the last undo step any more. The next undo steps stay as they
        // are, and the text goes with a step of its own.
        match (d.edit, d.shown, &d.first) {
            (None, Some(id), _) if self.doc.design().object(id).is_some() => {
                self.doc.edit(tr("Cancel"), |dd| dd.remove_object(id));
                self.selection.clear();
            }
            (Some(id), _, Some(first)) => {
                let same = |k: &ObjectKind| matches!(k, ObjectKind::Lettering(l) if l == first);
                let changed = self.doc.design().object(id).is_some_and(|o| !same(&o.kind));
                if changed && d.applied.is_some() {
                    let kind = ObjectKind::Lettering(first.clone());
                    self.doc.edit(tr("Cancel"), |dd| {
                        if let Some(o) = dd.object_mut(id) {
                            o.kind = kind;
                        }
                    });
                }
            }
            _ => {}
        }
        if d.edit.is_none() {
            d.shown = None;
        }
    }

    /// Closes the Lettering window with no change. The tool ends too: it
    /// has no text to place.
    pub fn cancel_lettering(&mut self, d: LetteringDialog) {
        let new = d.edit.is_none();
        self.finish_lettering(d, false);
        if new && self.tool == crate::draw::Tool::Lettering {
            self.set_tool(crate::draw::Tool::Select);
        }
    }

    /// OK (`keep`) or Cancel of the Lettering window.
    pub fn finish_lettering(&mut self, mut d: LetteringDialog, keep: bool) {
        if !keep {
            self.take_back_lettering(&mut d);
            return;
        }
        d.hover = None;
        self.preview_lettering(&mut d);
        self.doc.end_merge_of(&d.key);
        let shown = d
            .shown
            .and_then(|id| self.doc.design().object(id))
            .map(|o| o.kind.clone());
        if let Some(ObjectKind::Lettering(l)) = shown {
            self.letter_font = l.font.clone();
            self.letter_height = l.height_mm;
            if d.edit.is_none() {
                // Lettering is placed one at a time: the tool goes back to
                // Select, so the new lettering can be moved at once (owner,
                // 2026-11-22).
                let label = self.tool.label();
                self.set_tool(crate::draw::Tool::Select);
                self.message = crate::i18n::fill("{} added.", &[&label]);
            }
        }
    }

    /// OK of the Lettering window with `d` (tests).
    #[cfg(test)]
    pub fn apply_lettering_dialog(&mut self, d: LetteringDialog) {
        self.finish_lettering(d, true);
    }

    /// Adds a lettering object as the Lettering window does (tests).
    #[cfg(test)]
    pub fn add_lettering(&mut self, d: LetteringDialog) {
        self.finish_lettering(d, true);
    }
}

/// What right-click > Edit opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTarget {
    /// The Monogram window, to change the selected monogram.
    Monogram,
    /// The Lettering window, to change the text of this lettering object.
    Lettering(ObjectId),
}

/// The corner of the canvas for the Lettering window `d`: the corner that
/// it has, or, if the letters are under the window there, the first corner
/// where the window covers the least of them.
fn clear_corner(ctx: &egui::Context, st: &AppState, d: &LetteringDialog) -> egui::Align2 {
    let size = ctx
        .memory(|m| m.area_rect(egui::Id::new("Lettering")))
        .map(|r| r.size());
    let shown = d
        .shown
        .or(d.edit)
        .and_then(|id| st.doc.design().object(id)?.control_bbox());
    let (Some(canvas), Some(size), Some(b)) = (st.canvas_rect, size, shown) else {
        return d.corner;
    };
    let map = ViewMap::new(canvas, st.view, st.doc.design());
    let letters = egui::Rect::from_two_pos(map.to_screen(b.min), map.to_screen(b.max)).expand(8.0);
    let inside = canvas.shrink(crate::dock::MARGIN);
    let cover = |c: &egui::Align2| {
        let r = c.align_size_within_rect(size, inside).intersect(letters);
        r.width().max(0.0) * r.height().max(0.0)
    };
    // The first corner with the smallest cover (0 if one is free).
    [
        d.corner,
        egui::Align2::LEFT_TOP,
        egui::Align2::RIGHT_TOP,
        egui::Align2::LEFT_BOTTOM,
        egui::Align2::RIGHT_BOTTOM,
    ]
    .into_iter()
    .min_by(|a, b| cover(a).total_cmp(&cover(b)))
    .unwrap_or(d.corner)
}

/// The Lettering window, and the font scan.
pub fn windows(ctx: &egui::Context, st: &mut AppState) {
    st.fonts.poll();
    if st.fonts.scan.is_some() {
        ctx.request_repaint_after(crate::clock::Duration::from_millis(200));
    }
    let Some(mut d) = st.lettering_dialog.take() else {
        return;
    };
    let mut open = true;
    let mut done = false;
    let mut cancel = false;
    // New lettering starts at the canvas; another tool ends it.
    if d.edit.is_none() && d.text.trim().is_empty() && d.at_tool && st.tool != crate::draw::Tool::Lettering {
        return;
    }
    d.corner = clear_corner(ctx, st, &d);
    crate::dock::docked_at(
        crate::kit::Window::new(if d.edit.is_some() {
            tr("Edit Lettering")
        } else if d.badge {
            tr("Badge Lettering")
        } else {
            tr("Lettering")
        })
        .id(egui::Id::new("Lettering")),
        ctx,
        egui::Id::new("Lettering"),
        st.canvas_rect,
        d.corner,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(320.0)
    .show(ctx, |ui| {
        let r = if d.badge {
            crate::letter_control::badge_text_ui(ui, &mut d.text, None).1
        } else {
            ui.label(tr("Text"));
            let r = ui.add(
                egui::TextEdit::multiline(&mut d.text)
                    .desired_rows(2)
                    .desired_width(300.0)
                    .hint_text(tr("Type the text. Enter: new line.")),
            );
            crate::characters::remember(ui.ctx(), &r, None, Default::default());
            r
        };
        crate::characters::button(ui, st);
        if d.focus {
            r.request_focus();
            d.focus = false;
        }
        // A touch screen in the browser: handwriting and the keyboard of the
        // system in a field of the page.
        crate::web::native_text(ui, &r, &mut d.text, true);
        let ctrl_enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
        st.font_hover = None;
        font_picker(ui, st, &mut d.font, "dialog");
        d.hover = st
            .font_hover
            .take()
            .filter(|(salt, _)| salt == "dialog")
            .map(|(_, f)| f);
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Height")).on_hover_text(tr(
                "The height of the capital letters, or of the Japanese, Chinese or Korean characters of the text.",
            ));
            ui.add(
                crate::workspace::drag(&mut d.height_mm)
                    .range(2.0..=300.0)
                    .clamp_existing_to_range(false)
                    .speed(0.2)
                    .length(),
            );
        });
        // One hint, so the window is not high and stays clear of the letters.
        ui.weak(if d.edit.is_none() && st.tool == crate::draw::Tool::Lettering {
            tr("Click the canvas to move the text there, or drag a box as high as the letters.")
        } else {
            tr("The canvas shows the lettering as you type. Point to a font in the list to see it.")
        });
        // Characters that the font does not have (for example Arabic text
        // in a font with Latin letters only). The note is made again only
        // after a change of the text or the font.
        if d.missing
            .as_ref()
            .is_none_or(|(t, f, _, _)| *t != d.text || !f.same(&d.font))
        {
            let (note, from) = st
                .fonts
                .get(&d.font)
                .map(|font| {
                    let mut l = Lettering::new(&d.text, d.font.clone(), d.height_mm, Point::ZERO);
                    emb_letter::relayout(&mut l, font.source());
                    let from = l
                        .range_mm
                        .filter(|_| l.font.kind == FontKind::TrueType && d.text.chars().any(emb_letter::layout::is_cjk))
                        .map(|r| r.0);
                    (l.missing_warning(), from)
                })
                .unwrap_or((None, None));
            d.missing = Some((d.text.clone(), d.font.clone(), note, from));
        }
        if let Some((_, _, _, Some(from))) = &d.missing {
            let text = crate::i18n::fill(
                "The characters of this text sew well from a height of {}.",
                &[&crate::workspace::units().fmt_dec(*from, 1)],
            );
            if d.height_mm < from - 1e-6 {
                ui.colored_label(ui.visuals().warn_fg_color, text);
            } else {
                ui.weak(text);
            }
        }
        if let Some((_, _, Some(text), _)) = &d.missing {
            missing_note(ui, text);
        }
        ui.separator();
        ui.horizontal(|ui| {
            let action = if d.edit.is_some() {
                tr("Change Lettering")
            } else {
                tr("Add Lettering")
            };
            let ok = crate::kit::main_button(ui, !d.text.trim().is_empty(), action).on_hover_text(tr("Ctrl+Enter"));
            if ok.clicked() || (ctrl_enter && !d.text.trim().is_empty()) {
                done = true;
            }
            if crate::kit::button(ui, tr("Cancel")).clicked() {
                cancel = true;
            }
        });
    });
    if done {
        // Ctrl+Enter may have added a new line to the text: the preview
        // does not use it.
        st.finish_lettering(d, true);
    } else if !open || cancel {
        st.cancel_lettering(d);
    } else {
        st.preview_lettering(&mut d);
        st.lettering_dialog = Some(d);
    }
}

/// The note for a text with characters that its font does not have, with
/// the bundled fonts for Arabic and Devanagari text.
fn missing_note(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(ui.visuals().warn_fg_color)).wrap());
    ui.add(
        egui::Label::new(
            egui::RichText::new(crate::i18n::fill(
                "Use a font that has these characters. {} has Arabic letters, and {} has Devanagari letters.",
                &[&emb_letter::bundled::ARABIC.0, &emb_letter::bundled::DEVANAGARI.0],
            ))
            .weak(),
        )
        .wrap(),
    );
}

/// "embroidery" or "TrueType", for lists.
pub fn kind_name(k: FontKind) -> &'static str {
    match k {
        FontKind::Embroidery => tr("embroidery"),
        FontKind::TrueType => tr("TrueType"),
    }
}

/// Family and style lists. Returns `true` if the font changed.
pub fn font_picker(ui: &mut egui::Ui, st: &mut AppState, font: &mut FontRef, salt: &str) -> bool {
    st.fonts.start_scan();
    let mut changed = false;
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Font"));
        let families = st.fonts.families();
        // A click in the list (in its search field, on its scroll bar)
        // keeps it open; a click on a font closes it.
        egui::ComboBox::from_id_salt(("font_family", salt))
            .selected_text(&font.family)
            .width(180.0)
            .height(320.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut st.font_filter)
                        .hint_text(tr("Search"))
                        .desired_width(160.0),
                );
                if !st.fonts.scanned {
                    ui.weak(tr("Finding the fonts of this computer…"));
                }
                let filter = st.font_filter.to_lowercase();
                // The rows: a title (`None`) before the fonts of each kind.
                let mut rows: Vec<(Option<&String>, FontKind)> = Vec::new();
                for (f, kind) in families.iter().filter(|(f, _)| f.to_lowercase().contains(&filter)) {
                    if rows.last().is_none_or(|(_, k)| k != kind) {
                        rows.push((None, *kind));
                    }
                    rows.push((Some(f), *kind));
                }
                let mut budget = SAMPLES_PER_FRAME;
                let mut pending = false;
                let mut clicked = None;
                egui::ScrollArea::vertical()
                    .id_salt(("font_rows", salt))
                    .max_height(300.0)
                    .show_rows(ui, FONT_ROW, rows.len(), |ui, range| {
                        for (f, kind) in &rows[range] {
                            let Some(f) = f else {
                                ui.add_sized(
                                    [ui.available_width(), FONT_ROW],
                                    egui::Label::new(
                                        egui::RichText::new(match kind {
                                            FontKind::Embroidery => tr("Embroidery fonts"),
                                            FontKind::TrueType => tr("TrueType fonts"),
                                        })
                                        .weak(),
                                    ),
                                );
                                continue;
                            };
                            let on = font.kind == *kind && font.family.eq_ignore_ascii_case(f);
                            let sample = st.fonts.sample(f, *kind, &mut budget);
                            pending |= sample.is_none();
                            let r = font_row(ui, f, sample.flatten().as_deref(), on);
                            if r.hovered() || r.clicked() {
                                let picked = st.fonts.font_of(f, *kind, &font.style);
                                if r.clicked() {
                                    clicked = Some(picked.clone());
                                }
                                st.font_hover = Some((salt.to_string(), picked));
                            }
                        }
                    });
                if pending {
                    ui.ctx().request_repaint();
                }
                if let Some(f) = clicked {
                    *font = f;
                    changed = true;
                    ui.close();
                }
            });
        let styles = st.fonts.styles(&font.family, font.kind);
        if styles.len() > 1 {
            // (The property bar is one line that scrolls to the side.)
            if salt != "bar" {
                crate::kit::next_line(ui);
            }
            egui::ComboBox::from_id_salt(("font_style", salt))
                .selected_text(&font.style)
                .show_ui(ui, |ui| {
                    for s in styles {
                        if ui.selectable_label(font.style.eq_ignore_ascii_case(&s), &s).clicked() {
                            font.style = s;
                            changed = true;
                        }
                    }
                });
        }
    });
    changed
}

/// The stitch type list of TrueType lettering.
fn stitch_combo(ui: &mut egui::Ui, stitch: &mut LetterStitch) {
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Stitch type"));
        egui::ComboBox::from_id_salt("letter_stitch")
            .selected_text(stitch_name(*stitch))
            .show_ui(ui, |ui| {
                for s in [LetterStitch::Auto, LetterStitch::Satin, LetterStitch::Fill] {
                    ui.selectable_value(stitch, s, stitch_name(s));
                }
            })
            .response
            .on_hover_text(tr(
                "Automatic: satin, but fill for letters with strokes too wide for satin.",
            ));
    });
}

fn justify_name(j: Justify) -> &'static str {
    match j {
        Justify::Left => tr("Left"),
        Justify::Center => tr("Center"),
        Justify::Right => tr("Right"),
        Justify::Full => tr("Justified"),
    }
}

/// The kinds of baseline in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BaselineKind {
    Straight,
    ArcOver,
    ArcUnder,
    CircleCw,
    CircleCcw,
    OvalCw,
    OvalCcw,
    Badge,
    Line,
}

impl BaselineKind {
    const ALL: [BaselineKind; 9] = [
        BaselineKind::Straight,
        BaselineKind::ArcOver,
        BaselineKind::ArcUnder,
        BaselineKind::CircleCw,
        BaselineKind::CircleCcw,
        BaselineKind::OvalCw,
        BaselineKind::OvalCcw,
        BaselineKind::Badge,
        BaselineKind::Line,
    ];

    fn of(b: &Baseline) -> BaselineKind {
        match b {
            Baseline::Straight => BaselineKind::Straight,
            Baseline::Arc { clockwise: true, .. } => BaselineKind::ArcOver,
            Baseline::Arc { clockwise: false, .. } => BaselineKind::ArcUnder,
            Baseline::Circle { clockwise: true, .. } => BaselineKind::CircleCw,
            Baseline::Circle { clockwise: false, .. } => BaselineKind::CircleCcw,
            Baseline::Oval { clockwise: true, .. } => BaselineKind::OvalCw,
            Baseline::Oval { clockwise: false, .. } => BaselineKind::OvalCcw,
            Baseline::Badge { .. } => BaselineKind::Badge,
            Baseline::Path { .. } => BaselineKind::Line,
        }
    }

    fn name(self) -> &'static str {
        match self {
            BaselineKind::Straight => tr("Straight"),
            BaselineKind::ArcOver => tr("Arc over"),
            BaselineKind::ArcUnder => tr("Arc under"),
            BaselineKind::CircleCw => tr("Circle, clockwise"),
            BaselineKind::CircleCcw => tr("Circle, counter-clockwise"),
            BaselineKind::OvalCw => tr("Oval, clockwise"),
            BaselineKind::OvalCcw => tr("Oval, counter-clockwise"),
            BaselineKind::Badge => tr("Badge"),
            BaselineKind::Line => tr("Line"),
        }
    }

    fn help(self) -> &'static str {
        match self {
            BaselineKind::Straight => tr("The letters stand on a straight line."),
            BaselineKind::ArcOver => tr("The letters stand on top of an arc. Drag the center of the arc to change it."),
            BaselineKind::ArcUnder => tr("The letters hang under an arc. Drag the center of the arc to change it."),
            BaselineKind::CircleCw => tr("The letters go round a circle, outside it, from the top."),
            BaselineKind::CircleCcw => tr("The letters go round a circle, inside it, from the bottom."),
            BaselineKind::OvalCw => tr("The letters go round an oval, outside it, from the top."),
            BaselineKind::OvalCcw => tr("The letters go round an oval, inside it, from the bottom."),
            BaselineKind::Badge => tr(
                "The first line goes over the top, the last line along the bottom, and the lines between them are straight in the middle.",
            ),
            BaselineKind::Line => tr(
                "Draw a line (Run tool), select the lettering, use Lettering > Lettering > \
                 Lettering on line, then click the line.",
            ),
        }
    }
}

/// Changes the baseline of `l` to `kind` and keeps the text where it is.
pub(crate) fn set_baseline(l: &mut Lettering, kind: BaselineKind) {
    let old = l.baseline.clone();
    let width: f64 = l.letters.iter().filter(|x| x.line == 0).map(|x| 2.0 * x.center.x).sum();
    let radius = old
        .radius()
        .unwrap_or_else(|| ((width / 2.1).max(2.0 * l.height_mm) * 2.0).round() / 2.0);
    let radii = old
        .radii()
        .unwrap_or((radius, (radius * 0.6).max(emb_model::baseline::MIN_RADIUS_MM)));
    let new = match kind {
        BaselineKind::Straight => Baseline::Straight,
        BaselineKind::OvalCw | BaselineKind::OvalCcw => Baseline::Oval {
            rx_mm: radii.0,
            ry_mm: radii.1,
            clockwise: kind == BaselineKind::OvalCw,
            tilt_deg: match old {
                Baseline::Oval { tilt_deg, .. } => tilt_deg,
                _ => 0.0,
            },
        },
        BaselineKind::Badge => badge_baseline(l.height_mm),
        BaselineKind::ArcOver | BaselineKind::ArcUnder => Baseline::Arc {
            radius_mm: radius,
            clockwise: kind == BaselineKind::ArcOver,
        },
        BaselineKind::CircleCw | BaselineKind::CircleCcw => Baseline::Circle {
            radius_mm: radius,
            clockwise: kind == BaselineKind::CircleCw,
        },
        BaselineKind::Line => return,
    };
    if new.is_badge() {
        // The middle of the text is the middle of the badge.
        if let Some(m) = l.middle().and_then(|m| Some(l.placement.inverse()?.apply(m))) {
            l.placement = Transform::translate(m.x, m.y).then(l.placement);
        }
        l.baseline = new;
        return;
    }
    // From a straight line to a curve: the middle of the text goes to the
    // top (or the bottom) of the curve.
    if old.is_straight() && !new.is_straight() {
        let mid = match l.justify {
            Justify::Left => width / 2.0,
            Justify::Center => 0.0,
            Justify::Right => -width / 2.0,
            // On a curve, full lines are in the middle too.
            Justify::Full => width / 2.0,
        };
        l.placement = Transform::translate(mid, 0.0).then(l.placement);
        if l.justify != Justify::Full {
            l.justify = Justify::Center;
        }
    }
    // The start of the old line and the new line are at the same place.
    let (a, b) = (old.frame(0.0, 0.0, 0.5).0, new.frame(0.0, 0.0, 0.5).0);
    l.placement = Transform::translate(a.x - b.x, a.y - b.y).then(l.placement);
    l.baseline = new;
}

/// The oval of a new badge with letters of `height_mm`.
pub(crate) fn badge_baseline(height_mm: f64) -> Baseline {
    let r = (height_mm * 7.0).round() / 2.0;
    Baseline::Badge {
        rx_mm: r,
        ry_mm: r,
        middle_percent: 100.0,
    }
}

/// The baseline list and the radius. Returns `true` on a change.
fn baseline_ui(ui: &mut egui::Ui, n: &mut Lettering, drag: &mut bool) -> bool {
    let mut changed = false;
    let now = BaselineKind::of(&n.baseline);
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Baseline")).on_hover_text(tr("The line that the letters stand on."));
        // All of the list at once if it has room under the field: over it,
        // the list would cover the canvas of a phone.
        let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - 60.0;
        let height = room.clamp(100.0, 320.0);
        egui::ComboBox::from_id_salt("letter_baseline")
            .selected_text(tr(now.name()))
            .height(height)
            .show_ui(ui, |ui| {
                for k in BaselineKind::ALL {
                    let enabled = k != BaselineKind::Line || now == BaselineKind::Line;
                    let r = ui
                        .add_enabled(enabled, egui::Button::selectable(now == k, tr(k.name())))
                        .on_hover_text(k.help())
                        .on_disabled_hover_text(k.help());
                    if r.clicked() && k != now {
                        set_baseline(n, k);
                        changed = true;
                    }
                }
            });
    });
    if let Baseline::Arc { radius_mm, .. } | Baseline::Circle { radius_mm, .. } = &mut n.baseline {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Radius")).on_hover_text(tr("The radius of the baseline circle."));
            let r = ui.add(
                crate::workspace::drag(radius_mm)
                    .range(emb_model::baseline::MIN_RADIUS_MM..=2000.0)
                    .clamp_existing_to_range(false)
                    .speed(0.2)
                    .length(),
            );
            *drag |= crate::number_field::dragging(&r);
            changed |= r.changed();
        });
    }
    changed |= crate::letter_control::oval_ui(ui, &mut n.baseline, drag);
    if !n.baseline.is_straight() && !n.baseline.is_badge() {
        changed |= ui
            .checkbox(&mut n.upright, tr("Letters stay upright"))
            .on_hover_text(tr("The letters do not turn with the baseline."))
            .changed();
    }
    changed
}

/// The values of the selected letter. Returns `Some(true)` if the change
/// needs a new layout, `Some(false)` if the letter moves only.
fn letter_ui(ui: &mut egui::Ui, n: &mut Lettering, letter: usize, drag: &mut bool) -> Option<bool> {
    let true_type = n.font.kind == FontKind::TrueType;
    let l = n.letters.get(letter)?.clone();
    let old = n.edit(l.index).cloned().unwrap_or(LetterEdit::new(l.index));
    let mut e = old.clone();
    ui.separator();
    // The number of the letter: lettering from shapes lays its letters out
    // in the order in which they sew (ADR 0221), so it counts by index.
    let (number, count) = match &n.shapes {
        Some(s) => (l.index + 1, s.letters.len()),
        None => (letter + 1, n.letters.len()),
    };
    ui.strong(crate::i18n::fill(
        "Letter \u{201c}{}\u{201d} ({} of {})",
        &[&l.text, &number, &count],
    ));
    let mut value = |ui: &mut egui::Ui, label: &str, help: &str, v: &mut f64, speed: f64, suffix: &str| {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label).on_hover_text(help);
            let r = ui.add(crate::workspace::drag(v).speed(speed).unit(suffix).max_decimals(2));
            *drag |= crate::number_field::dragging(&r);
        });
    };
    // Lettering from shapes has no kerning: its letters stay at their
    // places (ADR 0182).
    if n.shapes.is_none() {
        value(
            ui,
            tr("Kerning"),
            tr("Extra space before the letter. The letters after it on the line move too."),
            &mut e.kern_mm,
            0.05,
            " mm",
        );
    }
    value(
        ui,
        tr("Move along"),
        tr("Move the letter along the baseline."),
        &mut e.offset.x,
        0.05,
        " mm",
    );
    value(
        ui,
        tr("Move down"),
        tr("Move the letter down from the baseline."),
        &mut e.offset.y,
        0.05,
        " mm",
    );
    let mut size = e.scale * 100.0;
    value(ui, tr("Size"), tr("The size of this letter."), &mut size, 0.5, " %");
    // Only a change: the way to percent and back is not exact.
    if size != e.scale * 100.0 {
        e.scale = (size / 100.0).clamp(0.1, 10.0);
    }
    value(
        ui,
        tr("Turn"),
        tr("Turn the letter about its middle."),
        &mut e.rotate_deg,
        0.5,
        "\u{b0}",
    );
    if true_type {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Stitch type")).on_hover_text(tr(
                "The stitch type of this letter. As the object: the stitch type of the lettering.",
            ));
            egui::ComboBox::from_id_salt("one_letter_stitch")
                .selected_text(e.stitch.map_or(tr("As the object"), stitch_name))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut e.stitch, None, tr("As the object"));
                    for s in [LetterStitch::Auto, LetterStitch::Satin, LetterStitch::Fill] {
                        ui.selectable_value(&mut e.stitch, Some(s), stitch_name(s));
                    }
                });
        });
    }
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Underlay")).on_hover_text(tr(words::UNDERLAY_HELP));
        egui::ComboBox::from_id_salt("one_letter_underlay")
            .selected_text(e.underlay.as_ref().map_or(tr("As the object"), words::underlay))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut e.underlay, None, tr("As the object"));
                for u in [Underlay::Light, Underlay::Auto, Underlay::Heavy, Underlay::None] {
                    let name = words::underlay(&u);
                    ui.selectable_value(&mut e.underlay, Some(u), name);
                }
            });
    });
    if e.shape.is_some() {
        ui.weak(tr("The shape of this letter was changed by hand."));
    }
    let mut reset = false;
    ui.horizontal(|ui| {
        reset = ui
            .add_enabled(!old.is_empty(), egui::Button::new(tr("Reset letter")))
            .on_hover_text(tr("Remove all changes by hand from this letter."))
            .clicked();
        if ui
            .add_enabled(!n.edits.is_empty(), egui::Button::new(tr("Reset all letters")))
            .clicked()
        {
            n.edits.clear();
            reset = true;
        }
    });
    if reset {
        n.reset_letter(l.index);
        return Some(true);
    }
    if e == old {
        return None;
    }
    if e.kern_mm != old.kern_mm || e.stitch != old.stitch {
        *n.edit_mut(l.index) = e;
        n.prune_edits();
        return Some(true);
    }
    n.change_letter(letter, |x| *x = e);
    Some(false)
}

/// A small picture of an envelope shape.
pub(crate) fn envelope_icon(ui: &mut egui::Ui, shape: EnvelopeShape, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 30.0), egui::Sense::click());
    let v = ui.visuals();
    let stroke = if on {
        v.selection.stroke
    } else if resp.hovered() {
        v.widgets.hovered.fg_stroke
    } else {
        v.widgets.inactive.fg_stroke
    };
    if on {
        ui.painter()
            .rect_filled(rect, 3.0, v.selection.bg_fill.gamma_multiply(0.4));
    }
    let e = emb_model::Envelope { shape, amount: 0.6 };
    let inner = rect.shrink2(egui::vec2(5.0, 9.0));
    let h = inner.height();
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    for i in 0..=16 {
        let u = i as f64 / 16.0;
        let (up, down) = e.edges(u);
        let x = inner.left() + inner.width() * u as f32;
        top.push(egui::pos2(x, inner.top() - up as f32 * h));
        bottom.push(egui::pos2(x, inner.bottom() + down as f32 * h));
    }
    let mut outline = top.clone();
    outline.extend(bottom.iter().rev());
    ui.painter()
        .add(egui::Shape::closed_line(outline, egui::Stroke::new(1.2, stroke.color)));
    resp.on_hover_text(tr(shape.name()))
}

/// Lettering art: the envelope gallery and its amount. Returns `true` if
/// the letters need a new layout.
fn envelope_ui(ui: &mut egui::Ui, n: &mut Lettering, drag: &mut bool) -> bool {
    ui.separator();
    ui.strong(tr("Lettering art"))
        .on_hover_text(tr("Bend the text into a shape (an envelope)."));
    if !n.baseline.is_straight() {
        ui.weak(tr("Lettering art needs a straight baseline."));
        return false;
    }
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for shape in EnvelopeShape::ALL {
            let on = n.envelope.shape == shape;
            if envelope_icon(ui, shape, on).clicked() && !on {
                n.envelope.shape = shape;
                if n.envelope.amount == 0.0 {
                    n.envelope.amount = emb_model::Envelope::default().amount;
                }
                changed = true;
            }
        }
    });
    if n.envelope.shape != EnvelopeShape::None {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Amount"))
                .on_hover_text(tr("How far the edges of the text move, as a part of the text height."));
            let mut pct = n.envelope.amount * 100.0;
            let r = ui.add(
                crate::workspace::slider(&mut pct, 0.0..=emb_model::envelope::MAX_AMOUNT * 100.0)
                    .clamping(egui::SliderClamping::Edits)
                    .suffix(" %")
                    .fixed_decimals(0),
            );
            if r.changed() {
                n.envelope.amount = pct / 100.0;
                changed = true;
            }
            *drag |= crate::number_field::dragging(&r);
        });
    }
    changed
}

fn order_name(o: LetterOrder) -> &'static str {
    match o {
        LetterOrder::Text => tr("In text order"),
        LetterOrder::CenterOut => tr("Center out"),
        LetterOrder::Closest => tr("Closest Join"),
        LetterOrder::RightToLeft => tr("Right to left"),
    }
}

fn order_help(o: LetterOrder) -> &'static str {
    match o {
        LetterOrder::Text => tr("The letters sew in the order of the text, each part as it comes."),
        LetterOrder::CenterOut => tr(
            "From the middle letter to the right end, then from the middle to the left end. \
             For caps. The parts of each letter sew with as few trims as possible.",
        ),
        LetterOrder::RightToLeft => {
            tr("Each line sews from its last letter to its first letter. Each letter starts at its right side.")
        }
        LetterOrder::Closest => tr(
            "The nearest letter next. The parts of each letter sew with as few trims as possible: \
             a travel stitch where the next stitches cover it.",
        ),
    }
}

/// The sew order and the connections of the letters (no new layout).
fn order_ui(ui: &mut egui::Ui, n: &mut Lettering, drag: &mut bool) {
    ui.separator();
    ui.strong(tr("Sew Order"));
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Order"));
        egui::ComboBox::from_id_salt("letter_order")
            .selected_text(order_name(n.order))
            .show_ui(ui, |ui| {
                for o in [
                    LetterOrder::Text,
                    LetterOrder::RightToLeft,
                    LetterOrder::CenterOut,
                    LetterOrder::Closest,
                ] {
                    // The letters of shapes have their own order, and stacked
                    // text has no lines from right to left.
                    let lines = !n.from_shapes() && !n.direction.is_stacked();
                    if o == LetterOrder::RightToLeft && !lines && n.order != o {
                        continue;
                    }
                    ui.selectable_value(&mut n.order, o, order_name(o))
                        .on_hover_text(order_help(o));
                }
            })
            .response
            .on_hover_text(order_help(n.order));
    });
    crate::letter_control::line_order_ui(ui, n);
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Trim gaps longer than"))
            .on_hover_text(tr("A shorter gap between two parts gets a travel stitch."));
        let r = ui.add(
            crate::workspace::drag(&mut n.trim_over_mm)
                .range(0.0..=20.0)
                .clamp_existing_to_range(false)
                .speed(0.05)
                .length(),
        );
        *drag |= crate::number_field::dragging(&r);
    });
    let mut jump = n.connection == LetterConnection::Jump;
    if ui
        .checkbox(&mut jump, tr("Jumps, no trims"))
        .on_hover_text(tr(
            "For machines with no trimmer: the long gaps are jumps. Cut them by hand.",
        ))
        .changed()
    {
        n.connection = if jump {
            LetterConnection::Jump
        } else {
            LetterConnection::Trim
        };
    }
    if !n.from_shapes() && !n.direction.is_stacked() {
        let mut join = n.connection == LetterConnection::Baseline;
        if ui
            .checkbox(&mut join, tr("Join letters along the baseline"))
            .on_hover_text(tr(
                "The letters of a word join with run stitches on the baseline, with no trim. Letters that do not start or end near the baseline keep their trim.",
            ))
            .changed()
        {
            n.connection = if join {
                LetterConnection::Baseline
            } else {
                LetterConnection::Trim
            };
        }
    }
}

fn stitch_name(s: LetterStitch) -> &'static str {
    match s {
        LetterStitch::Auto => tr("Automatic"),
        LetterStitch::Satin => tr("Satin"),
        LetterStitch::Fill => tr("Fill"),
    }
}

/// Object Properties of a lettering object.
pub fn properties(ui: &mut egui::Ui, st: &mut AppState, id: ObjectId, l: &Lettering) {
    let mut n = l.clone();
    let mut drag = false;
    // Lettering from shapes has no text, font, spacing or baseline: its
    // letters stay where the shapes were (ADR 0182).
    let shapes = l.from_shapes();
    let has_font = shapes || st.fonts.get(&l.font).is_some();
    // Several texts (`multi_props`): each keeps its text and its letters.
    let many = st.selection.len() > 1;
    let typing = if shapes {
        ui.strong(l.font_label());
        ui.add(
            egui::Label::new(
                egui::RichText::new(tr(
                    "The letters are the shapes that the lettering was made from. It has no text and no font.",
                ))
                .weak(),
            )
            .wrap(),
        );
        // Japanese text: the letters are made again with the steps of kana
        // and kanji (ADR 0218), on a job with its progress window.
        let mut japanese = l.shapes.as_ref().is_some_and(|s| s.japanese);
        let free = st.shapes_job.is_none();
        let check = ui
            .add_enabled(free, egui::Checkbox::new(&mut japanese, tr("Japanese text")))
            .on_hover_text(tr(
                "The text is Japanese (kana and kanji). The program makes the letters again with the steps of Japanese letters: the ends of the strokes stay in the shapes.",
            ))
            .on_disabled_hover_text(tr("Letters are made now. Wait until they are done."));
        if check.changed() {
            st.start_japanese_text(id, japanese);
        }
        false
    } else if many {
        false
    } else {
        if n.baseline.is_badge() && !n.direction.is_stacked() {
            crate::letter_control::badge_text_ui(ui, &mut n.text, Some(id)).0
        } else {
            ui.label(tr("Text"));
            let text = ui.add(
                egui::TextEdit::multiline(&mut n.text)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            crate::characters::remember(ui.ctx(), &text, Some(id), Default::default());
            crate::web::native_text(ui, &text, &mut n.text, true);
            text.has_focus()
        }
    };
    if !shapes && !many {
        crate::characters::button(ui, st);
    }
    if !has_font && st.fonts.want(&l.font) {
        ui.weak(no_font(st, &l.font));
    } else if !has_font {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            crate::i18n::fill(
                "{} is not on this computer. The letters stay as they are until you choose another font.",
                &[&l.font.label()],
            ),
        );
        if is_earlier_font(&l.font) {
            ui.add(
                egui::Label::new(tr(
                    "This font was in the program before. It is now in the font package \"Fonts of \
                     earlier versions\": Lettering > Fonts > More Fonts.",
                ))
                .wrap(),
            );
        }
    }
    if !shapes {
        font_picker(ui, st, &mut n.font, "properties");
    }
    style_ui(ui, st, &mut n, &mut drag);
    let mut slider = |ui: &mut egui::Ui,
                      label: &str,
                      help: &str,
                      v: &mut f64,
                      range: std::ops::RangeInclusive<f64>,
                      suffix: &str| {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label).on_hover_text(help);
            let r = ui.add(
                crate::workspace::slider(v, range)
                    .clamping(egui::SliderClamping::Edits)
                    .unit_decimals(suffix, 2),
            );
            drag |= crate::number_field::dragging(&r);
        });
    };
    slider(
        ui,
        tr("Height"),
        tr("The height of the capital letters, or of the Japanese, Chinese or Korean characters of the text."),
        &mut n.height_mm,
        2.0..=150.0,
        crate::workspace::MM,
    );
    if let Some((lo, hi)) = l.range_mm {
        let text = crate::i18n::fill(
            "Size range of the font: {}",
            &[&crate::workspace::units().fmt_range(lo, hi, 0)],
        );
        if l.size_warning().is_some() {
            ui.colored_label(ui.visuals().warn_fg_color, text);
        } else {
            ui.weak(text);
        }
    }
    if let Some(text) = l.missing_warning() {
        missing_note(ui, &text);
    }
    if !shapes {
        slider(
            ui,
            tr("Letter spacing"),
            tr("Extra space after each letter."),
            &mut n.letter_spacing_mm,
            -5.0..=20.0,
            crate::workspace::MM,
        );
    }
    if !shapes && n.text.contains('\n') {
        slider(
            ui,
            tr("Line spacing"),
            tr("The distance between lines, as a part of the normal line distance of the font."),
            &mut n.line_spacing,
            0.5..=3.0,
            "×",
        );
    }
    let mut layout = false;
    // The lines of a badge are always in the middle.
    let badge = n.baseline.is_badge() && !n.direction.is_stacked();
    if !shapes && !badge {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Align")).on_hover_text(tr(
                "Where the text starts on the baseline. On a line: at its start, middle or end.",
            ));
            let mut all = [Justify::Left, Justify::Center, Justify::Right]
                .map(|j| (j, justify_name(j), ""))
                .to_vec();
            // Full needs lines, or a line of the design to be as long as.
            // Stacked text has columns, which do not get longer.
            let lines = n.text.contains('\n') || n.baseline.path_length().is_some();
            if n.justify == Justify::Full || (lines && !n.direction.is_stacked()) {
                all.push((
                    Justify::Full,
                    justify_name(Justify::Full),
                    tr("All lines are as long as the longest one: their letters get more space."),
                ));
            }
            crate::kit::choice(ui, &mut n.justify, &all);
        });
    }
    if !shapes {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Text direction")).on_hover_text(tr(
                "Stacked: each letter upright, one under the other. Each line of text is a column. Stacked text has no arc, envelope or underline.",
            ));
            egui::ComboBox::from_id_salt("text_direction")
                .selected_text(tr(n.direction.name()))
                .show_ui(ui, |ui| {
                    for d in emb_model::TextDirection::ALL {
                        ui.selectable_value(&mut n.direction, d, tr(d.name()));
                    }
                });
        });
        if !n.direction.is_stacked() {
            // Each of more texts keeps its own baseline (`multi_props`).
            if !many {
                layout |= baseline_ui(ui, &mut n, &mut drag);
            }
            drag |= crate::letter_control::fit_ui(ui, &mut n);
        }
    }
    drag |= crate::letter_control::shape_ui(ui, &mut n);
    let (threads, own) = design_threads(st, id);
    // The letters of one thread of a text (ADR 0298): the thread is that of
    // the object.
    if !many && n.piece.is_none() {
        crate::letter_control::colors_ui(ui, &mut n, &threads, own);
    }
    layout |= envelope_ui(ui, &mut n, &mut drag);
    order_ui(ui, &mut n, &mut drag);
    if !shapes {
        ui.checkbox(&mut n.kerning, tr("Kerning")).on_hover_text(tr(
            "Use the letter pairs of the font (for example \"AV\") to set the space between letters.",
        ));
    }
    // An embroidery font has one shape for each letter, but a font with
    // fill letters for large lettering has two (ADR 0120).
    let one_shape = n.font.kind == FontKind::Embroidery
        && !matches!(st.fonts.get(&n.font), Some(emb_letter::AnyFont::Embroidery(e)) if e.fill_letters.is_some());
    if one_shape {
        ui.weak(tr("The letters of an embroidery font keep their own stitch types."));
    } else {
        stitch_combo(ui, &mut n.stitch);
    }
    match crate::letter_edit::selected_letter(st) {
        _ if many => {}
        Some(i) => {
            if let Some(needs) = letter_ui(ui, &mut n, i, &mut drag) {
                layout |= needs;
            }
            let letter = n.letters.get(i).filter(|x| !x.text.is_empty() && n.piece.is_none());
            if let Some(index) = letter.map(|x| x.index) {
                let (threads, own) = design_threads(st, id);
                crate::letter_control::letter_thread_ui(ui, &mut n, &threads, own, index);
            }
        }
        None => {
            ui.weak(tr("Reshape tool: select a letter to move, turn, scale or reshape it."));
        }
    }
    let (satins, fills) = n.parts().fold((0, 0), |(s, f), p| match p {
        ObjectKind::Satin { .. } => (s + 1, f),
        ObjectKind::Fill { .. } => (s, f + 1),
        _ => (s, f),
    });
    // The letters of an appliqué font (P32, ADR 0340).
    if let Some(now) = l.applique_params() {
        ui.separator();
        ui.strong(tr("Appliqué")).on_hover_text(tr(
            "The letters are pieces of fabric. All letters sew as one appliqué: the machine stops one time for the fabric and one time to cut it.",
        ));
        let mut p = now.clone();
        let object = st.doc.design().object(id);
        let pieces = object.and_then(|o| Some(o.kind.applique_pieces()?.0.into_owned()));
        drag |= crate::applique::steps_ui(ui, st, id, &pieces.unwrap_or_default(), &mut p);
        if p != *now {
            n.applique = Some(Box::new(p));
        }
    }
    if satins > 0 {
        ui.separator();
        ui.strong(tr("Satin"));
        // In a routed font (ADR 0113) a corner joins where its two strokes
        // sew one after the other (ADR 0121).
        ui.checkbox(&mut n.mitre_corners, tr("Mitre corners")).on_hover_text(tr(
            "Columns that meet at a corner sew as one column that turns. Off: one column stops and the next column starts over it.",
        ));
        drag |= crate::letter_stitches::column_type_ui(ui, st, &mut n.satin).dragging;
        drag |= crate::stitch_control::underlay_fields(ui, "letter_satin_underlay", &mut n, false);
    }
    if fills > 0 {
        ui.separator();
        ui.strong(tr("Fill"));
        drag |= crate::letter_stitches::fill_type_ui(ui, st, &mut n.fill).dragging;
        drag |= crate::stitch_control::underlay_fields(ui, "letter_fill_underlay", &mut n, true);
    }
    // The cut is that of the objects in front of each text.
    if !many {
        knockout_ui(ui, &mut n, st.shaping.overlap_mm, &mut drag);
    }
    // A burst of the wheel is one undo step (ADR 0241): the frames
    // between its turns do not end it.
    let burst = crate::number_field::in_burst(ui.ctx());
    change_lettering(st, id, l, n, layout, typing || drag || burst);
}

/// The threads of the design, and the thread of object `id`.
fn design_threads(st: &AppState, id: ObjectId) -> (Vec<emb_model::Thread>, emb_model::ThreadId) {
    let d = st.doc.design();
    let own = d.object(id).map_or(emb_model::ThreadId(0), |o| o.thread);
    (d.threads.clone(), own)
}

/// Gives lettering object `id` (now `l`) the settings of the panel, `n`
/// (`layout`: a change of the baseline or the envelope). The changes merge
/// into one undo step while `merging` (the user types or drags).
pub fn change_lettering(st: &mut AppState, id: ObjectId, l: &Lettering, mut n: Lettering, layout: bool, merging: bool) {
    // Only the merge of this panel ends here: a drag on the canvas (move,
    // turn, scale) keeps its one undo step.
    let key = MergeKey::new(format!("{}:lettering", id.0));
    if n == *l {
        if !merging {
            st.doc.end_merge_of(&key);
        }
        return;
    }
    if n.text != l.text {
        // The changed characters lose their edits; the selected letter may
        // be another one now.
        let mut old = l.clone();
        old.retarget_edits(&n.text);
        n.edits = old.edits;
        st.reshape.letter = None;
    }
    // Text, font, size, baseline and kerning need the font; stitch
    // settings and moves of one letter do not.
    let shape_changed = layout
        || n.text != l.text
        || n.font != l.font
        || n.height_mm != l.height_mm
        || n.letter_spacing_mm != l.letter_spacing_mm
        || crate::letter_control::changes_shape(l, &n)
        || crate::letter_control::changes_routes(l, &n)
        || n.line_spacing != l.line_spacing
        || n.justify != l.justify
        || n.kerning != l.kerning
        || n.mitre_corners != l.mitre_corners
        || n.bold != l.bold
        || n.italic != l.italic
        || n.underline != l.underline
        || n.direction != l.direction
        || n.stitch != l.stitch;
    if shape_changed && !relayout(st, &mut n) {
        st.message = no_font(st, &n.font);
        return;
    }
    // A new font, height or letter spacing keeps the middle of the text in
    // its place (ADR 0249).
    let moved = if shape_changed && keeps_middle(l, &n) {
        l.middle().and_then(|m| n.keep_middle(m))
    } else {
        None
    };
    if !shape_changed {
        n.apply_params();
    }
    if n.letters.is_empty() {
        st.message = crate::i18n::fill("{} has none of these characters.", &[&(n.font.label())]);
    }
    // Lettering from shapes has no font: the last font of the user stays.
    if !l.from_shapes() {
        st.letter_font = n.font.clone();
    }
    st.letter_height = n.height_mm;
    // Another font brings its threads and its foam (P32, ADR 0340).
    let fonts = (n.font != l.font && !l.from_shapes()).then(|| (st.fonts.get(&n.font), st.fonts.get(&l.font)));
    st.doc.edit_merged(tr("Change lettering"), key.clone(), |d| {
        if let Some((Some(new), old)) = &fonts {
            let own = d.object(id).and_then(|o| d.thread(o.thread)).map(|t| t.color);
            emb_letter::special::set_up(d, &mut n, own, new.source(), old.as_ref().map(|f| f.source()));
        }
        if let Some(o) = d.object_mut(id) {
            o.kind = ObjectKind::Lettering(Box::new(n));
            move_ends(o, moved);
        }
    });
    if !merging {
        st.doc.end_merge_of(&key);
    }
}

/// Returns `true` if the change from `l` to `n` keeps the middle of the
/// letters in its place (ADR 0249): a change of the font (also of its face:
/// Bold and Italic), of the height, of the letter spacing or of the
/// kerning. A change of the text keeps the start of the text.
pub fn keeps_middle(l: &Lettering, n: &Lettering) -> bool {
    n.text == l.text
        && (n.font != l.font
            || n.height_mm != l.height_mm
            || n.letter_spacing_mm != l.letter_spacing_mm
            || crate::letter_control::changes_shape(l, n)
            || n.kerning != l.kerning
            || n.bold != l.bold
            || n.italic != l.italic)
}

/// Moves the start and the end point of object `o` by `v` (the move of
/// [`Lettering::keep_middle`]), if they are set.
pub fn move_ends(o: &mut emb_model::DesignObject, v: Option<Point>) {
    let Some(v) = v else { return };
    o.start = o.start.map(|p| p + v);
    o.end = o.end.map(|p| p + v);
}

/// The knockout of the lettering (ADR 0093): on or off, and the overlap.
/// A new knockout takes the overlap of the shaping commands.
fn knockout_ui(ui: &mut egui::Ui, n: &mut Lettering, overlap_mm: f64, drag: &mut bool) {
    ui.separator();
    ui.strong(tr("Knockout"));
    let mut on = n.knockout.is_some();
    if ui
        .checkbox(&mut on, tr("Sew round objects in front"))
        .on_hover_text(tr(
            "The letters do not sew where objects that sew after them cover them. The cut follows each change.",
        ))
        .changed()
    {
        n.knockout = on.then(|| emb_model::Knockout {
            overlap_mm,
            area: Vec::new(),
        });
    }
    let Some(k) = &mut n.knockout else { return };
    if k.area.is_empty() {
        ui.weak(tr("No object in front covers the letters."));
    }
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Overlap")).on_hover_text(tr(
            "How far the letters stay under the objects in front, so that no fabric shows at the edge.",
        ));
        let r = ui.add(
            crate::workspace::slider(&mut k.overlap_mm, 0.0..=2.0)
                .clamping(egui::SliderClamping::Edits)
                .length_decimals(2),
        );
        *drag |= crate::number_field::dragging(&r);
    });
}

/// Returns `true` if the style name of a face is bold.
fn is_bold_face(style: &str) -> bool {
    style.to_lowercase().contains("bold")
}

/// Returns `true` if the style name of a face is italic.
fn is_italic_face(style: &str) -> bool {
    let s = style.to_lowercase();
    s.contains("italic") || s.contains("oblique")
}

/// The face of a family (its style names `styles`) that is bold and
/// italic as asked, the plain names first ("Bold" before "ExtraBold").
/// `None` if the family has no such face.
pub fn face_for(styles: &[String], bold: bool, italic: bool) -> Option<String> {
    const PLAIN: [&str; 7] = ["", "Regular", "Normal", "Bold", "Italic", "Bold Italic", "BoldItalic"];
    styles
        .iter()
        .filter(|s| is_bold_face(s) == bold && is_italic_face(s) == italic)
        .min_by_key(|s| (!PLAIN.iter().any(|p| p.eq_ignore_ascii_case(s)), s.len()))
        .cloned()
}

/// The face and the made styles for bold `bold` and italic `italic` in a
/// family with the faces `styles` (now on face `current`): the face that
/// has the most of the two, then a made style for the rest. Returns the
/// face, the made bold and the made italic.
pub fn styled_face(styles: &[String], current: &str, bold: bool, italic: bool) -> (String, bool, bool) {
    let face = face_for(styles, bold, italic)
        .or_else(|| face_for(styles, bold, false))
        .or_else(|| face_for(styles, false, italic))
        .or_else(|| face_for(styles, false, false))
        .unwrap_or_else(|| current.to_string());
    let made_bold = bold && !is_bold_face(&face);
    let made_italic = italic && !is_italic_face(&face);
    (face, made_bold, made_italic)
}

/// Bold, Italic and Underline (v0.3 plan, Stage 5). Bold and Italic use
/// the face of the family when it has one, else a made style
/// (`Lettering::bold`, `italic`; `emb_letter::style`).
fn style_ui(ui: &mut egui::Ui, st: &AppState, n: &mut Lettering, drag: &mut bool) {
    let styles = st.fonts.styles(&n.font.family, n.font.kind);
    let bold = is_bold_face(&n.font.style) || n.bold;
    let italic = is_italic_face(&n.font.style) || n.italic;
    let (mut want_bold, mut want_italic) = (bold, italic);
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Style"));
        let b = ui.selectable_label(bold, egui::RichText::new("B").strong());
        if crate::a11y::named(b, tr("Bold"))
            .on_hover_text(tr("Bold: the bold face of the font, else wider strokes."))
            .clicked()
        {
            want_bold = !bold;
        }
        let i = ui.selectable_label(italic, egui::RichText::new("I").italics());
        if crate::a11y::named(i, tr("Italic"))
            .on_hover_text(tr("Italic: the italic face of the font, else slanted letters."))
            .clicked()
        {
            want_italic = !italic;
        }
        // Lettering from shapes has no lines of text, so no underline.
        let on = n.underline.is_some();
        if n.from_shapes() {
            return;
        }
        let u = ui.selectable_label(on, egui::RichText::new("U").underline());
        if crate::a11y::named(u, tr("Underline"))
            .on_hover_text(tr("Underline: a satin bar under each line of text."))
            .clicked()
        {
            n.underline = if on {
                None
            } else {
                Some(emb_model::Underline::for_height(n.height_mm))
            };
        }
    });
    if (want_bold, want_italic) != (bold, italic) {
        let (style, made_bold, made_italic) = styled_face(&styles, &n.font.style, want_bold, want_italic);
        n.font.style = style;
        n.bold = made_bold;
        n.italic = made_italic;
    }
    if !n.from_shapes() && !n.direction.is_stacked() {
        *drag |= crate::letter_control::flourish_ui(ui, n);
    }
    if let Some(u) = &mut n.underline {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Underline gap")).on_hover_text(tr("From the baseline to the bar."));
            let r = ui.add(
                crate::workspace::slider(&mut u.gap_mm, 0.0..=10.0)
                    .clamping(egui::SliderClamping::Edits)
                    .length_decimals(1),
            );
            *drag |= crate::number_field::dragging(&r);
        });
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Underline width"));
            let r = ui.add(
                crate::workspace::slider(&mut u.thickness_mm, 0.5..=10.0)
                    .clamping(egui::SliderClamping::Edits)
                    .length_decimals(1),
            );
            *drag |= crate::number_field::dragging(&r);
        });
    }
}

/// "Lettering · Lato Bold · 25 mm · Anna", for the Sequence panel.
pub fn summary(l: &Lettering) -> String {
    // Lettering from shapes has no text and no font (ADR 0182).
    if l.from_shapes() {
        return format!(
            "{} · {}",
            l.font_label(),
            crate::workspace::units().fmt_dec(l.height_mm, 0)
        );
    }
    let mut text: String = l.text.replace('\n', " ").chars().take(24).collect();
    if l.text.chars().count() > 24 {
        text.push('…');
    }
    format!(
        "{} · {} · {text}",
        l.font.label(),
        crate::workspace::units().fmt_dec(l.height_mm, 0)
    )
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn bundled_fonts_are_listed_and_load() {
        let mut lib = FontLibrary::default();
        assert!(
            lib.families()
                .iter()
                .any(|(f, k)| f == "Lato" && *k == FontKind::TrueType)
        );
        assert_eq!(lib.styles("Lato", FontKind::TrueType).len(), 2);
        assert_eq!(lib.families()[0].1, FontKind::Embroidery, "embroidery fonts first");
        assert!(lib.default_font().is_some());
        assert!(
            lib.get(&FontRef::new("lato", "bold")).is_some(),
            "names match in any case"
        );
        assert!(lib.get(&FontRef::new("No such font", "Regular")).is_none());
    }

    #[test]
    fn scan_finds_font_files() {
        let dir = std::env::temp_dir().join(format!("emb-fonts-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("p.TTF"), emb_letter::bundled::FILES[2].1).unwrap();
        std::fs::write(dir.join("not-a-font.ttf"), b"nothing").unwrap();
        let found = scan(std::slice::from_ref(&dir));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].font.family, "Pacifico");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_package_copy_of_a_program_font_does_not_replace_it() {
        let dir = std::env::temp_dir().join(format!("emb-package-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let i = emb_letter::bundled::P23_EMBROIDERY;
        let family = emb_letter::bundled::EMBROIDERY[i].0;
        let r = FontRef::embroidery(family, "");
        let sources = |lib: &FontLibrary| -> Vec<FontSource> {
            lib.entries
                .iter()
                .filter(|e| e.font.same(&r))
                .map(|e| e.source.clone())
                .collect()
        };
        // A copy from a font package of an earlier version: an older font.
        let mut old = emb_letter::bundled::embroidery(family).unwrap();
        old.letters.remove(&'A');
        let copy = dir.join("copy.embfont");
        old.save(&copy).unwrap();
        let mut lib = FontLibrary::default();
        assert_eq!(lib.add_user_font(&copy).unwrap(), r);
        assert_eq!(sources(&lib), [FontSource::EmbBundled(i)]);
        // An alphabet of the user with the name replaces it...
        let mut own = EmbFont::empty(family, "");
        own.notes = "Made with the alphabet creator.".into();
        let own_path = dir.join("own.embfont");
        own.save(&own_path).unwrap();
        lib.add_user_font(&own_path).unwrap();
        assert_eq!(sources(&lib), [FontSource::EmbFile(own_path)]);
        // ...and the font of the program comes back when it goes.
        lib.forget(&r);
        assert_eq!(sources(&lib), [FontSource::EmbBundled(i)]);
        assert!(lib.get(&r).is_some());
        std::fs::remove_dir_all(dir).ok();
    }

    fn only_lettering(st: &AppState) -> (ObjectId, Lettering) {
        let o = st
            .doc
            .design()
            .objects()
            .iter()
            .find(|o| matches!(o.kind, ObjectKind::Lettering(_)))
            .unwrap();
        let ObjectKind::Lettering(l) = &o.kind else { panic!() };
        (o.id, (**l).clone())
    }

    fn letters_bbox(l: &Lettering) -> emb_geom::BBox {
        l.parts()
            .filter_map(|p| p.control_bbox())
            .reduce(emb_geom::BBox::union)
            .unwrap()
    }

    #[test]
    fn a_circle_baseline_keeps_the_text_in_place() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 10.0),
            "TEAM",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (_, l) = only_lettering(&st);
        let before = letters_bbox(&l);
        let mut n = l.clone();
        set_baseline(&mut n, BaselineKind::CircleCw);
        assert!(relayout(&mut st, &mut n));
        assert_eq!(n.justify, Justify::Center);
        let r = n.baseline.radius().unwrap();
        assert!(r >= 30.0, "{r}");
        let after = letters_bbox(&n);
        // The middle of the text stays; the top of the circle is on the old
        // baseline.
        assert!(
            (after.center().x - before.center().x).abs() < 1.0,
            "{before:?} {after:?}"
        );
        let center = n.placement.apply(Point::ZERO);
        assert!((center.y - (10.0 + r)).abs() < 1e-6, "{center:?}");
        // And back: the text is on a straight line at the same place.
        set_baseline(&mut n, BaselineKind::Straight);
        assert!(relayout(&mut st, &mut n));
        let back = letters_bbox(&n);
        assert!(back.center().distance(before.center()) < 0.5, "{before:?} {back:?}");
        // Arc over and arc under share the anchor point.
        set_baseline(&mut n, BaselineKind::ArcOver);
        let a = n.placement.apply(n.baseline.frame(0.0, 0.0, 0.5).0);
        set_baseline(&mut n, BaselineKind::ArcUnder);
        let b = n.placement.apply(n.baseline.frame(0.0, 0.0, 0.5).0);
        assert!(a.distance(b) < 1e-9);
    }

    #[test]
    fn lettering_on_a_line() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 0.0),
            "Wave",
            FontRef::embroidery("Block Sans", ""),
            10.0,
        ));
        let line = st.doc.edit("Line", |d| {
            let t = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            d.add_object(
                t,
                ObjectKind::Running {
                    path: emb_geom::Path::new().move_to(Point::new(-40.0, 30.0)).cubic_to(
                        Point::new(-10.0, 0.0),
                        Point::new(10.0, 60.0),
                        Point::new(40.0, 30.0),
                    ),
                    params: Default::default(),
                },
            )
        });
        let (id, _) = only_lettering(&st);
        // With the lettering selected, the command waits for a click on a line.
        st.selection.set(id);
        assert!(st.can(crate::ribbon::Cmd::LetteringOnLine, &crate::ribbon::SelInfo::of(&st)));
        st.lettering_on_line();
        assert_eq!(st.pick, Some(Pick::LineFor(id)));
        assert!(st.pick_clicked(Some(id)), "a click on the lettering is not a line");
        assert_eq!(st.pick, Some(Pick::LineFor(id)));
        assert!(st.pick_clicked(Some(line)));
        assert!(st.pick.is_none());
        assert_eq!(st.doc.design().objects().len(), 1, "the line is now the baseline");
        let (_, l) = only_lettering(&st);
        assert!(matches!(l.baseline, Baseline::Path { .. }));
        // The text starts at the start of the line: the base point of the
        // first letter is half its width along the line.
        let c = l.letters[0].center;
        let base = l.letter_point(0, Point::new(c.x, 0.0)).unwrap();
        let start = Point::new(-40.0, 30.0);
        assert!((base.distance(start) - c.x).abs() < 1.0, "{base:?} {}", c.x);
        st.doc.undo();
        assert_eq!(st.doc.design().objects().len(), 2);
        // Both selected: at once.
        st.selection.set_all([id, line]);
        st.lettering_on_line();
        assert_eq!(st.doc.design().objects().len(), 1);
    }

    #[test]
    fn esc_closes_the_lettering_window_from_its_text_box() {
        use eframe::egui::{Event, Key, Modifiers, Pos2, RawInput, Rect};
        let mut h = crate::test_util::Harness::empty();
        h.st.lettering_dialog = Some(LetteringDialog::new(
            Point::ZERO,
            "Ann",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let frame = |h: &mut crate::test_util::Harness, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, crate::test_util::SCREEN)),
                events,
                ..Default::default()
            };
            let st = &mut h.st;
            let mut out = h.ctx.run_ui(input, |ui| {
                st.handle_shortcuts(&ui.ctx().clone());
                windows(ui.ctx(), st);
            });
            out.textures_delta.clear();
        };
        // The text box takes the focus when the window opens.
        frame(&mut h, vec![]);
        frame(&mut h, vec![]);
        assert!(h.ctx.memory(|m| m.focused().is_some()));
        let esc = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut h, vec![esc]);
        assert!(h.st.lettering_dialog.is_none());
        assert!(h.st.doc.design().objects().is_empty(), "nothing added");
        frame(&mut h, vec![]);
        assert!(h.ctx.memory(|m| m.focused().is_none()));
    }

    #[test]
    fn double_click_edits_the_text() {
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::new(-20.0, 5.0),
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let id = h.id(0);
        h.st.zoom_to = Some(emb_geom::BBox::new(Point::new(-30.0, -20.0), Point::new(30.0, 15.0)));
        h.frame(vec![]);
        h.st.selection.clear();
        // Double-click the first stroke of the "A".
        let (_, l) = only_lettering(&h.st);
        let at = l.letters[0].parts[0].control_bbox().unwrap().center();
        let pos = h.screen(at);
        for _ in 0..2 {
            h.click(eframe::egui::PointerButton::Primary, pos);
        }
        let d = h.st.lettering_dialog.clone().expect("the window opens");
        assert_eq!((d.edit, d.text.as_str()), (Some(id), "Anna"));
        h.st.lettering_dialog = None;
        h.st.apply_lettering_dialog(LetteringDialog {
            text: "Anne".into(),
            ..d
        });
        let (_, l) = only_lettering(&h.st);
        assert_eq!(l.text, "Anne");
        assert_eq!(h.st.doc.design().objects().len(), 1, "the same object changed");
        h.st.undo();
        assert_eq!(only_lettering(&h.st).1.text, "Anna");
    }

    #[test]
    fn a_turn_on_the_canvas_is_one_undo_step_with_the_panel_open() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_lettering(LetteringDialog::new(
            Point::new(0.0, 0.0),
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (id, _) = only_lettering(&st);
        st.selection.set(id);
        let steps = st.doc.undo_len();
        let ctx = egui::Context::default();
        let key = MergeKey::new("canvas-rotate");
        for deg in 1..=30 {
            // A frame of a rotate drag, then the panel draws the turned object.
            st.doc.edit_merged("Rotate", key.clone(), |d| {
                d.transform_objects(&[id], &emb_model::edit::rotate_about(Point::ZERO, f64::from(deg)))
            });
            let (_, l) = only_lettering(&st);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| properties(ui, &mut st, id, &l));
            out.textures_delta.clear();
        }
        assert_eq!(st.doc.undo_len(), steps + 1, "one step for the whole turn");
    }

    #[test]
    fn space_repeats_the_last_command() {
        let mut h = crate::test_util::Harness::empty();
        let ctx = h.ctx.clone();
        h.st.run(crate::ribbon::Cmd::Tool(crate::draw::Tool::Rectangle), &ctx);
        h.st.set_tool(crate::draw::Tool::Select);
        h.key(eframe::egui::Key::Space);
        assert_eq!(h.st.tool, crate::draw::Tool::Rectangle);
        // Undo is not a command to repeat.
        h.st.run(crate::ribbon::Cmd::Undo, &ctx);
        assert_eq!(
            h.st.last_cmd,
            Some(crate::ribbon::Cmd::Tool(crate::draw::Tool::Rectangle))
        );
    }

    #[test]
    fn bold_and_italic_use_the_faces_of_the_family_else_made_styles() {
        let faces = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Lato here: Bold and Regular, no italic.
        let lato = faces(&["Regular", "Bold", "Light"]);
        assert_eq!(
            styled_face(&lato, "Regular", true, false),
            ("Bold".into(), false, false)
        );
        assert_eq!(
            styled_face(&lato, "Bold", false, false),
            ("Regular".into(), false, false)
        );
        // Italic on the bold face keeps it and slants it.
        assert_eq!(styled_face(&lato, "Bold", true, true), ("Bold".into(), false, true));
        // A family with all four faces uses them.
        let full = faces(&["Regular", "Italic", "Bold", "Bold Italic", "ExtraBold Italic"]);
        assert_eq!(
            styled_face(&full, "Regular", true, true),
            ("Bold Italic".into(), false, false)
        );
        assert_eq!(
            styled_face(&full, "Bold Italic", false, true),
            ("Italic".into(), false, false)
        );
        // An embroidery font has one face: made styles.
        let one = faces(&[""]);
        assert_eq!(styled_face(&one, "", true, true), (String::new(), true, true));
    }

    #[test]
    fn style_direction_and_underline_change_the_letters() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 10.0),
            "ABC",
            FontRef::new("Lato", "Bold"),
            20.0,
        ));
        let id = st.doc.design().objects()[0].id;
        let get = |st: &AppState| match &st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            _ => unreachable!(),
        };
        let mut n = get(&st);
        n.underline = Some(emb_model::Underline::for_height(20.0));
        n.direction = emb_model::TextDirection::Down;
        assert!(relayout(&mut st, &mut n));
        st.doc.edit("t", |d| {
            d.object_mut(id).unwrap().kind = ObjectKind::Lettering(Box::new(n))
        });
        let l = get(&st);
        // Stacked: no underline, three letters one under the other.
        assert_eq!(l.letters.len(), 3);
        let b = st.doc.design().object(id).unwrap().control_bbox().unwrap();
        assert!(b.height() > 3.0 * 20.0, "{b:?}");
        let mut n = get(&st);
        n.direction = emb_model::TextDirection::Horizontal;
        assert!(relayout(&mut st, &mut n));
        assert_eq!(n.letters.len(), 4, "three letters and the underline");
        // The panel draws.
        let ctx = eframe::egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| properties(ui, &mut st, id, &l));
        out.textures_delta.clear();
    }

    #[test]
    fn overlapping_lettering_gets_a_live_knockout() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        for (at, text) in [(Point::new(-30.0, 10.0), "MMM"), (Point::new(-25.0, 15.0), "OOO")] {
            st.add_lettering(LetteringDialog::new(at, text, FontRef::new("Lato", "Bold"), 20.0));
        }
        let ids: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        let (back, front) = (ids[0], ids[1]);
        // The needle points of the back text under the text `f`.
        let under_text = |st: &AppState, f: ObjectId| -> usize {
            let d = st.doc.design();
            let area = emb_model::shaping::cut_area_of(&d.object(f).unwrap().kind).unwrap();
            // Inside by 0.5 mm: the pull compensation of the cut columns and
            // the ends of the fill rows touch the edge.
            let area = emb_geom::region::offset(&area, -0.5, emb_geom::region::Join::Round);
            let sewn = emb_stitch::object::stitch_object(d.object(back).unwrap(), Point::ZERO).unwrap();
            sewn.runs
                .iter()
                .flat_map(|r| &r.points)
                .filter(|p| area.iter().any(|r| r.contains(**p)))
                .count()
        };
        let under = |st: &AppState| under_text(st, front);
        let total = |st: &AppState| -> usize {
            let d = st.doc.design();
            let sewn = emb_stitch::object::stitch_object(d.object(back).unwrap(), Point::ZERO).unwrap();
            sewn.runs.iter().map(|r| r.points.len()).sum()
        };
        let (before, whole) = (under(&st), total(&st));
        assert!(before > 20, "{before}");
        // Both texts are selected: the text behind gets the knockout.
        st.selection.set_all([back, front]);
        st.remove_overlaps();
        assert!(st.message.contains("1 lettering"), "{}", st.message);
        let ObjectKind::Lettering(l) = &st.doc.design().object(back).unwrap().kind else {
            panic!()
        };
        assert!(l.knockout.is_some());
        assert_eq!(l.text, "MMM");
        let after = under(&st);
        assert!(after * 10 < before, "{before} -> {after}");
        // The front text moves away: the back text sews whole again.
        st.doc.edit("Move", |d| {
            d.transform_objects(&[front], &emb_geom::Transform::translate(200.0, 0.0));
        });
        assert_eq!(total(&st), whole);
        st.doc.undo();
        assert_eq!(under(&st), after);
        st.doc.undo();
        assert_eq!(under(&st), before);
        st.doc.redo();
        let cut_area = |st: &AppState| -> f64 {
            match &st.doc.design().object(back).unwrap().kind {
                ObjectKind::Lettering(l) => l.knockout.as_ref().unwrap().regions().iter().map(|r| r.area()).sum(),
                _ => 0.0,
            }
        };
        let two = cut_area(&st);
        // A text that is added later in front cuts with no command.
        st.add_lettering(LetteringDialog::new(
            Point::new(-34.0, 8.0),
            "XHK",
            FontRef::new("Lato", "Bold"),
            20.0,
        ));
        let third = st.doc.design().objects().last().unwrap().id;
        assert!(cut_area(&st) > two + 10.0, "{two} -> {}", cut_area(&st));
        assert_eq!(under_text(&st, third), 0);
    }

    #[test]
    fn routes_made_in_the_background_go_into_the_lettering() {
        // P20 Milestone 4: the app makes the routes of the letters of a
        // TrueType font in a thread; when they are ready, the lettering is
        // laid out again as a part of the edit that typed it.
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.fonts.background_routes = true;
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 10.0),
            "Hex",
            FontRef::new("Lato", "Bold"),
            20.0,
        ));
        let steps = st.doc.undo_len();
        let start = crate::clock::Instant::now();
        while st.poll_routes() {
            assert!(start.elapsed().as_secs() < 60, "the routes are not made");
            std::thread::sleep(crate::clock::Duration::from_millis(10));
        }
        // The last routes that the thread made.
        st.poll_routes();
        let d = st.doc.design();
        let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
            panic!()
        };
        assert!(l.letters.iter().all(|x| x.fixed), "each letter has its route");
        assert_eq!(st.doc.undo_len(), steps, "no new undo step");
        st.doc.undo();
        assert!(st.doc.design().objects().is_empty());
    }

    #[test]
    fn an_undo_keeps_the_routes_of_the_letters() {
        // The audit of P20: the routes went into the edit after the typing,
        // and an undo of that edit took the letters back to no routes.
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.fonts.background_routes = true;
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 10.0),
            "Hex",
            FontRef::new("Lato", "Bold"),
            20.0,
        ));
        // Another edit before the routes come.
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 40.0),
            "Anna",
            FontRef::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY, ""),
            20.0,
        ));
        let start = crate::clock::Instant::now();
        while st.poll_routes() {
            assert!(start.elapsed().as_secs() < 60, "the routes are not made");
            std::thread::sleep(crate::clock::Duration::from_millis(10));
        }
        st.poll_routes();
        st.undo();
        st.poll_routes();
        let d = st.doc.design();
        assert_eq!(d.objects().len(), 1);
        let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
            panic!()
        };
        assert!(l.letters.iter().all(|x| x.fixed), "each letter has its route");
    }

    #[test]
    fn add_lettering_and_change_it_with_undo() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_lettering(LetteringDialog::new(
            Point::new(-30.0, 10.0),
            "Anna",
            FontRef::new("Lato", "Bold"),
            20.0,
        ));
        let d = st.doc.design().clone();
        assert_eq!(d.objects().len(), 1);
        let o = &d.objects()[0];
        let ObjectKind::Lettering(l) = &o.kind else { panic!() };
        assert_eq!(l.letters.len(), 4);
        let b = o.control_bbox().unwrap();
        // Round letters go a little below the baseline.
        assert!(
            (b.max.y - 10.0).abs() < 1.0,
            "the baseline is where the click was: {b:?}"
        );
        assert!(b.min.x >= -30.5);
        let plan = st.plan_view().plan.clone();
        assert!(plan.stitches.stitch_count() > 300);
        assert!(plan.stitches.trim_count() >= 3, "a trim between the letters");
        // The warnings of the object (the joins of the satin letters of the
        // bundled font build up, a place of the density map; ADR 0044).
        let issues: Vec<String> = st
            .design_info()
            .issues
            .iter()
            .filter(|i| i.object.is_some())
            .map(|i| i.text.clone())
            .collect();
        assert!(issues.is_empty(), "trims between letters are not a warning: {issues:?}");

        // Change the text in the properties path: relayout keeps the placement.
        let id = o.id;
        let mut n = (**l).clone();
        n.text = "Ann".into();
        assert!(relayout(&mut st, &mut n));
        st.doc.edit("Change lettering", |d| {
            d.object_mut(id).unwrap().kind = ObjectKind::Lettering(Box::new(n))
        });
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert_eq!(l.letters.len(), 3);
        st.doc.undo();
        let ObjectKind::Lettering(l) = &st.doc.design().objects()[0].kind else {
            panic!()
        };
        assert_eq!(l.text, "Anna");
        assert_eq!(summary(l), "Lato Bold · 20 mm · Anna");
    }

    #[test]
    fn the_canvas_shows_the_lettering_while_the_window_is_open() {
        let mut h = crate::test_util::Harness::empty();
        let before = h.st.doc.undo_len();
        let mut d = LetteringDialog::new(Point::ZERO, "", FontRef::embroidery("Block Sans", ""), 15.0);
        h.st.preview_lettering(&mut d);
        assert!(h.st.doc.design().objects().is_empty());
        d.text = "An".into();
        h.st.preview_lettering(&mut d);
        assert_eq!(only_lettering(&h.st).1.letters.len(), 2);
        d.text = "Ann".into();
        h.st.preview_lettering(&mut d);
        assert_eq!(h.st.doc.design().objects().len(), 1);
        assert_eq!(h.st.doc.undo_len(), before + 1, "one undo step");
        // A font under the pointer shows, and goes when the pointer goes.
        d.hover = Some(FontRef::new("Lato", "Bold"));
        h.st.preview_lettering(&mut d);
        assert_eq!(only_lettering(&h.st).1.font.family, "Lato");
        d.hover = None;
        h.st.preview_lettering(&mut d);
        assert_eq!(only_lettering(&h.st).1.font.family, "Block Sans");
        // No text: nothing shows.
        d.text = " ".into();
        h.st.preview_lettering(&mut d);
        assert!(h.st.doc.design().objects().is_empty());
        d.text = "Ann".into();
        h.st.preview_lettering(&mut d);
        // Cancel takes it back.
        h.st.finish_lettering(d, false);
        assert!(h.st.doc.design().objects().is_empty());
        assert_eq!(h.st.doc.undo_len(), before);
        // OK keeps it as one undo step.
        let mut d = LetteringDialog::new(Point::ZERO, "Ann", FontRef::embroidery("Block Sans", ""), 15.0);
        h.st.preview_lettering(&mut d);
        h.st.finish_lettering(d, true);
        assert_eq!(only_lettering(&h.st).1.text, "Ann");
        assert_eq!(h.st.doc.undo_len(), before + 1);
        assert_eq!(h.st.letter_font.family, "Block Sans");
        h.st.undo();
        assert!(h.st.doc.design().objects().is_empty());
    }

    #[test]
    fn the_edit_window_shows_the_change_and_cancel_keeps_the_old_text() {
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::ZERO,
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (id, l) = only_lettering(&h.st);
        let before = h.st.doc.undo_len();
        let mut d = LetteringDialog::for_object(id, &l);
        // Opening the window changes nothing.
        h.st.preview_lettering(&mut d);
        assert_eq!(h.st.doc.undo_len(), before);
        d.text = "Anne".into();
        d.height_mm = 20.0;
        h.st.preview_lettering(&mut d);
        let (same, n) = only_lettering(&h.st);
        assert_eq!((same, n.text.as_str(), n.height_mm), (id, "Anne", 20.0));
        h.st.finish_lettering(d, false);
        assert_eq!(only_lettering(&h.st).1.text, "Anna");
        assert_eq!(h.st.doc.undo_len(), before);
    }

    /// ADR 0249: the letter spacing, the kerning, the font and the height
    /// keep the middle of the text in its place (the text gets longer at
    /// its two ends); a new text keeps the start of the text.
    #[test]
    fn spacing_and_a_new_font_keep_the_middle_of_the_text() {
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::new(-20.0, 10.0),
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (id, l) = only_lettering(&h.st);
        h.st.doc.edit("start", |d| {
            d.object_mut(id).unwrap().start = Some(Point::new(-20.0, 10.0))
        });
        let middle = l.middle().unwrap();
        let near = |a: Point, b: Point| a.distance(b) < 1e-6;
        let bbox = |st: &AppState| st.doc.design().object(id).unwrap().control_bbox().unwrap();
        let old_box = bbox(&h.st);
        let change = |st: &mut AppState, f: &dyn Fn(&mut Lettering)| {
            let (_, l) = only_lettering(st);
            let mut n = l.clone();
            f(&mut n);
            change_lettering(st, id, &l, n, false, false);
            only_lettering(st).1
        };
        // More space between the letters: longer at the two ends.
        let wide = change(&mut h.st, &|n| n.letter_spacing_mm = 3.0);
        assert!(near(wide.middle().unwrap(), middle));
        let b = bbox(&h.st);
        assert!(
            b.min.x < old_box.min.x - 2.0 && b.max.x > old_box.max.x + 2.0,
            "{old_box:?} {b:?}"
        );
        // The start point moves with the letters.
        let v = wide.placement.apply(Point::ZERO) - l.placement.apply(Point::ZERO);
        let start = h.st.doc.design().object(id).unwrap().start.unwrap();
        assert!(near(start, Point::new(-20.0, 10.0) + v));
        // Kerning and a new font.
        let kerned = change(&mut h.st, &|n| n.kerning = false);
        assert!(near(kerned.middle().unwrap(), middle));
        let lato = change(&mut h.st, &|n| n.font = FontRef::new("Lato", "Bold"));
        assert_eq!(lato.font.family, "Lato");
        assert!(near(lato.middle().unwrap(), middle));
        // A taller text: larger at its four sides.
        let before = bbox(&h.st);
        let tall = change(&mut h.st, &|n| n.height_mm = 20.0);
        assert!(near(tall.middle().unwrap(), middle));
        let b = bbox(&h.st);
        assert!(
            b.min.y < before.min.y - 1.0 && b.max.y > before.max.y + 1.0,
            "{before:?} {b:?}"
        );
        assert!(
            b.min.x < before.min.x - 1.0 && b.max.x > before.max.x + 1.0,
            "{before:?} {b:?}"
        );
        // The text keeps the start of the text.
        let at = tall.placement.apply(Point::ZERO);
        let longer = change(&mut h.st, &|n| n.text = "Annabel".into());
        assert!(near(longer.placement.apply(Point::ZERO), at));
        // On an arc the baseline stays in its place.
        let arc = change(&mut h.st, &|n| {
            n.baseline = Baseline::Arc {
                radius_mm: 60.0,
                clockwise: true,
            }
        });
        let spaced = change(&mut h.st, &|n| n.letter_spacing_mm = 6.0);
        assert_eq!(spaced.placement, arc.placement);
    }

    /// The audit of 2026-12-17: the end of a burst of the wheel does not end
    /// the undo step of the Lettering window, so Cancel takes back all of
    /// its changes. With no window, the burst ends its undo step.
    #[test]
    fn a_burst_of_the_wheel_keeps_the_undo_step_of_the_window() {
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::ZERO,
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (id, l) = only_lettering(&h.st);
        let before = h.st.doc.undo_len();
        let mut d = LetteringDialog::for_object(id, &l);
        d.height_mm = 20.0;
        h.st.preview_lettering(&mut d);
        let key = d.key.clone();
        h.st.lettering_dialog = Some(d);
        h.st.end_wheel_burst();
        assert!(h.st.doc.is_merging(&key));
        let mut d = h.st.lettering_dialog.take().unwrap();
        d.height_mm = 25.0;
        h.st.preview_lettering(&mut d);
        h.st.finish_lettering(d, false);
        assert_eq!(only_lettering(&h.st).1, l, "Cancel takes back all");
        assert_eq!(h.st.doc.undo_len(), before);
        let key = MergeKey::new("panel");
        h.st.doc.edit_merged("Name", key.clone(), |d| {
            d.object_mut(id).unwrap().name = Some("A".into())
        });
        h.st.end_wheel_burst();
        assert!(!h.st.doc.is_merging(&key));
    }

    /// ADR 0241 and the audit of 2026-12-17: two turns of the wheel on the
    /// letter spacing are one undo step, also with a frame between them.
    #[test]
    fn a_burst_on_the_letter_spacing_is_one_undo_step() {
        use eframe::egui::{Event, Modifiers, MouseWheelUnit, Pos2, RawInput, Rect, TouchPhase, Vec2};
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::ZERO,
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (id, l) = only_lettering(&h.st);
        h.st.selection.set(id);
        let middle = l.middle().unwrap();
        let steps = h.st.doc.undo_len();
        let ctx = egui::Context::default();
        let label = tr("Letter spacing");
        let frame = |st: &mut AppState, t: f64, events: Vec<Event>| {
            let input = RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 3000.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, st));
            });
            out.textures_delta.clear();
            out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos),
                _ => None,
            })
        };
        frame(&mut h.st, 0.0, vec![]);
        let at = frame(&mut h.st, 0.1, vec![]).expect("the letter spacing slider");
        let on_slider = Pos2::new(at.x + 200.0, at.y + 6.0);
        frame(&mut h.st, 0.2, vec![Event::PointerMoved(on_slider)]);
        frame(&mut h.st, 1.0, vec![Event::PointerMoved(on_slider)]);
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: Vec2::new(0.0, 1.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        };
        frame(&mut h.st, 1.1, vec![wheel.clone()]);
        frame(&mut h.st, 1.2, vec![]);
        frame(&mut h.st, 1.3, vec![wheel]);
        frame(&mut h.st, 1.4, vec![]);
        let n = only_lettering(&h.st).1;
        assert!(n.letter_spacing_mm > 0.0, "{}", n.letter_spacing_mm);
        assert!(n.middle().unwrap().distance(middle) < 1e-6);
        assert_eq!(h.st.doc.undo_len(), steps + 1, "one undo step");
        // After the burst, the next change is a new step.
        frame(&mut h.st, 3.0, vec![]);
        assert!(crate::number_field::burst_over(&ctx));
        h.st.end_wheel_burst();
        h.st.undo();
        assert_eq!(only_lettering(&h.st).1.letter_spacing_mm, 0.0);
    }

    /// ADR 0249: Copy Properties gives the font and the size of another
    /// lettering and keeps the middle of the text in its place.
    #[test]
    fn copy_properties_keeps_the_middle_of_the_text() {
        let mut h = crate::test_util::Harness::empty();
        let fonts = [
            (Point::ZERO, "Anna", FontRef::embroidery("Block Sans", ""), 15.0),
            (Point::new(0.0, 60.0), "Max", FontRef::new("Lato", "Bold"), 25.0),
        ];
        for (at, text, font, height) in fonts {
            h.st.add_lettering(LetteringDialog::new(at, text, font, height));
        }
        let ids: Vec<ObjectId> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        let get = |st: &AppState, id: ObjectId| match &st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            _ => unreachable!(),
        };
        let middle = get(&h.st, ids[0]).middle().unwrap();
        h.st.selection.set_all([ids[0], ids[1]]);
        h.st.copy_properties_from(ids[1]);
        let l = get(&h.st, ids[0]);
        assert_eq!((l.font.family.as_str(), l.height_mm), ("Lato", 25.0));
        assert!(l.middle().unwrap().distance(middle) < 1e-6);
    }

    /// ADR 0249: in the Lettering window a font (also the one under the
    /// pointer) and a height keep the middle of the text, and a text typed
    /// after them starts from the new place.
    #[test]
    fn a_font_of_the_window_keeps_the_middle_of_the_text() {
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::ZERO,
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let (id, l) = only_lettering(&h.st);
        let middle = l.middle().unwrap();
        let near = |a: Point, b: Point| a.distance(b) < 1e-6;
        let mut d = LetteringDialog::for_object(id, &l);
        h.st.preview_lettering(&mut d);
        d.hover = Some(FontRef::new("Lato", "Bold"));
        h.st.preview_lettering(&mut d);
        let hover = only_lettering(&h.st).1;
        assert_eq!(hover.font.family, "Lato");
        assert!(near(hover.middle().unwrap(), middle));
        assert!(!near(hover.placement.apply(Point::ZERO), Point::ZERO));
        // The pointer goes: the font and the place of the object again.
        d.hover = None;
        h.st.preview_lettering(&mut d);
        let back = only_lettering(&h.st).1;
        assert!(near(back.placement.apply(Point::ZERO), Point::ZERO));
        // A new font, then a longer text: it starts where the font put it.
        d.font = FontRef::new("Lato", "Bold");
        h.st.preview_lettering(&mut d);
        let lato = only_lettering(&h.st).1;
        assert!(near(lato.middle().unwrap(), middle));
        d.height_mm = 25.0;
        h.st.preview_lettering(&mut d);
        let tall = only_lettering(&h.st).1;
        assert_eq!(tall.height_mm, 25.0);
        assert!(near(tall.middle().unwrap(), middle));
        d.text = "Annabel".into();
        h.st.preview_lettering(&mut d);
        let longer = only_lettering(&h.st).1;
        assert!(near(
            longer.placement.apply(Point::ZERO),
            tall.placement.apply(Point::ZERO)
        ));
        // Cancel: the old lettering in its old place.
        h.st.finish_lettering(d, false);
        assert_eq!(only_lettering(&h.st).1, l);
        // New lettering: the font keeps the middle too.
        let mut d = LetteringDialog::new(
            Point::new(10.0, 0.0),
            "Max",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        );
        h.st.preview_lettering(&mut d);
        let new_id = d.shown.unwrap();
        let get = |st: &AppState| match &st.doc.design().object(new_id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            _ => unreachable!(),
        };
        let middle = get(&h.st).middle().unwrap();
        d.font = FontRef::new("Lato", "Bold");
        h.st.preview_lettering(&mut d);
        assert!(near(get(&h.st).middle().unwrap(), middle));
        h.st.finish_lettering(d, true);
        assert!(near(get(&h.st).middle().unwrap(), middle));
    }

    /// A click on a thread while the window is open is a change of its own:
    /// Cancel takes the text out all the same (the audit of 2026-12-23).
    #[test]
    fn cancel_after_a_thread_click_takes_the_text_out() {
        for clear in [false, true] {
            let mut h = Harness::empty();
            let font = FontRef::embroidery("Block Sans", "");
            let mut d = LetteringDialog::new(Point::ZERO, "Anna", font, 15.0);
            h.st.preview_lettering(&mut d);
            let ids = h.st.selection.ids().to_vec();
            h.st.give_thread(&ids, crate::color_pick::Pick::Color(emb_model::Rgb(200, 0, 0)));
            if clear {
                d.text.clear();
                h.st.preview_lettering(&mut d);
                d.text = "Zoe".into();
                h.st.preview_lettering(&mut d);
                assert_eq!(h.st.doc.design().objects().len(), 1, "one text at a time");
            } else {
                d.text = "Annabel".into();
                h.st.preview_lettering(&mut d);
            }
            h.st.cancel_lettering(d);
            assert!(h.st.doc.design().objects().is_empty());
        }
        // Lettering that was there: its old text comes back.
        let mut h = Harness::empty();
        let font = FontRef::embroidery("Block Sans", "");
        let mut d = LetteringDialog::new(Point::ZERO, "Anna", font, 15.0);
        h.st.preview_lettering(&mut d);
        h.st.finish_lettering(d, true);
        let (id, before) = only_lettering(&h.st);
        let mut d = LetteringDialog::for_object(id, &before);
        d.text = "Zoe".into();
        h.st.preview_lettering(&mut d);
        h.st.give_thread(&[id], crate::color_pick::Pick::Color(emb_model::Rgb(200, 0, 0)));
        h.st.cancel_lettering(d);
        assert_eq!(only_lettering(&h.st).1, before);
    }

    /// Esc closes the window in front, and the typed text stays.
    #[test]
    fn esc_in_a_question_keeps_the_lettering_window() {
        let mut h = Harness::empty();
        h.st.start_lettering();
        h.st.notice = Some(crate::file::Notice {
            title: "Test".into(),
            lines: Vec::new(),
        });
        let ctx = eframe::egui::Context::default();
        let esc = eframe::egui::Event::Key {
            key: eframe::egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let frame = |st: &mut AppState, events| {
            let input = eframe::egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                st.handle_shortcuts(ui.ctx());
                crate::file::dialogs(ui.ctx(), st);
            });
            out.textures_delta.clear();
        };
        frame(&mut h.st, vec![]);
        frame(&mut h.st, vec![esc.clone()]);
        assert!(h.st.notice.is_none() && h.st.lettering_dialog.is_some());
        frame(&mut h.st, vec![esc]);
        assert!(h.st.lettering_dialog.is_none());
    }

    #[test]
    fn a_new_font_from_another_window_goes_in_the_open_window() {
        let mut h = Harness::empty();
        h.st.start_lettering();
        h.st.letter_font = FontRef::embroidery("Varsity", "");
        h.st.start_lettering();
        assert_eq!(h.st.lettering_dialog.as_ref().unwrap().font, h.st.letter_font);
    }

    #[test]
    fn font_names_are_drawn_in_their_own_font() {
        let mut lib = FontLibrary::default();
        let mut budget = 2;
        let emb = lib.sample("Block Sans", FontKind::Embroidery, &mut budget);
        assert!(emb.flatten().is_some_and(|s| !s.parts.is_empty()));
        let tt = lib.sample("Lato", FontKind::TrueType, &mut budget);
        let tt = tt.flatten().expect("a sample of Lato");
        assert!(tt.bbox.width() > 2.0 * tt.bbox.height(), "a word, not one letter");
        // The budget of the frame is used up; the samples that are made stay.
        assert_eq!(budget, 0);
        assert!(lib.sample("Some Font", FontKind::TrueType, &mut budget).is_none());
        assert!(lib.sample("Lato", FontKind::TrueType, &mut budget).is_some());
        // A font that is not there shows its name as text.
        let mut budget = 1;
        assert_eq!(
            lib.sample("No Such Font", FontKind::TrueType, &mut budget)
                .map(|s| s.is_none()),
            Some(true)
        );
    }

    #[test]
    fn a_font_row_paints_the_name_with_the_glyphs() {
        let mut lib = FontLibrary::default();
        let mut budget = 1;
        let sample = lib.sample("Lato", FontKind::TrueType, &mut budget).flatten().unwrap();
        let ctx = eframe::egui::Context::default();
        let count = |sample: Option<&NameSample>| {
            let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                font_row(ui, "Lato", sample, false);
            });
            out.textures_delta.clear();
            let meshes = out
                .shapes
                .iter()
                .filter(|c| matches!(&c.shape, eframe::egui::Shape::Mesh(m) if !m.vertices.is_empty()))
                .count();
            let texts = out
                .shapes
                .iter()
                .filter(|c| matches!(c.shape, eframe::egui::Shape::Text(_)))
                .count();
            (meshes, texts)
        };
        let (meshes, texts) = count(Some(&sample));
        assert!(meshes >= 4 && texts == 0, "one mesh for each letter: {meshes}, {texts}");
        assert_eq!(count(None), (0, 1), "no sample: the name as text");
    }

    #[test]
    fn a_change_of_the_tab_ends_the_lettering_window() {
        let mut h = crate::test_util::Harness::new(); // tab 0 has the sample objects
        h.st.new_design(); // tab 1
        let font = FontRef::embroidery("Block Sans", "");
        let mut d = LetteringDialog::new(emb_geom::Point::ZERO, "Anna", font, 20.0);
        h.st.preview_lettering(&mut d);
        h.st.lettering_dialog = Some(d);
        h.st.switch_tab(0);
        assert!(h.st.lettering_dialog.is_none());
        h.st.switch_tab(1);
        assert_eq!(h.st.doc.design().objects().len(), 1, "the lettering stays");
    }

    #[test]
    fn the_panel_of_a_letter_changes_nothing_by_itself() {
        let mut h = crate::test_util::Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            emb_geom::Point::ZERO,
            "Anna",
            FontRef::embroidery("Block Sans", ""),
            20.0,
        ));
        let id = h.id(0);
        h.st.doc.edit("Scale", |d| {
            if let Some(ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
                l.change_letter(0, |e| e.scale = 1.3790844215475617);
            }
        });
        h.st.selection.set(id);
        h.st.reshape.letter = Some((id, 0));
        let steps = h.st.doc.undo_len();
        let ObjectKind::Lettering(l) = h.st.doc.design().object(id).unwrap().kind.clone() else {
            panic!()
        };
        let st = &mut h.st;
        let mut out = egui::Context::default().run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| properties(ui, st, id, &l));
        });
        out.textures_delta.clear();
        assert_eq!(h.st.doc.undo_len(), steps);
    }

    /// The start of new lettering (ADR 0255): the window opens with the
    /// tool, the text is in the middle of the hoop, a click moves it, and a
    /// box sets the height of the letters.
    #[test]
    fn the_lettering_tool_starts_with_its_window() {
        use crate::draw::Tool;
        let mut h = crate::test_util::Harness::empty();
        let hoop = h.st.doc.design().hoop.center;
        h.st.start_lettering();
        let mut d = h.st.lettering_dialog.take().expect("the window is open");
        let middle = |st: &AppState| match &st.doc.design().objects()[0].kind {
            ObjectKind::Lettering(l) => (l.middle().unwrap(), l.height_mm),
            _ => panic!("lettering"),
        };
        // The text stays in the middle as it gets longer.
        for text in ["A", "Anna", "Annabelle"] {
            d.text = text.into();
            h.st.preview_lettering(&mut d);
            assert!(middle(&h.st).0.distance(hoop) < 1e-6, "{text}");
        }
        h.st.lettering_dialog = Some(d);
        // A click on the canvas: the baseline starts there.
        let left = egui::PointerButton::Primary;
        let at = Point::new(-30.0, 20.0);
        let p = h.screen(at);
        h.click(left, p);
        let mut d = h.st.lettering_dialog.take().unwrap();
        assert!(d.at.distance(at) < 0.5, "{:?}", d.at);
        h.st.preview_lettering(&mut d);
        assert!(middle(&h.st).0.distance(hoop) > 5.0);
        assert_eq!(h.st.doc.design().objects().len(), 1, "the text moved, it is no copy");
        h.st.lettering_dialog = Some(d);
        // A box: letters as high as the box, on its lower edge.
        let (a, b) = (h.screen(Point::new(-40.0, -30.0)), h.screen(Point::new(20.0, 5.0)));
        h.drag(left, a, b, egui::Modifiers::NONE);
        let mut d = h.st.lettering_dialog.take().unwrap();
        assert!((d.height_mm - 35.0).abs() < 0.6, "{}", d.height_mm);
        assert!(d.at.distance(Point::new(-40.0, 5.0)) < 0.6, "{:?}", d.at);
        h.st.preview_lettering(&mut d);
        assert!((middle(&h.st).1 - 35.0).abs() < 0.6);
        // The bar under the ribbon shows the height of the window, and a
        // change there changes the window.
        assert!((d.height_mm * 10.0).fract().abs() < 1e-6, "steps of 0.1 mm");
        let height = d.height_mm;
        h.st.lettering_dialog = Some(d);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut out = ctx.run_ui(Default::default(), |ui| crate::workspace::property_bar(ui, &mut h.st));
        out.textures_delta.clear();
        let shown = crate::workspace::units().fmt(height);
        let nodes = crate::test_util::reader_nodes(&out);
        assert!(nodes.iter().any(|(n, _)| n.contains(&shown)), "{shown}: {nodes:?}");
        let d = h.st.lettering_dialog.take().unwrap();
        assert_eq!(d.height_mm, height, "the bar does not change it");
        // Cancel takes the text back, and the tool ends.
        h.st.cancel_lettering(d);
        assert!(h.st.doc.design().objects().is_empty());
        assert_eq!(h.st.tool, Tool::Select);
    }
}
