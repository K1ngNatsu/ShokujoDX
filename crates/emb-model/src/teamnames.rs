//! Team names (P4 Milestone 6, ADR 0020): one design, many names.
//!
//! Lettering objects of the design are the columns (for example a name
//! and a number). Each row of the list has a value for each column and a
//! quantity. `emb-letter` makes the design of a row (the lettering objects
//! with the values of the row) and a layout of all rows in one design.

use serde::{Deserialize, Serialize};

use crate::ObjectId;

/// A lettering object whose text changes for each row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamColumn {
    pub object: ObjectId,
    /// The column title, for example "Name" or "Number".
    pub title: String,
    /// A longer text gets a smaller height, so that it is at most this wide
    /// (mm). `None`: no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width_mm: Option<f64>,
    /// Show made the text smaller for `max_width_mm`: the height of the
    /// lettering object without that, and the height that it has now (mm).
    /// The other rows start from the first one. A height that the user
    /// gives the object after that is the new height for all rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_height_mm: Option<(f64, f64)>,
    /// The values are not sewn: they go in the name of the file of the row (P32,
    /// ADR 0345). `object` has no meaning then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub file_only: bool,
}

impl TeamColumn {
    /// A column whose values go only in the names of the files.
    pub fn for_file(title: &str) -> TeamColumn {
        TeamColumn {
            object: ObjectId(0),
            title: title.to_string(),
            max_width_mm: None,
            shown_height_mm: None,
            file_only: true,
        }
    }

    /// The height of the text of the column with no limit of the width,
    /// for a lettering object that is `now` mm high.
    pub fn full_height(&self, now: f64) -> f64 {
        match self.shown_height_mm {
            Some((full, shown)) if (shown - now).abs() < 1e-9 && full >= now && full.is_finite() => full,
            _ => now,
        }
    }
}

/// One row: a value for each column, and how many to sew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamRow {
    pub values: Vec<String>,
    #[serde(default = "one")]
    pub quantity: u32,
}

fn one() -> u32 {
    1
}

impl TeamRow {
    /// The first value that is not empty (to name files).
    pub fn label(&self) -> &str {
        self.values
            .iter()
            .map(|v| v.trim())
            .find(|v| !v.is_empty())
            .unwrap_or("")
    }
}

/// The most pieces of one row. A damaged file can have a larger number.
pub const MAX_QUANTITY: u32 = 999;

/// The team names of a design.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TeamNames {
    pub columns: Vec<TeamColumn>,
    pub rows: Vec<TeamRow>,
}

impl TeamNames {
    /// The number of designs to sew (the sum of the quantities).
    pub fn total(&self) -> u32 {
        self.rows
            .iter()
            .map(|r| r.quantity.min(MAX_QUANTITY))
            .fold(0, u32::saturating_add)
    }

    /// The name of the file of `row` with no name of the design: the first
    /// value that is sewn, and then each value that goes only in the name.
    pub fn file_label(&self, row: &TeamRow) -> String {
        let value = |i: usize| row.values.get(i).map(|v| v.trim()).filter(|v| !v.is_empty());
        let only = |i: &usize| self.columns.get(*i).is_some_and(|c| c.file_only);
        let sewn = (0..row.values.len()).filter(|i| !only(i)).find_map(value);
        let more = (0..row.values.len()).filter(only).filter_map(value);
        sewn.into_iter().chain(more).collect::<Vec<_>>().join(" - ")
    }

    /// Adds rows from text: one row for each line; the values are separated
    /// by tabs, commas or semicolons (the first of these in the line), and
    /// may be in double quotes. With `header`, the first line is skipped.
    /// Returns the number of rows added.
    pub fn import_text(&mut self, text: &str, header: bool) -> usize {
        let n = self.columns.len().max(1);
        let before = self.rows.len();
        // A spreadsheet on Windows puts a byte order mark first.
        let text = text.trim_start_matches('\u{feff}');
        for line in rows_of(text).into_iter().skip(usize::from(header)) {
            if line.trim().is_empty() {
                continue;
            }
            let mut values = split_line(line);
            values.resize(n, String::new());
            self.rows.push(TeamRow { values, quantity: 1 });
        }
        self.rows.len() - before
    }

    /// Makes each row have a value for each column.
    pub fn fit_rows(&mut self) {
        let n = self.columns.len().max(1);
        for r in &mut self.rows {
            r.values.resize(n, String::new());
        }
    }
}

