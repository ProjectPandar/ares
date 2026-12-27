//! Port of `nlohmann::detail::lexer` scan rules (json.hpp 3.10.4).

use super::{Token, control_character_message};

pub(crate) struct Lexer<'a> {
    input: &'a [u8],
    index: usize,
    current: i32,
    next_unget: bool,
    chars_read_total: usize,
    lines_read: usize,
    chars_read_current_line: usize,
    token_string: Vec<u8>,
    token_buffer: Vec<u8>,
    error_message: &'static str,
    number_unsigned: u64,
    number_integer: i64,
    number_float: f64,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            index: 0,
            current: 0,
            next_unget: false,
            chars_read_total: 0,
            lines_read: 0,
            chars_read_current_line: 0,
            token_string: Vec::new(),
            token_buffer: Vec::new(),
            error_message: "",
            number_unsigned: 0,
            number_integer: 0,
            number_float: 0.0,
        }
    }
    pub(crate) fn position(&self) -> (usize, usize) {
        (self.lines_read + 1, self.chars_read_current_line)
    }

    pub(crate) fn error_message(&self) -> &'static str {
        self.error_message
    }

    pub(crate) fn token_string(&self) -> String {
        let mut bytes = Vec::with_capacity(self.token_string.len());
        for &byte in &self.token_string {
            if byte <= 0x1F {
                bytes.extend_from_slice(format!("<U+{byte:04X}>").as_bytes());
            } else {
                bytes.push(byte);
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub(crate) fn take_string(&mut self) -> String {
        String::from_utf8(std::mem::take(&mut self.token_buffer)).unwrap_or_default()
    }

    pub(crate) fn number_unsigned(&self) -> u64 {
        self.number_unsigned
    }

    pub(crate) fn number_integer(&self) -> i64 {
        self.number_integer
    }

    pub(crate) fn number_float(&self) -> f64 {
        self.number_float
    }
    fn reset(&mut self) {
        self.token_buffer.clear();
        self.token_string.clear();
        if self.current != -1 {
            self.token_string.push(self.current as u8);
        }
    }

    fn add(&mut self, byte: i32) {
        self.token_buffer.push(byte as u8);
    }
    fn get(&mut self) -> i32 {
        self.chars_read_total += 1;
        self.chars_read_current_line += 1;
        if self.next_unget {
            self.next_unget = false;
        } else {
            self.current = if self.index < self.input.len() {
                let byte = self.input[self.index];
                self.index += 1;
                i32::from(byte)
            } else {
                -1
            };
        }
        if self.current != -1 {
            self.token_string.push(self.current as u8);
        }
        if self.current == i32::from(b'\n') {
            self.lines_read += 1;
            self.chars_read_current_line = 0;
        }
        self.current
    }
    fn unget(&mut self) {
        self.next_unget = true;
        self.chars_read_total -= 1;
        if self.chars_read_current_line == 0 {
            if self.lines_read > 0 {
                self.lines_read -= 1;
            }
        } else {
            self.chars_read_current_line -= 1;
        }
        if self.current != -1 {
            self.token_string.pop();
        }
    }
    fn skip_bom(&mut self) -> bool {
        if self.get() == 0xEF {
            self.get() == 0xBB && self.get() == 0xBF
        } else {
            self.unget();
            true
        }
    }
    fn skip_whitespace(&mut self) {
        loop {
            self.get();
            if !matches!(self.current, 0x20 | 0x09 | 0x0A | 0x0D) {
                break;
            }
        }
    }
    pub(crate) fn scan(&mut self) -> Token {
        if self.chars_read_total == 0 && !self.skip_bom() {
            self.error_message = "invalid BOM; must be 0xEF 0xBB 0xBF if given";
            return Token::ParseError;
        }
        self.skip_whitespace();
        match self.current {
            0x5B => Token::BeginArray,
            0x5D => Token::EndArray,
            0x7B => Token::BeginObject,
            0x7D => Token::EndObject,
            0x3A => Token::NameSeparator,
            0x2C => Token::ValueSeparator,
            0x74 => self.scan_literal(b"true", Token::LiteralTrue),
            0x66 => self.scan_literal(b"false", Token::LiteralFalse),
            0x6E => self.scan_literal(b"null", Token::LiteralNull),
            0x22 => self.scan_string(),
            0x2D | 0x30..=0x39 => self.scan_number(),
            0 | -1 => Token::EndOfInput,
            _ => {
                self.error_message = "invalid literal";
                Token::ParseError
            }
        }
    }
    fn scan_literal(&mut self, expected: &[u8], token: Token) -> Token {
        for &byte in &expected[1..] {
            if self.get() != i32::from(byte) {
                self.error_message = "invalid literal";
                return Token::ParseError;
            }
        }
        token
    }
    fn get_codepoint(&mut self) -> i32 {
        let mut codepoint = 0i32;
        for factor in [12u32, 8, 4, 0] {
            self.get();
            let digit = match self.current {
                c @ 0x30..=0x39 => c - 0x30,
                c @ 0x41..=0x46 => c - 0x37,
                c @ 0x61..=0x66 => c - 0x57,
                _ => return -1,
            };
            codepoint += digit << factor;
        }
        codepoint
    }
    fn scan_string(&mut self) -> Token {
        self.reset();
        loop {
            match self.get() {
                -1 => {
                    self.error_message = "invalid string: missing closing quote";
                    return Token::ParseError;
                }
                0x22 => return Token::ValueString,
                0x5C => match self.get() {
                    0x22 => self.add(0x22),
                    0x5C => self.add(0x5C),
                    0x2F => self.add(0x2F),
                    0x62 => self.add(0x08),
                    0x66 => self.add(0x0C),
                    0x6E => self.add(0x0A),
                    0x72 => self.add(0x0D),
                    0x74 => self.add(0x09),
                    0x75 => {
                        let first = self.get_codepoint();
                        if first == -1 {
                            self.error_message =
                                "invalid string: '\\u' must be followed by 4 hex digits";
                            return Token::ParseError;
                        }
                        let codepoint = if (0xD800..=0xDBFF).contains(&first) {
                            if self.get() != 0x5C || self.get() != 0x75 {
                                self.error_message = "invalid string: surrogate U+D800..U+DBFF must be followed by U+DC00..U+DFFF";
                                return Token::ParseError;
                            }
                            let second = self.get_codepoint();
                            if second == -1 {
                                self.error_message =
                                    "invalid string: '\\u' must be followed by 4 hex digits";
                                return Token::ParseError;
                            }
                            if !(0xDC00..=0xDFFF).contains(&second) {
                                self.error_message = "invalid string: surrogate U+D800..U+DBFF must be followed by U+DC00..U+DFFF";
                                return Token::ParseError;
                            }
                            ((first << 10) + second - 0x35FDC00) as u32
                        } else if (0xDC00..=0xDFFF).contains(&first) {
                            self.error_message = "invalid string: surrogate U+DC00..U+DFFF must follow U+D800..U+DBFF";
                            return Token::ParseError;
                        } else {
                            first as u32
                        };
                        self.push_utf8(codepoint);
                    }
                    _ => {
                        self.error_message = "invalid string: forbidden character after backslash";
                        return Token::ParseError;
                    }
                },
                byte @ 0x00..=0x1F => {
                    self.error_message = control_character_message(byte);
                    return Token::ParseError;
                }
                byte @ 0x20..=0x7F => self.add(byte),
                byte => {
                    if !self.scan_utf8(byte) {
                        return Token::ParseError;
                    }
                }
            }
        }
    }
    fn push_utf8(&mut self, codepoint: u32) {
        if codepoint < 0x80 {
            self.add(codepoint as i32);
        } else if codepoint <= 0x7FF {
            self.add((0xC0 | (codepoint >> 6)) as i32);
            self.add((0x80 | (codepoint & 0x3F)) as i32);
        } else if codepoint <= 0xFFFF {
            self.add((0xE0 | (codepoint >> 12)) as i32);
            self.add((0x80 | ((codepoint >> 6) & 0x3F)) as i32);
            self.add((0x80 | (codepoint & 0x3F)) as i32);
        } else {
            self.add((0xF0 | (codepoint >> 18)) as i32);
            self.add((0x80 | ((codepoint >> 12) & 0x3F)) as i32);
            self.add((0x80 | ((codepoint >> 6) & 0x3F)) as i32);
            self.add((0x80 | (codepoint & 0x3F)) as i32);
        }
    }
    fn next_byte_in_range(&mut self, ranges: &[(i32, i32)]) -> bool {
        self.add(self.current);
        for &(low, high) in ranges {
            self.get();
            if self.current < low || self.current > high {
                self.error_message = "invalid string: ill-formed UTF-8 byte";
                return false;
            }
            self.add(self.current);
        }
        true
    }
    fn scan_utf8(&mut self, byte: i32) -> bool {
        let ranges: &[(i32, i32)] = match byte {
            0xC2..=0xDF => &[(0x80, 0xBF)],
            0xE0 => &[(0xA0, 0xBF), (0x80, 0xBF)],
            0xE1..=0xEC | 0xEE..=0xEF => &[(0x80, 0xBF), (0x80, 0xBF)],
            0xED => &[(0x80, 0x9F), (0x80, 0xBF)],
            0xF0 => &[(0x90, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
            0xF1..=0xF3 => &[(0x80, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
            0xF4 => &[(0x80, 0x8F), (0x80, 0xBF), (0x80, 0xBF)],
            _ => {
                self.error_message = "invalid string: ill-formed UTF-8 byte";
                return false;
            }
        };
        self.next_byte_in_range(ranges)
    }
    fn scan_number(&mut self) -> Token {
        self.reset();
        match self.current {
            0x2D => {
                self.add(self.current);
                self.get();
                match self.current {
                    0x30 => {
                        self.add(self.current);
                        self.get();
                    }
                    0x31..=0x39 => {
                        self.add(self.current);
                        self.get();
                        while is_digit(self.current) {
                            self.add(self.current);
                            self.get();
                        }
                    }
                    _ => {
                        self.error_message = "invalid number; expected digit after '-'";
                        return Token::ParseError;
                    }
                }
            }
            0x30 => {
                self.add(self.current);
                self.get();
            }
            0x31..=0x39 => {
                self.add(self.current);
                self.get();
                while is_digit(self.current) {
                    self.add(self.current);
                    self.get();
                }
            }
            _ => unreachable!(),
        }
        if self.current == 0x2E {
            self.add(0x2E);
            self.get();
            if !is_digit(self.current) {
                self.error_message = "invalid number; expected digit after '.'";
                return Token::ParseError;
            }
            while is_digit(self.current) {
                self.add(self.current);
                self.get();
            }
        }
        if matches!(self.current, 0x65 | 0x45) {
            self.add(self.current);
            self.get();
            let mut signed = false;
            if matches!(self.current, 0x2B | 0x2D) {
                signed = true;
                self.add(self.current);
                self.get();
            }
            if !is_digit(self.current) {
                self.error_message = if signed {
                    "invalid number; expected digit after exponent sign"
                } else {
                    "invalid number; expected '+', '-', or digit after exponent"
                };
                return Token::ParseError;
            }
            while is_digit(self.current) {
                self.add(self.current);
                self.get();
            }
        }
        self.unget();
        let text = String::from_utf8_lossy(&self.token_buffer).into_owned();
        if text.starts_with('-') {
            if let Ok(value) = text.parse::<i64>() {
                self.number_integer = value;
                return Token::ValueInteger;
            }
        } else if let Ok(value) = text.parse::<u64>() {
            self.number_unsigned = value;
            return Token::ValueUnsigned;
        }
        self.number_float = text.parse::<f64>().unwrap_or(f64::INFINITY);
        Token::ValueFloat
    }
}

fn is_digit(value: i32) -> bool {
    matches!(value, 0x30..=0x39)
}
