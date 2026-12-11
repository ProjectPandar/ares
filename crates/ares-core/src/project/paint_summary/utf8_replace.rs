//! nlohmann `error_handler_t::replace` byte replacement for names and
//! source paths: one U+FFFD per rejected sequence, one for a trailing
//! incomplete sequence (PaintCLI.cpp dump).

const UTF8_CLASS: [u8; 256] = utf8_class_table();
const UTF8_TRANSITIONS: [[u8; 16]; 9] = utf8_transition_table();

const fn utf8_class_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut byte = 0x80;
    while byte < 0x90 {
        table[byte] = 1;
        byte += 1;
    }
    while byte < 0xA0 {
        table[byte] = 9;
        byte += 1;
    }
    while byte < 0xC0 {
        table[byte] = 7;
        byte += 1;
    }
    table[0xC0] = 8;
    table[0xC1] = 8;
    byte = 0xC2;
    while byte < 0xE0 {
        table[byte] = 2;
        byte += 1;
    }
    table[0xE0] = 10;
    byte = 0xE1;
    while byte < 0xED {
        table[byte] = 3;
        byte += 1;
    }
    table[0xED] = 4;
    table[0xEE] = 3;
    table[0xEF] = 3;
    table[0xF0] = 11;
    byte = 0xF1;
    while byte < 0xF4 {
        table[byte] = 6;
        byte += 1;
    }
    table[0xF4] = 5;
    byte = 0xF5;
    while byte < 0x100 {
        table[byte] = 8;
        byte += 1;
    }
    table
}

const fn utf8_transition_table() -> [[u8; 16]; 9] {
    [
        [0, 1, 2, 3, 5, 8, 7, 1, 1, 1, 4, 6, 1, 1, 1, 1],
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        [1, 0, 1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1, 1],
        [1, 2, 1, 1, 1, 1, 1, 2, 1, 2, 1, 1, 1, 1, 1, 1],
        [1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1],
        [1, 2, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1],
        [1, 1, 1, 1, 1, 1, 1, 3, 1, 3, 1, 1, 1, 1, 1, 1],
        [1, 3, 1, 1, 1, 1, 1, 3, 1, 3, 1, 1, 1, 1, 1, 1],
        [1, 1, 1, 1, 1, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 1],
    ]
}

/// nlohmann `error_handler_t::replace` granularity (PaintCLI.cpp dump):
/// each rejected byte sequence yields one U+FFFD; a trailing incomplete
/// sequence yields one. Valid input passes through unchanged.
pub fn replace_invalid_utf8(bytes: &[u8]) -> String {
    const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut state = 0u8;
    let mut sequence_start = 0usize;
    for &byte in bytes {
        (sequence_start, state) = feed_byte(&mut out, sequence_start, state, byte);
    }
    if state != 0 {
        out.truncate(sequence_start);
        out.extend_from_slice(&REPLACEMENT);
    }
    String::from_utf8(out).expect("replacement output is valid UTF-8")
}

fn feed_byte(out: &mut Vec<u8>, sequence_start: usize, state: u8, byte: u8) -> (usize, u8) {
    const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];
    match UTF8_TRANSITIONS[state as usize][UTF8_CLASS[byte as usize] as usize] {
        0 => {
            out.push(byte);
            (out.len(), 0)
        }
        1 => {
            out.truncate(sequence_start);
            out.extend_from_slice(&REPLACEMENT);
            if state == 0 {
                (out.len(), 0)
            } else {
                feed_accepted_byte(out, byte)
            }
        }
        next => {
            out.push(byte);
            (sequence_start, next)
        }
    }
}

fn feed_accepted_byte(out: &mut Vec<u8>, byte: u8) -> (usize, u8) {
    const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];
    match UTF8_TRANSITIONS[0][UTF8_CLASS[byte as usize] as usize] {
        0 => {
            out.push(byte);
            (out.len(), 0)
        }
        1 => {
            out.extend_from_slice(&REPLACEMENT);
            (out.len(), 0)
        }
        next => {
            let sequence_start = out.len();
            out.push(byte);
            (sequence_start, next)
        }
    }
}
