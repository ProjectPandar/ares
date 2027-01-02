//! Standard base64 (`A-Z a-z 0-9 + /`) for the preset asset, thumbnail and
//! label encoders.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn encode_into(bytes: &[u8], output: &mut Vec<u8>) {
    output.reserve(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        output.push(ALPHABET[usize::from(first >> 2)]);
        output.push(ALPHABET[usize::from((first & 3) << 4 | second >> 4)]);
        output.push(if chunk.len() > 1 {
            ALPHABET[usize::from((second & 15) << 2 | third >> 6)]
        } else {
            b'='
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[usize::from(third & 63)]
        } else {
            b'='
        });
    }
}

pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut output = Vec::new();
    encode_into(bytes, &mut output);
    String::from_utf8(output).expect("base64 is ASCII")
}
