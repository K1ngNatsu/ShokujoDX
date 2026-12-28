# The stitch engine

This file has the notes of one area of the project. The stitch plan: stitches, travel, trims, satin columns, fills, special stitch kinds and the sew order. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Stitches

- Fill and satin stitches depend on the needle position (ADR 0007).

## Plans, trims and locks

- The settings of the machine files (ADR 0333) are `PlanOptions::file`: `Builder::start_sequence` runs one time, at the first needle position, and `end_sequence` before the End record; `no_trims` has effect only in `Builder::trims`, so new code asks `trims()` and does not push a Trim record by itself.
- The maps of the travel measure keep only the blocks of cells with travel (`shown_travel::CellMap`); the plan, the check of stitch objects and the CLI take the trim distance of a design with `PlanOptions::for_design`; the plan and the fix of machine files make lock stitches with `emb_stitch::lock_points`; a band is `SatinParams::active_band`.
- A stitch object larger than `emb_stitch::MAX_OBJECT_MM` (with its pull compensation and appliqué distances) is refused.

## Travel

- Hidden travel (ADR 0082) is `TrimMode::Hidden` (a new match on `TrimMode` needs it): the plan's grid of covered cells is `emb_stitch::hidden`, and the objects of `smart::digitize` get `smart::functions()` (wizard, bench, corpus).
- The span of an object starts at `Builder::run_at`: after the lock stitches, the trim, the jump and the speed record before it, and not after a jump between its stitches (a satin with auto jump).
- Travel inside a tatami fill goes along its top rows where it can (`Sewer::rows`, `Travel::edge_path_rows`, the lanes between sections; ADR 0166).
- Travel that shows (Milestone 1, ADR 0167): the plan marks its travel stitches (`Run::travel` for the segments of a run, set by `Sewer::go_to` and for the runs of fixed letters; `StitchPlan::travel` for the records, with the short travel stitch, `RunLink::Travel` and hidden travel), so a new place that makes travel marks it; `emb_stitch::shown_travel` measures what no later stitch covers (the top stitch under it and the turns of the needle path decide); Design info warns, View > Check > Travel That Shows draws it, and `crates/emb-cli/tests/travel_shows.rs` keeps the numbers of the corpus (accept with `INSTA_UPDATE=always cargo test -p emb-cli --test travel_shows` and a note).
- The faults that it found (ADR 0168): `Travel::visible` also splits a line where it touches an edge (a line through a corner of the outline is not inside), a travel run of a fixed letter is `Run::fixed`, only fills with tatami rows (`row_split`) set `Sewer::rows`, and circular and guided fills call `Sewer::track_sewn` (travel round the sewn rows with `OVER_SEWN_COST`, else a new needle path when more than `MAX_OVER_SEWN_MM` would lie on them).
- Where a fixed letter joins two parts with no trim, the travel goes along the end edge and the start edge (`object::along_edges`), and only the turns of the object under a travel stitch hide it at the edge of an area (ADR 0178).
- A color order for hidden travel was tried and not adopted (ADR 0208, the branch `trial/travel-order`): the colors sew in the palette order.
- The travel between the sections of a tatami fill goes round its sewn rows where the way along the rows crosses them for more than `KEEP_OVER_SEWN_MM` (`Sewer::track_sewn` for the top rows, `Travel::edge_path_rows_sewn`; ADR 0210).
- Pull compensation puts the ends of a row outside the shape, and nothing in the shape can be seen from there: travel starts from the end of the row on the outline (`Sewer::end_row`, `go_to_row`, `step_to_row`), so a fill with pull compensation has no more trims than one without it (the review of 2026-12-21).
- The florentine fill marks its travel in the curved rows too (`Sewer::mark_travel`), so the measure of travel that shows and Quicker to Sew see it.
- `Travel::search` looks in a growing area round the two ends (`search_near`) before it looks in the full shape: the path is the same, and a short travel in a large fill does not read all its cells.

## Connectors

