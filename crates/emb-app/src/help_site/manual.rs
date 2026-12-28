//! The manual: the topics of the help as a PDF for print (ADR 0387), with
//! the page writer of the worksheets (`emb_render::page`, `emb_render::pdf`).
//! A link has the number of its page, because paper has no links.

use std::collections::BTreeMap;
use std::sync::Arc;

use eframe::egui;
use emb_geom::{BBox, Point};
use emb_model::Rgb;
use emb_render::page::{Op, Page, Paper, wide};
use emb_render::raster::Picture;

use super::{Words, words};
use crate::help::{self, Block, Group, Span, Topic};

/// The margins, in mm.
const SIDE: f64 = 20.0;
const TOP: f64 = 20.0;
const FOOT: f64 = 20.0;
/// The size of the text, in points.
const TEXT_PT: f64 = 10.0;
const MM_PER_PT: f64 = 25.4 / 72.0;
const INK: Rgb = Rgb(25, 28, 35);
const SOFT: Rgb = Rgb(95, 100, 110);
/// Bold text: the Japanese font of the PDF has one weight, so a color shows
/// it.
const STRONG: Rgb = Rgb(20, 60, 125);
const RULE: Rgb = Rgb(200, 205, 215);

/// The widths of the characters 32 to 126 of Helvetica and Helvetica-Bold,
/// in 1/1000 em (the public metrics of the standard PDF fonts).
const WIDTHS: [[u16; 95]; 2] = [
    [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556,
        556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667,
        556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556,
        556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722,
        500, 500, 500, 334, 260, 334, 584,
    ],
    [
        278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556,
        556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722,
        611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556,
        611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778,
        556, 556, 500, 389, 280, 389, 584,
    ],
];

/// The width of a character, in em.
fn char_em(c: char, bold: bool) -> f64 {
    if wide(c) {
        return 1.0;
    }
    let same = match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | '’' | '‘' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Á' | 'Ä' => 'A',
        'É' => 'E',
        'Í' | '\u{a0}' | '·' => 'I',
        'Ó' | 'Ö' => 'O',
        'Ú' | 'Ü' => 'U',
        '…' | '—' => return 1.0,
        '•' => return 0.35,
        '„' | '“' | '”' => return if bold { 0.5 } else { 0.333 },
        c => c,
    };
    let k = (same as usize).wrapping_sub(32);
    f64::from(WIDTHS[usize::from(bold)].get(k).copied().unwrap_or(570)) / 1000.0
}

fn width_mm(text: &str, size_pt: f64, bold: bool) -> f64 {
    text.chars().map(|c| char_em(c, bold)).sum::<f64>() * size_pt * MM_PER_PT
}

/// The characters that the fonts of the manual do not have, as text that
/// they have.
fn printable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '▶' | '→' | '▸' | '›' => out.push('>'),
            '◀' | '←' | '‹' => out.push('<'),
            '▾' | '▼' | '↓' => out.push('v'),
            '▲' | '↑' => out.push('^'),
            '−' => out.push('-'),
            '″' => out.push('"'),
            '′' => out.push('\''),
            'ō' => out.push('o'),
            'ƒ' => out.push('f'),
            '⌀' => out.push('Ø'),
            '●' => out.push('•'),
            '✕' => out.push('x'),
            'Δ' => out.push_str("delta "),
            '⚠' => out.push_str("(!)"),
            '◎' => out.push_str("(o)"),
            '⊥' => out.push_str("_|_"),
            '↔' => out.push_str("<->"),
            '↕' => out.push('|'),
            '≤' => out.push_str("<="),
            '≥' => out.push_str(">="),
            '\u{202f}' | '\u{2009}' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// How a word looks.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Face {
    bold: bool,
    color: Rgb,
}

const PLAIN: Face = Face {
    bold: false,
    color: INK,
};

/// A part of a line that does not break: its text, and if a space is before
/// it.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    text: String,
    face: Face,
    space: bool,
}

/// A character that no line starts with.
fn stays_with_last(c: char) -> bool {
    "、。，．・：；？！）」』】〕〉》ーぁぃぅぇぉっゃゅょァィゥェォッャュョ%".contains(c)
}

