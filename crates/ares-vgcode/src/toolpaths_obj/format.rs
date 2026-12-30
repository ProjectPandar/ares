//! C `%g` number and OBJ index output for the toolpath exporter.

pub(super) fn replace_extension(filename: &str, extension: &str) -> String {
    let directory_end = filename.rfind(['/', '\\']).map_or(0, |index| index + 1);
    let (directory, name) = filename.split_at(directory_end);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    format!("{directory}{stem}.{extension}")
}

pub(super) fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub(super) fn write_usize(out: &mut Vec<u8>, mut value: usize) {
    let mut digits = [0u8; 20];
    let mut index = digits.len();
    loop {
        index -= 1;
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    out.extend_from_slice(&digits[index..]);
}

pub(super) fn push_face(out: &mut Vec<u8>, value: usize) {
    write_usize(out, value);
    out.extend_from_slice(b"//");
    write_usize(out, value);
}

struct StackBuf {
    bytes: [u8; 64],
    len: usize,
}

impl std::fmt::Write for StackBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let bytes = s.as_bytes();
        if self.len + bytes.len() > self.bytes.len() {
            return Err(std::fmt::Error);
        }
        self.bytes[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

pub(super) fn push_g(out: &mut Vec<u8>, value: f32) {
    let value = f64::from(value);
    if value.is_nan() {
        out.extend_from_slice(if value.is_sign_negative() {
            b"-nan"
        } else {
            b"nan"
        });
        return;
    }
    if value.is_infinite() {
        out.extend_from_slice(if value.is_sign_negative() {
            b"-inf"
        } else {
            b"inf"
        });
        return;
    }
    if value == 0.0 {
        out.extend_from_slice(if value.is_sign_negative() {
            b"-0"
        } else {
            b"0"
        });
        return;
    }
    if value.is_sign_negative() {
        out.push(b'-');
    }
    let abs = value.abs();
    let mut buffer = StackBuf {
        bytes: [0; 64],
        len: 0,
    };
    use std::fmt::Write;
    write!(&mut buffer, "{:.5e}", abs).unwrap();
    let text = std::str::from_utf8(&buffer.bytes[..buffer.len]).unwrap();
    let (mantissa, exponent) = text.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    let mut digits = [0u8; 32];
    let mut len = 0;
    for byte in mantissa.bytes().filter(|byte| *byte != b'.') {
        digits[len] = byte;
        len += 1;
    }
    while len > 1 && digits[len - 1] == b'0' {
        len -= 1;
    }
    let digits = &digits[..len];
    if !(-4..6).contains(&exponent) {
        out.push(digits[0]);
        if digits.len() > 1 {
            out.push(b'.');
            out.extend_from_slice(&digits[1..]);
        }
        out.push(b'e');
        out.push(if exponent < 0 { b'-' } else { b'+' });
        let magnitude = exponent.unsigned_abs();
        if magnitude < 10 {
            out.push(b'0');
        }
        write_usize(out, magnitude as usize);
    } else if exponent >= 0 {
        let point = exponent as usize + 1;
        if point >= digits.len() {
            out.extend_from_slice(digits);
            for _ in digits.len()..point {
                out.push(b'0');
            }
        } else {
            out.extend_from_slice(&digits[..point]);
            out.push(b'.');
            out.extend_from_slice(&digits[point..]);
        }
    } else {
        out.extend_from_slice(b"0.");
        for _ in 0..(-exponent - 1) {
            out.push(b'0');
        }
        out.extend_from_slice(digits);
    }
}
