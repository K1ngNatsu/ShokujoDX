# The design model

This file has the notes of one area of the project. The design, its object kinds, the links between objects, the machine and the hoop, and the range of a design. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Object kinds

- Stitch types are settings of the object kinds (ADR 0022).
- Vector objects are an object kind with no stitches (ADR 0024).
- Pictures (ADR 0300, 0301) are `emb_model::fabric_picture`: `Design::backdrop` is the current backdrop and `Design::pictures` has the others (go through `backdrops`, `add_backdrop`, `clear_backdrops`); `Design::fabric_pictures` has each fabric one time, and the pieces (`FabricFit`) and the background name it by its number. A command that copies objects to another design uses `paste_objects_with` or `take_fabrics`, or the pieces lose their fabric. Set a background color with `set_background_color` (it takes the picture away); `background_before` has the colors of before the picture. A picture that the user adds goes through `emb_art::metadata::without_metadata` (ADR 0307). After an edit that adds a picture, ask `Document::is_refused` before a message that says it is there.
- Cross-stitch objects are an object kind with a cell grid and no paths (ADR 0038); rhinestone objects sew nothing and `Design::stones` places their stones with the overlap removal; the template takes its marks from the sewn marks object `Design::template_marks` (ADR 0039).

## Links

- Border traces and linked shapes keep records that make their cuts again when objects move (ADR 0025, 0026): moves go through `Design::transform_objects` or call `Design::linked_objects_moved`.
- After each edit, `Design::settle_links` (run by `Document`) makes a trace or a linked shape again when its key changed: the area of the objects that it reads (the traced objects, the objects that cut), the free objects under a trace and the sew order (`Design::trace_key`, `link_key`; a quick `watch` of ids and revisions first, ADR 0234 after the audit); a border trace can take objects of other links (made from a sketch, linked shapes), and an object is in one border trace at most (ADR 0234).
- A layer of a blend has the number of its blend (`DesignObject::blend`, ADR 0329): find the layers with `Design::blend_layers`, never by the group. Code that copies objects into a design must give them new numbers (`regroup`, `copies_of` do), and code that puts several pieces in the place of an object asks `blend::blends_of_parts`.
- `new_group_id` also looks at the records (monograms, blends, buttonholes): a record keeps its group number after its group is gone. The objects that a record keeps to put back (`trace::TraceCut::original`, `AppliqueOrigin::originals`) are shared (`Arc`): change them with `Arc::make_mut`.

## Functions at stitches

- A command that makes parts of an object gives them `function::share_functions` (`Design::replace_with` does it); one that makes one object of several calls `Design::join_functions` before it removes the others, and tells the count that went (`AppState::tell_lost_functions`). A transform goes through `DesignObject::transform`.
- The project file has version 2 only when `project::version_of` finds a setting that version 0.9.0 cannot read or would sew in another way (ADR 0281). A new setting of an object that changes the stitches goes in `new_settings.rs`, in the table of ADR 0281 and in `crates/emb-cli/tests/file_version.rs`.

## Machines, hoops and needles

