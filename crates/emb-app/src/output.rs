//! Output (roadmap P3, Milestone 5).
//!
//! - **Output design** makes all files for production in one step: the
//!   machine files, the project file, the production worksheet and the
//!   approval sheet (PDF), the design picture (PNG) and the design
//!   properties (CSV). The output profile (in the user settings) says which.
//! - **Print preview** shows the worksheet and the approval sheet as they
//!   print, and saves them as PDF.
//! - **Batch output** does the same for many project and machine files.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, FontId, Mesh, Rect, Sense, Stroke, Vec2};
use emb_model::{Design, FabricCatalog, HoopCatalog, HoopSelection, MachineCatalog, StitchDesign, project};
use emb_render::page::{Op, Page, Paper};
use emb_render::sheet::{self, SheetData};
use serde::{Deserialize, Serialize};

use crate::a11y::Named;
use crate::app::AppState;
use crate::canvas::color32;
use crate::dock::FitScreen;
use crate::file::Notice;
use crate::i18n::tr;
use crate::output_files::{Claim, Made, Names, Naming};
use crate::output_names::output_name;
use crate::parts::Part;

/// The names of the template files for the cutter, and what goes in them.
fn template_files(
    t: &emb_model::bling::StoneTemplate,
    p: &OutputProfile,
    name: &str,
) -> Vec<(String, emb_model::bling::StoneTemplate)> {
    let path = std::path::PathBuf::from(format!("{name} template.svg"));
    emb_formats::stones::files(t, p.stone_files, &path)
        .into_iter()
        .map(|(p, t)| (p.to_string_lossy().into_owned(), t))
        .collect()
}

/// Which files Output design makes. A user setting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputProfile {
    /// Machine formats by extension. Empty: the default format of the machine.
    pub formats: Vec<String>,
    pub worksheet: bool,
    pub approval: bool,
    /// The colorway sheet and the color films (PDF, ADR 0272).
    pub colorway_sheet: bool,
    pub films: bool,
    /// The approval sheet has a page with the design on the product, if
    /// the design has a product (P16 Milestone 4).
    pub approval_product: bool,
    pub picture: bool,
    /// The design picture as SVG (lines in mm, for vector programs).
    pub picture_svg: bool,
    pub csv: bool,
    /// Thread color files (INF, EDR, COL) next to the machine files, for
    /// the formats with no colors (DST and others).
    pub color_files: bool,
    /// The barcode on the production worksheet (the order number, else the
    /// file name).
    pub barcode: emb_render::barcode::BarcodeKind,
    /// The file names start with the order number of the design, if it has
    /// one (P13 Milestone 2).
    pub order_in_names: bool,
    /// A text before the file names, and the running number (ADR 0275).
    pub name_prefix: String,
    pub name_number: crate::output_names::NameNumber,
    pub next_number: u32,
    pub number_digits: u8,
    pub paper: Paper,
    /// For a design with rhinestones: the template (SVG and PDF).
    pub stone_template: bool,
    /// The holes of a rhinestone template are this much larger than the
    /// stones, mm.
    pub stone_clearance_mm: f64,
    /// One template file, or a file for each color or kind of stone (P34,
    /// ADR 0364).
    pub stone_files: emb_model::bling::TemplateFiles,
    /// The work area of the cutter (width, height), and if it shows on the
    /// canvas.
    pub stone_area_mm: Option<[f64; 2]>,
    pub stone_area_shown: bool,
    /// For a design with appliqué: the pieces of fabric at full size, with
    /// their numbers also on the worksheet (ADR 0306).
    pub pattern_sheet: bool,
    /// The PNG design picture has the flat thread look (else the 3D look
    /// with the default light, on the texture of the fabric).
    pub flat_picture: bool,
    /// The dots for each inch of the PNG design picture (ADR 0130).
    pub picture_dpi: u32,
    /// The PNG design picture has no background (for a web shop).
    pub clear_picture: bool,
    /// The sew-out animation (GIF): the design as it sews.
    pub sewout_gif: bool,
}

impl Default for OutputProfile {
    fn default() -> Self {
        OutputProfile {
            formats: Vec::new(),
            worksheet: true,
            approval: false,
            colorway_sheet: false,
            films: false,
            approval_product: true,
            picture: true,
            picture_svg: false,
            csv: false,
            color_files: false,
            barcode: Default::default(),
            order_in_names: false,
            name_prefix: String::new(),
            name_number: Default::default(),
            next_number: 1,
            number_digits: 4,
            paper: Paper::Letter,
            stone_template: true,
            stone_clearance_mm: emb_model::bling::DEFAULT_CLEARANCE_MM,
            stone_files: Default::default(),
            stone_area_mm: None,
            stone_area_shown: false,
            pattern_sheet: false,
            flat_picture: false,
            picture_dpi: PICTURE_DPI[1],
            clear_picture: false,
            sewout_gif: false,
        }
    }
}

/// Who the files are for: the presets of the Output Design window (ADR
/// 0255).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Machine,
    Shop,
    Customer,
}

impl Preset {
    const ALL: [Preset; 3] = [Preset::Machine, Preset::Shop, Preset::Customer];

    /// The name and what the preset makes.
    fn texts(self) -> (&'static str, &'static str) {
        match self {
            Preset::Machine => (
                tr("For my machine"),
                tr("The machine files and the project file, nothing more."),
            ),
            Preset::Shop => (
                tr("For the shop"),
                tr("Also the production worksheet for the operator, and a picture of the design."),
            ),
            Preset::Customer => (
                tr("For the customer"),
                tr("Also the approval sheet with the product, and a picture of the design."),
            ),
        }
    }
}

impl OutputProfile {
    /// The profile with the files of `preset`. The machine formats, the
    /// paper and the look of the picture stay.
    pub fn with(&self, preset: Preset) -> OutputProfile {
        OutputProfile {
            worksheet: preset == Preset::Shop,
            approval: preset == Preset::Customer,
            colorway_sheet: false,
            films: false,
            approval_product: true,
            picture: preset != Preset::Machine,
            picture_svg: false,
            csv: false,
            color_files: false,
            sewout_gif: false,
            ..self.clone()
        }
    }

    /// The preset that the profile has; `None`: the user's own selection.
    pub fn preset(&self) -> Option<Preset> {
        // Each preset sets the same fields, so `with` changes nothing.
        Preset::ALL.into_iter().find(|p| self.with(*p) == *self)
    }

    /// The names of the files that Output makes with the machine formats
    /// `formats`, for one line of the window.
    /// `stones`: the design has rhinestones. A part gets no project file.
    fn summary(&self, formats: &[String], stones: bool, part: Part) -> String {
        let mut all: Vec<String> = formats.iter().map(|f| f.to_uppercase()).collect();
        let more = [
            (part == Part::All, tr("Project file")),
            (self.worksheet, tr("Production worksheet (PDF)")),
            (self.approval, tr("Approval sheet (PDF)")),
            (self.colorway_sheet, tr("Colorway sheet (PDF)")),
            (self.films, tr("Color films (PDF)")),
            (self.picture, tr("Design picture (PNG)")),
            (self.picture_svg, tr("Design picture (SVG)")),
            (self.sewout_gif, tr("Sew-out animation (GIF)")),
            (self.csv, tr("Design properties (CSV)")),
            (self.color_files, tr("Thread color files (INF, EDR, COL)")),
            (self.stone_template && stones, tr("Rhinestone template (SVG, PDF)")),
            (self.pattern_sheet, tr("Pattern sheet of the appliqué (PDF)")),
        ];
        all.extend(more.into_iter().filter(|(on, _)| *on).map(|(_, name)| name.to_string()));
        all.join(", ")
    }
}

/// The dots for each inch of the design picture that the Output window
/// offers (the second is the default: 10 pixels for each mm).
pub const PICTURE_DPI: [u32; 4] = [150, 254, 300, 600];

/// The look of the pictures of the approval sheet and of the PNG design
/// picture: the 3D look in the default light, on the fabric of the design.
pub(crate) fn sheet_look(design: &Design, fabrics: &FabricCatalog, flat: bool) -> emb_render::raster::Look {
    crate::viewtools::LookSettings {
        three_d: !flat,
        ..Default::default()
    }
    .picture_look(Some(emb_render::fabric::FabricLook::of(&fabrics.of(design), design)))
}

/// The records of each object of `plan`.
fn spans_of(plan: &emb_stitch::StitchPlan) -> impl Iterator<Item = (emb_model::ObjectId, std::ops::Range<usize>)> + '_ {
    plan.spans.iter().map(|s| (s.object, s.records.clone()))
}
/// Pixels per mm of the picture of the design on the product, on the
/// approval sheet (about 250 dpi on the page for one side).
const SHEET_PX_PER_MM: f64 = 2.5;

/// The page of the approval sheet with the design on its product, if the
/// design has a product.
fn product_page(
    design: &Design,
    plan: &emb_stitch::StitchPlan,
    machines: &MachineCatalog,
    data: &SheetData,
    paper: Paper,
) -> Option<Page> {
    let v = design.product.as_ref()?;
    let pictures = sheet_pictures(design, plan, machines, v);
    (!pictures.is_empty()).then(|| sheet::product_page(data, &pictures, paper))
}

/// The pictures of the product for the approval sheet, each with its caption.
/// The picture of the design on the approval sheet and the area that it
/// shows (`SheetData::picture`).
pub type SheetPicture = Option<(std::sync::Arc<emb_render::raster::Picture>, emb_geom::BBox)>;
pub type SheetPictures = Vec<(std::sync::Arc<emb_render::raster::Picture>, String)>;

/// The pictures of the design on its product `v` for the approval sheet,
/// each with its caption (the product and the side).
fn sheet_pictures(
    design: &Design,
    plan: &emb_stitch::StitchPlan,
    machines: &MachineCatalog,
    v: &emb_model::ProductView,
) -> SheetPictures {
    crate::product::pictures_of_design(design, plan, machines, &Default::default(), SHEET_PX_PER_MM)
        .into_iter()
        .map(|(side, pic)| {
            let caption = if v.picture.is_some() {
                tr("My picture").to_string()
            } else {
                tr(v.kind.on(side).name()).to_string()
            };
            (std::sync::Arc::new(pic), caption)
        })
        .collect()
}

/// The open Output design dialog.
#[derive(Debug, Clone)]
pub struct OutputDialog {
    pub folder: PathBuf,
    pub name: String,
    /// The user permits the output to replace the project of another design
    /// that has this name in the folder.
    pub replace: bool,
    /// What goes into the files (P28 Milestone 5).
    pub part: Part,
    /// The name of a new saved profile, as the user types it.
    pub new_profile: String,
}

/// The sheets of the print preview.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SheetKind {
    #[default]
    Worksheet,
    Approval,
    Colorways,
    Films,
}

impl SheetKind {
    /// The name, and the word in the file name.
    fn texts(self) -> (&'static str, &'static str) {
        match self {
            SheetKind::Worksheet => (tr("Production worksheet"), "worksheet"),
            SheetKind::Approval => (tr("Approval sheet"), "approval"),
            SheetKind::Colorways => (tr("Colorway sheet"), "colorways"),
            SheetKind::Films => (tr("Color films"), "films"),
        }
    }
}

/// The open print preview.
#[derive(Debug, Clone, Default)]
pub struct Preview {
    pub kind: SheetKind,
    pub page: usize,
}

/// The colorway sheet after the pages of the worksheet or the approval
/// sheet, if the report settings say so and the design has more than one
/// colorway to print.
fn add_colorways(pages: &mut Vec<Page>, data: &SheetData, design: &Design, stitches: &StitchDesign, paper: Paper) {
    use emb_render::color_sheets;
    if data.report.settings.all_colorways && color_sheets::colorways_on_sheets(design) > 1 {
        let mut data = data.clone();
        // The company is on the first page of the sheet.
        data.report = Default::default();
        pages.extend(color_sheets::colorways(&data, design, stitches, paper));
    }
}

/// Today as `YYYY-MM-DD` (local time).
pub(crate) fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Now as `YYYYMMDDhhmmss` (local time), for the JEF header.
pub fn local_stamp() -> String {
    chrono::Local::now().format("%Y%m%d%H%M%S").to_string()
}

/// The sheet data of a design and its stitches.
/// The preset lists that the sheets take names from.
#[derive(Clone, Copy)]
pub struct Catalogs<'a> {
    pub machines: &'a MachineCatalog,
    pub hoops: &'a HoopCatalog,
    pub fabrics: &'a FabricCatalog,
    pub sew_times: &'a std::collections::BTreeMap<String, emb_model::SewTimes>,
    /// The user's trims of DST and TAP files, by machine id.
    pub trims: &'a std::collections::BTreeMap<String, crate::setup::TrimSettings>,
    /// The needles of each multi-needle machine, by machine id (ADR 0063).
    pub needles: &'a std::collections::BTreeMap<String, emb_model::NeedleSetup>,
    /// The price lists and the currency, for the price on the approval
    /// sheet (ADR 0064).
    pub price_lists: &'a [emb_model::quote::PriceList],
    pub currency: &'a str,
    /// The thread stock and the default spool length, for the threads to
    /// buy on the worksheet (ADR 0066).
    pub stock: &'a emb_model::stock::ThreadStock,
    /// The parts of the bobbin thread (ADR 0278).
    pub bobbin: &'a emb_model::thread_use::BobbinShares,
    pub spool_m: f64,
    /// The report settings and the logo (ADR 0271).
    pub report: &'a emb_render::report::ReportSettings,
    pub logo: &'a crate::report_window::Logo,
    /// The warnings that are off, for the notes of a job (ADR 0312).
    pub quiet: &'a crate::canvas_options::Quiet,
}

