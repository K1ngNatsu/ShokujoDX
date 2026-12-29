//! Help (P10 Milestone 4): the help topics, the search, F1 and the Help
//! window.
//!
//! - The topics are Markdown files in `docs/help`, built into the program.
//!   Each file starts with a head between two `---` lines: `id`, `title`,
//!   `group` (start, tutorials, design, production, specialty, reference)
//!   and `keywords`.
//! - The topics of the ribbon tabs and of the keyboard are made from the
//!   ribbon (the name, the tooltip and the shortcut of each command), so
//!   they always agree with the program.
//! - The Markdown is a small part of Markdown: headings (`#`, `##`, `###`),
//!   paragraphs, lists (`-` and `1.`), tables (`| a | b |`, the first row
//!   is the head), `**bold**`, `` `code` ``, links `[text](topic-id)`, and
//!   pictures `![text](name)` on a line of their own (P19 Part 2: the
//!   files `docs/help/pictures/<code>/<name>.png` of the language, else
//!   `docs/help/pictures/<name>.png`, which has no text; [`HELP_PICTURES`]).
//!   A link `[text](sample:<name>)` opens a start design (`samples`), and
//!   a link `[text](lesson:<id>)` starts the lesson of a tutorial
//!   (`lesson`).
//! - A tutorial has a path (`path`: one of [`PATHS`]), a time in minutes
//!   (`time`), a level (`level`: new, practice, advanced) and the tutorial
//!   before it (`before`) in its head. The Help window shows a card with
//!   them, the contents list the tutorials by path, and the topic
//!   [`TUTORIALS_ID`] is made from them. The translations take them from
//!   the English topic. A tutorial with a step file has **Start the
//!   Lesson** on its card (P19 Part 2 Milestone 6, ADR 0177).
//! - The search answers questions from the help text, with no network: it
//!   ranks the sections (BM25) by the words of the question, with the
//!   question words left out, each word reduced to its stem, and words of
//!   the same meaning added. The best section gives the answer: its
//!   sentence or list item with most words of the question.
//! - F1 opens the help of the ribbon command under the pointer, of the
//!   window under the pointer ([`WINDOW_HELP`]), or of the active tool,
//!   else the Getting started topic (ADR 0055).

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, RichText};

use crate::app::AppState;
use crate::dock::FitScreen;
use crate::draw::Tool;
use crate::i18n::tr;
use crate::ribbon::{Cmd, RibbonTab};
use crate::show_me::Names;

/// The id of the keyboard shortcuts topic.
pub const KEYBOARD_ID: &str = "keyboard";

/// The help files, in the order of the contents (in each group).
const FILES: &[&str] = &[
    include_str!("../../../docs/help/getting-started.md"),
    include_str!("../../../docs/help/embroidery-basics.md"),
    include_str!("../../../docs/help/troubleshooting.md"),
    include_str!("../../../docs/help/other-programs.md"),
    include_str!("../../../docs/help/whats-new.md"),
    include_str!("../../../docs/help/tutorial-first-design.md"),
    include_str!("../../../docs/help/tutorial-to-machine.md"),
    include_str!("../../../docs/help/tutorial-sew-out-problem.md"),
    include_str!("../../../docs/help/tutorial-logo-by-hand.md"),
    include_str!("../../../docs/help/tutorial-sew-well.md"),
    include_str!("../../../docs/help/tutorial-columns.md"),
    include_str!("../../../docs/help/tutorial-sew-order.md"),
    include_str!("../../../docs/help/tutorial-stitch-control.md"),
    include_str!("../../../docs/help/tutorial-wreath.md"),
    include_str!("../../../docs/help/tutorial-patch.md"),
    include_str!("../../../docs/help/tutorial-photo.md"),
    include_str!("../../../docs/help/tutorial-vector-logo.md"),
    include_str!("../../../docs/help/tutorial-customer-file.md"),
    include_str!("../../../docs/help/tutorial-lettering.md"),
    include_str!("../../../docs/help/tutorial-badge.md"),
    include_str!("../../../docs/help/tutorial-fonts.md"),
    include_str!("../../../docs/help/tutorial-team-names.md"),
    include_str!("../../../docs/help/tutorial-towel.md"),
    include_str!("../../../docs/help/tutorial-own-font.md"),
    include_str!("../../../docs/help/tutorial-japanese.md"),
    include_str!("../../../docs/help/tutorial-applique.md"),
    include_str!("../../../docs/help/tutorial-applique-fabric.md"),
    include_str!("../../../docs/help/tutorial-blend.md"),
    include_str!("../../../docs/help/tutorial-lace.md"),
    include_str!("../../../docs/help/tutorial-borders.md"),
    include_str!("../../../docs/help/tutorial-puff-cap.md"),
    include_str!("../../../docs/help/tutorial-buttonholes.md"),
    include_str!("../../../docs/help/tutorial-cutwork.md"),
    include_str!("../../../docs/help/tutorial-rhinestones.md"),
    include_str!("../../../docs/help/tutorial-quilt.md"),
    include_str!("../../../docs/help/tutorial-cross-stitch.md"),
    include_str!("../../../docs/help/tutorial-hooping.md"),
    include_str!("../../../docs/help/tutorial-output.md"),
    include_str!("../../../docs/help/tutorial-multi-needle.md"),
    include_str!("../../../docs/help/tutorial-quote.md"),
    include_str!("../../../docs/help/tutorial-sketch.md"),
    include_str!("../../../docs/help/tutorial-script.md"),
    include_str!("../../../docs/help/canvas.md"),
    include_str!("../../../docs/help/digitizing.md"),
    include_str!("../../../docs/help/editing.md"),
    include_str!("../../../docs/help/arranging.md"),
    include_str!("../../../docs/help/objects-and-stitches.md"),
    include_str!("../../../docs/help/stitch-types.md"),
    include_str!("../../../docs/help/buttonholes.md"),
    include_str!("../../../docs/help/lettering.md"),
    include_str!("../../../docs/help/lettering-from-shapes.md"),
    include_str!("../../../docs/help/pictures.md"),
    include_str!("../../../docs/help/artwork.md"),
    include_str!("../../../docs/help/sketch.md"),
    include_str!("../../../docs/help/colors-and-threads.md"),
    include_str!("../../../docs/help/fabrics-and-styles.md"),
    include_str!("../../../docs/help/machines-and-hoops.md"),
    include_str!("../../../docs/help/hooping.md"),
    include_str!("../../../docs/help/checking.md"),
    include_str!("../../../docs/help/3d-view.md"),
    include_str!("../../../docs/help/files-and-output.md"),
    include_str!("../../../docs/help/quotes.md"),
    include_str!("../../../docs/help/thread-stock.md"),
    include_str!("../../../docs/help/scripts.md"),
    include_str!("../../../docs/help/agents.md"),
    include_str!("../../../docs/help/own-lessons.md"),
    include_str!("../../../docs/help/library.md"),
    include_str!("../../../docs/help/specialty.md"),
    include_str!("../../../docs/help/cross-stitch.md"),
    include_str!("../../../docs/help/rhinestones.md"),
    include_str!("../../../docs/help/quilting.md"),
    include_str!("../../../docs/help/cutwork.md"),
    include_str!("../../../docs/help/options.md"),
    include_str!("../../../docs/help/file-formats.md"),
    include_str!("../../../docs/help/glossary.md"),
    include_str!("../../../docs/help/web-version.md"),
];

// The translated topics: `HELP_TRANSLATIONS`, made by `build.rs` from the
// folders `docs/help/<code>/` (ADR 0084), and the pictures of the help:
// `HELP_PICTURES` (language code, "" for a picture with no text; name;
// PNG bytes), from `docs/help/pictures`.
include!(concat!(env!("OUT_DIR"), "/help_translations.rs"));

/// The address of the help on the web, with a `/` at its end (ADR 0387).
/// The website goes with the web version (`.github/workflows/web.yml`, ADR
/// 0397).
const HELP_ADDRESS: &str = "https://k1ngnatsu.github.io/ShokujoDX/help/";

/// The page of the topic `id` on the website at `base`, in the language
/// `code` (English, if the website does not have the language).
fn web_page(base: &str, code: &str, id: &str) -> String {
    let code = if HELP_TRANSLATIONS.iter().any(|(l, ..)| *l == code) {
        code
    } else {
        "en"
    };
    format!("{base}{code}/{id}.html")
}

/// The id of the topic with all tutorials by path (made from the tutorials).
pub const TUTORIALS_ID: &str = "tutorials";

/// The paths of the tutorials, in order: the id in the head of a tutorial
/// and the name (P19 Part 2).
pub const PATHS: &[(&str, &str)] = &[
    ("first-steps", "First steps"),
    ("drawing", "Drawing by hand"),
    ("lettering", "Lettering"),
    ("artwork", "Pictures and artwork"),
    ("decoration", "Decoration and specialty"),
    ("production", "Production"),
    ("more", "More"),
];

/// The levels of the tutorials: the id in the head of a tutorial and the
/// name.
pub const LEVELS: &[(&str, &str)] = &[
    ("new", "New user"),
    ("practice", "Some practice"),
    ("advanced", "Advanced"),
];

/// The name of the path `id` in the language of the program.
pub fn path_name(id: &str) -> &'static str {
    PATHS.iter().find(|(p, _)| *p == id).map_or("", |(_, name)| tr(name))
}

pub(crate) fn level_name(id: &str) -> &'static str {
    LEVELS.iter().find(|(l, _)| *l == id).map_or("", |(_, name)| tr(name))
}

/// The PNG bytes of the help picture `name` in the language `code`: the
/// picture of that language, else the picture with no text, else the
/// English picture.
pub fn picture_bytes(name: &str, code: &str) -> Option<&'static [u8]> {
    let find = |lang: &str| {
        HELP_PICTURES
            .iter()
            .find(|(l, n, _)| *l == lang && *n == name)
            .map(|(_, _, b)| *b)
    };
    find(code).or_else(|| find("")).or_else(|| find("en"))
}

/// The part of the contents that a topic is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Start,
    Tutorials,
    /// Drawing, changing and arranging objects, stitches, lettering,
    /// pictures and artwork.
    Designing,
    /// Threads, fabrics, machines, hoops, checks, files and the library.
    Production,
    Specialty,
    Ribbon,
    Reference,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Group::Start,
        Group::Tutorials,
        Group::Designing,
        Group::Production,
        Group::Specialty,
        Group::Ribbon,
        Group::Reference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Start => tr("Start"),
            Group::Tutorials => tr("Tutorials"),
            Group::Designing => tr("Designing"),
            Group::Production => tr("Production"),
            Group::Specialty => tr("Specialty"),
            Group::Ribbon => tr("The ribbon"),
            Group::Reference => tr("Reference"),
        }
    }

    fn parse(s: &str) -> Group {
        match s {
            "start" => Group::Start,
            "tutorials" => Group::Tutorials,
            "production" => Group::Production,
            "specialty" => Group::Specialty,
            "reference" => Group::Reference,
            _ => Group::Designing,
        }
    }
}

/// The help topic of each window, for F1: the id of the window (its English
/// title, or the id that the window sets) and the topic id.
pub const WINDOW_HELP: &[(&str, &str)] = &[
    ("Data in This Browser", "web-version"),
    ("Lesson", TUTORIALS_ID),
    ("Samples", "stitch-types"),
    ("Sew-out Problem", "troubleshooting"),
    ("Picture to Design", "pictures"),
    ("Lettering", "lettering"),
    ("Monogram", "lettering"),
    ("Team Names", "lettering"),
    ("Keyboard Designs", "lettering"),
    ("Fonts", "lettering"),
    ("Alphabets", "lettering"),
    ("Kerning", "lettering"),
    ("Change Shortcuts", "options"),
    ("Characters", "lettering"),
    ("Font Test Sheet", "lettering"),
    ("Offsets", "artwork"),
    ("Recognize Objects", "artwork"),
    ("Arrangements", "arranging"),
    ("Paste Special", "editing"),
    ("Simplify", "editing"),
    ("Close Gaps", "editing"),
    ("Clean Up", "editing"),
    ("Quicker to Sew", "arranging"),
    ("Test Swatches", "fabrics-and-styles"),
    ("Envelope", "editing"),
    ("Corner Radius", "editing"),
    ("Hole Inside the Outline", "editing"),
    ("Save as Clipart", "library"),
    ("Motifs", "stitch-types"),
    ("Families", "stitch-types"),
    ("My Patterns", "stitch-types"),
    ("Borders", "stitch-types"),
    ("Buttonholes", "buttonholes"),
    ("Blends", "stitch-types"),
    ("ColorFills", "stitch-types"),
    ("ColumnBands", "stitch-types"),
    ("FixStitches", "checking"),
    ("StitchCount", "checking"),
    ("Branching", "editing"),
    ("Quilting", "quilting"),
    ("Lettering from Shapes", "lettering-from-shapes"),
    ("Convert to Satin", "artwork"),
    ("Cutwork", "cutwork"),
    ("Fabric", "fabrics-and-styles"),
    ("Template", "fabrics-and-styles"),
    ("My Assets", "fabrics-and-styles"),
    ("Machine Settings", "machines-and-hoops"),
    ("Needles", "machines-and-hoops"),
    ("Quote", "quotes"),
    ("Order Details", "quotes"),
    ("Thread Stock", "thread-stock"),
    ("Scripts", "scripts"),
    ("File Changed", "agents"),
    ("My Hoops", "machines-and-hoops"),
    ("Hoop Options", "machines-and-hoops"),
    ("Preview Hoopings", "hooping"),
    ("Product", "checking"),
    ("Product Photo", "checking"),
    ("Turntable", "checking"),
    ("Tilt View", "3d-view"),
    ("Check for Updates", "options"),
    ("New Versions", "options"),
    ("Repeats", "checking"),
    ("Overview", "canvas"),
    ("Output Design", "files-and-output"),
    ("Print Preview", "files-and-output"),
    ("Compare Machines", "quotes"),
    ("Thread Charts", "colors-and-threads"),
    ("Save Picture", "files-and-output"),
    ("Design Details", "library"),
    ("Report Settings", "files-and-output"),
    ("Send to USB", "files-and-output"),
    ("Recover Designs", "files-and-output"),
    ("Options", "options"),
    ("Find a Command", "getting-started"),
    ("Sketch Pattern", "sketch"),
    ("Sketch Keys", "sketch"),
];

