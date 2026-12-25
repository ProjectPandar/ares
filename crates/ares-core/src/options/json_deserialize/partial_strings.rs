//! Partial `ConfigOptionStrings` decode before `load_from_json` throws.

/// `Config.cpp:173-248` `unescape_strings_cstyle`: `ConfigOptionStrings::deserialize`
/// clears the vector, fills the entries decoded before the first invalid
/// separator, then returns false and `load_from_json` aborts on the throw.
pub(super) fn partial_unescape_strings(wire: &str) -> Vec<String> {
    let bytes = wire.as_bytes();
    let mut index = 0;
    let mut out = Vec::new();
    loop {
        index = skip_spaces(bytes, index);
        if index >= bytes.len() {
            return out;
        }
        let mut buf = Vec::new();
        if bytes[index] == b'"' {
            if !push_quoted(bytes, &mut index, &mut buf) {
                return out;
            }
        } else {
            while index < bytes.len() && bytes[index] != b';' {
                buf.push(bytes[index]);
                index += 1;
            }
        }
        out.push(String::from_utf8_lossy(&buf).into_owned());
        if index >= bytes.len() {
            return out;
        }
        index = skip_spaces(bytes, index);
        if index >= bytes.len() {
            return out;
        }
        if bytes[index] != b';' {
            return out;
        }
        index += 1;
        if index >= bytes.len() {
            out.push(String::new());
            return out;
        }
    }
}

fn skip_spaces(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t') {
        index += 1;
    }
    index
}

fn push_quoted(bytes: &[u8], index: &mut usize, buf: &mut Vec<u8>) -> bool {
    *index += 1;
    while *index < bytes.len() {
        let byte = bytes[*index];
        if byte == b'"' {
            break;
        }
        let decoded = if byte == b'\\' {
            *index += 1;
            if *index >= bytes.len() {
                return false;
            }
            match bytes[*index] {
                b'r' => b'\r',
                b'n' => b'\n',
                other => other,
            }
        } else {
            byte
        };
        buf.push(decoded);
        *index += 1;
    }
    if *index >= bytes.len() {
        return false;
    }
    *index += 1;
    true
}
