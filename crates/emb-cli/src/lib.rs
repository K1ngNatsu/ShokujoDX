//! Command-line tools: convert machine files, stitch designs, and write the
//! test corpus. The `emb-cli` binary is a thin wrapper around these functions.
#![forbid(unsafe_code)]

pub mod bench;
pub mod content;
pub mod corpus;
pub mod fontaudit;
pub mod letter_faults;
pub mod lettering_bench;
pub mod mcp;
pub mod shapes_sheet;
pub mod view;

use std::path::Path;

use emb_model::{Design, MachineCatalog, StitchDesign, StitchKind, project};
use emb_stitch::{PlanOptions, StitchCache, StitchPlan, build_plan};

/// A file that was read: a design with objects, or a machine file with stitches only.
#[derive(Debug)]
pub enum Input {
    Design(Box<Design>),
    /// The stitches of a machine file, and the needle of each color block
    /// (TBF and U01 files; else empty).
    Stitches(StitchDesign, Vec<u8>),
}

/// The design of a machine file, with its needles as pins (as the program
/// opens it, ADR 0063).
pub(crate) fn design_of_file(s: &StitchDesign, needles: &[u8], name: &str) -> Design {
    let mut d = emb_model::design_from_stitches(s, name);
    d.pin_block_needles(needles);
    d
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "design".into())
}

/// The outlines of the objects of `path` (a project, or artwork that stays
/// artwork) as SVG, PDF, EPS, DXF or EMF, by the type `ext`.
pub fn write_artwork(path: &Path, ext: &str) -> Result<Vec<u8>, String> {
    let from = extension(path);
    let design = if from == project::FILE_EXTENSION {
        project::load(path).map_err(|e| e.to_string())?
    } else {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let import = emb_formats::artwork::import_artwork(&from, &bytes, true).map_err(|e| e.to_string())?;
        for w in &import.warnings {
            eprintln!("warning: {w}");
        }
        import.to_design(&stem(path))
    };
    match ext {
        "svg" => emb_render::svg::outlines(&design).map(String::into_bytes),
        "pdf" | "eps" | "dxf" | "emf" => {
            emb_formats::artwork_out::write(ext, &emb_render::svg::outline_shapes(&design))
        }
        other => return Err(format!("unknown artwork type .{other} (use svg, pdf, eps, dxf or emf)")),
    }
    .ok_or_else(|| "the design has no shapes to write".to_string())
}

