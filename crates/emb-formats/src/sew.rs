//! Janome SEW read and write.
//!
//! The reader is ported from pyembroidery (MIT), <https://github.com/EmbroidePy/pyembroidery>,
//! commit c16d1b46390a1632ee36ff98eb8b3ec01934a8e9:
//! - `pyembroidery/SewReader.py`: `read_sew_stitches` (5-27), `read` (30-39)
//! - `pyembroidery/EmbThreadSew.py`: the thread table (`tables::SEW_THREADS`)
//!
//! Format summary: a little-endian color count and one table index per
//! color; the stitches start at 0x1D78. A record is two signed bytes
//! (dx, -dy) in 0.1 mm; `80 xx` starts a command with two more bytes: odd
//! `xx` is a color change, `02` or `04` a jump, `10` a stitch.
//!
//! The writer (P33 Milestone 6, ADR 0335) is our own code, from the reader
//! and from the public description of the format in the KDE community wiki
//! (<https://community.kde.org/Projects/Liberty/File_Formats/Janome_Embroidery_Format>).
//! It is a test: no machine has read its files yet. The header has room for
//! 12 colors. After the colors come 12 values that are not known (0 here),
//! the stitches of each color, and pictures of one bit for each dot: two of
//! the design and two of each color, and a larger one with a cross at the
//! center. SEW has no trim (the machine cuts at a long jump) and no stop (a
//! stop is a color change to the same color).

use emb_geom::text;
use emb_model::{StitchDesign, StitchKind};

use crate::common::{
    Bytes, Low, Pattern, Rec, color_blocks, drop_empty_jumps, encode, signed8, table_thread, to_design,
};
use crate::tables::SEW_THREADS;

const STITCH_START: usize = 0x1d78;
/// Largest move of one record, per axis, in 0.1 mm.
const MAX_DELTA: i32 = 127;
/// The most colors of a file; a stop is a color too.
pub const MAX_COLORS: usize = 12;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SewError {
    #[error("{}", text::fill(
        "A SEW file has at most {} colors, and a stop counts as a color: this design has {}",
        &[&MAX_COLORS, .0],
    ))]
    TooManyColors(usize),
}

/// A picture of `size` (bytes for each row, rows) with the lines of the
/// stitches of `blocks` (one of each picture dot, black is 1), in the box
/// `area` of all the stitches.
fn picture(
    out: &mut Vec<u8>,
    recs: &[Rec],
    (row, rows): (usize, usize),
    area: [i32; 4],
    block: Option<usize>,
    cross: bool,
) {
    let (w, h) = ((row * 8) as f64, rows as f64);
    let mut dots = vec![0u8; row * rows];
    let mut dot = |x: f64, y: f64| {
        let (x, y) = (x.round(), y.round());
        if x >= 0.0 && y >= 0.0 && x < w && y < h {
            dots[y as usize * row + x as usize / 8] |= 0x80 >> (x as usize % 8);
        }
    };
    let [x0, y0, x1, y1] = area.map(f64::from);
    // A margin of one dot; a small design is not made larger than 1 dot for
    // each 0.1 mm.
    let scale = ((w - 3.0) / (x1 - x0).max(1.0))
        .min((h - 3.0) / (y1 - y0).max(1.0))
        .min(1.0);
    let place = |x: i32, y: i32| {
        (
            (f64::from(x) - (x0 + x1) / 2.0) * scale + (w - 1.0) / 2.0,
            (f64::from(y) - (y0 + y1) / 2.0) * scale + (h - 1.0) / 2.0,
        )
    };
    let mut now = 0;
    let mut from: Option<(f64, f64)> = None;
    for &(kind, x, y) in recs {
        if matches!(kind, Low::ColorChange | Low::Stop) {
            now += 1;
        }
        if kind != Low::Stitch {
            from = None;
            continue;
        }
        let to = place(x, y);
        if block.is_none_or(|b| b == now) {
            let (ax, ay) = from.unwrap_or(to);
            let n = (to.0 - ax).abs().max((to.1 - ay).abs()).ceil().max(1.0);
            for k in 0..=n as usize {
                let t = k as f64 / n;
                dot(ax + (to.0 - ax) * t, ay + (to.1 - ay) * t);
            }
        }
        from = Some(to);
    }
    if cross {
        for k in -3..=3 {
            dot((w - 1.0) / 2.0 + f64::from(k), (h - 1.0) / 2.0);
            dot((w - 1.0) / 2.0, (h - 1.0) / 2.0 + f64::from(k));
        }
    }
    out.extend([row as u8, rows as u8]);
    out.extend(dots);
}

