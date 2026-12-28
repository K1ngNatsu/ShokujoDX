//! The report settings of a shop (P28 Milestone 2, ADR 0271): the company,
//! its logo and terms, the sections that print, and the text of the
//! barcode. The sheets of a design have the company at the top of their
//! first page; the technical sheets have its name in the top margin.

use std::borrow::Cow;
use std::sync::Arc;

use emb_geom::{BBox, Point};
use serde::{Deserialize, Serialize};

use crate::page::{Op, Page, cut, text_width_mm, wrap};
use crate::raster::Picture;
use crate::sheet::SheetData;

/// A part of the sheets that a shop can leave out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Status,
    Order,
    Price,
    Hooping,
    Files,
    ThreadUse,
    ThreadsToBuy,
    Notes,
}

impl Section {
    pub const ALL: [Section; 8] = [
        Section::Status,
        Section::Order,
        Section::Price,
        Section::Hooping,
        Section::Files,
        Section::ThreadUse,
        Section::ThreadsToBuy,
        Section::Notes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Status => "Status",
            Section::Order => "Order Details",
            Section::Price => "Price",
            Section::Hooping => "Hooping",
            Section::Files => "Files",
            Section::ThreadUse => "Thread use",
            Section::ThreadsToBuy => "Threads to buy",
            Section::Notes => "Notes",
        }
    }
}

fn known_sections<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Section>, D::Error> {
    let names = Vec::<String>::deserialize(d)?;
    let known = |n: &String| {
        use serde::de::IntoDeserializer;
        let n: serde::de::value::StrDeserializer<'_, serde::de::value::Error> = n.as_str().into_deserializer();
        Section::deserialize(n).ok()
    };
    Ok(names.iter().filter_map(known).collect())
}

/// The settings for all the sheets. The start values print the sheets with
/// no company and with all sections.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportSettings {
    pub company: String,
    /// The address, the phone and so on: some lines.
    pub address: String,
    /// The file name of the logo in the folder of the program. Empty: none.
    pub logo: String,
    /// The terms over the lines to sign on the approval sheet and the quote.
    pub terms: String,
    /// The sections that do not print. A section of a later version is left
    /// out, so the other settings stay.
    #[serde(deserialize_with = "known_sections")]
    pub hidden: Vec<Section>,
    /// The worksheet and the approval sheet end with the colorway sheet, if
    /// the design has more than one colorway.
    pub all_colorways: bool,
    /// The text of the barcode with [`FIELDS`] in it. Empty: the order
    /// number, else the file name.
    pub barcode_text: String,
}

/// The fields of the barcode text.
pub const FIELDS: [&str; 7] = [
    "{order}",
    "{file}",
    "{design}",
    "{customer}",
    "{reference}",
    "{due}",
    "{colorway}",
];

/// The most characters of the address and of the terms.
pub const MAX_TEXT_CHARS: usize = 2000;
/// The most lines of the address on a sheet.
const ADDRESS_LINES: usize = 5;
/// The largest logo on a sheet, in mm.
const LOGO: (f64, f64) = (50.0, 20.0);

impl ReportSettings {
    pub fn shows(&self, s: Section) -> bool {
        !self.hidden.contains(&s)
    }

    /// Shows or hides a section.
    pub fn set(&mut self, s: Section, on: bool) {
        self.hidden.retain(|h| *h != s);
        if !on {
            self.hidden.push(s);
            self.hidden.sort();
        }
    }
}

/// The report settings with the pixels of the logo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub settings: ReportSettings,
    pub logo: Option<Arc<Picture>>,
}

impl Report {
    /// The text of the barcode for the design `d` in the file `file`.
    pub fn barcode_text(&self, d: &SheetData, file: &str) -> String {
        let template = self.settings.barcode_text.trim();
        if template.is_empty() {
            return d.barcode_text(file);
        }
        let o = d.order.clone().unwrap_or_default();
        let values = [
            o.number.trim(),
            file,
            d.name.trim(),
            o.customer.trim(),
            o.reference.trim(),
            o.due.trim(),
            d.colorway.as_deref().unwrap_or("").trim(),
        ];
        // One pass: a value with a brace in it is not a field.
        let mut out = String::new();
        let mut rest = template;
        while let Some(at) = rest.find('{') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            match FIELDS.iter().zip(values).find(|(f, _)| rest.starts_with(**f)) {
                Some((f, v)) => {
                    out.push_str(v);
                    rest = &rest[f.len()..];
                }
                None => {
                    out.push('{');
                    rest = &rest[1..];
                }
            }
        }
        out.push_str(rest);
        let out = out.trim();
        if out.is_empty() {
            d.barcode_text(file)
        } else {
            out.to_string()
        }
    }

    /// Draws the logo, the company and the address at `(left, top)` of a
    /// page, `width` mm wide. Returns the height, 0 with nothing to show.
    pub(crate) fn letterhead(&self, p: &mut Page, left: f64, top: f64, width: f64) -> f64 {
        let s = &self.settings;
        let mut height: f64 = 0.0;
        let mut x = left;
        if let Some(logo) = self.logo.as_ref().filter(|l| l.width > 0 && l.height > 0) {
            let (w, h) = (f64::from(logo.width), f64::from(logo.height));
            let k = (LOGO.0 / w).min(LOGO.1 / h);
            p.ops.push(Op::Image {
                rect: BBox::new(Point::new(left, top), Point::new(left + w * k, top + h * k)),
                picture: logo.clone(),
            });
            height = h * k;
            x += w * k + 5.0;
        }
        let room = left + width - x;
        let mut y = top;
        if !s.company.trim().is_empty() {
            y += 4.6;
            p.text(x, y, 13.0, true, cut(s.company.trim(), 13.0, room));
            y += 0.6;
        }
        let chars = (room / text_width_mm("x", 8.5)).floor().max(8.0) as usize;
        let lines = s.address.trim().lines().flat_map(|l| wrap(l, chars));
        for line in lines.filter(|l| !l.trim().is_empty()).take(ADDRESS_LINES) {
            y += 3.8;
            p.gray_text(x, y, 8.5, line);
        }
        if y > top {
            height = height.max(y - top + 1.0);
        }
        height
    }

    /// Puts the company name in the top margin of technical sheets.
    pub fn stamp(&self, pages: &mut [Page]) {
        let name = self.settings.company.trim();
        if name.is_empty() {
            return;
        }
        for p in pages {
            let name = cut(name, 8.0, p.width_mm - 30.0);
            p.gray_text(p.width_mm - 15.0 - text_width_mm(&name, 8.0), 7.5, 8.0, name);
        }
    }
}

/// `d` with only the parts that the report settings show.
pub(crate) fn shown(d: &SheetData) -> Cow<'_, SheetData> {
    let r = &d.report.settings;
    if r.hidden.is_empty() {
        return Cow::Borrowed(d);
    }
    let mut out = d.clone();
    for s in &r.hidden {
        match s {
            Section::Status => out.status = None,
            Section::Order => {
                // The notes of the order are a part of the notes.
                out.order = out.order.map(|o| emb_model::order::OrderInfo {
                    notes: o.notes,
                    ..Default::default()
                });
            }
            Section::Price => out.price = None,
            Section::Hooping => out.hoop_layout = None,
            Section::Files => out.files.clear(),
            // `production` leaves out the column and the sum.
            Section::ThreadUse => {}
            Section::ThreadsToBuy => out.to_buy.clear(),
            Section::Notes => {
                out.notes.clear();
                if let Some(o) = &mut out.order {
                    o.notes.clear();
                }
            }
        }
    }
    Cow::Owned(out)
}