/// Reads a project file (`.embproj`), artwork (`.svg`, `.pdf`, `.dxf` and
/// others: `emb_formats::artwork::ARTWORK_EXTENSIONS`) or a machine file
/// (`emb_formats::READ_EXTENSIONS`).
pub fn read_input(path: &Path) -> Result<Input, String> {
    let ext = extension(path);
    if ext == project::FILE_EXTENSION {
        return project::load(path)
            .map(|d| Input::Design(Box::new(d)))
            .map_err(|e| e.to_string());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    match ext.as_str() {
        e if emb_formats::artwork::ARTWORK_EXTENSIONS.contains(&e) => {
            let import = emb_formats::artwork::import_artwork(e, &bytes, false).map_err(|e| e.to_string())?;
            for w in &import.warnings {
                eprintln!("warning: {w}");
            }
            Ok(Input::Design(Box::new(import.to_design(&stem(path)))))
        }
        e if emb_formats::READ_EXTENSIONS.contains(&e) => emb_library::read_machine_file(path)
            .map(|s| Input::Stitches(s, emb_formats::read_needles(e, &bytes)))
            .map_err(|e| format!("{}: {e}", path.display())),
        _ => Err(format!(
            "{}: unknown input type (use .embproj, .svg or other artwork, or .{})",
            path.display(),
            emb_formats::READ_EXTENSIONS.join(", .")
        )),
    }
}

/// Sets the fabric of a design (see `emb_model::fabric`): the satin and
/// fill objects change with it. Machine files have no stitch settings; the
/// fabric changes nothing for them.
pub fn set_fabric(input: &mut Input, id: &str) -> Result<(), String> {
    let catalog = emb_model::FabricCatalog::builtin();
    if catalog.get(id).is_none() {
        let ids: Vec<&str> = catalog.fabrics.iter().map(|f| f.id.as_str()).collect();
        return Err(format!("unknown fabric {id:?} (use one of: {})", ids.join(", ")));
    }
    match input {
        Input::Design(d) => {
            d.set_fabric(&catalog, Some(id), true);
            Ok(())
        }
        Input::Stitches(..) => {
            Err("--fabric needs a project or SVG file: a machine file has no stitch settings".into())
        }
    }
}

/// The fabric presets as lines of text: id, name, backing and topping.
pub fn fabric_list() -> String {
    let mut out = String::new();
    for f in emb_model::FabricCatalog::builtin().fabrics {
        out.push_str(&format!(
            "{:<8} {}
         backing: {}
",
            f.id, f.name, f.backing
        ));
        if let Some(t) = &f.topping {
            out.push_str(&format!(
                "         topping: {t}
"
            ));
        }
    }
    out
}

/// Stitch plan options: the machine `machine`, else the design's machine, else the defaults.
pub fn plan_options(design: &Design, machine: Option<&str>) -> Result<PlanOptions, String> {
    let catalog = MachineCatalog::builtin();
    match machine.or(design.machine.as_deref()) {
        Some(id) => catalog.get(id).map(PlanOptions::for_machine).ok_or_else(|| {
            let own = if id.starts_with("my_") {
                ": it is one of My Machines, which only the program knows (give --machine)"
            } else {
                ""
            };
            format!("unknown machine {id:?}{own}")
        }),
        None => Ok(PlanOptions::default()),
    }
}

pub fn plan(design: &Design, opts: &PlanOptions) -> StitchPlan {
    build_plan(design, opts, &mut StitchCache::default())
}

/// Stitches of an input: the stitch plan of a design, or the stitches of a machine file.
pub fn stitches(input: &Input, machine: Option<&str>) -> Result<(StitchDesign, Vec<String>), String> {
    match input {
        Input::Design(d) => {
            let p = plan(d, &plan_options(d, machine)?);
            let warnings = p.warnings.iter().map(|w| w.message.clone()).collect();
            Ok((p.stitches, warnings))
        }
        Input::Stitches(s, _) => Ok((s.clone(), Vec::new())),
    }
}

/// Writes a machine file. The type comes from the extension
/// (`emb_formats::WRITE_EXTENSIONS`). `.json` writes the stitch list as JSON,
/// for checks in other tools; `.svg` writes the design picture.
pub fn write_output(s: &StitchDesign, path: &Path) -> Result<(), String> {
    write_output_with(s, path, None, None)
}

/// The stitches of a machine file, or the records of the stitch objects
/// of a design (ADR 0172), for the check and the fix of a machine file.
pub fn file_stitches(input: &Input) -> Result<StitchDesign, String> {
    match input {
        Input::Stitches(s, _) => Ok(s.clone()),
        Input::Design(d) => {
            let ids: Vec<emb_model::ObjectId> = d
                .objects()
                .iter()
                .filter(|o| matches!(o.kind, emb_model::ObjectKind::Stitches { .. }))
                .map(|o| o.id)
                .collect();
            if ids.is_empty() {
                return Err("the design has no stitch objects (a machine file opened as stitches)".into());
            }
            Ok(emb_model::records_of_stitch_objects(d, &ids).0)
        }
    }
}

/// The stitch lengths and the trim distance for the check and the fix of
/// `input`: of the machine `machine` (an id of the built-in machines), else
/// of the machine of a design, else the defaults of the stitch plan; with
/// the trim distance of a design, as the program checks stitch objects.
pub fn file_check_options(input: &Input, machine: Option<&str>) -> Result<emb_stitch::PlanOptions, String> {
    match input {
        Input::Design(d) => Ok(plan_options(d, machine)?.for_design(d)),
        Input::Stitches(..) => plan_options(&Design::new(""), machine),
    }
}

/// The setting of test swatches with the name `name` (`stitch length`,
/// `stitch-length` or `stitch_length`; any case).
pub fn swatch_setting_named(name: &str) -> Option<emb_letter::swatch::SwatchSetting> {
    let key = |s: &str| s.to_lowercase().replace([' ', '_'], "-");
    emb_letter::swatch::SwatchSetting::ALL
        .into_iter()
        .find(|s| key(s.name()) == key(name))
}

/// Test swatches (ADR 0170) of the objects `ids` of `design` (all if
/// empty): `copies` copies with the values from `from` to `to` (not needed
/// for underlay), in the field of the hoop of the design, with labels in
/// the bundled label font. `emb-cli swatch` and the MCP server use it.
pub fn swatch_design(
    design: &Design,
    ids: &[emb_model::ObjectId],
    setting: emb_letter::swatch::SwatchSetting,
    from: Option<f64>,
    to: Option<f64>,
    copies: usize,
) -> Result<emb_letter::swatch::Swatches, String> {
    use emb_letter::swatch::{SwatchSetting, SwatchSpec};
    let (from, to) = match (setting, from, to) {
        (SwatchSetting::Underlay, _, _) => (0.0, 0.0),
        (_, Some(f), Some(t)) => (f, t),
        _ => return Err("swatches need the values from and to".into()),
    };
    let all: Vec<emb_model::ObjectId>;
    let ids = if ids.is_empty() {
        all = design.objects().iter().map(|o| o.id).collect();
        &all[..]
    } else {
        ids
    };
    let field = match &design.hoop.selection {
        emb_model::HoopSelection::Preset { id } => emb_model::HoopCatalog::builtin()
            .get(id)
            .map(|h| (h.width_mm, h.height_mm)),
        emb_model::HoopSelection::OpenField => None,
    };
    let spec = SwatchSpec {
        setting,
        from,
        to,
        copies,
        field,
    };
    let label = emb_letter::bundled::embroidery(emb_letter::sheet::LABEL_FONT);
    emb_letter::swatch::swatches(
        design,
        ids,
        &spec,
        label.as_ref().map(|l| l as &dyn emb_letter::source::LetterSource),
        &|v| format!("{v:.2} mm"),
    )
}

/// The fixes of a list such as `join,short,long,jumps,locks`.
pub fn parse_fixes(list: &str) -> Result<emb_art::file_check::Fixes, String> {
    let mut f = emb_art::file_check::Fixes::NONE;
    for name in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        match name {
            "join" => f.join = true,
            "short" => f.short = true,
            "long" => f.long = true,
            "jumps" => f.jumps = true,
            "locks" => f.locks = true,
            other => return Err(format!("unknown fix {other:?} (join, short, long, jumps, locks)")),
        }
    }
    Ok(f)
}

