//! App state, layout and commands.

use eframe::egui::{self, Key, Modifiers};
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
use emb_geom::{BBox, Path, Point};
use emb_model::{Design, Document, HoopCatalog, HoopSelection, MachineCatalog, ObjectId, ObjectKind, Rgb};

use crate::a11y::Named;
use crate::canvas::{self, CanvasView};
use crate::commands::Clipboard;
use crate::draw::{DrawState, Tool};
use crate::file::{Notice, Pending};
use crate::i18n::tr;
use crate::manipulate::DragOp;
use crate::ribbon::Cmd;
use crate::selection::Selection;
use crate::{panels, sequence_panel, shortcuts};

/// Default safety margin inside the hoop field, in mm.
pub const DEFAULT_MARGIN_MM: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Tab {
    Canvas,
    Properties,
    Sequence,
    Threads,
    StitchList,
    DesignInfo,
    Styles,
    /// The second view of the design (View > Split view).
    Split,
    /// The start page (P10 Milestone 4).
    Start,
    /// A view of View > New view (its slot in `AppState::views`).
    View(u8),
    /// Another open design (View > Other design).
    Other,
    /// The design library (P8).
    Library,
    /// The export queue and its history (P8).
    Exports,
    /// Embroidery clipart (P8).
    Clipart,
}

/// Everything except the dock layout. The dock layout borrows this as its tab viewer.
pub struct AppState {
    pub doc: Document,
    pub hoops: HoopCatalog,
    pub machines: MachineCatalog,
    pub view: CanvasView,
    pub selection: Selection,
    /// Object under the pointer in the Sequence panel; the canvas highlights it.
    pub hovered: Option<ObjectId>,
    /// Collapsed color blocks in the Sequence panel, by the id of their first object.
    pub seq_collapsed: std::collections::BTreeSet<ObjectId>,
    /// The number of a row of the Sequence panel that the user types (a
    /// new place in the sew order).
    pub seq_place: Option<crate::sequence_panel::PlaceEdit>,
    /// The Sequence panel scrolls to this object the next time it shows.
    pub seq_scroll_to: Option<ObjectId>,
    pub margin_mm: f64,
    pub show_artwork: bool,
    pub show_jumps: bool,
    /// View > Density map (P11 Milestone 1).
    pub show_density: bool,
    pub density_cache: Option<crate::density::DensityCache>,
    /// The check views of the surface (ADR 0129): the fabric that shows
    /// through, the high thread, and their map.
    pub show_through: bool,
    pub show_high_thread: bool,
    /// The check view of the travel that shows (P22 Milestone 1, ADR 0167).
    pub show_travel: bool,
    pub check_cache: crate::checks::CheckCache,
    /// The tilt view (ADR 0129).
    pub tilt: crate::tilt::TiltView,
    /// The graphics card for the tilt view while it moves (ADR 0371).
    pub tilt_card: crate::tilt_card::Shared,
    /// The magnifier of the canvas (ADR 0129).
    pub magnifier: crate::viewer::Magnifier,
    /// Before and After: the stitches of the design before (ADR 0129).
    pub before_after: Option<crate::viewer::BeforeAfter>,
    /// View > Stitch Parts (ADR 0131).
    pub parts_view: crate::parts_view::PartsView,
    pub cursor_mm: Option<Point>,
    /// A jump of the pointer that the endless pan asked for and that has
    /// not come yet, with the frames that it can still take
    /// (`canvas::pan_wrap`).
    pub pan_jump: Option<(egui::Vec2, u8)>,
    /// The window system does not move the pointer for the endless pan (on
    /// Wayland, or a jump did not come): at an edge, the pan locks the
    /// pointer and follows the raw movement of the mouse (ADR 0244).
    pub pan_no_jump: bool,
    /// The endless pan follows the raw movement of the mouse now (see
    /// `pan_no_jump`); the end of the pan unlocks the pointer.
    pub pan_raw: bool,
    pub fit_requested: bool,
    pub message: String,
    /// The message as it shows over the canvas (ADR 0252).
    pub toast: crate::toast::Toast,
    /// The file that Import asks about (ADR 0253).
    pub import_ask: Option<crate::import::ImportAsk>,
    /// The drag in progress on the canvas.
    pub drag: Option<DragOp>,
    /// Makes a new merge key for each drag.
    pub drag_counter: u64,
    pub clipboard: Option<Clipboard>,
    /// Set by commands; the canvas fits this box on its next frame.
    pub zoom_to: Option<BBox>,
    /// Set by "Properties…"; the dock shows the Properties tab.
    pub focus_properties: bool,
    /// The project file of the design, once saved or opened.
    pub file_path: Option<std::path::PathBuf>,
    /// An action that waits for the unsaved-changes prompt.
    pub confirm: Option<Pending>,
    pub notice: Option<Notice>,
    /// Set when the window may close now (after the prompt).
    pub close_now: bool,
    /// Thread for new objects.
    pub current_thread: Option<emb_model::ThreadId>,
    /// The cross-stitch tools (P9).
    pub cross: crate::cross::CrossUi,
    /// The stones of the design (rhinestones, P9).
    pub stone_cache: crate::bling::StoneCache,
    /// The Edit Stones tool and the Cutting Template window (P34).
    pub stone_ui: crate::stone_edit::StoneUi,
    pub tool: Tool,
    pub draw: DrawState,
    /// Per-object stitches, keyed by (ObjectId, revision).
    pub stitch_cache: emb_stitch::StitchCache,
    /// The stitch plan of the current design state.
    pub plan_view: Option<crate::preview::PlanView>,
    /// The tiles of the 3D thread look of all open designs (P18 view,
    /// Milestone 5, ADR 0126).
    pub stitch_tiles: crate::stitch_tiles::TileCache,
    /// The number of color changes that Merge Colors removes, for the state
    /// of the design (`Document::state_id`) where it was counted.
    pub mergeable: Option<(u64, usize)>,
    /// The count of a design of more than `sequence_panel::MERGE_INLINE`
    /// objects, made on a thread, and the state that it counts (the audit
    /// of P24: 2,000 objects whose boxes meet take 2 s).
    pub mergeable_job: Option<(u64, std::thread::JoinHandle<usize>)>,
    /// The plan is older than the design (a slow plan during a drag): the
    /// canvas asks for another frame soon.
    pub plan_waits: bool,
    /// The last design state that the plan saw, and when it changed.
    pub plan_change: (u64, crate::clock::Instant),
    /// Show the stitches of the design (the Stitches view).
    pub show_plan: bool,
    pub export: Option<crate::export::ExportDialog>,
    /// The textures of the backdrop pictures.
    pub backdrop_tex: Vec<crate::backdrop::BackdropTexture>,
    /// The pointer went up in the frame before: the widgets had their last
    /// change, so the undo step of the drag ends now.
    pub end_drag_next: bool,
    /// The backdrop data that could not be read.
    pub backdrop_bad: Vec<std::sync::Arc<Vec<u8>>>,
    /// Finds Ctrl+V with no text in the clipboard (a picture).
    pub paste_key: crate::backdrop::PasteKey,
    /// The Fabric Pictures window is open.
    pub show_fabric_pictures: bool,
    /// The area of a click of Fill with Fabric that a thread looks for.
    pub fabric_job: Option<crate::applique::FabricJob>,
    pub reshape: crate::reshape::ReshapeState,
    /// What the last right click of the Reshape tool was on.
    pub reshape_menu_hit: Option<crate::reshape::MenuHit>,
    pub settings: crate::workspace::Settings,
    /// Save the settings file when a setting changes (off in tests).
    pub save_settings: bool,
    /// A setting changed since the last write of the settings file.
    pub settings_changed: bool,
    /// The settings of the last read or write of the file.
    pub settings_saved: crate::workspace::Settings,
    pub show_options: bool,
    /// The page of the Options window.
    pub options_page: crate::workspace::OptionPage,
    /// The Measure tool line, in design coordinates.
    pub measure: Option<(Point, Point)>,
    /// The guide or construction mark whose menu is open (ADR 0089).
    /// The menu of a guide, a construction mark (ADR 0089) or a place on a
    /// ruler that a right click (a long press on a touch screen) opened.
    pub guide_menu: Option<crate::guides::CanvasMenu>,
    /// The edit window of a guide or a construction mark.
    pub guide_edit: Option<crate::guides::GuideEdit>,
    /// Keyboard modifiers of the current frame on the canvas.
    pub mods: Modifiers,
    /// Values of the Skew and Rotate dialog: skew X, skew Y, rotate (degrees).
    pub arrange_values: (f64, f64, f64),
    /// Thread or stitch-type filter of the canvas (View > Show only).
    pub view_filter: crate::viewing::ViewFilter,
    /// The stitch cursor (an index into the stitch plan records).
    pub cursor: Option<usize>,
    /// The first start asks for the user's machine (`first_start.rs`).
    pub ask_machine: Option<crate::first_start::MachineStep>,
    /// The check for a new version (`update.rs`).
    pub updates: crate::update::Updates,
    pub show_needle_points: bool,
    pub show_functions: bool,
    /// Thread charts: the built-in ones and the ones the user imported.
    pub charts: Vec<emb_model::ThreadChart>,
    /// The chart that the Threads panel shows.
    pub chart_index: usize,
    /// The search text of the Threads panel.
    pub chart_query: String,
    /// Set by commands; the dock shows the Threads tab.
    pub focus_threads: bool,
    /// Set by commands; the dock shows the Stitch list tab.
    pub focus_stitch_list: bool,
    /// The Stitch list shows only functions (not stitches).
    pub stitch_list_functions: bool,
    /// The stitch cursor that the Stitch list scrolled to last.
    pub stitch_list_shown: Option<usize>,
    /// The objects that sew inside another one, for the rows of the Sequence.
    pub seq_inside: std::collections::HashMap<ObjectId, ObjectId>,
    /// The length filter and the selected stitches of the Stitch List.
    pub stitch_edit: crate::stitch_edit::StitchEdit,
    /// The Stitch Count window.
    pub stitch_count: crate::stitch_edit::StitchCountWindow,
    /// The Branching window is open.
    pub branching: bool,
    /// Design information for a document state and hoop margin.
    pub info_cache: Option<(
        u64,
        f64,
        crate::workspace::Units,
        std::sync::Arc<crate::info::DesignInfo>,
    )>,
    /// Set by commands; the dock shows the Design info tab.
    pub focus_info: bool,
    /// The Design info tab scrolls to its warnings the next time it shows
    /// (the warnings in the status bar; the testers of 2026-12-17).
    pub scroll_to_warnings: bool,
    pub player: crate::player::Player,
    /// Draw stitches as shaded threads (the Thread preview view).
    pub show_thread_look: bool,
    /// The overview window shows.
    pub show_overview: bool,
    /// The canvas area of the last frame, for the overview window.
    pub canvas_rect: Option<egui::Rect>,
    /// The open Output design dialog.
    pub output: Option<crate::output::OutputDialog>,
    /// The copies of the project that Export wrote beside a machine file,
    /// with the design (`doc_id`) of each: a second export can replace its
    /// own copy.
    pub project_copies: std::collections::BTreeMap<std::path::PathBuf, u64>,
    /// Which design wrote which output file (ADR 0275).
    pub output_files: crate::output_files::Ledger,
    /// The open print preview.
    pub preview: Option<crate::output::Preview>,
    pub fabrics: emb_model::FabricCatalog,
    pub fabric_dialog: Option<crate::styles::FabricDialog>,
    pub template_dialog: Option<crate::styles::TemplateDialog>,
    /// The values for the parameters of a template (ADR 0078).
    pub template_ask: Option<crate::styles::TemplateAsk>,
    /// Show the Styles tab in the next frame.
    pub focus_styles: bool,
    /// Set by commands; the dock shows the Design (canvas) tab or the Library tab.
    pub focus_canvas: bool,
    pub focus_library: bool,
    pub focus_clipart: bool,
    /// Options > Reset the Panels: the next frame puts the dock back to
    /// `default_dock` and opens the closed panels.
    pub reset_panels: bool,
    /// On a short screen the ribbon shows only its tabs; a tap on a tab
    /// shows its panels over the canvas until a command runs.
    pub ribbon_peek: Option<crate::ribbon::RibbonTab>,
    /// Two fingers touch the canvas: they pan and zoom, and the tools take
    /// no input until all fingers are up (ADR 0186).
    pub touch_gesture: bool,
    /// Since when the pointer is at the edge of the canvas that scrolls
    /// (P30 Milestone 2).
    pub edge_since: Option<f64>,
    /// Each drag of the selection makes a copy (P30 Milestone 3).
    pub copy_with_drag: bool,
    /// The copy that the drag of now made.
    pub dragged_copy: Option<Vec<emb_model::ObjectId>>,
    pub last_copy: Option<crate::copying::LastCopy>,
    pub ref_line: Option<crate::copying::RefLine>,
    /// The outlines of a change before it is made.
    pub ghost: Option<crate::ghost::Ghost>,
    /// The preview that a thread makes.
    pub ghost_job: Option<crate::ghost::GhostJob>,
    /// The touches that the canvas follows: the fingers that are down and
    /// the pens (ADR 0186).
    pub touches: crate::canvas::Touches,
    /// A touch screen was used (egui saw a touch): larger targets and
    /// handles, the touch bars, and tools that go back to Select (ADR 0186).
    pub touch_seen: bool,
    /// The side panels are under the canvas (a tall narrow screen), not at
    /// its right (ADR 0186).
    pub panels_below: bool,
    /// The canvas draws a view that is not the canvas tab (the split view,
    /// View > New View): it has no button for the side panels.
    pub other_view: bool,
    /// The user hid the side panels with the button at the edge of the
    /// canvas (ADR 0186).
    pub side_hidden: bool,
    /// A panel to show in front (View > Panels).
    pub focus_tab: Option<Tab>,
    /// The tab that shows in each group of the dock (set before the dock
    /// draws; only these panels have a × button).
    pub open_tabs: Vec<Tab>,
    /// The icon bars of the side panels and the panel that is open over the
    /// canvas (ADR 0246).
    pub bars: crate::side_bars::Bars,
    /// The kind of function that Shift+Page Up and Page Down go to.
    pub function_travel: crate::viewtools::FunctionTravel,
    /// The rhinestones show on the canvas.
    pub show_stones: bool,
    /// The fabric texture of the 3D thread look.
    pub fabric_tex: Option<crate::viewtools::FabricTexture>,
    /// The textures of the pictures of fabrics.
    pub cloth_textures: crate::viewtools::ClothTextures,
    /// The Help window.
    pub help: crate::help::HelpState,
    /// A question for the help search, to answer when the window shows.
    pub help_ask_pending: bool,
    /// The lesson that shows: a tutorial that the user does in the program
    /// (P19 Part 2 Milestone 6, ADR 0177).
    pub lesson: Option<crate::lesson::Lesson>,
    /// The command that Show Me marks now (ADR 0380).
    pub shown: Option<crate::show_me::Shown>,
    /// The tutorial of the last lesson and the id of its design (`doc_id`):
    /// the lesson goes on in that tab (ADR 0256).
    pub lesson_doc: Option<(String, u64)>,
    /// The design at the start of the stage where the lesson can go on.
    pub lesson_kept: Option<crate::lesson::keep::Kept>,
    /// The canvas showed in this frame (another tab can be in front of it).
    pub canvas_shown: bool,
    /// The ribbon command under the pointer (for F1).
    pub hover_cmd: Option<crate::ribbon::Cmd>,
    /// The start page shows as a tab; `focus_start` brings it to the front.
    pub show_start: bool,
    /// The Samples window is open (ADR 0381).
    pub show_samples: bool,
    /// Help > Sew-out Problem (ADR 0382).
    pub doctor: crate::doctor::Doctor,
    pub focus_start: bool,
    pub start: crate::start::StartState,
    /// The lettering kiosk shows in place of the normal window.
    pub kiosk: Option<crate::kiosk::Kiosk>,
    /// The settings of the kiosk and their file (`None`: not kept, the tests).
    pub kiosk_config: crate::kiosk_lock::KioskConfig,
    pub kiosk_file: Option<std::path::PathBuf>,
    /// The backdrop picture that another program edits.
    pub outside_edit: Option<crate::share::OutsideEdit>,
    /// The files of the tabs that another program saves (ADR 0176).
    pub file_watch: crate::file_watch::FileWatch,
    /// The My assets window.
    pub assets_window: crate::assets::AssetsWindow,
    /// The views of View > New view (`None`: closed).
    pub views: Vec<Option<crate::tabs::SplitView>>,
    /// Two designs side by side (View > Zoom > Views > Other Design, ADR 0318).
    pub beside: crate::beside::Beside,
    /// The Clipart tab.
    pub clipart: crate::clipart::ClipartUi,
    /// The measured widths of the ribbon panels (open and folded), so the
    /// panels that do not fit fold into one button.
    pub ribbon_widths: std::collections::HashMap<(crate::ribbon::RibbonTab, usize, crate::ribbon::Fit), f32>,
    /// The tab of the canvas leaf that drew in this frame: `true` for the Library tab.
    pub library_drawn: Option<bool>,
    /// The Library tab.
    pub library: crate::library::LibraryUi,
    /// The Send to USB window.
    pub send_dialog: Option<crate::send::SendDialog>,
    /// The export queue (the Exports tab).
    pub jobs: crate::jobs::Queue,
    /// The removable drives that tests give (no real drive is used in tests).
    #[cfg(test)]
    pub test_drives: Vec<crate::send::Drive>,
    /// Show the fabric of appliqué objects on the canvas.
    pub show_applique_fabric: bool,
    /// Show the vector objects (artwork with no stitches).
    pub show_vectors: bool,
    /// Show the hoop field and the safety margin on the canvas.
    pub show_hoop: bool,
    /// The user's own hoops (also in `hoops`), from their `hoops.toml`.
    pub user_hoops: HoopCatalog,
    /// The user's own machines (Hoop > My Machines; ADR 0099).
    pub user_machines: MachineCatalog,
    pub machine_window: crate::my_machines::MachineWindow,
    /// Opens or closes the part Machine Files of Machine Settings in the
    /// next frame.
    pub unfold_machine_files: Option<bool>,
    /// The My hoops and Hoop options windows.
    pub hoop_windows: crate::hoops::HoopWindows,
    /// Hooping mode and Preview hoopings (see `hooping`).
    pub hoopings_ui: crate::hooping::HoopingUi,
    /// The Product window is open.
    pub product_window: bool,
    /// The texture of the product under the design.
    pub product_tex: Option<crate::product::ProductTexture>,
    /// The photo (its address) that could not be read.
    pub product_bad: Option<usize>,
    /// The stitches and the canvas pictures of the other designs on the product.
    pub product_extras: crate::product::Extras,
    /// The window of the photo of the user's product (mask and places).
    pub photo_editor: crate::product_photo::PhotoEditor,
    /// The Turntable window and its views.
    pub turntable: crate::turntable::TurntableUi,
    /// The user's product templates (`None`: read them again).
    pub product_templates: Option<Vec<crate::product_photo::Template>>,
    /// The picture of the design on the product for the approval sheet, and
    /// the design state that it shows.
    pub sheet_product: Option<(u64, crate::output::SheetPictures)>,
    /// The analysis of the selected sketch that is not open.
    pub sketch_seen: Option<crate::sketch::SeenSketch>,
    /// The pages of Print Preview, with a hash of what they show.
    pub preview_cache: Option<(u64, std::sync::Arc<Vec<emb_render::page::Page>>)>,
    /// The picture of the design on the approval sheet and the quote, and
    /// the state of the design that it shows (ADR 0130).
    pub sheet_picture: Option<(u64, crate::output::SheetPicture)>,
    /// The next frame shows all of the product.
    pub fit_product: bool,
    /// The Repeats window is open.
    pub repeats_window: bool,
    /// The About window is open.
    pub about_window: bool,
    /// Show the vector objects pale, so the stitches stand out.
    pub dim_vectors: bool,
    /// The draw tools make vector objects (artwork) in place of embroidery.
    pub draw_vectors: bool,
    /// Keep originals and overlap amount of the shaping commands.
    pub shaping: emb_model::ShapeOptions,
    /// The Offsets and Arrangements windows.
    pub artwork: crate::artwork::ArtworkWindows,
    /// The values of the picture tools of the backdrop.
    pub picture: crate::picture::PictureTools,
    /// The Picture to design wizard, while it is open.
    pub wizard: Option<Box<crate::wizard::Wizard>>,
    /// The Mirror line tool makes a mirror copy (Reflect).
    pub reflect_copy: bool,
    /// The transform of the drag with this merge key at the last frame, so
    /// linked cuts can follow the step of each frame.
    pub drag_step: Option<(emb_model::MergeKey, emb_geom::Transform)>,
    /// The open designs. The active one is `None`: its state is in the fields above.
    pub tabs: Vec<Option<crate::tabs::DocSlot>>,
    pub active_tab: usize,
    /// The id of the active design for its backup file.
    pub doc_id: u64,
    /// The views before the last zoom or pan command (View > Previous view).
    pub view_history: Vec<CanvasView>,
    /// The second view of the design (View > Split view).
    pub split: crate::tabs::SplitView,
    pub show_split: bool,
    /// Tabs that Quit still has to ask about.
    pub quit_queue: Vec<usize>,
    pub backups: crate::backup::Backups,
    /// Designs of a crashed session that wait for Recover or Discard.
    pub recovery: Vec<crate::backup::Recovered>,
    /// The Sew time window shows.
    pub show_sew_times: bool,
    /// The Needles window (ADR 0063).
    pub show_needles: bool,
    /// The Quote window (P13 Milestone 1, ADR 0064) and the Order Details
    /// window (P13 Milestone 2).
    pub show_quote: bool,
    pub show_order: bool,
    /// The Compare Machines and Thread Charts windows (P28 Milestone 6).
    pub show_compare: bool,
    pub charts_window: crate::thread_charts::ChartsWindow,
    /// A part of the design with its plan (P28 Milestone 5).
    pub made_part: Option<crate::parts::MadePart>,
    pub save_picture: crate::save_picture::SavePicture,
    /// The Report Settings window is open.
    pub show_report: bool,
    /// The logo of the report settings (ADR 0271).
    pub report_logo: crate::report_window::Logo,
    /// The tags as the user types them in the Order Details window.
    pub tags_text: Option<(String, Vec<String>)>,
    /// The Thread Stock window (P13 Milestone 3, ADR 0066), its state, and
    /// the chart that showed before Only threads in stock.
    pub show_stock: bool,
    pub stock_window: crate::stock::StockWindow,
    pub chart_before_stock: usize,
    /// The Scripts window (P13 Milestone 4, ADR 0067) and its state.
    pub show_scripts: bool,
    pub scripts: crate::scripts::ScriptsWindow,
    /// Sketch mode (P14 Milestone 2, ADR 0069): the open sketch.
    pub sketch: Option<crate::sketch::SketchEdit>,
    pub corner_dialog: Option<crate::corners::CornerDialog>,
    pub hole_dialog: Option<crate::corners::HoleDialog>,
    pub simplify_dialog: Option<crate::simplify::SimplifyDialog>,
    /// The Close Gaps window, and its last settings.
    pub gaps_dialog: Option<crate::gaps::GapsDialog>,
    pub gap_settings: emb_geom::gaps::Gaps,
    /// The Clean Up window, and its last settings.
    pub cleanup_dialog: Option<crate::cleanup::CleanupDialog>,
    /// The Quicker to Sew window (P22 Milestone 2) and its last settings.
    pub quicker_dialog: Option<crate::quicker::QuickerDialog>,
    /// Lettering from Shapes while it runs (ADR 0182).
    pub shapes_job: Option<crate::shape_lettering::ShapesJob>,
    /// Convert to Satin while it runs (ADR 0189).
    pub convert_job: Option<crate::vectors::ConvertJob>,
    pub quicker_settings: emb_model::quicker::QuickerToSew,
    /// The Test Swatches window (P22 Milestone 3).
    pub swatch_window: crate::test_swatches::SwatchWindow,
    /// The Recognize Objects window (P18 Milestone 4).
    pub recognize_dialog: Option<crate::recognize_objects::RecognizeDialog>,
    /// The Envelope window (ADR 0092).
    pub envelope_dialog: Option<crate::drawing_aids::EnvelopeDialog>,
    pub cleanup_settings: emb_geom::cleanup::Cleanup,
    /// The Paste special window.
    pub paste_special: Option<crate::editing::PasteSpecial>,
    /// The bundled fonts and the fonts of the computer.
    pub fonts: crate::lettering::FontLibrary,
    pub lettering_dialog: Option<crate::lettering::LetteringDialog>,
    /// The Change Shortcuts window (ADR 0310).
    pub shortcuts_window: shortcuts::ShortcutsWindow,
    /// The Find a command window, if it is open (Ctrl+K).
    pub palette: Option<crate::palette::Palette>,
    /// The language of this run from `--lang <code>`, else the settings.
    pub lang_override: Option<String>,
    /// A command waits for a click on an object (Select tool).
    pub pick: Option<crate::lettering::Pick>,
    /// The last ribbon command, for Space (repeat).
    pub last_cmd: Option<crate::ribbon::Cmd>,
    /// The font and height of the last lettering, for the next one.
    pub letter_font: emb_model::FontRef,
    pub letter_height: f64,
    /// The search text of the font list.
    pub font_filter: String,
    /// The font under the pointer in a font list, with the list (`font_picker`).
    pub font_hover: Option<(String, emb_model::FontRef)>,
    pub fonts_window: crate::fonts::FontsWindow,
    pub monogram_window: crate::monogram::MonogramWindow,
    pub team_window: crate::teamnames::TeamNamesWindow,
    pub keyboard_window: crate::keyboard::KeyboardWindow,
    pub motifs_window: crate::motifs::MotifsWindow,
    pub my_patterns: crate::my_patterns::MyPatternsWindow,
    /// The Blends window.
    pub blends: crate::blends_ui::BlendsWindow,
    pub blend_numbers: crate::blends_ui::Numbers,
    /// The Families window (P17 Milestone 8, ADR 0118).
    pub families_window: crate::families::FamiliesWindow,
    pub decor: crate::decor::DecorWindows,
    pub color_fills: crate::color_fills::ColorFillsWindow,
    /// The Bands window (P22 Milestone 4, ADR 0171).
    pub column_bands: crate::column_bands::ColumnBandsWindow,
    /// The Fix Stitches window and the checks of stitch objects (P22
    /// Milestone 5, ADR 0172).
    pub fix_stitches: crate::fix_stitches::FixStitchesWindow,
    pub quilting: crate::quilting::QuiltingWindow,
    pub cutwork: crate::cutwork::CutworkWindow,
    pub alphabets_window: crate::alphabets::AlphabetsWindow,
    pub kerning_window: crate::kerning::KerningWindow,
    pub characters_window: crate::characters::CharactersWindow,
    pub font_sheet_window: crate::font_sheet::FontSheetWindow,
    /// The folder of the user's alphabets, if not the `fonts` folder (tests).
    pub alphabets_dir_override: Option<std::path::PathBuf>,
}