impl Catalogs<'_> {
    /// The fabric and the part of the bobbin thread of `design`, for the
    /// thread that it uses.
    pub fn sewing(&self, design: &Design) -> emb_model::thread_use::Sewing {
        emb_model::thread_use::Sewing {
            thickness_mm: self.fabrics.of(design).thickness_mm,
            bobbin_share: self.bobbin.of(design.fabric.as_deref(), design.machine.as_deref()),
        }
    }

    /// The report settings with the logo.
    pub fn report(&self) -> emb_render::report::Report {
        crate::report_window::report(self.report, self.logo)
    }

    /// The needle plan of `design` with the stitches `s` on its machine, or
    /// `None` for a machine with one needle (ADR 0063).
    pub fn needle_plan(&self, design: &Design, s: &StitchDesign) -> Option<emb_model::NeedlePlan> {
        let id = design.machine.as_deref()?;
        let m = self.machines.get(id)?;
        emb_model::needles::plan_for(design, s, m, self.needles.get(id))
    }

    /// The price list of the order of `design`: the list of its name, else
    /// the first list.
    pub fn price_list(&self, design: &Design) -> Option<&emb_model::quote::PriceList> {
        let name = design.order.as_ref().map(|o| o.price_list.as_str()).unwrap_or("");
        self.price_lists
            .iter()
            .find(|l| !name.is_empty() && l.name == name)
            .or(self.price_lists.first())
    }

    /// The price of the order of `design` as text, if it has an order and
    /// the price list has prices.
    pub fn order_price(&self, design: &Design, s: &StitchDesign) -> Option<String> {
        let order = design.order.as_ref()?;
        let list = self.price_list(design).filter(|l| l.is_set())?;
        let q = emb_model::quote::quote(list, emb_model::quote::Piece::of(s), &order.quote_order());
        Some(q.summary(self.currency))
    }
}

/// A copy of the preset lists, for a job that runs in the background.
#[derive(Clone)]
pub struct OwnedCatalogs {
    pub machines: MachineCatalog,
    pub hoops: HoopCatalog,
    pub fabrics: FabricCatalog,
    pub sew_times: std::collections::BTreeMap<String, emb_model::SewTimes>,
    pub trims: std::collections::BTreeMap<String, crate::setup::TrimSettings>,
    pub needles: std::collections::BTreeMap<String, emb_model::NeedleSetup>,
    pub price_lists: Vec<emb_model::quote::PriceList>,
    pub currency: String,
    pub stock: emb_model::stock::ThreadStock,
    pub bobbin: emb_model::thread_use::BobbinShares,
    pub spool_m: f64,
    pub report: emb_render::report::ReportSettings,
    pub logo: crate::report_window::Logo,
    pub quiet: crate::canvas_options::Quiet,
}

impl OwnedCatalogs {
    pub fn view(&self) -> Catalogs<'_> {
        Catalogs {
            machines: &self.machines,
            hoops: &self.hoops,
            fabrics: &self.fabrics,
            sew_times: &self.sew_times,
            trims: &self.trims,
            needles: &self.needles,
            price_lists: &self.price_lists,
            currency: &self.currency,
            stock: &self.stock,
            bobbin: &self.bobbin,
            spool_m: self.spool_m,
            report: &self.report,
            logo: &self.logo,
            quiet: &self.quiet,
        }
    }
}

/// Batch output: the files of the profile for each file in `paths`
/// (project or machine files) in `folder`. A machine file gets the machine
/// `machine`. Returns a line for each file (`Err` if its files are not
/// written).
///
/// Two inputs with one name get different names. A file of another design
/// that is in the folder stays, and also the input itself: the output gets
/// the name `rose (2)` then (the review of 2026-12-21 and the audit of P28).
pub fn batch_files(
    paths: &[PathBuf],
    folder: &Path,
    profile: &OutputProfile,
    c: Catalogs,
    machine: Option<&str>,
    ledger: &crate::output_files::Ledger,
) -> (Vec<Result<String, String>>, Vec<PathBuf>) {
    let mut written = Vec::new();
    let mut lines = Vec::new();
    let first = profile.next_number;
    if let Err(e) = emb_geom::fs::create_dir_all(folder) {
        let e = format!("{}: {e}", folder.display());
        return (paths.iter().map(|_| Err(e.clone())).collect(), written);
    }
    for (k, p) in paths.iter().enumerate() {
        // Each design has its own running number.
        let profile = &OutputProfile {
            next_number: first.saturating_add(u32::try_from(k).unwrap_or(u32::MAX)),
            ..profile.clone()
        };
        let name = p
            .file_stem()
            .map_or("design".into(), |s| s.to_string_lossy().into_owned());
        let design = match crate::file::machine_ext(p) {
            Some(_) => emb_library::read_machine_file(p).map(|s| {
                let mut d = emb_model::design_from_stitches(&s, &name);
                d.machine = machine.map(str::to_string);
                d
            }),
            None => emb_library::zip::load_project(p),
        };
        let result = design.and_then(|d| {
            let opts = d
                .machine
                .as_deref()
                .and_then(|m| c.machines.get(m))
                .map(emb_stitch::PlanOptions::for_machine)
                .unwrap_or_default()
                .with_hoop(&d, c.hoops);
            let plan = emb_stitch::build_plan(&d, &opts, &mut emb_stitch::StitchCache::default());
            let mut names = Names::new(&d, profile, folder, &name, Naming::Batch);
            // The project of the same design is there (a second run, or the
            // input is in the folder): it is no other design.
            let proj = folder.join(format!("{}.{}", names.now(), project::FILE_EXTENSION));
            let same = proj == *p || emb_geom::fs::read_to_string(&proj).is_ok_and(|t| t == project::to_string(&d));
            let claim = Claim {
                ledger: ledger.clone(),
                owner: crate::output_files::Owner {
                    names: vec![crate::output_files::key(p)],
                    part: String::new(),
                },
                replace: Vec::new(),
                project: same.then_some(proj),
            };
            let files = names
                .write(
                    &claim,
                    |n| planned_files(&d, c.machines, profile, n, true),
                    |n| make_files(&d, &plan, c, profile, folder, n, Project::Write),
                )
                .map_err(crate::output_files::NotPut::text)?;
            Ok((files, job_notes(&d, &c, profile)))
        });
        let line = match result {
            Ok((files, notes)) => {
                written.extend(files.iter().cloned());
                let line = crate::i18n::fill("{}: {} files", &[&p.display(), &files.len()]);
                Ok(std::iter::once(line).chain(notes).collect::<Vec<_>>().join("\n"))
            }
            Err(e) => Err(crate::i18n::fill("{}: not written: {}", &[&p.display(), &e])),
        };
        lines.push(line);
    }
    (lines, written)
}

impl AppState {
    /// A copy of the preset lists for a background job.
    pub fn owned_catalogs(&self) -> OwnedCatalogs {
        OwnedCatalogs {
            machines: self.machines.clone(),
            hoops: self.hoops.clone(),
            fabrics: self.fabrics.clone(),
            sew_times: self.settings.sew_times.clone(),
            trims: self.settings.trims.clone(),
            needles: self.settings.needles.clone(),
            price_lists: self.settings.price_lists.clone(),
            currency: self.settings.thread_prices.currency.clone(),
            stock: self.settings.thread_stock.clone(),
            bobbin: self.settings.bobbin_shares.clone(),
            spool_m: self.settings.thread_prices.spool_m,
            report: self.settings.report.clone(),
            logo: self.report_logo.clone(),
            quiet: self.settings.quiet_checks.clone(),
        }
    }

    pub fn catalogs(&self) -> Catalogs<'_> {
        Catalogs {
            machines: &self.machines,
            hoops: &self.hoops,
            fabrics: &self.fabrics,
            sew_times: &self.settings.sew_times,
            trims: &self.settings.trims,
            needles: &self.settings.needles,
            price_lists: &self.settings.price_lists,
            currency: &self.settings.thread_prices.currency,
            stock: &self.settings.thread_stock,
            bobbin: &self.settings.bobbin_shares,
            spool_m: self.settings.thread_prices.spool_m,
            report: &self.settings.report,
            logo: &self.report_logo,
            quiet: &self.settings.quiet_checks,
        }
    }
}

pub fn sheet_data(design: &Design, stitches: &StitchDesign, c: Catalogs, files: Vec<String>) -> SheetData {
    let (machines, hoops, fabrics) = (c.machines, c.hoops, c.fabrics);
    let mut d = SheetData::from_stitches(&design.name, stitches);
    if let Some(plan) = c.needle_plan(design, stitches) {
        d.set_needles(&plan);
    }
    let machine = design.machine.as_deref().and_then(|m| machines.get(m));
    d.machine = machine.map(|m| m.name.clone());
    d.minutes = machine.map(|m| {
        c.sew_times
            .get(&m.id)
            .copied()
            .unwrap_or_else(|| m.sew_times())
            .minutes(d.stitches, d.colors.len().saturating_sub(1), d.trims, d.stops)
    });
    d.hoop = match &design.hoop.selection {
        HoopSelection::Preset { id } => Some(hoops.get(id).map_or(id.clone(), |h| h.name.clone())),
        HoopSelection::OpenField => None,
    };
    d.hoop_layout = match &design.hoop.selection {
        HoopSelection::Preset { id } => hoops
            .get(id)
            .and_then(|h| emb_render::sheet::HoopLayout::new(h, design, stitches)),
        HoopSelection::OpenField => None,
    };
    d.colorway = (design.colorways.len() > 1)
        .then(|| design.colorway_name().map(str::to_string))
        .flatten();
    d.set_thread_use(stitches, c.sewing(design));
    if let Some(f) = design.fabric.as_deref().and_then(|id| fabrics.get(id)) {
        d.fabric = Some(f.name.clone());
        d.backing = Some(f.backing.clone());
        d.topping = f.topping_for(design).map(str::to_string);
    }
    d.set_not_thread(design);
    // A cord over the cut of two hoopings is a piece in each of them.
    if design.hooping.is_some() && !d.cords.is_empty() {
        d.set_cords_of_hoopings(&design.hoopings_of(hoops).unwrap_or_default());
    }
    d.notes = design.notes.clone();
    d.order = design.order.clone();
    d.status = design.status;
    d.tags = design.tags.clone();
    d.price = c.order_price(design, stitches);
    if !c.stock.is_empty() {
        let quantity = design.order.as_ref().map_or(1, |o| o.total_quantity());
        d.to_buy = emb_model::stock::threads_to_buy(c.stock, stitches, c.sewing(design), quantity, c.spool_m)
            .iter()
            .map(|b| {
                crate::i18n::fill(
                    "{}: {} spools, {}",
                    &[&b.thread_text(), &b.spools, &tr(b.reason.label())],
                )
            })
            .collect();
    }
    d.report = c.report();
    d.date = today();
    d.set_background(design);
    d.files = files;
    d
}

/// The machine formats to write: the profile's, or the machine default.
pub fn formats(profile: &OutputProfile, design: &Design, machines: &MachineCatalog) -> Vec<String> {
    let mut f: Vec<String> = profile
        .formats
        .iter()
        .filter(|e| emb_formats::WRITE_EXTENSIONS.contains(&e.as_str()))
        .cloned()
        .collect();
    if f.is_empty() {
        let default = design
            .machine
            .as_deref()
            .and_then(|m| machines.get(m))
            .map(|m| m.default_format.clone())
            .filter(|e| emb_formats::WRITE_EXTENSIONS.contains(&e.as_str()))
            .unwrap_or_else(|| "dst".into());
        f.push(default);
    }
    f
}

/// What [`write_files`] does with the project file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Project<'a> {
    /// Writes `name.embproj` beside the other files.
    Write,
    /// The project file is there already.
    At(&'a Path),
    /// Writes no project file.
    Leave,
}

/// The warnings of the hoopings of `design`, and what its files do not have
/// of it, for the list of a job.
fn job_notes(design: &Design, c: &Catalogs, profile: &OutputProfile) -> Vec<String> {
    let outs = design.hoopings_of(c.hoops).unwrap_or_default();
    outs.into_iter()
        .flat_map(|h| h.warnings)
        .chain(crate::export::format_notes(
            design,
            c.machines,
            formats(profile, design, c.machines),
            c.quiet,
        ))
        .chain(crate::export::knife_notes(design, c))
        .collect()
}

