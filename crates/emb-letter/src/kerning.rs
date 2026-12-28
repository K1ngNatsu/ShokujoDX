//! The kerning table of the user (P27 Milestone 1, ADR 0291): changes of the
//! space between two letters of a font, on top of the kerning of the font.
//!
//! The table is a file of the user, one for each font (`fonts/kerning` in
//! the folder of the program), not a change of the font: a font file of the
//! program or of the computer stays as it is. The values are in percent of
//! the capital height, so a table goes from one font to another and counts
//! at each size.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use emb_geom::text;
use emb_model::{FontKind, FontRef, Lettering};
use serde::{Deserialize, Serialize};

const FORMAT: &str = "embfont-kerning";
const VERSION: u32 = 1;
/// The largest change of a pair, in percent of the capital height.
pub const MAX_PERCENT: f64 = 100.0;
/// The most pairs of a table.
pub const MAX_PAIRS: usize = 20_000;

/// The changes of a table, for the layout: the space between two
/// characters as a part of the capital height.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PairChanges(HashMap<(char, char), f64>);

impl PairChanges {
    /// The change for `left` and `right` (0: none).
    pub fn change(&self, left: char, right: char) -> f64 {
        if self.0.is_empty() {
            return 0.0;
        }
        self.0.get(&(left, right)).copied().unwrap_or(0.0)
    }
}

/// A kerning table of the user for one font.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KerningTable {
    pub format: String,
    pub version: u32,
    pub font: FontRef,
    /// The change for each pair (two characters as the key), in percent of
    /// the capital height: more than 0 is more space.
    pub pairs: BTreeMap<String, f64>,
}

impl KerningTable {
    pub fn new(font: FontRef) -> KerningTable {
        KerningTable {
            format: FORMAT.into(),
            version: VERSION,
            font,
            pairs: BTreeMap::new(),
        }
    }

    /// Reads the text of a table. Pairs that are not two characters, and
    /// values that are not in the range, are left out.
    pub fn from_json(s: &str) -> Result<KerningTable, String> {
        let mut t: KerningTable = serde_json::from_str(s).map_err(|e| text::fill("not a kerning table: {}", &[&e]))?;
        if t.format != FORMAT || t.version > VERSION {
            return Err(text::fill("not a kerning table: {}", &[&t.format]));
        }
        t.pairs
            .retain(|k, v| pair_of(k).is_some() && v.is_finite() && v.abs() <= MAX_PERCENT && *v != 0.0);
        while t.pairs.len() > MAX_PAIRS {
            t.pairs.pop_last();
        }
        Ok(t)
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("a kerning table serializes");
        s.push('\n');
        s
    }

    pub fn load(path: &Path) -> Result<KerningTable, String> {
        let s = emb_geom::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        KerningTable::from_json(&s).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Writes the table to its file in `dir`. A table with no pairs removes
    /// the file.
    pub fn save_in(&self, dir: &Path) -> Result<(), String> {
        let path = file_in(dir, &self.font);
        let error = |e: std::io::Error| format!("{}: {e}", path.display());
        if self.pairs.is_empty() {
            return match emb_geom::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(error(e)),
                _ => Ok(()),
            };
        }
        emb_geom::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        emb_geom::file::write(&path, self.to_json()).map_err(error)
    }

    /// Sets the change of a pair, in percent of the capital height; 0
    /// removes it.
    pub fn set(&mut self, left: char, right: char, percent: f64) {
        let key: String = [left, right].iter().collect();
        let v = if percent.is_finite() {
            (percent.clamp(-MAX_PERCENT, MAX_PERCENT) * 100.0).round() / 100.0
        } else {
            0.0
        };
        if v == 0.0 {
            self.pairs.remove(&key);
        } else if self.pairs.len() < MAX_PAIRS || self.pairs.contains_key(&key) {
            self.pairs.insert(key, v);
        }
    }

    /// The change of a pair, in percent of the capital height.
    pub fn get(&self, left: char, right: char) -> f64 {
        let key: String = [left, right].iter().collect();
        self.pairs.get(&key).copied().unwrap_or(0.0)
    }

    /// The table for the layout.
    pub fn changes(&self) -> PairChanges {
        PairChanges(
            self.pairs
                .iter()
                .filter_map(|(k, v)| Some((pair_of(k)?, v / 100.0)))
                .collect(),
        )
    }

    /// Adds the kerning by hand of `l` (Shift+drag of a letter, the field
    /// **Kerning**) to the table: the pair of each such letter and the
    /// character before it on its line. Returns the pairs. A pair with two
    /// changes in the text takes the last one.
    pub fn take_from(&mut self, l: &Lettering) -> Vec<(char, char)> {
        let mut out = Vec::new();
        for p in pairs_of(l) {
            let kern = l.edit(p.index).map_or(0.0, |e| e.kern_mm);
            if kern != 0.0 && p.percent_mm > 0.0 {
                out.push((p.pair.0, p.pair.1, kern / p.percent_mm));
            }
        }
        // From the table of before: two letters of the same pair do not add
        // up.
        let before = self.clone();
        for &(a, b, percent) in &out {
            self.set(a, b, before.get(a, b) + percent);
        }
        out.into_iter().map(|(a, b, _)| (a, b)).collect()
    }

