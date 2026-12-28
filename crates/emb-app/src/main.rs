//! ShokujoDX: the desktop program (egui). The engine crates make
//! the stitches and the files; this crate has the ribbon, the canvas, the
//! panels and the windows.
#![forbid(unsafe_code)]
// The web version leaves out the desktop start, the crash
// report and the renderer fallbacks.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod a11y;
mod about;
mod actions;
mod alphabets;
mod app;
mod applique;
mod arrangements;
mod art_gradient;
mod artwork;
mod assets;
mod backdrop;
mod background;
mod backup;
mod beside;
#[cfg(test)]
mod blend_seq;
mod blends_ui;
mod bling;
mod branching;
mod buttonholes;
mod canvas;
mod canvas_options;
mod carry;
mod characters;
mod checks;
mod cleanup;
mod clipart;
mod clock;
mod color_fills;
mod color_pick;
mod column_bands;
mod commands;
mod compare_machines;
mod copying;
mod corners;
mod crash;
mod cross;
mod cross_draw;
mod cutwork;
mod decor;
mod density;
mod dialog;
mod dock;
mod doctor;
mod draw;
mod drawing_aids;
mod editing;
mod effects_ui;
mod export;
mod fabric_pictures;
mod families;
mod file;
mod file_watch;
mod first_start;
mod fix_stitches;
mod font_sheet;
mod fonts;
mod functions;
mod gaps;
mod ghost;
mod guides;
mod help;
#[cfg(test)]
mod help_site;
mod hooping;
mod hoops;
mod i18n;
mod icons;
mod import;
mod incoming;
mod info;
mod item_pictures;
mod jobs;
mod join;
mod kerning;
mod keyboard;
mod kiosk;
mod kiosk_lock;
mod kit;
mod lesson;
mod letter_control;
mod letter_edit;
mod letter_stitches;
mod lettering;
mod library;
mod library_details;
mod machine_list;
mod manipulate;
mod menus;
mod monogram;
mod motif_ui;
mod motifs;
mod multi_props;
mod my_machines;
mod my_patterns;
mod needles;
mod number_field;
mod one_program;
mod order;
mod output;
mod output_files;
mod output_names;
mod overview;
#[cfg(test)]
mod p17_probe;
#[cfg(test)]
mod p20_probe;
#[cfg(test)]
mod p28_probe;
#[cfg(test)]
mod p29_probe;
#[cfg(test)]
mod p30_probe;
#[cfg(test)]
mod p31_probe;
#[cfg(test)]
mod packaging;
mod palette;
mod panels;
mod parts;
mod parts_view;
mod pattern_layout;
#[cfg(any(target_arch = "wasm32", test))]
mod pen;
mod picture;
#[cfg(test)]
mod pictures;
mod player;
mod preview;
mod product;
mod product_photo;
#[cfg(test)]
mod product_probe;
mod quicker;
mod quilting;
mod quote;
#[cfg(test)]
mod readme_pictures;
mod recognize_objects;
mod repeats;
mod report_window;
mod reshape;
mod resources;
mod ribbon;
mod samples;
mod save_picture;
mod scripts;
mod sections;
mod selection;
mod send;
mod sequence_panel;
mod setup;
mod shape_lettering;
mod shapes_window;
mod share;
mod shortcuts;
mod show_me;
mod side_bars;
mod simplify;
mod sketch;
#[cfg(test)]
mod smoke;
mod stamps_ui;
mod start;
mod startup;
mod steps;
mod stitch_control;
mod stitch_edit;
mod stitch_functions;
mod stitch_tiles;
mod stitch_types;
mod stock;
mod stone_edit;
mod stone_template;
mod stone_text;
mod styles;
mod tabs;
mod teamnames;
mod teams;
mod test_swatches;
#[cfg(test)]
mod test_util;
mod thread_charts;
mod threads;
mod tilt;
#[cfg(not(target_arch = "wasm32"))]
mod tilt_card;
#[cfg(target_arch = "wasm32")]
#[path = "tilt_card/none.rs"]
mod tilt_card;
mod toast;
mod try_it;
mod turntable;
#[cfg(test)]
mod tutorial_steps;
mod update;
mod user_items;
mod vectors;
#[cfg(not(target_arch = "wasm32"))]
mod view_bench;
mod viewer;
mod viewing;
mod views;
mod viewtools;
#[cfg_attr(not(target_arch = "wasm32"), path = "web/off.rs")]
mod web;
mod wizard;
mod words;
mod workspace;

