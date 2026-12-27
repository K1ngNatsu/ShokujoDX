//! Groups of characters and the search for them (P27 Milestone 7, ADR
//! 0296): for the window with all characters of a font.

use unicode_normalization::UnicodeNormalization;

/// A group of characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Group {
    #[default]
    All,
    /// Letters with no accent.
    Letters,
    /// Letters with an accent.
    Accents,
    Numbers,
    /// Marks of a text: points, quotation marks, dashes.
    Punctuation,
    /// Money, math, arrows and pictures.
    Symbols,
    /// Kana, kanji, hangul and their marks.
    EastAsian,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Group::All,
        Group::Letters,
        Group::Accents,
        Group::Numbers,
        Group::Punctuation,
        Group::Symbols,
        Group::EastAsian,
    ];

    /// The group of `c` (not [`Group::All`]).
    pub fn of(c: char) -> Group {
        let marks = ('\u{2010}'..='\u{203E}').contains(&c) || matches!(c, '¡' | '¿' | '«' | '»' | '·' | '§' | '¶');
        let money = matches!(
            c,
            '$' | '+' | '<' | '=' | '>' | '|' | '~' | '^' | '`' | '%' | '#' | '&' | '@' | '*'
        );
        if crate::layout::is_cjk(c) {
            Group::EastAsian
        } else if c.is_alphabetic() {
            if base(c) == c { Group::Letters } else { Group::Accents }
        } else if c.is_numeric() {
            Group::Numbers
        } else if marks || (c.is_ascii_punctuation() && !money) {
            Group::Punctuation
        } else {
            Group::Symbols
        }
    }

    pub fn has(self, c: char) -> bool {
        self == Group::All || self == Group::of(c)
    }
}

/// The letter `c` with no accent: "e" for "é". Some letters have no such
/// form in the character tables: those come from a list.
pub fn base(c: char) -> char {
    const MORE: [(char, char); 14] = [
        ('ø', 'o'),
        ('Ø', 'O'),
        ('ł', 'l'),
        ('Ł', 'L'),
        ('đ', 'd'),
        ('Đ', 'D'),
        ('ß', 's'),
        ('æ', 'a'),
        ('Æ', 'A'),
        ('œ', 'o'),
        ('Œ', 'O'),
        ('ð', 'd'),
        ('Ð', 'D'),
        ('ı', 'i'),
    ];
    if let Some(&(_, b)) = MORE.iter().find(|x| x.0 == c) {
        return b;
    }
    let mut parts = std::iter::once(c).nfd();
    match (parts.next(), parts.next()) {
        (Some(b), Some(_)) if b.is_alphabetic() => b,
        _ => c,
    }
}

/// The code that `query` is ("U+00E9", "u+e9" or "00e9").
pub fn code(query: &str) -> Option<char> {
    let q = query.trim();
    let hex = match q.strip_prefix("U+").or_else(|| q.strip_prefix("u+")) {
        Some(h) => h,
        // With no "U+", four or more digits: "2026" is a code, "abc" a word.
        None if q.len() >= 4 && q.starts_with(|c: char| c.is_ascii_digit()) => q,
        None => return None,
    };
    if hex.is_empty() || hex.len() > 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    char::from_u32(u32::from_str_radix(hex, 16).ok()?)
}

/// The characters of `all` for the search `query`: the character with that
/// code; else for one character, that one and all with the same base
/// letter; else those whose name (`name`) has the words of the query. An
/// empty query gives all.
pub fn find(all: &[char], query: &str, name: impl Fn(char) -> String) -> Vec<char> {
    let q = query.trim();
    if q.is_empty() {
        return all.to_vec();
    }
    if let Some(c) = code(q) {
        return all.iter().copied().filter(|&x| x == c).collect();
    }
    let mut chars = q.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        let same = |x: char| base(x).to_lowercase().eq(base(c).to_lowercase());
        // The character itself is first.
        let mut out: Vec<char> = all.iter().copied().filter(|&x| x == c).collect();
        out.extend(all.iter().copied().filter(|&x| x != c && same(x)));
        return out;
    }
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    all.iter()
        .copied()
        .filter(|&c| {
            let n = name(c).to_lowercase();
            !n.is_empty() && words.iter().all(|w| n.contains(w.as_str()))
        })
        .collect()
}

/// The accent of `c` as its combining mark: U+0301 for "é".
pub fn accent(c: char) -> Option<char> {
    let mut parts = std::iter::once(c).nfd();
    let first = parts.next()?;
    parts.next().filter(|_| first.is_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_and_base_letters() {
        for (c, g) in [
            ('A', Group::Letters),
            ('é', Group::Accents),
            ('ø', Group::Accents),
            ('7', Group::Numbers),
            ('½', Group::Numbers),
            ('!', Group::Punctuation),
            ('–', Group::Punctuation),
            ('¿', Group::Punctuation),
            ('€', Group::Symbols),
            ('&', Group::Symbols),
            ('♥', Group::Symbols),
            ('桜', Group::EastAsian),
        ] {
            assert_eq!(Group::of(c), g, "{c}");
            assert!(Group::All.has(c) && g.has(c));
        }
        assert_eq!([base('É'), base('ñ'), base('Ł'), base('x')], ['E', 'n', 'L', 'x']);
        assert_eq!(accent('é'), Some('\u{301}'));
        assert_eq!(accent('e'), None);
    }

    #[test]
    fn a_search_finds_by_letter_code_and_name() {
        let all: Vec<char> = "AEaeéÉê€♥".chars().collect();
        let name = |c: char| if c == '♥' { "Heart".to_string() } else { String::new() };
        let f = |q: &str| find(&all, q, name).into_iter().collect::<String>();
        assert_eq!(f(""), "AEaeéÉê€♥");
        assert_eq!(f("e"), "eEéÉê");
        assert_eq!(f("U+20AC"), "€");
        assert_eq!(f("20ac"), "€");
        assert_eq!(f("hea"), "♥");
        assert_eq!(f("none"), "");
        assert_eq!(code("u+110000"), None);
        assert_eq!(code("U+"), None);
    }

    /// The done-when of Milestone 7 for the fonts: each character that the
    /// list has gives a letter in a layout.
    #[test]
    fn each_character_of_the_list_has_a_letter() {
        let fonts: Vec<crate::AnyFont> = vec![crate::AnyFont::Embroidery(std::sync::Arc::new(
            crate::bundled::embroidery(crate::bundled::DEFAULT_EMBROIDERY).unwrap(),
        ))];
        for f in &fonts {
            let all = f.source().characters();
            assert!(all.len() > 90, "{}", all.len());
            assert!(all.windows(2).all(|w| w[0] < w[1]));
            for c in all.into_iter().take(400) {
                let l = emb_model::Lettering::new(&c.to_string(), f.source().font_ref(), 15.0, emb_geom::Point::ZERO);
                assert!(!crate::layout(&l, f.source()).is_empty(), "{c:?}");
            }
        }
    }
}
