use super::repair::{Facet, ReadStats};
use super::{has_nan_vertex, zero_facet};
use crate::{Point3, SliceError};

const ASCII_LINES_PER_FACET: usize = 7;
const LINE_CHUNK: usize = 99;
const END_LINE_MAX: usize = 2046;
const NORMAL_TOKEN_MAX: usize = 31;

// admesh/stlinit.cpp:129-155: ASCII facet count from fgets(…,100) chunks.
fn facet_count(input: &[u8]) -> usize {
    let mut pos = 0;
    let mut num_lines = 1usize;
    while pos < input.len() {
        let start = pos;
        let end = (start + LINE_CHUNK).min(input.len());
        while pos < end {
            let byte = input[pos];
            pos += 1;
            if byte == b'\n' {
                break;
            }
        }
        let chunk = &input[start..pos];
        let text_len = chunk
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(chunk.len());
        if text_len <= 4 {
            continue;
        }
        let head = &chunk[..text_len];
        if head.starts_with(b"solid") || head.starts_with(b"endsolid") {
            continue;
        }
        num_lines += 1;
    }
    num_lines / ASCII_LINES_PER_FACET
}

// admesh/stlinit.cpp:241-280 per-facet byte cursor replacing parse_ascii.
pub(super) fn parse(input: &[u8]) -> Result<(Vec<Facet>, ReadStats), SliceError> {
    let count = facet_count(input);
    if count == 0 {
        return Err(malformed());
    }
    let mut cursor = Cursor {
        bytes: input,
        pos: 0,
    };
    let mut facets = Vec::with_capacity(count);
    let mut stats = ReadStats::new();
    for _ in 0..count {
        cursor.skip_keyword_line(b"endsolid");
        cursor.skip_keyword_line(b"solid");
        cursor.skip_space();
        if !cursor.literal(b"facet") {
            return Err(malformed());
        }
        cursor.skip_space();
        if !cursor.literal(b"normal") {
            return Err(malformed());
        }
        let tokens = [
            cursor.token(NORMAL_TOKEN_MAX).ok_or_else(malformed)?,
            cursor.token(NORMAL_TOKEN_MAX).ok_or_else(malformed)?,
            cursor.token(NORMAL_TOKEN_MAX).ok_or_else(malformed)?,
        ];
        let normal = if tokens.iter().all(|token| float_prefix(token).is_some()) {
            std::array::from_fn(|axis| float_prefix(tokens[axis]).unwrap().0)
        } else {
            [0.0; 3]
        };
        cursor.skip_space();
        if !cursor.literal(b"outer") {
            return Err(malformed());
        }
        cursor.skip_space();
        if !cursor.literal(b"loop") {
            return Err(malformed());
        }
        let mut vertices = [Point3::new(0.0, 0.0, 0.0); 3];
        for vertex in &mut vertices {
            cursor.skip_space();
            if !cursor.literal(b"vertex") {
                return Err(malformed());
            }
            let x = cursor.float().ok_or_else(malformed)?;
            let y = cursor.float().ok_or_else(malformed)?;
            let z = cursor.float().ok_or_else(malformed)?;
            *vertex = Point3::new(x, y, z);
        }
        cursor.skip_space();
        let endloop = cursor.line(END_LINE_MAX).ok_or_else(malformed)?;
        if !marker_line(&endloop, b"endloop") {
            return Err(malformed());
        }
        cursor.skip_space();
        let endfacet = cursor.line(END_LINE_MAX).ok_or_else(malformed)?;
        if !marker_line(&endfacet, b"endfacet") {
            return Err(malformed());
        }
        if has_nan_vertex(&vertices) {
            facets.push(zero_facet());
        } else {
            let facet = Facet { normal, vertices };
            stats.record(&facet);
            facets.push(facet);
        }
    }
    Ok((facets, stats.finish()))
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(is_space) {
            self.pos += 1;
        }
    }

    fn literal(&mut self, expected: &[u8]) -> bool {
        for &byte in expected {
            if self.peek() != Some(byte) {
                return false;
            }
            self.pos += 1;
        }
        true
    }

    fn skip_keyword_line(&mut self, keyword: &[u8]) {
        self.skip_space();
        if !self.literal(keyword) {
            return;
        }
        while self.peek().is_some_and(|byte| byte != b'\n') {
            self.pos += 1;
        }
        self.skip_space();
    }

    fn token(&mut self, max: usize) -> Option<&'a [u8]> {
        self.skip_space();
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if is_space(byte) || self.pos - start == max {
                break;
            }
            self.pos += 1;
        }
        (self.pos > start).then_some(&self.bytes[start..self.pos])
    }

    fn float(&mut self) -> Option<f32> {
        self.skip_space();
        let (value, consumed) = float_prefix(&self.bytes[self.pos..])?;
        self.pos += consumed;
        Some(value)
    }

    fn line(&mut self, max: usize) -> Option<Vec<u8>> {
        if self.pos >= self.bytes.len() {
            return None;
        }
        let mut line = Vec::new();
        while line.len() < max {
            let byte = self.peek()?;
            self.pos += 1;
            line.push(byte);
            if byte == b'\n' {
                break;
            }
        }
        Some(line)
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

fn marker_line(line: &[u8], marker: &[u8]) -> bool {
    line.starts_with(marker)
        && line
            .get(marker.len())
            .is_some_and(|byte| matches!(byte, b'\r' | b'\n' | b' ' | b'\t'))
}

// C scanf %f uses strtof's longest prefix grammar.
fn float_prefix(bytes: &[u8]) -> Option<(f32, usize)> {
    let negative = match bytes.first() {
        Some(b'+') => false,
        Some(b'-') => true,
        _ => false,
    };
    let prefix = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let rest = &bytes[prefix..];
    if starts_with_ignore_case(rest, b"infinity") {
        let value = if negative {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        return Some((value, prefix + 8));
    }
    if starts_with_ignore_case(rest, b"inf") {
        let value = if negative {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        return Some((value, prefix + 3));
    }
    if starts_with_ignore_case(rest, b"nan") {
        let mut consumed = 3;
        if rest.get(3) == Some(&b'(') {
            let body = &rest[4..];
            let close = body.iter().position(|&byte| byte == b')');
            let invalid = body
                .iter()
                .position(|&byte| !(byte.is_ascii_alphanumeric() || byte == b'_'));
            if let Some(close) = close
                && invalid.is_none_or(|invalid| close < invalid)
            {
                consumed = 4 + close + 1;
            }
        }
        let value = if negative { -f32::NAN } else { f32::NAN };
        return Some((value, prefix + consumed));
    }
    if rest.starts_with(b"0x") || rest.starts_with(b"0X") {
        return hex_float(rest, negative, prefix);
    }
    let start = 0;
    let mut pos = prefix;
    let digits_start = pos;
    while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
        pos += 1;
    }
    let mut has_digits = pos > digits_start;
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        let fraction_start = pos;
        while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1;
        }
        has_digits |= pos > fraction_start;
    }
    if !has_digits {
        return None;
    }
    if matches!(bytes.get(pos), Some(b'e' | b'E')) {
        let mut exponent = pos + 1;
        if matches!(bytes.get(exponent), Some(b'+' | b'-')) {
            exponent += 1;
        }
        let exponent_digits = exponent;
        while bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
            exponent += 1;
        }
        if exponent > exponent_digits {
            pos = exponent;
        }
    }
    let text = std::str::from_utf8(&bytes[start..pos]).ok()?;
    Some((text.parse::<f32>().ok()?, pos))
}