use eframe::egui;

/// The text of `--help`.
const USAGE: &str = "Use: shokujodx [--lang <code>] [--kiosk | [--new-window] <file>]

  <file>         open a design, a machine file, artwork or a picture (in a
                 tab of the program that runs, if one runs)
  --new-window   start a second program, also if one runs
  --lang <code>  the language for this run: en, de, es or ja
  --kiosk        start in the lettering kiosk
  --thumbnail <file> <out.png> [<size>]
                 write the picture of a design file (for the file manager)
  --version      write the version and stop
  --diagnose     write a report of the graphics adapters (diagnose.txt in
                 the settings folder) and stop
  --view-bench[=<file>]
                 measure how fast the canvas draws large designs (a window
                 of its own), write the report (view-bench.txt in the
                 settings folder, or the file given) and stop
  --renderer=<auto|gl|software>
                 draw with this renderer (the program selects one if this
                 is not given, and tries the next if one fails)
  --help         write this text and stop";

/// `--thumbnail <file> <out.png> [<size>]`: the picture of a design file, at
/// most `size` pixels (256 if not given) on its longest side (P11 Milestone 3).
fn thumbnail(args: &[String]) -> Result<(), String> {
    let [input, output, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    let size: u32 = match rest.first() {
        Some(s) => s.parse().map_err(|_| format!("size {s:?} is not a number"))?,
        None => 256,
    };
    let path = std::path::Path::new(input);
    let bytes = std::fs::read(path).map_err(|e| format!("{input}: {e}"))?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
    let picture = emb_library::preview::picture(&bytes, ext.as_deref(), size)
        .ok_or_else(|| format!("{input}: not a design with stitches"))?;
    std::fs::write(output, picture.png()).map_err(|e| format!("{output}: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // The packages run `--version` to see that the program starts.
    // A file name can have characters that are not text.
    let args: Vec<String> = (std::env::args_os().skip(1))
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if args.iter().any(|a| a == "--version") {
        println!("{}", about::build_text());
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    // The thumbnailers of Linux and macOS run the program for a picture.
    if args.first().map(String::as_str) == Some("--thumbnail") {
        if let Err(e) = thumbnail(&args[1..]) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    // The messages before the window, and of the files that open with the
    // window, use the language and the units of the settings.
    let settings = workspace::Settings::load();
    match args.iter().position(|a| a == "--lang").and_then(|i| args.get(i + 1)) {
        Some(code) => i18n::set_language(code),
        None => i18n::set_language(&settings.language),
    }
    workspace::set_units(settings.units);
    if args.iter().any(|a| a == "--diagnose") {
        startup::diagnose();
        return Ok(());
    }
    // The speed of the canvas with the renderer of the arguments (ADR 0122).
    if let Some(out) = view_bench::wanted(&args) {
        return view_bench::run(startup::Start::from_args(&args).renderer, out);
    }
    // One program (P22 Milestone 8, ADR 0175): a file for a program that
    // runs goes to it, and this process stops before it opens a window.
    // Not from a locked kiosk: the new program shows the kiosk too (ADR 0347).
    if settings.one_program
        && !kiosk_lock::held()
        && let Some(file) = one_program::file_of_args(&args)
        && let Some(root) = backup::backups_dir()
        && one_program::hand_over(&root, &file, backup::unix_now())
    {
        return Ok(());
    }
    // The renderer, and the start again with the next renderer if this one
    // fails (v0.3 plan, Stage 1).
    let start = startup::Start::from_args(&args).begin();
    // A test build writes a report when it stops because of an error.
    crash::install();
    startup::install_panic_hook();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("ShokujoDX {}", about::VERSION))
        .with_app_id(icons::APP_ID)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 500.0]);
    if let Some(icon) = icons::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: start.renderer.wgpu(),
        ..Default::default()
    };
    let result = eframe::run_native("emb-app", options, Box::new(|cc| Ok(Box::new(app::EmbApp::new(cc)))));
    match result {
        // The next renderer runs in a new process.
        Err(e) if startup::failed(&e.to_string()) => Ok(()),
        other => other,
    }
}

/// The web version: the page starts the program.
#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}