/// The names of the files that [`make_files`] makes with the name `name`,
/// as far as the design tells without its stitches: some of them are not
/// made then. `project`: with the project file.
pub fn planned_files(
    design: &Design,
    machines: &MachineCatalog,
    p: &OutputProfile,
    name: &str,
    project: bool,
) -> Vec<String> {
    let mut out = Vec::new();
    let hoopings = design.hooping.as_ref().map_or(0, |l| l.hoopings.len());
    for ext in formats(p, design, machines) {
        if hoopings == 0 {
            out.push(format!("{name}.{ext}"));
        }
        out.extend((1..=hoopings).map(|k| format!("{name}_{k}.{ext}")));
    }
    if p.color_files {
        out.extend(emb_formats::colors::EXTENSIONS.iter().map(|e| format!("{name}.{e}")));
    }
    let template = (design.stone_template(p.stone_clearance_mm)).filter(|_| p.stone_template);
    let stones = template.is_some();
    if let Some(t) = &template {
        out.extend(template_files(t, p, name).into_iter().map(|(n, _)| n));
    }
    let pattern = p.pattern_sheet && !emb_render::pattern_sheet::pieces(design).is_empty();
    for (on, end) in [
        (project, ".embproj"),
        (stones, " template.pdf"),
        (pattern, " pattern.pdf"),
        (p.worksheet, " worksheet.pdf"),
        (p.approval, " approval.pdf"),
        (p.colorway_sheet, " colorways.pdf"),
        (p.films, " films.pdf"),
        (p.picture, ".png"),
        (p.sewout_gif, " sew-out.gif"),
        (p.picture_svg, ".svg"),
        (p.csv, ".csv"),
    ] {
        if on {
            out.push(format!("{name}{end}"));
        }
    }
    out
}

/// Makes and writes the files of the profile, with no look at the files
/// that are there.
#[cfg(test)]
pub fn write_files(
    design: &Design,
    plan: &emb_stitch::StitchPlan,
    c: Catalogs,
    profile: &OutputProfile,
    folder: &Path,
    name: &str,
    keep: Project,
) -> Result<Vec<PathBuf>, String> {
    emb_geom::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let name = output_name(design, profile, name);
    let made = make_files(design, plan, c, profile, folder, &name, keep)?;
    let claim = Claim {
        replace: made.iter().map(|(p, _)| p.clone()).collect(),
        ..Claim::default()
    };
    crate::output_files::put_files(made, &claim).map_err(crate::output_files::NotPut::text)
}

