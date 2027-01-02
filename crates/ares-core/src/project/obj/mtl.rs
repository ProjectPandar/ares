//! MTL record parsing and texture-option skipping (`Format/objparser.cpp` `mtl_parseline`).

use std::collections::HashMap;

use super::number::{strtod, take_float};

const READ_SIZE: usize = 65_536;

#[derive(Clone, Debug)]
pub(super) struct Material {
    pub(super) ka: [f32; 3],
    pub(super) kd: [f32; 3],
    pub(super) tr: f32,
    pub(super) map_kd: String,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            ka: [0.0; 3],
            kd: [0.0; 3],
            tr: 1.0,
            map_kd: String::new(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct MtlData {
    pub(super) materials: HashMap<String, Material>,
    pub(super) orders: Vec<String>,
    current: Option<String>,
}

pub(super) fn parse(input: &[u8], data: &mut MtlData) -> bool {
    // objparser.cpp:722 resets cur_mtl_name at the start of every mtllib file.
    data.current = None;
    let (mut offset, mut start) = (0, 0);
    for chunk in input.chunks(READ_SIZE) {
        for (index, byte) in chunk.iter().enumerate() {
            if matches!(byte, b'\r' | b'\n') {
                let end = offset + index;
                // mtlparse ignores malformed records line by line.
                let _ = parse_line(&input[start..end], data);
                start = end + 1;
            }
        }
        offset += chunk.len();
        if offset - start > READ_SIZE {
            return false;
        }
    }
    true
}

fn parse_line(raw: &[u8], data: &mut MtlData) -> bool {
    let line = raw.split(|&byte| byte == 0).next().unwrap_or(&[]);
    if line.is_empty() {
        return true;
    }
    let mut pos = 0;
    skip_ws(line, &mut pos);
    let Some(&command) = line.get(pos) else {
        return true;
    };
    pos += 1;
    match command {
        b'#' => true,
        b'n' => {
            if !line[pos..].starts_with(b"ewmtl") {
                return false;
            }
            pos += 5;
            skip_ws(line, &mut pos);
            let name = String::from_utf8_lossy(&line[pos..]).into_owned();
            if !data.materials.contains_key(&name) {
                data.orders.push(name.clone());
            }
            data.materials.insert(name.clone(), Material::default());
            data.current = Some(name);
            true
        }
        b'm' => {
            if !line[pos..].starts_with(b"ap_Kd") {
                return false;
            }
            pos += 5;
            skip_ws(line, &mut pos);
            if let Some(material) = current_material(data) {
                material.map_kd = parse_texture_name(&line[pos..]);
            }
            true
        }
        b'N' => true,
        b'd' => {
            skip_ws(line, &mut pos);
            let Some(value) = take_float(line, &mut pos, true) else {
                return false;
            };
            if let Some(material) = current_material(data) {
                material.tr = value as f32;
            }
            true
        }
        b'K' => {
            let Some(&kind) = line.get(pos) else {
                return true;
            };
            pos += 1;
            if !matches!(kind, b'a' | b'd' | b's' | b'e') {
                return true;
            }
            let Some(value) = strict_triple(line, pos) else {
                return false;
            };
            if let Some(material) = current_material(data) {
                match kind {
                    b'a' => material.ka = value,
                    b'd' => material.kd = value,
                    _ => {}
                }
            }
            true
        }
        b'i' => line[pos..].starts_with(b"llum"),
        b'T' => {
            let Some(&kind) = line.get(pos) else {
                return true;
            };
            if kind == b'f' {
                strict_triple(line, pos + 1).is_some()
            } else {
                true
            }
        }
        _ => true,
    }
}

fn current_material(data: &mut MtlData) -> Option<&mut Material> {
    let name = data.current.as_deref()?;
    data.materials.get_mut(name)
}

fn strict_triple(line: &[u8], mut pos: usize) -> Option<[f32; 3]> {
    skip_ws(line, &mut pos);
    let x = take_float(line, &mut pos, false)?;
    skip_ws(line, &mut pos);
    let y = take_float(line, &mut pos, false)?;
    skip_ws(line, &mut pos);
    let z = take_float(line, &mut pos, true)?;
    skip_ws(line, &mut pos);
    Some([x as f32, y as f32, z as f32])
}

fn parse_texture_name(line: &[u8]) -> String {
    let original = trim_start(line);
    let mut line = original;
    while line.first() == Some(&b'-') {
        let (option, rest) = split_token(line);
        line = rest;
        if matches!(option, b"-o" | b"-s" | b"-t") {
            let mut skipped = 0;
            while skipped < 3 && skip_numeric(&mut line) {
                skipped += 1;
            }
            if skipped == 0 {
                return trim_value(original);
            }
            continue;
        }
        let args = match option {
            b"-mm" => 2,
            b"-bm" | b"-boost" | b"-texres" | b"-clamp" | b"-blendu" | b"-blendv" | b"-cc"
            | b"-imfchan" | b"-type" => 1,
            _ => return trim_value(original),
        };
        if !skip_tokens(&mut line, args) {
            return trim_value(original);
        }
    }
    trim_value(line)
}

fn skip_tokens(line: &mut &[u8], count: usize) -> bool {
    for _ in 0..count {
        *line = trim_start(line);
        if line.is_empty() {
            return false;
        }
        let end = line
            .iter()
            .position(|&byte| matches!(byte, b' ' | b'\t'))
            .unwrap_or(line.len());
        *line = trim_start(&line[end..]);
    }
    true
}

fn skip_numeric(line: &mut &[u8]) -> bool {
    *line = trim_start(line);
    if line.is_empty() {
        return false;
    }
    let (_, end) = strtod(line, 0);
    if end == 0 {
        return false;
    }
    if let Some(&byte) = line.get(end)
        && !matches!(byte, b' ' | b'\t' | b'\r')
    {
        return false;
    }
    *line = trim_start(&line[end..]);
    true
}

fn split_token(line: &[u8]) -> (&[u8], &[u8]) {
    let end = line
        .iter()
        .position(|&byte| matches!(byte, b' ' | b'\t'))
        .unwrap_or(line.len());
    let rest = trim_start(&line[end..]);
    (&line[..end], rest)
}

fn trim_start(line: &[u8]) -> &[u8] {
    let mut start = 0;
    while matches!(line.get(start), Some(b' ' | b'\t' | b'\r')) {
        start += 1;
    }
    &line[start..]
}

fn trim_value(line: &[u8]) -> String {
    let mut start = 0;
    while matches!(line.get(start), Some(b' ' | b'\t' | b'\r')) {
        start += 1;
    }
    let mut end = line.len();
    while end > start && matches!(line[end - 1], b' ' | b'\t' | b'\r') {
        end -= 1;
    }
    String::from_utf8_lossy(&line[start..end]).into_owned()
}

fn skip_ws(line: &[u8], pos: &mut usize) {
    while matches!(line.get(*pos), Some(b' ' | b'\t')) {
        *pos += 1;
    }
}
