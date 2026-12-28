# The web version

This file has the notes of one area of the project. The web version (P15): the page, its files, its worker, its fonts, and the tests in browsers. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Where the code is

- The program is the same code. What a page does in another way is in `emb_geom::fs::page` (the files) and in `emb-app/src/web/` (all other parts). `web/off.rs` is the same module for the desktop: a function that the program calls must be in both. Do not write `cfg(target_arch = "wasm32")` in a window; use `crate::web::ON` or a function of the module.
- `web/` of the repository is the page: `index.html` (the loader), `say.js` (its texts in four languages), `files.js` (the disk), `work.js` and `worker.js` (the worker), `parts.js` (the fonts), `sw.js` (the service worker), `manifest.webmanifest`.
- Build: `rustup target add wasm32-unknown-unknown`, `cargo install wasm-bindgen-cli` of the version in `Cargo.lock`, then `python tools/build-web.py [--serve]` (the page is in `target/web`).

## Traps

- `std::fs`, `Instant::now`, `SystemTime::now`, `std::process`, `thread::spawn` and `recv_timeout` compile for wasm and stop the program when they run. Use `emb_geom::fs`, `crate::clock`, `background::start` and `background::receive`. The test `the_program_uses_its_own_files` finds the calls; a new desktop-only file goes in its list.
- `rfd` cannot open a dialog in a page. Use `crate::dialog`: `open_then`, `open_many_then`, `open_folder_then` (the answer comes in a later frame), `folder_to_write` and `save_file` (the path is in `/Downloads`; the file goes out in the next frame).
- A long job is a `background::Task` (ADR 0391): a struct that serde can write and read, in the list of `background::run_packed`. A field with `serde(skip)` does not come to the worker. `background::spawn` runs at once in a page: only for short work.
- The answer of a job must ask for a frame (`web::wake`): egui draws only after an input. A hidden page draws nothing.
- A bundled embroidery font can be on its way (ADR 0392): `FontLibrary::get` gives `None`, and `FontLibrary::want` says if it comes. Do not show "not on this computer" yourself; use `lettering::no_font`.
- A page has no fonts of the computer for its windows: Japanese characters come from `data/fonts/ui` (ADR 0394). `web::parts::poll_japanese` says when; look at a new place that shows Japanese text of the user.
- A command that only the desktop can do goes in `Cmd::here` (its button does not show) and starts with `if web::desktop_only() { return; }`.
- Keys: the browser does its own work for Ctrl+D or Ctrl+K too, unless a command of the program has the key (`web/keys.rs`).
- The memory of a page does not get smaller. `web/memory.rs` puts the 3D look off before it gets too large (ADR 0393).

## The help pictures (open)

The help and its pictures are 14 MB of the first visit of 30 MB. To make them parts that come when they are needed (after P19):

1. In `build.rs` of `emb-app`, for wasm32, put `file:<name>?v=<crc>` in place of the bytes of a picture, as `emb-letter/build.rs` does for the fonts.
2. `tools/build-web.py` copies the pictures to `parts/`, and `web/parts.js` gives them (`get` takes the folder too).
3. The Help window shows a box of the size of the picture until it is here, so the text does not move: the size must be in the program.
4. Add the names to the list of Download for Offline Use, and change the size in its tooltip.

## Tests

- The tests use Playwright, which is not in the repository: `tools/web-harness.mjs` says how to install it in `target/tools/playwright`.
- `node tools/web-files.mjs` (save, reload, a crash, two tabs, storage that is full or off), `node tools/web-page.mjs` (screens, touch, pen, keys, clipboard, input methods, zoom, fonts, offline, update), `node tools/web-commands.mjs` (each command, one after the other), `node tools/web-faults.mjs` (a storage with no room, a damaged import, a tab that ends, a worker that does not start or stops, a font that does not come, an old page after an update), `node tools/web-stops.mjs` (how long the page does not answer). Each takes `--browser chromium|edge|firefox|webkit`.
- WebKit of Playwright on Windows is not Safari: it has no WebGPU, no Home Screen and another text input. The owner tests on a real iPhone, iPad and Mac.
- `?probe=1` puts the state of the program in `window.shokujodxView`, and `window.shokujodxRun = "<id of a command>"` runs a command (`web/measure.rs`).
- Look at the pictures (`--shots <folder>`), not only at the results.