/// Makes the files of the profile for one design in `folder` as `name.*`
/// (the full name, with the prefix and the number), and the project file as
/// `keep` says. A design in hoopings has a machine file for each of them,
/// `name_1.*`, `name_2.*`, …; the sheets and the pictures are of all of the
/// design. It writes nothing: [`crate::output_files::put_files`] does.
pub fn make_files(
    design: &Design,
    plan: &emb_stitch::StitchPlan,
    c: Catalogs,
    profile: &OutputProfile,
    folder: &Path,
    name: &str,
    keep: Project,
) -> Result<Made, String> {
    let stitches = &plan.stitches;
    let mut written: Made = Vec::new();
    let date = local_stamp();
    let add = |path: PathBuf, bytes: Vec<u8>, written: &mut Made| written.push((path, Some(bytes)));
    // A design of rhinestones only has no machine file.
    let sews = stitches.stitch_count() > 0;
    let machine = design
        .machine
        .as_deref()
        .and_then(|id| c.machines.get(id))
        .map(|m| crate::setup::machine_with(m, c.trims));
    // The machine files: of the design, or of each hooping of its layout.
    let hoopings: Vec<(String, Design, StitchDesign)> = design
        .hoopings_of(c.hoops)?
        .into_iter()
        .enumerate()
        .map(|(k, h)| {
            let opts = design.machine.as_deref().and_then(|id| c.machines.get(id));
            let opts = opts.map(emb_stitch::PlanOptions::for_machine).unwrap_or_default();
            let opts = opts.with_hoop(&h.design, c.hoops);
            let plan = emb_stitch::build_plan(&h.design, &opts, &mut Default::default());
            (format!("{name}_{}", k + 1), h.design, plan.stitches)
        })
        .collect();
    let mut machine_files: Vec<(&str, &Design, &StitchDesign)> =
        hoopings.iter().map(|(name, d, s)| (name.as_str(), d, s)).collect();
    if machine_files.is_empty() {
        machine_files.push((name, design, stitches));
    }
    for (name, d, s) in machine_files.into_iter().filter(|(_, _, s)| s.stitch_count() > 0) {
        let needles = c.needle_plan(d, s);
        for ext in formats(profile, design, c.machines) {
            let bytes = emb_formats::write_machine_with(&ext, s, name, &date, machine.as_ref(), needles.as_ref())
                .ok_or_else(|| crate::export::not_written(&ext, s, machine.as_ref()))?;
            add(folder.join(format!("{name}.{ext}")), bytes, &mut written);
        }
    }
    if profile.color_files && sews {
        let threads = emb_formats::colors::threads_of(stitches, &formats(profile, design, c.machines));
        for ext in emb_formats::colors::EXTENSIONS {
            if let Some(bytes) = emb_formats::colors::write(ext, &threads) {
                add(folder.join(format!("{name}.{ext}")), bytes, &mut written);
            }
        }
    }
    match keep {
        Project::Write => {
            let proj = folder.join(format!("{name}.{}", project::FILE_EXTENSION));
            let text = project::checked_string(design).map_err(|e| e.to_string())?;
            add(proj, text.into_bytes(), &mut written);
        }
        Project::At(proj) => written.push((proj.to_path_buf(), None)),
        Project::Leave => {}
    }
    if profile.stone_template
        && let Some(t) = design.stone_template(profile.stone_clearance_mm)
    {
        for (file, part) in template_files(&t, profile, name) {
            let svg = emb_formats::stones::svg(&part);
            add(folder.join(file), svg.into_bytes(), &mut written);
        }
        let spec = emb_render::stone_sheet::StoneSheetSpec {
            name: crate::file::shown_name(&design.name),
            paper: profile.paper,
            clearance_mm: profile.stone_clearance_mm,
        };
        let mut pages = emb_render::stone_sheet::pages(&t, &spec);
        c.report().stamp(&mut pages);
        let pdf = emb_render::pdf::write(&pages, &design.name);
        add(folder.join(format!("{name} template.pdf")), pdf, &mut written);
    }

    let mut fabric_pieces = Vec::new();
    if profile.pattern_sheet {
        fabric_pieces = emb_render::pattern_sheet::pieces(design);
        let shown = crate::file::shown_name(&design.name);
        let (mut pages, _) = emb_render::pattern_sheet::pattern_sheets(&fabric_pieces, &shown, profile.paper);
        if !pages.is_empty() {
            c.report().stamp(&mut pages);
            let pdf = emb_render::pdf::write(&pages, &design.name);
            add(folder.join(format!("{name} pattern.pdf")), pdf, &mut written);
        }
    }

    let files: Vec<String> = written
        .iter()
        .filter_map(|(p, _)| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let mut data = sheet_data(design, stitches, c, files);
    data.stop_notes = plan.stop_notes(design);
    data.fabric_pieces = fabric_pieces;
    data.process_steps = sheet::process_steps(design, name);
    data.barcode = (profile.barcode != emb_render::barcode::BarcodeKind::None)
        .then(|| (profile.barcode, data.report.barcode_text(&data, name)));
    if profile.worksheet {
        let mut pages = sheet::production(&data, profile.paper);
        add_colorways(&mut pages, &data, design, stitches, profile.paper);
        let pdf = emb_render::pdf::write(&pages, &design.name);
        add(folder.join(format!("{name} worksheet.pdf")), pdf, &mut written);
    }
    let ground = Some(emb_render::fabric::Ground::of(&c.fabrics.of(design), design));
    if profile.approval {
        // The picture of the design with the surface of the 3D look (ADR 0130).
        let e = emb_render::picture::Embroidery::of_design(design, stitches, spans_of(plan), ground.clone());
        data.set_picture(&e, &sheet_look(design, c.fabrics, false));
        let mut pages = sheet::approval(&data, profile.paper);
        if profile.approval_product
            && let Some(page) = product_page(design, plan, c.machines, &data, profile.paper)
        {
            pages.push(page);
        }
        add_colorways(&mut pages, &data, design, stitches, profile.paper);
        let pdf = emb_render::pdf::write(&pages, &design.name);
        add(folder.join(format!("{name} approval.pdf")), pdf, &mut written);
    }
    if profile.colorway_sheet {
        let pages = emb_render::color_sheets::colorways(&data, design, stitches, profile.paper);
        let pdf = emb_render::pdf::write(&pages, &design.name);
        add(folder.join(format!("{name} colorways.pdf")), pdf, &mut written);
    }
    if profile.films {
        let pages = emb_render::color_sheets::films(&data, design, stitches, profile.paper);
        let pdf = emb_render::pdf::write(&pages, &design.name);
        add(folder.join(format!("{name} films.pdf")), pdf, &mut written);
    }
    if profile.picture {
        let pic = emb_render::picture::design_picture(
            design,
            stitches,
            spans_of(plan),
            ground.clone(),
            f64::from(profile.picture_dpi.clamp(72, 600)) / 25.4,
            2.0,
            design.background.filter(|_| !profile.clear_picture),
            &sheet_look(design, c.fabrics, profile.flat_picture),
        );
        add(folder.join(format!("{name}.png")), pic.png(), &mut written);
    }
    if profile.sewout_gif && sews {
        let gif = emb_render::picture::sewout_gif(
            design,
            stitches,
            spans_of(plan),
            ground,
            &sheet_look(design, c.fabrics, false),
        )?;
        add(folder.join(format!("{name} sew-out.gif")), gif, &mut written);
    }
    if profile.picture_svg {
        let svg = emb_render::svg::picture(
            &data.segments,
            &sheet::picture_areas(design),
            0.4,
            2.0,
            design.background,
        );
        add(folder.join(format!("{name}.svg")), svg.into_bytes(), &mut written);
    }
    if profile.csv {
        let csv = sheet::csv_file(&[sheet::csv_row(&data)]);
        add(folder.join(format!("{name}.csv")), csv.into_bytes(), &mut written);
    }
    Ok(written)
}

impl AppState {
    /// The sheet data of the current design.
    pub fn current_sheet_data(&mut self) -> SheetData {
        let plan = self.plan_view().plan.clone();
        let files = self
            .file_path
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        let mut data = sheet_data(self.doc.design(), &plan.stitches, self.catalogs(), files);
        data.stop_notes = plan.stop_notes(self.doc.design());
        if self.settings.output.pattern_sheet {
            data.fabric_pieces = emb_render::pattern_sheet::pieces(self.doc.design());
        }
        let kind = self.settings.output.barcode;
        let name = self
            .file_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(|| self.doc.design().name.clone(), |s| s.to_string_lossy().into_owned());
        data.barcode =
            (kind != emb_render::barcode::BarcodeKind::None).then(|| (kind, data.report.barcode_text(&data, &name)));
        data
    }

    /// The text of the barcode of the open design with the settings `r`.
    pub fn barcode_sample(&self, r: &emb_render::report::ReportSettings) -> String {
        let d = self.doc.design();
        let name = self
            .file_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(|| d.name.clone(), |s| s.to_string_lossy().into_owned());
        let data = SheetData {
            name: d.name.clone(),
            order: d.order.clone(),
            colorway: (d.colorways.len() > 1)
                .then(|| d.colorway_name().map(str::to_string))
                .flatten(),
            ..SheetData::default()
        };
        crate::report_window::report(r, &None).barcode_text(&data, &name)
    }

    #[cfg(test)]
    pub fn preview_pages_for_test(&mut self, kind: SheetKind) -> Vec<Page> {
        self.make_preview_pages(kind)
    }

    /// Asks for a file name and writes the design picture as SVG.
    pub fn export_svg_dialog(&mut self) {
        let name = self
            .file_path
            .as_deref()
            .and_then(Path::file_stem)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.doc.design().name.clone());
        let Some(path) = crate::dialog::FileDialog::new()
            .set_title(tr("Export design picture (SVG)"))
            .add_filter(tr("SVG picture"), &["svg"])
            .set_directory(self.dialog_dir())
            .set_file_name(format!("{name}.svg"))
            .save_file()
        else {
            return;
        };
        let path = crate::file::with_ext(&path, "svg");
        self.message = match emb_geom::file::write(&path, self.design_svg()) {
            Ok(()) => format!("Exported {}", path.display()),
            Err(e) => format!("{}: {e}", path.display()),
        };
    }

    /// Asks for a file name and writes the design as an SVG file of
    /// Ink/Stitch (ADR 0136).
    pub fn export_inkstitch_dialog(&mut self) {
        let name = self
            .file_path
            .as_deref()
            .and_then(Path::file_stem)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.doc.design().name.clone());
        let Some(path) = crate::dialog::FileDialog::new()
            .set_title(tr("Export for Ink/Stitch"))
            .add_filter(tr("Ink/Stitch design (SVG)"), &["svg"])
            .set_directory(self.dialog_dir())
            .set_file_name(format!("{name}.svg"))
            .save_file()
        else {
            return;
        };
        self.export_inkstitch_to(&crate::file::with_ext(&path, "svg"));
    }

    /// Writes the design as an SVG file of Ink/Stitch at `path`; the things
    /// that the file does not have show in a notice.
    pub fn export_inkstitch_to(&mut self, path: &Path) {
        let written = emb_formats::inkstitch::write::write_inkstitch(
            self.doc.design(),
            &emb_stitch::object::underlay_layers,
            &emb_stitch::object::sewn_parts,
        );
        match emb_geom::file::write(path, written.svg) {
            Ok(()) => {
                self.message = crate::i18n::fill("Written for Ink/Stitch: {}", &[&(path.display())]);
                if !written.warnings.is_empty() {
                    self.notice = Some(crate::file::Notice {
                        title: "Written with notes".into(),
                        lines: written.warnings,
                    });
                }
            }
            Err(e) => {
                self.notice = Some(crate::file::Notice {
                    title: "Cannot write file".into(),
                    lines: vec![path.display().to_string(), e.to_string()],
                })
            }
        }
    }

    /// The design picture as SVG text.
    pub fn design_svg(&mut self) -> String {
        let data = self.current_sheet_data();
        emb_render::svg::picture(
            &data.segments,
            &sheet::picture_areas(self.doc.design()),
            0.4,
            2.0,
            self.doc.design().background,
        )
    }

    pub fn open_output_dialog(&mut self) {
        // The folder of the profile, if it is there.
        let folder = self
            .chosen_profile()
            .and_then(|p| p.folder.clone())
            .filter(|f| emb_geom::fs::is_dir(f))
            .unwrap_or_else(|| self.dialog_dir());
        let folder = crate::dialog::output_folder(&folder);
        let name = self
            .file_path
            .as_deref()
            .and_then(Path::file_stem)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.doc.design().name.clone());
        self.output = Some(OutputDialog {
            folder,
            name,
            replace: false,
            part: Part::All,
            new_profile: String::new(),
        });
    }

    /// Output Design of a part of the design, with no project file: the
    /// project has the whole design (ADR 0276).
    pub fn queue_output_part(&mut self, folder: &Path, name: &str, part: Part) -> Result<(), String> {
        let made = self.design_part(part);
        let report = self.output_report(part);
        let stones_only = report.stitches == 0 && !made.0.stones().is_empty();
        if let Some(e) = report
            .errors
            .iter()
            .find(|e| !(stones_only && e.text == crate::export::NO_STITCHES))
        {
            return Err(e.text.clone());
        }
        let folder = &crate::dialog::output_folder(folder);
        emb_geom::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        self.keep_output_folder(folder);
        let profile = self.take_output_numbers(folder, 1);
        let catalogs = self.owned_catalogs();
        let (f, n) = (folder.to_path_buf(), part.file_name(name));
        let claim = self.output_claim(folder, &n, self.part_key(part));
        let work: crate::jobs::Work = Box::new(move || {
            let c = catalogs.view();
            let files = Names::new(&made.0, &profile, &f, &n, Naming::Number)
                .write(
                    &claim,
                    |n| planned_files(&made.0, c.machines, &profile, n, false),
                    |n| make_files(&made.0, &made.1, c, &profile, &f, n, Project::Leave),
                )
                .map_err(crate::output_files::NotPut::text)?;
            Ok(crate::jobs::JobOutput {
                message: crate::i18n::fill("Output: {} files in {}", &[&files.len(), &f.display()]),
                files,
                lines: job_notes(&made.0, &c, &profile),
                ..Default::default()
            })
        });
        self.queue_job(
            "Output Design",
            &part.file_name(name),
            Some(folder.to_path_buf()),
            None,
            work,
        );
        Ok(())
    }

    /// The checks of Output Design. A design in hoopings can be larger than
    /// the hoop: each file has its own place in it, so only a design with no
    /// stitches is an error then (as for Send by Email).
    pub fn output_report(&mut self, part: Part) -> crate::export::Report {
        let mut r = if part == Part::All {
            self.export_report()
        } else {
            let made = self.design_part(part);
            self.report_of(&made.0, &made.1)
        };
        let layout = self.doc.design().hooping.as_ref().filter(|l| !l.hoopings.is_empty());
        if layout.is_some_and(|l| self.hoops.get(&l.hoop).is_some()) {
            r.errors.retain(|e| e.text == crate::export::NO_STITCHES);
        }
        r
    }

    /// The first file that Output Design of the whole design would write
    /// over in `folder`, and that is not from this design.
    pub fn output_in_the_way(&self, folder: &Path, name: &str) -> Option<PathBuf> {
        let (d, p) = (self.doc.design(), &self.settings.output);
        self.file_in_the_way(folder, name, true, |n| planned_files(d, &self.machines, p, n, false))
    }

    /// The name of the files that Output Design writes in `folder`, for the
    /// window. A design in hoopings has a number for each of them.
    fn sample_name(&self, p: &OutputProfile, folder: &Path, name: &str, part: Part) -> String {
        let d = self.doc.design();
        let naming = if part == Part::All { Naming::Ask } else { Naming::Number };
        let mut names = Names::new(d, p, folder, name, naming);
        let claim = self.output_claim(folder, name, self.part_key(part));
        let name = names
            .free(&claim, |n| planned_files(d, &self.machines, p, n, false))
            .unwrap_or_else(|_| names.now());
        match d.hooping.as_ref().map_or(0, |l| l.hoopings.len()) {
            0 => name,
            1 => format!("{name}_1"),
            n => format!("{name}_1 … {name}_{n}"),
        }
    }

    /// Remembers the folder for Output Now.
    fn keep_output_folder(&mut self, folder: &Path) {
        if self.settings.output_folder.as_deref() != Some(folder) {
            let mut s = self.settings.clone();
            s.output_folder = Some(folder.to_path_buf());
            self.set_settings(s);
        }
    }

    /// The project file at `path` is there and it is not the one of this
    /// tab, nor a copy that this design wrote, also before the last start of
    /// the program: a save there would replace another design (the review of
    /// 2026-12-21).
    pub(crate) fn is_other_project(&self, path: &Path) -> bool {
        emb_geom::fs::there(path)
            && self.file_path.as_deref() != Some(path)
            && self.project_copies.get(path) != Some(&self.doc_id)
            && self.output_files.is_of(path, &self.output_owner(String::new())) != Some(true)
    }

    /// Output design as a job (the Output button): the checks and the
    /// project file now, the other files in the background. The project of
    /// another design stays, and there is no output, if not `replace`.
    pub fn queue_output_design(&mut self, folder: &Path, name: &str, replace: bool) -> Result<(), String> {
        let keep = self
            .chosen_profile()
            .is_some_and(|p| p.folder.as_deref() == Some(folder));
        self.queue_output_to(folder, name, replace, keep)
    }

    /// As [`AppState::queue_output_design`]. With `keep_home` a design that
    /// has a project file keeps it: the design is saved there, and the
    /// folder of the output gets a copy (ADR 0275). Else the project in the
    /// folder of the output becomes its file.
    pub fn queue_output_to(&mut self, folder: &Path, name: &str, replace: bool, keep_home: bool) -> Result<(), String> {
        let report = self.output_report(Part::All);
        // A design of rhinestones only makes its template and sheets, with
        // no machine file.
        let stones_only = report.stitches == 0 && !self.placed_stones().is_empty();
        if let Some(e) = report
            .errors
            .iter()
            .find(|e| !(stones_only && e.text == crate::export::NO_STITCHES))
        {
            return Err(e.text.clone());
        }
        let folder = &crate::dialog::output_folder(folder);
        emb_geom::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let proj = folder.join(format!("{name}.{}", project::FILE_EXTENSION));
        if !replace && self.is_other_project(&proj) {
            return Err(crate::i18n::fill(
                "The project file {} is another design. Give the output another name or folder.",
                &[&proj.display()],
            ));
        }
        if !replace && let Some(p) = self.output_in_the_way(folder, name) {
            return Err(crate::output_files::taken_text(&p));
        }
        let mut claim = self.output_claim(folder, name, String::new());
        // In a browser the folder is a zip file: the design stays in its
        // file in the browser.
        let home = crate::web::home(self).or_else(|| self.file_path.clone().filter(|h| keep_home && *h != proj));
        let own = home.as_ref().unwrap_or(&proj).clone();
        if !self.save_to(&own) {
            return Err(crate::i18n::fill(
                "The project file {} was not saved.",
                &[&own.display()],
            ));
        }
        if home.is_some() {
            if self.tab_of_file(&proj).is_some() {
                return Err(tr("The file is open in another tab. Close that tab, or save with another name.").into());
            }
            project::save(self.doc.design(), &proj).map_err(|e| e.to_string())?;
            self.project_copies.insert(proj.clone(), self.doc_id);
            self.files_written(std::slice::from_ref(&proj));
        }
        let design = self.doc.design().clone();
        let plan = self.plan_view().plan.clone();
        self.keep_output_folder(folder);
        let profile = self.take_output_numbers(folder, 1);
        // The files are from the design, and from its project here: that
        // one can be opened too.
        claim.owner = self.output_owner(String::new());
        claim.owner.names.push(crate::output_files::key(&proj));
        self.output_files.record([proj.as_path()], &claim.owner);
        if replace {
            let name = output_name(&design, &profile, name);
            let there = planned_files(&design, &self.machines, &profile, &name, false);
            claim.replace = there
                .into_iter()
                .map(|f| folder.join(f))
                .filter(|f| emb_geom::fs::there(f))
                .collect();
        }
        let again_profile = profile.clone();
        let catalogs = self.owned_catalogs();
        let (f, n, p) = (folder.to_path_buf(), name.to_string(), proj.clone());
        let work: crate::jobs::Work = Box::new(move || {
            // The project is saved already. A second save here, after the
            // jobs that wait, wrote this older design over a newer save.
            let c = catalogs.view();
            let files = Names::new(&design, &profile, &f, &n, Naming::Ask)
                .write(
                    &claim,
                    |n| planned_files(&design, c.machines, &profile, n, false),
                    |n| make_files(&design, &plan, c, &profile, &f, n, Project::At(&p)),
                )
                .map_err(crate::output_files::NotPut::text)?;
            Ok(crate::jobs::JobOutput {
                message: crate::i18n::fill("Output: {} files in {}", &[&files.len(), &f.display()]),
                files,
                lines: job_notes(&design, &c, &profile),
                not_written: Some(p),
                ..Default::default()
            })
        });
        // (A browser has no file to make it again from.)
        let again = (!crate::web::ON).then(|| crate::jobs::Again::Batch {
            paths: vec![proj],
            folder: folder.to_path_buf(),
            profile: again_profile,
            machine: self.doc.design().machine.clone(),
        });
        self.queue_job("Output Design", name, Some(folder.to_path_buf()), again, work);
        Ok(())
    }

    pub fn batch_output_dialog(&mut self) {
        let mut types = vec![project::FILE_EXTENSION];
        types.extend(emb_formats::READ_EXTENSIONS);
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Batch output: designs"))
            .add_filter(tr("Designs and machine files"), &types)
            .set_directory(self.dialog_dir());
        crate::dialog::open_many_then(dialog, self, |st, paths| st.batch_output_folder(paths));
    }

    /// Asks for the folder of the batch output of the designs `paths`.
    fn batch_output_folder(&mut self, paths: Vec<PathBuf>) {
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Batch output: folder for the files"))
            .set_directory(self.dialog_dir());
        let Some(folder) = crate::dialog::folder_to_write(dialog) else {
            return;
        };
        let machine = self.doc.design().machine.clone();
        let profile = self.take_output_numbers(&folder, paths.len());
        self.queue_batch(paths, folder, profile, machine);
        self.message = tr("Batch output is in the queue (the Exports tab shows it).").into();
    }

    /// The picture of the approval sheet and the quote of the design now
    /// (ADR 0130), kept for the state of the design.
    pub fn sheet_picture(&mut self, data: &mut SheetData) {
        let state = self.doc.state_id();
        if self.sheet_picture.as_ref().is_none_or(|(s, _)| *s != state) {
            let plan = self.plan_view().plan.clone();
            let d = self.doc.design();
            let ground = Some(emb_render::fabric::Ground::of(&self.fabrics.of(d), d));
            let e = emb_render::picture::Embroidery::of_design(d, &plan.stitches, spans_of(&plan), ground);
            data.set_picture(&e, &sheet_look(d, &self.fabrics, false));
            self.sheet_picture = Some((state, data.picture.clone()));
        }
        if let Some((_, p)) = &self.sheet_picture {
            data.picture = p.clone();
        }
    }

    /// The pages of the sheet that the preview shows.
    fn preview_pages(&mut self, kind: SheetKind) -> std::sync::Arc<Vec<Page>> {
        // The pages stay while nothing that they show changes: the design,
        // its plan, the settings and the day.
        let key = {
            use std::hash::{Hash, Hasher};
            let plan = std::sync::Arc::as_ptr(&self.plan_view().plan) as usize;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (self.doc_id, self.doc.state_id(), plan, kind).hash(&mut h);
            (&self.file_path, today(), format!("{:?}", self.settings)).hash(&mut h);
            h.finish()
        };
        if let Some((k, pages)) = &self.preview_cache
            && *k == key
        {
            return pages.clone();
        }
        let pages = std::sync::Arc::new(self.make_preview_pages(kind));
        self.preview_cache = Some((key, pages.clone()));
        pages
    }

    fn make_preview_pages(&mut self, kind: SheetKind) -> Vec<Page> {
        let mut data = self.current_sheet_data();
        let paper = self.settings.output.paper;
        let plan = self.plan_view().plan.clone();
        let mut pages = match kind {
            SheetKind::Colorways => {
                return emb_render::color_sheets::colorways(&data, self.doc.design(), &plan.stitches, paper);
            }
            SheetKind::Films => {
                return emb_render::color_sheets::films(&data, self.doc.design(), &plan.stitches, paper);
            }
            SheetKind::Worksheet => sheet::production(&data, paper),
            SheetKind::Approval => self.approval_pages(&mut data),
        };
        add_colorways(&mut pages, &data, self.doc.design(), &plan.stitches, paper);
        pages
    }

    fn approval_pages(&mut self, data: &mut SheetData) -> Vec<Page> {
        let paper = self.settings.output.paper;
        {
            self.sheet_picture(data);
            let mut pages = sheet::approval(data, paper);
            if self.settings.output.approval_product
                && let Some(v) = self.doc.design().product.clone()
            {
                let state = self.doc.state_id();
                if self.sheet_product.as_ref().is_none_or(|(s, _)| *s != state) {
                    let plan = self.plan_view().plan.clone();
                    let pictures = sheet_pictures(self.doc.design(), &plan, &self.machines, &v);
                    self.sheet_product = Some((state, pictures));
                }
                if let Some((_, pictures)) = &self.sheet_product
                    && !pictures.is_empty()
                {
                    pages.push(sheet::product_page(data, pictures, paper));
                }
            }
            pages
        }
    }
}