/// The rows of a list: its lines. A line break in quotes is a part of its
/// value (the text of a badge has lines, ADR 0293). As in a spreadsheet, a
/// quote opens a value only at its start, so an inch sign in a name does not
/// take the next lines.
fn rows_of(text: &str) -> Vec<&str> {
    let mut rows = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    // At the start of a value, with spaces before it.
    let mut fresh = true;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' if quoted && chars.peek().is_some_and(|x| x.1 == '"') => {
                chars.next();
            }
            '"' if quoted => quoted = false,
            // Without a second quote, it is a sign of the text.
            '"' if fresh => quoted = text[i + 1..].contains('"'),
            '\n' if !quoted => {
                rows.push(text[start..i].trim_end_matches('\r'));
                start = i + 1;
                fresh = true;
                continue;
            }
            _ => {}
        }
        fresh = !quoted && (matches!(c, '\t' | ',' | ';') || (fresh && c == ' '));
    }
    if start < text.len() {
        rows.push(&text[start..]);
    }
    rows
}

/// The values of one line of a CSV or tab-separated list.
pub fn split_line(line: &str) -> Vec<String> {
    let sep = ['\t', ',', ';'].into_iter().find(|c| line.contains(*c));
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            // As in `rows_of`: a quote in a value is a sign of the text.
            '"' if cur.trim().is_empty() => quoted = true,
            c if Some(c) == sep && !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            // The line breaks of the text of lettering.
            '\r' if chars.peek() == Some(&'\n') => {}
            c => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_csv_and_tabs() {
        let mut t = TeamNames {
            columns: vec![
                TeamColumn {
                    object: ObjectId(1),
                    title: "Name".into(),
                    max_width_mm: None,
                    shown_height_mm: None,
                    file_only: false,
                },
                TeamColumn {
                    object: ObjectId(2),
                    title: "Number".into(),
                    max_width_mm: None,
                    shown_height_mm: None,
                    file_only: false,
                },
            ],
            rows: vec![],
        };
        let n = t.import_text("Name,Number\nAnna,7\n\"O'Brien, Sean\",12\nLee\n", true);
        assert_eq!(n, 3);
        assert_eq!(t.rows[1].values, ["O'Brien, Sean", "12"]);
        assert_eq!(t.rows[2].values, ["Lee", ""]);
        t.import_text("Max\t23", false);
        assert_eq!(t.rows[3].values, ["Max", "23"]);
        assert_eq!(split_line("a;\"b\"\"c\";d"), ["a", "b\"c", "d"]);
        t.rows[0].quantity = 3;
        assert_eq!(t.total(), 6);
        assert_eq!(t.rows[0].label(), "Anna");
        // A column that goes only in the name of the file.
        t.columns.insert(0, TeamColumn::for_file("Order"));
        t.rows[0].values = vec!["A/17".into(), "Anna".into(), "7".into()];
        assert_eq!(t.file_label(&t.rows[0]), "Anna - A/17");
        t.rows[0].values[1].clear();
        assert_eq!(t.file_label(&t.rows[0]), "7 - A/17");
        let text = serde_json::to_string(&t).unwrap();
        assert_eq!(text.matches("file_only").count(), 1);
        assert_eq!(serde_json::from_str::<TeamNames>(&text).unwrap(), t);
    }

    #[test]
    fn import_leaves_out_the_byte_order_mark() {
        let mut t = TeamNames {
            columns: vec![],
            rows: vec![],
        };
        t.import_text("\u{feff}Anna\nLee", false);
        assert_eq!(t.rows[0].values[0], "Anna");
    }

    /// The review of P27: a badge is one text with line breaks.
    #[test]
    fn a_quoted_value_can_have_line_breaks() {
        let mut t = TeamNames {
            columns: vec![TeamColumn {
                object: ObjectId(1),
                title: "Badge".into(),
                max_width_mm: None,
                shown_height_mm: None,
                file_only: false,
            }],
            rows: vec![],
        };
        t.columns.push(t.columns[0].clone());
        let text = "Badge,No\r\n\"NORTH\r\nStar \"\"A\"\", B\r\n1987\",7\r\n\r\nPlain,8\n5\" patch,9\nLast,\"1\n2\"";
        assert_eq!(t.import_text(text, true), 4);
        let v: Vec<&str> = t
            .rows
            .iter()
            .flat_map(|r| r.values.iter().map(String::as_str))
            .collect();
        assert_eq!(
            v,
            [
                "NORTH\nStar \"A\", B\n1987",
                "7",
                "Plain",
                "8",
                "5\" patch",
                "9",
                "Last",
                "1\n2"
            ]
        );
        // A quote with no end does not take the rest of the list.
        t.rows.clear();
        assert_eq!(t.import_text("\"Ann,1\nBob,2", false), 2);
    }
}