- Lock stitches and ways between objects (P25 Milestone 6, ADR 0262): `Functions::ties` (`Ties`) says when (`TieWhen`), how many and how long; `plan::ties_at` makes the points, and the standard is `lock_points`, which the fix of machine files uses too. The tie-off at a way has the settings of the object that ends, the tie-in those of the object that starts, and only between objects (`Builder::between`), not between the runs of one object. `TrimMode::Run` and `TrimMode::Jump` never trim. `Design::travel_stitch_mm` goes to `PlanOptions::travel_mm` in `PlanOptions::for_design`; with it, a travel stitch over a short gap divides too.

## Functions at stitches

- Functions at a stitch (ADR 0280, P26): `DesignObject::stitch_functions`; the plan puts each at the nearest needle point (`plan::place_functions`), and `StitchPlan::functions` has its record. `emb_stitch::function_place` makes the place of a record. A new kind is a `FunctionKind`: give it its steps in `Builder::act`, decide `StitchFunction::is_needed`, and add its name in `stitch_functions::name`.
- An object can sew with more than one thread: count colors by the `ColorChange` records and `StitchDesign::threads`, never by `DesignObject::thread` alone (`DesignObject::threads` for the list).
- `Run::under` marks the underlay points of a run (`Sewer::mark_under`), so that a function in the underlay stays there; `Run::thread` gives one run its own thread.

- Objects inside objects (ADR 0284, P26): `FunctionKind::Object` in the host, `Design::inserted` (guest to host; circles and damaged lists fall out), `Design::insert_into` and `free_inserted`. The router of the plan (`plan::Router::own_steps`) sews the host in parts, so an object can have more than one `ObjectSpan`: take all of them (`find` gives the first part only). `Design::sewn_color_blocks` leaves the inserted objects out.

- A command that copies objects calls `Design::settle_copies` (or `paste_objects`), one that replaces an object with others calls `Design::replace_with` or `Design::replace_inserted`, and one that makes one object of some calls `Design::join_functions` and tells of the color changes that went (`Design::color_functions` before and after). A command that brings objects together in the sew order asks `Design::together` (`keep_order.rs`), so that what lies over and under other objects stays (ADR 0285).

- The needle out locks the thread where it goes out and where it comes in (`plan.rs`: `lock_in`, `tied`), and stops at one place are one `Stop` record with one `PlanStop` for each note. `crates/emb-cli/tests/p26_files.rs` reads the functions back from each machine format.

- The order of the colors with objects in objects: a host goes through the commands with all that sews in it (`Design::sew_units`), and `Design::sew_threads_with` gives the threads of the host and its guests as the plan sews them. Merge Colors, Group by Color, Quicker to Sew, the shortest order and the cap order use them; never compare `o.thread` for a color decision.
- Branched objects (ADR 0285, P26): `emb_model::branch` (`Design::branch_objects`) makes a tree of lines, columns and fills with `insert_into`; `plan::add_walk` puts the way to the first stitch of an object inside another one under its stitches (`StitchCache::walk`), and `SatinGeometry::split_at` and `seam_at` cut a column, or move the start of a ring, where it joins. `emb_app::branching` has the window.

## Runs

- A center line with more than one middle line is a `RunPass::Branch` run whose middle lines meet at the joints (`click::joined_ends`); the network walk (`emb_stitch::network`) uses a stack, not recursion, sews a bean stitch on the first pass of each line, and Branching is an Euler path (the shortest ways between pairs of odd nodes sewn two times; ADR 0213).
- Shorter stitches on curves (P25 Milestone 1, ADR 0257): `RunningParams::curve_gap_mm` goes through `running::curve_points` (even parts of the integral of 1/length, so both directions give the same points); a line with a gap has its own flatten tolerance (`running::flatten_tol`). `RunningParams::sculpt` is the pattern of a sculpture run: `running::sculpt_points` gives the points and how many times each stitch sews, `object::Run::times` carries the counts through `plan::route`, and `running::sew_times` repeats the stitches at the end. Without these settings the points are those of v0.9.0 to the bit.