fn hex_float(rest: &[u8], negative: bool, prefix: usize) -> Option<(f32, usize)> {
    let mut pos = 2;
    let mut mantissa = 0.0_f64;
    let mut digits = 0usize;
    while rest.get(pos).is_some_and(|byte| byte.is_ascii_hexdigit()) {
        mantissa = mantissa * 16.0 + f64::from(hex_digit(rest[pos]));
        pos += 1;
        digits += 1;
    }
    if rest.get(pos) == Some(&b'.') {
        pos += 1;
        let mut scale = 1.0 / 16.0;
        while rest.get(pos).is_some_and(|byte| byte.is_ascii_hexdigit()) {
            mantissa += f64::from(hex_digit(rest[pos])) * scale;
            scale /= 16.0;
            pos += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let mut exponent = 0_i32;
    if matches!(rest.get(pos), Some(b'p' | b'P')) {
        let mut scan = pos + 1;
        let mut negative_exp = false;
        if matches!(rest.get(scan), Some(b'+' | b'-')) {
            negative_exp = rest.get(scan) == Some(&b'-');
            scan += 1;
        }
        let digits_start = scan;
        while rest.get(scan).is_some_and(u8::is_ascii_digit) {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i32::from(rest[scan] - b'0'));
            scan += 1;
        }
        if scan > digits_start {
            pos = scan;
            if negative_exp {
                exponent = -exponent;
            }
        }
    }
    let value = mantissa * 2_f64.powi(exponent);
    let value = if negative { -value } else { value } as f32;
    Some((value, prefix + pos))
}

fn starts_with_ignore_case(bytes: &[u8], expected: &[u8]) -> bool {
    bytes.len() >= expected.len()
        && bytes[..expected.len()]
            .iter()
            .zip(expected)
            .all(|(&a, &b)| a.eq_ignore_ascii_case(&b))
}

fn hex_digit(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => 0,
    }
}

fn malformed() -> SliceError {
    SliceError::InvalidInput("malformed STL input".to_owned())
}
