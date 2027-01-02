//! Fast byte-level splitter for canonical `{"vendors": [{...}, ...], "imports": [...]}`
//! catalog envelopes so multi-megabyte vendor objects can be deserialized in parallel.

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

fn skip_string(bytes: &[u8], mut i: usize) -> Option<usize> {
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

fn skip_balanced(bytes: &[u8], mut i: usize, open: u8, close: u8) -> Option<usize> {
    if bytes.get(i) != Some(&open) {
        return None;
    }
    let mut depth = 1usize;
    i += 1;
    while i < bytes.len() && depth > 0 {
        match bytes[i] {
            b'"' => i = skip_string(bytes, i)?,
            b if b == open => {
                depth += 1;
                i += 1;
            }
            b if b == close => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    (depth == 0).then_some(i)
}

fn split_vendor_array(input: &str, start: usize) -> Option<(Vec<&str>, usize)> {
    let bytes = input.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut pos = skip_ws(bytes, start + 1);
    let mut list = Vec::new();
    if bytes.get(pos) == Some(&b']') {
        return Some((list, pos + 1));
    }
    loop {
        pos = skip_ws(bytes, pos);
        let end = skip_balanced(bytes, pos, b'{', b'}')?;
        list.push(&input[pos..end]);
        pos = skip_ws(bytes, end);
        match bytes.get(pos)? {
            b',' => pos += 1,
            b']' => return Some((list, pos + 1)),
            _ => return None,
        }
    }
}

pub(super) fn split_object_array(input: &str) -> Option<Vec<&str>> {
    split_vendor_array(input, 0).map(|(list, _)| list)
}

pub(super) fn split_top_level_catalog_json(input: &str) -> Option<(Vec<&str>, &str)> {
    let bytes = input.as_bytes();
    let mut pos = skip_ws(bytes, 0);
    if bytes.get(pos) != Some(&b'{') {
        return None;
    }
    pos += 1;
    let mut vendors: Option<Vec<&str>> = None;
    let mut imports: Option<&str> = None;
    loop {
        pos = skip_ws(bytes, pos);
        if bytes.get(pos) == Some(&b'}') {
            pos += 1;
            break;
        }
        let key_start = pos;
        pos = skip_string(bytes, pos)?;
        let key = &input[key_start..pos];
        pos = skip_ws(bytes, pos);
        if bytes.get(pos) != Some(&b':') {
            return None;
        }
        pos = skip_ws(bytes, pos + 1);
        match key {
            "\"vendors\"" if vendors.is_none() => {
                let (list, next) = split_vendor_array(input, pos)?;
                vendors = Some(list);
                pos = next;
            }
            "\"imports\"" if imports.is_none() => {
                let end = skip_balanced(bytes, pos, b'[', b']')?;
                imports = Some(&input[pos..end]);
                pos = end;
            }
            _ => return None,
        }
        pos = skip_ws(bytes, pos);
        match bytes.get(pos)? {
            b',' => pos += 1,
            b'}' => {
                pos += 1;
                break;
            }
            _ => return None,
        }
    }
    (skip_ws(bytes, pos) == bytes.len()).then_some((vendors?, imports?))
}