/// The text as pieces: words, and each Japanese character with the signs
/// that stay with it.
fn pieces(text: &str, face: Face, out: &mut Vec<Piece>) {
    let mut space = false;
    let mut open: Option<Piece> = None;
    for c in printable(text).chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            out.extend(open.take());
            space = true;
            continue;
        }
        let last = open.as_ref().and_then(|p| p.text.chars().last());
        let breaks = match last {
            None => true,
            Some(l) => (wide(c) || wide(l)) && !stays_with_last(c) && !"（「『【〔〈《".contains(l),
        };
        if breaks {
            out.extend(open.take());
            // A sign that ends a phrase stays with the piece of another face.
            open = Some(Piece {
                text: String::new(),
                face,
                space: std::mem::take(&mut space),
            });
        }
        if let Some(p) = &mut open {
            p.text.push(c);
        }
    }
    out.extend(open);
    if space {
        // A space at the end: before the next span.
        out.push(Piece {
            text: String::new(),
            face,
            space: true,
        });
    }
}

/// The pages while they fill.
struct Flow {
    pages: Vec<Page>,
    page: Page,
    y: f64,
    width: f64,
    bottom: f64,
}

impl Flow {
    fn new() -> Flow {
        let page = Page::new(Paper::A4);
        Flow {
            width: page.width_mm - 2.0 * SIDE,
            bottom: page.height_mm - FOOT,
            pages: Vec::new(),
            page,
            y: TOP,
        }
    }

    /// The number of the page (from 0).
    fn now(&self) -> usize {
        self.pages.len()
    }

    fn break_page(&mut self) {
        let next = Page::new(Paper::A4);
        self.pages.push(std::mem::replace(&mut self.page, next));
        self.y = TOP;
    }

    /// Starts a page if `height` mm has no room.
    fn room(&mut self, height: f64) {
        if self.y + height > self.bottom && self.y > TOP {
            self.break_page();
        }
    }

    fn put(&mut self, x: f64, y: f64, size_pt: f64, face: Face, text: String) {
        self.page.ops.push(Op::Text {
            at: Point::new(x, y),
            size_pt,
            bold: face.bold,
            color: face.color,
            text,
        });
    }
}

/// The pieces as lines of at most `width` mm: for each line, the place of
/// each piece from its start.
fn lines(all: Vec<Piece>, size_pt: f64, width: f64) -> Vec<Vec<(f64, Piece)>> {
    let mut out = vec![Vec::new()];
    let mut x = 0.0;
    let mut space = false;
    for mut p in all {
        space |= p.space;
        if p.text.is_empty() {
            continue;
        }
        // A word longer than a line (an address): it breaks where it must.
        while !p.text.is_empty() {
            let gap = if space && x > 0.0 {
                width_mm(" ", size_pt, false)
            } else {
                0.0
            };
            let w = width_mm(&p.text, size_pt, p.face.bold);
            if x + gap + w > width && x > 0.0 && !(p.text.chars().count() == 1 && p.text.chars().all(stays_with_last)) {
                out.push(Vec::new());
                x = 0.0;
                space = false;
                continue;
            }
            if w > width {
                let mut n = 0;
                let mut used = 0.0;
                for c in p.text.chars() {
                    used += char_em(c, p.face.bold) * size_pt * MM_PER_PT;
                    if used > width && n > 0 {
                        break;
                    }
                    n += c.len_utf8();
                }
                let rest = p.text.split_off(n);
                out.last_mut().expect("a line").push((0.0, p.clone()));
                out.push(Vec::new());
                p.text = rest;
                (x, space) = (0.0, false);
                continue;
            }
            out.last_mut().expect("a line").push((x + gap, p.clone()));
            x += gap + w;
            space = false;
            break;
        }
    }
    out.retain(|l| !l.is_empty());
    out
}

struct Book<'a> {
    flow: Flow,
    code: &'a str,
    words: Words,
    topics: &'a [Topic],
    /// The first page of each topic, from the run before.
    pages: BTreeMap<String, usize>,
    /// The pictures, read one time.
    pictures: &'a mut BTreeMap<String, Arc<Picture>>,
}

