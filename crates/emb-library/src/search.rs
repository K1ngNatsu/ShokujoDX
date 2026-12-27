//! Search, sort and group of the library entries.
//!
//! The search text has words and filters, with spaces between them. Each
//! word must be in the name, file, folder, notes, thread names, machine or
//! format of the design (capital letters do not matter); `"two words"`
//! is one word. A filter is `key:value`:
//!
//! - `format:vp3` (also `format:vp3,dst`), `folder:caps`, `name:rose`,
//!   `machine:topaz`: text in that field only.
//! - `colors:`, `stitches:`, `trims:`, `width:`, `height:` (mm), `kb:`
//!   (file size): a number `5`, `<5`, `<=5`, `>5`, `>=5` or a range
//!   `2-5`.
//! - `fits:<hoop>`: the design fits the hoop (its id, or a part of its
//!   name), inside the safety margin, straight or turned 90°.
//! - `customer:`, `order:` (the order number), `ref:`, `contact:`, `sales:`,
//!   `garment:`, `tag:` and `status:`: text in that detail (ADR 0273).
//! - `due:` and `ordered:`: a date `2026-11-02`, a month `2026-11` or a year,
//!   `<…`, `<=…`, `>…`, `>=…`, a range `2026-10..2026-12`, or `none`.
//! - `error:yes` (or `error:no`): files that cannot be read.

use emb_geom::text;
use std::cmp::Ordering;

use emb_model::{HoopCatalog, HoopPreset};

use crate::{Entry, Index};

/// The safety margin of `fits:` and of the hoop groups, in mm.
pub const FIT_MARGIN_MM: f64 = 5.0;

/// A number field of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Colors,
    Stitches,
    Trims,
    Width,
    Height,
    Kb,
}

impl Field {
    fn value(self, e: &Entry) -> f64 {
        match self {
            Field::Colors => e.colors as f64,
            Field::Stitches => e.stitches as f64,
            Field::Trims => e.trims as f64,
            Field::Width => e.width_mm,
            Field::Height => e.height_mm,
            Field::Kb => e.bytes as f64 / 1024.0,
        }
    }
}

/// A text field of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    Format,
    Folder,
    Name,
    Machine,
    Customer,
    Order,
    Reference,
    Contact,
    SalesPerson,
    Garment,
    Status,
    Tag,
}

/// A date of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateField {
    Due,
    Ordered,
}

/// One end of a range of dates (a day, a month or a year), and `true` if
/// it is in the range.
pub type DateBound = Option<(String, bool)>;

/// One end of a range: the number, and `true` if the number is in the range.
pub type Bound = Option<(f64, bool)>;

/// One filter of the search text.
#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    /// The field has one of the texts.
    Text(TextField, Vec<String>),
    /// The number is from `min` to `max` (each one included if its flag is set).
    Range { field: Field, min: Bound, max: Bound },
    /// The date is from `min` to `max`. No ends: the design has no date.
    Date {
        field: DateField,
        min: DateBound,
        max: DateBound,
    },
    /// The design fits this hoop.
    Fits(Box<HoopPreset>),
    /// The file has an error (`true`) or not.
    Error(bool),
    /// A filter that nothing matches (for example a hoop that is not known).
    Nothing(String),
}

/// A parsed search text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Query {
    /// Lower-case words; each one must be in the entry.
    pub words: Vec<String>,
    pub filters: Vec<Filter>,
}