/// The help topic of the window under the pointer, if it has one.
pub fn window_topic(ctx: &egui::Context) -> Option<&'static str> {
    let pos = ctx.pointer_latest_pos()?;
    let layer = ctx.layer_id_at(pos)?;
    WINDOW_HELP
        .iter()
        .find(|(name, _)| layer.id == egui::Id::new(*name) || layer.id == egui::Id::new(tr(name)))
        .map(|(_, topic)| *topic)
}

/// One help topic.
#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    pub id: String,
    pub title: String,
    pub group: Group,
    pub keywords: Vec<String>,
    /// Markdown.
    pub body: String,
    /// The card of a tutorial (empty for other topics).
    pub card: Card,
}

/// What the head of a tutorial says about it (P19 Part 2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// The id of its path ([`PATHS`]).
    pub path: Option<String>,
    /// About this many minutes.
    pub minutes: Option<u32>,
    /// The id of its level ([`LEVELS`]).
    pub level: Option<String>,
    /// The tutorial to do before it.
    pub before: Option<String>,
}

/// Reads a help file: the head and the Markdown body.
pub fn parse_topic(text: &str) -> Option<Topic> {
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    let (head, body) = (&rest[..end], &rest[end + 5..]);
    let mut fields: HashMap<&str, &str> = HashMap::new();
    for line in head.lines() {
        if let Some((k, v)) = line.split_once(':') {
            fields.insert(k.trim(), v.trim());
        }
    }
    let unquote = |s: &str| s.trim_matches('"').to_string();
    Some(Topic {
        id: fields.get("id")?.to_string(),
        title: unquote(fields.get("title")?),
        group: Group::parse(fields.get("group").copied().unwrap_or("guide")),
        keywords: fields
            .get("keywords")
            .map(|k| {
                k.split(',')
                    .map(|w| w.trim().to_string())
                    .filter(|w| !w.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        body: body.trim().to_string(),
        card: Card {
            path: fields.get("path").map(|s| s.to_string()),
            minutes: fields.get("time").and_then(|s| s.parse().ok()),
            level: fields.get("level").map(|s| s.to_string()),
            before: fields.get("before").map(|s| s.to_string()),
        },
    })
}

/// The id of the help topic of a ribbon tab. It is the same in each
/// language (the label of the tab is not).
pub fn ribbon_id(tab: RibbonTab) -> String {
    let name = match tab {
        RibbonTab::Digitize => "digitize",
        RibbonTab::Lettering => "lettering",
        RibbonTab::Artwork => "artwork",
        RibbonTab::Specialty => "specialty",
        RibbonTab::Edit => "edit",
        RibbonTab::Arrange => "arrange",
        RibbonTab::Color => "color",
        RibbonTab::View => "view",
        RibbonTab::Stitches => "stitches",
        RibbonTab::Hoop => "hoop",
        RibbonTab::Output => "output",
        RibbonTab::Help => "help",
        RibbonTab::Sketch => "sketch",
    };
    format!("ribbon-{name}")
}

/// What each ribbon tab is for (the first lines of its topic).
fn tab_intro(tab: RibbonTab) -> &'static str {
    match tab {
        RibbonTab::Digitize => {
            "The Digitize tab has the tools that select objects and draw lines, fills, satin columns, shapes and              appliqué, and the decorative borders, buttonholes and blends. See [Drawing objects](digitizing) and              [Tutorial: an appliqué](tutorial-applique)."
        }
        RibbonTab::Lettering => {
            "The Lettering tab adds text, monograms, team names and keyboard designs, and opens the lettering              kiosk. See [Lettering and monograms](lettering) and [Tutorial: a name on an arc](tutorial-lettering)."
        }
        RibbonTab::Artwork => {
            "The Artwork tab imports pictures and vector artwork, traces pictures, draws and converts vectors, and              changes shapes (shaping, border traces and offsets). See [Pictures and Picture to design](pictures)              and [Vector artwork and shaping](artwork)."
        }
        RibbonTab::Specialty => {
            "The Specialty tab has cross stitch, rhinestones, cutwork, quilting, puff (3D foam) and laydown. See              [Specialty decoration](specialty)."
        }
        RibbonTab::Stitches => {
            "The Stitches tab has the stitch types of fills, columns and lines, the direction of the stitches, motifs, color fills, and the machine functions. See [Stitch types](stitch-types) and [Changing objects](editing)."
        }
        RibbonTab::Edit => {
            "The Edit tab copies and pastes, selects, splits and joins objects, and changes holes, outlines, lines and columns. See [Changing objects](editing)."
        }
        RibbonTab::Arrange => {
            "The Arrange tab turns, mirrors, aligns, spaces and sizes objects, makes copies (arrangements and              mirror copies), groups and locks objects, and changes the sew order. See [Arranging and the sew              order](arranging)."
        }
        RibbonTab::Color => {
            "The Color tab has the threads, the thread charts, the colorways and the fabric color. See [Colors              and threads](colors-and-threads)."
        }
        RibbonTab::View => {
            "The View tab shows and hides parts of the design, has the stitch player, the stitch cursor and the              filters, the zoom and the workspace settings. See [The canvas and the selection](canvas) and              [Checking a design](checking)."
        }
        RibbonTab::Hoop => {
            "The Hoop tab sets the machine, the hoop, the fabric and the styles, splits a design that is larger than the hoop into hoopings, and repeats the design. See [Machines and hoops](machines-and-hoops) and [Designs larger than the hoop](hooping)."
        }
        RibbonTab::Output => {
            "The Output tab writes machine files, sends them to a USB stick and prints the design. It also has the orders, the quote, the thread stock and the product. See [Files and output](files-and-output)."
        }
        RibbonTab::Sketch => {
            "The Sketch tab shows while a sketch is open. It draws lines, arcs, circles, rectangles and polygons,              adds constraints and dimensions, and finishes the sketch. See [Sketches](sketch)."
        }
        RibbonTab::Help => "The Help tab has the help topics, the tutorials, the start page and simple mode.",
    }
}

/// The topic of a ribbon tab, made from its panels and commands.
fn ribbon_topic(tab: RibbonTab, ctx: &egui::Context) -> Topic {
    let mut body = format!("# {} tab\n\n{}\n", tab.label(), tab_intro(tab));
    for p in crate::ribbon::help_panels(tab, ctx) {
        body.push_str(&format!("\n## {}\n\n", p.title));
        if p.commands.is_empty() {
            body.push_str("Put the pointer on the lists and fields of this panel to see what they do.\n");
        }
        for c in p.commands {
            let keys = c.keys.map(|k| format!(" ({k})")).unwrap_or_default();
            body.push_str(&format!("- **{}**{keys}: {}\n", c.label, c.tip));
        }
    }
    Topic {
        id: ribbon_id(tab),
        title: format!("{} tab", tab.label()),
        group: Group::Ribbon,
        keywords: vec![tab.label().to_lowercase(), "ribbon".into(), "tab".into()],
        body,
        card: Card::default(),
    }
}

/// The keyboard shortcuts topic: the shortcuts of the ribbon commands and
/// the keys of the canvas, the tools and the stitch cursor.
fn keyboard_topic(ctx: &egui::Context) -> Topic {
    let mut body = String::from("# Keyboard shortcuts\n\n## Commands\n\n");
    // The keys of now (ADR 0310). The keys of sketch mode have their own
    // part (ADR 0232).
    for (c, _) in crate::shortcuts::commands() {
        if let Some(k) = c.keys(ctx) {
            body.push_str(&format!("- **{k}**: {}\n", c.meta().1));
        }
    }
    body.push_str(
        "\n**Help > Help > Change Shortcuts** gives a key to each command.\n\
         \n## Always the same\n\n\
         - **Space**: the last ribbon command again\n\
         - **F1**: the help of the button under the pointer\n\
         - **F6**: the keyboard goes to the ribbon: **Tab** and **Shift+Tab** go from button to button, **Enter** or **Space** runs one, **Esc** goes back\n\
         - **Ctrl+Plus**, **Ctrl+Minus**, **Ctrl+0**: larger, smaller and normal text and buttons\n",
    );
    body.push_str(&format!("\n## {}\n\n", tr("Canvas")));
    for line in [
        tr("**Mouse wheel**: zoom at the pointer"),
        tr("**Middle or right drag**: move the view"),
        tr("A double-click on the wheel: all of the design, as large as it fits"),
        tr("**Arrow keys**: move the selection a little (**Shift**: more)"),
        tr("**Ctrl** or **Alt** while you drag objects or their turn handle: a copy"),
    ] {
        body.push_str(&format!("- {line}\n"));
    }
    body.push_str(
        "\n## Drawing\n\n\
         - **Left click**: a corner point. **Right click**: a curve point\n\
         - **Enter**: finish the object. **Backspace**: remove the last point. **Esc**: cancel or stop the tool\n\
         - **Ctrl** while you drag a rectangle or an ellipse: equal sides. **Alt**: from the center\n\
         \n## Stitch cursor\n\n\
         - **,** and **.**: one stitch back or forward (**Shift**: 10, **Ctrl**: 100, **Ctrl+Shift**: 1000)\n\
         - **Page Up**, **Page Down**: the previous or the next object\n\
         - **Ctrl+Page Up**, **Ctrl+Page Down**: the previous or the next color\n\
         - **Shift+Page Up**, **Shift+Page Down**: the previous or the next machine function (View > Stitch Cursor > Functions)\n\
         - **Alt+Page Up**, **Alt+Page Down**: the previous or the next segment\n",
    );
    // Sketch mode: its keys come before the keys of the program there.
    body.push_str(
        "\n## Sketch mode\n\n\
         These keys work only in sketch mode. **Sketch > Constrain > Sketch Keys** changes them.\n\n",
    );
    for (_, c) in crate::sketch::keys::KEYED {
        if let Some(k) = crate::sketch::keys::key_of(ctx, *c) {
            body.push_str(&format!(
                "- **{}**: {}\n",
                k.name(),
                crate::ribbon::Cmd::Sketch(*c).meta().1
            ));
        }
    }
    body.push_str(
        "- **Esc**: back to Select (in Select: no selection)\n\
         - **Delete**, **Backspace**: delete the selected parts\n\
         - **Enter**: end a chain of lines; OK of the pattern window\n\
         - **Ctrl+A**: select all\n\
         - **F8**, **F9**: show and hide the marks of the constraints\n",
    );
    Topic {
        id: KEYBOARD_ID.into(),
        title: "Keyboard Shortcuts".into(),
        group: Group::Reference,
        keywords: vec!["keyboard".into(), "shortcut".into(), "key".into(), "hotkey".into()],
        body,
        card: Card::default(),
    }
}

/// The tutorials of a path, in the order of the contents.
pub fn path_tutorials<'a>(topics: &'a [Topic], path: &str) -> Vec<&'a Topic> {
    topics
        .iter()
        .filter(|t| t.group == Group::Tutorials && t.card.path.as_deref() == Some(path))
        .collect()
}

/// The topic with all tutorials by path, made from the tutorials (in the
/// language of `topics`).
fn tutorials_topic(topics: &[Topic]) -> Topic {
    let mut body = format!(
        "# {}\n\n{}\n",
        tr("Tutorials"),
        tr(
            "Each tutorial makes one thing, step by step, from a start design that it opens. Start with the first path; each tutorial says which one comes before it. A lesson does the tutorial with you in the program: it shows one step at a time, marks what to click and checks the design."
        )
    );
    for (path, _) in PATHS {
        let list = path_tutorials(topics, path);
        if list.is_empty() {
            continue;
        }
        body.push_str(&format!("\n## {}\n\n", path_name(path)));
        for t in list {
            let mut about = Vec::new();
            if let Some(m) = t.card.minutes {
                about.push(crate::i18n::fill("{} min", &[&m]).to_string());
            }
            if let Some(l) = &t.card.level {
                about.push(level_name(l).to_string());
            }
            // The lesson of the tutorial (ADR 0177).
            let lesson = match crate::steps::file(&t.id) {
                Some(_) => format!(" · [{}]({}{})", tr("lesson"), crate::lesson::LINK, t.id),
                None => String::new(),
            };
            body.push_str(&format!("- [{}]({}): {}{lesson}\n", t.title, t.id, about.join(", ")));
        }
    }
    let own = crate::lesson::shared::all();
    if !own.is_empty() {
        body.push_str(&format!("\n## {}\n\n", tr("Lessons of your own")));
        for s in own.iter() {
            let (id, title) = (&s.topic.id, &s.topic.title);
            let lesson = format!("[{}]({}{id})", tr("lesson"), crate::lesson::LINK);
            body.push_str(&format!("- [{title}]({id}): {lesson}\n"));
        }
    }
    Topic {
        id: TUTORIALS_ID.into(),
        title: tr("All tutorials").into(),
        group: Group::Tutorials,
        keywords: vec![
            "tutorial".into(),
            "lesson".into(),
            "learn".into(),
            "path".into(),
            "course".into(),
        ],
        body,
        card: Card::default(),
    }
}

/// The topics of the files, in the language `code` where a translation
/// exists (English with "en").
pub fn file_topics(code: &str) -> Vec<Topic> {
    let mut v: Vec<Topic> = FILES.iter().filter_map(|f| parse_topic(f)).collect();
    translate_topics(&mut v, code);
    // The keys of now, not the standard keys (ADR 0310).
    for t in &mut v {
        t.body = crate::shortcuts::in_help(&t.body);
    }
    // The lessons of the user, in the language that they have.
    v.extend(crate::lesson::shared::all().iter().map(|s| s.topic.clone()));
    v
}