fn load(name: &str, code: &str) -> Option<Picture> {
    if let Some(sample) = name.strip_prefix(crate::samples::LINK) {
        // At most 64 mm wide on paper: 400 pixels are enough.
        let p = super::sample_picture(sample)?;
        let img = image::RgbaImage::from_raw(p.width, p.height, p.rgba)?;
        let filter = image::imageops::FilterType::CatmullRom;
        let img = image::imageops::resize(&img, 400, 400 * p.height / p.width, filter);
        return Some(Picture {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
        });
    }
    let img = image::load_from_memory(help::picture_bytes(name, code)?)
        .ok()?
        .to_rgba8();
    Some(Picture {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}

impl Book<'_> {
    fn picture(&mut self, name: &str) -> Arc<Picture> {
        let code = self.code;
        self.pictures
            .entry(name.to_string())
            .or_insert_with(|| Arc::new(load(name, code).unwrap_or_else(|| panic!("{code}: no picture {name}"))))
            .clone()
    }

    /// The pieces of a line of Markdown, and the names of its pictures.
    fn inline(&self, text: &str, bold: bool) -> (Vec<Piece>, Vec<String>) {
        let mut out = Vec::new();
        let mut pictures = Vec::new();
        let base = Face { bold, ..PLAIN };
        let strong = Face {
            bold: true,
            color: if self.code == "ja" { STRONG } else { INK },
        };
        for s in help::spans(text) {
            match s {
                Span::Text(t) => pieces(&t, base, &mut out),
                Span::Bold(t) => pieces(&t, strong, &mut out),
                Span::Code(t) => pieces(&t, Face { bold, color: STRONG }, &mut out),
                Span::Link(t, id) => {
                    pieces(&t, base, &mut out);
                    if self.topics.iter().any(|t| t.id == id) {
                        let (before, after) = self.words.page;
                        let n = self.pages.get(&id).map_or(100, |p| p + 1);
                        pieces(&format!(" ({before}{n}{after})"), Face { bold, color: SOFT }, &mut out);
                    }
                }
                Span::Picture(_, name) => pictures.push(name),
            }
        }
        (out, pictures)
    }

    /// Writes text from `x` (from the left margin) at `width` mm. Returns
    /// nothing: the flow is under the last line.
    fn text(&mut self, all: Vec<Piece>, size_pt: f64, x: f64, width: f64) {
        let step = size_pt * MM_PER_PT * if self.code == "ja" { 1.6 } else { 1.4 };
        for line in lines(all, size_pt, width) {
            self.flow.room(step);
            let y = self.flow.y + size_pt * MM_PER_PT;
            self.flow.y += step;
            self.row(line, SIDE + x, y, size_pt);
        }
    }

    /// Writes one line. Pieces next to each other of the same face are one
    /// text.
    fn row(&mut self, line: Vec<(f64, Piece)>, x: f64, y: f64, size_pt: f64) {
        let mut open: Option<(f64, Face, String, f64)> = None;
        for (at, p) in line {
            let w = width_mm(&p.text, size_pt, p.face.bold);
            match &mut open {
                Some((_, face, text, end)) if *face == p.face => {
                    if at > *end + 1e-6 {
                        text.push(' ');
                    }
                    text.push_str(&p.text);
                    *end = at + w;
                }
                _ => {
                    if let Some((at, face, text, _)) = open.take() {
                        self.flow.put(x + at, y, size_pt, face, text);
                    }
                    open = Some((at, p.face, p.text, at + w));
                }
            }
        }
        if let Some((at, face, text, _)) = open {
            self.flow.put(x + at, y, size_pt, face, text);
        }
    }

    fn heading(&mut self, level: u8, text: &str) {
        let (size, before, after) = match level {
            1 => (19.0, 0.0, 3.5),
            2 => (13.5, 4.5, 1.2),
            _ => (11.0, 3.0, 0.8),
        };
        // A heading is not the last line of a page.
        self.flow.room(before + 22.0);
        if self.flow.y > TOP {
            self.flow.y += before;
        }
        let mut all = Vec::new();
        let color = if level == 1 { STRONG } else { INK };
        pieces(&help::plain(text), Face { bold: true, color }, &mut all);
        self.text(all, size, 0.0, self.flow.width);
        self.flow.y += after;
    }

    fn image(&mut self, name: &str, x: f64, width: f64, height: f64) -> f64 {
        let p = self.picture(name);
        let k = (width / f64::from(p.width)).min(height / f64::from(p.height));
        let (w, h) = (f64::from(p.width) * k, f64::from(p.height) * k);
        self.flow.room(h + 2.0);
        let at = Point::new(SIDE + x, self.flow.y);
        self.flow.page.ops.push(Op::Image {
            rect: BBox::new(at, Point::new(at.x + w, at.y + h)),
            picture: p,
        });
        h
    }

    fn table(&mut self, rows: &[Vec<String>]) {
        const PAD: f64 = 2.0;
        const PT: f64 = 9.0;
        let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        // A column is as wide as its text needs, between limits.
        let mut need = vec![12.0_f64; cols];
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let (p, pictures) = self.inline(cell, r == 0);
                let text: f64 = p.iter().map(|p| width_mm(&p.text, PT, p.face.bold) + 1.0).sum();
                need[c] = need[c]
                    .max(text.min(70.0))
                    .max(if pictures.is_empty() { 0.0 } else { 26.0 });
            }
        }
        let room = self.flow.width - PAD * (cols as f64 - 1.0);
        let k = room / need.iter().sum::<f64>();
        let widths: Vec<f64> = need.iter().map(|w| w * k.min(1.6)).collect();
        let step = PT * MM_PER_PT * if self.code == "ja" { 1.55 } else { 1.35 };
        for (r, row) in rows.iter().enumerate() {
            let cells: Vec<_> = row
                .iter()
                .enumerate()
                .map(|(c, cell)| {
                    let (p, pictures) = self.inline(cell, r == 0);
                    (lines(p, PT, widths[c]), pictures)
                })
                .collect();
            let high = |(l, p): &(Vec<_>, Vec<String>)| l.len() as f64 * step + 19.5 * p.len() as f64;
            let h = cells.iter().map(high).fold(step, f64::max) + 2.0;
            self.flow.room(h);
            let top = self.flow.y + 1.0;
            let mut x = 0.0;
            for (c, (text, pictures)) in cells.into_iter().enumerate() {
                let mut y = top;
                for name in pictures {
                    let old = std::mem::replace(&mut self.flow.y, y);
                    y += self.image(&name, x, widths[c].min(25.0), 18.75) + 0.75;
                    self.flow.y = old;
                }
                for line in text {
                    self.row(line, SIDE + x, y + PT * MM_PER_PT, PT);
                    y += step;
                }
                x += widths[c] + PAD;
            }
            self.flow.y += h;
            let (a, b) = (SIDE, SIDE + self.flow.width);
            let y = self.flow.y;
            self.flow.page.line(Point::new(a, y), Point::new(b, y), 0.15, RULE);
        }
        self.flow.y += 3.0;
    }

    fn topic(&mut self, topic: &Topic) {
        let full = self.flow.width;
        for b in help::blocks(&topic.body) {
            match b {
                Block::Heading(level, t) => self.heading(level, &t),
                Block::Para(t) => {
                    let (p, _) = self.inline(&t, false);
                    self.text(p, TEXT_PT, 0.0, full);
                    self.flow.y += 2.0;
                }
                Block::List(first, items) => {
                    for (k, item) in items.iter().enumerate() {
                        let sign = first.map_or("•".to_string(), |n| format!("{}.", n as usize + k));
                        let (p, _) = self.inline(item, false);
                        self.flow.room(TEXT_PT * MM_PER_PT * 1.6);
                        self.flow
                            .put(SIDE + 1.0, self.flow.y + TEXT_PT * MM_PER_PT, TEXT_PT, PLAIN, sign);
                        self.text(p, TEXT_PT, 7.5, full - 7.5);
                        self.flow.y += 0.8;
                    }
                    self.flow.y += 1.4;
                }
                Block::Table(rows) => self.table(&rows),
                Block::Picture(text, name) => {
                    let (w, h) = if name.starts_with(crate::samples::LINK) {
                        (64.0, 48.0)
                    } else {
                        (125.0, 95.0)
                    };
                    // The words under a picture stay with it.
                    let p = self.picture(&name);
                    let k = (w / f64::from(p.width)).min(h / f64::from(p.height));
                    self.flow.room(f64::from(p.height) * k + 9.0);
                    self.flow.y += self.image(&name, 0.0, w, h) + 1.0;
                    let mut all = Vec::new();
                    pieces(
                        &text,
                        Face {
                            bold: false,
                            color: SOFT,
                        },
                        &mut all,
                    );
                    self.text(all, 8.5, 0.0, full);
                    self.flow.y += 2.5;
                }
                Block::Code(c) => {
                    for line in c.lines() {
                        // (The spaces at the start of a line show its place.)
                        let indent = line.len() - line.trim_start().len();
                        let mut all = Vec::new();
                        pieces(
                            line,
                            Face {
                                bold: false,
                                color: STRONG,
                            },
                            &mut all,
                        );
                        if all.is_empty() {
                            self.flow.y += 2.0;
                        }
                        let x = 4.0 + indent as f64;
                        self.text(all, 8.5, x, full - x);
                    }
                    self.flow.y += 2.0;
                }
            }
        }
    }
}

