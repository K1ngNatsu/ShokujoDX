# ADR 0223: The pictures of the README

Date: 2026-12-14 · Status: Accepted (the owner, 2026-12-14: "Yes, all of
them", after a review of the README).

## Context

The owner said that the README "feels like it's missing something". A
review found that the README showed no picture of the program: only the
icon, then about 100 lines of features. The program is a graphical
tool, and a visitor wants to see it first. The review also found a
status in the words of the project (phase numbers), no link to the
Discussions and the issue forms, and a code signing policy whose first
line said "Free code signing provided by SignPath.io", while the files
have no signature (ADR 0062: the SignPath Foundation did not accept the
first application).

Pictures from a screen of a computer change with the screen, the fonts
and the theme of the computer, and nobody can make them again in the
same way. The social preview (`tools/make-social-preview.py`) uses no
picture from other software and no AI picture: the program sews it.

## Decision

- The program makes the pictures of the README itself: the ignored test
  `readme_pictures::write_readme_pictures` (test code of `emb-app`)
  writes them to `docs/readme`:
  - `program.png`: the program window (1600 × 900 points, the painter
    of `pictures.rs`, no screen) with a club patch in the 3D view and
    its top lettering selected;
  - `picture-to-design.png`: the Picture to Design window at its Finish
    step, with a flat logo on a clear background and a khaki fabric;
  - `close-up.png`, `lettering.png`: stitch pictures with the 3D look
    (`emb_render::picture`) on a natural cotton;
  - `product.png`: the patch on a gray T-shirt
    (`product::pictures_of_design`);
  - `sketch.png`: sketch mode with the badge sketch of the corpus;
  - `sew-out.gif`: the sew-out of the patch, 280 pixels and 20 frames
    (the animation of the program is 400 pixels and 36 frames: 3.6 MB,
    too large for a page).
- The designs of the pictures are in the test: the settings of each
  object are in the range of the program (the lettering of the patch is
  Geo Slab at 8 mm, in the size range of the font; a first try in
  Varsity at 7.5 mm showed the warning of the size range).
- The pictures are about 3.5 MB in all. Make them again for a release
  only when the program window or the look of the stitches changes, so
  the history of the repository does not get a copy for each release.
- The README shows `program.png` under the header and the other six in
  a table "A closer look". The status is in the words of a user (sewn
  and checked; done in the program, tests on fabric open; not tested
  yet), a section "Questions and feedback" links to the Discussions and
  to the four issue forms, and a folded list answers the questions that
  people ask. The code signing policy says first that the files have no
  signature; the sentence that the SignPath Foundation asks for follows
  "When the Foundation accepts the project". (Since 2026-12-24 the
  README says only that code signing is in progress, and does not name
  the Foundation: the owner.)

## Consequences

- The pictures show the program as it is, and the same command makes
  them again: `cargo test --release -p emb-app -- --ignored
  write_readme_pictures --nocapture` (about 25 s). Look at them before a
  commit.
- A picture that shows a warning or a fault of the program is a fault
  of the picture: change its design, not the program.
- The social preview banner stays the picture of the repository on
  other sites; the README keeps the icon and the name over the program
  picture (the banner repeats the name and the tagline).
- Before the next application to the SignPath Foundation, check that it
  accepts the policy with the state first
  (`docs/design/code-signing-steps.md`).

## Amendment (2026-12-14): the window in the Best look, a longer sew-out

The owner asked for the first picture with the best thread look, at a
zoom where it renders well, and for a sew-out that is slower or longer
if the file size permits it.

- `program.png` showed the stitches as lines: the tests of the program
  start with the thread look off (`AppState::show_thread_look`). The
  picture now has the thread look on, at the quality Best
  (`Quality::Best`: the surface with its shadows), no object outlines
  (View > Artwork off, `AppState::show_artwork`: the owner's choice), and
  the zoom 250 % on the top half of the patch (`PROGRAM_ZOOM`,
  `PROGRAM_CENTER`). At the zoom that fits the whole patch (159 %), the
  threads are too small to see in the README.
- `emb_render::picture::gif` writes each frame after the first as the
  box of the pixels that changed, with the other pixels in the box clear
  (disposal "keep"). A frame has its own palette of the colors that
  changed (exact if they are 255 or fewer, else NeuQuant, as the GIF
  encoder of `image`) and one more index that is clear. It uses the
  crates `gif` and `color_quant` (pure Rust; `image` used them before).
  The sew-out of the README with 20 frames went from 1,029 KB to 177 KB.
- `sew-out.gif` now has 48 frames of 120 ms (about 6 s of sewing, then
  2.5 s of the finished patch): 221 KB. The sew-out animation of the
  program (`sewout_gif`, the Output window and `emb-cli output
  --sewout-gif`) has the same frames as before and is smaller.
