# Packages and releases

This file has the notes of one area of the project. The packages, the icon, the pictures of the README, the update check, and the checks of the crates and licenses. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Packages

- Packages (ADR 0043): `tools/package-windows.ps1 -Installer`, `tools/package-macos.sh`, `tools/package-linux.sh` (files in `packaging/`; no sample designs, so a new user starts with a clean slate, ADR 0080); a tag `v<version>` makes a draft release in CI (`.github/workflows/release.yml`); `crates/emb-app/src/packaging.rs` checks that the package files agree with the program; built-in file data (`include_bytes!`, `include_str!`) in a `pub` item is a `static`, not a `const` (each crate that uses a `const` gets its own copy of the bytes: the bundled fonts were two times in each program until 2026-11-27; `packaging::built_in_files_are_statics`).
- Windows builds use the static C runtime (`.cargo/config.toml`); the installer removes older versions in its `[Code]`.
- Planned: the Windows program also goes to the Microsoft Store as an MSIX package that the Store signs (ADR 0238, `docs/design/store-plan.md`); its `install.ini` turns the update check off.

## Icon, README pictures and social preview

- The icon is made by `tools/make-icon.py` from the logo `data/icon/icon.svg` (ADR 0140; polygons only, read with Pillow); the pictures of the README (`docs/readme`) are made by the program: `cargo test --release -p emb-app -- --ignored write_readme_pictures --nocapture` (`emb-app/src/readme_pictures.rs`, ADR 0223; make them again only when the window or the look of the stitches changes, and look at them); the social preview of the repository (`data/icon/social-preview.png`, which the owner uploads in the settings of the repository) is made by `tools/make-social-preview.py` (one design sewn by `emb-cli mcp` on a dark denim: the logo as embroidery, the name and the constellation Lyra; only the tagline and the features are printed text; no picture from other software or AI).

## Update check and What is new

- The update check (ADR 0109) is `emb-app/src/update.rs`: the `curl` program of the system asks GitHub for the newest release (no network library in the program; no other code uses the network), only if `Settings::updates.auto` is `Some(true)` or the user clicks Help > Check for Updates.
- The Windows installer writes the choice to `install.ini` (`update::INSTALL_FILE`, a packaging test checks it).
- Text from the answer is data: only `update::safe_url` addresses open.
- For each release, add the changes to `docs/help/whats-new.md` and its translations. Until then, a change that users must know goes under "Next version" at its top; the release gives this heading its number.

## Crates and licenses

- After a change of `Cargo.lock`, run `tools/third-party-licenses.py`.
- The list of the ten engine crates is in four places (CI, `packaging.rs`, `i18n::ENGINE_CRATES`, `emb-geom/tests/determinism.rs`): a new engine crate goes in each.
- The numbers in the README are checked against the program (`packaging::the_numbers_in_the_readme_are_the_numbers_of_the_program`).
