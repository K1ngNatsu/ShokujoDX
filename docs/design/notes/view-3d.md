# The 3D view

This file has the notes of one area of the project. The 3D thread look: the bench, the surface, the light, the fabric, the tiles of the canvas, the viewer and the pictures. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Thread look

- The 3D thread look is one shading model in `emb_render::thread3d` for the canvas meshes and the pictures (ADR 0040).

## Bench

- The bench of the 3D view (ADR 0122, P18 second part, Milestone 1): the reference set is the corpus designs `view-*` (`emb_cli::view::REFERENCE`: what each shows, the place of its close picture).
- `emb-cli view-bench [--out <dir>] [--stress] [--sew]` (`emb_cli::view`) makes their pictures at three zooms and prints the time and the data of each step; the test `tests/view_bench.rs` keeps a hash of each 3D picture (accept a change with `INSTA_UPDATE=always cargo test -p emb-cli --test view_bench` and a note in the commit message; the changed pictures are in `target/tmp/view-bench`).
- `emb-cli view-compare` (`emb_render::compare`) compares two pictures or a picture and a photo (brightness in linear light).
- `ShokujoDX --view-bench[=<file>]` (`view_bench.rs`, a window of its own) measures the canvas with the renderer of the computer.
- The synthetic designs of both are `emb_render::stress`.
- A mesh of the stitches on the canvas goes through `canvas::fitted_mesh`: a frame with more than `canvas::MAX_MESH_VERTICES` vertices gets a lighter mesh, as a larger vertex buffer stops the program.
- The numbers of today are in `docs/design/p18-view-m1-report.md`.

## Light and thread kinds

- Light and thread kinds (ADR 0123): `emb-render` mixes colors in linear light with `emb_render::light` (`over`, `mix`, `to_linear`, `to_srgb`); a new place that mixes two colors uses it.
- A thread has `Thread::kind` (`ThreadKind`) and `Thread::weight` (40 by default; `thread::width_factor`, `width_mm`), also in `ThreadLook`; a `Thread` or `ThreadLook` literal gets `..Default::default()`.
- Each `emb_render::Segment` has `thread_kind` and `thread_weight` (`Segment::width_factor`); the views give a stitch the width of its weight and the 3D look the highlight of its kind (`thread3d::shine_of`).
- The kinds of the charts are `data/threads/kinds.toml` (each value with its source, `ThreadChart::kind`, `weight`); code that gives a chart thread to a thread copies the kind and the weight (`chart_look`).
- The Threads panel sets them for the current thread.
- The reference design `view-thread-kinds` shows them; its columns all sew down, because the view of today shows a satin that sews up darker (`docs/design/p18-view-m2-report.md`).

## Surface

- The surface (ADR 0124): `emb_render::strand::strands` (the stitches of a plan; `strand::lifts` gives the foam of puff objects from the spans of the plan) and `emb_render::surface`: `lay` lays the strands in sew order on a grid of 0.1 mm (a stitch is a taut thread over what is under its middle line, held at the fabric at its needle points; not on the stitch just before it; thread presses thread; foam is a floor), `Laid::surface` makes tiles of 256 pixels on all processors (each pixel depends only on the laid stitches: the same bytes on each system), and `surface::light` is the first light.
- `emb_cli::view::lay_design` lays a design; the bench writes `<design>-<zoom>-surface` pictures and the test `the_surface_has_the_heights_of_a_sew_out` reads the heights.
- A stitch higher than `surface::PILE_MM` is not lifted over the highest point under it, or the heights of a very dense design have no limit (P35).
- A change of the constants of the surface changes the snapshot `view_bench__pictures` (say why in the commit message).
- The canvas uses the surface (ADR 0126); the pictures of the program use it too (ADR 0130).

## Light on the surface