/// The topics of the manual, by group. The ribbon tabs and the list of the
/// changes are not in it: they are for the screen.
fn in_order(topics: &[Topic]) -> Vec<(Group, Vec<&Topic>)> {
    Group::ALL
        .into_iter()
        .filter(|g| *g != Group::Ribbon)
        .map(|g| {
            let list = topics.iter().filter(|t| t.group == g);
            (g, list.filter(|t| t.id != "whats-new").collect::<Vec<_>>())
        })
        .filter(|(_, l)| !l.is_empty())
        .collect()
}

/// The pages of the manual, and its marks: the title and the page of each
/// topic.
fn pages(topics: &[Topic], code: &str) -> (Vec<Page>, Vec<(String, usize)>) {
    let groups = in_order(topics);
    let shown: Vec<Topic> = groups
        .iter()
        .flat_map(|(_, l)| l.iter().map(|t| (*t).clone()))
        .collect();
    let mut pictures = BTreeMap::new();
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    // The numbers of the pages move the text, and the text moves the
    // numbers: until nothing moves (three runs are enough).
    for run in 0..6 {
        let mut book = Book {
            flow: Flow::new(),
            code,
            words: words(code),
            topics: &shown,
            pages: at.clone(),
            pictures: &mut pictures,
        };
        cover(&mut book);
        contents(&mut book, &groups);
        let mut now = BTreeMap::new();
        for t in &shown {
            book.flow.break_page();
            now.insert(t.id.clone(), book.flow.now());
            book.topic(t);
        }
        if now == at || run == 5 {
            let mut all = book.flow.pages;
            all.push(book.flow.page);
            foot(&mut all, code);
            let marks = shown.iter().map(|t| (printable(&t.title), now[&t.id])).collect();
            return (all, marks);
        }
        at = now;
    }
    unreachable!("the last run returns")
}