impl Query {
    /// Parses the search text. Hoops for `fits:` come from `hoops`.
    pub fn parse(text: &str, hoops: &HoopCatalog) -> Query {
        let mut q = Query::default();
        for token in tokens(text) {
            let Some((key, value)) = token.split_once(':').filter(|(k, v)| !k.is_empty() && !v.is_empty()) else {
                q.words.push(token.to_lowercase());
                continue;
            };
            let value = value.to_lowercase();
            let texts = || value.split(',').map(str::to_string).filter(|s| !s.is_empty()).collect();
            let field = match key.to_lowercase().as_str() {
                "format" | "type" => Some(Ok(TextField::Format)),
                "folder" => Some(Ok(TextField::Folder)),
                "name" => Some(Ok(TextField::Name)),
                "machine" => Some(Ok(TextField::Machine)),
                "customer" => Some(Ok(TextField::Customer)),
                "order" => Some(Ok(TextField::Order)),
                "ref" | "reference" => Some(Ok(TextField::Reference)),
                "contact" => Some(Ok(TextField::Contact)),
                "sales" => Some(Ok(TextField::SalesPerson)),
                "garment" => Some(Ok(TextField::Garment)),
                "status" => Some(Ok(TextField::Status)),
                "tag" | "tags" => Some(Ok(TextField::Tag)),
                "due" | "ordered" => {
                    let field = if key.eq_ignore_ascii_case("due") {
                        DateField::Due
                    } else {
                        DateField::Ordered
                    };
                    q.filters.push(match dates(&value) {
                        Some((min, max)) => Filter::Date { field, min, max },
                        None => Filter::Nothing(text::fill(
                            "{}: needs a date as 2026-11-02, not {}",
                            &[&key, &format!("{:?}", value)],
                        )),
                    });
                    None
                }
                "colors" | "colours" => Some(Err(Field::Colors)),
                "stitches" => Some(Err(Field::Stitches)),
                "trims" => Some(Err(Field::Trims)),
                "width" => Some(Err(Field::Width)),
                "height" => Some(Err(Field::Height)),
                "kb" => Some(Err(Field::Kb)),
                "fits" | "hoop" => {
                    q.filters.push(match find_hoop(hoops, &value) {
                        Some(h) => Filter::Fits(Box::new(h.clone())),
                        None => Filter::Nothing(text::fill("no hoop {}", &[&format!("{:?}", value)])),
                    });
                    None
                }
                "error" | "errors" => {
                    q.filters
                        .push(Filter::Error(!matches!(value.as_str(), "no" | "false" | "0")));
                    None
                }
                _ => {
                    q.words.push(token.to_lowercase());
                    None
                }
            };
            match field {
                Some(Ok(t)) => q.filters.push(Filter::Text(t, texts())),
                Some(Err(f)) => q.filters.push(match range(&value) {
                    Some((min, max)) => Filter::Range { field: f, min, max },
                    None => Filter::Nothing(text::fill(
                        "{}: needs a number, not {}",
                        &[&key, &format!("{:?}", value)],
                    )),
                }),
                None => {}
            }
        }
        q
    }

    /// `true` if the search text has nothing in it.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.filters.is_empty()
    }

    /// The problems in the search text (filters that match nothing).
    pub fn problems(&self) -> Vec<String> {
        self.filters
            .iter()
            .filter_map(|f| match f {
                Filter::Nothing(why) => Some(why.clone()),
                _ => None,
            })
            .collect()
    }

    /// `true` if the entry has all words and passes all filters.
    pub fn matches(&self, e: &Entry) -> bool {
        if !self.words.is_empty() {
            let hay = haystack(e);
            if !self.words.iter().all(|w| hay.contains(w.as_str())) {
                return false;
            }
        }
        self.filters.iter().all(|f| passes(f, e))
    }

    /// The indices of the entries that match, in index order.
    pub fn run(&self, index: &Index) -> Vec<usize> {
        (0..index.entries.len())
            .filter(|&i| self.matches(&index.entries[i]))
            .collect()
    }
}

