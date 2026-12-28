//! A movie of each lesson for the website (P19 Part 1 Milestone 8, ADR
//! 0388): the lesson does itself in the real windows, and each picture has
//! the marks of a step. It is an animated GIF (`emb_render::picture::gif`,
//! which keeps only what changes). The program does not have the movies.

use emb_render::raster::Picture;

/// The width of a movie, in pixels.
const WIDTH: u32 = 960;
/// How long a picture shows, in ms: a step, and the end.
const STEP_MS: u32 = 1500;
const LAST_MS: u32 = 4000;

/// The step files of the tutorials: the id and the text
/// (`EMB_TUTORIAL=<id>`: only this one).
pub fn lessons() -> Vec<(String, String)> {
    let only = std::env::var("EMB_TUTORIAL").unwrap_or_default();
    crate::tutorial_steps::step_files()
        .into_iter()
        .filter(|(id, _)| only.is_empty() || *id == only)
        .collect()
}

/// The movie of the tutorial `id` in the language `code`.
pub fn of(id: &str, text: &str, code: &str) -> Result<Vec<u8>, String> {
    let mut frames: Vec<Picture> = crate::tutorial_steps::shots(id, text, code)?
        .into_iter()
        .filter_map(small)
        .collect();
    // Two pictures that are the same show as one.
    frames.dedup_by(|a, b| a.rgba == b.rgba);
    emb_render::picture::gif(&frames, STEP_MS, LAST_MS)
}

fn small(p: Picture) -> Option<Picture> {
    let height = (u64::from(p.height) * u64::from(WIDTH) / u64::from(p.width.max(1))) as u32;
    let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba)?;
    let filter = image::imageops::FilterType::Triangle;
    let img = image::imageops::resize(&img, WIDTH, height, filter);
    Some(Picture {
        width: WIDTH,
        height,
        rgba: img.into_raw(),
    })
}
