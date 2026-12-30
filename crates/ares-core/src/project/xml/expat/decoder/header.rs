//! Header encoding detection and declaration checks for the streaming XML decoder.

use std::io::{self, Read};

use super::super::super::encoding::{self, Encoding};
use super::DecodedReader;

struct RawPrefix<R> {
    inner: R,
    buf: Vec<u8>,
    pos: usize,
    eof: bool,
}

impl<R: Read> RawPrefix<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            pos: 0,
            eof: false,
        }
    }

    fn fill(&mut self, extra: usize) -> io::Result<()> {
        let mut chunk = [0u8; 8192];
        while !self.eof && self.buf.len() < self.pos + extra {
            let n = self.inner.read(&mut chunk)?;
            if n == 0 {
                self.eof = true;
            } else {
                self.buf.extend_from_slice(&chunk[..n]);
            }
        }
        Ok(())
    }

    fn byte(&mut self, offset: usize) -> io::Result<Option<u8>> {
        self.fill(offset + 1)?;
        Ok(self.buf.get(self.pos + offset).copied())
    }

    fn starts_with(&mut self, needle: &[u8]) -> io::Result<bool> {
        self.fill(needle.len())?;
        Ok(self.buf.get(self.pos..self.pos + needle.len()) == Some(needle))
    }

    fn into_parts(mut self) -> (R, Vec<u8>) {
        let rest = self.buf.split_off(self.pos);
        (self.inner, rest)
    }
}

fn read_utf16_char<R: Read>(
    raw: &mut RawPrefix<R>,
    big_endian: bool,
) -> Result<Option<char>, String> {
    raw.fill(2).map_err(|error| error.to_string())?;
    let Some(a) = raw.byte(0).map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let Some(b) = raw.byte(1).map_err(|error| error.to_string())? else {
        return Err("odd UTF-16 byte count".to_owned());
    };
    let unit = if big_endian {
        u16::from_be_bytes([a, b])
    } else {
        u16::from_le_bytes([a, b])
    };
    raw.pos += 2;
    if (0xD800..=0xDBFF).contains(&unit) {
        raw.fill(2).map_err(|error| error.to_string())?;
        let (Some(c), Some(d)) = (
            raw.byte(0).map_err(|error| error.to_string())?,
            raw.byte(1).map_err(|error| error.to_string())?,
        ) else {
            return Err("invalid UTF-16: unpaired surrogate".to_owned());
        };
        let low = if big_endian {
            u16::from_be_bytes([c, d])
        } else {
            u16::from_le_bytes([c, d])
        };
        raw.pos += 2;
        if !(0xDC00..=0xDFFF).contains(&low) {
            return Err("invalid UTF-16: unpaired surrogate".to_owned());
        }
        let scalar = 0x10000 + ((u32::from(unit) - 0xD800) << 10) + (u32::from(low) - 0xDC00);
        return char::from_u32(scalar)
            .ok_or_else(|| "invalid UTF-16: unpaired surrogate".to_owned())
            .map(Some);
    }
    if (0xDC00..=0xDFFF).contains(&unit) {
        return Err("invalid UTF-16: unpaired surrogate".to_owned());
    }
    char::from_u32(u32::from(unit))
        .ok_or_else(|| "invalid UTF-16: unpaired surrogate".to_owned())
        .map(Some)
}

fn check_duplicate_utf16<R: Read>(
    raw: &mut RawPrefix<R>,
    big_endian: bool,
    text: &mut String,
) -> Result<(), String> {
    let mut offset = 0usize;
    loop {
        while text.len() < offset + 5 {
            let Some(ch) = read_utf16_char(raw, big_endian)? else {
                break;
            };
            text.push(ch);
        }
        let Some(byte) = text.as_bytes().get(offset).copied() else {
            return Ok(());
        };
        if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
            offset += 1;
            continue;
        }
        if text.as_bytes().get(offset..offset + 5) == Some(b"<?xml") {
            return Err("duplicate XML declaration".to_owned());
        }
        return Ok(());
    }
}