/// Words with spaces between them; a quoted part is one word.
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `5`, `<5`, `<=5`, `>5`, `>=5`, `2-5` (or `2..5`).
fn range(v: &str) -> Option<(Bound, Bound)> {
    let num = |s: &str| s.trim().parse::<f64>().ok();
    if let Some(r) = v.strip_prefix("<=") {
        return Some((None, Some((num(r)?, true))));
    }
    if let Some(r) = v.strip_prefix(">=") {
        return Some((Some((num(r)?, true)), None));
    }
    if let Some(r) = v.strip_prefix('<') {
        return Some((None, Some((num(r)?, false))));
    }
    if let Some(r) = v.strip_prefix('>') {
        return Some((Some((num(r)?, false)), None));
    }
    if let Some((a, b)) = v.split_once("..").or_else(|| v.split_once('-')) {
        return Some((Some((num(a)?, true)), Some((num(b)?, true))));
    }
    let n = num(v)?;
    Some((Some((n, true)), Some((n, true))))
}

/// A day, a month or a year.
fn date(s: &str) -> Option<String> {
    let s = s.trim();
    let parts: Vec<&str> = s.split('-').collect();
    let right = parts.len() <= 3
        && parts
            .iter()
            .enumerate()
            .all(|(k, p)| p.len() == if k == 0 { 4 } else { 2 } && p.bytes().all(|b| b.is_ascii_digit()));
    right.then(|| s.to_string())
}

/// `2026-11-02`, `2026-11`, `<…`, `<=…`, `>…`, `>=…`, `a..b` or `none`.
fn dates(v: &str) -> Option<(DateBound, DateBound)> {
    if v == "none" {
        return Some((None, None));
    }
    for (mark, low, incl) in [
        ("<=", false, true),
        (">=", true, true),
        ("<", false, false),
        (">", true, false),
    ] {
        if let Some(r) = v.strip_prefix(mark) {
            let end = Some((date(r)?, incl));
            return Some(if low { (end, None) } else { (None, end) });
        }
    }
    let (a, b) = v.split_once("..").unwrap_or((v, v));
    Some((Some((date(a)?, true)), Some((date(b)?, true))))
}

/// `true` if the date `v` is in the range. A month is in the range as all
/// its days are: the date is compared up to the length of the end.
fn in_dates(v: &str, min: &DateBound, max: &DateBound) -> bool {
    if min.is_none() && max.is_none() {
        return v.is_empty();
    }
    if date(v).is_none() {
        return false;
    }
    let up_to = |n: usize| &v[..n.min(v.len())];
    let lo = min.as_ref().is_none_or(|(m, incl)| {
        let v = up_to(m.len());
        if *incl { v >= m.as_str() } else { v > m.as_str() }
    });
    let hi = max.as_ref().is_none_or(|(m, incl)| {
        let v = up_to(m.len());
        if *incl { v <= m.as_str() } else { v < m.as_str() }
    });
    lo && hi
}

/// The name of the status in English and in the language of the program.
fn status_text(e: &Entry) -> String {
    match e.details.status {
        Some(s) => format!("{}\n{}", s.label(), text::tr(s.label())),
        None => String::new(),
    }
}

fn find_hoop<'a>(hoops: &'a HoopCatalog, v: &str) -> Option<&'a HoopPreset> {
    hoops
        .hoops
        .iter()
        .find(|h| h.id.to_lowercase() == v)
        .or_else(|| hoops.hoops.iter().find(|h| h.name.to_lowercase().contains(v)))
}

/// The text that the words of a search look in, in lower case.
fn haystack(e: &Entry) -> String {
    let mut s = String::with_capacity(64 + e.notes.len());
    for part in [&e.name, &e.file, &e.folder, &e.notes, &e.format] {
        s.push_str(part);
        s.push('\n');
    }
    if let Some(m) = &e.machine {
        s.push_str(m);
        s.push('\n');
    }
    for t in &e.threads {
        s.push_str(&t.name);
        s.push('\n');
    }
    let d = &e.details;
    if !d.is_empty() {
        for part in [
            &d.customer,
            &d.number,
            &d.reference,
            &d.contact,
            &d.sales_person,
            &d.due,
            &d.garment,
            &status_text(e),
            &d.tags.join("\n"),
        ] {
            s.push_str(part);
            s.push('\n');
        }
    }
    s.to_lowercase()
}

