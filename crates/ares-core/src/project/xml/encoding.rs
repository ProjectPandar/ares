use std::borrow::Cow;

fn utf8_bom(input: &[u8]) -> bool {
    input.starts_with(&[0xEF, 0xBB, 0xBF])
}

fn declaration_encoding(input: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(input).ok()?;
    let text = text.strip_prefix("<?xml")?;
    let end = text.find("?>")?;
    let declaration = &text[..end];
    let lower = declaration.to_ascii_lowercase();
    let index = lower.find("encoding")?;
    let rest = &declaration[index + "encoding".len()..];
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = &rest[1..];
    let end = value.find(quote)?;
    Some(value[..end].trim().to_ascii_lowercase())
}

fn decode_utf16(bytes: &[u8], big_endian: bool, bom: bool) -> Result<String, String> {
    let bytes = if bom { &bytes[2..] } else { bytes };
    if !bytes.len().is_multiple_of(2) {
        return Err("UTF-16 input has an odd byte count".to_owned());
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

fn rewrite_declaration_encoding(text: &str) -> String {
    let Some(rest) = text.strip_prefix("<?xml") else {
        return text.to_owned();
    };
    let Some(end) = rest.find("?>") else {
        return text.to_owned();
    };
    let declaration = &rest[..end];
    let lower = declaration.to_ascii_lowercase();
    let Some(index) = lower.find("encoding") else {
        return text.to_owned();
    };
    let after = &declaration[index + "encoding".len()..];
    let Some(eq) = after.find('=') else {
        return text.to_owned();
    };
    let value_start = index + "encoding".len() + eq + 1;
    let value_and_rest = &declaration[value_start..];
    let leading = value_and_rest.len() - value_and_rest.trim_start().len();
    let quote_start = value_start + leading;
    let Some(quote) = declaration[quote_start..].chars().next() else {
        return text.to_owned();
    };
    if quote != '"' && quote != '\'' {
        return text.to_owned();
    }
    let value_begin = quote_start + quote.len_utf8();
    let Some(value_end) = declaration[value_begin..].find(quote) else {
        return text.to_owned();
    };
    let value_end = value_begin + value_end;
    format!(
        "<?xml{}UTF-8{}",
        &text["<?xml".len()..value_begin],
        &text[value_end..]
    )
}

fn to_owned_utf8(text: String) -> Cow<'static, [u8]> {
    let rewritten = rewrite_declaration_encoding(&text);
    Cow::Owned(rewritten.into_bytes())
}

pub(crate) fn decode(input: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    if input.is_empty() {
        return Ok(Cow::Borrowed(input));
    }
    if input.starts_with(&[0xFF, 0xFE]) {
        return Ok(to_owned_utf8(decode_utf16(input, false, true)?));
    }
    if input.starts_with(&[0xFE, 0xFF]) {
        return Ok(to_owned_utf8(decode_utf16(input, true, true)?));
    }
    let stripped = if utf8_bom(input) { &input[3..] } else { input };
    let encoding = declaration_encoding(stripped);
    if encoding.as_deref().is_some_and(|encoding| {
        matches!(encoding, "utf-16" | "utf-16le" | "utf-16be") && stripped.len() >= 2
    }) {
        let big_endian = encoding.as_deref() == Some("utf-16be")
            || (encoding.as_deref() == Some("utf-16") && stripped.starts_with(&[0x00, 0x3C]));
        return Ok(to_owned_utf8(decode_utf16(stripped, big_endian, false)?));
    }
    match encoding.as_deref() {
        Some("iso-8859-1" | "iso_8859-1" | "latin1" | "latin-1" | "l1") => {
            let decoded: String = stripped.iter().map(|&byte| char::from(byte)).collect();
            Ok(to_owned_utf8(decoded))
        }
        Some("us-ascii" | "ascii") => {
            if let Some(index) = stripped.iter().position(|&byte| byte >= 0x80) {
                return Err(format!(
                    "non-ASCII byte 0x{:02X} at offset {index}",
                    stripped[index]
                ));
            }
            Ok(if utf8_bom(input) {
                Cow::Owned(stripped.to_vec())
            } else {
                Cow::Borrowed(input)
            })
        }
        Some("utf-8" | "utf8") | None => Ok(if utf8_bom(input) {
            Cow::Borrowed(stripped)
        } else {
            Cow::Borrowed(input)
        }),
        Some(other) => Err(format!("unsupported XML encoding {other:?}")),
    }
}