    /// Changes the kerning by hand of `l` so that its letters stay at their
    /// places when the table `before` becomes this one: a letter whose pair
    /// changed gets the opposite by hand. With its kerning off, the pairs do
    /// not move the letters, so nothing changes.
    pub fn keep_letters(&self, before: &KerningTable, l: &mut Lettering) {
        if !l.kerning {
            return;
        }
        for p in pairs_of(l) {
            let more = self.get(p.pair.0, p.pair.1) - before.get(p.pair.0, p.pair.1);
            if more == 0.0 {
                continue;
            }
            let e = l.edit_mut(p.index);
            e.kern_mm -= more * p.percent_mm;
            // The table has two decimals of a percent.
            if e.kern_mm.abs() < 0.01 * p.percent_mm {
                e.kern_mm = 0.0;
            }
        }
        l.prune_edits();
    }
}

/// A letter that a pair of the table moves.
struct PairAt {
    /// The index in the text of the letter that moves.
    index: usize,
    /// The pair in the order of the text.
    pair: (char, char),
    /// One percent of the table at this letter, in mm.
    percent_mm: f64,
}

/// The pairs of the text of `l`. The table has no pairs with spaces, and
/// stacked text has no pairs.
fn pairs_of(l: &Lettering) -> Vec<PairAt> {
    let mut out = Vec::new();
    if l.direction.is_stacked() || l.from_shapes() {
        return out;
    }
    let mut base = 0;
    for (k, line) in l.text.split('\n').enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let (height, width, _) = l.line_size(k);
        let percent_mm = height * width / 100.0;
        // In a line from right to left, the letter at the left of the next one
        // of the text moves.
        let rtl = emb_model::letter_layout::line_is_rtl(line);
        for i in 1..chars.len() {
            let pair = (chars[i - 1], chars[i]);
            if !pair.0.is_whitespace() && !pair.1.is_whitespace() && percent_mm.is_finite() {
                let index = base + if rtl { i - 1 } else { i };
                out.push(PairAt {
                    index,
                    pair,
                    percent_mm,
                });
            }
        }
        base += chars.len() + 1;
    }
    out
}

/// The two characters of a key.
pub fn pair_of(key: &str) -> Option<(char, char)> {
    let mut c = key.chars();
    match (c.next(), c.next(), c.next()) {
        (Some(a), Some(b), None) => Some((a, b)),
        _ => None,
    }
}

/// The file of the table of `font` in `dir`.
pub fn file_in(dir: &Path, font: &FontRef) -> PathBuf {
    let kind = match font.kind {
        FontKind::TrueType => "truetype",
        FontKind::Embroidery => "embroidery",
    };
    // With the signs between the parts, the name gets a number that is not
    // the same for "Lato" "Bold" and "Lato Bold" with no style.
    let name = format!("{}/{}/{kind}", font.family.trim(), font.style.trim());
    dir.join(crate::correction::file_name(&name))
}