pub struct EmbApp {
    state: AppState,
    dock: DockState<Tab>,
    /// The window title that was sent last.
    last_title: String,
    /// False until the first frame, which maximizes the window.
    started: bool,
    /// The number of frames so far (up to 2): after the first frame the
    /// renderer works (`startup::first_frame`).
    frames: u8,
    /// The window size of the last frame.
    last_size: egui::Vec2,
    /// The dock with the side panels, kept while they are hidden (the
    /// Start page shows, or the user hid them; P15 step 3).
    saved_dock: Option<DockState<Tab>>,
    /// The dock of the other orientation of the screen (the side panels at
    /// the right or under the canvas), kept until the screen turns back.
    other_dock: Option<DockState<Tab>>,
}

/// Loads a data file from `data/` next to the executable or in the working
/// directory, so users can edit presets without a rebuild. Falls back to the
/// built-in copy.
fn load_catalogs() -> (HoopCatalog, MachineCatalog, emb_model::FabricCatalog, String) {
    let dirs: Vec<std::path::PathBuf> = [
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("data"))),
        Some(std::path::PathBuf::from("data")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut notes = Vec::new();

    let hoops = dirs
        .iter()
        .map(|d| d.join("hoops.toml"))
        .find(|p| emb_geom::fs::is_file(p))
        .and_then(|p| match HoopCatalog::load(&p) {
            Ok(c) => Some(c),
            Err(e) => {
                notes.push(crate::i18n::fill("{}; using built-in hoops", &[&e]));
                None
            }
        })
        .unwrap_or_else(HoopCatalog::builtin);

    let machines = dirs
        .iter()
        .map(|d| d.join("machines.toml"))
        .find(|p| emb_geom::fs::is_file(p))
        .and_then(
            |p| match MachineCatalog::load(&p).and_then(|m| m.validate_hoops(&hoops).map(|_| m)) {
                Ok(c) => Some(c),
                Err(e) => {
                    notes.push(crate::i18n::fill("{}; using built-in machines", &[&e]));
                    None
                }
            },
        )
        .unwrap_or_else(MachineCatalog::builtin);

    let fabrics = dirs
        .iter()
        .map(|d| d.join("fabrics.toml"))
        .find(|p| emb_geom::fs::is_file(p))
        .and_then(|p| {
            match emb_geom::fs::read_to_string(&p)
                .map_err(|e| format!("{}: {e}", p.display()))
                .and_then(|s| emb_model::FabricCatalog::from_toml_str(&s).map_err(|e| e.to_string()))
            {
                Ok(c) => Some(c),
                Err(e) => {
                    notes.push(crate::i18n::fill("{}; using built-in fabrics", &[&e]));
                    None
                }
            }
        })
        .unwrap_or_else(emb_model::FabricCatalog::builtin);

    (hoops, machines, fabrics, notes.join(" | "))
}

