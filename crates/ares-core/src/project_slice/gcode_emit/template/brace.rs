//! Closing-brace scanner for `{...}` blocks and `{if}`/`{elsif}` directives
//! (`PlaceholderParser.cpp:2174-2182,2501-2502,2553`). Skips string literals
//! (`"..."`) and regex literals (`/.../`) in regex-accepting positions so `}`
//! inside strings (e.g. `"${1}"`) or regex quantifiers (e.g. `/a{3}/`) does
//! not truncate the enclosing brace block.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Ordinary,
    OneOfSubject,
    OneOfPatterns,
    RegexReplaceSubject,
    RegexReplacePattern,
}

/// Byte index in `input` of the `}` closing a `{...}` expression or directive
/// whose body starts at `start` (just after `{` or a directive keyword).
pub(super) fn find_closing_brace(input: &str, start: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut index = start;
    let mut square_depth: u32 = 0;
    let mut groups: Vec<Group> = Vec::new();
    let mut after_regex_op = false;
    let mut last_ident: Option<&str> = None;

    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte == b'"' {
            index = skip_delimited(input, index, '"');
            after_regex_op = false;
            last_ident = None;
            continue;
        }
        if byte == b'/' && regex_literal_allowed(after_regex_op, groups.last().copied()) {
            index = skip_delimited(input, index, '/');
            after_regex_op = false;
            last_ident = None;
            continue;
        }
        if matches!(byte, b'=' | b'!') && bytes.get(index + 1) == Some(&b'~') {
            index += 2;
            after_regex_op = true;
            last_ident = None;
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let ident_end = scan_ident_end(bytes, index);
            last_ident = Some(&input[index..ident_end]);
            after_regex_op = false;
            index = ident_end;
            continue;
        }
        if byte == b'}' && square_depth == 0 {
            return Some(index);
        }
        update_delimiters(byte, last_ident, &mut square_depth, &mut groups);
        after_regex_op = false;
        last_ident = None;
        index += input[index..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn regex_literal_allowed(after_regex_op: bool, group: Option<Group>) -> bool {
    after_regex_op
        || matches!(
            group,
            Some(Group::OneOfPatterns | Group::RegexReplacePattern)
        )
}

fn update_delimiters(
    byte: u8,
    last_ident: Option<&str>,
    square_depth: &mut u32,
    groups: &mut Vec<Group>,
) {
    match byte {
        b'(' => groups.push(match last_ident {
            Some("one_of") => Group::OneOfSubject,
            Some("regex_replace") => Group::RegexReplaceSubject,
            _ => Group::Ordinary,
        }),
        b')' => {
            groups.pop();
        }
        b'[' => {
            *square_depth += 1;
            groups.push(Group::Ordinary);
        }
        b']' => {
            *square_depth = square_depth.saturating_sub(1);
            groups.pop();
        }
        b',' => advance_group_on_comma(groups.last_mut()),
        _ => {}
    }
}

fn advance_group_on_comma(group: Option<&mut Group>) {
    match group {
        Some(g @ Group::OneOfSubject) => *g = Group::OneOfPatterns,
        Some(g @ Group::RegexReplaceSubject) => *g = Group::RegexReplacePattern,
        Some(g @ Group::RegexReplacePattern) => *g = Group::Ordinary,
        _ => {}
    }
}

fn scan_ident_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start + 1;
    while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
        end += 1;
    }
    end
}

fn skip_delimited(input: &str, open: usize, delimiter: char) -> usize {
    let mut chars = input[open + delimiter.len_utf8()..].char_indices();
    let base = open + delimiter.len_utf8();
    while let Some((offset, ch)) = chars.next() {
        if ch == '\\' {
            chars.next();
            continue;
        }
        if ch == delimiter {
            return base + offset + ch.len_utf8();
        }
    }
    input.len()
}