- The light on the surface (ADR 0125): `Laid::surface` makes a surface at 16 pixels for each mm or more and halves it (`Surface::half`: means over the threads and over the fabric apart; the thread direction as a vector of two times its angle, shorter where directions spread); the shadows and the diffuse light are made at the detail for `Surface::light` (`Laid::surface_in` for another light).
- `emb_render::sheen::light` (`light_values` gives the linear light before the tone curve, `Light::picture` the colors): diffuse light, the sheen of fibers `TWIST_DEG` from the thread (`sheen_of` by kind), shadows, gaps, plies, a tone curve above white.
- A new value of a pixel needs its mean in `half` (over the threads or over the fabric).
- The tests `the_zoom_levels_keep_the_light` and `the_eight_satin_angles_have_eight_brightness_values` are the exit test; measure brightness with `Light::smaller`/`compare::smaller` (linear light), not by sampling between pixels.

## Canvas on tiles

- The canvas on tiles (ADR 0126): the 3D thread look of the canvas, the split view, the views, the other design and the overview is `emb-app/src/stitch_tiles.rs` (`TileCache` in `AppState::stitch_tiles`; `tiles_of` and `paint` for a view; `TileCache::draw` with a `Scene` for a design that is not active).
- A lay thread lays each new plan (`surface::relay` from the lay before; the cells of the lay are at `floor(p / cell)`), and tile threads make the tiles with `Laid::block` (a grid of pixels for each level, `(x + 0.5) / ppm`; an apron, so a pixel is the same in each block) and `sheen::overlay`.
- A change keeps the tiles that it does not reach (`Changes`, squares of 1 mm, as far as `surface::apron_for` of the design) and makes again the part of a tile that it reaches (`set_partial`).
- A change of the ground (`AppState::ground_of`: the fabric, the topping) makes the tiles again, and the generation of a picture comes from the lay that it was made from, not from the lay that shows when it is ready.
- Quick pictures (provisional entries) show until a tile is made: a draft (`DRAFT_PX_PER_MM`) where nothing else can show, and a picture in a new light from the surfaces that the cache keeps (`SURFACE_BUDGET`, `sheen::overlay_around`); the levels under and over the screen are made when the screen is complete.
- The stitch player steps to the cursor when the tiles of the lead view (`Scene::lead`: the canvas or the kiosk, not the overview) are made, at most `HOLD_MAX`; a tile that a step forward reaches keeps its picture with the new stitches as today over it (`Entry::lags`, `TileFrame::today_from`), and `player_budget` (release, ignored) measures it.
- A finished tile of a variant that no view shows any more is not kept (`TileCache::alive`: the shown variant of each design and its `before_light`; a new kind of view of a design must be one of them), and a tile that changes reached part by part is made again all when the parts are more than `PATCH_MAX` of it (`patch_of`); `player_slider_budget` (release, ignored) measures the slider.
- The look of today shows where a tile is not there; the marks are drawn over the tiles.
- A new value that a pixel depends on needs its reach in the apron (`shadow_reach`, `GAP_RADIUS_MM`).
- `LookSettings::surface` (off: the quality Fast, View > Thread Look > Quality) is off in the tests of the app; a test of tiles turns it on and sets `TileCache::sync` (no threads).
- The exit tests: `every_corpus_design_has_all_its_tiles` and `tile_budgets` (release, ignored); `write_tile_pictures` puts the tiles of three views together; `ShokujoDX --view-bench` has a surface case.
- The tiles of a closed tab go (`drop_tiles_of_closed`); the key of the light (`light_key`) has only what changes the picture; at most `SPARE_LOOKS` (8) other looks stay. The tilt view has one job at a time.

## Fabric