fn open_utf16<R: Read>(
    mut raw: RawPrefix<R>,
    big_endian: bool,
) -> Result<DecodedReader<R>, String> {
    let mut text = String::new();
    let mut first_non_ws = None;
    while let Some(ch) = read_utf16_char(&mut raw, big_endian)? {
        text.push(ch);
        if first_non_ws.is_none() && !matches!(ch, ' ' | '\t' | '\n' | '\r') {
            first_non_ws = Some(text.len() - ch.len_utf8());
        }
        let start = first_non_ws.unwrap_or(0);
        let candidate = &text[start..];
        if text.starts_with("<?xml") {
            if text.contains("?>") {
                break;
            }
            continue;
        }
        if candidate.len() >= 5 || !"<?xml".starts_with(candidate) {
            break;
        }
    }
    let declaration = encoding::parse_declaration(&text)?;
    let body = if let Some(declaration) = declaration {
        let declared = declaration.encoding.unwrap_or(Encoding::Utf8);
        let compatible = matches!(
            declared,
            Encoding::Utf16 | Encoding::Utf16Le | Encoding::Utf16Be
        ) && (declared != Encoding::Utf16Le || !big_endian)
            && (declared != Encoding::Utf16Be || big_endian);
        if !compatible {
            return Err("declared encoding does not match UTF-16 input".to_owned());
        }
        let mut rest = text[declaration.consumed..].to_owned();
        check_duplicate_utf16(&mut raw, big_endian, &mut rest)?;
        rest
    } else {
        let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r']);
        if trimmed.starts_with("<?xml") {
            return Err("XML declaration not at start".to_owned());
        }
        text
    };
    let (inner, pending) = raw.into_parts();
    let mut reader = DecodedReader::new(inner, pending, Encoding::Utf16, big_endian);
    reader.push_text_chars(&body);
    Ok(reader)
}

fn parse_8bit_declaration(bytes: &[u8]) -> Result<(Encoding, usize), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "non-ASCII XML declaration".to_owned())?;
    let declaration =
        encoding::parse_declaration(text)?.ok_or_else(|| "missing XML declaration".to_owned())?;
    let encoding = declaration.encoding.unwrap_or(Encoding::Utf8);
    if matches!(
        encoding,
        Encoding::Utf16 | Encoding::Utf16Le | Encoding::Utf16Be
    ) {
        return Err("UTF-16 declaration on 8-bit input".to_owned());
    }
    Ok((encoding, declaration.consumed))
}

fn open_8bit<R: Read>(mut raw: RawPrefix<R>, bom: usize) -> Result<DecodedReader<R>, String> {
    raw.pos += bom;
    let mut offset = 0usize;
    loop {
        raw.fill(offset + 5).map_err(|error| error.to_string())?;
        let Some(byte) = raw.buf.get(raw.pos + offset).copied() else {
            break;
        };
        if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
            offset += 1;
            continue;
        }
        break;
    }
    let at_start = offset == 0;
    let is_decl = raw.buf.get(raw.pos + offset..raw.pos + offset + 5) == Some(b"<?xml");
    if is_decl && !at_start {
        return Err("XML declaration not at start".to_owned());
    }
    let mut encoding = Encoding::Utf8;
    if is_decl {
        loop {
            raw.fill(1).map_err(|error| error.to_string())?;
            let window = raw.buf.get(raw.pos..).unwrap_or(&[]).to_vec();
            if let Some(end) = window.windows(2).position(|window| window == b"?>") {
                let (declared, consumed) = parse_8bit_declaration(&window[..end + 2])?;
                encoding = declared;
                raw.pos += consumed;
                break;
            }
            if raw.eof {
                return Err("unterminated XML declaration".to_owned());
            }
            raw.fill(window.len() + 1)
                .map_err(|error| error.to_string())?;
        }
        let mut check = 0usize;
        loop {
            raw.fill(check + 5).map_err(|error| error.to_string())?;
            let Some(byte) = raw.buf.get(raw.pos + check).copied() else {
                break;
            };
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                check += 1;
                continue;
            }
            if raw.buf.get(raw.pos + check..raw.pos + check + 5) == Some(b"<?xml") {
                return Err("duplicate XML declaration".to_owned());
            }
            break;
        }
    }
    let (inner, pending) = raw.into_parts();
    Ok(DecodedReader::new(inner, pending, encoding, false))
}

pub(crate) fn open<R: Read>(inner: R) -> Result<DecodedReader<R>, String> {
    let mut raw = RawPrefix::new(inner);
    raw.fill(4).map_err(|error| error.to_string())?;
    let first = raw.buf.first().copied();
    let second = raw.buf.get(1).copied();
    match (first, second) {
        (Some(0xFF), Some(0xFE)) => {
            raw.pos = 2;
            open_utf16(raw, false)
        }
        (Some(0xFE), Some(0xFF)) => {
            raw.pos = 2;
            open_utf16(raw, true)
        }
        (Some(0x3C), Some(0x00)) => open_utf16(raw, false),
        (Some(0x00), Some(0x3C)) => open_utf16(raw, true),
        _ => {
            let bom = if raw
                .starts_with(&[0xEF, 0xBB, 0xBF])
                .map_err(|error| error.to_string())?
            {
                3
            } else {
                0
            };
            open_8bit(raw, bom)
        }
    }
}
