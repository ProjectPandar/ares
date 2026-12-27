//! Boost `regex_replace` Perl-default compilation and `format_default`
//! replacement expansion (`PlaceholderParser.cpp:785-802`).

pub(super) fn compile(pattern: &str) -> Result<regex::bytes::Regex, regex::Error> {
    regex::bytes::RegexBuilder::new(pattern)
        .unicode(false)
        .dot_matches_new_line(true)
        .multi_line(true)
        .build()
}

pub(super) fn expand(
    subject: &[u8],
    captures: &regex::bytes::Captures<'_>,
    replacement: &str,
) -> Vec<u8> {
    let bytes = replacement.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'$' => index = expand_dollar(subject, captures, bytes, index + 1, &mut out),
            b'\\' => index = expand_backslash(captures, bytes, index + 1, &mut out),
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    out
}

fn push_group(captures: &regex::bytes::Captures<'_>, group: usize, out: &mut Vec<u8>) {
    if let Some(matched) = captures.get(group) {
        out.extend_from_slice(matched.as_bytes());
    }
}

fn expand_dollar(
    subject: &[u8],
    captures: &regex::bytes::Captures<'_>,
    replacement: &[u8],
    start: usize,
    out: &mut Vec<u8>,
) -> usize {
    let Some(&next) = replacement.get(start) else {
        out.push(b'$');
        return start;
    };
    match next {
        b'$' => {
            out.push(b'$');
            start + 1
        }
        b'&' => {
            push_group(captures, 0, out);
            start + 1
        }
        b'`' => {
            if let Some(matched) = captures.get(0) {
                out.extend_from_slice(&subject[..matched.start()]);
            }
            start + 1
        }
        b'\'' => {
            if let Some(matched) = captures.get(0) {
                out.extend_from_slice(&subject[matched.end()..]);
            }
            start + 1
        }
        b'+' => {
            if captures.len() > 1 {
                push_group(captures, captures.len() - 1, out);
            }
            start + 1
        }
        b'{' => {
            let mut end = start + 1;
            while replacement.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if end > start + 1 && replacement.get(end) == Some(&b'}') {
                if let Some(group) = parse_digits(&replacement[start + 1..end]) {
                    push_group(captures, group, out);
                }
                end + 1
            } else {
                out.push(b'$');
                start
            }
        }
        b'0'..=b'9' => {
            let mut end = start + 1;
            while replacement.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if let Some(group) = parse_digits(&replacement[start..end]) {
                push_group(captures, group, out);
            }
            end
        }
        _ => {
            out.push(b'$');
            start
        }
    }
}

fn parse_digits(digits: &[u8]) -> Option<usize> {
    std::str::from_utf8(digits).ok()?.parse::<usize>().ok()
}

fn expand_backslash(
    captures: &regex::bytes::Captures<'_>,
    replacement: &[u8],
    start: usize,
    out: &mut Vec<u8>,
) -> usize {
    let Some(&next) = replacement.get(start) else {
        out.push(b'\\');
        return start;
    };
    match next {
        b'0'..=b'9' => {
            push_group(captures, usize::from(next - b'0'), out);
            start + 1
        }
        b'a' => {
            out.push(0x07);
            start + 1
        }
        b'e' => {
            out.push(0x1b);
            start + 1
        }
        b'f' => {
            out.push(0x0c);
            start + 1
        }
        b'n' => {
            out.push(b'\n');
            start + 1
        }
        b'r' => {
            out.push(b'\r');
            start + 1
        }
        b't' => {
            out.push(b'\t');
            start + 1
        }
        b'v' => {
            out.push(0x0b);
            start + 1
        }
        b'\\' => {
            out.push(b'\\');
            start + 1
        }
        _ => {
            let len = std::str::from_utf8(&replacement[start..])
                .ok()
                .and_then(|rest| rest.chars().next())
                .map_or(1, char::len_utf8);
            out.extend_from_slice(&replacement[start..start + len]);
            start + len
        }
    }
}
