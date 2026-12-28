//! The lettering kiosk (P10 Milestone 5): one full-window screen for a
//! shop, to make a name on a product in a few steps.
//!
//! 1. The product: its kind, its color and the place of the design (the
//!    product sets the fabric of the design, so the stitches suit it).
//! 2. The text, its size and its line (straight, arc over, arc under).
//! 3. The font (the embroidery fonts first).
//! 4. The thread color (matched to the thread chart).
//!
//! The kiosk works on a design of its own (a new design tab): the first
//! lettering object of the design is the text. A template from the
//! templates folder can be the start (its first lettering object is the
//! text then). The preview shows the design on the product with the 3D
//! thread look. The buttons save, output, send to USB or save a picture,
//! with the normal commands. Exit kiosk goes back to the normal window with
//! the design.

use crate::workspace::Length;
use eframe::egui::{self, Color32, RichText, Vec2};
use emb_model::product::{ProductKind, ProductView};
use emb_model::{Design, FontKind, FontRef, Justify, Lettering, MergeKey, ObjectKind, Rgb, ThreadLook};

use crate::app::AppState;
use crate::canvas::color32;
use crate::i18n::tr;
use crate::lettering::BaselineKind;
use crate::ribbon::Cmd;

/// The thread colors of the kiosk (matched to the thread chart).
pub const THREADS: [(&str, Rgb); 14] = [
    ("White", Rgb(250, 250, 250)),
    ("Black", Rgb(20, 20, 20)),
    ("Red", Rgb(200, 25, 40)),
    ("Navy", Rgb(25, 35, 90)),
    ("Royal blue", Rgb(30, 70, 180)),
    ("Light blue", Rgb(120, 180, 230)),
    ("Green", Rgb(30, 130, 60)),
    ("Yellow", Rgb(250, 215, 40)),
    ("Gold", Rgb(200, 150, 40)),
    ("Orange", Rgb(240, 120, 30)),
    ("Pink", Rgb(240, 130, 170)),
    ("Purple", Rgb(110, 50, 140)),
    ("Gray", Rgb(140, 140, 140)),
    ("Brown", Rgb(110, 70, 40)),
];

/// The product colors of the kiosk.
pub const PRODUCT_COLORS: [(&str, Rgb); 8] = [
    ("White", Rgb(245, 245, 242)),
    ("Black", Rgb(30, 30, 32)),
    ("Navy", Rgb(30, 40, 75)),
    ("Gray", Rgb(160, 160, 165)),
    ("Red", Rgb(180, 30, 40)),
    ("Pink", Rgb(240, 180, 200)),
    ("Light blue", Rgb(170, 205, 235)),
    ("Green", Rgb(40, 110, 70)),
];

/// The fabric (an id of `data/fabrics.toml`) of a product.
pub fn fabric_of(kind: ProductKind) -> &'static str {
    match kind {
        ProductKind::TShirt
        | ProductKind::TShirtBack
        | ProductKind::LongSleeve
        | ProductKind::LongSleeveBack
        | ProductKind::Beanie => "knit",
        ProductKind::Polo | ProductKind::PoloBack => "pique",
        ProductKind::Sweatshirt | ProductKind::SweatshirtBack | ProductKind::Hoodie | ProductKind::HoodieBack => {
            "fleece"
        }
        ProductKind::Apron | ProductKind::Messenger => "denim",
        ProductKind::Cap => "cap",
        ProductKind::Tote => "denim",
        ProductKind::Towel => "towel",
        ProductKind::Cushion => "cotton",
    }
}

/// The choices of the kiosk.
#[derive(Debug, Clone, PartialEq)]
pub struct KioskChoice {
    pub text: String,
    pub height_mm: f64,
    pub line: BaselineKind,
    pub font: FontRef,
    /// An index into [`THREADS`].
    pub thread: usize,
    pub product: ProductKind,
    /// An index into [`PRODUCT_COLORS`].
    pub product_color: usize,
    /// An index into the placements of the product.
    pub placement: usize,
    /// The second line of the text.
    pub second: String,
    /// The text is the initials of a monogram: an index into the templates of
    /// the program.
    pub monogram: Option<usize>,
    /// The letters of the monogram. They are not the letters of the name, so
    /// a name loses no letter.
    pub initials: String,
}

impl KioskChoice {
    /// What does not sew of the text or of the initials (the limit of the
    /// letters, the letters of a monogram): the visitor sees it.
    fn left_out(&self, config: &crate::kiosk_lock::KioskConfig) -> Option<String> {
        use crate::monogram::too_many_note;
        if let Some(t) = self.monogram.filter(|_| config.monograms) {
            let most = initials_limit(t, config.max_letters);
            let rest: String = emb_letter::monogram::letters_of(&self.initials).skip(most).collect();
            return (!rest.is_empty()).then(|| too_many_note(most, &rest));
        }
        let second = if config.two_lines { self.second.trim() } else { "" };
        let limit = config.max_letters as usize;
        let all = format!("{}{second}", self.text.trim());
        let rest: String = all.chars().skip(limit).collect();
        (limit > 0 && !rest.is_empty()).then(|| too_many_note(limit, &rest))
    }

    /// The text with at most `limit` letters (0: no limit), a line break
    /// before the second line.
    fn whole_text(&self, limit: u32, two_lines: bool) -> String {
        let mut left = if limit == 0 { usize::MAX } else { limit as usize };
        let mut cut = |s: &str| {
            let t: String = s.trim().chars().take(left).collect();
            left -= t.chars().count();
            t
        };
        let first = cut(&self.text);
        let second = if two_lines { cut(&self.second) } else { String::new() };
        if second.is_empty() {
            first
        } else {
            format!("{first}\n{second}")
        }
    }
}

/// The kiosk screen.
#[derive(Debug, Clone)]
pub struct Kiosk {
    pub choice: KioskChoice,
    /// The choice that the design has now.
    applied: Option<KioskChoice>,
    /// The tab of the design of the kiosk.
    doc_id: u64,
    /// The templates of the templates folder (name, file).
    templates: Vec<(String, std::path::PathBuf)>,
    /// A visitor uses the kiosk: the password ends it (ADR 0347).
    pub locked: bool,
    /// The question for the password.
    pub ask: Option<crate::kiosk_lock::Ask>,
    /// The settings of the kiosk show.
    pub settings: bool,
    /// The text of a new password.
    new_password: String,
    /// What the kiosk says about the last order.
    said: String,
}

/// The templates of the monograms of the kiosk.
fn monogram_templates() -> Vec<emb_model::MonogramTemplate> {
    emb_model::MonogramTemplate::builtin(&FontRef::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY, ""))
}

/// How many letters the monogram of the template `t` takes in the kiosk.
fn initials_limit(t: usize, max_letters: u32) -> usize {
    let templates = monogram_templates();
    let style = templates[t.min(templates.len() - 1)].spec.style;
    let most = emb_letter::monogram::most_letters(style);
    if max_letters == 0 {
        most
    } else {
        most.min(max_letters as usize)
    }
}

impl AppState {
    /// The embroidery fonts that the owner can show in the kiosk: the family,
    /// and `true` for a font of the program or of its packages.
    fn kiosk_families(&self) -> Vec<(String, bool)> {
        let families = self.fonts.families();
        (families.into_iter().filter(|(_, k)| *k == FontKind::Embroidery))
            .map(|(f, _)| {
                let same = |n: &str| n.eq_ignore_ascii_case(&f);
                let ours = emb_letter::bundled::EMBROIDERY.iter().any(|(n, _)| same(n))
                    || emb_letter::bundled::PACKAGED.iter().any(|n| same(n));
                (f, ours)
            })
            .collect()
    }

    /// The font families that visitors see. If none of the chosen fonts is
    /// there now, those of the program.
    pub fn kiosk_fonts(&self) -> Vec<String> {
        let all = self.kiosk_families();
        let of = |keep: &dyn Fn(&str, bool) -> bool| -> Vec<String> {
            (all.iter().filter(|(f, ours)| keep(f, *ours)))
                .map(|(f, _)| f.clone())
                .collect()
        };
        let chosen = match &self.kiosk_config.fonts {
            Some(list) => of(&|f, _| list.iter().any(|n| n.eq_ignore_ascii_case(f))),
            None => Vec::new(),
        };
        if chosen.is_empty() { of(&|_, ours| ours) } else { chosen }
    }

    /// The fonts for a name: a monogram font is not one.
    fn kiosk_fonts_for(&self, monogram: bool) -> Vec<String> {
        let mut fonts = self.kiosk_fonts();
        if !monogram {
            fonts.retain(|f| !self.fonts.is_monogram(&FontRef::embroidery(f, "")));
        }
        fonts
    }