/// The side panels of each side, in the order of their tabs: the right
/// side (Object Properties and the panels near it), then the left side
/// (Sequence and the panels near it). The first panel of each side is in
/// the dock at the start, in a column at the full height; the others are
/// on the icon bar of their side and open over the canvas (ADR 0246; the
/// two groups at the right of 2026-11-26 had half of the height each).
pub const SIDE_GROUPS: [&[Tab]; 2] = [
    &[Tab::Properties, Tab::Styles, Tab::Threads, Tab::StitchList],
    &[Tab::Sequence, Tab::DesignInfo, Tab::Clipart, Tab::Exports],
];

/// The panels on the icon bars at the start (ADR 0246). The user pins a
/// panel in the dock, and the × of its tab puts it back on its bar
/// (`Settings::rail_panels`).
pub const RAIL_PANELS: [Tab; 6] = [
    Tab::Styles,
    Tab::Threads,
    Tab::StitchList,
    Tab::DesignInfo,
    Tab::Clipart,
    Tab::Exports,
];

/// A side of the canvas with side panels (`SIDE_GROUPS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Right,
    Left,
}

impl Side {
    /// The panels of this side, the panel of its column first.
    pub fn panels(self) -> &'static [Tab] {
        match self {
            Side::Right => SIDE_GROUPS[0],
            Side::Left => SIDE_GROUPS[1],
        }
    }
}

/// The side of a side panel; `None` for the other tabs.
pub fn side_of(tab: Tab) -> Option<Side> {
    [Side::Right, Side::Left]
        .into_iter()
        .find(|s| s.panels().contains(&tab))
}

/// The part of the width for the canvas, the Library and the left column
/// at the start; the right column (Object Properties) has the rest.
pub const CANVAS_PART: f32 = 0.73;

/// The part of that width for the canvas and the Library; the left column
/// (Sequence) has the rest.
pub const LEFT_CANVAS_PART: f32 = 0.75;

/// A side panel: a panel of one of the two sides (`SIDE_GROUPS`).
pub fn is_side_panel(tab: Tab) -> bool {
    side_of(tab).is_some()
}

/// The dock layout at the start: Sequence at the left of the canvas and
/// the Library, Object Properties at their right (ADR 0246).
pub fn default_dock() -> DockState<Tab> {
    default_dock_for(false)
}

/// A screen narrower than this (points) and taller than wide has the side
/// panels under the canvas (a tablet or a narrow window held upright;
/// ADR 0186).
const PANELS_BELOW_WIDTH: f32 = 700.0;

/// The part of the height that the canvas has when the side panels are
/// under it.
pub const CANVAS_PART_ABOVE: f32 = 0.6;

/// The default dock with the side panels under the canvas (`below`, all in
/// one group: a tall narrow screen has no icon bars) or with a column at
/// each side of the canvas. `viewtools::sync_panels` takes out the panels
/// that are closed or on an icon bar, and puts in the pinned ones.
pub fn default_dock_for(below: bool) -> DockState<Tab> {
    let mut dock = DockState::new(vec![Tab::Canvas, Tab::Library]);
    let surface = dock.main_surface_mut();
    if below {
        surface.split_below(NodeIndex::root(), CANVAS_PART_ABOVE, SIDE_GROUPS.concat());
    } else {
        let [canvas, _] = surface.split_right(NodeIndex::root(), CANVAS_PART, vec![Tab::Properties]);
        // A split to the left gives its fraction to the new node (the
        // doc of egui_dock 0.21 says the old one; its code does not).
        surface.split_left(canvas, 1.0 - LEFT_CANVAS_PART, vec![Tab::Sequence]);
    }
    // The Library tab is next to the canvas; the canvas shows first.
    if let Some(p) = dock.find_tab(&Tab::Canvas) {
        let _ = dock.set_active_tab(p);
    }
    dock
}

/// Shows `tab` in front: its tab in the dock, or a side panel on an icon
/// bar over the canvas (ADR 0246).
fn show_tab(dock: &mut DockState<Tab>, st: &mut AppState, tab: Tab) {
    if let Some(path) = dock.find_tab(&tab) {
        let _ = dock.set_active_tab(path);
    } else if crate::side_bars::on_shown_bar(st, tab) {
        crate::side_bars::open(st, tab);
    }
}

/// The tab in front of the group of the dock that has `tab`.
fn front_tab(dock: &DockState<Tab>, tab: Tab) -> Option<Tab> {
    let p = dock.find_tab(&tab)?;
    let leaf = dock[p.surface][p.node].get_leaf()?;
    leaf.tabs.get(leaf.active.0).cloned()
}

#[cfg(test)]
impl EmbApp {
    /// The program with `state` and the panels of a new install, for tests
    /// that draw the whole window.
    pub(crate) fn for_test(state: AppState) -> Self {
        Self {
            state,
            dock: default_dock(),
            last_title: String::new(),
            started: true,
            frames: 2,
            last_size: egui::Vec2::ZERO,
            saved_dock: None,
            other_dock: None,
        }
    }

    pub(crate) fn state(&mut self) -> &mut AppState {
        &mut self.state
    }

    pub(crate) fn dock(&self) -> &DockState<Tab> {
        &self.dock
    }

    pub(crate) fn dock_mut(&mut self) -> &mut DockState<Tab> {
        &mut self.dock
    }
}

impl EmbApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::icons::install(&cc.egui_ctx);
        let (hoops, machines, fabrics, message) = load_catalogs();
        let dock = default_dock();

        let mut state = AppState::new(hoops, machines, message);
        // A page has no threads: the 3D tiles are made in the frame.
        if crate::web::ON {
            state.stitch_tiles.sync = true;
            state.stitch_tiles.frame_budget = Some(crate::clock::Duration::from_millis(30));
        }
        let (mut settings, mut unread) = crate::workspace::Settings::load_and_keep();
        // The library of a page is the designs that stay in the browser.
        if let Some(folder) = crate::web::library_folder() {
            settings.library_folders = vec![folder];
        }
        state.settings_saved = settings.clone();
        state.settings = settings;
        state.refresh_logo();
        // The program was closed during a lesson.
        state.after_lesson();
        // The View options of the last session, and the user's machine and
        // hoop (v0.3 plan, Stage 2). The first start asks for the machine.
        state.apply_view_options(state.settings.view);
        // The user's own hoops (Hoop > My Hoops) and machines (Hoop > My
        // Machines), before the start design takes the user's machine.
        if let Some(p) = crate::hoops::user_hoops_path().filter(|p| emb_geom::fs::is_file(p)) {
            match HoopCatalog::load(&p) {
                Ok(user) => state.add_user_hoops(user),
                Err(e) => unread.extend(unread_lines(
                    crate::i18n::fill("{}; your own hoops are not loaded", &[&e]),
                    &p,
                )),
            }
        }
        let mut mend_machines = false;
        if let Some(p) = crate::my_machines::user_machines_path().filter(|p| emb_geom::fs::is_file(p)) {
            match MachineCatalog::load(&p) {
                Ok(mut user) => {
                    // A machine with a hoop that is not there loads without
                    // that hoop: the other machines do not go with it.
                    let changed = user.drop_missing_hoops(&state.hoops);
                    if !changed.is_empty() {
                        unread.extend(unread_lines(
                            crate::i18n::fill(
                                "These machines of yours have a hoop that is not in the list any more: {}. They are loaded without it.",
                                &[&changed.join(", ")],
                            ),
                            &p,
                        ));
                    }
                    // Their file settings go to the settings of the program.
                    let own = user.machines.iter().any(|m| !m.file.is_standard());
                    state.add_user_machines(user);
                    mend_machines = own || !changed.is_empty();
                }
                Err(e) => unread.extend(unread_lines(
                    crate::i18n::fill("{}; your own machines are not loaded", &[&e]),
                    &p,
                )),
            }
        }
        state.use_machine_files();
        let machine = state.settings.machine.clone().unwrap_or_else(|| GENERIC_MACHINE.into());
        let hoop = state.settings.hoop.clone();
        state.start_on_machine(&machine, hoop.as_deref());
        state.ask_machine = state
            .settings
            .machine
            .is_none()
            .then(|| crate::first_start::MachineStep::new(&state));
        state.start_library(crate::library::library_dir());
        state.focus_library = state.settings.library_open;
        // The start page, unless a file is opened from the command line.
        if state.settings.start_page && crate::startup::args().is_empty() {
            state.show_start_page();
            state.focus_library = false;
        }
        state.jobs = crate::jobs::Queue::load(crate::about::user_folder().map(|d| d.join("exports.json")));
        state.output_files =
            crate::output_files::Ledger::new(crate::about::user_folder().map(|d| d.join("output-files.json")));
        crate::canvas::set_calibration(state.settings.screen_calibration);
        state.save_settings = true;
        // The hoops that are gone go from the file too: the message comes
        // one time.
        if mend_machines {
            state.write_user_machines();
        }
        state.fabrics = fabrics;
        state.backups = crate::backup::Backups::new(crate::backup::backups_dir());
        if let Some(root) = state.backups.root.clone() {
            state.recovery = crate::backup::find_recoverable(
                &root,
                state.backups.session_dir().as_deref(),
                crate::backup::unix_now(),
            );
        }
        if state.settings.template.is_some() {
            // The start design comes from the template for New.
            state.new_design();
        }
        // The program does not use the graphics card (v0.3 plan, Stage 1).
        let adapter = cc.wgpu_render_state.as_ref().map(|r| r.adapter.get_info());
        state.tilt_card = crate::tilt_card::Shared::of(cc.wgpu_render_state.as_ref());
        // The quality of the 3D look: chosen one time, from a short measure
        // (Fast with the software renderer; ADR 0130).
        if !state.settings.look.measured {
            let mut s = state.settings.clone();
            s.look.choose_quality(crate::startup::is_software(adapter.as_ref()));
            state.set_settings(s);
        }
        if !unread.is_empty() {
            state.notice = Some(crate::file::Notice {
                title: "Files not read".into(),
                lines: unread,
            });
        } else if let Some(lines) = crate::startup::graphics_notice(adapter.as_ref()) {
            state.notice = Some(crate::file::Notice {
                title: "Graphics".into(),
                lines,
            });
        }
        // A crash report from the last time: say where it is.
        if let Some(dir) = crate::crash::crashes_dir() {
            let reports = crate::crash::take_unseen(&dir);
            if !reports.is_empty() {
                let mut lines = vec![
                    tr(
                        "The program stopped because of an error the last time it ran. Your work is in the \
                     automatic backups.",
                    )
                    .to_string(),
                    tr("Please send this report with your feedback:").to_string(),
                ];
                lines.extend(reports.iter().map(|p| p.display().to_string()));
                // With the notice that is there (the graphics, after a crash
                // of the graphics): one of them went.
                match &mut state.notice {
                    Some(n) => n.lines.extend(lines),
                    None => {
                        state.notice = Some(crate::file::Notice {
                            title: "Crash report".into(),
                            lines,
                        });
                    }
                }
            }
        }
        let (charts, errors) = crate::threads::load_charts();
        state.charts = charts;
        state.refresh_stock_chart();
        if !errors.is_empty() {
            state.message = crate::i18n::fill("Thread charts not loaded: {}", &[&(errors.join(" | "))]);
        }
        // A file name on the command line (for example from a double-click in Explorer).
        // `--kiosk`: the program starts in the lettering kiosk (for a shop).
        // `--lang <code>`: the language for this run (the settings keep theirs).
        let mut args: Vec<std::ffi::OsString> = crate::startup::args();
        if let Some(i) = args.iter().position(|a| a == "--lang").filter(|i| i + 1 < args.len()) {
            state.lang_override = Some(args[i + 1].to_string_lossy().into_owned());
            args.drain(i..i + 2);
        }
        args.retain(|a| a != crate::one_program::NEW_WINDOW);
        state.kiosk_file = crate::kiosk_lock::config_file();
        if let Some(p) = &state.kiosk_file {
            state.kiosk_config = crate::kiosk_lock::KioskConfig::load(p);
        }
        // A locked kiosk comes back, whatever the program starts with (ADR
        // 0347).
        if state.kiosk_config.holds() {
            args = vec!["--kiosk".into()];
        }
        // The tabs of the last quit come back (ADR 0175), not in a kiosk.
        if state.settings.restore_tabs && args.first().is_none_or(|a| a != "--kiosk") && state.restore_tabs() > 0 {
            state.show_start = false;
            state.focus_start = false;
            state.focus_library = state.settings.library_open;
        }
        let arg = args.into_iter().next();
        if arg.as_deref() == Some(std::ffi::OsStr::new("--kiosk")) {
            // A shop kiosk does not ask for the machine.
            state.ask_machine = None;
            state.show_start = false;
            state.open_kiosk();
        } else if let Some(arg) = arg {
            // The whole path: the recent files and the kept tabs use it from
            // another folder too.
            let path = std::path::PathBuf::from(&arg);
            state.open_any(&std::path::absolute(&path).unwrap_or(path));
        }
        state.start_updates(&cc.egui_ctx);
        Self {
            state,
            dock,
            last_title: String::new(),
            started: false,
            frames: 0,
            last_size: egui::Vec2::ZERO,
            saved_dock: None,
            other_dock: None,
        }
    }
}

/// The lines for the user about a file of theirs that did not load, with
/// the copy that is kept of it: the next change writes the file again.
fn unread_lines(why: String, path: &std::path::Path) -> Vec<String> {
    let copy = crate::workspace::keep_bad_file(path);
    std::iter::once(why)
        .chain(copy.map(|c| crate::i18n::fill("The file of before is kept as {}.", &[&c.display()])))
        .collect()
}

