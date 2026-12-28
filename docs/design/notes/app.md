# The program window

This file has the notes of one area of the project. The program window: the start, the ribbon, the windows, the fields, touch screens and the tabs. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Start, settings and view

- The program also runs in a browser: its page, files, worker, fonts and tests are in `web.md`. No `std::fs`, no clock of `std` and no thread of your own in a window: `emb_geom::fs`, `crate::clock` and `crate::background`.
- The start of the program (ADR 0094) is `emb-app/src/startup.rs`: renderer fallbacks in new processes, `start.log`, `--diagnose`; the app reads its arguments with `startup::args` (not `std::env::args`).
- View options that stay are `Settings::view` (`viewtools::ViewOptions`, kept by `AppState::keep_view_options`); the user's machine and hoop are `Settings::machine` and `Settings::hoop`, applied by `AppState::start_on_machine`, and the first start asks for them (`first_start.rs`, ADR 0095).
- `AppState::new` is on the Generic machine; a test about the reference machine calls `start_on_machine("husqvarna_topaz20", None)` (the test harness does).
- Endless pan (ADR 0096) is `canvas::pan_wrap` and `canvas::take_jump` (`Settings::endless_pan`). On Wayland and after a jump that did not come (`AppState::pan_no_jump`), it locks the pointer at the edge and pans by the raw movement (`AppState::pan_raw`, ADR 0244); no test machine has Wayland, so the owner checks it on Linux.
- The warnings in the status bar open the Design info tab at its warnings (`AppState::scroll_to_warnings`, taken by `info::panel`).
- Two fits of the view (ADR 0248): **Home** and Zoom Extents set `fit_requested` (`AppState::fit_box`: the hoop, the design and the product); a double-click on the wheel, Zoom to Design and the Zoom to design button of a view call `AppState::zoom_to_design` (`design_box`, through `zoom_to`; the hoop when the design is empty).
- The settings are written in `EmbApp::background` (`write_settings`), when no pointer is down, and at the end of the program: a drag of a field does not write the file in each frame. `Settings::save` merges with the file, so two windows of the program do not take the changes of the other back.
- The options of the canvas (ADR 0311) are `canvas_options.rs`: `Settings::canvas` (snap in one direction, the grid distance in Y, the crosshair, the scroll at the edge, the wheel; in the file only when one is not the standard) and the zero of the rulers `Design::ruler_zero`. All that shows or takes a place from the zero uses `AppState::ruler_origin`; machine files and messages of the export use `hoop.center`.
- A warning of Design info has a `canvas_options::Check` (ADR 0312), and `Settings::quiet_checks` has the kinds that are off. A new warning needs its kind, its name and the choice of `Check::danger`: a danger that is off goes to `DesignInfo::quiet`, which shows folded. A note on a machine file has a kind too (`emb_formats::NoteKind`, `Check::of_note`): windows and jobs that write files get their notes from `export::format_notes` or `told_notes` with the switches, and a danger is always there.
- A new command can take the names of a whole panel at 1920 px: `the_names_show_on_a_full_hd_screen` measures Arrange and Digitize. Put a long name in a column that is wide already.
- The start page looks for the recent files on a thread (`start.rs`): a network drive that is off does not hold the window.
- The welcome window (`first_start.rs`) asks for the machine and for the basics or everything. The start page has large cards (`start::action`; ADR 0255). The Options window has pages (`workspace::OptionPage`): a new option goes on the page of its work.

## Ribbon and commands

