//! A picture file with no data about the user (P29, ADR 0307). A photo has
//! the place, the time and the camera in it (EXIF, XMP, IPTC, comments), and
//! a design file goes to customers.
//!
//! JPEG and PNG lose these parts and keep the bytes of the picture itself.
//! The other kinds become a PNG with the same pixels. The turn of a photo
//! stays: it is the only value that the new EXIF part has.
//!
//! From the public descriptions of JPEG (ITU T.81), PNG and EXIF; no code is
//! ported.

use image::ImageDecoder;
use image::metadata::Orientation;

const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The parts of a PNG file that make the picture.
const PNG_KEEP: [&[u8; 4]; 13] = [
    b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"pHYs", b"bKGD", b"cICP",
];

/// The picture file `data` with no data about the user, the camera or the
/// place. `max_bytes`: the memory for a picture that must be decoded.
pub fn without_metadata(data: &[u8], max_bytes: u64) -> Result<Vec<u8>, String> {
    let turn = (crate::reader(data)?.into_decoder().ok())
        .and_then(|mut d| d.orientation().ok())
        .unwrap_or(Orientation::NoTransforms);
    let made = if data.starts_with(&[0xff, 0xd8]) {
        jpeg(data, turn)
    } else if data.starts_with(PNG_START) {
        png(data, turn)
    } else if data.starts_with(b"BM") {
        // The format has no place for such data.
        Some(data.to_vec())
    } else {
        None
    };
    if let Some(out) = made {
        return Ok(out);
    }
    let (mut img, turn) = crate::decode_raw(data, max_bytes)?;
    img.apply_orientation(turn);
    let mut out = std::io::Cursor::new(Vec::new());
    if img.write_to(&mut out, image::ImageFormat::Png).is_err() {
        // (PNG has no such pixels.)
        out = std::io::Cursor::new(Vec::new());
        (image::DynamicImage::ImageRgba8(img.into_rgba8()))
            .write_to(&mut out, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
    }
    Ok(out.into_inner())
}

/// EXIF data with the turn only.
fn exif(turn: Orientation) -> Vec<u8> {
    let mut out = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    out.extend([turn.to_exif(), 0, 0, 0]);
    out.extend([0; 4]);
    out
}

/// `None`: the file is not as the format says.
fn jpeg(data: &[u8], turn: Orientation) -> Option<Vec<u8>> {
    let mut out = vec![0xff, 0xd8];
    if turn != Orientation::NoTransforms {
        let exif = exif(turn);
        out.extend([0xff, 0xe1]);
        out.extend((exif.len() as u16 + 8).to_be_bytes());
        out.extend(b"Exif\0\0");
        out.extend(exif);
    }
    let mut i = 2;
    loop {
        if *data.get(i)? != 0xff {
            return None;
        }
        // (More 0xff bytes can be before a marker.)
        while *data.get(i + 1)? == 0xff {
            i += 1;
        }
        let kind = data[i + 1];
        if kind == 0xd9 {
            out.extend([0xff, 0xd9]);
            // What is after the end is no part of the picture.
            return Some(out);
        }
        let len = usize::from(u16::from_be_bytes([*data.get(i + 2)?, *data.get(i + 3)?]));
        let part = data.get(i..i + 2 + len).filter(|_| len >= 2)?;
        let body = &part[4.min(part.len())..];
        let keep = match kind {
            0xe0 => body.starts_with(b"JFIF\0"),
            0xe2 => body.starts_with(b"ICC_PROFILE\0"),
            0xee => body.starts_with(b"Adobe"),
            0xe1..=0xef | 0xfe => false,
            _ => true,
        };
        if keep {
            out.extend(part);
        }
        i += 2 + len;
        if kind == 0xda {
            // The pixels: up to the next marker that is not in them.
            let from = i;
            while !(*data.get(i)? == 0xff && !matches!(*data.get(i + 1)?, 0 | 0xd0..=0xd7 | 0xff)) {
                i += 1;
            }
            out.extend(&data[from..i]);
        }
    }
}

fn png(data: &[u8], turn: Orientation) -> Option<Vec<u8>> {
    let mut out = PNG_START.to_vec();
    let mut i = PNG_START.len();
    loop {
        let len = u32::from_be_bytes(data.get(i..i + 4)?.try_into().ok()?) as usize;
        let end = i.checked_add(12)?.checked_add(len)?;
        let part = data.get(i..end)?;
        let kind = &part[4..8];
        if PNG_KEEP.iter().any(|k| k.as_slice() == kind) {
            out.extend(part);
        }
        if kind == b"IHDR" && turn != Orientation::NoTransforms {
            let mut body = b"eXIf".to_vec();
            body.extend(exif(turn));
            out.extend((body.len() as u32 - 4).to_be_bytes());
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
        if kind == b"IEND" {
            return Some(out);
        }
        i = end;
    }
}

/// The CRC-32 of a part of a PNG file.
fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |c, b| {
        (0..8).fold(c ^ u32::from(*b), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use image::ImageEncoder;

    use super::*;
    use crate::{DECODE_BYTES, decode, encode_png, picture_size};

    const SECRET: &[u8] = b"52.5200 N 13.4050 E";

    /// EXIF data with a turn and a text.
    fn exif_with_place(turn: u8) -> Vec<u8> {
        let mut out = b"II*\0\x08\0\0\0\x02\0\x0e\x01\x02\0\x13\0\0\0\x26\0\0\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        out.extend([turn, 0, 0, 0, 0, 0, 0, 0]);
        out.extend(SECRET);
        out
    }

    fn photo() -> image::RgbImage {
        image::RgbImage::from_fn(40, 24, |x, y| {
            image::Rgb([(x * 6) as u8, (y * 9) as u8, ((x * y) % 251) as u8])
        })
    }

    fn has(data: &[u8], what: &[u8]) -> bool {
        data.windows(what.len()).any(|w| w == what)
    }

    /// The same picture, upright too, and no place in it.
    fn check(file: &[u8], name: &str) -> Vec<u8> {
        assert!(has(file, SECRET), "{name}");
        let out = without_metadata(file, DECODE_BYTES).unwrap();
        assert!(!has(&out, SECRET), "{name}");
        assert_eq!(picture_size(&out), picture_size(file), "{name}");
        assert_eq!(decode(&out).unwrap(), decode(file).unwrap(), "{name}");
        assert_eq!(without_metadata(&out, DECODE_BYTES).unwrap(), out, "{name}: again");
        out
    }

    #[test]
    fn a_photo_loses_the_place_and_keeps_its_pixels_and_its_turn() {
        for turn in 1..=8 {
            let mut file = Vec::new();
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 90);
            enc.set_exif_metadata(exif_with_place(turn)).unwrap();
            enc.encode_image(&photo()).unwrap();
            // A comment, XMP data, and what a phone puts after the end.
            let mut with = file[..2].to_vec();
            for kind in [0xfeu8, 0xe1, 0xed, 0xe2] {
                with.extend([0xff, kind, 0, SECRET.len() as u8 + 2]);
                with.extend(SECRET);
            }
            with.extend(&file[2..]);
            with.extend(SECRET);
            let out = check(&with, &format!("jpeg {turn}"));
            assert_eq!(picture_size(&out).unwrap(), if turn > 4 { (24, 40) } else { (40, 24) });

            let mut file = Vec::new();
            let mut enc = image::codecs::png::PngEncoder::new(&mut file);
            enc.set_exif_metadata(exif_with_place(turn)).unwrap();
            enc.write_image(&photo(), 40, 24, image::ExtendedColorType::Rgb8)
                .unwrap();
            check(&file, &format!("png {turn}"));
        }
    }

    #[test]
    fn a_picture_with_no_metadata_stays_as_it_is() {
        let png = encode_png(&image::DynamicImage::ImageRgb8(photo()).into_rgba8()).unwrap();
        assert_eq!(without_metadata(&png, DECODE_BYTES).unwrap(), png);
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&photo())
            .unwrap();
        assert_eq!(without_metadata(&jpeg, DECODE_BYTES).unwrap(), jpeg);
        // The other kinds become PNG with the same pixels.
        for format in [
            image::ImageFormat::Tiff,
            image::ImageFormat::Gif,
            image::ImageFormat::Bmp,
        ] {
            let mut file = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgb8(photo())
                .write_to(&mut file, format)
                .unwrap();
            let file = file.into_inner();
            let out = without_metadata(&file, DECODE_BYTES).unwrap();
            assert_eq!(out.starts_with(PNG_START), format != image::ImageFormat::Bmp);
            assert_eq!(decode(&out).unwrap(), decode(&file).unwrap());
        }
    }

    /// A file that is cut off or wrong gives an error or a picture, and no
    /// panic.
    #[test]
    fn a_damaged_picture_does_no_harm() {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&photo())
            .unwrap();
        let png = encode_png(&image::DynamicImage::ImageRgb8(photo()).into_rgba8()).unwrap();
        for file in [jpeg, png] {
            for k in 0..file.len() {
                let _ = without_metadata(&file[..k], DECODE_BYTES);
                let mut bad = file.clone();
                bad[k] ^= 0xff;
                let _ = without_metadata(&bad, DECODE_BYTES);
            }
        }
        assert!(without_metadata(b"no picture", DECODE_BYTES).is_err());
    }
}
