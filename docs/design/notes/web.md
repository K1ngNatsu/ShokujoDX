# The web version

This file has the notes of one area of the project. The web version (P15): the page, its files, its worker, its fonts, and the tests in browsers. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Where the code is

- The program is the same code. What a page does in another way is in `emb_geom::fs::page` (the files) and in `emb-app/src/web/` (all other parts). `web/off.rs` is the same module for the desktop: a function that the program calls must be in both. Do not write `cfg(target_arch = "wasm32")` in a window; use `crate::web::ON` or a function of the module.
- `web/` of the repository is the page: `index.html` (the loader), `say.js` (its texts in four languages), `files.js` (the disk), `work.js` and `worker.js` (the worker), `parts.js` (the fonts), `sw.js` (the service worker), `manifest.webmanifest`.
- Build: `rustup target add wasm32-unknown-unknown`, `cargo install wasm-bindgen-cli` of the version in `Cargo.lock`, then `python tools/build-web.py [--serve]` (the page is in `target/web`).

## Traps

- `std::fs`, `Instant::now`, `SystemTime::now`, `std::process`, `thread::spawn` and `recv_timeout` compile for wasm and stop the program when they run. Use `emb_geom::fs`, `crate::clock`, `background::start` and `background::receive`. The test `the_program_uses_its_own_files` finds the calls; a new desktop-only file goes in its list.
- `rfd` cannot open a dialog in a page. Use `crate::dialog`: `open_then`, `open_many_then`, `open_folder_then` (the answer comes in a later frame), `folder_to_write` and `save_file` (the path is in `/Downloads`; the file goes out in the next frame). A save with more than one type of file is `save_then`: a page asks for the type (a browser has no list of types), the desktop shows its dialog.
- A long job is a `background::Task` (ADR 0391): a struct that serde can write and read, in the list of `background::run_packed`. A field with `serde(skip)` does not come to the worker. `background::spawn` runs at once in a page: only for short work.
- The answer of a job must ask for a frame (`web::wake`): egui draws only after an input. A hidden page draws nothing.
- A bundled embroidery font can be on its way (ADR 0392): `FontLibrary::get` gives `None`, and `FontLibrary::want` says if it comes. Do not show "not on this computer" yourself; use `lettering::no_font`.
- A page has no fonts of the computer for its windows: Japanese characters come from `data/fonts/ui` (ADR 0394). `web::parts::poll_japanese` says when; look at a new place that shows Japanese text of the user.
- A command that only the desktop can do goes in `Cmd::here` (its button does not show) and starts with `if web::desktop_only() { return; }`.
- Keys: the browser does its own work for Ctrl+D or Ctrl+K too, unless a command of the program has the key (`web/keys.rs`).
- The memory of a page does not get smaller. `web/memory.rs` puts the 3D look off before it gets too large (ADR 0393).

## The help pictures

`build.rs` of `emb-app` puts the address and the size of a picture in the program of a page, not its bytes; `tools/build-web.py` copies the pictures to `help-pictures/`. `web::help_picture` gives the bytes, or the size while the picture is on its way: the box of `help::HelpPicture` keeps the place, so the text does not move. Do not read `help::HELP_PICTURES` as pictures in code that a page runs.

The samples need fonts that can be on their way: a sample with lettering goes in `samples::LETTERED` (a test says what is missing). `open_sample` gives `false` while the font is on its way: what comes after it (a selection, a step of a lesson) must wait, or it works on the design of the user. The sample that waits goes away when another design opens (`samples::Next`).

## Tests

- A browser with no WebGL shows why the program does not start (`shokujodxFailed` in `web/index.html`; the test is in `tools/web-faults.mjs`). Firefox on a Linux computer with no graphics card has WebGL only with a window: `HEADED=1 xvfb-run -a node …` in CI.
- The tests use Playwright, which is not in the repository: `tools/web-harness.mjs` says how to install it in `target/tools/playwright`.
- `node tools/web-files.mjs` (save, reload, a crash, two tabs, storage that is full or off), `node tools/web-page.mjs` (screens, touch, pen, keys, clipboard, input methods, zoom, fonts, offline, update), `node tools/web-commands.mjs` (each command, one after the other), `node tools/web-faults.mjs` (a storage with no room, a damaged import, a tab that ends, a worker that does not start or stops, a font that does not come, an old page after an update), `node tools/web-stops.mjs` (how long the page does not answer). Each takes `--browser chromium|edge|firefox|webkit`.
- WebKit of Playwright on Windows is not Safari: it has no WebGPU, no Home Screen and another text input. The owner tests on a real iPhone, iPad and Mac.
- `?probe=1` puts the state of the program in `window.shokujodxView`, and `window.shokujodxRun = "<id of a command>"` runs a command (`web/measure.rs`). Also `show: <name>` (Show Me), `try: <sample>`, `lesson: <id>`, `lesson: do it`, `lesson: next` and `language: <code>`. The page runs them in its next frame: move the mouse.
- `MORE="<file> <file>@<id>" DESIGN=<file> node tools/web-commands.mjs <folder>` tries the commands that are off with the first design again with each other design (`@<id>` first runs a command, for example to start a sketch).
- Look at the pictures (`--shots <folder>`), not only at the results.
