//! `wxCmpNaturalGeneric` (`wxWidgets/src/common/arrstr.cpp:641-806`): names split
//! into runs of whitespace/punctuation, digits and other symbols; runs rank
//! Empty < SpaceOrPunct < Digit < LetterOrSymbol, digits compare by numeric
//! value, and letter runs compare case-insensitively with lower case before
//! upper case as the final tie-breaker (`wxStrcoll` collation).

use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Empty,
    SpaceOrPunct,
    Digit,
    LetterOrSymbol,
}

impl Kind {
    fn rank(self) -> u8 {
        match self {
            Self::Empty => 0,
            Self::SpaceOrPunct => 1,
            Self::Digit => 2,
            Self::LetterOrSymbol => 3,
        }
    }
}

struct Fragment<'a> {
    kind: Kind,
    text: &'a str,
    value: u64,
}

fn classify(ch: char) -> Kind {
    if ch.is_whitespace() || ch.is_ascii_punctuation() {
        Kind::SpaceOrPunct
    } else if ch.is_ascii_digit() {
        Kind::Digit
    } else {
        Kind::LetterOrSymbol
    }
}

fn next_fragment(text: &str) -> (Fragment<'_>, &str) {
    if text.is_empty() {
        return (
            Fragment {
                kind: Kind::Empty,
                text: "",
                value: 0,
            },
            text,
        );
    }
    let mut kind = Kind::Empty;
    let mut end = text.len();
    for (index, (offset, ch)) in text.char_indices().enumerate() {
        let current = classify(ch);
        if kind == Kind::Empty {
            kind = current;
            continue;
        }
        // `GetFragment` stops before the 21st digit of a run (`arrstr.cpp:701-705`).
        if current != kind || (kind == Kind::Digit && index > 19) {
            end = offset;
            break;
        }
    }
    let fragment = &text[..end];
    let value = if kind == Kind::Digit {
        fragment.parse().unwrap_or(0)
    } else {
        0
    };
    (
        Fragment {
            kind,
            text: fragment,
            value,
        },
        &text[end..],
    )
}

/// `wxCmpNaturalGeneric` over object names.
pub(super) fn cmp(left: &str, right: &str) -> Ordering {
    let (mut left, mut right) = (left, right);
    loop {
        let (lhs, left_rest) = next_fragment(left);
        let (rhs, right_rest) = next_fragment(right);
        let order = compare_fragments(&lhs, &rhs);
        if order != Ordering::Equal {
            return order;
        }
        if left_rest.is_empty() && right_rest.is_empty() {
            return Ordering::Equal;
        }
        left = left_rest;
        right = right_rest;
    }
}