/// `true` if a design of `w` × `h` mm fits the hoop, straight or turned.
pub fn fits(hoop: &HoopPreset, w: f64, h: f64) -> bool {
    hoop.positions.is_empty() && (hoop.fits(w, h, FIT_MARGIN_MM) || hoop.fits(h, w, FIT_MARGIN_MM))
}

fn passes(f: &Filter, e: &Entry) -> bool {
    match f {
        Filter::Text(field, texts) => {
            let d = &e.details;
            let v = match field {
                TextField::Customer => d.customer.to_lowercase(),
                TextField::Order => d.number.to_lowercase(),
                TextField::Reference => d.reference.to_lowercase(),
                TextField::Contact => d.contact.to_lowercase(),
                TextField::SalesPerson => d.sales_person.to_lowercase(),
                TextField::Garment => d.garment.to_lowercase(),
                TextField::Status => status_text(e).to_lowercase(),
                TextField::Tag => d.tags.join("\n").to_lowercase(),
                TextField::Format => e.format.clone(),
                TextField::Folder => e.folder.to_lowercase(),
                TextField::Name => e.name.to_lowercase(),
                TextField::Machine => e.machine.clone().unwrap_or_default().to_lowercase(),
            };
            match field {
                TextField::Format => texts.iter().any(|t| v == t.trim_start_matches('.')),
                _ => texts.iter().any(|t| v.contains(t.as_str())),
            }
        }
        Filter::Range { field, min, max } => {
            let v = field.value(e);
            let lo = min.is_none_or(|(m, incl)| if incl { v >= m } else { v > m });
            let hi = max.is_none_or(|(m, incl)| if incl { v <= m } else { v < m });
            e.error.is_none() && lo && hi
        }
        Filter::Date { field, min, max } => {
            let v = match field {
                DateField::Due => &e.details.due,
                DateField::Ordered => &e.details.ordered,
            };
            in_dates(v, min, max)
        }
        Filter::Fits(hoop) => e.error.is_none() && e.stitches > 0 && fits(hoop, e.width_mm, e.height_mm),
        Filter::Error(want) => e.error.is_some() == *want,
        Filter::Nothing(_) => false,
    }
}

/// The order of a sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Name,
    Folder,
    /// The date of the last change.
    Date,
    /// The area (width × height).
    Size,
    Stitches,
    Colors,
    Format,
    Customer,
    /// The due date of the order.
    Due,
    Status,
}

impl SortKey {
    pub const ALL: [SortKey; 10] = [
        SortKey::Name,
        SortKey::Folder,
        SortKey::Date,
        SortKey::Size,
        SortKey::Stitches,
        SortKey::Colors,
        SortKey::Format,
        SortKey::Customer,
        SortKey::Due,
        SortKey::Status,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "Name",
            SortKey::Folder => "Folder",
            SortKey::Date => "Date",
            SortKey::Size => "Size",
            SortKey::Stitches => "Stitches",
            SortKey::Colors => "Colors",
            SortKey::Format => "Format",
            SortKey::Customer => "Customer",
            SortKey::Due => "Due",
            SortKey::Status => "Status",
        }
    }

    /// The key for a command-line word (`name`, `date`, …).
    pub fn from_word(w: &str) -> Option<SortKey> {
        SortKey::ALL.into_iter().find(|k| k.label().eq_ignore_ascii_case(w))
    }
}

fn by_name(a: &Entry, b: &Entry) -> Ordering {
    a.name
        .to_lowercase()
        .cmp(&b.name.to_lowercase())
        .then_with(|| a.path.cmp(&b.path))
}

