//! Workspace: units, settings, grid and guide snap, rulers, guides, the
//! Measure and Zoom tools, the Options window and the property bar.
//! See `docs/design/p2-plan.md` (Milestone 2).

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use emb_geom::{BBox, Point, math};
use emb_model::{Guide, HoopSelection, MergeKey};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::canvas::CanvasView;
use crate::canvas_options::SnapAxes;
use crate::dock::FitScreen;
use crate::draw::Tool;
use crate::i18n::tr;
use crate::manipulate::{DragOp, ViewMap};

/// Width of the rulers, in screen points.
pub const RULER: f32 = 18.0;
/// A guide can be picked this far from its line, in screen points.
const GUIDE_HIT: f32 = 4.0;

/// The units of the program on this thread: the length fields
/// ([`Length::length`]), the texts of lengths and the printed sheets use
/// them.
pub use emb_geom::units::current as units;
/// Sets the units of the program on this thread (see [`units`]). The app
/// sets them from `Settings::units` at the start of each frame (ADR 0187).
pub use emb_geom::units::set_current as set_units;
/// The units of the program. They are in `emb_geom` so that the messages of
/// the engine crates and the printed sheets can use them (ADR 0187).
pub use emb_geom::units::{MM_PER_INCH, Units};

/// A length in a number field. `decimals` are the decimals of the field for
/// mm; inches get two more.
pub fn field_text(units: Units, mm: f64, decimals: std::ops::RangeInclusive<usize>) -> String {
    let more = units.more_decimals();
    let decimals = (decimals.start() + more)..=(decimals.end() + more);
    format!(
        "{} {}",
        egui::emath::format_with_decimals_in_range(units.of_mm(mm), decimals),
        units.suffix()
    )
}

/// An area in a number field. `decimals` are the decimals of the field for
/// mm²; square inches get three more (1 in² is 645 mm²).
pub fn area_field_text(units: Units, mm2: f64, decimals: std::ops::RangeInclusive<usize>) -> String {
    let (v, more, unit) = units.of_mm2(mm2);
    let decimals = (decimals.start() + more)..=(decimals.end() + more);
    format!("{} {unit}", egui::emath::format_with_decimals_in_range(v, decimals))
}

/// An area in mm² that the user types: a number in the square units of
/// `units`, or a number with its own unit (`2 mm²`, `0.5 in2`).
pub fn parse_area(text: &str, units: Units) -> Option<f64> {
    let t = text.trim();
    let (t, units) = [
        ("mm²", Units::Mm),
        ("mm2", Units::Mm),
        ("in²", Units::Inch),
        ("in2", Units::Inch),
    ]
    .into_iter()
    .find_map(|(sfx, u)| t.strip_suffix(sfx).map(|t| (t, u)))
    .unwrap_or((t, units));
    let n = parse_field(t, false)?;
    Some(units.to_mm(units.to_mm(n)))
}

/// A length of thread on a spool in m, in a number field: m, or yards when
/// the units are inches (thread in inch countries is sold in yards).
pub fn spool_text(units: Units, m: f64, decimals: std::ops::RangeInclusive<usize>) -> String {
    let (v, unit) = match units {
        Units::Mm => (m, "m"),
        Units::Inch => (m / emb_geom::units::M_PER_YARD, "yd"),
    };
    format!("{} {unit}", egui::emath::format_with_decimals_in_range(v, decimals))
}

/// A length of thread on a spool in m that the user types: a number in m
/// (in yards when the units are inches), or a number with its own unit
/// (`500 m`, `1100 yd`).
pub fn parse_spool(text: &str, units: Units) -> Option<f64> {
    let t = text.trim();
    let (t, yards) = [
        ("yards", true),
        ("yard", true),
        ("yds", true),
        ("yd", true),
        ("meters", false),
        ("metres", false),
        ("m", false),
    ]
    .into_iter()
    .find_map(|(sfx, yards)| t.strip_suffix(sfx).map(|t| (t, yards)))
    .unwrap_or((t, units == Units::Inch));
    let n = parse_field(t, false)?;
    Some(if yards { n * emb_geom::units::M_PER_YARD } else { n })
}

/// A number field or a slider of a length in mm (ADR 0187). The field shows
/// the value in the units of the program ([`units`]) and takes a typed value
/// in them or with a unit (`3 in`, `20 mm`, see [`parse_length`]). The range,
/// the speed and the decimals of the field stay in mm.
pub trait Length: Sized {
    /// The value is a length in mm.
    fn length(self) -> Self;
    /// The value is a length in mm with `decimals` decimals of mm, or two
    /// decimals more in inches. Use it in place of `.length()` with
    /// `.fixed_decimals(n)`: a slider rounds its value to its decimals in
    /// mm, so with whole mm a typed 1 in became 25 mm (the audit of
    /// 2026-12-08). Here the value keeps 0.01 mm in inches.
    fn length_decimals(self, decimals: usize) -> Self;
    /// The value is an area in mm².
    fn area(self) -> Self;
    /// The unit after the value: [`MM`] makes a length field
    /// ([`Length::length`]); another unit shows as it is.
    fn unit(self, suffix: &str) -> Self;
    /// [`Length::unit`] with `decimals` decimals: [`MM`] makes a length
    /// field with [`Length::length_decimals`].
    fn unit_decimals(self, suffix: &str, decimals: usize) -> Self;
    /// The value is a length of thread on a spool in m: m, or yards when
    /// the units are inches ([`spool_text`], [`parse_spool`]).
    fn spool(self) -> Self;
}

/// The unit of a length field in the settings of a slider (see
/// [`Length::unit`]).
pub const MM: &str = " mm";

impl Length for egui::DragValue<'_> {
    fn unit(self, suffix: &str) -> Self {
        if suffix == MM {
            self.length()
        } else {
            self.suffix(suffix.to_string())
        }
    }

    fn unit_decimals(self, suffix: &str, decimals: usize) -> Self {
        if suffix == MM {
            self.length_decimals(decimals)
        } else {
            self.suffix(suffix.to_string()).fixed_decimals(decimals)
        }
    }

    fn length(self) -> Self {
        let u = units();
        let (f, p) = same_when_shown(move |v, d| field_text(u, v, d), move |s| parse_length_field(s, u));
        self.custom_formatter(f).custom_parser(p)
    }

    fn length_decimals(self, decimals: usize) -> Self {
        let u = units();
        let (f, p) = same_when_shown(
            move |v, _| field_text(u, v, decimals..=decimals),
            move |s| parse_length_field(s, u),
        );
        self.fixed_decimals(decimals + u.more_decimals())
            .custom_formatter(f)
            .custom_parser(p)
    }

    fn area(self) -> Self {
        let u = units();
        let (f, p) = same_when_shown(move |v, d| area_field_text(u, v, d), move |s| parse_area(s, u));
        self.custom_formatter(f).custom_parser(p)
    }

    fn spool(self) -> Self {
        let u = units();
        // Whole m or yards: the lengths on the labels of spools.
        let (f, p) = same_when_shown(move |v, _| spool_text(u, v, 0..=0), move |s| parse_spool(s, u));
        self.custom_formatter(f).custom_parser(p)
    }
}

impl Length for egui::Slider<'_> {
    fn unit(self, suffix: &str) -> Self {
        if suffix == MM {
            self.length()
        } else {
            self.suffix(suffix.to_string())
        }
    }

    fn unit_decimals(self, suffix: &str, decimals: usize) -> Self {
        if suffix == MM {
            self.length_decimals(decimals)
        } else {
            self.suffix(suffix.to_string()).fixed_decimals(decimals)
        }
    }

    fn length(self) -> Self {
        let u = units();
        let (f, p) = same_when_shown(move |v, d| field_text(u, v, d), move |s| parse_length_field(s, u));
        self.custom_formatter(f).custom_parser(p)
    }

    fn length_decimals(self, decimals: usize) -> Self {
        let u = units();
        let (f, p) = same_when_shown(
            move |v, _| field_text(u, v, decimals..=decimals),
            move |s| parse_length_field(s, u),
        );
        self.fixed_decimals(decimals + u.more_decimals())
            .custom_formatter(f)
            .custom_parser(p)
    }

    fn area(self) -> Self {
        let u = units();
        let (f, p) = same_when_shown(move |v, d| area_field_text(u, v, d), move |s| parse_area(s, u));
        self.custom_formatter(f).custom_parser(p)
    }

    fn spool(self) -> Self {
        let u = units();
        // Whole m or yards: the lengths on the labels of spools.
        let (f, p) = same_when_shown(move |v, _| spool_text(u, v, 0..=0), move |s| parse_spool(s, u));
        self.custom_formatter(f).custom_parser(p)
    }
}

/// A formatter and a parser of a field that share the text that the field
/// shows: the parser gives back the exact value of that text. egui parses
/// the text of a field again when it loses focus, also with no typing, and
/// the text of a value in inches or yards is rounded, so a click into the
/// field and out again changed the value (the audit of 2026-12-08).
fn same_when_shown(
    format: impl Fn(f64, std::ops::RangeInclusive<usize>) -> String + 'static,
    parse: impl Fn(&str) -> Option<f64> + 'static,
) -> (FieldFormat, FieldParse) {
    let shown = std::rc::Rc::new(std::cell::RefCell::new(None::<(String, f64)>));
    let seen = shown.clone();
    (
        Box::new(move |v, d| {
            let t = format(v, d);
            *shown.borrow_mut() = Some((t.clone(), v));
            t
        }),
        Box::new(move |s: &str| match &*seen.borrow() {
            Some((t, v)) if t.trim() == s.trim() => Some(*v),
            _ => parse(s),
        }),
    )
}

/// The formatter of a number field (see [`same_when_shown`]).
type FieldFormat = Box<dyn Fn(f64, std::ops::RangeInclusive<usize>) -> String>;
/// The parser of a number field (see [`same_when_shown`]).
type FieldParse = Box<dyn Fn(&str) -> Option<f64>>;

/// A drag value for a length in mm, shown and typed in `units`.
pub fn length_value(ui: &mut egui::Ui, mm: &mut f64, units: Units, min_mm: f64, max_mm: f64) -> egui::Response {
    let d = units.decimals();
    let sfx = units.suffix();
    let (f, p) = same_when_shown(
        move |v, _| format!("{:.*} {sfx}", d, units.of_mm(v)),
        move |s| parse_length_field(s, units),
    );
    ui.add(
        drag(mm)
            .range(min_mm..=max_mm)
            .clamp_existing_to_range(false)
            .speed(units.to_mm(if units == Units::Mm { 0.1 } else { 0.005 }))
            .custom_formatter(f)
            .custom_parser(p),
    )
}

/// The value of a number or a length that the user types.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Typed {
    Number(f64),
    /// A length in mm.
    Length(f64),
}

/// The mm of one unit that the user can type after a number.
fn unit_mm(unit: &str) -> Option<f64> {
    Some(match unit {
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" | "inch" | "inches" | "\"" | "''" => MM_PER_INCH,
        "ft" | "foot" | "feet" | "'" => 12.0 * MM_PER_INCH,
        "pt" => MM_PER_INCH / 72.0,
        _ => return None,
    })
}

/// The most parentheses and signs in one another that a typed value can
/// have (the parser calls itself for each).
const MAX_NESTING: usize = 64;

/// A parser of typed values: numbers with optional units, `+ - * /` (also
/// `x`) and parentheses.
struct TypedParser<'a> {
    s: &'a [u8],
    i: usize,
    /// The units of a number with no unit in a sum with a length.
    units: Units,
    /// A field that takes each typed character (an egui number field): no
    /// unit that is the start of another unit while the user types it (`m`
    /// of `mm` is metres, `'` of `''` is feet), so a value does not change
    /// by 1000 times for a moment.
    field: bool,
    /// The parentheses and signs that the parser is in now.
    depth: usize,
}

impl TypedParser<'_> {
    fn space(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.space();
        self.s.get(self.i).copied()
    }

    fn as_length(&self, v: Typed) -> f64 {
        match v {
            Typed::Length(mm) => mm,
            Typed::Number(n) => self.units.to_mm(n),
        }
    }

    fn sum(&mut self) -> Option<Typed> {
        let mut v = self.product()?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let w = self.product()?;
            let k = if op == b'+' { 1.0 } else { -1.0 };
            v = match (v, w) {
                (Typed::Number(a), Typed::Number(b)) => Typed::Number(a + k * b),
                _ => Typed::Length(self.as_length(v) + k * self.as_length(w)),
            };
        }
        Some(v)
    }

    fn product(&mut self) -> Option<Typed> {
        let mut v = self.factor()?;
        while let Some(op @ (b'*' | b'x' | b'/')) = self.peek() {
            self.i += 1;
            let w = self.factor()?;
            v = match (op, v, w) {
                (b'/', _, Typed::Number(0.0)) => return None,
                (b'/', Typed::Number(a), Typed::Number(b)) => Typed::Number(a / b),
                (b'/', Typed::Length(a), Typed::Number(b)) => Typed::Length(a / b),
                // A length over a length is a number.
                (b'/', Typed::Length(a), Typed::Length(b)) if b != 0.0 => Typed::Number(a / b),
                (b'/', ..) => return None,
                (_, Typed::Number(a), Typed::Number(b)) => Typed::Number(a * b),
                (_, Typed::Length(a), Typed::Number(b)) | (_, Typed::Number(b), Typed::Length(a)) => {
                    Typed::Length(a * b)
                }
                _ => return None,
            };
        }
        Some(v)
    }

    fn factor(&mut self) -> Option<Typed> {
        if self.depth >= MAX_NESTING {
            return None;
        }
        self.depth += 1;
        let v = self.factor_in();
        self.depth -= 1;
        v
    }

    fn factor_in(&mut self) -> Option<Typed> {
        match self.peek()? {
            b'-' => {
                self.i += 1;
                Some(match self.factor()? {
                    Typed::Number(n) => Typed::Number(-n),
                    Typed::Length(l) => Typed::Length(-l),
                })
            }
            b'+' => {
                self.i += 1;
                self.factor()
            }
            b'(' => {
                self.i += 1;
                let v = self.sum()?;
                if self.peek()? != b')' {
                    return None;
                }
                self.i += 1;
                self.with_unit(v)
            }
            _ => {
                let mut n = self.number()?;
                // A fraction with no spaces is one number: "3/4 in".
                if self.s.get(self.i) == Some(&b'/') && self.s.get(self.i + 1).is_some_and(|c| c.is_ascii_digit()) {
                    self.i += 1;
                    let d = self.number()?;
                    if d == 0.0 {
                        return None;
                    }
                    n /= d;
                    return self.with_unit(Typed::Number(n));
                }
                // A mixed fraction: "1 1/2" or "1-1/2".
                let save = self.i;
                let n = match self.fraction() {
                    Some(f) => n + f,
                    None => {
                        self.i = save;
                        n
                    }
                };
                self.with_unit(Typed::Number(n))
            }
        }
    }

    /// "a/b" right after a whole number and a space or a dash.
    fn fraction(&mut self) -> Option<f64> {
        if !self
            .s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b'-')
        {
            return None;
        }
        self.i += 1;
        self.space();
        let a = self.number()?;
        if self.s.get(self.i) != Some(&b'/') {
            return None;
        }
        self.i += 1;
        let b = self.number()?;
        (b != 0.0).then_some(a / b)
    }

    fn number(&mut self) -> Option<f64> {
        self.space();
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }

    /// The unit after a value, if there is one.
    fn with_unit(&mut self, v: Typed) -> Option<Typed> {
        self.space();
        let start = self.i;
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_alphabetic() || self.s[self.i] == b'"' || self.s[self.i] == b'\'')
        {
            // "x" right after a value is a product, not a unit.
            if self.i == start && self.s[self.i] == b'x' {
                break;
            }
            self.i += 1;
        }
        let unit = std::str::from_utf8(&self.s[start..self.i]).ok()?.to_ascii_lowercase();
        if unit.is_empty() {
            return Some(v);
        }
        if self.field && (unit == "m" || unit == "'") {
            return None;
        }
        let k = unit_mm(&unit)?;
        match v {
            Typed::Number(n) => Some(Typed::Length(n * k)),
            Typed::Length(_) => None,
        }
    }
}

