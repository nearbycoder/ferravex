//! CPU text measurement and lookup backed by `ferravex-render`'s shared
//! `FontFace::Modern` bitmap face (no duplicate glyph table or runtime parser).
use ferravex_engine::render::text::{modern_glyph, modern_kerning};

pub(crate) const ROWS: usize = 13;
/// Rows from the top of a cell to the baseline.
pub(crate) const ASCENT: i32 = 11;
const SPACE_WIDTH: u8 = 3;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Glyph {
    pub width: u8,
    /// Bit `width - 1 - column` is lit; row 0 is the top of the cell.
    pub rows: [u16; ROWS],
}

#[inline]
pub(crate) fn glyph(c: char) -> Option<Glyph> {
    modern_glyph(c).map(|(width, rows)| Glyph { width, rows })
}

#[inline]
pub(crate) fn kerning(left: char, right: char) -> i32 {
    i32::from(modern_kerning(left, right))
}

/// Applies the display case used for Modern body copy: authored ALL-CAPS
/// copy becomes sentence case; letters after `.`, `!` or `?` and a space,
/// and the first letter, stay capitals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    AsIs,
    Sentence,
}

/// Iterate the characters actually drawn for `text` in `case`.
pub(crate) fn cased(text: &str, case: Case) -> impl Iterator<Item = char> + '_ {
    let mut start = true;
    let mut previous = ' ';
    text.chars().map(move |c| {
        let out = match case {
            Case::AsIs => c,
            Case::Sentence if start && c.is_ascii_alphabetic() => {
                start = false;
                c
            }
            Case::Sentence => c.to_ascii_lowercase(),
        };
        if c == ' ' && matches!(previous, '.' | '!' | '?') {
            start = true;
        }
        previous = c;
        out
    })
}

/// Width in output pixels of `text` at integer `scale`, without allocation.
pub(crate) fn width(text: &str, scale: i32, case: Case) -> i32 {
    let mut total = 0;
    let mut previous: Option<char> = None;
    for c in cased(text, case) {
        let advance = glyph(c).map_or(SPACE_WIDTH, |g| g.width) as i32 + 1;
        total += advance + previous.map_or(0, |p| kerning(p, c));
        previous = Some(c);
    }
    (total - 1).max(0) * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ported_face_has_tabular_digits_lowercase_and_symbols() {
        for d in '0'..='9' {
            assert_eq!(glyph(d).unwrap().width, 5, "{d}");
        }
        for c in ('a'..='z').chain('A'..='Z').chain("!?.,'×→★•·…".chars()) {
            let g = glyph(c).unwrap_or_else(|| panic!("missing {c}"));
            assert!(g.width > 0 && g.width <= 8);
            for row in g.rows {
                assert_eq!(row >> g.width, 0, "{c} ink outside its width");
            }
        }
        // Descenders reach below the baseline.
        assert_ne!(glyph('g').unwrap().rows[11], 0);
        assert_eq!(width("", 1, Case::AsIs), 0);
        assert_eq!(width("00", 2, Case::AsIs), 22);
    }

    #[test]
    fn sentence_case_keeps_sentence_starts() {
        let text: String = cased("IT'S FINE. SPACE IS BIG!", Case::Sentence).collect();
        assert_eq!(text, "It's fine. Space is big!");
        assert!(width("HELLO", 1, Case::Sentence) < width("HELLO", 1, Case::AsIs));
    }
}
