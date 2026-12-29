# AGENTS.md

This file is a copy of the "Instructions for coding agents" section of `docs/SPEC.md`. The spec is the source of truth. Update both files together.

Put this document in the repository as `docs/SPEC.md`. Copy this section into `AGENTS.md` at the repository root.

**Rules:**

1. Read `docs/SPEC.md` before you start a task. If a task conflicts with the spec, stop and ask.
2. Work in one phase at a time. Do not add features from a later phase.
3. Do not decompile, disassemble or copy code, assets or file samples from closed-source embroidery products.
4. When you port an algorithm from Ink/Stitch or pyembroidery, add a header comment with the source file path and the commit hash.
5. Keep engine crates free of UI dependencies. Do not add a dependency from a lower crate to a higher crate.
6. Use mm as `f64` everywhere outside `emb-formats`.
7. Add or update tests with each change. Do not update a golden snapshot without a note in the commit message that says why the output changed.
8. Run `cargo fmt`, `cargo clippy -- -D warnings`, and `cargo test --workspace` before each commit.
9. Do not use `unsafe` code. Each crate has `#![forbid(unsafe_code)]`, but `emb-thumbnail` (the Windows thumbnail handler, ADR 0046). Engine crates (`emb-geom`, `emb-model`, `emb-stitch`, `emb-formats`, `emb-render`, `emb-letter`, `emb-art`, `emb-library`, `emb-script`, `emb-sketch`) must not depend on C or C++ libraries through FFI. Normal pure-Rust dependencies are permitted. The UI stack (`eframe`, `winit`, `wgpu`) uses `unsafe` internally to talk to the operating system; ADR 0001 records this. The app also uses `sysinfo` to find USB sticks (ADR 0036). Record any other exception in `docs/adr/`.
10. Write a short ADR in `docs/adr/NNNN-title.md` for a decision that is hard to undo or that changes more than one area (a file format, a dependency, a rule of the stitches, a structure of the program). Give the reason for a smaller choice in the commit message, and in the notes of its area if the next person needs it.
11. Write documentation and code comments in ASD-STE100 Simplified Technical English.
12. Keep the notes of each area in `docs/design/notes/`. `AGENTS.md` has the rules for all work and the index of the notes (ADR 0237).

**First task:** Phase 0. Create the workspace and the crate skeletons. Set up CI for three platforms. Load and validate `data/hoops.toml` and `data/machines.toml`. Build the undo/redo history and the native project format in `emb-model`. Build an egui prototype that shows a hoop outline and a pan-and-zoom canvas, and that draws a large synthetic stitch list to test speed. Write ADR 0001 with the UI framework decision.


## Project notes

- The program is **ShokujoDX** (ADR 0061; it was Ariadne, ADR 0059). Shown name `ShokujoDX`; technical id `shokujodx` (Linux program and app id, macOS bundle and file types `org.shokujodx.*`); Windows `ShokujoDX.exe` with the ProgIDs `ShokujoDX.Project` and `ShokujoDX.MachineFile`. The project file stays `.embproj`, and the crates stay `emb-*`. The settings folder is `workspace::program_folder` (a folder of an earlier name, `Ariadne` or `emb-digitizer`, moves there once; an `Ariadne` folder only if its settings file is ours).
- Architecture decisions: `docs/adr/`.
- All design changes go through `emb_model::Document::edit` (ADR 0004).
- Use `emb_geom::math` for trig functions in engine crates (ADR 0003).
- egui is 0.36: `eframe::App::ui`, `egui::Panel::left/right/top/bottom`. Check the source in the cargo registry before you use an API from memory.
- Scope reference is a leading commercial embroidery suite (the reference product): `docs/design/feature-inventory.md` (every feature with status and phase) and `docs/design/roadmap.md` (phases P1–P14). Update the status column when a feature lands.
- Golden tests: `crates/emb-cli/tests/golden.rs` (corpus in `emb_cli::corpus`). To accept changed snapshots: `INSTA_UPDATE=always cargo test -p emb-cli --test golden`, then review the diff and say why in the commit message.

## Rules for all work

These rules apply to each change. The notes of each area have the details.

