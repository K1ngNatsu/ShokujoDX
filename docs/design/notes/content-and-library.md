# Content, library and thumbnails

This file has the notes of one area of the project. The design library, the thumbnails, the content families and the lists with pictures. The rules for all work and the index of all the notes are in `AGENTS.md` (ADR 0237).

## Library

- The design library is the engine crate `emb-library` (ADR 0035).
- The details of a design in the library (customer, order, dates, status, tags; ADR 0273) are `emb_library::Details` in `Entry::details`. A project has them in its order; for a machine file they are in `details.json` beside the index, by path. A new field needs its place in `Details`, in the filters and the free text of `search.rs`, in `csv::HEADER_MORE`, and a higher `INDEX_VERSION`. The window is `library_details.rs`.
- Designs in zip files (ADR 0274) have the path `file.zip/inner path`; read each file of an entry with `emb_library::read_file`, not with `std::fs`, and check `in_zip` before a command that writes. The limits are constants in `zip.rs`.
- A scan keeps the entry of a file by its path, also when the list of folders changed (only the folder of the entry is made again), and a folder in another folder of the list gives each design one time. The CSV list starts with a byte order mark; the readers of CSV files also take Windows-1252 text.

## Imports into the folders of the user

- Each file that comes into a folder of the user (templates, fonts, charts, clipart, motifs, patterns, stamps, blends) goes through `incoming::Shelf::add` (ADR 0328). It numbers the name in the file, not only the file name, and it says what it did (`Added`, `Imported::lines`). Do not write a second copy of it.
- A new file that must not go over another one: `emb_geom::file::write_new` or `incoming::add_file`, never `exists` and then `write`.
- A new kind of asset needs its name in `incoming::name_in`, `with_name` and `builtin_names`; the test `an_import_keeps_the_item_of_the_user` goes through `AssetKind::ALL`.

## Thumbnails

- Thumbnails in the file manager (ADR 0046) all use `emb_library::preview`; the crate `emb-thumbnail` (the Windows COM handler) is the one crate with `unsafe` code, an exception to rule 9: keep its `unsafe` blocks small, with a `SAFETY` note.

## Content families

- Content families (ADR 0118): `emb_model::family` makes motifs, program-split patterns, carving stamps and clipart items from a family and the values of its parameters (`Family::item`); the description of an item is a text (`Waves: 2, 0.3`, `Family::description`, `family::from_description`; `Motif::builtin` takes one too).
- A new built-in item is a preset of its family (a name and values), not a new list of points; a new family goes in `family/motifs.rs`, `family/tiles.rs` (patterns and stamps) or `family/clipart.rs`, with its parameters in `i18n::tests::engine_texts` (the list reads them from the families) and their translations.
- The items that were written by hand keep their names and points (designs and borders name them).
- The clipart items of the families go to the folder `clipart::FAMILY_FOLDER` of the user.
- The names of the built-in motifs, split patterns, stamps, borders, clipart items and families stay English in designs and files and show through `tr(name)` (`item_pictures::cell` does it for the lists); `i18n::tests::engine_texts` reads them from the built-in lists, so a new built-in item needs its name in `data/lang/de.toml`, `es.toml` and `ja.toml`.
- A border is `decor::Frame` (a shape and a stitch; `Frame::with` gives another shape and size).
- The window is `families.rs` (`AppState::use_family_item`, `keep_family_item`).
- After a change of a family or of a built-in item: make the contact sheets (`emb-cli content items.json`, then `python tools/content-sheet.py items.json <folder>`) and look at them; the corpus design `content-families` shows a change of the stitches.

## Lists with pictures

- The lists of the split patterns, the stamps and the borders show pictures (`item_pictures.rs`: `pattern`, `stamp`, `border`, `cell`; the stitches of a border are made one time, `FramePictures`).
- A new list of library items uses these cells.
- `cargo test --release -p emb-app -- --ignored write_list_pictures` writes pictures of the three lists (they open as menus, so the pictures of the windows do not show them).
