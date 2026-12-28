//! The scripts with letters of their own besides Latin and Japanese (P32,
//! ADR 0343): their characters for the converter, and what the program knows
//! about how they sew.

/// A script whose letters the converter can add to an embroidery font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Greek,
    Cyrillic,
    Hebrew,
}

impl Script {
    pub const ALL: [Script; 3] = [Script::Greek, Script::Cyrillic, Script::Hebrew];

    /// The name for the lists (English; the app translates it).
    pub fn name(self) -> &'static str {
        match self {
            Script::Greek => "Greek",
            Script::Cyrillic => "Cyrillic",
            Script::Hebrew => "Hebrew",
        }
    }

    /// The word for the font tool.
    pub fn word(self) -> &'static str {
        match self {
            Script::Greek => "greek",
            Script::Cyrillic => "cyrillic",
            Script::Hebrew => "hebrew",
        }
    }

    /// The letters of the script with their marks and signs: modern Greek,
    /// the Cyrillic letters of the Slavic languages, and the Hebrew
    /// consonants with the final forms (no vowel points).
    pub fn chars(self) -> Vec<char> {
        match self {
            Script::Greek => ('\u{0386}'..='\u{03CE}')
                .filter(|c| !matches!(*c as u32, 0x038B | 0x038D | 0x03A2))
                .collect(),
            Script::Cyrillic => ('\u{0400}'..='\u{045F}').chain(['Ґ', 'ґ']).collect(),
            Script::Hebrew => ('א'..='ת').chain("־׳״₪".chars()).collect(),
        }
    }

    /// The plain letters, for the measures of the stroke finder.
    pub fn letters(self) -> Vec<char> {
        match self {
            Script::Greek => ('Α'..='Ω').chain('α'..='ω').filter(|c| *c != '\u{03A2}').collect(),
            Script::Cyrillic => ('А'..='я').collect(),
            Script::Hebrew => ('א'..='ת').collect(),
        }
    }

    /// The script of a character.
    pub fn of(c: char) -> Option<Script> {
        match c as u32 {
            0x0370..=0x03FF | 0x1F00..=0x1FFF => Some(Script::Greek),
            0x0400..=0x052F => Some(Script::Cyrillic),
            0x0590..=0x05FF | 0xFB1D..=0xFB4F => Some(Script::Hebrew),
            _ => None,
        }
    }
}
