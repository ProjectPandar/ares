//! Iterative, stack-safe JSON parser for `OrcaSlicer.conf`.
//!
//! `AppConfig.cpp:805-995` only inspects fields within the top few levels of
//! the JSON document while nlohmann::json accepts arbitrarily nested values
//! inside unchecked sections. Materialize `serde_json::Value` up to
//! [`MATERIALIZE_DEPTH`] and syntax-validate deeper subtrees iteratively so
//! deep nesting never hits serde_json's recursion limit or overflows the stack.

use serde::de::IgnoredAny;
use serde_json::{Map, Value};

const MATERIALIZE_DEPTH: usize = 8;

enum Frame {
    Array(Option<Vec<Value>>),
    Object {
        entries: Option<Map<String, Value>>,
        pending_key: Option<String>,
    },
}

impl Frame {
    fn is_materialized(&self) -> bool {
        match self {
            Self::Array(items) => items.is_some(),
            Self::Object { entries, .. } => entries.is_some(),
        }
    }
}

enum Expect {
    Value,
    ArrayFirstOrEnd,
    ArrayCommaOrEnd,
    ObjectKeyOrEnd,
    ObjectKey,
    ObjectColon,
    ObjectCommaOrEnd,
}

pub(super) fn parse_first_value(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut pos = 0;
    let mut stack: Vec<Frame> = Vec::new();
    let mut expect = Expect::Value;

    loop {
        skip_ws(bytes, &mut pos);
        let byte = *bytes.get(pos)?;
        if let Some(root) = step(bytes, byte, &mut pos, &mut stack, &mut expect)? {
            return Some(root);
        }
    }
}

fn step(
    bytes: &[u8],
    byte: u8,
    pos: &mut usize,
    stack: &mut Vec<Frame>,
    expect: &mut Expect,
) -> Option<Option<Value>> {
    match *expect {
        Expect::Value => match byte {
            b'[' => {
                *pos += 1;
                let items = (stack.len() < MATERIALIZE_DEPTH).then(Vec::new);
                stack.push(Frame::Array(items));
                *expect = Expect::ArrayFirstOrEnd;
                Some(None)
            }
            b'{' => {
                *pos += 1;
                let entries = (stack.len() < MATERIALIZE_DEPTH).then(Map::new);
                stack.push(Frame::Object {
                    entries,
                    pending_key: None,
                });
                *expect = Expect::ObjectKeyOrEnd;
                Some(None)
            }
            _ => {
                let keep = stack.last().is_none_or(Frame::is_materialized);
                let value = parse_scalar(bytes, pos, keep)?;
                Some(attach(stack, value, expect))
            }
        },
        Expect::ArrayFirstOrEnd if byte == b']' => {
            *pos += 1;
            pop_container(stack, expect)
        }
        Expect::ArrayFirstOrEnd => {
            *expect = Expect::Value;
            Some(None)
        }
        Expect::ArrayCommaOrEnd => match byte {
            b',' => {
                *pos += 1;
                *expect = Expect::Value;
                Some(None)
            }
            b']' => {
                *pos += 1;
                pop_container(stack, expect)
            }
            _ => None,
        },
        Expect::ObjectKeyOrEnd if byte == b'}' => {
            *pos += 1;
            pop_container(stack, expect)
        }
        Expect::ObjectKeyOrEnd => {
            *expect = Expect::ObjectKey;
            Some(None)
        }
        Expect::ObjectKey => {
            if byte != b'"' {
                return None;
            }
            let keep = stack.last().is_some_and(Frame::is_materialized);
            let key = parse_string(bytes, pos, keep)?;
            let Some(Frame::Object { pending_key, .. }) = stack.last_mut() else {
                return None;
            };
            *pending_key = key;
            *expect = Expect::ObjectColon;
            Some(None)
        }
        Expect::ObjectColon => {
            if byte != b':' {
                return None;
            }
            *pos += 1;
            *expect = Expect::Value;
            Some(None)
        }
        Expect::ObjectCommaOrEnd => match byte {
            b',' => {
                *pos += 1;
                *expect = Expect::ObjectKey;
                Some(None)
            }
            b'}' => {
                *pos += 1;
                pop_container(stack, expect)
            }
            _ => None,
        },
    }
}

