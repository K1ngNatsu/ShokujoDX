//! Letters on a grid (P34): text on the grid of a cross stitch (ADR 0366), and
//! the font "Grid" of rhinestones (ADR 0365). The letters are 7 cells high, with
//! 2 cells more below the baseline. They are our own drawing.

/// The rows from the top of the capitals to the baseline.
pub const CAP_ROWS: i32 = 7;
/// The width of a space, and the free columns between two letters.
const SPACE: i32 = 3;
const BETWEEN: i32 = 1;

static LETTERS: &str = include_str!("pixel-font.txt");

/// The cells of a letter: column and row. Row 0 is the top of the capitals,
/// and an accent is above it.
fn cells(c: char) -> Option<(i32, Vec<(i32, i32)>)> {
    let rows = LETTERS
        .lines()
        .filter(|l| !l.starts_with("# "))
        .filter_map(|l| l.split_once(' '))
        .find(|(name, _)| name.chars().eq([c]))
        .map(|(_, rows)| rows)
        // The sign # itself: its line starts as a remark.
        .or_else(|| (c == '#').then_some(".#.#. .#.#. ##### .#.#. ##### .#.#. .#.#."))?;
    let mut out = Vec::new();
    let mut width = 0;
    for (y, row) in rows.split(' ').enumerate() {
        width = width.max(row.len() as i32);
        out.extend(
            row.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'#')
                .map(|(x, _)| (x as i32, y as i32)),
        );
    }
    Some((width, out))
}

/// A letter with an accent: the letter and the cells of the accent, from its
/// middle. The last row of the accent is two rows above the letter.
fn with_accent(c: char) -> Option<(char, &'static [(i32, i32)])> {
    const ACUTE: &[(i32, i32)] = &[(1, -1), (0, 0)];
    const GRAVE: &[(i32, i32)] = &[(-1, -1), (0, 0)];
    const HAT: &[(i32, i32)] = &[(-1, 0), (0, -1), (1, 0)];
    const DOTS: &[(i32, i32)] = &[(-1, 0), (1, 0)];
    const TILDE: &[(i32, i32)] = &[(-2, 0), (-1, -1), (0, 0), (1, 0), (2, -1)];
    let (base, mark) = match c {
        'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'á' | 'é' | 'í' | 'ó' | 'ú' => (pick(c, "ÁAÉEÍIÓOÚUáaéeíióoúu"), ACUTE),
        'À' | 'È' | 'à' | 'è' | 'ù' => (pick(c, "ÀAÈEàaèeùu"), GRAVE),
        'Â' | 'Ê' | 'â' | 'ê' | 'î' | 'ô' | 'û' => (pick(c, "ÂAÊEâaêeîiôoûu"), HAT),
        'Ä' | 'Ö' | 'Ü' | 'ä' | 'ö' | 'ü' => (pick(c, "ÄAÖOÜUäaöoüu"), DOTS),
        'Ñ' | 'ñ' => (pick(c, "ÑNñn"), TILDE),
        _ => return None,
    };
    Some((base, mark))
}

fn pick(c: char, pairs: &str) -> char {
    let mut it = pairs.chars();
    while let (Some(a), Some(b)) = (it.next(), it.next()) {
        if a == c {
            return b;
        }
    }
    c
}

/// The width and the cells of `c`, or `None` if the font does not have it.
pub fn letter(c: char) -> Option<(i32, Vec<(i32, i32)>)> {
    if c == ' ' {
        return Some((SPACE, Vec::new()));
    }
    let Some((base, mark)) = with_accent(c) else {
        return cells(c);
    };
    let (mut width, mut out) = cells(base)?;
    if base == 'i' {
        // The accent takes the place of the dot.
        out.retain(|(_, y)| *y > 1);
    }
    let top = out.iter().map(|p| p.1).min().unwrap_or(0);
    let left = mark.iter().map(|m| m.0).min().unwrap_or(0) + width / 2;
    if left < 0 {
        out.iter_mut().for_each(|p| p.0 -= left);
        width -= left;
    }
    let middle = width / 2;
    out.extend(mark.iter().map(|(x, y)| (middle + x, top - 2 + y)));
    let right = out.iter().map(|p| p.0 + 1).max().unwrap_or(width);
    Some((width.max(right), out))
}

/// The cells of `text` in one line, from column 0. A letter that the font does
/// not have is left out. Returns the width in columns, too.
pub fn line(text: &str) -> (i32, Vec<(i32, i32)>) {
    let mut out = Vec::new();
    let mut x = 0;
    for (w, cells) in text.chars().filter_map(letter) {
        out.extend(cells.into_iter().map(|(a, b)| (a + x, b)));
        x += w + BETWEEN;
    }
    ((x - BETWEEN).max(0), out)
}

/// The letters of `text` that the font does not have, each one time.
pub fn missing(text: &str) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for c in text.chars().filter(|c| *c != '\n' && letter(*c).is_none()) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// All letters of the font.
pub fn letters() -> impl Iterator<Item = char> {
    LETTERS
        .lines()
        .filter(|l| !l.starts_with("# "))
        .filter_map(|l| l.chars().next())
        .chain("#ÁÉÍÓÚáéíóúÀÈàèùÂÊâêîôûÄÖÜäöüÑñ".chars())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_letter_has_even_rows_and_no_two_are_the_same() {
        for l in LETTERS.lines().filter(|l| !l.starts_with("# ") && !l.is_empty()) {
            let rows: Vec<&str> = l.split(' ').skip(1).collect();
            assert!((1..=9).contains(&rows.len()), "{l}");
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{l}");
            assert!(rows.iter().all(|r| r.bytes().all(|b| b == b'#' || b == b'.')), "{l}");
        }
        let all: Vec<char> = letters().collect();
        assert!(all.len() > 115, "{}", all.len());
        for (i, a) in all.iter().enumerate() {
            let x = letter(*a).unwrap();
            assert!(!x.1.is_empty() && x.1.iter().all(|c| c.0 >= 0 && c.0 < x.0), "{a}");
            for b in &all[i + 1..] {
                assert_ne!(x, letter(*b).unwrap(), "{a} and {b}");
            }
        }
        for c in ('A'..='Z').chain('a'..='z').chain('0'..='9') {
            assert!(all.contains(&c), "{c}");
        }
    }

    #[test]
    fn a_line_of_text() {
        let (w, cells) = line("Hi ñ");
        assert_eq!(w, 5 + 1 + 1 + 1 + 3 + 1 + 5);
        assert!(cells.contains(&(0, 0)) && cells.contains(&(6, 0)) && cells.contains(&(6, 6)));
        assert_eq!(missing("A漢漢\nB"), ['漢']);
        assert_eq!(line(""), (0, Vec::new()));
    }
}