- Before you change an area, read its notes file (the index is below). Put a new note in the notes file of its area, not in this file (ADR 0237).
- A new UI text goes through `crate::i18n::tr("…")` or `crate::i18n::fill`. Then `UPDATE_LANG=1 cargo test -p emb-app i18n` makes `data/lang/template.toml` again, and the text gets its translation in `data/lang/de.toml`, `es.toml` and `ja.toml`. A message of an engine crate goes through `emb_geom::text::tr` (`translations-and-help.md`).
- A new help topic goes in `help::FILES`, and a change of an English topic needs the same change in its translations (`translations-and-help.md`).
- A new command is a `Cmd` on the ribbon tab of its work, with a name in title case and a clear tooltip (`app.md`).
- Make sliders and number fields with `workspace::drag` and `workspace::slider`. A length field calls `.length()` (`app.md`).
- A new part of a design with coordinates needs its check in `project::out_of_range` (`design-model.md`).
- A changed snapshot (the golden tests, the picture bench, the lettering bench, the letter faults, the travel that shows, the view bench) is accepted with `INSTA_UPDATE=always` and a note in the commit message that says why (rule 7; the notes of the area give the command).
- After a change of the stroke finder, of `tune` or of `route`, make the fonts again, audit them and look at the proof pictures (`fonts.md`).
- After a change of a window or of the translations, make the pictures of the windows and look at them (`translations-and-help.md`).
- Built-in file data in a `pub` item is a `static`, not a `const`. After a change of `Cargo.lock`, run `tools/third-party-licenses.py`. A new engine crate goes in the four lists of the engine crates (`release-and-packaging.md`).
- For each release, add the changes to `docs/help/whats-new.md` and its translations (`release-and-packaging.md`).
- Describe the behavior of closed-source embroidery products in our own words only, and do not name them in the repository.

## Where the notes are

The notes of each area are in `docs/design/notes/`.

| File | What it has |
| --- | --- |
| `phases.md` | The plan of each phase, the audits and the list of open work |
| `design-model.md` | The object kinds, the links between objects (border traces, linked shapes), the machine, the hoop, the needles and the range of a design |
| `objects-and-tools.md` | Convert and satin from shapes, buttonholes, mitre corners, appliqué, the point tools, guides, scaling and the drawing aids |
| `stitch-engine.md` | The stitch plan: trims, locks, travel, runs, satin columns, fill types, lace, quilting, puff, cutwork and the sew order |
| `machine-files.md` | The formats, writing machine files, the check and fix, the parts of a stitch file, Recognize Objects, Ink/Stitch files and the artwork readers |
| `lettering.md` | The Lettering window, styles, text shaping, the layout and its stitches, Japanese text, joints, knockout and monograms |
| `fonts.md` | The bundled fonts and packages, the quality score, font files, the stroke finder, the split, the routes, corrections and the letter benches |
| `lettering-from-shapes.md` | Lettering from shapes (P23), Make Letters Again and Convert to Satin with more columns |
| `pictures.md` | Auto-trace, Click to Stitch, the Picture to design wizard and the picture tools on logos |
| `sketch.md` | Sketch mode and the engine crate `emb-sketch`: the solver, edits, patterns, keys, dimensions, regions, parameters and splines |
| `view-3d.md` | The 3D thread look: the bench, the surface, the light, the fabric, the tiles of the canvas, the viewer and the pictures |
| `product-view.md` | The product view (P16) |
| `web.md` | The web version: the page, its files, the worker, the fonts, the traps and the tests in browsers |
| `app.md` | The start of the program, the ribbon, the windows, the plans on the screen, the fields and units, touch screens and the tabs |
| `translations-and-help.md` | Translations, the help topics, the tutorials, the lessons and the pictures of the windows |
| `content-and-library.md` | The design library, the thumbnails, the content families and the lists with pictures |
| `production-and-shop.md` | The density map, the thread use, quotes, orders, thread stock and test swatches |
| `agents-and-scripts.md` | Rhai scripts and agents through MCP |
| `release-and-packaging.md` | The packages, the icon, the pictures of the README, the update check, the engine crates and the licenses |
| `testing.md` | The probes of the audits and the sew-out kits |