    /// The font `now`, or the first font that visitors see if they do not see
    /// `now`.
    fn kiosk_font(&self, now: FontRef, monogram: bool) -> FontRef {
        let fonts = self.kiosk_fonts_for(monogram);
        let seen =
            |f: &FontRef| f.kind == FontKind::Embroidery && fonts.iter().any(|n| n.eq_ignore_ascii_case(&f.family));
        let standard = FontRef::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY, "");
        if seen(&now) {
            now
        } else if seen(&standard) || fonts.is_empty() {
            standard
        } else {
            let style = self.fonts.styles(&fonts[0], FontKind::Embroidery);
            FontRef::embroidery(&fonts[0], &style.first().cloned().unwrap_or_default())
        }
    }

    /// Opens the kiosk with a new design.
    pub fn open_kiosk(&mut self) {
        self.new_builtin_design();
        let font = self.kiosk_font(self.letter_font.clone(), false);
        let templates = crate::styles::templates_dir()
            .map(|d| crate::styles::list_templates(&d))
            .unwrap_or_default();
        self.kiosk = Some(Kiosk {
            choice: KioskChoice {
                text: String::new(),
                height_mm: 20.0,
                line: BaselineKind::Straight,
                font,
                thread: 3,
                product: ProductKind::Towel,
                product_color: 0,
                placement: 0,
                second: String::new(),
                monogram: None,
                initials: String::new(),
            },
            applied: None,
            doc_id: self.doc_id,
            templates,
            locked: false,
            ask: None,
            settings: false,
            new_password: String::new(),
            said: String::new(),
        });
        // A kiosk with a password is for visitors.
        self.lock_kiosk();
        self.selection.clear();
        self.show_thread_look = true;
        self.show_plan = true;
        self.message = tr("Lettering Kiosk").into();
    }

    /// Starts the kiosk design from a template.
    pub(crate) fn kiosk_template(&mut self, path: &std::path::Path) {
        let t = match emb_model::template::load(path) {
            Ok(t) => t,
            Err(e) => {
                // The kiosk shows no other window: it says so itself.
                if let Some(k) = &mut self.kiosk {
                    k.said = crate::i18n::fill("The template cannot be opened: {}", &[&e]);
                }
                return;
            }
        };
        // The design of the kiosk makes room for the new one, or each choice
        // gives one more tab. A design with a file stays.
        if self.kiosk.as_ref().is_some_and(|k| k.doc_id == self.doc_id) && self.file_path.is_none() {
            self.close_tab();
        }
        // The parameters of a template have their own values here.
        self.start_design(emb_model::template::new_design(&t));
        if let Some(k) = &mut self.kiosk {
            k.said.clear();
            k.applied = None;
            k.doc_id = self.doc_id;
            // The text of the template (not lettering from shapes, ADR 0182).
            if let Some(l) = self.doc.design().objects().iter().find_map(|o| match &o.kind {
                ObjectKind::Lettering(l) if !l.from_shapes() => Some(l),
                _ => None,
            }) {
                k.choice.text = l.text.clone();
                k.choice.font = l.font.clone();
                k.choice.height_mm = l.height_mm;
            }
        }
    }

    /// Makes the design of the kiosk choice, if it changed: the first
    /// lettering object, its thread, the product and the fabric. One undo
    /// step for all kiosk changes in a row.
    pub fn apply_kiosk(&mut self) {
        let Some(k) = &self.kiosk else { return };
        // A file that opened from outside (a drop, a double-click) is in
        // front: it is not a design of the kiosk.
        if k.doc_id != self.doc_id {
            if !k.locked {
                self.close_kiosk();
                return;
            }
            // A visitor stays in the kiosk, on a design of its own.
            self.new_builtin_design();
            let id = self.doc_id;
            if let Some(k) = &mut self.kiosk {
                k.doc_id = id;
                k.applied = None;
            }
        }
        let Some(k) = &self.kiosk else { return };
        if k.applied.as_ref() == Some(&k.choice) {
            return;
        }
        let c = k.choice.clone();
        // (In a page, the font can be on its way: the next frames ask again.)
        if self.fonts.want(&c.font) {
            return;
        }
        let fabric = fabric_of(c.product);
        let text = c.whole_text(self.kiosk_config.max_letters, self.kiosk_config.two_lines);
        if self.apply_kiosk_monogram(&c) {
            return;
        }
        // The lettering, with the stitch settings of the fabric.
        let font = self.fonts.get(&c.font).or_else(|| self.fonts.default_font());
        let lettering = match font {
            Some(font) if !text.is_empty() => {
                let mut l = Lettering::new(&text, font.source().font_ref(), c.height_mm, emb_geom::Point::ZERO);
                l.justify = Justify::Center;
                emb_letter::relayout(&mut l, font.source());
                if c.line != BaselineKind::Straight {
                    crate::lettering::set_baseline(&mut l, c.line);
                    emb_letter::relayout(&mut l, font.source());
                }
                let mut tmp = Design::new("kiosk");
                let t = tmp.add_thread("Thread", Rgb(0, 0, 0));
                let id = tmp.add_object(t, ObjectKind::Lettering(Box::new(l)));
                tmp.set_fabric(&self.fabrics, Some(fabric), true);
                tmp.object(id).map(|o| o.kind.clone())
            }
            _ => None,
        };
        let (name, color) = THREADS[c.thread.min(THREADS.len() - 1)];
        let look = self
            .chart()
            .and_then(|ch| ch.nearest(color).map(|k| emb_model::colorway::chart_look(ch, k)))
            .unwrap_or(ThreadLook {
                name: name.into(),
                color,
                brand: None,
                code: None,
                ..Default::default()
            });
        // The threads of the colors of the font, and its foam (P32).
        let font = self.fonts.get(&c.font);
        let product_color = PRODUCT_COLORS[c.product_color.min(PRODUCT_COLORS.len() - 1)].1;
        let fabrics = self.fabrics.clone();
        self.doc.edit_merged(tr("Kiosk"), MergeKey::new("kiosk"), |d| {
            remove_monograms(d);
            let existing = d.objects().iter().find_map(|o| match &o.kind {
                ObjectKind::Lettering(l) if !l.from_shapes() => Some((o.id, o.thread)),
                _ => None,
            });
            let thread = match (&lettering, existing) {
                (Some(kind), Some((id, t))) => {
                    if let Some(o) = d.object_mut(id) {
                        // Keep the place of a template's lettering.
                        let mut kind = kind.clone();
                        if let (ObjectKind::Lettering(new), ObjectKind::Lettering(old)) = (&mut kind, &o.kind) {
                            new.placement = old.placement;
                        }
                        o.kind = kind;
                    }
                    Some(t)
                }
                (Some(kind), None) => {
                    let t = d.add_thread(look.name.clone(), look.color);
                    let id = d.add_object(t, kind.clone());
                    let c = d.hoop.center;
                    d.center_objects_at(&[id], c);
                    Some(t)
                }
                (None, Some((id, _))) => {
                    d.remove_object(id);
                    None
                }
                (None, None) => None,
            };
            if let Some(t) = thread {
                let i = d.colorway;
                d.set_colorway_look(i, t, look.clone());
            }
            let text = d.objects().iter().find_map(|o| match &o.kind {
                ObjectKind::Lettering(l) if !l.from_shapes() => Some((o.id, l.clone())),
                _ => None,
            });
            if let (Some((id, mut l)), Some(font)) = (text, &font) {
                emb_letter::special::set_up(d, &mut l, Some(look.color), font.source(), None);
                if let Some(o) = d.object_mut(id) {
                    o.kind = ObjectKind::Lettering(l);
                }
            }
            put_on_product(d, &c, &fabrics, product_color);
        });
        if let Some(k) = &mut self.kiosk {
            k.applied = Some(c);
        }
    }

    /// Makes the monogram of the choice in place of the text. `false`: the
    /// choice is no monogram.
    fn apply_kiosk_monogram(&mut self, c: &KioskChoice) -> bool {
        let Some(t) = c.monogram.filter(|_| self.kiosk_config.monograms) else {
            return false;
        };
        let most = initials_limit(t, self.kiosk_config.max_letters);
        let text: String = emb_letter::monogram::letters_of(&c.initials).take(most).collect();
        let text = text.as_str();
        let mut templates = monogram_templates();
        let mut spec = templates.swap_remove(t.min(templates.len() - 1)).spec;
        spec.font = c.font.clone();
        spec.height_mm = c.height_mm;
        let color = THREADS[c.thread.min(THREADS.len() - 1)].1;
        let near = self
            .chart()
            .and_then(|ch| ch.nearest(color).map(|k| ch.threads[k].color));
        spec.letter_color = near.unwrap_or(color);
        let font = self.fonts.get(&c.font).or_else(|| self.fonts.default_font());
        let center = self.doc.design().hoop.center;
        let made = font.as_ref().and_then(|f| {
            let m = emb_letter::monogram::build(text, &spec, f.source(), center)?;
            Some((m, f))
        });
        let product_color = PRODUCT_COLORS[c.product_color.min(PRODUCT_COLORS.len() - 1)].1;
        let fabrics = self.fabrics.clone();
        let chart = self.chart().cloned();
        self.doc.edit_merged(tr("Kiosk"), MergeKey::new("kiosk"), |d| {
            remove_monograms(d);
            // The text of before, or of a template.
            let old = d.objects().iter().find_map(|o| match &o.kind {
                ObjectKind::Lettering(l) if !l.from_shapes() => Some(o.id),
                _ => None,
            });
            if let Some(id) = old {
                d.remove_object(id);
            }
            if let Some((mut m, f)) = made {
                // The stitches suit the fabric of the product.
                d.set_fabric(&fabrics, Some(fabric_of(c.product)), false);
                let change = d.fabric_change(&fabrics);
                change.satin(&mut m.letters.satin);
                change.fill(&mut m.letters.fill);
                m.letters.apply_params();
                for k in m.shapes_mut() {
                    change.object(k);
                }
                let from = d.threads.len();
                crate::monogram::add_monogram(d, text, &spec, m, center, None, f.source());
                crate::color_pick::name_new_threads(d, from, chart.as_ref());
            }
            put_on_product(d, c, &fabrics, product_color);
        });
        if let Some(k) = &mut self.kiosk {
            k.applied = Some(c.clone());
        }
        true
    }

    /// Why the design of the kiosk is no order, as a text for the visitor.
    /// `None`: it is right, or there is no text yet.
    fn kiosk_problem(&mut self) -> Option<String> {
        let c = self.kiosk.as_ref()?.choice.clone();
        let config = self.kiosk_config.clone();
        if let Some(note) = c.left_out(&config) {
            return Some(note);
        }
        // The design still has the letters of the choice before.
        if self.fonts.want(&c.font) {
            return Some(crate::lettering::no_font(self, &c.font));
        }
        let monogram = c.monogram.is_some() && config.monograms;
        let typed = if monogram {
            c.initials.clone()
        } else if config.two_lines {
            format!("{}{}", c.text, c.second)
        } else {
            c.text.clone()
        };
        let text = self.doc.design().objects().iter().find_map(|o| match &o.kind {
            ObjectKind::Lettering(l) if !l.from_shapes() => Some(l),
            _ => None,
        });
        let missing: String = match text {
            Some(l) => l.missing_characters().into_iter().collect(),
            None => typed.trim().to_string(),
        };
        if !missing.is_empty() {
            return Some(crate::i18n::fill(
                "This font has no letters for: {}. Choose another font or another text.",
                &[&missing],
            ));
        }
        if self.doc.design().objects().is_empty() {
            return None;
        }
        let info = self.design_info();
        // A design that is much too large has no stitches at all.
        let d = self.doc.design();
        let hoop = match &d.hoop.selection {
            emb_model::HoopSelection::Preset { id } => self.hoops.get(id),
            emb_model::HoopSelection::OpenField => None,
        };
        let long = hoop.map_or(1000.0, |h| h.width_mm.hypot(h.height_mm));
        let wide = |b: emb_geom::BBox| b.width().max(b.height()) > long;
        if info.errors() > 0 || d.extents().is_some_and(wide) {
            return Some(tr("The design is larger than the hoop. Make it smaller or use fewer letters.").into());
        }
        (info.stitches == 0).then(|| tr("Nothing sews. Choose another font or another text.").into())
    }

    /// Writes the design of a visitor in the folder of the orders: the project
    /// and the machine file, with a name that is free (ADR 0347).
    pub fn kiosk_order(&mut self, folder: &std::path::Path) -> Result<std::path::PathBuf, String> {
        self.apply_kiosk();
        let d = self.doc.design().clone();
        if d.objects().is_empty() {
            return Err(self
                .kiosk_problem()
                .unwrap_or_else(|| tr("Type a name to start.").into()));
        }
        if let Some(why) = self.kiosk_problem() {
            return Err(why);
        }
        emb_geom::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let monograms = self.kiosk_config.monograms;
        let text = (self.kiosk.as_ref())
            .map(|k| match k.choice.monogram.filter(|_| monograms) {
                Some(_) => k.choice.initials.clone(),
                None => k.choice.text.clone(),
            })
            .unwrap_or_default();
        let base = crate::teamnames::file_part(&text);
        // No claim to any file: nothing is written over.
        let claim = crate::output_files::Claim::default();
        for n in 1..10_000 {
            let name = if n == 1 { base.clone() } else { format!("{base} ({n})") };
            let project = folder.join(format!("{name}.{}", emb_model::project::FILE_EXTENSION));
            if emb_geom::fs::there(&project) {
                continue;
            }
            let mut own = d.clone();
            own.name = name.clone();
            let mut made = vec![(project.clone(), Some(emb_model::project::to_string(&own).into_bytes()))];
            let of_order = self.machine_files_of(&own, &name, &mut Default::default())?;
            for (ext, bytes) in of_order.files {
                made.push((folder.join(format!("{name}.{ext}")), Some(bytes)));
            }
            match crate::output_files::put_files(made, &claim) {
                Ok(_) => {
                    self.show_file_notes(of_order.notes);
                    return Ok(project);
                }
                Err(crate::output_files::NotPut::Taken(_)) => {}
                Err(e) => return Err(e.text()),
            }
        }
        Err(tr("The folder of the orders is full.").into())
    }

    /// Leaves the kiosk; the design stays in its tab.
    pub fn close_kiosk(&mut self) {
        self.kiosk = None;
        // The kiosk shows the thread look; the View options of the user
        // come back (they are not kept while the kiosk is open).
        self.apply_view_options(self.settings.view);
        self.doc.end_merge();
        self.fit_requested = true;
        self.focus_canvas = true;
    }
}