- Each command is on the ribbon tab of its work (ADR 0055; a second tab only where users look for it, as Fabric on View, and F1 opens the help of the open tab); the commands of one tab have different icons (a test checks it).
- Simple mode has its own ribbon panels (`ribbon::S_*`, large buttons, each command also on the full ribbon); the lettering kiosk (`kiosk.rs`) works on the design of its tab.
- App commands live on the ribbon (`emb-app/src/ribbon/`, ADR 0010).
- A new command is a `Cmd` with `meta` (`commands.rs`), `can` and `run` (`run.rs`), placed in a tab panel (`tabs.rs`); `widgets.rs` draws the buttons and panels, `controls.rs` has the other controls of the panels.
- The files see each other through `use super::*` (items that more than one file uses are `pub(super)`).
- A command window (not a large dialog) goes through `crate::dock::docked` before `show`, so it docks at a corner of the canvas (ADR 0057).
- Command names, panel titles and menu items are in title case (ADR 0058); tooltips and messages are sentences. egui keeps one open popup in its memory, so a list (a combo box) in an `egui::Popup::menu` closes that menu: the popup of a folded panel is `widgets::holding_popup` (panels can hold lists), and a ribbon dropdown must not hold a list.
- The side panels (ADR 0246): Sequence is a column at the left of the canvas and Object Properties a column at its right (`app::default_dock_for`, `CANVAS_PART`, `LEFT_CANVAS_PART`); the other side panels are icons on the bar of their side (`app::SIDE_GROUPS`, `side_bars.rs`, `Settings::rail_panels`) and open over the dock (`AppState::bars`). The pin puts a panel in the column of its side, and the × of a side tab puts it back on its bar (`AppState::pin_panel`, `TabViewer::on_close`). A focus flag or `focus_tab` goes through `app::show_tab`, which opens a panel of a bar over the canvas. Only the open tab of a column has its × (`AppState::open_tabs`); `Cmd::ResetPanels` (Options, View > Panels) puts the dock and the bars back.
- egui_dock 0.21 gives the fraction of `split_left` and `split_above` to the new node (its doc says the old one).
- A tab bar of egui_dock does not make its titles shorter (a tab is its text, 16 points of margin and a × of 24 points; only the tab in front of a column has the ×). After a pin, `side_bars::fit_column` makes the column wide enough for its titles one time (the canvas keeps half of the dock), and `side_bars::short_titles` shows only the icon of tabs that are not in front where the titles still do not fit. `AppState::panel_title` is the whole title; `TabViewer::title` is what the tab shows.
- A new egui `Area` takes clicks from its second frame: a test that opens a panel over the canvas draws two frames before a click.
- The canvas menus of guides, marks and rulers are one field (`AppState::guide_menu`, `guides::CanvasMenu`).
- The keys of the commands are `shortcuts.rs` (ADR 0310): a new command gets its id in `shortcut_ids.txt` (`UPDATE_SHORTCUT_IDS=1 cargo test -p emb-app the_ids`), a standard key goes in `shortcuts::standard`, and a new key of the canvas or of a window in `shortcuts::refused`. A text that names the key of a command takes `shortcuts::said`, a menu item is `shortcuts::item`, and a topic writes `[Ctrl+S](key:Save)`. `AppState::run_shortcut` runs the command of a key.
- The File menu is `ribbon/file_menu.rs` (ADR 0183): a new File command goes in one group of `FILE_GROUPS` (its tooltip is the line under its name; a test checks that each command is in one group).
- Select commands (Select All, Ctrl+A, by thread, by type) take only the objects that the canvas shows: `ViewFilter::shows`.
- The tabs follow the work of the user (ADR 0253). A new command needs: `Cmd::opens_window` if it opens a window (the buttons then add "…"; the name in the code has none), a reason in `AppState::why_not` if it can be off (the tooltip of the gray button shows it: `ribbon::widgets::tooltip`), and search words in `data/search-words.toml` (four languages) if users call it by another name.
- `fit_panels` folds the ribbon: first the names of the small buttons go, then a panel folds; the panels with `main` go last. The search (`palette.rs`) also has the machines, the hoops and the settings.
- One **Border** window (`decor.rs`) has the plain, the decorative and the linked border. One **Import** command (`import.rs`) asks what to make of a file.

## Panels

- Object Properties has parts that fold (`panels::part`, ADR 0246): the settings of the kind first, then Machine Functions, then Position and size (folded at the start). The ids of the parts are global (`UiBuilder::id`), so a part stays open or folded where the panel moves. The title of a part tells the screen reader if it is open (accesskit `expanded`, `steps::Node::expanded`). The word after a slider goes through `words::after_slider`.
- Object Properties for several objects (ADR 0242, `multi_props.rs`): the sections of one object (`panels::stitch_settings`) for the first object of a kind, and `multi_props::copy_changes` gives the changed keys of the stitch settings (JSON) to the others in the same undo step (`Document::amend`). A new key of the stitch settings that is a place in the design goes in `multi_props::PLACES`.
- The Sequence panel: compact rows (`Settings::sequence_compact`, ADR 0246); a double-click on the number of a row types a new place (`sequence_panel::PlaceEdit`, `Design::move_objects_to_place`); during a drag of rows the list scrolls near its edges (`sequence_panel::edge_speed`); `AppState::seq_scroll_to` scrolls to a row.
- A row with a label uses `kit::field`: all labels of a panel have one width (ADR 0255). A color uses `color_pick::button` (a plain color) or `color_pick::thread_box` (a thread for objects), not the color button of egui.
- The icon bars show the names (`Settings::rail_names`). Nothing under the pointer moves when the tool changes: the help line (`AppState::help_line`) always shows.

## Windows