/// The texture of the picture `k` of a page. The texture stays while the
/// picture is the same (the same `Arc`).
fn page_texture(
    ctx: &egui::Context,
    k: usize,
    picture: &std::sync::Arc<emb_render::raster::Picture>,
) -> egui::TextureHandle {
    let id = egui::Id::new(("page-picture", k));
    let ptr = std::sync::Arc::as_ptr(picture) as usize;
    if let Some((p, t)) = ctx.data(|d| d.get_temp::<(usize, egui::TextureHandle)>(id))
        && p == ptr
    {
        return t;
    }
    let image =
        egui::ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
    let t = crate::resources::load_texture(ctx, format!("page-picture-{k}"), image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, (ptr, t.clone())));
    t
}

/// Draws a page in `rect` (white paper with a shadow).
pub fn paint_page(painter: &egui::Painter, rect: Rect, page: &Page) {
    let s = (rect.width() / page.width_mm as f32).min(rect.height() / page.height_mm as f32);
    let size = Vec2::new(page.width_mm as f32 * s, page.height_mm as f32 * s);
    let origin = rect.center() - size / 2.0;
    let paper = Rect::from_min_size(origin, size);
    painter.rect_filled(paper.translate(Vec2::new(3.0, 3.0)), 0.0, Color32::from_black_alpha(60));
    painter.rect_filled(paper, 0.0, Color32::WHITE);
    let at = |p: emb_geom::Point| origin + Vec2::new(p.x as f32 * s, p.y as f32 * s);
    let painter = painter.with_clip_rect(paper);
    for (k, op) in page.ops.iter().enumerate() {
        match op {
            Op::Image { rect: r, picture } => {
                let tex = page_texture(painter.ctx(), k, picture);
                painter.image(
                    tex.id(),
                    Rect::from_two_pos(at(r.min), at(r.max)),
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            Op::Text {
                at: p,
                size_pt,
                bold,
                color,
                text,
            } => {
                let px = (*size_pt as f32 * 25.4 / 72.0 * s).max(1.0);
                let pos = at(*p);
                painter.text(
                    pos,
                    egui::Align2::LEFT_BOTTOM,
                    text,
                    FontId::proportional(px),
                    color32(*color),
                );
                if *bold {
                    painter.text(
                        pos + Vec2::new(px * 0.04, 0.0),
                        egui::Align2::LEFT_BOTTOM,
                        text,
                        FontId::proportional(px),
                        color32(*color),
                    );
                }
            }
            Op::Line { a, b, width_mm, color } => {
                painter.line_segment(
                    [at(*a), at(*b)],
                    Stroke::new((*width_mm as f32 * s).max(0.5), color32(*color)),
                );
            }
            Op::Rect { rect: r, fill, stroke } => {
                let rr = Rect::from_two_pos(at(r.min), at(r.max));
                if let Some(f) = fill {
                    painter.rect_filled(rr, 0.0, color32(*f));
                }
                if let Some((w, c)) = stroke {
                    painter.rect_stroke(
                        rr,
                        0.0,
                        Stroke::new((*w as f32 * s).max(0.5), color32(*c)),
                        egui::StrokeKind::Middle,
                    );
                }
            }
            Op::Area { rings, fill } => {
                let rings: Vec<Vec<egui::Pos2>> = rings.iter().map(|r| r.iter().map(|q| at(*q)).collect()).collect();
                painter.add(egui::Shape::mesh(crate::applique::scanline_mesh(
                    &rings,
                    color32(*fill),
                    painter.clip_rect(),
                )));
            }
            Op::Stitches { segments, width_mm } => {
                let half = (*width_mm as f32 * s / 2.0).max(0.4);
                let mut mesh = Mesh::default();
                for seg in segments {
                    let (a, b) = (at(seg.a), at(seg.b));
                    let d = b - a;
                    let len = d.length();
                    if len < 0.01 {
                        continue;
                    }
                    let n = Vec2::new(-d.y, d.x) / len * half;
                    let c = color32(seg.color);
                    let i = mesh.vertices.len() as u32;
                    for p in [a + n, a - n, b - n, b + n] {
                        mesh.colored_vertex(p, c);
                    }
                    mesh.add_triangle(i, i + 1, i + 2);
                    mesh.add_triangle(i, i + 2, i + 3);
                }
                painter.add(egui::Shape::mesh(mesh));
            }
        }
    }
}

/// The Output design dialog and the print preview window.
pub fn windows(ctx: &egui::Context, st: &mut AppState) {
    output_window(ctx, st);
    crate::hooping::output_window(ctx, st);
    preview_window(ctx, st);
}

fn profile_ui(ui: &mut egui::Ui, st: &mut AppState, folder: &Path, name: &str, part: Part) {
    let mut p = st.settings.output.clone();
    let sample = |p: &OutputProfile| st.sample_name(p, folder, name, part);
    let default = formats(&OutputProfile::default(), st.doc.design(), &st.machines);
    let before = p.preset();
    let mut preset = before;
    let options = Preset::ALL.map(|x| (Some(x), x.texts().0, x.texts().1));
    if crate::kit::choice(ui, &mut preset, &options)
        && let Some(x) = preset
    {
        p = p.with(x);
    }
    match preset {
        Some(x) => ui.weak(x.texts().1),
        None => ui.weak(tr("Your own selection of files.")),
    };
    let list = p.summary(
        &formats(&p, st.doc.design(), &st.machines),
        !st.placed_stones().is_empty(),
        part,
    );
    ui.add(egui::Label::new(crate::i18n::fill("Makes: {}", &[&list])).wrap());
    // The window is no higher than a small screen: the details scroll.
    let height = (ui.ctx().content_rect().height() - 340.0).max(140.0);
    egui::CollapsingHeader::new(tr("Details"))
        .id_salt("output_details")
        .open(crate::kit::unfold(ui.ctx()))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let name = sample(&p);
                    details_ui(ui, &mut p, default, &name);
                });
        });
    st.set_settings(crate::workspace::Settings {
        output: p,
        ..st.settings.clone()
    });
}

/// The files one by one, under Details. `default`: the formats of the
/// machine; `name`: the name of a file with these settings.
fn details_ui(ui: &mut egui::Ui, p: &mut OutputProfile, default: Vec<String>, name: &str) {
    ui.label(tr("Machine files"));
    ui.horizontal_wrapped(|ui| {
        for ext in emb_formats::WRITE_EXTENSIONS {
            let mut on = if p.formats.is_empty() {
                default.iter().any(|d| d == ext)
            } else {
                p.formats.iter().any(|f| f == ext)
            };
            if ui.checkbox(&mut on, crate::export::format_name(ext)).changed() {
                if p.formats.is_empty() {
                    p.formats = default.clone();
                }
                p.formats.retain(|f| f != ext);
                if on {
                    p.formats.push(ext.to_string());
                }
            }
        }
    });
    ui.add_enabled(false, egui::Checkbox::new(&mut true, tr("Project file (always)")));
    ui.checkbox(&mut p.worksheet, tr("Production worksheet (PDF)"));
    crate::kit::row(ui, |ui| {
        ui.checkbox(&mut p.approval, tr("Approval sheet (PDF)"));
        ui.add_enabled(
            p.approval,
            egui::Checkbox::new(&mut p.approval_product, tr("With the product")),
        )
        .on_hover_text(tr(
            "A second page shows the design on its product (Output > Product), if the design has a product.",
        ));
    });
    ui.checkbox(&mut p.colorway_sheet, tr("Colorway sheet (PDF)"))
        .on_hover_text(tr("A picture and the threads of each colorway of the design."));
    ui.checkbox(&mut p.films, tr("Color films (PDF)")).on_hover_text(tr(
        "A picture for each thread in sew order: its stitches in color, the rest faint.",
    ));
    crate::kit::row(ui, |ui| {
        ui.checkbox(&mut p.picture, tr("Design picture (PNG)"));
        ui.add_enabled_ui(p.picture, |ui| {
            let mut three_d = !p.flat_picture;
            if ui
                .checkbox(&mut three_d, tr("3D thread look"))
                .on_hover_text(tr(
                    "Light and shade on the threads and the fabric texture under the background color.",
                ))
                .changed()
            {
                p.flat_picture = !three_d;
            }
        });
    });
    ui.add_enabled_ui(p.picture, |ui| {
        crate::kit::row(ui, |ui| {
            ui.add_space(24.0);
            egui::ComboBox::from_id_salt("output-dpi")
                .selected_text(crate::i18n::fill("{} dpi", &[&p.picture_dpi]))
                .show_ui(ui, |ui| {
                    for dpi in PICTURE_DPI {
                        ui.selectable_value(&mut p.picture_dpi, dpi, crate::i18n::fill("{} dpi", &[&dpi]));
                    }
                })
                .response
                .on_hover_text(tr(
                    "The dots for each inch of the picture at the real size of the design.",
                ));
            ui.checkbox(&mut p.clear_picture, tr("No background")).on_hover_text(tr(
                "A clear background round the stitches (for a web shop), not the fabric color.",
            ));
        });
    });
    ui.checkbox(&mut p.sewout_gif, tr("Sew-out animation (GIF)"))
        .on_hover_text(tr("An animated picture of the design as it sews, color by color."));
    ui.checkbox(&mut p.picture_svg, tr("Design picture (SVG)"))
        .on_hover_text(tr(
            "The stitches as lines in the thread colors, at real size, for vector programs.",
        ));
    ui.checkbox(&mut p.csv, tr("Design properties (CSV)"));
    crate::kit::row(ui, |ui| {
        ui.label(tr("Barcode on the worksheet"));
        crate::kit::next_line(ui);
        egui::ComboBox::from_id_salt("output-barcode")
            .selected_text(tr(p.barcode.label()))
            .show_ui(ui, |ui| {
                for k in emb_render::barcode::BarcodeKind::ALL {
                    ui.selectable_value(&mut p.barcode, k, tr(k.label()));
                }
            });
    })
    .response
    .on_hover_text(tr("The order number (else the file name) as a barcode, so a shop system or a phone can find the order. Code 39 holds capital letters, digits and - . $ / + % only."));
    ui.checkbox(&mut p.order_in_names, tr("Order number before the file names"))
        .on_hover_text(tr(
            "For a design with an order number (Output > Order Details), for example \"A-1042 rose.dst\".",
        ));
    crate::output_names::names_ui(ui, p, name);
    ui.checkbox(&mut p.color_files, tr("Thread color files (INF, EDR, COL)"))
        .on_hover_text(tr(
            "The thread colors next to the machine files, for DST and the other formats with no colors.",
        ));
    crate::kit::row(ui, |ui| {
        ui.checkbox(&mut p.stone_template, tr("Rhinestone template (SVG, PDF)"))
            .on_hover_text(tr(
                "For a design with rhinestones: the template for the cutter, and the template on paper.",
            ));
        crate::bling::clearance_ui(ui, &mut p.stone_clearance_mm);
    });
    if p.stone_template {
        crate::stone_template::fields(ui, p);
    }
    ui.checkbox(&mut p.pattern_sheet, tr("Pattern sheet of the appliqué (PDF)"))
        .on_hover_text(tr(
            "For a design with appliqué: the pieces of fabric at full size on paper, to cut them out. The \
             production worksheet gets the same numbers and a list of the pieces.",
        ));
    crate::kit::row(ui, |ui| {
        ui.label(tr("Paper"));
        let all = Paper::ALL.map(|x| (x, tr(x.label()), ""));
        crate::kit::choice(ui, &mut p.paper, &all);
    });
}

