//! Expat `initScan`/`processXmlDecl` encoding rules (Expat 2.10.0).

use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Encoding {
    Utf8,
    UsAscii,
    Iso88591,
    Utf16Le,
    Utf16Be,
    Utf16,
}

pub(super) fn known_encoding(name: &str) -> Result<Encoding, String> {
    match name.to_ascii_lowercase().as_str() {
        "utf-8" => Ok(Encoding::Utf8),
        "us-ascii" => Ok(Encoding::UsAscii),
        "iso-8859-1" => Ok(Encoding::Iso88591),
        "utf-16" => Ok(Encoding::Utf16),
        "utf-16le" => Ok(Encoding::Utf16Le),
        "utf-16be" => Ok(Encoding::Utf16Be),
        other => Err(format!("unknown encoding {other:?}")),
    }
}

pub(super) struct Declaration {
    pub(super) encoding: Option<Encoding>,
    pub(super) consumed: usize,
}

pub(super) fn parse_declaration(text: &str) -> Result<Option<Declaration>, String> {
    if !text.starts_with("<?xml") {
        return Ok(None);
    }
    let next = text.as_bytes().get(5).copied().unwrap_or(0);
    if !matches!(next, b' ' | b'\t' | b'\n' | b'\r' | b'?') {
        return Ok(None);
    }
    let end = text
        .find("?>")
        .ok_or_else(|| "unterminated XML declaration".to_owned())?;
    let body = &text[5..end];
    let bytes = body.as_bytes();
    let mut pos = 0;
    let mut seen_version = false;
    let mut seen_encoding = false;
    let mut seen_standalone = false;
    let mut encoding = None;
    loop {
        while bytes
            .get(pos)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let name_start = pos;
        while bytes
            .get(pos)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        {
            pos += 1;
        }
        let name = &body[name_start..pos];
        while bytes
            .get(pos)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            pos += 1;
        }
        if bytes.get(pos) != Some(&b'=') {
            return Err("expected = in XML declaration".to_owned());
        }
        pos += 1;
        while bytes
            .get(pos)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            pos += 1;
        }
        let quote = *bytes.get(pos).ok_or_else(|| "expected quote".to_owned())?;
        if quote != b'"' && quote != b'\'' {
            return Err("expected quote".to_owned());
        }
        pos += 1;
        let value_start = pos;
        while bytes.get(pos).is_some_and(|byte| *byte != quote) {
            pos += 1;
        }
        if bytes.get(pos) != Some(&quote) {
            return Err("unterminated declaration value".to_owned());
        }
        let value = &body[value_start..pos];
        if value.contains('<') {
            return Err("less-than in XML declaration".to_owned());
        }
        pos += 1;
        match name {
            "version" if !seen_version && !seen_encoding && !seen_standalone => {
                // Expat 2.10.0, `xmltok.c` `checkXmlDeclVersionNum`: `1.[0-9]+`.
                if !value.strip_prefix("1.").is_some_and(|minor| {
                    !minor.is_empty() && minor.bytes().all(|byte| byte.is_ascii_digit())
                }) {
                    return Err("invalid version".to_owned());
                }
                seen_version = true;
            }
            "encoding" if seen_version && !seen_encoding && !seen_standalone => {
                encoding = Some(known_encoding(value)?);
                seen_encoding = true;
            }
            "standalone" if seen_version && !seen_standalone => {
                if value != "yes" && value != "no" {
                    return Err("invalid standalone".to_owned());
                }
                seen_standalone = true;
            }
            _ => return Err("unexpected XML declaration attribute".to_owned()),
        }
    }
    if !seen_version {
        return Err("missing XML version".to_owned());
    }
    Ok(Some(Declaration {
        encoding,
        consumed: end + 2,
    }))
}

pub(super) fn decode_utf16(bytes: &[u8], big_endian: bool, bom: bool) -> Result<String, String> {
    let bytes = if bom { &bytes[2..] } else { bytes };
    if !bytes.len().is_multiple_of(2) {
        return Err("odd UTF-16 byte count".to_owned());
    }
    let units = bytes.as_chunks::<2>().0.iter().map(|pair| {
        if big_endian {
            u16::from_be_bytes([pair[0], pair[1]])
        } else {
            u16::from_le_bytes([pair[0], pair[1]])
        }
    });
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|error| format!("invalid UTF-16: {error}"))
}