fn parse_typed(text: &str, units: Units, field: bool) -> Option<Typed> {
    let t = narrow(text);
    // English and Japanese group thousands with commas (`1,200 mm`), as
    // [`parse_field`] does.
    let t = if crate::i18n::decimal_comma() {
        t
    } else {
        without_thousands_commas(&t)
    };
    let t = t
        .trim()
        .replace(',', ".")
        .replace('×', "x")
        .replace('″', "\"")
        .replace('′', "'");
    let mut p = TypedParser {
        s: t.as_bytes(),
        i: 0,
        units,
        field,
        depth: 0,
    };
    let v = p.sum()?;
    p.space();
    (p.i == p.s.len()).then_some(v).filter(|v| match v {
        Typed::Number(n) | Typed::Length(n) => n.is_finite(),
    })
}

/// A length that the user types, in mm: a number in `units`, or a number
/// with its own unit (`2 in`, `50mm`, `1 1/2"`, `3 cm`), with `+ - * /`
/// (`2 in + 3 mm`, `120/4`).
pub fn parse_length(text: &str, units: Units) -> Option<f64> {
    match parse_typed(text, units, false)? {
        Typed::Length(mm) => Some(mm),
        Typed::Number(n) => Some(units.to_mm(n)),
    }
}

/// A length in a number field that takes each typed character, as
/// [`parse_length`] but with no `m` (metres) and no `'` (feet): they are
/// the start of `mm` and `''`.
fn parse_length_field(text: &str, units: Units) -> Option<f64> {
    match parse_typed(text, units, true)? {
        Typed::Length(mm) => Some(mm),
        Typed::Number(n) => Some(units.to_mm(n)),
    }
}

/// `text` with no commas between groups of three digits of a whole number
/// (`1,200.5 mm` is `1200.5 mm`). Other commas stay (`1,5` is a decimal
/// comma).
fn without_thousands_commas(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < c.len() {
        let starts = c[i].is_ascii_digit() && (i == 0 || !(c[i - 1].is_ascii_digit() || c[i - 1] == '.'));
        if !starts {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let mut end = i;
        while end < c.len() && (c[end].is_ascii_digit() || c[end] == ',') {
            end += 1;
        }
        let run: String = c[i..end].iter().collect();
        let groups: Vec<&str> = run.split(',').collect();
        let grouped =
            groups.len() > 1 && (1..=3).contains(&groups[0].len()) && groups[1..].iter().all(|g| g.len() == 3);
        if grouped {
            out.push_str(&groups.concat());
        } else {
            out.push_str(&run);
        }
        i = end;
    }
    out
}

/// A number or an angle in degrees that the user types (`°` or `deg` may
/// follow), with `+ - * /`.
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_suffix('°').or_else(|| t.strip_suffix("deg")).unwrap_or(t);
    match parse_typed(t, Units::Mm, false)? {
        Typed::Number(n) => Some(n),
        Typed::Length(_) => None,
    }
}

/// The characters of a typed number in their narrow form: the full-width
/// digits and signs that a Japanese input method types (`１，５`, `－３`),
/// and the minus sign `−`.
fn narrow(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '，' => ',',
            '．' => '.',
            '－' | '−' => '-',
            '＋' => '+',
            '＊' => '*',
            '／' => '/',
            '　' => ' ',
            _ => c,
        })
        .collect()
}

/// A number that the user types in a number field: with a decimal comma or
/// a decimal point (`0,4` or `0.4`: German and Spanish users type a comma),
/// `+ - * /` and a degree sign, as [`parse_number`]. In a field of whole
/// numbers (`whole`), a comma, a point, a space or `'` between groups of
/// three digits groups the thousands (`1,000`, `1.000` or `1 000`). In a
/// field of decimal numbers, commas between groups of three digits group
/// the thousands in the languages with a decimal point (English and
/// Japanese: `5,000` is 5000, not 5; the audit of 2026-11-26).
pub fn parse_field(text: &str, whole: bool) -> Option<f64> {
    let t = narrow(text.trim());
    let seps: &[char] = if whole {
        &[',', '.', ' ', '\'']
    } else if crate::i18n::decimal_comma() {
        &[]
    } else {
        &[',']
    };
    if let Some(n) = thousands(&t, seps) {
        return Some(n);
    }
    parse_number(&t)
}

/// A whole number with its thousands in groups of three digits, with one
/// kind of separator of `seps`: `1,000`, `-12.500`, `1 000 000`.
fn thousands(t: &str, seps: &[char]) -> Option<f64> {
    let (sign, digits) = match t.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, t),
    };
    let sep = digits.chars().find(|c| !c.is_ascii_digit())?;
    if !seps.contains(&sep) {
        return None;
    }
    let groups: Vec<&str> = digits.split(sep).collect();
    let ok = groups.len() > 1
        && (1..=3).contains(&groups[0].len())
        && groups.iter().all(|g| g.chars().all(|c| c.is_ascii_digit()))
        && groups[1..].iter().all(|g| g.len() == 3);
    ok.then(|| sign * groups.concat().parse::<f64>().unwrap_or(0.0))
}

/// A number field (an egui drag value) that takes a typed number with
/// [`parse_field`] and that the mouse wheel changes
/// ([`crate::number_field`]). All number fields of the program go through
/// it or [`slider`] (a test checks it); a field with its own parser (a
/// length with its unit) sets it after this one.
pub fn drag<Num: egui::emath::Numeric>(value: &mut Num) -> crate::number_field::DragField<'_> {
    crate::number_field::DragField::new(value).custom_parser(|s| parse_field(s, Num::INTEGRAL))
}

/// A slider that takes a typed number with [`parse_field`] and that the
/// mouse wheel changes (see [`drag`]).
pub fn slider<Num: egui::emath::Numeric>(
    value: &mut Num,
    range: std::ops::RangeInclusive<Num>,
) -> crate::number_field::SliderField<'_> {
    crate::number_field::SliderField::new(value, range).custom_parser(|s| parse_field(s, Num::INTEGRAL))
}

/// Shape settings of new objects (the property bar edits them). The stitch
/// settings of new objects are the current properties of the design
/// (`Design::current`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Defaults {
    /// Width of a new Column C satin and of a new ring.
    pub column_width_mm: f64,
    /// The corners of a new Column C: with cap and lap corners it is a line
    /// with a width (ADR 0261).
    pub column_corner: emb_model::Corner,
    /// The side of the drawn line that it is on (ADR 0315).
    #[serde(skip_serializing_if = "crate::sections::ColumnSide::is_center")]
    pub column_side: crate::sections::ColumnSide,
    /// The stitch type of the next section of a line with sections.
    #[serde(skip_serializing_if = "crate::sections::SectionType::is_run")]
    pub section: crate::sections::SectionType,
    /// The next shape of the shape library.
    #[serde(skip_serializing_if = "crate::shapes_window::LibraryChoice::is_standard")]
    pub library: crate::shapes_window::LibraryChoice,
    /// Corner radius of a new rounded rectangle.
    pub corner_radius_mm: f64,
    /// Points of a new star.
    pub star_points: u32,
    /// Cell size of a new cross-stitch grid, in mm.
    pub cross_cell_mm: f64,
    /// The stone, the gap and the fill of new rhinestone objects.
    pub stone: emb_model::Stone,
    pub stone_gap_mm: f64,
    pub stone_fill: emb_model::BlingFill,
    /// The angle of the stitches to a new direction line, in degrees (90°:
    /// square to the line).
    pub direction_angle_deg: f64,
}

impl Defaults {
    /// The width of a new column. A wrong value of a settings file becomes a
    /// width that sews.
    pub fn safe_width_mm(&self) -> f64 {
        if self.column_width_mm.is_finite() {
            self.column_width_mm.clamp(0.5, 100.0)
        } else {
            Defaults::default().column_width_mm
        }
    }
}

impl Default for Defaults {
    fn default() -> Self {
        Defaults {
            column_width_mm: 3.0,
            column_corner: emb_model::Corner::Mitre,
            column_side: Default::default(),
            section: Default::default(),
            library: Default::default(),
            corner_radius_mm: 5.0,
            star_points: 5,
            cross_cell_mm: emb_model::cross::DEFAULT_CELL_MM,
            stone: Default::default(),
            stone_gap_mm: emb_model::bling::DEFAULT_GAP_MM,
            stone_fill: Default::default(),
            direction_angle_deg: 90.0,
        }
    }
}

/// User settings. They are not part of a design; the app saves them in the
/// user's configuration folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub units: Units,
    pub show_grid: bool,
    /// Distance between grid lines, in mm.
    pub grid_mm: f64,
    /// Every n-th grid line is a major line.
    pub grid_major: u32,
    pub snap_grid: bool,
    pub show_rulers: bool,
    pub snap_guides: bool,
    /// Points snap to the nodes, midpoints, centers and edges of other
    /// objects, and line up with the points of the object being drawn.
    pub snap_objects: bool,
    /// Snap distance to guides, in screen points.
    pub snap_px: f32,
    pub nudge_mm: f64,
    pub nudge_large_mm: f64,
    pub defaults: Defaults,
    /// The ribbon tab that shows, and whether the ribbon panels are hidden.
    /// The tab is not saved: the program starts on the Digitize tab (owner
    /// request of 2026-10-26).
    #[serde(skip)]
    pub ribbon_tab: crate::ribbon::RibbonTab,
    pub ribbon_collapsed: bool,
    /// Which files Output design makes.
    pub output: crate::output::OutputProfile,
    /// The saved output profiles, the name of the one that is chosen
    /// (empty: none), and the folder of the last output (ADR 0275).
    pub output_profiles: Vec<crate::output_names::SavedProfile>,
    pub output_profile: String,
    pub output_folder: Option<std::path::PathBuf>,
    /// The template that New uses (a name in the templates folder). `None`:
    /// the built-in settings.
    pub template: Option<String>,
    /// Minutes between automatic backups. 0: no backups.
    pub backup_minutes: u32,
    /// A quit keeps the open tabs, with their changes that are not saved,
    /// and the next start opens them again (P22 Milestone 8, ADR 0175).
    pub restore_tabs: bool,
    /// A file that is opened while the program runs opens in a tab of that
    /// program (P22 Milestone 8, ADR 0175).
    pub one_program: bool,
    /// Sew times that the user set, by machine id.
    pub sew_times: std::collections::BTreeMap<String, emb_model::SewTimes>,
    /// Screen calibration: real mm on screen per mm at 100 % zoom (1.0:
    /// the operating system value).
    pub screen_calibration: f64,
    /// Dark mode (light text on dark panels); `false`: light mode.
    pub dark_mode: bool,
    /// High contrast: black and white panels with strong lines (in the dark
    /// or the light mode).
    pub high_contrast: bool,
    /// The size of all text and controls (1.0: the size of the operating system).
    pub text_scale: f32,
    /// The language of the program: "en" or the code of a language file
    /// (`crate::i18n`).
    pub language: String,
    /// The designs and machine files that were opened or saved last, the
    /// last one first (File > Recent designs).
    pub recent: Vec<std::path::PathBuf>,
    /// The ids of the hoops that the user has (Hoop > My Hoops).
    pub my_hoops: Vec<String>,
    /// The folders of the design library (the Library tab).
    pub library_folders: Vec<std::path::PathBuf>,
    /// The library does not look inside zip files (ADR 0274).
    pub library_no_zips: bool,
    /// The Library tab showed (not the canvas) when the program ended; it
    /// shows again at the next start.
    pub library_open: bool,
    /// Send to USB: the stick and folder of each machine (by machine id).
    pub send_targets: std::collections::BTreeMap<String, crate::send::SendTarget>,
    /// Paste, duplicate and Reshape settings.
    pub editing: crate::editing::EditSettings,
    /// The factor of Zoom in and Zoom out (see `viewtools::ZOOM_STEPS`).
    pub zoom_step: f64,
    /// The panels that the user closed (View > Panels opens them again).
    pub hidden_panels: Vec<crate::app::Tab>,
    /// The side panels on the icon bars (the others are pinned in the
    /// dock; ADR 0246).
    pub rail_panels: Vec<crate::app::Tab>,
    /// The icon bars of the side panels show a name under each icon
    /// (ADR 0255).
    pub rail_names: bool,
    /// The Sequence panel shows one line for each object, with no picture
    /// (ADR 0246).
    pub sequence_compact: bool,
    /// Styles for all designs (Hoop > Fabric and Styles), at most
    /// `viewtools::MAX_FAVORITES`.
    pub favorite_styles: Vec<emb_model::Style>,
    /// The user's own colors of the grid, guides, hoop and selection.
    pub display: crate::viewtools::DisplayColors,
    /// The thread look: flat or 3D, the light and the fabric texture.
    pub look: crate::viewtools::LookSettings,
    /// The View options that stay between sessions (Thread Look, Stitches,
    /// Jumps and the others; v0.3 plan, Stage 2).
    pub view: crate::viewtools::ViewOptions,
    /// The user's machine (an id of the machine catalog): new designs at
    /// the start use it. `None` until the first start asks for it
    /// (`first_start.rs`; v0.3 plan, Stage 2).
    pub machine: Option<String>,
    /// The user's hoop (an id of the hoop catalog), for new designs at the
    /// start. `None`: the first hoop of the machine.
    pub hoop: Option<String>,
    /// The machines that the user picked last, the newest first (at most
    /// `machine_list::RECENT`). The Machine list shows them with the
    /// user's machines (ADR 0239).
    pub recent_machines: Vec<String>,
    /// The characters that the user took last from the Characters window,
    /// the last one first (P27 Milestone 7).
    pub recent_characters: String,
    /// Endless pan: during a pan drag, the pointer goes to the other side
    /// of the canvas at an edge (v0.3 plan, Stage 3).
    pub endless_pan: bool,
    /// The mouse wheel on a number field or a slider changes its value
    /// (ADR 0241).
    pub wheel_fields: bool,
    /// Turn Hoop turns the design with the hoop (ADR 0243). Off: only the
    /// hoop turns, to fit a design on a slant (ADR 0032).
    pub hoop_turns_design: bool,
    /// Open makes objects with stitch types of the stitches of a machine
    /// file at once (Recognize Objects; P18 Milestone 4). Off by default.
    pub recognize_on_open: bool,
    /// The limits of Recognize Objects that the user set last (ADR 0330),
    /// also for `recognize_on_open`.
    #[serde(skip_serializing_if = "standard_limits")]
    pub recognize_limits: emb_art::parts::Limits,
    /// The check for a new version (ADR 0109).
    pub updates: crate::update::UpdateSettings,
    /// The start page shows when the program starts.
    pub start_page: bool,
    /// Simple mode: fewer tools and larger buttons (P10 Milestone 5).
    pub simple_mode: bool,
    /// What a lesson changed: it comes back after the lesson (ADR 0256).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_lesson: Option<crate::lesson::keep::BeforeLesson>,
    /// The trims of DST and TAP files that the user set, by machine id.
    pub trims: std::collections::BTreeMap<String, crate::setup::TrimSettings>,
    /// The settings of the machine files that the user set, by machine id, also
    /// for the user's own machines (ADR 0333). Each machine is read alone: a
    /// wrong value does not take the settings of the others.
    #[serde(
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "machine_files"
    )]
    pub machine_files: std::collections::BTreeMap<String, emb_model::FileSettings>,
    /// The needles of each multi-needle machine and the threads on them,
    /// by machine id (ADR 0063).
    pub needles: std::collections::BTreeMap<String, emb_model::NeedleSetup>,
    /// The user's own stones (size and color), for all designs.
    pub my_stones: Vec<emb_model::Stone>,
    /// The layers of thread over which the density map shows red and
    /// Design info lists the place (P11 Milestone 1).
    pub density_limit: f64,
    /// The part of the fabric that can show through a fill or a satin
    /// before View > Fabric Shows Through marks the place (ADR 0129).
    pub show_through_limit: f64,
    /// The height of the thread over which View > High Thread marks the
    /// place, mm (ADR 0129).
    pub thread_height_limit_mm: f64,
    /// The prices of the thread, for the cost in Design info.
    pub thread_prices: emb_model::thread_use::ThreadPrices,
    /// The part of the bobbin thread, by fabric and by machine (ADR 0278).
    pub bobbin_shares: emb_model::thread_use::BobbinShares,
    /// The price lists of the Quote window (ADR 0064).
    pub price_lists: Vec<emb_model::quote::PriceList>,
    /// The company, the logo and the sections of the sheets (ADR 0271).
    pub report: emb_render::report::ReportSettings,
    /// The threads of the shop (Output > Thread Stock, ADR 0066).
    pub thread_stock: emb_model::stock::ThreadStock,
    /// The point of the selection that scaling keeps in place (Object
    /// Properties, Scale from; the center unless the user changes it).
    pub scale_from: crate::manipulate::ScaleFrom,
    /// The questions that the help had no answer for (P19 Part 1 Milestone
    /// 9, ADR 0384). They stay on the computer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<String>,
    /// What the user wants to do with the program, from the start page (P19
    /// Part 1 Milestone 6, ADR 0383). `None`: the page asks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_way: Option<crate::start::Way>,
    /// The stage where each lesson stopped, by the id of its tutorial
    /// (P19 Part 2 Milestone 6, ADR 0177).
    pub lessons: std::collections::BTreeMap<String, usize>,
    /// The selection and the thread of each lesson that stopped.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub lesson_states: std::collections::BTreeMap<String, crate::lesson::keep::LessonState>,
    /// The keys of the commands of sketch mode, by the id of the command
    /// (`sketch::keys::KEYED`). `None`: the defaults (ADR 0232).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sketch_keys: Option<std::collections::BTreeMap<String, String>>,
    /// The snap, the grid, the pointer and the wheel of the canvas (ADR 0311).
    #[serde(skip_serializing_if = "crate::canvas_options::CanvasOptions::is_standard")]
    pub canvas: crate::canvas_options::CanvasOptions,
    /// The checks whose warnings are switched off (ADR 0312).
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub quiet_checks: std::collections::BTreeSet<crate::canvas_options::Check>,
    /// The keys that the user gave to the commands (ADR 0310).
    #[serde(skip_serializing_if = "crate::shortcuts::ShortcutSettings::is_standard")]
    pub shortcuts: crate::shortcuts::ShortcutSettings,
}

