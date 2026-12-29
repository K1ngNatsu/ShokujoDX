# Fonts and the stroke finder

This file has the notes of one area of the project. Embroidery fonts: the converter, the stroke finder, the split, the routes, the quality score, the packages and the benches. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Bundled fonts

- A new bundled embroidery font goes in `tools/make-embroidery-fonts.py` (which makes all of them with `emb-cli font`) and in `emb_letter::bundled::EMBROIDERY` (compressed by `emb-letter/build.rs`), with its OFL text; a font with a Reserved Font Name gets a new name; its quality score decides if it is in the program or in a font package (ADR 0115).
- After a change of the stroke finder or of the score: make all fonts and packages again, and look at the scores (`emb-cli font-quality <font> --source <ttf>`).
- The corpus designs `embroidery-fonts` to `-7` and `-9` to `-13` show the fonts of the program with columns by their place in `bundled::EMBROIDERY` (`-9` the three fonts that came back after the audit of P21, `-10` to `-13` the forty fonts of the packages that came in on 2026-12-07, ADR 0185), and `-8` the fill fonts: add a new font with columns before the fill fonts (`bundled::P17_EMBROIDERY`) and a new fill font at the end.
- A converted font in the fonts folder of the user with the name of a font that came from a package into the program (`bundled::was_in_package`) is an older copy and does not replace it.

## Quality score, packages and fill fonts