/// The machine of a new install (v0.3 plan, Stage 2).
pub const GENERIC_MACHINE: &str = "generic";

impl AppState {
    /// A window that shows its changes on the canvas and takes them back on
    /// Cancel is open. Its changes are one undo step until it closes.
    pub fn preview_window_open(&self) -> bool {
        self.lettering_dialog.is_some()
            || self.envelope_dialog.is_some()
            || self.cleanup_dialog.is_some()
            || self.simplify_dialog.is_some()
            || self.gaps_dialog.is_some()
            || self.quicker_dialog.is_some()
    }

    /// A burst of the wheel on a number field is over (ADR 0241): its
    /// changes are one undo step, and the next change makes a new one. The
    /// undo step of an open preview window stays open: Cancel takes back
    /// all of its changes (the audit of 2026-12-17).
    pub fn end_wheel_burst(&mut self) {
        if !self.preview_window_open() {
            self.doc.end_merge();
        }
    }

    /// Puts the current design on machine `id`, in hoop `hoop` if the
    /// catalog has it (else the first hoop of the machine), with no undo
    /// step. For the empty design at the start; nothing changes if the
    /// catalog has no machine `id`.
    pub fn start_on_machine(&mut self, id: &str, hoop: Option<&str>) {
        let Some(m) = self.machines.get(id) else { return };
        let hoop = hoop
            .filter(|h| self.hoops.get(h).is_some())
            .map(str::to_string)
            .or_else(|| m.hoops.first().cloned());
        let mut d = self.doc.design().clone();
        d.machine = Some(m.id.clone());
        if let Some(h) = hoop {
            d.hoop.selection = HoopSelection::Preset { id: h };
        }
        self.doc = Document::new(d);
    }