/// All topics: the files (in the language of the program where a
/// translation exists), the ribbon tabs and the keyboard.
pub fn all_topics(ctx: &egui::Context) -> Vec<Topic> {
    let mut v = file_topics(crate::i18n::current());
    let all = tutorials_topic(&v);
    v.insert(0, all);
    v.extend(RibbonTab::ALL.iter().map(|t| ribbon_topic(*t, ctx)));
    v.push(keyboard_topic(ctx));
    v
}

/// The topics of `topics` that have a translation in the language `code`
/// (ADR 0084) get its title, its body and its keywords; the English
/// keywords stay too, so an English word still finds the topic. The id,
/// the group and the card stay.
fn translate_topics(topics: &mut [Topic], code: &str) {
    for (lang, _, text) in HELP_TRANSLATIONS {
        if *lang != code {
            continue;
        }
        let Some(t) = parse_topic(text) else { continue };
        if let Some(en) = topics.iter_mut().find(|e| e.id == t.id) {
            en.title = t.title;
            en.body = t.body;
            let mut keywords = t.keywords;
            keywords.append(&mut en.keywords);
            en.keywords = keywords;
        }
    }
}

// ---- Markdown ----

/// A block of a topic.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, String),
    Para(String),
    /// A list: the number of its first item (`None`: not numbered), and
    /// its items. A numbered list after a picture goes on with its number.
    List(Option<u32>, Vec<String>),
    /// A table: the rows of cells; the first row is the head.
    Table(Vec<Vec<String>>),
    /// A picture: its text (for a reader) and its name (`![text](name)`).
    Picture(String, String),
    /// The lines between two lines of ```: a text to copy.
    Code(String),
}

/// The text and the name of a picture line (`![text](name)`).
fn picture_line(t: &str) -> Option<(String, String)> {
    let r = t.strip_prefix("![")?.strip_suffix(')')?;
    let (text, name) = r.split_once("](")?;
    (!name.is_empty() && !name.contains(char::is_whitespace)).then(|| (text.to_string(), name.to_string()))
}

/// The cells of a table row (`| a | b |`); `None` for the line under the
/// head (`|---|---|`).
fn table_row(t: &str) -> Option<Vec<String>> {
    let inner = t.strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let cells: Vec<String> = inner.split('|').map(|c| c.trim().to_string()).collect();
    let rule = cells
        .iter()
        .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':')));
    (!rule).then_some(cells)
}

/// The blocks of a Markdown text (see the module notes).
pub fn blocks(md: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut para: Option<String> = None;
    let mut list: Option<(Option<u32>, Vec<String>)> = None;
    let mut table: Vec<Vec<String>> = Vec::new();
    let flush = |out: &mut Vec<Block>, para: &mut Option<String>, list: &mut Option<(Option<u32>, Vec<String>)>| {
        if let Some(p) = para.take() {
            out.push(Block::Para(p));
        }
        if let Some((n, items)) = list.take() {
            out.push(Block::List(n, items));
        }
    };
    let mut code: Option<String> = None;
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            flush(&mut out, &mut para, &mut list);
            match code.take() {
                Some(c) => out.push(Block::Code(c)),
                None => code = Some(String::new()),
            }
            continue;
        }
        if let Some(c) = &mut code {
            c.push_str(line);
            c.push('\n');
            continue;
        }
        if t.starts_with('|') {
            flush(&mut out, &mut para, &mut list);
            table.extend(table_row(t));
            continue;
        }
        if !table.is_empty() {
            out.push(Block::Table(std::mem::take(&mut table)));
        }
        if t.is_empty() {
            flush(&mut out, &mut para, &mut list);
            continue;
        }
        if let Some((text, name)) = picture_line(t) {
            flush(&mut out, &mut para, &mut list);
            out.push(Block::Picture(text, name));
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=3).contains(&hashes) && t[hashes..].starts_with(' ') {
            flush(&mut out, &mut para, &mut list);
            out.push(Block::Heading(hashes as u8, t[hashes..].trim().to_string()));
            continue;
        }
        let numbered = t
            .split_once(". ")
            .filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            .and_then(|(n, r)| Some((n.parse::<u32>().ok()?, r)));
        let item = t
            .strip_prefix("- ")
            .map(|r| (None, r))
            .or(numbered.map(|(n, r)| (Some(n), r)));
        match item {
            Some((n, text)) => {
                if let Some(p) = para.take() {
                    out.push(Block::Para(p));
                }
                match &mut list {
                    Some((m, items)) if m.is_some() == n.is_some() => items.push(text.to_string()),
                    _ => {
                        if let Some((m, items)) = list.take() {
                            out.push(Block::List(m, items));
                        }
                        list = Some((n, vec![text.to_string()]));
                    }
                }
            }
            None => {
                // A line that goes on: the last list item, or the paragraph.
                if let Some((_, items)) = &mut list
                    && line.starts_with(' ')
                    && let Some(last) = items.last_mut()
                {
                    last.push(' ');
                    last.push_str(t);
                } else {
                    if let Some((m, items)) = list.take() {
                        out.push(Block::List(m, items));
                    }
                    match &mut para {
                        Some(p) => {
                            p.push(' ');
                            p.push_str(t);
                        }
                        None => para = Some(t.to_string()),
                    }
                }
            }
        }
    }
    flush(&mut out, &mut para, &mut list);
    if !table.is_empty() {
        out.push(Block::Table(table));
    }
    out
}

/// A part of a line of text.
#[derive(Debug, Clone, PartialEq)]
pub enum Span {
    Text(String),
    Bold(String),
    Code(String),
    /// The text and the topic id.
    Link(String, String),
    /// A small picture in a line or a cell of a table: its text and its
    /// name (`![text](sample:<name>)`).
    Picture(String, String),
}

/// The spans of a line of Markdown text.
pub fn spans(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut plain = String::new();
    // The first `[` with no `](…)` after it: no later one has it. (A lesson
    // of a stranger can have a hundred thousand of them.)
    let mut no_more = false;
    let mut place = |r: &str| -> Option<(usize, usize)> {
        if no_more {
            return None;
        }
        let found = r.find("](").and_then(|mid| Some((mid, r[mid..].find(')')?)));
        no_more = found.is_none();
        found
    };
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("**")
            && let Some(end) = r.find("**")
        {
            out.push(Span::Text(std::mem::take(&mut plain)));
            out.push(Span::Bold(r[..end].to_string()));
            rest = &r[end + 2..];
        } else if let Some(r) = rest.strip_prefix('`')
            && let Some(end) = r.find('`')
        {
            out.push(Span::Text(std::mem::take(&mut plain)));
            out.push(Span::Code(r[..end].to_string()));
            rest = &r[end + 1..];
        } else if let Some(r) = rest.strip_prefix("![")
            && let Some((mid, end)) = place(r)
        {
            out.push(Span::Text(std::mem::take(&mut plain)));
            out.push(Span::Picture(r[..mid].to_string(), r[mid + 2..mid + end].to_string()));
            rest = &r[mid + end + 1..];
        } else if let Some(r) = rest.strip_prefix('[')
            && let Some((mid, end)) = place(r)
        {
            out.push(Span::Text(std::mem::take(&mut plain)));
            out.push(Span::Link(r[..mid].to_string(), r[mid + 2..mid + end].to_string()));
            rest = &r[mid + end + 1..];
        } else {
            let c = rest.chars().next().expect("not empty");
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push(Span::Text(plain));
    out.retain(|s| !matches!(s, Span::Text(t) if t.is_empty()));
    out
}

/// The text of a line of Markdown with no marks.
pub fn plain(text: &str) -> String {
    spans(text)
        .into_iter()
        .map(|s| match s {
            // (The text next to a small picture says its name.)
            Span::Picture(..) => String::new(),
            Span::Text(t) | Span::Bold(t) | Span::Code(t) | Span::Link(t, _) => t,
        })
        .collect()
}

// ---- Search ----

/// Words that do not help to find a topic (question words and the like).
const STOP: &[&str] = &[
    "a", "an", "the", "how", "do", "does", "did", "i", "can", "could", "what", "why", "where", "when", "which", "who",
    "is", "are", "was", "be", "to", "of", "in", "on", "at", "by", "my", "me", "it", "its", "this", "that", "these",
    "for", "with", "and", "or", "you", "your", "want", "there", "get", "should", "would", "will", "from", "as", "so",
    "if", "into", "than", "then", "some", "any", "use", "way", "make", "please",
];

/// The other words of the help search, in `data/help-words.toml` (P19 Part 1
/// Milestone 9, ADR 0384), for one language.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct HelpWords {
    /// The small words of the language (those of English are in [`STOP`]).
    stop: Vec<String>,
    /// Groups of words that mean the same in a question.
    same: Vec<Vec<String>>,
    /// More words of a section: `topic` (its head) or `topic#n` (its n-th
    /// heading), and the words that users say for it.
    asks: std::collections::BTreeMap<String, String>,
}

/// A small word that says nothing of the question ("how", "the"), in lower
/// case.
pub(crate) fn is_stop(word: &str) -> bool {
    STOP.contains(&word) || help_words().any(|w| w.stop.iter().any(|s| s == word || folded(s) == word))
}

/// The word in lower case with no accents ("tamano" for "tamaño") and with
/// the German letters as on a keyboard without them ("groesse" for "Größe"):
/// users type them so.
fn folded(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.to_lowercase().chars() {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            'á' | 'à' | 'â' | 'ã' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' => out.push('o'),
            'ú' | 'ù' | 'û' => out.push('u'),
            'ñ' => out.push('n'),
            'ç' => out.push('c'),
            c => out.push(c),
        }
    }
    out
}

/// The number of typing errors between two words (a letter that is wrong,
/// missing or too much, or two letters in the wrong order), if it is `most`
/// at most.
fn typing_errors(a: &[char], b: &[char], most: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut n = (last[j - 1] + same).min(last[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                n = n.min(before[j - 2] + 1);
            }
            row.push(n);
        }
        before = std::mem::replace(&mut last, row);
    }
    last.last().copied().filter(|n| *n <= most)
}

/// The words of English, and of the language of the program.
fn help_words() -> impl Iterator<Item = &'static HelpWords> {
    static ALL: std::sync::OnceLock<HashMap<String, HelpWords>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| toml::from_str(include_str!("../../../data/help-words.toml")).unwrap_or_default());
    let lang = crate::i18n::current();
    ["en", lang]
        .into_iter()
        .take(if lang == "en" { 1 } else { 2 })
        .filter_map(|l| all.get(l))
}

/// The words of the search in the language of the program, for the search of
/// the website: the small words, and the groups of the same meaning (each
/// word as its tokens).
#[cfg(test)]
pub(crate) fn search_words() -> (Vec<String>, Vec<Vec<Vec<String>>>) {
    let stop = STOP.iter().map(|s| s.to_string());
    let own = help_words().flat_map(|w| &w.stop).flat_map(|s| [s.clone(), folded(s)]);
    let stop: std::collections::BTreeSet<String> = stop.chain(own).collect();
    let stop = stop.into_iter().collect();
    let same = help_words().flat_map(|w| &w.same);
    (stop, same.map(|g| g.iter().map(|w| tokens(w)).collect()).collect())
}

/// A word reduced to its stem (a simple English stemmer).
pub fn stem(word: &str) -> String {
    let w = folded(word.trim_matches(|c: char| !c.is_alphanumeric()));
    let w = w.strip_suffix("'s").unwrap_or(&w).to_string();
    let n = w.chars().count();
    if !w.is_ascii() || n <= 3 {
        return w;
    }
    let undouble = |s: &str| -> String {
        let b = s.as_bytes();
        if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] && !matches!(b[b.len() - 1], b'l' | b's' | b'z') {
            s[..s.len() - 1].to_string()
        } else {
            s.to_string()
        }
    };
    let mut base = if n > 5 && w.ends_with("ing") {
        undouble(&w[..w.len() - 3])
    } else if n > 4 && w.ends_with("ies") {
        format!("{}y", &w[..w.len() - 3])
    } else if n > 4 && w.ends_with("ed") {
        undouble(&w[..w.len() - 2])
    } else if n > 4 && (w.ends_with("ches") || w.ends_with("shes") || w.ends_with("sses") || w.ends_with("xes")) {
        w[..w.len() - 2].to_string()
    } else if w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is") {
        w[..w.len() - 1].to_string()
    } else {
        w
    };
    // The last e goes, so "save", "saved" and "saving" have the same stem.
    if base.len() > 3 && base.ends_with('e') {
        base.pop();
    }
    base
}

/// A character of Japanese (kana or kanji): such text has no spaces
/// between its words.
pub fn cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF66..=0xFF9F)
}

/// The stems of the words of a text, with the stop words left out. A run
/// of Japanese characters gives each pair of characters next to each other
/// (a word of two characters or more then finds its pairs).
pub fn tokens(text: &str) -> Vec<String> {
    word_pairs(text).into_iter().map(|(_, stem)| stem).collect()
}

/// The words of a text as they are written ([`folded`]) and as [`tokens`].
fn word_pairs(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '\'')) {
        if w.is_empty() {
            continue;
        }
        if !w.chars().any(cjk) {
            if !is_stop(&w.to_lowercase()) {
                out.push((folded(w), stem(w)));
            }
            continue;
        }
        // Runs of Japanese and of other characters ("PDF" in "PDFを開く").
        let chars: Vec<char> = w.chars().collect();
        let mut start = 0;
        while start < chars.len() {
            let japanese = cjk(chars[start]);
            let end = (start..chars.len())
                .find(|&i| cjk(chars[i]) != japanese)
                .unwrap_or(chars.len());
            let run = &chars[start..end];
            if !japanese {
                let w: String = run.iter().collect();
                out.push((folded(&w), stem(&w)));
            } else {
                let pairs = run.windows(run.len().min(2)).map(|p| p.iter().collect::<String>());
                out.extend(pairs.map(|p| (p.clone(), p)));
            }
            start = end;
        }
    }
    out.retain(|(_, w)| !w.is_empty());
    out
}

