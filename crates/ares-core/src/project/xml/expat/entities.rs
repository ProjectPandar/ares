use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Entities {
    map: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl Entities {
    fn get(&self, name: &[u8]) -> Option<&[u8]> {
        self.map.get(name).map(Vec::as_slice)
    }

    fn insert(&mut self, name: Vec<u8>, value: Vec<u8>) {
        self.map.entry(name).or_insert(value);
    }
}

pub(super) fn parse_doctype(input: &[u8], entities: &mut Entities) -> Result<(), String> {
    let Some(start) = input.iter().position(|&byte| byte == b'[') else {
        return Ok(());
    };
    let mut depth = 1usize;
    let mut end = start + 1;
    while end < input.len() && depth > 0 {
        match input[end] {
            b'[' => depth += 1,
            b']' => depth -= 1,
            _ => {}
        }
        end += 1;
    }
    if depth != 0 {
        return Err("unclosed DOCTYPE subset".to_owned());
    }
    let subset = &input[start + 1..end - 1];
    let mut pos = 0;
    while pos < subset.len() {
        let Some(relative) = find(subset, pos, b"<!ENTITY") else {
            break;
        };
        pos = relative + b"<!ENTITY".len();
        while subset
            .get(pos)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            pos += 1;
        }
        let mut parameter = false;
        if subset.get(pos) == Some(&b'%') {
            parameter = true;
            pos += 1;
            while subset
                .get(pos)
                .is_some_and(|byte| byte.is_ascii_whitespace())
            {
                pos += 1;
            }
        }
        let name_start = pos;
        while subset
            .get(pos)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b'>')
        {
            pos += 1;
        }
        let name = subset[name_start..pos].to_vec();
        while subset
            .get(pos)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            pos += 1;
        }
        let mut value = Vec::new();
        if matches!(subset.get(pos), Some(b'"' | b'\'')) {
            let quote = subset[pos];
            pos += 1;
            let value_start = pos;
            while subset.get(pos).is_some_and(|byte| *byte != quote) {
                pos += 1;
            }
            if subset.get(pos) != Some(&quote) {
                return Err("unterminated entity value".to_owned());
            }
            value = resolve_literal(&subset[value_start..pos])?;
            pos += 1;
        }
        while subset.get(pos).is_some_and(|byte| *byte != b'>') {
            pos += 1;
        }
        if subset.get(pos) == Some(&b'>') {
            pos += 1;
        }
        if !parameter && !name.is_empty() {
            entities.insert(name, value);
        }
    }
    Ok(())
}

fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|index| from + index)
}

fn resolve_literal(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        if input[pos] == b'&'
            && let Some((value, next)) = resolve_basic(input, pos)?
        {
            out.extend_from_slice(&value);
            pos = next;
            continue;
        }
        out.push(input[pos]);
        pos += 1;
    }
    Ok(out)
}

fn resolve_basic(input: &[u8], pos: usize) -> Result<Option<(Vec<u8>, usize)>, String> {
    let end = input[pos + 1..]
        .iter()
        .position(|&byte| byte == b';')
        .map(|index| pos + 1 + index);
    let Some(end) = end else {
        return Ok(None);
    };
    let name = &input[pos + 1..end];
    let value = match name {
        b"amp" => vec![b'&'],
        b"lt" => vec![b'<'],
        b"gt" => vec![b'>'],
        b"quot" => vec![b'"'],
        b"apos" => vec![b'\''],
        [b'#', rest @ ..] => {
            let (code, radix) = if rest.first().is_some_and(|b| matches!(b, b'x' | b'X')) {
                (&rest[1..], 16)
            } else {
                (rest, 10)
            };
            let text = std::str::from_utf8(code).map_err(|error| error.to_string())?;
            let code = u32::from_str_radix(text, radix)
                .map_err(|_| "invalid character reference".to_owned())?;
            if !valid_character(code) {
                return Err("invalid character reference".to_owned());
            }
            char::from_u32(code)
                .ok_or_else(|| "invalid character reference".to_owned())?
                .to_string()
                .into_bytes()
        }
        _ => return Ok(None),
    };
    Ok(Some((value, end + 1)))
}

pub(super) fn expand_text(
    input: &[u8],
    entities: &Entities,
    expanded: &mut usize,
    direct_bytes: usize,
) -> Result<Vec<u8>, String> {
    let out = expand_inner(input, entities, 0, false)?;
    record_expansion(out.len(), expanded, direct_bytes)?;
    Ok(out)
}

pub(super) fn expand_attribute<'a>(
    input: &'a [u8],
    entities: &Entities,
    expanded: &mut usize,
    direct_bytes: usize,
) -> Result<Cow<'a, [u8]>, String> {
    if !input
        .iter()
        .any(|byte| matches!(byte, b'&' | b'\t' | b'\n' | b'\r'))
    {
        record_expansion(input.len(), expanded, direct_bytes)?;
        return Ok(Cow::Borrowed(input));
    }
    let out = expand_inner(input, entities, 0, true)?;
    record_expansion(out.len(), expanded, direct_bytes)?;
    Ok(Cow::Owned(out))
}

fn expand_inner(
    input: &[u8],
    entities: &Entities,
    depth: usize,
    attribute: bool,
) -> Result<Vec<u8>, String> {
    if depth > 64 {
        return Err("entity recursion too deep".to_owned());
    }
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        if input[pos] == b'&' {
            let end = input[pos + 1..]
                .iter()
                .position(|&byte| byte == b';')
                .map(|index| pos + 1 + index)
                .ok_or_else(|| "unterminated entity reference".to_owned())?;
            let name = &input[pos + 1..end];
            if name.is_empty() {
                return Err("empty entity reference".to_owned());
            }
            if let Some((value, next)) = resolve_basic(input, pos)? {
                out.extend_from_slice(&value);
                pos = next;
            } else if let Some(value) = entities.get(name) {
                let nested = expand_inner(value, entities, depth + 1, attribute)?;
                out.extend_from_slice(&nested);
                pos = end + 1;
            } else {
                return Err("undefined entity".to_owned());
            }
        } else {
            let byte = input[pos];
            if attribute && matches!(byte, b'\t' | b'\n' | b'\r') {
                out.push(b' ');
            } else {
                out.push(byte);
            }
            pos += 1;
        }
    }
    Ok(out)
}

const EXPAT_ACCOUNTING_ACTIVATION: usize = 8 * 1024 * 1024;
const EXPAT_ACCOUNTING_AMPLIFICATION: usize = 100;

fn record_expansion(
    length: usize,
    expanded: &mut usize,
    direct_bytes: usize,
) -> Result<(), String> {
    *expanded = expanded.saturating_add(length);
    if *expanded > EXPAT_ACCOUNTING_ACTIVATION
        && *expanded > direct_bytes.saturating_mul(EXPAT_ACCOUNTING_AMPLIFICATION)
    {
        return Err("entity expansion limit exceeded".to_owned());
    }
    Ok(())
}

fn valid_character(code: u32) -> bool {
    matches!(code, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
}