- Machine coordinates come from `Design::output_transform` only (the design rotation and the hoop angle, ADR 0032).
- Hoop width is left to right on the machine and the top of the canvas is the back of the machine; a turned hooping uses `hooping::TURN_DEG` (ADR 0034).
- The angle of a hooping comes from the hoop: `Hooping::angle_deg(&hoop)` is the angle of the frame (`TURN_DEG` or 0) and 180° more in a position with `HoopPosition::half_turn` (ADR 0331). `x_mm` and `y_mm` are of the frame and do not turn. The test `a_turning_hoop_puts_each_point_back_at_its_place` puts the machine files back on the fabric: use it for each change of the angles.
- The cut of an object between hoopings is in `hooping_cut.rs` (ADR 0332): steps along the object, each with a hooping, and the cheapest way through them. A new object kind that sews needs its cut there or in `Design::hoopings`. `crates/emb-cli/tests/hooping_cut.rs` sews the parts together and compares them with the whole object; its ignored test writes pictures of the joins with the 3D look (`EMB_CUT_PICTURES=<folder>`): look at them after a change. `hooping_order.rs` keeps the sew order over the hoopings (cells of 0.5 mm; an object goes to an earlier or a later hooping, or it is cut). All that writes the machine files of a design takes them from `Design::hoopings_of` (in the program `AppState::file_views`, in the command line `emb_cli::hooping_files`), also for a layout with one hooping (ADR 0331).
- Turn Hoop turns the design with the hoop (`Design::turn_hoop(angle, true)`, `Settings::hoop_turns_design`, ADR 0243): the machine file does not change. Auto hoop, turned hoopings and hoop positions set `hoop.angle_deg` directly (the hoop turns alone). A test of a design on a slant sets `hoop_turns_design` off.
- Needles of multi-needle machines (ADR 0063): `emb_model::needles::assign` gives each color block a needle; pins are `Design::needles`, the threads on each machine are `Settings::needles`; TBF and U01 write the needles and a stop at each thread change; the window is `needles.rs`.
- The file settings of each machine, also of a user's machine, are `Settings::machine_files` (by the id of the machine), never in `machines.toml` (ADR 0333). `my_machines::use_machine_files` puts them, and the number of needles of the user, in `AppState::machines`; a change makes all plans again (`Document::refresh_states`).
- The borer (ADR 0334) is a color that is no thread: `Thread::borer`, made by `Design::make_borer`. Code that looks for a thread by its color, merges threads or counts thread leaves it out (`!t.borer`). `needles::plan_for` gives its blocks the needle bar of `FileSettings::borer_needle`, and no other thread goes there. A cut keeps its place in the color order (`Design::is_borer`): `group_by_color` groups only between the cuts, and `teamnames::layout_design` keeps the order in each copy. `crates/emb-cli/tests/p33b_together.rs` tests the borer and the file settings with lettering in more threads, objects inside others and name lists.
- The machine library is `data/machines.toml` (each value with its source, UNVERIFIED where no maker page confirms it) with generic profiles per format; the user's machines are `my_machines.rs` (`machines.toml` next to the settings, Export and Import; ADR 0099).
- The second part of the library (ADR 0236): the fields of multi-needle models are wide (Brother gives width x height, Baby Lock and Tajima name the sides; a test checks it), and a profile has at most 15 needles (the codes of U01), so Melco and ZSK wait.
- The owner's industrial machine is the Tajima TMEX-C1201 (`tajima_tmex_c1201`, 12 needles, DST; 2026-12-16). Tajima has no page for it, so its values are from listings of dealers; its field (`field_450x360`) uses the smaller of the two widths that they give, and is UNVERIFIED until the owner reads it on the machine.
- The Machine list is `machine_list::list` (ADR 0239): a search field, Your machines first (the Generic machine, `Settings::machine`, the machine of the design, `Settings::recent_machines` and the user's machines), then a section for each brand; the tooltip of a machine is `machine_list::details`; the first start asks for the brand, then the model; a new place that changes the user's machine calls `machine_list::remember`.
- A new machine in the Machine list takes a hoop of the machine when the hoop of the design does not go on it (`AppState::hoop_for_machine`, one undo step with the machine).

## Range of a design

- A design stays in the range of a project file (ADR 0139): `Document::edit`, `edit_merged` and `try_edit` do not make a change that puts the hoop center, an object or the product more than 1 km from the origin (`project::MAX_COORD_MM`) or gives it a number that is not a real number.
- The design of before comes back, the history gets no step, and `Document::take_refused` gives the reason (the app shows it: `AppState::show_refused_change`).
- `project::save` does not write a design that the loader refuses (`project::checked_string`, `ModelError::CannotKeep`), a script that makes one gets an error, and `emb_formats::read_machine` refuses a file with a stitch that far.
- A new part of a design with coordinates needs its check in `project::out_of_range`; a test that needs a design out of range changes a `Design`, not a `Document`.
- The topping of a sew-out is `Fabric::topping_for` (not the field).
- Also the lines and points that are not in an object: the start and end, the guides, the marks, the kept objects of the records, and the numbers of the product (`lines_in_range`, `points_in_range`, `product_out_of_range`).