/// The file has room for the colors of `design`, after the changes of the
/// machine settings; else the error of [`write`].
pub fn room(design: &StitchDesign) -> Result<(), SewError> {
    let change = |k| matches!(k, StitchKind::ColorChange | StitchKind::Stop);
    let end = design.records.iter().take_while(|r| r.kind != StitchKind::End);
    match 1 + end.filter(|r| change(r.kind)).count() {
        0..=MAX_COLORS => Ok(()),
        n => Err(SewError::TooManyColors(n)),
    }
}

/// Writes a SEW file, if it has room for the colors.
pub fn write(design: &StitchDesign) -> Result<Vec<u8>, SewError> {
    room(design)?;
    let mut recs = encode(design, MAX_DELTA, true);
    drop_empty_jumps(&mut recs);
    let blocks = color_blocks(&recs, &design.threads, &SEW_THREADS);
    let mut out = Vec::new();
    let short = |out: &mut Vec<u8>, v: usize| out.extend((v.min(0xffff) as u16).to_le_bytes());
    let of = |k: usize| blocks.get(k).copied().unwrap_or((0, 0));
    short(&mut out, blocks.len());
    (0..MAX_COLORS).for_each(|k| short(&mut out, of(k).0));
    (0..MAX_COLORS).for_each(|_| short(&mut out, 0));
    (0..MAX_COLORS).for_each(|k| short(&mut out, of(k).1));

    let mut area = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for (_, x, y) in recs.iter().filter(|r| r.0 == Low::Stitch) {
        area = [area[0].min(*x), area[1].min(*y), area[2].max(*x), area[3].max(*y)];
    }
    if area[0] > area[2] {
        area = [0; 4];
    }
    picture(&mut out, &recs, (6, 32), area, None, false);
    (0..MAX_COLORS).for_each(|k| picture(&mut out, &recs, (3, 22), area, Some(k), false));
    picture(&mut out, &recs, (8, 48), area, None, false);
    (0..MAX_COLORS).for_each(|k| picture(&mut out, &recs, (8, 48), area, Some(k), false));
    picture(&mut out, &recs, (15, 96), area, None, true);
    debug_assert_eq!(out.len(), STITCH_START);

    let (mut xx, mut yy) = (0, 0);
    for (kind, x, y) in recs {
        let (dx, dy) = ((x - xx) as i8 as u8, (yy - y) as i8 as u8);
        (xx, yy) = (x, y);
        match kind {
            Low::Stitch => out.extend([dx, dy]),
            Low::Jump => out.extend([0x80, 0x02, dx, dy]),
            Low::ColorChange | Low::Stop => out.extend([0x80, 0x01, dx, dy]),
            Low::Trim | Low::Slow | Low::Fast => {}
            Low::End => break,
        }
    }
    out.extend([0x80, 0x10]);
    Ok(out)
}

pub fn read(bytes: &[u8]) -> StitchDesign {
    let mut b = Bytes::new(bytes);
    let colors = b.u16le().unwrap_or(0);
    let mut threads = Vec::new();
    for i in 0..usize::from(colors) {
        let Some(index) = b.u16le() else { break };
        let index = usize::from(index) % SEW_THREADS.len();
        threads.push(table_thread(i, SEW_THREADS[index], "Janome"));
    }
    b.seek(STITCH_START);
    let mut p = Pattern::default();
    while let (Some(b0), Some(b1)) = (b.u8(), b.u8()) {
        if b0 != 0x80 {
            p.stitch(signed8(b0), -signed8(b1));
            continue;
        }
        let (Some(c0), Some(c1)) = (b.u8(), b.u8()) else { break };
        match b1 {
            c if c & 1 == 1 => p.here(Low::ColorChange),
            0x04 | 0x02 => p.jump(signed8(c0), -signed8(c1)),
            0x10 => p.stitch(signed8(c0), -signed8(c1)),
            _ => break,
        }
    }
    to_design(p.recs, threads)
}