/// The limits of Recognize Objects are the standard ones (they are not in
/// the settings file then).
fn standard_limits(l: &emb_art::parts::Limits) -> bool {
    *l == Default::default()
}

/// The file settings of the machines, without those with a wrong value.
fn machine_files<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<std::collections::BTreeMap<String, emb_model::FileSettings>, D::Error> {
    let all = std::collections::BTreeMap::<String, serde_json::Value>::deserialize(d)?;
    let one = |(id, v)| Some((id, serde_json::from_value(v).ok()?));
    Ok(all.into_iter().filter_map(one).collect())
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            units: Units::Mm,
            show_grid: true,
            grid_mm: 10.0,
            grid_major: 5,
            snap_grid: false,
            show_rulers: true,
            snap_guides: true,
            snap_objects: false,
            snap_px: 8.0,
            nudge_mm: 0.5,
            nudge_large_mm: 5.0,
            defaults: Defaults::default(),
            ribbon_tab: Default::default(),
            ribbon_collapsed: false,
            output: Default::default(),
            output_profiles: Vec::new(),
            output_profile: String::new(),
            output_folder: None,
            template: None,
            backup_minutes: 2,
            restore_tabs: true,
            one_program: true,
            sew_times: Default::default(),
            screen_calibration: 1.0,
            dark_mode: true,
            high_contrast: false,
            text_scale: 1.0,
            language: "en".into(),
            recent: Vec::new(),
            my_hoops: Vec::new(),
            library_folders: Vec::new(),
            library_no_zips: false,
            library_open: false,
            send_targets: Default::default(),
            editing: Default::default(),
            zoom_step: 1.5,
            hidden_panels: Vec::new(),
            rail_panels: crate::app::RAIL_PANELS.to_vec(),
            rail_names: true,
            sequence_compact: false,
            favorite_styles: Vec::new(),
            display: Default::default(),
            look: Default::default(),
            view: Default::default(),
            machine: None,
            hoop: None,
            recent_machines: Vec::new(),
            recent_characters: String::new(),
            endless_pan: true,
            wheel_fields: true,
            hoop_turns_design: true,
            recognize_on_open: false,
            recognize_limits: Default::default(),
            updates: Default::default(),
            start_page: true,
            simple_mode: false,
            before_lesson: None,
            trims: Default::default(),
            machine_files: Default::default(),
            needles: Default::default(),
            my_stones: Vec::new(),
            density_limit: emb_render::density::DEFAULT_LIMIT,
            show_through_limit: emb_render::check::DEFAULT_SHOW_LIMIT,
            thread_height_limit_mm: emb_render::check::DEFAULT_HEIGHT_MM,
            thread_prices: Default::default(),
            bobbin_shares: Default::default(),
            price_lists: vec![Default::default()],
            report: Default::default(),
            thread_stock: Default::default(),
            scale_from: Default::default(),
            questions: Vec::new(),
            start_way: None,
            lessons: Default::default(),
            lesson_states: Default::default(),
            sketch_keys: None,
            canvas: Default::default(),
            quiet_checks: Default::default(),
            shortcuts: Default::default(),
        }
    }
}

/// The text and control sizes that the Options offer.
pub const TEXT_SCALES: [f32; 6] = [0.9, 1.0, 1.15, 1.3, 1.5, 2.0];

/// The next text size of [`TEXT_SCALES`] up (`step` 1) or down (-1), or 100 % (0).
pub fn step_text_scale(now: f32, step: i32) -> f32 {
    match step {
        0 => 1.0,
        s if s > 0 => TEXT_SCALES.iter().copied().find(|k| *k > now + 1e-3).unwrap_or(now),
        _ => TEXT_SCALES
            .iter()
            .rev()
            .copied()
            .find(|k| *k < now - 1e-3)
            .unwrap_or(now),
    }
}

/// Sets the theme, the high contrast, the text size and `language` (the
/// language of the settings, or `--lang` on the command line), where they
/// are not set yet.
pub fn apply_theme_in(ctx: &egui::Context, s: &Settings, language: &str) {
    let want = if s.dark_mode {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    };
    if ctx.options(|o| o.theme_preference) != want {
        ctx.set_theme(want);
    }
    let id = egui::Id::new("high_contrast_applied");
    if ctx.data(|d| d.get_temp::<bool>(id)) != Some(s.high_contrast) {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let v = if s.high_contrast {
                high_contrast(theme)
            } else {
                crate::kit::visuals(theme)
            };
            ctx.set_visuals_of(theme, v);
        }
        ctx.data_mut(|d| d.insert_temp(id, s.high_contrast));
    }
    let scale = s.text_scale.clamp(0.5, 3.0);
    if (ctx.zoom_factor() - scale).abs() > 1e-4 {
        ctx.set_zoom_factor(scale);
    }
    if crate::i18n::current() != language {
        crate::i18n::set_language(language);
    }
}

/// High contrast colors: black and white panels, white or black text and
/// lines, and a yellow (dark) or blue (light) selection and focus.
pub fn high_contrast(theme: egui::Theme) -> egui::Visuals {
    use egui::{Color32, Stroke};
    let dark = theme == egui::Theme::Dark;
    let mut v = theme.default_visuals();
    let (bg, fg, mark) = if dark {
        (Color32::BLACK, Color32::WHITE, Color32::from_rgb(255, 230, 0))
    } else {
        (Color32::WHITE, Color32::BLACK, Color32::from_rgb(0, 60, 200))
    };
    let hover = if dark {
        Color32::from_gray(60)
    } else {
        Color32::from_gray(215)
    };
    v.override_text_color = Some(fg);
    v.panel_fill = bg;
    v.window_fill = bg;
    v.extreme_bg_color = bg;
    v.faint_bg_color = bg;
    v.code_bg_color = bg;
    v.window_stroke = Stroke::new(2.0, fg);
    v.hyperlink_color = mark;
    v.selection.bg_fill = mark;
    v.selection.stroke = Stroke::new(2.0, bg);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = Stroke::new(1.5, fg);
        w.fg_stroke = Stroke::new(1.5, fg);
    }
    for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.bg_fill = hover;
        w.weak_bg_fill = hover;
        w.bg_stroke = Stroke::new(2.0, mark);
        w.fg_stroke = Stroke::new(2.0, fg);
    }
    v
}

/// The folder of the program in the user's configuration folder: `ShokujoDX`
/// (on Linux `shokujodx`, as the other Linux names).
const FOLDER: &str = if cfg!(any(windows, target_os = "macos", target_arch = "wasm32")) {
    "ShokujoDX"
} else {
    "shokujodx"
};
/// The folders of the earlier names, newest first: Ariadne (ADR 0059) and
/// the versions before it.
const OLD_FOLDERS: [&str; 2] = [
    if cfg!(any(windows, target_os = "macos")) {
        "Ariadne"
    } else {
        "ariadne-embroidery"
    },
    "emb-digitizer",
];

/// True if the folder `dir` of an earlier name is ours. Other programs can
/// use the name Ariadne, so its folder must have our settings file; the
/// name `emb-digitizer` is ours only.
fn ours(dir: &std::path::Path) -> bool {
    emb_geom::fs::is_dir(dir)
        && (dir.ends_with("emb-digitizer")
            || emb_geom::fs::read_to_string(dir.join("settings.json")).is_ok_and(|s| s.contains("\"nudge_large_mm\"")))
}

/// The folder of the program in the configuration folder `base`. The
/// folder of an earlier name moves to the new name once, with the
/// settings, backups, crash reports and the user's assets; if the move
/// fails, the old folder stays in use.
pub fn program_folder(base: &std::path::Path) -> std::path::PathBuf {
    let new = base.join(FOLDER);
    if emb_geom::fs::there(&new) {
        return new;
    }
    if let Some(old) = OLD_FOLDERS.iter().map(|f| base.join(f)).find(|d| ours(d))
        && emb_geom::fs::rename(&old, &new).is_err()
    {
        return old;
    }
    new
}