/// The text of a check of a machine file (ADR 0172): for each fault, its
/// number, its name and its first places (mm).
pub fn check_report(c: &emb_art::file_check::FileCheck) -> String {
    use emb_art::file_check::Fault;
    if c.is_empty() {
        return "no faults\n".into();
    }
    let mut out = String::new();
    for f in Fault::ALL {
        let found: Vec<_> = c.found.iter().filter(|x| x.fault == f).collect();
        if found.is_empty() {
            continue;
        }
        out.push_str(&format!("{}: {} ({})\n", f.key(), found.len(), f.cli_text()));
        for x in found.iter().take(5) {
            if x.length_mm > 0.0 {
                out.push_str(&format!("  at {:.1}, {:.1}: {:.2} mm\n", x.at.x, x.at.y, x.length_mm));
            } else {
                out.push_str(&format!("  at {:.1}, {:.1}\n", x.at.x, x.at.y));
            }
        }
        if found.len() > 5 {
            out.push_str(&format!("  and {} more\n", found.len() - 5));
        }
    }
    out
}

/// As [`write_output`], with the encoding settings of the machine (the trim
/// code of DST and TAP files) and the needles of `input`, whose stitches `s`
/// are: the pins of a design, or the needles that a TBF or U01 file has.
/// `machine`: an id of the built-in machines, else the machine of the design.
pub fn write_output_for(input: &Input, s: &StitchDesign, path: &Path, machine: Option<&str>) -> Result<(), String> {
    use emb_model::needles;
    let id = machine.or(match input {
        Input::Design(d) => d.machine.as_deref(),
        Input::Stitches(..) => None,
    });
    let catalog = MachineCatalog::builtin();
    let machine = id.and_then(|m| catalog.get(m));
    let plan = |d: &Design| machine.and_then(|m| needles::plan_for(d, s, m, None));
    let plan = match input {
        Input::Design(d) => plan(d),
        Input::Stitches(file, n) => needles::needles_of_file(file, n, s)
            .and_then(|blocks| {
                let count = machine.and_then(|m| emb_model::NeedleSetup::count_for(None, m));
                emb_model::NeedlePlan::of_blocks(blocks, count)
            })
            .or_else(|| plan(&Design::new(""))),
    };
    write_output_with(s, path, machine, plan.as_ref())
}

/// As [`write_output`], with a machine and a needle plan (ADR 0063).
pub fn write_output_with(
    s: &StitchDesign,
    path: &Path,
    machine: Option<&emb_model::MachineProfile>,
    needles: Option<&emb_model::NeedlePlan>,
) -> Result<(), String> {
    let ext = extension(path);
    let date = chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
    let bytes = match ext.as_str() {
        "json" => serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?,
        "svg" => emb_render::svg::picture(&emb_render::segments(s), &[], 0.4, 2.0, None).into_bytes(),
        e => emb_formats::write_machine_with(e, s, &stem(path), &date, machine, needles).ok_or_else(|| {
            if emb_formats::WRITE_EXTENSIONS.contains(&e)
                && let Some(why) = emb_formats::why_not_written(e, s, machine)
            {
                return format!("{}: {why}", path.display());
            }
            format!(
                "{}: unknown output type (use .{}, .json or .svg)",
                path.display(),
                emb_formats::WRITE_EXTENSIONS.join(", .")
            )
        })?,
    };
    emb_geom::file::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// What the file `path` of `input` does not have of the design or of the
/// settings of the machine (ADR 0333).
pub fn notes_for(input: &Input, path: &Path, machine: Option<&str>) -> Vec<String> {
    let Input::Design(d) = input else { return Vec::new() };
    let catalog = MachineCatalog::builtin();
    let profile = machine.or(d.machine.as_deref()).and_then(|m| catalog.get(m));
    emb_formats::file_notes(&extension(path), d, profile)
}

/// FNV-1a hash of all records, with positions rounded to 0.001 mm. Golden
/// tests compare it, so that any change of the stitches shows.
pub fn fingerprint(s: &StitchDesign) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for r in &s.records {
        eat(&[r.kind as u8]);
        eat(&((r.pos.x * 1000.0).round() as i64).to_le_bytes());
        eat(&((r.pos.y * 1000.0).round() as i64).to_le_bytes());
    }
    for t in &s.threads {
        eat(&[t.color.0, t.color.1, t.color.2]);
    }
    h
}

/// Longest stitch between two needle points sewn one after another, in mm.
pub fn longest_stitch(s: &StitchDesign) -> f64 {
    let mut longest: f64 = 0.0;
    let mut prev = None;
    for r in &s.records {
        match r.kind {
            StitchKind::Stitch => {
                if let Some(p) = prev {
                    longest = longest.max(r.pos.distance(p));
                }
                prev = Some(r.pos);
            }
            _ => prev = None,
        }
    }
    longest
}