/// The section has only links to other topics ("Next"): it answers nothing.
fn only_links(s: &Section) -> bool {
    s.marked
        .iter()
        .all(|m| matches!(spans(m).as_slice(), [Span::Link(..), ..]))
}

/// A section of a topic: the text under one heading.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub topic: usize,
    /// The number of its heading in the topic (0: the head of the topic).
    pub number: usize,
    pub heading: String,
    /// The paragraphs and list items, as plain text.
    pub passages: Vec<String>,
    /// The same passages with their marks (bold, links).
    pub marked: Vec<String>,
}

/// A search result.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub topic: usize,
    pub heading: String,
    /// The passage with most words of the question.
    pub snippet: String,
    /// The passage with its marks.
    pub marked: String,
    pub score: f32,
}

/// The search index of the topics.
#[derive(Debug, Clone, Default)]
pub struct Index {
    pub sections: Vec<Section>,
    /// The weighted term counts of each section.
    terms: Vec<HashMap<String, f32>>,
    lens: Vec<f32>,
    df: HashMap<String, usize>,
    avg: f32,
}

impl Index {
    pub fn new(topics: &[Topic]) -> Index {
        let mut sections = Vec::new();
        for (t, topic) in topics.iter().enumerate() {
            let mut number = 0;
            let mut cur = Section {
                topic: t,
                number,
                heading: topic.title.clone(),
                passages: Vec::new(),
                marked: Vec::new(),
            };
            for b in blocks(&topic.body) {
                match b {
                    Block::Heading(1, _) => {}
                    Block::Heading(_, h) => {
                        if !only_links(&cur) {
                            sections.push(cur);
                        }
                        number += 1;
                        cur = Section {
                            topic: t,
                            number,
                            heading: plain(&h),
                            passages: Vec::new(),
                            marked: Vec::new(),
                        };
                    }
                    Block::Para(p) => {
                        cur.passages.push(plain(&p));
                        cur.marked.push(p);
                    }
                    Block::List(_, items) => {
                        cur.passages.extend(items.iter().map(|i| plain(i)));
                        cur.marked.extend(items);
                    }
                    // A picture shows what the text says.
                    Block::Picture(..) | Block::Code(_) => {}
                    // Each row is a passage: "head: cell; head: cell".
                    Block::Table(rows) => {
                        let head = rows.first().cloned().unwrap_or_default();
                        for row in rows.iter().skip(1) {
                            let cells: Vec<String> = row
                                .iter()
                                .enumerate()
                                .map(|(i, c)| match head.get(i) {
                                    Some(h) if i > 0 => format!("{}: {c}", plain(h)),
                                    _ => c.clone(),
                                })
                                .collect();
                            let row = cells.join("; ");
                            cur.passages.push(plain(&row));
                            cur.marked.push(row);
                        }
                    }
                }
            }
            if !only_links(&cur) {
                sections.push(cur);
            }
        }
        let mut terms = Vec::with_capacity(sections.len());
        let mut lens = Vec::with_capacity(sections.len());
        let mut df: HashMap<String, usize> = HashMap::new();
        for s in &sections {
            let topic = &topics[s.topic];
            let mut m: HashMap<String, f32> = HashMap::new();
            let mut add = |text: &str, w: f32| {
                for tok in tokens(text) {
                    *m.entry(tok).or_default() += w;
                }
            };
            add(&topic.title, 2.0);
            add(&s.heading, 3.0);
            add(&topic.keywords.join(" "), 1.0);
            for p in &s.passages {
                add(p, 1.0);
            }
            let key = match s.number {
                0 => topic.id.clone(),
                n => format!("{}#{n}", topic.id),
            };
            for w in help_words().filter_map(|w| w.asks.get(&key)) {
                add(w, 3.0);
            }
            for k in m.keys() {
                *df.entry(k.clone()).or_default() += 1;
            }
            lens.push(m.values().sum());
            terms.push(m);
        }
        let avg = if lens.is_empty() {
            1.0
        } else {
            lens.iter().sum::<f32>() / lens.len() as f32
        };
        Index {
            sections,
            terms,
            lens,
            df,
            avg,
        }
    }

    /// The weighted words of the section `i` and their sum.
    #[cfg(test)]
    pub(crate) fn words_of(&self, i: usize) -> (&HashMap<String, f32>, f32) {
        (&self.terms[i], self.lens[i])
    }

    /// The number of sections of each word, and the mean sum of a section.
    #[cfg(test)]
    pub(crate) fn counts(&self) -> (&HashMap<String, usize>, f32) {
        (&self.df, self.avg)
    }

    /// The words of the help that are nearest to a word with a typing error
    /// (`word`: as the user wrote it, `stem`: its stem), at most three. One
    /// error in a word of four letters or more, two in a word of eight.
    fn nearest(&self, word: &str, stem: &str) -> Vec<String> {
        let ways = [word, stem].map(|w| w.chars().collect::<Vec<char>>());
        let plain = |w: &[char]| w.len() >= 4 && w.iter().all(|c| c.is_alphabetic() && !cjk(*c));
        let mut near: Vec<(usize, std::cmp::Reverse<usize>, &String)> = Vec::new();
        for (known, df) in &self.df {
            let k: Vec<char> = known.chars().collect();
            if k.len() < 3 || k.iter().any(|c| cjk(*c)) {
                continue;
            }
            let errors = ways
                .iter()
                .filter(|w| plain(w))
                .filter_map(|w| typing_errors(w, &k, if w.len() < 8 { 1 } else { 2 }))
                .min();
            if let Some(n) = errors {
                near.push((n, std::cmp::Reverse(*df), known));
            }
        }
        near.sort();
        let best = near.first().map_or(0, |n| n.0);
        let best = near.into_iter().filter(|n| n.0 == best);
        best.take(3).map(|(.., w)| w.clone()).collect()
    }

    /// The query terms with their weights: the words of the question (1; a
    /// word that the help does not have: the nearest words, 0.6, because it
    /// can also be a word that says nothing), and the words of the same
    /// meaning (0.5).
    fn query_terms(&self, q: &str) -> Vec<(String, f32)> {
        let groups: Vec<Vec<Vec<String>>> = help_words()
            .flat_map(|w| &w.same)
            .map(|group| group.iter().map(|g| tokens(g)).collect())
            .collect();
        let known = |t: &String| self.df.contains_key(t) || groups.iter().flatten().flatten().any(|w| w == t);
        let mut out: Vec<(String, f32)> = Vec::new();
        for (word, t) in word_pairs(q) {
            let (terms, weight) = match known(&t) {
                true => (vec![t], 1.0),
                false => (self.nearest(&word, &t), 0.6),
            };
            for t in terms {
                if !out.iter().any(|(w, _)| *w == t) {
                    out.push((t, weight));
                }
            }
        }
        // A word of Japanese is more than one token: all of them are in the
        // question. A word that is only near to a word of the user brings
        // its group with less weight.
        let asked: HashMap<String, f32> = out.iter().cloned().collect();
        for words in groups {
            let weight = |w: &Vec<String>| w.iter().map(|t| asked.get(t).copied().unwrap_or(0.0)).reduce(f32::min);
            let weight = words.iter().filter_map(weight).fold(0.0, f32::max);
            if weight > 0.0 {
                for t in words.into_iter().flatten() {
                    if !out.iter().any(|(w, _)| *w == t) {
                        out.push((t, 0.5 * weight));
                    }
                }
            }
        }
        out
    }

    /// The sections that answer `q`, the best first (at most `max`).
    pub fn search(&self, q: &str, max: usize) -> Vec<Hit> {
        const K1: f32 = 1.2;
        const B: f32 = 0.75;
        let terms = self.query_terms(q);
        if terms.is_empty() {
            return Vec::new();
        }
        let n = self.sections.len() as f32;
        let mut scored: Vec<(usize, f32)> = (0..self.sections.len())
            .filter_map(|i| {
                let mut score = 0.0;
                for (t, w) in &terms {
                    let Some(&tf) = self.terms[i].get(t) else { continue };
                    let df = *self.df.get(t).unwrap_or(&0) as f32;
                    let idf = ((n - df + 0.5) / (df + 0.5) + 1.0).ln();
                    let norm = tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * self.lens[i] / self.avg));
                    score += w * idf * norm;
                }
                (score > 0.0).then_some((i, score))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored
            .into_iter()
            .take(max)
            .map(|(i, score)| {
                let s = &self.sections[i];
                let best = s
                    .passages
                    .iter()
                    .enumerate()
                    .map(|(k, p)| {
                        let words: HashSet<String> = tokens(p).into_iter().collect();
                        let m: f32 = terms.iter().filter(|(t, _)| words.contains(t)).map(|(_, w)| w).sum();
                        (k, m)
                    })
                    .fold(None::<(usize, f32)>, |best, (k, m)| match best {
                        Some((_, bm)) if bm >= m => best,
                        _ => Some((k, m)),
                    })
                    .map_or(0, |(k, _)| k);
                Hit {
                    topic: s.topic,
                    heading: s.heading.clone(),
                    snippet: s.passages.get(best).cloned().unwrap_or_default(),
                    marked: s.marked.get(best).cloned().unwrap_or_default(),
                    score,
                }
            })
            .collect()
    }
}

// ---- The Help window ----

/// The state of the Help window.
#[derive(Default)]
pub struct HelpState {
    pub open: bool,
    /// The window closed for a sample: **Help > Help** opens it again at its
    /// topic.
    pub again: bool,
    /// The topics and the index, made when the window first shows.
    topics: Vec<Topic>,
    index: Index,
    /// The commands that each topic names, made when it shows first.
    names: HashMap<String, Names>,
    /// The topic that shows.
    pub current: String,
    /// A text to show and mark in the topic (a heading or a command name).
    pub find: Option<String>,
    /// The mark scrolled into view already (with no mark: the start of the
    /// topic).
    scrolled: bool,
    /// The scroll place of the topic, for the tests.
    #[cfg(test)]
    offset: f32,
    pub query: String,
    /// The results of the last search; `None`: the topic shows.
    pub results: Option<Vec<Hit>>,
    /// The results are new: a question with no answer is not on the list yet.
    fresh: bool,
    /// The list of the topics shows in the place of the topic (on a phone,
    /// which has no room for both).
    list: bool,
    /// The topics before, for Back.
    back: Vec<String>,
    /// The language of the topics.
    lang: String,
    /// The keys of sketch mode in the topics (the user can change them).
    sketch_keys: Vec<(crate::ribbon::SketchCmd, egui::Key)>,
    /// The keys of the commands in the topics (ADR 0310).
    keys: crate::shortcuts::KeyMap,
}

impl HelpState {
    /// Makes the topics and the index, once, and again when the language
    /// or the keys change.
    pub fn ensure(&mut self, ctx: &egui::Context) {
        let lang = crate::i18n::current();
        let keys = crate::sketch::keys::published(ctx);
        let commands = crate::shortcuts::published();
        if self.topics.is_empty() || self.lang != lang || self.sketch_keys != keys || self.keys != commands {
            self.sketch_keys = keys;
            self.keys = commands;
            self.topics = all_topics(ctx);
            self.index = Index::new(&self.topics);
            self.names.clear();
            self.lang = lang.to_string();
            // The old results are in the old language.
            self.results = None;
        }
    }

    /// Makes the topics again (the user has a new lesson).
    pub fn forget(&mut self) {
        self.topics.clear();
    }

    /// The title of topic `id` in the language of the program.
    pub fn title(&self, id: &str) -> Option<String> {
        self.topics.iter().find(|t| t.id == id).map(|t| t.title.clone())
    }

    /// The body of topic `id` as the window has it (empty if none).
    #[cfg(test)]
    pub fn topic_body(&self, id: &str) -> String {
        self.topics
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.body.clone())
            .unwrap_or_default()
    }

    pub fn search(&mut self, q: &str) {
        self.query = q.to_string();
        self.results = Some(self.index.search(q, 8));
        self.fresh = true;
        self.scrolled = false;
    }

    /// The commands that the topic `id` names (from the topics of now).
    fn learn_names(&mut self, id: &str) {
        if !self.names.contains_key(id)
            && let Some(t) = self.topics.iter().find(|t| t.id == id)
        {
            self.names.insert(id.to_string(), Names::of(id, &t.body));
        }
    }

    fn go(&mut self, id: &str, find: Option<String>) {
        self.list = false;
        if self.current != id && !self.current.is_empty() {
            self.back.push(self.current.clone());
        }
        self.current = id.to_string();
        self.find = find;
        self.scrolled = false;
        self.results = None;
    }
}

impl AppState {
    /// Opens the Help window at topic `id`, and marks the text `find` in it.
    pub fn open_help(&mut self, id: &str, find: Option<&str>) {
        self.help.open = true;
        self.help.go(id, find.map(str::to_string));
    }

    /// **Help > Help**: the first topic, or the topic that a sample closed.
    pub fn help_contents(&mut self) {
        if std::mem::take(&mut self.help.again) && !self.help.current.is_empty() {
            self.help.open = true;
        } else {
            self.open_help("getting-started", None);
        }
    }

    /// Opens the Help window with the answers to a question.
    pub fn ask_help(&mut self, question: &str) {
        self.help.open = true;
        self.help.query = question.to_string();
        self.help_ask_pending = true;
    }

    /// F1: the help of the ribbon command under the pointer, of the window
    /// under the pointer (its topic, from [`window_topic`]), or of the
    /// active tool.
    pub fn help_f1(&mut self, window: Option<&str>) {
        if self.hover_cmd.is_none()
            && let Some(topic) = window
        {
            self.open_help(topic, None);
            return;
        }
        let cmd = self
            .hover_cmd
            .or_else(|| (self.tool != Tool::Select).then_some(Cmd::Tool(self.tool)));
        let open = self.settings.ribbon_tab;
        match cmd.and_then(|c| crate::ribbon::tab_of(c, open).map(|t| (c, t))) {
            Some((c, tab)) => {
                let label = c.meta().1;
                self.open_help(&ribbon_id(tab), Some(label));
            }
            None => self.open_help("getting-started", None),
        }
    }
}