/// Sorts the entry indices `items` by `key` (a tie goes by name, then path).
pub fn sort(index: &Index, items: &mut [usize], key: SortKey, descending: bool) {
    let e = |i: usize| &index.entries[i];
    items.sort_by(|&a, &b| {
        let (a, b) = (e(a), e(b));
        let o = match key {
            SortKey::Name => Ordering::Equal,
            SortKey::Folder => a.folder.to_lowercase().cmp(&b.folder.to_lowercase()),
            SortKey::Date => a.modified.cmp(&b.modified),
            SortKey::Size => (a.width_mm * a.height_mm).total_cmp(&(b.width_mm * b.height_mm)),
            SortKey::Stitches => a.stitches.cmp(&b.stitches),
            SortKey::Colors => a.colors.cmp(&b.colors),
            SortKey::Format => a.format.cmp(&b.format),
            SortKey::Customer => a
                .details
                .customer
                .to_lowercase()
                .cmp(&b.details.customer.to_lowercase()),
            SortKey::Due => a.details.due.cmp(&b.details.due),
            SortKey::Status => a.details.status.cmp(&b.details.status),
        };
        // The designs with no value come last, up and down.
        let none = |e: &Entry| match key {
            SortKey::Customer => e.details.customer.is_empty(),
            SortKey::Due => e.details.due.is_empty(),
            SortKey::Status => e.details.status.is_none(),
            _ => false,
        };
        if none(a) != none(b) {
            return none(a).cmp(&none(b));
        }
        let o = o.then_with(|| by_name(a, b));
        if descending { o.reverse() } else { o }
    });
}

/// How the found entries are grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupKey {
    #[default]
    None,
    Folder,
    Format,
    Colors,
    /// The smallest of the given hoops that the design fits.
    Hoop,
    Customer,
    Status,
}

impl GroupKey {
    pub const ALL: [GroupKey; 7] = [
        GroupKey::None,
        GroupKey::Folder,
        GroupKey::Format,
        GroupKey::Colors,
        GroupKey::Hoop,
        GroupKey::Customer,
        GroupKey::Status,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroupKey::None => "No groups",
            GroupKey::Folder => "Folder",
            GroupKey::Format => "Format",
            GroupKey::Colors => "Colors",
            GroupKey::Hoop => "Smallest hoop",
            GroupKey::Customer => "Customer",
            GroupKey::Status => "Status",
        }
    }
}

/// A group of entries and its title.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub label: String,
    pub items: Vec<usize>,
}