/// A short text summary of a stitch list, the same on all platforms.
pub fn summary(s: &StitchDesign) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "stitches: {}\njumps: {}\ntrims: {}\ncolors: {}\n",
        s.stitch_count(),
        s.jump_count(),
        s.trim_count(),
        s.color_count()
    ));
    if let Some(b) = s.extents() {
        out.push_str(&format!(
            "extents: x {:.1} .. {:.1}, y {:.1} .. {:.1} (size {:.1} x {:.1} mm)\n",
            b.min.x,
            b.max.x,
            b.min.y,
            b.max.y,
            b.width(),
            b.height()
        ));
    }
    out.push_str(&format!("longest stitch: {:.2} mm\n", longest_stitch(s)));
    let colors: Vec<String> = s.threads.iter().map(|t| t.color.to_hex()).collect();
    out.push_str(&format!("threads: {}\n", colors.join(" ")));
    out.push_str(&format!("fingerprint: {:016x}\n", fingerprint(s)));
    out
}

/// The thread use and the density of `s` (P11 Milestone 1), for
/// `emb-cli stitch`. Not in [`summary`]: the golden snapshots are the summary.
pub fn production(s: &StitchDesign, thickness_mm: f64) -> String {
    use emb_model::thread_use::{length_text, thread_use};
    let u = thread_use(s, thickness_mm);
    let colors: Vec<String> = u.colors.iter().map(|c| length_text(c.top_mm)).collect();
    let mut out = format!(
        "top thread: {} ({})
bobbin thread: {}
",
        length_text(u.top_mm),
        colors.join(", "),
        length_text(u.bobbin_mm)
    );
    if let Some(m) = emb_render::density::DensityMap::of(s) {
        let limit = emb_render::density::DEFAULT_LIMIT;
        let spots = m.hot_spots(limit);
        out.push_str(&format!(
            "density: up to {:.1} layers, {} places over {limit:.1}
",
            m.max_layers(),
            spots.len()
        ));
        for h in spots.iter().take(10) {
            out.push_str(&format!(
                "  {:.1} layers on {:.0} mm² at {:.1}, {:.1}
",
                h.max_layers, h.area_mm2, h.peak.x, h.peak.y
            ));
        }
    }
    out
}

/// The settings of `emb-cli quote` (ADR 0064).
#[derive(Debug, Clone, Default)]
pub struct QuoteOptions {
    pub list: emb_model::quote::PriceList,
    pub order: emb_model::quote::Order,
    pub currency: String,
    /// The heads of the machine, if not the heads of its profile.
    pub heads: Option<u32>,
}

/// The quote of an order of `input` (ADR 0064) and its run time on the
/// machine (`None` with no machine). The sew time of one piece has the
/// thread changes of a multi-needle machine.
pub fn quote(
    input: &Input,
    machine: Option<&str>,
    o: &QuoteOptions,
) -> Result<(emb_model::quote::Quote, Option<emb_model::quote::RunTime>, StitchDesign), String> {
    use emb_model::quote::{Piece, quote, run_time};
    let (s, _) = stitches(input, machine)?;
    let q = quote(&o.list, Piece::of(&s), &o.order);
    let catalog = MachineCatalog::builtin();
    let id = machine.or(match input {
        Input::Design(d) => d.machine.as_deref(),
        Input::Stitches(..) => None,
    });
    let run = id.and_then(|id| catalog.get(id)).map(|m| {
        let mut t = m.sew_times();
        if let Some(h) = o.heads {
            t.heads = h.clamp(1, emb_model::machine::MAX_HEADS);
        }
        let changes = match input {
            Input::Design(d) => emb_model::needles::plan_for(d, &s, m, None).map_or(0, |p| p.changes.len()),
            Input::Stitches(..) => 0,
        };
        run_time(&t, t.minutes_of(&s, changes), q.quantity)
    });
    Ok((q, run, s))
}

/// A quote as text: one line for each line of the price, the total, and
/// the run time.
pub fn quote_text(q: &emb_model::quote::Quote, run: Option<&emb_model::quote::RunTime>, currency: &str) -> String {
    use emb_model::quote::{duration_text, money_text};
    let mut out = String::new();
    for l in &q.lines {
        let each = if l.kind.per_piece() {
            format!("{} × {}", l.quantity, money_text(currency, l.each))
        } else {
            String::new()
        };
        out.push_str(&format!(
            "{:<36}{:>18}{:>14}
",
            l.kind.label(),
            each,
            money_text(currency, l.amount)
        ));
    }
    out.push_str(&format!(
        "{:<54}{:>14}
",
        "Total",
        money_text(currency, q.total)
    ));
    out.push_str(&format!(
        "{} pieces, {} for each piece
",
        q.quantity,
        money_text(currency, q.each)
    ));
    if let Some(r) = run {
        out.push_str(&format!(
            "run time: {} on {} heads, {} cycles, {:.1} pieces in an hour{}
",
            duration_text(r.minutes),
            r.heads,
            r.cycles,
            r.pieces_per_hour,
            if r.operator_bound {
                " (the operator sets the speed)"
            } else {
                ""
            }
        ));
    }
    out
}

