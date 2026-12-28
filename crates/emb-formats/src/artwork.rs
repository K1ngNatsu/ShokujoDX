//! Vector artwork import: one entry for each file type (SVG and SVGZ, PDF,
//! AI, EPS and PostScript, EMF, WMF, DXF, PLT and CGM). Each reader gives the same result as the SVG
//! import: fills and running lines, or vector objects (ADR 0024, 0027,
//! 0138, 0361). A CDR file gives a message: the format has no public description.

use crate::svg::{SvgError, SvgImport};
use emb_geom::text;

/// The file extensions of vector artwork that the app can import.
pub const ARTWORK_EXTENSIONS: [&str; 14] = [
    "svg", "svgz", "pdf", "ai", "eps", "ps", "emf", "wmf", "dxf", "plt", "hpgl", "hpg", "cgm", "cdr",
];

/// The most bytes of an artwork file, also after it is unpacked: a small
/// packed file can become a very large one.
const MAX_BYTES: usize = 256 << 20;

/// The SVG text of a packed SVG file (SVGZ), or the data as they are.
fn unpacked(data: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, SvgError> {
    use std::io::Read;
    if !data.starts_with(&[0x1f, 0x8b]) {
        return Ok(data.into());
    }
    let mut out = Vec::new();
    let mut from = flate2::read::MultiGzDecoder::new(data).take(MAX_BYTES as u64 + 1);
    from.read_to_end(&mut out)
        .map_err(|e| SvgError::Parse(text::fill("the packed file is damaged: {}", &[&e])))?;
    if out.len() > MAX_BYTES {
        return Err(SvgError::Parse(text::tr("the file is too large").into()));
    }
    Ok(out.into())
}

/// Imports artwork of type `ext` (a file extension, any case): as vector
/// objects (`vectors`), else as fills and running lines.
pub fn import_artwork(ext: &str, data: &[u8], vectors: bool) -> Result<SvgImport, SvgError> {
    if data.len() > MAX_BYTES {
        return Err(SvgError::Parse(text::tr("the file is too large").into()));
    }
    let ext = ext.to_ascii_lowercase();
    // (A packed file can have the name of a plain one.)
    let svg = matches!(ext.as_str(), "svg" | "svgz");
    let data = &*if svg { unpacked(data)? } else { data.into() };
    let read = match ext.as_str() {
        "svg" | "svgz" if vectors => crate::svg::import_svg_vectors(data),
        "svg" | "svgz" => crate::svg::import_svg(data),
        "dxf" => crate::dxf::import_dxf(data, vectors),
        "plt" | "hpgl" | "hpg" => crate::hpgl::import_hpgl(data, vectors),
        "cgm" => crate::cgm::import_cgm(data, vectors),
        // An AI file is PDF inside, or PostScript (the old kind).
        "pdf" | "ai" | "eps" | "epsf" | "epsi" | "ps" if crate::eps::is_postscript(data) => {
            crate::eps::import_eps(data, vectors)
        }
        "pdf" | "ai" => crate::pdf::import_pdf(data, vectors),
        "eps" | "epsf" | "epsi" | "ps" if data.starts_with(b"%PDF") => crate::pdf::import_pdf(data, vectors),
        "eps" | "epsf" | "epsi" | "ps" => crate::eps::import_eps(data, vectors),
        "cdr" => Err(SvgError::Parse(
            text::tr(
                "CDR files have no public description, so the program cannot read them. In the program that made the file, save it as SVG, PDF or EPS.",
            )
            .into(),
        )),
        "emf" => crate::emf::import_emf(data, vectors),
        "wmf" => crate::wmf::import_wmf(data, vectors),
        other => Err(SvgError::Parse(text::fill("cannot import .{} artwork", &[&other]))),
    };
    // Shapes that a project cannot keep (farther than 1 km) are left out.
    read.map(crate::svg::drop_far)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packed_svg_is_the_svg_and_a_bomb_is_an_error() {
        use std::io::Write;
        let pack = |parts: &mut dyn FnMut(&mut dyn Write)| {
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            parts(&mut z);
            z.finish().unwrap()
        };
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect width="5" height="4" fill="#f00"/></svg>"##;
        let z = pack(&mut |w| w.write_all(svg).unwrap());
        for ext in ["svgz", "svg"] {
            let b = import_artwork(ext, &z, true).unwrap().bbox().unwrap();
            assert!((b.width() - 5.0).abs() < 1e-5 && (b.height() - 4.0).abs() < 1e-5);
        }
        assert!(import_artwork("svgz", &z[..z.len() / 2], true).is_err());
        // 300 MB of spaces in a small file.
        let bomb = pack(&mut |w| {
            let block = vec![b' '; 1 << 20];
            for _ in 0..300 {
                w.write_all(&block).unwrap();
            }
        });
        assert!(bomb.len() < 4 << 20);
        let e = import_artwork("svgz", &bomb, true).unwrap_err().to_string();
        assert!(e.contains("too large"), "{e}");
    }

    #[test]
    fn each_type_goes_to_its_reader() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect width="5" height="5" fill="#f00"/></svg>"##;
        assert_eq!(import_artwork("SVG", svg, false).unwrap().objects.len(), 1);
        assert!(matches!(
            import_artwork("svg", svg, true).unwrap().objects[0].kind,
            emb_model::ObjectKind::Vector { .. }
        ));
        let pdf = crate::pdf::tests::pdf("0 0 10 10 re f");
        assert_eq!(import_artwork("ai", &pdf, false).unwrap().objects.len(), 1);
        assert!(import_artwork("xyz", b"%!PS", false).is_err());
        // PostScript in an AI or EPS file, and PDF in an EPS file.
        let ps = b"%!PS-Adobe-3.0 EPSF-3.0
%%BoundingBox: 0 0 10 10
0 0 10 10 rectfill";
        assert_eq!(import_artwork("ai", ps, false).unwrap().objects.len(), 1);
        assert_eq!(import_artwork("EPS", ps, false).unwrap().objects.len(), 1);
        assert_eq!(import_artwork("eps", &pdf, false).unwrap().objects.len(), 1);
        let cdr = import_artwork("cdr", b"RIFF", false).unwrap_err().to_string();
        assert!(cdr.contains("SVG, PDF or EPS"), "{cdr}");
    }
}
