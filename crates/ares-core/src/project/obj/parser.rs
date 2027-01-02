//! `Format/objparser.cpp` line parsing (`obj_parseline` / `objparse`).

use super::number::{strtol, take_float};
use crate::SliceError;

const READ_SIZE: usize = 65_536;

#[derive(Clone, Debug, Default)]
pub(super) struct UseMtl {
    pub(super) face_start: i64,
    pub(super) face_end: i64,
    pub(super) name: String,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ObjData {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) colors: Vec<[f32; 4]>,
    pub(super) has_vertex_color: bool,
    pub(super) mtllibs: Vec<String>,
    pub(super) usemtls: Vec<UseMtl>,
    /// Position index per face corner; `-1` ends each face.
    pub(super) vertices: Vec<i64>,
    /// Texture coordinate index per face corner; `-1` ends each face.
    pub(super) uv_vertices: Vec<i64>,
    pub(super) texture_coordinates: Vec<[f32; 2]>,
}

pub(super) fn parse(input: &[u8]) -> Result<ObjData, SliceError> {
    let mut data = ObjData::default();
    let (mut offset, mut start) = (0, 0);
    for chunk in input.chunks(READ_SIZE) {
        for (index, byte) in chunk.iter().enumerate() {
            if matches!(byte, b'\r' | b'\n') {
                let end = offset + index;
                // objparse ignores obj_parseline's bool: malformed records
                // are skipped line by line, while an overlong line aborts.
                let _ = parse_line(&input[start..end], &mut data);
                start = end + 1;
            }
        }
        offset += chunk.len();
        if offset - start > READ_SIZE {
            return Err(invalid("OBJ line is too long"));
        }
    }
    Ok(data)
}

fn parse_line(raw: &[u8], data: &mut ObjData) -> bool {
    let line = raw.split(|&byte| byte == 0).next().unwrap_or(&[]);
    let mut pos = 0;
    skip_ws(line, &mut pos);
    let Some(&command) = line.get(pos) else {
        return true;
    };
    pos += 1;
    match command {
        b'#' => true,
        b'v' => parse_vertex(line, pos, data),
        b'f' => parse_face(line, pos, data),
        b'm' if line[pos..].starts_with(b"tllib") => {
            pos += 5;
            skip_ws(line, &mut pos);
            data.mtllibs
                .push(String::from_utf8_lossy(&line[pos..]).into_owned());
            true
        }
        b'u' if line[pos..].starts_with(b"semtl") => {
            pos += 5;
            skip_ws(line, &mut pos);
            let face_start = data
                .usemtls
                .last()
                .map_or(0, |previous| previous.face_end + 1);
            data.usemtls.push(UseMtl {
                face_start,
                face_end: face_start - 1,
                name: String::from_utf8_lossy(&line[pos..]).into_owned(),
            });
            true
        }
        b'o' => {
            skip_ws(line, &mut pos);
            while pos < line.len() && !matches!(line[pos], b' ' | b'\t') {
                pos += 1;
            }
            skip_ws(line, &mut pos);
            pos == line.len()
        }
        b'g' => true,
        b's' => {
            if !matches!(line.get(pos), Some(b' ' | b'\t')) {
                return false;
            }
            pos += 1;
            skip_ws(line, &mut pos);
            let (_, end) = strtol(line, pos);
            if !matches!(line.get(end), None | Some(b' ' | b'\t')) {
                return false;
            }
            pos = end;
            skip_ws(line, &mut pos);
            pos == line.len()
        }
        b'm' | b'u' => false,
        _ => true,
    }
}

