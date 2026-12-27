pub(super) fn expand_reference(
    src: &[u8],
    pos: &mut usize,
    out: &mut Vec<u8>,
) -> Result<(), &'static str> {
    let pos0 = *pos;
    let next = |offset: usize| src.get(pos0 + offset).copied().unwrap_or(0);
    match next(1) {
        b'a' if next(2) == b'm' && next(3) == b'p' && next(4) == b';' => {
            out.push(b'&');
            *pos += 5;
        }
        b'a' if next(2) == b'p' && next(3) == b'o' && next(4) == b's' && next(5) == b';' => {
            out.push(b'\'');
            *pos += 6;
        }
        b'q' if next(2) == b'u' && next(3) == b'o' && next(4) == b't' && next(5) == b';' => {
            out.push(b'"');
            *pos += 6;
        }
        b'g' if next(2) == b't' && next(3) == b';' => {
            out.push(b'>');
            *pos += 4;
        }
        b'l' if next(2) == b't' && next(3) == b';' => {
            out.push(b'<');
            *pos += 4;
        }
        b'#' => {
            let mut code: u32 = 0;
            if next(2) == b'x' {
                *pos += 3;
                while let Some(digit) = hex_digit(src.get(*pos).copied().unwrap_or(0)) {
                    code = code.wrapping_mul(16).wrapping_add(digit);
                    *pos += 1;
                }
            } else {
                *pos += 2;
                while let Some(digit) = decimal_digit(src.get(*pos).copied().unwrap_or(0)) {
                    code = code.wrapping_mul(10).wrapping_add(digit);
                    *pos += 1;
                }
            }
            if src.get(*pos).copied().unwrap_or(0) == b';' {
                *pos += 1;
            } else {
                return Err("expected ;");
            }
            insert_coded_character(out, code)?;
        }
        _ => {
            out.push(b'&');
            *pos += 1;
        }
    }
    Ok(())
}

pub(super) fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

pub(super) fn is_node_name(byte: u8) -> bool {
    !matches!(byte, 0 | b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>' | b'?')
}

pub(super) fn is_attribute_name(byte: u8) -> bool {
    !matches!(
        byte,
        0 | b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'<' | b'>' | b'=' | b'?' | b'!'
    )
}

pub(super) fn is_text(byte: u8) -> bool {
    byte != 0 && byte != b'<'
}

fn hex_digit(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'f' => Some(u32::from(byte - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(byte - b'A') + 10),
        _ => None,
    }
}

fn decimal_digit(byte: u8) -> Option<u32> {
    byte.is_ascii_digit().then(|| u32::from(byte - b'0'))
}

fn insert_coded_character(out: &mut Vec<u8>, code: u32) -> Result<(), &'static str> {
    if code < 0x80 {
        out.push(code as u8);
    } else if code < 0x800 {
        out.push((0xC0 | (code >> 6)) as u8);
        out.push((0x80 | (code & 0x3F)) as u8);
    } else if code < 0x10000 {
        out.push((0xE0 | (code >> 12)) as u8);
        out.push((0x80 | ((code >> 6) & 0x3F)) as u8);
        out.push((0x80 | (code & 0x3F)) as u8);
    } else if code < 0x110000 {
        out.push((0xF0 | (code >> 18)) as u8);
        out.push((0x80 | ((code >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((code >> 6) & 0x3F)) as u8);
        out.push((0x80 | (code & 0x3F)) as u8);
    } else {
        return Err("invalid numeric character entity");
    }
    Ok(())
}
