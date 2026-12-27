//! Order details of a design (P13 Milestone 2): the customer, the order
//! number, the garment, the sizes and quantities, the placement and the due
//! date. The worksheet, the approval sheet, the quote and the design
//! properties CSV show them. A design has no order until the user types one
//! (`Design::order`); a template keeps no order.

use serde::{Deserialize, Serialize};

use crate::quote::{MAX_PRICE, MAX_QUANTITY, Order};

/// The pieces of one size, for example "M" and 20.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeCount {
    pub size: String,
    pub count: u32,
}

/// The pieces of one garment color, a count for each size of the order
/// (`OrderInfo::sizes`, in that order), or one count with no sizes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ColorCount {
    pub color: String,
    #[serde(default)]
    pub counts: Vec<u32>,
}

impl ColorCount {
    pub fn total(&self) -> u64 {
        self.counts.iter().map(|n| u64::from(*n)).sum()
    }
}

/// The most sizes and the most garment colors of the table of an order that
/// the program makes.
pub const MAX_SIZES: usize = 30;
pub const MAX_COLORS: usize = 50;
/// The longest text of a one-line field of an order that the windows take.
pub const MAX_FIELD_CHARS: usize = 200;

/// Where the work on a design is (P28 Milestone 1, ADR 0270).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesignStatus {
    Requested,
    InWork,
    InReview,
    Approved,
    InProduction,
}

impl DesignStatus {
    pub const ALL: [DesignStatus; 5] = [
        DesignStatus::Requested,
        DesignStatus::InWork,
        DesignStatus::InReview,
        DesignStatus::Approved,
        DesignStatus::InProduction,
    ];

    /// The name of the status (English; the program shows it translated).
    pub fn label(self) -> &'static str {
        match self {
            DesignStatus::Requested => "Requested",
            DesignStatus::InWork => "In work",
            DesignStatus::InReview => "In review",
            DesignStatus::Approved => "Approved",
            DesignStatus::InProduction => "Sent to production",
        }
    }
}

/// The order of a design.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OrderInfo {
    pub customer: String,
    /// The order number of the shop. The worksheet barcode has it.
    pub number: String,
    /// The garment, for example "Polo shirt".
    pub garment: String,
    pub garment_color: String,
    /// The pieces of each size. With no sizes, [`OrderInfo::quantity`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<SizeCount>,
    /// The number of pieces when the order has no sizes. 0: one piece.
    pub quantity: u32,
    /// Where the design goes, for example "Left chest".
    pub placement: String,
    /// The due date, as the user types it (for example 2026-11-02).
    pub due: String,
    /// The name of the price list of the quote. Empty: the first list.
    pub price_list: String,
    /// The design is new, so the quote has the digitizing price.
    pub new_design: bool,
    pub rush: bool,
    /// The price of one garment, if the shop supplies them.
    pub garment_price: f64,
    /// Notes for this order (the design notes are for all orders).
    pub notes: String,
    /// The person at the customer (P28 Milestone 1).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub contact: String,
    /// The person of the shop who has the order.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sales_person: String,
    /// The reference of the customer, for example the number of their own
    /// order.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reference: String,
    /// The date of the order, as the user types it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ordered: String,
    /// The table of colors and sizes: a row for each garment color. The
    /// sums are in `sizes` (or `quantity`) and the names in
    /// `garment_color` ([`OrderInfo::cleaned`]), so all that reads only
    /// these is right. Empty: the garment has one color.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<ColorCount>,
}

impl OrderInfo {
    /// True if the order has no values, so the design needs no order.
    pub fn is_empty(&self) -> bool {
        *self == OrderInfo::default()
    }

    /// The number of pieces: the sum of the sizes, or the quantity (at
    /// least 1).
    pub fn total_quantity(&self) -> u32 {
        let sizes: u64 = self.sizes.iter().map(|s| u64::from(s.count)).sum();
        let q = if self.sizes.is_empty() {
            u64::from(self.quantity)
        } else {
            sizes
        };
        q.clamp(1, u64::from(MAX_QUANTITY)) as u32
    }

