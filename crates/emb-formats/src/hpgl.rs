//! PLT artwork: files of plotters and cutters in HPGL and HPGL/2 (P34
//! Milestone 1, ADR 0361), from the public description of the language.
//!
//! The reader runs the commands that draw: the pen (PU, PD, PA, PR, SP, and
//! the packed form PE), arcs and circles (AA, AR, CI), Bézier curves (BZ,
//! BR), rectangles and wedges (EA, ER, RA, RR, EW, WG), polygons (PM, FP,
//! EP), and the scale (IP, IR, SC, RO). Colors come from the pen number or
//! from PC, widths from PW. Labels are not imported (warning). Codes of the
//! printer round the drawing are left out.
//!
//! One unit of a plotter is 0.025 mm, so the file has a real size. The y axis
//! goes up; the result has y down.

use emb_geom::{Path, Point, math, text};
use emb_model::Rgb;

use crate::drawing::{Drawing, HAIRLINE_MM, arc_to, chain, ellipse};
use crate::svg::{SvgError, SvgImport};

/// mm of one plotter unit.
const UNIT_MM: f64 = 0.025;
/// The most pens with a color of their own.
const MAX_PENS: usize = 256;

/// The standard colors of the pens 0 to 7: white, black and six colors.
const PENS: [Rgb; 8] = [
    Rgb(255, 255, 255),
    Rgb(0, 0, 0),
    Rgb(255, 0, 0),
    Rgb(0, 255, 0),
    Rgb(255, 255, 0),
    Rgb(0, 0, 255),
    Rgb(255, 0, 255),
    Rgb(0, 255, 255),
];

/// `true` if the start of `data` looks like HPGL: the first command is one
/// of the language (after the codes of a printer).
pub fn is_hpgl(data: &[u8]) -> bool {
    let mut s = Scan::new(&data[..data.len().min(4096)]);
    const FIRST: [&[u8; 2]; 20] = [
        b"IN", b"DF", b"SP", b"PU", b"PD", b"PA", b"PR", b"IP", b"SC", b"BP", b"PS", b"NP", b"PE", b"VS", b"CO", b"RO",
        b"PG", b"LT", b"TR", b"PW",
    ];
    s.command().is_some_and(|c| FIRST.contains(&&c))
}

/// Goes over the commands of a file.
struct Scan<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Scan<'a> {
    fn new(data: &'a [u8]) -> Scan<'a> {
        Scan { data, at: 0 }
    }

    /// The two letters of the next command, in capitals. The codes of the
    /// printer between commands are left out.
    fn command(&mut self) -> Option<[u8; 2]> {
        loop {
            let c = *self.data.get(self.at)?;
            if c == 0x1b {
                self.escape();
                continue;
            }
            if c == b'@' {
                // Lines for the printer: `@PJL …`.
                while self.data.get(self.at).is_some_and(|c| *c != b'\n') {
                    self.at += 1;
                }
                continue;
            }
            if c.is_ascii_alphabetic()
                && let Some(d) = self.data.get(self.at + 1).filter(|d| d.is_ascii_alphabetic())
            {
                self.at += 2;
                return Some([c.to_ascii_uppercase(), d.to_ascii_uppercase()]);
            }
            self.at += 1;
        }
    }

    /// Goes over an escape sequence.
    fn escape(&mut self) {
        self.at += 1;
        match self.data.get(self.at) {
            // `ESC . x`: a setting of the port, with numbers up to a colon.
            Some(b'.') => {
                self.at += 2;
                while (self.data.get(self.at)).is_some_and(|c| c.is_ascii_digit() || b";: ".contains(c)) {
                    self.at += 1;
                }
            }
            // `ESC % 0 B`, `ESC & l 1 O`: up to a capital letter.
            Some(b'%' | b'&' | b'*' | b'(' | b')') => {
                while self
                    .data
                    .get(self.at)
                    .is_some_and(|c| !c.is_ascii_uppercase() && *c != 0x1b)
                {
                    self.at += 1;
                }
                if self.data.get(self.at) != Some(&0x1b) {
                    self.at += 1;
                }
            }
            _ => self.at += 1,
        }
    }

    /// The numbers after a command.
    fn numbers(&mut self) -> Vec<f64> {
        let mut out = Vec::new();
        loop {
            while self
                .data
                .get(self.at)
                .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
            {
                self.at += 1;
            }
            let start = self.at;
            while let Some(c) = self.data.get(self.at) {
                let sign = matches!(c, b'-' | b'+') && self.at == start;
                if !(c.is_ascii_digit() || *c == b'.' || sign) {
                    break;
                }
                self.at += 1;
            }
            if self.at == start {
                return out;
            }
            let v = std::str::from_utf8(&self.data[start..self.at])
                .ok()
                .and_then(|s| s.parse().ok());
            out.push(v.unwrap_or(0.0));
        }
    }

    /// The text of a label, up to `end`.
    fn label(&mut self, end: u8) {
        while self.data.get(self.at).is_some_and(|c| *c != end) {
            self.at += 1;
        }
        self.at += 1;
    }
}

