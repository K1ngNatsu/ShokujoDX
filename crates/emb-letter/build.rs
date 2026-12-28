//! Compresses the bundled embroidery fonts (`data/fonts/embroidery/*.embfont`,
//! JSON) into the build folder, so that the program is smaller: the text of
//! a font is about six times its compressed size (P11 Milestone 2).
//!
//! For a page (the target wasm32) the fonts are not in the program (ADR
//! 0392): the name of the file that `tools/build-web.py` writes is in place
//! of the bytes, but for the fonts of [`IN_THE_PAGE`].
//!
//! It also writes the table of the quality scores of the fonts
//! (`embroidery_quality.rs`, P17 Milestone 7, ADR 0115), so that the
//! program shows and sorts the scores with no font read.

use std::io::Write;

/// The quality in a font file (see `emb_letter::quality::Quality`).
#[derive(serde::Deserialize)]
struct Quality {
    score: u8,
    coverage: f64,
    narrow: f64,
    long: f64,
    #[serde(default)]
    fills: f64,
    #[serde(default)]
    outside: f64,
    #[serde(default)]
    overlap: f64,
}

/// The fields of a font file that the table needs.
#[derive(serde::Deserialize)]
struct Head {
    family: String,
    quality: Option<Quality>,
}

/// The fonts that a page has in the program: the default font, the label
/// font of the test sheets and the fonts of the samples.
const IN_THE_PAGE: [&str; 3] = ["block-sans", "soft-round", "varsity"];

fn main() {
    let page = std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|a| a == "wasm32");
    let dir = std::path::Path::new("../../data/fonts/embroidery");
    println!("cargo:rerun-if-changed={}", dir.display());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .expect("data/fonts/embroidery")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "embfont"))
        .collect();
    files.sort();
    let mut table = String::from("&[\n");
    for p in files {
        println!("cargo:rerun-if-changed={}", p.display());
        let text = std::fs::read(&p).expect("font file");
        let name = p.file_name().expect("file name").to_string_lossy().into_owned();
        let bytes = if page && !IN_THE_PAGE.iter().any(|f| name == format!("{f}.embfont")) {
            // The mark of the bytes: a new version of the font has a new
            // address.
            let mut crc = flate2::Crc::new();
            crc.update(&text);
            format!("file:{name}.z?v={:08x}", crc.sum()).into_bytes()
        } else {
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            z.write_all(&text).expect("compress");
            z.finish().expect("compress")
        };
        std::fs::write(out.join(format!("{name}.z")), bytes).expect("write");
        let head: Head = serde_json::from_slice(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        if let Some(q) = head.quality {
            table.push_str(&format!(
                "    ({:?}, crate::quality::Quality {{ score: {}, coverage: {:?}, narrow: {:?}, long: {:?}, fills: {:?}, outside: {:?}, overlap: {:?} }}),\n",
                head.family, q.score, q.coverage, q.narrow, q.long, q.fills, q.outside, q.overlap
            ));
        }
    }
    table.push_str("]\n");
    std::fs::write(out.join("embroidery_quality.rs"), table).expect("write");
}