/// Takes the monograms of the kiosk out of the design.
fn remove_monograms(d: &mut Design) {
    let groups: Vec<u32> = d.monograms.iter().map(|m| m.group).collect();
    let ids: Vec<_> = (d.objects().iter())
        .filter(|o| o.group.is_some_and(|g| groups.contains(&g)))
        .map(|o| o.id)
        .collect();
    for id in ids {
        d.remove_object(id);
    }
    d.monograms.clear();
}

/// The fabric and the product of the choice, with the design at its place.
fn put_on_product(d: &mut Design, c: &KioskChoice, fabrics: &emb_model::FabricCatalog, color: Rgb) {
    d.set_fabric(fabrics, Some(fabric_of(c.product)), false);
    d.set_background_color(Some(color));
    let mut v = ProductView::new(c.product, color);
    if let Some(p) = c.product.placements().get(c.placement) {
        v.put_design_at(d, p.at);
    }
    d.product = Some(v);
}

/// The settings of the kiosk for the owner of the shop (P32, ADR 0347).
fn settings_ui(ui: &mut egui::Ui, st: &mut AppState, k: &mut Kiosk) {
    use crate::kiosk_lock::{MAX_LETTERS, MIN_PASSWORD, Password};
    let mut c = st.kiosk_config.clone();
    let mut lock = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(tr("Kiosk settings"));
        crate::kit::form(ui, egui::Grid::new("kiosk_settings").num_columns(2), |ui| {
            ui.label(tr("Banner"))
                .on_hover_text(tr("A text over the screen, for example the name of the shop."));
            ui.add(egui::TextEdit::singleline(&mut c.banner).char_limit(crate::kiosk_lock::MAX_BANNER).desired_width(320.0));
            ui.end_row();
            ui.label(tr("Most letters"))
                .on_hover_text(tr("The most letters of a text. 0: no limit."));
            ui.add(crate::workspace::drag(&mut c.max_letters).range(0..=MAX_LETTERS));
            ui.end_row();
            ui.label(tr("The visitor can use"));
            crate::kit::row(ui, |ui| {
                ui.checkbox(&mut c.two_lines, tr("Two lines"));
                ui.checkbox(&mut c.monograms, tr("Monograms"));
            });
            ui.end_row();
            ui.label(tr("Fonts"))
                .on_hover_text(tr("The fonts that visitors see. Fonts that you made or added are off at first."));
            ui.vertical(|ui| fonts_ui(ui, st, &mut c));
            ui.end_row();
            ui.label(tr("Orders"))
                .on_hover_text(tr("The folder where a locked kiosk saves the designs of the visitors."));
            crate::kit::row(ui, |ui| {
                let shown = orders_folder(&c);
                ui.label(shown.map_or(String::new(), |p| p.display().to_string()));
                if !crate::web::ON
                    && ui.button(tr("Folder…")).clicked()
                    && let Some(p) = crate::dialog::FileDialog::new()
                        .set_title(tr("Folder of the orders"))
                        .set_directory(st.dialog_dir())
                        .pick_folder()
                {
                    c.folder = Some(p);
                }
            });
            ui.end_row();
            ui.label(tr("Password")).on_hover_text(tr(
                "With a password, the kiosk opens locked: a visitor cannot go back to the program or close it. It keeps visitors in the kiosk; it does not protect the files of the computer.",
            ));
            crate::kit::row(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut k.new_password)
                        .password(true)
                        .hint_text(tr("New password"))
                        .desired_width(160.0),
                );
                let long = k.new_password.chars().count() >= MIN_PASSWORD;
                if ui
                    .add_enabled(long, egui::Button::new(tr("Set the Password")))
                    .on_disabled_hover_text(crate::i18n::fill("At least {} characters.", &[&MIN_PASSWORD]))
                    .clicked()
                {
                    c.password = Some(Password::new(&k.new_password));
                    k.new_password.clear();
                }
                if c.password.is_some() && ui.button(tr("No Password")).clicked() {
                    c.password = None;
                }
            });
            ui.end_row();
        });
        if c.password.is_some() {
            crate::kit::row(ui, |ui| {
                lock = crate::kit::main_button(ui, true, tr("Lock the Kiosk")).clicked();
                ui.weak(tr("The password is set."));
            });
        }
    });
    if c != st.kiosk_config {
        // The text can change with the limit.
        k.applied = None;
        if let Some(kk) = &mut st.kiosk {
            kk.applied = None;
        }
    }
    st.set_kiosk_config(c);
    k.choice.font = st.kiosk_font(k.choice.font.clone(), k.choice.monogram.is_some());
    if lock {
        st.lock_kiosk();
        k.locked = st.kiosk_locked();
        k.settings = false;
    }
}