fn compare_fragments(lhs: &Fragment<'_>, rhs: &Fragment<'_>) -> Ordering {
    match lhs.kind.rank().cmp(&rhs.kind.rank()) {
        Ordering::Equal => match lhs.kind {
            Kind::Empty => Ordering::Equal,
            Kind::SpaceOrPunct => lhs.text.cmp(rhs.text),
            Kind::Digit => lhs.value.cmp(&rhs.value),
            Kind::LetterOrSymbol => compare_letters(lhs.text, rhs.text),
        },
        order => order,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Weight {
    primary: char,
    accent: u8,
    upper: bool,
}

fn compare_letters(lhs: &str, rhs: &str) -> Ordering {
    let left = weights(lhs);
    let right = weights(rhs);
    let primary = left
        .iter()
        .map(|weight| weight.primary)
        .cmp(right.iter().map(|weight| weight.primary));
    if primary != Ordering::Equal {
        return primary;
    }
    let accents = left
        .iter()
        .map(|weight| weight.accent)
        .cmp(right.iter().map(|weight| weight.accent));
    if accents != Ordering::Equal {
        return accents;
    }
    left.iter()
        .map(|weight| weight.upper)
        .cmp(right.iter().map(|weight| weight.upper))
}

fn weights(text: &str) -> Vec<Weight> {
    let mut result: Vec<Weight> = Vec::new();
    for ch in text.chars() {
        if let Some(accent) = combining_accent(ch) {
            if let Some(last) = result.last_mut() {
                last.accent = accent;
            }
            continue;
        }
        let upper = ch.is_uppercase();
        let (primary, accent) = base_letter(ch);
        result.push(Weight {
            primary,
            accent,
            upper,
        });
    }
    result
}

fn combining_accent(ch: char) -> Option<u8> {
    Some(match ch {
        '\u{0301}' | '\u{0341}' => 1,
        '\u{0300}' | '\u{0340}' => 2,
        '\u{0302}' => 3,
        '\u{0303}' => 4,
        '\u{0308}' => 5,
        '\u{030A}' => 6,
        '\u{0327}' | '\u{0328}' => 7,
        '\u{0304}' => 9,
        '\u{0306}' => 10,
        '\u{032E}' | '\u{032D}' => 11,
        '\u{0307}' => 12,
        '\u{030C}' => 13,
        '\u{030B}' => 14,
        _ => return None,
    })
}

/// The base letter (lowercase) and a secondary accent rank for `wxStrcoll`
/// collation: base letters compare first, accents only break a base tie.
fn base_letter(ch: char) -> (char, u8) {
    let lower = ch.to_lowercase().next().unwrap_or(ch);
    if lower.is_ascii() {
        return (lower, 0);
    }
    match lower {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'æ' => ('a', accent_of(lower)),
        'ç' => ('c', 7),
        'è' | 'é' | 'ê' | 'ë' => ('e', accent_of(lower)),
        'ì' | 'í' | 'î' | 'ï' => ('i', accent_of(lower)),
        'ð' => ('d', 0),
        'ñ' => ('n', 4),
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => ('o', accent_of(lower)),
        'ù' | 'ú' | 'û' | 'ü' => ('u', accent_of(lower)),
        'ý' | 'ÿ' => ('y', accent_of(lower)),
        'þ' => ('t', 0),
        'ß' => ('s', 0),
        'ā' => ('a', 9),
        'ă' => ('a', 10),
        'ą' => ('a', 11),
        'ć' => ('c', 1),
        'ĉ' => ('c', 3),
        'ċ' => ('c', 12),
        'č' => ('c', 13),
        'ď' => ('d', 13),
        'đ' => ('d', 0),
        'ē' => ('e', 9),
        'ĕ' => ('e', 10),
        'ė' => ('e', 12),
        'ę' => ('e', 11),
        'ě' => ('e', 13),
        'ĝ' => ('g', 3),
        'ğ' => ('g', 10),
        'ġ' => ('g', 12),
        'ģ' => ('g', 7),
        'ĥ' => ('h', 3),
        'ħ' => ('h', 0),
        'ĩ' => ('i', 4),
        'ī' => ('i', 9),
        'ĭ' => ('i', 10),
        'į' => ('i', 11),
        'ı' => ('i', 0),
        'ĵ' => ('j', 3),
        'ķ' => ('k', 7),
        'ĺ' => ('l', 1),
        'ļ' => ('l', 7),
        'ľ' => ('l', 13),
        'ŀ' => ('l', 12),
        'ł' => ('l', 0),
        'ń' => ('n', 1),
        'ņ' => ('n', 7),
        'ň' => ('n', 13),
        'ō' => ('o', 9),
        'ŏ' => ('o', 10),
        'ő' => ('o', 14),
        'œ' => ('o', 15),
        'ŕ' => ('r', 1),
        'ŗ' => ('r', 7),
        'ř' => ('r', 13),
        'ś' => ('s', 1),
        'ŝ' => ('s', 3),
        'ş' => ('s', 7),
        'š' => ('s', 13),
        'ţ' => ('t', 7),
        'ť' => ('t', 13),
        'ŧ' => ('t', 0),
        'ũ' => ('u', 4),
        'ū' => ('u', 9),
        'ŭ' => ('u', 10),
        'ů' => ('u', 6),
        'ű' => ('u', 14),
        'ų' => ('u', 11),
        'ŵ' => ('w', 3),
        'ŷ' => ('y', 3),
        'ź' => ('z', 1),
        'ż' => ('z', 12),
        'ž' => ('z', 13),
        'ſ' => ('s', 0),
        _ => (lower, 0),
    }
}

fn accent_of(ch: char) -> u8 {
    match ch {
        'á' | 'é' | 'í' | 'ó' | 'ú' | 'ý' => 1,
        'à' | 'è' | 'ì' | 'ò' | 'ù' => 2,
        'â' | 'ê' | 'î' | 'ô' | 'û' => 3,
        'ã' | 'ñ' | 'õ' => 4,
        'ä' | 'ë' | 'ï' | 'ö' | 'ü' | 'ÿ' => 5,
        'å' => 6,
        'æ' => 7,
        'ø' => 8,
        _ => 0,
    }
}
