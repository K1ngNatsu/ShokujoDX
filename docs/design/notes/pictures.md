# Picture tools and Picture to design

This file has the notes of one area of the project. Auto-trace, Click to Stitch and the Picture to design wizard. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Picture tools

- Auto-trace and click-to-stitch are in `emb_art` (ADR 0028); the Picture to design wizard (`emb-app/src/wizard.rs`) runs `emb_art::background`, `emb_art::cutout`, `emb_art::smart` and `emb_art::photo` (ADR 0029, 0030, 0031).

## Picture data

- Decode pictures with `emb_art::decode_fit` (the wizard: `smart::decode_work`) and the budget `resources::decode_budget()`, and get their size with `emb_art::picture_size` (the EXIF orientation applied, ADR 0052); a texture that can be large goes through `resources::load_texture`, and engine work on picture data has no recursion (ADR 0077).

## The wizard

- The wizard is a window state and a work state (`wizard::Work`, the settings and the results with quick keys); the previews after Background are made by a background job, so the step controls read results with the `ready_*` functions only.
- A job stops through the stop points of `emb_stitch::build_plan_until` and `emb_art::smart::digitize_until` and the stop flag of its work (`Work::stop`; Stop button, ADR 0081); the cut-out and the edge color run on a thread (`Wizard::start_edit`; tests call `wait_for_edit`).
- The steps that the wizard and the picture bench share are in `emb_art::smart` (`work_picture`, `detail_px`, `simplify`, `digitize`); `emb-cli bench` and the snapshot `bench__picture_bench.snap` measure the results (accept a change of it with a note, as for the golden snapshots).
- `digitize` sews small details on top (no hole), gives each fill the angle of its long axis (touching fills 30° apart) and makes small areas satins or runs (ADR 0053); the checks of the Finish step are `wizard::Check` with a `Fix`.
- Line art (thin, long, dark areas) sews last as runs or narrow satins, and any line under 1 mm is a run; Simplify has edge-preserving smoothing (`emb_art::adjust::smooth`) and colors from the thread chart (`reduce::reduce_with`; ADR 0054).

## Logos and text in pictures

- Picture tools on logos (ADR 0193): the backdrop is in design coordinates, as the objects (the canvas turns both), so the picture tools and the wizard do not apply the design rotation (`AppState::to_backdrop_px`, `backdrop_to_design`, `Work::content_to_mm`); Click to Stitch does not snap.
- A picture whose edge is half clear or more has no background color (`autotrace::background`, `background::remove_edges`, `edges_are_clear`), and the cut-out takes a clear cell as no color (`cutout::clear_cut`).
- Flat art has main colors (`reduce::main_colors`: inner pixels, ΔE `MAIN_APART`; `reduce_flat`), which Trace and Click use and the wizard starts with (`Work::auto_colors`, until the user sets the number; 1 color is allowed).
- Two colors `MAIN_APART` or more apart get two threads of the chart (`reduce::match_threads`, also at the Finish of the wizard).
- Test logos: `emb_art::test_pictures`, `test_util::logos`.
- The satins of the wizard come from the engine of Convert to Satin (`smart::columns`, `satin_columns::convert`; ADR 0194); routed columns get start points (`satin_columns::route_starts`) where they are added (wizard preview and Finish, Convert, the picture bench, the corpus), else the first column of a route can sew the other way and jump.
- Small text (ADR 0195): for flat art the wizard takes its detail and speck size from `smart::ThinParts` (`Work::auto_detail`, `Wizard::follow_detail`, until the user sets one); with Auto, lines of letters (`smart::text_lines`, `SmartSpec::text`) sew as lettering from shapes and are not line art; Lettering from Shapes also takes satin columns (one area per thread, and the selected runs in it go with them).
- Trace (ADR 0196): the tolerance of each chain is at most `WALL_SHARE` of the width of the narrower area beside it (`autotrace::run_widths`), a long run of pixel sides in one direction stays a line (`autotrace::flats`, `simplify::fit_points_with`), and a picture with four clear corners has no background color (`autotrace::background`, `background::edge_color`).
- The stitch step of the wizard traces flat art on a finer grid than the detail (`smart::with_edges`, about `smart::EDGE_MM` a pixel: the simplified picture gives the colors and areas, the picture gives the edges; ADR 0197), so a new caller of `smart::digitize` for flat art calls `with_edges` first.
- It also gives back the small holes that the picture shows (`smart::lost_holes`: labels from `SmartSpec::counters_from` on, which no choice sews); `digitize` keeps them only in letters of lines of text and in artwork, and fills the others (`smart::counters_to_fill`, ADR 0198).
- The Finish check of many trims offers to remove the areas under **Small areas under** when there are many (`wizard::area_mm2`, `SMALL_AREAS`), less detail only with no lettering, and less detail makes the specks larger with the pixels (ADR 0199).
- A letter of text (`smart::text_lines`) is at most `TEXT_WIDE_MAX` (3) times as wide as high (two letters that touch) and has strokes no wider than `SmartSpec::satin_max_mm`; a pair of letters is a word on one baseline in the color of a line of text (`TEXT_PAIR_*`, ADR 0200).
- The wizard keeps the fabric color of the design (`Work::fabric`, `Design::background`): the picture of the result is on it, and a Finish check offers to leave out a thread of almost that color (almost white with no fabric color; `Fix::LeaveOut`, ADR 0201); the Finish step has a **Fabric color** that changes `Work::fabric` (part of the keys of the result picture and of the checks), and Finish gives it to the design (ADR 0204).
- Trace makes a short staircase between two straight sides at a right angle a round corner (`autotrace::round_corner`: the sides end where the curve starts, ADR 0202).
- A line of text at a slant of up to 45° is found in turned frames (`smart::slanted_lines`), and the letters of a chain are wide enough along the line through their centers (`smart::line_direction`; hatching at a slant is not text, ADR 0203).
- Trace takes a corner that the corner finder marks out of a staircase of 2 pixels or more between two straight sides whose round corner fits (`autotrace::drop_round_corners`); a round corner is up to `ROUND_MAX_PX` (12) on a side, fits within the tolerance and `ROUND_FIT_MORE`, and a staircase with more than `ROUND_SINGLE_RUNS_MAX` runs of one side in a row is a 45° cut (ADR 0205; `round_corners_are_round_at_each_place_on_the_grid` checks 16 places on the pixel grid).
- The strokes of the letters of a line of text are on average at least `TEXT_STROKE_MIN` of their height (`smart::text_lines`; hair is not text, ADR 0209).