/// The width of a picture in a line or a cell, points.
const SMALL_PICTURE_W: f32 = 104.0;

/// Shows Markdown spans in a wrapped line. Returns a link that was clicked.
pub(crate) fn show_spans(ui: &mut egui::Ui, text: &str, strong: bool) -> Option<String> {
    show_spans_with(ui, text, strong, None)
}

/// As [`show_spans`]; a bold text that names a command of `names` is a link
/// that shows where the command is (`show_me`, ADR 0380).
fn show_spans_with(ui: &mut egui::Ui, text: &str, strong: bool, names: Option<&Names>) -> Option<String> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for s in spans(text) {
            match s {
                Span::Text(t) => {
                    let r = RichText::new(t);
                    ui.label(if strong { r.strong() } else { r });
                }
                Span::Bold(t) => match names.and_then(|n| n.get(&t)) {
                    Some(_) => {
                        let r = ui.link(RichText::new(&t).strong());
                        if r.on_hover_text(tr("Show where this is on the ribbon")).clicked() {
                            clicked = Some(format!("{}{t}", crate::show_me::LINK));
                        }
                    }
                    None => {
                        ui.label(RichText::new(t).strong());
                    }
                },
                Span::Code(t) => {
                    ui.label(RichText::new(t).code());
                }
                Span::Link(t, id) => {
                    if ui.link(t).clicked() {
                        clicked = Some(id);
                    }
                }
                Span::Picture(t, id) => {
                    let name = id.strip_prefix(crate::samples::LINK).unwrap_or(&id);
                    let width = SMALL_PICTURE_W.min(ui.available_width());
                    if crate::try_it::picture_button(ui, name, &t, width) {
                        clicked = Some(id);
                    }
                }
            }
        }
    });
    clicked
}

/// A picture of the help.
#[derive(Clone)]
pub(crate) enum HelpPicture {
    Here(egui::TextureHandle),
    /// Only in a page: the picture is on its way. It has this size.
    Coming(egui::Vec2),
    /// There is no such picture.
    Not,
}

impl HelpPicture {
    /// Shows the picture, not larger than `scale` of its size makes it; a
    /// box of the same size keeps its place while it comes.
    pub(crate) fn show(&self, ui: &mut egui::Ui, text: &str, scale: impl Fn(egui::Vec2) -> f32) {
        match self {
            HelpPicture::Here(tex) => {
                let size = tex.size_vec2();
                ui.add(egui::Image::new((tex.id(), size * scale(size))).alt_text(text));
            }
            HelpPicture::Coming(size) => {
                let (rect, resp) = ui.allocate_exact_size(*size * scale(*size), egui::Sense::hover());
                crate::a11y::named(resp, text);
                let v = ui.visuals();
                ui.painter().rect_filled(rect, 4.0, v.extreme_bg_color);
                let font = egui::FontId::proportional(16.0);
                let color = v.weak_text_color();
                ui.painter()
                    .text(rect.center(), egui::Align2::CENTER_CENTER, "…", font, color);
            }
            HelpPicture::Not => {
                ui.weak(crate::i18n::fill("(The picture \"{}\" is not there.)", &[&text]));
            }
        }
    }
}

/// The help picture `name` in the language of the program; its texture is
/// made one time.
pub(crate) fn picture_texture(ctx: &egui::Context, name: &str) -> HelpPicture {
    let lang = crate::i18n::current();
    let id = egui::Id::new(("help picture", lang, name));
    if let Some(t) = ctx.data(|d| d.get_temp::<HelpPicture>(id)) {
        return t;
    }
    let Some(bytes) = picture_bytes(name, lang) else {
        return HelpPicture::Not;
    };
    let bytes = match crate::web::help_picture(bytes) {
        Ok(bytes) => bytes,
        Err(size) => return HelpPicture::Coming(size.into()),
    };
    let made = image::load_from_memory(&bytes)
        .ok()
        .map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            ctx.load_texture(format!("help {name}"), image, egui::TextureOptions::LINEAR)
        })
        .map_or(HelpPicture::Not, HelpPicture::Here);
    ctx.data_mut(|d| d.insert_temp(id, made.clone()));
    made
}

/// The card of a tutorial: its time, its level, its path, the tutorial
/// before it (a link) and its lesson (`id` of the tutorial; `place`: the
/// stage where its lesson stopped, and if it can go on from there). Returns a link that was clicked.
fn show_card(ui: &mut egui::Ui, id: &str, card: &Card, all: &[Topic], place: Option<(usize, bool)>) -> Option<String> {
    let mut link = None;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if let Some(m) = card.minutes {
                ui.label(crate::i18n::fill("About {} minutes", &[&m]));
                ui.weak("·");
            }
            if let Some(l) = &card.level {
                ui.label(level_name(l));
                ui.weak("·");
            }
            if let Some(p) = &card.path {
                ui.label(crate::i18n::fill("Path: {}", &[&path_name(p)]));
            }
        });
        if let Some(before) = &card.before
            && let Some(t) = all.iter().find(|t| t.id == *before)
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Do this tutorial first:"));
                if ui.link(&t.title).clicked() {
                    link = Some(t.id.clone());
                }
            });
        }
        if crate::steps::has(id) {
            ui.horizontal_wrapped(|ui| {
                let tip = tr("Do this tutorial in the program: the lesson shows one step at a time, marks what to click and checks the design.");
                if let Some((at, goes_on)) = place {
                    if goes_on
                        && ui
                        .button(crate::i18n::fill("Go On at Step {}", &[&at.saturating_add(1)]))
                        .on_hover_text(tip)
                        .clicked()
                    {
                        link = Some(format!("{}{id}@{at}", crate::lesson::LINK));
                    }
                    if ui.button(tr("Start Again")).on_hover_text(tip).clicked() {
                        link = Some(format!("{}{id}", crate::lesson::LINK));
                    }
                } else if ui.button(tr("Start the Lesson")).on_hover_text(tip).clicked() {
                    link = Some(format!("{}{id}", crate::lesson::LINK));
                }
            });
        }
    });
    link
}

/// Shows a topic. Returns a link that was clicked. `all` are the topics
/// (the titles of the links of a card).
fn show_topic(
    ui: &mut egui::Ui,
    topic: &Topic,
    all: &[Topic],
    find: Option<&str>,
    scrolled: &mut bool,
    place: Option<(usize, bool)>,
    names: Option<&Names>,
) -> Option<String> {
    let mut link = None;
    let find = find.map(str::to_lowercase);
    let mut marked = false;
    for b in blocks(&topic.body) {
        let text = match &b {
            Block::Heading(_, t) | Block::Para(t) => plain(t),
            Block::List(_, items) => items.iter().map(|i| plain(i)).collect::<Vec<_>>().join(" "),
            Block::Table(rows) => rows.iter().flatten().map(|c| plain(c)).collect::<Vec<_>>().join(" "),
            Block::Picture(text, _) => text.clone(),
            Block::Code(c) => c.clone(),
        };
        let mark = !marked && find.as_ref().is_some_and(|f| text.to_lowercase().contains(f.as_str()));
        let mut draw = |ui: &mut egui::Ui| match &b {
            Block::Heading(level, t) => {
                ui.add_space(if *level == 1 { 2.0 } else { 8.0 });
                let size = match level {
                    1 => 20.0,
                    2 => 16.0,
                    _ => 14.0,
                };
                ui.label(RichText::new(plain(t)).size(size).strong());
                if *level == 1 && topic.card != Card::default() {
                    ui.add_space(4.0);
                    if let Some(l) = show_card(ui, &topic.id, &topic.card, all, place) {
                        link = Some(l);
                    }
                }
            }
            Block::Para(t) => {
                if let Some(l) = show_spans_with(ui, t, false, names) {
                    link = Some(l);
                }
            }
            Block::Code(c) => {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(c).code()).wrap());
                });
                if ui.small_button(tr("Copy the Text")).clicked() {
                    ui.ctx().copy_text(c.clone());
                }
            }
            // The picture of a sample: the program makes it from the
            // stitches, and a click opens the sample.
            Block::Picture(text, name) if name.starts_with(crate::samples::LINK) => {
                let sample = name.trim_start_matches(crate::samples::LINK);
                let width = crate::kit::picture_width(ui, crate::try_it::PICTURE[0] as f32);
                let mut go = crate::try_it::picture_button(ui, sample, text, width);
                ui.horizontal_wrapped(|ui| {
                    go |= ui
                        .button(tr("Try It"))
                        .on_hover_text(tr("Try It: open this sample in a new tab and change its settings"))
                        .clicked();
                    ui.weak(text);
                });
                if go {
                    link = Some(name.clone());
                }
            }
            Block::Picture(text, name) => {
                let width = ui.available_width();
                picture_texture(ui.ctx(), name).show(ui, text, |size| (width / size.x).min(1.0));
            }
            Block::List(numbered, items) => {
                for (k, item) in items.iter().enumerate() {
                    // In a long list, mark only the item with the text.
                    let item_mark = mark
                        && items.len() > 1
                        && find
                            .as_ref()
                            .is_some_and(|f| plain(item).to_lowercase().contains(f.as_str()));
                    let mut row = |ui: &mut egui::Ui| {
                        ui.horizontal_top(|ui| {
                            let bullet = match numbered {
                                Some(first) => format!("{}.", *first as usize + k),
                                None => "•".into(),
                            };
                            ui.add_sized([18.0, 14.0], egui::Label::new(bullet));
                            if let Some(l) = show_spans_with(ui, item, false, names) {
                                link = Some(l);
                            }
                        })
                        .response
                    };
                    if item_mark {
                        let r = egui::Frame::new()
                            .fill(ui.visuals().selection.bg_fill.gamma_multiply(0.35))
                            .corner_radius(3.0)
                            .show(ui, |ui| row(ui))
                            .response;
                        if !*scrolled {
                            r.scroll_to_me(Some(egui::Align::Center));
                            *scrolled = true;
                        }
                    } else {
                        row(ui);
                    }
                }
            }
            Block::Table(rows) => {
                let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let col_w = (ui.available_width() / cols as f32 - 12.0).max(60.0);
                egui::Grid::new(ui.next_auto_id())
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for (r, row) in rows.iter().enumerate() {
                            for cell in row {
                                ui.scope(|ui| {
                                    ui.set_max_width(col_w);
                                    if let Some(l) = show_spans_with(ui, cell, r == 0, names) {
                                        link = Some(l);
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
            }
        };
        let whole = mark && !matches!(&b, Block::List(_, items) if items.len() > 1);
        if whole {
            let r = egui::Frame::new()
                .fill(ui.visuals().selection.bg_fill.gamma_multiply(0.35))
                .corner_radius(3.0)
                .show(ui, |ui| draw(ui))
                .response;
            if !*scrolled {
                r.scroll_to_me(Some(egui::Align::TOP));
                *scrolled = true;
            }
        } else {
            draw(ui);
        }
        marked |= mark;
        ui.add_space(4.0);
    }
    link
}

/// The list of the topics. A click puts the topic in `go`.
fn topics_ui(ui: &mut egui::Ui, h: &HelpState, go: &mut Option<(String, Option<String>)>) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for g in Group::ALL {
            ui.label(RichText::new(g.label()).strong());
            let mut entry = |ui: &mut egui::Ui, t: &Topic| {
                let on = h.results.is_none() && t.id == h.current;
                if ui.selectable_label(on, &t.title).clicked() {
                    *go = Some((t.id.clone(), None));
                }
            };
            if g == Group::Tutorials {
                // All tutorials, then each path with its tutorials.
                for t in h.topics.iter().filter(|t| t.id == TUTORIALS_ID) {
                    entry(ui, t);
                }
                for (path, _) in PATHS {
                    let list = path_tutorials(&h.topics, path);
                    if !list.is_empty() {
                        ui.weak(path_name(path));
                        for t in list {
                            entry(ui, t);
                        }
                    }
                }
            } else {
                for t in h.topics.iter().filter(|t| t.group == g) {
                    entry(ui, t);
                }
            }
            ui.add_space(6.0);
        }
    });
}

/// **Show Me** for the first command that the passage `text` names. Returns
/// its link when it is clicked.
fn show_button(ui: &mut egui::Ui, names: Option<&Names>, text: &str) -> Option<String> {
    let name = names?.first_in(text)?;
    ui.small_button(tr("Show Me"))
        .on_hover_text(tr("Show where this is on the ribbon"))
        .clicked()
        .then(|| format!("{}{name}", crate::show_me::LINK))
}

/// The link from the topic `id` to its page on the website. It opens a new
/// tab: in the web version, the same tab has the program.
fn web_link(ui: &mut egui::Ui, id: &str) -> egui::Response {
    let page = web_page(HELP_ADDRESS, crate::i18n::current(), id);
    ui.add(egui::Hyperlink::from_label_and_url(tr("On the Web"), page).open_in_new_tab(true))
        .on_hover_text(tr(
            "Opens this topic on the website of the help. You can send its address to others.",
        ))
}

