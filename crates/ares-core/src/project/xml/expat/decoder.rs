//! Streaming equivalent of `encoding::decode` plus line-ending and illegal-character checks.

use std::io::{self, Read};

use super::super::encoding::Encoding;

mod header;
pub(super) use header::open;

pub(super) struct DecodedReader<R> {
    inner: Option<R>,
    pending: Vec<u8>,
    pending_pos: usize,
    encoding: Encoding,
    big_endian: bool,
    out: Vec<u8>,
    out_pos: usize,
    pending_cr: bool,
    normalized_bytes: usize,
    body_bytes: usize,
    utf8_pending: Vec<u8>,
    utf16_high: Option<u16>,
    utf16_odd: Option<u8>,
    done: bool,
    error: Option<String>,
}

impl<R: Read> DecodedReader<R> {
    fn new(inner: R, pending: Vec<u8>, encoding: Encoding, big_endian: bool) -> Self {
        Self {
            inner: Some(inner),
            pending,
            pending_pos: 0,
            encoding,
            big_endian,
            out: Vec::new(),
            out_pos: 0,
            pending_cr: false,
            normalized_bytes: 0,
            body_bytes: 0,
            utf8_pending: Vec::new(),
            utf16_high: None,
            utf16_odd: None,
            done: false,
            error: None,
        }
    }

    pub(super) fn error(&self) -> Option<String> {
        self.error.clone()
    }

    fn fail(&mut self, error: String) {
        if self.error.is_none() {
            self.error = Some(error);
        }
    }

    fn push_text_chars(&mut self, text: &str) {
        for ch in text.chars() {
            self.push_text_char(ch);
        }
    }

    fn push_text_char(&mut self, ch: char) {
        if self.pending_cr {
            self.pending_cr = false;
            if ch == '\n' {
                return;
            }
        }
        if ch == '\r' {
            self.pending_cr = true;
            self.push_char('\n');
            return;
        }
        self.push_char(ch);
    }

    fn push_char(&mut self, ch: char) {
        let code = u32::from(ch);
        if (code < 0x20 && !matches!(ch, '\t' | '\n' | '\r')) || code == 0xFFFE || code == 0xFFFF {
            self.fail(format!(
                "illegal XML character at byte {}",
                self.normalized_bytes
            ));
            return;
        }
        let mut buf = [0u8; 4];
        let encoded = ch.encode_utf8(&mut buf);
        self.out.extend_from_slice(encoded.as_bytes());
        self.normalized_bytes += encoded.len();
    }

    /// UTF-8/ASCII block fast path: copy bytes that need no normalization or
    /// validation in one slice, and handle only CR, controls and U+FFFE/U+FFFF.
    fn push_utf8(&mut self, bytes: &[u8]) {
        let mut offset = 0usize;
        while offset < bytes.len() {
            if self.pending_cr && bytes[offset] == b'\n' {
                self.pending_cr = false;
                offset += 1;
                continue;
            }
            self.pending_cr = false;
            let rest = &bytes[offset..];
            let cut = rest
                .iter()
                .position(|&byte| {
                    byte == b'\r' || (byte < 0x20 && byte != b'\t' && byte != b'\n') || byte == 0xEF
                })
                .unwrap_or(rest.len());
            if cut > 0 {
                self.out.extend_from_slice(&rest[..cut]);
                self.normalized_bytes += cut;
                offset += cut;
            }
            if offset == bytes.len() {
                break;
            }
            let byte = bytes[offset];
            if byte == b'\r' {
                self.pending_cr = true;
                self.out.push(b'\n');
                self.normalized_bytes += 1;
                offset += 1;
                continue;
            }
            if byte != 0xEF {
                self.fail(format!(
                    "illegal XML character at byte {}",
                    self.normalized_bytes
                ));
                return;
            }
            let ch = std::str::from_utf8(&bytes[offset..])
                .expect("validated UTF-8 block")
                .chars()
                .next()
                .expect("non-empty UTF-8 block");
            let code = u32::from(ch);
            if code == 0xFFFE || code == 0xFFFF {
                self.fail(format!(
                    "illegal XML character at byte {}",
                    self.normalized_bytes
                ));
                return;
            }
            let len = ch.len_utf8();
            self.out.extend_from_slice(&bytes[offset..offset + len]);
            self.normalized_bytes += len;
            offset += len;
        }
    }

    fn fill_output(&mut self) -> io::Result<bool> {
        let mut chunk = [0u8; 8192];
        let n = if self.pending_pos < self.pending.len() {
            let end = (self.pending_pos + 8192).min(self.pending.len());
            let len = end - self.pending_pos;
            chunk[..len].copy_from_slice(&self.pending[self.pending_pos..end]);
            self.pending_pos = end;
            len
        } else {
            match self.inner.as_mut() {
                Some(inner) => inner.read(&mut chunk)?,
                None => 0,
            }
        };
        if n == 0 {
            self.report_truncated();
            return Ok(false);
        }
        self.decode_chunk(&chunk[..n]);
        Ok(true)
    }

    fn report_truncated(&mut self) {
        if !self.utf8_pending.is_empty() {
            self.fail(format!(
                "invalid UTF-8: incomplete utf-8 byte sequence from index {}",
                self.body_bytes
            ));
        } else if self.utf16_high.is_some() {
            self.fail("invalid UTF-16: unpaired surrogate".to_owned());
        } else if self.utf16_odd.is_some() {
            self.fail("odd UTF-16 byte count".to_owned());
        }
    }