- A window that is not resizable gets its contents 420 points high unless it sets `default_height` (egui): a window with a long scroll list sets it (`dock::list_height`).
- A question that the program asks by itself (File Changed, Recover Designs, New Versions) is modal, and `AppState::asks` is true while it shows: a key does not go to a window behind it. A count with a noun is `kit::count` (one and many); the scan of the texts finds its two texts.
- Each window is a `kit::Window`; a question is an `egui::Modal` with `kit::modal_title` (ADR 0254). It has one `kit::main_button`, whose name says the action, and `kit::choice` for two to four options.
- A closure of `ctx.data_mut`, `ctx.memory` or `ctx.input` has the lock of egui: a call in it that asks egui again (`Response::has_focus`, `ui.input`) stops the program. Take the answer before the closure. A new popup needs a test that opens it (`color_pick::tests::the_color_box_opens_and_gives_a_color`).
- An answer of a command shows near the canvas for some seconds (`toast.rs`).
- New lettering starts with its window (`AppState::start_lettering`); a click or a drag of a box on the canvas places it (`lettering::tool_input`).

## Stitch plans on the screen

- The screen draws the stitch plan of `AppState::shown_plan` (a thread makes it; the last plan shows while a large one is made); export, output and commands use `AppState::plan_view` (the exact plan of the design as it is now).
- What a panel or a window shows of a large design is kept for the state that it is of, not made in each frame: the pages of Print Preview (`preview_cache`), the places of the checks (`CheckCache::places`), the analysis of a sketch that is not open (`sketch_seen`), the files of the Motifs and My Assets windows (read again after 2 s). For a test of many objects take `Selection::id_set` and `Design::objects_of`, not `contains` and `object` for each.

## Fields and units

- Egui sliders and number fields are made with `workspace::drag` and `workspace::slider` (a typed decimal comma, `workspace::parse_field`; a test finds the others, ADR 0178).
- They are `number_field::DragField` and `SliderField`, which the mouse wheel changes too (ADR 0241): a new builder method of egui that a field needs goes on these types. A field that ends the merge of its undo step after a change that is not a drag asks `number_field::dragging(&resp)`, not `resp.dragged()`, so a burst of the wheel is one undo step. A panel that ends its merge in a frame with no change also asks `number_field::in_burst`. The end of a burst (`AppState::end_wheel_burst`) does not end the merge of a window that shows its changes and takes them back on Cancel: a new window of that kind goes in `AppState::preview_window_open` (the audit of 2026-12-17).
- Those that show design values use `.clamping(egui::SliderClamping::Edits)` and `.clamp_existing_to_range(false)`, so drawing a panel never changes the design.
- `emb-app/src/smoke.rs` checks this for every corpus design.
- A length field in mm calls `.length()` (`workspace::Length`; an area: `.area()`; a slider setting with a unit text uses `workspace::MM` and `.unit(suffix)`; a length slider takes its decimals from `.length_decimals(n)` or `.unit_decimals(suffix, n)`, as a slider rounds its value to its decimals in mm, a test finds the others): it shows and takes the units of the program, which the app sets for each frame (`workspace::set_units`); a text of a length takes `workspace::units()` (`fmt_dec`, `fmt_size`, `fmt_range`, `fmt_area`) and its translated text has no unit of its own (ADR 0187; a test finds a fixed " mm" after a field).
- `Units` and the units of a thread are `emb_geom::units` (`current`, `set_current`; mm with no setting), so the messages of the engine crates that the program shows and the printed sheets take the units too (`emb_geom::units::current()`; the size of a design on a sheet in both, `fmt_size_both`; thread in m or yards, `fmt_thread`, and a spool field `.spool()`); data in files (CSV, cut files) and the script functions stay in mm.
- A length field takes no `m` and no `'` (the start of `mm` and `''` while the user types) and gives back the exact value of the text that it showed (`workspace::same_when_shown`); a cache of texts with lengths has the units in its key; a length in a tutorial step file has its unit (`"20 mm"`).

## Touch screens

