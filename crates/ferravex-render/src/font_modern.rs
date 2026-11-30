//! Hand-authored mixed-case bitmap face used by [`crate::text::FontFace::Modern`].
//!
//! Every glyph is drawn below as readable pixel art and parsed at compile time;
//! there is no atlas, file I/O or runtime initialization. The grid has 13 rows:
//!
//! | rows   | purpose                                         |
//! |--------|-------------------------------------------------|
//! | 0–2    | capital accents (rows 0–1) and their gap        |
//! | 3–10   | cap height (8 rows); the baseline is under row 10 |
//! | 5–10   | x-height (6 rows); ascenders start at row 3     |
//! | 11–12  | descenders                                      |
//!
//! Glyphs are proportional (1–7 pixels wide) and advance by their width plus one
//! spacing column. Digits share a 5-pixel width so numbers stay tabular. Accented
//! Latin letters are composed from a base glyph plus an accent mark.

/// Total bitmap rows.
pub(crate) const ROWS: usize = 13;
/// Rows from the top of the cell to the baseline.
pub(crate) const ASCENT: u8 = 11;
/// Rows below the baseline.
pub(crate) const DESCENT: u8 = 2;
/// Baseline-to-baseline distance, including one leading row.
pub(crate) const LINE_HEIGHT: u8 = 14;
pub(crate) const CAP_HEIGHT: u8 = 8;
pub(crate) const X_HEIGHT: u8 = 6;
/// Width of the space glyph; its advance adds the usual spacing column.
const SPACE_WIDTH: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Glyph {
    pub ch: char,
    pub width: u8,
    /// Bit `width - 1 - column` is lit; row 0 is the top of the cell.
    pub rows: [u16; ROWS],
}

impl Glyph {
    const EMPTY: Self = Self {
        ch: '\0',
        width: 0,
        rows: [0; ROWS],
    };
}

