//! The tests of `emb-cli` and of the engine through it, in one program: a
//! program for each file took most of the time of a build (the check of
//! 2026-12-29: 58 programs). `cargo test -p emb-cli --test suite blends` runs
//! the tests of one file.
//!
//! A file of its own in `tests/` is only for a test that changes the whole
//! process (`damaged_files`: the messages of a panic) or that has snapshots.

mod artwork_files;
mod blend_places;
mod blends;
mod copies;
mod cross_chart;
mod editing;
mod eps;
mod even_density;
mod file_check;
mod file_version;
mod hooping_cut;
mod hus_sew;
mod inkstitch;
mod japanese_font;
mod machine_files;
mod mcp;
mod mitre;
mod outlines;
mod output;
mod p26_files;
mod p29_files;
mod p32_fonts;
mod p33b_borer;
mod p33b_files;
mod p33b_frame_out;
mod p33b_review;
mod p33b_together;
mod p34_scripts;
mod p34_stone_shapes;
mod p34_together;
mod parts;
mod quote;
mod script;
mod stone_files;
mod svg_satin;