/// The user units of SC: the window and how it goes on the two points of IP.
#[derive(Clone, Copy)]
struct Scale {
    x: (f64, f64),
    y: (f64, f64),
    kind: u8,
}

struct Plotter {
    drawing: Drawing,
    /// The pen, in plotter units.
    pen: Point,
    down: bool,
    relative: bool,
    number: usize,
    colors: Vec<Rgb>,
    width_mm: f64,
    ip: (Point, Point),
    scale: Option<Scale>,
    turn: i32,
    range: (f64, f64),
    /// The lines of the pen that is down, with their color and width.
    path: Path,
    lines: Vec<Path>,
    look: (Rgb, f64),
    /// The polygon buffer, and `true` while PM fills it.
    polygon: Vec<Path>,
    in_polygon: bool,
}

impl Plotter {
    /// One user unit in plotter units, and where the user zero is.
    fn units(&self) -> (Point, Point) {
        let Some(s) = self.scale else {
            return (Point::new(1.0, 1.0), Point::ZERO);
        };
        let (p1, p2) = self.ip;
        if s.kind == 2 {
            // The factors themselves.
            return (Point::new(s.x.1, s.y.1), p1 - Point::new(s.x.0 * s.x.1, s.y.0 * s.y.1));
        }
        let k = |a: f64, b: f64, (lo, hi): (f64, f64)| if hi != lo { (b - a) / (hi - lo) } else { 1.0 };
        let mut u = Point::new(k(p1.x, p2.x, s.x), k(p1.y, p2.y, s.y));
        let mut zero = p1;
        if s.kind == 1 {
            // The same scale in x and y, in the middle.
            let m = u.x.abs().min(u.y.abs());
            let small = Point::new(m.copysign(u.x), m.copysign(u.y));
            let full = p2 - p1;
            let used = Point::new(small.x * (s.x.1 - s.x.0), small.y * (s.y.1 - s.y.0));
            zero = p1 + (full - used) * 0.5;
            u = small;
        }
        (u, zero - Point::new(s.x.0 * u.x, s.y.0 * u.y))
    }

    fn at(&self, x: f64, y: f64) -> Point {
        let (u, zero) = self.units();
        zero + Point::new(x * u.x, y * u.y)
    }

    fn by(&self, x: f64, y: f64) -> Point {
        let (u, _) = self.units();
        Point::new(x * u.x, y * u.y)
    }

    /// A point of the command: from zero, or from the pen.
    fn to(&self, x: f64, y: f64) -> Point {
        if self.relative {
            self.pen + self.by(x, y)
        } else {
            self.at(x, y)
        }
    }

    /// The half axes of a circle of `r` user units.
    fn radius(&self, r: f64) -> (Point, Point) {
        let (u, _) = self.units();
        (Point::new(r * u.x.abs(), 0.0), Point::new(0.0, r * u.y.abs()))
    }

    /// Plotter units to mm, with y down.
    fn mm(&self, path: &Path) -> Path {
        let t =
            emb_geom::Transform::rotate_deg(f64::from(self.turn)).then(emb_geom::Transform::scale(UNIT_MM, -UNIT_MM));
        path.transformed(&t)
    }

    fn color(&self) -> Rgb {
        self.colors.get(self.number).copied().unwrap_or(Rgb(0, 0, 0))
    }