fn output_window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut dlg) = st.output.clone() else { return };
    let mut open = true;
    let mut cancel = false;
    let mut run = false;
    crate::kit::Window::new(tr("Output Design"))
        .id(egui::Id::new("Output Design"))
        .open(&mut open)
        .resizable(false)
        .fit_screen(ctx)
        .show(ctx, |ui| {
            ui.set_width(480.0_f32.min(ctx.content_rect().width() - 40.0));
            crate::kit::form(ui, egui::Grid::new("output_where").num_columns(2), |ui| {
                ui.label(tr("Folder"));
                crate::kit::row(ui, |ui| {
                    ui.label(dlg.folder.display().to_string());
                    if !crate::web::ON
                        && ui.button(tr("Change…")).clicked()
                        && let Some(f) = crate::dialog::FileDialog::new()
                            .set_directory(&dlg.folder)
                            .pick_folder()
                    {
                        dlg.folder = f;
                    }
                });
                ui.end_row();
                ui.label(tr("Name"));
                ui.text_edit_singleline(&mut dlg.name);
                ui.end_row();
                let any = Part::ALL.into_iter().skip(1).any(|p| st.has_part(p));
                if any {
                    ui.label(tr("Design"));
                    crate::parts::choice(ui, st, "output_part", &mut dlg.part);
                    ui.end_row();
                } else {
                    dlg.part = Part::All;
                }
            });
            crate::output_names::profiles_ui(ui, st, &mut dlg.folder, &mut dlg.new_profile);
            ui.separator();
            let name = dlg.part.file_name(dlg.name.trim());
            profile_ui(ui, st, &dlg.folder, &name, dlg.part);
            ui.separator();
            let whole = dlg.part == Part::All;
            let mut report = st.output_report(dlg.part);
            if dlg.part == Part::Stones {
                report.errors.retain(|e| e.text != crate::export::NO_STITCHES);
            }
            if !whole {
                ui.weak(tr("The project file is not written: it has the whole design."));
                let sample = st.sample_name(&st.settings.output, &dlg.folder, &name, dlg.part);
                ui.weak(crate::i18n::fill("The files: {}", &[&sample]));
            }
            for e in &report.errors {
                ui.colored_label(Color32::from_rgb(220, 60, 50), format!("⛔ {}", e.text));
            }
            let exts = formats(&st.settings.output, st.doc.design(), &st.machines);
            let off = &st.settings.quiet_checks;
            let mut notes = crate::export::format_notes(st.doc.design(), &st.machines, exts, off);
            // The job has it for each hooping.
            let knife = crate::export::knife_out();
            notes.extend(report.warnings.iter().any(|w| w.text == knife).then_some(knife));
            for text in notes {
                ui.colored_label(Color32::from_rgb(230, 150, 20), format!("⚠ {text}"));
            }
            let proj = dlg
                .folder
                .join(format!("{}.{}", dlg.name.trim(), project::FILE_EXTENSION));
            let way = whole
                .then(|| st.output_in_the_way(&dlg.folder, dlg.name.trim()))
                .flatten();
            let other = way.is_some();
            if let Some(p) = way {
                let red = Color32::from_rgb(220, 60, 50);
                if p == proj {
                    ui.colored_label(
                        red,
                        crate::i18n::fill("The folder has another design with the name {}.", &[&dlg.name.trim()]),
                    );
                    ui.checkbox(&mut dlg.replace, tr("Replace that design"));
                } else {
                    ui.colored_label(red, crate::output_files::way_text(&p));
                    crate::output_files::replace_box(ui, &mut dlg.replace);
                }
            } else {
                // The permission is for one name in one folder.
                dlg.replace = false;
            }
            crate::kit::row(ui, |ui| {
                let ok = report.errors.is_empty() && !dlg.name.trim().is_empty() && (!other || dlg.replace);
                if crate::kit::main_button(ui, ok, tr("Output")).clicked() {
                    run = true;
                }
                if crate::kit::button(ui, tr("Print Preview…")).clicked() {
                    st.preview = Some(Preview::default());
                }
                cancel = crate::kit::button(ui, tr("Cancel")).clicked();
            });
        });
    open &= !cancel;
    if run {
        let name = dlg.name.trim().to_string();
        let queued = match dlg.part {
            Part::All => st.queue_output_design(&dlg.folder, &name, dlg.replace),
            part => st.queue_output_part(&dlg.folder, &name, part),
        };
        match queued {
            Ok(()) => {
                st.message = crate::i18n::fill("Output of {} is in the queue (the Exports tab shows it).", &[&name]);
                st.output = None;
            }
            Err(e) => {
                st.notice = Some(Notice {
                    title: "Output not written".into(),
                    lines: vec![e],
                });
            }
        }
        return;
    }
    st.output = open.then_some(dlg);
}

fn preview_window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut pv) = st.preview.clone() else { return };
    let pages = st.preview_pages(pv.kind);
    pv.page = pv.page.min(pages.len().saturating_sub(1));
    let mut open = true;
    crate::kit::Window::new(tr("Print Preview"))
        .id(egui::Id::new("Print Preview"))
        .open(&mut open)
        .default_size([620.0, 760.0])
        .fit_screen(ctx)
        .show(ctx, |ui| {
            // A phone has no room for one row.
            ui.horizontal_wrapped(|ui| {
                // Two groups, so each fits on a phone.
                for group in [
                    [SheetKind::Worksheet, SheetKind::Approval],
                    [SheetKind::Colorways, SheetKind::Films],
                ] {
                    crate::kit::choice(ui, &mut pv.kind, &group.map(|k| (k, k.texts().0, "")));
                }
                if ui.button(tr("Report Settings…")).clicked() {
                    st.show_report = true;
                }
                ui.separator();
                if ui
                    .add_enabled(pv.page > 0, egui::Button::new("◀"))
                    .named(tr("Previous page"))
                    .clicked()
                {
                    pv.page -= 1;
                }
                ui.label(crate::i18n::fill("Page {} of {}", &[&(pv.page + 1), &(pages.len())]));
                if ui
                    .add_enabled(pv.page + 1 < pages.len(), egui::Button::new("▶"))
                    .named(tr("Next page"))
                    .clicked()
                {
                    pv.page += 1;
                }
                ui.separator();
                if ui.button(tr("Save PDF…")).clicked() {
                    let name = format!("{} {}.pdf", st.doc.design().name, pv.kind.texts().1);
                    if let Some(path) = crate::dialog::FileDialog::new()
                        .set_file_name(name)
                        .add_filter("PDF", &["pdf"])
                        .set_directory(st.dialog_dir())
                        .save_file()
                    {
                        let pdf = emb_render::pdf::write(&pages, &st.doc.design().name);
                        st.message = match emb_geom::file::write(&path, pdf) {
                            Ok(()) => crate::i18n::fill("Saved {}", &[&path.display()]),
                            Err(e) => crate::i18n::fill("Not saved: {}", &[&e]),
                        };
                    }
                }
            });
            ui.weak(tr("To print, save the PDF and print it from a PDF viewer."));
            let (rect, _) = ui.allocate_exact_size(
                ui.available_size()
                    .max(Vec2::new(crate::kit::picture_width(ui, 300.0), 380.0)),
                Sense::hover(),
            );
            if let Some(page) = pages.get(pv.page) {
                paint_page(ui.painter(), rect.shrink(8.0), page);
            }
        });
    if !open {
        st.preview_cache = None;
    }
    st.preview = open.then_some(pv);
}

