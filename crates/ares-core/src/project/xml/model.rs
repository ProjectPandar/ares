#[derive(Default)]
pub(super) struct ObjectBackup {
    id: Option<u32>,
    uppercase_seen: bool,
    backup_id: Option<i32>,
}

impl ObjectBackup {
    pub(super) fn attribute(&mut self, name: &[u8], value: &str) {
        // bbs_3mf.cpp:3811–3815 reads the literal production attribute names.
        match name {
            b"id" => self.id = value.parse().ok(),
            b"p:UUID" if !value.is_empty() => {
                self.uppercase_seen = true;
                self.backup_id = parse_backup_id(value);
            }
            b"p:uuid" if !self.uppercase_seen => self.backup_id = parse_backup_id(value),
            _ => {}
        }
    }

    pub(super) fn finish(self) -> Option<(u32, i32)> {
        self.id.zip(self.backup_id)
    }
}

fn parse_backup_id(uuid: &str) -> Option<i32> {
    if !uuid.ends_with("-61cb-4c03-9d28-80fed5dfa1dc") {
        return None;
    }
    // bbs_3mf.cpp:4401–4406 extracts std::hex from the entire UUID: skip
    // whitespace, accept a sign and 0x, then consume the initial hex digits.
    let text = uuid.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let digits = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
        .unwrap_or(digits);
    let end = digits
        .bytes()
        .position(|byte| !byte.is_ascii_hexdigit())
        .unwrap_or(digits.len());
    let magnitude = i64::from_str_radix(&digits[..end], 16).ok()?;
    i32::try_from(sign * magnitude).ok()
}