fn strip_declaration(text: String) -> Result<String, String> {
    let Some(declaration) = parse_declaration(&text)? else {
        if text
            .trim_start_matches([' ', '\t', '\n', '\r'])
            .starts_with("<?xml")
        {
            return Err("XML declaration not at start".to_owned());
        }
        return Ok(text);
    };
    let rest = &text[declaration.consumed..];
    if rest
        .trim_start_matches([' ', '\t', '\n', '\r'])
        .starts_with("<?xml")
    {
        return Err("duplicate XML declaration".to_owned());
    }
    Ok(rest.to_owned())
}

fn decode_utf16_input(
    input: &[u8],
    big_endian: bool,
    bom: bool,
    detected: Encoding,
) -> Result<String, String> {
    let text = decode_utf16(input, big_endian, bom)?;
    let declaration = parse_declaration(&text)?;
    if let Some(encoding) = declaration
        .as_ref()
        .and_then(|declaration| declaration.encoding)
    {
        let compatible = match detected {
            Encoding::Utf16Le => matches!(encoding, Encoding::Utf16 | Encoding::Utf16Le),
            Encoding::Utf16Be => matches!(encoding, Encoding::Utf16 | Encoding::Utf16Be),
            _ => false,
        };
        if !compatible {
            return Err("declared encoding does not match UTF-16 input".to_owned());
        }
    }
    strip_declaration(text)
}

pub(crate) fn decode(input: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    if input.is_empty() {
        return Ok(Cow::Borrowed(input));
    }
    if input.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16_input(input, false, true, Encoding::Utf16Le)
            .map(|text| Cow::Owned(text.into_bytes()));
    }
    if input.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16_input(input, true, true, Encoding::Utf16Be)
            .map(|text| Cow::Owned(text.into_bytes()));
    }
    if input.starts_with(&[0x3C, 0x00]) {
        return decode_utf16_input(input, false, false, Encoding::Utf16Le)
            .map(|text| Cow::Owned(text.into_bytes()));
    }
    if input.starts_with(&[0x00, 0x3C]) {
        return decode_utf16_input(input, true, false, Encoding::Utf16Be)
            .map(|text| Cow::Owned(text.into_bytes()));
    }
    let stripped = input.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(input);
    // The declaration is ASCII in every supported 8-bit encoding.
    let declaration_end = if stripped.starts_with(b"<?xml") {
        Some(
            stripped
                .windows(2)
                .position(|window| window == b"?>")
                .ok_or_else(|| "unterminated XML declaration".to_owned())?,
        )
    } else {
        None
    };
    let declaration = match declaration_end {
        Some(end) => {
            let text = std::str::from_utf8(&stripped[..end + 2])
                .map_err(|_| "non-ASCII XML declaration".to_owned())?;
            parse_declaration(text)?
        }
        None => None,
    };
    if declaration.is_none()
        && std::str::from_utf8(stripped).ok().is_some_and(|text| {
            text.trim_start_matches([' ', '\t', '\n', '\r'])
                .starts_with("<?xml")
        })
    {
        return Err("XML declaration not at start".to_owned());
    }
    let consumed = declaration
        .as_ref()
        .map_or(0, |declaration| declaration.consumed);
    let rest = &stripped[consumed..];
    let encoding = declaration
        .as_ref()
        .and_then(|declaration| declaration.encoding)
        .unwrap_or(Encoding::Utf8);
    let decoded_text: Option<String> = match encoding {
        Encoding::Utf8 => None,
        Encoding::UsAscii => {
            if let Some(byte) = rest.iter().find(|byte| **byte >= 0x80) {
                return Err(format!("non-ASCII byte 0x{byte:02X}"));
            }
            None
        }
        Encoding::Iso88591 => rest
            .iter()
            .any(|byte| *byte >= 0x80)
            .then(|| rest.iter().map(|&byte| char::from(byte)).collect()),
        Encoding::Utf16 | Encoding::Utf16Le | Encoding::Utf16Be => {
            return Err("UTF-16 declaration on 8-bit input".to_owned());
        }
    };
    if let Some(text) = decoded_text {
        if text
            .trim_start_matches([' ', '\t', '\n', '\r'])
            .strip_prefix("<?xml")
            .is_some_and(|rest| rest.starts_with(char::is_whitespace) || rest.starts_with('?'))
        {
            return Err("duplicate XML declaration".to_owned());
        }
        return Ok(Cow::Owned(text.into_bytes()));
    }
    let text = std::str::from_utf8(rest).map_err(|error| format!("invalid UTF-8: {error}"))?;
    if text
        .trim_start_matches([' ', '\t', '\n', '\r'])
        .strip_prefix("<?xml")
        .is_some_and(|rest| rest.starts_with(char::is_whitespace) || rest.starts_with('?'))
    {
        return Err("duplicate XML declaration".to_owned());
    }
    Ok(Cow::Borrowed(rest))
}