## Underlay

- Own layers and underlay for each section (P25 Milestone 2, ADR 0258): `Underlay::Custom` has at most `UnderlayLayer::MAX_LAYERS` layers that sew; `stitch_mm` 0 is the standard length. `object::FillUnderlay` sews the layers of a fill under the whole shape or, through `fill::BeforeSection`, under each section (`fill::section_shape`). A layer past the edge has its own `Travel` (`Sewer::enter` changes the area and starts the way from the edge). The angle of a layer is relative to the rows of the fill (`emb_model::edit` keeps it when the fill turns). With underlay for each section, the rows start at the corner from which they end nearest to the next section, so the way on is not along the edge on top of them. The fields of the app are `stitch_control::layers_fields`; they start with `object::main_underlay_layers`.

## Satin columns

- Where the stitches run almost along a column (a side bent toward them), the pairs that they do not need go (`satin::thin_across`, for the top stitches through `effects::spaced_pairs` and for the zigzag underlay; not in `Column::pairs`, which is a measure), and a stitch is short when its needle point is near the line of the pair two before it (ADR 0180); where a stitch is 25° or less from a side, the pair that stays is the pair nearer to one step from the last, with a carry of what the pairs before went past it, so they are one step apart on average (ADR 0181).
- Density and repeats (P25 Milestone 4, ADR 0260): `SatinParams::spacing_table` replaces the formula of `effects::auto_spacing_factor` (`effects::table_factor`), `thread_percent` is a factor of the spacing of satin and raised satin (`column::thread_spacing`), `repeats` sews the top stitches again (`running::bean` in `satin::satin_with`, after the splits and the omitted last stitch), and `short_distance_mm` and `short_percent` are the limits of the short stitches (0: the standard).
- Corner limits (P25 Milestone 5, ADR 0261): `LineBorder::limits` (`CornerLimits`) has the angle of a corner, the longest mitre and the overlap of a lap; `LineBorder::geometry` is the one place that makes the rails of a border. Rails made with a mitre that is not the standard (`SatinGeometry::cut_corners`) spread the inside ends of the stitches at the flat of the corner, else the outside is open there.
- Satin lean and bands (Milestone 4, ADR 0171): `SatinParams::lean_deg` leans only the top stitches (`satin::Column::leaned`); a column of bands is a group of satins with the same rails, each with `SatinParams::band` (`ColumnBand`; rails from `SatinGeometry::band`, settings from `SatinParams::banded`: the first band sews the underlay, pull only out at the sides); the window is `column_bands.rs`, and a new place that writes or sews satin columns must take the band (the Ink/Stitch writer does).
- A closed line with a width (the borders of Border Trace and of Offsets, a closed line with a column outline) sews with rails that are the edges of its area moved out and in (`SatinGeometry::from_closed_centerline`: round joins, a mitre only at a corner whose sides are longer than its reach; a rung along the bisector of each corner, rungs at even steps of the outside rail to the nearest point but not along the turn before a corner (`LineBorder::corner_turn` times the extra length of the outside rail, the slider Corner turn, `DEFAULT_TURN` 1.5), the longest chain of them; a line with a part narrower than the width, where the rails do not go side by side, `object::fans`, sews with `from_centerline`; ADR 0192). The rung of a corner reaches as far as the bisector between the rails at a sharp point (`corner_reach`: 3.2 mm round a point of 26.6° of a 1 mm border), and a line that starts at a corner has its rails start across it on its bisector, with a turn before it as at the other corners (ADR 0247: else both refused the band); `from_centerline` stays for open lines, cap and lap corners, and a band that is not one ring.

## Fill types