    fn decode_chunk(&mut self, bytes: &[u8]) {
        match self.encoding {
            Encoding::Utf8 => self.decode_utf8(bytes),
            Encoding::UsAscii => self.decode_ascii(bytes),
            Encoding::Iso88591 => {
                let text: String = bytes.iter().map(|&byte| char::from(byte)).collect();
                self.push_text_chars(&text);
            }
            Encoding::Utf16 | Encoding::Utf16Le | Encoding::Utf16Be => self.decode_utf16(bytes),
        }
    }

    fn decode_utf8(&mut self, bytes: &[u8]) {
        if self.utf8_pending.is_empty() {
            match std::str::from_utf8(bytes) {
                Ok(_) => {
                    self.body_bytes += bytes.len();
                    self.push_utf8(bytes);
                    return;
                }
                Err(error) => {
                    self.handle_direct_utf8_error(bytes, error);
                    return;
                }
            }
        }
        self.utf8_pending.extend_from_slice(bytes);
        match std::str::from_utf8(&self.utf8_pending) {
            Ok(_) => {
                let len = self.utf8_pending.len();
                self.push_utf8_valid(len);
            }
            Err(error) => self.handle_utf8_error(error),
        }
    }

    fn handle_direct_utf8_error(&mut self, bytes: &[u8], error: std::str::Utf8Error) {
        let valid = error.valid_up_to();
        if let Some(len) = error.error_len() {
            self.fail(format!(
                "invalid UTF-8: invalid utf-8 sequence of {len} bytes from index {}",
                self.body_bytes + valid
            ));
            return;
        }
        self.body_bytes += valid;
        self.push_utf8(&bytes[..valid]);
        self.utf8_pending.extend_from_slice(&bytes[valid..]);
    }

    fn push_utf8_valid(&mut self, len: usize) {
        let remainder = self.utf8_pending.split_off(len);
        let bytes = std::mem::replace(&mut self.utf8_pending, remainder);
        self.body_bytes += len;
        self.push_utf8(&bytes);
    }

    fn handle_utf8_error(&mut self, error: std::str::Utf8Error) {
        if let Some(len) = error.error_len() {
            self.fail(format!(
                "invalid UTF-8: invalid utf-8 sequence of {len} bytes from index {}",
                self.body_bytes + error.valid_up_to()
            ));
            return;
        }
        self.push_utf8_valid(error.valid_up_to());
    }

    fn decode_ascii(&mut self, bytes: &[u8]) {
        if let Some(byte) = bytes.iter().find(|byte| **byte >= 0x80) {
            self.fail(format!("non-ASCII byte 0x{byte:02X}"));
            return;
        }
        self.push_utf8(bytes);
    }

    fn decode_utf16(&mut self, bytes: &[u8]) {
        let mut input = bytes;
        if let Some(byte) = self.utf16_odd.take() {
            let pair = [byte, bytes[0]];
            input = &bytes[1..];
            let unit = if self.big_endian {
                u16::from_be_bytes(pair)
            } else {
                u16::from_le_bytes(pair)
            };
            if !self.push_unit_checked(unit) {
                return;
            }
        }
        while input.len() >= 2 {
            let unit = if self.big_endian {
                u16::from_be_bytes([input[0], input[1]])
            } else {
                u16::from_le_bytes([input[0], input[1]])
            };
            input = &input[2..];
            if !self.push_unit_checked(unit) {
                return;
            }
        }
        if let Some(&byte) = input.first() {
            self.utf16_odd = Some(byte);
        }
    }

    fn push_unit_checked(&mut self, unit: u16) -> bool {
        self.push_unit(unit);
        self.error.is_none()
    }

    fn push_unit(&mut self, unit: u16) {
        if let Some(high) = self.utf16_high.take() {
            self.push_surrogate_pair(high, unit);
            return;
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            self.utf16_high = Some(unit);
            return;
        }
        if let Some(ch) = char::from_u32(u32::from(unit)) {
            self.push_text_char(ch);
        } else {
            self.fail("invalid UTF-16: unpaired surrogate".to_owned());
        }
    }

    fn push_surrogate_pair(&mut self, high: u16, unit: u16) {
        if !(0xDC00..=0xDFFF).contains(&unit) {
            self.fail("invalid UTF-16: unpaired surrogate".to_owned());
            return;
        }
        let scalar = 0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
        if let Some(ch) = char::from_u32(scalar) {
            self.push_text_char(ch);
        }
    }
}

impl<R: Read> Read for DecodedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.out_pos < self.out.len() {
                return Ok(self.copy_output(buf));
            }
            if self.error.is_some() {
                return Err(io::Error::other("xml decode error"));
            }
            if self.done {
                return Ok(0);
            }
            if !self.fill_output()? {
                return self.finish_read();
            }
        }
    }
}

impl<R: Read> DecodedReader<R> {
    fn copy_output(&mut self, buf: &mut [u8]) -> usize {
        let n = (self.out.len() - self.out_pos).min(buf.len());
        buf[..n].copy_from_slice(&self.out[self.out_pos..self.out_pos + n]);
        self.out_pos += n;
        if self.out_pos == self.out.len() {
            self.out.clear();
            self.out_pos = 0;
        }
        n
    }

    fn finish_read(&mut self) -> io::Result<usize> {
        self.done = true;
        if self.error.is_some() {
            return Err(io::Error::other("xml decode error"));
        }
        Ok(0)
    }
}