    /// Makes the state with an empty design on the Generic machine (if it
    /// exists) in its first hoop. The app then uses the user's machine
    /// (`use_my_machine`).
    pub fn new(hoops: HoopCatalog, machines: MachineCatalog, message: String) -> Self {
        let mut design = Design::new("Untitled");
        if let Some(m) = machines.get(GENERIC_MACHINE) {
            design.machine = Some(m.id.clone());
            if let Some(h) = m.hoops.first() {
                design.hoop.selection = HoopSelection::Preset { id: h.clone() };
            }
        }
        Self {
            doc: Document::new(design),
            hoops,
            machines,
            view: CanvasView::default(),
            selection: Selection::default(),
            hovered: None,
            seq_collapsed: Default::default(),
            seq_place: None,
            seq_scroll_to: None,
            margin_mm: DEFAULT_MARGIN_MM,
            show_artwork: true,
            show_jumps: false,
            show_density: false,
            density_cache: None,
            show_through: false,
            show_high_thread: false,
            show_travel: false,
            check_cache: Default::default(),
            tilt: Default::default(),
            tilt_card: Default::default(),
            magnifier: Default::default(),
            before_after: None,
            parts_view: Default::default(),
            cursor_mm: None,
            fit_requested: true,
            message,
            toast: Default::default(),
            import_ask: None,
            drag: None,
            drag_counter: 0,
            clipboard: None,
            zoom_to: None,
            focus_properties: false,
            file_path: None,
            confirm: None,
            notice: None,
            close_now: false,
            current_thread: None,
            cross: Default::default(),
            stone_cache: Default::default(),
            stone_ui: Default::default(),
            tool: Tool::Select,
            draw: DrawState::default(),
            stitch_cache: emb_stitch::StitchCache::default(),
            plan_view: None,
            stitch_tiles: Default::default(),
            mergeable: None,
            mergeable_job: None,
            plan_waits: false,
            plan_change: (0, crate::clock::Instant::now()),
            show_plan: true,
            export: None,
            backdrop_tex: Vec::new(),
            backdrop_bad: Vec::new(),
            paste_key: Default::default(),
            show_fabric_pictures: false,
            fabric_job: None,
            end_drag_next: false,
            reshape: Default::default(),
            reshape_menu_hit: None,
            settings: crate::workspace::Settings::default(),
            pan_jump: None,
            pan_no_jump: crate::canvas::on_wayland(),
            pan_raw: false,
            ask_machine: None,
            updates: Default::default(),
            save_settings: false,
            settings_changed: false,
            settings_saved: crate::workspace::Settings::default(),
            show_options: false,
            options_page: Default::default(),
            measure: None,
            guide_menu: None,
            guide_edit: None,
            mods: Modifiers::NONE,
            arrange_values: (15.0, 0.0, 45.0),
            view_filter: Default::default(),
            cursor: None,
            show_needle_points: false,
            show_functions: false,
            charts: emb_model::ThreadChart::builtin(),
            chart_index: 0,
            chart_query: String::new(),
            focus_threads: false,
            focus_stitch_list: false,
            stitch_list_functions: false,
            stitch_list_shown: None,
            seq_inside: Default::default(),
            stitch_edit: Default::default(),
            stitch_count: Default::default(),
            branching: false,
            info_cache: None,
            focus_info: false,
            scroll_to_warnings: false,
            player: Default::default(),
            show_thread_look: false,
            show_overview: false,
            canvas_rect: None,
            output: None,
            project_copies: Default::default(),
            output_files: Default::default(),
            preview: None,
            fabrics: emb_model::FabricCatalog::builtin(),
            fabric_dialog: None,
            template_dialog: None,
            template_ask: None,
            focus_styles: false,
            focus_canvas: false,
            touch_gesture: false,
            edge_since: None,
            copy_with_drag: false,
            dragged_copy: None,
            last_copy: None,
            ref_line: None,
            ghost: None,
            ghost_job: None,
            touches: Default::default(),
            touch_seen: false,
            other_view: false,
            side_hidden: false,
            panels_below: false,
            reset_panels: false,
            ribbon_peek: None,
            focus_library: false,
            focus_clipart: false,
            focus_tab: None,
            open_tabs: Vec::new(),
            bars: Default::default(),
            function_travel: Default::default(),
            show_stones: true,
            fabric_tex: None,
            cloth_textures: Default::default(),
            help: Default::default(),
            help_ask_pending: false,
            lesson: None,
            shown: None,
            lesson_doc: None,
            lesson_kept: None,
            canvas_shown: false,
            hover_cmd: None,
            show_samples: false,
            doctor: Default::default(),
            show_start: false,
            focus_start: false,
            start: Default::default(),
            kiosk: None,
            kiosk_config: Default::default(),
            kiosk_file: None,
            outside_edit: None,
            file_watch: Default::default(),
            assets_window: Default::default(),
            views: Vec::new(),
            beside: Default::default(),
            clipart: Default::default(),
            ribbon_widths: Default::default(),
            library_drawn: None,
            library: Default::default(),
            send_dialog: None,
            jobs: Default::default(),
            #[cfg(test)]
            test_drives: Vec::new(),
            show_applique_fabric: true,
            show_vectors: true,
            show_hoop: true,
            user_hoops: HoopCatalog::default(),
            user_machines: MachineCatalog::default(),
            machine_window: Default::default(),
            unfold_machine_files: None,
            hoop_windows: Default::default(),
            hoopings_ui: Default::default(),
            product_window: false,
            product_tex: None,
            product_bad: None,
            product_extras: Default::default(),
            photo_editor: Default::default(),
            turntable: Default::default(),
            product_templates: None,
            sheet_product: None,
            preview_cache: None,
            sketch_seen: None,
            sheet_picture: None,
            fit_product: false,
            repeats_window: false,
            about_window: false,
            dim_vectors: false,
            draw_vectors: false,
            shaping: emb_model::ShapeOptions {
                linked: true,
                ..Default::default()
            },
            artwork: Default::default(),
            picture: Default::default(),
            wizard: None,
            reflect_copy: false,
            drag_step: None,
            tabs: vec![None],
            active_tab: 0,
            doc_id: crate::tabs::fresh_doc_id(),
            view_history: Vec::new(),
            split: Default::default(),
            show_split: false,
            quit_queue: Vec::new(),
            backups: crate::backup::Backups::new(None),
            recovery: Vec::new(),
            show_sew_times: false,
            show_needles: false,
            show_quote: false,
            show_order: false,
            show_compare: false,
            kerning_window: Default::default(),
            characters_window: Default::default(),
            charts_window: Default::default(),
            made_part: None,
            save_picture: Default::default(),
            show_report: false,
            report_logo: None,
            tags_text: None,
            show_stock: false,
            stock_window: Default::default(),
            chart_before_stock: 0,
            show_scripts: false,
            scripts: Default::default(),
            sketch: None,
            corner_dialog: None,
            hole_dialog: None,
            simplify_dialog: None,
            gaps_dialog: None,
            gap_settings: emb_geom::gaps::Gaps::STANDARD,
            cleanup_dialog: None,
            quicker_dialog: None,
            shapes_job: None,
            convert_job: None,
            quicker_settings: emb_model::quicker::QuickerToSew::STANDARD,
            swatch_window: Default::default(),
            recognize_dialog: None,
            envelope_dialog: None,
            cleanup_settings: emb_geom::cleanup::Cleanup::STANDARD,
            paste_special: None,
            fonts: crate::lettering::FontLibrary::default(),
            lettering_dialog: None,
            shortcuts_window: Default::default(),
            palette: None,
            lang_override: None,
            pick: None,
            last_cmd: None,
            letter_font: emb_model::FontRef::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY, ""),
            letter_height: emb_model::lettering::DEFAULT_HEIGHT_MM,
            font_filter: String::new(),
            font_hover: None,
            fonts_window: crate::fonts::FontsWindow::default(),
            monogram_window: crate::monogram::MonogramWindow::default(),
            team_window: Default::default(),
            keyboard_window: Default::default(),
            motifs_window: Default::default(),
            my_patterns: Default::default(),
            blends: Default::default(),
            blend_numbers: Default::default(),
            families_window: Default::default(),
            decor: Default::default(),
            color_fills: Default::default(),
            column_bands: Default::default(),
            fix_stitches: Default::default(),
            quilting: Default::default(),
            cutwork: Default::default(),
            alphabets_window: Default::default(),
            font_sheet_window: Default::default(),
            alphabets_dir_override: None,
        }
    }

    /// `true` while a window shows its result on the design as one merged
    /// step (Lettering, Clean Up, Quicker to Sew, Simplify, Envelope, Close
    /// Gaps): its Cancel takes that step back, so the result of a background
    /// job waits until the window closes (the audit of 2026-12-11).
    pub fn previewing(&self) -> bool {
        self.lettering_dialog.is_some()
            || self.cleanup_dialog.is_some()
            || self.quicker_dialog.is_some()
            || self.simplify_dialog.is_some()
            || self.envelope_dialog.is_some()
            || self.gaps_dialog.is_some()
    }

    pub fn undo(&mut self) {
        let letter = self.reshape_letter_key();
        if let Some(label) = self.doc.undo() {
            self.message = self.with_design_name(crate::i18n::fill("Undo: {}", &[&label]));
            self.fix_selection();
            self.set_reshape_letter_key(letter);
            self.fonts.recheck_routes();
            self.tell_half_move(&label);
        }
    }

    /// Cancel of a window that shows its result on the canvas: takes back
    /// the edits with `key`, if they are the last undo step. If the user
    /// changed the design after them, nothing changes (the review of
    /// 2026-12-21: Cancel took back that other change).
    pub(crate) fn take_back_preview(&mut self, key: &emb_model::MergeKey) {
        if self.doc.is_merging(key) {
            self.undo();
        } else {
            self.message = tr("You changed the design after this change, so it stays. Undo takes it back.").into();
        }
    }

    pub fn redo(&mut self) {
        let letter = self.reshape_letter_key();
        if let Some(label) = self.doc.redo() {
            self.message = self.with_design_name(crate::i18n::fill("Redo: {}", &[&label]));
            self.fix_selection();
            self.set_reshape_letter_key(letter);
            self.fonts.recheck_routes();
            self.tell_half_move(&label);
        }
    }

    /// The letter that Reshape selected, by its index in the text
    /// (`Letter::index`) and not by its place in `Lettering::letters`: the
    /// letters of lettering from shapes are in the order in which they sew,
    /// and an undo, a redo or Make Letters Again can change that order (ADR
    /// 0221; the audit of 2026-12-14: a Size change went to another letter).
    pub(crate) fn reshape_letter_key(&self) -> Option<(ObjectId, usize)> {
        let (id, place) = self.reshape.letter?;
        let ObjectKind::Lettering(l) = &self.doc.design().object(id)?.kind else {
            return None;
        };
        Some((id, l.letters.get(place)?.index))
    }

    /// Selects the letter `key` of [`AppState::reshape_letter_key`] again,
    /// at its place now; none if it is not there.
    pub(crate) fn set_reshape_letter_key(&mut self, key: Option<(ObjectId, usize)>) {
        self.reshape.letter = key.and_then(|(id, index)| {
            let ObjectKind::Lettering(l) = &self.doc.design().object(id)?.kind else {
                return None;
            };
            Some((id, l.letters.iter().position(|x| x.index == index)?))
        });
    }

    /// Removes deleted objects from the selection.
    fn fix_selection(&mut self) {
        self.selection.retain_existing(self.doc.design());
    }

    pub fn delete_selected(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let ids = self.selection.ids().to_vec();
        let label = if ids.len() == 1 {
            "Delete object"
        } else {
            "Delete objects"
        };
        self.doc.edit(label, |d| {
            for id in ids {
                d.remove_object(id);
            }
        });
        self.selection.clear();
    }

    /// Applies a sew-order operation to the design as one undo step.
    /// Does not add an undo step if the order does not change.
    pub fn resequence(&mut self, label: &str, op: impl FnOnce(&mut Design) -> bool) {
        let mut probe = self.doc.design().clone();
        if !op(&mut probe) {
            self.message = crate::i18n::fill("{}: no change", &[&label]);
            return;
        }
        let _ = self.doc.try_edit(label, |d| {
            *d = probe;
            Ok::<(), ()>(())
        });
        self.message = label.to_string();
    }

    /// As [`Self::resequence`], for a command that makes fewer color changes:
    /// never more of them (`emb_stitch::order::with_fewer_changes`).
    pub fn fewer_colors(&mut self, label: &str, op: impl FnOnce(&mut Design) -> bool) {
        let opts = self.plan_options();
        let mut cache = std::mem::take(&mut self.stitch_cache);
        self.resequence(label, |d| {
            emb_stitch::order::with_fewer_changes(d, op, &opts, &mut cache)
        });
        self.stitch_cache = cache;
    }

    /// Shortest order (owner report, 2026-10-24): each color block in
    /// the order with the least travel (`emb_stitch::order`). The new order
    /// is used only if it has fewer trims, or as many and a shorter way
    /// between the objects. One undo step.
    pub fn optimize_sew_order(&mut self) {
        let opts = self.plan_options();
        let design = self.doc.design().clone();
        let order = emb_stitch::order::optimized_order(&design, &mut self.stitch_cache);
        let mut probe = design.clone();
        if !probe.sequence_in_order(&order) {
            self.message = tr("Shortest order: the order is already the shortest.").into();
            return;
        }
        // Trims, and the length of the moves between the objects.
        let cost = |d: &Design, cache: &mut emb_stitch::StitchCache| {
            let plan = emb_stitch::build_plan(d, &opts, cache);
            let mut moves = 0.0;
            let mut at: Option<emb_geom::Point> = None;
            for r in &plan.stitches.records {
                if r.kind == emb_model::StitchKind::Jump
                    && let Some(p) = at
                {
                    moves += p.distance(r.pos);
                }
                at = Some(r.pos);
            }
            (plan.stitches.trim_count(), moves)
        };
        let (before, after) = (
            cost(&design, &mut self.stitch_cache),
            cost(&probe, &mut self.stitch_cache),
        );
        if after.0 > before.0 || (after.0 == before.0 && after.1 >= before.1 - 1e-6) {
            self.message = tr("Shortest order: no shorter order found.").into();
            return;
        }
        let _ = self.doc.try_edit(tr("Shortest Order"), |d| {
            *d = probe;
            Ok::<(), ()>(())
        });
        self.message = crate::i18n::fill(
            "Shortest order: {} trims and {} of moves (before: {} and {}).",
            &[
                &after.0,
                &crate::workspace::units().fmt_dec(after.1, 0),
                &before.0,
                &crate::workspace::units().fmt_dec(before.1, 0),
            ],
        );
    }

    /// Cap order (ADR 0050): each color from the center out and from the
    /// bottom up, and lettering from the middle letter out. One undo step.
    pub fn cap_sew_order(&mut self) {
        let order = emb_stitch::order::cap_order(self.doc.design());
        let mut probe = self.doc.design().clone();
        let moved = probe.sequence_in_order(&order);
        let lettering: Vec<ObjectId> = probe
            .objects()
            .iter()
            .filter(|o| matches!(&o.kind, ObjectKind::Lettering(l) if l.order != emb_model::LetterOrder::CenterOut))
            .map(|o| o.id)
            .collect();
        let letters = lettering.len();
        for id in lettering {
            if let Some(ObjectKind::Lettering(l)) = probe.object_mut(id).map(|o| &mut o.kind) {
                l.order = emb_model::LetterOrder::CenterOut;
            }
        }
        if !moved && letters == 0 {
            self.message = tr("Cap order: the order is already from the center out.").into();
            return;
        }
        let _ = self.doc.try_edit(tr("Cap Order"), |d| {
            *d = probe;
            Ok::<(), ()>(())
        });
        self.message = tr("Cap order: from the center out and from the bottom up.").into();
    }

    /// Runs a sew-order command on the selection (in sew order).
    pub fn sequence_selected(&mut self, label: &str, op: impl FnOnce(&mut Design, &[ObjectId]) -> bool) {
        let ids = self.selection.in_sew_order(self.doc.design());
        if ids.is_empty() {
            self.message = tr("Select objects first").into();
            return;
        }
        self.resequence(label, |d| op(d, &ids));
    }

    /// Box for "zoom extents": the hoop field and the design (with its rotation).
    pub fn fit_box(&self) -> Option<BBox> {
        let hoop = self.hoop_outline(0.0).and_then(|p| p.control_bbox());
        [hoop, self.design_box(), crate::product::product_box(self)]
            .into_iter()
            .flatten()
            .reduce(BBox::union)
            .or(Some(BBox::from_center_size(Point::ZERO, 100.0, 100.0)))
    }

    /// Box for "zoom to design": the objects and the stitches of the design
    /// (with its rotation), in view coordinates. `None` for an empty design.
    pub fn design_box(&self) -> Option<BBox> {
        let d = self.doc.design();
        let t = d.rotation_transform();
        d.extents().and_then(|b| {
            BBox::from_points(
                [b.min, b.max, Point::new(b.min.x, b.max.y), Point::new(b.max.x, b.min.y)].map(|p| t.apply(p)),
            )
        })
    }

    /// The outline of the hoop field made smaller by `margin`, in view
    /// coordinates (the hoop angle applied). `None` in open-field mode.
    pub fn hoop_outline(&self, margin: f64) -> Option<Path> {
        let d = self.doc.design();
        let HoopSelection::Preset { id } = &d.hoop.selection else {
            return None;
        };
        let field = self.hoops.get(id)?.outline(Point::ZERO, margin)?;
        Some(field.transformed(&d.from_hoop_transform()))
    }

    /// The middle of the back edge of the hoop field (the edge at the back
    /// of the machine) and the unit direction from the hoop center to it,
    /// in view coordinates. `None` in open-field mode.
    pub fn hoop_back(&self) -> Option<(Point, Point)> {
        let d = self.doc.design();
        let HoopSelection::Preset { id } = &d.hoop.selection else {
            return None;
        };
        let hoop = self.hoops.get(id)?;
        let back = d.from_hoop_transform().apply(Point::new(0.0, -hoop.height_mm / 2.0));
        let dir = back - d.hoop.center;
        let len = dir.length();
        (len > 0.0).then(|| (back, Point::new(dir.x / len, dir.y / len)))
    }

    /// Returns `true` if the object goes outside the hoop safety margin.
    pub fn outside_margin(&self, id: ObjectId) -> bool {
        let d = self.doc.design();
        let HoopSelection::Preset { id: hoop_id } = &d.hoop.selection else {
            return false;
        };
        let (Some(hoop), Some(obj)) = (self.hoops.get(hoop_id), d.object(id)) else {
            return false;
        };
        let t = d.output_transform();
        let tol = 0.1;
        obj.kind.paths().any(|p| {
            p.flatten(tol)
                .iter()
                .flat_map(|pl| pl.points.iter())
                .any(|pt| !hoop.contains(t.apply(*pt), self.margin_mm))
        })
    }

    /// Adds a small two-color patch, for the tests.
    #[cfg(test)]
    pub fn add_sample_objects(&mut self) {
        use emb_model::{FillParams, RunningParams, SatinGeometry, SatinParams};
        let ids = self.doc.edit(tr("Add Sample Objects"), |d| {
            let red = d
                .threads
                .iter()
                .find(|t| t.name == "Red")
                .map(|t| t.id)
                .unwrap_or_else(|| d.add_thread("Red", Rgb(200, 30, 45)));
            let white = d
                .threads
                .iter()
                .find(|t| t.name == "White")
                .map(|t| t.id)
                .unwrap_or_else(|| d.add_thread("White", Rgb(240, 240, 240)));
            let c = d.hoop.center;
            let fill = d.add_object(
                red,
                ObjectKind::Fill {
                    outer: Path::ellipse(c, 30.0, 30.0),
                    holes: vec![],
                    params: FillParams::default(),
                },
            );
            let satin = d.add_object(
                white,
                ObjectKind::Satin {
                    geometry: SatinGeometry {
                        rail_a: Path::ellipse(c, 33.0, 33.0),
                        rail_b: Path::ellipse(c, 29.0, 29.0),
                        rungs: vec![],
                    },
                    params: SatinParams::default(),
                },
            );
            let run = d.add_object(
                white,
                ObjectKind::Running {
                    path: Path::new().move_to(c + Point::new(-18.0, 6.0)).cubic_to(
                        c + Point::new(-8.0, -14.0),
                        c + Point::new(8.0, 20.0),
                        c + Point::new(18.0, -6.0),
                    ),
                    params: RunningParams::default(),
                },
            );
            // A second color patch to the right, so the Sequence panel has
            // blocks to merge and reorder.
            let gold = d
                .threads
                .iter()
                .find(|t| t.name == "Gold")
                .map(|t| t.id)
                .unwrap_or_else(|| d.add_thread("Gold", Rgb(230, 170, 30)));
            let c2 = c + Point::new(64.0, 0.0);
            let star = d.add_object(
                gold,
                ObjectKind::Fill {
                    outer: Path::polygon(
                        &(0..10)
                            .map(|i| {
                                let r = if i % 2 == 0 { 25.0 } else { 11.0 };
                                let a = emb_geom::math::to_radians(f64::from(i) * 36.0 - 90.0);
                                c2 + Point::new(r * emb_geom::math::cos(a), r * emb_geom::math::sin(a))
                            })
                            .collect::<Vec<_>>(),
                    ),
                    holes: vec![],
                    params: FillParams::default(),
                },
            );
            let ring = d.add_object(
                red,
                ObjectKind::Running {
                    path: Path::ellipse(c2, 29.0, 29.0),
                    params: RunningParams {
                        repeats: 3,
                        ..RunningParams::default()
                    },
                },
            );
            [fill, satin, run, star, ring]
        });
        self.selection.set(ids[0]);
    }

    /// A window that waits for an answer is open (save changes, a notice,
    /// Export, Import, a file that changed, designs to recover): it takes
    /// the keys.
    pub(crate) fn asks(&self) -> bool {
        self.confirm.is_some()
            || self.notice.is_some()
            || self.export.is_some()
            || self.import_ask.is_some()
            || self.file_watch.changed.is_some()
            || !self.recovery.is_empty()
            || crate::web::asking()
    }

    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // The keys of the user (ADR 0310), for the keys here and for all
        // texts of the frame that show them.
        shortcuts::publish(ctx, &self.settings.shortcuts);
        // The Change Shortcuts window waits for a key.
        if self.shortcut_waits(ctx) {
            return;
        }
        // F1: the help of the button under the pointer (P10 Milestone 4).
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.help_f1(crate::help::window_topic(ctx));
        }
        // F6: the keyboard focus goes to the ribbon (P10 Milestone 7).
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F6)) && crate::ribbon::focus_ribbon(ctx) {
            self.message =
                tr("Ribbon: Tab and Shift+Tab go from button to button; Enter runs one; Esc goes back.").into();
        }
        // Esc closes the menu or the list that is open, and does nothing else.
        if ctx.input(|i| i.key_pressed(Key::Escape)) && crate::ribbon::menu_is_open(ctx) {
            return;
        }
        // Ctrl+K: Find a command (P10 Milestone 7), also from a text field.
        if shortcuts::take(ctx, Cmd::FindCommand) {
            self.open_palette();
        }
        // The Find a command window takes the arrow keys, Enter and Esc.
        if self.palette.is_some() {
            return;
        }
        // Esc closes the Lettering window, also when its text box has the focus.
        // A window that waits for an answer is in front of it, and takes Esc.
        if self.lettering_dialog.is_some()
            && !self.asks()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            if let Some(d) = self.lettering_dialog.take() {
                self.cancel_lettering(d);
            }
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            return;
        }
        // Ctrl+Z in the Background step of the Picture to design wizard
        // undoes the last change of the picture there, not of the design.
        if let Some(w) = self.wizard.as_mut()
            && w.step == crate::wizard::Step::Background
            && shortcuts::take(ctx, Cmd::Undo)
        {
            w.undo();
            return;
        }
        // A dialog that asks (save changes, a notice, Export) takes the keys,
        // also in sketch mode.
        if self.asks() {
            return;
        }
        // Sketch mode takes Esc, Delete, Backspace, Enter, Ctrl+A and the
        // keys of its commands (ADR 0232); the value box of a dimension takes
        // all keys.
        if self.sketch.is_some() && crate::sketch::handle_keys(ctx, self) {
            return;
        }
        // Do not take keys from a focused text field. Esc takes the keyboard
        // focus away from a button (after F6), back to the canvas.
        if let Some(id) = ctx.memory(|m| m.focused()) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            return;
        }
        // Hooping mode takes Enter, Esc, Delete and Backspace.
        if self.hoopings_ui.mode && crate::hooping::handle_keys(ctx, self) {
            return;
        }
        // A dialog is open: it takes the keys.
        if self.asks() {
            return;
        }
        // A point tool takes a typed length (the text, and its keys).
        crate::draw::take_typed(ctx, self);
        // Draw tools take Enter, Backspace and Esc first; Reshape also takes
        // Delete and B (Break at Node) while a node is selected.
        if self.tool != Tool::Select {
            let node = self.tool == Tool::Reshape && self.has_selected_nodes();
            let stones = self.has_selected_stones();
            let keys = ctx.input_mut(|i| {
                [Key::Enter, Key::Backspace, Key::Escape, Key::B]
                    .map(|k| (k, (k != Key::B || node) && i.consume_key(Modifiers::NONE, k)))
            });
            // The key of the Delete command deletes the nodes.
            let cells = self.has_cross_block();
            if (node || stones || cells) && shortcuts::take(ctx, Cmd::Delete) {
                self.draw_key(Key::Delete);
            }
            for (k, pressed) in keys {
                if pressed {
                    self.draw_key(k);
                }
            }
        }
        // The keys of the commands. They run at the end, after the keys that
        // are not of a command.
        let commands = shortcuts::presses(ctx);
        let mut none = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        // Esc ends a drag over another design: nothing changes.
        if none && self.beside.carrying.now.is_some() {
            crate::manipulate::cancel_drag(self);
            self.message = tr("Canceled.").into();
            none = false;
        }
        // Esc first cancels a command that waits for a click.
        if none && self.pick.take().is_some() {
            self.message = tr("Canceled.").into();
            none = false;
        }
        // Space repeats the last ribbon command (as in CAD programs).
        let space = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space));
        let drawing = self.tool != Tool::Select && !self.draw.points.is_empty();
        if space
            && self.drag.is_none()
            && !drawing
            && let Some(cmd) = self.last_cmd
        {
            if self.can(cmd, &crate::ribbon::SelInfo::of(self)) {
                self.run(cmd, ctx);
            } else {
                self.message = crate::i18n::fill("{} cannot run now.", &[&(cmd.meta().1)]);
            }
        }
        // The keys of the stitch cursor.
        if let Some(t) = ctx.input_mut(crate::viewing::travel_keys) {
            self.travel(t);
        }

        // Object commands. Copy, cut and paste arrive as their own events, not as keys.
        // A picture in the clipboard has no paste event.
        let paste_key = &mut self.paste_key;
        let asked = paste_key.is_asked();
        let picture = ctx.input(|i| paste_key.no_text(&i.events, i.modifiers.command));
        if paste_key.is_asked() {
            ctx.request_repaint();
        }
        let (copy, cut, paste_text) = ctx.input(|i| {
            let mut paste = None;
            let (mut copy, mut cut) = (false, false);
            for e in &i.events {
                match e {
                    egui::Event::Copy => copy = true,
                    egui::Event::Cut => cut = true,
                    egui::Event::Paste(text) => paste = Some(text.clone()),
                    _ => {}
                }
            }
            (copy, cut, paste)
        });
        let nudge = ctx.input_mut(|i| {
            let big = i.modifiers.shift;
            let mut nudge = (0.0, 0.0);
            for (key, dx, dy) in [
                (Key::ArrowLeft, -1.0, 0.0),
                (Key::ArrowRight, 1.0, 0.0),
                (Key::ArrowUp, 0.0, -1.0),
                (Key::ArrowDown, 0.0, 1.0),
            ] {
                let n = i.count_and_consume_key(Modifiers::NONE, key) as f64;
                nudge.0 += dx * n;
                nudge.1 += dy * n;
            }
            let step = if big {
                self.settings.nudge_large_mm
            } else {
                self.settings.nudge_mm
            };
            (nudge.0 * step, nudge.1 * step)
        });
        if copy {
            self.copy_selection(ctx);
        }
        if cut {
            self.cut_selection(ctx);
        }
        if let Some(text) = paste_text {
            // Paste our own clipboard data; ignore plain text.
            match Clipboard::from_json(&text) {
                Some(clip) => self.paste(Some(clip)),
                // A picture that was copied after the objects.
                None if self.paste_picture() => {}
                None if self.clipboard.is_some() => self.paste(None),
                None => {}
            }
        }
        // A key of the user for Paste, and the system has no text.
        if picture && !self.paste_picture() && asked && self.clipboard.is_some() {
            self.paste(None);
        }
        // The arrow keys move the selected nodes of the Reshape tool.
        let nodes = nudge != (0.0, 0.0) && self.tool == Tool::Reshape && self.nudge_nodes(nudge.0, nudge.1);
        let nodes = nodes || nudge != (0.0, 0.0) && self.has_selected_stones() && self.nudge_stones(nudge.0, nudge.1);
        if nudge != (0.0, 0.0) && !nodes {
            self.nudge_selection(nudge.0, nudge.1);
        }

        if none {
            self.selection.clear();
        }
        for (cmd, repeat) in commands {
            self.run_shortcut(cmd, repeat, ctx);
        }
    }

    /// Design threads as swatches. Click: thread for new objects, and for
    /// the selection if there is one. "+": add a thread with a color picker.
    pub(crate) fn thread_strip(&mut self, ui: &mut egui::Ui) {
        ui.label(tr("Threads"));
        let threads = self.doc.design().threads.clone();
        let current = self
            .current_thread
            .filter(|t| threads.iter().any(|x| x.id == *t))
            .or_else(|| threads.first().map(|t| t.id));
        for t in &threads {
            let size = egui::Vec2::splat(18.0);
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            let p = ui.painter();
            p.rect_filled(rect, 3.0, canvas::color32(t.color));
            let ring = if Some(t.id) == current {
                egui::Stroke::new(2.0, ui.visuals().selection.stroke.color)
            } else {
                egui::Stroke::new(1.0, ui.visuals().weak_text_color())
            };
            p.rect_stroke(rect, 3.0, ring, egui::StrokeKind::Outside);
            // The name of the thread for a screen reader (and the tutorial steps).
            let resp = crate::a11y::named(resp, &t.name);
            let resp = resp.on_hover_text(if self.selection.is_empty() {
                crate::i18n::fill("{}\nClick: use for new objects", &[&t.name])
            } else {
                crate::i18n::fill("{}\nClick: use for new objects and the selection", &[&t.name])
            });
            if resp.clicked() {
                self.current_thread = Some(t.id);
                if !self.selection.is_empty() {
                    self.set_thread(t.id);
                }
            }
        }
        let resp = ui
            .small_button("+")
            .on_hover_text(if self.selection.is_empty() {
                tr("Add a thread color")
            } else {
                tr("A new thread color for the selection")
            })
            .named(tr("Add a thread color"));
        let now = threads
            .iter()
            .find(|t| Some(t.id) == current)
            .map_or(Rgb(200, 30, 45), |t| t.color);
        let ids = self.selection.ids().to_vec();
        crate::color_pick::thread_box(&resp, self, &ids, now);
    }

    /// The line that says what to do now. It always shows, so the canvas
    /// and the threads do not move when a tool starts (ADR 0255).
    fn help_line(&mut self, ui: &mut egui::Ui) {
        let (name, text, keys): (String, String, String) = if self.picture_area_waits() {
            (
                tr("Save Picture:").into(),
                tr("Drag a box on the canvas.").into(),
                tr("· Esc: cancel").into(),
            )
        } else if let Some(pick) = self.pick {
            (tr("Lettering on line:").into(), pick.prompt().into(), String::new())
        } else if let Some((prompt, state)) = self.sketch_status() {
            let keys = crate::i18n::fill("· {} · Esc: cancel", &[&state]);
            (tr("Sketch:").into(), prompt.to_string(), keys)
        } else if self.tool != Tool::Select {
            // While drawing: what to do next.
            let prompt = crate::letter_edit::prompt(self)
                .map(|p| p.to_string())
                .unwrap_or_else(|| {
                    self.tool
                        .prompt(self.draw.points.len(), self.draw.stages.len())
                        .to_string()
                });
            let keys = if self.tool.uses_points() {
                tr("Enter: finish · Backspace: remove point · Esc: cancel")
            } else {
                ""
            };
            (format!("{}:", self.tool.label()), prompt, keys.into())
        } else if let Some(line) = self.cursor_text() {
            let keys = tr(crate::viewing::KEYS_HELP).to_string();
            (tr("Stitch cursor:").into(), line, keys)
        } else if self.selection.is_empty() {
            let text = tr("Click an object to select it. Drag a box to select more than one.");
            (format!("{}:", self.tool.label()), text.into(), String::new())
        } else {
            let text = tr("Drag to move. Drag a handle to change the size. Double-click: the nodes, or the text.");
            (format!("{}:", self.tool.label()), text.into(), String::new())
        };
        ui.horizontal(|ui| {
            ui.strong(name);
            ui.add(egui::Label::new(text).truncate());
            if !keys.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(keys).weak()).truncate());
            }
        });
    }

    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let info = self.design_info();
        let mut open_info = false;
        self.help_line(ui);
        scroll_row(ui, |ui| {
            // With two designs side by side, the one of this line.
            if self.beside.pair.is_some() {
                ui.strong(self.tab_title(self.active_tab).0);
                ui.separator();
            }
            let d = self.doc.design();
            // The size of the stitches, as Export and Design Info show it.
            let size = info.size.or_else(|| d.extents().map(|b| (b.width(), b.height())));
            let size = size.map_or(tr("empty").to_string(), |(w, h)| self.settings.units.fmt_size(w, h, 1));
            ui.label(crate::i18n::fill("Objects: {}", &[&(d.objects().len())]));
            ui.separator();
            ui.label(crate::i18n::fill("Colors: {}", &[&self.sewn_colors()]));
            if let Some(pv) = &self.plan_view {
                let s = &pv.plan.stitches;
                ui.separator();
                ui.label(crate::i18n::fill(
                    "Stitches: {}  Trims: {}",
                    &[&(s.stitch_count()), &(s.trim_count())],
                ));
            }
            if let Some(m) = info.minutes {
                ui.separator();
                ui.label(crate::i18n::fill("Sew time: about {}", &[&(crate::info::time_text(m))]))
                    .on_hover_text(tr(
                        "Stitches at the speed of the machine; trims and color changes add time.",
                    ));
            }
            // The dangers that are off, also beside other warnings (ADR 0312).
            if !info.quiet.is_empty() {
                ui.separator();
                let text = crate::i18n::fill("{} warnings switched off", &[&info.quiet.len()]);
                let r = ui
                    .add(egui::Button::new(egui::RichText::new(text).weak()).frame(false))
                    .on_hover_text(tr("Show the warnings in the Design info panel"));
                if r.clicked() {
                    open_info = true;
                }
            }
            if !info.issues.is_empty() {
                ui.separator();
                let (text, color) = if info.errors() > 0 {
                    (
                        crate::i18n::fill("⛔ {} problems", &[&info.issues.len()]),
                        egui::Color32::from_rgb(220, 60, 50),
                    )
                } else {
                    (
                        crate::i18n::fill("⚠ {} warnings", &[&info.issues.len()]),
                        egui::Color32::from_rgb(230, 150, 20),
                    )
                };
                let r = ui
                    .add(egui::Button::new(egui::RichText::new(text).color(color)).frame(false))
                    .on_hover_text(tr("Show the warnings in the Design info panel"));
                if r.clicked() {
                    open_info = true;
                }
            }
            ui.separator();
            ui.label(crate::i18n::fill("Size: {}", &[&size]));
            ui.separator();
            ui.label(crate::i18n::fill(
                "Zoom: {} %",
                &[&format!("{:.0}", self.view.zoom * 100.0)],
            ));
            if let Some(p) = self.cursor_mm {
                ui.separator();
                let u = self.settings.units;
                let c = p - d.ruler_origin();
                ui.label(format!("X {}  Y {}", u.fmt(c.x), u.fmt(c.y)));
            }
            if self.doc.is_modified() {
                ui.separator();
                ui.label("●").on_hover_text(tr("Changed since last save"));
            }
        });
        if open_info {
            self.focus_info = true;
            self.scroll_to_warnings = true;
        }
    }
}