fn pop_container(stack: &mut Vec<Frame>, expect: &mut Expect) -> Option<Option<Value>> {
    let frame = stack.pop()?;
    let keep = stack.last().is_none_or(Frame::is_materialized);
    let value = match frame {
        Frame::Array(Some(items)) => Some(Value::Array(items)),
        Frame::Array(None) => keep.then(|| Value::Array(Vec::new())),
        Frame::Object {
            entries: Some(entries),
            ..
        } => Some(Value::Object(entries)),
        Frame::Object { entries: None, .. } => keep.then(|| Value::Object(Map::new())),
    };
    Some(attach(stack, value, expect))
}

fn attach(stack: &mut [Frame], value: Option<Value>, expect: &mut Expect) -> Option<Value> {
    match stack.last_mut() {
        None => value,
        Some(Frame::Array(items)) => {
            if let (Some(items), Some(value)) = (items.as_mut(), value) {
                items.push(value);
            }
            *expect = Expect::ArrayCommaOrEnd;
            None
        }
        Some(Frame::Object {
            entries,
            pending_key,
        }) => {
            if let (Some(entries), Some(key), Some(value)) =
                (entries.as_mut(), pending_key.take(), value)
            {
                entries.insert(key, value);
            }
            *expect = Expect::ObjectCommaOrEnd;
            None
        }
    }
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while matches!(bytes.get(*pos), Some(b' ' | b'\t' | b'\r' | b'\n')) {
        *pos += 1;
    }
}

fn scan_string_slice<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let start = *pos;
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut i = start + 1;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'\\' => {
                i += 2;
            }
            b'"' => {
                *pos = i + 1;
                return Some(&bytes[start..*pos]);
            }
            _ => i += 1,
        }
    }
    None
}

fn parse_string(bytes: &[u8], pos: &mut usize, keep: bool) -> Option<Option<String>> {
    let slice = scan_string_slice(bytes, pos)?;
    if keep {
        serde_json::from_slice::<String>(slice).ok().map(Some)
    } else {
        serde_json::from_slice::<IgnoredAny>(slice)
            .ok()
            .map(|_| None)
    }
}

fn parse_scalar(bytes: &[u8], pos: &mut usize, keep: bool) -> Option<Option<Value>> {
    match *bytes.get(*pos)? {
        b'"' => parse_string(bytes, pos, keep).map(|value| value.map(Value::String)),
        b't' => {
            bytes.get(*pos..*pos + 4).filter(|&s| s == b"true")?;
            *pos += 4;
            Some(keep.then_some(Value::Bool(true)))
        }
        b'f' => {
            bytes.get(*pos..*pos + 5).filter(|&s| s == b"false")?;
            *pos += 5;
            Some(keep.then_some(Value::Bool(false)))
        }
        b'n' => {
            bytes.get(*pos..*pos + 4).filter(|&s| s == b"null")?;
            *pos += 4;
            Some(keep.then_some(Value::Null))
        }
        b'-' | b'0'..=b'9' => {
            let start = *pos;
            while matches!(
                bytes.get(*pos),
                Some(b'-' | b'+' | b'.' | b'0'..=b'9' | b'e' | b'E')
            ) {
                *pos += 1;
            }
            let slice = &bytes[start..*pos];
            if keep {
                serde_json::from_slice::<Value>(slice).ok().map(Some)
            } else {
                serde_json::from_slice::<IgnoredAny>(slice)
                    .ok()
                    .map(|_| None)
            }
        }
        _ => None,
    }
}