/// The choice of the fonts that visitors see, folded.
fn fonts_ui(ui: &mut egui::Ui, st: &AppState, c: &mut crate::kiosk_lock::KioskConfig) {
    let title = match &c.fonts {
        None => tr("The fonts of the program and of its packages").to_string(),
        Some(_) => crate::i18n::fill("{} fonts of your choice", &[&st.kiosk_fonts().len()]),
    };
    crate::kit::folded(ui, title).id_salt("kiosk_fonts").show(ui, |ui| {
        if c.fonts.is_some() && ui.button(tr("Standard Fonts")).clicked() {
            c.fonts = None;
        }
        let shown = st.kiosk_fonts();
        egui::ScrollArea::vertical()
            .id_salt("kiosk_font_list")
            .max_height(120.0)
            .show(ui, |ui| {
                for (family, ours) in st.kiosk_families() {
                    let mut on = shown.contains(&family);
                    // The last font stays on: the kiosk needs one.
                    let last = on && shown.len() == 1;
                    let text = if ours {
                        family.clone()
                    } else {
                        crate::i18n::fill("{} (your font)", &[&family])
                    };
                    if ui.add_enabled(!last, egui::Checkbox::new(&mut on, text)).changed() {
                        let mut list = shown.clone();
                        list.retain(|f| *f != family);
                        if on {
                            list.push(family);
                        }
                        c.fonts = Some(list);
                    }
                }
            });
    });
}

/// The folder of the orders: that of the settings, else one next to them.
fn orders_folder(c: &crate::kiosk_lock::KioskConfig) -> Option<std::path::PathBuf> {
    // In the browser each order is a download.
    if crate::web::ON {
        return Some(crate::dialog::output_folder(std::path::Path::new("")));
    }
    c.folder.clone().or_else(|| {
        crate::workspace::settings_path()?
            .parent()
            .map(|d| d.join("kiosk-orders"))
    })
}

/// The question for the password. `Some(true)`: the visitor mode ends and the
/// settings show; `Some(false)`: the kiosk ends.
fn ask_ui(ui: &mut egui::Ui, st: &mut AppState, k: &mut Kiosk) -> Option<bool> {
    let ask = k.ask.as_mut()?;
    let (mut go, mut cancel) = (None, false);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        crate::kit::row(ui, |ui| {
            ui.label(big(tr("Password"), 17.0));
            let field = ui.add(
                egui::TextEdit::singleline(&mut ask.text)
                    .password(true)
                    .desired_width(200.0),
            );
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                go = Some(false);
            }
            if ui.button(big(tr("Exit kiosk"), 17.0)).clicked() {
                go = Some(false);
            }
            if ui.button(big(tr("Kiosk settings"), 17.0)).clicked() {
                go = Some(true);
            }
            if ui.button(big(tr("Cancel"), 17.0)).clicked() {
                cancel = true;
            }
        });
        if !ask.said.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, &ask.said);
        }
    });
    let text = ask.text.clone();
    if let Some(kk) = &mut st.kiosk {
        kk.ask.clone_from(&k.ask);
    }
    let right = go.filter(|_| st.unlock_kiosk(&text, crate::clock::Instant::now()));
    k.ask = st
        .kiosk
        .as_ref()
        .and_then(|kk| kk.ask.clone())
        .filter(|_| !cancel || go.is_some());
    if cancel && go.is_none() {
        // The number of wrong passwords stays: Cancel is no way round the wait.
        if let Some(a) = st.kiosk.as_mut().and_then(|kk| kk.ask.as_mut()) {
            a.text.clear();
            a.hidden = true;
        }
        k.ask = st.kiosk.as_ref().and_then(|kk| kk.ask.clone());
    }
    k.locked = st.kiosk_locked();
    right
}

/// A large text for the kiosk.
fn big(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size)
}

/// A step heading.
fn step(ui: &mut egui::Ui, n: u32, title: &str) {
    ui.add_space(10.0);
    ui.label(big(&format!("{n}  {title}"), 22.0).strong());
    ui.add_space(4.0);
}

/// A row of color swatches. Returns the index that was clicked.
fn swatches(ui: &mut egui::Ui, colors: &[(&str, Rgb)], on: usize) -> Option<usize> {
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        for (i, (name, c)) in colors.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::click());
            ui.painter().rect_filled(rect, 6.0, color32(*c));
            let ring = if i == on {
                egui::Stroke::new(3.0, ui.visuals().selection.stroke.color)
            } else {
                egui::Stroke::new(1.0, ui.visuals().weak_text_color())
            };
            ui.painter().rect_stroke(rect, 6.0, ring, egui::StrokeKind::Outside);
            if resp.on_hover_text(tr(name)).clicked() {
                pick = Some(i);
            }
        }
    });
    pick
}

/// The design on the product, with the 3D thread look.
fn preview(ui: &mut egui::Ui, st: &mut AppState, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, Color32::from_gray(235));
    let design = st.doc.design();
    let Some(v) = design.product.clone() else { return };
    // The view: the place of the design on the product, and the design.
    let place = v
        .placements()
        .get(st.kiosk.as_ref().map_or(0, |k| k.choice.placement))
        .map(|p| {
            let (w, h) = p.max;
            let c = p.at + v.origin;
            emb_geom::BBox::new(
                c - emb_geom::Point::new(w / 2.0, h / 2.0),
                c + emb_geom::Point::new(w / 2.0, h / 2.0),
            )
        });
    let b = [place, design.view_extents()]
        .into_iter()
        .flatten()
        .reduce(emb_geom::BBox::union)
        .unwrap_or_else(|| v.bbox())
        .expand(25.0);
    let saved = st.view;
    st.view.fit(rect, b);
    let ctx = ui.ctx().clone();
    crate::product::draw(&painter, &ctx, rect, st);
    let segs = crate::viewing::visible_segments(st);
    let table = emb_render::thread3d::ShadeTable::new(st.settings.look.light);
    // The surface on tiles as on the canvas (ADR 0130), else the meshes.
    let view = st.view;
    let tiles = if st.settings.look.surface {
        crate::stitch_tiles::tiles_of(&ctx, rect, &view, st, true)
    } else {
        None
    };
    match tiles {
        Some(frame) => crate::stitch_tiles::paint(
            &painter,
            rect,
            st,
            frame,
            &segs,
            crate::canvas::MeshLook::Thread3d,
            &table,
        ),
        None => {
            painter.add(egui::Shape::mesh(crate::canvas::thread_mesh_3d(
                rect, &st.view, &segs, false, &table,
            )));
        }
    }
    if st.show_stones {
        crate::bling::draw(&painter, rect, st);
    }
    st.view = saved;
}