/// The settings file: `settings.json` in the folder of the program
/// ([`program_folder`]) in the user's configuration folder.
pub fn settings_path() -> Option<std::path::PathBuf> {
    let base = if crate::web::ON {
        // The disk of the page (ADR 0390).
        Some(std::path::PathBuf::from("/"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    }?;
    Some(program_folder(&base).join("settings.json"))
}

/// Keeps a copy of a file of the user that the program cannot read, before
/// the program writes the file again: `settings.bad.json`, then
/// `settings.bad-2.json`, … Returns the copy: the one of before, if the
/// file is still the same.
pub fn keep_bad_file(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let ext = path.extension()?.to_string_lossy().into_owned();
    let bytes = emb_geom::fs::read(path).ok()?;
    let copy = (1..)
        .map(|n| match n {
            1 => format!("{stem}.bad.{ext}"),
            n => format!("{stem}.bad-{n}.{ext}"),
        })
        .map(|name| path.with_file_name(name))
        .find(|p| !emb_geom::fs::there(p) || emb_geom::fs::read(p).is_ok_and(|b| b == bytes))?;
    if !emb_geom::fs::there(&copy) {
        emb_geom::fs::copy(path, &copy).ok()?;
    }
    Some(copy)
}

/// The bytes of the settings file.
fn saved_bytes() -> Option<Vec<u8>> {
    settings_path().and_then(|p| emb_geom::fs::read(p).ok())
}

/// The text for the user when a part of the settings is not right.
fn part_not_read() -> String {
    tr("A part of your settings could not be read. That part has its start values again.").to_string()
}

impl Settings {
    /// The settings of a new user, but what the user made stays: the tool
    /// values and the keyboard shortcuts.
    pub fn reset(&self) -> Settings {
        Settings {
            defaults: self.defaults.clone(),
            shortcuts: self.shortcuts.clone(),
            ..Settings::default()
        }
    }

    /// Reads the settings file. A missing file gives the defaults, and so
    /// does each part of the file that the program cannot read.
    pub fn load() -> Settings {
        saved_bytes().map_or_else(Settings::default, |b| Settings::from_bytes(&b).0)
    }

    /// Reads the settings file at the start of the program. If a part of it
    /// cannot be read, a copy of the file stays, and the second value is
    /// the text for the user (the review of 2026-12-21: one unknown value
    /// put all settings back, and the start wrote them at once).
    pub fn load_and_keep() -> (Settings, Vec<String>) {
        settings_path().map_or_else(Default::default, |p| Settings::read_and_keep(&p))
    }

    fn read_and_keep(p: &std::path::Path) -> (Settings, Vec<String>) {
        let Ok(bytes) = emb_geom::fs::read(p) else {
            return Default::default();
        };
        let (s, all) = Settings::from_bytes(&bytes);
        if all {
            return (s, Vec::new());
        }
        let mut lines = vec![part_not_read()];
        if let Some(copy) = keep_bad_file(p) {
            lines.push(crate::i18n::fill(
                "The file of before is kept as {}.",
                &[&copy.display()],
            ));
            // The bad parts go from the file: else each start says this
            // again, because a save keeps the parts that did not change.
            let read = serde_json::from_slice(&bytes).ok();
            if let Ok(ours) = serde_json::to_value(&s)
                && let Ok(text) = serde_json::to_string_pretty(&healed(ours, read))
            {
                emb_geom::file::write(p, text).ok();
            }
        }
        (s, lines)
    }

    /// The settings in the bytes of a file, and if all of them were read.
    /// A part (a value at the top) that is not right gets its start value,
    /// and the other parts stay.
    fn from_bytes(bytes: &[u8]) -> (Settings, bool) {
        let whole = serde_json::from_slice::<serde_json::Value>(bytes);
        if let Ok(s) = serde_json::from_slice::<Settings>(bytes) {
            // The settings of a machine with a wrong value are left out.
            let files = whole
                .ok()
                .and_then(|v| Some(v.get("machine_files")?.as_object()?.len()));
            let all = files.is_none_or(|n| n == s.machine_files.len());
            return (s, all);
        }
        let Ok(serde_json::Value::Object(parts)) = whole else {
            return (Settings::default(), false);
        };
        let good: serde_json::Map<String, serde_json::Value> = parts
            .into_iter()
            .filter(|(k, v)| {
                let one = serde_json::Map::from_iter([(k.clone(), v.clone())]);
                serde_json::from_value::<Settings>(one.into()).is_ok()
            })
            .collect();
        (serde_json::from_value(good.into()).unwrap_or_default(), false)
    }

    /// Writes the settings. `base`: the settings of the last read or write of
    /// this program. A setting that this program did not change keeps the
    /// value in the file: a second program has its own changes there.
    pub fn save(&self, base: &Settings) -> Result<(), String> {
        let ours = serde_json::to_value(self).map_err(|e| e.to_string())?;
        let base = serde_json::to_value(base).map_err(|e| e.to_string())?;
        let disk = saved_bytes().and_then(|b| serde_json::from_slice(&b).ok());
        let s = serde_json::to_string_pretty(&merged(ours, &base, disk)).map_err(|e| e.to_string())?;
        {
            let p = settings_path().ok_or("no configuration folder")?;
            if let Some(dir) = p.parent() {
                emb_geom::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            emb_geom::file::write(&p, s).map_err(|e| format!("{}: {e}", p.display()))
        }
    }
}

/// The settings of the file `disk`, with the value of `ours` for each part
/// that the program cannot read. A part of a newer version stays.
fn healed(ours: serde_json::Value, disk: Option<serde_json::Value>) -> serde_json::Value {
    let (serde_json::Value::Object(mut out), Some(serde_json::Value::Object(disk))) = (ours.clone(), disk) else {
        return ours;
    };
    for (k, v) in disk {
        let one = serde_json::Map::from_iter([(k.clone(), v.clone())]);
        if serde_json::from_value::<Settings>(one.into()).is_ok() {
            out.insert(k, v);
        }
    }
    out.into()
}

/// The settings to write: ours where we changed them (`base` is the value
/// before), and what is on the disk for the others.
fn merged(ours: serde_json::Value, base: &serde_json::Value, disk: Option<serde_json::Value>) -> serde_json::Value {
    let serde_json::Value::Object(mut out) = ours else {
        return ours;
    };
    if let Some(serde_json::Value::Object(disk)) = disk {
        for (k, v) in &disk {
            if out.get(k) == base.get(k) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out.into()
}

/// What a point snapped to, for the marks while drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapKind {
    /// A node of another object.
    Node,
    /// The middle of a segment of another object.
    Midpoint,
    /// The center of a closed shape of another object.
    Center,
    /// The nearest point on an outline of another object.
    Edge,
    /// A construction point (ADR 0089).
    Mark,
    /// A place where construction lines and guides cross.
    Intersection,
}

impl SnapKind {
    pub fn label(self) -> &'static str {
        match self {
            SnapKind::Node => tr("Node"),
            SnapKind::Midpoint => tr("Midpoint"),
            SnapKind::Center => tr("Center"),
            SnapKind::Edge => tr("Edge"),
            SnapKind::Mark => tr("Construction Point"),
            SnapKind::Intersection => tr("Intersection"),
        }
    }
}

/// A snapped point, and what it snapped to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapHit {
    pub at: Point,
    /// The part of another object (none: the grid, the guides or nothing).
    pub kind: Option<SnapKind>,
    /// The drawn points that the point lines up with: across (the same Y)
    /// and up and down (the same X), in view coordinates of the design.
    pub align: [Option<Point>; 2],
}

/// Tolerance to flatten the outlines of other objects for the edge snap, in mm.
const SNAP_FLATTEN_MM: f64 = 0.05;

/// The best point of `kind` near `p` in the objects, within `tol`.
fn object_snap<'a>(
    objs: impl Iterator<Item = &'a emb_model::DesignObject>,
    p: Point,
    tol: f64,
) -> Option<(SnapKind, Point)> {
    use emb_geom::path::PathCmd;
    let mut best: [Option<(f64, Point)>; 4] = [None; 4];
    let mut keep = |k: SnapKind, q: Point| {
        let d = q.distance(p);
        let slot = &mut best[k as usize];
        if d <= tol && slot.is_none_or(|(b, _)| d < b) {
            *slot = Some((d, q));
        }
    };
    for o in objs {
        if o.control_bbox().is_none_or(|b| !b.expand(tol).contains(p)) {
            continue;
        }
        for path in o.kind.paths() {
            let (mut pen, mut start) = (Point::ZERO, Point::ZERO);
            for c in &path.cmds {
                match *c {
                    PathCmd::MoveTo(q) => {
                        keep(SnapKind::Node, q);
                        (pen, start) = (q, q);
                    }
                    PathCmd::LineTo(q) => {
                        keep(SnapKind::Node, q);
                        keep(SnapKind::Midpoint, pen.midpoint(q));
                        pen = q;
                    }
                    PathCmd::CubicTo(c1, c2, q) => {
                        keep(SnapKind::Node, q);
                        // The point of the curve at t = 0.5.
                        keep(SnapKind::Midpoint, (pen + c1 * 3.0 + c2 * 3.0 + q) * 0.125);
                        pen = q;
                    }
                    PathCmd::Close => {
                        if start != pen {
                            keep(SnapKind::Midpoint, pen.midpoint(start));
                        }
                        pen = start;
                    }
                }
            }
            for line in path.flatten(SNAP_FLATTEN_MM) {
                if line.closed
                    && let Some(b) = BBox::from_points(line.points.iter().copied())
                {
                    keep(SnapKind::Center, b.center());
                }
                let n = line.points.len();
                let segs = if line.closed { n } else { n.saturating_sub(1) };
                for i in 0..segs {
                    let (a, b) = (line.points[i], line.points[(i + 1) % n]);
                    keep(SnapKind::Edge, p.nearest_on_segment(a, b));
                }
            }
        }
    }
    [SnapKind::Node, SnapKind::Midpoint, SnapKind::Center, SnapKind::Edge]
        .into_iter()
        .find_map(|k| best[k as usize].map(|(_, q)| (k, q)))
}

impl AppState {
    /// Snaps a design point to the grid and the guides, as the settings say.
    /// Guides win over the grid; a part of another object wins over both.
    pub fn snap(&self, map: &ViewMap, p: Point) -> Point {
        self.snap_hit(map, p, &[]).at
    }

    /// As [`AppState::snap`], and with the object snap on, the point also
    /// lines up with the points `drawn` (the points of the object being
    /// drawn) when it is near their X or Y.
    pub fn snap_hit(&self, map: &ViewMap, p: Point, drawn: &[Point]) -> SnapHit {
        // The marks of a lesson are exact points (ADR 0256).
        if let Some(at) = self.lesson.as_ref().and_then(|l| l.exact(p, 1.0 / map.view.scale())) {
            return SnapHit {
                at,
                kind: None,
                align: [None; 2],
            };
        }
        let hit = self.snap_both(map, p, drawn);
        // The snap in one direction (ADR 0311): the other place is the one
        // of the pointer, so the point is not on the part it was near.
        let axes = self.settings.canvas.snap_axes;
        if axes == SnapAxes::Both || hit.at == p {
            return hit;
        }
        let rot = self.doc.design().rotation_transform();
        let (raw, v) = (rot.apply(p), rot.apply(hit.at));
        let (v, align) = match axes {
            SnapAxes::X => (Point::new(v.x, raw.y), [None, hit.align[1]]),
            _ => (Point::new(raw.x, v.y), [hit.align[0], None]),
        };
        SnapHit {
            at: rot.inverse().map_or(p, |i| i.apply(v)),
            kind: None,
            align,
        }
    }

    /// The snap in both directions (see [`AppState::snap_hit`]).
    fn snap_both(&self, map: &ViewMap, p: Point, drawn: &[Point]) -> SnapHit {
        let s = &self.settings;
        let d = self.doc.design();
        let tol = f64::from(s.snap_px) / map.view.scale();
        if s.snap_objects {
            // A part of an object that is not selected (a moved object does
            // not snap to itself, and the copy of a drag neither). Distances
            // do not change with the rotation.
            let copy = self.dragged_copy.as_deref().unwrap_or_default();
            let objs = d
                .objects()
                .iter()
                .filter(|o| !self.selection.contains(o.id) && !copy.contains(&o.id))
                .map(|o| &**o);
            if let Some((kind, q)) = object_snap(objs, p, tol) {
                return SnapHit {
                    at: q,
                    kind: Some(kind),
                    align: [None; 2],
                };
            }
        }
        let rot = d.rotation_transform();
        let raw = rot.apply(p);
        let inv = rot.inverse();
        let back = |q: Point| inv.map_or(q, |i| i.apply(q));
        if s.snap_guides
            && let Some((kind, q)) = crate::guides::snap_point(d, raw, tol)
        {
            return SnapHit {
                at: back(q),
                kind: Some(kind),
                align: [None; 2],
            };
        }
        let mut v = raw;
        if s.snap_grid {
            v = self.on_grid(v);
        }
        if s.snap_guides {
            for g in &d.guides {
                if g.vertical && (raw.x - g.pos).abs() <= tol {
                    v.x = g.pos;
                } else if !g.vertical && (raw.y - g.pos).abs() <= tol {
                    v.y = g.pos;
                }
            }
            if let Some(q) = crate::guides::snap_line(d, raw, tol, s.canvas.snap_axes) {
                v = q;
            }
        }
        let mut align = [None; 2];
        if s.snap_objects {
            let near = |f: fn(Point) -> f64| {
                drawn
                    .iter()
                    .map(|q| rot.apply(*q))
                    .map(|q| ((f(q) - f(raw)).abs(), q))
                    .filter(|(dist, _)| *dist <= tol)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, q)| q)
            };
            if let Some(q) = near(|q| q.y) {
                v.y = q.y;
                align[0] = Some(q);
            }
            if let Some(q) = near(|q| q.x) {
                v.x = q.x;
                align[1] = Some(q);
            }
        }
        SnapHit {
            at: back(v),
            kind: None,
            align: align.map(|a| a.map(back)),
        }
    }

    /// The hoop field, or the design extents if there is no hoop.
    pub fn hoop_box(&self) -> Option<BBox> {
        match &self.doc.design().hoop.selection {
            HoopSelection::Preset { .. } => self.hoop_outline(0.0).and_then(|p| p.control_bbox()),
            HoopSelection::OpenField => self.fit_box(),
        }
    }

    pub fn zoom_by(&mut self, factor: f64) {
        self.view.zoom = (self.view.zoom * factor).clamp(crate::canvas::MIN_ZOOM, crate::canvas::MAX_ZOOM);
    }

    /// Changes a setting and saves the settings file.
    pub fn set_settings(&mut self, mut s: Settings) {
        if s != self.settings {
            if s.simple_mode != self.settings.simple_mode {
                // The ribbon has other panels, and maybe not this tab.
                self.ribbon_widths.clear();
                if !crate::ribbon::RibbonTab::visible(s.simple_mode).contains(&s.ribbon_tab) {
                    s.ribbon_tab = crate::ribbon::RibbonTab::Digitize;
                }
            }
            crate::canvas::set_calibration(s.screen_calibration);
            if s.sew_times != self.settings.sew_times
                || s.density_limit != self.settings.density_limit
                || s.quiet_checks != self.settings.quiet_checks
                || s.thread_prices != self.settings.thread_prices
                || s.bobbin_shares != self.settings.bobbin_shares
                || s.needles != self.settings.needles
                || s.thread_stock != self.settings.thread_stock
            {
                // Design info shows the sew time (with the thread changes of
                // the needles), the places over the density limit and the cost
                // of the thread.
                self.info_cache = None;
            }
            let files = s.machine_files != self.settings.machine_files || s.needles != self.settings.needles;
            self.settings = s;
            self.settings_changed = true;
            if files {
                self.use_machine_files();
            }
        }
    }

    /// Writes the settings file if a setting changed: at the end of a drag,
    /// not in each frame of it.
    pub fn write_settings(&mut self) {
        if !std::mem::take(&mut self.settings_changed) || !self.save_settings {
            return;
        }
        match self.settings.save(&self.settings_saved) {
            Ok(()) => self.settings_saved = self.settings.clone(),
            Err(e) => self.message = crate::i18n::fill("Settings not saved: {}", &[&e]),
        }
    }
}

/// Steps for ruler labels, in display units.
const STEPS: [f64; 12] = [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0];

/// The smallest step (display units) whose screen size is at least `min_px`.
fn ruler_step(units: Units, scale: f64, min_px: f64) -> f64 {
    for base in [1.0, 10.0, 100.0] {
        for s in STEPS {
            if units.to_mm(s * base) * scale >= min_px {
                return s * base;
            }
        }
    }
    1000.0
}

/// Draws the rulers along the top and left edges. Labels are measured from the zero of
/// the rulers.
pub fn draw_rulers(painter: &egui::Painter, rect: Rect, st: &AppState, dark: bool) {
    if !st.settings.show_rulers {
        return;
    }
    let units = st.settings.units;
    let view = st.view;
    let scale = view.scale();
    let (bg, ink) = if dark {
        (Color32::from_gray(40), Color32::from_gray(180))
    } else {
        (Color32::from_gray(236), Color32::from_gray(70))
    };
    let top = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + RULER));
    let left = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + RULER, rect.max.y));
    painter.rect_filled(top, 0.0, bg);
    painter.rect_filled(left, 0.0, bg);
    let origin = st.ruler_origin();
    let step = ruler_step(units, scale, 60.0);
    let minor = step / 5.0;
    let font = FontId::monospace(9.0);
    let vis = view.visible(rect);
    let tick = |vertical_ruler: bool| {
        let (lo, hi, o) = if vertical_ruler {
            (vis.min.y, vis.max.y, origin.y)
        } else {
            (vis.min.x, vis.max.x, origin.x)
        };
        let (lo_u, hi_u) = (units.of_mm(lo - o), units.of_mm(hi - o));
        let mut k = (lo_u / minor).floor() as i64;
        while (k as f64) * minor <= hi_u {
            let u = k as f64 * minor;
            let mm = o + units.to_mm(u);
            let major = k.rem_euclid(5) == 0;
            let len = if major { RULER * 0.6 } else { RULER * 0.25 };
            if vertical_ruler {
                let y = view.to_screen(rect, Point::new(0.0, mm)).y;
                if y > rect.min.y + RULER {
                    painter.line_segment(
                        [Pos2::new(left.max.x - len, y), Pos2::new(left.max.x, y)],
                        Stroke::new(1.0, ink),
                    );
                    if major {
                        painter.text(
                            Pos2::new(left.min.x + 1.0, y + 1.0),
                            Align2::LEFT_TOP,
                            label(u),
                            font.clone(),
                            ink,
                        );
                    }
                }
            } else {
                let x = view.to_screen(rect, Point::new(mm, 0.0)).x;
                if x > rect.min.x + RULER {
                    painter.line_segment(
                        [Pos2::new(x, top.max.y - len), Pos2::new(x, top.max.y)],
                        Stroke::new(1.0, ink),
                    );
                    if major {
                        painter.text(
                            Pos2::new(x + 2.0, top.min.y),
                            Align2::LEFT_TOP,
                            label(u),
                            font.clone(),
                            ink,
                        );
                    }
                }
            }
            k += 1;
        }
    };
    tick(false);
    tick(true);
    painter.text(
        rect.min + Vec2::splat(2.0),
        Align2::LEFT_TOP,
        units.suffix(),
        FontId::proportional(9.0),
        ink,
    );
}

fn label(u: f64) -> String {
    let s = format!("{u:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Draws the grid with the spacing from the settings, from the zero of the
/// rulers.
pub fn draw_grid(painter: &egui::Painter, rect: Rect, st: &AppState, dark: bool) {
    let s = &st.settings;
    if !s.show_grid {
        return;
    }
    let view = st.view;
    let scale = view.scale();
    let major_every = s.grid_major.max(1);
    // Too dense to see: show only the major lines, or nothing.
    let lines = |mm: f64| {
        if mm <= 0.0 {
            None
        } else if mm * scale >= 6.0 {
            Some((mm, major_every))
        } else if mm * f64::from(major_every) * scale >= 6.0 {
            Some((mm * f64::from(major_every), 1))
        } else {
            None
        }
    };
    let (gx, gy) = st.grid_step();
    let (Some((step, every)), Some((step_y, every_y))) = (lines(gx), lines(gy)) else {
        return;
    };
    let (minor_c, major_c) = s.display.grid(dark);
    let o = st.ruler_origin();
    let vis = view.visible(rect);
    let mut k = ((vis.min.x - o.x) / step).floor() as i64;
    while o.x + k as f64 * step <= vis.max.x {
        let x = view.to_screen(rect, Point::new(o.x + k as f64 * step, 0.0)).x;
        let c = if k.rem_euclid(i64::from(every)) == 0 {
            major_c
        } else {
            minor_c
        };
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0, c),
        );
        k += 1;
    }
    let mut k = ((vis.min.y - o.y) / step_y).floor() as i64;
    while o.y + k as f64 * step_y <= vis.max.y {
        let y = view.to_screen(rect, Point::new(0.0, o.y + k as f64 * step_y)).y;
        let c = if k.rem_euclid(i64::from(every_y)) == 0 {
            major_c
        } else {
            minor_c
        };
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, c),
        );
        k += 1;
    }
}

fn in_top_ruler(rect: Rect, p: Pos2) -> bool {
    p.y < rect.min.y + RULER && p.x > rect.min.x + RULER
}