    /// The path of the pen ends here.
    fn end_path(&mut self) {
        let p = std::mem::take(&mut self.path);
        if p.cmds.len() < 2 {
            return;
        }
        if self.in_polygon {
            self.polygon.push(p);
        } else {
            let p = self.mm(&p);
            self.lines.push(p);
        }
    }

    /// Gives the lines of one pen to the drawing. Lines that meet join.
    fn flush(&mut self) {
        if !self.in_polygon {
            self.end_path();
        }
        let (color, width) = self.look;
        for p in chain(std::mem::take(&mut self.lines)) {
            self.drawing.add(vec![p], None, Some((color, width)), None);
        }
        self.look = (self.color(), self.width_mm);
    }

    fn move_to(&mut self, p: Point) {
        if self.down {
            if self.path.is_empty() {
                self.path = Path::new().move_to(self.pen);
            }
            if p != self.pen {
                self.path = std::mem::take(&mut self.path).line_to(p);
            }
        } else {
            self.end_path();
        }
        self.pen = p;
    }

    fn moves(&mut self, v: &[f64]) {
        for c in v.as_chunks::<2>().0 {
            let p = self.to(c[0], c[1]);
            self.move_to(p);
        }
    }

    /// An arc round `center` over `deg` degrees from the pen.
    fn arc(&mut self, center: Point, deg: f64) {
        let d = self.pen - center;
        let r = d.length();
        if r < 1e-9 || !deg.is_finite() {
            return;
        }
        let a0 = math::atan2(d.y, d.x);
        let sweep = math::to_radians(deg.clamp(-360.0, 360.0));
        let (u, v) = (Point::new(r, 0.0), Point::new(0.0, r));
        let end = center + u * math::cos(a0 + sweep) + v * math::sin(a0 + sweep);
        if self.down {
            let path = std::mem::take(&mut self.path);
            self.path = arc_to(path, center, u, v, a0, sweep);
        }
        self.pen = end;
    }

    /// A shape of its own: an edge, or a filled one.
    fn shape(&mut self, p: Path, filled: bool) {
        let p = self.mm(&p);
        let color = self.color();
        if filled {
            self.flush();
            self.drawing.add(vec![p], Some(color), None, None);
        } else {
            self.lines.push(p);
        }
    }

    fn wedge(&self, v: &[f64]) -> Option<Path> {
        let &[r, start, sweep, ..] = v else { return None };
        let (a, b) = self.radius(r);
        let sweep = sweep.clamp(-360.0, 360.0);
        if sweep.abs() >= 360.0 {
            return Some(ellipse(self.pen, a, b));
        }
        let p = Path::new().move_to(self.pen);
        Some(arc_to(p, self.pen, a, b, math::to_radians(start), math::to_radians(sweep)).close())
    }

    fn curves(&mut self, v: &[f64], relative: bool) {
        for c in v.as_chunks::<6>().0 {
            let from = self.pen;
            let q = |x: f64, y: f64| if relative { from + self.by(x, y) } else { self.at(x, y) };
            let (a, b, p) = (q(c[0], c[1]), q(c[2], c[3]), q(c[4], c[5]));
            if self.down {
                if self.path.is_empty() {
                    self.path = Path::new().move_to(self.pen);
                }
                self.path = std::mem::take(&mut self.path).cubic_to(a, b, p);
            }
            self.pen = p;
        }
    }