/// One row that scrolls on a narrow screen (a phone; P15 step 3).
fn scroll_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::horizontal()
        .id_salt("status_bar")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| ui.horizontal(add));
}

impl AppState {
    /// The title of the tab of a panel.
    pub fn panel_title(&self, tab: Tab) -> egui::WidgetText {
        match tab {
            Tab::Canvas => tr("Canvas"),
            Tab::Properties => tr("Object Properties"),
            Tab::Sequence => tr("Sequence"),
            Tab::Threads => tr("Threads"),
            Tab::StitchList => tr("Stitch List"),
            Tab::DesignInfo => tr("Design Info"),
            Tab::Styles => tr("Styles"),
            Tab::Split => tr("Split View"),
            Tab::Library => tr("Library"),
            Tab::Clipart => tr("Clipart"),
            Tab::Start => tr("Start"),
            Tab::View(i) => return crate::i18n::fill("View {}", &[&(i + 3)]).into(),
            Tab::Other => tr("Other Design"),
            Tab::Exports => {
                return match self.jobs.active() {
                    0 => tr("Exports").into(),
                    n => crate::i18n::fill("Exports ({})", &[&n]).into(),
                };
            }
        }
        .into()
    }
}

impl TabViewer for AppState {
    type Tab = Tab;

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        // A tab of a column with no room for its title shows its icon
        // (ADR 0246, `side_bars::short_titles`).
        if self.bars.short.contains(tab) {
            return crate::side_bars::icon(*tab).into();
        }
        self.panel_title(*tab)
    }

    fn on_tab_button(&mut self, tab: &mut Tab, response: &egui::Response) {
        if self.bars.short.contains(tab) {
            let name = self.panel_title(*tab).text().to_string();
            crate::a11y::named(response.clone(), &name).on_hover_text(name);
        }
    }

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::new(("tab", *tab))
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Tab) {
        // With two designs side by side, the panels say which one they show.
        if matches!(
            tab,
            Tab::Properties | Tab::Sequence | Tab::StitchList | Tab::DesignInfo | Tab::Styles
        ) {
            crate::beside::name_line(ui, self);
        }
        match tab {
            Tab::Canvas => {
                self.library_drawn = Some(false);
                crate::beside::pane(ui, self, false)
            }
            Tab::Properties => panels::properties(ui, self),
            Tab::Sequence => sequence_panel::show(ui, self),
            Tab::Threads => crate::threads::panel(ui, self),
            Tab::StitchList => crate::functions::stitch_list(ui, self),
            Tab::DesignInfo => crate::info::panel(ui, self),
            Tab::Styles => crate::styles::panel(ui, self),
            Tab::Split => crate::tabs::split_canvas(ui, self),
            Tab::Library => {
                self.library_drawn = Some(true);
                crate::library::panel(ui, self)
            }
            Tab::Exports => crate::jobs::panel(ui, self),
            Tab::Clipart => crate::clipart::panel(ui, self),
            Tab::Start => crate::start::page(ui, self),
            Tab::View(i) => crate::views::view_canvas(ui, self, *i as usize),
            Tab::Other => crate::beside::pane(ui, self, true),
        }
    }

    /// The panels close with their × button; View > Panels opens them again.
    /// A side panel has its × only when it is the open tab of its group, so
    /// that the titles of a group fit its tab bar. The split view closes
    /// with its × too (`close_split`).
    fn is_closeable(&self, tab: &Tab) -> bool {
        matches!(tab, Tab::Start | Tab::View(_) | Tab::Other | Tab::Split)
            || (crate::viewtools::PANELS.iter().any(|(t, _)| t == tab) && self.open_tabs.contains(tab))
    }

    fn on_close(&mut self, tab: &mut Tab) -> egui_dock::widgets::tab_viewer::OnCloseResponse {
        match tab {
            Tab::Start => self.show_start = false,
            Tab::View(i) => {
                if let Some(v) = self.views.get_mut(*i as usize) {
                    *v = None;
                }
            }
            Tab::Other => self.close_view(true),
            Tab::Split => self.close_split(),
            // The × of a side panel puts it back on its icon bar (ADR 0246).
            t if is_side_panel(*t) && !self.panels_below => {
                self.pin_panel(*t, false);
                // Say where the panel went (ADR 0255).
                let name = self.panel_title(*t).text().to_string();
                self.message = crate::i18n::fill(
                    "{} is on the bar at the edge of the window: click its icon to open it.",
                    &[&name],
                );
            }
            _ => self.set_panel_shown(*tab, false),
        }
        egui_dock::widgets::tab_viewer::OnCloseResponse::Close
    }

    /// The Library and Sequence tabs have no scroll to the side, so their
    /// rows wrap at the width of the tab: with that scroll, a row that was
    /// wide one time kept the tab wider than the place that shows it (the
    /// narrower tabs of ADR 0246).
    fn scroll_bars(&self, tab: &Tab) -> [bool; 2] {
        match tab {
            Tab::Library | Tab::Sequence => [false, true],
            _ => [true, true],
        }
    }

    /// The other design stays in the main window: a drag of objects goes to a
    /// view of the window only (ADR 0319).
    fn allowed_in_windows(&self, tab: &mut Tab) -> bool {
        *tab != Tab::Other
    }

    fn clear_background(&self, tab: &Tab) -> bool {
        !matches!(tab, Tab::Canvas | Tab::Split)
    }
}

