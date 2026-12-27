//! Byte-oriented port of Boost.Regex `basic_regex_formatter` (`format_default`
//! is `format_perl` = 0, so only `$` and `\` are special;
//! `boost/regex/v5/regex_format.hpp:202-598,742-779`).

use regex::bytes::Captures;

mod support;

use support::{OutputState, Writer, toi};

pub(super) fn format(subject: &[u8], captures: &Captures<'_>, replacement: &[u8]) -> Vec<u8> {
    let mut formatter = Formatter {
        subject,
        captures,
        replacement,
        position: 0,
        writer: Writer::new(replacement.len()),
    };
    formatter.run();
    formatter.writer.out
}

struct Formatter<'a, 'h> {
    subject: &'a [u8],
    captures: &'a Captures<'h>,
    replacement: &'a [u8],
    position: usize,
    writer: Writer,
}

impl Formatter<'_, '_> {
    fn run(&mut self) {
        while self.position < self.replacement.len() {
            match self.replacement[self.position] {
                b'\\' => self.format_escape(),
                b'$' => self.format_perl(),
                byte => {
                    self.writer.put_byte(byte);
                    self.position += 1;
                }
            }
        }
    }

    fn push_group(&mut self, group: i32) {
        if group < 0 {
            return;
        }
        if let Some(matched) = self.captures.get(group as usize) {
            self.writer.put_bytes(matched.as_bytes());
        }
    }

    fn push_prefix(&mut self) {
        if let Some(matched) = self.captures.get(0) {
            let end = matched.start();
            self.writer.put_bytes(&self.subject[..end]);
        }
    }

    fn push_suffix(&mut self) {
        if let Some(matched) = self.captures.get(0) {
            let start = matched.end();
            self.writer.put_bytes(&self.subject[start..]);
        }
    }

    fn push_named(&mut self, name: &[u8]) {
        if name.is_empty() {
            return;
        }
        if let Ok(name) = std::str::from_utf8(name)
            && let Some(matched) = self.captures.name(name)
        {
            self.writer.put_bytes(matched.as_bytes());
        }
    }

    fn push_last_group(&mut self) {
        let index = self.captures.len().saturating_sub(1).max(1);
        self.push_group(index as i32);
    }

    fn push_last_closed_paren(&mut self) {
        let mut best: Option<(usize, usize, usize)> = None;
        for index in 1..self.captures.len() {
            let Some(matched) = self.captures.get(index) else {
                continue;
            };
            let candidate = (matched.end(), matched.start(), index);
            let replace = match best {
                None => true,
                Some((end, start, _)) => {
                    candidate.0 > end || (candidate.0 == end && candidate.1 < start)
                }
            };
            if replace {
                best = Some(candidate);
            }
        }
        if let Some((_, _, index)) = best {
            self.push_group(index as i32);
        }
    }

    fn format_perl(&mut self) {
        let replacement = self.replacement;
        let end = replacement.len();
        self.position += 1;
        if self.position == end {
            self.position -= 1;
            self.writer.put_byte(b'$');
            self.position += 1;
            return;
        }
        let save_position = self.position;
        match replacement[self.position] {
            b'&' => {
                self.position += 1;
                self.push_group(0);
            }
            b'`' => {
                self.position += 1;
                self.push_prefix();
            }
            b'\'' => {
                self.position += 1;
                self.push_suffix();
            }
            b'$' => {
                self.writer.put_byte(b'$');
                self.position += 1;
            }
            b'+' => {
                self.format_plus();
            }
            _ => {
                let have_brace = replacement[self.position] == b'{';
                if have_brace {
                    self.position += 1;
                }
                let value = toi(replacement, &mut self.position, end, 10);
                let brace_missing =
                    have_brace && (self.position == end || replacement[self.position] != b'}');
                if value < 0 || brace_missing {
                    if !self.handle_perl_verb(have_brace) {
                        self.position = save_position - 1;
                        self.writer.put_byte(b'$');
                        self.position += 1;
                    }
                } else {
                    self.push_group(value);
                    if have_brace {
                        self.position += 1;
                    }
                }
            }
        }
    }

    fn format_plus(&mut self) {
        let replacement = self.replacement;
        let end = replacement.len();
        self.position += 1;
        if self.position != end && replacement[self.position] == b'{' {
            self.position += 1;
            let base = self.position;
            while self.position != end && replacement[self.position] != b'}' {
                self.position += 1;
            }
            if self.position != end {
                let name = &replacement[base..self.position];
                self.push_named(name);
                self.position += 1;
                return;
            }
            self.position = base - 1;
        }
        self.push_last_group();
    }