fn in_left_ruler(rect: Rect, p: Pos2) -> bool {
    p.x < rect.min.x + RULER && p.y > rect.min.y + RULER
}

/// The guide under `p` on the canvas that a drag can move (not locked).
fn guide_at(st: &AppState, rect: Rect, p: Pos2) -> Option<usize> {
    let distance = |g: &Guide| {
        if g.vertical {
            (st.view.to_screen(rect, Point::new(g.pos, 0.0)).x - p.x).abs()
        } else {
            (st.view.to_screen(rect, Point::new(0.0, g.pos)).y - p.y).abs()
        }
    };
    // The nearest guide in reach (a finger reaches farther, ADR 0186).
    st.doc
        .design()
        .guides
        .iter()
        .enumerate()
        .filter(|(_, g)| !g.style.locked)
        .map(|(i, g)| (i, distance(g)))
        .filter(|(_, d)| *d <= st.reach(GUIDE_HIT))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Rulers and guides: drag from a ruler to make a guide, drag a guide to
/// move it, drop it on a ruler to delete it. Returns `true` while this
/// input is in use, so the tool does not get it.
pub fn guide_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState) -> bool {
    let rect = response.rect;
    let view: CanvasView = st.view;
    if crate::canvas_options::corner_input(ui, response, st) {
        return true;
    }
    let on_ruler = |p: Pos2| st.settings.show_rulers && (in_top_ruler(rect, p) || in_left_ruler(rect, p));
    // A right click (a long press on a touch screen) on a ruler: the menu
    // of the guide of the marker there, else the menu of the ruler at that
    // place (a right click on a ruler is never a curve point).
    if response.secondary_clicked()
        && let Some(p) = response.interact_pointer_pos()
        && on_ruler(p)
    {
        use crate::guides::{CanvasMenu, MarkRef, RulerPick};
        st.guide_menu = Some(match crate::guides::marker_at(st, rect, p) {
            Some(i) => CanvasMenu::Mark(MarkRef::Guide(i)),
            None => {
                let mm = view.to_mm(rect, p);
                // The top ruler measures X: a guide there is vertical.
                let vertical = in_top_ruler(rect, p);
                CanvasMenu::Ruler(RulerPick {
                    vertical,
                    pos: if vertical { mm.x } else { mm.y },
                })
            }
        });
        return true;
    }
    // A double click on a marker: type the place of the guide.
    if response.double_clicked()
        && let Some(p) = response.interact_pointer_pos()
        && let Some(i) = crate::guides::marker_at(st, rect, p)
    {
        st.edit_guide(crate::guides::MarkRef::Guide(i));
        return true;
    }
    // A click on a ruler is not for the tool (it places no point there).
    if (response.clicked() || response.double_clicked()) && response.interact_pointer_pos().is_some_and(on_ruler) {
        return true;
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(o) = ui.input(|i| i.pointer.press_origin())
    {
        let marker = crate::guides::marker_at(st, rect, o);
        let locked = marker.is_some_and(|i| st.doc.design().guides[i].style.locked);
        let start = if locked {
            // A locked guide stays, and its marker makes no new guide.
            st.message = tr("The guide is locked. Right-click its marker to unlock it.").into();
            // A drag that moves nothing (no guide has this index).
            Some((Some(usize::MAX), false))
        } else if let Some(i) = marker {
            Some((Some(i), st.doc.design().guides[i].vertical))
        } else if st.settings.show_rulers && in_top_ruler(rect, o) {
            Some((None, false))
        } else if st.settings.show_rulers && in_left_ruler(rect, o) {
            Some((None, true))
        } else if matches!(st.tool, Tool::Select | Tool::Reshape) {
            guide_at(st, rect, o).map(|i| (Some(i), st.doc.design().guides[i].vertical))
        } else {
            None
        };
        if let Some((index, vertical)) = start {
            st.drag_counter += 1;
            let key = MergeKey::new(format!("guide-{}", st.drag_counter));
            let index = match index {
                Some(i) => i,
                None => {
                    let mm = view.to_mm(rect, o);
                    let pos = if vertical { mm.x } else { mm.y };
                    st.doc.edit_merged(tr("Add guide"), key.clone(), |d| {
                        d.guides.push(Guide::new(vertical, pos));
                        d.guides.len() - 1
                    })
                }
            };
            st.drag = Some(DragOp::Guide {
                index,
                key,
                marker: marker.is_some(),
            });
        }
    }
    let Some(DragOp::Guide { index, key, marker }) = st.drag.clone() else {
        // A guide under the pointer shows a move cursor.
        if let Some(p) = response.hover_pos()
            && let Some(i) = guide_at(st, rect, p)
            && matches!(st.tool, Tool::Select | Tool::Reshape)
        {
            let v = st.doc.design().guides[i].vertical;
            ui.ctx().set_cursor_icon(if v {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            });
        }
        return false;
    };
    if let Some(p) = response.interact_pointer_pos()
        && index < st.doc.design().guides.len()
    {
        let mm = view.to_mm(rect, p);
        st.doc.edit_merged(tr("Move guide"), key.clone(), |d| {
            if let Some(g) = d.guides.get_mut(index) {
                g.pos = if g.vertical { mm.x } else { mm.y };
            }
        });
    }
    if response.drag_stopped() {
        let drop = response.interact_pointer_pos();
        st.drag = None;
        // A guide dropped on a ruler goes; a marker moves along its ruler,
        // so it goes only off the canvas.
        let gone = |p: Pos2| !rect.contains(p) || (!marker && (in_top_ruler(rect, p) || in_left_ruler(rect, p)));
        if let Some(p) = drop
            && index < st.doc.design().guides.len()
            && gone(p)
        {
            st.doc.edit_merged(tr("Delete guide"), key, |d| {
                if index < d.guides.len() {
                    d.guides.remove(index);
                }
            });
        }
        st.doc.end_merge();
    }
    true
}

/// The Measure tool: drag to measure a distance and an angle.
pub fn measure_input(response: &egui::Response, st: &mut AppState, map: &ViewMap) {
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(p) = response.ctx.input(|i| i.pointer.press_origin())
    {
        let a = st.snap(map, map.to_design(p));
        st.measure = Some((a, a));
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && let (Some(p), Some((a, _))) = (response.interact_pointer_pos(), st.measure)
    {
        let b = st.snap(map, map.to_design(p));
        st.measure = Some((a, b));
        st.message = measure_text(st.settings.units, a, b);
    }
}

pub fn measure_text(units: Units, a: Point, b: Point) -> String {
    let d = b - a;
    // Screen angle: 0° is to the right, positive is counterclockwise on screen (Y down).
    let angle = math::to_degrees(math::atan2(-d.y, d.x));
    format!(
        "{}  (dx {}, dy {}, {:.1}°)",
        units.fmt(d.length()),
        units.fmt(d.x.abs()),
        units.fmt(d.y.abs()),
        angle
    )
}

pub fn draw_measure(painter: &egui::Painter, map: &ViewMap, st: &AppState, color: Color32, text_bg: Color32) {
    let Some((a, b)) = st.measure else { return };
    let (sa, sb) = (map.to_screen(a), map.to_screen(b));
    painter.line_segment([sa, sb], Stroke::new(1.5, color));
    for p in [sa, sb] {
        painter.circle_stroke(p, 3.0, Stroke::new(1.5, color));
    }
    let text = measure_text(st.settings.units, a, b);
    let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), color);
    let pos = sb + Vec2::new(10.0, 10.0);
    painter.rect_filled(Rect::from_min_size(pos, galley.size()).expand(3.0), 3.0, text_bg);
    painter.galley(pos, galley, color);
}

/// The Zoom tool: drag a box to zoom to it; click to zoom in, Shift+click to zoom out.
pub fn zoom_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState) {
    let rect = response.rect;
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(o) = ui.input(|i| i.pointer.press_origin())
    {
        st.drag = Some(DragOp::Marquee {
            start: o,
            current: o,
            additive: false,
        });
    }
    if let (Some(DragOp::Marquee { current, .. }), Some(p)) = (&mut st.drag, response.interact_pointer_pos()) {
        *current = p;
    }
    if response.drag_stopped()
        && let Some(DragOp::Marquee { start, current, .. }) = st.drag.take()
    {
        let (a, b) = (st.view.to_mm(rect, start), st.view.to_mm(rect, current));
        if let Some(bb) = BBox::from_points([a, b])
            && bb.width().max(bb.height()) * st.view.scale() > 4.0
        {
            if st.picture_area_waits() {
                return st.end_picture_area(Some(bb));
            }
            st.push_view();
            st.view.fit(rect, bb);
        }
    }
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        if st.picture_area_waits() {
            return;
        }
        let f = if ui.input(|i| i.modifiers.shift) { 0.5 } else { 2.0 };
        st.push_view();
        st.view.zoom_at(rect, p, f);
    }
}

/// The pages of the Options window (ADR 0255).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OptionPage {
    #[default]
    Look,
    Units,
    Mouse,
    Files,
    Editing,
    Checks,
}

/// The controls of a row of the Options: next to each other, or one under the
/// other on a phone.
pub fn side_by_side(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    if crate::kit::on_phone(ui.ctx()) {
        ui.vertical(add);
    } else {
        ui.horizontal(add);
    }
}

/// The Options window.
pub fn options_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.show_options {
        return;
    }
    let mut s = st.settings.clone();
    let mut open = true;
    let mut check_updates = false;
    crate::kit::Window::new(tr("Options")).id(egui::Id::new("Options"))
        .open(&mut open)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        // In the middle, so the window is not over the File button.
        .default_pos(ctx.content_rect().center())
        .fit_screen(ctx)
        .show(ctx, |ui| {
            // One width for all pages; a long page scrolls on a small screen.
            ui.set_width(520.0_f32.min(ctx.content_rect().width() - 40.0));
            crate::kit::choice(
                ui,
                &mut st.options_page,
                &[
                    (OptionPage::Look, tr("Look"), ""),
                    (OptionPage::Units, tr("Units and grid"), ""),
                    (OptionPage::Mouse, tr("Mouse and keys"), ""),
                    (OptionPage::Files, tr("Files and backup"), ""),
                    (OptionPage::Editing, tr("Editing"), ""),
                    (OptionPage::Checks, tr("Checks and prices"), ""),
                ],
            );
            ui.add_space(8.0);
            let height = (ctx.content_rect().height() - 220.0).max(160.0);
            // On a phone a long row of a translation scrolls to the side.
            let phone = crate::kit::on_phone(ctx);
            egui::ScrollArea::new([phone, true]).max_height(height).auto_shrink([false, true]).show(ui, |ui| {
            match st.options_page {
                OptionPage::Look => {
                    egui::Grid::new("options_look")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                    ui.label(tr("Appearance"));
                    side_by_side(ui, |ui| {
                        crate::kit::choice(
                            ui,
                            &mut s.dark_mode,
                            &[
                                (true, tr("Dark theme"), ""),
                                (false, tr("Light theme"), ""),
                            ],
                        );
                        ui.checkbox(&mut s.high_contrast, tr("High contrast"))
                            .on_hover_text(tr("Black and white panels with strong lines, for low vision."));
                    });
                    ui.end_row();
                    ui.label(tr("Text size"));
                    egui::ComboBox::from_id_salt("text_scale")
                        .selected_text(format!("{:.0} %", s.text_scale * 100.0))
                        .show_ui(ui, |ui| {
                            for k in TEXT_SCALES {
                                ui.selectable_value(&mut s.text_scale, k, format!("{:.0} %", k * 100.0));
                            }
                        })
                        .response
                        .on_hover_text(tr("The size of all text and buttons. Ctrl+Plus and Ctrl+Minus change it too."));
                    ui.end_row();
                    ui.label(tr("Language"));
                    let name = |code: &str| {
                        crate::i18n::languages()
                            .iter()
                            .find(|l| l.code == code)
                            .map_or_else(|| "English".to_string(), |l| l.name.clone())
                    };
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(name(&s.language))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.language, "en".to_string(), tr("English"));
                            for l in crate::i18n::languages() {
                                ui.selectable_value(&mut s.language, l.code.clone(), l.name.as_str());
                            }
                        });
                    ui.end_row();
                    ui.label(tr("Tools"));
                    side_by_side(ui, |ui| {
                        // The explanation is a tooltip: in a translation it
                        // made the window much wider.
                        crate::kit::choice(
                            ui,
                            &mut s.simple_mode,
                            &[
                                (false, tr("All tools"), ""),
                                (true, tr("Simple Mode"), tr("Fewer tools and larger buttons.")),
                            ],
                        );
                    });
                    ui.end_row();
                    ui.label(tr("Panels"));
                    let (_, label, tip) = crate::ribbon::Cmd::ResetPanels.meta();
                    if ui.button(label).on_hover_text(tip).clicked() {
                        st.run(crate::ribbon::Cmd::ResetPanels, ctx);
                    }
                    ui.end_row();
                        });
                    ui.separator();
                    crate::viewtools::display_colors_ui(ui, &mut s.display);
                }
                OptionPage::Units => {
                    egui::Grid::new("options_units")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                    ui.label(tr("Units"));
                    side_by_side(ui, |ui| {
                        crate::kit::choice(
                            ui,
                            &mut s.units,
                            &[
                                (Units::Mm, tr("Millimeters"), ""),
                                (Units::Inch, tr("Inches"), ""),
                            ],
                        );
                    });
                    ui.end_row();
                    ui.label(tr("Grid"));
                    side_by_side(ui, |ui| {
                        ui.checkbox(&mut s.show_grid, tr("Show"));
                        ui.checkbox(&mut s.snap_grid, tr("Snap to grid"));
                    });
                    ui.end_row();
                    crate::canvas_options::grid_rows(ui, &mut s);
                    ui.label(tr("Major line every"));
                    ui.add(drag(&mut s.grid_major).range(1..=20).clamp_existing_to_range(false).suffix(format!(" {}", tr("lines"))));
                    ui.end_row();
                    ui.label(tr("Rulers and guides"));
                    side_by_side(ui, |ui| {
                        ui.checkbox(&mut s.show_rulers, tr("Show rulers"));
                        ui.checkbox(&mut s.snap_guides, tr("Snap to guides"));
                    });
                    ui.end_row();
                    ui.label(tr("Snap distance"));
                    ui.add(drag(&mut s.snap_px).range(2.0..=30.0).clamp_existing_to_range(false).suffix(" px"));
                    ui.end_row();
                    ui.label(tr("Hoop safety margin"));
                    let mut m = st.margin_mm;
                    if length_value(ui, &mut m, s.units, 0.0, 30.0).changed() {
                        st.margin_mm = m;
                    }
                    ui.end_row();
                        });
                    ui.separator();
                    crate::setup::calibration_ui(ui, &mut s);
                }
                OptionPage::Mouse => {
                    egui::Grid::new("options_mouse")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                    ui.label(tr("Pan"));
                    ui.checkbox(&mut s.endless_pan, tr("Endless pan"))
                        .on_hover_text(tr(
                            "During a pan with the middle or right button, the pointer goes to the other side of the canvas at an edge, so the pan does not stop.",
                        ));
                    ui.end_row();
                    crate::canvas_options::mouse_rows(ui, &mut s);
                    ui.label(tr("Number fields"));
                    ui.checkbox(&mut s.wheel_fields, tr("Mouse wheel changes the value"))
                        .on_hover_text(tr(
                            "Turn the mouse wheel on a number field or a slider to change its value by one step for each notch (Shift: smaller steps). A scroll of the panel goes on over the fields.",
                        ));
                    ui.end_row();
                    ui.label(tr("Arrow key nudge"));
                    length_value(ui, &mut s.nudge_mm, s.units, 0.1, 50.0);
                    ui.end_row();
                    ui.label(tr("Shift + arrow nudge"));
                    length_value(ui, &mut s.nudge_large_mm, s.units, 0.1, 100.0);
                    ui.end_row();
                    ui.label(tr("Keyboard"));
                    let cmd = crate::ribbon::Cmd::ChangeShortcuts;
                    if ui.button(cmd.button_text()).on_hover_text(cmd.meta().2).clicked() {
                        st.shortcuts_window.draft = None;
                        st.toggle_shortcuts();
                    }
                    ui.end_row();
                        });
                    side_by_side(ui, |ui| {
                        ui.label(tr("Zoom in and out by"));
                        let names = crate::viewtools::ZOOM_STEPS.map(|f| (f, format!("{f}×")));
                        let all: Vec<_> = names.iter().map(|(f, name)| (*f, name.as_str(), "")).collect();
                        crate::kit::choice(ui, &mut s.zoom_step, &all);
                    });
                }
                OptionPage::Files => {
                    egui::Grid::new("options_files")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                    ui.label(tr("Machine files"));
                    ui.checkbox(&mut s.recognize_on_open, tr("Recognize objects when a file opens"))
                        .on_hover_text(tr(
                            "Open makes running objects, satin columns and fills of the stitches of a machine file at once, as Artwork > Convert > Recognize Objects does. Off: the file opens as stitch objects.",
                        ));
                    ui.end_row();
                    ui.label(tr("Open tabs"));
                    ui.checkbox(&mut s.restore_tabs, tr("Open them again at the next start"))
                        .on_hover_text(tr(
                            "Quit keeps the open designs with their changes that are not saved, and asks nothing. The next start opens them again.",
                        ));
                    ui.end_row();
                    ui.label(tr("Files"));
                    ui.checkbox(&mut s.one_program, tr("Open in the program that runs"))
                        .on_hover_text(tr(
                            "A file that you open while the program runs (a double-click, Open with) opens in a tab of that program. The command line option --new-window starts a second program.",
                        ));
                    ui.end_row();
                    ui.label(tr("Automatic backup"));
                    ui.add(
                        drag(&mut s.backup_minutes)
                            .range(0..=60).clamp_existing_to_range(false)
                            .custom_formatter(|v, _| {
                                if v < 0.5 {
                                    tr("off").into()
                                } else {
                                    crate::i18n::fill("every {} min", &[&format!("{v:.0}")])
                                }
                            }),
                    )
                    .on_hover_text(tr("Designs with unsaved changes are saved to a backup folder. After a crash the app offers to recover them."));
                    ui.end_row();
                    ui.label(tr("New versions"));
                    side_by_side(ui, |ui| {
                        let mut auto = s.updates.auto == Some(true);
                        if crate::update::CHECK_AT_START
                            && ui
                            .checkbox(&mut auto, tr("Check at the start"))
                            .on_hover_text(crate::update::what_it_does())
                            .changed()
                        {
                            s.updates.auto = Some(auto);
                        }
                        check_updates = ui
                            .button(tr("Check Now"))
                            .on_hover_text(tr("Look for a new version now."))
                            .clicked();
                    });
                    ui.end_row();
                        });
                }
                OptionPage::Editing => {
                    let units = s.units;
                    crate::editing::options_ui(ui, &mut s.editing, units);
                }
                OptionPage::Checks => {
                    crate::canvas_options::warnings_ui(ui, &mut s.quiet_checks);
                    ui.separator();
                    crate::density::options_ui(ui, &mut s);
                    ui.separator();
                    crate::checks::options_ui(ui, &mut s);
                }
            }
            });
            ui.separator();
            // Wrapped: the note is long in a translation.
            ui.horizontal_wrapped(|ui| {
                let reset = ui.button(tr("Reset to defaults")).on_hover_text(tr(
                    "Your keyboard shortcuts stay: Change Shortcuts has the standard keys.",
                ));
                if reset.clicked() {
                    s = s.reset();
                }
                ui.weak(tr("Changes apply at once and are saved for the next start."));
            });
        });
    // A language chosen here wins over `--lang`.
    if s.language != st.settings.language {
        st.lang_override = None;
    }
    st.set_settings(s);
    if check_updates {
        st.check_updates_now(ctx);
    }
    if !open {
        st.show_options = false;
    }
}