- The rows of a fill (P25 Milestone 3, ADR 0259): `RowSplit::offsets`, `random`, `ends`, `pull_b_mm` and `pull_percent` come from `object::row_split`; `fill::row_ends` gives the ends of a row with its pull compensation, and `fill::slant` takes one needle point out of each turn. A new setting of the rows goes in `RowSplit`, so that the other callers of `sew_tatami` stay as they are.
- The parts of a satin fill (P25 Milestone 5, ADR 0261): `textures::Section::on` has the lines of the overlap, and `sew_sections` puts them on only where the section next to it is not sewn yet, so an overlap is always under. The travel between the parts of all fills of columns (each column type, and the flexi split) has three ways: the way of before, and two that go round the sewn parts (`Ways::Middle`, `Ways::Edge`, with `Sewer::track_sewn_joined`). The way of before stays, unless another one has no more trims (`Sewer::no_more_trims`) and shows at least 0.5 mm less travel (`Sewer::shown_mm`, with the hand stitch, the same measure as design info). `Travel::limit_work` limits the searches by a count, not by the time. A fill with own settings of its parts starts again where there is no way round (`FillParams::has_part_settings`, `Sewer::track_sewn`). `FillParams::travel_margin_mm` goes to `Travel::with_margin`; where there is no way with it, or the way lies on sewn rows, the standard margin counts. The band at the edge where travel does not count as "on sewn rows" follows an own margin (`Travel::edge_band`). 0 and 0.3 mm are the same (`FillParams::own_travel_margin`).
- The fill types of P11 Milestone 4 (ADR 0047): a tartan or a gradient of several colors is a group of fills with the same shape, each with `FillPattern::Tartan` or `Gradient` and the number of its color, and each sews only its rows (`emb_stitch::fill::RowKeep`); `emb_model::tartan::tartan_layers` and `gradient_layers` make the settings, and the app window is `color_fills.rs`.
- Meander, circular, guided and ripple are in `emb_stitch::meander`, `rings` and `ripple`.

## Lace, quilting, puff and cutwork

- Free-standing lace (ADR 0048): a design is lace if its fabric has the underlay weight `lace` (`Fabric::is_lace`) or it has a `FillPattern::Mesh`; the loose-part check is `emb_stitch::lace::loose_parts`; the lace templates are `emb_model::lace::TEMPLATES`.
- Design info allows `info::DENSE_BY_DESIGN` more layers of build-up in lace and at puff objects (`info::build_up_limit`, ADR 0178).
- Quilting (ADR 0049) is `emb_model::quilt` (echo, background, block lines) and the app window `quilting.rs`; quilt blocks are lines, so P7 cuts them with no overlap and the joins align.
- Puff (ADR 0050) is `SatinParams::puff` (`emb_stitch::is_puff`); the plan puts the foam stop before the first puff object in a row; cap order is `emb_stitch::order::cap_order`, and cap frames have `HoopPreset::cap`.
- Cutwork (ADR 0051) is `emb_model::cutwork` (`RunningParams::cut`: no locks, a trim between parts; one object and color for each needle).

## Sew order and colors

- Quicker to Sew (Milestone 2, ADR 0169): `Design::trim_gap_mm` is the trim distance of a design (`build_plan_until` uses it in place of `PlanOptions::trim_mm`; checked in `project::out_of_range`); `emb_model::quicker::apply` (merge similar threads, remove small objects not in groups or records, `optimize_color_changes`, the trim distance) is the engine of the window `quicker.rs` (Arrange > Sew Order), which works as Clean Up (one merged edit from the design at the open; OK, Cancel).
- Merge Colors (`Design::optimize_color_changes`) compares the covers of objects whose stitch boxes meet (`sequence::Cover`, `sew_box`): each part reaches out by its stitches (`out_of_shape`: a new kind or a setting that sews out of its paths needs its reach there) and half of `NEAR_MM`; a ripple and a cut line overlap all that their box meets.
- The Sequence panel shows `Design::mergeable_color_changes` (`AppState::mergeable`, by the state of the design; more than `sequence_panel::MERGE_INLINE` objects count on a thread, `AppState::mergeable_job`).