/// The steps of the kiosk: the product, the text, the font and the color.
/// The template that the visitor chose.
fn steps(
    ui: &mut egui::Ui,
    st: &AppState,
    k: &mut Kiosk,
    config: &crate::kiosk_lock::KioskConfig,
    problem: Option<&str>,
    left_w: f32,
) -> Option<std::path::PathBuf> {
    let mut template = None;
    let c = &mut k.choice;
    step(ui, 1, tr("Product"));
    ui.horizontal_wrapped(|ui| {
        for kind in ProductKind::ALL {
            if ui
                .selectable_label(c.product == kind, big(tr(kind.name()), 17.0))
                .clicked()
            {
                c.product = kind;
                c.placement = 0;
            }
        }
    });
    if let Some(i) = swatches(ui, &PRODUCT_COLORS, c.product_color) {
        c.product_color = i;
    }
    ui.horizontal_wrapped(|ui| {
        for (i, p) in c.product.placements().iter().enumerate() {
            if ui.selectable_label(c.placement == i, big(tr(p.name), 16.0)).clicked() {
                c.placement = i;
            }
        }
    });
    if !k.templates.is_empty() {
        crate::kit::row(ui, |ui| {
            ui.label(big(tr("Or start from a template:"), 16.0));
            egui::ComboBox::from_id_salt("kiosk_template")
                .selected_text(tr("Templates"))
                .show_ui(ui, |ui| {
                    for (name, p) in &k.templates {
                        if ui.selectable_label(false, name).clicked() {
                            template = Some(p.clone());
                        }
                    }
                });
        });
    }
    step(ui, 2, tr("Text"));
    if config.monograms {
        crate::kit::row(ui, |ui| {
            if ui
                .selectable_label(c.monogram.is_none(), big(tr("Name"), 17.0))
                .clicked()
            {
                c.monogram = None;
            }
            if ui
                .selectable_label(c.monogram.is_some(), big(tr("Monogram"), 17.0))
                .clicked()
            {
                c.monogram.get_or_insert(0);
            }
        });
    }
    let monogram = config.monograms && c.monogram.is_some();
    let limit = match (monogram, config.max_letters) {
        (true, n) => initials_limit(c.monogram.unwrap_or(0), n),
        (_, 0) => usize::MAX,
        (_, n) => n as usize,
    };
    let mut line = |text: &mut String, hint: &str, limit: usize| {
        let field = egui::TextEdit::singleline(text)
            .font(egui::FontId::proportional(26.0))
            .hint_text(hint)
            // Some letters more go in, and the note below says that
            // they do not sew. A field that stops says nothing.
            .char_limit(limit.saturating_add(20))
            .desired_width(left_w - 20.0)
            .show(ui)
            .response;
        crate::web::native_text(ui, &field, text, false);
    };
    if monogram {
        let hint = if limit == 1 {
            tr("One letter")
        } else {
            tr("One to three letters")
        };
        line(&mut c.initials, hint, limit);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in monogram_templates().iter().enumerate() {
                if ui
                    .selectable_label(c.monogram == Some(i), big(tr(&t.name), 16.0))
                    .clicked()
                {
                    c.monogram = Some(i);
                }
            }
        });
    } else {
        line(&mut c.text, tr("Type the name"), limit);
        if config.two_lines {
            let left = limit.saturating_sub(c.text.trim().chars().count());
            line(&mut c.second, tr("Second line"), left);
        }
    }
    // No letter goes away with no word.
    if let Some(note) = problem {
        ui.colored_label(ui.visuals().warn_fg_color, big(note, 16.0));
    }
    crate::kit::row(ui, |ui| {
        ui.label(big(tr("Size"), 17.0));
        ui.add(
            crate::workspace::slider(&mut c.height_mm, 6.0..=80.0)
                .clamping(egui::SliderClamping::Edits)
                .length_decimals(0),
        );
    });
    ui.add_enabled_ui(!monogram, |ui| {
        crate::kit::row(ui, |ui| {
            for (line, text) in [
                (BaselineKind::Straight, tr("Straight")),
                (BaselineKind::ArcOver, tr("Arc over")),
                (BaselineKind::ArcUnder, tr("Arc under")),
            ] {
                if ui.selectable_label(c.line == line, big(text, 17.0)).clicked() {
                    c.line = line;
                }
            }
        })
    });
    step(ui, 3, tr("Font"));
    let kind = &FontKind::Embroidery;
    ui.horizontal_wrapped(|ui| {
        for family in &st.kiosk_fonts_for(monogram) {
            let on = c.font.kind == *kind && c.font.family.eq_ignore_ascii_case(family);
            if ui.selectable_label(on, big(family, 17.0)).clicked() {
                let styles = st.fonts.styles(family, *kind);
                c.font = FontRef {
                    family: family.clone(),
                    style: styles.first().cloned().unwrap_or_default(),
                    kind: *kind,
                };
            }
        }
    });
    step(ui, 4, tr("Thread color"));
    if let Some(i) = swatches(ui, &THREADS, c.thread) {
        c.thread = i;
    }
    template
}

/// The product with the design, `h` points high, and the size of the design.
fn picture(ui: &mut egui::Ui, st: &mut AppState, k: &Kiosk, h: f32) {
    let size = Vec2::new(ui.available_width(), h);
    preview(ui, st, size);
    let d = st.doc.design();
    let info = match d.view_extents() {
        Some(b) => {
            let pv = st.shown_plan();
            crate::i18n::fill(
                "{} · {} stitches",
                &[
                    &crate::workspace::units().fmt_size(b.width(), b.height(), 0),
                    &pv.plan.stitches.stitch_count(),
                ],
            )
        }
        None => tr("Type a name to start.").into(),
    };
    ui.label(big(&info, 16.0));
    // A design larger than the place on the product.
    let d = st.doc.design();
    if let (Some(v), Some(b)) = (&d.product, d.view_extents())
        && let Some(p) = v.placements().get(k.choice.placement)
        && (b.width() > p.max.0 || b.height() > p.max.1)
    {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            big(
                &crate::i18n::fill(
                    "The name is larger than the place ({}). Make it smaller.",
                    &[&crate::workspace::units().fmt_size_plain(p.max.0, p.max.1)],
                ),
                16.0,
            ),
        );
    }
}

/// What the visitor can do with the design: `true` to save it as an order,
/// or a command.
fn buttons(ui: &mut egui::Ui, k: &mut Kiosk, problem: Option<&str>) -> (bool, Option<Cmd>) {
    let (mut order, mut action) = (false, None);
    ui.horizontal_wrapped(|ui| {
        if k.locked {
            // A visitor gets no window of the system with files.
            order = ui
                .add_enabled(problem.is_none(), egui::Button::new(big(tr("Save the Design"), 18.0)))
                .on_disabled_hover_text(problem.unwrap_or_default())
                .clicked();
            if ui.button(big(tr("New name"), 18.0)).clicked() {
                k.choice.text.clear();
                k.choice.second.clear();
                k.choice.initials.clear();
                k.said.clear();
            }
            ui.label(big(&k.said, 16.0));
            return;
        }
        for (cmd, text) in [
            (Cmd::SaveAs, tr("Save…")),
            (Cmd::OutputDesign, tr("Output Design…")),
            (Cmd::SendToUsb, tr("Send to USB")),
            (Cmd::SaveDecoration, tr("Save picture…")),
        ] {
            if cmd.here() && ui.button(big(text, 18.0)).clicked() {
                action = Some(cmd);
            }
        }
        if ui.button(big(tr("New name"), 18.0)).clicked() {
            k.choice.text.clear();
            k.choice.second.clear();
            k.choice.initials.clear();
        }
        ui.label(big(&k.said, 16.0));
    });
    (order, action)
}