    /// PE: moves with packed numbers (HPGL/2).
    fn packed(&mut self, s: &mut Scan) {
        let (mut frac, mut base, mut absolute) = (0i32, 64u32, false);
        let mut up = false;
        let mut first: Option<f64> = None;
        // The bits of 8-bit data go from 63, of 7-bit data from 63 to 126.
        let number = |s: &mut Scan, base: u32| -> Option<f64> {
            let (mut v, mut shift) = (0u64, 0u32);
            loop {
                let c = u32::from(*s.data.get(s.at)?);
                if c == u32::from(b';') {
                    return None;
                }
                s.at += 1;
                if c < 63 || c == 127 {
                    continue;
                }
                let c = if base == 32 { c & 0x7f } else { c };
                let (digit, last) = match base {
                    32 if c >= 95 => (c - 95, true),
                    32 => (c - 63, false),
                    _ if c >= 191 => (c - 191, true),
                    _ => (c - 63, false),
                };
                if shift < 60 {
                    v |= u64::from(digit.min(base - 1)) << shift;
                }
                shift += base.trailing_zeros();
                if last {
                    let n = (v >> 1) as f64;
                    return Some(if v & 1 == 1 { -n } else { n });
                }
            }
        };
        while let Some(&c) = s.data.get(s.at) {
            match c {
                b';' => {
                    s.at += 1;
                    break;
                }
                b'7' => (base, s.at) = (32, s.at + 1),
                b'<' => (up, s.at) = (true, s.at + 1),
                b'=' => (absolute, s.at) = (true, s.at + 1),
                b':' => {
                    s.at += 1;
                    if let Some(n) = number(s, base) {
                        self.select(n);
                    }
                }
                b'>' => {
                    s.at += 1;
                    if let Some(n) = number(s, base) {
                        frac = (n as i32).clamp(-30, 30);
                    }
                }
                63..=255 => {
                    let Some(n) = number(s, base) else { continue };
                    let n = n * math::pow(2.0, -f64::from(frac));
                    let Some(x) = first.take() else {
                        first = Some(n);
                        continue;
                    };
                    let p = if absolute {
                        self.at(x, n)
                    } else {
                        self.pen + self.by(x, n)
                    };
                    self.down = !up;
                    self.move_to(p);
                    self.down = true;
                    (up, absolute) = (false, false);
                }
                _ => s.at += 1,
            }
        }
    }

    fn select(&mut self, n: f64) {
        self.flush();
        self.number = (n.max(0.0) as usize).min(MAX_PENS);
        self.look = (self.color(), self.width_mm);
    }
}