#[cfg(test)]
mod tests {
    use emb_geom::Point;

    use super::*;

    /// A file made from the reader's rules (no SEW sample file is public).
    #[test]
    fn reads_a_built_file() {
        let mut f = vec![0u8; STITCH_START];
        f[0..2].copy_from_slice(&2u16.to_le_bytes());
        f[2..4].copy_from_slice(&10u16.to_le_bytes()); // Red
        f[4..6].copy_from_slice(&2u16.to_le_bytes()); // White
        f.extend([10, 0xfb]); // stitch +1.0 mm, +0.5 mm down (Y up in the file)
        f.extend([0x80, 0x02, 50, 0]); // jump +5 mm
        f.extend([0x80, 0x01, 0, 0]); // color change
        f.extend([0x80, 0x10, 0xf6, 0]); // stitch -1 mm
        f.extend([0x80, 0x98, 0, 0]); // unknown (even): the end
        let d = read(&f);
        let kinds: Vec<StitchKind> = d.records.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [
                StitchKind::Stitch,
                StitchKind::Jump,
                StitchKind::ColorChange,
                StitchKind::Stitch,
                StitchKind::End
            ]
        );
        assert_eq!(d.records[0].pos, Point::new(1.0, 0.5));
        assert_eq!(d.records[3].pos, Point::new(5.0, 0.5));
        assert_eq!(d.threads[0].name, "Red");
        assert_eq!(d.threads[1].name, "White");
    }

    #[test]
    fn a_written_file_reads_back() {
        let d = crate::common::tests::sample();
        let b = write(&d).unwrap();
        let short = |at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
        assert_eq!(short(0), 2);
        assert!(short(2) != short(4) && short(2) > 0 && short(6) == 0);
        let stitches = |s: &StitchDesign| -> Vec<Point> {
            (s.records.iter())
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
                .collect()
        };
        assert_eq!(short(0x32) + short(0x34), stitches(&d).len());
        // The pictures are where the description has them.
        let sizes = [
            (0x4a, 6, 32),
            (0x10c, 3, 22),
            (0x43c, 8, 48),
            (0x5be, 8, 48),
            (0x17d6, 15, 96),
        ];
        for (at, row, rows) in sizes {
            assert_eq!((b[at], b[at + 1]), (row, rows), "{at:x}");
            let dots = &b[at + 2..at + 2 + usize::from(row) * usize::from(rows)];
            assert!(dots.iter().any(|d| *d != 0), "{at:x}");
        }
        // The picture of a color that is not there is empty.
        assert!(b[0x5be + 2 * 386 + 2..0x5be + 3 * 386].iter().all(|d| *d == 0));
        let back = read(&b);
        assert_eq!(stitches(&back), stitches(&d));
        assert_eq!(back.threads.len(), 2);
        assert_eq!(b[b.len() - 2..], [0x80, 0x10]);
    }

    #[test]
    fn a_file_has_room_for_12_colors() {
        let mut d = crate::common::tests::sample();
        let end = d.records.pop().unwrap();
        for _ in 0..10 {
            d.records.push(emb_model::StitchRecord::new(end.pos, StitchKind::Stop));
            d.records
                .push(emb_model::StitchRecord::new(end.pos, StitchKind::Stitch));
        }
        assert_eq!(read(&write(&d).unwrap()).threads.len(), 12);
        d.records
            .push(emb_model::StitchRecord::new(end.pos, StitchKind::ColorChange));
        assert_eq!(write(&d), Err(SewError::TooManyColors(13)));
    }
}