/// Parses `--set name=value` for a script: a number, `true`, `false`, or a
/// text.
pub fn script_input(s: &str) -> Result<(String, emb_script::InputValue), String> {
    use emb_script::InputValue;
    let (k, v) = s.split_once('=').ok_or("--set needs name=value")?;
    let value = match v.trim() {
        "true" => InputValue::Bool(true),
        "false" => InputValue::Bool(false),
        t => match t.parse::<f64>() {
            Ok(n) if n.is_finite() => InputValue::Number(n),
            _ => InputValue::Text(t.to_string()),
        },
    };
    Ok((k.trim().to_string(), value))
}

/// Runs script `src` on `input` (a machine file becomes a design first)
/// with the inputs `inputs` (ADR 0067). Returns the outcome; the caller
/// saves the design if it changed.
pub fn run_script(
    src: &str,
    input: Input,
    name: &str,
    inputs: &std::collections::BTreeMap<String, emb_script::InputValue>,
    machine: Option<&str>,
) -> Result<emb_script::Outcome, String> {
    let mut design = match input {
        Input::Design(d) => *d,
        Input::Stitches(s, n) => design_of_file(&s, &n, name),
    };
    if let Some(m) = machine {
        design.machine = Some(m.to_string());
    }
    let catalog = MachineCatalog::builtin();
    let profile = design.machine.as_deref().and_then(|m| catalog.get(m));
    emb_script::run(src, &design, &[], inputs, profile, &emb_script::Limits::default()).map_err(|e| e.to_string())
}

/// The lace check of a free-standing lace design (`emb_stitch::lace`): the
/// loose parts, or `None` if the design is not lace.
pub fn lace_report(design: &Design, machine: Option<&str>) -> Result<Option<String>, String> {
    if !emb_stitch::lace::is_lace(design, &emb_model::FabricCatalog::builtin()) {
        return Ok(None);
    }
    let p = plan(design, &plan_options(design, machine)?);
    let loose = emb_stitch::lace::loose_parts(design, &p);
    let mut out = format!(
        "lace: {} loose parts
",
        loose.len()
    );
    for l in &loose {
        out.push_str(&format!(
            "  object {}: {:.0} mm of thread at {:.1}, {:.1}
",
            l.object.0, l.length_mm, l.center.x, l.center.y
        ));
    }
    Ok(Some(out))
}

/// What `output` writes for each design.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputOptions {
    /// Machine formats by extension. Empty: the default format of the machine.
    pub formats: Vec<String>,
    pub worksheet: bool,
    pub approval: bool,
    /// The colorway sheet and the color films (PDF).
    pub colorways: bool,
    pub films: bool,
    pub picture: bool,
    /// The design picture as SVG.
    pub svg: bool,
    pub paper: emb_render::page::Paper,
    /// A fabric id for all designs. For a machine file it is only shown on the sheets.
    pub fabric: Option<String>,
    /// The barcode (the file name) on the production worksheet.
    pub barcode: emb_render::barcode::BarcodeKind,
    /// For a design with rhinestones: the template (SVG and PDF), and the
    /// clearance of its holes in mm.
    pub stone_template: bool,
    pub stone_clearance_mm: f64,
    /// One template file, or a file for each color or kind of stone.
    pub stone_files: emb_model::bling::TemplateFiles,
    /// For a design with appliqué: the pattern sheet (PDF), and its numbers
    /// on the worksheet (ADR 0306).
    pub pattern: bool,
    /// The PNG picture with the flat thread look (else the 3D thread look,
    /// with the texture of the fabric under a background color).
    pub flat_picture: bool,
    /// The dots for each inch of the PNG picture (72 to 600; ADR 0130).
    pub picture_dpi: u32,
    /// The PNG picture with no background (for a web shop).
    pub clear_picture: bool,
    /// The sew-out animation (GIF).
    pub sewout_gif: bool,
    /// Writes over a project file in the folder that is another design (else
    /// that file stays, and it is not in the list of the files; ADR 0250).
    pub replace: bool,
}

impl OutputOptions {
    /// The pixels for each mm of the PNG picture.
    pub fn picture_px_per_mm(&self) -> f64 {
        f64::from(self.picture_dpi.clamp(MIN_DPI, MAX_DPI)) / 25.4
    }
}

/// The dots for each inch of a picture: the least, the most and the
/// default (10 pixels for each mm).
pub const MIN_DPI: u32 = 72;
pub const MAX_DPI: u32 = 600;
pub const DEFAULT_DPI: u32 = 254;

