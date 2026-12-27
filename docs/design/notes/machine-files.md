# Machine files and other files

This file has the notes of one area of the project. The machine file formats, the check and fix of files, Recognize Objects and the readers of other files. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Formats and export

- Export work (formats and stitch engine) follows `docs/design/export-plan.md`.
- Port sources: pyembroidery commit c16d1b4.
- The PES part has parts of at most 60,000 points (`pes::MAX_SEGMENT`): the count has 16 bits.

## Writing machine files

- Machine files go through `emb_formats::write_machine_with` with the machine profile (`AppState::machine_for_files` adds the user's trim settings) and the needle plan (`output::Catalogs::needle_plan`).
- HUS and SEW (ADR 0335) are our own writers from public descriptions, a test until a machine sews a file: `emb_formats::TEST_FORMATS`, `export::format_name` marks them in the lists, `why_not_written` gives the reason when a file has no room (SEW: 12 colors, and a stop is one). `hus/compress.rs` is the inverse of `hus::expand`, with no back-references. `tools/check-writers.py` reads the corpus back with pyembroidery.
- The settings of the files of a machine are `MachineProfile::file` (`emb_model::file_settings::FileSettings`, ADR 0333): what changes the stitches is in the plan (`PlanOptions::for_machine`, `Builder::start_sequence` and `end_sequence`), what is only a code is in `FileSettings::for_writer`. `FilePart::in_format` says which format holds what: a new format needs its place there. `emb_formats::file_notes` gives the notes of a file (with `design_notes`). A list of stitches with no design (a library file that is sent) gets them through `FileSettings::on_file`. The settings of the user are in `Settings::machine_files`, never in `machines.toml` (0.9.0 would lose the machines of the user). DST, TAP and EXP have one code for a stop and a color change (`file_settings::STOP_IS_COLOR_CHANGE`): the needle sequence (`NeedlePlan::sequence`), `CO` and the color files (`colors::threads_of`) count both. A new way out of machine files shows `AppState::output_notes`, or `emb_formats::file_notes` outside the app, and `setup.rs` tests it (`each_output_path_gives_the_notes`).
- The borer (ADR 0334, a test): `MachineProfile::borer_in` is the only rule for "this machine has a borer". With one, `PlanOptions::borer` leaves out the trims and the locks in its blocks; with none, the plan and the writer (`file_settings::without_borer`) leave the cut lines out, `file_settings::move_borer` moves its needle points when the file has the offset, `emb_formats::file_notes` says what a file cannot do, and the file check finds no fault in its blocks (`file_check::of_borer`).
- The probe of the bytes is `crates/emb-cli/tests/p33b_probe.rs` (`P33B_HASHES=<file> P33B_N=600 cargo test --release -p emb-cli --test p33b_probe -- --ignored`): a hash of each format of the corpus and of random designs. Run it before and after a change of a writer or of the plan, and compare the two files.
- The needle plan of a file with stitches only (`emb-cli convert`, the library, a stitch file that is sent) comes from its own color blocks (`emb_model::needles::needles_of_file`, `NeedlePlan::of_blocks`), so a TBF or a U01 file has the needles of the file that was read. Each writer of a user file uses `emb_geom::file::write` (ADR 0250).
- Empty jumps and needle out (ADR 0282): `emb_formats::design_notes` gives the lines for what a format does not keep of a design; each place that writes machine files shows them (`export::format_notes` in the app). A new format says in `EMPTY_JUMPS` if it keeps a jump with no move.

## Check and fix

- Machine files (Milestone 5, ADR 0172): `emb_art::file_check` (`check`, `fix`; a new fault needs its `Fault` variant, its text in `info.rs` and, if it has a fix, its check box in `fix_stitches.rs`); stitch objects are a file through `emb_model::records_of_stitch_objects` and `objects_from_stitches`; `emb-cli check` and `fix`; `tools/check-writers.py` (pyembroidery 1.5.1, installed with the owner's permission; run it after a change of a writer).

- Edit stitches (P26 Milestone 3, ADR 0283): Reshape selects many nodes (`reshape::ReshapeState::nodes`; `select_nodes`, `selected_nodes`), `emb_model::stitch_points::delete_points` removes needle points and keeps the trims, `emb-app/src/stitch_edit.rs` has the edit part of the Stitch List (`places`: the needle point of each record) and the Stitch Count window. The times with 20,000 stitches: `cargo test --release -p emb-app -- --ignored probe_edit_speed --nocapture`.
- Stitch Count is `emb_art::stitch_count` (`Restitch`, `factor_for`): blocks of rows and passes of columns get a new number of rows; every other record stays to the bit. A block ends at a step of the edge (`TURN_MM`), else the rows between two rows of other lengths make long stitches.

## Parts of a stitch file

- The parts of a stitch file (P18 Milestone 1, ADR 0131) are `emb_art::parts` (`parts`, `shown_kind`, `kinds_of_records`; `PartKind` run, column, rows, other): chains, legs, back-and-forth sequences (rows have turns, a column does not), and the underlay that later columns or rows of the same color cover.
- View > Stitch Parts is `emb-app/src/parts_view.rs`.
- The exit test is `crates/emb-cli/tests/parts.rs` (the corpus as DST and back, 90 % of the stitches in a part of the kind of their source object); a change of the parts must keep it.

## Recognize Objects

- Recognize Objects for machine files (ADR 0190): short rows of a fill (one or two stitches, as a satin) are rows when their needle points are on the grid of the fill (`parts::on_grid`: unequal parts, and the number of stitches does not follow the length, which a split satin does); the line of a row of one or two stitches is the middle of its ends and the stitch length of rows is the most common inner stitch (`part_fills::most_common`); the longest stitch of a column pass also counts the legs near it (`part_objects::NEAR_LEGS`); stitches in the area of an object of their thread go with it (`part_objects::with_objects`); the window colors the file by the kind that each stitch becomes.
- The limits of the user (ADR 0330) are `parts::Limits` (serde, in `Settings::recognize_limits`, not written when standard): `parts_with`, `objects_with` and `recognize_with` take them, `Limits::in_range` corrects wrong values, and `part_objects::apply_limits` changes the kind of an object that is out of a limit. The standard limits are the constants (`MAX_STITCH_MM`, `ROW_SPREAD_DEG`; the others are off), so `parts`, `objects` and `recognize` do not change. The window makes the objects again on a thread (`RecognizeDialog::follow`); the file check uses the standard limits.
- After the first test (ADR 0191): a fan (the needle points of one side near one place, `part_objects::is_fan`) stays stitches at its place; a lighter pass out of the column after it is not its underlay; stitches that sew after an object stay unless they are `FEW_STITCHES`; the object menu has Recognize Objects where the command can be used.
- Objects from the parts (P18 Milestone 2, ADR 0132) are `emb_art::part_objects` (`objects` gives `Made`: the kind, the thread, the records; `run_object`, `passes`, `column_shape`, `column_object`): a run is a running object, a column a satin column (passes, rails from the needle points of each side, rungs, spacing, pull compensation 0, the underlay layers or the setting that has them); the other parts stay stitches, and no stitch is lost.
- The second test of `tests/parts.rs` is its exit test (width within 0.2 mm, spacing within 10 % of the spacing that the source sews); `write_part_pictures` and `write_whole_picture` (ignored) draw the results.
- Fills from the parts (P18 Milestone 3, ADR 0133) are `emb_art::part_fills` (`row_layers`, `rows_shape`, `rows_area`; `objects` groups the layers of rows of one fill): a layer of rows is a fill (angle, spacing, stitch length, tatami or square, the area from the row ends with its holes, the underlay layers or the setting that has them); the third test of `tests/parts.rs` is its exit test (angle within 5°, row spacing within 10 %).
- `emb_art::parts` compares rows and columns under rows by their row spacing (`part_fills::part_shape`).
- Recognize Objects (P18 Milestone 4, ADR 0134) is `emb_art::part_objects::recognize` (a stitch object as a stitch list and its objects; `stitches_of` for the parts that stay stitches) and the window `emb-app/src/recognize_objects.rs` (the file and the objects sewn again next to each other, the places that differ, a box for each object; Accept is one undo step through `actions::replace_with`); `Settings::recognize_on_open` does it at Open (`recognize_all`).
- The fourth test of `tests/parts.rs` checks the density at 150 %.

## Outlines

- Outlines with a stitch file (P18 Milestone 7, ADR 0137) are `emb_art::part_outlines` (`fit_by_size`, `fit_two_points`, `split_areas`, `with_outlines`: each outline takes the made objects of the kind of the one that covers most of it, and gives them its shape) and the Outlines controls of the Recognize Objects window (`RecognizeDialog::set_outlines`, `place_outlines`, `align_click`); the exit test is `crates/emb-cli/tests/outlines.rs` (90 % of the measured objects of the corpus).

## Ink/Stitch files and fonts

- Ink/Stitch files (P18 Milestone 5, ADR 0135) are `emb_formats::inkstitch` (`is_inkstitch`, `import_inkstitch`; `svg::import_svg` uses it): the reader gives each element an id and puts a small shape in place of each command symbol, then finds the settings of each usvg shape by its id; the names and defaults are from the Ink/Stitch source (the commit in the module header), a setting of Ink/Stitch goes in `SETTINGS`, and a setting that changes the stitches and is not read gives a warning (`Params::not_read`).
- `SvgImport::add_to` adds imported objects with their start and end points, functions, groups and chart threads; File > Open opens an SVG file as a new design (`AppState::open_svg_design`).
- The automated exit test is `tests/inkstitch.rs` with `tests/data/inkstitch-badge.svg`.
- Writing Ink/Stitch files and reading its fonts (P18 Milestone 6, ADR 0136): `emb_formats::inkstitch::write::write_inkstitch` takes the underlay layers from `emb_stitch::object::underlay_layers` (an argument: `emb-formats` does not use `emb-stitch`); a new object kind or setting needs its place in the writer or a note; the corpus round trip of `tests/inkstitch.rs` must keep the objects, kinds and colors.
- Settings of P25 in Ink/Stitch files: `running_stitch_tolerance_mm` is the curve gap (only when the file has it), and a list of stitch lengths or bean repeats is the pattern of a sculpture run (`inkstitch::sculpt`, `write::pattern`; ADR 0257).
- Fonts of Ink/Stitch convert with `emb_letter::inkstitch::convert_inkstitch_font` (glyph layers through `emb_formats::inkstitch::import_inkstitch_glyphs`; `EmbFont::from_letters`); `emb-letter` uses `emb-formats`.
- A font of Ink/Stitch is bundled only with a license that permits it, its license text and its source (none is bundled yet).

## Artwork readers

- EPS files (P18 Milestone 8, ADR 0138) are `emb_formats::eps`, a PostScript interpreter in pure Rust: the machine (`eps/vm.rs`: objects in tables, an execution stack with frames and no recursion, limits for steps, memory and errors), the scanner, the operators (`eps/ops.rs`, `eps/graphics.rs`; a new operator goes in `CORE` or `GRAPHICS`) and the AI script of old AI files (`eps/ai.rs`, its own operators, run after `%%EndSetup`); `artwork::import_artwork` sends PostScript in `.eps`, `.ps`, `.ai` and `.pdf` files to it, and a CDR file gives a message.
- The exit test is `crates/emb-cli/tests/eps.rs`.
- The probes of the audit of P18 are `emb_formats::eps::probe` (`cargo test -p emb-formats -- --ignored probe_p18_eps_operators --nocapture`; the heavy programs run one for each process with `EPS_PROBE_CASE`, as a program that is not stopped takes all the memory) and `crates/emb-cli/tests/p18_probe.rs` (stitch files, outlines, Ink/Stitch files and fonts); a new operator that paints or copies paths counts them for the memory limit.
- Limits of the readers (ADR 0251): a damaged file must not stop the program. Depth, count and size have a constant in each reader (`MAX_…`), and what is over it is left out with a line in the import report (`import_artwork`). The steps of a trim of a stitch file are found in one pass (`common::interpolate_trims`). A new reader gets a test with a damaged file; for a loop, the test has a time limit.
- All artwork readers leave out shapes farther than 1 km (`svg::drop_far`), so a new reader goes through `artwork::import_artwork`.
- A PDF color goes through its color space (`pdf.rs` `Space`, `Tint`: Separation, DeviceN, ICCBased, Indexed): a spot color that the reader cannot calculate is gray, and a warning gives the count.
