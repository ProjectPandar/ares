//! Output-state writer and `toi` helpers for the Boost regex_replace formatter.

// (state types)
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OutputState {
    Copy,
    NextLower,
    NextUpper,
    Lower,
    Upper,
}

pub(super) struct Writer {
    pub(super) out: Vec<u8>,
    pub(super) state: OutputState,
    pub(super) restore_state: OutputState,
}

impl Writer {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            out: Vec::with_capacity(capacity),
            state: OutputState::Copy,
            restore_state: OutputState::Copy,
        }
    }

    pub(super) fn put_byte(&mut self, byte: u8) {
        let converted = match self.state {
            OutputState::Copy => byte,
            OutputState::NextLower => {
                self.state = self.restore_state;
                byte.to_ascii_lowercase()
            }
            OutputState::NextUpper => {
                self.state = self.restore_state;
                byte.to_ascii_uppercase()
            }
            OutputState::Lower => byte.to_ascii_lowercase(),
            OutputState::Upper => byte.to_ascii_uppercase(),
        };
        self.out.push(converted);
    }

    pub(super) fn put_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.put_byte(byte);
        }
    }
}

/// `cpp_regex_traits::toi` (`boost/regex/v5/cpp_regex_traits.hpp:891-914`):
/// C-locale stream number parsing (skips leading whitespace, stops at the
/// `,` thousands separator, honors sign and 8/10/16 radix) returning an
/// `int` truncation of the parsed value, or `-1` on failure without
/// advancing `position`.
pub(super) fn toi(bytes: &[u8], position: &mut usize, end: usize, radix: i32) -> i32 {
    let start = *position;
    if start >= end {
        return -1;
    }
    let limit = bytes[start..end]
        .iter()
        .position(|&byte| byte == b',')
        .map_or(end, |offset| start + offset);
    let mut cursor = start;
    while cursor < limit && matches!(bytes[cursor], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        cursor += 1;
    }
    let mut negative = false;
    if cursor < limit && matches!(bytes[cursor], b'+' | b'-') {
        negative = bytes[cursor] == b'-';
        cursor += 1;
    }
    let base = u32::from(radix.unsigned_abs());
    if base == 16
        && cursor + 2 < limit
        && bytes[cursor] == b'0'
        && matches!(bytes[cursor + 1], b'x' | b'X')
        && digit_value(bytes[cursor + 2]).is_some_and(|digit| u32::from(digit) < base)
    {
        cursor += 2;
    }
    let digits_start = cursor;
    let mut magnitude: i128 = 0;
    while cursor < limit {
        let Some(digit) = digit_value(bytes[cursor]) else {
            break;
        };
        if u32::from(digit) >= base {
            break;
        }
        magnitude = magnitude * i128::from(base) + i128::from(digit);
        if magnitude > i128::from(i64::MAX) + 1 {
            return -1;
        }
        cursor += 1;
    }
    if cursor == digits_start {
        return -1;
    }
    let value: i128 = if negative { -magnitude } else { magnitude };
    if value < i128::from(i64::MIN) || value > i128::from(i64::MAX) {
        return -1;
    }
    *position = cursor;
    (value as i64) as i32
}

fn digit_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
