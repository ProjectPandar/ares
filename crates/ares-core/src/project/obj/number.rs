//! C `strtod` / `strtol` prefix parsing for OBJ and MTL records.

fn skip_leading_space(line: &[u8], mut pos: usize) -> usize {
    while matches!(
        line.get(pos),
        Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
    ) {
        pos += 1;
    }
    pos
}

/// Parses a C-locale `strtod` prefix. A missing number returns `(0.0, pos)`.
pub(super) fn strtod(line: &[u8], pos: usize) -> (f64, usize) {
    let start = pos;
    let mut cursor = skip_leading_space(line, pos);
    let number_start = cursor;
    if matches!(line.get(cursor), Some(b'+' | b'-')) {
        cursor += 1;
    }
    let rest = &line[cursor..];
    if rest.len() >= 3 {
        let prefix = &rest[..3];
        if prefix.eq_ignore_ascii_case(b"inf") {
            let mut end = cursor + 3;
            if line.len() >= end + 5 && line[end..end + 5].eq_ignore_ascii_case(b"inity") {
                end += 5;
            }
            let negative = line.get(number_start) == Some(&b'-');
            return (
                if negative {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                },
                end,
            );
        }
        if prefix.eq_ignore_ascii_case(b"nan") {
            let mut end = cursor + 3;
            if line.get(end) == Some(&b'(') {
                let close = line[end + 1..]
                    .iter()
                    .position(|&byte| byte == b')')
                    .map(|offset| end + 1 + offset);
                end = close.map_or(end, |close| close + 1);
            }
            return (f64::NAN, end);
        }
    }
    if let Some((mut value, end)) = parse_hex(line, cursor) {
        if line.get(number_start) == Some(&b'-') {
            value = -value;
        }
        return (value, end);
    }
    let mut digits = 0;
    while line.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
        digits += 1;
    }
    if line.get(cursor) == Some(&b'.') {
        cursor += 1;
        while line.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return (0.0, start);
    }
    let mantissa_end = cursor;
    let mut end = mantissa_end;
    if matches!(line.get(cursor), Some(b'e' | b'E')) {
        let mut exponent = cursor + 1;
        if matches!(line.get(exponent), Some(b'+' | b'-')) {
            exponent += 1;
        }
        let digits_start = exponent;
        while line.get(exponent).is_some_and(u8::is_ascii_digit) {
            exponent += 1;
        }
        if exponent > digits_start {
            end = exponent;
        }
    }
    let value = std::str::from_utf8(&line[number_start..end])
        .ok()
        .and_then(|text| text.parse::<f64>().ok())
        .unwrap_or(0.0);
    (value, end)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn parse_hex(line: &[u8], start: usize) -> Option<(f64, usize)> {
    if line.get(start) != Some(&b'0') || !matches!(line.get(start + 1), Some(b'x' | b'X')) {
        return None;
    }
    let mut p = start + 2;
    let mut mantissa = 0_u128;
    let mut digits = 0_i32;
    let mut overflow = 0_i32;
    let mut fractional = 0_i32;
    while let Some(value) = line.get(p).and_then(|&byte| hex_digit(byte)) {
        if digits < 32 {
            mantissa = mantissa * 16 + u128::from(value);
        } else {
            overflow += 1;
        }
        digits += 1;
        p += 1;
    }
    if line.get(p) == Some(&b'.') {
        p += 1;
        while let Some(value) = line.get(p).and_then(|&byte| hex_digit(byte)) {
            if digits < 32 {
                mantissa = mantissa * 16 + u128::from(value);
                fractional += 1;
            }
            digits += 1;
            p += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let mut end = p;
    let mut exponent = 0_i32;
    if matches!(line.get(p), Some(b'p' | b'P')) {
        let mut e = p + 1;
        let negative = line.get(e) == Some(&b'-');
        if matches!(line.get(e), Some(b'+' | b'-')) {
            e += 1;
        }
        let first = e;
        let mut value = 0_i32;
        while line.get(e).is_some_and(u8::is_ascii_digit) {
            value = value
                .saturating_mul(10)
                .saturating_add(i32::from(line[e] - b'0'));
            e += 1;
        }
        if e > first {
            exponent = if negative { -value } else { value };
            end = e;
        }
    }
    let power = exponent
        .saturating_add(overflow.saturating_mul(4))
        .saturating_sub(fractional.saturating_mul(4));
    Some((mantissa as f64 * 2.0_f64.powi(power), end))
}

/// Parses a base-10 C `strtol` prefix. A missing number returns `(0, pos)`.
pub(super) fn strtol(line: &[u8], pos: usize) -> (i64, usize) {
    let start = pos;
    let mut cursor = skip_leading_space(line, pos);
    let number_start = cursor;
    if matches!(line.get(cursor), Some(b'+' | b'-')) {
        cursor += 1;
    }
    let digits_start = cursor;
    while line.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == digits_start {
        return (0, start);
    }
    let value = std::str::from_utf8(&line[number_start..cursor])
        .ok()
        .and_then(|text| text.parse::<i64>().ok())
        .unwrap_or_else(|| {
            if line.get(number_start) == Some(&b'-') {
                i64::MIN
            } else {
                i64::MAX
            }
        });
    (value, cursor)
}

/// `strtod` followed by the upstream end-pointer check.
pub(super) fn take_float(line: &[u8], pos: &mut usize, allow_eol: bool) -> Option<f64> {
    let (value, end) = strtod(line, *pos);
    let accepted = match line.get(end) {
        Some(b' ' | b'\t') => true,
        None => allow_eol,
        _ => false,
    };
    if accepted {
        *pos = end;
        Some(value)
    } else {
        None
    }
}