fn cover(book: &mut Book) {
    book.flow.y = 90.0;
    let name = book.words.manual;
    let mut all = Vec::new();
    pieces(
        name,
        Face {
            bold: true,
            color: STRONG,
        },
        &mut all,
    );
    let width = book.flow.width;
    book.text(all, 30.0, 0.0, width);
    book.flow.y += 4.0;
    let mut all = Vec::new();
    pieces(
        book.words.about,
        Face {
            bold: false,
            color: SOFT,
        },
        &mut all,
    );
    book.text(all, 12.0, 0.0, width);
    book.flow.y += 4.0;
    let mut all = Vec::new();
    let version = format!("ShokujoDX {}", env!("CARGO_PKG_VERSION"));
    pieces(
        &version,
        Face {
            bold: false,
            color: SOFT,
        },
        &mut all,
    );
    book.text(all, 12.0, 0.0, width);
    let mut all = Vec::new();
    pieces(
        book.words.newer,
        Face {
            bold: false,
            color: SOFT,
        },
        &mut all,
    );
    book.flow.y += 4.0;
    book.text(all, 10.0, 0.0, width);
    book.flow.break_page();
}

fn contents(book: &mut Book, groups: &[(Group, Vec<&Topic>)]) {
    let head = book.words.contents;
    book.heading(1, head);
    for (g, list) in groups {
        book.heading(3, g.label());
        for t in list {
            book.flow.room(5.2);
            let y = book.flow.y + TEXT_PT * MM_PER_PT;
            let n = book.pages.get(&t.id).map_or(100, |p| p + 1).to_string();
            let title = printable(&t.title);
            let right = SIDE + book.flow.width - width_mm(&n, TEXT_PT, false);
            book.flow.put(SIDE + 3.0, y, TEXT_PT, PLAIN, title);
            book.flow.put(right, y, TEXT_PT, PLAIN, n);
            book.flow.y += 5.2;
        }
    }
}