/// The Help window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    // (Show Me hides the window while it is over the mark.)
    if !st.help.open || st.shown.as_ref().is_some_and(|s| s.hides_help) {
        return;
    }
    st.help.ensure(ctx);
    if std::mem::take(&mut st.help_ask_pending) {
        let q = st.help.query.clone();
        st.help.search(&q);
    }
    if st.help.current.is_empty() {
        st.help.current = "getting-started".into();
    }
    let mut open = true;
    let mut go: Option<(String, Option<String>)> = None;
    // The stage where the lesson of the topic can go on, if its design is
    // still there.
    let at = st.settings.lessons.get(&st.help.current).copied().filter(|at| *at > 0);
    let place = at.map(|at| (at, st.lesson_goes_on(&st.help.current, at)));
    let questions = st.settings.questions.clone();
    let mut asked: Option<Asked> = None;
    let h = &mut st.help;
    // A question with no answer goes on the list, one time.
    if std::mem::take(&mut h.fresh) && h.results.as_ref().is_some_and(Vec::is_empty) {
        asked = Some(Asked::Keep(h.query.clone()));
    }
    let hits: Vec<String> = h
        .results
        .iter()
        .flatten()
        .map(|r| h.topics[r.topic].id.clone())
        .collect();
    let current = h.current.clone();
    for id in hits.iter().chain([&current]) {
        h.learn_names(id);
    }
    crate::kit::Window::new(tr("Help"))
        .id(egui::Id::new("Help"))
        .open(&mut open)
        .default_size([780.0, 560.0])
        .resizable(true)
        .fit_screen(ctx)
        .show(ctx, |ui| {
            let phone = crate::kit::on_phone(ctx);
            crate::kit::row(ui, |ui| {
                if ui
                    .add_enabled(!h.back.is_empty(), egui::Button::new(tr("◀ Back")))
                    .clicked()
                    && let Some(prev) = h.back.pop()
                {
                    h.current = prev;
                    h.find = None;
                    // Back shows the place where the user was.
                    h.scrolled = true;
                    h.results = None;
                }
                if phone {
                    ui.toggle_value(&mut h.list, tr("All topics"));
                    crate::kit::next_line(ui);
                }
                let r = ui.add(
                    egui::TextEdit::singleline(&mut h.query)
                        .hint_text(tr("Ask a question, for example: how do I make the letters larger"))
                        .desired_width(ui.available_width() - 70.0),
                );
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(tr("Search")).clicked() || enter {
                    let q = h.query.clone();
                    h.search(&q);
                    h.list = false;
                }
            });
            ui.separator();
            if phone && h.list {
                topics_ui(ui, h, &mut go);
                return;
            }
            if !phone {
                egui::Panel::left("help_contents")
                    .resizable(true)
                    .default_size(190.0)
                    .show(ui, |ui| {
                        topics_ui(ui, h, &mut go);
                    });
            }
            // Each topic has its own scroll place. A topic with no mark opens
            // at its start, not at the place of the topic before it.
            let mut area = egui::ScrollArea::vertical()
                .id_salt((&h.current, h.results.is_some()))
                .auto_shrink(false);
            if !h.scrolled && (h.find.is_none() || h.results.is_some()) {
                area = area.vertical_scroll_offset(0.0);
                h.scrolled = true;
            }
            let _shown = area.show(ui, |ui| match &h.results {
                Some(hits) if hits.is_empty() => {
                    ui.label(tr(
                        "No answer in the help. Try other words, or open a topic on the left.",
                    ));
                    questions_ui(ui, &questions, &mut asked);
                }
                Some(hits) => {
                    let best = &hits[0];
                    let topic = &h.topics[best.topic];
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(RichText::new(tr("Answer")).strong());
                        let names = h.names.get(&topic.id);
                        if let Some(l) = show_spans_with(ui, &best.marked, false, names) {
                            go = Some((l, None));
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.link(format!("{} › {}", topic.title, best.heading)).clicked() {
                                go = Some((topic.id.clone(), Some(best.heading.clone())));
                            }
                            if let Some(l) = show_button(ui, names, &best.marked) {
                                go = Some((l, None));
                            }
                        });
                    });
                    ui.add_space(8.0);
                    if hits.len() > 1 {
                        ui.label(RichText::new(tr("More")).strong());
                    }
                    for hit in &hits[1..] {
                        let topic = &h.topics[hit.topic];
                        ui.horizontal_wrapped(|ui| {
                            if ui.link(format!("{} › {}", topic.title, hit.heading)).clicked() {
                                go = Some((topic.id.clone(), Some(hit.heading.clone())));
                            }
                            if let Some(l) = show_button(ui, h.names.get(&topic.id), &hit.marked) {
                                go = Some((l, None));
                            }
                        });
                        ui.weak(&hit.snippet);
                        ui.add_space(4.0);
                    }
                    ui.add_space(4.0);
                    let kept = questions.iter().any(|q| same_question(q, &h.query));
                    if kept {
                        questions_ui(ui, &questions, &mut asked);
                    } else if ui
                        .button(tr("This Is Not the Answer"))
                        .on_hover_text(tr("Keeps the question in a list on this computer. You can send the list with your feedback. The program sends nothing."))
                        .clicked()
                    {
                        asked = Some(Asked::Keep(h.query.clone()));
                    }
                }
                None => {
                    if let Some(topic) = h.topics.iter().find(|t| t.id == h.current)
                        && let Some(id) = show_topic(
                            ui,
                            topic,
                            &h.topics,
                            h.find.as_deref(),
                            &mut h.scrolled,
                            place,
                            h.names.get(&topic.id),
                        )
                    {
                        go = Some((id, None));
                    }
                    // (A lesson of the user is not on the website.)
                    if !crate::lesson::shared::is_own(&h.current) {
                        ui.separator();
                        web_link(ui, &h.current);
                    }
                }
            });
            #[cfg(test)]
            {
                h.offset = _shown.state.offset.y;
            }
        });
    if let Some((id, find)) = go {
        if let Some(name) = id.strip_prefix(crate::samples::LINK) {
            // A start design opens; the help stays.
            st.try_it(name);
        } else if let Some(rest) = id.strip_prefix(crate::lesson::LINK) {
            // A lesson starts (at its stage); the help closes.
            let (tutorial, at) = rest.split_once('@').unwrap_or((rest, "0"));
            st.start_lesson(tutorial, at.parse().unwrap_or(0));
        } else if let Some(text) = id.strip_prefix(crate::show_me::LINK) {
            // The name as the topic (or an answer) means it.
            let topics = hits.iter().chain([&current]);
            let target = topics.filter_map(|t| st.help.names.get(t)).find_map(|n| n.get(text));
            match target {
                Some(t) => st.show_me(t),
                None => st.show_link(text),
            }
        } else {
            st.help.go(&id, find);
        }
    }
    match asked {
        Some(Asked::Keep(q)) => st.keep_question(&q),
        Some(Asked::Copy) => {
            ctx.copy_text(st.settings.questions.join("\n"));
            st.message = tr("The questions are on the clipboard.").into();
        }
        Some(Asked::Clear) => {
            let mut s = st.settings.clone();
            s.questions.clear();
            st.set_settings(s);
        }
        None => {}
    }
    if !open {
        st.help.open = false;
    }
}

/// What the user does with the list of questions with no answer.
enum Asked {
    Keep(String),
    Copy,
    Clear,
}

/// The most questions with no answer that the settings keep.
const MOST_QUESTIONS: usize = 100;

/// The question as the list keeps it: one space between the words, and not
/// too long.
fn tidy_question(q: &str) -> String {
    let q = q.split_whitespace().collect::<Vec<_>>().join(" ");
    let q: String = q.chars().take(200).collect();
    q.trim_end().to_string()
}

fn same_question(a: &str, b: &str) -> bool {
    tidy_question(a).to_lowercase() == tidy_question(b).to_lowercase()
}

impl AppState {
    /// Keeps a question that the help has no answer for, in the settings
    /// (P19 Part 1 Milestone 9). The program sends the list to nobody.
    fn keep_question(&mut self, q: &str) {
        let q = tidy_question(q);
        if q.is_empty() || self.settings.questions.iter().any(|k| same_question(k, &q)) {
            return;
        }
        let mut s = self.settings.clone();
        s.questions.push(q);
        let more = s.questions.len().saturating_sub(MOST_QUESTIONS);
        s.questions.drain(..more);
        self.set_settings(s);
    }
}

/// The list of the questions with no answer, folded.
fn questions_ui(ui: &mut egui::Ui, questions: &[String], asked: &mut Option<Asked>) {
    if questions.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.weak(tr("The question is on a list on this computer. You can send the list with your feedback. The program sends nothing."));
    egui::CollapsingHeader::new(crate::i18n::fill("Questions with No Answer ({})", &[&questions.len()]))
        .id_salt("help questions")
        .show(ui, |ui| {
            for q in questions {
                ui.add(egui::Label::new(q).wrap());
            }
            crate::kit::row(ui, |ui| {
                if ui.button(tr("Copy the List")).clicked() {
                    *asked = Some(Asked::Copy);
                }
                if ui.button(tr("Clear the List")).clicked() {
                    *asked = Some(Asked::Clear);
                }
            });
        });
}

