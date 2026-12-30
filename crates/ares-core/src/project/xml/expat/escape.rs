pub(crate) fn escape_text(out: &mut Vec<u8>, bytes: &[u8]) {
    for &byte in bytes {
        match byte {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'\r' => out.extend_from_slice(b"&#13;"),
            _ => out.push(byte),
        }
    }
}

pub(crate) fn escape_attribute(out: &mut Vec<u8>, bytes: &[u8]) {
    for &byte in bytes {
        match byte {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'"' => out.extend_from_slice(b"&quot;"),
            b'\n' => out.extend_from_slice(b"&#10;"),
            b'\r' => out.extend_from_slice(b"&#13;"),
            b'\t' => out.extend_from_slice(b"&#9;"),
            _ => out.push(byte),
        }
    }
}

pub(crate) fn write_tag(
    out: &mut Vec<u8>,
    open: u8,
    name: &[u8],
    attrs: &[u8],
    self_closing: bool,
) {
    out.push(open);
    out.extend_from_slice(name);
    out.extend_from_slice(attrs);
    out.extend_from_slice(if self_closing { b"/>" } else { b">" });
}
