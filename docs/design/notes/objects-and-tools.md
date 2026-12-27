# Object commands and drawing tools

This file has the notes of one area of the project. The commands that change objects (Convert, buttonholes, mitres, appliqué) and the drawing tools. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Editing helpers

- The editing helpers are in `emb_model::editing` and `emb-app/src/editing.rs`.

- Select by stitch type (ADR 0286, P26): `emb_model::stitch_type::StitchType`; a new `FillPattern` or `ColumnPattern` is in the list by itself, and a new line type or object kind needs its name there. `vector::center_line` makes the line along the middle of a column (To Center Line).

## Satin from shapes and Convert

- Satin from shapes (ADR 0041): fills with a column stitch type sew in sections (`emb_stitch::textures::column_sections`, spacing across the stitches); spines and lines across a guide are in `emb_geom::spine`; Convert to satin uses a column only if `sews_well` passes, else a satin fill; Convert also makes fills, satin columns and lines again as another kind from their shapes (`emb_model::vector::rebuild`, ADR 0184: a ring fill becomes a ring column; a hole that crosses its outer ring gives the even-odd areas, `region::even_odd_crossings`); direction lines are `FillParams::direction` and `SatinGeometry::with_direction`; Shortest order (Arrange > Sew order) is `emb_stitch::order`.
- One column from a shape (`vector::turning_column`) goes on to the ends of the shape (`SatinGeometry::from_outline_to_ends`; the user's turning tool keeps `from_outline`), and the points of `spine::middles` are at most half the typical width apart (ADR 0189).

## Buttonholes, mitres and appliqué

- Buttonholes (ADR 0085) are `emb_model::buttonhole` (shapes, standard sizes, `ButtonholeSpec::scaled`); each placed set has a `ButtonholeRecord` in `Design::buttonholes`, and the first object of each buttonhole is its box, from which `placement_of_box` finds its place again; the window is `buttonholes.rs`.
- Mitre corners (ADR 0086) are `emb_model::mitre` (`join`, `close`, `join_parts`): `Lettering::mitre_corners` joins the parts of each letter in the layout, `ButtonholeSpec::mitre` makes the legs and bar tacks one ring, and Join (Ctrl+J) joins columns that meet at a corner; both settings are off by default.
- Appliqué from a selection (ADR 0087) is `Design::applique_from` (`emb_model::applique_from`): the selected areas become one piece, and a selected border that covers an edge is its cover; the record `Design::applique_origins` keeps the replaced objects for `Design::back_to_original`.
- The covers of appliqué (ADR 0303) are `applique::Cover` (`AppliqueParams::cover_kind`, `set_cover_kind`): a column pattern of `cover_satin`, or `cover_edge` (`EdgeStitch`), whose stitches are in `emb_stitch::edge_stitch`. A new cover needs its arm in the 3D pictures of the corpus design `applique-steps`, in the Ink/Stitch writer and in the kit.
- Fill with Fabric and Merge Fabric Pieces (ADR 0305) are `emb_model::applique_pieces` (`enclosed_piece`, `Design::merge_applique_pieces`) and `emb-app/src/applique.rs` (`fabric_fill`, `merge_fabric_pieces`). The search for the area runs on a thread (`FabricJob`). A command that puts pieces of more than one object together takes them with `pieces_with_fabric_of`, or they lose their color.
- A line at a distance from the outline of an appliqué is `AppliquePiece::moved` (never a ring moved point by point: it turns inside out); the line to cut fabric along is `cut_rings`.
- The pattern sheet (ADR 0306) is `emb_render::pattern_sheet`: `pieces` gives the numbers, and the worksheet takes the same numbers from there (`SheetData::fabric_pieces`).

## Drawing, guides and scaling

- The point tools place each point through `AppState::draw_target` (Shift for 15° steps, else `AppState::snap_hit`, which reports a `SnapKind`); a typed length is `DrawState::typed` (`draw::take_typed` takes the text before the shortcuts), and dragged curve handles are `DrawState::tangents` for `Path::through_points_with` (ADR 0088).
- Guides have a `GuideStyle` (color, dashed, locked); construction lines and points are `Design::marks` (view coordinates, no stitches); their markers, menu, edit window, drawing and snap are `emb-app/src/guides.rs` (ADR 0089).
- Scaling keeps `Settings::scale_from` in place (the center by default; Alt: the opposite side; ADR 0091).

## Copies and arrangements

- All copies go through `Design::copies_of` (`emb_model::copies`, ADR 0313), with `with_inserted` before it. Do not clone objects by hand: the functions at a stitch, the objects that sew inside others and the links need the map of the ids.
- `copying.rs` has the drag that copies (`drag_copies` says if a drag copies now), Copy Again (`LastCopy`) and the Reference Line window.
- `arrangements.rs` has the Arrangements window (ADR 0314). `make` is the one function for the preview and the button. A window that shows a result before it makes it calls `AppState::show_preview` (`ghost.rs`) in each frame; a preview that no window asks for goes away.

- `emb_geom::parallel::beside` (ADR 0317) makes the lines beside an open or closed line. It never turns inside out; the result can be empty or have more parts. Use it for a side of a line, and `region::offset` for an area.
- `sections.rs` (ADR 0315): `ColumnSide` (a new Column C to one side; the object has only the moved middle line) and the tool Line with Sections. `DrawState::sections` has the sections that ended; the open one has the settings of now.
- The shape library (ADR 0316): the shapes are `emb_model::shape_library`, the window and the tool `shapes_window.rs`. A new shape is a row of `shapes!` and its points in `unit`; the test there checks it. Draw it ourselves. The id is in the settings file, so it stays.

## Drawing aids and clean-up

- Smart Fill and Trim Segment are `emb_geom::linework` (app `drawing_aids.rs`), Smart Drawing is `emb_geom::recognize`; Envelope for objects uses `Envelope::warp_kind`; Copy Properties is `Pick::PropertiesFrom`; Break at Node is `NodePath::break_at` (ADR 0092).
- Close Gaps is `emb_geom::gaps` (app `gaps.rs`) and Clean Up is `emb_geom::cleanup` (app `cleanup.rs`).