- The fabric (ADR 0127): `emb_render::fabric` keeps one repeat of each fabric as a relief (`Fabric::shared(weave, size)`: height, direction and second color of each texel; nine `emb_model::Weave`s at the size of the preset, `Fabric::weave_size`) and lights it (`Fabric::shade` gives a `Shade` with zoom levels; its mean in the default light is the fabric color).
- The canvas (`viewtools::draw_fabric`, the level of `fabric::level_for`), the surface pictures (`sheen::light`), the 3D pictures (`raster::Look::fabric` is a `FabricLook`, from `AppState::fabric_look`) and the product view use it.
- The repeat of a fabric shows in patches (ADR 0350, `fabric::Patches`), so there is no grid: `Shade::at` and `Fabric::height_at` repeat after `SPAN` repeats (the canvas texture is `Shade::span` large), and a product uses `Shade::at_free`, which never repeats. A new weave with threads needs its turn in `Patches::new`.
- A new weave needs a pattern in `fabric::sample` that repeats in whole units (no math library), its `params`, and its id in `data/fabrics.toml`.
- The surface gets the fabric as a `Ground` (an argument of `Laid::block` and `surface_on`; `AppState::ground_of`, part of the variant of the tiles): the needle holes are in `Tile::open`, and on a pile with no topping (`Ground::sinks`, `Design::no_topping`) the pile hides threads in the finish of a block (`fabric::PILE_*`; `surface::apron_for` has the ground).
- The second color of a fabric is `Design::fabric_mix` (in each colorway).
- The bench has `fabric-<id>-<zoom>` pictures (`view::FABRICS`) and `view-towel` with no topping.

## What is not thread

- What is not thread (ADR 0128): a `surface::Piece` (`PieceKind`: appliqué `Fabric` with its weave, `Stone`, trapunto `Pad`, cutwork `Hole`) from `strand::pieces(design)` (output coordinates; the canvas uses `Piece::transformed`); `lay` and `relay` take the pieces.
- A new kind of piece needs its floor in `Grid::piece` (what the stitches lie on), its pixels in `Laid::tile`, its top in `Piece::top` and its light in `sheen::Lit::at`.
- A thread is round across from the floor under it.
- A cord (ADR 0326) is not a piece: it is a row of strands with `Strand::cord`, laid at the stop of its object (`strand::CordMark`), so it lies on the stitches before it. A new literal of `Strand` or `Segment` needs `cord` (`None` for thread). Pictures from segments take `strand::segments_with_cords`.
- The cut lines of cutting needles are not thread (`strand::Marks::cuts`); holes are `Tile::behind` and show `sheen::BEHIND`.
- `Ground` has `lace` (no fabric, no shadow on it) and `loft_mm` (the fabric preset `quilt`: the fabric rises from the stitches in the finish of a block).
- `Weave::Aida` and the preset `aida` are for cross stitch; `AppliqueParams::weave` is the weave of appliqué fabric.
- A picture of a fabric (ADR 0301) is `emb_render::cloth`: the canvas, the surface pictures and the sheets take its pixels there; a flat sheet shows its mean color (`Design::piece_color`).
- `Lighting::lights_off` (View > Thread Look > Lights off) is the look for glow thread; metallic thread has glints on the crests of the plies in the light step (not linear in the plies, so they go to their mean below `sheen::GLINT_FROM_PX` and the zoom levels keep the mean light).
- The reference designs `view-rhinestones`, `view-cutwork`, `view-lace`, `view-cross-stitch` and `view-quilting` show them.
- A picture (backdrop, product photo) that cannot be decoded is noted (`backdrop_bad`, `product_bad`) and not decoded again in each frame.

## Viewer

- The viewer (ADR 0129): a `Lighting` can have two lights (`Lighting::two`; code that lights a normal goes through `Lighting::lights` and `sheen::diffuse_in`, a shadow is made for each light and added by its part; `sheen::same_shadows`), and `LightPreset` gives the presets.
- `emb-app/src/viewer.rs` has the light by hand (`viewer::LIGHT_KEY`, L held and a drag; a view calls `viewer::light_drag` before its tools and `draw_light` after), the magnifier, Before and After (`AppState::before_after`, its own id in the tile cache) and Compare 3D (`SplitView::follow`).
- The tilt view is `emb_render::tilt` (`Relief`, `Camera`, `project`) and `emb-app/src/tilt.rs` (on the canvas: `TiltView::on_canvas`; a window: `TiltView::window`); it, the magnifier and the checks take the lay of the tiles (`stitch_tiles::laid_of`, `TileCache::laid_for`).
- The check views are `emb_render::check` (`CheckMap`, `check::areas`: a new fill pattern that is open by design is left out there) and `emb-app/src/checks.rs` (`Settings::show_through_limit`, `thread_height_limit_mm`).
- The product, its picture and the turntable put the surface of the stitches on the product with the 3D look (`product::stitch_surface`, `surface_onto`).
- The bench has `<design>-close-low` and `<design>-tilt` pictures; `tilt::tests::tilt_budget` (release, ignored) is the speed of the tilt view.