fn parse_vertex(line: &[u8], mut pos: usize, data: &mut ObjData) -> bool {
    let Some(&subcommand) = line.get(pos) else {
        return false;
    };
    pos += 1;
    match subcommand {
        b't' => {
            if !matches!(line.get(pos), Some(b' ' | b'\t')) {
                return false;
            }
            pos += 1;
            skip_ws(line, &mut pos);
            let Some(u) = take_float(line, &mut pos, false) else {
                return false;
            };
            skip_ws(line, &mut pos);
            let v = if pos < line.len() {
                let Some(value) = take_float(line, &mut pos, true) else {
                    return false;
                };
                value
            } else {
                0.0
            };
            skip_ws(line, &mut pos);
            if pos < line.len() && take_float(line, &mut pos, true).is_none() {
                return false;
            }
            skip_ws(line, &mut pos);
            data.texture_coordinates.push([u as f32, v as f32]);
            pos == line.len()
        }
        b'n' => {
            if !matches!(line.get(pos), Some(b' ' | b'\t')) {
                return false;
            }
            pos += 1;
            skip_ws(line, &mut pos);
            if take_float(line, &mut pos, false).is_none() {
                return false;
            }
            skip_ws(line, &mut pos);
            if take_float(line, &mut pos, false).is_none() {
                return false;
            }
            skip_ws(line, &mut pos);
            if take_float(line, &mut pos, true).is_none() {
                return false;
            }
            skip_ws(line, &mut pos);
            pos == line.len()
        }
        b'p' => {
            if !matches!(line.get(pos), Some(b' ' | b'\t')) {
                return false;
            }
            pos += 1;
            skip_ws(line, &mut pos);
            if take_float(line, &mut pos, true).is_none() {
                return false;
            }
            skip_ws(line, &mut pos);
            if take_float(line, &mut pos, true).is_none() {
                return false;
            }
            skip_ws(line, &mut pos);
            if pos < line.len() {
                if take_float(line, &mut pos, true).is_none() {
                    return false;
                }
                skip_ws(line, &mut pos);
            }
            pos == line.len()
        }
        b' ' | b'\t' => {
            skip_ws(line, &mut pos);
            let Some(x) = take_float(line, &mut pos, false) else {
                return false;
            };
            skip_ws(line, &mut pos);
            let Some(y) = take_float(line, &mut pos, false) else {
                return false;
            };
            skip_ws(line, &mut pos);
            let Some(z) = take_float(line, &mut pos, true) else {
                return false;
            };
            skip_ws(line, &mut pos);
            let mut color = [0.0_f32; 4];
            if pos < line.len() {
                data.has_vertex_color = true;
                let Some(parsed) = parse_color(line, &mut pos) else {
                    return false;
                };
                color = parsed;
            }
            data.positions.push([x as f32, y as f32, z as f32]);
            data.colors.push(color);
            true
        }
        _ => false,
    }
}

fn parse_color(line: &[u8], pos: &mut usize) -> Option<[f32; 4]> {
    let r = take_float(line, pos, true)?;
    skip_ws(line, pos);
    let g = take_float(line, pos, true)?;
    skip_ws(line, pos);
    let b = take_float(line, pos, true)?;
    skip_ws(line, pos);
    let alpha = if *pos < line.len() {
        let value = take_float(line, pos, true)?;
        skip_ws(line, pos);
        value
    } else {
        1.0
    };
    Some([r as f32, g as f32, b as f32, alpha as f32])
}

fn parse_face(line: &[u8], mut pos: usize, data: &mut ObjData) -> bool {
    skip_ws(line, &mut pos);
    if pos == line.len() {
        return false;
    }
    while pos < line.len() {
        let Some((coord, uv)) = parse_corner(line, &mut pos) else {
            return false;
        };
        // ObjVertex::coordIdx is int: strtol's long narrows to int before the
        // negative-index adjustment (`Format/objparser.cpp:222-258`).
        let coord = coord as i32 as i64;
        let coord = if coord < 0 {
            coord + data.positions.len() as i64
        } else {
            coord - 1
        };
        let uv = if uv < 0 {
            uv + data.texture_coordinates.len() as i64
        } else if uv == 0 {
            -1
        } else {
            uv - 1
        };
        data.vertices.push(coord);
        data.uv_vertices.push(uv);
        skip_ws(line, &mut pos);
    }
    if let Some(last) = data.usemtls.last_mut() {
        let count = data
            .vertices
            .iter()
            .rev()
            .take_while(|&&corner| corner != -1)
            .count();
        if count >= 3 {
            last.face_end += count as i64 - 2;
        }
    }
    data.vertices.push(-1);
    data.uv_vertices.push(-1);
    true
}

fn parse_corner(line: &[u8], pos: &mut usize) -> Option<(i64, i64)> {
    let (coord, mut cursor) = strtol(line, *pos);
    if !matches!(line.get(cursor), None | Some(b' ' | b'\t' | b'/')) {
        return None;
    }
    let mut uv = 0;
    if line.get(cursor) == Some(&b'/') {
        cursor += 1;
        if line.get(cursor) != Some(&b'/') {
            let (value, end) = strtol(line, cursor);
            if !matches!(line.get(end), None | Some(b' ' | b'\t' | b'/')) {
                return None;
            }
            uv = value;
            cursor = end;
        }
        if line.get(cursor) == Some(&b'/') {
            cursor += 1;
            let (_, end) = strtol(line, cursor);
            if !matches!(line.get(end), None | Some(b' ' | b'\t')) {
                return None;
            }
            cursor = end;
        }
    }
    *pos = cursor;
    Some((coord, uv))
}

fn skip_ws(line: &[u8], pos: &mut usize) {
    while matches!(line.get(*pos), Some(b' ' | b'\t')) {
        *pos += 1;
    }
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
