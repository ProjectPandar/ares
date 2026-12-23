//! G-code word parsing and kinematic clamp helpers shared by motion planning.

#[derive(Clone, Copy, Default)]
pub(super) struct LinearWords {
    pub(super) x: Option<f64>,
    pub(super) y: Option<f64>,
    pub(super) z: Option<f64>,
    pub(super) e: Option<f64>,
    pub(super) f: Option<f64>,
}

/// Single-pass byte scanner for `G0`/`G1` lines starting with `"G0 "`/`"G1 "`
/// (or tab), extracting `(X, Y, Z, E, F)` and any trailing `;` comment slice.
#[inline]
pub(super) fn scan_linear_line(line: &str, precise: bool) -> (LinearWords, Option<&str>) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 3;
    let mut words = LinearWords::default();
    let mut comment = None;
    while i < len {
        let b = bytes[i];
        if b == b' ' || b == b'\t' {
            i += 1;
            continue;
        }
        if b == b';' {
            comment = Some(&line[i + 1..]);
            break;
        }
        if b == b'\r' || b == b'\n' || b == b'\0' {
            comment = line[i + 1..].split_once(';').map(|(_, rest)| rest);
            break;
        }
        let val_start = i + 1;
        i += 1;
        while i < len {
            let c = bytes[i];
            if c == b' ' || c == b'\t' || c == b';' || c == b'\r' || c == b'\n' || c == b'\0' {
                break;
            }
            i += 1;
        }
        if matches!(b, b'X' | b'Y' | b'Z' | b'E' | b'F')
            && let Some(mut v) = parse_numeric_word_bytes(&bytes[val_start..i])
        {
            if !precise {
                v = f64::from(v as f32);
            }
            match b {
                b'X' => words.x = Some(v),
                b'Y' => words.y = Some(v),
                b'Z' => words.z = Some(v),
                b'E' => words.e = Some(v),
                _ => words.f = Some(v),
            }
        }
    }
    (words, comment)
}

/// Single-pass scanner for an already comment-stripped `G0`/`G1` code slice.
pub(super) fn scan_linear_code(code: &str, precise: bool) -> LinearWords {
    let mut words = LinearWords::default();
    for token in argument_words(code) {
        let axis = token.as_bytes()[0];
        if matches!(axis, b'X' | b'Y' | b'Z' | b'E' | b'F')
            && let Some(mut v) = parse_numeric_word(&token[1..])
        {
            if !precise {
                v = f64::from(v as f32);
            }
            match axis {
                b'X' => words.x = Some(v),
                b'Y' => words.y = Some(v),
                b'Z' => words.z = Some(v),
                b'E' => words.e = Some(v),
                _ => words.f = Some(v),
            }
        }
    }
    words
}

/// `GCodeReader::GCodeLine::cmd()` (`GCodeReader.hpp:27-30,188-202`): the
/// first word after leading spaces/tabs, ending at whitespace or the end of
/// the G-code line (`;`, CR, LF, NUL).
pub(super) fn command_word(code: &str) -> &str {
    let trimmed = code.trim_start_matches([' ', '\t']);
    let end = trimmed
        .find([' ', '\t', ';', '\r', '\n', '\0'])
        .unwrap_or(trimmed.len());
    &trimmed[..end]
}

/// Parse a complete argument word like `GCodeReader.cpp:29-84`.
/// A leading `+` carries no value: `fast_float::from_chars` rejects it.
pub(super) fn word(code: &str, letter: char) -> Option<f64> {
    precise_word(code, letter).map(|value| f64::from(value as f32))
}

/// `GCodeReader::precise_value`, selected by the `process_G2_G3` end position
/// (`GCodeProcessor.cpp:6077`, `:8180`) and Klipper linear `process_G1`
/// (`:5195-5202`), retains the parsed decimal double.
pub(super) fn precise_word(code: &str, letter: char) -> Option<f64> {
    argument_words(code)
        .filter_map(|token| parse_numeric_word(token.strip_prefix(letter)?))
        .last()
}

/// Unknown-axis flag from `GCodeReader.cpp:75–100`.
pub(super) fn has_unknown_axis(code: &str) -> bool {
    argument_words(code).any(|token| {
        let axis = token.as_bytes()[0];
        if !axis.is_ascii_uppercase() || b"XYZEFIJP".contains(&axis) {
            return false;
        }
        let value = &token[1..];
        parse_numeric_word(value).is_some() || has_nan_payload(value)
    })
}

pub(super) fn argument_words(code: &str) -> impl Iterator<Item = &str> {
    code.split([';', '\r', '\n', '\0'])
        .next()
        .unwrap_or_default()
        .split([' ', '\t'])
        .filter(|word| !word.is_empty())
        .skip(1)
}

#[inline]
fn parse_numeric_word_bytes(bytes: &[u8]) -> Option<f64> {
    crate::project_slice::gcode_emit::emit_helpers::parse_f64_fast(bytes, false)
}

#[inline]
pub(super) fn parse_numeric_word(value: &str) -> Option<f64> {
    parse_numeric_word_bytes(value.as_bytes())
}

fn has_nan_payload(value: &str) -> bool {
    let value = value.strip_prefix('-').unwrap_or(value);
    let Some((name, payload)) = value.split_once('(') else {
        return false;
    };
    name.eq_ignore_ascii_case("nan")
        && payload.strip_suffix(')').is_some_and(|payload| {
            payload
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

pub(super) fn clamped_word(code: &str, letter: char, current: f64, maximum: f64) -> f64 {
    word(code, letter).map_or(current, |value| clamp(value, maximum))
}

/// Parse a `KEY=value` assignment such as Klipper's `SET_VELOCITY_LIMIT
/// ACCEL=500 ACCEL_TO_DECEL=250`.
pub(super) fn assignment(code: &str, key: &str) -> Option<f64> {
    let start = code.find(key)? + key.len();
    let value = &code[start..];
    let end = value
        .find(|character: char| !character.is_ascii_digit() && character != '.')
        .unwrap_or(value.len());
    value[..end].trim().parse::<f32>().ok().map(f64::from)
}

/// `GCodeProcessor.cpp:41`: the feed-rate conversion multiplies by the f32
/// reciprocal, not by dividing by 60.
pub(super) const MMMIN_TO_MMSEC: f32 = 1.0 / 60.0;

pub(super) fn clamp(value: f64, maximum: f64) -> f64 {
    if maximum > 0.0 {
        value.min(maximum)
    } else {
        value
    }
}

pub(super) fn norm(value: [f64; 4]) -> f64 {
    value
        .iter()
        .map(|component| component * component)
        .sum::<f64>()
        .sqrt()
}
