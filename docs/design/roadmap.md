# Roadmap: toward parity with the reference product

Date: 2026-10-21 · Status: Accepted. Replaces the phase table in `docs/SPEC.md`.

## Goal

Every feature and UI element in `docs/design/feature-inventory.md` (the
reference product) gets a place in one of the phases, except the items that
section 8 of that document marks as out of scope. Phase 11 adds features of other
programs (Ink/Stitch and other free and commercial embroidery programs) that
the owner selected (section 9 of the inventory). Phase 13 adds the shop
tools that no earlier phase plans (owner request, 2026-10-27; section 10
of the inventory). Phase 14 adds a parametric sketch mode (owner
request, 2026-10-27; section 10 of the inventory). The order follows three rules:

1. **Sewable first.** Each phase ends with designs that sew correctly on a real
   machine. Stitch quality comes before more tools.
2. **Home user first, then the professional.** Phases 1–4 give a home user with a
   single-needle machine (the Topaz 20) a complete tool: digitize, letter, export.
   Phases 5–10 add the professional and specialty features.
3. **Foundations before features that need them.** For example, the stitch engine
   before decorative stitch types, the vector layer before auto-digitizing.

Sizes are relative effort: S (days), M (one to two weeks), L (a month), XL (several months).

## Where we are

| Phase | State |
| --- | --- |
| 0. Foundation | Done: workspace, model with undo/redo, project files, egui app, Sequence panel, canvas editing, draw tools, SVG import |
| 1. Stitch engine and core formats | Done in software: running, tatami fill, satin with underlay, VP3, DST, PES, `emb-cli`, golden tests. The exit test (corpus sew-outs) is covered by the later kits (owner decision, 2026-10-23). CI is in `.github/workflows`: Windows and Linux on each push, macOS for a release (ADR 0060). The Ink/Stitch comparison is closed (owner, 2026-11-18: testers who used Ink/Stitch before report better results from this program, and their files sewed well). See `docs/design/export-plan.md`. |
| 2. Digitizing toolset | Done in software: all seven milestones (tracing, workspace, input methods, stitch angles and holes, split/join/select, arrange, viewing and travel). Open: the exit test with users. See `docs/design/p2-plan.md`. |
| 3. Production, color and quality | Done in software: Milestones 1 (thread charts, Threads panel, colorways), 2 (machine functions, split at needle, stitch list) 3 (machine files: open as stitch objects; EXP, JEF, XXX, SEW, HUS, SHV) 4 (stitch player, thread look, design info, warnings, overview), 5 (worksheets, PDF, picture, Output design, batch output), 6 (fabrics, styles, templates, plain-language labels), 7 (appliqué) and 8 (design tabs, split view, backups and recovery, calibration, sew time, P2 carry-overs) done in software; the exit test with users is open. See `docs/design/p3-plan.md`. |
| 4. Lettering | Done: Milestones 1 (TrueType lettering: satin letters from glyph strokes, fill letters, lines, spacing, kerning, alignment, bundled OFL fonts and the fonts of the computer) 2 (embroidery fonts: `.embfont` format, converter, four starter fonts, Fonts window with previews, size ranges and warnings) 3 (arc, circle and line baselines; kerning, move, scale, turn and reshape of single letters) 4 (envelopes and lettering art; stitch type and underlay for each letter; sew order with optimized connections) 5 (monograms: styles, borders, ornaments, templates), 6 (team names and keyboard design collections) and 7 (custom alphabets, bitmap fonts) done: all seven milestones, and the exit test (sew-outs on towel and cap, 2026-10-23). See `docs/design/p4-plan.md`. |
| 5. Decorative stitches and effects | Done in software: Milestones 1 (column types satin, zigzag, E stitch, raised satin, tatami, square, coil and contour; lines with a width as outline types; sculpture run) 2 (fill types contour, offset, spiral, island coil, radial, maze and Florentine; liquid satin) 3 (texture fills: satin, zigzag, E stitch, raised satin and coil across shapes, square, double square, string, cross stitch, stipple, laydown) 4 (motifs: motif run, column and fill, gradient, 3D warp, library, create from the selection) 5 (patterned stitching: program split, flexi split, user split, carving stamps) 6 (stitch effects: auto jump, fractional and auto spacing, accordion spacing, corners, jagged edge, trapunto, hand stitch, cording, double underlay, pull compensation for each side and as a percent) and 7 (color blends and multi blend, buttonholes, decorative borders) done in software: all seven milestones. The exit test passed: the sew-outs on the Topaz 20 passed (owner, 2026-11-16). See `docs/design/p5-plan.md`. |
| 6. Artwork, vector tools and auto-digitizing | Done in software: Milestones 1 (vector objects) 2 (shaping) 3 (offsets and arrangements) 4 (border trace) 5 (picture tools; PDF, AI, EMF and WMF import) 6 (auto-trace, click to stitch) 7 (Picture to design wizard) and 8 (photo stitch, recognize outlines), with the owner requests (linked shapes, cut out subject). The exit tests passed: the logo and the photo, sew-outs on the Topaz 20 passed (owner, 2026-11-16). See `docs/design/p6-plan.md`. |
| 7. Hooping, layouts and presentation | Done in software: Milestones 1 (hoop placement) 2 (multi-hooping engine) 3 (hooping mode, output for each hooping) 4 (multi-position hoops) 5 (product backdrops) and 6 (repeats); the upright Crown hoop (ADR 0034). The exit test passed: the kit in `out/p7-sewout`, sew-outs on the Topaz 20 passed (owner, 2026-11-16). See `docs/design/p7-plan.md`. |
| 8. Management and connectivity | Done in software: Milestones 1 (design library engine) 2 (Library tab, catalog) 3 (Send to USB) 4 (export queue) 5 (clipart) 6 (more machine formats, the slow function) and 7 (cutter files, barcodes). Exit test part 1 passed (1000-design search in about 1 ms); part 2 passed (the Topaz 20 reads a stick from Send to USB; owner, 2026-11-16). See `docs/design/p8-plan.md`. |
| 9. Specialty decoration | Done in software for the parts that the owner can test: Milestones 1 (cross-stitch objects, ADR 0038), 2 (picture to cross stitch, charts), 3 (rhinestone objects, ADR 0039), 4 (rhinestone templates) and 5 (mixed decoration: sewn template marks, template files from Output design, order of work); audit in "Audit of P9". The sew-outs on the Topaz 20 passed (owner, 2026-11-16) (with a cut template). Milestones 6 (sequins, beads) and 7 (chenille, Schiffli) wait for a tester with such a machine. See `docs/design/p9-plan.md`. |
| 10. Polish and assistance | Done in software (the exit tests are open; see "Audit of the whole project"): Milestones 1 (editing helpers: paste after selected, paste special, close shape, reverse direction, swap sides, omit last stitch, single stones, editing options) , 2 (view and workspace helpers: center at stitch, travel by function, zoom steps, panels that close and open, close all, favorite styles, display colors, color wheel, show or hide the rhinestones) , 3 (the 3D thread look on the canvas and in the pictures, ADR 0040) , 4 (start page and help: topics in `docs/help`, search, F1) , 5 (simple mode and the lettering kiosk), 6 (files, assets and content), 7 (translations and accessibility, ADR 0042: German, Spanish, Japanese) and 8 (installers and release builds, ADR 0043) done in software; Milestone 9 (assistant) is benched. The small features that the audits moved here are in the P10 plan. See `docs/design/p10-plan.md`. |
| 11. Features of other programs | Done in software: Milestones 1 (density map and thread use, ADR 0044), 2 (brand thread charts, thirty embroidery fonts, joins of satin letters, ADR 0045), 3 (pictures of designs in the file manager, ADR 0046), 4 (tartan, gradient, meander, circular, guided fills and ripple stitch, ADR 0047), 5 (free-standing lace, ADR 0048), 6 (quilting helpers, ADR 0049), 7 (puff and cap sequencing, ADR 0050) and 8 (cutwork needles, ADR 0051); audit in "Audit of P11 and P12". The sew-outs on the Topaz 20 passed (owner, 2026-11-16). Open: the thread use against weighed spools, thumbnails after an install on macOS and Linux, a tester with a cap frame, a tester with a cutwork machine. See `docs/design/p11-plan.md`. |
| 12. Picture to design: robust and better results | Done in software: Milestones 1 (photo orientation, previews in the background, true width for Auto, the picture bench; ADR 0052), 2 (details on top, fill angles, small areas, checks before Finish; ADR 0053) and 3 (line art, edge-preserving smoothing, colors from the thread chart; ADR 0054). The exit tests passed (a phone photo, a logo and a drawing sewn on the Topaz 20; owner, 2026-11-16); audit in "Audit of P11 and P12". See `docs/design/p12-plan.md`. |
| 13. Shop tools | Done in software (owner request, 2026-10-27): Milestones 1 (quotes and run time on machines with more heads, ADR 0064), 2 (order details on the sheets, ADR 0065), 3 (thread stock and threads to buy, ADR 0066) and 4 (scripts, ADR 0067). Open: the exit tests with a shop tester (real orders, a printed sheet and its barcode, the spools to buy). See `docs/design/p13-plan.md`. |
| 14. Sketch mode | Done (owner request, 2026-10-27): Milestones 1 (sketch model and constraint solver, ADR 0068), 2 (sketch mode in the app, ADR 0069), 3 (drawing help and sketch edits, ADR 0070), 4 (regions to embroidery, ADR 0075), 5 (objects that follow their sketch, ADR 0076) and 6 (parameters, splines and drawings to sketches, ADR 0078 and 0079). The owner's test in the app and the badge sew-outs on the Topaz 20 passed (owner, 2026-11-16). After v0.8.1: the robustness pass of the sketch engine (ADR 0224 to 0229, `docs/design/sketch-robustness-plan.md`), drags that keep the far parts, patterns that keep their copies, the keys of sketch mode and crossing boxes (ADR 0230 to 0233; "The work after v0.8.1"). See `docs/design/p14-plan.md`. |
| 16. Product view | Done in software (owner request, 2026-11-17): Milestones 1 (a realistic look, ADR 0101), 2 (other designs on the product, ADR 0102), 3 (front and back, ADR 0103), 4 (the product on the approval sheet, ADR 0104), 5 (better products, ADR 0105), 6 (two-tone products and swatches, ADR 0106), 7 (photos of the user's products, ADR 0107) and 8 (turntable view, ADR 0108); audit in "Audit of P16". Open: the exit tests of the eight milestones (owner, at the end of the phase). See `docs/design/product-plan.md`. |
| 17. Polish and lettering | Accepted (owner, 2026-11-18); Milestones 1 (update check, ADR 0109), 2 (pictures of the windows, ADR 0110), 4 (font test sheet and letter corrections, ADR 0112), 5 (ten tuned fonts, ADR 0113), 6 (text shaping, ADR 0114) and 7 (quality score of the fonts, 55 fonts in the program and 68 in font packages, ADR 0115; then pen strokes in the stroke finder and routes for all fonts, ADR 0116, and ten fill fonts for large text, ADR 0117) and 8 (content families: 71 motifs, 48 split patterns, 39 stamps, 50 borders and 45 clipart items, ADR 0118) done in software, Milestone 3 set aside by the owner: eight milestones (update check, pictures of the windows, tests on an industrial machine, font test sheet and letter corrections, ten tuned fonts, text shaping, more fonts with a quality score, content families). See `docs/design/p17-plan.md`. |
| 18. Designs from other programs, and the 3D stitch view | First part: accepted (owner, 2026-11-18), started 2026-11-19, Milestones 1 to 3 (the parts of a stitch file; runs and satin columns; fills) done (ADR 0131, ADR 0132, ADR 0133), Milestone 4 (Recognize Objects) done except the sew-out of the owner (ADR 0134), Milestone 5 (read Ink/Stitch files) done except the files of testers (ADR 0135), Milestone 6 (write Ink/Stitch files and read its fonts) done except the test in Ink/Stitch and the bundled fonts (ADR 0136), Milestone 7 (outlines with a stitch file) done except the test of the owner (ADR 0137), Milestone 8 (EPS files, and a message for CDR files; changed by the owner on 2026-11-20 from import helpers) done except the files of testers (ADR 0138): eight milestones (the parts of a stitch file, runs and satin columns, fills, Recognize Objects, read Ink/Stitch files, write them and read its fonts, outlines with a stitch file, EPS files). See `docs/design/p18-plan.md`. Second part (owner request, 2026-11-19): a thorough upgrade of the engine of the 3D stitch view, started first (owner, 2026-11-19); Milestone 1 (measures and a reference set) done except the sew-out (ADR 0122, `docs/design/p18-view-m1-report.md`); Milestone 2 (linear light, thread kinds and weights) done (ADR 0123); Milestone 3 (the surface with heights) done (ADR 0124); Milestone 4 (the light on the surface) done except the compare with photos (ADR 0125); Milestone 5 (the canvas on tiles) done, with a speed pass (ADR 0126); Milestone 6 (the fabric) done except the compare with photos (ADR 0127); Milestone 7 (what is not thread) done except the compare with sew-outs (ADR 0128); Milestone 8 (the viewer) done except the check of the owner (ADR 0129); Milestone 9 (all pictures, quality, audit) done except the test with users (ADR 0130): nine milestones (measures and a reference set, linear light and thread kinds, the surface with heights, the light on the surface, the canvas on tiles, the fabric, what is not thread, the viewer with tilt and light by hand, all pictures and quality settings). See `docs/design/p18-view-plan.md`. Audit of both parts in "Audit of P18" (2026-11-20). |
| 19. Help and tutorials | Part 1 done in software (2026-12-28, ADR 0380 to 0388; audit: "Audit of P19, Part 1"): nine milestones (pictures in the help, Show Me, guided lessons, the sew-out doctor, samples, ways to start, the help on the web, moving pictures, better answers); the website is on the web since 2026-12-29 (ADR 0397); open: the tests with new users. Part 2 (more tutorials, accepted 2026-11-24) done: 31 tutorials in seven paths with start designs, pictures and step files (ADR 0162), and each tutorial a lesson in the program (Milestone 6, ADR 0177); Part 2 is in v0.6.0 (2026-11-26). See `docs/design/p19-plan.md`. |
| 20. Japanese lettering | Accepted (owner, 2026-11-20, before v0.4.0); Milestone 1 (the Japanese reference set and the lettering bench, a test font from Noto Sans JP, and font outlines with the nonzero rule) done (ADR 0141); Milestone 2 (the stitch of each column in Auto: satin to 12 mm with split stitches, tatami columns above, the width of a column between its sides) done (ADR 0142). Milestone 3 (one stitch for the text, crossings cut, no bulges, ends cut back in other columns, stroke ends to their corners; two layers 6.3 % to 1.4 %, each character covered 95 % or more) made, the sew-out of the owner is open (ADR 0143, `tools/make-sewout-kit-p20.py`). Milestone 4 (routes for the letters of TrueType fonts, made in the background in the app; 刺繍東京 at 20 mm 48 to 23 trims) done (ADR 0144). Milestone 5 (the height of Japanese text is the height of its characters, thin strokes sew as runs, the smallest size of a text in the Lettering window) done (ADR 0145). Milestone 6 (two Japanese embroidery fonts with the 2,136 jōyō kanji in a font package, scores 89 and 88) made, its sew-out is open (ADR 0146). Audit in "Audit of P20" (2026-11-20): the route of letters with 32 to 64 parts, a size limit for the grids of the stroke finder, layouts while routes come; the fonts and the sew-out kit made again. The open work of the whole project is `docs/design/open-work.md`. Six milestones (a Japanese reference set and its measure, the stitch of each column, crossings and junctions, routes for the fonts of the computer, sizes and thin strokes, a Japanese embroidery font); the owner accepts them. The measures of 2026-11-20 (the fonts of the owner's computer): a character becomes all tatami when one column is wider than 8 mm (128 of 149 characters in Yu Gothic Bold at 50 mm), crossings have two layers on 10 % to 16 % of a kanji, and the letters of a font of the computer have no route (twice the trims). See `docs/design/p20-plan.md`. |
| 21. Letter shapes | Done in software (2026-11-24), the sew-out is open (audit: "Audit of P21"). Accepted by the owner on 2026-11-23: the causes of spikes, bulges, a bad sew order, open areas and open corners in the letters of the stroke finder. Six milestones in the owner's order (the outline is the edge of a column, one way to end a column, the middle line, the needle points decide, the sew order at joints, one way for all letters and new fonts). The measure is the letter fault bench (`emb-cli letter-faults`). Milestone 1 (the outline is the edge of a column) made (ADR 0147): no rail point out of the outline in the middle of a column, fewer spikes and open corners; the faults at the ends of columns go to Milestone 2. Milestone 2 (free ends along the outline, mitres at corners) made (ADR 0148): spikes 33 % to 83 % of before P21, open area down by 14 % to 54 %; its exit test is met in part (sharp joints and short arms are left for Milestones 3 and 5). Milestone 3 (the middle line: side branches by the width of their stroke, shorter held ends) made (ADR 0149): open area 0.47 % to 1.66 %; its exit test is met in part. Milestone 4 (the needle points in the letter score, the fault bench in CI) done (ADR 0150). Milestone 7 (a middle line from a Voronoi diagram, a trial before Milestone 6) added by the owner (2026-11-23) and made: better on round strokes (Pacifico), worse at square ends and sharp corners, so the grid stays (ADR 0151; the code is on the branch `trial/voronoi-middle-line`). Milestone 8 (strokes from a split of the outline at its concave corners, a trial) added by the owner (2026-11-23) and made first: Latin letters get the split (spikes 17 to 2, 44 to 23, 37 to 25, 15 to 0; open corners less in each font); kana and kanji have 19 to 4 characters over 3 % with two layers but up to 2 more trims in the eight words. The owner chose the split for both (ADR 0152); Milestones 5 and 6 are updated for it. Milestone 5 (the sew order at joints) made (ADR 0153): columns on top 16 to 5, 29 to 11, 19 to 10, 85 to 51; runs out of the outline 0.2 mm or less; the trims of the Japanese words back; Arabic letters routed from the right; its exit test is met in part (columns on top over 5 %). Milestone 6 (one way for all letters, the fonts made again) made (ADR 0154): the mean score of the fonts of the program 78.9 to 85.5 (the score of today); the embroidery fonts as good as lettering; the sew-out of the kit (`tools/make-sewout-kit-p21.py`) is open. Milestone 9 (the joints of serif fonts, the owner's request) made (ADR 0155): bridges to curves; Friendly Serif "MNVXYn" with no spikes and the same joints on the two sides; the fonts made again (mean score 85.5 to 84.8, the narrow point of a fork). Milestone 10 (the work areas of the font packages, the owner's request) made (ADR 0156): corrections for 17 characters of seven fonts of the packages, a run of the route across columns that touch (266 fewer trims in the fonts), the pointed ends of columns not in the narrow measure of the score (mean score of the fonts of the program 84.8 to 94.2; 58 fonts of the packages with 85 or more, 18 before); longer bridges and a step for balls were tried and left out. Milestone 11 (column ends on the outline, and balls; the owner's request) made (ADR 0157): the middle line ends on the outline (spikes in the fault bench Anton 16 to 3, Pacifico 28 to 3), balls are cut from their strokes and sew on in the direction of the stroke, five corrections go; the size range keeps the pointed ends. Milestone 12 (the largest faults of Latin letters, ranked by a survey of 127 fonts; the owner's request) made (ADR 0158): rails follow a side that swells (open area 39 % less) and the columns have no crossing stitches (82 % fewer crossing pairs). Milestone 13 (cuts at elbows; the owner's request) made (ADR 0159): where two strokes meet at a corner and both end there, the split cuts a butt joint if the columns sew no worse (open area 12 % less, two layers 8 % less). Milestone 14 (cuts that stay in the letter; the owner's request) made (ADR 0160): a cut along a stroke is optional, and the pieces of a split stay in the letter (80 % fewer needle points out of the outline, 12 % less area with two layers). Made (2026-11-24): fourteen milestones; released in v0.5.0 (2026-11-24); the sew-out kit (`tools/make-sewout-kit-p21.py`) made again with the fonts of Milestone 14, with a group for Milestones 11 to 14; its sew-out is open. See `docs/design/p21-plan.md`. |
| 22. Checks, swatches and agents | Accepted (owner, 2026-11-25); Milestone 1 (travel that shows: the plan marks its travel, a measure, warnings in Design info and View > Check > Travel That Shows, a corpus snapshot) made (ADR 0167), and the travel faults that it found fixed (ADR 0168); Milestone 2 (the trim distance of a design, Quicker to Sew with the numbers before and after) made (ADR 0169); Milestone 3 (test swatches: the window, `emb-cli swatch`) made in the software, its sew-out open (ADR 0170); Milestone 4 (satin lean, bands of threads across a column) made in the software, its sew-out open (ADR 0171); Milestone 5 (machine files: check, Fix Stitches, `emb-cli check` and `fix`, the cross-check with pyembroidery: 870 files the same) made (ADR 0172); Milestone 6 (letter measures against the eye: a judged set of 496 letters, the open patch measure, 100 % agreement; the owner agrees with 50 of the letters) made (ADR 0173); Milestone 7 (overlapped strokes, a trial) measured and not adopted, the owner's choice (ADR 0174; branch `trial/overlapped-strokes`); Milestone 8 (the open tabs come back, one program through an inbox folder) made (ADR 0175); Milestones 1 to 8 audited ("Audit of P22"); Milestone 9 (agents through MCP: `emb-cli mcp`, 28 tools now, `show`, the File Changed question; tried by four agents) made in the software (ADR 0176), the owner's test with an agent open: the ideas of the comparison with zigzag, an open-source embroidery program, that are worth adding. Nine milestones, in an order where each uses the work before it: travel that shows; live numbers and Quicker to Sew; test swatches; satin lean and bands of threads; machine files: check, fix and cross-check; letter measures against the eye; overlapped strokes (a trial); the open tabs come back and one program; agents through MCP (`emb-cli mcp`, no network code). Released in v0.6.0 (2026-11-26). See `docs/design/p22-plan.md`. |
| 23. Lettering from shapes | Accepted (owner, 2026-12-07: "Yes, plan and build"). The text of a logo that is shapes with no font sews with the lettering engine (ADR 0182): Milestones 1 (the engine: letters, marks, groups, baseline and capital height, the steps of a TrueType letter), 2 (the lettering object keeps the shapes and their columns; the settings of lettering), 3 (Lettering > Lettering from Shapes, a background job, the help topic) and 4 (the corpus design, the letter fault bench, `emb-cli shapes-sheet`, the sew-out kit) done in software; audited ("Audit of P23"). The owner's check (2026-12-07): the letters from shapes look as good as the fonts in the 3D view, and sewn designs match the view (only small hooping errors, not faults of the program); a sew-out of `out/p23-sewout` is extra proof. Released in v0.7.0 (2026-12-07). After v0.8.0: Make Letters Again, the tools for agents, Japanese text and lines that sew back and forth (ADR 0215 to 0218, 0221; "The work after v0.8.0"). See `docs/design/p23-plan.md`. |
| 24. The reports of 2026-12-09 | Accepted (2026-12-09; Milestones 1 to 5 and the reports of the first test done in software, ADR 0188 to 0191; audit: "Audit of P24"): the owner and a friend compared the program with the consumer reference product on one logo, and a second friend found a bug. Five milestones: the question File Changed after each save (done in software), the 3D view shows the sew-out (stitch ends at the needle hole, the pull of the fabric), heights that show, Convert to Satin with more than one column, Recognize Objects for machine files. The work after it (Border Trace, picture tools on logos, travel; ADR 0192 to 0214) is in "The work after P24". Released in v0.8.0 (2026-12-11). See `docs/design/p24-plan.md`. |
| 15. Browser version | A trial (owner decision, 2026-11-16: after the first feedback of users on the desktop program). The web version is on GitHub Pages (step 1 was a trial build; since 2026-12-29 the page has the finished version, and since 2026-12-30 the program of v0.10.1). The code is in main, and a push to the branch `trial/browser` updates the page (ADR 0395). The touch support of step 3 is also in the desktop program (ADR 0186, v0.7.0). Step 2 (the finished web version for computers, tablets and phones) is done in software and in main (2026-12-28; audit: "Audit of P15"); the checks on a real iPhone, iPad and Mac are open. See "P15. Browser version" below. |
| 25 to 36. The documented features that are open | P25 to P33 done in software (2026-12-28), P34 done in software (2026-12-28), P35 done in software (2026-12-28), P36 proposed (2026-12-26): the review against the reference product of 2027 (207 features: 83 done, 82 partly, 30 missing, 5 wait for a machine, 7 not planned) became a plan with twelve phases and 67 milestones: stitch control, machine functions and stitch editing, lettering control, shop, pictures and appliqué, daily work, decorative stitching, fonts and names, machine files and hoops, artwork with rhinestones and cross stitch, the 3D view on the graphics card, and specialist machines. P25 to P33 are accepted (2026-12-26). Done in software, each with its audit: P25 (stitch control; its sew-out is open), P26 (machine functions and stitch editing; its run on the Tajima is open), P27 (lettering control; its sew-out is open), P28 (shop), P29 (pictures and appliqué; its run on the Tajima is open), P30 (faster daily work), P31 (decorative stitching; not tested on fabric), P32 (fonts, monograms and names; the check by people who read Greek, Cyrillic and Hebrew is open) and P33 (machine files and hoops; the borer and the HUS and SEW files wait for testers). P34 (artwork, rhinestones and cross stitch; a cut on a real cutter is open) was accepted on 2026-12-28 and is done in software. See `docs/design/parity-plan.md`. |

## Releases

Each release is on the release page of the repository, with the packages
for Windows, macOS and Linux, the font packages and their checksums. A
tag `v<version>` makes a draft release in CI; the owner publishes it.

| Version | Published | What is in it |
| --- | --- | --- |
| v0.1.0 | 2026-10-27 | The first public release: phases P1 to P14 in software |
| v0.2.0 | 2026-11-13 | The work of 2026-10-28 to 2026-11-13: buttonholes, mitre corners, drawing aids, lettering knockout, translated messages and help, faster panels |
| v0.3.0 | 2026-11-16 | The owner's list of 2026-11-16 (start fixes, the first start, endless pan, sketch changes, lettering styles, the machine library); the sew-outs of P1 to P14 passed |
| v0.4.0 | 2026-11-20 | P16 (the product view), P17 (polish and lettering, not Milestone 3), P18 (designs from other programs and the 3D stitch view) and P20 (Japanese lettering), with their audits; the font packages with the two Japanese fonts. The sew-outs of these phases are open |
| v0.5.0 | 2026-11-24 | P21 (letter shapes, fourteen milestones) with its audit; all embroidery fonts and font packages made again with it; Slab Heavy, Fat Face Serif and Shrikhand back in the program (68 embroidery fonts); a faster route (ADR 0161); the desktop fixes of the browser trial (one side group, Reset the Panels, the ruler menu, the touch bar of the draw tools, File > Check for Updates). The browser trial on GitHub Pages has the same work (`trial/browser`, c9e99c9). The sew-out of P21 is open |
| v0.6.0 | 2026-11-26 | P22 (checks, swatches and agents: travel that shows, Quicker to Sew, test swatches, satin lean and bands, Fix Stitches, letter measures against the eye, the open tabs come back and one program, `emb-cli mcp`) with its audit and the audit of the work after it; P19 Part 2 (31 tutorials in seven paths, each also a lesson in the program); less thread at the joints of letters and in large monograms (ADR 0163, 0180, 0181); travel along the rows of fills and the edges of letters (ADR 0166, 0178); the help pictures 16.1 MB to 9.2 MB with no change of a pixel. The browser trial on GitHub Pages has the same work (`trial/browser`, 56d3eb0). The sew-outs of P22 Milestones 3 and 4 are open |
| v0.6.1 | 2026-11-27 | A smaller program: the bundled fonts are in each program one time, not two (ShokujoDX.exe 110 MB to 88 MB, emb-cli 71 MB to 51 MB; the Windows installer 115 MB to 75 MB, the macOS package 257 MB to 176 MB, the browser version 63 MB to 42 MB to download); the files of the program before the font packages in the list of the release (the .deb is `ShokujoDX-<version>-linux-amd64.deb`); the code signing policy in the README. The browser trial has the same work (`trial/browser`, b352ea9) |
| v0.7.0 | 2026-12-07 | P23 (lettering from shapes) with its audit; forty fonts of the packages in the program (108 embroidery fonts, ADR 0185); Convert makes fills, satin columns and lines again as another kind (ADR 0184); the File menu in groups (ADR 0183); touch in the desktop program (ADR 0186); the Machine list in order of brand and name; Alt+V shows hidden objects again. The browser trial has the same work (`trial/browser`, 0faae68: about 55 MB to download). The sew-out of P23 and the owner's check of touch on a Windows touch screen are open |
| v0.7.1 | 2026-12-09 | All lengths in the units of the program (ADR 0187); the fixes of the audit of 2026-12-08 (length fields, texts in the old units, copies of fonts from older packages, a pen and the touch layout, the dock layout of each side of the screen); the macOS package tries its disk image again when the system is busy. The browser trial has the same work (`trial/browser`, 0fb7cc2: about 55 MB to download) |
| v0.8.0 | 2026-12-11 | P24 (the reports of 2026-12-09: the 3D view shows the sew-out, Convert to Satin with more columns, Recognize Objects for machine files, the File Changed question) with its audit; the work after it with its audit: Border Trace and closed borders (ADR 0192), the picture tools on logos (small text as lettering, sharp edges, round corners, the fabric color; ADR 0193 to 0209), less travel and fewer trims (ADR 0210 to 0214), Fabric on the View tab. The browser trial has the same work (`trial/browser`, 44c29b3: about 55 MB to download). The testers' new comparison of the same files is open |
| v0.8.1 | 2026-12-14 | The work after v0.8.0 with its audit ("The work after v0.8.0"): Make Letters Again (ADR 0215), lettering from shapes in the engine and as MCP tools for agents (ADR 0216), Japanese text from shapes (ADR 0217, 0218), lighter satin columns at close rungs (ADR 0219), letters of one column from their nearer end and lines of lettering from shapes back and forth (ADR 0220, 0221), the underlay walks at joints (ADR 0222), the File menu on a narrow screen (ADR 0183 amendment). The browser trial has the same work (`trial/browser`, 83bba65: about 55 MB to download). The macOS build needed three tries for a runner of GitHub |
| v0.8.2 | 2026-12-15 | The work after v0.8.1 with its audit ("The work after v0.8.1"): the robustness pass of the sketch engine (ADR 0224 to 0229: a change that does not solve is refused and names its constraints, a value edit keeps the shape on its side, a drag stops at the edge of its reach), drags that keep the far parts (ADR 0230), patterns that keep their copies (ADR 0231), the keys of sketch mode (ADR 0232), crossing boxes (ADR 0233), border traces and linked shapes that follow each edit (ADR 0234), the faster solver (ADR 0235), and the sketch Trim with its own name in German, Spanish and Japanese. The browser trial has the same work (`trial/browser`, 3a0f43d: about 55 MB to download). The practice build and the tag build passed on all three systems on the first try. |
| v0.8.3 | 2026-12-17 | The work after v0.8.2 with its audit ("The work after v0.8.2"): side panels in columns and icon bars (ADR 0246), columns for the holes of shapes and of the letters of 75 embroidery fonts (ADR 0240, 0245; the font packages made again), borders round sharp points (ADR 0247), the requests of the testers (several objects at once, the mouse wheel on number fields, the design turns with the hoop, endless pan with a locked pointer, the sew order; ADR 0241 to 0244), a double-click on the wheel shows the design (ADR 0248), lettering keeps its middle (ADR 0249), 82 more machines (123, ADR 0236) and a Machine list that finds the machine (ADR 0239). The browser trial has the same work (`trial/browser`, 5b5a61e: about 55 MB to download). The practice build and the tag build passed on all three systems on the first try. |
| v0.8.4 | 2026-12-22 | The review of the whole project ("The work after v0.8.3"): files are written whole and work does not go (ADR 0250), limits of files and scripts (ADR 0251), no trim after each row of a fill with pull compensation, closed satin columns, sheets that go on to more pages, smaller faults of the 3D view, sketch mode and lettering, and faster large designs; the titles of pinned panels (ADR 0246). The font packages are the same as in v0.8.3. The browser trial has the same work (`trial/browser`, 675e4c9: about 56 MB to download). The practice build and the tag build passed on all three systems; the first macOS jobs waited about an hour for a computer of GitHub |
| v0.9.0 | 2026-12-24 | The review of the windows, the lessons and their audit ("The work after v0.8.4"): a ribbon by the work of the user, with new places and names of many commands (ADR 0253), one look for all windows (ADR 0254), clicks that do what users expect (ADR 0255), lessons that help the user and mend mistakes (ADR 0256), and corrected stitches of satins with bands or a lean. The font packages are the same as in v0.8.3. The browser trial has the same work (`trial/browser`, 6f9272b: about 57 MB to download). The practice build and the tag build passed on all three systems |
| v0.10.0 | 2026-12-29 | The open documented features ("The work after v0.9.0"): P25 to P35 (stitch control, functions at a stitch, lettering, the shop, appliqué, the work space, decorative stitches, special fonts, machine files, artwork, rhinestones, cross stitch, and the moving tilt view on the graphics card), Part 1 of P19 (Show Me, samples, Sew-out Problem, six tutorials) and the finished web version (P15, step 2, ADR 0395), with the audits. A new file version for designs that use new settings (ADR 0281). Five new font packages; the older packages are the same as in v0.9.0. The web page has the same commit (8cc486d6: about 20 MB for the first visit). The first practice build found two faults of the program (see "The work after v0.9.0"); the second one and the tag build passed on all three systems |
| v0.10.1 | 2026-12-29 | A small release after v0.10.0: all the font packages in one file (`shokujodx-fonts-all.zip`, 50 fonts, made by `tools/join-font-packages.py` in the release build), **On the Web** in the Help window (ADR 0397), and the note about the stops in the color count of a DST file. The stitches are as in v0.10.0, and the font packages are the same. The tests are in fewer programs, and CI has two jobs for each system. The web page has the same program since 2026-12-30. The tag is on 03cedc10; the tag build passed on all three systems. The practice build did not make the macOS package, because GitHub had no computer for it; the tag build made it |

## Review of 2026-11-18 and the next phases

After the audit of P16, a review of the project against the reference
product (the documents, the code, and the numbers of the public
repository). The inventory shows nearly all features as done; the gaps
are in depth and in proof. The owner decided the same day to make the
features that the program has better before it gets new ones.

**What the owner reported.**

- About five users tried the program; two sent files to their machines,
  and the files sewed well. Testers who used Ink/Stitch before report
  better results and an easier program, so the comparison with Ink/Stitch
  (open since P1) is closed.
- The owner has an industrial multi-needle machine for tests (a Tajima
  with 12 needles, all its hoops and a cap frame).
- Professional users will do their daily work in the program in place of
  a consumer embroidery product, and report where they cannot continue.
- The translations are for the comfort of users that the owner knows;
  their review by native speakers stays open.

**The gaps, from most to least important, and what is planned.**

| Gap | Planned |
| --- | --- |
| The stitches are proven on one home machine only | P17 Milestone 3: a test kit for the industrial machine, reports of professional testers |
| A machine file of another program becomes one plain fill; the native formats of closed-source programs cannot be read | P18: recognize runs, satin columns and fills; read and write Ink/Stitch files; outlines with a stitch file. Not planned: the native formats of closed-source programs (rule 3) |
| Thirty fonts, all converted by the program; small libraries of motifs, split patterns, stamps, borders and clipart; no text shaping | P17 Milestones 4 to 8 |
| A user of an old version does not learn of a new one; the packages have no signature | P17 Milestone 1 (update check); code signing continues (ADR 0062) |
| No window is checked automatically; texts in German and Japanese are longer | P17 Milestone 2 (pictures of the windows, development only) |
| The help is made (37 tutorials, pictures, Show Me, the sew-out doctor); it is not on the web, and there are no videos with a voice | P19 (done in software) |
| EPS and CDR artwork cannot be read | P18 Milestone 8 (import helpers; changed by the owner on 2026-11-20: the program reads EPS files, and a CDR file gives a message, ADR 0138) |

**Decided, no work.**

- More formats to write: no. All machines of the machine library have a
  format that the program writes, and DST is the format that users asked
  for most. A format is added when a tester has a machine that needs it.
- Sequins, beads, chenille, Schiffli and sending over a network wait for
  testers and public protocols, as before.
- The rule about the names of closed-source programs stays.

**Checked and good:** undo with shared snapshots (ADR 0004), the stitch
cache for each object, the engine crates with no UI, the same stitches on
all systems (ADR 0003).

## Sew-out tests of 2026-11-16

The owner sewed the test kits of P1 to P14 on the Topaz 20 (the weekend of 2026-11-14) and cleared all the exit tests on that machine. The tables of exit tests in this file, the phase table of the spec and the plans say so.

Still open, because they need other people, machines or systems:

- Tests with users: P2 (a new user digitizes a patch in 15 minutes), P3 (five test users), P10 (the patch test on Windows, macOS and Linux, F1 and the help search with a new user, a screen reader, a review of the German, Spanish and Japanese texts by native speakers).
- Other machines: cap order on a cap frame and cutwork on a cutwork machine (P11); sequins, beads, chenille and Schiffli (P9 Milestones 6 and 7).
- Other systems and tools: the thumbnails after an install on macOS and Linux (P11); a phone app reads the barcode of a worksheet, and a cutter program opens a cutter file at real size (P8 Milestone 7, P13).
- Measurements and shop tests: the thread use against weighed spools (P11); the quotes and run times of real orders with a shop tester (P13). The comparison with Ink/Stitch (P1) was closed on 2026-11-18 ("Review of 2026-11-18").

## Owner requests of 2026-11-20: the icon and the stitch player

- **A simpler icon.** The logo of the software of the owner's shop (a
  purple star in a hoop, with a needle and a thread) is the icon now
  (ADR 0140): `data/icon/icon.svg`, and `tools/make-icon.py` makes the
  pictures from it. Open: the license of the logo (its maker and the
  owner).
- **The stitch player with the 3D look.** The 3D look came seconds after
  the needle, the player was jumpy, and a rectangle of the flat look
  showed for a frame when the tiles changed. The tiles now follow the
  needle as fast as they can be made, and a tile keeps its picture until
  the new one is there (ADR 0126, the note of 2026-11-20). With the
  measure `stitch_tiles::tests::player_budget`: 0.02 s behind the needle
  at 200 stitches a second (2.1 s before), 0.14 s at 2,000, and no frame
  with a rectangle of the flat look (28 of 470 before). The owner checked
  it at 1,000 and 5,000 stitches a second.
- **Slow and flat after a drag of the player slider** (owner report, the
  same day). After the light by hand and a drag of the slider back and
  forth, the view was flat and slow for a minute after the close of the
  player: the tile threads gave thousands of results of steps that no view
  showed any more, and the frame took them 24 at a time. Now such results
  are not kept, and a tile that many changes reached is made again all,
  not in parts (ADR 0126, the second note of 2026-11-20). On the owner's
  design: all tiles 0.5 s after the close (21 s before).

## Owner list of 2026-11-16 (v0.2.1 and v0.3.0)

After v0.2.0 the owner sent a list of changes and a start bug (the program showed nothing on a friend's PC). The work is in six stages: the start bug and the installer (v0.2.1), first start and saved preferences, endless drag, sketch changes, bold, italic, underline and stacked lettering, and a machine library. See `docs/design/v0.3-plan.md`.

### Audit of the v0.3 work (2026-11-16)

The audit of Stages 1 to 6 and the IP review of the release (the rules of the review of 2026-10-26: no names of closed-source programs, the trademark notes, the third-party list, a scan for secrets, the install documentation):

- Fixed: Align and Space Evenly moved the objects of one sketch once for each selected object (a sketch and its objects move together, ADR 0097); the objects of one sketch are now one unit. The lettering kiosk turned on Thread Look in the saved View options; the kiosk options are no longer kept. A panic of a background thread before the first frame started the program again with another renderer; only the main thread counts now. In My Machines, the format for new files follows the selected formats.
- Clean: no names of closed-source programs (Blender, FreeCAD and SolveSpace are open source), no secrets or personal data in the new commits, `THIRD-PARTY.txt` is current, and the code builds with Rust 1.95 (the `rust-version`).
- Docs: the README has the v0.3 features, the upgrade and start notes and a repaired install table; the spec has the machine library and a roadmap row for this work.
- Passed (owner, 2026-11-16): endless pan with a real mouse, the My Machines window. Passed (owner, 2026-12-08): the start test on the PC of the owner's friends. The installer removes the older version before it asks to close a running ShokujoDX, so a Cancel at that question leaves no version installed (install again to fix).


## The audit of the joined work (2026-12-28)

P34 (artwork, rhinestones, cross stitch), P35 (the graphics card draws the
moving tilt view), P19 (the help) and P15 (the web version, now a part of main,
ADR 0395) came together in main. Each phase had its own review. This audit
looked at the parts together, in the real page (Chromium, Firefox and WebKit)
and in the tests of the desktop program.

**Fixed.**

- **Ten of the 37 lessons stopped on a phone** (badge, lettering, fonts,
  Japanese, rhinestones, cutwork, sketch and others). A phone starts in simple
  mode; the lesson turns it off, and the panels that came back went in front of
  Object Properties: the lesson did not find its field, and **Put It Right**
  went in a circle. The panel in front stays in front now, and Put It Right
  brings Object Properties. The phone tests of the lessons start in simple mode
  now, and a second one has another panel in front at each step.
- **Try It worked on the design of the user**, when the font of the sample was
  still on its way (web version): it selected the top object of the open
  design, and the sample opened later with nothing selected. It waits now.
- A lesson counted "Open the start design" as done while the font of that
  design was on its way.
- A sample that waits for its font opened later over other work: another
  sample, another tab or a lesson. It goes away now, with a message.
- After a font did not come (no internet), a second click on the sample said
  for good that the font is on its way.
- **Download for Offline Use** deleted the help pictures of the other
  languages, and after a change of the language the window still said that all
  parts are here.
- **Export Outlines, Cutter File and the export of a thread chart** gave only
  the first type of file in a page (SVG), because a browser has no list of
  types. The page asks for the type now (`dialog::save_then`).
- The three save buttons of the stone template are in one row at 390 points, in
  each language.
- `release.yml` had no smallest rights for all its jobs. The comments of
  `web.yml` and `help-site.yml`, and ADR 0387, told of a branch of GitHub Pages
  that does not exist: the site goes there as one file, so the website of the
  help must be in it (`target/web/help`).
- Documents that did not agree: the state of P15 and of P34 to P36 in
  `SPEC.md`, P19 in the table above, the plan and the list of open work.

**Measured.**

- Commands in the page (`p15-commands.md`): 440, of which 376 work, 11 ask for
  a file, 8 give a download, 2 are for the desktop only, 43 are off with all
  the test designs, none fails. The first table had 128 that were off: sketch,
  hoopings, stones and cross stitch have their designs now.
- Machine files from the page against `emb-cli`, stitch for stitch: the three
  designs with hoopings (50 files in zip files: DST, PES, VP3, EXP, JEF) and
  the four designs with stones or cross stitch: the same; only the time and
  the name in a header are different.
- All eleven artwork files (two DXF, CGM, EMF, EPS, PDF, SVG, AI, SVGZ, WMF, PLT)
  open and import in the three browsers.
- The stones of each shape: the picture of the graphics card and the picture at
  rest are the same within the limits of the other designs (they are in the
  tests of `tilt_card` now).
- The desktop program: 121.0 MB before the four parts, 127.1 MB after them; the
  web version makes 0.02 MB of that (code 3.9 MB, help pictures 0.8 MB, the
  texts of the help and of the languages 0.3 MB, other data the rest). The state
  and the first frames of the program take 40 ms, as before. No new crate is in
  it.

## Audit of P15 (2026-12-28)

After the eight milestones of step 2 (`p15-plan.md`, ADR 0390 to 0394): the
change read again, each command run in the browser (`p15-commands.md`), and the
tests in Chromium, Edge, Firefox and WebKit.

**Fixed.**

- Picture to Design still stopped the page: its previews made their own
  threads, which a page does not have. They are tasks for the worker now, and
  the preview of the worker is the same as that of the desktop.
- Finish of Picture to Design took the picture while a cut-out went on: a page
  would have stopped for good. Finish waits.
- The check of a large stitch file stopped each change for 0.4 s. It is a task
  of the worker for files with more than 20,000 stitches.
- The Fonts window read three fonts in one frame (0.5 s). A page reads one.
- The program in Japanese showed a box for each character: a page has no font
  of the computer. A Japanese font comes when it is needed (ADR 0394).
- The browser took Ctrl+D, Ctrl+F, Ctrl+K, Ctrl+U and the keys of the zoom.
- Delete All left the fonts that came, and an open second tab kept the files.
- Buttons that show a folder of the computer did nothing: they do not show in
  a page, and Scripts has **Add a Script** there.
- A message showed the inner folders of the page ("/Downloads/...").

**Measured** (Chromium, a design of 120,000 stitches, with other work on the
computer; the longest time with no answer of the page, ms).

| Work | Trial | Now |
| --- | --- | --- |
| Open, 3D look | 691 | 547 |
| Move all objects | 1654 | 330 |
| Move one object | 504 | 233 |
| Tilt View | 2421 | 130 to 348 |
| Fabric Shows Through | 2900 | 238 |
| Fewer Color Changes | 540 | 157 |
| Quicker to Sew | 516 | 149 |
| Recognize Objects (large stitch file) | 1978 | 446 |
| Lettering from Shapes (usual design) | 8919 | 70 |
| Fonts window | 537 | 135 |
| First download (gzip) | 60 MB | 30 MB |

The goal of 200 ms is reached for the long work. What stays is the picture of
the 3D look: its tiles are made on the page in steps, and in the first frames
of a page, or on a computer with much other work, a step takes longer.

**The second look** (a reviewer who did not write the phase; the trials are
`tools/web-faults.mjs`; each one failed before its fix. The last points come
from reading the code). What could lose or
damage work comes first.

- With no more room in the browser, Save gave nothing at all: no file in the
  browser and no download. It gives the file now and says why.
- With a full storage, the message for it could stay away: a write that began
  before the one that failed ended after it, and all looked good.
- Import All could stop in the middle: some designs were the new ones, some the
  old ones, and the page kept nothing after that. It takes all or nothing now. A
  file with an entry named like a folder stopped it too.
- Import All lost the open designs that were not saved. They come back now.
- Delete All that failed: the page kept nothing after that.
- A browser can end the connection to the storage (Safari does it to a page in
  the back). The page kept nothing after that; it connects again now.
- A page that was in the back and showed again wrote a session with no designs.
  If the tab stopped before the next backup, its designs did not come back.
- A tab that read a change of another tab could take back its own newer change
  (13 of 60 times in a trial).
- Two quick saves in one file of the computer could end in the wrong order, and
  a new design with the name of a deleted one was saved in the file of the
  deleted one.
- A worker that did not start, or stopped: the canvas kept old stitches with no
  word, and Recognize Objects never ended. This also came to an open page
  after an update. The page does the work itself, or says it.
- Behind the window of a long job, the keys changed the design (Delete), and Stop
  waited for the job before.
- A network with a login page gave this page as the font: the browser kept it,
  and the font never came. It is asked again now, with a message.
- Lettering Kiosk: with a font on its way, an order had the name of the customer
  before. The order waits for the font. (Monogram, Font Sheet and the text
  panel said "not on this computer" for such a font.)
- A check or a 3D surface that stopped with an error was tried again in each
  frame, and the check of a machine file then said nothing.
- A link to the page could open a design of another site (`?open=`). Only files
  of the site of the page open.
- The workflows take one version of Playwright, and CI can only read.

What the second look tried and found right: the settings of the trial stay; the
DST and PES files of the 98 designs of the test corpus have the same stitches as
those of `emb-cli`, asked for in the first moment after the design opens (95 of
them; three are in hoopings, one zip file, not compared); 125 of the 128
commands that the table has as "off", with designs that fit them (not tried:
Back to Original, Combine Appliqué, Split Lines); the pictures at three sizes, in
3D and flat, and in Japanese.

**For the owner, on real devices** (WebKit on Windows is not Safari).

- iPhone and iPad (Safari, and from the Home Screen): a design is there after
  the page was closed; Save gives a file in Files; File > Open takes a file of
  Files and a photo; text input with the keyboard of the device, also Japanese;
  the Apple Pencil draws and the palm does not; an iPad with a keyboard; no
  internet after Download for Offline Use; a design of 50,000 stitches or more
  does not make the page load again.
- Mac (Safari): save, open, copy and paste with Cmd, and the zoom of the
  trackpad.
- Android phone or tablet (Chrome): the same list, and Fonts of This Computer
  does not show.
- After 8 days with no visit in Safari: are the designs still there, with the
  page on the Home Screen?

## Audit of P34 (2026-12-28)

After Milestones 1 to 4 of P34 (ADR 0360 to 0366): a probe with random input
(`crates/emb-cli/tests/p34_probe.rs`: 3,000 designs with stones, of which 380
had a wrong value and did not open, 3,000 drawings with gradients in five file
types with damaged copies, and 2,000 charts with 30 steps each), a review of
the code, a comparison of old
designs with the program before the phase, and a look at pictures of the
windows, the sheets, the 3D view and the chart.

**Fixed.**

- **To Single Stones** lost a stone that the user had put over another one.
  "Remove overlaps" of the object goes off then (ADR 0363).
- **A huge gap** of stones in a damaged file opened, and the stones were at
  no real place. The gap has the limit of all lengths.
- **The PDF of a template** with two stones that are very far apart made
  millions of sheets. With more than 500 sheets it has only its key page, and
  a text there says why.
- **The hole of a heart** had a cut of 2 mm at its tip (Milestone 2, ADR
  0364).
- **Select Cells**: a mirror of an even block made an empty undo step. A move
  made new objects, so the cells lost the settings of their object. A move or a
  turn onto a locked color lost the cells that were in its way: now it does not
  start, and a message says why.
- **The brush** painted with a locked color in a new object. It gives the
  message now.
- **Texts.** The names of the two stone fonts were too long for the properties
  in German and Spanish.

**Old designs.** 1,500 random designs with only the settings of before
(stones, artwork, cross stitch; turned and scaled) gave the same project, the
same stones, the same SVG, DXF and PDF template and the same stitches as the
program before the phase. No old golden snapshot changed.

**The independent review** (2026-12-28). A second reader, who did not write the
phase, read the code, wrote trials for each part and looked at the pictures. Each
fault has a test, if the text does not say more. The repairs of the readers, the
moved fill, the pulled stone, the holes, To Cross Stitch and the locked color
were taken out for a trial, and their tests failed.

- **Changes of single stones went away when a fill moved.** A fill lays its rows
  from a fixed place. After a small move, all changes of a fill were lost or were
  at other stones. The rows go with the shape now (`Bling::rows_at`, ADR 0363).
- **A single stone that the user pulled over another one vanished**, and the drag
  stopped. It stays, with the red mark (`StoneEdit::placed`).
- **DXF**: lines and arcs that meet at 1/8 inch and at other places with many
  decimals did not join, so a shape stayed open. A block with another case of its
  name, and a missing block, were lost with no message. A small file with an
  empty block in many rows took hours.
- **PLT**: a file with a scale and no paper size had a wrong size with no
  message; the paper size `PS` was not read; the arcs `AT` and `RT` were lost;
  pages came on top of each other; the second part of a polygon had one point too
  many; a pen width for a later pen was lost; a file of 150 kB took 560 MB.
- **CGM**: reversed arcs, and marks with no message, were lost.
- **PDF and SVG**: a gradient with 100,000 colors, or many shapes in groups, made
  the import take minutes.
- **The template**: a clearance larger than the gap made holes that run into each
  other, with no message. **Replace** also wrote over files that its question did
  not name, if the design had changed in the meantime.
- **To Cross Stitch** removed a shape that is smaller than one cell. On locked
  cells it gave the wrong reason.
- **A locked color** was used when no thread was selected.
- **New stone letters** lost the changes of single stones with no message. The
  message is there now.
- **Speed** with 20,000 stones: a move of all stones took 0.4 s and takes 0.04 s;
  a frame with hearts took 0.1 s and takes 0.04 s. A thin shape of a kilometer
  made a fill that did not end.
- **Edit Stones** in German: the last button was past the end of the property
  bar at 1366 points (seen in the picture).

**The second part of the review** (2026-12-28) tried what the first part left
out: stones with groups, colorways, copies and other designs, machine files, the
3D look of each shape, scripts and agents, more than one grid, and 3,000 old
designs against the program of before P34 (the project text, stones, stitches,
templates, worksheets and pictures are the same). It found:

- **A fill of rings** with changed stones got other stones after a turn or a
  mirror. The rings keep their turn now (`Bling::rings_turn`, ADR 0363).
- **Merge Colors** counted rhinestones, artwork and sketches as colors, so it
  left color changes that it could remove (a fault of before P34). The Sequence
  panel counted them, too. What does not sew keeps its place now.
- **No message said that a machine file has no stones.** Each window and job
  that writes files says it now, with the number of stones.
- **The 3D look** made drops, triangles and hearts too low: the height came from
  the middle of the box of a stone, and not from its widest place.
- **The eraser** went on in another cross-stitch grid when it took the last cell
  of its grid away. **Select Cells** changed the cells of a box that did not show
  when an object of another grid was selected.
- **Scripts**: `p.turn_deg = 30` was an error, because the setting was not in the
  map yet. Cells in another order, or two at one place, broke a cross stitch.
- **Help**: To Fill makes 6 colors at most from a gradient. The topic did not say
  it. The other changed topics are right in the four languages.

Trials with the repairs taken out show that the tests find the faults, also those
of PLT, CGM, Replace, the SVG groups, the long fill and the message for new stone
letters.

**Open.** See "Artwork, rhinestones and cross stitch" in `open-work.md`.

## Audit of P19, Part 1 (2026-12-28)

After the nine milestones of Part 1 and the six new tutorials (ADR 0380 to
0388): the whole change read again, random damage to the bytes of lesson
files, each lesson in the four languages with its pictures, the website in a
browser (also as wide as a phone), the manuals in a PDF reader, and pictures
of the windows on small screens and on phones.

**Fixed.**

- **A lesson that did not go on.** In Japanese on a laptop, a click on
  **Next page** made the number before the button wider, so the button moved,
  and the lesson did not count the click. It was a fault of Part 2 that the
  movies found. The lesson now knows where the mark was in the last frames.
- **A lesson that went too far.** The text of an open Lettering window is in
  the design before the user adds it. The lesson of the badge took it for the
  result of **Add Lettering**, and went past that step. While the window is
  open, its text is no result.
- **Parts of a window that open** (Rows, Effects) did not tell the screen
  reader if they are open, so a lesson could not ask for one.
- **Sew-out Problem** showed the corrections of one design after a change to
  another tab. The corrections now know their design. A line for one object
  has a text of its own ("1 object", not "1 objects").
- **The list of questions** did not know a question with two spaces, or a
  very long one, as the same question: **This Is Not the Answer** stayed.
- **Put It Right** did not put back the Arrangements and Sew-out Problem
  windows.
- The painter of the test pictures did not repeat a texture: a checked fabric
  showed one check.
- Words in the search that looked like names of tools of another program
  went out.

**Sizes.** The program gets 0.8 MB of pictures and 0.2 MB of texts. The
website has 218 MB: 107 MB of movies (148), 56 MB of manuals (four, of 228
to 247 pages) and 40 MB of sample pictures.

**Not proved here:** what needs people (`open-work.md`, section 3), and the
CI job of the website, which did not run yet.

**The independent review** found more, all fixed:

- **Show Me** marked the wrong thing when two things have one name. On a
  phone, Help, Show Stitches and Show Artwork got the mark on their tab. **New**
  and **Save** got it on the small icon beside File, off the screen of a
  phone. In German, Spanish and Japanese, Center, Middle, Bottom and Down
  changed places. The place of a button is kept by its command now (ADR 0380).
  Undo and Redo did nothing with Show Me.
- German and Japanese had one word for the alignments Center and Middle, so
  the help said "Mitte und Mitte". They have two words now.
- **Sew-out Problem**: letters of fills were checked as columns; small letters
  got the advice to use more underlay, which makes them worse; a stitch file
  got advice that it cannot follow (its fabric, Fix Stitches with no stitches
  to fix); a correction changed values that were right; puff got the advice to
  split its stitches, which cuts the foam wrong; the list of corrections kept
  one that Undo took back; the page of threads between the parts did not know
  the trim gap of the design, and it showed its advice with no such gap.
- **The badge tutorial** did not go on when the user typed a text of their own.
  It also asked for letters of 6 mm in a font for 8 mm and more, so its result
  had a warning. The monogram and the correction of a letter had the first
  fault too. A test looks for both now.
- **A badge**: a push of Enter after the middle text moved that text up
  (a fault of P27). Empty lines at its ends do not count now.
- **Samples**: String, Corners and Badge text had warnings in Design Info. A
  sample has none now (Tartan has its trims by design).
- **The search of the help** had no answer for a typing error ("aplique",
  "undrelay"), for a text with no accents ("tamano", "groesse") or for the
  spelling "stabiliser", and "Next", a list of links, was often the first
  answer (ADR 0384). The website has the same.
- **A lesson of a stranger** with 200 kB of brackets took more than three
  seconds to read, in a test build. The reader takes linear time, and the text has a
  limit. Such a lesson could also ask for Dark Mode, Import Chart, the keys of
  the sketch and Reset Panels, which change the settings (ADR 0385).
- **The website**: the page of the stitch types loaded up to 15 MB of pictures
  for a phone, and each page loaded the index of the search (1 to 3 MB). The
  keyboard and a screen reader came through the list of all topics before the
  text. Nothing said that the help can be newer than the program of the
  reader (ADR 0387). The website has 165 MB now, not 218 MB, and a manual
  9 MB, not 14 MB.
- The privacy text and the topic of the options did not say that the questions
  with no answer stay in the settings. The topic "Write your own lesson" did
  not say how Notepad saves the ending.

The website was opened in Chromium, Firefox and WebKit, 1280 and 390 points
wide, light and dark, in four languages: 72 pages with no error, no request to
another server, and a movie only after a click. Its 37,781 links have no dead
one.

## Audit of P35, Milestone 2 (2026-12-28)

The moving tilt view on the graphics card (ADR 0371): the picture of the card
against the picture of the processor (10 designs, up to 7 lights, 3 points of
view), the change to the picture at rest for all designs of the view bench, forced
faults, the mouse in the drawn view, and a read of the changes. All of it ran on
four adapters (NVIDIA with Vulkan and with OpenGL, an integrated AMD adapter, and
the software adapter for the compare).

**Measures** (a view of 1600 x 1000 pixels, a turn, the median in ms; before is the
light and the picture with half of the pixels on each side):

| Design | Before | NVIDIA | AMD, integrated |
| --- | --- | --- | --- |
| Letters, all | 38 to 64 | 0.7 | 24 |
| Letters, near | 64 to 93 | 1.6 | 25 (one ray) |
| High foam, all | 42 to 67 | 2.4 | 38 (one ray) |
| High foam, near | 88 to 161 | 10 | 38 (one ray, half of the pixels) |
| 147,000 threads, all | 44 to 52 | 0.5 | 7 |
| 920,000 threads, all | 51 to 72 | 0.4 | 7 |

At the moment of the change, the mean light differs by less than 0.6 % in each
design, and areas of 16 pixels by less than 3 %. The limits of the test are 1 %
and 4 %.

**Fixed.**

- **Lace.** A thread with no fabric under it was dark in the picture of the card.
- **The mean of the rays** was in the colors of the screen, so the moving view
  was up to 4.7 % darker. It is in linear light now.
- **High designs.** The limit of the steps of a picture left foam from near to the
  processor, also with a fast card. The time of the first pictures gives the
  limit now, and a card that is not fast enough draws a smaller picture.
- **Large designs** were a fault of the card: after three of them, no other
  design was drawn. They are no fault now.
- **Close** in the tilt view took the picture away that the same frame showed.
- **The second view** (two designs side by side) kept the memory of the card.
- **The setting** was gray with the thread look off, but the tilt view works then too.

**The program itself** (its window, NVIDIA, a design of two colors, Turn by itself): the
picture of the card from 0.23 seconds after the first move, 17 ms between two
frames (the speed of the screen) and 19 ms at most, the picture of the processor 0.4
seconds after the stop, and nothing on the card after Close.

**Found, and not a part of P35.** The heights of the 3D look grow with no limit
where rows of stitches lie nearer than about 0.1 mm to each other (more than four
times the usual density) over a large area. `open-work.md` (section 5) has it.

### The independent review (2026-12-28)

A second reviewer looked for faults with frames drawn as the program draws them
(starts and stops, another size of the window, the zooms 1, 1.25, 1.5 and 2 of the
system, lace, another tab), with forced slow pictures, and with 53 changes of the
program of the card, one at a time, to see if the tests fail.

**Fixed.**

- **The view stopped at the last picture of the card** when the light, the design
  or the size of the window changed in each frame just after a move (a drag of the
  light, for example). Each frame also started a thread for a picture that no frame
  showed. The processor draws now at once.
- **A good card went off for ever.** One picture of more than 250 ms was an error
  of the card, and three of them (or three busy moments in a day) put the card off
  until the next start. Such a picture is a slow one now, a surface gets a new try
  after 20 seconds, good pictures take the slow ones away, and the card draws all
  rays again when it has time.
- **Another tab.** After a change of the tab in a turn, the card drew the design of
  the tab before for a moment, and its memory stayed.
- **Lace** was brighter at its edges in the last frame of the change to the picture
  at rest: the clear pixels showed the last picture of the card.
- **The test that ties the two programs** did not fail for 17 of the 53 changes (the
  highlight and the shadow of the second light, the glints, the second color of a
  fabric and others): the limits were means over the whole picture. It has the worst
  area, narrow limits, and fabrics with a second color now, and fails for 14 of
  those 17. The three others change nothing that shows: the start of the tone curve
  (its knee is at 1), and two small parts of the light where threads cross.
- **No adapter in the CI** was not visible. The tests write "NOT TESTED" now, as a
  warning on the page of the run.
- **The heights of a very dense design** had no limit (7e20 mm at 70,000 stitches of
  the synthetic design, infinity at 100,000). The cause: the lift of
  `surface::bend` can be higher than the highest point under the stitch, and each row
  got it again. A stitch over 8 mm does not get it now. All snapshots are the same.
- **Texts.** The help says what the Turntable of a product is, its topic is found with
  the new words in all languages, and ADR 0371 does not name the view filter and the
  player (the tilt view has never used them).

**Right.** The place, the size and the light at each moment, no work at the start and
at rest, errors in their scopes, the loss of the device, the setting with the
Thread Look menu in four languages, no code of the trial. On the small AMD adapter the
longest picture was 130 ms (high foam, heights ×10, 75°, 2560 x 1400 pixels).

## Audit of P35, Milestone 1 (2026-12-28)

The trial of the 3D view on the graphics card (ADR 0370,
`p35-trial-report.md`): the look against the view of today on four adapters
(NVIDIA with Vulkan and with OpenGL in the limits of WebGL2, an integrated AMD
adapter, and the software adapter), an empty design and a design of 1 km, the
window with each renderer, and a read of the changes.

**Fixed.**

- **OpenGL.** The program read a depth texture, and OpenGL does not permit it.
  The height is also a color now.
- **Tilt view.** The fabric had a thick edge, and the foot of high parts was
  gray.
- **Quilting.** The loft at 4 pixels for each mm made lines. It has 8 now.
- **The window.** The light of the fabric did not change with the height of the
  light. A slow adapter made seconds of work for each turn: it has less
  detail while the view moves. A design with no fabric color showed no fabric.
  After a design that is too large for the card, no other design was drawn.

**Known limits** are in `open-work.md` (section 5).

**The standard view** has no change: the snapshots of `view_bench` are the same.

## Audit of P31 (2026-12-27)

After the seven milestones (ADR 0320 to 0327): the change read again with
the list of the lessons of the audits before, and probes with random input
(`crates/emb-cli/tests/p31_probe.rs`). The probes were 600 random old designs
compared with the program of before the phase (all the same to the bit),
30,000 random designs with the new settings (sewn, saved, mirrored and cut
in hoopings), 30,000 files with wrong numbers, and a fill of 400 x 300 mm of
each type with each new setting.

**Fixed.**

- **Blends** (ADR 0327): the travel of an object below went under a layer of
  a blend as if the layer covered it, also where the layer has no rows. Such
  a layer, and the density profile of a curved fill, cover nothing now.
- The rows of a motif fill that a blend leaves out turned the needle path
  around: the thread went back through the shape. The needle goes there and
  back by the rows that sew.
- Column fills: a layer that starts away from the end of the shape went there
  with one long stitch.
- A new blend in the place of an old one removed a locked layer. The program does
  not make the blend and says why. Linked objects make no blend.
- A mirror or a half turn of an offset, a spiral or a circular fill turned
  its blend inside out. The rings keep their order.
- The accordion spacing of a fill did not go with the shape in a mirror or a
  half turn (a fault of before P31). It does now; only the command changes,
  so a design that is opened sews as before.
- **Damaged files**: the center of a circular fill, an offset or a spiral
  1 km from the shape, and a motif with a point far away, took up to 80
  seconds. The center goes at most 3 m away, and only the rings that come to
  the shape are made. (A circular fill and a motif of before P31 had it too.)
- **My Assets**: an import wrote over a motif, a pattern, a stamp or a blend
  of the user with the same file name. The new one gets a number.
  After the audit, the owner decided the same for templates, fonts, thread
  charts and clipart, and for a name in the file (ADR 0328).
- **Windows**: the Blends window with many layers was higher than a small
  screen. The values of the hand look were cut off in Spanish and Japanese at
  1366 points.

**Not checked.** No sew-outs. See `open-work.md`, section 5.

**The independent review** (ADR 0329) found more, all fixed:

- Another blend, or **Make 100 %**, changed or deleted other objects of the
  group of a blend. The layers have an identity of their own now.
- A turn or a mirror put the density of guided and Florentine fills on the
  wrong side.
- **Carve Drawing** deleted objects that gave no lines. They stay, and the
  message names them. **Bend Rows** took one part of a line with several
  parts and deleted the rest; it asks for a line of one part now.
- **Place Motif** kept the start of a drag after a pinch, Escape or another
  design, and took cording and repeats from the current line.
- The blend of a column fill started again in each section, and that of a
  curved fill in each hooping.
- **Fill Between Lines** had up to three layers in long arcs and where lines
  cross, and it went on top of what was on the lines.
- A tatami fill with a density profile got file version 2 with no need.
- A motif of the user with more than 4,000 points did not show.
- The knife cut one layer only, and another blend for one piece deleted the
  other piece. The gradient started again in each piece.
- **My Patterns** and **Motifs** kept the place in the list, not the file: after
  Rename, Delete took another item, with no question. They keep the file, and
  Delete asks with a second click.
- Copy Properties copied stamps and the rows of a blend from column to column.
- A linked piece lost its stamps, its center and its rows when the object that
  cuts it moved (stamps and centers: a fault of before P31).
- Another stitch type, Convert, Weld and Flatten made two full layers, or a
  half open one, of a blend.
- Another blend lost the stops, the trims, the notes and the objects inside the
  other layers.
- A new column type lost the stamps, the jagged edge and the hand look.
- A drag that ends where it began left an undo step (also with Select, before
  P31).
- An agent could give a cord 1e300 mm wide, and it could not set the cord, the
  pattern layout and the hand look of an object that had their standard
  values.
- One straight line that is longer than the hoop was not cut by Auto Layout (a
  fault of before P31).
- The cord was not in the hoop template, the views of the hoopings and the
  second design; the flat picture drew the first line on the cord; the
  worksheet did not count the pieces of each hooping.
- A quote with no prices had the total -0.00.
- A new stitch type for one layer of a blend that cannot share rows sewed two
  full layers, and the other commands did not see this layer any more.
- **Convert to Appliqué** and other commands counted the layers of a blend that
  is one object now.
- An import of the same item, with other upper and lower case letters in its
  name, made a second item.
- The pieces of a linked column got the settings of the first piece when the
  link made them again.

## Audit of P30 (2026-12-27)

After Milestones 1 to 5 of P30 (ADR 0310 to 0317): a read of the change of
the phase, a probe with random and with wrong settings
(`crates/emb-app/src/p30_probe.rs`), a comparison with the program before the
phase, a sheet with all shapes as stitches, and the pictures of the windows in
four languages.

**Fixed: faults of the phase.**

- A distance or a spacing of Offsets that is not a number stopped the program
  (only a script or a damaged file can give one). It makes nothing now, and
  the widths of the new tools have limits (ADR 0315, 0317).
- Trimmed offsets joined the areas of all objects above for each object: with
  many objects the preview held the window. Each area joins one time now.
- The lines beside a line had a point for each flat part of a curve. They are
  curves with few nodes now, so the user can reshape them.
- Copy Again took a move in another tab for a part of the way of the copy,
  when the objects there have the same numbers (ADR 0313).
- The preview of a line with sections showed straight sides also for curves.
- The property bar got 4 points higher with the new choices, so the canvas
  jumped at a change of the tool. The choices are lists now.
- Two commands of the View tab had the icon of another command, and the help
  named two places that are menus, not commands.

**Measured.** The probe: 4000 random designs with four works each, half of them
with wrong lengths. After each work the numbers of the objects, the
functions at a stitch and the links are right, the project file reads back to
the same text, one undo gives the design of before, and no step is without a
change. 200 random drawings give the same DST, PES, VP3, JSON, project, sheet
and Ink/Stitch files as the program before the phase, to the bit, also after a
script that moves, turns, scales, outlines and shapes. All files of the test
corpus are the same. No old golden snapshot changed.

**The independent review (2026-12-27).** It found 3 high, 8 middle and 10 low
faults, and all were real. Each has a test. The largest: the Ref Line window
stayed open at a change of the tab and then changed the other design; a key
that a user had moved ran the command of its neighbor (Ctrl+Shift+S saved over
the file); Previous View had lost its button. A test now looks at the drawn
ribbon for the button of each command. The test of the clipboard also read the
real clipboard of the computer; tests do not do that now.

**After the merge of P33.** The switches of the warnings know the notes on the
machine files (ADR 0312). A cut of the borer outside a design's one hoop was
only in Design Info and the export window; the jobs, Send to USB, the email and
the Output Design window tell it now too. The new commands had taken the names
of the Copies and of the Appliqué panel on a full HD screen: Ref Line and
Section Line have shorter names, Section Line is in the Decorate panel, and a
test measures the two tabs. New tests: the time of trimmed offsets with 400
objects, and the preview of a section line.

**After the merge of P32.** New tests: the locked kiosk runs no key of the user,
no Copy Again, no reference line and no drag that copies. A text in two colors,
letters of fabric, a piece with a picture and frame-out, a monogram with
ornaments, a locked object and an object inside another one keep their
threads, pictures and functions in each arrangement, in Duplicate and in Copy
Again, and the copies sew in hoopings. The zero of the rulers changes no
machine file, no sheet and no script.

**Milestone 6 (2026-12-27).** Two designs side by side, and both can be
changed (ADR 0318, 0319). Each of the 250 fields of the program state is in a
list that says what it does when the active design changes. This found faults
that were there before, with two tabs: Before and After drew one design over
another one, and some windows kept a thread or a row number of the design
before. A random test makes presses, drags, keys and commands in both views,
and the design with no input stays the same to the bit. A frame with two
designs of 100,000 stitches takes 11 ms (one design: 7.5 ms).

**The review of Milestone 6 (2026-12-27).** Three high faults, all with one
cause: the program kept the places and the layout of the views from a frame
before. After Hide and Show of the side panels, a drag in the own canvas could
copy to a design that did not show, and Delete could empty a design that nobody
saw; at some window sizes the two designs changed places in each frame; and
the buttons of a touch screen could put the objects in a third design. The
places come from the frame that was drawn now, and each frame of the tests
checks them (ADR 0318, 0319). Drops beside the views, the scroll at the edge,
dropped files, the limit of the graphics buffer and the notice about another
thread brand are in the same change.

**Open.** The known limits are
in section 5 of `open-work.md`.

## Audit of P32 (2026-12-27)

After Milestones 1 to 6 of P32 (ADR 0340 to 0347): old designs against the
commit before the phase (4,600 random letterings, and 846 random monograms,
name sheets and typed keys: all the same), wrong numbers in each place of a
font file, a monogram and a collection of keys
(`wrong_numbers_in_the_files_do_no_harm`), the pictures of the windows, the
proof pictures of the fonts and of the collections, and a read of the changes.

**Fixed.**

- **Teams.** A team in a design with no column lost its names when the team had
  a column for the file name. Now the program asks for a column first.
- **The kiosk.** A monogram did not have the stitches for the fabric of its
  product. The second line went in the initials. A second order with the name
  of many others made the stitches again for each name that was taken.
- **Font test sheet.** The sheet of a two-color font sewed in one thread.
- **Special fonts.** Four fonts are not in the packages (ADR 0342).
- **Collections of the program.** The blocks had a point at one corner of the
  frame, and the frames of two keys touched.
- **File names.** A name such as CON, a name with a dot at its end and a very
  long name gave a file that Windows cannot write. Save each name wrote over a
  file with the same name.
- **Letters of fabric in two hoopings**: each hooping has its letters with
  their stops. This was right; it has a test now.

- **Letters that went away with no word**: the kiosk made "Ann" from "Anna".
  The Monogram window, the kiosk and Team Names now say which letters do not
  sew. A vowel point in a Hebrew text was a part of the letter before it, so
  the program did not say that it has no stitches.
- **The kiosk showed the fonts that the user made** to visitors.

**Fixed after a second review.**

- An ornament or a template with a two-color lettering made a design that could
  not be saved, and an ornament lost its stops, trims and slow parts
  (`emb_model::Loose`, ADR 0344).
- The kiosk said "Saved as" for a design with no stitches or larger than the
  hoop, and kept the message after a change (ADR 0347).
- Knockout did nothing for letters of fabric, and Break Apart refused them
  (ADR 0340).
- A write that failed in the middle left some old and some new files
  (`emb_geom::file::write_all`).
- Holes in the two-color letters, crossed covers of accents, a second color
  near the first one, and many trims in the shadow fonts (ADR 0342).
- A monogram lost the threads of the font at a change. Limits for the columns
  of a team, the bytes of a file name and all files of a zip file. Damaged keys
  are named. The test sheet has all letters of the font.
- Not a fault: Knockout of the outline fonts keeps the stitches outside the
  cut (`knockout_cuts_fabric_and_outlines`), and `emb-cli stitch` refuses a
  file of a later version.

**Open.** The check of the three scripts by people who read them, and the
sew-outs. The limits are in `open-work.md`.

## Audit of P27 (2026-12-27)

After Milestones 1 to 7 of P27 (lettering control, ADR 0290 to 0297): a read
of the change of the phase, a probe that puts random and wrong values in all
the new settings together (`crates/emb-cli/tests/p27_probe.rs`: a second
layout, the file, the stitches, a mirror with a turn, the Ink/Stitch
file), the comparison of 4,600 random texts in the 115 fonts with the
commit before the phase, and the 3D pictures of the words of each milestone
at a normal and a small size.

**Fixed: a fault of before.**

- A turn of a lettering counted two times for the rows of its tatami
  letters (ADR 0290).

**Fixed: faults of the phase.**

- Text in a font file (TrueType) that sews from right to left, or joins
  along the baseline, had the routes of the font at its first layout and
  the new routes at the next one: the layout asked if a letter has a route
  before the route was made.
- The search for the fewest color changes could take much memory in a long
  text. It keeps fewer states there. And with more orders of the same
  number, the lettering did not start with the thread of the object: one
  change more after an object with this thread.
- In Japanese, the Characters command had the name of the Lettering command,
  and the tutorial of lettering opened the wrong window.
- A change of the settings of several selected texts was not possible: they
  are in Object Properties for several objects now.

**Same as before.** The 4,600 texts have the same letters, the same file and
the same stitches.

**Independent review (2026-12-27, ADR 0298).** Fixed, each with a test:

- Letters lay over each other on a badge, in a fit by spacing and as upright
  letters: the space comes from the real shapes now.
- Commands for the order of the colors could add color changes when an
  object has more threads, and Team Names changed the thread for each name.
- The Ink/Stitch file and Break Apart had travel runs that do not sew, and
  not the sew order. Outlines and artwork had one color for all letters.
- A color change at a stitch took the threads of all later letters.
- Settings that an older program refuses or drops had file version 1.
- Very large numbers from a file or an agent gave a layout with no end, or
  filled the memory; a kept letter with no height stopped the program.
- Fields that did nothing for stacked text or for several texts are gone;
  **Take from Lettering** moves no letter; a list for Team Names can have
  texts of more lines.

**With P26 (2026-12-27).** After the merge, each with a test:

- An object goes through the commands for the order of the colors with the
  objects that sew inside it: the number of color changes that can go is that
  of the stitch plan (600 random designs, half of them with objects in
  objects).
- Team Names gives the threads of letters by their places (ADR 0297), an
  agent can set them, and a key of Keyboard Designs keeps them.
- Each setting that version 0.9.0 cannot read or would drop with other
  stitches gives file version 2, checked with the program of the tag v0.9.0
  (ADR 0281).
- Letters in more threads went through the worksheet, a batch, a USB folder,
  the email, a template, a style and appliqué, and a text in an object, an
  object in a text, functions in a text and Branching near a text: no fault.
- An agent that changed a text moved the kerning by hand to other letters: it
  stays with its letters now.

**Open.** The sew-out. The limits are in `open-work.md`, section 5.

## Audit of P25 (2026-12-26)

After Milestones 1 to 7 of P25 (stitch control, ADR 0257 to 0263): a read
of the whole change of the phase, a probe with random and with wrong
settings (`crates/emb-cli/tests/p25_probe.rs`), the 3D pictures of each
patch of the corpus design `stitch-control` and of the sheets of its kit,
and the pictures of the windows.

**Fixed: faults of before.**

- The angle of an underlay layer is relative to its fill, but a rotation of
  the fill turned the layer too (ADR 0258).
- The travel between the parts of a satin fill went across parts that were
  sewn, on top. This is for all column types and the flexi split. It goes
  round them, or to another part first, where that is better (ADR 0261, and
  the independent audit below). No snapshot of before the phase changes.

**Fixed: faults of the phase.**

- A pull compensation that is infinite gave a row with no end and a panic;
  one that is not a number is none now.
- The flat end of a mitre that is cut off was open at the outside: the
  stitches spread along the inside now.
- The overlap of the parts of a satin fill went on top of parts that were
  sewn, and the travel from there showed. An overlap goes only under a part
  that sews later.
- The first form of the new travel of satin fills put trims in a ring, and
  the test `svg_satin` found it: with the standard settings the travel
  crosses there, as before.
- Test swatches did not keep the length of the travel stitches of the
  design.

**Measured.** The probe: 400,000 random designs of one to four objects, half
of them with wrong values: no panic, no needle point that is not a number, no
plan over 2 s, two plans of a design are always the same, and a design is the
same after its project file. The other golden snapshots of before the phase
are the same to the bit.

**Fixed: the findings of an independent audit** (2026-12-27).

- The curve gap made short stitches on manual lines.
- Travel at an own margin of 0.9 to 1 mm went on sewn rows: on 546 random
  fills with straight rows, 322 mm showed at 0.9 mm; now 9 mm (3 mm at the
  standard margin).
- The new travel of fills of columns was worse in some designs. The way of
  before now stays unless a new one is better: of 14,093 random designs, 5,918
  change, none has more trims, and none shows more travel. The first form
  also had no limit of its time: a fill of 300 mm with 9 holes and an
  overlap needed 2.7 s; now 0.2 s.
- A travel margin of 0.3 mm was not the same as the standard.
- **Own layers** did not start with the layers of now for lines with a width
  and for lettering.
- The Ink/Stitch writer used the spacing for the thread for column types
  that do not have it, and gave no message for the row offsets of a
  gradient, for layers with other stitch lengths and for the repeats of a
  zigzag line.
- A mirror did not mirror the own offsets of rows, nor the underlay layers
  in the settings of lettering.
- Repeats with the hand stitch did not sew on the same needle points.
- Test swatches offered settings that change nothing for the object.
- Turning with one angle line or none kept a fill type that has no rows.
- The texts of **Jump** did not say that a long jump of a DST file is often
  a trim, and that VP3 has no jumps.
- Pictures: underlay for each section put long travel along the edge on top
  of the rows; the corner of the sheet longest-point was not sharp enough
  for its values.

**Left as they are.** The list is in `docs/design/open-work.md`, "Stitch
control". **Open.** The owner sews the kit
(`tools/make-sewout-kit-p25.py`, `out/p25-sewout`) or looks at it in the 3D
view.

## Audit of P33, second part (2026-12-27)

After Milestones 1, 2 and 6 of P33 (ADR 0333 to 0335): the whole change read
again, and probes with random input. `crates/emb-cli/tests/p33b_probe.rs`
writes a hash of each machine file of the 97 designs of the corpus and of 600
random designs in the ten formats of before: the files of the base commit and
of the branch are the same to the byte. Its second probe gives 600 random
designs random file settings (also wrong ones) and a borer, writes the twelve
formats and reads them back with no error. In DST, EXP, JEF, HUS, SEW and TAP
it also compares each needle point with the plan of the same settings (not a
DST file with the offset of the borer: `p33b_borer.rs` tests that). This first
version said nothing about the settings themselves, because both sides had
them. After the review the probe also compares with the plan of the standard
settings: the needle points are the same but for the empty stitches and for a few
stitches shorter than the shortest one of the machine, which go when no trim or
speed code is before them. With a longer shortest stitch no part of the design
is left without stitches. A shorter one is not compared: the lock stitches are
shorter, and the next object can start at another place. No thread shares a needle bar with the
borer. `tools/check-writers.py` reads the HUS and
the SEW files of the corpus with pyembroidery: 94 designs in HUS and 93 in SEW
have the same needle points and color changes. The tool cannot compare the 3
designs in hoopings (one file for each hooping), and one design has more than
12 colors, so there is no SEW file.

**Fixed.**

- The Machine Settings window was taller than a small screen when Machine Files
  was open, and its last settings could not be used. It scrolls.
- With no trims but one at the end, a design that ends with the borer got this
  trim. The borer has no thread.
- The offset of a borer stayed in the DST files of a machine of the user after
  a change to a format that has no borer. The window did not show it.
- The stitches of a design that became a design of their own lost the borer:
  the holes were a thread.
- The comparison of machines used the plan of the open machine for a design
  with a borer. The trims of the cut lines depend on the machine.
- A file setting of a later version made all of the settings of the program
  unreadable. It is left out now.
- An export of a design with too many colors for SEW said only that the file
  cannot be written. The window gives the reason before the export.

**Fixed after an independent review (2026-12-27).** `p33b_review.rs` has the
tests.

- A stop in a DST, TAP or EXP file has the code of a color change, but the
  needle sequence had no entry for it: the borer cut with the wrong needle, and
  each color after a stop had the wrong needle, also with no borer.
- A shortest stitch over 0.5 mm removed all lock stitches, and it made narrow
  satin sparse and left cuts out.
- A machine with no usable borer (one needle, a number over the count, a stop at
  each color change) still moved the cuts by the offset. DST gave no note. Now
  one rule decides, and the cut lines are not in the file.
- With a stop at each color change in TBF or U01, the borer was never selected.
- "No trims" in VP3 sewed long stitches.
- Send to USB from the library and Team Names gave no notes, and a file of the
  library lost the trims of its cut lines and did not get the shortest stitch.
- The export refused a SEW file with 12 colors that the writer can write.
- With the frame-out of P29: "No trims" also left out the trim before the frame
  moves out, a borer that a file cannot have took the move after it away, the
  offset of the borer was on that move, and HUS and SEW had the move with no
  note (`p33b_frame_out.rs`). U01 files gave a warning for an offset that they
  do not have.
- One wrong value dropped the settings of all machines. A machine of the user
  with settings hid all machines of the user in version 0.9.0.

**Read in the code or tested, no fault.** Export, a part of a design, Output
Design, Batch, team names, Send to USB, the email, `emb-cli` and the server for agents write
through one function, with the settings of the machine; files with no stitches,
with one stitch and with a jump of 3 m; streams of 200,000 bytes and codes of
16 bits; locked lines and undo; colorways, charts, a merge of colors and paste
with a borer; settings files with wrong values.

**Left.** The limits in "Machine files (P33, second part)" of
`docs/design/open-work.md`. No machine has sewn a file with a borer, a HUS file
or a SEW file.

## Audit of P33, first part (2026-12-26)

After Milestones 3, 4 and 5 of P33 (ADR 0330 to 0332): the whole change
read again, probes with random input (not in the repository), and pictures
of the windows and of the cut objects with the 3D look. The probes were
264 stitch objects of the corpus with random and wrong limits, 400 random
designs of satin columns, stitches and cross stitch in five hoops with the
four design rotations, and one stitch object of 301,000 stitches in 225
hoopings (0.6 s).

**Fixed.**

- **Recognition limits** (ADR 0330): with a longest stitch below the width
  of a satin or the stitches of a fill, all of these stitches were moves
  and went. Now only a long stitch that is alone is a move.
- **Hoops that turn** (ADR 0331): the worksheet of a position showed the
  field of all positions together (since ADR 0032). It shows the field of
  the position.
- **The cut between hoopings** (ADR 0332):
  - The parts of a column sewed in two directions, and the join showed as
    a change of the light. All parts sew from the start to the end.
  - The turns of the cross stitch rows made a line along the cut. The rows
    start at the cut.
  - A column with stitches longer than the field had a part outside. It is
    cut along its length.
  - On a curve the overlap of the outer rail went outside the field.
  - The underlay of a later hooping lay on the satin of the earlier one: a
    stitch across the split line now goes to the earlier hooping.
  - A stop after a column came after each of its parts in a hooping.
  - The warning for a part outside used the box of the part. In a round
    hoop and for a grid on a slant the warning was wrong.

**Found by an independent audit, and fixed** (the same day):

- A layout with one hooping sent the plain design to the USB stick, not
  turned and not centered. The email, Output Design, Batch Output and
  `emb-cli output` and `convert` wrote the plain design for each layout.
  All now write a file for each hooping (ADR 0331).
- An object that went whole to a later hooping could cover an object on
  top of it; a letter over the split line on a fill that is cut too, and a
  column on a slant. The hoopings keep the sew order, or a warning names
  the two objects (ADR 0332).
- The parts of a satin with bands and with stitches longer than the field
  took the band of their own width, so each band sewed at a wrong place.
- With a split line in the form of an S, a part of each stitch longer than
  the field was not sewn (9 % of the column of the test).
- In a stitch object, a short stitch over a cut could go over a trim, and
  the trim came before a later line.
- The help said that each object that fits one hooping stays whole. Fills,
  appliqué, vector objects and lines are cut. The comments of three hoops
  named programs; they say "support page of the maker".

**Checked, no fault.** Old project files, hoop files and settings files
have no new field; undo (the hoopings are made from the design); rails of
no length, crossed rails, coordinates of 900 m, join overlaps of 0, below
0 and 500 mm; in the 240 random designs with a layout that covers them
with 5 mm margin (small, round and Crown hoop), no part is outside its
field; each cross and each stitch is in one hooping.

**Left.** The limits in "Hoopings (P33, first part)" of
`docs/design/open-work.md`. No sew-out was made.

## Audit of the work after v0.8.2 (2026-12-17)

A check of the work after v0.8.2 (c8a8636 to f125361, "The work after
v0.8.2"): three reviews of the code (the columns for holes, the borders
and the middle of lettering in the engine; the requests of the testers,
the double-click on the wheel and the middle of lettering in the app;
the side panels and the Machine list, with the data of the machines and
the hoops), clippy with the Rust version of CI (1.100), and the rules of
the spec and the documents. Each fix has a test.

**Fixed.**

- **The wheel on number fields** (ADR 0241, audit): the end of a burst
  of the wheel ended the undo step of an open window (Lettering,
  Envelope, Clean Up, Simplify, Close Gaps and Quicker), so Cancel did
  not take back all of its changes; a value out of the range of a slider
  (lettering scaled to 200 mm on a slider to 150 mm) jumped to the end of
  the range; in the settings of lettering, appliqué and Corner Radius,
  each turn of the wheel was an undo step.
- **Several objects at once** (ADR 0242, audit): an accordion profile
  and a motif did not go to the other objects (their points were taken
  for places in the design, so the settings did not read).
- **Lettering keeps its middle** (ADR 0249, audit): Copy Properties
  keeps the middle too.
- **The Machine list** (ADR 0239, audit): the search field takes the
  keys when the list opens (a typed "h" mirrored the selection, and
  Delete deleted it); a text with no letter or digit showed all
  machines, and a name in another script could not be found; a brand of
  a machine of the user with other capital letters made a second
  section with the same id.
- **The split view and the new views** keep their own endless pan (on
  Wayland, a pan in the split view stopped).
- **Smaller**: the edge of a panel over the canvas is wider on a touch
  screen; a compact row of Sequence paints no detail out of its place;
  the names of two programs of a maker are out of `data/machines.toml`;
  ADR 0243 says what does not turn with the hoop and that auto centering
  can move the stitches a little; a doc comment of the stroke finder and
  the comment of a test.

**Clean.** The data: 123 machines and 45 hoops, no id two times, each
hoop of a machine is in the hoops and each format for new files is one
that the program writes; each hoop of a machine with fewer than 15
needles fits in its field. The side panels: a panel never shows two
times, also after pin, unpin, hide, a turned screen and Reset the
Panels. Zoom to Design in the split view and the new views; Turn Hoop
with a turned design; the place field of Sequence; the math of the
middle of lettering; the borders round sharp points (no part of no
length, the old path for a bisector of no length); trig through
`emb_geom::math`; the new texts in the four languages; no names of
closed-source programs in the changes.

**Left as they are (known limits)** are in `docs/design/open-work.md`:
lettering from shapes makes the columns for holes before the tuning of
the ends (ADR 0240), and the letters of fonts in it (ADR 0245); the
tuning runs again in each join pass of lettering from shapes. (The title
of a pinned panel in a narrow window and the step of a tutorial that
could fold Position and size are corrected: commit `fde4c06`.)

## The work after v0.9.0 (2026-12-24 to 2026-12-28)

All of it was released in v0.10.0 (2026-12-29). The number is 0.10.0 and not 0.9.1 because the
program has many new features and the project file has a new version for
designs that use new settings (ADR 0281). What is new has it for the users.

- **P25 to P33** (the open documented features, `parity-plan.md`): stitch
  control, functions at a stitch, lettering, the shop, appliqué, the work
  space, decorative stitches, special fonts, machine files. Each phase has
  its audit.
- **P34** (artwork, rhinestones, cross stitch) and **P35** (the moving tilt
  view on the graphics card).
- **P19, Part 1**: Show Me, samples, Sew-out Problem, own lessons, six
  tutorials, and the help as a website and as manuals (not published).
- **P15, step 2**: the web version is a part of main (ADR 0395).
- **The audit of the joined work** (2026-12-28).
- **The practice build of v0.10.0** (2026-12-29) found: a lesson that said "The
  design is not as this step makes it" while a slow computer still made the
  preview, and that clicked **Finish** where the button was before; a page
  that stayed at "Starting…" in a browser with no WebGL (now it says why);
  and a test of the agent tools that lost its folder to another test.

After the release, on 2026-12-29, the website of the help went on the web
beside the web version, and the Help window has **On the Web** (ADR 0397). The
desktop program has this link since v0.10.1 (2026-12-29).

The golden snapshots of the older designs did not change: they sew as in
v0.9.0. Open, and no reason to wait: the sew-outs of the new features on the
Tajima, a borer, HUS and SEW on a machine, a cutter for stones, and the web
version on real phones and on a Mac.

## The work after v0.8.4 (2026-12-23 to 2026-12-24)

All of it was released in v0.9.0 (2026-12-24). The number is 0.9.0 and not
0.8.5 because the places and the names of many commands changed. What is
new has it for the users.

- **The review of the windows** (the owner approved all 43 findings): a
  ribbon by the work of the user (ADR 0253), one look for all windows (ADR
  0254), clicks that do what users expect (ADR 0255).
- **Lessons that help the user** (ADR 0256).
- **The audit of the work since the review of 2026-12-21** (2026-12-23),
  below.

### Audit of 2026-12-23

A check of the commits fde4c06 to 8b53a51 (the fixes of the review, v0.8.4,
the review of the windows, the lessons): reviews of the code of each area,
the lessons on more machines and after a stop, and the places in all topics
and texts in four languages.

**Fixed.**

- **Lessons** (ADR 0256): Back and Go On could put an old copy in a design
  of the user; a lesson kept its machine, hoop and views in the settings of
  the user; two lessons stopped on machines that the tests did not have; Go
  On in the middle of a drawing started in a stage that could not go on; own
  prices and needles were not taken; a click on Next just after the lesson
  went on by itself skipped the new stage or did it.
- **Help window**: a topic opened at the scroll place of the topic before it.
- **Work of the user** (ADR 0250): `emb-cli output`, `script --out` and the
  agent tools wrote over project files; a recovered design had no backup for
  a moment; a sketch stayed open over a change of the tab; the same settings
  fault was told at each start.
- **Stitches**: Swap Sides changed the sew order of bands (underlay on top);
  the lean of a satin turned over with its direction; bands of a closed ring
  did not close; the source of a cut appliqué did not move with it; Weld of
  an appliqué with two pieces.
- **Files**: spot colors of a PDF with Lab were white; the speed of a U01
  file before the first move.
- **Windows**: the tooltip of a gray button did not show its reason; Esc and
  Cancel in lettering behind a question; double-clicks with Ctrl or Shift;
  locked objects took a new color from the Sequence panel; the color box in
  a menu closed; windows with no Cancel; the property bar, the Options and
  the File menu on small screens and with long names.
- **Documents and translations**: old places of commands in the topics, in
  the texts of the program, in the forms and in the comments; texts of
  `kit::count` were not in the translations.

**Known limits.** A lesson writes in the real thread stock and price list.
No test takes the place of a new user.

## The work after v0.8.3 (2026-12-18 to 2026-12-22)

Two known limits of the side panels, then a review of the whole project
(the owner, 2026-12-21: documents out of date, decisions that do not
agree with the code, faults and slow parts). All findings were fixed, each
with its test; no golden snapshot changed. All of it was
released in v0.8.4 (2026-12-22); What is new has it for the users.

- **The titles of pinned panels** fit in their column, and a step of a
  tutorial opens a part of Object Properties (ADR 0246).
- **Files are written whole, and work does not go** (ADR 0250): saves,
  backups of a minimized window, files that cannot be read, project files
  of another design, windows that stay open over a change of the tab.
- **Limits of files and scripts** (ADR 0251): damaged files and scripts
  with an error do not stop the program.
- **Stitches and output**: no trim after each row of a fill with pull
  compensation, closed satin columns, auto jump, the needles of TBF and
  U01, the colors of XXX and PDF, sheets that go on to more pages.
- **3D view, sketch mode and lettering**: smaller faults (part 4 of the
  review).
- **Speed** of large designs and long lists, with the same results.
- **The documents** agree with the program; monogram templates have
  names in each language.

## The work after v0.8.2 (2026-12-16 to 2026-12-17)

The reports of the owner and of the testers after v0.8.2. All of it was
released in v0.8.3 (2026-12-17); What is new has it for the users.

- **The machine library, part two** (ADR 0236): 81 more machines, then
  the Tajima TMEX-C1201 (123 machines).
- **The notes of each area** in `docs/design/notes` and a short
  CLAUDE.md (ADR 0237); **the plan for the Microsoft Store** (ADR 0238).
- **A Machine list that finds the machine** (ADR 0239).
- **The sew-outs that are still needed**, and a kit of the P22 swatches.
- **Columns for the holes of shapes** (ADR 0240) and **of the letters of
  fonts** (ADR 0245).
- **The requests of the testers** (ADR 0241 to 0244): several objects at
  once, the mouse wheel on number fields, the design turns with the
  hoop, endless pan with a locked pointer and the sew order.
- **Side panels in columns and icon bars** (ADR 0246).
- **Borders round sharp points** (ADR 0247).
- **A double-click on the wheel shows the design** (ADR 0248).
- **Lettering keeps its middle** (ADR 0249): the font, the height and
  the spacing.

## Audit of the work after v0.8.1 (2026-12-15)

A check of the work after the second audit of the sketch robustness pass
(a1060a7 to 095d943, "The work after v0.8.1"): four reviews of the code
(the drag levels; the patterns; the keys, boxes and the GIF writer; the
links), a probe of random edits of designs with traces and linked shapes
(200 seeds of 60 edits; each record, made again, must give the same
objects), the probe of the sketch engine, and the rules of the spec and
the documents. Each fix has a test.

**Fixed.**

- **Links** (ADR 0234, audit): a cut object all under the cut came back
  on top when its record was made again; deleted pieces and deleted
  borders came back; a new object could take the id of an object of a
  record and was removed at the next make; pieces lost their group,
  name and lock; a trace of an object that cuts and its piece read the
  piece of before; a sketch with more objects gave them to two traces;
  the border lost its thread and lock, and a motif or a cut line of the
  border stayed after a new stitch; a linked shape whose objects that
  cut covered all of it ended and lost its objects. The key of a record
  needs no union of areas.
- **Drags** (ADR 0230, audit): a rectangle with a pattern of a side was
  all at step 0, so its drag kept nothing (it turned and got thin, the
  fault that ADR 0230 fixes); the step graph is linear in the size of a
  constraint or a point (400 spokes made 64 million edges).
- **Patterns** (ADR 0231, audit): ties stayed with no record on points
  that other curves share; trim, extend, split, fillet and chamfer of a
  source did not go into the copies (a trim freed the end of each copy),
  and the same edits of a copy are refused now; Scale and Rotate of a
  whole rectangular pattern did not move; Relax took the ties first;
  Edit Pattern changed another pattern after a Delete Pattern or an Undo
  while its window was open; the preview was made two times in each
  frame, did not show which copies go, and marked the center of another
  pattern.
- **Sketch keys** (ADR 0232, audit): Shift, Alt and Ctrl with a key, a
  key that repeats and a key during a drag ran commands; L was also the
  light key; the keys ran behind the dialogs; the help kept the old
  keys. **Crossing boxes** (ADR 0233, audit) took hidden constraint
  marks.
- **GIF writer**: its errors are translated, and a frame with the wrong
  number of bytes gives an error, not a panic.

**Clean.** The probe of the sketch engine (200 seeds of 150 commands,
`docs/design/sketch-robustness-plan.md`): no drag jumped, no value edit
turned the shape over, no converged report with an equation that is not
true; the longest drag 1.4 ms. The probe of the links: no record left
not settled after a move or a delete of a read object, a setting, a
redo or a new record. Undo, redo and merged edits keep the keys of the records; a
record is made at most once in an edit; the equations of the ties match
the places of the copies; the pattern window changes the sketch only
with OK; the GIF palette, the boxes and the delays; the geometry of the
crossing box; the new texts are in the four languages; no names of
closed-source programs.

**Left as they are (known limits)** are in `docs/design/open-work.md`:
objects that come under a trace after it is made are not cut until its
next make; patterns with copies on top of each other are not refused;
a large pattern takes long to make once. The first two and the slow
refusals were fixed after the audit ("The work after v0.8.1").

## The work after v0.8.1 (2026-12-14 to 2026-12-15)

The reports of the owner after v0.8.1. All of it was released in v0.8.2
(2026-12-15); What is new has it for the users.

- **The robustness pass of the sketch engine** (ADR 0224 to 0229,
  `docs/design/sketch-robustness-plan.md`): a change that does not solve
  is refused and names its constraints, a value edit does not turn the
  shape over, the analysis reads the rank a short step away from a
  turning point, and drags stop at the edge of their reach. Two audits
  (2026-12-14).
- **The pictures of the README** (ADR 0223, amendment): the window in
  the Best look, and a longer sew-out animation from a new GIF writer.
- **Drags that keep the far parts** (ADR 0230): a corner of a rectangle
  drags its two sides, and the rectangle does not turn and get thin.
- **Patterns that keep their copies** (ADR 0231): the copies of a
  pattern follow their source; Edit Pattern and Delete Pattern.
- **The keys of sketch mode** (ADR 0232): one letter for each command of
  the Sketch tab, and the Sketch Keys window.
- **Crossing boxes in sketch mode** (ADR 0233).
- **Border traces and linked shapes that follow each edit** (ADR 0234):
  Border Trace takes objects made from a sketch and linked shapes, and a
  trace or a linked shape is made again when the area of its objects
  changes (a sketch, a node edit), not only when they move.
- **The known limits of the audit** (2026-12-15, the owner's request:
  "the items worth fixing next"): an object that comes under a trace
  later (a move, a change of its shape or of the sew order) is cut at
  once, a linked shape follows the sew order, and a border keeps its
  place in the sew order and its column settings (ADR 0234, after the
  audit); a pattern with copies on top of each other is refused (ADR
  0231); Trim makes no line of almost no length (ADR 0070); a refused
  change of a sketch is about five times faster: the solver makes the
  pattern of its matrices one time, with the same numbers to the last
  bit, and the search for the conflict set runs its solves on threads
  (ADR 0235).

## Audit of the work after v0.8.0 (2026-12-14)

A check of the work after v0.8.0 (9af442e to 5329269, "The work after
v0.8.0"): three reviews of the code with probes of hard inputs (the
stitch engine; the engine and the model of lettering from shapes with
the MCP tools; the app), the pictures of the windows (no error, no
window too large for a screen of 1366 × 768; three new scenes), the
rules of the spec and the documents.

**Fixed.**

- **Satin columns** (ADR 0219): a fan of untangled rungs at a turn (one
  side stays) had a needle point at each rung, 0.06 mm apart on the
  outside; pivots in a row on one side are one part now. A part whose
  pairs cross sews the pairs of each interval, so the stitches cross no
  more than the measures of the score and the benches count.
- **Letters of one column** (ADR 0220): the choice of the direction
  counts the trims first (a rule that saved 1.9 mm got a second trim). A
  ring and a run of stem stitch keep their direction.
- **The lines of lettering from shapes** (ADR 0221): the two dots of a
  colon have the same middle, and a rounding split "10:30" under a line
  in two lines; the lines are found by their baselines only now. A group
  with a line from right to left is also made in reading order and keeps
  the order with fewer trims: two lines of "minimum" in a script font
  got 14 trims in place of 11.
- **The walks of the underlay** (ADR 0222): the walk from the start of a
  column and the walk to the top stitches also stay in the column (they
  were straight lines, 3 mm out of an L); on a ring the walk goes the
  short way (it went round the whole ring, 24 mm); each walk tests only
  the quads near it (a column of 2.5 m with 600 joints took 3.6 s).
- **Make Letters Again and Reshape** (ADR 0215, 0221): Reshape keeps its
  letter by its index in the text, so Undo, Redo and Make Letters Again
  keep the same letter (a Size change went to another letter), and a
  node of a changed lettering goes. The message says when only the order
  of the lines changed (it said "0 of 6 letters changed" with an undo
  step), and so does the MCP tool (`order_changed`); the message of a
  lettering that changed during the job names the command that started
  it; the Stop tooltip and the letter number fit Make Letters Again; the
  disabled **Japanese text** box says why.
- **Lettering from shapes in Reshape:** it has no **Kerning** field (its
  letters stay at their places), and Shift+drag moves a letter. The
  status bar text of Reshape on lettering is translated (it was English
  in each language since v0.1.0).

**Clean.** No panic, no number that is not a real number and no
difference between two runs on the hard inputs of the probes: 30,000
columns with rings, rungs at one place and steps of 0, NaN, −1 and
infinity; walks round bends of 1 to 2 mm; flipped copies of letters;
640 letters in 20 lines (1.0 s, 65 MB). The sew order is saved and
read again, comes back with Undo and Redo, and an order that does not
have each letter one time is not used. Make Letters Again on designs of
v0.8.0, the mirrored routes and the MCP tools (wrong ids and flags are
refused) work as the ADRs say. The new texts are in the four languages;
no names of closed-source programs.

**Left as they are (known limits).** A group of lines of lettering from
shapes is compared as a whole with its reading order, not line by line,
and is made two times (up to twice the time). The walk of an underlay
can still go over the part that is left out where the middle line of its
column goes over it (it is under the top stitches of its own column).

## The work after v0.8.0 (2026-12-12 to 2026-12-14)

The reports of the owner after v0.8.0. All of it is done in software and
released in v0.8.1 (2026-12-14); What is new has it for the users.

- **Make Letters Again** (ADR 0215): lettering from shapes keeps the
  letters of the version that made it; the command makes them with the
  engine of this version and keeps their places, settings and the
  changes of single letters.
- **Lettering from shapes in the engine and for agents** (ADR 0216):
  `emb_letter::shape_objects` has the steps on the objects of a design,
  and `emb-cli mcp` has the tools `lettering_from_shapes` and
  `make_letters_again`.
- **Japanese text** (ADR 0217, 0218): kana and kanji as shapes were
  measured; the check box **Japanese text** makes the letters with no
  tuning of the ends.
- **The File menu on a narrow screen** (ADR 0183, amendment): one
  column, the groups and then the commands of a group.
- **Satin columns at close rungs** (ADR 0219): the stitches keep their
  spacing where the rungs are closer than the stitches (the short bars of
  letters and small lettering sewed too dense).
- **Sew order** (ADR 0220, 0221): a letter of one column sews from its
  nearer end, and the lines of lettering from shapes sew back and forth.
- **The walk across a joint** (ADR 0222) goes along the middle of its
  column, not over the gaps between the bars of an E.

## Audit of the work after P24 (2026-12-11)

A check before v0.8.0 of the work after the audit of P24 (7980190 to
0818ddc, "The work after P24"): four reviews of the code with probes of
hard inputs (the picture tools, the letter and shape engine, the stitch
engine with the model and the 3D view, the app), the pictures of the
windows (724 pictures in four languages: no error, no window too large
for a screen of 1366 × 768), the rules of the spec and the documents.

**Fixed.**

- **Line art** (ADR 0213): where three strokes all end at one junction
  (a Y), the third middle line did not join the other two, and the
  center line had a trim. It goes to their join now.
- **Picture to Design** (ADR 0195, 0193): the noise of a picture was a
  part of all its pixels, so noisy art on a clear canvas (after the
  Background step) got the finest detail and specks seven times smaller;
  it is a part of the pixels of the art now, as the thin parts are. The
  clear edge of a picture counted the top row four times in one place
  and each pixel once in the two others: a picture with a clear top row
  had a background color for Trace and none for the wizard. Each pixel
  counts once now (the weights only choose the color of the background).
  After a brush stroke of the Background step and after a cut-out, the
  automatic number of colors and the detail follow the new picture (they
  followed the picture before the stroke). Finish gave the design the
  fabric color that it had when the wizard opened, also after a change of
  the background on the ribbon; now only a fabric color that the user
  sets in the Finish step goes to the design.
- **Convert to Satin** (ADR 0189): its result waits while a window shows
  its own result as one merged step (Clean Up, Quicker to Sew, Simplify,
  Envelope, Close Gaps, and the Lettering window as before), so Cancel of
  that window takes back only its own step; each design tab keeps its
  own job, so a job of one tab does not stop Convert on another; a
  thread that stops with an error says so (it said that the user
  stopped it); with no thread from the system, it converts on the screen
  thread. Since ADR 0207 it routed the cuts of a shape on all
  processors, a router for each (up to 0.7 GB at the size limits); it
  uses one thread again, as the audit of P24 measured it.
- **Lettering from shapes** (ADR 0207): two letters whose boxes are
  farther apart than the reach of a join are not searched for their
  nearest points (12 letters of 6,000 points: 3.8 s before).
- **Border Trace and closed lines** (ADR 0192): a closed line with a part
  narrower than the width (a tab, a slot, a spike) had one rail round
  that part and not the other, and the stitches fanned across it (9 to
  12 mm). Such a line sews as a column along the line, as before ADR
  0192 (`object::fans`). The **Corner turn** slider shows only for a
  closed line (an open line does not use it).
- **Undo:** a second finger that takes back a drag of one finger also
  emptied the Redo list; the steps come back now (`Document::cancel_merge`).
- **The 3D view** (ADR 0188): the round sides of a raised area made
  rhinestones and appliqué fabric darker too; only thread now.

**Clean.** No panic, no number that is not a real number and no
difference between two runs on the hard inputs of the probes (pictures
of 0 × 0 to 5000 × 2 pixels, all clear or of one color; shapes with
rings of 2 points, crossing rings, holes out of their rings, 2,000 holes;
center lines with loops, spikes and 403 odd nodes; closed lines with a
width of 0, NaN or infinity). The gates keep the shape-only features
(wide bridges, slot cuts, joins, sewn edges) out of the fonts. The two
new saved fields (`LineBorder::corner_turn`, `PartTuning::stroke`) read
the files of earlier versions. The new texts are in the four languages;
`emb_geom::math` for the trig functions of the engine; no names of
closed-source programs and no secrets in the new lines.

**Left as they are (known limits).** A star of seven or more strokes
whose middle is wider than the strokes can keep one trim in its center
line. The search for lines of text compares each pair of letters (a page
of 4,000 small letters: 0.6 s), and Stop waits for the end of a line of
text (0.46 s for 120 letters). A wide bridge that a shape gets through
its rounded corners is not compared with the split without it, and a
letter of more than 8 parts does not count a join in the choice of its
route. The pairs of odd nodes of a branching line keep arrays for all
the nodes of the object (388 MB for 20,000 short lines with a star of
400 arms). The progress windows of Convert to Satin and of Lettering
from Shapes have no scene in the pictures of the windows (they show
after 0.3 s on a thread). A Stop of Convert to Satin keeps the objects
that the selected sketches made before the job.

## The work after P24 (2026-12-09 to 2026-12-11)

The reports of the owner and of the testers after the audit of P24, and
the fixes before v0.8.0. All of it is done in software and on the main
branch; What is new has it for the users.

- **Convert to Satin and shapes** (ADR 0189): shapes that are not
  letters get wide bridges (the cone of an umbrella tip on a thin arc is
  one column). A thin wavy line is one column from end to end. Convert
  to Satin runs on a thread, with a window and a Stop button when it
  takes more than a moment. A fill whose hole goes out of its ring sews
  the areas that the fill sews, with no overlap (ADR 0184,
  `region::even_odd_crossings`).
- **The 3D view:** the split view of Compare 3D closes (ADR 0129); the
  glints of metallic thread are along the twist (ADR 0128); a raised
  area is darker at its round sides (ADR 0188 part 3).
- **Border Trace** (ADR 0192): the rails of a closed border are the
  edges of its area, moved out and in, so the border follows the edge of
  the shape; the stitches turn gradually before a corner, and the
  **Corner turn** slider sets where the turn starts.
- **Picture tools on logos** (ADR 0193 to 0209; the reports of
  2026-12-10 and the pictures of the testers): logos with a clear
  background; Click to Stitch takes the area under the pointer, also in a
  turned design; two different colors get two threads; the satins of
  Picture to Design come from the engine of Convert to Satin (the black
  test logo 102 to 52 trims); small text and text at a slant sew as
  lettering from shapes, and hair does not; the edges come from the
  picture, and the counters of small letters stay; Trace keeps walls,
  straight sides and round corners; the Finish step has a fabric color
  and a check for thread of that color; many trims offer to remove the
  small areas. A color order for hidden travel was measured two times
  and not adopted (ADR 0208).
- **Letters of shapes:** a butt cut at the end of a narrow slot (the top
  of an M; fonts do not need it, ADR 0206); near letters join with no
  trim (ADR 0207); the baseline of "egg" and a comma under the line
  (ADR 0182).
- **Travel** (ADR 0210 to 0214): tatami travel goes round its sewn rows;
  a thin stroke of a letter is not travel and starts at the needle; a
  center line with branches sews as one network; a run of the route of a
  satin area can go along the edge of a sewn column in place of a trim
  (the busy drawing of the testers 101 to 93 trims).
- **The View tab** has a Fabric panel (the Fabric command and the
  background color), where the owner looks for them first.
- **Small fixes:** the closed Machine box shows the brand; a length
  slider keeps a typed inch (`workspace::length_decimals`,
  `unit_decimals`); a second finger takes back the move of a drag of one
  finger (`Document::cancel_merge`, `manipulate::cancel_drag`).

## Audit of P26 (2026-12-27)

After Milestones 1 to 6 of P26 (ADR 0280 to 0286): a read of the change of
the phase, a probe with random designs (`crates/emb-cli/tests/p26_probe.rs`:
objects in objects, circles of them, branches, all functions at stitches,
copies, turns and removed objects, with undo and the project file), a probe
of 2000 random trees of touching objects for Branching, a comparison of 600
random designs of before the phase, and the pictures of the windows.

**Fixed: faults of the phase.**

- PES and PEC files lost a trim at a stitch, as they have a trim only in the
  jump after it (ADR 0282). A JEF file cannot have it, and the program says
  so.
- Branching: a fill or a column that ends where it starts got a trim to its
  first stitch (now a walk under its stitches); a thin part of a fill with no
  underlay near the other object got two; objects that are too far for travel
  stitches got two in place of one; a fill that crossed a column got a thin
  frame as its overlap.
- Branching put an object that lies under another one after it in the list
  of the objects. Remove Overlaps, and a program that does not know objects in
  objects, go by the list.
- Closest Join moved the start and the end of an object that sews inside
  another one.
- Branching and Sew Objects Here made an empty undo step when they could
  not do their work.
- Branching of large traced outlines was slow (150 fills with 1500 points
  each: 22 s, now 8 s; their stitches take 11 s).

**Fixed: the findings of an independent review (2026-12-27).**

- Branching and Redwork put objects under or over objects of other colors
  that are not selected. Now the order over and under them stays (ADR 0285).
- The copies of a name list and of test swatches had the objects of the first
  copy in them. Shape commands (Remove Overlaps and others, also linked ones),
  Fix Stitches, blends, bands, color fills and cross-stitch lost objects in
  objects. Shortest Order and Cap Order could put an object on top of one
  that sews inside another.
- Lock stitches at the needle out and in; no needle point at the end of the
  path; trims with other functions at one stitch in PES and PEC; no jump with
  no move that nobody asked for in DST (ADR 0282).
- Several stops at one place kept one note only (ADR 0280).
- Weld, Exclude, Combine and Lettering from Shapes lost the functions of all
  objects but one, with no message.
- The commands at the stitch cursor and Join While Drawing changed locked
  objects; Join While Drawing took the wrong thread of an object with color
  changes.
- Reshape kept node numbers after another command (ADR 0283).
- The faults of an object in two pieces showed two times in the design check.
- The kit script wrote over a checklist with answers.

**Measured.** The probe: 1500 random designs with up to six changes each: the
plan is the same with and without the cache, each object sews, the place
for a function is at the needle point, and undo and the project file give
the same design. 600 random designs with none of the new settings give the
same plans, the same bytes in nine machine formats and the same project files
as before the phase. Of the golden snapshots of before the phase none changed.

**Left as they are.** See "Machine functions and stitch editing" in
`open-work.md`, section 5.

**Open.** The seven files of `tools/make-sewout-kit-p26.py` on the owner's
Tajima: empty stitches, empty jumps and the path with the needle out.

## Audit of P29 (2026-12-27)

After Milestones 1 to 6 of P29 (ADR 0300 to 0306): a read of the change of
the phase, a probe with random and with wrong settings
(`crates/emb-cli/tests/p29_probe.rs`), a comparison of 400 random old
appliqué designs with the program before the phase, the frame-out read back
from the files of each format (`p29_files.rs`), the 3D pictures of each cover,
the printed sheets, and the pictures of the windows.

**Fixed: faults of the phase.**

- The covers zigzag and raised satin leaned along the sides of a sharp
  corner. The new setting Turn at the corners takes the stitches straight
  across the edge (ADR 0303).
- Fill with Fabric joined two areas when a gap in the line between them was
  about as wide as the first gap that the search tried. It tries the widest
  gap first now (ADR 0305).
- The first kit moved the needle 125 mm out: the corpus gives its designs a
  large hoop. The kit has its own place 45 mm from the middle, and the script
  stops if a file reaches more than 46 mm.
- The approval sheet and the quote showed only the color of the fabric behind
  the design, not its picture (`SheetData::set_background`, ADR 0301).
- With the letters of P27: a piece of Fill with Fabric covered a text in its
  area, when the text sews before the selected appliqué. Merge Fabric Pieces
  could take the fabric from over a text to under it (ADR 0305).
- The Ink/Stitch writer did not know the cutting line and the covers.

**Measured.** The probe: 1500 random designs, a quarter of the lengths wrong
(0, less than 0, very large): each design that opens gives a plan with no
wrong number, all machine files, the pattern sheet and an Ink/Stitch file.
The frame goes out only before a stop or a color change. 400 random old
designs give the same DST, PES, VP3, JSON and SVG files as the program
before the phase, to the bit. No old golden snapshot changed. The size in the
PDF of the pattern sheet is within 0.05 mm, over the joined pages too.

**The independent review (2026-12-27).** Another reader looked at the
finished phase and tried 600 random designs. Each finding was proved again,
fixed, and has a test:

- **JEF**: with the frame out, the header named a hoop that does not hold the
  place of the needle. It names one that does (ADR 0304). The sizes in the
  headers of the other formats were right.
- The placement and the cutting line turned inside out in a hole or a strip
  that is smaller than their offset. There is no line there now, in the
  Ink/Stitch file too, and Object Properties says so (ADR 0303).
- Merge Fabric Pieces gave all pieces the color of the first object, and did
  not say that the thread changes. Combine Appliqué had the same fault.
  Appliqué from Selection lost the picture of the fabric.
- Fill with Fabric took the settings of the program and not the current ones.
- Ctrl+V of a picture did nothing when Ctrl came up before the V.
- The line of an edge stitch cut across curves (up to 0.8 mm).
- No Fabric Behind the Design kept the mean color of the picture as the
  background. The colors of before come back (ADR 0301).
- A picture that the design refused gave the message about 1 km, and
  "Backdrop loaded". Two commands made an undo step with no change.
- The cutter file and the pattern sheet had the outline when the appliqué has
  a cutting line with an offset (ADR 0306).
- File version 2 also for designs that sew the same without the new settings:
  pictures, and settings of a step that is off (ADR 0281).
- The mark of a stop at a stitch was at the place of the frame and not at its
  stitch. (The record of Needle Out is the next one, which can be the trim
  before a stop: that is right.)
- Fill with Fabric stopped the program for 0.9 s in a drawing with 6000 lines
  that cross, and in debug for 35 s. It takes the lines near the click first
  (0.01 s), and it runs on a thread (ADR 0305).
- A backdrop picture and the photo of a product had the place, the time and
  the camera of the photo in the design file (ADR 0307).

Tried now, with tests: many large pictures with undo, recovery files, a
template and the library (`crates/emb-app/src/p29_probe.rs`), the total limit,
and the frame out with the needle plan of TBF and U01 and with the trim code of
each machine (`p29_files.rs`).

**Open.** The run on the owner's Tajima
(`tools/make-sewout-kit-p29.py`). The known limits are in section 5 of
`open-work.md`.

## Audit of P28 (2026-12-26)

After Milestones 1 to 6 of P28 (ADR 0270 to 0278): a review of the whole
difference, a probe in the program (`crates/emb-app/src/p28_probe.rs`: a
long German word, a long Japanese name and control characters in each
field, on all five sheets, in A4 and Letter and four languages), the
output files of before P28 against the ones of now, and the pictures of the
windows and of the sheets.

**Fixed.**

- **The sheets.** With a long order, the drawing of the hoop on the
  worksheet went off the page (it is under the picture then), the file
  names could go off it, the head of the color table stood alone at the
  foot of the page, and the prices of a quote ran into the lines to sign
  (they go to the next page). A long table of colors and sizes shows the
  sizes again on each page. An order with sizes and no pieces said
  "1 ()". Names that are too long end with "…".
- **Output Now** and a profile with a folder made the project in that
  folder the file of the design, so the next Save went there. The design
  is saved in its own file now, and the folder gets a copy (ADR 0275).
  Output Design opens with the folder of the profile. The list "Makes"
  had the project file for a part of the design, which writes none.

**Found while the milestones were made, and fixed there.**

- **Settings.** An unknown section in the report settings (of a later
  version) lost all the settings; now only that section is left out.
- **Own thread charts.** A chart with a new name lost its last change.
- **The library.** A scan read the list of a zip file again for each
  design in it. The columns of the details did not show in a window
  narrower than 1,120 points.
- **Print Preview.** The choice of the sheet was a list, and the lesson of
  the quote did not find its button.

**Measured.** An order in 5,000 designs is found in 2 to 10 ms (release;
to read the file of the index takes 28 ms). Four designs through
`emb-cli output` of before P28 (a build of 2026-12-24) and of now (DST,
VP3, PES, worksheet, approval sheet, SVG, CSV, with and without an order):
28 of 29 files are the same, byte for byte. The other one is the worksheet with an order: it has no
empty table head at the foot of page 1 now.

**Left as they are.** See "Shop, orders and the library" in
`open-work.md`, section 5.

**Fixed after an independent audit (2026-12-27).** Each has a test.

- **Files of another design** (ADR 0275). Output Hoopings with a number in
  place of the name wrote all hoopings to one file and over the project of
  another design, and did not count up. The check for another design did
  not know the prefix, the order number and the machine files. Two
  selections of one design had one name. After a new start, Output Now
  asked about its own files. Two programs could take one number. Now a
  list of the output files says which design wrote each of them, and no
  output writes over a file that is not its own with no question.
- **Output Design of a design in hoopings** that is larger than its hoop
  was refused, also for a part of it (ADR 0276).
- **Thread charts** (ADR 0277). An import wrote over the chart of the user
  with the same file name. CSV files of other programs with more columns
  gave a wrong brand and chart name. The window says that a chart with no
  threads is not saved, and such a chart keeps a new name.
- **The library** (ADR 0273). Two open programs lost details of machine
  files. Different values can be cleared, and the dates say "Different
  values" too.
- **Order Details.** Undo with an unfinished text in Tags put the tags
  back.
- **Compare Machines.** A machine with one needle had no thread changes.

**Open.** A sheet on a real printer, and a barcode with its own text on a
real scanner.

## Audit of P24 (2026-12-09)

After Milestones 1 to 5 of P24 and the reports of the first test (ADR
0188 to 0191): a probe with hard inputs (`crates/emb-cli/tests/p24_probe.rs`;
`cargo test --release -p emb-cli --test p24_probe -- --ignored --exact
--nocapture probe_p24_<case>`, the cases `convert`, `recognize`, `surface`
and `merge`), four reviews of the code (the 3D view, Convert to Satin,
Recognize Objects, Merge Colors and the file watch), the documents
against the code and the help.

**Fixed.**

- **Convert to Satin** (ADR 0189): a box with 196 holes took 2.4 s on the
  screen thread, and a long thin stroke of line art made many columns. An
  area with more than 12 rings, longer than 8 capital heights, or with
  more than 24 columns stays a fill, and the checks come before the
  route. A hole that goes the same way as its outline was lost (the
  nonzero rule; also in lettering from shapes). Separate parts of a fill
  are converted apart. The coverage limit is 95 %. A linked piece in the
  selection stopped the whole command.
- **Recognize Objects** (ADR 0190, 0191): a hairline after a wide stem
  was in no pass, and Accept lost its stitches. A wedge satin was a fan.
  A pass of underlay with one turn out of its column was a satin of its
  own. A few stitches went with an object anywhere in the file (now only
  next to it). The stitches that stay sew in the order of the file. With
  random stitch lengths, a fill takes the median length.
- **The 3D view** (ADR 0188): the pull moved the steps of a fill (the
  ends of its rows slid along the edge), runs and bean stitches (out of
  their holes), and the bands of a column (gaps). Only lines that go
  back and forth are pulled now, and bands are not.
- **Merge Colors** (ADR 0191): a border along a line, a motif run,
  cording, the cover of appliqué and pull compensation sew out of the
  paths, so a merge could put an object under them. Each cover reaches
  out by its stitches; a ripple and a cut line overlap all that their
  box meets; two parts of a letter that cross were out of the letter.
- **The file watch** (ADR 0176): a file that could not be read for a
  moment got the question; the program read the whole file each time the
  time changed (now the size first); Save As and Export wrote over the
  file of another tab.
- **Documents.** The help topic of the 3D view has the sew-out (the
  round threads, the pull); the German, Spanish and Japanese What is new
  used the word for hoop or frame for the box of an object.

**Measured.** The probe: no panic, no stitch lost or sewn twice by
Recognize Objects (a random walk of 100,000 stitches in 1.0 s), no pixel
that is not a real number in the surface, Convert at most 0.07 s for one
shape (a box with 196 holes: refused in 0.01 s; its fill sews in 5.9 s).
Merge Colors counts 600 rings in 0.27 s and 2,000 rings in 2.0 s (on a
thread for more than `MERGE_INLINE`, 100, objects). The tester's DST:
satins 135 with 5,399 stitches, stitch objects 10 with 378, fills 8 with
2,692; the area sewn again is 2,935 mm² of 2,971 mm²; cell by cell
5.5 % differ, 0.2 % with a tolerance of one cell. `tests/parts.rs`:
97.5 % of the stitches in parts of their kind, 96.7 % of the stitches of
columns in a satin (96.4 %), the other numbers the same.

**Left as they are.** A narrow stroke converts to a narrow satin, not a
run (the user asked for satin). The travel runs of Convert to Satin are
plain running objects. The 3D view: a satin of few stitches shows its
steps; the quick pictures have a little more highlight than the tiles;
the pictures of the file manager have no pull. Split-pattern satins in a
machine file can be read as rows. A file on a FAT32 stick has times in
steps of 2 s (the contents decide).

**Open.** The testers compare the same files again (the owner's build).
Convert to Satin as a background job with a stop button is done (ADR
0189, 2026-12-11).

## The units of the program (2026-12-08)

The owner's report of 2026-12-08: when the units changed from mm to
inches, the rulers and the property bar changed, but Object Properties,
most windows, the messages and the printed sheets stayed in mm. Now all
lengths show in the units of the program (ADR 0187, 5ee412c): the length
fields (they also take a typed unit, "3in" in a field in mm), the texts
and messages, the size range warning of lettering, the printed sheets
(the size of a design in both units), the line of the screen
calibration (4 in), and thread in m or yards. Data files and the script
functions stay in mm. It is in v0.7.1 (2026-12-09).

## Audit of the work of 2026-12-08

A check of the work after the audit of 2026-12-07: the forty fonts and
the Machine list (0ad520a), touch in the desktop program (e745d69), the
release of v0.7.0, the social preview and the units of the program
(5ee412c). Five reviews: the units in the engine and its threads, the
length fields, touch, the fonts and the Machine list, and the documents.

**Fixed.**

- Length fields. A field takes each typed character, so a Backspace in
  "50.0 mm" made the value 50 m for a moment (1000 times larger); a
  length field takes no `m` and no `'` now (the start of `mm` and
  `''`). A click into a field and out again changed a value in inches,
  because its text is rounded (3 mm is "0.118 in"): the parser gives
  back the value of the text that the field showed
  (`workspace::same_when_shown`), also for areas and spools. "1,200" in
  a length field was 1.2 in English and Japanese: commas between groups
  of three digits are thousands again, as in the other fields. A typed
  value with very many parentheses or signs does not overflow the stack.
- Texts in the old units after a change of the units: Design Info, the
  checks of Picture to Design and the font test sheet are made again
  (their caches have the units). The messages of a file that opens with
  the window were in mm (the units are set before the window).
- Translations: three German, Spanish and Japanese texts had "mm" after
  a value that has its unit ("2.50 mm-mm-Zellen").
- Lessons: a `set` step of a length had a number with no unit, so in
  inches "20" was 20 in. The step files give each length with its unit
  ("20 mm", which a field takes in each unit), and the lesson reads a
  value with the parser of the program. The rhinestone step chooses
  "SS16" (the list shows the size in the units).
- Fonts. A copy of a font of the program from a font package of an
  earlier version replaced the newer font of the program (the files of
  v0.4.0 have other letters); now the font of the program stays
  (`bundled::was_in_package`). Delete or Rename of such an alphabet
  removed the font from the lists until the next start; now the font of
  the program comes back. The program kept the text of each bundled
  font that it read (193 MB after a scroll through the font list); now
  it keeps only the fonts in use.
- Touch. A pen moves over the screen before it touches it; it made the
  program a touch screen for the session (each tool back to Select after
  an object). Now only a finger does (`canvas::Touches`). The frame
  where the last finger goes up was a click of the first finger. A
  gesture whose end did not come kept the tools with no input, also for
  the mouse: the touches end when the window loses the focus, and a
  gesture ends after 2 s with no touch event. A window that became
  narrow and then wide again (a window snapped to half of a screen) lost
  the layout of the dock: each side keeps its layout now. Cancel on the
  sketch touch bar left Move and Copy with nothing to move. A tap that
  did nothing (Click to Stitch next to an area) took the tool away. The
  split view drew a second button for the side panels.
- Tests: two tests of machine files shared a temp folder (the fault that
  700ca18 fixed in another test).
- Documents: the names of fields in the help that changed with the
  units (Detail, Auto satin up to and others) in German, Spanish and
  Japanese; the README and the spec on code signing, P15 and P23;
  rule 9 names the exception of `emb-thumbnail` (ADR 0046); What is new
  has the next version.

**Left as they are.** The other three limits of this audit (the closed
Machine box with no brand, a slider in whole mm that cannot take a whole
inch, a second finger after a drag of one finger) are fixed
(2026-12-11, "The work after P24"). The sewn labels of the font test sheet follow the units, as the
printed sheets do.

## Audit of P23 (2026-12-07)

After Milestones 1 to 4 of P23 (lettering from shapes, ADR 0182): a
probe with hard and wrong shapes (`crates/emb-cli/tests/p23_probe.rs`;
`cargo test --release -p emb-cli --test p23_probe -- --ignored --nocapture`),
the letter fault bench of the shapes, the documents against the code,
the rules of the spec and the help.

**Fixed.**

- **A shape with no area was lost.** The command removed all the
  selected shapes of a thread and put the lettering in their place, also
  a shape that gave no letter (a line, a speck under 0.01 mm², a ring
  that crosses itself so that its parts cancel). Such a shape stays as it
  is now (`shape_letters::usable`; test
  `shape_lettering::tests::a_shape_with_no_area_stays`).
- **The dot of an "i" went to the "j" after it** in Pacifico (the loop of
  the script "j" goes under the "i"), and the bar in the zero of Varsity
  was a letter of its own. A mark goes to the letter whose outline is
  nearest, and a shape in a hole of a letter with 5 % or more of the area
  of the hole is a part of it (text in a badge ring is not; test
  `shape_letters::tests::a_shape_in_a_hole_is_part_of_its_letter`).
- **The plan said that SVG text is imported as outlines.** The SVG reader
  leaves text out with a warning. The plan says so now, and the help
  topic tells the user to convert text to outlines first.

**Measured.** The probe (13 cases): no panic, no case over 3 s. Five
lines of 54 characters at 8 mm: 225 letters in 0.3 s. A word as one
shape: the same five letters. A box, a box with a hole and a halftone of
900 dots become letters (a box is not text, but it sews: the user
selects the shapes). Letters 400 mm high sew (129,397 stitches); letters
2 mm high sew as runs. Letters 2 km away are out of the range of a
project file (`project::out_of_range`), so the edit is refused. Rings
with numbers that are not real, with two points or with no area are left
out; a bow tie and dots of 0.08 mm give no letter. The letter fault
bench: the numbers in `docs/design/p23-plan.md` (the shapes as good as
the fonts).

**Clean.** No names of closed-source programs; the new texts are in the
four languages; the help topic and its translations have the same
blocks.

**Open.** The owner's sew-out of `out/p23-sewout`
(`tools/make-sewout-kit-p23.py`). Later (the owner decides): a command
that makes lettering from shapes again from the kept outlines with a new
engine, and the split for kana and kanji on shapes.

## The owner's requests of 2026-12-07 (after P23)

The owner tried Lettering from Shapes on the text of a logo ("the
stitches generate nicely… it looks clean") and asked for three changes.
All three are done in software:

- **Lettering from Shapes in Artwork > Convert** (not only in the
  object menu and on the Lettering tab).
- **Make a fill again as a satin** (ADR 0184): Artwork > Convert works on
  fills, satin columns and lines too (`emb_model::vector::rebuild`). A
  ring that is a fill becomes a ring column, with its stitches across
  the ring; before, the satin fill type sewed all its stitches at one
  angle. Object Properties has a To Satin button for a fill with the
  satin fill type, and the Fill Type list says so in its message.
- **The File menu in groups** (ADR 0183): New, Open, Save, Import,
  Export, Send, Print, Manage and Close at the left; the commands of the
  group under the pointer at the right, each with a line that tells what
  it does; the recent designs when the menu opens; Options and Exit at
  the bottom.

Fixed after the owner's report of the same day: **a hidden object did
not come back.** The Sequence panel shows hidden objects, and a click
selects them; Alt+V on them hid them again. Now Alt+V on objects that
are all hidden shows them again, a click on the eye of a hidden object
in the Sequence panel shows it, and the object menu has Show All while
objects are hidden (tests `viewing::tests::alt_v_hides_the_selection_on_screen_only`,
`sequence_panel::tests::a_click_on_the_eye_shows_a_hidden_object`).

Tried by the owner in the program (2026-12-07): good.

The owner's answers of 2026-12-07, after the audit of the day:

- **Next: touch in the desktop program** (P15 step 3: two fingers pan and
  zoom, handles and targets for a finger, the touch bars, the side
  panels on a tall narrow screen), **then the release v0.7.0** with P23,
  the three requests and touch.
- **Code signing:** the SignPath Foundation declined the application
  until the project has more attention (stars and recognition). Apply
  again later (ADR 0062).
- **Tests with friends of the owner** go well: no fault that needed a
  change; when they needed direction, F1 and the help search found the
  command. Small changes of the interface for ease of use can come
  later.
- **The view and the sew-outs:** no large difference between the 3D view
  and the sewn designs, only small hooping errors (not faults of the
  program).
- The owner asked what license the logo needs (ADR 0140), and for a
  look at the proof pictures of the fonts of the packages with a high
  score, to bring more of them into the program.

**Forty fonts of the packages come into the program** (the owner's
choice of 2026-12-07, "All 40 clean ones"; ADR 0185). The 55 fonts of the
packages with a score of 85 or more got a test sheet of the basic letters
at 20 mm in the 3D view (`emb-cli font-sheet`, then `emb-cli output
--picture`; the source fonts are not on this computer, so there are no
proof pictures with the outline). Forty sheets look clean. Seven have a
small fault (a messy "#" or a bad joint: Angular Sans, Heavy Sans, Fast
Sans, Speed Sans, Candy Sans, Suez One, Rubik Mono One), and eight heavy
fonts have fans in their thick strokes (Compact Heavy, Display Heavy,
Giant Round, Citrus Round, Funky Slab, Bouncy Brush, Poster Hand, Poster
Heavy): these stay in the packages. The program has 108 embroidery fonts
(98 with columns, 10 fill fonts); the packages have 28 Latin fonts and
the two Japanese fonts, and the package of hand fonts has no font left.
The corpus designs `embroidery-fonts-10` to `-13` show the forty fonts.

**The order of the Machine list** (the owner's report of 2026-12-07, in
the program and in the browser trial): Design > Machine and Hoop listed
the machines in the order of `data/machines.toml`, so DESIGNER TOPAZ 20
was at the top, away from the other DESIGNER machines. The list and the
first start now use one order (`my_machines::machine_menu`: the Generic
machine, then brand and name with no difference between capital and
small letters, numbers by their value) and one label ("Brand · name",
`my_machines::machine_label`); test
`my_machines::tests::the_machine_list_is_in_order_of_brand_and_name`. The
browser trial gets it with the merge of main at the release v0.7.0.

**Touch in the desktop program** (the owner, 2026-12-07: "Start touch";
`docs/design/touch-plan.md`, ADR 0186). The touch code of the browser
trial, without the parts for the page, is in the program in four
milestones, all done in the software on 2026-12-07:

1. One touch signal (`AppState::touch_seen`); two fingers pan and zoom
   about their middle, and the tools take no input while they are down
   (`AppState::touch_gesture`, `Harness::pinch`).
2. Targets for a finger: `AppState::reach` (20 points at least) and
   `canvas::nearest` for the selection handles, Reshape, lettering,
   hooping, guides and marks, Trim Segment and the sketch; larger handles
   and a rotate handle farther from the box.
3. Tools on a touch screen: the tools of one action and of one object go
   back to Select, the line tools stay on until Done
   (`Tool::stays_on_touch`), and the sketch touch bar (Length, Add
   Dimension, Done, Cancel).
4. Panels and windows: a wider line between panels, the button at the
   edge of the canvas that hides the side panels (`AppState::side_hidden`,
   the dock is kept), the side panels under the canvas in a window that is
   narrower than 700 points and taller than wide (`default_dock_for`), a
   window no wider than the screen (`dock::FitScreen`, a narrow layout of
   Picture to Design), and a row of ribbon tabs that scrolls.

The help has a section "Touch screens" (canvas topic, four languages).
Open: the owner's check on a Windows touch screen (the exit of the plan).

Released in v0.7.0 (2026-12-07) with P23, the forty fonts, the owner's
requests and the order of the Machine list; the browser trial has the
same work (`trial/browser`, 0faae68).

## Audit of the work of 2026-12-07

A check of the four commits of the day (P23 Milestones 1 to 3,
Milestone 4 with the audit of P23, the owner's three requests and the
Alt+V fix) before they go to GitHub: two
reviews of the code (the app, the engine), a probe of Convert on fills,
satin columns and lines of hard shapes, the pictures of the windows (712
pictures in four languages, no fault), the rules of the spec and the
documents against the code.

**Fixed.**

- Lettering from shapes in the app: a change in Object Properties put
  its empty font in place of the last font of the user; a double-click
  opened the Lettering window on it; Lettering on Line removed the line
  and did not move the letters (now a message says that it keeps the
  places of its letters); the Underline button did nothing (it is not
  shown now).
- The job of Lettering from Shapes: it waits while the Lettering window
  previews a change (else Cancel did not take the preview back), and it
  stops when its design tab is closed (a job of another tab gives a
  message, not a second job).
- Convert: To Satin on a fill that no column sews well made the fill
  again with the current settings and a new id; now it stays as it is,
  with a message about the satin stitch type (ADR 0184). The made
  objects of a sketch do not convert with the sketch (two objects of one
  region before).
- The eye of a hidden object in the Sequence panel shows that object,
  also when View by Color hid it (before, its whole color came back).
- The File menu with a keyboard or a touch screen: the first click on
  New, Open, Save or Close shows its commands, so Close All and the other
  commands of the group can be reached (ADR 0183).
- The engine: made italic slants each letter from shapes about its
  baseline (a "g" moved 1 mm); a mark that overlaps its letter is one
  area with it (by the even-odd rule the overlap was a hole); the size
  check of stitch objects does not count the capital height of the kept
  shapes (lettering from shapes 1 m high was refused when it was wider
  than 1 m, as in the audit of P20); `emb-cli mcp` changes the settings
  of lettering from shapes (each change was refused) and does not show
  its shapes (ADR 0182).

**Measured.** Convert of 9 hard objects to each kind (an empty fill, a
ring of 20,000 points, a ring with 40 holes, a hole out of its outer
ring, a ring of 0.04 mm, a thin crescent, a satin of one point, an empty
satin, an open line): no panic, at most 0.17 s (the ring of 20,000
points). A fill that no column sews well stays as it is.

**Clean.** No names of closed-source programs; the new texts are in the
four languages; the help topics and their translations have the same
blocks; `emb_geom::math` for the trig functions of the engine.

**Open (known limits).** In a word where most letters have descenders
("egg"), the baseline of lettering from shapes is the line of the
descenders, and a comma under the line can be a line of its own (ADR
0182). A fill whose hole crosses or is out of its outer ring becomes two
satins that overlap (ADR 0184). Both are fixed (2026-12-11, "The work
after P24"); a word of only capitals and letters with descenders ("Egg")
keeps the line of the descenders.

## Audit of the work after P22 (2026-11-26)

A check of the 14 commits after the audit of P22 that are not on GitHub
yet: Milestone 9 of P22 (agents through MCP, ADR 0176), the lessons
(P19 Part 2 Milestone 6, ADR 0177), travel along the edges of fixed
letters, the decimal comma and the limit for lace and puff (ADR 0178),
the faster route part 2 (ADR 0179), the stitches along a column (ADR
0180, 0181), Recognize Objects, the small gaps of the audits, the two
groups of side panels, and the size of a letter in the design. Five
reviews of the code (one for each part), a probe of the MCP server with
wrong input (`p22_mcp` in `crates/emb-cli/tests/p22_probe.rs`: each tool
with each argument of a wrong type and with hard numbers and texts,
each setting of each kind of object with hard values, lines that are
not messages), the pictures of the windows, the rules of the spec, and
the documents against the code.

**Fixed.**

- **The MCP server.**
  - A line that was not UTF-8 text stopped the server, and the design of
    the agent was lost. It is an error now, and the session goes on. JSON
    that is not an object and a request with no method got no reply (the
    client waits); they get error -32600.
  - A color with a letter that is not ASCII (`€abc`) stopped the server
    (a slice inside a character). The colors go through `Rgb::from_hex`,
    and a fault in a tool is an error of that tool: the session and its
    design stay.
  - A text of lettering of 1 MB kept the server busy for more than 30 s.
    The text has at most 2,000 characters (`MAX_TEXT_CHARS`).
  - An id two times in a list moved, scaled or turned its object two
    times; a move of 0 made an undo step.
  - `picture` said that it only reads, but it wrote any path (also over a
    project file). It writes only a `.png` file, and the tools that write
    over files have `destructiveHint`.
  - `show` made the name of its temporary file from the name of the
    design (a name with `/` failed, `..\x` went out of the folder), and
    marked the design saved: `new_design` then discarded it with no
    question, and `save_design` wrote into the temporary folder. The name
    is clean now, with the number of the process, and the design stays
    not saved. The end of the program that `show` starts is read (no
    process entry stays on Linux and macOS).
  - A script that printed a long text in a loop kept gigabytes of
    messages (also in the Scripts window of the program). The messages
    have at most 1 MB (`emb_script::MAX_MESSAGE_BYTES`).
  - A picture of a design with objects far apart (800 m) was cut at
    16,384 pixels on a side. A design picture (export, Output, sharing)
    now makes its scale smaller so that all of the design is in it.
- **File Changed.** Output saves the project of the tab in its folder,
  and its job wrote the project again: the program asked about its own
  file after each Output (a test with the fix taken out confirmed it).
  The files that a job writes are the program's own now
  (`files_written`), and the program does not look while a job runs.
  Keep This Version left the tab marked saved, so a close did not ask;
  it is not saved now.
- **The route store.** A program of one build that ran when a program of
  another build started wrote its routes into the store of the new build.
  Each build has its own folder now. A stored route with no parts made a
  letter with no stitches; the check of a far point used 64 em from the
  origin of the glyph (now the box of its outline and one em round it); a
  file had no size limit (now 8 MB); a temporary file that was not moved
  stayed. ADR 0179 had two sets of times; it has one.
- **The lessons.** After the first lesson stopped, the screen reader
  tree stayed on for the rest of the session (or went off for a screen
  reader that used it). A finished lesson marked a step of its last
  stage. A stage that the design did already went on by itself after
  **◀ Back**. A click on a marked button that was off did the step. A
  widget of a command window under the Lesson window did not count. A
  lesson link in the lesson window opened no lesson. A command on a
  folded ribbon has its mark on its tab now, and in Simple mode the
  lesson window has **Full Ribbon**.
- **Number fields.** In English, `5,000` in a field of decimal numbers
  (the length of a spool) was 5: commas between groups of three digits
  are thousands now in English and Japanese, a decimal comma in German
  and Spanish. Full-width digits and signs (`１，５`, `－３`, from a
  Japanese input method) are read.
- **Names.** The motif of an object, the placed stamps, a message and
  four undo steps showed the English names of built-in items; the
  built-in keyboard collection "Shadow (built in)" too.
- **Panels.** A group of side panels that the user closed came back in
  the tab bar of the other group (eight tabs). It comes back as its group.
- **Stitches.** Stacked lettering used the stretch of an envelope that
  it does not apply to choose columns or fills. Where two columns of a
  fixed letter have the same edge (a cut column), the travel went to a
  corner of the edge and back (0.8 mm more). In lace and at puff, a place
  over the limit of the settings with a small peak over the higher limit
  got a warning; the area over the higher limit counts now. The travel
  fix changed seven corpus designs (`embroidery-fonts`, `-2`, `-3`, `-4`,
  `-7`, `monogram`, `view-lettering`): 1 to 3 stitches fewer, 1 to 4 mm
  less travel, the same trims and the same travel that shows; and the
  pictures of `view-lettering` and of the lettering on knit, felt and
  leather in the bench of the 3D view.
- **Documents.** ADR 0176, 0177, 0178, 0179 and 0181 say what the code
  does (ADR 0181: pairs half a step apart stay 1 to 1.5 steps apart, not
  one step). `open-work.md` said that the side panels are one group. The
  help: the × of the panels (Getting started), `show` and Keep This
  Version (Agents), and the family names in the Japanese Stitch types
  topic and the German, Spanish and Japanese Borders tutorial. Three
  Spanish warnings said "Vista >" for the View tab ("Ver"). The roadmap
  marks three leftovers of the audit of P17 as done.

**Left as it is** (in `docs/design/open-work.md`).

- Fixed after the audit (the owner's choice, 2026-11-26): a column
  slanted more than 65° all along sewed up to 1.5 times lighter (now the
  pair nearer to one step, with a carry: one step on average; the
  monogram probe has the same warnings); TrueType lettering in Auto
  chose its columns before the envelope; `show` on Windows kept the
  pipes of `emb-cli` open for the life of the program (measured: 15 s for
  a program of 15 s; now it starts through PowerShell `Start-Process`);
  `check_machine_file` said if a file fits a hoop from the coordinates
  of the file. The pictures of the tutorials went from 16.1 MB to 9.2 MB
  with no change of a pixel.
- The Japanese lesson asks for Noto Sans JP; another font needs Skip.
- A line of the MCP input has no length limit.
- The Clipart search finds a translated name only as one part.
- A field of whole numbers takes `2,5` as 2.
- Code written two times that a change of it can change results: the
  area of the parts of a letter (three times for each part in the travel
  of a fixed letter), the way to a command (the lesson and the test
  runner), the stitch plans that some MCP tools make two or three times.

**Checked, no change.**

- The probe of the MCP server after the fixes (`p22_mcp`, release): 677
  calls of the tools with arguments of wrong types and hard values, and
  440 changes of the settings of five objects (141 taken), each with
  `check_design` (and a picture) after it: no problem, the slowest call
  0.11 s; the 17 lines that are not messages get 15 replies, and the
  session goes on. Before the fixes: the text of 1 MB took more than
  30 s, and the line that was not UTF-8 stopped the server.

- The rules: no `unsafe` code, no trigonometry of `f64` in the engine
  crates, no new dependency, and no name of a closed-source program in
  the new text (the hits "Hatch" and "Pulse" are a fill pattern and a
  Spanish word).
- The translations: 4,707 texts in each language, none missing, none
  that the template does not have, none empty, the same `{}` (five drop
  a plural value, as permitted).
- The shared search of the route gives the link of a search of its own
  (no fault found); `thin_across` with no pairs, one pair, a step of 0
  or a step that is not a number, pairs of no length and the same pairs
  keeps the first and the last pair and does not stop.
- The pictures of the windows (120 s): 423 scenes in four languages, 696
  pictures, no error, and each window fits a screen of 1366 × 768. The
  texts that do not fit: the label 1200 of the ruler at the edge of the
  canvas in German and Spanish (the canvas is narrower), two names of
  borders in Spanish in their cells, and the hint of a field in Keyboard
  Designs (before).

## Audit of P22 (2026-11-25)

After Milestones 1 to 8, a check of the code and the documents: probes
with hard and wrong input for the new code of the phase
(`crates/emb-cli/tests/p22_probe.rs`;
`cargo test --release -p emb-cli --test p22_probe -- --ignored --nocapture probe_p22`,
each case in a process of its own), tests with damaged session files and
with junk in the inbox of one program, code that is not needed, the
rules of the spec, the documents against the code, the translations, the
help and the pictures of the windows. Milestone 9 (agents through MCP) is
not made yet.

**Fixed.**

- **Travel far apart could stop the program.** The measure of the travel
  that shows (Milestone 1) kept a map with a cell of 1 mm for each place
  of the box of all the travel of a plan. Travel at two places 100 m
  apart needed 10^10 cells (40 GB), and at two corners of the range of a
  project 3 × 10^12. Design info makes the measure for each design, so
  such a project file stopped the program when it opened. The maps keep
  only the blocks of cells with travel now (`CellMap`). The numbers of
  the corpus are the same; the measure of the corpus takes 38 ms in place
  of 31 ms, and travel 1.8 km apart takes 2 ms. Design info also searched
  all the pieces of travel for each object; one pass now
  (`ShownTravel::by_object`).
- **The check of a large machine file was slow.** The check found the
  travel run of each piece of travel that shows with a search of all the
  runs: 0.8 s for a file of 60,000 stitches, 4 s for 240,000. A piece
  has the record where it starts now (`ShownPiece::record`), and a binary
  search finds its run. The fix split a stitch of any length: a damaged
  file with 1,000 stitches of 1 km became 78 million stitches, and the
  probe did not end in 3 minutes. A stitch longer than 60 mm is a jump
  that the file keeps as a stitch: the fix leaves it, and the check shows
  it (`file_check::MAX_SPLIT_MM`). The probe of 400,000 random stitches
  took 114 s, and takes 3.8 s now.
- **Test swatches out of range.** A value that was not a number (only
  `emb-cli swatch` can give one) made stitches that were not numbers, and
  a width of 1e9 mm made a design out of the range of a project. The
  values stay in the range of the setting now (`SwatchSpec::values`).
- **A file given to a program that stopped was lost.** After a crash, the
  heartbeat of the session is new for up to two minutes. A file that the
  user opened then went to the inbox of the stopped program, and nothing
  opened. A start waits up to 2.5 s for the program to take the file
  (`one_program::TAKE_WAIT`; the program reads its inbox each second),
  else it takes the entry back and opens the file itself. The test with
  two processes has a reader of the inbox now; the second process stops
  in about 1 s.
- **A damaged session file.** The view of a tab (a zoom of 0, a center
  far out) went to the canvas as it was; it is not used now. New tests:
  damaged session files (empty, half, wrong types, tabs with no file and
  no backup) and junk in the inbox (no path, bytes that are not text, a
  folder, a path that is not there, a line of 5 MB). Nothing opens and
  nothing stops.
- **A band of a very long column** made an Ink/Stitch file of 120 MB (the
  stitch engine refuses the column; the writer did not). The rails of a
  band have at most about 20,000 pairs now (0.8 MB).
- **Fix Stitches and Design info did not agree.** Fix Stitches listed the
  travel of a file from 1 mm and said that Design info shows where it is;
  Design info warned from 2 mm. Design info shows each travel fault of
  the check now. The warning for travel in a design is for more than
  2 mm, as the help says (the code had 2 mm or more).
- **`emb-cli check` and `fix`** used the defaults with no `--machine`,
  not the machine of a design, and not its trim distance. They use the
  options of the program now (`emb_cli::file_check_options`,
  `PlanOptions::for_design`).
- **Code that is not needed or is written two times.** One function each
  for the subpaths of a stitch object (`emb_model::stitch_subpaths`;
  `emb-stitch` uses it), the lock stitches of the plan and of the fix
  (`emb_stitch::lock_points`, `min_lock_mm`, `LOCK_LOOK_BACK`), the trim
  distance of a design (`PlanOptions::for_design`: the plan, the check of
  stitch objects and the CLI), the band rules
  (`SatinParams::active_band`, `ColumnBand::sews_underlay`: five places),
  the field of the hoop (`AppState::hoop_field`), the label font and
  height of the sheets and the swatches (`sheet::LABEL_FONT`,
  `sheet::LABEL_MM`), the scan of the session folders and the write of a
  session file (`backup.rs`), and the settings of the selection (Test
  Swatches). Also: `Fixes::NONE` in place of a `Default` that nothing
  used; a test of needle holes with its one limit (`enough_holes`); no
  third value of `by_object` (nothing read it); the other bands of a
  column through `bands_of`; the standard values of Quicker to Sew from
  `QuickerToSew::STANDARD`; the most copies of the CLI text from
  `MAX_COPIES`; the default number of copies in one constant
  (`swatch::DEFAULT_COPIES`). Eight items that only their own crate uses
  are not public now. Three doc comments were on the wrong function, or
  told of an earlier version.
- **The documents.** `CLAUDE.md` named `emb_model::swatch` (it is
  `emb_letter::swatch`). The inventory said that lettering has a Lean
  field (it has the setting, with no field). The plan had 0.1 mm for the
  cross-check with pyembroidery (the tool and ADR 0172 have 0.15 mm) and
  PEC for the files with one palette color (PES and PEC). ADR 0173 had
  "over 3 mm" for a limit of 3 mm or more. Four earlier ADRs have a note
  of the ADR of P22 that changed them (0013, 0134, 0166, 0170). ADR 0171
  gives the range of the lean (−45° to 45°) and its sign; ADR 0172 the
  needle hole (0.15 mm) and the limit of the travel of a file (1 mm).
  Five long sentences in ADR 0167, 0170, 0172 and 0174 are lists now. The
  help, in four languages: the Test Swatches topic has lean and band
  overlap; Quicker to Sew has Standard and what Remove Small Details
  keeps; the check of stitch objects has the limit of travel; new
  keywords. The README lists `swatch`, `check` and `fix`.

**Left as it is.**

- The report of `quicker::apply` (the threads merged, the objects
  removed) is read only by tests; the window shows the live numbers. It
  stays as the result of the engine.
- `Swatches::copies` and `labels` (the boxes) are read only by the exit
  test of Milestone 3; at most 24 of each.
- `swatch::satin_width` measures the width of a column in its own way
  (`Column::mean_width` is there too); one function can change the values
  of the swatches of the corpus, so it needs a sew-out.
- The three loops over half cells in `travel.rs` (they use one test of a
  cell now): one function for the samples can change the plans by a
  rounding.
- A band with an overlap of 1e300 mm sews nothing: the stitch engine
  refuses an object larger than 3 m with its settings (`too_large`), as
  for any wrong size.

**Checked, no change.**

- The probes, after the fixes: travel 1 m to 1.8 km apart (2 ms each);
  1,000 to 20,000 fills in a row (the measure 4 ms for 20,000); Quicker to
  Sew with settings that are not numbers, below 0 and very large on 400
  threads (a trim distance that is not a number is refused by the range
  check of a project, as the app applies it); test swatches of the eight
  settings with six wrong ranges each; lean and bands with wrong numbers
  (a lean of ±1e300 or not a number, band 5 of 0, band 1 of 4 × 10^9, an
  overlap that is not a number); ten machine files (empty, an end only,
  jumps only, color changes only, 400,000 stitches at one point and in a
  square, 100,000 color changes, 200,000 trims, stitches of 1 km, travel
  1.8 km apart). No panic, no stitch out of the range of a project, a
  second fix fixes nothing, and no case takes more than 4 s.
- Rules 3, 5 and 9: the code and the documents of the phase name no
  closed-source program; no `unsafe` code; no new dependency (the phase
  changed no `Cargo.toml` on the main branch); the trigonometry of the
  engine code is `emb_geom::math`.
- The documents against the code: about 120 names and 34 values of ADR
  0167 to 0175, the plan, `CLAUDE.md`, the help and the inventory are in
  the code with the quoted values (the exceptions are above). The
  numbers that two documents share agree. `CLAUDE.md` and the spec have
  the same rules. The help in four languages has the same blocks.
- The pictures of the windows (117 s): 420 scenes in four languages, 680
  pictures, no error, and each window fits a screen of 1366 × 768. 611
  pictures changed since the last full run: the windows of the phase,
  the Edit Nodes button of Object Properties, and the windows that the
  tutorials of P19 Part 2 changed. The texts that do not fit are the
  titles of dock tabs and the lists of styles in Spanish and Japanese, as
  before. The View Options window is wider in German and Spanish than in
  English; it fits the screen.

**Exit tests.** Milestones 1, 2, 5, 6 and 8 are met. Milestones 3 and 4
are made in the software; their sew-outs are open. Milestone 7 was
measured, and the owner kept the way of today. Milestone 9 is not
started.

## Audit of P21 (2026-11-24)

After the fourteen milestones of the letter shapes, a check of the code
and the documents: probes with hard and wrong input for the split of the
outline, the stroke finder after it, the tuning of the ends, the route,
the untangled rungs and the parts of a stitch file
(`crates/emb-cli/tests/p21_probe.rs`;
`cargo test --release -p emb-cli --test p21_probe -- --ignored --nocapture`,
with `EMB_FONT_DIR` for the fonts of a folder), the fonts of the owner's
computer as lettering, code that is not needed, the rules of the spec,
the translations, the help, the pictures of the windows and the
documents.

**Fixed.**

- **A picture of a symbol font stopped the program.** The font Webdings
  has pictures at the places of the letters. For the picture at "K", the
  stroke finder made a column whose two sides lie on each other. The area
  of such columns (`region::fill_nonzero`, Milestone 12) came from the
  overlay as 526 areas, most of them with no area, and with one ring of
  3,274 points, most of them less than a hundredth of a font unit apart.
  `region::offset` did not come back from that ring in ten minutes, and
  the layout waits for this step, so the program did not answer. Now a
  ring with no area is left out, and a ring with a side of almost no
  length loses the points that are nearer than a millionth of the size
  of the rings to the line between the others: 13 of the 3,274 points
  stay, with the same area. The picture takes 0.05 s. The release
  v0.4.0 does not have the fault (0.3 s for the same picture, measured
  with a build of its tag): it came with the columns of P21, and it was
  in no release.
- **Lettering with a height below 0 stopped the program.** The step that
  takes the crossing stitches out of a column (Milestone 12,
  `Column::untangled_rungs`) makes pairs across the column at a step that
  is a part of the height of the lettering. With a step of 0 it made a
  pair at each billionth of a mm: in the probe, a column of 40 mm asked
  for 34 GB of memory and the process stopped. The program does not make
  lettering with such a height, but the loader does not check the height
  of lettering: a project file with a wrong number opens, and the next
  change of that lettering lays it out again. Now the step gives at most
  20,000 pairs between two rungs.
- **A long bean stitch in a stitch file was slow.** The rule for a bean
  stitch (Milestone 13) compared the end of each leg with all the legs
  before it: the parts of a bean stitch of 20,000 stitches took 0.25 s,
  and of 100,000 stitches 7 s (View > Stitch Parts and Recognize Objects
  use this step). The needle holes are in a grid now: 0.07 s for 100,000
  stitches and 0.3 s for 400,000. The parts are the same.
- **Lettering much higher than a design can be did not end.** The layout
  measures the middle width of each column at steps of 0.25 mm (P20
  Milestone 5), so its time went up with the height: 0.3 s for 1 km, more
  than two minutes for 1,000 km. A design cannot keep such lettering, but
  the layout came before that check. A column is measured at 20,000
  places at most now (5 ms for each height). This was so before P21.
- **A glyph much larger than its capital height took ten times as long
  with the split.** Each piece of the split got a grid of the largest
  size: a glyph 1,000 times its capital height (a damaged font) took 24 s
  in the layout (1.8 s with no split). A glyph larger than ten capital
  heights is not a letter, and it is not split now.
- **The app and the font tool did not make a font in the same order.**
  Convert in Lettering > Fonts rounded the coordinates before the choice
  of the fill letters, the font tool rounds them after it (Milestone 6).
  The app has the order of the tool now.
- **The help said that four fonts of earlier versions have a score below
  65.** Since P21 they have 87, 91, 95 and 75 (Slab Heavy, Fat Face
  Serif, Shrikhand, Great Vibes). The help in four languages, the text of
  the font package (the zip file is made again; its four fonts are the
  same bytes), the inventory and the comments say now that the score was
  below the limit when the fonts left the program. If they come back into
  the program is the owner's choice (`docs/design/open-work.md`).
- **Code that is not needed.** Removed: a public function with no caller
  (`Font::char_of`), a field that nothing read (`Faults::letters`), two
  parameters that had one value in all calls (`Rails::geometry`,
  `letter_faults::run`), a constant of 0 (`route::TOUCH`), and a field of
  the split that only tests read (now a test field). One test for two
  pairs across a column that cross (`emb_stitch::satin::pairs_cross`; it
  was written five times, for the score, the bench, the choice of a split
  and the untangled rungs), one for a point in rings that do not overlap
  (`region::rings_contain`, six times), and one each for a clear line in
  a shape and for the distance of a point out of an outline (two times
  each). Five doc comments were on the wrong function (a new function
  was put between a comment and its function), and nine comments
  described the stroke finder of an earlier milestone.
- **The documents.** `CLAUDE.md` said six milestones and that the
  Japanese fonts are made with no `--extend`; the open-work list had the
  phase as started; the plan and the roadmap had the status of Milestone
  6. Five ADRs had no note of the later ADR that changed them (0146,
  0147, 0148, 0152, 0156). Wrong numbers: the bean stitch rule ("a third"
  for 0.3), the step of Milestone 5 that cuts a column at one pair (step
  4), the trims of 刺繍 in the lettering bench after Milestone 12 (one
  fewer at three sizes, not the same), the stitches of Lettering Circle
  after Milestone 14, the corrections of Milestone 10 (17 characters, not
  16 letters), the spikes after Milestone 2 (33 % to 83 % of before, not
  a third to a fifth), the date of ADR 0158, the scores of the Japanese
  fonts in the inventory (93 and 96 after P21), and the characters with
  two layers on more than 3 % (9 at 10 mm and 6 at the larger sizes; the
  open-work list had the 17 of P20). The inventory and the README name
  the phase now. The note of a correction file named two letters that
  have no correction since Milestone 11.

**Left as it is.**

- **The route of a letter of a serif font of the computer was slow.** A
  letter with 6 to 8 columns took 2 s to 7 s in the route thread of its
  font (Georgia: 32.8 s for the 62 letters and digits; Times New Roman
  18.1 s; Arial 0.6 s). The letters show at once and get their routes
  later. The time is in the search of the sew order, which is made again
  for each place where a column can be cut (P17 and P20). The split of
  P21 does not change it (Georgia with no split: 35 s); the stop rule of
  Milestone 5 (a cut is also tried for a column on top) adds a quarter
  (25 s with the rule of before). After the audit, the owner chose a
  faster route (ADR 0161): the same routes, Georgia 7.6 s, Times New
  Roman 4.6 s, Webdings 19.8 s (50.9 s), and the converter 3 to 4 times
  faster. The second part (ADR 0179, 2026-11-26): one search for the
  links of an edge, and the routes of a font of the computer on the disk:
  the same routes, Georgia 2.4 s, Times New Roman 1.7 s, Webdings 11.8 s,
  and a second session reads the routes at once.
- **Symbol fonts are slow in the route thread.** The first ten pictures
  of Webdings have 12 to 29 columns each, and the route of one took
  0.1 s to 8 s (122 s for the 76 characters of the probe, with 16 fonts
  at the same time); with ADR 0161 it is 2.5 times faster.
- **Shapes that are not letters are slow in the route thread.** A wheel
  of 300 teeth takes 47 s (259 columns: the tuning of the ends measures
  all the columns again for each end), and 94 s with a hole of 300
  teeth; a comb of 60 teeth takes 16 s (the route), 400 dots 15 s (2 s
  in the probe of P20, which had no tuning of the ends). The layout
  waits only for the stroke finder: at most 5.2 s in the probe (a
  spiral of 30 turns; the same with no split). A glyph 1,000 times its
  capital height takes 1.7 s in the layout and 46 s in the route thread.
- **Copies that stay.** The score has a copy of the rail projection of
  the stitch engine with another tolerance (`quality::Rail`); the stroke
  finder thins a line with its own function (`stroke::thin_line`, as
  `path::simplify`); the walk along an outline and the first hit of a
  line on the outline are written three times each; the letter fault
  bench has its own steps for a letter of a TrueType font and its own
  constants. One function for each can change the numbers of the fonts,
  so it needs a font remake as its proof.
- **Paths that may not be needed, not measured:** `stroke::in_outline`
  (Milestone 9) next to `stroke::clip_ends` (Milestone 11), the
  `trace_side` path of Milestone 2 (only where a free end has no outline
  round it), and the second `tune::round_parts` of each letter. Each
  needs a count on the benches and a font remake.
- A column with its stitches 0.02 mm apart (no machine sews it) is a run
  in the parts of a stitch file: its needle holes are nearer to each
  other than the size of a hole.
- The plan has 77 and 76 for the crossing pairs of Varsity before P21 in
  two tables, and 1.66 % and 1.67 % for the open area of Anton; the code
  of that day would have to run again to say which is right.
- Long sentences in ADR 0148, 0157, 0158 and 0159 (the lists of the
  conditions of a mitre, a ball, an elbow and the untangled rungs). The
  notes of `CLAUDE.md` for Milestones 11 to 14 have short sentences now.

**Checked, no change.**

- The probes: 43 outlines (letters with 12,000 points, wheels of
  60 to 1,500 teeth, combs, stairs of 12 to 400 steps, rough edges, a
  spiral, rings in each other, 400 dots, a lattice, 40 letters on each
  other, slivers, empty rings, sizes from 1e-6 to 1e9 units, a point
  that is not a number or at infinity, a capital height of 0, below 0
  or not a number), 15 heights of lettering from below 0 to 1,000 km,
  17 columns for the untangled rungs, 12 stitch files of up to 400,000
  stitches, and the 360 font files of the owner's computer as lettering
  at 25 mm (the letters, the digits and 14 other characters of each).
  After the fixes: no crash, no hang, no stitch out of the range of a
  project. All 360 fonts sew; a font takes 5.6 s on middle, and 17 fonts
  take more than two minutes (the slowest is Courier Std Bold Oblique
  with 298 s; 16 fonts were made at the same time). The split covers
  each shape within 0.2 % of the stroke finder with no split, or better,
  and the tuning and the route take no cover away (one measure at each
  step).
- Rules 3, 5 and 9: the documents and the code of the phase name no
  closed-source program (a search for 45 product names); no `unsafe`
  code; one new dependency between crates of the program (`emb-letter`
  uses `emb-stitch`, in the spec and in ADR 0150) and no new crate of
  others; the trigonometry of the new code is `emb_geom::math` (the test
  code has its own, as the rule permits).
- The documents against the code: about 60 constants and 75 functions,
  types and fields that ADR 0147 to 0160 and the plan name are in the
  code with the quoted values (the one exception is the bean stitch
  rule, fixed). The numbers that two documents share agree (the chain of
  the survey of Milestones 12 to 14, the trims of the fonts, the mean
  scores, the snapshot history). The rules of `CLAUDE.md` are the rules
  of the spec.
- Translations and help: the phase added no text of the program; the
  one help change of the phase (the pointed end of a column does not
  count) and the change of this audit are in the four languages.
- The pictures of the windows (129 s): 409 scenes in four languages, 636
  pictures, no error, and each window fits a screen of 1366 × 768. 189
  pictures changed since the run of 2026-11-22: the Lettering window (the
  letters of Milestones 10 to 14), and the windows and panels that the
  fixes from the browser trial changed after that run. The texts that do
  not fit are the titles of dock tabs, as before. The Options window is
  wider in German and in Spanish than in English (the label of Simple
  mode is long); it fits the screen.

**The owner's choice after the audit.** The fonts of earlier versions
with a score over 85 come back into the program: Slab Heavy (87), Fat
Face Serif (91) and Shrikhand (95). The program has 68 embroidery fonts;
Great Vibes (75) stays in the package "Fonts of earlier versions". The
three come before the fill fonts, and the corpus design
`embroidery-fonts-9` shows them (ADR 0115). Their font files are the files
of the package, made again with the code of the audit.

**Exit tests.** The software parts are met or met in part, as the plan
says for each milestone; the sew-out is open. The kit `out/p21-sewout`
has the fonts of Milestone 14. The fonts of the program are the same
files with the code of the audit and of ADR 0161 (all fonts and packages
made again). Two letters of the packages changed with the clean area of
columns of the audit: the pilcrow of Neucha (its columns crossed
themselves; it is a fill letter now) and one column of the pilcrow of
Great Vibes.

| Milestone | Exit test | State |
| --- | --- | --- |
| 1 | No rail point out of the outline in the middle of a column; a quarter of the crossing pairs; half the bulges of Anton and Pacifico | Met for the rail points, the open area, the spikes and the open corners; not met then for the crossing pairs, the sides that go back and the bulges (the ends of columns went to Milestone 2, the crossing pairs to Milestone 12) |
| 2 | A tenth of the spikes; at most 5 % of the convex corners open; no stitch across a notch | Met in part (spikes 33 % to 83 % of before; Milestones 8, 11 and 14 made the rest: 0 or 1 needle point out in each font of the bench) |
| 3 | No open corner in five letters; at most 1 mm of bulges and 0.5 % open area in each font | Met in part (Varsity "X" and "x" kept open corners; Anton and Pacifico kept bulges and open area) |
| 4 | The bench runs in CI; spikes lower the score; no font of the program below the limit | Passed |
| 5 | At most 5 % of the joints with the column that ends on top; no run out of the outline; the trims of the eight words as before the split | Met in part (columns on top over 5 %; runs 0.2 mm or less out; trims 48, 49, 54, 54, 54) |
| 6 | The embroidery fonts as good as lettering in their source fonts; each font at the limit or more; the owner's sew-out | Passed in software; the sew-out is open (owner) |
| 7 | A trial: a middle line from a Voronoi diagram | Made; the grid stays (ADR 0151) |
| 8 | A trial: strokes from a split of the outline | Made; the owner chose the split for Latin letters, kana and kanji (ADR 0152) |
| 9 | Friendly Serif "M", "N", "V", "X", "Y", "n": no spikes, the same joints on the two sides | Passed for Friendly Serif; Pacifico "k", "m", "w" and Block Sans "9" were worse |
| 10 | The letters of the four work areas: no needle point out, open area under 3 mm2 | Passed for the corrected letters; longer bridges and a step for balls left out |
| 11 | Jazz Hand "i", "j" and Bookish Slab "S", "9", "r" as good with no corrections | Passed (five corrections removed) |
| 12 | Less open area and fewer crossing pairs in the survey | Passed (39 % and 82 % less) |
| 13 | Less open area in the survey | Passed (12 % less). The measured columns of stitch files went from 95.7 % to 93.5 % (94.3 % after Milestone 14; the limit is 90 %) |
| 14 | Fewer needle points out of the outline in the survey | Passed (80 % fewer) |

## Audit of P20 (2026-11-20)

After the six milestones of Japanese lettering, a check of the code and
the documents: probes with heavy and wrong input for the stroke finder,
the route, the layout, the font files and the font axes
(`crates/emb-cli/tests/p20_probe.rs`, `crates/emb-app/src/p20_probe.rs`;
`cargo test --release -p emb-cli --test p20_probe -- --ignored` and
`cargo test --release -p emb-app -- --ignored probe_p20`), the rules of
the spec, the translations, the help, the pictures of the windows and the
documents. A project-wide list of the open work is in
`docs/design/open-work.md`.

**Fixed.**

- **The route left out parts of letters with many parts.** The route keeps
  the sets of sewn parts as bits. They were the bits of a `u32`, and
  Milestone 4 let the beam search take letters of up to 64 parts (24
  before). In a release build, the parts after the 32nd were the same
  bits as the first ones, so the search stopped early: in the probe, a
  comb of 60 teeth was covered 91 % before the route and 49 % after it.
  Kanji with many strokes have more than 32 columns after the crossings
  are cut. The sets are the bits of a `u64` now (ADR 0144). The two
  Japanese fonts were made again: in Noto Sans JP, 醸 had no stitches (its
  route kept no part) and 鬱 had 36 of its 56 columns; Zen Maru Gothic had
  no such letter, and the scores stay 89 and 88. Lettering in a TrueType
  font had the same fault for letters of 32 to 64 parts since Milestone 4.
  The bundled embroidery fonts and the other font packages were made
  before Milestone 4 (at most 24 parts), so they do not change.
- **A glyph far larger than its capital height ended the program.** The
  stroke finder puts a grid of cells over a glyph (200 cells for the
  capital height) with no limit on its size. A glyph 14,000 times its
  capital height asked for 1.6 TB of memory, and the process stopped. A
  TrueType font on the computer with a small em and a wide glyph can do
  this. A grid now has at most 2,048 cells on a side
  (`grid::MAX_SIDE`; a glyph has about 350); a glyph more than ten times
  its capital height gets larger cells. The route, the tuning and the
  quality measures use the same grid.
- **Lettering 1 m high was not sewn.** The check of the size of an object
  (at most 3 m, `emb_stitch::MAX_OBJECT_MM`) added each distance setting
  of the lettering round its letters, the height too. Two letters 1 m
  high and 2.2 m wide were refused. The height, the spacing, the kerning,
  the underline and the trim length are not counted now: the letters
  have them already. (This was so before P20.)
- **A long Japanese text made the program slow while its routes came.**
  The app laid the lettering out again each time the route thread made
  new routes. A text of 496 characters was laid out 146 times in the
  173 s of its routes, each time up to 0.1 s on the thread of the screen.
  Now the lettering is laid out again at most one time a second while the
  thread works (78 times in 159 s for the same text), and at once when it
  ends. One layout of such a long text still takes 0.1 s.
- **An undo took the routes away.** The routes of a new text go into the
  last edit (`Document::amend`). If another edit came before the routes,
  an undo of that edit took the letters back to no routes, until the next
  change of the lettering. Now an undo, a redo and a change of the design
  tab lay the lettering out again with the routes that its font has
  (`FontLibrary::recheck_routes`).
- **A fault in the route of one letter stopped all routes of its font.**
  The route thread of a font ended, and the app drew a frame every
  150 ms with no end. Now the thread goes on, and that letter keeps no
  route.
- The header of a font file (the font lists of a large font) refused a
  family name of spaces, but the font file was read with it. The two
  readers have the same rules now.
- The documents: the inventory did not name the work of P20 (the rows
  Lettering, TrueType conversion and Embroidery fonts have it now), and
  eleven rows were marked partly done with all their jobs done (split
  window, zoom, dockers, styles, viewing modes, options, machine formats,
  productivity, appliqué, asset management, sketch mode). The plan of P10
  said that CI had not run, the plan of P17 did not name Milestone 8 as
  done, and the plan of the 3D view said "Started".

**Left as it is.**

- The font lists read a large embroidery font in full to draw its name in
  its font: 0.3 s for each Japanese font, one time in a session. The
  header gives the other values.
- The route of a kanji is made one time in a session for each font of the
  computer (0.004 s to 0.56 s in a thread); the routes are not kept on
  the disk. Lettering in a saved design keeps its routed letters.
- A letter with more than 64 parts keeps the order of the stroke finder
  (no route). No character of the reference set has so many.
- Stitch objects larger than 3 m are not sewn (a long line of text at a
  large size); the probe texts have lines.
- The あ of Zen Maru Gothic (a gap in its inner stroke) and the 17
  characters with two layers on more than 3 % (see the plan).

**Checked, no change.**

- The probes: 26 texts and the size ranges of 5 texts (a line of the reference set, 992 characters in
  lines, 120 lines, sizes from 0.5 mm to 1 m, characters that the font
  does not have, marks and variation selectors, stacked text, bold and
  italic, spacing of −50 mm and 500 mm), 11 outlines (a ring of 20,000
  points, a sliver, all points the same, an empty ring, a star that
  crosses itself, 50 rings in each other, 400 dots, a lattice of 24
  strokes, a comb of 60 teeth), 317 wrong values in a Japanese font file
  (93 refused, no problem), 7 damaged headers and 9 wrong axis values of
  the variable Noto Sans JP (no problem; a weight out of the range of the
  font takes the nearest weight). No crash, no hang, no stitch out of
  range; the slowest outline is 2 s (400 dots). In the app: a text of
  496 characters gets the routes of all its letters, a font file of more
  than 4 MB that is damaged after its header is refused when it is used
  (2 ms for each try), and each Japanese font takes 0.3 s to read.
- Rules 3 and 9: the changes of the phase name no closed-source program
  (the names of fonts are names of fonts, and the names of their makers
  are in their license texts); no `unsafe` code; the new dependency `i_overlay` (the
  back end of `geo`, pure Rust) is in the spec and in the list of
  licenses, and `ttf-parser` has one more feature (`variable-fonts`, no
  new crate); the new engine code has no trigonometry of its own.
- Translations: the 4,315 texts of the template are in German, Spanish
  and Japanese. The help topics *Lettering* and *What is new* describe the
  phase in four languages.
- ADRs 0141 to 0146, the plan, the spec, the README and `CLAUDE.md` name
  each part of the phase. The program is 83.8 MB (83.3 MB after P18): the
  Japanese fonts are in a font package.
- The pictures of the windows (113 s): 48 changed since the run before
  (the Lettering window with Arabic and Devanagari text, the Fonts window,
  the help). The texts that do not fit are the titles of dock tabs and the
  last number of the ruler at the edge of the canvas, as before. The line
  of the smallest size in the Lettering window shows only for Japanese,
  Chinese or Korean text in a font of the computer, so no picture has it
  (the fonts of the program have no Japanese letters); it is a label that
  wraps.

**Exit tests.** The automated parts passed; the sew-outs are open. The
kit `out/p20-sewout` was made again after the fix of the route.

| Milestone | Exit test | State |
| --- | --- | --- |
| 1 | The measure runs in CI and gives the numbers of today | Passed |
| 2 | No character all tatami from 15 to 80 mm; each column wider than 8 mm with split stitches or as a tatami column | Passed |
| 3 | Two layers on at most 3 % of each character, 95 % of each shape covered; a sew-out with no lumps and no gaps | Covered 95 % or more passed; two layers on more than 3 % for 17 characters; the sew-out and the choice of the crossing rule are open (owner) |
| 4 | 刺繍東京 at 20 mm with at most half the trims; a new kanji shows at once | Passed (23 trims of 48) |
| 5 | 刺繍 at 20 mm is 20 mm high (± 5 %); no satin column under 0.8 mm at 10 mm | Passed (20.1 mm; 0.81 mm) |
| 6 | A font package with the kana and the 2,136 jōyō kanji and a score of 65 or more; a test sheet sews well | The package passed (scores 89 and 88); the sew-out is open (owner) |

## Audit of the whole project (2026-11-20)

After the audit of P18, a second check of all crates and documents (the
first was on 2026-10-25, after P10). The owner asked for three things:
code that the program does not need, documents that are out of date, and
oversights of the architecture.

**Fixed: architecture.**

- **The program could save a design that it could not open again.** The
  limit of a project file (all parts less than 1 km from the origin, and
  real numbers) was a rule of the loader only. A script that moved the
  objects 2 km (`move_objects(objects(), 2000000.0, 0.0)`), or that
  divided 0.0 by 0.0, gave a design that the program saved; the file did
  not open, and the save put it in the place of the good file. A typed
  move or scale, and a machine file with a stitch km away, gave the same.
  A writer of machine files splits a long move into the largest moves of
  its format, so a move of 10^9 mm was 80 million records. Now
  (ADR 0139):
  - a document does not make a change that puts its design out of range:
    the design of before comes back, the history gets no step, and a
    notice says why ("The change was not made");
  - `project::save` reads its text again before it writes the file: a
    design that the loader refuses is not written, and the file that is
    there stays;
  - a script that makes such a design gets an error, and a machine file
    with a stitch more than 1 km from the center of its design gives an
    error;
  - the loader, the document and the artwork readers use one check
    (`project::in_range`, `project::out_of_range`).
- **Two engine crates were not in the check for the same numbers on all
  systems (ADR 0003).** The test `emb-geom/tests/determinism.rs` had the
  eight engine crates of 2026-10-25; the sketch crate and the script
  crate came later. The power of a parameter expression of a sketch
  (`2 ^ 0.5`) used the math library of the system; it uses
  `emb_geom::math::pow` now. The test also stopped at the first
  `#[cfg(test)]` of a file, so the code after a test module of another
  file (`#[cfg(test)] mod probe;`) was not checked. It reads each line
  that is not a test now, and has a test of its own.
- **The worksheet of the command-line tool named a topping for a design
  with no topping.** `emb-cli output` copied the topping of the fabric;
  the app left it out if the design says that it has none
  (`Design::no_topping`). The rule was written three times (the app, the
  tool, the 3D view), and a function for it was in the model with no user
  but its test. All three use `Fabric::topping_for` now.

**Fixed: code that the program does not need.** Removed, because no code
used them, or only their own tests: `ButtonholeShape::has_eye`,
`buttonhole::local_size`, `family::preset_clipart`, `CheckMap::thread_at`,
`Weave::has_pile` (the 3D view takes the pile from the relief of the
fabric), `FabricCatalog::topping_of` (see above), `Design::remove_knockout`
and `Design::set_knockout_overlap` (`add_knockout` sets the overlap, and
the Lettering window changes the knockout of the lettering). The three
copies of the range check of a point are one function.

**Fixed: documents.**

- The spec. The list of the crates had 9 of the 13 crates (no
  `emb-sketch`, `emb-script`, `emb-cli`, `emb-thumbnail`), and
  `emb-render` was a "2D thread preview (later: 3D)". The order of the
  crates did not show that `emb-model` uses `emb-sketch`. The ribbon had
  5 of its 12 tabs. The fields of a machine profile and of a hoop preset
  had no trim settings, needles, heads and cap frames, and the stitch
  kinds had no speed functions. Phase 0 said that CI was deferred, and
  P10 that the first release build was open (three releases are made).
  The test table named two folders that do not exist
  (`tests/differential`, `tests/sewouts`); the P5 plan and the P5 exit
  text named the second one too (the photos of sew-outs stay with the
  owner). The transfer method was an open
  question (Send to USB passed on 2026-11-16).
- The README: thirty embroidery fonts (the program has 65, and the font
  packages 72 more); "all 14 roadmap phases" (P16 to P18 are done in
  software); no product view, no 3D stitch view, no text shaping. A new
  test compares its numbers (fonts, machines, thread charts, tutorials,
  formats) with the program, as a test does for the help since the audit
  of P17.
- `CONTRIBUTING.md` said that the help topics are in English only (they
  are in four languages, ADR 0084).
- The roadmap (the P1 row: CI "runs when the repository is on GitHub"),
  the export plan (Milestone 6 "Done, except CI and the Ink/Stitch
  comparison": both are closed) and the inventory (the rows of the
  viewing modes, of the asset management and of Recognize Objects did
  not name the work of P17 and P18).
- A help text for the new notice (*Questions and problems*, four
  languages).

**Checked, no change.**

- Dependencies: each dependency of each crate is named in its code, and
  none is used only by tests. No source file is out of the module tree.
  Each tracked file of `data/`, `tests/`, `packaging/` and `tools/` has a
  user; the fonts of the font packages are not in the repository a second
  time.
- Lints: 16 `too_many_arguments`, one `type_complexity`, one
  `vec_init_then_push` and one `linker_messages`; no `dead_code`, no
  `TODO` or `FIXME`, no `todo!`, nothing deprecated.
- The other 25 public functions that only tests use are test helpers of
  the app (`#[cfg(test)]`) or the measures of exit tests
  (`parts::kinds_of_records`, `view::lay_design`, `Embroidery::of_segments`,
  `Laid::max_height_in`, `write_machine`).
- Rules 5 and 9: no cycle of crates. CI, the packaging test, the scan of
  the translations and now the determinism test have the same ten engine
  crates. Twelve crates forbid `unsafe` code; `emb-thumbnail` is the
  exception (ADR 0046).
- The 13 loops over a hash map or a hash set in the engine crates sort
  their result or do not depend on the order.
- The program starts another program only to show a folder, to open a
  file or a mail, to ask for a new version (`curl`, ADR 0109) and to
  start itself again with another renderer. No other code uses the
  network.
- `CLAUDE.md`: each code name and file path in it is in the code (a
  script checked them, and those of the spec, the README,
  `CONTRIBUTING.md`, the help and the inventory), and its rules are the
  rules of the spec. The four language files have the same 4,313 texts.

**Left as it is.**

- `emb-app/src/sketch.rs` has 6,500 lines (sketch mode: tools, keys,
  drawing), `AppState` has 185 fields, and `ribbon::commands::meta` is one
  table of 1,560 lines. They work and have tests. A split of `sketch.rs`
  into a folder module (as `ribbon/`, 2026-10-29) is the next step when
  sketch mode gets more work. *Done on 2026-11-20 (owner request):
  `sketch/` is a folder module of twelve files and its tests. Each item
  moved with no change; the items that more than one file uses are
  `pub(super)`. The three longest functions (`draw_overlay`,
  `handle_input` and `make`, 340 to 500 lines) are as they were.*
- The ADRs name the code as it was at their date (a name in each of
  ADR 0042, 0124 and 0127 is gone or has another name now). An ADR is a
  record, so they stay.
- The math functions of Rhai (`sin`, `exp`) use the math library of the
  system. A script runs one time, and its result is in the design
  (ADR 0139).
- The check for public functions with no user compares names: a method
  with a common name (`new`, `width`) can pass it.
- The open items of the audit of P18: a stitch file that sews one fill
  many times at one place, and no EPS or AI file of another program is
  tested.

**Open: needs the owner or test users.** No change: the tables of exit
tests in the audits of P16, P17 and P18, and the list in "Sew-out tests of
2026-11-16".

## Audit of P18 (2026-11-20)

After the eight milestones of the first part (designs from other
programs) and the nine milestones of the second part (the 3D stitch
view), a check of the code and the documents: probes with wrong and heavy
input for each reader of the files of other programs, the rules of the
spec, the translations, the help, the pictures of the windows and the
documents. The second part had an audit of its own in Milestone 9 (a
design 1 km wide, ten open designs; `docs/design/p18-view-m9-report.md`).

**Fixed.**

- **An EPS file could stop the computer.** A probe
  (`emb_formats::eps::probe`) runs each of the 353 operators of the
  reader with 45 sets of wrong operands (15,885 cases, in a debug build,
  which finds the overflows of whole numbers), and 50 programs that ask
  for much time or memory, each in a process of its own with a watch on
  its memory. Before: a program that painted in a loop with no end
  (fills, circles, strokes, or a long path that `gsave` copies) used more
  than 4 GB in 4 s; the first run of the probe stopped the work session
  of the audit. A program that made subpaths with no end did not stop in
  2 minutes: each new point counted all the points of the path again.
  Now the path keeps its length, a painted path and a copy of the path
  count for the memory limit (256 MB), and the 100,000th painted path
  stops the program with a warning. After: each of the 50 programs stops
  in less than 1 s and 350 MB; the 15,885 cases have no crash and no hang,
  and none takes more than 20 ms.
- **Shapes far away could make a project that does not open.** A large
  transform in an EPS file, or a number such as 1e30, gave shapes many km
  from the design. The program refuses a project with such a shape when
  it opens (the limit is 1 km, `project::MAX_COORD_MM`). Now all artwork
  readers (SVG, Ink/Stitch, PDF, AI, EPS, EMF, WMF) leave out a shape with
  a point farther than 1 km or with a wrong number (`svg::drop_far`), and
  a warning gives their number.
- **An Ink/Stitch file with a large repeat count took all the memory.** A
  probe (`crates/emb-cli/tests/p18_probe.rs`) sets each of the 136
  settings that the reader reads to 14 wrong values on each shape of the
  test badge (1,904 cases), and sews the design. With
  `center_walk_underlay_repeats="1e9"` the reader made 500 million
  underlay layers (more than 3 GB in 1 s). Now the reader takes at most
  10 repeats of a center walk, 4 of a bean stitch and 100 mm of
  `expand_mm` (a larger expand made an object many km wide), each with a
  warning. After: no problem; the slowest case takes 1.9 s (an expand of
  100 mm).
- **An outline could give its shape to an object of each color.**
  Recognize Objects matches the outlines to the objects of each stitch
  object (one for each color) alone. An outline round the design (a
  background), with only one small object of a color in it, gave that
  object its shape. In the probe, 5,000 colors and one outline round all
  became 5,000 fills of the background (5.3 million stitches in place of
  90,000). Now an outline takes objects only if they cover a quarter of
  its box (`part_outlines::MIN_COVER`). The exit test of Milestone 7 gives
  92.5 % (92.8 % before).
- **F1 did not open the topic of two windows.** The Tilt View window (the
  second part, Milestone 8) and the Product Photo window (P16) had an id
  that was not their name in the list of the help (`help::WINDOW_HELP`).
  Now their ids are these names, F1 over the Tilt View opens the topic
  *The 3D view*, and a test checks that each name of the list is a window
  of the program.
- The first error of an EPS file can be a name of thousands of letters
  from damaged data; the warning shows its first 40 letters now.
- The heading of P18 in this roadmap said that the first part was not
  started and named a helper program for EPS and CDR files. The README
  did not name EPS files, Recognize Objects or Ink/Stitch files.

**Left as it is.**

- A stitch file that sews one fill at one place many times: each layer
  is the underlay of the last, and the time to recognize it grows with
  the square of the rows (200 layers: 4.5 s; 500 layers: 28 s). The
  Recognize Objects window does this work when it opens, so the window
  waits. The corpus designs take at most 0.26 s each (85 designs in
  3.2 s), and many separate fills take a time that grows with their number
  (2,000 fills in 1 s).
- No EPS or AI file of another program is tested. The AI operators come
  from the format as it is known (its published description could not be
  read). A large procedure set of a commercial program can use an
  operator that the reader does not have; the warning names the first.
- An EPS program stops at 100,000 painted paths, 40 million steps or
  256 MB of memory; the import keeps what it painted before.
- A CDR file gives a message only. No font of Ink/Stitch is bundled (the
  owner chose a test only, 2026-11-20).
- The limits of the second part are in
  `docs/design/p18-view-m9-report.md` (the picture on the approval sheet,
  the sew-out animation, the short quality measure).

**Checked, no change.**

- Rules 3 and 9: the changes of the phase name no closed-source program
  (the names are the header line of EPS files and the brands of thread
  charts); no `unsafe` code; the new dependency edges (`emb-art` on
  `emb-stitch`, `emb-letter` on `emb-formats`, `flate2` in `emb-formats`
  and `emb-render`) are in the spec, and `flate2` is pure Rust and was
  already in the list of licenses; the trigonometry of the new engine
  code goes through `emb_geom::math`.
- Other input of the probes with no problem: Ink/Stitch fonts (45 cases:
  wrong page sizes, guides, transforms, widths, kerning and scales; 26 are
  refused by `EmbFont::validate`, the others sew), stitch files (15
  kinds, with and without outlines: no stitches, 10,000 stitches at one
  point, a stitch of 1 km, a column at the edge of the range, rows
  0.001 mm apart, 100,000 random stitches, 50,000 parts, 5,000 colors),
  and the fits of outlines (sizes of 0, two points on each other, an
  outline far away, 10,000 small outlines).
- Translations: the 4,308 texts of the template are in German, Spanish
  and Japanese, none missing and none extra.
- Help: the topics `artwork.md`, `file-formats.md`,
  `objects-and-stitches.md`, `troubleshooting.md`, `3d-view.md`,
  `checking.md` and `whats-new.md` describe the phase in four languages;
  F1 opens a topic from the Recognize Objects and Tilt View windows.
- ADRs 0122 to 0138; the two plans, the reports of the second part, the
  inventory, the spec and `CLAUDE.md` name each part of the phase.
- The pictures of the windows (636): the texts that do not fit are the
  titles of dock tabs, as in the audit of P17. The program is 83.3 MB.

**Exit tests.** The automated parts passed; the tests of the owner, of
testers and of users are open.

| Part | Milestone | Exit test | State |
| --- | --- | --- | --- |
| 1 | 1 | 90 % of the stitches of the corpus as DST in a part of their kind | Passed (97.1 %) |
| 1 | 2 | The width of a column within 0.2 mm and its spacing within 10 % | Passed (98.9 % of the stitches) |
| 1 | 3 | The angle of a fill within 5° and its row spacing within 10 % | Passed (99.9 % of the stitches) |
| 1 | 4 | A logo with lettering from a machine file sews at 150 % with the density of the first size | The automated part passed (0.89 to 1.14 of the density); the sew-out is open (owner) |
| 1 | 5 | Three Ink/Stitch files of testers open with their objects, kinds and colors; one sews | The test badge passed; the files of testers are open |
| 1 | 6 | A corpus design written for Ink/Stitch opens there with the same objects; a converted font sews at its sizes | The round trip passed (85 designs, 2,768 objects; Cats at three sizes); the test in Ink/Stitch and the sew-out are open (owner) |
| 1 | 7 | A corpus design as outlines and as DST becomes objects of the kinds of the source | Passed (92.5 % of 1,819 objects; each fill within 5°); the test of the owner is open |
| 1 | 8 | EPS files of three kinds open with their colors and shapes; a CDR file gives the message | Passed; the EPS and AI files of testers are open |
| 2 | 1 | The view bench in CI; a report with the numbers and a picture of each fault next to its photo | The bench runs in CI; the sew-out of the reference set and the small computer are open |
| 2 | 2 | Two thread weights show two widths; a matte thread has no highlight; linear light | Passed |
| 2 | 3 | The heights of a border, a satin with underlay and puff; 100,000 stitches in less than 1 s | Passed (0.17 s) |
| 2 | 4 | Eight satin columns have eight brightness values; each area within 3 % at each zoom; the compare with photos | The tests passed; the compare with photos is open (owner) |
| 2 | 5 | The budgets of pan, zoom, the first view and a change; no missing tile | Passed on the development computer; the small computer is open |
| 2 | 6 | Thin lettering on a towel with no topping is partly lost; each fabric at three zooms | The pictures are in the bench; the compare with photos is open (owner) |
| 2 | 7 | A reference design for each kind that is not thread, at two zooms | The pictures are in the bench; the compare with sew-outs is open (owner) |
| 2 | 8 | The owner checks a design with the low light, the tilt view and a check view; the tilt view at 20 frames in a second | 45 frames in a second; the check of the owner is open |
| 2 | 9 | Five test users tell a photo of a sew-out from a picture of the view; the budgets hold; the program starts with the software renderer | Open (test users; a computer with no graphics driver) |

## Audit of P17 (2026-11-19)

After Milestones 1, 2 and 4 to 8 of the phase (Milestone 3 is set aside by
the owner), a check of the code and the documents: a probe with wrong
values in font files and in letter corrections, a probe with text that is
hard to shape, the rules of the spec, the translations, the licenses, the
help and the numbers in the documents.

**Fixed.**

- **A font file with a wrong value ended the program.** A probe
  (`p17_probe.rs`) set each number of three small font files (a routed
  font, a script font and a fill font) in turn to wrong values (decimals
  0, −5, 10⁻⁹ and 10⁹; whole numbers 0, 100 000 and 10⁹), read the file,
  laid out and sewed a text, measured the font and made its test sheet,
  in a thread with a time limit. A font file had no check of its numbers
  at all. With a coordinate of 10⁹ mm in a letter, the probe asked for
  32 GB of memory and the test program ended (the step was not found
  out: the file is refused now). A font file can come from a font
  package of another person. Now `EmbFont::validate` checks a file when
  it is read: the capital height (1 mm to 1 m), the line height, the
  space, the size range (to 10 m, the smallest size not above the
  largest), each letter (`embfont::check_letter`: its width and each
  coordinate within 1 m; its parts are columns, fills and runs only; its
  settings), the kerning and the quality. A corrected letter of a
  corrections file has the same check. After the change: 978 cases, 256
  refused as wrong files, no crash, no hang and none slower than 3 s;
  98 cases of a corrections file, none with a problem.
- **The default motif and the default pattern made all items of the
  families.** After Milestone 8, `Motif::default` made the 71 built-in
  motifs and `SplitPattern::default` the 48 patterns to take the first
  one. The stitch engine takes the default for each motif column and
  each program-split column with no item of its own. Now the defaults
  are the first items that are written by hand, with no family.
- **The numbers in the help can go wrong with no notice.** The help says
  how many fonts, motifs, patterns, stamps, borders and clipart items
  the program has, in four languages. A new test compares these numbers
  with the program (`the_numbers_in_the_help_are_the_numbers_of_the_program`).
- ADR 0113 said that the script of the proof pictures is not in the
  repository; it is `tools/font-proof.py`. The heading of P17 in this
  roadmap named five milestones as done.

**Left as it is.**

- The Mitre Corners setting does nothing for the embroidery fonts of the
  program and of the packages (a routed letter is fixed, ADR 0116).
  Lane 6 of the review changed this (ADR 0121).
- Twelve fonts of the packages have a score of 85 or more, and fifteen
  fonts of the program have less (the lowest: 71). The owner left the
  fonts where they are.
- The score of a fill font says little: the ten fill fonts have 99 and
  100. The size range is what the measure gives (ADR 0117).
- The score measures the 62 letters and digits. A check of all 199
  characters of six fonts found at most one character of a font with
  less than 90 % of its outline; of the 1045 marks of the 55 fonts with
  satin letters, 12 have less than 90 %. A letter with an accent has a
  trim for the accent.
- The names of the motifs, patterns, stamps, borders, clipart items and
  families are in English only. The lists of the patterns (48), stamps
  (39) and borders (50) are names with no pictures. (Done: the lists
  show pictures, and since 2026-11-26 the names show in the language of
  the program.)
- The Families window has no ribbon command: the Motifs window, Object
  Properties and the Clipart panel open it. (Done 2026-11-26: Edit >
  Stitch Types > Families.)
- The pictures of the windows show the titles of some dock tabs cut
  ("Clipart", "Información del diseño"; 115 texts in the report, 31 of
  them only in a translation), and the View Options window is wider in
  German and in Spanish than in English. (Done 2026-11-26: the side
  panels are two groups, and all their titles show.)
- The Motifs window reads the motifs folder at each frame while it is
  open (as before the phase).
- A join under the strokes that sew later can be one stitch of up to
  9.8 mm (ADR 0116). Heavy serif fonts and the "m" of Brush Hand are as
  the plan says.
- The update check needs the `curl` program of the system (ADR 0109).

**Checked, no change.**

- Rules 3 and 9: no names of closed-source programs in the changes of
  the phase; no `unsafe` code (the one crate with `unsafe` is
  `emb-thumbnail`, as before); the new dependencies are `harfrust` and
  `unicode-bidi` (pure Rust, ADR 0114), and the list of licenses has
  them; the trig functions of the engine code go through
  `emb_geom::math` (the one other call is in a test).
- Text that is hard to shape (Milestone 6): 36 cases (nine texts in four
  bundled fonts: a line of 6 400 characters, 800 lines, direction
  marks, 3 000 marks on one letter, Arabic with marks, Devanagari
  conjuncts, joiners, characters that no font has, mixed scripts). No
  crash, no hang; all cases and the corrections in less than 6 s.
- The test sheet of a fill font (a range to 300 mm): the middle and the
  largest size are on at the start only if the sheet fits the hoop.
- Translations: the 4109 texts of the template are in German, Spanish
  and Japanese, none missing and none extra. The help topics
  (`options.md`, `lettering.md`, `tutorial-lettering.md`,
  `stitch-types.md`, `whats-new.md`) and their translations describe
  each milestone; F1 opens a topic from the Fonts, Alphabets, Font Test
  Sheet, Families, Borders and Check for Updates windows.
- ADRs 0109 to 0118; the plan, the inventory, the spec and `CLAUDE.md`
  name each part of the phase.
- Licenses: the 65 fonts of the program have 65 license texts next to
  them; each font of a package has its license text in the package (a
  test checks it).
- Files of this version in an older program: the new fields of a font
  file and of a project (the quality, the fill mark, fixed letters) have
  default values, and the types do not refuse fields that they do not
  know. No test with the program of version 0.3.0 was made.
- The program is 72.3 MB (63.4 MB before Milestone 7).

**Exit tests.** The software parts passed; the sew-outs are open.

| Milestone | Exit test | State |
| --- | --- | --- |
| 1 | A build with an older version number shows the notice; with automatic checks off, the program makes no request | Passed in tests; a check with a real release is open (owner) |
| 2 | The pictures of all windows in four languages in less than five minutes; a text that does not fit is found and corrected | Passed (588 pictures in 100 s) |
| 3 | The kit sews correctly on the Tajima; the cap design on the cap frame; no open problem in the reports of the testers | The owner's Tajima TMEX-C1201 reads the files of the program as it should (owner, 2026-12-16); the cap frame and the reports of the testers are open |
| 4 | A corrected letter stays corrected after the fonts are made again; the owner sews the test sheet of one font | The test passes; the sew-out is open (owner) |
| 5 | The test sheet of each of the ten fonts sews correctly on the Topaz 20 and on the Tajima, at the three sizes | Open (owner). The sheets were made again on 2026-12-16; the smallest size is the sew-out that is needed, and the 3D view covers the other two (`docs/design/open-work.md`, section 2) |
| 6 | A test text in Arabic, in Devanagari and in a script font gives the glyphs of a reference; the owner sews one word of each | The test passes; the sew-out is open (owner) |
| 7 | Each bundled font has a score above the limit; the program grows by less than 10 MB | Passed (the lowest score is 71; 8.9 MB more with the fill fonts and Milestone 8) |
| 8 | A sew-out of five new items of each kind | Open (owner) |

## Review of P17 (2026-11-19): shortcomings and lanes

A look at the phase as a whole, after its audit. These are proposals;
the owner decides which become work.

**Shortcomings.**

1. **Nothing of the phase is sewn.** The scores, the routes, the fill
   fonts and the new content are checked on pictures and with counts.
   The limits (65 and 85, the 2 mm of a fill, the 6 mm of a tile row)
   come from pictures. One sew-out can change them: travel runs under a
   light thread, the seam of a cut column, a hidden join of 9.8 mm, the
   edge of a fill letter.
2. **The score does not see what the eye sees.** It measures the part of
   the shape that has stitches, columns that are too narrow, and
   stitches that are too long. It does not measure trims, stitches
   outside the shape, places with two layers, the turn of the stitches
   at a bend, the marks or the letters with accents. A fill font always
   has a high score.
3. **A font is all columns or all fills.** A heavy font has some letters
   that are good as columns and some that are not. The converter does
   not choose for each letter.
4. **Routed letters lost a setting.** Mitre Corners does nothing for all
   fonts of the program.
5. **The new content is hard to choose.** 48 patterns, 39 stamps and 50
   borders are lists of English names with no pictures. The clipart
   meets its number with simple shapes.
6. **The converter of the user is weaker than the font tool.** A font
   that the user converts in the program is not extended and not routed
   (the tool takes 5 to 30 s for a font).
7. **Text shaping is for TrueType fonts only.** Arabic and Devanagari
   text has letters that the program makes when the text is typed; they
   have no route and no score.
8. **Development tools are not complete.** The contact sheet of the
   items of the families was drawn by a script that is not in the
   repository. The pictures of the windows (588) are looked at as a
   sample; nothing shows which pictures changed since the last run.
9. **Milestone 3** (an industrial machine, reports of professional
   testers) is the oldest open part, and the fonts are not tested on
   such a machine.

**The owner took the lanes in this order (2026-11-19):** 1 (the kit), 3
(pictures in the lists), 4 (the route in the converter), 2 (development
tools), then 5 to 8. Lane 5 and lane 6 were to wait for a sew-out; the
owner started lane 5 on pictures alone (2026-11-19). After lane 6 the
owner shelved lanes 7 and 8 and started the 3D stitch view (the second
part of P18, 2026-11-19).

**Lanes, the cheapest first.**

1. **A sew-out kit of the phase** (S): one folder with the test sheet of
   a tuned font at three sizes, a routed font that is not tuned, a fill
   font at 15, 40 and 100 mm, one word in Arabic and in Devanagari, and
   the design of the content families. The owner can then do the open
   exit tests in one session. **Done (2026-11-19):**
   `tools/make-sewout-kit.py` makes `out/p17-sewout` (40 designs: VP3 and
   DST files, a worksheet and a picture of each one, and a checklist with
   the questions of the review). Two corpus designs came with it:
   `shaped-text` (the three words of the exit test of Milestone 6) and
   `content-clipart` (five clipart items, each in a border), so the kit
   has five new items of each kind for Milestone 8.
2. **Development tools** (S): a contact sheet of the items of the
   families from the repository (`emb-cli` writes the items, a script in
   `tools` draws them); a list of the window pictures that changed
   since the last run. **Done (2026-11-19):** `emb-cli content` writes
   the built-in items as data and `tools/content-sheet.py` draws one
   sheet for each kind (motifs, patterns, stamps, borders, clipart).
   The test of the window pictures keeps a hash of each picture
   (`hashes.txt`) and writes `changed.txt`: the pictures that are new
   and the pictures that changed since the run before. Two runs of the
   same program give no changed picture.
3. **Pictures in the lists** (M): the patterns, the stamps and the
   borders as picture grids, as the motifs have, with a search. The
   Families window draws them already. **Done (2026-11-19):**
   `emb-app/src/item_pictures.rs` draws a pattern as its needle points,
   a stamp as its lines and a border as its stitches round a small box.
   The lists of the patterns and of the stamps in Object Properties and
   the Borders window show these pictures with the names; the Borders
   window has a search. The lists of Object Properties open as menus,
   so they have no search.
4. **The route in the converter of the program** (S to M): Convert runs
   the extension and the route as a background job with a progress
   bar, so a font of the user is as good as a font of the tool. **Done
   (2026-11-19):** Lettering > Fonts > Convert has the setting **Few
   trims** (on at the start, not for fill letters): the ends of the
   columns, the route and the quality score, as `emb-cli font --extend
   --route` makes them (`fonts::convert_font`). The window shows the
   step and, for the route, a bar; **Stop** ends the conversion with no
   font. A conversion with the route takes 3 to 16 s for the three
   bundled TrueType fonts on the development computer (32 threads); a
   computer with few threads needs longer.
5. **The best of columns and fill for each letter** (M): the converter
   makes both for each letter and keeps the one with the better letter
   score. The score gets the measures that the audit of the fonts has
   already (stitches outside the shape, two layers, trims). **Done
   (2026-11-19, ADR 0119), on pictures only.** The score has two new
   measures: the area of a letter outside its outline and the area with
   two layers (not the trims: only the stitch engine can count them).
   The mean score of the fonts is 81.6 (82.3 before); no font falls
   below 65, and no letter of a font of the program changed. The
   converter (the font tool, and Convert with the stitch type Automatic)
   keeps the fill letter of a character if the columns leave a part of
   the shape open and the font is for large letters (from 15 mm): 32
   letters of five package fonts are fills now. **What the lane did not
   reach:** the heavy fonts, which have most of the poor letters, have
   size ranges from 5 to 9 mm, where a fill does not sew well. See lane
   5b.
   - **5b. Fill letters from a size** (M to L): each font with
     satin letters keeps the fill letter of each character too, and the
     layout takes the fills from the size at which the columns are too
     wide. A word is then all satin or all fill, each font goes up to
     300 mm, and the ten fill fonts are needed only for fills at small
     sizes. It changes the font format and the layout. **Done
     (2026-11-19, ADR 0120), on pictures only:** 123 of the 137 fonts
     have fill letters (not the fill fonts and the fonts for small
     text). The change to fills is at the end of the size range that a
     font had (25 to 206 mm), so lettering in that range sews as before;
     the columns and the scores of all fonts are the same. Stitch type
     in the Lettering window selects Satin or Fill for the whole text of
     such a font. The font files of the program grew from 42 MB to
     65 MB. The sew-out kit has three designs for it (`large/`).
6. **Mitre corners in routed letters** (M): the route joins two columns
   that meet at a corner when the font is made, or the layout does it
   for two parts that sew one after the other. **Done (2026-11-19, ADR 0121), on
   pictures only:** the layout joins two columns of a routed letter that
   sew one after the other and meet at a corner (`mitre::join_in_order`),
   so the route stays and no letter gets a new trim. With the setting on,
   a routed font has about as many mitre corners as a font with no route
   (Varsity 24 of 25, Anton 9 of 9, Block Sans 5 of 9). The check box is
   there for each font again. The corners where the route sews something
   between the two strokes stay a stop and a start.
7. **Embroidery fonts for Arabic and Devanagari** (L): converted fonts
   with a letter for each glyph of the font, routed and with a score.
   **Shelved by the owner (2026-11-19).**
8. **Clipart sets** (L): pictures with more detail by theme, as asset
   packages. They need drawing by hand or a source with a free license.
   **Shelved by the owner (2026-11-19).**

## Audit of P16 (2026-11-18)

After Milestones 1 to 8 of the product view, a check of the code and the
documents of the phase: a probe with wrong values in the product of a
project file, a review of the code, the rules of the spec, the
translations, the licenses and the help.

**Fixed.**

- **Wrong values in the product of a project made pictures of
  gigabytes.** A probe (`product_probe.rs`) set each number of the
  product of two projects in turn to wrong values (decimals 0, −5, 10⁻⁹
  and 10⁹; whole numbers 0, 100 000 and 10⁹), opened the project and
  made the product pictures, the approval sheet pictures and the
  turntable body in a thread with a time limit. The project check did
  not look at the product at all. A photo width of 10⁹ mm made a
  picture of 268 million pixels (1 GB); a mask of 10⁹ rows took more
  than 20 s and a mask of 10⁹ columns 15.6 s (a grid of a billion
  cells). Now `project::validate` checks the product: its place, the
  real width of a photo (1 mm to 10 m), the mask (at most 1024 cells on
  a side), the places on the photo, and the place and the contents of
  each other design. After the change: 252 cases, 64 refused as wrong
  files, no crash, no hang and no picture of more than 60 million
  pixels.
- **A design far from the product made a huge picture.** The picture of
  the design on the product took in all the stitches, so another design
  placed far away (allowed up to 1 km) made the picture as large as the
  pixel limit (16 384 pixels a side, 1 GB). Now stitches more than 1 m
  from the product do not make the picture larger
  (`product::decoration_area`), and the sides of the turntable show the
  product only (`product::turn_area`).
- **The turntable made the stitch plan at each step of a drag.** With the
  Turntable window open, each change of the design (each frame of a drag)
  made the exact stitch plan on the window thread and started a new job.
  Now the views are made again when the design stays the same for
  0.3 s; the old views show until then.
- The back of the hoodie showed the hood flat on the back, over the place
  of a back print (owner, 2026-11-18); the hood now stands as at the
  front, and the back has the usual places.

**Left as it is.**

- At an angle, the cloth at the far edge of a part of the turntable body
  is stretched (the soft body has a steep side); a beanie shows it most
  (ADR 0108).
- The turntable shows in its own window; the canvas stays flat, as for
  the curve of a cap (ADR 0105, 0108).
- A photo of a product cannot turn, and a photo of a dark product does
  not take a light color well (ADR 0107).
- A color drag on a masked photo makes the canvas picture again (25 ms
  for a photo of 2048 × 1536 pixels, then the texture).
- **Save in My Products** replaces a template of the same name with no
  question.

**Checked, no change.**

- Rules 3 and 9: the products are drawn in code and the photos are the
  user's; no names of closed-source programs in the changes of the phase;
  no `unsafe` code, no new dependency (`Cargo.lock` did not change); the
  trig functions of the engine code go through `emb_geom::math`.
- Translations: the 3906 texts of the template are in German, Spanish
  and Japanese, none missing and none extra. The help topic
  `checking.md` and its three translations describe each milestone, and
  F1 opens it from the Product, Product Photo and Turntable windows.
- ADRs 0101 to 0108; the plan, the inventory, the spec and `CLAUDE.md`
  name each part of the phase.
- Two-tone products add at most 3 ms to the canvas picture of a product;
  the 24 views show one by one as the background job makes them.

**Exit tests that are open.** The owner checks them at the end of the
phase; the software parts passed (each milestone has its tests, and the
pictures of `write_products`, `write_photo_colors` and
`write_turntables` were checked).

| Milestone | Exit test | State |
| --- | --- | --- |
| 1 | The products look like cloth in light and dark colors; a color drag on the canvas stays smooth | Open (owner) |
| 2 | A polo with a left chest logo and a sleeve name, saved as one picture | Open (owner) |
| 3 | A T-shirt with a chest logo and a back print in one picture | Open (owner) |
| 4 | An approval PDF with the product page opens in a PDF reader and prints on A4 and Letter | Open (owner; the PDF structure test passes) |
| 5 | Each product looks right; a test design at each placement is on the product | Open (owner; the placement test passes for the 17 sides) |
| 6 | A navy cap with a white front and a gray polo with a black collar | Open (owner; the pictures were made) |
| 7 | A photo of a real shirt of the owner, saved as a template, shows a design at its left chest in three colors | Open (owner) |
| 8 | A T-shirt with a chest logo and a back print turns in steps on a PC with the software renderer and saves as a GIF | Open (owner) |

## Owner requests of 2026-10-22

| Request | Where | State |
| --- | --- | --- |
| Path simplification: quick and tuned | P2 (Reshape: smooth curves) | Done: Edit > Shape > Quick simplify and Simplify… (tolerance, corners, curves or straight lines, result on the canvas before OK). `emb_geom::simplify`; it never adds nodes. |
| Export to SVG | P3 (output: design picture); P6 (vector export) | Design picture as SVG done: Design > Output > Export SVG, Output design and batch output, `emb-cli output --svg`, `emb-cli convert x.svg`. Object outlines as SVG paths: done (File > Export outlines, Artwork tab; P6 Milestone 1). |
| Import SVGs as paths | P0 (artwork import); P6 (vector layer) | Done: Import as lines (each shape outline and each stroke becomes a running-stitch line). Paths with no stitches: done (Import as vectors; P6 Milestone 1). |
| Light and dark mode, dark by default | P2 (workspace and Options) | Done: View > Workspace > Dark mode, and Options > Appearance. Kept in the settings file. |
| Border trace with a new color, thickness, or a gap (knockout) | P6 (offsets, add border, remove overlaps) | Done (P6 Milestone 4): Artwork > Border trace. A satin border in a thread you choose, or a gap with no stitches, cut out of the objects under the selection; changes of the width update the cut (ADR 0025). |
| Fill then border, or border then fill | P6 (with the border trace) | Done (P6 Milestone 4): a sew-order choice in the Border trace window. |
| Double-click lettering to edit its text | P4 | Done (Milestone 5 work). |
| Space repeats the last command (as in CAD programs) | P2 (workspace) | Done: Space runs the last ribbon command again (not undo, redo or view switches). |
| Lettering on line: an easier way in | P4 | Done: select the lettering (or the line), use the command, then click the line (or the lettering). |
| Hoop orientation on the production worksheet (2026-10-23) | P3 (worksheets) | Done: the worksheet says how to put the hoop on (landscape, portrait or square, with its size), where the top of the design points and where its center is, and shows a small diagram of the hoop with the design in it. |
| Ctrl+J joins sections that were separated (2026-10-23) | P2 (split and join) | Done: Edit > Split and join > Join, and the object menu. Lines and columns whose ends touch, fills that touch (their areas are joined) and stitch objects of the same kind and color become one object. |
| Esc closes the lettering text box (2026-10-23) | P4 | Done: Esc closes the Lettering window, also when the text box has the focus. Nothing is added. |
| Right-click > Edit for lettering and monograms (2026-10-23) | P4 | Done: the object menu (canvas and Sequence panel) has Edit text… for one lettering object and Edit monogram… for a monogram (any of its objects). |
| Crossing selection box, as in CAD programs (2026-10-23) | P2 (selection) | Done: a box dragged to the right selects the objects all inside it (blue); a box dragged to the left selects the objects that it touches (green, dashed). |
| Stitch player and stitch cursor made the canvas jump while an object moved (2026-10-23) | P3 (stitch player) | Fixed: a stitch cursor at the end of the sew-out stays at the end when the plan changes length, so its status line does not come and go. |
| Border trace with a border and a gap at the same time, and a choice of the border stitch (2026-10-23) | P6 | Done: the Border trace window has a border width and a gap width (0: none) and the stitch of the border (any column type, run, triple run). |
| Keep flattened and gapped objects linked when they move (2026-10-23) | P6 | Done (ADR 0026): Flatten, Divide, Remove overlaps (Keep linked, on by default) and border traces are cut again when their objects move; Artwork > Unlink ends it. |
| Flatten and To fill split joined objects, and a rejoin lost the link (2026-10-23) | P6 | Fixed: cuts and To fill keep each object one object (Divide still makes pieces); conversions keep the link; Join, Break apart, the knife and Split at needle say "unlink first" for linked objects. |
| A linked drag after To fill and Flatten was very slow (2026-10-23) | P6 | Fixed: the fill engine is about 15 times faster for fills with many holes (the same stitches), and a drag rebuilds a slow stitch plan only when it stops. |
| Picture to vector: a step-by-step wizard with background removal (2026-10-23) | P6 Milestone 7 | Done (ADR 0029): Artwork > Trace > Picture to design: background (click to remove a color, or the edge color), detail as pixels, colors (leave out, merge), stitches and sew order, a picture of the stitches, Finish. |
| A hidden backdrop still took clicks (2026-10-23) | P6 | Fixed: the picture tools, Trace picture and Click to stitch need a shown backdrop. |
| Picture to design opens from a picture at once (2026-10-23) | P6 Milestone 8 | Done: with no backdrop it asks for the picture, then opens the wizard; first command of Artwork > Import and Digitize > Import. |
| The wizard struggled with noise round a person (2026-10-23) | P6 Milestone 8 | Done (ADR 0030): edge-aware background removal, erase and restore brushes, shrink the edge, remove small bits, noise smoothing. |
| A raw erase for large parts, more polish, a better way to find the subject (2026-10-23) | P6 | Done (ADR 0031): Cut out subject (a box, then keep and remove marks; GrabCut, no new dependency), Box and Lasso erase, zoom and pan in the preview, removed parts shown faintly, Ctrl+Z in the Background step. A trained model is an option for later. |
| Alt+V hides objects on screen to see under them (2026-10-23) | P2 (view) | Done: Alt+V hides the selected objects (View > Hide selected); they still sew and save; Alt+V with nothing selected shows all. The Sequence panel marks hidden objects. |
| More font files: OpenType (`.otf`) | P4 | Works: OpenType fonts with CFF outlines load and convert (checked with Minion Pro); the computer's `.otf` fonts are in the font lists. |
| Bitmap fonts: BDF (`.bdf`) and Windows raster fonts (`.fon`) | P4 Milestone 7 (import alphabets) | Done: Alphabets > Import, and `emb-cli font`; satin or fill (pixel look). |
| Break apart the objects of Picture to design (test build, 2026-10-23) | P6 | Fixed: Break apart also takes the selected objects out of their group, so each one can be selected alone. |
| The ribbon needs a scroll bar on a narrow screen (2026-10-24) | P8 (UI) | Done: a Lettering tab (lettering and personalization) takes them off the Digitize tab, the Import panel is on the Artwork tab only, and the panels that do not fit fold into one button each (a click shows the panel), from the right. A test checks that each tab fits a window 1366 points wide (ADR 0010). |
| The hoop on the canvas was across, but the Topaz 20 shows designs upright (test build, 2026-10-23) | P7 (hoop placement) | Fixed (ADR 0034): an owner test with two VP3 files showed that the Crown hoop is 200 mm left to right and 260 mm front to back, and that the machine turns a design that is too wide. The hoop preset is upright now; the canvas shows "Back" at the back edge of the hoop; a turned hoop or hooping turns the way the machine does. |

## Owner report of 2026-10-24: satin from SVG shapes

Designs made from SVG files, sewn on the reference machine: satin made
heavy overlaps and thread build-up, and there were too many jumps, in an
order that went to and fro. A beta tester asked for a stitch direction
line. Done in software (ADR 0041):

- Fills with a column stitch type (satin, zigzag and the others) sew in
  sections, so no stitch goes outside the shape or over another section;
  the spacing is measured across the stitches.
- Convert to satin: a turning column along the spine of a closed shape, a
  ring column for a shape with one hole, else a fill with the satin
  stitch type (`emb_geom::spine`, `emb_model::vector`); nearest first.
- Edit > Direction line (and the object menu): on a satin, new stitch angle lines across the
  line; on a fill with a column stitch type, a direction line that the
  stitches follow (`FillParams::direction`).
- Arrange > Sew order > Shortest order (`emb_stitch::order`).

Golden snapshots `patterns`, `texture-fills` and `vectors` changed. Open: a
sew-out of the probe shapes on the reference machine.

## Owner requests of 2026-10-25: help and ribbon layout

ADR 0055. Done in software:

- **Help**: 34 topics (was 11), about 23,000 words, in seven groups, with
  tables, a glossary, file formats, options and four new tutorials
  (appliqué, towel, two hoopings, lace). F1 over a window opens its topic.
- **Ribbon**: each command on the tab of its work (Quilting, Puff and
  Laydown on Specialty; the copies and Closest join on Arrange; the
  library on Design; Stitch cursor and Filter apart on View); no two
  commands of a tab share an icon.
- **Bugs**: about 170 labels of dialogs, the File menu, the right-click
  menus and the Design info warnings were not translated (string lists,
  name functions, `format!`); the
  Lettering, Monogram and template windows changed their id with their
  title.

Open: the owner checks the new places in daily use; the help topics are
English only (as before); file dialog titles and undo names stay
English.

## Audit of P11 and P12 (2026-10-25)

After P11 Milestones 1 to 8 and P12 Milestones 1 to 3, a check of the code
and the documents of the two phases: a probe with wrong values in the
project files, a probe with odd pictures in the Picture to design steps,
the rules of the spec, the translations, the licenses and the help.

**Fixed.**

- **A wrong bean count stopped the program.** A probe set each number of
  the 57 corpus projects in turn (the first two items of each list) to 0,
  −5, 10⁻⁹ and 10⁹ and made the stitches in a thread with a time limit.
  A running line with a bean count (`repeats`) of 10⁹ asked for 4.5 TB of
  memory, and the program stopped. The probe of the whole-project audit
  did not find this. Now a bean stitch sews each stitch at most 9 times
  (`running::MAX_REPEATS`). After the change the probe (14 207 cases)
  found no crash, no hang and no plan of more than 2 million records.
- **A very tall picture made a design of hundreds of metres.** A picture
  of 1 × 5000 pixels at 100 mm wide was 500 m tall: 45 million stitches
  and 9.5 s. Now the long side of a design from a picture is at most 1 m
  (`smart::MAX_SIDE_MM`, in the wizard and the bench): 146 ms.
- **Clear specks made holes and loose objects.** The speck removal of
  Simplify did not count clear as a color. So a clear speck inside an
  area was a hole of the fill, and a speck of color in the clear was an
  object of its own (a picture with noise in its transparency: 19 128
  objects, 8.5 s). Now clear counts as a color: a small clear area inside
  the picture takes the color round it, a small area of color in the clear
  goes, and a clear area at the edge of the picture stays (1363 objects,
  0.5 s; on the owner's photos 1 to 10 fewer objects; one stitch more in
  the bench snapshot).
- The status texts of P11 in the spec and the roadmap said "in progress"
  and "planned". Help: Questions and problems has "Picture to design makes
  too many objects".

**Left as it is.**

- Random noise in 16 colors at the finest detail (0.1 mm a pixel), with
  the edge color removed, takes 33 s in the stitch plan: the fills have
  very long outlines. The background job keeps the window responsive, but
  a job cannot be stopped (P12 plan, "Not in this phase"). No real picture
  of the bench or of the owner comes near this. *Done on 2026-10-29 (ADR
  0081): the jobs have stop points and the wizard has a Stop button.*
- Remove the edge color (0.5 s on a large picture) and cut out the subject
  (0.2 s) still run on the window thread. *Done on 2026-10-29 (ADR 0081):
  they run on a thread.*
- The wizard keeps the thread chart colors from when "Colors from the
  thread chart" was ticked; after a change of the chart in the Threads
  panel, tick it again. *Done on 2026-10-29: the wizard follows the chart
  (`Wizard::follow_chart`).*
- A photo gives a trim for nearly each object (the owner's four photos: 61
  to 271 objects), because its areas of one color are apart. Travel
  between them under later colors is not done. *Done on 2026-10-29 (ADR
  0082): hidden travel, 19 to 42 % fewer trims on these photos.*
- The bench counts the band of overlap and pull compensation round each
  area as "outside" (1.5 to 15 %); it is on purpose.
- The limits of line art (2 mm wide, a run under 1 mm, a triple run from
  0.6 mm) and the start values (specks 2 mm², details on top up to 25 mm²,
  small areas 4 mm²) need the sew-outs of the exit tests.

**Checked, no change.**

- Rules 3 and 4: each Ink/Stitch palette file names its source file and
  the commit (9a5b983); the stitch types of P11 Milestone 4 are our own
  methods from the public Ink/Stitch documentation (ADR 0047). Rule 9:
  `unsafe` only in `emb-thumbnail` (ADR 0046); the other ten crates
  forbid it. Since P11, `Cargo.lock` changed only for `emb-thumbnail` and
  its `windows` crates; the license test of the packages passes.
- Translations: the 2110 texts of the template are in German, Spanish
  and Japanese, none missing and none extra.
- Each feature of P11 and P12 has help text; ADRs 0044 to 0054.
- The inputs of the P11 windows: the sett has at most 200 stripes and
  positive counts, echo quilting at most 100 rows, a quilt block at most
  10 000 tiles; the probe covered their values in project files.

**Exit tests that are open.** They need the owner, test users or a tester
with another machine; the software parts passed.

| Phase | Exit test | State |
| --- | --- | --- |
| P11 | Thread use within 15 % of weighed spools; 4 mm and 6 mm small-text lettering; thumbnails after an install on three systems; a sew-out of each new stitch type; a lace ornament and edge washed; a 300 × 300 mm quilt block in four hoopings; puff letters | The sew-outs on the Topaz 20 passed (owner, 2026-11-16). Open: the thread use against weighed spools, and the thumbnails after an install on macOS and Linux |
| P11 | Cap order on a cap frame; cutwork files on a cutwork machine | Open: wait for a tester with such a machine |
| P12 | A phone photo upright and the window responsive at the finest detail; a logo with no gaps and a drawing with outlines sewn on the Topaz 20 | Passed (owner, 2026-11-16) |

## Audit of the whole project (2026-10-25)

After P10 Milestone 8, a check of all crates and documents: the rules of
the spec, safety with damaged and wrong files, licenses, translations, the
documents and the open exit tests.

**Fixed.**

- **Wrong values in a project file stopped the program.** A probe set
  each number of the 42 corpus projects in turn to 0, −5, 10⁻⁹ and 10⁹
  and made the stitches. With 10⁹, these made the stitch engine run with
  no end and use all the memory, so the program stopped: a coordinate, the
  hoop center, the pull compensation (in mm and in percent, also of the
  letters and of the cover of appliqué), the cover width, cover outside
  and tack inset of appliqué, the width of a line border, the size of a
  motif, the gradient of a motif fill, the hand effect and a point of a
  guide line in the fill settings; with 10⁻⁹, the width of a program-split
  tile. Now:
  - a project file with a coordinate or a hoop center more than 1 km from
    the origin does not open ("out of range", `project::MAX_COORD_MM`);
  - `emb_stitch::stitch_object` refuses an object that is larger than 3 m
    with its distance settings (each setting that ends in `_mm`, so new
    settings are in the check too), that has a percent above 1000, or a
    point in its settings more than 1 km from the origin
    (`StitchError::TooLarge`, a warning for the object);
  - the motif gradient stays in 0.05 to 20 (the panel gives 0.25 to 4),
    and a program-split tile is 0.5 mm wide or more.
  After the changes, the probe (about 297 000 cases) found no crash, no
  hang and no plan of more than 2 million stitches. The probe was a test
  for one session (each case in a thread with a time limit); the new unit
  tests keep the checks.
- **Windows: open with another program, and send by email.** The program
  started the other program through `cmd`. A file name with `&` and no
  space (for example `a&b.png`) could start a second command, and the
  `&body=` of the mail link was lost, so the email had no text. The target
  is now in quotes (`share::start_command_line`).
- **Zip files.** A file in a zip that is larger than 256 MB is refused: a
  damaged or wrong asset package could ask for 4 GB of memory.
- **Same stitches on all systems (ADR 0003).** The cut-out of the Picture
  to design wizard used `exp` and `ln` of the system, and the borders of
  monograms used `hypot`. They now use `emb_geom::math` (with the new
  `exp` and `ln`). A new test (`emb-geom/tests/determinism.rs`) reads the
  engine crates and fails on such a call. No golden snapshot changed.
- **Licenses of the crates.** The packages had only the GPL and the font
  licenses. The MIT, BSD and Apache licenses of the 506 crates of the
  program, and the licenses of the egui fonts (Ubuntu Font Licence, OFL),
  must go with each copy. `data/licenses/THIRD-PARTY.txt` (made by
  `tools/third-party-licenses.py`) is now in each package; a test fails
  if a crate of `Cargo.lock` is not in it.
- **Translations.** The titles of the notice windows were translated in
  the language files but showed in English.
- **CI** checked 5 of the 8 engine crates for UI dependencies; it now
  checks all 8, also for crates of higher layers and for C libraries.
- **Documents.** Stale headers (`emb-app`, `emb-formats`), the P1 row
  (CI exists; the exit test is covered), the export plan, ADR 0033 (the
  names of the Windows packages), and three inventory rows that are now
  done (Edit, Design, Options).

**Checked, no change needed.**

- Each crate has `#![forbid(unsafe_code)]`. The engine crates have no UI
  crate, no C library (`-sys` crate) and no crate of a higher layer.
- Each module ported from pyembroidery names its source and commit
  c16d1b4; the satin engine says that it is not a port.
- The readers of the 40 machine formats, the color files and the artwork
  formats (SVG, PDF, AI, EMF, WMF) gave an error, not a crash, for about
  3 000 damaged files (cut short, changed bytes, large numbers, other
  formats, random bytes); also 400 changed copies of each file once.
  New test: `emb-cli/tests/damaged_files.rs`.
- `unwrap`, `expect` and `panic!` outside tests in the engine crates are
  only on built-in data or on a checked condition.
- All 506 crates have licenses that the GPL-3.0 permits (MIT, Apache-2.0,
  BSD, Zlib, ISC, Unicode, BSL-1.0, Unlicense; one crate is Apache-2.0 or
  GPL-2.0-only, and is used under Apache-2.0).
- The asset packages keep only the file name of each file (no path out of
  the folder).
- No TODO or FIXME notes; five functions have `too_many_arguments`.
- ADRs 0001 to 0043 have a date and a status; the rules in `CLAUDE.md`
  are the same as in the spec.

**Left as it is.**

- The texts of the engine crates (warnings of the stitch plan, file
  errors) and the lines of notices that have values in them stay in
  English (ADR 0042).
- `ribbon.rs` has 4 400 lines: most of it is the table of the commands.
  *Done on 2026-10-29: `ribbon/` is a folder module of six files.*
- The installer, the macOS and the Linux packages have not run: the
  repository has no GitHub remote yet (ADR 0043).

**Open: needs the owner or test users.** The table of exit tests in the
"Audit of 2026-10-23" (P2, P3, P5, P6, P7, P8 part 2), the sew-outs of
P9, and for P10: the 15-minute patch test with users of Windows, macOS
and Linux, a new user with F1 and the help search (Milestone 4), a name
on a towel in the kiosk (Milestone 5), a screen reader (Milestone 7), a
review of the German, Spanish and Japanese texts by a native speaker, and
the first release (push the repository to GitHub, then a tag `v0.1.0`).
Also open: the comparison with Ink/Stitch (P1). *Closed on 2026-11-18 (owner; "Review of 2026-11-18").*

## Audit of 2026-10-23

After P5, a check of the code and the documents against this roadmap and
the inventory.

**Fixed.**

- Sliders with a fixed number of decimals rounded the stored value each
  time they showed, and number fields with a range moved values outside
  the range into it. So the selection of an object could change it and
  make an undo step with no user action (found on team names, where the
  fit to a width gives a height such as 7.5695 mm). All sliders and number
  fields of the app now round and clamp only what the user changes.
- `Design::same_content` (the check that a saved and loaded design is the
  same) did not compare monograms, team names and blends.
- A new smoke test (`emb-app/src/smoke.rs`) draws every panel and window
  for each corpus design, with each object selected in turn, and fails if
  drawing changes the design. It takes the place of the "not yet tried by
  hand" notes in the P4 and P5 plans for this kind of error.

**Added (small features of P2 and P3 that were not done).** File > Recent
designs; colorway order (up and down in the Threads panel); Continue line
from the start of a line (the first click near the start).

**Moved to a later phase.** Each item has a reason; the inventory shows
the new phase.

| Item | From | To | Reason |
| --- | --- | --- | --- |
| Tab groups (two groups of design tabs) | P3 | P10 | The split view covers the main use. |
| Barcodes on worksheets | P3 | P8 | Done (P8 Milestone 7): Code 39 or Code 128 of the file name. |
| Penetrations, borers, speed, empty stitch and jump functions | P3 | P8 | Speed done (P8 Milestone 6, U01). Empty stitches done (P26). The borer is a color block on its needle bar (P33 Milestone 2, ADR 0334; a test). |
| VIP read, PEC write, CSD | P3 | P8 | PEC write done (P8 Milestone 6). VIP and CSD: no public description; not planned until one is. |
| Color wheel and display colors | P3 | P10 | The color picker of the Threads panel does the job today. |
| Favorite styles bar | P3 | P10 | Styles panel and ribbon list do the job today. |
| Paste after selected, paste special, close shape, reverse curves | P2 | P10 | Small editing helpers; no user asked yet. |
| Keep or omit last stitch (Reshape) | P2 | P10 | Small editing helper. |
| Auto start and end of the design, hoop rotation by an angle | P2–P3 | P7 | Part of hoop placement. Done (P7 Milestone 1). |
| Remove overlaps for appliqué, automatic knife | P3, P2 | P6 | Use the offsets and cuts of P6. |

**Exit tests that are open.** They need the owner or test users; the
software parts passed.

| Phase | Exit test | State |
| --- | --- | --- |
| P1 | Corpus sew-outs on the Topaz 20 from VP3 (`emb-cli corpus out/corpus`) | Covered (owner decision, 2026-10-23): the engine changed much since P1; VP3 sewed correctly in the P4 sew-outs, and the P5, P6 and P7 kits sew running, satin and fill stitches of the current engine. |
| P2 | A new user digitizes a two-color patch from a bitmap in less than 15 minutes | Open. Test package for test users: `tools/package-windows.ps1` (tasks in `docs/testing/TESTERS.md`, ADR 0033). |
| P3 | Five test users complete three set tasks with no help | Open. The same test package (tasks 1 to 4). |
| P5 | Sew-outs of the nine P5 corpus designs (kit and checklist in `out/p5-sewout`) | Passed (owner, Topaz 20, 2026-11-16) |
| P6 | A two-color logo PNG becomes a sewable design with less than 10 minutes of touch-up; a photo becomes a recognizable stitch portrait; sew-outs of the P6 corpus designs (kit and checklist in `out/p6-sewout`) | Passed (owner, Topaz 20, 2026-11-16) |
| P7 | A 360 × 260 mm design split for the 260 × 200 hoop sews with aligned joins (kit and checklist in `out/p7-sewout`, made again for the upright hoop) | Passed (owner, Topaz 20, 2026-11-16) |
| P8 | A 1000-design library is searchable in under a second; a design goes to a USB stick for the Topaz 20 in one action | Part 1 passed (about 1 ms, `crates/emb-library/tests/thousand.rs`). Part 2 passed (owner, 2026-11-16): File > Send to USB to a stick, then the Topaz 20 reads it. Open (Milestone 7): a phone app reads the barcode of a printed worksheet, and a cutter program opens a cutter file at real size. |

## Audit of P9 (2026-10-24)

After P9 Milestones 1 to 5 (the parts that the owner can test), a check of
the code and the documents of the phase, and a review of the inventory.
Milestones 6 (sequins, beads) and 7 (chenille, Schiffli) wait for a
tester with such a machine (the rule of the roadmap).

**Fixed.**

- Output design of a design with rhinestones only stopped with "The
  design has no stitches to export", so it gave no template. It now makes
  the template, the sheets and the picture, and no machine file (Export
  of a machine file still needs stitches; `emb-cli output` too).
- The design picture (PNG and SVG, Output design and Export picture)
  showed no rhinestones, and a design of rhinestones only gave an empty
  picture. The picture now has each stone as a disk in its color, and its
  box has the stones and the appliqué fabric.

**Left as it is.**

- A cross-stitch object that does not fit one hooping of a multi-hooping
  layout is not cut: it goes whole to one hooping, with a warning (as
  satin columns and lettering, P7). The rhinestones and the template marks
  of a design in several hoopings go with the hooping that has most of
  them; one template is made for all the stones.
- The design library thumbnails and the catalog show the stitches only,
  not the rhinestones.
- The cell size of cross stitch and the gap and clearance of rhinestones
  are in mm also when the units are inches (the trade uses mm and Aida
  counts).
- Travel stitches between cross-stitch rows go along the cell sides; the
  sew-out of Milestone 1 shows if they must go under the legs.

**Feature review: items moved to a phase.**

| Item | Phase | Note |
| --- | --- | --- |
| A switch to hide the rhinestones on the canvas; edit single stones of a run or a fill; a palette of the user's own stones | P10 | The stones always show; a run or a fill can change to single stones by Break apart of its lines, or be redrawn. |
| Rhinestones in the library thumbnails and the catalog | P10 | The worksheet and the design picture show them. |
| Sequins, beads (and the sequin mode of DST), sequin shapes and fixings, flip sequins | P9 Milestone 6 | When a tester has such a machine. |
| Chenille, Schiffli | P9 Milestone 7 | When a tester has such a machine and a public format description is known. |
| Stone-setting machines (YNG and others), Dahao DHE and other multi-decoration machine formats | Out of scope | No public description. |

## Audit of P8 (2026-10-24)

After P8, a check of the code and the documents of the phase, and a review
of the inventory: each feature that is partly done names the phase of the
rest.

**Fixed.**

- The library listed files with an extension that other programs also
  use (`.dat`, `.new`, `.max`, …) as designs. A machine file with no
  stitches is now an entry with an error ("not an embroidery design").
- Group by smallest hoop did not change when the machine of the open
  design changed; it does now.
- The library index has version 2: the next scan reads all files again,
  so the new formats and the color files next to DST files show.
- Library > Output selected (the files of the output profile for the
  selected designs, through the export queue) was in the inventory but
  not in the app. Added.
- Checks against pyembroidery and python-barcode (not in the repository;
  scripts in the session notes): U01 and PEC bytes of the 38 corpus
  designs, the 24 new readers, U01 speed changes, all Code 128 symbols and
  the Code 39 and Code 128 patterns of sample texts.

**Left as it is.**

- Output hoopings writes at once (its files come from the hooping
  previews); the other outputs go through the export queue.
- The Clipart tab reads its folder when it first shows (in the frame);
  clipart folders are small.
- Send to USB has no Run again in the Exports tab: Send to USB again does
  the same.
- The readers of the formats with no writer are checked with sample files
  made from the reader code, not with files from the machines.

**Feature review: items moved to a phase.** The inventory rows show the
same phases.

| Item | Phase | Note |
| --- | --- | --- |
| More than two views of a design, tiled windows, tab groups, toolbars, kiosk window | P10 | The split view covers the main use. |
| Editing, paste and reshape options in Options | P10 | No user asked yet. |
| File: close all, send by email, export as EMF/WMF | P10 | SVG does the job of EMF/WMF for vector programs. |
| View: center at current stitch, view by machine function, 1.25× and 2× zoom steps, display colors | P10 | Small view helpers. |
| Favorite styles, toggles to close and open each docker | P10 | Styles panel and dock tabs do the job today. |
| More encoding settings for each machine profile (trim code, jump length before a trim) | P10 | With the users of the industrial profiles. |
| More built-in thread charts (where the maker lets us ship the colors), a larger built-in font library (from OFL fonts), one window to manage all assets | P10 | Content work; users import charts and convert fonts now. |
| More than one fabric layer in one appliqué object | P10 | Combine appliqué gives the same result with more objects. |
| Multi-decoration files, bling cutter, sequin shapes and fixings, cross-stitch app | P9 | Done in P9 Milestones 1 to 5, but sequin shapes and fixings (Milestone 6, when a tester has a sequin machine). |
| Scan graphic, WLAN send, machine runtime setup | Out of scope | The operating system scans; no maker publishes a network protocol (ADR 0036). |

**Ribbon (owner request).** The panels that do not fit the window fold
into one button each (ADR 0010); a new Lettering tab; the Digitize tab no
longer repeats the Import panel of the Artwork tab.

## Audit of P7 (2026-10-23)

After P7, a check of the code and the documents of the phase.

**Fixed.**

- The worksheet said "Upright" for a design in a turned hoop, and its
  arrow to the top of the design did not turn. It now says how far the
  design is on a slant in the hoop, and the arrow follows.
- Zoom to hoop showed the box of a straight hoop; it now shows all of a
  turned hoop.
- A product picture compared its image by the memory it is in, so a
  design with one read back from its file was never the same as before
  (the backdrop compares the bytes too; the product picture does now).
- Auto hoop could choose a multi-position hoop, but one machine file
  sews in one position only. Auto hoop leaves them out.
- Export of a design with hoopings, or on a multi-position hoop, wrote
  one file with no word about the hoopings. The export report now says to
  use Hooping > Output hoopings.
- Hooping mode stayed on (with a selection of the old design) when the
  last tab closed. It ends with the other per-design states now.
- Preview hoopings kept the old hoopings when a hoop of My hoops changed
  size. The hoopings are made again when the hoop changes.
- A start or end point of Hoop options showed its place in design
  coordinates; with the design turned that is not what the canvas shows.
  It shows and takes the place as the canvas shows it now.
- Tests: a project file keeps all P7 settings (hoop angle, placement,
  start and end, hoopings, product with a picture, repeats), and a file of
  P6 reads with the defaults; Auto hoop and multi-position hoops; export
  and hoopings; the turned hoop and Zoom to hoop; the worksheet slant.
- Speed check: the hoopings of each of the 38 corpus designs on the
  100 × 100 hoop take 0.28 s in all (release build), so no work was
  needed there.

**Left as it is.**

- `Document::set_limit` is used only by a test of the undo limit; it
  stays as part of the history API.
- Satin columns, lettering and stitch objects are not cut at split lines
  (a warning says so); cutting them is P10 work if users ask for it.
- Products and hoopings are in view coordinates (after the design
  rotation), as the guides are; a change of the design rotation moves
  them on the design.

**Check of the whole project (after the P7 audit).**

- Public items that only tests use, unused dependencies, `TODO` and
  debug prints, `allow` attributes (five `too_many_arguments` on drawing
  functions, kept): nothing else to remove.
- Open-field mode now lists the hoops that the design fits (Design info,
  "Hoops it fits"; the spec asks for it since P2; multi-position hoops are
  left out).
- The documentation builds with no warnings (`cargo doc --workspace
  --no-deps`): links in the port headers, two links to private constants
  and one ambiguous link fixed.
- README: the feature list has the P7 features; CLAUDE.md has the rules of
  the spec.

## Audit of P6 (2026-10-23)

After P6, a check of the code and the documents of the phase.

**Fixed.**

- A new or opened design in a blank tab kept the objects that Alt+V or
  Hide others had hidden (by id), so objects of the new design could stay
  hidden; and the Picture to design wizard of the old picture stayed
  open. Both are reset now; a change of design tab closes the wizard.
- Convert to appliqué took fills only, and changed a linked fill without
  its link record, so the next move made it a fill again. It takes closed
  vectors too now, and a linked object stays linked
  (`Design::convert_linked`).
- The Background step of the wizard kept every undo step (a copy of the
  picture each); it keeps the last 40 now.
- Dead code removed: `emb_formats::date_stamp` (the app uses `chrono`),
  `emb_letter::bundled::DEFAULT`, `emb_stitch::LETTER_TRAVEL_MM`,
  `Document::redo_len`, `Design::object_at` (the canvas picks with its own
  filter of locked and hidden objects; the tests keep it as a helper).
- A test for Remove overlaps on appliqué (from the last audit, moved to
  P6).

**Moved to a later phase.**

| Item | From | To | Reason |
| --- | --- | --- | --- |
| EMF and WMF vector output | P6 | P10 | Object outlines as SVG do the job for vector programs and cutters. |
| TIFF and GIF pictures | P2, P6 | P10 | PNG, JPEG and BMP cover most artwork. |
| Edit the picture in an external program | P6 | P10 | Save the picture, edit it, use Replace in the Backdrop panel. |
| A trained model to find the subject of a photo | P6 | Owner decision | Cut out subject (GrabCut) works with no extra weight (ADR 0031). |

## Phases

### P1. Stitch engine and core formats (L) — done (sew-out test covered by later kits)

The objects that you can draw today become sewable.

- `docs/design/export-plan.md` milestones 2–6: VP3; tatami fill with underlay and pull
  compensation; satin columns (Column A and B behavior: rails and rungs) with
  underlay, pull compensation, shortening and auto split of long satins; PES; CLI
  and golden tests.
- Column C behavior: a centerline with a fixed width becomes a satin.
- Machine format settings per machine profile (trims, jumps, max stitch length).
- Remove small stitches; auto start and end (closest join between objects).

**Exit:** the spec corpus (circle fill, satin column, S-curve, fill with holes,
two-color patch, full-field design) sews flat on the Topaz 20 from VP3.

### P2. Digitizing toolset (XL) — done in software, user test open (`docs/design/p2-plan.md`)

The professional input and editing tools. This is the old Phase 1c plus the
additions of the reference product.

- **Input methods:** Column A/B/C, complex fill, complex turning, run, triple run,
  backstitch, stemstitch, backtrack, repeat, manual and triple-manual stitches,
  star, ring, basic shapes, rounded rectangles (per-corner radius), freehand open
  and closed with smoothing, continue digitizing, redwork.
- **Reshape:** nodes (corner/curve, add, delete, convert), Bézier handles, stitch
  angle lines, entry and exit points, smooth curves, keep or omit last stitch.
- **Stitch angles and holes:** add/remove stitch angles; add, remove and fill holes.
- **Splitting and joining:** knife, break apart, branching, closest join.
- **Selection:** freehand, polygon, polyline, select at needle, select by color and
  by stitch type, next/previous object.
- **Transform and arrange:** skew, rotate by angle, mirror by reference line,
  transform by reference points, align, space evenly, make same size, group,
  ungroup, lock, unlock.
- **Sequence:** back/forward one color (the rest is done).
- **Viewing and travel:** stitch cursor; travel by stitch (1/10/100/1000), object,
  segment, color, function, trim; view by color; hide others; show needle points,
  connectors and function symbols.
- **Workspace:** property bar, units (mm/inch), options dialog, major/minor grid,
  rulers, guides, snap (grid, guides, objects, radius), measure, zoom tools
  (marquee, 1:1, factor, to selected, to hoop), hoop rotation, prompt bar for all tools.
- **Backdrop:** bitmap import as a locked, dimmable tracing layer (crop and adjust
  come in P6).

**Exit:** a new user digitizes a two-color patch from a bitmap in less than 15
minutes, with no manual (old Phase 1c criterion), and an experienced digitizer can
reproduce the corpus with the traditional input methods.

### P3. Production, color and quality (L) — done in software, user test open (`docs/design/p3-plan.md`)

What a shop needs to produce and hand over a design.

- **Threads and color:** commercial and custom thread charts, Threads docker
  (search, match), colorways and colorway editor, background and fabric display
  colors, color wheel, cycle used colors, split palette color.
- **Fabrics and styles:** auto fabric presets; styles, favorites, make properties
  current / apply current properties; design templates (new from template,
  save as template).
- **Machine functions and stitch editing:** insert, edit and clear stop, trim,
  tie-off, jumps, speed; stitch edit; split object at needle; process stitches
  (scale with density); generate stitches.
- **Machine files:** open DST, VP3, PES and others as stitches; recolor;
  recognize objects and outlines from stitches.
- **More formats:** EXP, JEF, SEW, XXX, HUS/VIP/SHV read (pyembroidery references).
  Done later in P3: TBF and TAP read and write, DSB, DSZ, 10O and 100 read, and
  profiles for multi-needle machines (Tajima, Happy, Toyota, Ricoma, BAI,
  Highland; ADR 0014). Added on 2026-10-26: the needles of multi-needle
  machines (the needle of each color, the threads on the machine, thread
  changes, needles in TBF and U01, the needle chart on the worksheet; ADR
  0063). Open: a test on a Tajima and a Barudan machine.
- **Output:** production worksheet, approval sheet, print preview, PDF, barcodes,
  design properties CSV, output-file profiles and batch output, design bitmap.
- **Views:** stitch player, overview window, stitch list docker, design information
  docker, 2D thread-look preview (the first step toward a realistic thread look).
- **Appliqué:** appliqué objects with placement, cut, tack and cover; with and
  without holes; combine appliqué; partial appliqué; appliqué fabric display.
- **Workspace:** design tabs, tab groups, split window, floating toolbars,
  automatic backups and recovery, screen calibration, machine runtime estimates.

**Exit:** five test users complete three set tasks with no help (old Phase 2
criterion); one command makes the machine file, the project file and the worksheet.

### P4. Lettering (XL) — done (`docs/design/p4-plan.md`)

The main reason many home users buy software.

- **Font engine:** our own embroidery font format (letters as embroidery objects
  with baselines and recommended size range).
- **Fonts:** convert TrueType/OpenType outlines to satin or fill letters; a starter
  library made from OFL-licensed fonts and project-digitized alphabets.
- **Lettering objects:** baselines (straight, arc, circle, custom path), letter and
  line spacing, kerning (automatic and manual), justification, per-letter
  reshaping, user-refined letters, minimum/maximum size warnings.
- **Lettering effects:** envelopes (bridge, pennant, perspective, diamond), lettering
  art, stitch types and underlay for letters, lettering sequence optimization.
- **Personalization:** monogramming (styles, borders, ornaments, templates), team
  names (lists, name drop, combined or separate output), keyboard design collections.
- **Custom lettering:** create letter, alphabet creator, manage alphabets.

**Exit:** names at 10 mm and 25 mm sew legibly on towel and cap; a 20-name team
list exports in one step.

### P5. Decorative stitches and effects (XL) — done (sew-outs passed, 2026-11-16) (`docs/design/p5-plan.md`)

The Designing-level stitch catalog. Each item is a pure engine function with
golden tests (spec, "Stitch engine requirements").

- **Outline types:** sculpture run, motif run, string, raised satin, zigzag, E stitch,
  tatami border, program-split border, square, coil, contour.
- **Fill types:** raised satin, zigzag, E stitch, coil, square, double square, island
  coil, string, program split, motif fill, motif column, cross stitch, contour,
  spiral, maze, offset, stipple (run, backstitch, stemstitch), laydown.
- **Effects:** auto jump, fractional spacing, mitre/cap/lap corners, jagged edge,
  trapunto, user-defined split, flexi split, accordion spacing (preset and custom
  profiles), radial fill, Florentine, liquid, 3D warp, hand-stitch effect, cording,
  color blends, multi blend.
- **Libraries and creators:** motif library and create motif, program-split library
  and create pattern, carving stamps, gradient motifs, buttonholes, borders.

**Exit:** every stitch type and effect has a corpus design, a golden test and a
sew-out (the photos stay with the owner; they are not in the repository).

### P6. Artwork, vector tools and auto-digitizing (XL) — done (exit tests passed, 2026-11-16) (`docs/design/p6-plan.md`)

Replaces the separate graphics mode with vector tools in the same canvas.

- **Vector layer:** vector objects without stitches; draw, reshape, fill/stroke;
  import PDF, AI (PDF-based), EPS, EMF/WMF; export vectors. Imported SVG paths
  can then stay paths with no stitches (today they become embroidery objects:
  fills and lines, or lines only).
- **Shaping:** weld, intersect, exclude, front-back, back-front, flatten, divide,
  combine; keep originals; overlap amount (booleans already exist in `emb-geom`).
- **Offsets and arrangements:** simple, open and outline offsets, add border;
  mirror-merge, array, reflect, wreath, kaleidoscope; automatic knife; remove overlaps.
- **Border trace (owner request, 2026-10-22).** One command on a selected
  object: make a border round it at a set thickness, in a thread color that
  the user chooses, and cut the object and its border out of the objects
  that sew before it (so no area sews twice). A choice of sew order for the
  object and its border: fill then border, or border then fill. A gap
  option: no border stitches, only the cut, so the fabric shows as a line
  of negative space between the object and the objects under it. Changes
  of thickness or gap update the cut. It uses the offsets and remove
  overlaps of this phase.
- **Vector export (owner request, 2026-10-22).** Object outlines as SVG
  paths (for vector programs and cutters). The design picture as SVG is
  done (P3 output).
- **Conversion:** vectors to embroidery and back; tag as appliqué; tag as turning satin.
- **Bitmaps:** crop (with finalize), adjust, color reduction ("prepare colors"),
  color matching to thread charts.
- **Auto-digitizing:** auto-trace to vectors; click-to-fill (with and without
  holes), click-to-satin, click-to-centerline, click-to-outline; whole-design
  smart digitizing (instant and guided).
- **Photo digitizing:** line-row photo stitch, multi-color photo stitch, textured
  photo stitch.

**Exit:** a two-color logo PNG becomes a sewable design with less than 10 minutes
of manual touch-up; a photo becomes a recognizable stitch portrait.

### P7. Hooping, layouts and presentation (L) — done (exit test passed, 2026-11-16) (`docs/design/p7-plan.md`)

- Hoop templates, hoop placement settings, auto hoop, multi-position hoops.
- Multi-hooping: auto layout, split lines, overlap, registration marks, preview and
  calculate hoopings, per-hooping output.
- Product backdrops and product visualizer; virtual decoration image.
- Design repeats (continuous and overlapping designs).

**Exit:** a 360 × 260 mm design split for the 260 × 200 hoop sews with aligned joins.

### P8. Management and connectivity (L) — done (exit test part 2 passed, 2026-11-16) (`docs/design/p8-plan.md`)

- Design library: folders, search, sort, group, filter, thumbnails, catalog print,
  CSV list, new from selected.
- Embroidery clipart docker; export queue docker with history.
- Send to USB or removable media; machine connections with publicly documented
  protocols only.
- Remaining machine formats from open references; appliqué cutter output (SVG/DXF).

**Exit:** a 1000-design library is searchable in under a second; a design goes to a
USB stick for the Topaz in one action.

### P9. Specialty decoration (XL, low priority) — Milestones 1 to 5 done in software; 6 and 7 wait for a tester (`docs/design/p9-plan.md`)

For machines with extra devices. Each part starts only when an owner of such a
machine can test it.

- Sequins: single and twin, runs, fills, palettes, shapes, fixings, flip sequins.
- Beads: runs, fills, palettes. Bling (rhinestones): palettes, runs, fills,
  lettering, overlap removal, cutting output.
- Chenille (chain, moss), Schiffli functions, cross-stitch editor.
- Multi-decoration output files.

**Exit:** per device, a design sews or cuts correctly on a real machine.

### P10. Polish and assistance (L) — done in software, exit tests open (`docs/design/p10-plan.md`)

- Full 3D thread preview, with lighting and fabric texture.
- Start page with recent files, templates and tutorials; context help (F1).
- Simple mode that hides advanced tools; lettering kiosk mode.
- Optional assistant panel that answers embroidery questions: benched (owner
  decision, 2026-10-24). It is not necessary for the architecture; the help
  search of P10 Milestone 4 answers from the help text.
- Accessibility, translations, installers for Windows, macOS and Linux.
- The small features that earlier phases moved here: see the tables "Moved
  to a later phase" (audit of 2026-10-23) and "Feature review" (audits of
  P8 and P9).

**Exit:** the 15-minute patch test passes for users of Windows, macOS and Linux.

### P11. Features of other programs (XL) — done in software, sew-outs passed (2026-11-16), tests with other machines and systems open (`docs/design/p11-plan.md`)

Features that the reference product does not have, or that the inventory did not
list, from a review of other programs (owner request, 2026-10-25):

- Density map over all objects, and the thread use and cost of a design.
- More thread charts (the GPL palettes of Ink/Stitch; owner decision,
  2026-10-25) and more bundled embroidery fonts, also for small text.
- Design pictures as thumbnails in Explorer, Finder and the Linux file
  managers (the Windows handler needs an exception to rule 9).
- New stitch types from Ink/Stitch: tartan, ripple, meander, circular,
  guided and linear gradient fills.
- Free-standing lace, quilting helpers, puff (3D foam) and cap sequencing.
- Cutwork needles, when a tester has such a machine.

Not planned: the font files of other embroidery programs (no public description of the formats),
WiFi and cloud send (no published protocol).

**Exit:** the sew-outs and user tests of each milestone pass (see the plan).

### P12. Picture to design: robust and better results (L) — done (exit tests passed, 2026-11-16) (`docs/design/p12-plan.md`)

The owner asked (2026-10-25) to make the Picture to design wizard more
effective and more robust:

- Robustness: photos upright, previews in the background, a true width
  for Auto, and a bench of test pictures with numbers.
- Better areas: small areas on top (not holes), fill angles along each
  area, small areas in mm, the checks of Design info before Finish.
- Lines and colors: line art as lines, edge-preserving smoothing, colors
  from the thread chart.

**Exit:** the bench numbers get better, and a logo and a drawing sew on
the Topaz 20 with no gaps (see the plan).

### P13. Shop tools (L) — done in software, exit tests open (`docs/design/p13-plan.md`)

The tools that a shop uses every day to sell, plan and supply its work
(owner request, 2026-10-27):

- Quotes: a price list (stitches, setup, digitizing, colors, quantity
  breaks, rush, tax), a quote sheet, and the run time of an order on
  machines with more heads.
- Order details (customer, order number, garment, sizes, placement, due
  date) on the worksheet and the approval sheet, with a line to sign.
- Thread stock: color matching with only the threads in stock, and a
  list of the threads to buy for an order.
- Scripts: tools that a user writes, with no access to files or the
  network, in the program and in `emb-cli`.

Not planned: a customer database, invoices and accounts (a shop
management system), and on-line thread orders.

**Exit:** the quotes and run times of real orders agree with a shop
tester's numbers, and the sample scripts pass (see the plan).

### P14. Sketch mode (XL) — done (`docs/design/p14-plan.md`)

A parametric sketch, as in CAD programs (owner request, 2026-10-27):

- Lines, arcs and circles with geometric constraints and dimensions, and
  a solver in pure Rust (new engine crate `emb-sketch`).
- Sketch mode in the app: draw, constrain, dimension and drag; the color
  shows a fully constrained sketch or a conflict.
- Drawing help (constraints added while drawing) and edits (trim, fillet,
  offset, mirror, patterns).
- The closed regions of the sketch become fills, satins, runs or
  appliqué, and stay linked: a change of a dimension makes them again.
- Named parameters and expressions, splines, vectors to sketches.

**Exit:** a badge made from a sketch sews on the Topaz 20, and sews again
after a change of its width (see the plan).

### P15. Browser version (L) — step 1 on GitHub Pages (branch `trial/browser`), touch of step 3 in the desktop program (ADR 0186); step 2 done in software and in main (ADR 0395; audit: "Audit of P15"), the checks of the owner open (`docs/design/p15-plan.md`)

The program in a web browser: one link for computers, Chromebooks and
tablets, with no install and no warning of an unknown publisher (owner
question, 2026-11-16). The main reason is more testers and users: a link
is easier to try than an installer. A version for touch is a separate
decision, after users ask for it.

**When to start.** After the first feedback of users on the desktop
program is fixed (about v0.4), so that one version gets the fixes first.
Code signing (ADR 0062) does not wait for this phase.

**What we know (2026-11-16).**

- The engine builds for the browser (`wasm32-unknown-unknown`): 7 of the
  10 engine crates build with no change; `emb-formats`, `emb-library`
  and `emb-script` need the `wasm_js` setting of `getrandom` (through
  `lopdf` and `rand`).
- eframe 0.36 runs in the browser (WebGPU, else WebGL2), so the canvas,
  the ribbon and the windows stay the same code.
- `emb-app` uses the desktop: 37 file dialogs (`rfd`), about 300 calls of
  `std::fs`, 9 places that start threads, `sysinfo` (Send to USB),
  `std::process` (open with another program, email, the start fallbacks),
  and 26 MB of `data` (mostly fonts).

**Steps.**

1. **Trial build (S).** `emb-app` for the browser with the desktop parts
   off (`cfg(target_arch = "wasm32")`): open is an upload, save is a
   download, the data is in the page. A test page; the owner tries it in
   a browser and on a tablet. Decide on step 2 from the result (speed,
   memory, how it feels). *Made on the branch `trial/browser`
   (2026-11-21, owner request): `tools/build-web.py`, `tools/web-bench.mjs`
   and the report `docs/design/p15-trial-report.md` (it runs with the same
   stitches; 200,000 stitches at 10 to 20 frames a second; the first 3D
   view stops the page for 3.5 s to 6.2 s; step 2 is L to XL). Published
   on GitHub Pages for tests with friends, with the tiles of the 3D look
   made in steps and the settings in the browser; then the first part of
   step 3 for tablets (two-finger pan and pinch, a touch bar for the draw
   tools, larger controls, "Add to Home Screen" and offline use; owner,
   2026-11-21). See the report.*
2. **Web version for computers (M).** *Done in software (2026-12-28), also
   for tablets and phones: `docs/design/p15-plan.md`, ADR 0390 to 0395.*
   - One storage layer for all file access: files of the user in and out
     through upload and download; settings, backups, My Hoops and My
     Machines in the storage of the browser.
   - Long jobs (stitch plan, Picture to design, font samples) off the
     screen thread: web workers, or short jobs that give the screen time.
     Threads in WebAssembly need cross-origin isolation, which GitHub
     Pages does not set (a service worker can do it).
   - Fonts load when a design needs them; the user adds a TrueType font
     by upload (no fonts of the system).
   - Off in the browser: Send to USB, thumbnails, open with another
     program, email, the installer and the renderer fallbacks, the
     library of folders (a library in the storage of the browser can come
     later).
   - CI builds the web version, and the release workflow publishes it to
     GitHub Pages. The README gets "Try it in your browser".
   - An ADR: the targets, the storage layer, what is off on the web.
3. **Tablets (L), only if users ask.** Touch: pinch zoom, two-finger pan,
   long press for menus, larger targets (from simple mode); an install
   for offline use ("Add to Home Screen"); tests on an iPad (memory of
   Safari) and an Android tablet. The tasks of a tablet first: lettering,
   placement, colors and output. The desktop program gets the same touch
   support for touch screens on Windows (owner, 2026-11-22; see "Touch in
   the desktop program" in `docs/design/open-work.md`).

**Not in this phase.** Apps in the App Store or Google Play: the GPL and
the terms of the App Store do not agree (and the code ported from
Ink/Stitch cannot get a new license), and both stores (and Android
installs from outside the store, from 2026 to 2027) want the legal name
of the developer.

**Cost after the phase.** Each new feature works in both versions; code
that uses files or threads needs a path for the browser.

**Exit:** the web version opens, edits and outputs the corpus designs in
Chrome, Edge, Firefox and Safari on a computer; a design made in the
browser sews on the Topaz 20; the page works offline after the first
visit. With step 3: a name on a towel is made on a tablet from start to
machine file.

### P16. Product view (M) — done in software, exit tests open (audit: "Audit of P16") (`docs/design/product-plan.md`)

The product under the design (P7 Milestone 5) good enough to show to a
customer (owner, 2026-11-17), in eight milestones: a realistic look
(light, folds, fabric, the shadow of the embroidery), several placements,
front and back, the product on the approval sheet, better products (the
cap again, new garments), two-tone products and color swatches, masks
and templates for the user's own product photos, and a turntable view
(the product turns in steps; owner, 2026-11-18).

**Exit:** the exit tests of the eight milestones in the plan.

### P17. Polish and lettering (L) — done in software but Milestone 3 (set aside), exit tests open (audit: "Audit of P17") (`docs/design/p17-plan.md`)

The features that the program has become better before it gets new ones
(owner, 2026-11-18), in eight milestones: an update check that the user
can turn off at the install, pictures of all windows in each language
(development only), tests on an industrial machine with the reports of
professional testers, a font test sheet and letter corrections that stay,
ten tuned fonts, text shaping, more fonts with a quality score, and
larger libraries of motifs, patterns, stamps, borders and clipart.

**Exit:** the exit tests of the eight milestones in the plan.

### P18. Designs from other programs, and the 3D stitch view (XL) — done in software, exit tests open (audit: "Audit of P18") (`docs/design/p18-plan.md`, `docs/design/p18-view-plan.md`)

A machine file of another program becomes objects with stitch types
(runs, satin columns, fills) that scale with their density; the program
reads and writes Ink/Stitch files and reads its fonts; outlines with a
stitch file become objects; the program reads EPS files with its own
PostScript interpreter, and a CDR file gives a message (the owner changed
Milestone 8 on 2026-11-20: no helper program). The native formats of
closed-source programs stay out of scope. All eight milestones are done
in software (ADR 0131 to ADR 0138); the tests of the owner and the files
of testers are open.

**Exit:** the exit tests of the eight milestones in the plan.

**Second part: the 3D stitch view** (owner request, 2026-11-19; L to
XL). The 3D thread look of P10 (ADR 0040) lights each stitch alone, as a
cord, and the canvas makes a mesh of all stitches again for each frame.
It does not look like a sew-out: no height, one sheen for satin and fill,
one kind of thread, a flat fabric, thin lines at a small zoom. The
upgrade makes a surface of the embroidery in tiles (height, direction of
the thread, color, material) and lights it: sheen by the direction of
the thread, shadows from the heights, threads with a kind and a
thickness, fabrics with a surface, a canvas whose speed does not change
with the number of stitches, a view from an angle with a light that the
user moves, and the same engine for all pictures of the program. A
picture needs no graphics card, as before. The owner started this part
first (2026-11-19). Milestone 1 is done except the sew-out of the
reference set and the numbers of a small computer: twelve reference
designs, `emb-cli view-bench` in CI, a picture compare, and
`ShokujoDX --view-bench` for the canvas (ADR 0122). The bench found that
very large designs stopped the program in the 3D thread look; the canvas
now uses a lighter mesh for such a frame. Milestone 2 is done: colors mix
in linear light in the pictures, a thread has a kind and a weight (the
Threads panel, the charts), and the views show its width and its shine
(ADR 0123). Milestone 3 is done: the stitches are laid with their heights
and the surface is made in tiles on all processors; the bench shows its
first light next to the look of today (ADR 0124). Milestone 4 is done
except the compare with the photos: sheen by the direction of the thread,
shadows, gaps, plies and zoom levels that keep the light (ADR 0125).
Milestone 5 is done: the canvas and all views show the surface on tiles
that threads make in the background, and a change makes again only the
tiles that it reaches (ADR 0126). A speed pass after it shows drafts for a
first view and quick pictures for a change of the light, so the budgets of
the development computer are met (a change of one object at its budget).
Milestone 6 is done except the compare with the photos: the fabric is a
surface (eight weaves at their real size, in the light of the view), each
needle point is a dent, thin stitches sink into a towel or fleece with no
topping, a fabric can have two colors, and the product view shows the
same fabric (ADR 0127). Milestone 7 is done except the compare with the
sew-outs: appliqué fabric with its weave and a cut edge, rhinestones with
facets, the holes of cutwork, lace with no fabric, trapunto padding and
the batting of a quilt, cross stitch on Aida, round puff, glints of
metallic thread, and a look with the lights off for glow thread (ADR 0128).
Milestone 8 is done except the check of the owner: light presets and a
light that moves with L and a drag, a tilt view (on the canvas or in a
window) at 45 frames in a second for 100,000 stitches, a magnifier,
Compare 3D and Before and After, the check views Fabric Shows Through and
High Thread, and the product and the turntable with the surface of the
stitches in the light of the product (ADR 0129). Milestone 9 is done
except the test with users: all pictures of the program from the
surface, a design picture up to 600 dots for each inch with no
background and a sew-out animation, the quality Fast, Good or Best from a
measure at the first start, no graphics card for now, the help topic The
3D view, and an audit (a lay of a design 1 km wide, the memory of ten
open designs) (ADR 0130).

**Exit:** the exit tests of the nine milestones in
`docs/design/p18-view-plan.md`; the last one is a test with users: a
photo of a sew-out next to a picture of the view.

### P19. Help and tutorials (L) — Part 1 (2026-12-28) and Part 2 done in software (`docs/design/p19-plan.md`)

The help becomes a part of the work: pictures made from the program,
Show Me on the ribbon, guided lessons that check each step, a doctor for
sew-out problems, samples, ways to start for different users, the help
on the web and as a manual, moving pictures, better answers.

Part 2 (accepted 2026-11-24) makes about 31 tutorials in seven paths.
Each tutorial has a start design, pictures and a step file that a test
does in four languages (ADR 0162). Milestone 1 (the tools and the first
path), Milestone 2 (drawing by hand, the tutorials of before),
Milestone 3 (lettering, pictures and artwork), Milestone 4 (decoration
and specialty) and Milestone 5 (production and more) are done: 31
tutorials. Milestone 6 (the lessons) is done: each tutorial is a lesson
in the program that marks what to click and checks each step (ADR
0177).

**Exit:** the exit tests of the milestones that the owner selects.

### P20. Japanese lettering (L) — accepted, Milestones 1, 2, 4 and 5 done, Milestones 3 and 6 wait for their sew-out (`docs/design/p20-plan.md`)

Hiragana, katakana and kanji sew as a digitizer makes them: the stitch is
chosen for each column (satin, satin with split stitches, or a tatami
column along the stroke), not for the whole character; where strokes
cross, one column goes through and the other stops at its sides; the
letters of the fonts of the computer get routes with few trims; the
height of Japanese text is the height of its characters, and thin strokes
sew as runs; a Japanese embroidery font in a font package. A Japanese
reference set and its measure come first.

**Exit:** with a Japanese test font, no character of the reference set
is all tatami from 15 mm to 80 mm, two layers on at most 3 % of each
character, half the trims of today; a font package with the kana and the
2,136 jōyō kanji; test sheets sew well on the owner's machine.

### P21. Letter shapes (XL) — done in software, the sew-out is open (audit: "Audit of P21") (`docs/design/p21-plan.md`)

The letters that the program makes from a font keep the shape of the
font: the outline is the edge of each column, each end of a column is a
line of the outline (the end of the stroke, a mitre at a corner, or the
edge of the other column), the middle line has no bends into corners,
the converter and its checks look at the needle points, a column that
ends in another sews under it, and the bundled fonts are made again. A
measure on the needle points (the letter fault bench) comes first.

**Exit:** with the four embroidery fonts that have a source font in the
program, the exit tests of the milestones (spikes, crossing stitches,
bulges, open area and open corners, columns on top at joints); the
owner's sew-out of the test sheets shows no spikes, bulges or open
corners.

### P22. Checks, swatches and agents (L) — accepted, Milestones 1 to 9 done in the software (audit: "Audit of P22"), the owner's test with an agent open (`docs/design/p22-plan.md`)

The ideas of the comparison with zigzag (2026-11-25) that are worth
adding: a warning for travel that shows, and live numbers for the
settings that change trims and travel; a window that makes a design
quicker to sew; test swatches; satin columns that lean, and bands of
threads across a column; a check and a fix of machine files in place,
and a cross-check of the writers with pyembroidery; letter measures that
agree with the eye, and a trial of overlapped strokes at the joints of
letters; the open tabs come back after a quit, and a file opens in the
program that runs; an MCP server in `emb-cli` for the AI agent of the
user (no network code; the assistant of P10 stays benched).

**Exit:** the exit tests of the nine milestones; the sew-outs of the
swatches; the owner's test with an agent.

### P23. Lettering from shapes (M) — done in software, the sew-out is open (audit: "Audit of P23") (`docs/design/p23-plan.md`)

The owner's request of 2026-12-07: the text of an imported logo is often
shapes with no font, and the lettering engine must sew it. Lettering >
Lettering from Shapes makes lettering objects whose letters are the
shapes: the split into strokes, the stroke finder, the ends and the route
of a TrueType letter, and all the settings of lettering (ADR 0182).

**Exit:** the exit tests of the four milestones; the owner's sew-out of a
logo.

### P24. The reports of 2026-12-09 (M) — done in software, the testers compare again (audit: "Audit of P24") (`docs/design/p24-plan.md`)

The owner and a friend compared the program with the consumer reference
product on one logo, and a second friend found a bug. Five milestones:
the question File Changed after each save, the 3D view shows the
sew-out (ADR 0188), heights that show, Convert to Satin with more columns
(ADR 0189) and Recognize Objects for machine files (ADR 0190); then the
reports of the first test (ADR 0191).

**Exit:** the testers compare the same files again.

## Dependencies

```text
P1 engine ─┬─► P2 digitizing ─► P3 production ─► P4 lettering
           │                         │
           └─► P5 stitch types ◄─────┘ (needs P3 style/property system)
P2 + P5 ─► P6 artwork and auto-digitizing ─► P7 hooping ─► P8 management
P5 + P6 ─► P9 specialty        P1–P8 ─► P10 polish
P1–P10 ─► P11 features of other programs (P5 stitch types, P7 hoopings, P10 installers)
P6 + P11 ─► P12 Picture to design: robust and better results
P3 + P8 + P11 ─► P13 shop tools (sew time, sheets, thread use)
P6 ─► P14 sketch mode (vector objects, linked shapes)
P1–P14 + user feedback (about v0.4) ─► P15 browser version (later)
P7 ─► P16 product view
P4 + P11 + tester reports ─► P17 polish and lettering
P6 + P17 ─► P18 designs from other programs (recognize outlines, vector import)
P10 + P11 + P16 ─► P18 second part: the 3D stitch view (thread look, density map, product view)
P10 + P13 + P17 ─► P19 help and tutorials (help, scripts, pictures of the windows)
P4 + P17 ─► P20 Japanese lettering (stroke finder, routes, quality score, font packages)
P17 + P20 ─► P21 letter shapes (stroke finder, tuning, routes, quality score)
P2 + P3 + P11 + P18 + P21 ─► P22 checks, swatches and agents (travel, trims, stitch files, letter bench, scripts)
```

P5 engine work can run in parallel with P2–P4 app work, because the engine crates
do not depend on the app (spec, "Architecture").

## Mapping from the old phases

| Old (spec) | New |
| --- | --- |
| 1a Formats, 1b Engine | P1 |
| 1c App MVP | P2 |
| 2 Usability | P3 (and appliqué from P3) |
| 3 Advanced | P4 (lettering), P6 (auto-digitizing), P7 (multi-hooping), P10 (3D preview) |
