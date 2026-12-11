# ADR 0193: Picture tools for logos with a clear background

Date: 2026-12-10 · Status: Accepted (the owner's report of 2026-12-10:
a test of the picture tools with two logos of an artist).

## Context

The owner tested the picture tools with two logos: a black logo on a
clear background (letters, a script word, a circle and a band of
checks) and a round badge (two yellow-green rings, a dark green band
with white letters, a scene). Both are PNG files with an alpha channel,
and the color under the clear pixels is black. The reports:

1. **Click to Stitch** did not take the area under the pointer, and a
   fill click went wrong.
2. **Picture to Design:** the Colors field did not take 1. The black logo
   did not convert. The badge lost its inner ring.
3. **Trace Picture** gave a few thin lines, not the outline of the art.

The causes:

- **The edge color.** `autotrace::background` (Trace Picture) and
  `background::remove_edges` (Remove the edge color) took the most
  common opaque color at the edge of the picture as the background, and
  did not count the clear pixels. The art of the black logo touches the
  edge, so its black was the background and all of it was left out. The
  outer ring of the badge touches the four edges, so the yellow-green of
  both rings was the background.
- **The cut-out.** Cut out subject (`cutout`, ADR 0031) gave a clear
  cell the color black (the mean of no pixels). The smoothness term
  joins similar neighbors, so the black art was tied to the clear
  background and was all removed. The art outside the box (the parts
  that touch the edge) was the only sample of the background color, so
  the yellow-green of the outer ring was the background, and the inner
  ring of the same color went with it.
- **Edge shades.** A logo has more than 32 colors because of the shades
  at its soft edges, so Trace and Click reduced it to the four colors of
  Prepare colors. Three of them were dark grays along the edges of the
  black art: thin areas of their own.
- **The design rotation.** The canvas draws the backdrop in design
  coordinates and turns it with the design, as the objects. Click to
  Stitch, the crop, Trace Picture and the wizard turned their points by
  the design rotation again. A design that Auto Hoop turned 90° (a wide
  logo in a tall hoop) picked and placed the wrong part of the picture.
- **The snap.** The click point of Click to Stitch went through the
  snap of the drawing tools (grid, guides, objects), so it could move to
  another area of the picture.
- **One color.** The Colors field had the range 2 to 16, and the color
  reduction made at least 2 colors.
- **One thread for two colors.** After these fixes, the wizard kept the
  orange sky and the brown hills of the badge as two colors, but the
  design sewed them in one thread: each color took the nearest thread of
  the chart, and one brown thread of the Brother chart (64 threads) is
  the nearest to both.

## Decision

- **A clear edge has no background color.** If half of the edge of the
  picture or more is clear, the picture has no background color:
  `autotrace::background` gives `None`, and `background::remove_edges`
  removes nothing (`background::edges_are_clear`; the wizard tells the
  user why).
- **A clear pixel has no color in the cut-out.** A clear cell is in no
  color model and has no smoothness link to its neighbors. If half of
  the cells at the edge of the work picture or more are clear (the
  background is clear already), the opaque cells outside the box are not
  samples of the background. With no remove mark, the subject is then
  the opaque pixels in the box (`cutout::clear_cut`); remove marks give
  the background its colors.
- **Main colors of flat art.** `reduce::main_colors` finds the colors of
  a logo: the colors whose inner pixels (three or four neighbors of a
  similar color) are at least `MAIN_SHARE` of the picture, each at least
  `MAIN_APART` (ΔE 12) from the colors before it. The band of edge
  shades has no inner pixels; a line two pixels wide has. A picture is
  flat art if `FLAT_SHARE` of its pixels or more are near a main color
  (a photo is not). `reduce::reduce_flat` reduces a logo to its main
  colors (k-means from them), so each shade goes to the nearest main
  color. Trace Picture and Click to Stitch use it for a picture with
  more than 32 colors; a photo keeps the reduction of Prepare colors.
- **The wizard starts with the main colors.** Until the user sets the
  number of colors, it is the number of main colors of the picture as it
  is (`Work::auto_colors`), after each change of the background. A photo
  keeps 4. The number can be 1 (also in Prepare colors).
- **No design rotation in the picture tools.** The backdrop and the
  objects are both in design coordinates; the pixel of a design point is
  `(p - origin) × pixels / width` (`AppState::to_backdrop_px`,
  `backdrop_to_design`, `Work::content_to_mm`).
- **Click to Stitch does not snap.** It takes the point under the
  pointer (`map.to_design`).
- **Two colors, two threads.** In `reduce::match_threads`, two colors
  `MAIN_APART` or more apart do not share a thread; two shades of one
  color can. The colors get their threads one by one: next is the color
  that loses the most if it does not get its nearest free thread now
  (from that thread to its second nearest free thread). On the Brother
  chart, the brown hills keep the brown thread (their second thread is
  a light khaki, ΔE 33), and the orange sky takes a reddish brown
  (ΔE 22). With "the most common color first", the hills were khaki,
  lighter than the sky. The Colors step of the wizard shows these
  threads, and Finish gives them to the areas (photos and cross stitch
  keep the nearest thread for each color). Prepare colors and Threads
  from picture use the same match.

## Consequences

- The probes of the two logos (not in the repository): all three wizard
  flows (no background step, Remove the edge color, a box round the
  logo) make a design of each logo, with both rings of the badge. Trace
  Picture makes 60 shapes in 1 color of the black logo and 158 shapes in
  5 colors of the badge, along the edges of the art.
- The tests use synthetic logos with a clear background, black under the
  clear and soft edges (`emb_art::test_pictures`,
  `emb-app` `test_util::logos`).
- The picture bench (`bench__picture_bench.snap`) does not change: it
  sets its number of colors and does not use the cut-out of a clear
  picture.
