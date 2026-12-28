//! Line lexer helpers (`PressureEqualizer.cpp` process_line tail) —
//! whitespace/EOL scanning and the int/float scanners.

use crate::ExtrusionRole;

pub(super) fn is_eol(c: char) -> bool {
    c == '\r' || c == '\n' || c == ';'
}

pub(super) fn is_eol_byte(byte: u8) -> bool {
    byte == 0 || byte == b'\r' || byte == b'\n' || byte == b';'
}

pub(super) fn is_ws_or_eol_byte(byte: u8) -> bool {
    byte == b' ' || byte == b'\t' || is_eol_byte(byte)
}

pub(super) fn eatws_bytes(mut text: &[u8]) -> &[u8] {
    while matches!(text.first(), Some(b' ' | b'\t')) {
        text = &text[1..];
    }
    text
}

pub(super) fn skip_ws(text: &str) -> &str {
    text.trim_start_matches([' ', '\t'])
}

/// `parse_int` — advances past the int; `None` mirrors the
/// `InvalidArgument` throw path.
pub(super) fn split_int(text: &str) -> Option<(i32, &str)> {
    let text = skip_ws(text);
    let digits: usize = text
        .find(|c: char| !c.is_ascii_digit() && c != '-' && c != '+')
        .unwrap_or(text.len());
    if digits == 0 {
        return None;
    }
    let value = text[..digits].parse().ok()?;
    let rest = &text[digits..];
    let next = rest.chars().next();
    match next {
        None => Some((value, rest)),
        Some(c) if c == ' ' || c == '\t' || is_eol(c) => Some((value, rest)),
        _ => None,
    }
}

pub(super) const PARSE_FLOAT_ERROR: &str = "PressureEqualizer: Error parsing a float";

/// `parse_float` — `fast_float::from_chars` byte semantics without whitespace or
/// leading-`+` skipping; accepts `inf`/`infinity`/`nan` and checks the terminator.
pub(super) fn parse_float_bytes(text: &[u8]) -> Result<(f32, &[u8]), &'static str> {
    if text.is_empty() {
        return Err(PARSE_FLOAT_ERROR);
    }
    let negative = text[0] == b'-';
    let sign_len = usize::from(negative);
    let rest = &text[sign_len..];
    for word in ["infinity", "inf", "nan"] {
        if rest.len() >= word.len() && rest[..word.len()].eq_ignore_ascii_case(word.as_bytes()) {
            let value = if word == "nan" {
                f32::NAN
            } else if negative {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            };
            let end = sign_len + word.len();
            if !is_ws_or_eol_byte(*text.get(end).unwrap_or(&0)) {
                return Err(PARSE_FLOAT_ERROR);
            }
            return Ok((value, &text[end..]));
        }
    }
    let mut i = sign_len;
    let mut digits = false;
    while i < text.len() && text[i].is_ascii_digit() {
        i += 1;
        digits = true;
    }
    if i < text.len() && text[i] == b'.' {
        i += 1;
        while i < text.len() && text[i].is_ascii_digit() {
            i += 1;
            digits = true;
        }
    }
    if !digits {
        return Err(PARSE_FLOAT_ERROR);
    }
    if i < text.len() && matches!(text[i], b'e' | b'E') {
        let mut exponent = i + 1;
        if exponent < text.len() && matches!(text[exponent], b'+' | b'-') {
            exponent += 1;
        }
        let digits_start = exponent;
        while exponent < text.len() && text[exponent].is_ascii_digit() {
            exponent += 1;
        }
        if exponent > digits_start {
            i = exponent;
        }
    }
    let token = std::str::from_utf8(&text[..i]).expect("ASCII float bytes");
    let value: f32 = token.parse().map_err(|_| PARSE_FLOAT_ERROR)?;
    if !is_ws_or_eol_byte(*text.get(i).unwrap_or(&0)) {
        return Err(PARSE_FLOAT_ERROR);
    }
    Ok((value, &text[i..]))
}

/// `;_EXTRUSION_ROLE:<n>` — the upstream enum's discriminants
/// (`ExtrusionRole.hpp`). Ares's `ExtrusionRole` re-declares the same
/// order; map by discriminant to keep the marker byte-compatible.
pub(super) fn role_from_u32(value: u32) -> ExtrusionRole {
    const ALL: [ExtrusionRole; 20] = [
        ExtrusionRole::None,
        ExtrusionRole::Perimeter,
        ExtrusionRole::ExternalPerimeter,
        ExtrusionRole::OverhangPerimeter,
        ExtrusionRole::InternalInfill,
        ExtrusionRole::SolidInfill,
        ExtrusionRole::TopSolidInfill,
        ExtrusionRole::BottomSurface,
        ExtrusionRole::Ironing,
        ExtrusionRole::BridgeInfill,
        ExtrusionRole::InternalBridgeInfill,
        ExtrusionRole::GapFill,
        ExtrusionRole::Skirt,
        ExtrusionRole::Brim,
        ExtrusionRole::SupportMaterial,
        ExtrusionRole::SupportMaterialInterface,
        ExtrusionRole::SupportTransition,
        ExtrusionRole::WipeTower,
        ExtrusionRole::Custom,
        ExtrusionRole::Mixed,
    ];
    ALL.get(value as usize)
        .copied()
        .unwrap_or(ExtrusionRole::None)
}