/// Reads the artwork of a PLT (HPGL) file. `vectors`: one vector object for
/// each path, else fills and running lines (as the SVG import).
pub fn import_hpgl(data: &[u8], vectors: bool) -> Result<SvgImport, SvgError> {
    if !is_hpgl(data) {
        return Err(SvgError::Parse(
            text::tr("not a PLT file with HPGL commands (some printers write other data in a PLT file)").into(),
        ));
    }
    let start = (Point::ZERO, Point::new(10_000.0, 10_000.0));
    let mut p = Plotter {
        drawing: Drawing::new(vectors),
        pen: Point::ZERO,
        down: false,
        relative: false,
        number: 1,
        colors: PENS.to_vec(),
        width_mm: HAIRLINE_MM,
        ip: start,
        scale: None,
        turn: 0,
        range: (0.0, 255.0),
        path: Path::new(),
        lines: Vec::new(),
        look: (PENS[1], HAIRLINE_MM),
        polygon: Vec::new(),
        in_polygon: false,
    };
    let mut s = Scan::new(data);
    let mut end_of_label = 3u8;
    let mut labels = 0usize;
    while let Some(c) = s.command() {
        if p.drawing.is_full() {
            break;
        }
        match &c {
            b"PE" => {
                p.packed(&mut s);
                continue;
            }
            b"LB" => {
                labels += 1;
                s.label(end_of_label);
                continue;
            }
            b"DT" => {
                if let Some(&t) = s.data.get(s.at).filter(|t| **t != b';') {
                    end_of_label = t;
                    s.at += 1;
                }
                continue;
            }
            b"CO" => {
                // A comment between quotes.
                while s.data.get(s.at).is_some_and(|c| *c != b';' && *c != b'"') {
                    s.at += 1;
                }
                if s.data.get(s.at) == Some(&b'"') {
                    s.at += 1;
                    s.label(b'"');
                }
                continue;
            }
            _ => {}
        }
        let v = s.numbers();
        match &c {
            b"IN" | b"DF" => {
                p.flush();
                (p.scale, p.relative, p.turn) = (None, false, 0);
                if &c == b"IN" {
                    (p.down, p.pen, p.ip) = (false, Point::ZERO, start);
                }
            }
            b"SP" => p.select(v.first().copied().unwrap_or(0.0)),
            b"PU" | b"PD" => {
                p.down = &c == b"PD";
                if !p.down {
                    p.end_path();
                }
                p.moves(&v);
            }
            b"PA" | b"PR" => {
                p.relative = &c == b"PR";
                p.moves(&v);
            }
            b"AA" | b"AR" if v.len() >= 3 => {
                let center = if &c == b"AR" {
                    p.pen + p.by(v[0], v[1])
                } else {
                    p.at(v[0], v[1])
                };
                p.arc(center, v[2]);
            }
            b"CI" if !v.is_empty() => {
                let (a, b) = p.radius(v[0]);
                let round = ellipse(p.pen, a, b);
                if p.in_polygon {
                    p.end_path();
                    p.polygon.push(round);
                } else {
                    p.shape(round, false);
                }
            }
            b"BZ" | b"BR" => p.curves(&v, &c == b"BR"),
            b"EA" | b"ER" | b"RA" | b"RR" if v.len() >= 2 => {
                let q = if c[1] == b'R' {
                    p.pen + p.by(v[0], v[1])
                } else {
                    p.at(v[0], v[1])
                };
                let a = p.pen;
                let r = Path::polygon(&[a, Point::new(q.x, a.y), q, Point::new(a.x, q.y)]);
                p.shape(r, c[0] == b'R');
            }
            b"EW" | b"WG" => {
                if let Some(w) = p.wedge(&v) {
                    p.shape(w, &c == b"WG");
                }
            }
            b"PM" => match v.first().copied().unwrap_or(0.0) as i64 {
                0 => {
                    p.end_path();
                    p.polygon.clear();
                    p.in_polygon = true;
                    p.path = Path::new().move_to(p.pen);
                }
                n if p.in_polygon => {
                    p.end_path();
                    if n == 2 {
                        p.in_polygon = false;
                    }
                }
                _ => {}
            },
            b"FP" => {
                let subs: Vec<Path> = p.polygon.iter().map(|x| p.mm(x).closed()).collect();
                p.flush();
                let color = p.color();
                p.drawing.add(subs, Some(color), None, None);
            }
            b"EP" => {
                let subs: Vec<Path> = p.polygon.iter().map(|x| p.mm(x).closed()).collect();
                p.lines.extend(subs);
            }
            b"IP" if v.len() >= 4 => p.ip = (Point::new(v[0], v[1]), Point::new(v[2], v[3])),
            b"IP" => p.ip = start,
            b"SC" => {
                p.scale = (v.len() >= 4).then(|| Scale {
                    x: (v[0], v[1]),
                    y: (v[2], v[3]),
                    kind: v.get(4).copied().unwrap_or(0.0).clamp(0.0, 2.0) as u8,
                });
            }
            b"RO" => {
                p.flush();
                p.turn = (v.first().copied().unwrap_or(0.0) as i32).rem_euclid(360);
            }
            b"NP" => {
                let n = (v.first().copied().unwrap_or(8.0).max(0.0) as usize).min(MAX_PENS);
                p.colors.resize(n.max(p.colors.len()), Rgb(0, 0, 0));
            }
            b"CR" => {
                if let &[lo, hi, ..] = v.as_slice()
                    && hi != lo
                {
                    p.range = (lo, hi);
                }
            }
            b"PC" => {
                if let &[n, r, g, b, ..] = v.as_slice() {
                    let (lo, hi) = p.range;
                    let ch = |x: f64| ((x - lo) / (hi - lo) * 255.0).round().clamp(0.0, 255.0) as u8;
                    let n = n.max(0.0) as usize;
                    if n < MAX_PENS {
                        p.flush();
                        if n >= p.colors.len() {
                            p.colors.resize(n + 1, Rgb(0, 0, 0));
                        }
                        p.colors[n] = Rgb(ch(r), ch(g), ch(b));
                        p.look = (p.color(), p.width_mm);
                    }
                }
            }
            b"PW" if v.get(1).is_none_or(|n| *n as usize == p.number) => {
                p.flush();
                p.width_mm = v.first().copied().filter(|w| *w > 0.0).unwrap_or(HAIRLINE_MM);
                p.look = (p.color(), p.width_mm);
            }
            _ => {}
        }
    }
    p.in_polygon = false;
    p.flush();
    let mut out = p.drawing.finish();
    if labels > 0 {
        out.warnings.push(text::fill(
            "{} text object(s) not imported. Convert text to outlines first.",
            &[&labels],
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use emb_model::ObjectKind;

    use super::*;

    fn shapes(s: &str) -> Vec<(Path, emb_model::VectorStyle)> {
        let r = import_hpgl(s.as_bytes(), true).unwrap();
        (r.objects.into_iter())
            .map(|o| match o.kind {
                ObjectKind::Vector { path, style } => (path, style),
                _ => panic!("not a vector"),
            })
            .collect()
    }

    fn size(p: &Path) -> (f64, f64) {
        let l = p.flatten(0.001);
        let b = emb_geom::BBox::from_points(l.iter().flat_map(|l| l.points.iter().copied())).unwrap();
        (b.width(), b.height())
    }

    #[test]
    fn lines_have_the_size_of_the_plotter() {
        // 40 units to 1 mm: a box of 50 × 25 mm, closed by its last line.
        let s = shapes("IN;SP1;PU0,0;PD2000,0,2000,1000,0,1000,0,0;PU;SP2;PA100,100;PD;PR400,0;PU;SP0;");
        assert_eq!(s.len(), 2);
        let (w, h) = size(&s[0].0);
        assert!((w - 50.0).abs() < 1e-9 && (h - 25.0).abs() < 1e-9);
        assert!(s[0].0.is_closed());
        assert_eq!(s[1].1.stroke, Some(Rgb(255, 0, 0)));
        assert!((size(&s[1].0).0 - 10.0).abs() < 1e-9);
        // y goes up in the file.
        assert!(s[0].0.control_bbox().unwrap().min.y < -24.9);
    }

    #[test]
    fn circles_arcs_curves_and_polygons() {
        let s = shapes(
            "\x1b%0BIN;PA4000,4000;CI400;PA8000,0;PD;AA7000,0,180;PU;PA0,0;PD;BR0,400,400,400,400,0;PU;\
             SP3;PA0,0;PM0;PD1000,0,1000,1000,0,1000,0,0;PM1;PU200,200;PD200,800,800,800,800,200,200,200;PM2;FP;\x1b%0A",
        );
        assert_eq!(s.len(), 4);
        let near =
            |a: (f64, f64), b: (f64, f64)| assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "{a:?}");
        near(size(&s[0].0), (20.0, 20.0));
        near(size(&s[1].0), (50.0, 25.0));
        near(size(&s[2].0), (10.0, 7.5));
        // The polygon: green, with its hole.
        assert_eq!(s[3].1.fill, Some(Rgb(0, 255, 0)));
        assert_eq!(s[3].0.subpaths().len(), 2);
    }

    #[test]
    fn user_units_and_packed_moves() {
        // 0 to 100 user units on 4000 plotter units: 1 user unit is 1 mm.
        let s = shapes("IN;IP0,0,4000,4000;SC0,100,0,100;PU10,10;PD30,10;PU;");
        assert!((size(&s[0].0).0 - 20.0).abs() < 1e-9);
        // A window twice as wide as high, with one scale for both.
        let s = shapes("IN;IP0,0,4000,4000;SC0,100,0,50,1;PU0,0;PD100,50;PU;");
        let (w, h) = size(&s[0].0);
        assert!((w - 100.0).abs() < 1e-9 && (h - 50.0).abs() < 1e-9, "{w} {h}");
        // PE with base 64: a pen-up move to (100, 0), then by (400, 0) and
        // (0, -400), as our own packer writes them.
        let pack = |v: i64| -> Vec<u8> {
            let mut n = (v.unsigned_abs() << 1) | u64::from(v < 0);
            let mut out = Vec::new();
            while n >= 64 {
                out.push(63 + (n % 64) as u8);
                n /= 64;
            }
            out.push(191 + n as u8);
            out
        };
        let mut data = b"IN;SP1;PE<=".to_vec();
        for v in [100, 0, 400, 0, 0, -400] {
            data.extend(pack(v));
        }
        data.extend(b";PU;");
        let r = import_hpgl(&data, true).unwrap();
        let b = r.bbox().unwrap();
        assert!((b.min.x - 2.5).abs() < 1e-9 && (b.width() - 10.0).abs() < 1e-9 && (b.height() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn labels_are_a_warning_and_other_data_an_error() {
        let r = import_hpgl(b"IN;SP1;PU0,0;LBPD this is text\x03;PD400,0;PU;", true).unwrap();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.warnings.len(), 1);
        assert!(import_hpgl(b"\x89PNG\r\n", true).is_err());
        assert!(import_hpgl(b"", true).is_err());
    }
}