/// The kiosk screen (the whole window).
pub fn screen(ui: &mut egui::Ui, st: &mut AppState) {
    let Some(mut k) = st.kiosk.clone() else { return };
    let ctx = ui.ctx().clone();
    let mut action: Option<Cmd> = None;
    let mut template: Option<std::path::PathBuf> = None;
    let mut exit = false;
    let mut order = false;
    ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);
    ui.spacing_mut().button_padding = Vec2::new(12.0, 8.0);
    let phone = crate::kit::on_phone(&ctx);
    crate::kit::row(ui, |ui| {
        let banner = st.kiosk_config.banner.trim();
        let title = if banner.is_empty() {
            tr("Lettering Kiosk")
        } else {
            banner
        };
        ui.label(big(title, if phone { 22.0 } else { 28.0 }).strong());
        // On a phone the buttons go on after the title.
        let mut add = |ui: &mut egui::Ui| {
            if ui.button(big(tr("Exit kiosk"), 18.0)).clicked() {
                if k.locked {
                    k.ask.get_or_insert_default().hidden = false;
                } else {
                    exit = true;
                }
            }
            if !k.locked && ui.button(big(tr("Kiosk settings"), 18.0)).clicked() {
                k.settings = !k.settings;
            }
        };
        if phone {
            ui.end_row();
            add(ui);
        } else {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
        }
    });
    if k.locked && k.ask.as_ref().is_some_and(|a| !a.hidden) {
        match ask_ui(ui, st, &mut k) {
            Some(false) => exit = true,
            Some(true) => k.settings = true,
            None => {}
        }
    }
    if k.settings && !k.locked && !crate::kit::on_phone(&ctx) {
        settings_ui(ui, st, &mut k);
    }
    let config = st.kiosk_config.clone();
    // What was wrong with the design at the last look.
    let problem = st.kiosk_problem();
    let before = k.choice.clone();
    ui.separator();
    if crate::kit::on_phone(&ctx) {
        // One column: the picture stays at the top, the steps scroll under
        // it, and the buttons come after the last step.
        if !k.settings {
            picture(ui, st, &k, (ctx.content_rect().height() * 0.28).max(120.0));
            ui.separator();
        }
        egui::ScrollArea::vertical().id_salt("kiosk_steps").show(ui, |ui| {
            if k.settings && !k.locked {
                settings_ui(ui, st, &mut k);
                return;
            }
            let width = ui.available_width();
            template = steps(ui, st, &mut k, &config, problem.as_deref(), width);
            ui.separator();
            (order, action) = buttons(ui, &mut k, problem.as_deref());
        });
    } else {
        let left_w = 460.0f32.min(ui.available_width() * 0.45);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(left_w);
                egui::ScrollArea::vertical().id_salt("kiosk_steps").show(ui, |ui| {
                    template = steps(ui, st, &mut k, &config, problem.as_deref(), left_w);
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                let h = (ui.available_height() - 90.0).max(200.0);
                picture(ui, st, &k, h);
                (order, action) = buttons(ui, &mut k, problem.as_deref());
            });
        });
    }
    // "Saved as Anna" is not true of another name.
    if k.choice != before {
        k.said.clear();
        // A name in the letters of a monogram font cannot be read.
        if k.choice.monogram.is_none() && st.fonts.is_monogram(&k.choice.font) {
            k.choice.font = st.kiosk_font(k.choice.font.clone(), false);
        }
    }
    if let Some(kk) = &mut st.kiosk {
        kk.choice = k.choice;
        kk.ask = k.ask;
        kk.settings = k.settings;
        kk.new_password = k.new_password;
        kk.said = k.said;
    }
    if let Some(p) = template {
        st.kiosk_template(&p);
    }
    st.apply_kiosk();
    if order {
        let said = match orders_folder(&st.kiosk_config) {
            Some(folder) => st.kiosk_order(&folder).map(|p| {
                let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                crate::i18n::fill("Saved as {}. Please tell the shop this name.", &[&name])
            }),
            None => Err(tr("There is no folder for the orders.").into()),
        };
        if let Some(k) = &mut st.kiosk {
            k.said = said.unwrap_or_else(|e| e);
        }
    }
    if let Some(cmd) = action {
        st.doc.end_merge();
        st.run(cmd, &ctx);
    }
    if exit {
        st.close_kiosk();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn a_name_on_a_towel() {
        let mut h = Harness::empty();
        h.st.open_kiosk();
        let k = h.st.kiosk.as_mut().unwrap();
        k.choice.text = "Anna".into();
        k.choice.height_mm = 30.0;
        k.choice.thread = 2;
        h.st.apply_kiosk();
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 1);
        let o = &d.objects()[0];
        let ObjectKind::Lettering(l) = &o.kind else { panic!() };
        assert_eq!(l.text, "Anna");
        assert!(!l.letters.is_empty());
        assert_eq!(d.fabric.as_deref(), Some("towel"));
        assert_eq!(d.product.as_ref().unwrap().kind, ProductKind::Towel);
        // The design is on the first place of the towel.
        assert_eq!(
            d.product.as_ref().unwrap().placement_of(d).map(|p| p.name),
            Some("On the border")
        );
        // The thread is near red.
        let t = d.thread(o.thread).unwrap();
        assert!(t.color.0 > 150 && t.color.1 < 100, "{:?}", t.color);
        // A change of the text changes the same object, in the same undo step.
        let steps = h.st.doc.undo_len();
        h.st.kiosk.as_mut().unwrap().choice.text = "Anna Lee".into();
        h.st.kiosk.as_mut().unwrap().choice.line = BaselineKind::ArcOver;
        h.st.apply_kiosk();
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 1);
        assert_eq!(h.st.doc.undo_len(), steps);
        let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
            panic!()
        };
        assert!(!l.baseline.is_straight());
        // No text: no object.
        h.st.kiosk.as_mut().unwrap().choice.text.clear();
        h.st.apply_kiosk();
        assert!(h.st.doc.design().objects().is_empty());
        h.st.close_kiosk();
        assert!(h.st.kiosk.is_none());
    }

    fn show(app: &mut crate::app::EmbApp, input: egui::RawInput) -> Vec<egui::ViewportCommand> {
        let ctx = crate::test_util::ready_context();
        let mut commands = Vec::new();
        for i in 0..2 {
            let mut input = if i == 0 { input.clone() } else { Default::default() };
            input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0)));
            let mut out = ctx.run_ui(input, |ui| {
                app.background(ui.ctx());
                app.draw(ui);
            });
            out.textures_delta.clear();
            commands.extend(out.viewport_output.into_values().flat_map(|v| v.commands));
        }
        commands
    }

    /// A visitor cannot leave a locked kiosk: not with the keys, not by
    /// closing the window, not with a file that drops on it or comes from a
    /// second start of the program (P32, ADR 0347).
    #[test]
    fn a_visitor_cannot_leave_the_locked_kiosk() {
        use crate::kiosk_lock::{KioskConfig, Password};
        use egui::{Event, Key, Modifiers};
        let dir = std::env::temp_dir().join(format!("emb-kiosk-leave-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("other.embproj");
        emb_model::project::save(&Design::new("Other"), &file).unwrap();
        let mut h = Harness::empty();
        h.st.save_settings = false;
        h.st.set_kiosk_config(KioskConfig {
            password: Some(Password::new("1234")),
            ..Default::default()
        });
        h.st.open_kiosk();
        h.st.kiosk.as_mut().unwrap().choice.text = "Anna".into();
        // The keys of the user do not work either (P30, ADR 0310).
        use crate::ribbon::Cmd;
        let own = [
            (Cmd::Options, "O"),
            (Cmd::Duplicate, "Q"),
            (Cmd::CopyAgain, "F8"),
            (Cmd::Tool(crate::draw::Tool::RefLine), "F9"),
            (Cmd::Cut, "X"),
            (Cmd::New, "N"),
            (Cmd::FindCommand, "Ctrl+Shift+F"),
        ];
        h.st.settings.shortcuts.keys = own
            .iter()
            .map(|(c, k)| (crate::shortcuts::id(*c), k.to_string()))
            .collect();
        h.st.select_all();
        h.st.copy_with_drag = true;
        let tabs = h.st.tab_count();
        let mut app = crate::app::EmbApp::for_test(h.st);
        show(&mut app, Default::default());
        let (doc, steps) = (app.state().doc_id, app.state().doc.undo_len());
        // Each key with each group of modifiers.
        let scale = app.state().settings.text_scale;
        for m in [
            Modifiers::NONE,
            Modifiers::COMMAND,
            Modifiers::ALT,
            Modifiers::COMMAND | Modifiers::SHIFT,
        ] {
            let events = Key::ALL
                .iter()
                .map(|key| Event::Key {
                    key: *key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: m,
                })
                .collect();
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            show(&mut app, input);
        }
        // A drag over all of the window copies nothing.
        let at = |x: f32| egui::pos2(x, 200.0);
        let button = |x, pressed| Event::PointerButton {
            pos: at(x),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::COMMAND,
        };
        for events in [
            vec![Event::PointerMoved(at(200.0)), button(200.0, true)],
            vec![Event::PointerMoved(at(400.0))],
            vec![button(400.0, false)],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            show(&mut app, input);
        }
        let st = app.state();
        assert!(!st.show_options && st.ref_line.is_none() && st.last_copy.is_none());
        assert_eq!(st.tool, crate::draw::Tool::Select);
        // The files of the drop and of the inbox.
        app.state().open_from_outside(&file);
        // The request to close the window.
        let mut input = egui::RawInput::default();
        let mut v = egui::ViewportInfo::default();
        v.events.push(egui::ViewportEvent::Close);
        input.viewports.insert(egui::ViewportId::ROOT, v);
        let commands = show(&mut app, input);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose), "{commands:?}");
        assert!(!commands.contains(&egui::ViewportCommand::Close));
        let st = app.state();
        assert!(st.kiosk_locked() && !st.close_now);
        assert!(st.kiosk.as_ref().unwrap().ask.is_some(), "it asks for the password");
        assert_eq!((st.tab_count(), st.doc_id, st.doc.undo_len()), (tabs, doc, steps));
        assert_eq!(st.doc.design().objects().len(), 1);
        assert!(!st.show_start && st.palette.is_none() && st.settings.text_scale == scale);
        // Another design in front does not end it either.
        st.start_design(Design::new("Other"));
        st.apply_kiosk();
        assert!(st.kiosk_locked());
        assert!(st.unlock_kiosk("1234", std::time::Instant::now()));
        std::fs::remove_dir_all(dir).ok();
    }

    /// The limit of the letters, two lines, a monogram, and an order that
    /// writes over nothing.
    #[test]
    fn the_settings_of_the_kiosk_work() {
        use crate::kiosk_lock::KioskConfig;
        let dir = std::env::temp_dir().join(format!("emb-kiosk-order-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let mut h = Harness::empty();
        h.st.set_kiosk_config(KioskConfig {
            max_letters: 6,
            two_lines: true,
            monograms: true,
            banner: "Rose".into(),
            ..Default::default()
        });
        h.st.open_kiosk();
        let text = |st: &AppState| match &st.doc.design().objects()[0].kind {
            ObjectKind::Lettering(l) => l.text.clone(),
            _ => String::new(),
        };
        let c = &mut h.st.kiosk.as_mut().unwrap().choice;
        (c.text, c.second) = ("Anna".into(), "Lee Miller".into());
        h.st.apply_kiosk();
        assert_eq!(text(&h.st), "Anna\nLe");
        // What does not sew is said, and is no order.
        let left = |st: &AppState| st.kiosk.as_ref().unwrap().choice.left_out(&st.kiosk_config);
        assert!(left(&h.st).unwrap().ends_with("e Miller"), "{:?}", left(&h.st));
        assert_eq!(h.st.kiosk_order(&dir).unwrap_err(), left(&h.st).unwrap());
        assert!(!dir.exists());
        h.st.kiosk.as_mut().unwrap().choice.second = "Le".into();
        let a = h.st.kiosk_order(&dir).unwrap();
        let b = h.st.kiosk_order(&dir).unwrap();
        assert!(a.ends_with("Anna.embproj") && b.ends_with("Anna (2).embproj"));
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            4,
            "a project and a machine file each"
        );
        assert_eq!(emb_model::project::load(&a).unwrap().objects().len(), 1);
        // A monogram and back: no object stays. Its letters are its own.
        h.st.kiosk.as_mut().unwrap().choice.monogram = Some(0);
        h.st.apply_kiosk();
        assert!(h.st.doc.design().objects().is_empty(), "no initials yet");
        h.st.kiosk.as_mut().unwrap().choice.initials = "A nn X".into();
        h.st.apply_kiosk();
        assert!(left(&h.st).unwrap().ends_with("X"));
        h.st.kiosk.as_mut().unwrap().choice.initials = "Ann".into();
        h.st.apply_kiosk();
        assert_eq!(left(&h.st), None);
        // The style with one letter takes one.
        let single = monogram_templates()
            .iter()
            .position(|t| t.spec.style == emb_model::MonogramStyle::Single)
            .unwrap();
        assert_eq!(
            (initials_limit(single, 6), initials_limit(0, 6), initials_limit(0, 2)),
            (1, 3, 2)
        );
        let d = h.st.doc.design();
        assert_eq!((d.monograms.len(), text(&h.st).as_str()), (1, "Ann"));
        assert_eq!(d.objects().len(), 2, "the initials and the border");
        let satin = |st: &AppState| match &st.doc.design().objects()[0].kind {
            ObjectKind::Lettering(l) => l.satin.clone(),
            _ => panic!(),
        };
        let on_towel = satin(&h.st);
        h.st.kiosk.as_mut().unwrap().choice.product = ProductKind::Tote;
        h.st.apply_kiosk();
        assert_ne!(satin(&h.st), on_towel, "the stitches suit the product");
        h.st.kiosk.as_mut().unwrap().choice.monogram = None;
        h.st.apply_kiosk();
        let d = h.st.doc.design();
        assert_eq!((d.monograms.len(), d.objects().len()), (0, 1));
        std::fs::remove_dir_all(dir).ok();
    }

    /// Visitors see the fonts of the program and of its packages, not a font
    /// that the owner made, until the owner turns it on (P32, ADR 0347).
    #[test]
    fn the_owner_chooses_the_fonts() {
        let mut h = Harness::empty();
        let mut add = |family: &str| {
            h.st.fonts.entries.push(crate::lettering::FontEntry {
                font: FontRef::embroidery(family, ""),
                source: crate::lettering::FontSource::EmbFile("x.embfont".into()),
                tuned: false,
                fill: false,
                score: None,
            });
        };
        add("My System Font");
        add("Hebrew Sans");
        h.st.letter_font = FontRef::embroidery("My System Font", "");
        h.st.open_kiosk();
        let fonts = h.st.kiosk_fonts();
        assert!(fonts.len() > 100 && fonts.iter().any(|f| f == "Hebrew Sans"));
        assert!(!fonts.iter().any(|f| f == "My System Font"));
        assert_eq!(h.st.kiosk.as_ref().unwrap().choice.font.family, "Block Sans");
        // The choice of the owner; a font that is not there does not count.
        let config = |fonts: &[&str]| crate::kiosk_lock::KioskConfig {
            fonts: Some(fonts.iter().map(|f| f.to_string()).collect()),
            ..Default::default()
        };
        h.st.set_kiosk_config(config(&["My System Font", "Gone"]));
        assert_eq!(h.st.kiosk_fonts(), ["My System Font"]);
        h.st.set_kiosk_config(config(&["Gone"]));
        assert_eq!(h.st.kiosk_fonts(), fonts);
        // A file with no choice has the standard fonts.
        let old: crate::kiosk_lock::KioskConfig = serde_json::from_str("{\"banner\":\"Rose\"}").unwrap();
        assert_eq!(old.fonts, None);
    }

    /// An order that cannot sew is refused with a text for the visitor, which
    /// shows before the save too (the review of P32).
    #[test]
    fn an_order_that_cannot_sew_is_refused() {
        let dir = std::env::temp_dir().join(format!("emb-kiosk-refuse-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let mut h = Harness::empty();
        h.st.open_kiosk();
        for (text, height, why) in [
            ("😀", 20.0, "😀"),
            ("山田", 20.0, "山"),
            ("Мария", 20.0, "М"),
            ("Annaя", 20.0, "я"),
            (&"W".repeat(60), 80.0, "larger than the hoop"),
        ] {
            let c = &mut h.st.kiosk.as_mut().unwrap().choice;
            (c.text, c.height_mm) = (text.into(), height);
            let e = h.st.kiosk_order(&dir).unwrap_err();
            assert!(e.contains(why), "{text}: {e}");
            assert_eq!(h.st.kiosk_problem(), Some(e), "it shows before the save");
            assert!(!dir.exists(), "{text}");
        }
        let c = &mut h.st.kiosk.as_mut().unwrap().choice;
        (c.text, c.height_mm) = ("Anna".into(), 20.0);
        h.st.kiosk_order(&dir).unwrap();
        assert_eq!(h.st.kiosk_problem(), None);
        std::fs::remove_dir_all(dir).ok();
    }

    /// The name of a product has a translation of its own: "Cap" was the corner
    /// of a line in German and in Spanish.
    #[test]
    fn the_products_have_names_of_their_own() {
        for l in crate::i18n::languages() {
            let corners = ["Mitre", "Cap", "Lap"].map(|c| l.get(c));
            let mut seen = std::collections::HashSet::new();
            for p in ProductKind::ALL {
                let name = l.get(p.name());
                assert!(name.is_some() && seen.insert(name), "{}: {name:?}", l.code);
                assert!(l.code == "ja" || !corners.contains(&name), "{}: {name:?}", l.code);
            }
        }
    }

    /// The kiosk with an appliqué font and with a template that has pictures
    /// of fabrics (P29, P32): the order has the fabric and its stops.
    #[test]
    fn the_kiosk_with_letters_of_fabric() {
        use emb_model::{AppliquePiece, FabricFit, FabricPicture, StitchKind};
        let mut f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        f.family = "Fabric".into();
        f.special = Some(emb_letter::special::Special::Applique);
        let rect = |x: f64, w: f64, h: f64| {
            emb_geom::Path::rect(emb_geom::BBox::new(
                emb_geom::Point::new(x, -h),
                emb_geom::Point::new(x + w, 0.0),
            ))
        };
        f.letters.get_mut(&'A').unwrap().parts = vec![ObjectKind::Applique {
            pieces: vec![AppliquePiece::new(
                rect(0.0, 0.6 * f.cap_height_mm, f.cap_height_mm),
                Vec::new(),
            )],
            params: emb_model::AppliqueParams {
                frame_out: true,
                cut_line: Some(Default::default()),
                ..Default::default()
            },
        }];
        f.letters.get_mut(&'A').unwrap().fixed = false;
        f.letters.get_mut(&'A').unwrap().tuning.clear();
        let dir = std::env::temp_dir().join(format!("emb-kiosk-fabric-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fabric.embfont");
        std::fs::write(&path, f.to_json()).unwrap();
        let mut h = Harness::empty();
        let font = FontRef::embroidery("Fabric", "");
        h.st.fonts.entries.push(crate::lettering::FontEntry {
            font: font.clone(),
            source: crate::lettering::FontSource::EmbFile(path),
            tuned: false,
            fill: false,
            score: None,
        });
        h.st.set_kiosk_config(crate::kiosk_lock::KioskConfig {
            fonts: Some(vec!["Fabric".into()]),
            ..Default::default()
        });
        // A template with a picture behind the design and a piece with one.
        let mut d = Design::new("Quilt");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let id = d.add_fabric_picture(FabricPicture {
            id: 0,
            name: "dots".into(),
            data: std::sync::Arc::new(b"dots".to_vec()),
            pixels: (20, 10),
            width_mm: 80.0,
            color: Rgb(200, 100, 50),
        });
        d.set_background_picture(Some(id));
        let mut p = AppliquePiece::new(rect(-10.0, 20.0, 20.0), Vec::new());
        p.picture = Some(FabricFit::new(id));
        d.add_object(
            t,
            ObjectKind::Applique {
                pieces: vec![p],
                params: Default::default(),
            },
        );
        let template = dir.join("quilt.embproj");
        emb_model::template::save(&emb_model::template::from_design(&d, "Quilt", true), &template).unwrap();
        h.st.open_kiosk();
        h.st.kiosk_template(&template);
        let c = &mut h.st.kiosk.as_mut().unwrap().choice;
        (c.text, c.height_mm, c.font) = ("AA".into(), 40.0, font);
        let order = h.st.kiosk_order(&dir.join("orders")).unwrap();
        let d = emb_model::project::load(&order).unwrap();
        assert_eq!(emb_render::sheet::fabric_areas(&d).len(), 3);
        assert_eq!(d.fabric_pictures.len(), 1);
        assert!(d.background_fabric().is_none(), "the color of the product shows");
        let plan = h.st.plan_view().plan.clone();
        let count = |k: StitchKind| plan.stitches.records.iter().filter(|r| r.kind == k).count();
        assert_eq!(count(StitchKind::FrameOut), 2, "the stops of the letters");
        std::fs::remove_dir_all(dir).ok();
    }

    /// In a page, the font of the choice can be on its way: the design still
    /// has the letters of the visitor before, and no order may take them (the
    /// audit of P15).
    #[test]
    fn an_order_waits_for_its_font() {
        let dir = std::env::temp_dir().join(format!("emb-kiosk-coming-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let mut h = Harness::empty();
        h.st.open_kiosk();
        h.st.kiosk.as_mut().unwrap().choice.text = "Anna".into();
        h.st.apply_kiosk();
        let anton = FontRef::embroidery("Anton", "");
        h.st.fonts.coming = Some(anton.clone());
        let c = &mut h.st.kiosk.as_mut().unwrap().choice;
        (c.text, c.font) = ("Ben".into(), anton);
        let e = h.st.kiosk_order(&dir).unwrap_err();
        assert!(e.contains("Anton"), "{e}");
        assert!(!dir.exists(), "no files");
        // It is here now.
        h.st.fonts.coming = None;
        let order = h.st.kiosk_order(&dir).unwrap();
        let d = emb_model::project::load(&order).unwrap();
        let ObjectKind::Lettering(l) = &d.objects()[0].kind else {
            panic!("no text")
        };
        assert_eq!((l.text.as_str(), l.font.family.as_str()), ("Ben", "Anton"));
        std::fs::remove_dir_all(dir).ok();
    }

    /// "Saved as Anna" goes away with the first change (the review of P32).
    #[test]
    fn the_message_of_an_order_goes_with_a_change() {
        let mut h = Harness::empty();
        h.st.open_kiosk();
        h.st.kiosk.as_mut().unwrap().choice.text = "Anna".into();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let frame = |st: &mut AppState, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 1000.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| screen(ui, st));
            });
            out.textures_delta.clear();
            crate::test_util::reader_nodes(&out)
        };
        frame(&mut h.st, vec![]);
        h.st.kiosk.as_mut().unwrap().said = "Saved as Anna".into();
        let nodes = frame(&mut h.st, vec![]);
        assert_eq!(h.st.kiosk.as_ref().unwrap().said, "Saved as Anna");
        // Another product: a change.
        let at = |t: &str| {
            nodes
                .iter()
                .find(|(n, _)| n == t)
                .unwrap_or_else(|| panic!("{nodes:?}"))
                .1
                .center()
        };
        let pos = at(tr(ProductKind::Tote.name()));
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut h.st, vec![egui::Event::PointerMoved(pos), click(true)]);
        frame(&mut h.st, vec![click(false)]);
        let k = h.st.kiosk.as_ref().unwrap();
        assert_eq!((k.choice.product, k.said.as_str()), (ProductKind::Tote, ""));
    }

    /// A template that does not open is said; one with parameters opens with
    /// no window; and more choices make no more tabs (the review of P32).
    #[test]
    fn the_templates_of_the_kiosk() {
        let dir = std::env::temp_dir().join(format!("emb-kiosk-template-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.embproj");
        std::fs::write(&bad, "{").unwrap();
        let mut d = Design::new("Name tag");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        let f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        let mut l = emb_model::Lettering::new(
            "NAME",
            emb_letter::LetterSource::font_ref(&f),
            15.0,
            emb_geom::Point::ZERO,
        );
        emb_letter::relayout(&mut l, &f);
        d.add_object(t, ObjectKind::Lettering(Box::new(l)));
        let good = dir.join("good.embproj");
        emb_model::template::save(&emb_model::template::from_design(&d, "Name tag", true), &good).unwrap();
        let mut h = Harness::empty();
        h.st.open_kiosk();
        h.st.kiosk_template(&bad);
        let k = h.st.kiosk.as_ref().unwrap();
        assert!(k.said.starts_with("The template cannot be opened"), "{}", k.said);
        let tabs = h.st.tab_count();
        for _ in 0..4 {
            h.st.kiosk_template(&good);
            let k = h.st.kiosk.as_ref().unwrap();
            assert!(k.said.is_empty() && k.doc_id == h.st.doc_id);
            assert_eq!(h.st.tab_count(), tabs, "no more tabs");
        }
        assert_eq!(h.st.doc.design().objects().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A monogram font is for a monogram only: a name in it cannot be read
    /// (the review of P32).
    #[test]
    fn a_monogram_font_is_not_for_a_name() {
        let mut f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        f.family = "Round".into();
        f.special = Some(emb_letter::special::Special::Monogram);
        let dir = std::env::temp_dir().join(format!("emb-kiosk-mono-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("round.embfont");
        std::fs::write(&path, f.to_json()).unwrap();
        let mut h = Harness::empty();
        let font = FontRef::embroidery("Round", "");
        h.st.fonts.entries.push(crate::lettering::FontEntry {
            font: font.clone(),
            source: crate::lettering::FontSource::EmbFile(path),
            tuned: false,
            fill: false,
            score: None,
        });
        h.st.set_kiosk_config(crate::kiosk_lock::KioskConfig {
            fonts: Some(vec!["Round".into(), "Block Sans".into()]),
            ..Default::default()
        });
        assert!(h.st.fonts.get(&font).is_some());
        assert_eq!(h.st.kiosk_fonts_for(true).len(), 2);
        assert_eq!(h.st.kiosk_fonts_for(false), ["Block Sans"]);
        assert_eq!(h.st.kiosk_font(font, false).family, "Block Sans");
        std::fs::remove_dir_all(dir).ok();
    }

    /// The places of a product are in the language of the program.
    #[test]
    fn the_places_have_the_language_of_the_program() {
        let mut h = Harness::empty();
        h.st.open_kiosk();
        crate::i18n::set_language("de");
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut names = Vec::new();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| screen(ui, &mut h.st));
            });
            out.textures_delta.clear();
            names = crate::test_util::reader_nodes(&out);
        }
        crate::i18n::set_active(None);
        let has = |t: &str| names.iter().any(|(n, _)| n.starts_with(t));
        assert!(has("Auf dem Rand") && !has("On the border"), "{names:?}");
    }

    #[test]
    fn the_screen_draws() {
        let mut h = Harness::empty();
        h.st.open_kiosk();
        h.st.kiosk.as_mut().unwrap().choice.text = "Joshua".into();
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| screen(ui, &mut h.st));
            });
            out.textures_delta.clear();
        }
        assert_eq!(h.st.doc.design().objects().len(), 1);
    }

    /// A file that opens while the kiosk shows is not changed by it.
    #[test]
    fn the_kiosk_does_not_change_another_design() {
        let mut h = crate::test_util::Harness::empty();
        h.st.open_kiosk();
        // A file that opens in the blank tab of the kiosk.
        h.st.start_design(Design::new("Other"));
        let before = h.st.doc.state_id();
        h.st.kiosk.as_mut().unwrap().choice.text = "Anna".into();
        h.st.apply_kiosk();
        assert!(h.st.kiosk.is_none());
        assert_eq!(h.st.doc.state_id(), before);
    }
}