/// Notes for the worksheets, in the Design info panel.
pub fn notes_ui(ui: &mut egui::Ui, st: &mut AppState) {
    ui.strong(tr("Notes for the worksheets"));
    let mut notes = st.doc.design().notes.clone();
    let r = ui.add(
        egui::TextEdit::multiline(&mut notes)
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .hint_text(tr("Job, customer, fabric, stabilizer, needle…")),
    );
    if r.changed() {
        st.doc
            .edit_merged(tr("Notes"), emb_model::MergeKey::new("design-notes"), |d| {
                d.notes = notes
            });
    }
    if r.lost_focus() {
        st.doc.end_merge();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> AppState {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        // The test is on the reference machine.
        st.start_on_machine("husqvarna_topaz20", None);
        st.add_sample_objects();
        st.doc.edit("Notes", |d| d.notes = "Tear-away stabilizer.".into());
        st
    }

    /// Output design through the queue; the files of the job.
    fn output(st: &mut AppState, dir: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
        st.queue_output_design(dir, name, false)?;
        st.wait_jobs();
        let j = st.jobs.jobs.last().unwrap();
        match &j.state {
            crate::jobs::JobState::Done => Ok(j.files.clone()),
            other => Err(format!("{other:?}")),
        }
    }

    /// A design of rhinestones only: Output design makes the template and
    /// the sheets, and no machine file; the picture shows the stones.
    #[test]
    fn rhinestones_only_output_has_no_machine_file() {
        let mut st = state();
        st.new_design();
        st.doc.edit("t", |d| {
            let t = d.add_thread("Stones", emb_model::Rgb(0, 0, 0));
            d.add_object(
                t,
                emb_model::ObjectKind::Bling(Box::new(emb_model::Bling::new(
                    Default::default(),
                    emb_model::BlingLayout::Stones {
                        points: vec![emb_geom::Point::ZERO, emb_geom::Point::new(10.0, 0.0)],
                    },
                ))),
            );
        });
        let dir = temp("stones-only");
        let files = output(&mut st, &dir, "stones").unwrap();
        let names: Vec<String> = files
            .iter()
            .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert!(names.contains(&"stones template.svg".to_string()), "{names:?}");
        assert!(names.contains(&"stones worksheet.pdf".to_string()));
        assert!(
            !names.iter().any(|n| n.ends_with(".vp3") || n.ends_with(".dst")),
            "{names:?}"
        );
        // The picture is the size of the stones (about 13 x 3 mm and the margins).
        let png = image::open(dir.join("stones.png")).unwrap();
        assert!(
            png.width() > 100 && png.height() > 20,
            "{}x{}",
            png.width(),
            png.height()
        );
        // Export of a machine file still needs stitches.
        assert!(
            st.export_report()
                .errors
                .iter()
                .any(|e| e.text == crate::export::NO_STITCHES)
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("emb-output-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_approval_sheet_has_the_product_page() {
        let mut st = state();
        st.set_product(emb_model::ProductKind::TShirt);
        st.edit_product_for_test(|v| v.both_sides = true);
        let pages = |pdf: &[u8]| {
            let text: String = pdf.iter().map(|&b| if b < 128 { b as char } else { '?' }).collect();
            (
                text.matches("/Type /Page ").count(),
                text.matches("/Subtype /Image").count(),
            )
        };
        for paper in [Paper::A4, Paper::Letter] {
            for with in [true, false] {
                st.settings.output = OutputProfile {
                    worksheet: false,
                    approval: true,
                    approval_product: with,
                    picture: false,
                    paper,
                    ..OutputProfile::default()
                };
                let dir = temp(&format!("approval-{with}-{paper:?}"));
                output(&mut st, &dir, "shirt").unwrap();
                let pdf = std::fs::read(dir.join("shirt approval.pdf")).unwrap();
                // The picture of the design and its soft mask (ADR 0130), and
                // both sides: two pictures on the product page.
                assert_eq!(pages(&pdf), if with { (2, 4) } else { (1, 2) }, "{paper:?}");
                std::fs::remove_dir_all(&dir).ok();
            }
        }
        // The preview shows the same pages and keeps the picture.
        st.settings.output.approval_product = true;
        let first = st.preview_pages(SheetKind::Approval);
        assert_eq!(first.len(), 2);
        let pictures = |p: &Page| -> Vec<(emb_geom::BBox, *const emb_render::raster::Picture)> {
            p.ops
                .iter()
                .filter_map(|o| match o {
                    Op::Image { rect, picture } => Some((*rect, std::sync::Arc::as_ptr(picture))),
                    _ => None,
                })
                .collect()
        };
        let shown = pictures(&first[1]);
        assert_eq!(shown.len(), 2);
        assert_eq!(pictures(&st.preview_pages(SheetKind::Approval)[1])[0].1, shown[0].1);
        // The front is over the back, both in the margins of the page.
        let (front, back) = (shown[0].0, shown[1].0);
        assert!(back.min.y > front.max.y);
        for r in [front, back] {
            assert!(r.min.x >= 14.9 && r.max.x <= first[1].width_mm - 14.9, "{r:?}");
            assert!(r.max.y < first[1].height_mm - 15.0, "{r:?}");
        }
        // No product: no product page.
        st.doc.edit("None", |d| d.product = None);
        assert_eq!(st.preview_pages(SheetKind::Approval).len(), 1);
    }

    /// Writes approval sheets with the product page on A4 and Letter:
    /// `EMB_PRODUCT_OUT=<folder> cargo test -p emb-app -- --ignored write_approval_sheets`.
    #[test]
    #[ignore]
    fn write_approval_sheets() {
        let dir = PathBuf::from(std::env::var("EMB_PRODUCT_OUT").expect("set EMB_PRODUCT_OUT"));
        let mut st = state();
        st.set_product(emb_model::ProductKind::Polo);
        st.edit_product_for_test(|v| {
            v.both_sides = true;
            v.color = emb_model::Rgb(30, 40, 75);
        });
        for paper in [Paper::A4, Paper::Letter] {
            st.settings.output = OutputProfile {
                worksheet: false,
                approval: true,
                picture: false,
                paper,
                ..OutputProfile::default()
            };
            let out = dir.join(format!("{paper:?}"));
            output(&mut st, &out, "approval").unwrap();
        }
    }

    #[test]
    fn one_command_makes_all_files() {
        let mut st = state();
        st.settings.output = OutputProfile {
            formats: vec!["vp3".into(), "dst".into()],
            worksheet: true,
            approval: true,
            picture: true,
            picture_svg: true,
            csv: true,
            color_files: true,
            barcode: emb_render::barcode::BarcodeKind::Code39,
            paper: Paper::A4,
            ..OutputProfile::default()
        };
        let dir = temp("all");
        let files = output(&mut st, &dir, "patch").unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "patch.vp3",
                "patch.dst",
                "patch.inf",
                "patch.edr",
                "patch.col",
                "patch.embproj",
                "patch worksheet.pdf",
                "patch approval.pdf",
                "patch.png",
                "patch.svg",
                "patch.csv"
            ]
        );
        for f in &files {
            assert!(std::fs::metadata(f).unwrap().len() > 0, "{}", f.display());
        }
        let pdf = std::fs::read(dir.join("patch worksheet.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        let back = emb_formats::vp3::read(&std::fs::read(dir.join("patch.vp3")).unwrap()).unwrap();
        assert_eq!(back.stitch_count(), st.plan_view().plan.stitches.stitch_count());
        assert_eq!(st.file_path.as_deref(), Some(dir.join("patch.embproj").as_path()));
        assert!(!st.doc.is_modified());
        // The DST file reads with the colors of the color files next to it.
        let dst = emb_library::read_machine_file(&dir.join("patch.dst")).unwrap();
        let plan_threads = st.plan_view().plan.stitches.threads.clone();
        assert_eq!(
            dst.threads.iter().map(|t| t.color).collect::<Vec<_>>(),
            plan_threads.iter().map(|t| t.color).collect::<Vec<_>>()
        );
        let csv = std::fs::read_to_string(dir.join("patch.csv")).unwrap();
        assert_eq!(csv.lines().count(), 2);
        std::fs::remove_dir_all(dir).ok();
    }

    /// The colorway sheet and the films as files, and the colorways at the
    /// end of the worksheet (ADR 0272).
    #[test]
    fn the_color_sheets_are_files() {
        let mut st = state();
        st.settings.output.colorway_sheet = true;
        st.settings.output.films = true;
        let dir = temp("color-sheets");
        let files = output(&mut st, &dir, "patch").unwrap();
        for f in ["patch colorways.pdf", "patch films.pdf"] {
            assert!(files.contains(&dir.join(f)), "{files:?}");
        }
        std::fs::remove_dir_all(&dir).ok();
        let pages = |st: &mut AppState| st.preview_pages(SheetKind::Worksheet).len();
        let before = pages(&mut st);
        st.settings.report.all_colorways = true;
        assert_eq!(pages(&mut st), before, "one colorway: nothing more");
        st.new_colorway();
        // The name of the colorway is a row more on the worksheet.
        st.settings.report.all_colorways = false;
        let before = pages(&mut st);
        st.settings.report.all_colorways = true;
        assert_eq!(pages(&mut st), before + 1);
        st.doc.edit("t", |d| d.colorways[0].no_sheet = true);
        assert_eq!(pages(&mut st), before);
    }

    #[test]
    fn the_presets_of_output_design() {
        let mine = OutputProfile {
            formats: vec!["pes".into()],
            paper: Paper::A4,
            csv: true,
            ..Default::default()
        };
        assert_eq!(mine.preset(), None);
        for x in Preset::ALL {
            let p = mine.with(x);
            assert_eq!(p.preset(), Some(x));
            assert_eq!(
                (&p.formats, p.paper),
                (&mine.formats, mine.paper),
                "the other settings stay"
            );
        }
        assert_eq!(
            OutputProfile::default().preset(),
            Some(Preset::Shop),
            "the files of earlier versions"
        );
        assert_eq!(
            mine.with(Preset::Machine).summary(&["pes".into()], false, Part::All),
            "PES, Project file"
        );
        assert_eq!(
            mine.with(Preset::Machine)
                .summary(&["pes".into()], false, Part::Selection),
            "PES"
        );
    }

    #[test]
    fn default_profile_uses_the_machine_format() {
        let mut st = state();
        let dir = temp("default");
        let files = output(&mut st, &dir, "p").unwrap();
        let exts: Vec<String> = files
            .iter()
            .map(|f| f.extension().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(exts, ["vp3", "embproj", "pdf", "png"], "the Topaz 20 reads VP3");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn errors_block_the_output() {
        let mut st = state();
        st.doc.edit("Far", |d| {
            let t = d.threads[0].id;
            d.add_object(
                t,
                emb_model::ObjectKind::Running {
                    path: emb_geom::Path::new()
                        .move_to(emb_geom::Point::new(300.0, 0.0))
                        .line_to(emb_geom::Point::new(320.0, 0.0)),
                    params: Default::default(),
                },
            );
        });
        let dir = temp("error");
        assert!(output(&mut st, &dir, "p").is_err());
        assert!(st.jobs.jobs.is_empty(), "nothing is queued");
        assert!(!dir.join("p.vp3").exists());
    }

    #[test]
    fn batch_output_of_projects_and_machine_files() {
        let mut st = state();
        let dir = temp("batch-in");
        std::fs::create_dir_all(&dir).unwrap();
        st.save_to(&dir.join("a.embproj"));
        let plan = st.plan_view().plan.stitches.clone();
        std::fs::write(dir.join("b.dst"), emb_formats::dst::write(&plan, "b")).unwrap();
        std::fs::write(dir.join("c.jef"), [1, 2, 3]).unwrap();
        let out = temp("batch-out");
        let machine = st.doc.design().machine.clone();
        let (lines, _) = batch_files(
            &[dir.join("a.embproj"), dir.join("b.dst"), dir.join("c.jef")],
            &out,
            &st.settings.output,
            st.catalogs(),
            machine.as_deref(),
            &Default::default(),
        );
        assert!(lines[0].as_ref().is_ok_and(|l| l.ends_with("4 files")), "{lines:?}");
        assert!(lines[1].as_ref().is_ok_and(|l| l.ends_with("4 files")), "{lines:?}");
        assert!(lines[2].as_ref().is_err_and(|l| l.contains("not written")), "{lines:?}");
        assert!(out.join("b.vp3").exists() && out.join("b worksheet.pdf").exists());
        std::fs::remove_dir_all(dir).ok();
        std::fs::remove_dir_all(out).ok();
    }

    /// The files, the sheets, the thread use, the quote and the needles of a
    /// design with functions at stitches and with an object in another one
    /// (P26): all of them have what the plan has.
    #[test]
    fn functions_at_stitches_are_in_all_outputs() {
        use emb_model::{FunctionKind, StitchFunction, StitchKind, StitchPlace};
        let mut st = state();
        let ids: Vec<emb_model::ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        let (host, guest) = (ids[0], ids[1]);
        let plain = st.plan_view().plan.stitches.clone();
        let at = st.doc.design().bbox_of(&[host]).unwrap().center();
        st.doc.edit("t", |d| {
            let t = d.add_thread("Inner gold", emb_model::Rgb(210, 170, 10));
            assert_eq!(d.insert_into(host, StitchPlace::at(at), &[guest]), 1);
            let near = |x: f64| StitchPlace::at(emb_geom::Point::new(at.x + x, at.y));
            let list = &mut d.object_mut(host).unwrap().stitch_functions;
            list.push(StitchFunction::new(
                near(2.0),
                FunctionKind::Stop {
                    note: "Put the ring on".into(),
                },
            ));
            list.push(StitchFunction::new(near(3.0), FunctionKind::Trim));
            list.push(StitchFunction::new(near(4.0), FunctionKind::Color { thread: t }));
        });
        let plan = st.plan_view().plan.clone();
        let s = &plan.stitches;
        assert!(s.threads.len() > plain.threads.len());
        // The sheet, the colors and the thread use.
        let data = st.current_sheet_data();
        assert_eq!(data.stop_notes.len(), 1);
        assert!(data.stop_notes[0].contains("Put the ring on"));
        let use_of = emb_model::thread_use::thread_use(s, st.catalogs().sewing(st.doc.design()));
        assert_eq!(use_of.colors.len(), s.threads.len());
        let gold = s.threads.iter().position(|t| t.name == "Inner gold").unwrap();
        assert!(use_of.colors[gold].top_mm > 100.0);
        let info = st.design_info();
        assert_eq!(info.colors.len(), s.threads.len());
        assert_eq!(info.colors[gold].name, "Inner gold");
        assert_eq!(info.stops, 1);
        let sheets = |st: &mut AppState, k| st.preview_pages(k).len();
        for k in [SheetKind::Worksheet, SheetKind::Approval] {
            assert!(sheets(&mut st, k) > 0);
        }
        // The quote and the needles.
        st.settings.price_lists = vec![emb_model::quote::PriceList {
            per_color: 1.0,
            free_colors: 0,
            ..Default::default()
        }];
        let (quote, _) = st.current_quote().unwrap();
        // A thread that comes back counts one time.
        assert_eq!(info.threads, emb_model::quote::thread_count(&plain) + 1);
        assert!((quote.embroidery_each - info.threads as f64).abs() < 1e-9);
        st.doc.edit("machine", |d| d.machine = Some("tajima".into()));
        let needles = st.catalogs().needle_plan(st.doc.design(), s).unwrap();
        assert_eq!(needles.blocks.len(), s.threads.len());
        // The machine stops one more time, and the thread that comes back has
        // the same needle.
        for (i, a) in s.threads.iter().enumerate() {
            for (j, b) in s.threads.iter().enumerate().skip(i) {
                assert_eq!(a.name == b.name, needles.blocks[i] == needles.blocks[j]);
            }
        }
        // The files, alone, as a batch and as an email.
        st.settings.output.formats = vec!["dst".into(), "pes".into()];
        st.settings.output.films = true;
        st.settings.output.colorway_sheet = true;
        let dir = temp("functions");
        let files = output(&mut st, &dir, "ring").unwrap();
        assert!(files.len() >= 6, "{files:?}");
        let count = |d: &StitchDesign, k| d.records.iter().filter(|r| r.kind == k).count();
        let dst = emb_formats::read_machine("dst", &std::fs::read(dir.join("ring.dst")).unwrap()).unwrap();
        assert_eq!(dst.stitch_count(), s.stitch_count());
        let changes = count(s, StitchKind::ColorChange) + count(s, StitchKind::Stop);
        assert_eq!(
            count(&dst, StitchKind::ColorChange) + count(&dst, StitchKind::Stop),
            changes
        );
        let out = temp("functions-batch");
        let (lines, _) = batch_files(
            &[dir.join("ring.embproj")],
            &out,
            &st.settings.output,
            st.catalogs(),
            None,
            &Default::default(),
        );
        assert!(lines[0].is_ok(), "{lines:?}");
        let bytes = |d: &Path| std::fs::read(d.join("ring.dst")).unwrap();
        assert_eq!(bytes(&dir), bytes(&out));
        let mail = st.email_files().unwrap();
        assert_eq!(mail.len(), 3);
        let sent = emb_formats::read_machine(mail[0].0.rsplit('.').next().unwrap(), &mail[0].1).unwrap();
        assert_eq!(sent.stitch_count(), s.stitch_count());
        // The player goes over the whole plan and tells the note.
        st.toggle_player();
        let stop = s.records.iter().position(|r| r.kind == StitchKind::Stop).unwrap();
        st.cursor = Some(stop);
        assert!(st.cursor_text().unwrap().contains("Put the ring on"));
        for t in [
            crate::viewing::Travel::Object(true),
            crate::viewing::Travel::Color(true),
        ] {
            let before = st.cursor;
            st.travel(t);
            assert!(st.cursor > before);
        }
        std::fs::remove_dir_all(dir).ok();
        std::fs::remove_dir_all(out).ok();
    }

    /// Lettering in more threads (P27, ADR 0297) through each way out of the
    /// program: the machine file, the worksheet as a PDF, a batch, the folder
    /// of a USB stick, the email, a template and a style. All of them have the
    /// colors of the plan.
    #[test]
    fn letters_in_more_threads_are_in_all_outputs() {
        let mut st = state();
        let old: Vec<emb_model::ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        let f = emb_letter::bundled::embroidery("Block Sans").unwrap();
        let mut l = emb_model::Lettering::new(
            "HUMID",
            emb_letter::LetterSource::font_ref(&f),
            15.0,
            emb_geom::Point::ZERO,
        );
        let id = st.doc.edit("letters", |d| {
            old.iter().for_each(|id| drop(d.remove_object(*id)));
            d.threads.clear();
            let own = d.add_thread("Own navy", emb_model::Rgb(20, 30, 90));
            let red = d.add_thread("Letter red", emb_model::Rgb(200, 20, 40));
            let gold = d.add_thread("Letter gold", emb_model::Rgb(210, 170, 10));
            l.edit_mut(0).thread = Some(red);
            l.edit_mut(2).thread = Some(gold);
            l.edit_mut(4).thread = Some(red);
            emb_letter::relayout(&mut l, &f);
            d.add_object(own, emb_model::ObjectKind::Lettering(Box::new(l)))
        });
        let s = st.plan_view().plan.stitches.clone();
        let names = |s: &StitchDesign| s.threads.iter().map(|t| t.color.to_hex()).collect::<Vec<_>>();
        let want = names(&s);
        assert_eq!(want.len(), 3, "{want:?}");
        // The worksheet names each thread.
        for kind in [SheetKind::Worksheet, SheetKind::Approval] {
            let pdf = emb_render::pdf::write(&st.preview_pages(kind), "HUMID");
            let text = String::from_utf8_lossy(&pdf);
            for name in ["Own navy", "Letter red", "Letter gold"] {
                assert!(text.contains(name), "{kind:?} has no {name}");
            }
        }
        // A file with colors and a file with stops only.
        st.settings.output.formats = vec!["dst".into(), "pes".into(), "vp3".into()];
        let dir = temp("letter-threads");
        output(&mut st, &dir, "humid").unwrap();
        let read = |p: &Path| {
            let ext = p.extension().unwrap().to_string_lossy().into_owned();
            emb_formats::read_machine(&ext, &std::fs::read(p).unwrap()).unwrap()
        };
        assert_eq!(names(&read(&dir.join("humid.vp3"))), want);
        assert_eq!(read(&dir.join("humid.pes")).threads.len(), 3);
        let changes = |s: &StitchDesign| {
            let change = |r: &&emb_model::StitchRecord| r.kind == emb_model::StitchKind::ColorChange;
            s.records.iter().filter(change).count()
        };
        assert_eq!(changes(&read(&dir.join("humid.dst"))), 2);
        // A batch of the project gives the same files.
        let out = temp("letter-threads-batch");
        let project = dir.join("humid.embproj");
        let (lines, _) = batch_files(
            std::slice::from_ref(&project),
            &out,
            &st.settings.output,
            st.catalogs(),
            None,
            &Default::default(),
        );
        assert!(lines[0].is_ok(), "{lines:?}");
        for ext in ["dst", "vp3"] {
            assert_eq!(
                names(&read(&out.join(format!("humid.{ext}")))),
                names(&read(&dir.join(format!("humid.{ext}")))),
                "{ext}"
            );
        }
        // The library picture of the project has the colors too.
        let shown = emb_library::read_stitches(&project).unwrap();
        assert_eq!(names(&shown), want);
        // The USB folder.
        let stick = crate::send::Drive {
            mount: temp("letter-threads-usb"),
            label: "STICK".into(),
            free: 1_000_000_000,
            total: 2_000_000_000,
        };
        std::fs::create_dir_all(&stick.mount).unwrap();
        let target = crate::send::SendTarget {
            folder: "Designs".into(),
            ..Default::default()
        };
        assert!(st.send_files_to(&target, &stick, None), "{:?}", st.notice);
        st.wait_jobs();
        let sent: Vec<PathBuf> = std::fs::read_dir(stick.mount.join("Designs"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(names(&read(&sent[0])), want);
        // The email.
        let mail = st.email_files().unwrap();
        let ext = mail[0].0.rsplit('.').next().unwrap();
        assert_eq!(names(&emb_formats::read_machine(ext, &mail[0].1).unwrap()), want);
        // A template with the objects, and a style that does not touch the
        // threads.
        let path = st.save_template(&dir, "humid", true).unwrap();
        st.new_from_template(Some(&path));
        assert!(st.notice.is_none(), "{:?}", st.notice);
        assert_eq!(names(&st.plan_view().plan.stitches.clone()), want);
        let all: Vec<emb_model::ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        assert_eq!(all, [id]);
        st.selection.set(id);
        st.make_properties_current();
        st.apply_current_properties();
        st.new_style("letters");
        assert!(st.doc.design().styles.is_empty(), "lettering makes no style");
        assert_eq!(names(&st.plan_view().plan.stitches.clone()), want);
        // Appliqué: not from lettering, but from its vectors, each with its
        // color.
        st.applique_from_selection();
        assert!(
            !st.doc
                .design()
                .objects()
                .iter()
                .any(|o| matches!(o.kind, emb_model::ObjectKind::Applique { .. }))
        );
        st.convert_to_vectors();
        let vectors: Vec<emb_model::ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        assert_eq!(vectors.len(), 3);
        for (k, v) in vectors.iter().enumerate() {
            st.selection.set(*v);
            st.applique_from_selection();
            let at = st.doc.design().objects().iter().find_map(|o| match &o.kind {
                emb_model::ObjectKind::Applique { params, .. } if st.sel() == [o.id] => params.fabric,
                _ => None,
            });
            assert_eq!(at.map(|c| c.to_hex()).as_ref(), Some(&want[k]));
        }
        for d in [dir, out, stick.mount] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn preview_and_dialog_draw() {
        let mut st = state();
        st.open_output_dialog();
        st.preview = Some(Preview::default());
        let ctx = egui::Context::default();
        for kind in [
            SheetKind::Worksheet,
            SheetKind::Approval,
            SheetKind::Colorways,
            SheetKind::Films,
        ] {
            st.preview = Some(Preview { kind, page: 0 });
            let mut out = ctx.run_ui(Default::default(), |ui| windows(&ui.ctx().clone(), &mut st));
            out.textures_delta.clear();
        }
        assert!(st.output.is_some() && st.preview.is_some());
    }

    #[test]
    fn a_batch_of_a_machine_file_keeps_the_project_beside_it() {
        let mut st = state();
        let dir = temp("batch-same");
        std::fs::create_dir_all(&dir).unwrap();
        st.save_to(&dir.join("rose.embproj"));
        let plan = st.plan_view().plan.stitches.clone();
        std::fs::write(dir.join("rose.dst"), emb_formats::dst::write(&plan, "rose")).unwrap();
        batch_files(
            &[dir.join("rose.dst")],
            &dir,
            &st.settings.output,
            st.catalogs(),
            None,
            &Default::default(),
        );
        let d = project::load(&dir.join("rose.embproj")).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert!(
            d.objects()
                .iter()
                .any(|o| matches!(o.kind, emb_model::ObjectKind::Fill { .. }))
        );
    }

    #[test]
    fn a_waiting_output_job_does_not_write_over_a_newer_save() {
        let mut st = state();
        let dir = temp("late-job");
        let (go, wait) = std::sync::mpsc::channel::<()>();
        st.queue_job(
            "Wait",
            "",
            None,
            None,
            Box::new(move || {
                wait.recv().ok();
                Ok(crate::jobs::JobOutput::default())
            }),
        );
        st.queue_output_design(&dir, "rose", false).unwrap();
        st.doc.edit("Notes", |d| d.notes = "newer".into());
        assert!(st.save());
        go.send(()).unwrap();
        st.wait_jobs();
        let d = project::load(&dir.join("rose.embproj")).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(d.notes, "newer");
    }

    /// An agent saves the project while the job of Output waits: the
    /// question comes (the audit of 2026-12-23), also at a save before it.
    #[test]
    fn a_file_that_an_agent_saved_during_a_job_gets_the_question() {
        for save in [false, true] {
            let mut st = state();
            let dir = temp("agent-during-job");
            let (go, wait) = std::sync::mpsc::channel::<()>();
            let work: crate::jobs::Work = Box::new(move || {
                wait.recv().ok();
                Ok(crate::jobs::JobOutput::default())
            });
            st.queue_job("Wait", "", None, None, work);
            st.queue_output_design(&dir, "rose", false).unwrap();
            let proj = dir.join("rose.embproj");
            let mut theirs = Design::new("rose");
            theirs.notes = "of the agent".into();
            project::save(&theirs, &proj).unwrap();
            if save {
                assert!(!st.save(), "the save waits for the answer");
                assert_eq!(st.file_watch.changed.as_ref(), Some(&proj));
            }
            go.send(()).unwrap();
            st.wait_jobs();
            st.poll_file_changes(std::time::Instant::now() + std::time::Duration::from_secs(60));
            assert_eq!(st.file_watch.changed.as_ref(), Some(&proj));
            assert_eq!(project::load(&proj).unwrap().notes, "of the agent");
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn output_and_export_keep_the_project_of_another_design() {
        let mut st = state();
        let dir = temp("other-project");
        std::fs::create_dir_all(&dir).unwrap();
        let proj = dir.join("rose.embproj");
        let mut other = Design::new("rose");
        other.notes = "other".into();
        project::save(&other, &proj).unwrap();
        assert!(st.queue_output_design(&dir, "rose", false).is_err());
        st.export_to(&dir.join("rose.dst"), crate::export::Format::Dst).unwrap();
        assert!(dir.join("rose.dst").exists());
        assert_eq!(project::load(&proj).unwrap().notes, "other");
        assert!(st.file_path.is_none(), "the design is not saved");
        // The user permits it.
        st.queue_output_design(&dir, "rose", true).unwrap();
        st.wait_jobs();
        assert_ne!(project::load(&proj).unwrap().notes, "other");
        // An export in another folder writes its own copy again.
        let usb = dir.join("usb");
        std::fs::create_dir_all(&usb).unwrap();
        // Output in a second folder: the file of before is still of this tab.
        st.queue_output_design(&dir.join("second"), "rose", false).unwrap();
        st.queue_output_design(&dir, "rose", false).unwrap();
        st.wait_jobs();
        st.export_to(&usb.join("rose.dst"), crate::export::Format::Dst).unwrap();
        st.doc.edit("Notes", |d| d.notes = "newer".into());
        st.export_to(&usb.join("rose.dst"), crate::export::Format::Dst).unwrap();
        assert_eq!(project::load(&usb.join("rose.embproj")).unwrap().notes, "newer");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_batch_gives_two_files_of_one_name_two_names() {
        let mut st = state();
        let dir = temp("batch-two");
        let (a, b, out) = (dir.join("a"), dir.join("b"), dir.join("out"));
        for d in [&a, &b] {
            std::fs::create_dir_all(d).unwrap();
            st.save_to(&d.join("rose.embproj"));
        }
        let (lines, _) = batch_files(
            &[a.join("rose.embproj"), b.join("rose.embproj")],
            &out,
            &st.settings.output,
            st.catalogs(),
            None,
            &Default::default(),
        );
        assert!(lines.iter().all(Result::is_ok), "{lines:?}");
        assert!(out.join("rose.embproj").exists() && out.join("rose (2).embproj").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// A worksheet in Japanese as a PDF, to look at in a PDF reader: the
/// Japanese text is in a font of the reader (`emb_render::pdf`).
#[cfg(test)]
mod japanese_sheet {
    use emb_model::{HoopCatalog, MachineCatalog};

    use crate::app::AppState;

    fn pdf() -> Vec<u8> {
        crate::i18n::set_language("ja");
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.start_on_machine("husqvarna_topaz20", None);
        st.add_sample_objects();
        let pages = st.preview_pages(crate::output::SheetKind::Worksheet);
        crate::i18n::set_language("en");
        emb_render::pdf::write(&pages, "生産作業シート")
    }

    #[test]
    fn the_japanese_worksheet_has_its_text_in_the_japanese_font() {
        let pdf = String::from_utf8_lossy(&pdf()).into_owned();
        assert!(pdf.contains("/UniJIS-UCS2-H"), "the Japanese font");
        // ステッチ (stitches), as the numbers of its characters.
        assert!(pdf.contains("30B930C630C330C1"), "a Japanese label");
        // No line of text is all question marks.
        assert!(!pdf.contains("(????"), "text that the PDF cannot show");
    }

    /// Run it by hand, then open `target/window-pictures/worksheet.ja.pdf`.
    #[test]
    #[ignore = "writes a PDF to look at"]
    fn write_japanese_worksheet() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("target")
            .join("window-pictures");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("worksheet.ja.pdf"), pdf()).unwrap();
    }
}