/// Puts the (sorted) entry indices into groups. The groups are in order of
/// their label (hoops: smallest first); the items keep their order. For
/// [`GroupKey::Hoop`] the hoops are `hoops`.
pub fn group(index: &Index, items: &[usize], key: GroupKey, hoops: &[HoopPreset]) -> Vec<Group> {
    if key == GroupKey::None {
        return vec![Group {
            label: String::new(),
            items: items.to_vec(),
        }];
    }
    let mut by_area: Vec<&HoopPreset> = hoops.iter().filter(|h| h.positions.is_empty()).collect();
    by_area.sort_by(|a, b| (a.width_mm * a.height_mm).total_cmp(&(b.width_mm * b.height_mm)));
    // (order, label) for each item.
    let label = |e: &Entry| -> (usize, String) {
        if e.error.is_some() {
            return (usize::MAX, text::tr("Files that cannot be read").into());
        }
        match key {
            GroupKey::Folder => {
                let root = index
                    .roots
                    .get(e.root)
                    .and_then(|r| r.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let l = if e.folder.is_empty() {
                    root
                } else {
                    format!("{root}/{}", e.folder)
                };
                (0, l)
            }
            GroupKey::Format => (0, e.format.to_uppercase()),
            GroupKey::Colors => (
                e.colors,
                if e.colors == 1 {
                    text::tr("1 color").into()
                } else {
                    text::fill("{} colors", &[&e.colors])
                },
            ),
            GroupKey::Hoop => match by_area.iter().position(|h| fits(h, e.width_mm, e.height_mm)) {
                Some(k) => (k, by_area[k].name.clone()),
                None => (usize::MAX - 1, text::tr("Larger than the hoops").into()),
            },
            GroupKey::Customer => match e.details.customer.as_str() {
                "" => (1, text::tr("No customer").into()),
                c => (0, c.to_string()),
            },
            GroupKey::Status => match e.details.status {
                Some(s) => (s as usize, text::tr(s.label()).into()),
                None => (usize::MAX - 1, text::tr("No status").into()),
            },
            GroupKey::None => unreachable!(),
        }
    };
    let mut groups: Vec<(usize, Group)> = Vec::new();
    let mut places: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for &i in items {
        let (order, l) = label(&index.entries[i]);
        match places.get(&l) {
            Some(&k) => groups[k].1.items.push(i),
            None => {
                places.insert(l.clone(), groups.len());
                groups.push((
                    order,
                    Group {
                        label: l,
                        items: vec![i],
                    },
                ));
            }
        }
    }
    groups.sort_by(|(oa, a), (ob, b)| {
        oa.cmp(ob)
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });
    groups.into_iter().map(|(_, g)| g).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::index::EntryThread;
    use emb_model::Rgb;

    pub(crate) fn entry(name: &str, folder: &str, format: &str, w: f64, h: f64, colors: usize) -> Entry {
        Entry {
            path: PathBuf::from(format!("/lib/{folder}/{name}.{format}")),
            root: 0,
            folder: folder.into(),
            file: format!("{name}.{format}"),
            name: name.into(),
            format: format.into(),
            bytes: 2048,
            modified: 1_700_000_000,
            width_mm: w,
            height_mm: h,
            stitches: (w * h) as usize,
            colors,
            trims: colors,
            threads: vec![EntryThread {
                name: "Navy".into(),
                color: Rgb(0, 0, 100),
            }],
            machine: Some("husqvarna_topaz20".into()),
            notes: String::new(),
            thumb: None,
            error: None,
            details: Default::default(),
        }
    }

    /// One order in 5,000 designs in less than a second (P28 Milestone 4),
    /// with the read of the index file, the sort and the groups.
    #[test]
    fn an_order_in_5000_designs_is_found_in_less_than_a_second() {
        use emb_model::order::DesignStatus;
        let mut idx = Index {
            version: crate::INDEX_VERSION,
            roots: vec![PathBuf::from("/lib")],
            entries: Vec::new(),
        };
        for k in 0..5000 {
            let mut e = entry(
                &format!("Design {k}"),
                &format!("folder {}", k % 60),
                "dst",
                90.0,
                80.0,
                4,
            );
            e.notes = "Tear-away stabilizer, sew slowly on the edge. ".repeat(8);
            e.details = crate::Details {
                customer: format!("Customer {}", k % 700),
                number: format!("A-{k:05}"),
                due: format!("2026-{:02}-{:02}", k % 12 + 1, k % 28 + 1),
                status: Some(DesignStatus::ALL[k % 5]),
                tags: vec!["club".into(), "sport".into()],
                ..Default::default()
            };
            idx.entries.push(e);
        }
        let dir = crate::index::tests::tmp("speed");
        idx.save(&dir.join("index.json")).unwrap();
        let start = std::time::Instant::now();
        let idx = Index::load(&dir.join("index.json"));
        let read = start.elapsed();
        let hoops = HoopCatalog::builtin();
        for (text, count) in [
            ("A-04321", 1),
            ("order:a-04321", 1),
            ("customer:\"customer 12\" due:2026-11", 0),
        ] {
            let start = std::time::Instant::now();
            let mut found = Query::parse(text, &hoops).run(&idx);
            sort(&idx, &mut found, SortKey::Due, false);
            let all: Vec<usize> = (0..idx.entries.len()).collect();
            let groups = group(&idx, &all, GroupKey::Customer, &[]);
            let time = start.elapsed();
            println!("{text}: {time:?} (the index file: {read:?})");
            assert!(count == 0 || found.len() == count, "{text}: {}", found.len());
            assert_eq!(groups.len(), 700);
            assert!(time.as_secs_f64() < 1.0, "{text}: {time:?}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_details_are_found_sorted_and_grouped() {
        use emb_model::order::DesignStatus::{Approved, InWork};
        let mut idx = sample();
        for (k, customer, number, due, status, tag) in [
            (0, "Riverside FC", "A-1042", "2026-11-02", Some(InWork), "club"),
            (1, "Lakeside", "A-1043", "2026-11-20", Some(Approved), "club"),
            (2, "lakeside", "B-7", "2026-12-01", None, "caps"),
        ] {
            idx.entries[k].details = crate::Details {
                customer: customer.into(),
                number: number.into(),
                due: due.into(),
                status,
                tags: vec![tag.into()],
                ..Default::default()
            };
        }
        let find = |t: &str| names(&idx, &Query::parse(t, &HoopCatalog::builtin()).run(&idx));
        assert_eq!(find("riverside"), ["Rose"]);
        assert_eq!(find("a-1043"), ["Tulip"]);
        assert_eq!(find("customer:lakeside"), ["Tulip", "Team logo"]);
        assert_eq!(find("order:A-10"), ["Rose", "Tulip"]);
        assert_eq!(find("due:2026-11"), ["Rose", "Tulip"]);
        assert_eq!(find("due:2026-11-02"), ["Rose"]);
        assert_eq!(find("due:<2026-11-20"), ["Rose"]);
        assert_eq!(find("due:<=2026-11"), ["Rose", "Tulip"]);
        assert_eq!(find("due:>2026-11"), ["Team logo"]);
        assert_eq!(find("due:2026-11-10..2026-12"), ["Tulip", "Team logo"]);
        assert_eq!(find("due:none"), ["Big eagle", "broken"]);
        assert_eq!(find("tag:club status:approved"), ["Tulip"]);
        assert_eq!(find("status:\"in work\""), ["Rose"]);
        let q = Query::parse("due:friday", &HoopCatalog::builtin());
        assert!(q.problems()[0].contains("needs a date"), "{:?}", q.problems());
        // A date that the user typed in another way does not stop the search.
        idx.entries[3].details.due = "nächste Woche".into();
        let find = |t: &str| names(&idx, &Query::parse(t, &HoopCatalog::builtin()).run(&idx));
        assert_eq!(find("due:>2026-11"), ["Team logo"]);
        idx.entries[3].details.due.clear();
        let mut all: Vec<usize> = (0..5).collect();
        sort(&idx, &mut all, SortKey::Due, false);
        assert_eq!(names(&idx, &all)[..3], ["Rose", "Tulip", "Team logo"]);
        sort(&idx, &mut all, SortKey::Due, true);
        assert_eq!(names(&idx, &all)[..3], ["Team logo", "Tulip", "Rose"], "no date: last");
        sort(&idx, &mut all, SortKey::Name, false);
        let labels = |key| -> Vec<String> { group(&idx, &all, key, &[]).into_iter().map(|g| g.label).collect() };
        assert_eq!(
            labels(GroupKey::Status),
            ["In work", "Approved", "No status", "Files that cannot be read"]
        );
        assert_eq!(labels(GroupKey::Customer)[..2], ["lakeside", "Lakeside"]);
    }

    fn sample() -> Index {
        let mut broken = entry("broken", "old", "vp3", 0.0, 0.0, 0);
        broken.error = Some("bad file".into());
        let mut rose = entry("Rose", "flowers", "vp3", 90.0, 80.0, 4);
        rose.notes = "For the spring show".into();
        Index {
            version: crate::INDEX_VERSION,
            roots: vec![PathBuf::from("/lib")],
            entries: vec![
                rose,
                entry("Tulip", "flowers", "dst", 60.0, 120.0, 2),
                entry("Team logo", "caps/2026", "pes", 110.0, 50.0, 3),
                entry("Big eagle", "jackets", "vp3", 240.0, 180.0, 6),
                broken,
            ],
        }
    }

    fn names(index: &Index, items: &[usize]) -> Vec<String> {
        items.iter().map(|&i| index.entries[i].name.clone()).collect()
    }

    fn find(text: &str) -> Vec<String> {
        let idx = sample();
        let q = Query::parse(text, &HoopCatalog::builtin());
        names(&idx, &q.run(&idx))
    }

    #[test]
    fn words_and_filters() {
        assert_eq!(find("").len(), 5);
        assert_eq!(find("flowers"), ["Rose", "Tulip"]);
        assert_eq!(find("SPRING"), ["Rose"], "notes, any case");
        assert_eq!(find("navy tulip"), ["Tulip"], "thread names; all words");
        assert_eq!(find("\"team logo\""), ["Team logo"]);
        assert_eq!(find("format:vp3"), ["Rose", "Big eagle", "broken"]);
        assert_eq!(find("format:dst,pes"), ["Tulip", "Team logo"]);
        assert_eq!(find("folder:caps"), ["Team logo"]);
        assert_eq!(find("colors:<4"), ["Tulip", "Team logo"]);
        assert_eq!(find("colors:<=4"), ["Rose", "Tulip", "Team logo"]);
        assert_eq!(find("colors:3-6 width:>100"), ["Team logo", "Big eagle"]);
        assert_eq!(find("colors:6"), ["Big eagle"]);
        assert_eq!(find("error:yes"), ["broken"]);
        assert_eq!(find("error:no").len(), 4);
        // The Topaz crown hoop: 200 × 260, inside a 5 mm margin, turned too.
        assert_eq!(find("fits:topaz20_crown"), ["Rose", "Tulip", "Team logo", "Big eagle"]);
        // The square hoop (120 × 120): 110 × 110 inside the margin.
        assert_eq!(find("fits:splendid"), ["Rose", "Team logo"]);
        // An unknown key is a word; a filter with no number finds nothing.
        assert!(find("size:big").is_empty());
        let q = Query::parse("colors:many fits:nohoop", &HoopCatalog::builtin());
        assert_eq!(q.problems().len(), 2);
        assert!(q.run(&sample()).is_empty());
    }

    #[test]
    fn sort_and_group() {
        let idx = sample();
        let mut all: Vec<usize> = (0..idx.entries.len()).collect();
        sort(&idx, &mut all, SortKey::Name, false);
        assert_eq!(names(&idx, &all), ["Big eagle", "broken", "Rose", "Team logo", "Tulip"]);
        sort(&idx, &mut all, SortKey::Size, true);
        assert_eq!(names(&idx, &all)[0], "Big eagle");
        assert_eq!(names(&idx, &all)[4], "broken");
        sort(&idx, &mut all, SortKey::Colors, false);
        let g = group(&idx, &all, GroupKey::Colors, &[]);
        let labels: Vec<&str> = g.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "2 colors",
                "3 colors",
                "4 colors",
                "6 colors",
                "Files that cannot be read"
            ]
        );
        let g = group(&idx, &all, GroupKey::Folder, &[]);
        assert_eq!(g[0].label, "lib/caps/2026");
        assert_eq!(names(&idx, &g[1].items), ["Tulip", "Rose"]);
        // Hoops of the Topaz 20: the square hoop first, then the crown hoop.
        let cat = HoopCatalog::builtin();
        let topaz: Vec<HoopPreset> = ["topaz20_crown", "topaz20_splendid_square"]
            .iter()
            .map(|id| cat.get(id).unwrap().clone())
            .collect();
        sort(&idx, &mut all, SortKey::Name, false);
        let g = group(&idx, &all, GroupKey::Hoop, &topaz);
        let labels: Vec<&str> = g.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels.len(), 3, "{labels:?}");
        assert!(labels[0].contains("Splendid") && labels[1].contains("Crown"));
        assert_eq!(names(&idx, &g[0].items), ["Rose", "Team logo"]);
        assert_eq!(names(&idx, &g[1].items), ["Big eagle", "Tulip"]);
    }
}
