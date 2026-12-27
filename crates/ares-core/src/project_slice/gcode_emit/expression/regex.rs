//! Shared Boost.Regex default Perl-flag compilation for placeholder regex
//! operators (`PlaceholderParser.cpp:749-842`) and `regex_replace`.

use std::cell::RefCell;
use std::collections::HashMap;

pub(super) fn compile(pattern: &str) -> Result<regex::bytes::Regex, regex::Error> {
    let sanitized = sanitize(pattern)?;
    regex::bytes::RegexBuilder::new(&sanitized)
        .unicode(false)
        .dot_matches_new_line(true)
        .multi_line(true)
        .build()
}

pub(super) fn compile_full(pattern: &str) -> Result<regex::bytes::Regex, regex::Error> {
    compile(&format!(r"\A(?:{pattern})\z"))
}

pub(super) fn is_full_match(pattern: &str, subject: &[u8]) -> Result<bool, regex::Error> {
    thread_local! {
        static CACHE: RefCell<HashMap<String, regex::bytes::Regex>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(compiled) = cache.get(pattern) {
            return Ok(compiled.is_match(subject));
        }
        let compiled = compile_full(pattern)?;
        let matched = compiled.is_match(subject);
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(pattern.to_owned(), compiled);
        Ok(matched)
    })
}

/// Translate Boost.Regex class/literal brace syntax that the `regex` crate
/// reads differently: unescaped literal `{`/`}` become literals, `[` inside a
/// class becomes a literal, class `&&`/`~~` become literal operators, and
/// Boost's rejected `--` class range fails compilation.
fn sanitize(pattern: &str) -> Result<String, regex::Error> {
    let bytes = pattern.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() + 8);
    let mut index = 0;
    let mut in_class = false;
    let mut class_first = false;
    let mut quantifier_open = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            out.push(byte);
            if let Some(&next) = bytes.get(index + 1) {
                out.push(next);
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        if in_class {
            if class_first && byte == b'^' {
                out.push(byte);
                index += 1;
                continue;
            }
            if class_first && byte == b']' {
                out.push(byte);
                class_first = false;
                index += 1;
                continue;
            }
            if byte == b']' {
                in_class = false;
                out.push(byte);
                index += 1;
                continue;
            }
            if byte == b'[' {
                if let Some(&kind) = bytes.get(index + 1)
                    && matches!(kind, b':' | b'.' | b'=')
                {
                    let start = index;
                    index += 2;
                    while index + 1 < bytes.len() {
                        if bytes[index] == kind && bytes[index + 1] == b']' {
                            index += 2;
                            break;
                        }
                        index += 1;
                    }
                    out.extend_from_slice(&bytes[start..index]);
                    class_first = false;
                    continue;
                }
                out.extend_from_slice(b"\\[");
                class_first = false;
                index += 1;
                continue;
            }
            if byte == b'&' && bytes.get(index + 1) == Some(&b'&') {
                out.extend_from_slice(b"\\&\\&");
                class_first = false;
                index += 2;
                continue;
            }
            if byte == b'~' && bytes.get(index + 1) == Some(&b'~') {
                out.extend_from_slice(b"\\~\\~");
                class_first = false;
                index += 2;
                continue;
            }
            if byte == b'-' && bytes.get(index + 1) == Some(&b'-') {
                return Err(regex::Error::Syntax(
                    "invalid character class range".to_owned(),
                ));
            }
            out.push(byte);
            class_first = false;
            index += 1;
            continue;
        }
        if byte == b'[' {
            in_class = true;
            class_first = true;
            out.push(byte);
            index += 1;
            continue;
        }
        if byte == b'{' {
            if is_quantifier(&bytes[index..]) {
                out.push(byte);
                quantifier_open = true;
            } else {
                out.extend_from_slice(b"\\{");
            }
            index += 1;
            continue;
        }
        if byte == b'}' {
            if quantifier_open {
                out.push(byte);
                quantifier_open = false;
            } else {
                out.extend_from_slice(b"\\}");
            }
            index += 1;
            continue;
        }
        out.push(byte);
        index += 1;
    }
    String::from_utf8(out).map_err(|_| regex::Error::Syntax("invalid UTF-8".to_owned()))
}

fn is_quantifier(rest: &[u8]) -> bool {
    if rest.first() != Some(&b'{') {
        return false;
    }
    let mut index = 1;
    let digits_start = index;
    while rest.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }
    if index == digits_start {
        return false;
    }
    match rest.get(index) {
        Some(b'}') => true,
        Some(b',') => {
            index += 1;
            while rest.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
            rest.get(index) == Some(&b'}')
        }
        _ => false,
    }
}
