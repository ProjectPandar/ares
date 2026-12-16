//! Geometry subset of OrcaSlicer's `Format/objparser.cpp` and `Format/OBJ.cpp`.

use crate::{ProjectVolume, SliceError};

#[derive(Default)]
struct ObjMesh {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

pub(crate) fn read(input: &[u8], filename: &str) -> Result<ProjectVolume, SliceError> {
    let mut mesh = ObjMesh::default();
    // objparser.cpp:674–712: scan terminated records; reject excessive carry
    // after each 64 KiB read. Borrow the record instead of moving the carry.
    const READ_SIZE: usize = 65_536;
    let (mut offset, mut start) = (0, 0);
    for chunk in input.chunks(READ_SIZE) {
        for (index, byte) in chunk.iter().enumerate() {
            if matches!(byte, b'\r' | b'\n') {
                let end = offset + index;
                mesh.read_line(&input[start..end])?;
                start = end + 1;
            }
        }
        offset += chunk.len();
        if offset - start > READ_SIZE {
            return Err(invalid("OBJ line is too long"));
        }
    }

    // OBJ.cpp:129–151 checks against the final position table, so forward
    // positive references are allowed. OBJ.cpp:225–235 rejects empty meshes
    // and flips negative-volume meshes without repairing their topology.
    if mesh.triangles.is_empty() {
        return Err(invalid(
            "This OBJ file couldn't be read because it's empty.",
        ));
    }
    if mesh
        .triangles
        .iter()
        .flatten()
        .any(|&i| i as usize >= mesh.vertices.len())
    {
        return Err(invalid_index());
    }
    super::indexed_winding::flip_if_negative(&mesh.vertices, &mut mesh.triangles, |i| i as usize);
    Ok(ProjectVolume::indexed_model_part(
        mesh.vertices,
        mesh.triangles,
        filename,
        0,
    ))
}

impl ObjMesh {
    fn read_line(&mut self, line: &[u8]) -> Result<(), SliceError> {
        let mut fields = line
            .split(|b| matches!(b, b' ' | b'\t'))
            .filter(|field| !field.is_empty());
        match fields.next() {
            // objparser.cpp:141–203 reads doubles and stores float positions.
            Some(b"v") => {
                let (Some(x), Some(y), Some(z), None) = (
                    fields.next().and_then(coordinate),
                    fields.next().and_then(coordinate),
                    fields.next().and_then(coordinate),
                    fields.next(),
                ) else {
                    return Err(invalid("invalid OBJ position"));
                };
                self.vertices.push([x, y, z]);
            }
            Some(b"f") => {
                // OBJ.cpp:86–107,146–151,215–220: triangles as written;
                // a quad is a two-triangle fan about its first corner.
                let (Some(a), Some(b), Some(c)) = (fields.next(), fields.next(), fields.next())
                else {
                    return Err(invalid(
                        "The file contains polygons with less than 2 vertices.",
                    ));
                };
                let fourth = fields.next();
                if fields.next().is_some() {
                    return Err(invalid(
                        "The file contains polygons with more than 4 vertices.",
                    ));
                }
                let count = self.vertices.len();
                let [a, b, c] = [
                    position_index(a, count)?,
                    position_index(b, count)?,
                    position_index(c, count)?,
                ];
                self.triangles.push([a, b, c]);
                if let Some(d) = fourth {
                    self.triangles.push([a, c, position_index(d, count)?]);
                }
            }
            // Comments and blank lines carry no geometry. OBJ.cpp:243–259
            // combines all faces, including across o/g markers, in one object.
            _ => {}
        }
        Ok(())
    }
}

fn coordinate(bytes: &[u8]) -> Option<f32> {
    let value = str::from_utf8(bytes).ok()?.parse::<f64>().ok()? as f32;
    value.is_finite().then_some(value)
}

fn index(bytes: &[u8]) -> Option<i64> {
    str::from_utf8(bytes).ok()?.parse().ok()
}

fn position_index(reference: &[u8], position_count: usize) -> Result<u32, SliceError> {
    // objparser.cpp:207–258: parse v, v/vt, v//vn or v/vt/vn. The mesh
    // path has no untextured use for the suffixes, so keep only their syntax.
    let mut fields = reference.split(|&byte| byte == b'/');
    let position = fields.next().and_then(index).ok_or_else(invalid_index)?;
    match (fields.next(), fields.next(), fields.next()) {
        (None, None, None) => {}
        (Some(uv), None, None) if index(uv).is_some() => {}
        (Some(uv), Some(normal), None)
            if (uv.is_empty() || index(uv).is_some()) && index(normal).is_some() => {}
        _ => return Err(invalid_index()),
    }
    // Positive indices are one-based, negatives relative to this record's
    // position count. Do not conflate an invalid index with a face delimiter.
    let position = if position < 0 {
        position + position_count as i64
    } else {
        position - 1
    };
    u32::try_from(position).map_err(|_| invalid_index())
}

fn invalid_index() -> SliceError {
    invalid("The file contains invalid vertex index.")
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