/// The questions of the test of the answers, in the language `lang`.
#[cfg(test)]
pub(crate) fn questions_of_users(lang: &str) -> Vec<&'static str> {
    let own = tests::QUESTIONS.iter().filter(|(l, ..)| *l == lang);
    let typed = tests::TYPED.iter().filter(|(l, ..)| *l == lang);
    own.map(|(_, q, _)| *q).chain(typed.map(|(_, q, _)| *q)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    fn topics() -> Vec<Topic> {
        all_topics(&crate::test_util::ready_context())
    }

    /// On macOS the shortcuts show as symbols (⌘S); the topics of the
    /// ribbon and the keyboard are made there too.
    #[test]
    fn the_topics_are_made_on_macos_too() {
        let ctx = crate::test_util::ready_context();
        ctx.set_os(egui::os::OperatingSystem::Mac);
        let all = all_topics(&ctx);
        let keys = all.iter().find(|t| t.id == KEYBOARD_ID).expect("the keyboard topic");
        assert!(!keys.body.is_empty());
    }

    #[test]
    fn the_files_read_and_the_links_go_to_topics() {
        let all = topics();
        assert_eq!(
            all.iter()
                .filter(|t| t.group != Group::Ribbon && t.id != KEYBOARD_ID && t.id != TUTORIALS_ID)
                .count(),
            FILES.len()
        );
        let ids: HashSet<&str> = all.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), all.len(), "the ids are unique");
        for t in &all {
            assert!(!t.body.is_empty(), "{}", t.id);
            for b in blocks(&t.body) {
                let texts = match b {
                    Block::Heading(_, s) | Block::Para(s) => vec![s],
                    Block::List(_, items) => items,
                    Block::Table(rows) => rows.into_iter().flatten().collect(),
                    Block::Picture(..) | Block::Code(_) => Vec::new(),
                };
                for s in texts {
                    for sp in spans(&s) {
                        if let Span::Link(_, id) | Span::Picture(_, id) = sp {
                            if let Some(name) = id.strip_prefix(crate::samples::LINK) {
                                assert!(
                                    crate::samples::design(name).is_some(),
                                    "{}: no start design {name}",
                                    t.id
                                );
                            } else if let Some(lesson) = id.strip_prefix(crate::lesson::LINK) {
                                assert!(crate::steps::file(lesson).is_some(), "{}: no lesson {lesson}", t.id);
                            } else {
                                assert!(ids.contains(id.as_str()), "{}: a link to {id}", t.id);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The shape of a topic: its kinds of blocks, the items of each list,
    /// the rows and cells of each table, the links and the code.
    fn shape(body: &str) -> Vec<String> {
        let marks = |s: &str| -> Vec<String> {
            spans(s)
                .into_iter()
                .filter_map(|sp| match sp {
                    Span::Link(_, id) => Some(format!("link {id}")),
                    Span::Picture(_, id) => Some(format!("picture {id}")),
                    Span::Code(c) => Some(format!("code {c}")),
                    _ => None,
                })
                .collect()
        };
        let mut out = Vec::new();
        for b in blocks(body) {
            match b {
                Block::Heading(level, h) => {
                    out.push(format!("heading {level}"));
                    out.extend(marks(&h));
                }
                Block::Para(p) => {
                    out.push("paragraph".into());
                    out.extend(marks(&p));
                }
                Block::List(numbered, items) => {
                    out.push(format!("list {numbered:?} {}", items.len()));
                    for i in &items {
                        out.extend(marks(i));
                    }
                }
                Block::Table(rows) => {
                    out.push(format!("table {}", rows.len()));
                    for r in &rows {
                        out.push(format!("row {}", r.len()));
                        for c in r {
                            out.extend(marks(c));
                        }
                    }
                }
                Block::Picture(_, name) => out.push(format!("picture {name}")),
                Block::Code(c) => out.push(format!("code {c}")),
            }
        }
        out
    }

    /// Each picture of a topic is there in the language of the topic, or
    /// with no text (P19 Part 2). Each picture that is built in is in a
    /// topic and reads.
    #[test]
    fn each_picture_of_a_topic_is_there() {
        let english = FILES.iter().filter_map(|f| parse_topic(f)).map(|t| ("en", t));
        let translated = HELP_TRANSLATIONS
            .iter()
            .filter_map(|(code, _, text)| parse_topic(text).map(|t| (*code, t)));
        for (code, t) in english.chain(translated) {
            for b in blocks(&t.body) {
                if let Block::Picture(text, name) = b {
                    if let Some(sample) = name.strip_prefix(crate::samples::LINK) {
                        assert!(
                            crate::samples::design(sample).is_some(),
                            "{code}/{}: no sample {sample}",
                            t.id
                        );
                        continue;
                    }
                    assert!(!text.is_empty(), "{code}/{}: the picture {name} has no text", t.id);
                    assert!(
                        HELP_PICTURES
                            .iter()
                            .any(|(l, n, _)| *n == name && (*l == code || l.is_empty())),
                        "{code}/{}: no picture {name} (docs/help/pictures)",
                        t.id
                    );
                }
            }
        }
        for (l, n, bytes) in HELP_PICTURES {
            assert!(image::load_from_memory(bytes).is_ok(), "{l}/{n} does not read");
            let used = FILES
                .iter()
                .copied()
                .chain(HELP_TRANSLATIONS.iter().map(|(_, _, text)| *text))
                .any(|f| f.contains(&format!("]({n})")));
            assert!(used, "the picture {l}/{n} is in no topic");
        }
    }

    /// Each tutorial has a path, a time and a level; the tutorial before it
    /// is a tutorial; the topic of all tutorials lists each one (P19 Part 2).
    #[test]
    fn each_tutorial_has_a_card_and_is_in_its_path() {
        let all = topics();
        let paths: Vec<&str> = PATHS.iter().map(|(p, _)| *p).collect();
        let index = all
            .iter()
            .find(|t| t.id == TUTORIALS_ID)
            .expect("the topic of all tutorials");
        for t in all
            .iter()
            .filter(|t| t.group == Group::Tutorials && t.id != TUTORIALS_ID)
        {
            let c = &t.card;
            assert!(c.path.as_deref().is_some_and(|p| paths.contains(&p)), "{}: path", t.id);
            assert!(c.minutes.is_some_and(|m| (5..=60).contains(&m)), "{}: time", t.id);
            assert!(
                c.level
                    .as_deref()
                    .is_some_and(|l| LEVELS.iter().any(|(id, _)| *id == l)),
                "{}: level",
                t.id
            );
            if let Some(b) = &c.before {
                assert!(
                    all.iter().any(|x| x.id == *b && x.group == Group::Tutorials),
                    "{}: before {b}",
                    t.id
                );
            }
            assert!(
                index.body.contains(&format!("]({})", t.id)),
                "{} is not in {TUTORIALS_ID}",
                t.id
            );
        }
        assert!(!path_tutorials(&all, "first-steps").is_empty());
    }

    /// Each translated topic (ADR 0084) is a topic of the program, in the
    /// same group, with the same blocks, links and code as the English
    /// topic.
    #[test]
    fn each_translation_matches_its_topic() {
        let english: Vec<Topic> = FILES.iter().filter_map(|f| parse_topic(f)).collect();
        let codes: Vec<&str> = crate::i18n::languages().iter().map(|l| l.code.as_str()).collect();
        let mut seen = HashSet::new();
        for (code, name, text) in HELP_TRANSLATIONS {
            assert!(codes.contains(code), "docs/help/{code}: not a language of the program");
            let t = parse_topic(text).unwrap_or_else(|| panic!("docs/help/{code}/{name}.md does not read"));
            assert_eq!(t.id, *name, "docs/help/{code}/{name}.md: the id is the file name");
            assert!(seen.insert((*code, t.id.clone())), "{code}/{name}: two files");
            let en = english
                .iter()
                .find(|e| e.id == t.id)
                .unwrap_or_else(|| panic!("{code}/{name}: no English topic"));
            assert_eq!(t.group, en.group, "{code}/{name}: the group");
            assert!(!t.title.is_empty() && !t.keywords.is_empty(), "{code}/{name}");
            let (a, b) = (shape(&en.body), shape(&t.body));
            if let Some(i) = (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i)) {
                panic!(
                    "{code}/{name}: block {i} is {:?} in English and {:?} here",
                    a.get(i),
                    b.get(i)
                );
            }
        }
    }

    /// The numbers of fonts and of library items in the help are the
    /// numbers of the program (the audit of P17): a new font or a new item
    /// needs the new number in the help and in its translations.
    #[test]
    fn the_numbers_in_the_help_are_the_numbers_of_the_program() {
        let fonts = emb_letter::bundled::EMBROIDERY.len();
        let fill = fonts - emb_letter::bundled::P17_EMBROIDERY;
        let tuned = emb_letter::bundled::TUNED.len();
        let items = [
            emb_model::motif::builtin().len(),
            // (What's New tells of an old release: without the patterns with
            // satin of P31.)
            emb_model::split::split_patterns()
                .iter()
                .filter(|p| p.art.is_none())
                .count(),
            emb_model::split::stamps().len(),
            emb_model::decor::frames().len(),
            crate::clipart::builtins().len(),
        ];
        // The text of a topic with each run of white space as one space.
        let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let english = |id: &str| {
            let file = FILES
                .iter()
                .find(|f| parse_topic(f).is_some_and(|t| t.id == id))
                .unwrap_or_else(|| panic!("no topic {id}"));
            plain(file)
        };
        let has = |id: &str, text: String| assert!(english(id).contains(&plain(&text)), "{id}: {text:?} is not there");
        has("lettering", format!("{fonts} embroidery fonts come with the program"));
        has("lettering", "Ten of the fonts are **tuned** fonts".into());
        has("lettering", "Ten of the embroidery fonts are **fill fonts**".into());
        assert_eq!(
            (tuned, fill),
            (10, 10),
            "the help says ten tuned fonts and ten fill fonts"
        );
        has(
            "tutorial-lettering",
            format!("({fonts} embroidery fonts come with the program"),
        );
        has("whats-new", format!("The program has {fonts} embroidery fonts"));
        has(
            "whats-new",
            format!(
                "{} motifs (15 before), {} program-split patterns (10), {} carving stamps (8), {} decorative borders (12) and {} clipart items (8)",
                items[0], items[1], items[2], items[3], items[4]
            ),
        );
        // The translations have the same numbers.
        for (code, name, text) in HELP_TRANSLATIONS {
            let numbers: Vec<usize> = match *name {
                "lettering" | "tutorial-lettering" => vec![fonts],
                "whats-new" => std::iter::once(fonts).chain(items).collect(),
                _ => continue,
            };
            for n in numbers {
                let found = text
                    .split(|c: char| !c.is_ascii_digit())
                    .any(|word| word.parse::<usize>() == Ok(n));
                assert!(found, "{code}/{name}: the number {n} is not there");
            }
        }
    }

    /// In a language with translations, the help shows them, and the search
    /// finds their words (also in Japanese, which has no spaces).
    #[test]
    fn the_help_is_in_the_language_of_the_program() {
        let ctx = crate::test_util::ready_context();
        for (code, word) in [("de", "Startseite"), ("es", "inicio"), ("ja", "スタートページ")] {
            if !HELP_TRANSLATIONS
                .iter()
                .any(|(c, n, _)| *c == code && *n == "getting-started")
            {
                continue;
            }
            crate::i18n::set_language(code);
            let all = all_topics(&ctx);
            let t = all.iter().find(|t| t.id == "getting-started").unwrap();
            let en = FILES
                .iter()
                .filter_map(|f| parse_topic(f))
                .find(|t| t.id == "getting-started")
                .unwrap();
            assert_ne!(t.title, en.title, "{code}");
            let hits = Index::new(&all).search(word, 3);
            assert!(
                hits.iter().any(|h| all[h.topic].id == "getting-started"),
                "{code}: {word}"
            );
            crate::i18n::set_active(None);
        }
        // The ribbon topics keep their ids in each language.
        crate::i18n::set_language("de");
        assert_eq!(ribbon_id(RibbonTab::Digitize), "ribbon-digitize");
        crate::i18n::set_active(None);
    }

    #[test]
    fn japanese_words_are_pairs_of_characters() {
        assert_eq!(tokens("糸チャート"), ["糸チ", "チャ", "ャー", "ート"]);
        assert_eq!(tokens("PDFを開く"), ["pdf", "を開", "開く"]);
        assert_eq!(tokens("色"), ["色"]);
        assert_eq!(tokens("the threads"), ["thread"]);
    }

    #[test]
    fn each_ribbon_command_has_help() {
        let all = topics();
        for tab in RibbonTab::ALL {
            let t = all.iter().find(|t| t.id == ribbon_id(tab)).unwrap();
            for p in crate::ribbon::help_panels(tab, &crate::test_util::ready_context()) {
                assert!(t.body.contains(&format!("## {}", p.title)));
                for c in p.commands {
                    assert!(t.body.contains(&format!("**{}**", c.label)), "{}", c.label);
                }
            }
        }
    }

    #[test]
    fn markdown_blocks_and_spans() {
        let md = "# Title\n\nOne line\nand more.\n\n- A **bold** item\n  goes on\n- [Link](x)\n\n1. First\n2. Second\n![The badge](badge)\n3. Third\n\n![not a picture]( x y)\n";
        assert_eq!(
            blocks(md),
            vec![
                Block::Heading(1, "Title".into()),
                Block::Para("One line and more.".into()),
                Block::List(None, vec!["A **bold** item goes on".into(), "[Link](x)".into()]),
                Block::List(Some(1), vec!["First".into(), "Second".into()]),
                Block::Picture("The badge".into(), "badge".into()),
                Block::List(Some(3), vec!["Third".into()]),
                Block::Para("![not a picture]( x y)".into()),
            ]
        );
        assert_eq!(
            spans("Push `F1` or **Esc**, see [this](topic)."),
            vec![
                Span::Text("Push ".into()),
                Span::Code("F1".into()),
                Span::Text(" or ".into()),
                Span::Bold("Esc".into()),
                Span::Text(", see ".into()),
                Span::Link("this".into(), "topic".into()),
                Span::Text(".".into()),
            ]
        );
    }

    #[test]
    fn stems() {
        for (w, s) in [
            ("stitches", "stitch"),
            ("stitched", "stitch"),
            ("stitching", "stitch"),
            ("running", "run"),
            ("letters", "letter"),
            ("puckers", "pucker"),
            ("colors", "color"),
            ("density", "density"),
            ("copies", "copy"),
            ("used", "used"),
            ("glass", "glass"),
            ("saved", "sav"),
            ("saving", "sav"),
            ("save", "sav"),
        ] {
            assert_eq!(stem(w), s, "{w}");
        }
        assert_eq!(tokens("How do I make the letters larger?"), vec!["letter", "larger"]);
    }

    #[test]
    fn the_search_answers_questions() {
        let all = topics();
        let index = Index::new(&all);
        let top = |q: &str| {
            let hits = index.search(q, 5);
            assert!(!hits.is_empty(), "{q}");
            (
                all[hits[0].topic].id.clone(),
                hits[0].heading.clone(),
                hits[0].snippet.clone(),
            )
        };
        let (id, heading, _) = top("how do I make the letters larger");
        assert_eq!(
            (id.as_str(), heading.as_str()),
            ("tutorial-lettering", "Change the size and the spacing")
        );
        assert_eq!(top("my fabric puckers").0, "troubleshooting");
        assert_eq!(
            top("the machine does not read my file").1,
            "The machine does not read the file"
        );
        let (id, _, snippet) = top("paste at the stitch cursor");
        assert!(["ribbon-edit", "editing", "checking"].contains(&id.as_str()), "{id}");
        assert!(snippet.to_lowercase().contains("paste"), "{snippet}");
        assert_eq!(top("rhinestone template for a cutter").0, "rhinestones");
        assert_eq!(top("keyboard shortcut to undo").0, KEYBOARD_ID);
        // Questions of the topics of ADR 0055.
        assert_eq!(top("how do I sew a design larger than the hoop").0, "hooping");
        assert_eq!(top("stitches sink into the towel").0, "troubleshooting");
        let id = top("what is pull compensation").0;
        assert!(
            [
                "glossary",
                "embroidery-basics",
                "objects-and-stitches",
                "tutorial-sew-well"
            ]
            .contains(&id.as_str()),
            "{id}"
        );
        assert_eq!(top("which formats can the program read").0, "file-formats");
        assert_eq!(top("echo lines round an appliqué").0, "quilting");
        assert!(index.search("the of and", 5).is_empty(), "only stop words");
    }

    /// Questions of users about the work of P25 to P33 and about problems,
    /// each with the sections that answer it (`topic#n`: the n-th heading).
    /// The first answer must be one of them (P19 Part 1 Milestone 9).
    pub(super) const QUESTIONS: &[(&str, &str, &[&str])] = &[
        (
            "en",
            "How do I write text round a circular badge, at the top and the bottom?",
            &["lettering#9", "lettering#17", "tutorial-badge"],
        ),
        ("en", "How can I fit a long name into 80 mm?", &["lettering#8"]),
        (
            "en",
            "How do I put two designs next to each other and drag objects between them?",
            &["canvas#3", "tutorial-wreath#3"],
        ),
        ("en", "Can I use my own keyboard shortcuts?", &["options#4"]),
        ("en", "How do I copy an object while I drag it?", &["arranging#3"]),
        (
            "en",
            "How do I make a wreath from one flower?",
            &["arranging#3", "tutorial-wreath"],
        ),
        (
            "en",
            "How do I show a photo of my own fabric in an appliqué?",
            &[
                "specialty",
                "tutorial-applique",
                "tutorial-applique-fabric",
                "digitizing#8",
                "fabrics-and-styles",
            ],
        ),
        (
            "en",
            "How do I change the layers of the underlay?",
            &["objects-and-stitches#4"],
        ),
        (
            "en",
            "How do I get a brick pattern in a tatami fill?",
            &["stitch-types#5"],
        ),
        ("en", "How do I move the center of a spiral fill?", &["stitch-types#4"]),
        ("en", "Can I draw my own split pattern?", &["stitch-types#6"]),
        ("en", "How do I blend two colors in one shape?", &["stitch-types#16"]),
        (
            "en",
            "How do I sew the names of a whole team from a list?",
            &["lettering#23", "tutorial-team-names"],
        ),
        (
            "en",
            "Can my customers type their name themselves in the shop?",
            &["lettering#25"],
        ),
        ("en", "How do I change the density of a DST file?", &["checking"]),
        ("en", "How do I sew cut lines with a borer?", &["cutwork#4"]),
        ("en", "How do I turn a warning off?", &["options#7", "checking"]),
        (
            "en",
            "How do I put my company logo on the worksheet?",
            &["files-and-output#9"],
        ),
        (
            "en",
            "The stitches crowd on the inside of a curved fill",
            &["stitch-types#9"],
        ),
        (
            "en",
            "Which of my machines sews this order fastest?",
            &["machines-and-hoops", "quotes"],
        ),
        ("en", "Can I type Arabic letters?", &["lettering#4"]),
        ("en", "How do I put a heart carved into a fill?", &["stitch-types#7"]),
        ("en", "My thread keeps breaking", &["troubleshooting"]),
        ("en", "Where did my panel go?", &["troubleshooting"]),
        (
            "de",
            "Wie schreibe ich Text im Kreis um ein Abzeichen?",
            &["lettering#9", "lettering#17", "tutorial-badge"],
        ),
        (
            "de",
            "Wie mache ich eine zu lange Schrift schmaler, damit sie passt?",
            &["lettering#8", "lettering#7"],
        ),
        ("de", "Kann ich die Tastenkürzel ändern?", &["options#4"]),
        (
            "de",
            "Können meine Kunden ihren Namen selbst tippen?",
            &["lettering#25"],
        ),
        ("de", "Mein Faden reißt", &["troubleshooting#12"]),
        (
            "de",
            "Wie lege ich zwei Designs nebeneinander?",
            &["canvas#3", "tutorial-wreath#3"],
        ),
        (
            "es",
            "¿Cómo escribo texto alrededor de una insignia redonda?",
            &["lettering#9", "lettering#17", "tutorial-badge"],
        ),
        ("es", "¿Puedo cambiar los atajos de teclado?", &["options#4"]),
        ("es", "Se rompe el hilo", &["troubleshooting#12"]),
        (
            "es",
            "¿Cómo pongo dos diseños lado a lado?",
            &["canvas#3", "tutorial-wreath#3"],
        ),
        ("es", "¿Cómo quito un aviso?", &["options#7", "checking"]),
        (
            "ja",
            "丸いバッジの周りに文字を入れるには",
            &["lettering#9", "lettering#17"],
        ),
        ("ja", "ショートカットキーを変えたい", &["options#4"]),
        ("ja", "糸が切れる", &["troubleshooting#12"]),
        ("ja", "2つのデザインを並べて見たい", &["canvas#3"]),
        ("ja", "パネルが消えた", &["troubleshooting#20"]),
    ];

    /// Prints the first answers of [`QUESTIONS`], to correct the words of
    /// `data/help-words.toml`.
    fn answer(q: &str, all: &[Topic], index: &Index) -> Vec<String> {
        let hits = index.search(q, 4);
        let number = |h: &Hit| {
            let same = |s: &&Section| s.topic == h.topic && s.heading == h.heading;
            index.sections.iter().find(same).map_or(0, |s| s.number)
        };
        hits.iter()
            .map(|h| format!("{}#{}", all[h.topic].id, number(h)))
            .collect()
    }

    #[test]
    fn the_first_answer_is_right() {
        let mut wrong = Vec::new();
        for lang in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(lang);
            let all = all_topics(&crate::test_util::ready_context());
            let index = Index::new(&all);
            // The keys of the words are sections, with an answer for each.
            for key in help_words().flat_map(|w| w.asks.keys()) {
                let (id, n) = key.split_once('#').unwrap_or((key, "0"));
                let is = |s: &&Section| all[s.topic].id == id && s.number.to_string() == n;
                assert!(index.sections.iter().any(|s| is(&s)), "{lang}: {key}");
            }
            for (_, q, right) in QUESTIONS.iter().filter(|(l, ..)| *l == lang) {
                let got = answer(q, &all, &index);
                let first = got.first().cloned().unwrap_or_default();
                let topic = first.split('#').next().unwrap_or_default();
                if !right.iter().any(|r| *r == first || *r == topic) {
                    wrong.push(format!("{lang}: {q}\n   {got:?}, not {right:?}"));
                }
            }
            crate::i18n::set_active(None);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// What users type on a phone, and a topic that is in the answers.
    pub(super) const TYPED: &[(&str, &str, &str)] = &[
        ("en", "aplique", "tutorial-applique"),
        ("en", "undrelay", "objects-and-stitches"),
        ("en", "stabiliser", "fabrics-and-styles"),
        ("en", "my thred breaks", "troubleshooting"),
        ("en", "monogramm", "tutorial-towel"),
        ("de", "faden reisst", "troubleshooting"),
        ("de", "groesse aendern", "tutorial-customer-file"),
        ("es", "cambiar el tamano", "tutorial-customer-file"),
        ("es", "letras pequenas", "tutorial-fonts"),
    ];

    /// Words with a typing error, with no accents, or in the spelling of
    /// another country find their answer too, and the lists of links ("Next")
    /// are no answer.
    #[test]
    fn a_word_with_a_typing_error_finds_its_answer() {
        for (lang, q, id) in TYPED.iter().copied() {
            crate::i18n::set_language(lang);
            let all = all_topics(&crate::test_util::ready_context());
            let index = Index::new(&all);
            let hits = index.search(q, 5);
            let got: Vec<&str> = hits.iter().map(|h| all[h.topic].id.as_str()).collect();
            assert!(got.contains(&id), "{lang}: {q}: {got:?}");
            assert!(index.sections.iter().all(|s| {
                let next = ["Next", "Weiter", "Siguiente", "次へ"];
                !s.passages.is_empty() && !next.contains(&s.heading.as_str())
            }));
        }
        crate::i18n::set_active(None);
        let errors = |a: &str, b: &str| {
            let v = |s: &str| s.chars().collect::<Vec<_>>();
            typing_errors(&v(a), &v(b), 2)
        };
        assert_eq!(errors("undrelay", "underlay"), Some(1));
        assert_eq!(errors("satin", "satin"), Some(0));
        assert_eq!(errors("hoop", "loop"), Some(1));
        assert_eq!(errors("needle", "noodles"), None);
        assert_eq!(errors("", "abc"), None);
        assert_eq!(folded("Größe"), "groesse");
        assert_eq!(folded("Pequeña"), "pequena");
    }

    /// A text with very many open brackets takes no time.
    #[test]
    fn a_text_of_brackets_is_quick() {
        let start = std::time::Instant::now();
        for part in ["[", "![", "[a](", "[](", "**", "`a", "]("] {
            let text = part.repeat(200_000 / part.len());
            let back: usize = spans(&text).len();
            assert!(back > 0, "{part}");
        }
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        let s = spans("[a] and [b](c) and [d");
        assert!(s.contains(&Span::Link("b".into(), "c".into())) || s.len() > 1);
    }

    /// The page of a topic on the website is one that the website has.
    #[test]
    fn a_topic_has_its_page_on_the_web() {
        let base = "https://example.org/help/";
        assert_eq!(
            web_page(base, "ja", "lettering"),
            "https://example.org/help/ja/lettering.html"
        );
        assert_eq!(
            web_page(base, "xx", "lettering"),
            "https://example.org/help/en/lettering.html"
        );
        assert!(HELP_ADDRESS.starts_with("https://") && HELP_ADDRESS.ends_with('/'));
    }

    /// The link to the website opens a new tab: in the web version, the
    /// same tab has the program and the open designs.
    #[test]
    fn the_web_link_opens_a_new_tab() {
        let ctx = crate::test_util::ready_context();
        let mut place = egui::Rect::NOTHING;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| place = web_link(ui, "lettering").rect);
            out.textures_delta.clear();
            (place.center(), out.platform_output.commands)
        };
        let (pos, _) = frame(vec![]);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![button(true)]);
        let (_, commands) = frame(vec![button(false)]);
        let open = commands.iter().find_map(|c| match c {
            egui::OutputCommand::OpenUrl(open) => Some(open),
            _ => None,
        });
        let open = open.expect("a click opens the page");
        assert!(open.new_tab);
        assert!(open.url.ends_with("/help/en/lettering.html"), "{}", open.url);
    }

    /// A question with no answer goes on the list of this computer, one
    /// time, and the user can clear it.
    #[test]
    fn a_question_with_no_answer_is_kept() {
        let mut h = Harness::empty();
        h.st.save_settings = false;
        let ctx = egui::Context::default();
        for q in ["qwertyuiop zxcvb", "Qwertyuiop  zxcvb", "how do I change the hoop"] {
            h.st.ask_help(q);
            for _ in 0..2 {
                let mut out = ctx.run_ui(Default::default(), |ui| window(&ui.ctx().clone(), &mut h.st));
                out.textures_delta.clear();
            }
        }
        assert_eq!(h.st.settings.questions, ["qwertyuiop zxcvb"]);
        // The list and the box can write one question in two ways.
        assert!(same_question(" Qwertyuiop   zxcvb", "qwertyuiop zxcvb"));
        let long = "word ".repeat(80);
        h.st.keep_question(&long);
        assert!(same_question(h.st.settings.questions.last().unwrap(), &long));
        for i in 0..MOST_QUESTIONS + 5 {
            h.st.keep_question(&format!("question {i}"));
        }
        assert_eq!(h.st.settings.questions.len(), MOST_QUESTIONS);
        assert_eq!(h.st.settings.questions.last().unwrap(), "question 104");
        let text = toml::to_string(&crate::workspace::Settings::default()).unwrap();
        assert!(!text.contains("questions") && !text.contains("start_way"));
    }

    #[test]
    fn f1_opens_the_help_of_the_command_under_the_pointer() {
        let mut h = Harness::empty();
        h.st.hover_cmd = Some(Cmd::Paste);
        h.st.help_f1(None);
        assert!(h.st.help.open);
        assert_eq!(h.st.help.current, "ribbon-edit");
        assert_eq!(h.st.help.find.as_deref(), Some("Paste"));
        // A command on two tabs (Fabric: Hoop and View): the open tab.
        h.st.hover_cmd = Some(Cmd::Fabric);
        for (tab, id) in [(RibbonTab::View, "ribbon-view"), (RibbonTab::Hoop, "ribbon-hoop")] {
            h.st.settings.ribbon_tab = tab;
            h.st.help_f1(None);
            assert_eq!(h.st.help.current, id);
        }
        h.st.settings.ribbon_tab = RibbonTab::Edit;
        h.st.help_f1(None);
        assert_eq!(h.st.help.current, "ribbon-hoop", "the first tab with it");
        // No command: the active tool.
        h.st.hover_cmd = None;
        h.st.set_tool(Tool::Column);
        h.st.help_f1(None);
        assert_eq!(h.st.help.current, "ribbon-digitize");
        assert_eq!(h.st.help.find.as_deref(), Some("Column"));
        // Nothing: Getting started.
        h.st.set_tool(Tool::Select);
        h.st.help_f1(None);
        assert_eq!(h.st.help.current, "getting-started");
    }

    /// Each name of `WINDOW_HELP` is the id of a window, or the title of a
    /// window with no id of its own (the audit of P18 found a window whose
    /// id was not its name in the list, so F1 did not open its topic).
    #[test]
    fn each_window_of_the_help_list_is_a_window() {
        fn sources(dir: &std::path::Path, out: &mut String) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    sources(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&std::fs::read_to_string(&p).unwrap());
                }
            }
        }
        let mut src = String::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut src);
        let missing: Vec<&str> = WINDOW_HELP
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| {
                let by_id = src.contains(&format!("Id::new(\"{name}\")"));
                let title = format!("Window::new(tr(\"{name}\"))");
                let by_title = src
                    .match_indices(&title)
                    .any(|(i, m)| !src[i + m.len()..].trim_start().starts_with(".id("));
                !(by_id || by_title)
            })
            .collect();
        assert!(missing.is_empty(), "no window has these names: {missing:?}");
    }

    #[test]
    fn f1_over_a_window_opens_its_topic() {
        let ids: HashSet<String> = topics().into_iter().map(|t| t.id).collect();
        for (_, topic) in WINDOW_HELP {
            assert!(ids.contains(*topic), "{topic}");
        }
        // A window with its own id, under the pointer.
        let ctx = crate::test_util::ready_context();
        let frame = |pointer: Option<egui::Pos2>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0))),
                events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                crate::kit::Window::new(tr("Offsets"))
                    .id(egui::Id::new("Offsets"))
                    .current_pos([100.0, 100.0])
                    .show(ui.ctx(), |ui| ui.label("Offsets"));
            });
            out.textures_delta.clear();
        };
        frame(None);
        frame(Some(egui::pos2(120.0, 120.0)));
        assert_eq!(window_topic(&ctx), Some("artwork"));
        frame(Some(egui::pos2(900.0, 700.0)));
        assert_eq!(window_topic(&ctx), None);
        // The window topic comes before the tool, the ribbon button first.
        let mut h = Harness::empty();
        h.st.set_tool(Tool::Column);
        h.st.help_f1(Some("artwork"));
        assert_eq!(h.st.help.current, "artwork");
        h.st.hover_cmd = Some(Cmd::Paste);
        h.st.help_f1(Some("artwork"));
        assert_eq!(h.st.help.current, "ribbon-edit");
    }

    #[test]
    fn markdown_tables() {
        let md = "Text\n\n| Format | Read |\n|---|:-:|\n| DST | **yes** |\n| PES | no |\n\nMore.";
        assert_eq!(
            blocks(md),
            vec![
                Block::Para("Text".into()),
                Block::Table(vec![
                    vec!["Format".into(), "Read".into()],
                    vec!["DST".into(), "**yes**".into()],
                    vec!["PES".into(), "no".into()],
                ]),
                Block::Para("More.".into()),
            ]
        );
        // Each row is a passage of the search, with the head of each cell.
        let t = Topic {
            id: "t".into(),
            title: "T".into(),
            group: Group::Reference,
            keywords: vec![],
            body: md.into(),
            card: Card::default(),
        };
        let index = Index::new(&[t]);
        assert!(index.sections[0].passages.contains(&"DST; Read: yes".to_string()));
    }

    #[test]
    fn the_window_draws_topics_and_answers() {
        let mut h = Harness::empty();
        let ctx = egui::Context::default();
        let frame = |st: &mut AppState| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let ctx = ui.ctx().clone();
                window(&ctx, st);
            });
            out.textures_delta.clear();
        };
        h.st.open_help("ribbon-edit", Some("Paste Special"));
        frame(&mut h.st);
        frame(&mut h.st);
        assert!(h.st.help.scrolled, "the mark is in view");
        // Another topic opens at its start, also when the user saw the end
        // of it before.
        let long = "tutorial-first-design";
        h.st.open_help(long, Some("Add a satin border"));
        (0..60).for_each(|_| frame(&mut h.st));
        let down = h.st.help.offset;
        assert!(down > 100.0, "{down}");
        h.st.open_help("tutorial-logo-by-hand", None);
        (0..3).for_each(|_| frame(&mut h.st));
        assert_eq!(h.st.help.offset, 0.0);
        h.st.open_help(long, None);
        (0..3).for_each(|_| frame(&mut h.st));
        assert_eq!(h.st.help.offset, 0.0);
        h.st.ask_help("how do I change the thread color");
        frame(&mut h.st);
        let hits = h.st.help.results.clone().unwrap();
        assert!(!hits.is_empty());
        frame(&mut h.st);
    }
}
