//! OBJ/MTL prefix parsing (`Format/objparser.cpp:49-658`).

fn skip_leading_space(line: &[u8], mut pos: usize) -> usize {
    while matches!(
        line.get(pos),
        Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
    ) {
        pos += 1;
    }
    pos
}

/// `Slic3r::strtod_decimal_point` (`LocalesUtils.cpp:108-120`).
pub(super) fn strtod(line: &[u8], pos: usize) -> (f64, usize) {
    crate::project::numeric::strtod_decimal_point_bytes(line, pos)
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

/// `strtod_decimal_point` followed by the upstream end-pointer check.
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