/// Edits one length default; returns the new value.
fn bar_length(ui: &mut egui::Ui, label: &str, mm: f64, units: Units, min: f64, max: f64) -> f64 {
    let mut v = mm;
    ui.label(label);
    length_value(ui, &mut v, units, min, max);
    v
}

/// A length setting of new objects with its plain-language word.
fn bar_param(
    ui: &mut egui::Ui,
    label: &str,
    mm: f64,
    units: Units,
    range: (f64, f64),
    word: (fn(f64) -> &'static str, &str),
) -> f64 {
    let v = bar_length(ui, label, mm, units, range.0, range.1);
    ui.weak(word.0(v)).on_hover_text(word.1);
    v
}

/// The width of the property bar from which the Snap buttons are not a menu.
const SNAP_BUTTONS_FROM: f32 = 900.0;

/// The property bar: the settings of the active tool, for new objects.
/// The stitch settings are the current properties of the design; a change
/// is an undo step.
pub fn property_bar(ui: &mut egui::Ui, st: &mut AppState) {
    use crate::words;
    let mut s = st.settings.clone();
    let mut cur = st.doc.design().current.clone();
    let u = s.units;
    // While the window of new lettering is open, the font and the height
    // here are the ones of the window.
    let mut letter = match &st.lettering_dialog {
        Some(d) if d.edit.is_none() => (d.font.clone(), d.height_mm),
        _ => (st.letter_font.clone(), st.letter_height),
    };
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // The Snap buttons stay at the right end, so they do not move with
        // the tool (ADR 0255). From the right to the left.
        // On a small screen they are one menu, so the fields have the room.
        let small = ui.available_width() < SNAP_BUTTONS_FROM;
        let snap = |ui: &mut egui::Ui, s: &mut Settings| {
            ui.toggle_value(&mut s.snap_objects, tr("Snap to objects"))
                .on_hover_text(tr("Points snap to the nodes, midpoints, centers and edges of other objects, and line up with the points that you placed."));
            ui.toggle_value(&mut s.snap_guides, tr("Snap to guides"))
                .on_hover_text(tr("Points snap to guides. Drag from a ruler to add a guide."));
            ui.toggle_value(&mut s.snap_grid, tr("Snap to grid"))
                .on_hover_text(tr("Points snap to the grid"));
        };
        if small {
            let menu = ui.menu_button(egui_phosphor::regular::MAGNET, |ui| snap(ui, &mut s));
            crate::a11y::named(menu.response, tr("Snap")).on_hover_text(tr("Snap"));
        } else {
            snap(ui, &mut s);
        }
        ui.separator();
        egui::ScrollArea::horizontal().id_salt("property_bar").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.strong(st.tool.label());
        ui.separator();
        let d = &mut s.defaults;
        let p = &mut cur;
        match st.tool {
            Tool::Select | Tool::Reshape => selection_fields(ui, st),
            Tool::EditStones => crate::stone_edit::bar(ui, st),
            t @ (Tool::Stone | Tool::StoneRun | Tool::StoneFill) => {
                crate::bling::bar(
                    ui,
                    &mut d.stone,
                    &mut s.my_stones,
                    &mut d.stone_gap_mm,
                    &mut d.stone_fill,
                    t,
                );
                crate::bling::clearance_ui(ui, &mut s.output.stone_clearance_mm);
            }
            t @ (Tool::CrossStitch
            | Tool::CrossErase
            | Tool::Backstitch
            | Tool::CrossShape
            | Tool::CrossFlood
            | Tool::CrossBlock
            | Tool::CrossText) => {
                let selected = st.selected_cross_mm();
                crate::cross_draw::bar(ui, st);
                crate::cross_draw::lock_menu(ui, st);
                crate::cross::bar(ui, &mut st.cross, &mut d.cross_cell_mm, t, selected);
            }
            Tool::Measure => {
                ui.label(tr("Drag to measure. Snap to grid and guides applies."));
            }
            Tool::DirectionLine => {
                ui.label(tr("Stitch angle to the line")).on_hover_text(tr(
                    "90°: the stitches go square across the line. Other angles slant them.",
                ));
                ui.add(
                    drag(&mut d.direction_angle_deg)
                        .range(1.0..=179.0)
                        .clamp_existing_to_range(false)
                        .suffix("°"),
                );
            }
            Tool::PatternLayout => {
                if st.layout_object().is_none() {
                    ui.label(tr("Select one object whose pattern has a center: for example a spiral, radial or offset fill."));
                }
                selection_fields(ui, st);
            }
            Tool::PlaceMotif => crate::motif_ui::bar(ui, &mut st.motifs_window.place),
            Tool::Zoom => {
                ui.label(tr("Drag a box to zoom to it. Click: zoom in. Shift+click: zoom out."));
            }
            t if t.makes_running() || t == Tool::SmartDraw => {
                p.running.stitch_length_mm = bar_param(
                    ui,
                    tr("Stitch length"),
                    p.running.stitch_length_mm,
                    u,
                    (0.5, 12.0),
                    (words::length, tr(words::LENGTH_HELP)),
                );
                crate::draw::run_type_combo(ui, &mut p.running);
            }
            Tool::Applique => {
                p.applique.cover_width_mm = bar_length(ui, tr("Cover width"), p.applique.cover_width_mm, u, 1.0, 8.0);
                if p.applique.cover_edge.is_none() {
                    p.applique.cover_satin.spacing_mm = bar_param(
                    ui,
                    tr("Density"),
                    p.applique.cover_satin.spacing_mm,
                    u,
                    (0.2, 1.5),
                    (words::density, tr(words::DENSITY_HELP)),
                );
                }
                ui.checkbox(&mut p.applique.placement, tr("Placement line"));
                ui.checkbox(&mut p.applique.trim_stop, tr("Stop to cut"));
            }
            Tool::Sections => {
                if let Some(next) = crate::sections::combo(ui, d.section) {
                    st.draw.end_section(d);
                    d.section = next;
                }
                if d.section.is_column() {
                    d.column_width_mm = bar_length(ui, tr("Width"), d.column_width_mm, u, 0.5, 15.0);
                    crate::sections::side_combo(ui, &mut d.column_side);
                }
            }
            Tool::LibraryShape => {
                ui.label(tr(d.library.shape.name()));
                crate::shapes_window::make_combo(ui, &mut d.library.make);
                if d.library.make == emb_model::shape_library::ShapeMake::Column {
                    d.column_width_mm = bar_length(ui, tr("Width"), d.column_width_mm, u, 0.5, 15.0);
                }
            }
            t if t.makes_satin() => {
                p.satin.spacing_mm = bar_param(
                    ui,
                    tr("Density"),
                    p.satin.spacing_mm,
                    u,
                    (0.2, 1.5),
                    (words::density, tr(words::DENSITY_HELP)),
                );
                if matches!(t, Tool::ColumnC | Tool::Ring) {
                    d.column_width_mm = bar_length(ui, tr("Width"), d.column_width_mm, u, 0.5, 15.0);
                }
                if t == Tool::ColumnC {
                    crate::sections::side_combo(ui, &mut d.column_side);
                    crate::stitch_control::corner_combo(ui, &mut d.column_corner);
                }
                crate::panels::underlay_combo(ui, "bar_satin_underlay", &mut p.satin.underlay, None);
            }
            Tool::Lettering => {
                crate::lettering::font_picker(ui, st, &mut letter.0, "bar");
                letter.1 = bar_length(ui, tr("Height"), letter.1, u, 2.0, 300.0);
            }
            t if !t.makes_fill() => {}
            t => {
                p.fill.spacing_mm = bar_param(
                    ui,
                    tr("Density"),
                    p.fill.spacing_mm,
                    u,
                    (0.2, 1.5),
                    (words::density, tr(words::DENSITY_HELP)),
                );
                p.fill.stitch_length_mm = bar_param(
                    ui,
                    tr("Stitch length"),
                    p.fill.stitch_length_mm,
                    u,
                    (1.0, 7.0),
                    (words::length, tr(words::LENGTH_HELP)),
                );
                ui.label(tr("Angle")).on_hover_text(tr(words::ANGLE_HELP));
                ui.add(
                    drag(&mut p.fill.angle_deg)
                        .range(0.0..=179.0)
                        .clamp_existing_to_range(false)
                        .suffix("°"),
                );
                crate::panels::underlay_combo(ui, "bar_fill_underlay", &mut p.fill.underlay, None);
                if t == Tool::RoundRect {
                    d.corner_radius_mm = bar_length(ui, tr("Corner Radius"), d.corner_radius_mm, u, 0.0, 100.0);
                }
                if t == Tool::Star {
                    ui.label(tr("Points"));
                    ui.add(
                        drag(&mut d.star_points)
                            .range(3..=24)
                            .clamp_existing_to_range(false),
                    );
                }
            }
        }
        });
        });
        });
    });
    match &mut st.lettering_dialog {
        Some(d) if d.edit.is_none() => (d.font, d.height_mm) = letter,
        _ => (st.letter_font, st.letter_height) = letter,
    }
    st.set_settings(s);
    if cur != st.doc.design().current {
        st.doc.edit_merged(
            tr("Change current properties"),
            MergeKey::new("current-properties"),
            |d| d.current = cur,
        );
        if !ui.input(|i| i.pointer.any_down()) {
            st.doc.end_merge();
        }
    }
}