impl eframe::App for EmbApp {
    /// The page asks for the program when it goes away
    /// ([`EmbApp::keep_for_later`]).
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    /// On a touch screen in the browser, egui knows the touch screen from
    /// the first frame (`web::touch_hint`), and a palm on the screen is not
    /// input while a pen is in use (`web::pen_filter`). A window that loses
    /// the focus gets no end of its touches: they end here, so egui does
    /// not keep them and a gesture of two fingers ends (the audit of
    /// 2026-12-08).
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if crate::web::touch_hint(raw) {
            self.state.touch_seen = true;
        }
        crate::web::pen_filter(ctx, raw);
        if raw
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::WindowFocused(false)))
        {
            let ends = self.state.touches.cancel_all();
            raw.events.extend(ends);
            self.state.touch_gesture = false;
        }
    }

    /// The work that goes on while the window is minimized or covered:
    /// eframe calls `ui` only for a window that shows, and `logic` always.
    /// Without this, a window that was minimized closed with no question,
    /// and it made no backups (the review of 2026-12-21).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.background(ctx);
    }

    fn on_exit(&mut self) {
        self.state.write_settings();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.frames < 2 {
            self.frames += 1;
            // The first frame is on the screen: the renderer works.
            if self.frames == 2 {
                crate::startup::first_frame();
            }
        }
        if !self.started {
            // The ribbon needs the width of a full screen to show all panels.
            // (`ViewportBuilder::with_maximized` keeps the small size on Windows.)
            self.started = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        self.draw(ui);
    }
}

impl EmbApp {
    /// The steps of each frame that need no window: the request to close
    /// it, the backups and the heartbeat, the files from another process,
    /// and the jobs. They do not draw (`eframe::App::logic`).
    pub(crate) fn background(&mut self, ctx: &egui::Context) {
        let st = &mut self.state;
        let show = |ctx: &egui::Context| {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        };
        // Closing the window with unsaved changes asks first.
        // A locked kiosk asks for its password.
        if st.kiosk_locked() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if let Some(k) = &mut st.kiosk {
                k.ask.get_or_insert_default().hidden = false;
            }
        } else if ctx.input(|i| i.viewport().close_requested()) && !st.close_now {
            st.request(Pending::Quit);
            if !st.close_now {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                show(ctx);
            }
        }
        st.backups_tick(crate::clock::Instant::now());
        // A file from another process (one program, ADR 0175): it opens in
        // a tab, and the window comes to the front. A browser has no other
        // process, so it only keeps the heartbeat of the backups.
        if !crate::web::ON && !st.close_now && !st.kiosk_locked() && st.read_inbox(crate::clock::Instant::now()) {
            show(ctx);
        }
        st.poll_jobs();
        if st.close_now || !ctx.input(|i| i.pointer.any_down()) {
            st.write_settings();
        }
        ctx.request_repaint_after(if crate::web::ON {
            crate::backup::HEARTBEAT
        } else {
            crate::one_program::POLL
        });
    }

    /// The page of a browser goes away, maybe for good: the open designs
    /// come back at the next start, as after a quit (ADR 0175). The program
    /// goes on if the page shows again.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn keep_for_later(&mut self) {
        let st = &mut self.state;
        let kept = if st.settings.restore_tabs && st.kiosk.is_none() {
            st.backups_keep_tabs()
        } else {
            st.write_backups(crate::backup::unix_now())
        };
        if let Err(e) = kept {
            st.message = crate::i18n::fill("Backup not written: {}", &[&e]);
        }
        st.backups_go_on();
        st.write_settings();
    }

    /// One frame of the locked kiosk: only its screen. No key, no file that
    /// drops on the window and no other window works (ADR 0347).
    fn draw_locked_kiosk(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let st = &mut self.state;
        let language = st.lang_override.as_deref().unwrap_or(&st.settings.language);
        crate::workspace::apply_theme_in(&ctx, &st.settings, language);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let title = st.window_title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        egui::CentralPanel::default().show(ui, |ui| crate::kiosk::screen(ui, st));
        // In a browser the orders go out as downloads.
        st.poll_samples();
        crate::web::poll(st, &ctx);
        st.fonts.poll();
        if st.poll_jobs() | st.poll_routes() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }

    /// One frame of the program: the keys, the panels and all windows. The
    /// steps that need the window of the system are in `ui`, so a test can
    /// draw the whole program with no window (`pictures.rs`).
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // The length fields and the texts of lengths use the units of the
        // settings (ADR 0187).
        crate::workspace::set_units(self.state.settings.units);
        // The mouse wheel on the number fields (ADR 0241): the setting, and
        // the end of the undo step of a burst of the wheel.
        crate::number_field::set_enabled(&ctx, self.state.settings.wheel_fields);
        if !ctx.input(|i| i.pointer.any_down()) && crate::number_field::burst_over(&ctx) {
            self.state.end_wheel_burst();
        }
        // The release of the pointer ends the undo step of a drag of a field
        // or of a color. The shop kiosk is one step.
        if ctx.input(|i| i.pointer.any_released() && !i.pointer.any_down()) && self.state.kiosk.is_none() {
            self.state.end_drag_next = true;
        } else if std::mem::take(&mut self.state.end_drag_next) {
            self.state.end_wheel_burst();
        }
        // The keys of sketch mode, for the tooltips and the help (ADR 0232).
        crate::sketch::keys::publish(&ctx, self.state.settings.sketch_keys.as_ref());
        // The first touch of a finger makes the program a touch screen, also
        // when no canvas shows (ADR 0186). The canvas notes them too, for the
        // tests that draw only a canvas; each pass notes them one time.
        let pass = ctx.cumulative_pass_nr();
        if ctx.input(|i| self.state.touches.note(pass, &i.events, i.time)) {
            self.state.touch_seen = true;
        }
        if self.state.kiosk_locked() {
            self.draw_locked_kiosk(ui);
            return;
        }
        #[cfg(test)]
        self.state.check_views_begin(&ctx);
        self.state.beside_tick(&ctx);
        self.state.poll_fabric_fill(&ctx);
        self.state.show_refused_change();
        self.state.show_blend_news();
        // Ctrl+Plus, Ctrl+Minus and Ctrl+0: the text size of the settings
        // (egui's own keyboard zoom is off, so the setting keeps it).
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let step = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::Plus) || i.consume_key(Modifiers::COMMAND, Key::Equals) {
                Some(1)
            } else if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                Some(-1)
            } else if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                Some(0)
            } else {
                None
            }
        });
        if let Some(step) = step {
            let mut s = self.state.settings.clone();
            s.text_scale = crate::workspace::step_text_scale(s.text_scale, step);
            self.state.message = crate::i18n::fill("Text size: {} %", &[&format!("{:.0}", s.text_scale * 100.0)]);
            self.state.set_settings(s);
        }
        let language = self
            .state
            .lang_override
            .as_deref()
            .unwrap_or(&self.state.settings.language);
        crate::workspace::apply_theme_in(&ctx, &self.state.settings, language);
        // A change of a View option stays for the next session.
        self.state.keep_view_options();
        // Zoom to extents again when the window gets its full size at the start.
        let (size, time) = ctx.input(|i| (i.content_rect().size(), i.time));
        if size != self.last_size {
            self.last_size = size;
            if time < 2.0 {
                self.state.fit_requested = true;
            }
        }
        if self.state.close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let title = self.state.window_title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        self.state.handle_shortcuts(&ctx);
        // Files dragged onto the window open as on the command line.
        let files = crate::web::dropped(&ctx);
        self.state.drop_files(&ctx, files);
        crate::color_pick::publish(&ctx, &self.state);
        crate::backup::recovery_window(&ctx, &mut self.state);
        crate::file::dialogs(&ctx, &mut self.state);
        crate::export::dialog(&ctx, &mut self.state);
        crate::import::window(&ctx, &mut self.state);

        let st = &mut self.state;
        let kiosk = st.kiosk.is_some();
        if kiosk {
            egui::CentralPanel::default().show(ui, |ui| crate::kiosk::screen(ui, st));
        } else {
            egui::Panel::top("ribbon").show(ui, |ui| crate::ribbon::show(ui, st));
            egui::Panel::top("property_bar").show(ui, |ui| crate::workspace::property_bar(ui, st));
            egui::Panel::top("design_tabs").show(ui, |ui| crate::tabs::strip(ui, st));
        }
        crate::workspace::options_window(&ctx, st);
        if !kiosk {
            egui::Panel::bottom("status").show(ui, |ui| st.status_bar(ui));
            egui::Panel::bottom("threads").show(ui, |ui| ui.horizontal(|ui| st.thread_strip(ui)));
            if st.player.shown {
                egui::Panel::bottom("player").show(ui, |ui| crate::player::bar(ui, st));
            }
        }
        let dt = f64::from(ctx.input(|i| i.unstable_dt));
        if st.player_tick(dt) {
            ctx.request_repaint();
        }
        crate::overview::window(&ctx, st);
        crate::output::windows(&ctx, st);
        crate::hoops::windows(&ctx, st);
        crate::hooping::preview_window(&ctx, st);
        crate::product::window(&ctx, st);
        crate::product_photo::window(&ctx, st);
        crate::turntable::window(&ctx, st);
        crate::tilt::window(&ctx, st);
        crate::repeats::window(&ctx, st);
        crate::about::window(&ctx, st);
        crate::first_start::window(&ctx, st);
        crate::update::window(&ctx, st);
        crate::my_machines::window(&ctx, st);
        crate::styles::windows(&ctx, st);
        crate::setup::sew_time_window(&ctx, st);
        crate::needles::window(&ctx, st);
        crate::quote::window(&ctx, st);
        crate::order::window(&ctx, st);
        crate::compare_machines::window(&ctx, st);
        crate::stone_template::window(&ctx, st);
        crate::stone_text::window(&ctx, st);
        crate::fabric_pictures::window(&ctx, st);
        crate::kerning::window(&ctx, st);
        crate::shortcuts::window(&ctx, st);
        crate::characters::window(&ctx, st);
        crate::thread_charts::window(&ctx, st);
        crate::save_picture::window(&ctx, st);
        crate::library_details::window(&ctx, st);
        crate::report_window::window(&ctx, st);
        crate::stock::window(&ctx, st);
        crate::scripts::window(&ctx, st);
        crate::corners::windows(&ctx, st);
        crate::simplify::window(&ctx, st);
        crate::gaps::window(&ctx, st);
        crate::cleanup::window(&ctx, st);
        crate::quicker::window(&ctx, st);
        crate::shape_lettering::window(&ctx, st);
        crate::vectors::convert_window(&ctx, st);
        crate::test_swatches::window(&ctx, st);
        crate::recognize_objects::window(&ctx, st);
        crate::drawing_aids::envelope_window(&ctx, st);
        crate::editing::paste_special_window(&ctx, st);
        crate::help::window(&ctx, st);
        crate::try_it::window(&ctx, st);
        crate::doctor::window(&ctx, st);
        crate::palette::window(&ctx, st);
        crate::assets::window(&ctx, st);
        crate::lettering::windows(&ctx, st);
        crate::fonts::window(&ctx, st);
        crate::monogram::window(&ctx, st);
        crate::motifs::window(&ctx, st);
        crate::my_patterns::window(&ctx, st);
        crate::families::window(&ctx, st);
        crate::decor::windows(&ctx, st);
        crate::color_fills::window(&ctx, st);
        crate::column_bands::window(&ctx, st);
        crate::fix_stitches::window(&ctx, st);
        crate::stitch_edit::window(&ctx, st);
        crate::branching::window(&ctx, st);
        crate::quilting::window(&ctx, st);
        crate::cutwork::window(&ctx, st);
        crate::artwork::windows(&ctx, st);
        crate::wizard::window(&ctx, st);
        crate::teamnames::window(&ctx, st);
        crate::keyboard::window(&ctx, st);
        crate::alphabets::window(&ctx, st);
        crate::font_sheet::window(&ctx, st);
        crate::guides::window(&ctx, st);
        crate::copying::ref_line_window(&ctx, st);
        crate::shapes_window::window(&ctx, st);
        st.drop_old_preview();
        crate::send::window(&ctx, st);
        st.poll_file_changes(crate::clock::Instant::now());
        crate::file_watch::window(&ctx, st);
        crate::clipart::window(&ctx, st);
        crate::toast::show(&ctx, st);
        // Jobs and the library scan go on while their tabs are hidden.
        st.poll_samples();
        crate::web::poll(st, &ctx);
        if st.poll_jobs() | st.poll_library() | st.poll_outside_edit() | st.poll_routes() {
            ctx.request_repaint_after(crate::clock::Duration::from_millis(150));
        }
        // The split view is a dock tab right of the canvas while it is on.
        match (st.show_split, self.dock.find_tab(&Tab::Split)) {
            (true, None) => {
                if let Some(p) = self.dock.find_tab(&Tab::Canvas) {
                    self.dock[p.surface].split_right(p.node, 0.5, vec![Tab::Split]);
                }
            }
            (false, Some(p)) => {
                self.dock.remove_tab(p);
            }
            _ => {}
        }
        // The side panels (P15 step 3): hidden while the Start page shows
        // (a design shows them again) and while the user hid them with the
        // button at the edge of the canvas. The dock with them is kept and
        // comes back with the tab that shows then.
        // A tall narrow screen (a phone, a tablet or a narrow window held
        // upright) has the side panels under the canvas; when the screen
        // turns, the layout of the other side comes (the default layout the
        // first time), with the tabs that were in front (ADR 0186). The
        // layout of this side is kept for when the screen turns back.
        let screen = ctx.content_rect();
        let below = screen.width() < screen.height() && screen.width() < PANELS_BELOW_WIDTH;
        let mut fronts = Vec::new();
        if below != st.panels_below {
            st.panels_below = below;
            let full = self.saved_dock.as_ref().unwrap_or(&self.dock);
            fronts.extend(front_tab(&self.dock, Tab::Canvas));
            // The front tab of each group; in the one group under the canvas,
            // the front tab of the first group stays in front.
            fronts.extend(
                SIDE_GROUPS
                    .concat()
                    .into_iter()
                    .rev()
                    .filter_map(|t| front_tab(full, t)),
            );
            let next = self.other_dock.take().unwrap_or_else(|| default_dock_for(below));
            let this = match &mut self.saved_dock {
                Some(saved) => std::mem::replace(saved, next),
                None => std::mem::replace(&mut self.dock, next),
            };
            self.other_dock = Some(this);
        }
        let start_showing = self.dock.find_tab(&Tab::Start).is_some_and(|p| {
            self.dock[p.surface][p.node]
                .get_leaf()
                .is_some_and(|l| l.active == p.tab)
        });
        // Options > Reset the Panels.
        if std::mem::take(&mut st.reset_panels) {
            self.dock = default_dock_for(st.panels_below);
            self.saved_dock = None;
            self.other_dock = None;
            st.side_hidden = false;
            let mut s = st.settings.clone();
            s.hidden_panels.clear();
            s.rail_panels = RAIL_PANELS.to_vec();
            st.set_settings(s);
            st.bars.open = None;
            st.message = tr("The panels are back in their places.").into();
        }
        let hide = st.side_hidden || start_showing;
        match (hide, self.saved_dock.is_some()) {
            (true, false) => self.saved_dock = Some(self.dock.clone()),
            (false, true) => {
                let front = front_tab(&self.dock, Tab::Canvas);
                if let Some(full) = self.saved_dock.take() {
                    self.dock = full;
                }
                if let Some(tab) = front
                    && let Some(p) = self.dock.find_tab(&tab)
                {
                    let _ = self.dock.set_active_tab(p);
                }
            }
            _ => {}
        }
        crate::viewtools::sync_panels(&mut self.dock, st, hide);
        crate::views::sync_views(&mut self.dock, st);
        // The start page is a tab before the design.
        match (st.show_start, self.dock.find_tab(&Tab::Start)) {
            (true, None) => {
                if let Some(p) = self.dock.find_tab(&Tab::Canvas) {
                    self.dock[p.surface][p.node].insert_tab(0.into(), Tab::Start);
                }
            }
            (false, Some(p)) => {
                self.dock.remove_tab(p);
            }
            _ => {}
        }
        for tab in fronts {
            if let Some(p) = self.dock.find_tab(&tab) {
                let _ = self.dock.set_active_tab(p);
            }
        }
        crate::beside::sync(&mut self.dock, st);
        if !kiosk {
            st.open_tabs = self
                .dock
                .iter_leaves()
                .filter_map(|(_, leaf)| leaf.tabs.get(leaf.active.0).copied())
                .collect();
            // The icon bars of the side panels, at the edges (ADR 0246).
            crate::side_bars::bars(ui, st);
            egui::CentralPanel::no_frame().show(ui, |ui| {
                st.bars.area = ui.max_rect();
                // A finger needs a wider place to drag the line between
                // two panels (ADR 0186).
                let mut style = Style::from_egui(ui.style().as_ref());
                if st.touch_seen {
                    style.separator.width = 3.0;
                    style.separator.extra_interact_width = 14.0;
                }
                DockArea::new(&mut self.dock)
                    .style(style)
                    .show_leaf_close_all_buttons(false)
                    .show_leaf_collapse_buttons(false)
                    .show_inside(ui, st);
                crate::beside::dock_done(&self.dock, st, ui.ctx());
                crate::side_bars::fit_column(&mut self.dock, st, ui.ctx());
                crate::side_bars::short_titles(&self.dock, st, ui.ctx());
            });
        }
        // The program starts with the tab (Design or Library) that showed last.
        if let Some(shown) = st.library_drawn.take()
            && shown != st.settings.library_open
            && !st.focus_library
            && !st.focus_canvas
        {
            let mut s = st.settings.clone();
            s.library_open = shown;
            st.set_settings(s);
        }
        let flags = [
            (std::mem::take(&mut st.focus_properties), Tab::Properties),
            (std::mem::take(&mut st.focus_threads), Tab::Threads),
            (std::mem::take(&mut st.focus_stitch_list), Tab::StitchList),
            (std::mem::take(&mut st.focus_info), Tab::DesignInfo),
            (std::mem::take(&mut st.focus_styles), Tab::Styles),
            (std::mem::take(&mut st.focus_canvas), crate::beside::active_tab(st)),
            (std::mem::take(&mut st.focus_library), Tab::Library),
            (std::mem::take(&mut st.focus_clipart), Tab::Clipart),
        ];
        for (_, tab) in flags.into_iter().filter(|(on, _)| *on) {
            show_tab(&mut self.dock, st, tab);
        }
        if std::mem::take(&mut st.focus_start)
            && let Some(path) = self.dock.find_tab(&Tab::Start)
        {
            let _ = self.dock.set_active_tab(path);
        }
        if let Some(tab) = st.focus_tab.take() {
            show_tab(&mut self.dock, st, tab);
        }
        // The side panel that is open over the canvas, over the dock.
        if !kiosk {
            crate::side_bars::flyout(&ctx, st);
        }
        // The objects of a drag to another design, over both views.
        crate::carry::show(&ctx, st);
        // The lesson: its window and its marks over all the rest (the
        // canvas and the windows have their places of this frame).
        crate::lesson::frame(&ctx, st);
        crate::show_me::frame(&ctx, st);
        #[cfg(test)]
        st.check_views(&self.dock);
    }
}