// Packed glyph bitmaps: (char, width, top_row, &[row_bits]).
const BASE: &[(char, u8, u8, &[u16])] = &[
    ('A', 5, 3, &[0x0e, 0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11]),
    ('B', 5, 3, &[0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x11, 0x1e]),
    ('C', 5, 3, &[0x0e, 0x11, 0x10, 0x10, 0x10, 0x10, 0x11, 0x0e]),
    ('D', 5, 3, &[0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e]),
    ('E', 5, 3, &[0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10, 0x1f]),
    ('F', 5, 3, &[0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10, 0x10]),
    ('G', 5, 3, &[0x0e, 0x11, 0x10, 0x10, 0x17, 0x11, 0x11, 0x0f]),
    ('H', 5, 3, &[0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11, 0x11]),
    ('I', 3, 3, &[0x07, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x07]),
    ('J', 4, 3, &[0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x09, 0x06]),
    ('K', 5, 3, &[0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11, 0x11]),
    ('L', 5, 3, &[0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f]),
    ('M', 5, 3, &[0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11, 0x11]),
    ('N', 5, 3, &[0x11, 0x19, 0x19, 0x15, 0x15, 0x13, 0x13, 0x11]),
    ('O', 5, 3, &[0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e]),
    ('P', 5, 3, &[0x1e, 0x11, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10]),
    ('Q', 5, 3, &[0x0e, 0x11, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d]),
    ('R', 5, 3, &[0x1e, 0x11, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11]),
    ('S', 5, 3, &[0x0e, 0x11, 0x10, 0x0e, 0x01, 0x01, 0x11, 0x0e]),
    ('T', 5, 3, &[0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('U', 5, 3, &[0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e]),
    ('V', 5, 3, &[0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x0a, 0x04]),
    ('W', 5, 3, &[0x11, 0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11]),
    ('X', 5, 3, &[0x11, 0x11, 0x0a, 0x04, 0x04, 0x0a, 0x11, 0x11]),
    ('Y', 5, 3, &[0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('Z', 5, 3, &[0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10, 0x1f]),
    ('a', 4, 5, &[0x06, 0x01, 0x07, 0x09, 0x09, 0x07]),
    ('b', 4, 3, &[0x08, 0x08, 0x0e, 0x09, 0x09, 0x09, 0x09, 0x0e]),
    ('c', 4, 5, &[0x07, 0x08, 0x08, 0x08, 0x08, 0x07]),
    ('d', 4, 3, &[0x01, 0x01, 0x07, 0x09, 0x09, 0x09, 0x09, 0x07]),
    ('e', 4, 5, &[0x06, 0x09, 0x0f, 0x08, 0x08, 0x07]),
    ('f', 3, 3, &[0x03, 0x04, 0x07, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('g', 4, 5, &[0x07, 0x09, 0x09, 0x09, 0x09, 0x07, 0x01, 0x0e]),
    ('h', 4, 3, &[0x08, 0x08, 0x0e, 0x09, 0x09, 0x09, 0x09, 0x09]),
    ('i', 1, 3, &[0x01, 0x00, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01]),
    (
        'j',
        2,
        3,
        &[0x01, 0x00, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x02],
    ),
    ('k', 4, 3, &[0x08, 0x08, 0x09, 0x0a, 0x0c, 0x0a, 0x09, 0x09]),
    ('l', 2, 3, &[0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x01]),
    ('m', 5, 5, &[0x1e, 0x15, 0x15, 0x15, 0x15, 0x15]),
    ('n', 4, 5, &[0x0e, 0x09, 0x09, 0x09, 0x09, 0x09]),
    ('o', 4, 5, &[0x06, 0x09, 0x09, 0x09, 0x09, 0x06]),
    ('p', 4, 5, &[0x0e, 0x09, 0x09, 0x09, 0x09, 0x0e, 0x08, 0x08]),
    ('q', 4, 5, &[0x07, 0x09, 0x09, 0x09, 0x09, 0x07, 0x01, 0x01]),
    ('r', 4, 5, &[0x0b, 0x0c, 0x08, 0x08, 0x08, 0x08]),
    ('s', 4, 5, &[0x07, 0x08, 0x06, 0x01, 0x01, 0x0e]),
    ('t', 3, 4, &[0x04, 0x07, 0x04, 0x04, 0x04, 0x04, 0x03]),
    ('u', 4, 5, &[0x09, 0x09, 0x09, 0x09, 0x09, 0x07]),
    ('v', 5, 5, &[0x11, 0x11, 0x11, 0x0a, 0x0a, 0x04]),
    ('w', 5, 5, &[0x11, 0x11, 0x15, 0x15, 0x15, 0x0a]),
    ('x', 4, 5, &[0x09, 0x09, 0x06, 0x06, 0x09, 0x09]),
    ('y', 4, 5, &[0x09, 0x09, 0x09, 0x09, 0x09, 0x07, 0x01, 0x0e]),
    ('z', 4, 5, &[0x0f, 0x01, 0x02, 0x04, 0x08, 0x0f]),
    ('ı', 1, 5, &[0x01, 0x01, 0x01, 0x01, 0x01, 0x01]),
    ('0', 5, 3, &[0x0e, 0x11, 0x13, 0x15, 0x15, 0x19, 0x11, 0x0e]),
    ('1', 5, 3, &[0x04, 0x0c, 0x14, 0x04, 0x04, 0x04, 0x04, 0x1f]),
    ('2', 5, 3, &[0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f]),
    ('3', 5, 3, &[0x0e, 0x11, 0x01, 0x06, 0x01, 0x01, 0x11, 0x0e]),
    ('4', 5, 3, &[0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02, 0x02]),
    ('5', 5, 3, &[0x1f, 0x10, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e]),
    ('6', 5, 3, &[0x0e, 0x10, 0x10, 0x1e, 0x11, 0x11, 0x11, 0x0e]),
    ('7', 5, 3, &[0x1f, 0x01, 0x02, 0x02, 0x04, 0x04, 0x04, 0x04]),
    ('8', 5, 3, &[0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x11, 0x0e]),
    ('9', 5, 3, &[0x0e, 0x11, 0x11, 0x11, 0x0f, 0x01, 0x01, 0x0e]),
    ('!', 1, 3, &[0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x01]),
    ('"', 3, 3, &[0x05, 0x05]),
    ('#', 5, 4, &[0x0a, 0x1f, 0x0a, 0x0a, 0x1f, 0x0a]),
    (
        '$',
        5,
        2,
        &[0x04, 0x0f, 0x14, 0x14, 0x0e, 0x05, 0x05, 0x1e, 0x04],
    ),
    ('%', 5, 4, &[0x19, 0x1a, 0x02, 0x04, 0x08, 0x0b, 0x13]),
    ('&', 5, 3, &[0x0c, 0x12, 0x12, 0x0c, 0x19, 0x15, 0x12, 0x0d]),
    ('\'', 1, 3, &[0x01, 0x01]),
    (
        '(',
        2,
        3,
        &[0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x01],
    ),
    (
        ')',
        2,
        3,
        &[0x02, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x02],
    ),
    ('*', 5, 4, &[0x04, 0x15, 0x0e, 0x15, 0x04]),
    ('+', 5, 5, &[0x04, 0x04, 0x1f, 0x04, 0x04]),
    (',', 2, 10, &[0x01, 0x02]),
    ('-', 3, 7, &[0x07]),
    ('.', 1, 10, &[0x01]),
    ('/', 4, 3, &[0x01, 0x01, 0x02, 0x02, 0x04, 0x04, 0x08, 0x08]),
    (':', 1, 6, &[0x01, 0x00, 0x00, 0x00, 0x01]),
    (';', 2, 6, &[0x01, 0x00, 0x00, 0x00, 0x01, 0x02]),
    ('<', 4, 4, &[0x01, 0x02, 0x04, 0x08, 0x04, 0x02, 0x01]),
    ('=', 4, 6, &[0x0f, 0x00, 0x0f]),
    ('>', 4, 4, &[0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08]),
    ('?', 5, 3, &[0x0e, 0x11, 0x01, 0x02, 0x04, 0x04, 0x00, 0x04]),
    ('@', 5, 3, &[0x0e, 0x11, 0x17, 0x15, 0x15, 0x16, 0x10, 0x0e]),
    (
        '[',
        2,
        3,
        &[0x03, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x03],
    ),
    (
        '\\',
        4,
        3,
        &[0x08, 0x08, 0x04, 0x04, 0x02, 0x02, 0x01, 0x01],
    ),
    (
        ']',
        2,
        3,
        &[0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x03],
    ),
    ('^', 5, 3, &[0x04, 0x0a, 0x11]),
    ('_', 5, 11, &[0x1f]),
    ('`', 2, 3, &[0x02, 0x01]),
    (
        '{',
        3,
        3,
        &[0x01, 0x02, 0x02, 0x02, 0x04, 0x02, 0x02, 0x02, 0x01],
    ),
    (
        '|',
        1,
        3,
        &[0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01],
    ),
    (
        '}',
        3,
        3,
        &[0x04, 0x02, 0x02, 0x02, 0x01, 0x02, 0x02, 0x02, 0x04],
    ),
    ('~', 5, 6, &[0x0d, 0x12]),
    ('•', 4, 6, &[0x06, 0x0f, 0x0f, 0x06]),
    ('·', 2, 7, &[0x03, 0x03]),
    ('×', 5, 5, &[0x11, 0x0a, 0x04, 0x0a, 0x11]),
    ('÷', 5, 5, &[0x04, 0x00, 0x1f, 0x00, 0x04]),
    ('±', 5, 4, &[0x04, 0x04, 0x1f, 0x04, 0x04, 0x00, 0x1f]),
    ('→', 7, 5, &[0x04, 0x02, 0x7f, 0x02, 0x04]),
    ('←', 7, 5, &[0x10, 0x20, 0x7f, 0x20, 0x10]),
    ('↑', 5, 3, &[0x04, 0x0e, 0x15, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('↓', 5, 3, &[0x04, 0x04, 0x04, 0x04, 0x04, 0x15, 0x0e, 0x04]),
    ('★', 7, 3, &[0x08, 0x08, 0x1c, 0x7f, 0x3e, 0x1c, 0x36, 0x22]),
    ('☆', 7, 3, &[0x08, 0x08, 0x14, 0x63, 0x22, 0x1c, 0x36, 0x22]),
    ('♥', 7, 4, &[0x36, 0x7f, 0x7f, 0x7f, 0x3e, 0x1c, 0x08]),
    ('♦', 7, 4, &[0x08, 0x1c, 0x3e, 0x7f, 0x3e, 0x1c, 0x08]),
    ('♠', 7, 4, &[0x08, 0x1c, 0x3e, 0x7f, 0x6b, 0x08, 0x1c]),
    ('♣', 7, 4, &[0x1c, 0x1c, 0x6b, 0x7f, 0x6b, 0x08, 0x1c]),
    ('°', 3, 3, &[0x02, 0x05, 0x02]),
    ('…', 5, 10, &[0x15]),
    ('–', 5, 7, &[0x1f]),
    ('—', 7, 7, &[0x7f]),
    ('‘', 2, 3, &[0x01, 0x02, 0x02]),
    ('’', 2, 3, &[0x01, 0x01, 0x02]),
    ('“', 4, 3, &[0x05, 0x0a, 0x0a]),
    ('”', 4, 3, &[0x05, 0x05, 0x0a]),
    ('©', 7, 3, &[0x3e, 0x41, 0x4d, 0x51, 0x51, 0x4d, 0x41, 0x3e]),
    ('✓', 7, 5, &[0x01, 0x02, 0x44, 0x28, 0x10]),
    ('€', 5, 3, &[0x07, 0x08, 0x1e, 0x08, 0x1e, 0x08, 0x08, 0x07]),
    ('£', 5, 3, &[0x06, 0x09, 0x08, 0x08, 0x1e, 0x08, 0x08, 0x1f]),
    ('¡', 1, 5, &[0x01, 0x00, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01]),
    ('¿', 5, 5, &[0x04, 0x00, 0x04, 0x04, 0x08, 0x10, 0x11, 0x0e]),
    ('«', 5, 5, &[0x05, 0x0a, 0x14, 0x0a, 0x05]),
    ('»', 5, 5, &[0x14, 0x0a, 0x05, 0x0a, 0x14]),
    ('▲', 7, 5, &[0x08, 0x1c, 0x3e, 0x7f]),
    ('▼', 7, 5, &[0x7f, 0x3e, 0x1c, 0x08]),
    ('▶', 4, 4, &[0x08, 0x0c, 0x0e, 0x0f, 0x0e, 0x0c, 0x08]),
    ('◀', 4, 4, &[0x01, 0x03, 0x07, 0x0f, 0x07, 0x03, 0x01]),
    ('■', 5, 5, &[0x1f, 0x1f, 0x1f, 0x1f, 0x1f]),
    ('□', 5, 5, &[0x1f, 0x11, 0x11, 0x11, 0x1f]),
    ('●', 5, 5, &[0x0e, 0x1f, 0x1f, 0x1f, 0x0e]),
    ('○', 5, 5, &[0x0e, 0x11, 0x11, 0x11, 0x0e]),
    ('∞', 7, 6, &[0x36, 0x49, 0x36]),
    ('≤', 4, 4, &[0x01, 0x02, 0x04, 0x02, 0x01, 0x00, 0x0f]),
    ('≥', 4, 4, &[0x08, 0x04, 0x02, 0x04, 0x08, 0x00, 0x0f]),
    ('ß', 4, 3, &[0x06, 0x09, 0x09, 0x0a, 0x09, 0x09, 0x09, 0x0a]),
    ('æ', 7, 5, &[0x36, 0x09, 0x3f, 0x48, 0x48, 0x37]),
    ('ø', 5, 4, &[0x01, 0x0e, 0x13, 0x15, 0x15, 0x19, 0x0e, 0x10]),
    (
        'Ø',
        5,
        2,
        &[0x01, 0x0e, 0x13, 0x13, 0x15, 0x15, 0x19, 0x19, 0x0e, 0x10],
    ),
];

#[derive(Clone, Copy)]
enum Accent {
    Grave,
    Acute,
    Circumflex,
    Tilde,
    Diaeresis,
    Ring,
    Cedilla,
}

/// Composed Latin-1 letters: (letter, base glyph, accent).
const COMPOSED: &[(char, char, Accent)] = {
    use Accent::*;
    &[
        ('À', 'A', Grave),
        ('Á', 'A', Acute),
        ('Â', 'A', Circumflex),
        ('Ã', 'A', Tilde),
        ('Ä', 'A', Diaeresis),
        ('Å', 'A', Ring),
        ('Ç', 'C', Cedilla),
        ('È', 'E', Grave),
        ('É', 'E', Acute),
        ('Ê', 'E', Circumflex),
        ('Ë', 'E', Diaeresis),
        ('Ì', 'I', Grave),
        ('Í', 'I', Acute),
        ('Î', 'I', Circumflex),
        ('Ï', 'I', Diaeresis),
        ('Ñ', 'N', Tilde),
        ('Ò', 'O', Grave),
        ('Ó', 'O', Acute),
        ('Ô', 'O', Circumflex),
        ('Õ', 'O', Tilde),
        ('Ö', 'O', Diaeresis),
        ('Ù', 'U', Grave),
        ('Ú', 'U', Acute),
        ('Û', 'U', Circumflex),
        ('Ü', 'U', Diaeresis),
        ('Ý', 'Y', Acute),
        ('à', 'a', Grave),
        ('á', 'a', Acute),
        ('â', 'a', Circumflex),
        ('ã', 'a', Tilde),
        ('ä', 'a', Diaeresis),
        ('å', 'a', Ring),
        ('ç', 'c', Cedilla),
        ('è', 'e', Grave),
        ('é', 'e', Acute),
        ('ê', 'e', Circumflex),
        ('ë', 'e', Diaeresis),
        ('ì', 'ı', Grave),
        ('í', 'ı', Acute),
        ('î', 'ı', Circumflex),
        ('ï', 'ı', Diaeresis),
        ('ñ', 'n', Tilde),
        ('ò', 'o', Grave),
        ('ó', 'o', Acute),
        ('ô', 'o', Circumflex),
        ('õ', 'o', Tilde),
        ('ö', 'o', Diaeresis),
        ('ù', 'u', Grave),
        ('ú', 'u', Acute),
        ('û', 'u', Circumflex),
        ('ü', 'u', Diaeresis),
        ('ý', 'y', Acute),
        ('ÿ', 'y', Diaeresis),
    ]
};

/// Characters drawn with another glyph's art.
const ALIASES: &[(char, char)] = &[
    ('\u{a0}', ' '),
    ('✕', '×'),
    ('✗', '×'),
    ('∙', '•'),
    ('−', '-'),
    ('‐', '-'),
    ('′', '\''),
    ('″', '"'),
];

const CAPACITY: usize = 256;

pub(crate) struct Table {
    glyphs: [Glyph; CAPACITY],
    len: usize,
    /// ASCII lookup: glyph index or `u8::MAX`.
    ascii: [u8; 128],
}

const fn find(glyphs: &[Glyph; CAPACITY], len: usize, c: char) -> Option<usize> {
    let mut i = 0;
    while i < len {
        if glyphs[i].ch == c {
            return Some(i);
        }
        i += 1;
    }
    None
}

const fn accent_art(accent: Accent, base_width: u8) -> (&'static [u16], u8) {
    match accent {
        Accent::Grave => (&[0b10, 0b01], 2),
        Accent::Acute => (&[0b01, 0b10], 2),
        Accent::Circumflex => (&[0b010, 0b101], 3),
        Accent::Tilde => (&[0b0101, 0b1010], 4),
        Accent::Diaeresis if base_width == 4 => (&[0b1001], 4),
        Accent::Diaeresis => (&[0b101], 3),
        Accent::Ring => (&[0b010, 0b101, 0b010], 3),
        Accent::Cedilla => (&[0b01, 0b10], 2),
    }
}

const fn compose(base: Glyph, ch: char, accent: Accent) -> Glyph {
    let (art, accent_width) = accent_art(accent, base.width);
    let width = if accent_width > base.width {
        accent_width
    } else {
        base.width
    };
    let base_shift = (width - base.width) / 2;
    // Acute marks lean right of center, grave marks left.
    let accent_shift = match accent {
        Accent::Acute => (width - accent_width).div_ceil(2),
        _ => (width - accent_width) / 2,
    };
    let mut rows = [0_u16; ROWS];
    let mut top = ROWS;
    let mut bottom = 0;
    let mut r = 0;
    while r < ROWS {
        // Shift the base so bit positions are counted from the new left edge.
        rows[r] = base.rows[r] << (width - base.width - base_shift);
        if base.rows[r] != 0 {
            if r < top {
                top = r;
            }
            bottom = r;
        }
        r += 1;
    }
    let first = match accent {
        Accent::Cedilla => bottom + 1,
        Accent::Ring => top - art.len(),
        // One clear row separates ordinary accents from the letter.
        _ => top - 1 - art.len(),
    };
    let mut i = 0;
    while i < art.len() {
        rows[first + i] |= art[i] << (width - accent_width - accent_shift);
        i += 1;
    }
    Glyph { ch, width, rows }
}

const fn parse() -> Table {
    let mut glyphs = [Glyph::EMPTY; CAPACITY];
    let mut len = 0;
    glyphs[len] = Glyph {
        ch: ' ',
        width: SPACE_WIDTH,
        rows: [0; ROWS],
    };
    len += 1;

    let mut bi = 0;
    while bi < BASE.len() {
        let (ch, width, top, src_rows) = BASE[bi];
        assert!(
            find(&glyphs, len, ch).is_none(),
            "duplicate glyph in modern font"
        );
        let mut rows = [0_u16; ROWS];
        let mut r = 0;
        while r < src_rows.len() {
            assert!(
                (top as usize) + r < ROWS,
                "glyph art exceeds the cell height"
            );
            rows[(top as usize) + r] = src_rows[r];
            r += 1;
        }
        glyphs[len] = Glyph { ch, width, rows };
        len += 1;
        bi += 1;
    }

    let mut i = 0;
    while i < COMPOSED.len() {
        let (ch, base, accent) = COMPOSED[i];
        let Some(base) = find(&glyphs, len, base) else {
            panic!("accent base glyph is missing");
        };
        glyphs[len] = compose(glyphs[base], ch, accent);
        len += 1;
        i += 1;
    }
    let mut i = 0;
    while i < ALIASES.len() {
        let (ch, target) = ALIASES[i];
        let Some(target) = find(&glyphs, len, target) else {
            panic!("alias target glyph is missing");
        };
        glyphs[len] = Glyph {
            ch,
            ..glyphs[target]
        };
        len += 1;
        i += 1;
    }

    let mut ascii = [u8::MAX; 128];
    let mut i = 0;
    while i < len {
        let c = glyphs[i].ch as u32;
        if c < 128 {
            ascii[c as usize] = i as u8;
        }
        i += 1;
    }
    let mut c = 32;
    while c < 127 {
        assert!(ascii[c] != u8::MAX, "modern face misses printable ASCII");
        c += 1;
    }
    Table { glyphs, len, ascii }
}

pub(crate) static TABLE: Table = parse();

impl Table {
    /// Glyph for `c`, or `None` when the face has no art for it.
    #[inline]
    pub(crate) fn get(&self, c: char) -> Option<&Glyph> {
        let code = c as u32;
        if code < 128 {
            let index = self.ascii[code as usize];
            return (index != u8::MAX).then(|| &self.glyphs[index as usize]);
        }
        self.glyphs[..self.len].iter().find(|g| g.ch == c)
    }

    /// Every supported character in authoring order.
    pub(crate) fn chars(&self) -> impl Iterator<Item = char> + '_ {
        self.glyphs[..self.len].iter().map(|g| g.ch)
    }
}

/// Kerning adjustment in font pixels for the ordered pair (`left`, `right`).
#[inline]
pub(crate) fn kerning(left: char, right: char) -> i8 {
    let tight_right = matches!(right, '.' | ',' | '…');
    match left {
        'T' => {
            if matches!(
                right,
                'a' | 'c' | 'e' | 'g' | 'm' | 'n' | 'o' | 'p' | 'q' | 'r' | 's'
            ) || matches!(right, 'u' | 'v' | 'w' | 'x' | 'y' | 'z' | '.' | ',')
            {
                -1
            } else {
                0
            }
        }
        'L' => -(matches!(right, 'T' | 'V' | 'Y' | '\'' | '"' | '’' | '”') as i8),
        'F' | 'P' | 'r' => -(tight_right as i8),
        'V' | 'W' | 'Y' => -((tight_right || matches!(right, 'a' | 'c' | 'e' | 'o')) as i8),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_fits_its_declared_width_and_digits_are_tabular() {
        for g in &TABLE.glyphs[..TABLE.len] {
            assert!(g.width <= 8, "{:?} is too wide", g.ch);
            for row in g.rows {
                assert_eq!(row >> g.width, 0, "{:?} has ink outside its width", g.ch);
            }
        }
        for d in '0'..='9' {
            assert_eq!(TABLE.get(d).unwrap().width, 5, "digit {d} is not tabular");
        }
    }

    #[test]
    fn letters_sit_on_the_baseline_and_descenders_go_below() {
        let bottom = |c| {
            let g = TABLE.get(c).unwrap();
            (0..ROWS).rev().find(|&r| g.rows[r] != 0).unwrap()
        };
        let top = |c| {
            let g = TABLE.get(c).unwrap();
            (0..ROWS).find(|&r| g.rows[r] != 0).unwrap()
        };
        for c in ('A'..='Z').chain('0'..='9') {
            assert_eq!(bottom(c), ASCENT as usize - 1, "{c}");
            assert_eq!(top(c), (ASCENT - CAP_HEIGHT) as usize, "{c}");
        }
        for c in "acemnorsuvwxz".chars() {
            assert_eq!(top(c), (ASCENT - X_HEIGHT) as usize, "{c}");
            assert_eq!(bottom(c), ASCENT as usize - 1, "{c}");
        }
        for c in "gjpqy".chars() {
            assert_eq!(bottom(c), (ASCENT + DESCENT) as usize - 1, "{c}");
        }
    }

    #[test]
    fn composed_accents_keep_a_gap_and_stay_in_the_cell() {
        let e = TABLE.get('É').unwrap();
        assert_eq!(e.rows[3], TABLE.get('E').unwrap().rows[3]);
        assert_eq!(e.rows[2], 0, "one clear row above the capital");
        assert_ne!(e.rows[0] | e.rows[1], 0);
        let i = TABLE.get('ï').unwrap();
        assert_eq!(i.width, 3);
        assert_eq!(i.rows[3], 0b101);
        assert_eq!(i.rows[6], 0b010);
        assert!(TABLE.get('ç').unwrap().rows[11] != 0);
        assert_eq!(TABLE.get('✕').unwrap().rows, TABLE.get('×').unwrap().rows);
        assert!(TABLE.chars().count() > 180);
    }
}