    /// The sizes as text, for example "S 10, M 20, L 5". Empty with no
    /// sizes.
    pub fn sizes_text(&self) -> String {
        self.sizes
            .iter()
            .filter(|s| s.count > 0)
            .map(|s| format!("{} {}", s.size.trim(), s.count))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The order of the quote.
    pub fn quote_order(&self) -> Order {
        let g = self.garment_price;
        Order {
            quantity: self.total_quantity(),
            new_design: self.new_design,
            rush: self.rush,
            garment_price: if g.is_finite() { g.clamp(0.0, MAX_PRICE) } else { 0.0 },
        }
    }

    /// The garment and its color as one text, for example "Polo shirt,
    /// navy".
    pub fn garment_text(&self) -> String {
        [self.garment.trim(), self.garment_color.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The rows of the order for a sheet: a name and a value, only the
    /// values that are set. The names are English, from [`ROW_LABELS`]
    /// (the sheets translate them, ADR 0083).
    pub fn rows(&self) -> Vec<(&'static str, String)> {
        let mut rows = Vec::new();
        let mut add = |k: &'static str, v: String| {
            if !v.trim().is_empty() {
                rows.push((k, v.trim().to_string()));
            }
        };
        add("Order number", self.number.clone());
        add("Customer reference", self.reference.clone());
        add("Customer", self.customer.clone());
        add("Contact", self.contact.clone());
        add("Sales person", self.sales_person.clone());
        // The colors of a table are in the table.
        add(
            "Garment",
            if self.color_rows().next().is_some() {
                self.garment.clone()
            } else {
                self.garment_text()
            },
        );
        let quantity = if self.sizes.is_empty() {
            if self.quantity > 0 {
                self.quantity.to_string()
            } else {
                String::new()
            }
        } else {
            match self.sizes_text() {
                sizes if sizes.is_empty() => self.total_quantity().to_string(),
                sizes => format!("{} ({sizes})", self.total_quantity()),
            }
        };
        add("Quantity", quantity);
        add("Placement", self.placement.clone());
        add("Order date", self.ordered.clone());
        add("Due", self.due.clone());
        rows
    }

    /// The order with each value in its range: no sizes with no name and no
    /// count, a quantity and a garment price in their ranges.
    pub fn cleaned(&self) -> OrderInfo {
        let mut o = self.clone();
        if o.colors.is_empty() {
            o.sizes.retain(|s| !s.size.trim().is_empty() || s.count > 0);
        } else {
            o.sum_colors();
        }
        for s in &mut o.sizes {
            s.count = s.count.min(MAX_QUANTITY);
        }
        o.quantity = o.quantity.min(MAX_QUANTITY);
        o.garment_price = if o.garment_price.is_finite() {
            o.garment_price.clamp(0.0, MAX_PRICE)
        } else {
            0.0
        };
        o
    }

    /// Puts the sums of the table of colors and sizes in the sizes (or in
    /// the quantity with no sizes), and the names of the colors in the
    /// garment color.
    fn sum_colors(&mut self) {
        let n = self.sizes.len().max(1);
        let mut sums = vec![0u64; n];
        for c in &mut self.colors {
            c.counts.resize(n, 0);
            for (sum, count) in sums.iter_mut().zip(&mut c.counts) {
                *count = (*count).min(MAX_QUANTITY);
                *sum += u64::from(*count);
            }
        }
        let sums = sums.into_iter().map(|s| s.min(u64::from(MAX_QUANTITY)) as u32);
        if self.sizes.is_empty() {
            self.quantity = sums.sum();
        } else {
            for (s, sum) in self.sizes.iter_mut().zip(sums) {
                s.count = sum;
            }
        }
        self.garment_color = self
            .colors
            .iter()
            .map(|c| c.color.trim())
            .filter(|c| !c.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }

    /// Starts the table of colors and sizes: the garment color and the
    /// counts of now are its first row, and a second row is empty.
    pub fn start_colors(&mut self) {
        if !self.colors.is_empty() {
            return;
        }
        let counts = if self.sizes.is_empty() {
            vec![self.quantity]
        } else {
            self.sizes.iter().map(|s| s.count).collect()
        };
        self.colors = vec![
            ColorCount {
                color: self.garment_color.trim().to_string(),
                counts,
            },
            ColorCount::default(),
        ];
        self.sum_colors();
    }

    /// Adds a size. A size of a list has one piece (a row with no name and
    /// no pieces goes away); a size of the table of colors has none.
    pub fn add_size(&mut self, size: &str) {
        self.sizes.push(SizeCount {
            size: size.to_string(),
            count: 1,
        });
        let n = self.sizes.len();
        for c in &mut self.colors {
            // The one count of a table with no sizes goes to the first size.
            if n > 1 || c.counts.is_empty() {
                c.counts.resize(n - 1, 0);
                c.counts.push(0);
            }
        }
    }

    /// Takes the size `i` out of the order and out of the table.
    pub fn remove_size(&mut self, i: usize) {
        if i >= self.sizes.len() {
            return;
        }
        self.sizes.remove(i);
        for c in &mut self.colors {
            if self.sizes.is_empty() {
                // The pieces stay: they have no size now.
                c.counts.truncate(1);
            } else if i < c.counts.len() {
                c.counts.remove(i);
            }
        }
    }

    /// The rows of the table that have a color or pieces, for the sheets.
    pub fn color_rows(&self) -> impl Iterator<Item = &ColorCount> {
        self.colors
            .iter()
            .filter(|c| !c.color.trim().is_empty() || c.total() > 0)
    }

    /// A file name part from the order number: the characters that a file
    /// name cannot have become `-`. Empty if the order has no number.
    pub fn file_part(&self) -> String {
        file_text(&self.number)
    }
}

/// `text` as a part of a file name: the characters that a file name cannot
/// have become `-`.
pub fn file_text(text: &str) -> String {
    text.trim()
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect()
}

/// The names of the rows of [`OrderInfo::rows`].
pub const ROW_LABELS: [&str; 10] = [
    "Order number",
    "Customer reference",
    "Customer",
    "Contact",
    "Sales person",
    "Garment",
    "Quantity",
    "Placement",
    "Order date",
    "Due",
];

/// The tags of a text with commas between them: no empty tag, and each tag
/// one time (capital letters do not matter).
pub fn tags_from(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in text
        .split([',', ';', '、', '，'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        if !out.iter().any(|x| x.to_lowercase() == t.to_lowercase()) {
            out.push(t.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_have_the_row_labels() {
        let o = OrderInfo {
            number: "1".into(),
            customer: "c".into(),
            garment: "g".into(),
            quantity: 2,
            placement: "p".into(),
            due: "d".into(),
            contact: "a".into(),
            sales_person: "s".into(),
            reference: "r".into(),
            ordered: "o".into(),
            ..OrderInfo::default()
        };
        let labels: Vec<&str> = o.rows().iter().map(|r| r.0).collect();
        assert_eq!(labels, ROW_LABELS);
    }

    fn order() -> OrderInfo {
        OrderInfo {
            customer: "Riverside FC".into(),
            number: "A-1042".into(),
            garment: "Polo shirt".into(),
            garment_color: "Navy".into(),
            sizes: vec![
                SizeCount {
                    size: "S".into(),
                    count: 10,
                },
                SizeCount {
                    size: "M".into(),
                    count: 20,
                },
                SizeCount {
                    size: "XL".into(),
                    count: 0,
                },
            ],
            quantity: 3,
            placement: "Left chest".into(),
            due: "2026-11-02".into(),
            garment_price: 4.5,
            rush: true,
            ..OrderInfo::default()
        }
    }

    #[test]
    fn quantity_from_sizes_or_the_quantity() {
        let o = order();
        assert_eq!(o.total_quantity(), 30);
        assert_eq!(o.sizes_text(), "S 10, M 20");
        let q = o.quote_order();
        assert_eq!((q.quantity, q.rush, q.garment_price), (30, true, 4.5));
        let plain = OrderInfo { sizes: Vec::new(), ..o };
        assert_eq!(plain.total_quantity(), 3);
        assert_eq!(OrderInfo::default().total_quantity(), 1);
    }

    #[test]
    fn rows_for_the_sheets() {
        let rows = order().rows();
        let get = |k: &str| rows.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(get("Order number").as_deref(), Some("A-1042"));
        assert_eq!(get("Garment").as_deref(), Some("Polo shirt, Navy"));
        assert_eq!(get("Quantity").as_deref(), Some("30 (S 10, M 20)"));
        assert_eq!(get("Due").as_deref(), Some("2026-11-02"));
        // Only the values that are set.
        let only = OrderInfo {
            customer: "Ann".into(),
            ..OrderInfo::default()
        };
        assert_eq!(only.rows(), vec![("Customer", "Ann".to_string())]);
        assert!(OrderInfo::default().is_empty());
        assert!(!only.is_empty());
    }

    #[test]
    fn cleaned_and_file_part() {
        let mut o = order();
        o.sizes.push(SizeCount {
            size: " ".into(),
            count: 0,
        });
        o.garment_price = f64::NAN;
        o.quantity = u32::MAX;
        let c = o.cleaned();
        assert_eq!(c.sizes.len(), 3, "the empty row goes; XL with 0 stays");
        assert_eq!(c.garment_price, 0.0);
        assert_eq!(c.quantity, MAX_QUANTITY);
        let o = OrderInfo {
            number: " 2026/11:7 ".into(),
            ..OrderInfo::default()
        };
        assert_eq!(o.file_part(), "2026-11-7");
        assert_eq!(OrderInfo::default().file_part(), "");
    }

    #[test]
    fn the_table_of_colors_and_sizes_keeps_the_sums() {
        let mut o = order();
        o.start_colors();
        assert_eq!(o.colors[0].color, "Navy");
        assert_eq!(o.colors[0].counts, [10, 20, 0]);
        o.colors[1] = ColorCount {
            color: "Red".into(),
            counts: vec![1, 2],
        };
        let c = o.cleaned();
        assert_eq!(c.garment_color, "Navy, Red");
        assert_eq!(c.sizes_text(), "S 11, M 22");
        assert_eq!(c.total_quantity(), 33);
        assert_eq!(c.colors[1].counts, [1, 2, 0], "a count for each size");
        assert_eq!(c.cleaned(), c, "a second time changes nothing");
        // A size in and out.
        let mut o = c.clone();
        o.add_size("XXL");
        assert_eq!(o.cleaned().sizes[3].count, 0);
        o.remove_size(0);
        let o2 = o.cleaned();
        assert_eq!(o2.sizes_text(), "M 22");
        assert_eq!(o2.sizes.len(), 3, "the empty size stays in the table");
        // No size at all: the count of the first one stays.
        o.remove_size(2);
        o.remove_size(1);
        o.remove_size(0);
        assert_eq!(o.cleaned().total_quantity(), 22);
        assert_eq!(o.cleaned().quantity, 22);
        o.add_size("M");
        assert_eq!(o.cleaned().sizes_text(), "M 22", "the pieces go to the first size");
        // Values of a damaged file.
        let big = OrderInfo {
            colors: vec![
                ColorCount {
                    color: String::new(),
                    counts: vec![u32::MAX; 40]
                };
                3
            ],
            ..order()
        };
        assert_eq!(big.cleaned().sizes[0].count, MAX_QUANTITY);
        assert_eq!(big.total_quantity(), 30, "the file as it is");
        // Rows with nothing do not print.
        assert_eq!(c.color_rows().count(), 2);
        let mut empty = OrderInfo::default();
        empty.start_colors();
        assert_eq!(empty.color_rows().count(), 0);
        assert_eq!(empty.cleaned().total_quantity(), 1);
    }

    #[test]
    fn an_order_of_before_has_no_new_fields_in_its_file() {
        let s = serde_json::to_string(&order()).unwrap();
        for key in ["contact", "sales_person", "reference", "ordered", "colors"] {
            assert!(!s.contains(&format!("\"{key}\"")), "{key}");
        }
    }

    #[test]
    fn tags_of_a_text() {
        assert_eq!(tags_from(" club, Sport ,,sport; 花、鳥"), ["club", "Sport", "花", "鳥"]);
        assert!(tags_from(" , ").is_empty());
    }

    #[test]
    fn a_design_with_and_without_an_order() {
        let mut d = crate::Design::new("Badge");
        let s = serde_json::to_string(&d).unwrap();
        assert!(!s.contains("\"order\""), "an old program reads it as before");
        assert!(serde_json::from_str::<crate::Design>(&s).unwrap().order.is_none());
        d.order = Some(order());
        let s = serde_json::to_string(&d).unwrap();
        assert_eq!(serde_json::from_str::<crate::Design>(&s).unwrap().order, Some(order()));
    }

    #[test]
    fn json_round_trip() {
        let o = order();
        let s = serde_json::to_string(&o).unwrap();
        assert_eq!(serde_json::from_str::<OrderInfo>(&s).unwrap(), o);
        // An order from a later program with an unknown field still opens.
        let later = s.replacen('{', "{\"tracking\":\"x\",", 1);
        assert_eq!(serde_json::from_str::<OrderInfo>(&later).unwrap(), o);
    }
}