    fn handle_perl_verb(&mut self, have_brace: bool) -> bool {
        let replacement = self.replacement;
        let end = replacement.len();
        let mut position = self.position;
        if position == end {
            return false;
        }
        if have_brace && replacement[position] == b'^' {
            position += 1;
        }
        let verbs: [(&[u8], Verb); 6] = [
            (b"MATCH", Verb::Match),
            (b"PREMATCH", Verb::Prematch),
            (b"POSTMATCH", Verb::Postmatch),
            (b"LAST_PAREN_MATCH", Verb::LastParenMatch),
            (b"LAST_SUBMATCH_RESULT", Verb::LastSubmatchResult),
            (b"^N", Verb::LastSubmatchResult),
        ];
        for (needle, verb) in verbs {
            let Some(after) = position.checked_add(needle.len()) else {
                continue;
            };
            if after > end || &replacement[position..after] != needle {
                continue;
            }
            let mut next = after;
            if have_brace {
                if replacement.get(next) != Some(&b'}') {
                    continue;
                }
                next += 1;
            }
            self.position = next;
            match verb {
                Verb::Match => self.push_group(0),
                Verb::Prematch => self.push_prefix(),
                Verb::Postmatch => self.push_suffix(),
                Verb::LastParenMatch => self.push_last_group(),
                Verb::LastSubmatchResult => self.push_last_closed_paren(),
            }
            return true;
        }
        false
    }

    fn format_escape(&mut self) {
        let replacement = self.replacement;
        let end = replacement.len();
        self.position += 1;
        if self.position == end {
            self.writer.put_byte(b'\\');
            return;
        }
        match replacement[self.position] {
            b'a' => self.emit_byte(0x07),
            b'f' => self.emit_byte(0x0c),
            b'n' => self.emit_byte(b'\n'),
            b'r' => self.emit_byte(b'\r'),
            b't' => self.emit_byte(b'\t'),
            b'v' => self.emit_byte(0x0b),
            b'e' => self.emit_byte(27),
            b'x' => self.format_hex_escape(),
            b'c' => self.format_control_escape(),
            _ => self.format_default_escape(),
        }
    }

    fn emit_byte(&mut self, byte: u8) {
        self.writer.put_byte(byte);
        self.position += 1;
    }

    fn format_hex_escape(&mut self) {
        let replacement = self.replacement;
        let end = replacement.len();
        self.position += 1;
        if self.position == end {
            self.writer.put_byte(b'x');
            return;
        }
        if replacement[self.position] == b'{' {
            self.position += 1;
            let value = toi(replacement, &mut self.position, end, 16);
            if value < 0 {
                self.writer.put_byte(b'x');
                self.writer.put_byte(b'{');
                return;
            }
            if self.position == end || replacement[self.position] != b'}' {
                self.rescan_hex_literal();
                return;
            }
            self.position += 1;
            self.writer.put_byte(value as u8);
            return;
        }
        let limit = end.min(self.position + 2);
        let value = toi(replacement, &mut self.position, limit, 16);
        if value < 0 {
            self.position -= 1;
            self.writer.put_byte(b'x');
            self.position += 1;
            return;
        }
        self.writer.put_byte(value as u8);
    }

    fn rescan_hex_literal(&mut self) {
        let replacement = self.replacement;
        let mut index = self.position.saturating_sub(1);
        while index > 0 && replacement[index] != b'\\' {
            index -= 1;
        }
        self.position = index + 1;
        let byte = replacement[self.position];
        self.writer.put_byte(byte);
        self.position += 1;
    }

    fn format_control_escape(&mut self) {
        let replacement = self.replacement;
        let end = replacement.len();
        self.position += 1;
        if self.position == end {
            self.position -= 1;
            self.writer.put_byte(b'c');
            self.position += 1;
            return;
        }
        let byte = replacement[self.position];
        self.position += 1;
        self.writer.put_byte(byte % 32);
    }

    fn format_default_escape(&mut self) {
        let replacement = self.replacement;
        let end = replacement.len();
        let byte = replacement[self.position];
        match byte {
            b'l' | b'L' | b'u' | b'U' | b'E' => {
                self.position += 1;
                match byte {
                    b'l' => {
                        self.writer.restore_state = self.writer.state;
                        self.writer.state = OutputState::NextLower;
                    }
                    b'L' => self.writer.state = OutputState::Lower,
                    b'u' => {
                        self.writer.restore_state = self.writer.state;
                        self.writer.state = OutputState::NextUpper;
                    }
                    b'U' => self.writer.state = OutputState::Upper,
                    _ => self.writer.state = OutputState::Copy,
                }
            }
            _ => {
                let limit = end.min(self.position + 1);
                let value = toi(replacement, &mut self.position, limit, 10);
                if value > 0 {
                    self.push_group(value);
                } else if value == 0 {
                    self.position -= 1;
                    let limit = end.min(self.position + 4);
                    let octal = toi(replacement, &mut self.position, limit, 8);
                    self.writer.put_byte(octal as u8);
                } else {
                    self.writer.put_byte(byte);
                    self.position += 1;
                }
            }
        }
    }
}

enum Verb {
    Match,
    Prematch,
    Postmatch,
    LastParenMatch,
    LastSubmatchResult,
}