/// Position and size of the selection, in the property bar: the same
/// fields as in Object Properties (ADR 0255).
fn selection_fields(ui: &mut egui::Ui, st: &mut AppState) {
    let ids = st.selection.ids().to_vec();
    if st.doc.design().bbox_of(&ids).is_none() {
        ui.weak(tr("Nothing selected"));
        return;
    }
    crate::panels::box_fields(ui, st, &ids, true);
    ui.weak(crate::i18n::fill("({} selected)", &[&(ids.len())]));
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Modifiers, PointerButton};

    use super::*;
    use crate::test_util::Harness;

    #[test]
    fn units_format_and_parse() {
        assert_eq!(Units::Mm.fmt(12.345), "12.3 mm");
        assert_eq!(Units::Inch.fmt(25.4), "1.000 in");
        assert!((Units::Inch.to_mm(2.0) - 50.8).abs() < 1e-12);
        assert_eq!(label(2.50), "2.5");
        assert_eq!(label(10.0), "10");
    }

    #[test]
    fn typed_lengths_take_their_units() {
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
        let (mm, inch) = (Units::Mm, Units::Inch);
        assert!(near(parse_length("12.5", mm), 12.5));
        assert!(near(parse_length("12,5", mm), 12.5));
        assert!(near(parse_length("2", inch), 50.8));
        assert!(near(parse_length("2 in", mm), 50.8));
        assert!(near(parse_length("2in", mm), 50.8));
        assert!(near(parse_length("2\"", mm), 50.8));
        assert!(near(parse_length("1 1/2 in", mm), 38.1));
        assert!(near(parse_length("1-1/2\"", mm), 38.1));
        assert!(near(parse_length("3/4 in", mm), 19.05));
        assert!(near(parse_length("25.4 mm", inch), 25.4));
        assert!(near(parse_length("3 cm", inch), 30.0));
        assert!(near(parse_length("1 ft", mm), 304.8));
        assert!(near(parse_length("2 in + 3 mm", mm), 53.8));
        assert!(
            near(parse_length("2 + 3 mm", inch), 53.8),
            "a number in a sum takes the units"
        );
        assert!(near(parse_length("120/4", mm), 30.0));
        assert!(near(parse_length("2 x 3 in", mm), 152.4));
        assert!(near(parse_length("(10 + 5) * 2", mm), 30.0));
        assert!(near(parse_length("-5", mm), -5.0));
        assert!(near(parse_length(" 4 IN ", mm), 101.6));
        for bad in ["", "abc", "2 parsecs", "1/0", "2 in in", "(3", "3 in * 2 in"] {
            assert_eq!(parse_length(bad, mm), None, "{bad}");
        }
        assert!(near(parse_number("45°"), 45.0));
        assert!(near(parse_number("90/2"), 45.0));
        assert_eq!(parse_number("2 in"), None);
        // A field takes each typed character: no metres and no feet, the
        // start of "mm" and "''" (the audit of 2026-12-08: a Backspace in
        // "50.0 mm" made the value 50 m for a moment).
        assert_eq!(parse_length_field("50.0 m", mm), None);
        assert_eq!(parse_length_field("2'", mm), None);
        assert!(near(parse_length_field("2''", mm), 50.8));
        assert!(near(parse_length_field("50.0 mm", inch), 50.0));
        assert!(near(parse_length("50.0 m", mm), 50_000.0));
        // Thousands in groups of three digits (English and Japanese), as in
        // the other number fields.
        assert!(near(parse_length_field("1,200 mm", mm), 1200.0));
        assert!(near(parse_length("1,234.5", mm), 1234.5));
        assert!(near(parse_length("1,5 in", mm), 38.1));
        // Deep nesting: no overflow of the stack.
        assert_eq!(parse_length(&"(".repeat(100_000), mm), None);
        assert_eq!(parse_length(&"-".repeat(100_000), mm), None);
    }

    #[test]
    fn number_fields_take_a_decimal_comma() {
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
        for (text, v) in [
            ("0,4", 0.4),
            ("0.4", 0.4),
            (" 12,5 ", 12.5),
            ("-0,25", -0.25),
            ("−3", -3.0),
            ("1,5 + 2", 3.5),
            ("45,5°", 45.5),
            ("7", 7.0),
        ] {
            assert!(near(parse_field(text, false), v), "{text}");
        }
        // A field of whole numbers: the thousands in groups.
        for (text, v) in [
            ("1,000", 1000.0),
            ("1.000", 1000.0),
            ("12 500", 12500.0),
            ("-2,000,000", -2e6),
            ("850", 850.0),
            ("3,5", 3.5),
        ] {
            assert!(near(parse_field(text, true), v), "{text}");
        }
        for bad in ["", "abc", "1,2,3x", "2 in"] {
            assert_eq!(parse_field(bad, false), None, "{bad}");
        }
        // Full-width digits and signs (a Japanese input method).
        for (text, v) in [("１，５", 1.5), ("１．５", 1.5), ("－３", -3.0), ("２０　＋　５", 25.0)] {
            assert!(near(parse_field(text, false), v), "{text}");
        }
        assert!(near(parse_length("－３", Units::Mm), -3.0));
        // A field of decimal numbers: commas between groups of three digits
        // are thousands in English and Japanese, a decimal comma in German
        // and Spanish.
        for (lang, five_thousand, one_two_five) in [
            ("en", 5000.0, 1250.0),
            ("ja", 5000.0, 1250.0),
            ("de", 5.0, 1.25),
            ("es", 5.0, 1.25),
        ] {
            crate::i18n::set_language(lang);
            assert!(near(parse_field("5,000", false), five_thousand), "{lang}");
            assert!(near(parse_field("1,250", false), one_two_five), "{lang}");
            assert!(near(parse_field("0,4", false), 0.4), "{lang}");
            assert!(near(parse_field("12,5", false), 12.5), "{lang}");
        }
        crate::i18n::set_language("en");
    }

    /// A number typed with a decimal comma into a field of the program gets
    /// its value (a click starts the edit, Enter ends it).
    #[test]
    fn a_typed_decimal_comma_sets_the_field() {
        let ctx = crate::test_util::ready_context();
        let mut v = 0.0f64;
        // One frame; gives the place of the field.
        let frame = |events: Vec<egui::Event>, v: &mut f64| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            let mut rect = egui::Rect::NOTHING;
            let mut out = ctx.run_ui(raw, |ui| {
                rect = ui.add(drag(v).range(0.0..=10.0)).rect;
            });
            out.textures_delta.clear();
            rect
        };
        let at = frame(Vec::new(), &mut v).center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at), button(true)], &mut v);
        frame(vec![button(false)], &mut v);
        frame(vec![egui::Event::Text("2,5".into())], &mut v);
        frame(
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            &mut v,
        );
        frame(Vec::new(), &mut v);
        assert!((v - 2.5).abs() < 1e-9, "{v}");
    }

    /// All number fields and sliders of the program take a decimal comma:
    /// they go through `drag` and `slider` (the decimal comma of 2026-11-24
    /// was in the fields of Object Properties only).
    #[test]
    fn all_number_fields_go_through_the_parser() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut all = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut found = Vec::new();
        for f in &all {
            let text = std::fs::read_to_string(f).unwrap();
            let allowed = usize::from(f.ends_with("workspace.rs"));
            for pat in [concat!("DragValue", "::new("), concat!("Slider", "::new(")] {
                let n = text.matches(pat).count();
                if n > allowed {
                    found.push(format!("{}: {n} × {pat}", f.display()));
                }
            }
        }
        assert!(found.is_empty(), "use workspace::drag or workspace::slider: {found:?}");
    }

    /// A slider of a length gets its decimals from `length_decimals` or
    /// `unit_decimals`, not from `fixed_decimals` or `max_decimals`: a
    /// slider rounds its value to those decimals in mm, so a typed 1 in
    /// became 25 mm (the audit of 2026-12-08).
    #[test]
    fn length_sliders_round_in_the_shown_units() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut all = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut found = Vec::new();
        for f in &all {
            let text = std::fs::read_to_string(f).unwrap();
            for (at, _) in text.match_indices(concat!("slider", "(")) {
                // The statement of the slider: to the next semicolon.
                let rest = &text[at..];
                let statement = &rest[..rest.find(';').unwrap_or(rest.len())];
                let length = statement.contains(concat!(".length", "()")) || statement.contains(concat!(".unit", "("));
                let rounds = statement.contains(concat!("fixed_decimals", "("))
                    || statement.contains(concat!("max_decimals", "("));
                if length && rounds {
                    let line = text[..at].lines().count();
                    found.push(format!("{}:{line}", f.display()));
                }
            }
        }
        assert!(found.is_empty(), "use length_decimals or unit_decimals: {found:?}");
    }

    /// A length slider takes a typed length and rounds it in the units
    /// that it shows: whole mm in mm, 0.01 mm in inches, so 1 in stays
    /// 25.4 mm (the audit of 2026-12-08: it became 25 mm). A click into its
    /// field and out again keeps the value.
    #[test]
    fn a_length_slider_keeps_a_typed_inch() {
        let ctx = crate::test_util::ready_context();
        // One frame of a slider of `v` (mm); gives the place of its text.
        let frame = |events: Vec<egui::Event>, v: &mut f64| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                ui.add(
                    slider(v, 6.0..=80.0)
                        .clamping(egui::SliderClamping::Edits)
                        .length_decimals(0),
                );
            });
            out.textures_delta.clear();
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.rect.translate(t.pos.to_vec2())),
                    _ => None,
                })
                .unwrap_or(egui::Rect::NOTHING)
        };
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for (units, typed, want_mm) in [
            (Units::Mm, "25.4", 25.0),
            (Units::Mm, "1 in", 25.0),
            (Units::Inch, "1", 25.4),
            (Units::Inch, "1.25", 31.75),
        ] {
            set_units(units);
            let mut v = 10.0;
            // Type the value, then click into the field and out again.
            for text in [Some(typed), None] {
                let at = frame(Vec::new(), &mut v).center();
                let button = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(vec![egui::Event::PointerMoved(at), button(true)], &mut v);
                frame(vec![button(false)], &mut v);
                if let Some(text) = text {
                    frame(vec![egui::Event::Text(text.into())], &mut v);
                }
                frame(vec![enter.clone()], &mut v);
                frame(Vec::new(), &mut v);
                assert!((v - want_mm).abs() < 1e-9, "{units:?} {typed}: {v}");
            }
        }
        set_units(Units::Mm);
    }

    /// The texts of lengths in the two units: mm as before, inches with two
    /// decimals more (ADR 0187).
    #[test]
    fn lengths_show_in_the_units() {
        let (mm, inch) = (Units::Mm, Units::Inch);
        assert_eq!(mm.fmt_dec(2.5, 1), "2.5 mm");
        assert_eq!(inch.fmt_dec(25.4, 1), "1.000 in");
        assert_eq!(mm.fmt_dec(0.4, 2), "0.40 mm");
        assert_eq!(inch.fmt_dec(0.4, 2), "0.0157 in");
        assert_eq!(mm.fmt_size(100.0, 80.4, 0), "100 × 80 mm");
        assert_eq!(inch.fmt_size(101.6, 50.8, 0), "4.00 × 2.00 in");
        assert_eq!(mm.fmt_size_plain(100.0, 80.5), "100 × 80.5 mm");
        assert_eq!(inch.fmt_size_plain(101.6, 80.0), "4 × 3.1496 in");
        assert_eq!(mm.fmt_range(4.0, 80.0, 0), "4–80 mm");
        assert_eq!(inch.fmt_range(25.4, 76.2, 0), "1.00–3.00 in");
        assert_eq!(mm.fmt_area(12.34), "12.3 mm²");
        assert_eq!(inch.fmt_area(645.16), "1.0000 in²");
        // The decimals of a field: as many as the value needs, in a range.
        assert_eq!(field_text(mm, 2.5, 1..=3), "2.5 mm");
        assert_eq!(field_text(inch, 2.54, 1..=3), "0.100 in");
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
        assert!(near(parse_area("12,5", mm), 12.5));
        assert!(near(parse_area("1", inch), 645.16));
        assert!(near(parse_area("20 mm²", inch), 20.0));
        assert!(near(parse_area("1 in2", mm), 645.16));
        assert_eq!(parse_area("2 cm", mm), None);
    }

    /// A length field shows its value in the units of the program and takes
    /// a typed value in them or with a unit: "3 in" in a field in mm, "20
    /// mm" in a field in inches (ADR 0187).
    #[test]
    fn a_length_field_takes_a_typed_unit() {
        let ctx = crate::test_util::ready_context();
        // One frame of a field of `v` (mm); gives its place and its text.
        let frame = |events: Vec<egui::Event>, v: &mut f64| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            let mut rect = egui::Rect::NOTHING;
            let mut out = ctx.run_ui(raw, |ui| {
                rect = ui.add(drag(v).range(0.0..=500.0).fixed_decimals(1).length()).rect;
            });
            out.textures_delta.clear();
            let text = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .unwrap_or_default();
            (rect, text)
        };
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for (units, typed, want_mm) in [
            (Units::Mm, "3in", 76.2),
            (Units::Mm, "12,5", 12.5),
            (Units::Inch, "20 mm", 20.0),
            (Units::Inch, "1 1/2", 38.1),
        ] {
            set_units(units);
            let mut v = 10.0;
            let (rect, text) = frame(Vec::new(), &mut v);
            let shown = if units == Units::Mm { "10.0 mm" } else { "0.394 in" };
            assert_eq!(text, shown);
            let at = rect.center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(at), button(true)], &mut v);
            frame(vec![button(false)], &mut v);
            frame(vec![egui::Event::Text(typed.into())], &mut v);
            frame(vec![enter.clone()], &mut v);
            frame(Vec::new(), &mut v);
            assert!((v - want_mm).abs() < 1e-9, "{units:?} {typed}: {v}");
        }
        // A click into the field and out again with no typing keeps the
        // value, also when its text in inches is rounded (3 mm is
        // "0.118 in", which is 2.9972 mm).
        for units in [Units::Mm, Units::Inch] {
            set_units(units);
            let mut v = 3.0;
            let at = frame(Vec::new(), &mut v).0.center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(at), button(true)], &mut v);
            frame(vec![button(false)], &mut v);
            frame(vec![enter.clone()], &mut v);
            frame(Vec::new(), &mut v);
            assert_eq!(v, 3.0, "{units:?}");
        }
        set_units(Units::Mm);
    }

    /// The fields and texts of lengths go through the units of the program:
    /// no field has a fixed " mm" after its value (ADR 0187). The suffix
    /// `MM` of the settings of a slider is the one place for it.
    #[test]
    fn length_fields_follow_the_units() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut all = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut found = Vec::new();
        for f in &all {
            let text = std::fs::read_to_string(f).unwrap();
            for pat in [
                concat!(".suffix(\" mm", "\")"),
                concat!(".suffix(\" mm", "²\")"),
                concat!("tr(\" mm", "\")"),
                concat!("(mm", ")\")"),
                concat!(".suffix(\" m", "\")"),
                concat!("}", " m\""),
                concat!("}", " m,"),
            ] {
                if text.contains(pat) {
                    found.push(format!("{}: {pat}", f.display()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "use Length::length, area or spool, or Units: {found:?}"
        );
        // The printed sheets and the messages of the engine that the program
        // shows take the units too (`emb_geom::units::current`).
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut engine = Vec::new();
        files(&crates.join("emb-render/src"), &mut engine);
        for f in [
            "emb-letter/src/sheet.rs",
            "emb-library/src/catalog.rs",
            "emb-model/src/lettering.rs",
            "emb-model/src/thread_use.rs",
        ] {
            engine.push(crates.join(f));
        }
        for f in &engine {
            let text = std::fs::read_to_string(f).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            if code.contains(concat!("}", " mm")) {
                found.push(f.display().to_string());
            }
        }
        assert!(found.is_empty(), "use emb_geom::units::current: {found:?}");
    }

    /// Object Properties shows the lengths of an object in the units of the
    /// program (the report of 2026-12-08: the fields stayed in mm).
    #[test]
    fn object_properties_show_the_units() {
        let mut h = Harness::new();
        let draw = |h: &mut Harness, events: Vec<egui::Event>| {
            let st = &mut h.st;
            let mut out = h.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| crate::panels::properties(ui, st));
                },
            );
            out.textures_delta.clear();
            out.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_string(),
                        egui::Rect::from_min_size(t.pos, t.galley.size()),
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let texts = |h: &mut Harness| draw(h, Vec::new()).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        let ids: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        assert!(ids.len() >= 3, "a fill, a satin and a line");
        for id in ids {
            let kind = h.st.doc.design().object(id).unwrap().type_name();
            h.st.selection.set_all([id]);
            // Position and size is folded at the start (ADR 0246): a click
            // on its title opens it.
            let shown = draw(&mut h, Vec::new());
            if !shown.iter().any(|(t, _)| t == tr("Keep proportions")) {
                let (_, title) = shown
                    .iter()
                    .find(|(t, _)| t == tr("Position and size"))
                    .expect("the title of the part");
                let at = title.center();
                let button = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                draw(&mut h, vec![egui::Event::PointerMoved(at), button(true)]);
                draw(&mut h, vec![button(false)]);
            }
            set_units(Units::Inch);
            let shown = texts(&mut h);
            set_units(Units::Mm);
            let inches = shown.iter().filter(|t| t.ends_with(" in")).count();
            assert!(
                inches >= 3,
                "{kind}: the size and the stitch settings in inches: {shown:?}"
            );
            assert!(
                !shown.iter().any(|t| t.ends_with(" mm") || t.contains(" mm ")),
                "{kind}: no length in mm: {shown:?}"
            );
            assert!(texts(&mut h).iter().any(|t| t.ends_with(" mm")), "{kind}");
        }
    }

    /// The folder of an earlier name moves to the new name once, with its
    /// files (ADR 0059, 0061).
    #[test]
    fn the_old_settings_folder_moves_to_the_new_name() {
        for (n, old) in OLD_FOLDERS.iter().enumerate() {
            let base = std::env::temp_dir().join(format!("shokujodx-folder-test-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(base.join(old).join("crashes")).unwrap();
            std::fs::write(base.join(old).join("settings.json"), r#"{"nudge_large_mm":1.0}"#).unwrap();
            let folder = program_folder(&base);
            assert_eq!(folder, base.join(FOLDER));
            assert!(folder.join("settings.json").is_file() && folder.join("crashes").is_dir());
            assert!(!base.join(old).exists(), "the old folder moved");
            // Again: the new folder, and an old folder that comes back stays.
            std::fs::create_dir_all(base.join(old)).unwrap();
            assert_eq!(program_folder(&base), base.join(FOLDER));
            assert!(base.join(old).exists());
            std::fs::remove_dir_all(&base).unwrap();
        }
    }

    /// A folder named Ariadne of another program stays where it is.
    #[test]
    fn the_folder_of_another_program_does_not_move() {
        let base = std::env::temp_dir().join(format!("shokujodx-other-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join(OLD_FOLDERS[0])).unwrap();
        std::fs::write(base.join(OLD_FOLDERS[0]).join("settings.json"), r#"{"theme":"x"}"#).unwrap();
        assert_eq!(program_folder(&base), base.join(FOLDER));
        assert!(
            base.join(OLD_FOLDERS[0]).join("settings.json").is_file(),
            "the other folder stays"
        );
        assert!(!base.join(FOLDER).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn settings_round_trip_and_tolerate_missing_fields() {
        let s = Settings {
            units: Units::Inch,
            defaults: Defaults {
                column_width_mm: 4.5,
                column_corner: emb_model::Corner::Lap,
                ..Defaults::default()
            },
            ..Settings::default()
        };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
        let partial: Settings = serde_json::from_str(r#"{"units":"Inch"}"#).unwrap();
        assert_eq!(partial.grid_mm, Settings::default().grid_mm);
        assert!(partial.dark_mode, "dark mode is the default");
        // The program starts on the Digitize tab, also after the Edit tab
        // showed (and after a file of an older version with the tab).
        let edit = Settings {
            ribbon_tab: crate::ribbon::RibbonTab::Edit,
            ribbon_collapsed: true,
            ..Settings::default()
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&edit).unwrap()).unwrap();
        assert_eq!(back.ribbon_tab, crate::ribbon::RibbonTab::Digitize);
        assert!(back.ribbon_collapsed, "the folded ribbon stays");
        // A file setting of a machine that only a later version has.
        let later = r#"{"machine_files":{"tajima":{"later":1,"no_trims":true}}}"#;
        let later: Settings = serde_json::from_str(later).unwrap();
        assert!(later.machine_files["tajima"].no_trims);
        // A wrong value takes only the settings of its own machine away, and
        // the program says that a part was not read.
        let bad = br#"{"machine_files":{"a":{"no_trims":true},"b":{"start_jumps":"x"},"c":{"end_stop":true}}}"#;
        let (bad, all) = Settings::from_bytes(bad);
        assert!(!all && bad.machine_files.keys().eq(["a", "c"]));
        let old: Settings = serde_json::from_str(r#"{"ribbon_tab":"Edit"}"#).unwrap();
        assert_eq!(old.ribbon_tab, crate::ribbon::RibbonTab::Digitize);
    }

    #[test]
    fn dark_and_light_mode() {
        let mut h = Harness::empty();
        apply_theme_in(&h.ctx, &h.st.settings, &h.st.settings.language);
        assert_eq!(h.ctx.options(|o| o.theme_preference), egui::ThemePreference::Dark);
        h.st.run(
            crate::ribbon::Cmd::Toggle(crate::ribbon::Flag::DarkMode),
            &h.ctx.clone(),
        );
        assert!(!h.st.settings.dark_mode);
        apply_theme_in(&h.ctx, &h.st.settings, &h.st.settings.language);
        assert_eq!(h.ctx.options(|o| o.theme_preference), egui::ThemePreference::Light);
    }

    #[test]
    fn high_contrast_text_size_and_language() {
        let mut h = Harness::empty();
        let mut s = h.st.settings.clone();
        s.high_contrast = true;
        s.text_scale = 1.5;
        apply_theme_in(&h.ctx, &s, &s.language);
        let v = h.ctx.style_of(egui::Theme::Dark).visuals.clone();
        assert_eq!(v.panel_fill, egui::Color32::BLACK);
        assert_eq!(v.override_text_color, Some(egui::Color32::WHITE));
        let light = h.ctx.style_of(egui::Theme::Light).visuals.clone();
        assert_eq!(light.panel_fill, egui::Color32::WHITE);
        // The zoom changes at the next frame.
        h.frame(vec![]);
        assert_eq!(h.ctx.zoom_factor(), 1.5);
        // Off again: the normal colors.
        s.high_contrast = false;
        apply_theme_in(&h.ctx, &s, &s.language);
        assert_eq!(
            h.ctx.style_of(egui::Theme::Dark).visuals.panel_fill,
            egui::Visuals::dark().panel_fill
        );
        // The steps of Ctrl+Plus and Ctrl+Minus.
        assert_eq!(step_text_scale(1.0, 1), 1.15);
        assert_eq!(step_text_scale(1.0, -1), 0.9);
        assert_eq!(step_text_scale(0.9, -1), 0.9);
        assert_eq!(step_text_scale(2.0, 1), 2.0);
        assert_eq!(step_text_scale(1.3, 0), 1.0);
        // An unknown language is English.
        s.language = "xx".into();
        apply_theme_in(&h.ctx, &s, &s.language);
        assert_eq!(crate::i18n::current(), "en");
    }

    #[test]
    fn snap_to_grid_and_guides() {
        let mut h = Harness::empty();
        let map = h.map();
        let c = h.st.doc.design().hoop.center;
        h.st.settings.snap_grid = true;
        h.st.settings.grid_mm = 5.0;
        let p = h.st.snap(&map, c + Point::new(6.8, -2.4));
        assert!(p.distance(c + Point::new(5.0, 0.0)) < 1e-9, "{p:?}");
        // A guide near the point wins over the grid.
        h.st.doc
            .edit("Add guide", |d| d.guides.push(Guide::new(true, c.x + 7.0)));
        let p = h.st.snap(&map, c + Point::new(6.8, -2.4));
        assert!((p.x - (c.x + 7.0)).abs() < 1e-9, "{p:?}");
    }

    #[test]
    fn the_object_snap_finds_midpoints_centers_edges_and_lines_up() {
        let mut h = Harness::empty();
        let c = h.st.doc.design().hoop.center;
        h.st.doc.edit("Add", |d| {
            let t = d.add_thread("red", emb_model::Rgb(200, 0, 0));
            d.add_object(
                t,
                emb_model::ObjectKind::Fill {
                    outer: emb_geom::Path::rect(BBox::new(c, c + Point::new(20.0, 10.0))),
                    holes: Vec::new(),
                    params: Default::default(),
                },
            )
        });
        h.st.settings.snap_objects = true;
        let map = h.map();
        // Less than one screen point off.
        let off = 0.5 / h.st.view.scale();
        let hit = |p: Point| h.st.snap_hit(&map, c + p, &[]);
        let k = hit(Point::new(10.0, off));
        assert_eq!((k.kind, k.at), (Some(SnapKind::Midpoint), c + Point::new(10.0, 0.0)));
        let k = hit(Point::new(10.0 + off, 5.0));
        assert_eq!((k.kind, k.at), (Some(SnapKind::Center), c + Point::new(10.0, 5.0)));
        let k = hit(Point::new(4.0, off));
        assert_eq!(k.kind, Some(SnapKind::Edge));
        assert!(k.at.distance(c + Point::new(4.0, 0.0)) < 1e-9);
        let k = hit(Point::new(off, off));
        assert_eq!((k.kind, k.at), (Some(SnapKind::Node), c));
        // Far from the object: the point lines up with a drawn point.
        let drawn = [c + Point::new(50.0, 30.0)];
        let k = h.st.snap_hit(&map, c + Point::new(80.0, 30.0 + off), &drawn);
        assert_eq!(k.kind, None);
        assert_eq!(k.at, c + Point::new(80.0, 30.0));
        assert_eq!(k.align, [Some(drawn[0]), None]);
        // Off: no help.
        h.st.settings.snap_objects = false;
        assert_eq!(h.st.snap_hit(&map, c + Point::new(10.0, off), &[]).kind, None);
    }

    #[test]
    fn snap_to_objects() {
        let mut h = Harness::new();
        h.st.selection.clear();
        let map = h.map();
        let id = h.id(0);
        let node =
            h.st.doc
                .design()
                .object(id)
                .unwrap()
                .kind
                .paths()
                .next()
                .unwrap()
                .points()
                .next()
                .unwrap();
        let near = node + Point::new(0.5 / h.st.view.scale(), 0.0);
        assert_eq!(h.st.snap(&map, near), near, "off by default");
        h.st.settings.snap_objects = true;
        let p = h.st.snap(&map, near);
        assert!(p.distance(node) < 1e-9, "{p:?} {node:?}");
        // A selected object does not snap to itself: the point stays, or it
        // goes to a node of another object.
        h.st.selection.set(id);
        let p = h.st.snap(&map, near);
        let other_nodes: Vec<Point> =
            h.st.doc
                .design()
                .objects()
                .iter()
                .filter(|o| o.id != id)
                .flat_map(|o| o.kind.paths().flat_map(|path| path.points()).collect::<Vec<_>>())
                .collect();
        assert!(p == near || other_nodes.iter().any(|q| q.distance(p) < 1e-9), "{p:?}");
    }

    #[test]
    fn drag_from_the_ruler_makes_a_guide_and_back_deletes_it() {
        let mut h = Harness::empty();
        let from = Pos2::new(300.0, RULER / 2.0);
        let to = Pos2::new(300.0, 250.0);
        h.drag(PointerButton::Primary, from, to, Modifiers::NONE);
        let guides = h.st.doc.design().guides.clone();
        assert_eq!(guides.len(), 1);
        assert!(!guides[0].vertical);
        let want =
            h.st.view
                .to_mm(Rect::from_min_size(Pos2::ZERO, crate::test_util::SCREEN), to)
                .y;
        assert!((guides[0].pos - want).abs() < 1e-6);
        // One drag is one undo step.
        h.st.undo();
        assert!(h.st.doc.design().guides.is_empty());
        h.st.redo();
        // Drag the guide back onto the ruler: it is deleted.
        h.drag(PointerButton::Primary, to, from, Modifiers::NONE);
        assert!(h.st.doc.design().guides.is_empty());
    }

    #[test]
    fn measure_tool_measures() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::Measure);
        let (a, b) = (Pos2::new(400.0, 300.0), Pos2::new(500.0, 300.0));
        h.drag(PointerButton::Primary, a, b, Modifiers::NONE);
        let (pa, pb) = h.st.measure.unwrap();
        let mm = 100.0 / h.st.view.scale();
        assert!((pa.distance(pb) - mm).abs() < 1e-3);
        assert!(h.st.message.starts_with(&Units::Mm.fmt(mm)));
    }

    #[test]
    fn zoom_tool_box_and_click() {
        let mut h = Harness::empty();
        h.st.set_tool(Tool::Zoom);
        let z0 = h.st.view.zoom;
        h.drag(
            PointerButton::Primary,
            Pos2::new(400.0, 300.0),
            Pos2::new(500.0, 360.0),
            Modifiers::NONE,
        );
        assert!(h.st.view.zoom > z0 * 4.0, "{} vs {z0}", h.st.view.zoom);
        let z1 = h.st.view.zoom;
        h.click(PointerButton::Primary, Pos2::new(450.0, 330.0));
        assert!((h.st.view.zoom - (z1 * 2.0).min(crate::canvas::MAX_ZOOM)).abs() < 1e-9);
    }

    #[test]
    fn a_bad_part_of_the_settings_keeps_the_rest_and_a_copy() {
        let dir = std::env::temp_dir().join(format!("emb-app-bad-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        let s = Settings {
            machine: Some("tajima".into()),
            ..Settings::default()
        };
        let mut v = serde_json::to_value(&s).unwrap();
        v["units"] = "Parsecs".into();
        std::fs::write(&p, v.to_string()).unwrap();
        let (back, lines) = Settings::read_and_keep(&p);
        assert_eq!(back.machine.as_deref(), Some("tajima"));
        assert_eq!(back.units, Settings::default().units);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(dir.join("settings.bad.json").is_file());
        // The next start reads all of it, and says nothing.
        assert_eq!(Settings::read_and_keep(&p), (back, Vec::new()));
        // The same bad file again makes no other copy.
        std::fs::write(&p, v.to_string()).unwrap();
        Settings::read_and_keep(&p);
        assert!(!dir.join("settings.bad-2.json").exists());
        // A cut file: the defaults, and one more copy.
        std::fs::write(&p, "{\"mach").unwrap();
        assert_eq!(Settings::read_and_keep(&p).0, Settings::default());
        assert!(dir.join("settings.bad-2.json").is_file());
        // A good file has no copy and no text.
        std::fs::write(&p, serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(Settings::read_and_keep(&p), (s, Vec::new()));
        assert!(!dir.join("settings.bad-3.json").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// On a phone the fields of the property bar have the most room, and all
    /// of the Options window is on the screen (the audit of 2026-12-23).
    #[test]
    fn the_property_bar_and_the_options_fit_a_phone() {
        use OptionPage::{Checks, Editing, Files, Look, Mouse, Units};
        let pages = [Look, Units, Mouse, Files, Editing, Checks];
        let all = ["en", "de", "es", "ja"].into_iter().flat_map(|l| pages.map(|p| (l, p)));
        for (lang, page) in all {
            crate::i18n::set_language(lang);
            let mut h = Harness::empty();
            crate::test_util::rect_at(&mut h, 0.0);
            h.st.show_options = true;
            h.st.options_page = page;
            let ctx = crate::test_util::ready_context();
            ctx.enable_accesskit();
            let mut nodes = Vec::new();
            for _ in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(390.0, 800.0))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    egui::Panel::top("bar").show(ui, |ui| property_bar(ui, &mut h.st));
                    options_window(ui.ctx(), &mut h.st);
                });
                out.textures_delta.clear();
                nodes = crate::test_util::reader_nodes(&out);
            }
            let snap = tr("Snap");
            let menu = nodes.iter().find(|(n, _)| n == snap).map(|(_, r)| *r);
            let rects = crate::steps::windows(&ctx);
            crate::i18n::set_language("en");
            assert!(menu.is_some_and(|r| r.left() > 330.0), "{lang}: {menu:?}");
            assert!(
                !rects.is_empty() && rects.iter().all(|r| r.left() >= 0.0 && r.right() <= 390.0),
                "{lang}, {page:?}: {rects:?}"
            );
        }
    }

    #[test]
    fn a_new_mode_of_the_ribbon_leaves_a_tab_that_it_does_not_have() {
        let mut st = Harness::empty().st;
        st.settings.ribbon_tab = crate::ribbon::RibbonTab::Artwork;
        let mut s = st.settings.clone();
        s.simple_mode = true;
        st.set_settings(s);
        assert_eq!(st.settings.ribbon_tab, crate::ribbon::RibbonTab::Digitize);
    }

    /// Two programs with one settings file: each keeps its own changes.
    #[test]
    fn a_second_program_keeps_its_settings() {
        use serde_json::json;
        let base = json!({"a": 1, "b": 1, "gone": 1});
        let ours = json!({"a": 2, "b": 1});
        let disk = json!({"a": 5, "b": 7, "gone": 1, "new": 3});
        assert_eq!(
            merged(ours.clone(), &base, Some(disk)),
            json!({"a": 2, "b": 7, "new": 3})
        );
        assert_eq!(merged(ours.clone(), &base, None), ours);
    }

    /// Each page of the Options window draws (ADR 0255).
    #[test]
    fn the_pages_of_the_options() {
        let mut h = Harness::empty();
        h.st.show_options = true;
        let pages = [
            (OptionPage::Look, "Text size"),
            (OptionPage::Units, "Grid spacing"),
            (OptionPage::Mouse, "Pan"),
            (OptionPage::Files, "Automatic backup"),
            (OptionPage::Editing, "Duplicate offset"),
            (OptionPage::Checks, "Density limit"),
        ];
        for (page, label) in pages {
            h.st.options_page = page;
            let ctx = crate::test_util::ready_context();
            ctx.enable_accesskit();
            let mut nodes = Vec::new();
            for _ in 0..2 {
                let mut out = ctx.run_ui(Default::default(), |ui| options_window(ui.ctx(), &mut h.st));
                out.textures_delta.clear();
                nodes = crate::test_util::reader_nodes(&out);
            }
            assert!(nodes.iter().any(|(n, _)| n == label), "{page:?}: {nodes:?}");
        }
    }
}
