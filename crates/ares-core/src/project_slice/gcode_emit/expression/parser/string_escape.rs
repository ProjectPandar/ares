//! String literal unescaping and validation matching `FactorActions::string_`
//! (`PlaceholderParser.cpp:2185-2218`).

use super::super::type_check::Failure;

/// Unescapes a raw double-quoted string body (`\r`, `\n`, `\"`, `\\`) or
/// reports `Invalid escape sequence` at the invalid backslash byte offset.
pub(super) fn unescape(raw: &str, open_quote: usize) -> Result<String, Failure> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.char_indices();
    while let Some((offset, ch)) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let escaped = match chars.next().map(|(_, next)| next) {
            Some('r') => '\r',
            Some('n') => '\n',
            Some('"') => '"',
            Some('\\') => '\\',
            _ => return Err((open_quote + 1 + offset, "Invalid escape sequence")),
        };
        out.push(escaped);
    }
    Ok(out)
}