- Touch screens (ADR 0186, `docs/design/touch-plan.md`; the same rules as the browser trial): `AppState::touch_seen` is the one touch signal (a finger touched the screen; a pen moves over the screen before it touches it and does not count: `canvas::Touches`, which also ends the touches when the window loses the focus); two fingers on the canvas are the view and no tool gets input (`AppState::touch_gesture`), and the second finger takes back a drag of the first (`manipulate::cancel_drag`, `Document::cancel_merge`); a new target on the canvas takes `AppState::reach` and the nearest in reach (`canvas::nearest`); after an object or one action a tool goes back to Select on a touch screen unless `Tool::stays_on_touch`, and the touch bars (`canvas::touch_buttons`) give the keys of the tools; a window that is not docked calls `.fit_screen(ctx)` (`dock::FitScreen`).
- The button at the edge of the canvas hides the side panels (`AppState::side_hidden`, the dock is kept), and a tall narrow window has them under the canvas (`default_dock_for`).
- Tests send touches with `test_util::touch`, `touch_screen` and `Harness::pinch`.
- The windows fit a phone (ADR 0351): a row of controls in a window is `kit::row`, not `ui.horizontal`; `kit::next_line` goes before a list or a slider in the row, a form is `kit::form`, and a picture takes `kit::picture_width`. The test `each_window_fits_a_phone` draws all scenes; `EMB_PICTURES_LANGS=en,de cargo test --release -p emb-app -- --ignored write_phone_pictures --nocapture` writes the pictures and a report to `target/window-pictures/phone`.
- The text font has no arrows, and a browser has no font of the computer: `icons::install_with` puts the font for code (Hack) at the end of the list. The test `each_text_has_glyphs_with_the_fonts_of_the_program` reads the texts of `template.toml`, `de.toml` and `es.toml`. `Fonts::has_glyph` of egui also says no for characters that show.

## Tabs and one program

- The open tabs come back and one program (Milestone 8, ADR 0175): a quit with `Settings::restore_tabs` keeps the session folder of the backups with `backup::Closed` (the tabs) and the next start calls `AppState::restore_tabs`; a closed session is not a crash; a start with a file gives it to a running session (`one_program::hand_over`, the `inbox` folder, `backup::running_sessions`) unless `--new-window`, and the running program reads its inbox in `EmbApp::background` (`read_inbox`; a start waits `one_program::TAKE_WAIT` for the program to take its file, else it opens the file itself).
- A save does not write over the file of another tab (`AppState::save_to`).
- Files of the user are written with `emb_geom::file::write` (ADR 0250), not with `std::fs::write`: a write that fails leaves the file of before. A file of the user that cannot be read is kept (`workspace::keep_bad_file`) before the program writes it again.
- eframe calls only `App::logic` for a minimized window. Work that must go on there (backups, the heartbeat, the inbox, jobs, the request to close) is in `EmbApp::background` (ADR 0250); it does not draw.
- The numbers of objects, threads and groups are the same in two tabs. A window that keeps a number of an object ends when the tab changes: put its reset in `tabs.rs` `end_design_windows`. A window that shows its result on the canvas before **OK** takes it back with `AppState::take_back_preview`.
- An output does not write over the project file of another design (`output.rs` `Project`, `is_other_project`; ADR 0250).
- `doc_id` is the number of a design, not of a tab: `start_design` gives a new one also when a blank tab stays. A window or a job that keeps it (the kiosk, Convert, lettering from shapes) stops when it changed.
- The locked kiosk (`kiosk_lock.rs`, ADR 0347) has a frame of its own: `EmbApp::draw_locked_kiosk` draws only `kiosk::screen`. A new step of `EmbApp::background` or a new way to open a file from outside must ask `kiosk_locked` (`open_from_outside` does it). The test is `a_visitor_cannot_leave_the_locked_kiosk`.
- A folded part of a window uses `kit::folded`, so the pictures of the windows can open it (`kit::OPEN_PARTS`).

## Two designs side by side

- One design is the active one; the other one waits in its tab (`DocSlot`) and in `beside::ViewState` (ADR 0318). Only `AppState::switch_tab` makes another design the active one. A press or a field that must do it asks with `AppState::ask_design(doc_id)`, because a field writes its text first (`beside_tick`).
- `AppState::with_other` puts the other design and its view in `AppState` for a time, to draw it or to ask it something. `beside.watching` is on then: the canvas takes no input for the tools.
- A new field of `AppState` does not compile in the tests until it is in a list of `beside::tests::each_field_has_its_place`. The list says what the field must do at a change of the design. A new field of `DocSlot` or `ViewState` needs its exchange.
- `carry.rs` (ADR 0319) is the only code that changes a design that is not the active one. The copies come from `Design::copies_from` in `emb-model`; a new kind of link or a new place with a thread number needs its line there (or in `paste_objects_with`).
- What is under the pointer comes from `Pair::shown` (the last frame that was drawn), and the layout from the dock (`beside::placed`). Do not keep a place or a layout of the views in another field. `AppState::check_views` checks both in each frame of the tests.
- A mesh of stitches on a canvas takes `AppState::mesh_limit` as its limit.
- The stitches of the other view stay in `beside.mesh` (`plan_mesh`). Something new that changes the stitches on the canvas needs its part in `MeshKey`.
- The session file has the pair of views (`backup::BesideEntry`).
- The time of a frame with two large designs: `cargo test --release -p emb-app --bin emb-app -- --ignored --nocapture time_of_two`.