/// The files of the hoopings of `design`: the stitches of each hooping with
/// its number, turned and centered as the program writes them. Empty if the
/// design has no hoopings: it is one file. A hooping with no stitches is not
/// in the list. `machine`: as for [`stitches`].
pub fn hooping_files(design: &Design, machine: Option<&str>) -> Result<Vec<HoopingFile>, String> {
    let hoops = emb_model::HoopCatalog::builtin();
    let outs = match &design.hooping {
        // The hoops of the test designs are not in the list of the program.
        Some(l) if hoops.get(&l.hoop).is_none() => match corpus::hoop(&l.hoop) {
            Some(h) => design.hoopings(&h),
            None => {
                return Err(format!(
                    "the hoop {:?} of the hoopings is not a built-in hoop: write the files with the program",
                    l.hoop
                ));
            }
        },
        _ => design.hoopings_of(&hoops)?,
    };
    let opts = plan_options(design, machine)?;
    Ok(outs
        .into_iter()
        .enumerate()
        .map(|(k, h)| HoopingFile {
            number: k + 1,
            stitches: plan(&h.design, &opts).stitches,
            design: h.design,
            warnings: h.warnings,
        })
        .filter(|f| f.stitches.stitch_count() > 0)
        .collect())
}

/// One hooping of a design (see [`hooping_files`]).
pub struct HoopingFile {
    /// From 1.
    pub number: usize,
    pub design: Design,
    pub stitches: StitchDesign,
    pub warnings: Vec<String>,
}

/// A file that [`convert`] wrote, and its stitches.
pub type Written = (std::path::PathBuf, StitchDesign);

/// The files of `emb-cli convert`: the file `output`, or for a design in
/// hoopings a machine file for each of them (`name_1.dst`, `name_2.dst`, …).
/// A picture (.svg) and a stitch list (.json) have all of the design. Returns
/// the files with their stitches, and the messages for the user.
pub fn convert(input: &Input, output: &Path, machine: Option<&str>) -> Result<(Vec<Written>, Vec<String>), String> {
    let (s, mut notes) = stitches(input, machine)?;
    let ext = extension(output);
    let hoopings = match input {
        Input::Design(d) if ["svg", "json"].contains(&ext.as_str()) => {
            let n = d.hooping.as_ref().map_or(0, |l| l.hoopings.len());
            if n > 0 {
                notes.push(format!(
                    "the design has {n} hoopings: the .{ext} file has all of the design in one piece (a machine \
                     format gets a file for each hooping)"
                ));
            }
            Vec::new()
        }
        Input::Design(d) => {
            let catalog = MachineCatalog::builtin();
            let profile = machine.or(d.machine.as_deref()).and_then(|m| catalog.get(m));
            notes.extend(emb_formats::file_notes(&ext, d, profile));
            hooping_files(d, machine)?
        }
        Input::Stitches(..) => Vec::new(),
    };
    if hoopings.is_empty() {
        write_output_for(input, &s, output, machine)?;
        return Ok((vec![(output.to_path_buf(), s)], notes));
    }
    let mut files = Vec::new();
    for h in hoopings {
        let path = output.with_file_name(format!("{}_{}.{ext}", stem(output), h.number));
        notes.extend(h.warnings);
        write_output_for(&Input::Design(Box::new(h.design)), &h.stitches, &path, machine)?;
        files.push((path, h.stitches));
    }
    Ok((files, notes))
}

/// The project file `path` is there, and it is not `design`: a save there
/// would replace work of the user (ADR 0250).
pub fn is_other_design(path: &Path, design: &Design) -> bool {
    path.exists() && std::fs::read_to_string(path).ok() != Some(project::to_string(design))
}