/// The number at the foot of each page after the cover.
fn foot(pages: &mut [Page], code: &str) {
    let name = words(code).manual;
    for (k, p) in pages.iter_mut().enumerate().skip(1) {
        let y = p.height_mm - 11.0;
        p.gray_text(SIDE, y, 8.0, name);
        let n = (k + 1).to_string();
        p.gray_text(p.width_mm - SIDE - width_mm(&n, 8.0, false), y, 8.0, n);
    }
}

/// The manual in the language `code`, and the number of its pages.
pub fn pdf(code: &str) -> (Vec<u8>, usize) {
    crate::i18n::set_language(code);
    let topics = help::all_topics(&egui::Context::default());
    let (pages, marks) = pages(&topics, code);
    crate::i18n::set_language("en");
    let bytes = emb_render::pdf::write_with_marks(&pages, words(code).manual, &marks);
    (bytes, pages.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn topic(id: &str, body: &str) -> Topic {
        Topic {
            id: id.into(),
            title: id.to_uppercase(),
            group: Group::Designing,
            keywords: Vec::new(),
            body: body.into(),
            card: Default::default(),
        }
    }

    fn texts(p: &Page) -> Vec<(f64, f64, f64, String)> {
        p.ops
            .iter()
            .filter_map(|op| match op {
                Op::Text {
                    at,
                    size_pt,
                    bold,
                    text,
                    ..
                } => Some((at.x, at.x + width_mm(text, *size_pt, *bold), at.y, text.clone())),
                _ => None,
            })
            .collect()
    }

    /// All text of a long topic is there, in the margins, and a link has
    /// the page of its topic.
    #[test]
    fn a_long_text_goes_over_pages() {
        let para = "The **satin column** sews from one side to the other, see [the other topic](b). ".repeat(400);
        let long = "x".repeat(400);
        let japanese = "刺しゅうの**サテンコラム**は、左右に縫います。".repeat(60);
        let cell = "The cell of a table with **bold** text. ".repeat(12);
        let a = format!("# A\n\n{para}\n\n- {long}\n- {japanese}\n\n| a | b |\n|---|---|\n| {cell} | c |\n");
        let topics = [topic("a", &a), topic("b", "# B\n\nEnd.")];
        let (all, marks) = pages(&topics, "en");
        assert!(all.len() > 8, "{}", all.len());
        for p in &all {
            for (x0, x1, y, text) in texts(p) {
                assert!(x0 >= SIDE - 0.01 && x1 <= 210.0 - SIDE + 4.0, "{x0} to {x1}: {text}");
                assert!(y > TOP - 0.01 && y < 297.0 - 10.0, "{y}: {text}");
            }
        }
        let b = marks[1].1;
        assert_eq!(marks[1].0, "B");
        assert!(
            texts(&all[b]).iter().any(|t| t.3 == "B"),
            "the topic starts on its page"
        );
        let body: String = all[2..b].iter().flat_map(texts).map(|t| t.3 + " ").collect::<String>();
        assert!(body.contains(&format!("(p. {})", b + 1)));
        assert_eq!(body.matches("satin").count(), 400);
        assert_eq!(body.matches('刺').count(), 60);
    }

    /// No text of the help has a character that the manual cannot print.
    #[test]
    fn the_manual_can_print_the_help() {
        let mut bad = std::collections::BTreeSet::new();
        for (code, _) in super::super::LANGUAGES {
            for t in help::file_topics(code).iter().filter(|t| t.id != "whats-new") {
                for c in printable(&t.body).chars() {
                    let latin = matches!(c as u32, 0x0A | 0x20..=0x7E | 0xA0..=0xFF);
                    if !latin && !wide(c) && !"•–—…€„‘’“”".contains(c) {
                        bad.insert((c, t.id.clone()));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }
}