- The score of a letter has the needle faults (`quality::needle_faults`: spikes and crossing pairs; ADR 0150, `emb-letter` uses `emb-stitch`).
- Quality score and font packages (ADR 0115): `emb_letter::quality` gives an embroidery font a score from 0 to 100 (shape covered, columns too narrow at the smallest size, stitches too long at the largest size; the letters and the digits).
- The converter makes it (`EmbFont::measure_quality` needs the source font) and the font file keeps it (`EmbFont::quality`); `emb-letter/build.rs` writes the table of the bundled scores (`bundled::quality`), and `FontEntry::score` is the score in the font lists.
- The score also counts the area of a letter outside its outline and the area with two layers (`quality::areas`, `LetterQuality::outside` and `overlap`, ADR 0119; not the trims), and a fill letter has the measures of a fill in each font (all of it too narrow in a font with a smallest size below 15 mm).
- With the stitch type Auto, the converter keeps the better of columns and fill for each letter (`EmbFont::choose_fills`, after the ends, the corrections and the route: the fill letter wins against the shape score of the columns, `LetterQuality::shape_score`); a new step that changes the columns goes before it.
- `emb-cli font-quality <font> --source <ttf> --letters` prints the measures of each letter and of its fill letter.
- Fill letters from a size (ADR 0120): a font with satin letters also has each letter as fills (`EmbLetter::fill_parts`, made last by `EmbFont::add_fill_letters`; not a fill font, not a font for small text) and `EmbFont::fill_letters` (`from_mm`, `min_mm`); the layout takes the columns up to `from_mm` and the fills above it, or what the stitch type of the lettering says (`EmbFont::uses_fill`; `LetterSource::fixed` and `tuning` get the stitch type and the scale).
- `EmbFont::max_height_mm` is then 300 mm, and code that needs the end of the columns (the score, the audit, the test sheet, the sew-out kit) uses `EmbFont::column_max_mm`, or the size range of the stitch type Satin.
- The converter also makes the size range fit the columns (`EmbFont::fit_size_range`).
- A font of the program has a score of `quality::LIMIT` (65) or more (a test checks it); a new font is in the program from `quality::BUNDLE` (85), else in a font package.
- `tools/make-embroidery-fonts.py` makes the fonts of the program and the packages (`data/font-packages/shokujodx-fonts-<name>.zip`, asset packages for File > My Assets > Import a package; the release workflow puts them in the release, and one file with all their fonts, `shokujodx-fonts-all.zip`, that `tools/join-font-packages.py` makes); its list says where each font goes, and it stops for a font below the limit.
- `bundled::EARLIER` is the font of earlier versions that is in a package now (Great Vibes); the other three came back after the audit of P21 (the owner's choice: a score over 85; `bundled::P21_EMBROIDERY`, ADR 0115).
- A font keeps its place (the program or its package) when a change of the converter changes its score, as long as the score is not below the limit (ADR 0116).
- Fill fonts (ADR 0117): a font with `EmbFont::fill` has all its letters as fills (the converter with the stitch type Fill, `--stitch fill`); its size range and its score come from the local widths of its letters and of their holes (`quality::fill_widths`), not from columns; the ten fill fonts of the program are the list `FILL` of `tools/make-embroidery-fonts.py` and the fonts of `bundled::EMBROIDERY` from `bundled::P17_EMBROIDERY` (`bundled::is_fill`, `FontEntry::fill`), with no route; a new fill font goes at the end of both lists, and the corpus design `embroidery-fonts-8` shows them.

## Font files

- A font file is checked when it is read (`EmbFont::validate`, `embfont::check_letter`; the audit of P17): a new number in a font file or in a letter needs its range there, and `p17_probe.rs` (`cargo test --release -p emb-app -- --ignored probe_p17 --nocapture`) sets each number of a font file to wrong values.
- The numbers of fonts and of library items in the help are checked against the program (`help::tests::the_numbers_in_the_help_are_the_numbers_of_the_program`).

## Font conversion in the program

- Convert in Lettering > Fonts makes a font as the font tool does (`fonts::convert_font`: the letters, then with Few trims `EmbFont::extend_ends` and `EmbFont::route_until`, then the score), in a background thread with a progress (`ConvertProgress`) and a stop flag; a new step of the font tool goes there too.

## Stroke finder

- A letter that the stroke finder covers less than `AUTO_MIN_COVERAGE` gets a second pass (`glyph::add_missed_strokes`: lost strokes get satins, slivers count as covered; ADR 0100); after a change of the stroke finder, make the bundled embroidery fonts again (`tools/make-embroidery-fonts.py`).
- The holes of a letter get columns (ADR 0245, as the holes of shapes, ADR 0240), in the steps of the ends only: `tune::tune_ends` (round parts, ends, then `GlyphShapes::hole_columns`) for the route of a TrueType letter, the converter (`EmbFont::extend_ends`), lettering from shapes and the letter fault bench, with a radius of `glyph::HOLE_RADIUS_CAP` (0.03) of the capital height, not for kana and kanji. `Font::shapes` does not do it: the steps of the ends close many of these holes, and a column for them there added trims and made the smallest size of 6 fonts larger. A hole whose columns cover less than half of it gets one straight column (`stroke::along`) if that covers `glyph::HOLE_ALONG_COVER` (90 %) of it. `font::tests::the_embroidery_fonts_have_no_hole_that_shows` checks the four fonts with a source in the program.
- The embroidery fonts were made with the code of 2026-11-24 (the program) and 2026-12-07 (the forty fonts of the packages): a new conversion also changes letters from other changes of the engine since then, so a change that must touch only some letters takes them from a conversion with the change and one without it (ADR 0245: the letters into the font file through `EmbFont::load` and `EmbFont::save`, which write the same bytes, then the score again; if the conversion without the change makes a letter as a fill and the one with it as columns, the letter stays as it was). The work folders `target/font-packages/<package>` keep old copies of the 43 fonts that came from the packages into the program: take the fonts of a conversion from the folder of their row in `FONTS`, not from all the folders. The count of trims in the log of the script is before the choice of fills: count the trims of a font file with `emb-cli font-audit <file> --source <font> --chars all`.
- Font outlines are read with the nonzero rule (`Font::contours` uses `region::without_overlaps`): strokes that overlap are one area.
- The stroke finder cuts the shorter of two strokes that cross (`stroke::cut_crossings`), makes the rails of a column from the outline (ADR 0147: the feet of the middle line, `stroke::side_rail`, follow the outline between them, `Rails::geometry`; straight across an opening where another stroke meets or crosses), ends a free end on the outline round it (ADR 0148: `stroke::free_end`, pairs at the same places along the stroke) and a corner on its mitre where the mitre is clear (`stroke::mitre_at`, `close_mitre`), cuts back the ends of columns that lie in other columns (`stroke::trim_ends`, `trim_column_ends`), and takes the rails of the free end of a pen stroke along the outline to the corners of the end (`stroke::trace_side`); the measure is the lettering bench, and `tools/make-sewout-kit-p20.py` makes the sew-out kit of P20.

## Split and stroke finder (P21)

- The stroke finder splits the outline into strokes first (ADR 0152): `emb_letter::split` (bridges between concave corners, cuts from sharp notches, pieces) and the stroke finder on each piece (`stroke::strokes_split`; `GlyphShapes::with_split` calls `stroke::strokes_split_soft`, which also says which optional links the split has); `stroke::Split::for_char` chooses it by the character of the glyph (Latin letters and digits: bridges and cuts; kana and kanji: bridges; other characters: no split, until a measure with the split), and `Font` keeps the character of each glyph.
- Shapes made with `GlyphShapes::new` are not split (`GlyphShapes::with_split`).
- Lettering in TrueType fonts and the converter have the same steps (ADR 0154): the tuning of the ends (`tune::round_parts`, `tune::extend_ends`, not for kana and kanji) keeps a change only with no new needle point out of the outline (`quality::spike_points`); the converter routes with the outline of the source (`EmbFont::route_from`) and rounds the file coordinates when the font is done (`EmbFont::round_letters`, before the score).
- The sew-out kit of P21 is `tools/make-sewout-kit-p21.py` (`out/p21-sewout`).
- Bridges to curves (ADR 0155): in the split with notches, a concave corner with no bridge and no cut gets a bridge to a curve of the outline (`split::soft_bridges`; the bracket of a serif goes with the stroke that goes through where the stroke that ends is square to it, `split::bracket_start`); `GlyphShapes::with_split` keeps such a split only if `glyph::split_faults` is no worse than without it; the route does not cut a closed column.
- Milestone 10 (the owner's request of 2026-11-23, ADR 0156): longer bridges in Latin letters were tried and left out (more trims in slab serif fonts); a run of the route can go across two columns that are not sewn and touch (`Router::passable`); the narrow measure of the score leaves out the pointed ends of columns (`quality::tips`, `TIP_WIDTHS`; not the size range); letters that the stroke finder does not make well (single joints) get letter corrections, written as routed letters (fixed), also for the fonts of the packages.
- Milestone 11 (ADR 0157): the middle line of a column ends on the outline (`stroke::clip_ends`).
- The width of a side comes from `stroke::room` (a point on the outline has no width out of it).
- In the split of Latin letters, a ball at the end of a stroke is cut from it (`split::ball_cut`, a soft link).
- The column of a dot or a ball has free ends (`stroke::long_axis`).
- The column of a ball goes on in the direction of its stroke (`split::Piece::axis`) if that covers it within `BALL_COVER_LOSS`.
- The size range keeps the pointed ends of columns (a margin at the smallest size).
- Milestone 12 (ADR 0158) was measured with a survey of the letters of 127 fonts (the column fonts of the program and of the packages, not the two Japanese fonts).
- A side that swells gets a foot as far as `FOOT_FAR` half-widths, if the line to it stays in the letter.
- A column whose outline crosses itself more with far feet keeps the near feet (`stroke::sides_cross`).
- The columns of lettering get untangled rungs (`Column::untangled_rungs` in `emb-stitch`), so no pair across a column crosses the next.
- `glyph::untangle` applies them, and the layout applies them last (`glyph::untangle_parts`), because the grid of a font file takes the pivots away.
- Areas of columns for boolean operations go through `region::fill_nonzero` (a ring that crosses itself stopped a `geo` operation).
- Milestone 13 (ADR 0159): an elbow gets a butt cut in the split of Latin letters (`split::elbow_cut`).
- An elbow is a place where two strokes meet at a corner and both end there: a concave corner of 80 degrees or more with no other link, and a convex corner across from it at the width of each stroke.
- One side of the cut goes on to the outline across.
- It is not a mitre: the pointed ends of a mitre spike.
- Elbow cuts are optional links (`stroke::Optional`): `GlyphShapes::with_split` keeps them only if `glyph::split_faults` is no worse (the elbows first, then the cuts along a stroke, then the soft links).
- In the parts of a stitch file, a bean stitch goes back into its needle holes (`parts::BEAN_HOLES`), so a dense column with short stitches is a column.
- Milestone 14 (ADR 0160): a cut from a notch that goes along a stroke (`split::CUT_CLEAR`) is optional (`Optional::along`).
- The end of a piece at a cut stays where it is if the moved end would go out of the letter (`split::moved_ends`).
- The plan makes no travel stitch shorter than the shortest stitch of the machine (`plan::sew_run`).

## Audit of P21

- The audit of P21: the probes are `crates/emb-cli/tests/probes/p21_probe.rs` (`cargo test --release -p emb-cli --test probes p21_probe -- --ignored --nocapture`; `EMB_FONT_DIR` for the fonts of a folder, `EMB_FONT` for the times of the letters of one font).
- A glyph larger than ten capital heights is not split (`glyph::SPLIT_MAX_CAPS`).
- `Column::untangled_rungs` and `glyph::thin_run` make a limited number of pairs, and the rule for a bean stitch finds the needle holes in a grid.
- The area of columns (`region::fill_nonzero`) has no ring with no area and no sides of almost no length: `region::offset` did not come back from such a ring (a picture of the font Webdings), and the layout waits for the stroke finder.
- The test for two pairs across a column that cross is `emb_stitch::satin::pairs_cross` (the score, the bench, the choice of a split and the untangled rungs use it).
- The test for a point in rings that do not overlap is `region::rings_contain`.

## Routes

- The letters of TrueType fonts have routes (ADR 0144): `Font::route` (kept for the font; `RouteMode::Wait` when a font is read, so tools and tests give the same letters; the app reads fonts with `Background` through `FontLibrary::get` and lays lettering out again in `AppState::poll_routes`, as a part of the last edit with `Document::amend`); `LetterSource::fixed` of a `Font` is `true` for a routed letter, so code that reads the parts of a letter must accept travel runs; letters with more than 8 parts get the beam search `route::Router::beam` (the sets of parts are the bits of a `u64`, so a letter has at most 64 parts; the grids of the stroke finder and of the route have at most `grid::MAX_SIDE` cells on a side, `Grid::cell_for`).
- The faster route (ADR 0161, after the audit): a router has one map of the passable cells for the set of parts that are not sewn (`route::Passage`: a cell is checked when a search first asks for it, a stamp says which set it is for), with groups (a link with no goal in a group of its starts is a trim with no search, `Router::reaches`); the cuts of a letter are routed on threads (`route::route_with_splits_on` with `route::threads()`: the route thread of a font of the computer and the letter fault bench), and the converter takes its letters from a queue with one thread for the cuts of each letter (`EmbFont::route_until`).
- A change of the route that must not change the letters keeps the hashes of `probe_p21_font_times` (`EMB_FONT=<file>`) and the font files.
- The second part (ADR 0179): the links from one edge with one set of parts not sewn share one search (`route::Search`: each link reads the cells in the order of the search, so the links are the same; a test checks it); the routes of the TrueType fonts are kept on the disk (`RouteStore`, `Font::set_route_store`: the folder `routes` of the folder of the program, in it a folder for each build, a folder for each font and a file for each glyph; a build reads and writes only its own folder; `FontLibrary::get` opens it, the tests do not).
- Routed letters and tuned fonts (ADR 0113): all the embroidery fonts of the program and of the packages are made with `emb-cli font --extend --route` (ADR 0116); the ten fonts of `emb_letter::bundled::TUNED` (the same list as `TUNED` in `tools/make-embroidery-fonts.py`; `EmbFont::tuned`) also get `--tuned`: their letters were looked at on proof pictures.
- `emb_letter::tune` makes the ends of the columns reach the corners of the outline of the source font and gives round dots a column to their edge; `emb_letter::route` gives each letter the order and directions of its parts with the fewest trims, then the fewest columns that end on top of a column sewn before them (`route::joints`, `Routed::on_top`, ADR 0153), with travel runs (`ObjectKind::Running` parts) under the strokes that sew later (in the outline of the letter when the route has it: `route_in`, `route_with_splits_in`), cuts of a column at a junction or between two serifs, and joins for script letters; a letter of a script from right to left is routed as its mirror image (`route_with_splits_dir`, `route::is_rtl`).
- A routed letter is fixed (ADR 0112), so code that reads the parts of a letter must accept runs.
- `emb-cli font-audit <font> --source <ttf>` measures a font (coverage of the outline, trims in the letters and in a sentence); `--proof` with `tools/font-proof.py` draws each letter.
- After a change of the stroke finder, of `tune` or of `route`: make all fonts again, audit them, and look at the proof pictures of the basic letters of the tuned fonts.
- A test that needs a font with no route converts a bundled TrueType font (`emb_letter::embfont::convert`): the sew order of the stitch engine does not change a routed letter, and the Mitre Corners setting joins only two columns of it that sew one after the other (`mitre::join_in_order`, ADR 0121; `mitre::join_parts` is for letters with no set order).
- The links of the search of a route had a wrong key for two parts with no ends (rings, fills), corrected on 2026-12-21 (`the_links_from_two_parts_with_no_ends_are_apart`). All fonts made again with it were not better (trims at the middle size 12,855 and 12,869, letters with more trims 32 and with fewer 18, the same scores), so the font files stay; the fonts of the computer take the new routes.

## Japanese fonts

- The Japanese characters are `emb_letter::japanese` (the reference set, the kana, the marks, the 2,136 jōyō kanji); the converter takes them with `emb-cli font --sets latin,kana,kanji` (`--weight` for a variable font), a font with Japanese letters gets no fill letters and keeps the end of its satin columns in `EmbFont::satin_max_mm` (ADR 0146), and its score measures the reference set (`quality::measured_in`); the Japanese fonts are in the package `japanese` of `tools/make-embroidery-fonts.py` (`JAPANESE`; made with `--extend` as all fonts, and the converter leaves the ends of kana and kanji as they are, ADR 0154), and the app reads an embroidery font file larger than 4 MB only when it is used (`EmbFont::load_header`).

## Corrections and test sheets

- Letter corrections and font test sheets (ADR 0112): a letter of an embroidery font can be fixed (`EmbLetter::fixed`, `Letter::fixed`: the stitch engine sews its parts in the order of the font, each column from its start to its end, but a letter of one part with ends and no setting that has a direction (not stem stitch) sews from its nearer end when that gives fewer trims, or the same trims and 1 mm less travel, `object::flipped_letters`, ADR 0220; else it finds the order), and a part can have its own underlay, pull compensation and fill angle (`PartTuning`, applied by `Lettering::apply_params`); a new `Letter` literal needs both fields (`..Default::default()`).
- The corrections of a font of the program or of a font package are `data/fonts/embroidery/corrections/<name>.json` (`emb_letter::correction`: a new shape, or the steps `order`, `reverse`, `join` on the converted letter); `tools/make-embroidery-fonts.py` applies them, so change a letter of such a font there, not in the `.embfont` file, then make the fonts again (tests check it: `Corrections::missing_in`; `packaging::the_font_packages_have_their_corrections` for the packages).
- A command that changes or makes a font of the user sets `EmbFont::own`: a newer font package replaces only a font without it (ADR 0328). The tools for the fonts of the program and the packages do not set it.
- The corrections of the user are the same files in `fonts/corrections` (`FontLibrary::corrections_dir`; the Alphabets window writes them: `place_letter`, `save_correction`).
- The test sheet is `emb_letter::sheet` (window `font_sheet.rs`, `emb-cli font-sheet`).
- The file of the corrections of a font has a hash of the family in its name if the family has letters that a file name cannot have (`correction::file_name`; `file_in` also finds a file with the old name). Two families had one file.

## Benches

- The lettering bench (ADR 0141) is `emb_cli::lettering_bench` (`emb-cli lettering-bench <font>`): the reference set of 248 characters and eight words at 10, 15, 25, 50 and 80 mm (the height of the characters); `tests/lettering_bench.rs` keeps its numbers in the test font `crates/emb-cli/tests/data/noto-sans-jp-bold-subset.ttf` (made by `tools/make-test-font-jp.py`; a new character needs a new test font), so a change of the lettering engine shows there (accept with `INSTA_UPDATE=always cargo test -p emb-cli --test lettering_bench` and a note).
- The letter fault bench is `emb_cli::letter_faults` (`emb-cli letter-faults [--proof <file>]`, pictures with `tools/letter-faults.py`): the letters A-Z, a-z, 0-9 of the four embroidery fonts with a source font in the program (`letter_faults::FONTS`), as the bundled embroidery font and as lettering in the source font, sewn at 25 mm and measured against the outline (needle points outside it, crossing stitches, fans, bulges, open area and open corners, columns on top at joints, travel runs outside).
- Run it before and after a change of the stroke finder, the tuning or the route, and put the numbers in the plan.
- Its snapshot test is `tests/letter_faults.rs` (`letter_faults::SNAPSHOT_CHARS`; accept with `INSTA_UPDATE=always cargo test -p emb-cli --test letter_faults` and a note).
- Letter measures against the eye (Milestone 6, ADR 0173): the judged set `crates/emb-cli/tests/data/judged-letters.json` (a letter `clean` or with its fault; judged from `tools/letter-faults.py --plain` pictures), `letter_faults::eye_faults` with the `EYE_*` limits and `Faults::open_patch`, and `emb-cli letter-faults --judged`; a change of a limit or a measure of the eye gets a note in the plan, and a new font of the bench gets its letters in the set.

## Font files with colors, special fonts and other scripts (P32)

- `special::set_up` gives a lettering the threads, the foam and the appliqué steps of its font. Each new place that sets the font of a lettering calls it (or `set_up_all` for a new design). ADR 0340.
- The version of a font file is 2 only with an appliqué piece or versions of a letter. A new field that an older program sews wrong needs this too.
- `tools/make-embroidery-fonts.py special` and `scripts` make the packages Outline, Foam, Monogram and Greek and Cyrillic (ADR 0342, 0343). The proof pictures come before a font goes in a package; four fonts were dropped.
- Measure of a script: `emb-cli letter-faults --sets greek|cyrillic|hebrew [--source <font.ttf>]`. `python tools/make-embroidery-fonts.py hebrew <google-fonts-folder>` makes the Hebrew package.
- A new font of a package goes in `emb_letter::bundled::PACKAGED` too (the kiosk shows these fonts to visitors; a test compares the list).
- A merged font has no quality score.
- Travel in a second color goes only under satin (`special::join_under`): it shows between the rows of a fill. After a change of `special.rs`, make the packages again (`special`) and look at the tile of all letters at the smallest height.
- An object that goes from one design to another goes through `emb_model::Loose` (threads by color, start, end, functions), or loses its thread numbers with `Lettering::forget_threads`.
- The settings of the converter are `stroke::Finder` (ADR 0341). `Finder::default()` gives each letter to the bit.

## Trials

- Milestone 7 (a trial of a middle line from a Voronoi diagram) kept the grid (ADR 0151); its code is on the branch `trial/voronoi-middle-line`.
- The trial of overlapped strokes (Milestone 7, ADR 0174) was not adopted; its code is on the branch `trial/overlapped-strokes`, and a later idea for joints is measured with `letter_faults::eye_summary` (`--judged`: clean to the eye, open area, two layers, trims) against the numbers in the plan.
