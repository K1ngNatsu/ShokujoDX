# Sketch mode and the sketch engine

This file has the notes of one area of the project. Sketch mode (P14) and its engine crate. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Sketch engine

- The sketch model and the solver are the engine crate `emb-sketch` (ADR 0068): a new constraint needs a `Constraint` variant, its check in `Sketch::check` and its equations in `equations.rs`; a change of a sketch solves with `Sketch::solve_change` (a change that does not solve, makes a curve a point or only turns the shape over is refused and changes nothing; the `Refusal` names the constraints: ADR 0225 to 0227; `edit_sketch` and `try_edit_sketch` use it), a drag with `Sketch::drag` or `drag_points` (in steps; it stops at the edge of its reach and does not jump to another solution, ADR 0229; it keeps the far parts first, `drag::keep_levels`, ADR 0230), the edge of a circle with `Sketch::drag_radius`, and `analyze` gives the free motions and the bad constraints (a short step away from a turning point, ADR 0228).
- The solve of a group makes the pattern of its matrices one time (`solve::Pattern`, `linalg::Envelope`), and the search for the conflict set runs its solves on threads with the same result (ADR 0235); a change of the solver that must not change the numbers keeps the hash of `probe_sketch_bits`.
- The robustness plan is `docs/design/sketch-robustness-plan.md`; its fuzz test is `tests_fuzz.rs` and its probe `probe_sketch_robustness` (ignored, release, `SKETCH_FUZZ_SEEDS`; ADR 0224); ports from SolidCraft (MIT OR Apache-2.0) are in the part "Ported code" of `data/licenses/THIRD-PARTY.txt` (`PORTED` in `tools/third-party-licenses.py`).
- The sketch features of the reference CAD program (a leading parametric CAD program, the owner's choice) and their state are the table in `docs/design/p14-plan.md`; update it when one lands.

## Sketch objects and sketch mode

- Sketch objects (ADR 0069) are `ObjectKind::Sketch` (`emb_model::sketch::SketchObject`: the sketch in its own coordinates and a placement; change it with `SketchObject::edit`, which makes the paths again).
- Sketch mode is `AppState::sketch` (`emb-app/src/sketch/`, a folder module as the ribbon: `mod.rs` has the types of the mode, the other files see each other through `use super::*`, and an item that more than one file uses is `pub(super)`); change the open sketch with `AppState::edit_sketch` (one undo step; a drag merges); the Sketch tab (`RibbonTab::Sketch`) shows only in sketch mode.
- A new sketch has a fixed origin (`Sketch::origin`, `Sketch::with_origin`; `Sketch::is_empty` does not count it); a sketch and its made objects move together and do not scale outside sketch mode (`Design::sketch_family`, `scales_sketch`, `Transform::is_rigid`); Break Apart frees made objects; the drop-downs of the Sketch tab are `widgets::split_large` in `Custom` items (ADR 0097).

## Edits and patterns

- Drawing help and edits (ADR 0070): `emb_sketch::infer` (snaps and hints while drawing) and `emb_sketch::edit` (trim, extend, split, fillet, chamfer, offset, mirror, patterns, relax; each edit adds the constraints that keep it true); a refused edit goes through `AppState::try_edit_sketch` (no undo step), and a new refusal text goes in `edit::MESSAGES`.
- Patterns keep their copies (ADR 0231): `Sketch::add_pattern` ties each copied point with `Constraint::Rotated` or `Shifted` and keeps a record in `Sketch::patterns` (`edit_pattern`, `remove_pattern`; a tie stays only on a point of a copy of a record, `tidy_patterns`); a new edit that changes curves in place goes through `Sketch::with_patterns` (a copy refuses it, a source takes its copies along), and a transform of tied points changes the ties (`transform_ties`); the window with its preview is `emb-app/src/sketch/pattern.rs`.
- A fillet or a chamfer changes the length of a line to a distance with the same id (`Sketch::fillet`), so its expression, its label and a driven dimension stay. A scale changes the expressions too (`scale_dimension_expr`). An edit of a curve that ends at the origin gives it an end of its own; the origin does not move.
- Remove constraints with `remove_constraint` (it also takes the expression and the pattern record), not with `constraints.retain`.
- Automatic Dimensions tests each candidate against one row basis (`solve::RankTest`), not with a full analysis for each.

## Keys and boxes

- The keys of the sketch commands work only in sketch mode (`emb-app/src/sketch/keys.rs`, `Settings::sketch_keys`, ADR 0232): a new command of the Sketch tab needs an id in `keys::KEYED` (a test checks it).
- A box dragged to the left is a crossing box in sketch mode too (`manipulate::is_crossing`, `draw_marquee`, `segment_touches_box`; ADR 0233).
- Sketch mode takes its keys in `sketch::handle_keys` before the keys of the program (ADR 0071); a length that the user types goes through `workspace::parse_length` (units, fractions and `+ - * /`).

## Dimensions and transforms

- Driven dimensions (`SketchConstraint::driven`) are not equations; `Sketch::add_dimension` makes a dimension driven when the sketch sets the size already; label places are `Sketch::label_at` (ADR 0072).
- Move, copy, rotate and scale of sketch parts are `Sketch::transform_parts`; a dimension from a point to a centerline is a diameter (the stored value); relax mode makes the dimensions driven during a drag (ADR 0073).
- Tangent circles, slot kinds, chamfer kinds, stretch, center points and `Sketch::auto_dimension` are ADR 0074; the constraint commands of the Sketch tab are a grid of icons (`ribbon::constraint_icons`) so the tab fits.

## Regions and links

- The regions of a sketch are `Sketch::regions` (faces of the plane graph of its curves, ADR 0075); embroidery from them is `emb_model::sketch::region_objects` and `curve_objects`; the corpus design `sketch-badge` checks the whole way.
- Made objects keep a link (`Design::sketch_links`, ADR 0076): make them with `Design::make_from_sketch`, and call `Design::refresh_sketch_links` in the same edit as a change of the sketch (`edit_sketch` and `try_edit_sketch` do); a region is found again by its `RegionKey`.

## Parameters, splines and import

- Parameters and expressions are `emb_sketch::params` and `emb_sketch::expr` (ADR 0078): change a parameter with `Sketch::set_parameter` (it applies the expressions; solve after it), and a template asks for the parameters of its sketches (`template::parameters`).
- Spline pieces are `Geometry::Bezier` (the handles are sketch points) and `Shape::Cubic`; a new match on `Geometry` or `Shape` needs them; drawings become sketches through `emb_sketch::import` (ADR 0079).
- A DXF import says which entities it does not read (`import::dxf_left_out`: splines, ellipses, blocks, texts).