#[cfg(test)]
mod dock_tests {
    use super::*;

    fn frame(ctx: &egui::Context, app: &mut EmbApp) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
    }

    #[test]
    fn reset_the_panels_puts_the_side_panels_back_in_their_groups() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.save_settings = false;
        st.show_start = false;
        st.add_sample_objects();
        let mut app = EmbApp::for_test(st);
        let ctx = crate::test_util::ready_context();
        frame(&ctx, &mut app);
        assert!(crate::test_util::side_groups(&app.dock), "the two columns at the start");
        assert!(
            RAIL_PANELS.iter().all(|t| app.dock.find_tab(t).is_none()),
            "the other side panels are on the icon bars"
        );
        // The user pins Threads, closes Styles, and moves Threads to the
        // Sequence column.
        app.state().pin_panel(Tab::Threads, true);
        app.state().set_panel_shown(Tab::Styles, false);
        frame(&ctx, &mut app);
        let (t, p) = (
            app.dock.find_tab(&Tab::Threads).unwrap(),
            app.dock.find_tab(&Tab::Properties).unwrap(),
        );
        assert_eq!(
            (t.surface, t.node),
            (p.surface, p.node),
            "a pinned panel is a tab of its column"
        );
        let t = app.dock.find_tab(&Tab::Threads).unwrap();
        app.dock.remove_tab(t);
        let q = app.dock.find_tab(&Tab::Sequence).unwrap();
        app.dock[q.surface][q.node].append_tab(Tab::Threads);
        frame(&ctx, &mut app);
        assert!(!crate::test_util::side_groups(&app.dock));
        app.state().reset_panels = true;
        frame(&ctx, &mut app);
        assert!(
            crate::test_util::side_groups(&app.dock),
            "the side panels back in their columns"
        );
        assert!(app.state().panel_shown(Tab::Styles), "the closed panel opens");
        assert_eq!(app.state().settings.rail_panels, RAIL_PANELS.to_vec());
        assert!(app.dock.find_tab(&Tab::Threads).is_none(), "Threads back on its bar");
        // The open tab of each column and of the canvas can close.
        let open = app.state().open_tabs.clone();
        assert_eq!(open.len(), 3, "{open:?}");
        assert!(open.contains(&Tab::Properties) && open.contains(&Tab::Sequence));
        assert!(app.state().is_closeable(&Tab::Properties) && !app.state().is_closeable(&Tab::Threads));
    }

    /// The split view of Compare 3D closes with the × of its tab: the tab
    /// goes and does not come back in the next frame (a tester could not
    /// close it).
    #[test]
    fn the_split_view_closes_with_its_tab() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.save_settings = false;
        st.show_start = false;
        st.add_sample_objects();
        let mut app = EmbApp::for_test(st);
        let ctx = crate::test_util::ready_context();
        app.state().show_thread_look = true;
        app.state().compare_3d();
        frame(&ctx, &mut app);
        assert!(app.dock.find_tab(&Tab::Split).is_some());
        assert!(app.state().is_closeable(&Tab::Split));
        // The × of the tab: egui_dock calls `on_close`, then removes the tab.
        let _ = app.state().on_close(&mut Tab::Split);
        let p = app.dock.find_tab(&Tab::Split).unwrap();
        app.dock.remove_tab(p);
        frame(&ctx, &mut app);
        frame(&ctx, &mut app);
        assert!(app.dock.find_tab(&Tab::Split).is_none(), "the split view stays closed");
        assert!(!app.state().show_split && app.state().show_thread_look);
    }

    /// On a screen of 1366 points, the title of each side panel fits its
    /// column in each language when the user pins it (a tab is its title,
    /// 8 points at each side, and its ×), and the canvas keeps more than
    /// half of the width (ADR 0246).
    #[test]
    fn the_side_tabs_fit_a_small_screen() {
        let ctx = crate::test_util::ready_context();
        crate::icons::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let dock = 1366.0 - 2.0 * crate::side_bars::NAMES_W;
        let right = dock * (1.0 - CANVAS_PART) - 4.0;
        let left = dock * CANVAS_PART * (1.0 - LEFT_CANVAS_PART) - 4.0;
        assert!(dock - right - left > 1366.0 / 2.0, "the canvas");
        let st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        for lang in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(lang);
            for (side, column) in [(Side::Right, right), (Side::Left, left)] {
                for t in side.panels() {
                    let width = crate::side_bars::tabs_width(&ctx, [st.panel_title(*t).text()]);
                    assert!(width <= column, "{lang} {t:?}: {width} of {column}");
                }
            }
        }
        crate::i18n::set_language("en");
    }

    fn frame_of(ctx: &egui::Context, app: &mut EmbApp, size: egui::Vec2) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
    }

    /// The side group is under the canvas (a split from top to bottom).
    fn side_below(dock: &DockState<Tab>) -> bool {
        dock.main_surface()[NodeIndex::root()].is_vertical()
    }

    /// A tall narrow window (a tablet held upright) has the side panels
    /// under the canvas, in one group; when it turns, they go back to the
    /// right with the same panel in front (ADR 0186).
    #[test]
    fn a_tall_narrow_screen_has_the_side_panels_under_the_canvas() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.save_settings = false;
        st.show_start = false;
        st.add_sample_objects();
        let mut app = EmbApp::for_test(st);
        let ctx = crate::test_util::ready_context();
        frame_of(&ctx, &mut app, egui::vec2(600.0, 900.0));
        assert!(app.state.panels_below && side_below(&app.dock));
        let side: Vec<_> = SIDE_GROUPS
            .concat()
            .iter()
            .filter_map(|t| app.dock.find_tab(t))
            .collect();
        assert!(
            side.len() == SIDE_GROUPS.concat().len() && side.iter().all(|p| p.node == side[0].node),
            "one group under the canvas"
        );
        // No icon bars under the canvas: all the side panels are tabs there.
        assert!(app.state.bars.open.is_none());
        // Sequence in front; the screen turns: the panels go to their
        // columns, the others to their bars.
        let p = app.dock.find_tab(&Tab::Sequence).unwrap();
        let _ = app.dock.set_active_tab(p);
        frame_of(&ctx, &mut app, egui::vec2(900.0, 600.0));
        assert!(!app.state.panels_below && !side_below(&app.dock));
        assert!(crate::test_util::side_groups(&app.dock));
        assert!(app.dock.find_tab(&Tab::Threads).is_none(), "Threads on its bar");
        assert_eq!(front_tab(&app.dock, Tab::Sequence), Some(Tab::Sequence));
        // A wide tablet held upright keeps them at the right.
        frame_of(&ctx, &mut app, egui::vec2(820.0, 1180.0));
        assert!(!app.state.panels_below);
        // The layout of each side stays: a window made narrow and wide again
        // (a window snapped to half of a screen) keeps the user's layout.
        fn canvas_part(dock: &mut DockState<Tab>) -> Option<&mut f32> {
            match &mut dock.main_surface_mut()[NodeIndex::root()] {
                egui_dock::Node::Horizontal(s) => Some(&mut s.fraction),
                _ => None,
            }
        }
        *canvas_part(&mut app.dock).unwrap() = 0.5;
        frame_of(&ctx, &mut app, egui::vec2(600.0, 900.0));
        assert!(app.state.panels_below && side_below(&app.dock));
        frame_of(&ctx, &mut app, egui::vec2(900.0, 600.0));
        assert!(!app.state.panels_below && !side_below(&app.dock));
        assert_eq!(canvas_part(&mut app.dock).copied(), Some(0.5), "the user's layout");
    }

    /// The button at the edge of the canvas hides the side panels and
    /// shows them again with their tabs (ADR 0186).
    #[test]
    fn the_side_panels_hide_and_come_back() {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.save_settings = false;
        st.show_start = false;
        st.add_sample_objects();
        let mut app = EmbApp::for_test(st);
        let ctx = crate::test_util::ready_context();
        let size = egui::vec2(1400.0, 900.0);
        app.state.pin_panel(Tab::Threads, true);
        frame_of(&ctx, &mut app, size);
        let p = app.dock.find_tab(&Tab::Threads).unwrap();
        let _ = app.dock.set_active_tab(p);
        crate::side_bars::open(&mut app.state, Tab::Styles);
        app.state.side_hidden = true;
        frame_of(&ctx, &mut app, size);
        assert!(SIDE_GROUPS.concat().iter().all(|t| app.dock.find_tab(t).is_none()));
        assert!(app.dock.find_tab(&Tab::Canvas).is_some());
        assert!(app.state.bars.open.is_none(), "the bars hide too");
        app.state.side_hidden = false;
        frame_of(&ctx, &mut app, size);
        assert!(crate::test_util::side_groups(&app.dock), "the two groups again");
        assert_eq!(front_tab(&app.dock, Tab::Threads), Some(Tab::Threads));
        // A command that shows a side panel shows the side panels.
        app.state.side_hidden = true;
        frame_of(&ctx, &mut app, size);
        app.state.focus_threads = true;
        frame_of(&ctx, &mut app, size);
        frame_of(&ctx, &mut app, size);
        assert!(!app.state.side_hidden && app.dock.find_tab(&Tab::Threads).is_some());
        // A command that shows a panel of a bar opens it over the canvas.
        app.state.focus_styles = true;
        frame_of(&ctx, &mut app, size);
        assert_eq!(app.state.bars.open, Some(Tab::Styles));
        assert!(app.dock.find_tab(&Tab::Styles).is_none());
    }
}