/// The table of `font` in `dir`, if it has one that can be read and that is
/// for this font.
pub fn table_in(dir: &Path, font: &FontRef) -> Option<KerningTable> {
    let path = file_in(dir, font);
    emb_geom::fs::is_file(&path)
        .then(|| KerningTable::load(&path).ok())
        .flatten()
        .filter(|t| t.font.same(font))
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Point};

    use super::*;
    use crate::source::LetterSource;
    use crate::{bundled, relayout};

    fn left_edge(l: &Lettering, i: usize) -> f64 {
        l.letters[i]
            .parts
            .iter()
            .filter_map(|p| p.control_bbox())
            .reduce(BBox::union)
            .unwrap()
            .min
            .x
    }

    #[test]
    fn a_pair_moves_the_letters_after_it_at_each_size_in_both_kinds_of_fonts() {
        let mut table = KerningTable::new(FontRef::new("Lato", "Bold"));
        table.set('H', 'I', 10.0);
        let mut font = bundled::font("Lato", "Bold").unwrap();
        font.pairs = table.changes();
        let mut emb = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        emb.pairs = table.changes();
        let plain_font = bundled::font("Lato", "Bold").unwrap();
        let plain_emb = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let sources: [(&dyn LetterSource, &dyn LetterSource); 2] = [(&plain_font, &font), (&plain_emb, &emb)];
        for (plain, with) in sources {
            for height in [8.0, 20.0] {
                let mut a = Lettering::new("HIHI", plain.font_ref(), height, Point::ZERO);
                relayout(&mut a, plain);
                let mut b = a.clone();
                relayout(&mut b, with);
                let moved: Vec<f64> = (0..4).map(|i| left_edge(&b, i) - left_edge(&a, i)).collect();
                let k = 0.1 * height;
                for (m, want) in moved.iter().zip([0.0, k, k, 2.0 * k]) {
                    assert!((m - want).abs() < 1e-9, "{moved:?}");
                }
                // With no kerning, the table does not count.
                b.kerning = false;
                a.kerning = false;
                relayout(&mut a, plain);
                relayout(&mut b, with);
                assert_eq!(a.letters, b.letters);
            }
        }
    }

    #[test]
    fn the_kerning_by_hand_goes_into_the_table() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = Lettering::new("AVA\nVA", f.font_ref(), 20.0, Point::ZERO);
        l.edit_mut(1).kern_mm = -2.0;
        l.edit_mut(4).kern_mm = 1.0;
        relayout(&mut l, &f);
        let mut t = KerningTable::new(f.font_ref());
        t.set('A', 'V', 3.0);
        // The first letter of a line has no letter before it.
        assert_eq!(t.take_from(&l), vec![('A', 'V')]);
        assert_eq!(t.get('A', 'V'), -7.0);
        // The lettering with the table and no kerning by hand is the same.
        let mut with = f.clone();
        t.set('A', 'V', -10.0);
        with.pairs = t.changes();
        let mut n = l.clone();
        n.edits.retain(|e| e.index != 1);
        relayout(&mut n, &with);
        assert!((left_edge(&n, 1) - left_edge(&l, 1)).abs() < 1e-9);
    }

    #[test]
    fn a_table_is_a_file_for_each_font_and_wrong_pairs_are_left_out() {
        let dir = std::env::temp_dir().join(format!("emb-kerning-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let font = FontRef::new("Lato", "Bold");
        let mut t = KerningTable::new(font.clone());
        t.set('A', 'V', -4.0);
        t.save_in(&dir).unwrap();
        assert_eq!(table_in(&dir, &font), Some(t.clone()));
        assert_ne!(file_in(&dir, &font), file_in(&dir, &FontRef::new("Lato Bold", "")));
        for other in [
            FontRef::new("Lato", "Regular"),
            FontRef::embroidery("Lato", "Bold"),
            FontRef::new("Lato Bold", ""),
        ] {
            assert_eq!(table_in(&dir, &other), None, "{other:?}");
        }
        // A table with no pairs has no file.
        t.set('A', 'V', 0.0);
        t.save_in(&dir).unwrap();
        assert!(!file_in(&dir, &font).exists());
        t.save_in(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let bad = r#"{"format":"embfont-kerning","version":1,"font":{"family":"F","style":""},
            "pairs":{"AV":-3.0,"A":1.0,"AVA":1.0,"AW":1e9,"":2.0}}"#;
        let t = KerningTable::from_json(bad).unwrap();
        assert_eq!(t.pairs.len(), 1);
        assert!(KerningTable::from_json(r#"{"format":"x"}"#).is_err());
        assert!(KerningTable::from_json(&bad.replace("embfont-kerning", "embfont")).is_err());
    }

    /// The review of P27: Take from Lettering does not move the letters of the
    /// text: a second same pair, narrow letters, kerning off.
    #[test]
    fn the_letters_stay_when_their_kerning_goes_into_the_table() {
        let f = bundled::embroidery(bundled::DEFAULT_EMBROIDERY).unwrap();
        for (kerning, width) in [(true, 100.0), (true, 150.0), (false, 100.0)] {
            let mut l = Lettering::new("AWAW A\nWAW", f.font_ref(), 20.0, Point::ZERO);
            (l.kerning, l.width_percent) = (kerning, width);
            l.edit_mut(3).kern_mm = -5.0;
            l.edit_mut(9).kern_mm = 1.0;
            relayout(&mut l, &f);
            let before = KerningTable::new(f.font_ref());
            let mut t = before.clone();
            assert_eq!(t.take_from(&l), [('A', 'W'), ('A', 'W')]);
            let mut with = f.clone();
            with.pairs = t.changes();
            let mut n = l.clone();
            t.keep_letters(&before, &mut n);
            relayout(&mut n, &with);
            for i in 0..l.letters.len() {
                let (a, b) = (left_edge(&l, i), left_edge(&n, i));
                assert!((a - b).abs() < 0.01, "{kerning} {width} {i}: {a} {b}");
            }
            if kerning {
                // The last one is in the table; the others keep their places.
                assert!(n.edit(9).is_none_or(|e| e.kern_mm == 0.0));
                assert!(n.edit(1).is_some_and(|e| e.kern_mm < 0.0));
            }
        }
    }
}