/// Writes the output files of one input (a project, artwork or machine file)
/// to `dir` as `<name>.*`: machine files, the project file, and the sheets
/// and picture that `o` asks for. A design in hoopings has a machine file for
/// each of them, `<name>_1.*`, `<name>_2.*`, …, and their warnings go to
/// stderr. Returns the files and the sheet data (for CSV).
pub fn output(
    input: &Path,
    dir: &Path,
    machine: Option<&str>,
    o: &OutputOptions,
) -> Result<(Vec<std::path::PathBuf>, emb_render::sheet::SheetData), String> {
    use emb_render::sheet;
    let name = stem(input);
    let source = std::fs::canonicalize(input).ok();
    // The input stays as it is: only a project with no change can be there.
    let free = |p: &Path| -> Result<(), String> {
        if source.is_some() && std::fs::canonicalize(p).ok() == source {
            return Err(format!(
                "{}: the output would write over the input (use another folder)",
                p.display()
            ));
        }
        Ok(())
    };
    let changes = o.fabric.is_some() || machine.is_some();
    let mut input = match read_input(input)? {
        Input::Stitches(s, n) => Input::Design(Box::new(design_of_file(&s, &n, &name))),
        i => i,
    };
    if let Some(f) = &o.fabric {
        set_fabric(&mut input, f)?;
    }
    let Input::Design(design) = input else {
        unreachable!("machine files are designs here")
    };
    let mut design = *design;
    if let Some(m) = machine {
        design.machine = Some(m.to_string());
    }
    let opts = plan_options(&design, None)?;
    let p = plan(&design, &opts);
    let catalog = MachineCatalog::builtin();
    let profile = design.machine.as_deref().and_then(|m| catalog.get(m));
    let mut formats: Vec<String> = o.formats.clone();
    if formats.is_empty() {
        formats.push(profile.map_or("dst".into(), |m| m.default_format.clone()));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut files = Vec::new();
    // A design of rhinestones only has no machine file.
    let needles = profile.and_then(|m| emb_model::needles::plan_for(&design, &p.stitches, m, None));
    let hoopings = hooping_files(&design, None)?;
    for ext in &formats {
        for w in emb_formats::file_notes(ext, &design, profile) {
            eprintln!("{name}: note: {w}");
        }
    }
    for h in &hoopings {
        for w in &h.warnings {
            eprintln!("{name}: warning: {w}");
        }
        let needles = profile.and_then(|m| emb_model::needles::plan_for(&h.design, &h.stitches, m, None));
        for ext in &formats {
            let path = dir.join(format!("{name}_{}.{ext}", h.number));
            free(&path)?;
            write_output_with(&h.stitches, &path, profile, needles.as_ref())?;
            files.push(path);
        }
    }
    let one = hoopings.is_empty() && p.stitches.stitch_count() > 0;
    for ext in formats.iter().filter(|_| one) {
        let path = dir.join(format!("{name}.{ext}"));
        free(&path)?;
        write_output_with(&p.stitches, &path, profile, needles.as_ref())?;
        files.push(path);
    }
    let proj = dir.join(format!("{name}.{}", project::FILE_EXTENSION));
    if changes {
        free(&proj)?;
    }
    // The project of another design stays (ADR 0250).
    let of_input = source.is_some() && std::fs::canonicalize(&proj).ok() == source;
    if of_input || o.replace || !is_other_design(&proj, &design) {
        project::save(&design, &proj).map_err(|e| e.to_string())?;
        files.push(proj);
    }

    let mut data = sheet::SheetData::from_stitches(&design.name, &p.stitches);
    if let Some(plan) = &needles {
        data.set_needles(plan);
    }
    data.machine = profile.map(|m| m.name.clone());
    data.minutes = profile.map(|m| {
        m.sew_times().minutes(
            data.stitches,
            data.colors.len().saturating_sub(1),
            data.trims,
            data.stops,
        )
    });
    let hoop = match &design.hoop.selection {
        emb_model::HoopSelection::Preset { id } => {
            Some((id.clone(), emb_model::HoopCatalog::builtin().get(id).cloned()))
        }
        emb_model::HoopSelection::OpenField => None,
    };
    data.hoop = hoop
        .as_ref()
        .map(|(id, h)| h.as_ref().map_or(id.clone(), |h| h.name.clone()));
    data.hoop_layout = hoop
        .and_then(|(_, h)| h)
        .and_then(|h| sheet::HoopLayout::new(&h, &design, &p.stitches));
    if let Some(f) = design
        .fabric
        .as_deref()
        .and_then(|id| emb_model::FabricCatalog::builtin().get(id).cloned())
    {
        data.set_thread_use(&p.stitches, f.thickness_mm);
        data.topping = f.topping_for(&design).map(str::to_string);
        data.fabric = Some(f.name);
        data.backing = Some(f.backing);
    }
    data.stop_notes = p.stop_notes(&design);
    data.set_not_thread(&design);
    if design.hooping.is_some() && !data.cords.is_empty() {
        let hoopings = design.hoopings_of(&emb_model::HoopCatalog::builtin());
        data.set_cords_of_hoopings(&hoopings.unwrap_or_default());
    }
    data.notes = design.notes.clone();
    data.order = design.order.clone();
    data.status = design.status;
    data.tags = design.tags.clone();
    data.set_background(&design);
    if o.stone_template && design.stone_template(o.stone_clearance_mm).is_some() {
        for ext in ["svg", "pdf"] {
            let p = dir.join(format!("{name} template.{ext}"));
            // The template on paper is one file with all stones.
            let how = if ext == "pdf" {
                Default::default()
            } else {
                o.stone_files
            };
            files.extend(write_stone_templates(&design, &p, o.stone_clearance_mm, how, o.paper)?.0);
        }
    }
    if o.pattern {
        data.fabric_pieces = emb_render::pattern_sheet::pieces(&design);
        let shown = if design.name.is_empty() { &name } else { &design.name };
        let (pages, large) = emb_render::pattern_sheet::pattern_sheets(&data.fabric_pieces, shown, o.paper);
        if !large.is_empty() {
            eprintln!("{name}: too large for the pattern sheet: piece {large:?}");
        }
        if !pages.is_empty() {
            let p = dir.join(format!("{name} pattern.pdf"));
            free(&p)?;
            emb_geom::file::write(&p, emb_render::pdf::write(&pages, shown))
                .map_err(|e| format!("{}: {e}", p.display()))?;
            files.push(p);
        }
    }
    data.process_steps = sheet::process_steps(&design, &name);
    data.date = chrono::Local::now().format("%Y-%m-%d").to_string();
    data.files = files
        .iter()
        .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    data.barcode = (o.barcode != emb_render::barcode::BarcodeKind::None).then(|| (o.barcode, data.barcode_text(&name)));
    let mut write = |path: std::path::PathBuf, bytes: Vec<u8>| -> Result<(), String> {
        free(&path)?;
        emb_geom::file::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        files.push(path);
        Ok(())
    };
    if o.worksheet {
        write(
            dir.join(format!("{name} worksheet.pdf")),
            emb_render::pdf::write(&sheet::production(&data, o.paper), &design.name),
        )?;
    }
    let spans = || p.spans.iter().map(|s| (s.object, s.records.clone()));
    let preset = emb_model::FabricCatalog::builtin().of(&design);
    let ground = Some(emb_render::fabric::Ground::of(&preset, &design));
    if o.approval {
        // The picture of the design with the surface of the 3D look (ADR 0130).
        let e = emb_render::picture::Embroidery::of_design(&design, &p.stitches, spans(), ground.clone());
        data.set_picture(&e, &picture_look(&design, false));
        write(
            dir.join(format!("{name} approval.pdf")),
            emb_render::pdf::write(&sheet::approval(&data, o.paper), &design.name),
        )?;
    }
    if o.colorways {
        let pages = emb_render::color_sheets::colorways(&data, &design, &p.stitches, o.paper);
        write(
            dir.join(format!("{name} colorways.pdf")),
            emb_render::pdf::write(&pages, &design.name),
        )?;
    }
    if o.films {
        let pages = emb_render::color_sheets::films(&data, &design, &p.stitches, o.paper);
        write(
            dir.join(format!("{name} films.pdf")),
            emb_render::pdf::write(&pages, &design.name),
        )?;
    }
    if o.picture {
        let look = picture_look(&design, o.flat_picture);
        let pic = emb_render::picture::design_picture(
            &design,
            &p.stitches,
            spans(),
            ground,
            o.picture_px_per_mm(),
            2.0,
            design.background.filter(|_| !o.clear_picture),
            &look,
        );
        write(dir.join(format!("{name}.png")), pic.png())?;
    }
    if o.sewout_gif && p.stitches.stitch_count() > 0 {
        let gif = emb_render::picture::sewout_gif(
            &design,
            &p.stitches,
            spans(),
            Some(emb_render::fabric::Ground::of(&preset, &design)),
            &picture_look(&design, false),
        )?;
        write(dir.join(format!("{name} sew-out.gif")), gif)?;
    }
    if o.svg {
        let svg = emb_render::svg::picture(
            &data.segments,
            &sheet::picture_areas(&design),
            0.4,
            2.0,
            design.background,
        );
        write(dir.join(format!("{name}.svg")), svg.into_bytes())?;
    }
    Ok((files, data))
}

/// The look of the design picture: the 3D thread look on the fabric of the
/// design (P10 Milestone 3, ADR 0127), or the flat look.
pub fn picture_look(design: &Design, flat: bool) -> emb_render::raster::Look {
    let preset = emb_model::FabricCatalog::builtin().of(design);
    let fabric = Some(emb_render::fabric::FabricLook::of(&preset, design));
    if flat {
        return emb_render::raster::Look::flat(fabric);
    }
    emb_render::raster::Look::three_d(fabric)
}

/// Writes the rhinestone template of `design` (P9 Milestone 4): SVG or DXF
/// for a cutter, or PDF (the key and the template at full size), by the
/// extension of `path`. Returns the number of holes.
pub fn write_stone_template(
    design: &emb_model::Design,
    path: &Path,
    clearance_mm: f64,
    paper: emb_render::page::Paper,
) -> Result<usize, String> {
    write_stone_templates(design, path, clearance_mm, Default::default(), paper).map(|(_, n)| n)
}

/// As [`write_stone_template`], in one file or in a file for each color or
/// kind of stone (ADR 0364). Returns the files and the number of all holes.
pub fn write_stone_templates(
    design: &emb_model::Design,
    path: &Path,
    clearance_mm: f64,
    how: emb_model::bling::TemplateFiles,
    paper: emb_render::page::Paper,
) -> Result<(Vec<std::path::PathBuf>, usize), String> {
    let t = design
        .stone_template(clearance_mm)
        .ok_or("the design has no rhinestones")?;
    let cross = t.crossing_holes();
    if cross > 0 {
        eprintln!("warning: {cross} holes run into each other");
    }
    let mut files = Vec::new();
    for (p, part) in emb_formats::stones::files(&t, how, path) {
        write_one_template(design, &part, &p, clearance_mm, paper)?;
        files.push(p);
    }
    Ok((files, t.holes.len()))
}

fn write_one_template(
    design: &emb_model::Design,
    t: &emb_model::bling::StoneTemplate,
    path: &Path,
    clearance_mm: f64,
    paper: emb_render::page::Paper,
) -> Result<(), String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let bytes = match ext.as_str() {
        "svg" => emb_formats::stones::svg(t).into_bytes(),
        "dxf" => emb_formats::stones::dxf(t).into_bytes(),
        "pdf" => {
            let name = if design.name.is_empty() { "Design" } else { &design.name };
            let spec = emb_render::stone_sheet::StoneSheetSpec {
                name: name.to_string(),
                paper,
                clearance_mm,
            };
            emb_render::pdf::write(&emb_render::stone_sheet::pages(t, &spec), name)
        }
        _ => return Err(format!("{}: use .svg, .dxf or .pdf", path.display())),
    };
    emb_geom::file::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
