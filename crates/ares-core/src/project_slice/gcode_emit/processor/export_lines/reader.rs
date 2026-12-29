//! Command/word boundaries from `GCodeReader.hpp:180–195` and `.cpp:253–345`.

mod number;

pub(in crate::project_slice::gcode_emit::processor) fn command(line: &str) -> &str {
    line.trim_start_matches([' ', '\t'])
        .split([' ', '\t', ';', '\r', '\n', '\0'])
        .next()
        .unwrap_or_default()
}

/// `GCodeLine::has_value(char, float&)` (`GCodeReader.cpp:316-345`): the C
/// `strtod` rule, including a leading `+`, hex floats, `inf`/`nan`, and a
/// missing value accepted as `0` at a word boundary.
pub(in crate::project_slice::gcode_emit::processor) fn strtod_word(
    line: &str,
    axis: char,
) -> Option<f64> {
    let bytes = line.as_bytes();
    let end = bytes
        .iter()
        .position(|&byte| matches!(byte, b';' | b'\r' | b'\n' | b'\0'))
        .unwrap_or(bytes.len());
    let mut cursor = 0;
    while cursor < end && matches!(bytes[cursor], b' ' | b'\t') {
        cursor += 1;
    }
    while cursor < end && !matches!(bytes[cursor], b' ' | b'\t') {
        cursor += 1;
    }
    while cursor < end {
        while cursor < end && matches!(bytes[cursor], b' ' | b'\t') {
            cursor += 1;
        }
        if cursor >= end {
            break;
        }
        let start = cursor;
        while cursor < end && !matches!(bytes[cursor], b' ' | b'\t') {
            cursor += 1;
        }
        let token = &bytes[start..cursor];
        if token.first() != Some(&(axis as u8)) {
            continue;
        }
        let value = &token[1..];
        if plain_decimal(value)
            && let Some(parsed) =
                crate::project_slice::gcode_emit::emit_helpers::parse_f64_fast(value, false)
        {
            return Some(f64::from(parsed as f32));
        }
        return strtod_word_slow(line, axis);
    }
    None
}

fn plain_decimal(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"-").unwrap_or(bytes);
    let mut seen_dot = false;
    let mut digits = 0;
    for &byte in bytes {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if byte == b'.' && !seen_dot {
            seen_dot = true;
        } else {
            return false;
        }
    }
    digits != 0
}

#[cold]
fn strtod_word_slow(line: &str, axis: char) -> Option<f64> {
    let code = line.split([';', '\r', '\n', '\0']).next()?;
    let mut rest = code.trim_start_matches([' ', '\t']);
    rest = rest.split_once([' ', '\t']).map_or("", |(_, tail)| tail);
    while !rest.is_empty() {
        rest = rest.trim_start_matches([' ', '\t']);
        if let Some(value) = rest.strip_prefix(axis) {
            let word = value
                .trim_start_matches(|character: char| character.is_ascii_whitespace())
                .split([' ', '\t'])
                .next()
                .unwrap_or_default();
            if let Some(value) = number::parse(word) {
                return Some(f64::from(value as f32));
            }
            // strtod leaves its end pointer at the original input on failure.
            if !number::consumes_prefix(word)
                && (value.is_empty() || value.starts_with([' ', '\t']))
            {
                return Some(0.0);
            }
        }
        rest = rest.split_once([' ', '\t']).map_or("", |(_, tail)| tail);
    }
    None
}

pub(super) fn is_start(command: &str) -> bool {
    ["G28", "G29", "PRINT_START", "START_PRINT"]
        .iter()
        .any(|start| command.eq_ignore_ascii_case(start))
}