## The moving tilt view on the graphics card (P35)

- The graphics card draws the tilt view only while it moves (ADR 0371, `emb-app/src/tilt_card/`): `Mover` is what a view keeps on the card, `Shared` is the card of the program (`AppState::tilt_card`). `tilt.rs` decides which one draws; a picture at rest, a file, the product view and its Turntable come from the processor always.
- The card gets the `Surface` of the picture at rest. A new kind of piece, thread or fabric needs nothing there. A new channel of `Tile` that `sheen::light` reads needs a place in `draw::packed`.
- A change of `sheen::light`, of `sheen::Lit::at`, of `fabric::Shade` or of `tilt::project` needs the same change in `card.wgsl`. The test `the_card_makes_the_picture_of_the_processor` fails without it. A new number goes in `tilt::card_constants` (or `sheen::card_constants`).
- `the_change_to_the_picture_at_rest_is_small` has the limits of the jump when the view stops (`EMB_SAVE=1` writes the pairs in `out/p35-tilt`). `card_times` (ignored, release) has the times. `EMB_CARD=integrated`, `software` or `gl` takes another adapter.
- A test of the view on the screen: `tests::Screen` draws the frames as the program does, and `each_frame_is_near_the_picture_of_the_processor` compares each frame with the view with no card. What the last picture of the card shows is `TiltView::card_shows`: a new thing that changes the picture at rest goes in its key.
- Each call of the graphics library goes through `draw::guarded`: an error outside of it stops the program.
- `card.wgsl` has only what WebGL2 has. The web build has `tilt_card/none.rs`: a new function of `Mover` or `Shared` goes in both.

## Pictures from the surface

- All pictures from the surface (ADR 0130): a picture of stitches with the 3D look goes through `emb_render::picture` (`Embroidery::of_design` with the plan spans, `of_stitches`, `of_segments`; `Embroidery::picture` in blocks, `FULL_DETAIL` or `FAST_DETAIL`; `picture::design_picture` for the design picture, `sewout_gif` for the animation); `raster::picture_look` is the flat look and the look of before.
- The approval sheet and the quote show `SheetData::picture` (`SheetData::set_picture`; the app keeps it in `AppState::sheet_picture`); the worksheet keeps the lines.
- The quality is `viewtools::Quality` (`LookSettings::quality`, `set_quality`: Fast is `surface` off, Good is `Lighting::shadows` off), chosen one time at the first start of a release build (`LookSettings::choose_quality`, `startup::is_software`); a picture has the shadows at each quality (`LookSettings::picture_look`).
- The tile cache keeps at most `LAY_BUDGET` of lays.
- The help topic of the view is `docs/help/3d-view.md`.

## Sew-out look

- The 3D view shows the sew-out (ADR 0188): the round end of a thread stops at its needle point (`Laid::tile`), and `strand::marks` gives the objects that the fabric pulls a `Pull`, so `strand::strands` moves their needle points in along each line of stitches that goes back and forth with the lines next to it (`strand::pull_points`: not steps, runs or bean stitches; bands get no pull; the stitch file does not change); a new object kind that sews areas gets the pull in `marks`.
- Threads are lit with `sheen::diffuse_in` (less light of the room on the sides) and a band of highlight (`sheen::gloss_in`, the tile channel `gloss`); what is not thread keeps the light of P18 (`sheen::fabric_diffuse_in`).
- The channels `diffuse` and `gloss` hold the product with the gaps and the shadow, so a zoom level keeps the mean light; a new term of the light of a thread goes into them at the detail.
- A raised area is darker at its round sides: the slope of the mean heights in `surface::ROOM_RADIUS_MM` takes light from a thread (`ROOM_DARK`, in `Surface::finish`, ADR 0188 part 3; its radius is in `apron_for`).
- A thread bends: the taut line of a stitch gets two means of `surface::BEND_MM` and a smooth lift where it goes deeper than `surface::SINK` of its thickness (ADR 0191: a fold made a line of light).
