mod repair;

use crate::{InputFormat, Model, Point3, SliceError, Triangle};
pub(crate) use repair::index_vertices;
use repair::{Facet, ReadStats};

pub(crate) struct LoadedStl {
    pub(crate) model: Model,
    pub(crate) vertices: Vec<[f32; 3]>,
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) volume: f32,
}

impl LoadedStl {
    pub(crate) fn has_non_finite_vertex(&self) -> bool {
        self.vertices
            .iter()
            .any(|point| point.iter().any(|coordinate| !coordinate.is_finite()))
    }
}

const BINARY_HEADER_LEN: usize = 80;
const OLTP_HEADER_LEN: usize = 256;
const TRIANGLE_COUNT_LEN: usize = 4;
const BINARY_TRIANGLE_LEN: usize = 50;
const FORMAT_PROBE_LEN: usize = 128;
const MIN_BINARY_LEN: usize = 284;

pub(crate) fn load(input: &[u8]) -> Result<LoadedStl, SliceError> {
    load_with_header(input, BINARY_HEADER_LEN)
}

/// `load_stl(..., custom_header_length = 256)` (`Model.cpp:355-356`).
pub(crate) fn load_oltp(input: &[u8]) -> Result<LoadedStl, SliceError> {
    load_with_header(input, OLTP_HEADER_LEN)
}

fn load_with_header(input: &[u8], header_len: usize) -> Result<LoadedStl, SliceError> {
    let (facets, stats) = parse(input, header_len)?;
    let repaired = repair::into_mesh(facets, stats)?;
    let triangles = repaired
        .triangles
        .iter()
        .map(|face| {
            Triangle::new(face.map(|index| {
                let point = repaired.vertices[index as usize];
                Point3::new(point[0], point[1], point[2])
            }))
        })
        .collect();
    Ok(LoadedStl {
        model: Model::new(InputFormat::Stl, triangles),
        vertices: repaired.vertices,
        triangles: repaired.triangles,
        volume: repaired.volume,
    })
}

fn parse(input: &[u8], header_len: usize) -> Result<(Vec<Facet>, ReadStats), SliceError> {
    // admesh/stlinit.cpp:65–69 rejects an incomplete format probe.
    if input.len() < header_len + TRIANGLE_COUNT_LEN + FORMAT_PROBE_LEN {
        return Err(malformed_stl());
    }
    if looks_like_binary_header(input, header_len) {
        parse_binary(input, header_len)
    } else {
        parse_ascii(input)
    }
}

pub fn looks_like_binary(input: &[u8]) -> bool {
    looks_like_binary_header(input, BINARY_HEADER_LEN)
}

fn looks_like_binary_header(input: &[u8], header_len: usize) -> bool {
    let prefix_len = header_len + TRIANGLE_COUNT_LEN;
    let Some(probe) = input.get(prefix_len..prefix_len + FORMAT_PROBE_LEN) else {
        return false;
    };
    if probe.iter().any(|&byte| byte > 127) {
        return true;
    }
    let Some(count_bytes) = input.get(header_len..prefix_len) else {
        return false;
    };
    let count = u32::from_le_bytes(count_bytes.try_into().unwrap());
    prefix_len as u64 + u64::from(count) * BINARY_TRIANGLE_LEN as u64 == input.len() as u64
}

fn parse_binary(input: &[u8], header_len: usize) -> Result<(Vec<Facet>, ReadStats), SliceError> {
    let prefix_len = header_len + TRIANGLE_COUNT_LEN;
    // admesh/stlinit.cpp:99–104 sizes records independently of the declared count.
    if input.len() < MIN_BINARY_LEN
        || !(input.len() - prefix_len).is_multiple_of(BINARY_TRIANGLE_LEN)
    {
        return Err(malformed_stl());
    }
    let count = (input.len() - prefix_len) / BINARY_TRIANGLE_LEN;
    let mut triangles = Vec::with_capacity(count);
    let mut stats = ReadStats::new();
    let mut offset = prefix_len;

    for _ in 0..count {
        let vertex_offset = offset + 12;
        let vertices = [
            read_point(input, vertex_offset),
            read_point(input, vertex_offset + 12),
            read_point(input, vertex_offset + 24),
        ];
        let normal = std::array::from_fn(|axis| {
            let start = offset + axis * 4;
            f32::from_le_bytes(input[start..start + 4].try_into().unwrap())
        });
        // stlinit.cpp:297-308,337: a facet with a NaN vertex leaves the
        // zero-initialized facet slot; infinite coordinates are kept.
        if has_nan_vertex(&vertices) {
            triangles.push(zero_facet());
        } else {
            let facet = Facet { normal, vertices };
            stats.record(&facet);
            triangles.push(facet);
        }
        offset += BINARY_TRIANGLE_LEN;
    }

    Ok((triangles, stats.finish()))
}

fn read_point(input: &[u8], offset: usize) -> Point3 {
    Point3::new(
        read_f32(input, offset),
        read_f32(input, offset + 4),
        read_f32(input, offset + 8),
    )
}

fn read_f32(input: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(input[offset..offset + 4].try_into().unwrap())
}

fn parse_ascii(input: &[u8]) -> Result<(Vec<Facet>, ReadStats), SliceError> {
    let text = std::str::from_utf8(input).map_err(|_| malformed_stl())?;
    let mut triangles = Vec::new();
    let mut stats = ReadStats::new();
    let mut in_solid = false;
    let mut in_facet = false;
    let mut in_loop = false;
    let mut normal = [0.0; 3];
    let mut vertices = Vec::new();

    for raw_line in text.split_inclusive('\n') {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("solid") if !in_solid && !in_facet && !in_loop => in_solid = true,
            Some("facet") if in_solid && !in_facet && !in_loop => {
                if parts.next() != Some("normal") {
                    return Err(malformed_stl());
                }
                for component in &mut normal {
                    *component = parse_ascii_f32(parts.next().ok_or_else(malformed_stl)?)?;
                }
                if parts.next().is_some() {
                    return Err(malformed_stl());
                }
                in_facet = true;
            }
            Some("outer") if in_facet && !in_loop => {
                if parts.next() != Some("loop") || parts.next().is_some() {
                    return Err(malformed_stl());
                }
                in_loop = true;
                vertices.clear();
            }
            Some("vertex") if in_loop => {
                let vertex = Point3::new(
                    parse_ascii_f32(parts.next().ok_or_else(malformed_stl)?)?,
                    parse_ascii_f32(parts.next().ok_or_else(malformed_stl)?)?,
                    parse_ascii_f32(parts.next().ok_or_else(malformed_stl)?)?,
                );
                if parts.next().is_some() {
                    return Err(malformed_stl());
                }
                vertices.push(vertex);
            }
            Some(marker @ "endloop") if in_loop => {
                if !has_terminator_separator(raw_line, marker) || vertices.len() != 3 {
                    return Err(malformed_stl());
                }
                in_loop = false;
            }
            Some(marker @ "endfacet") if in_facet && !in_loop => {
                if !has_terminator_separator(raw_line, marker) || vertices.len() != 3 {
                    return Err(malformed_stl());
                }
                let facet = if has_nan_vertex(&[vertices[0], vertices[1], vertices[2]]) {
                    zero_facet()
                } else {
                    let facet = Facet {
                        normal,
                        vertices: [vertices[0], vertices[1], vertices[2]],
                    };
                    stats.record(&facet);
                    facet
                };
                triangles.push(facet);
                vertices.clear();
                in_facet = false;
            }
            Some("endsolid") if in_solid && !in_facet && !in_loop => {
                in_solid = false;
            }
            _ => return Err(malformed_stl()),
        }
    }

    if in_solid || in_facet || in_loop || !vertices.is_empty() || triangles.is_empty() {
        return Err(malformed_stl());
    }

    Ok((triangles, stats.finish()))
}

// admesh/stlinit.cpp:257–266 checks the marker and one byte, then discards the tail.
fn has_terminator_separator(line: &str, marker: &str) -> bool {
    let next = line.trim_start().as_bytes().get(marker.len());
    matches!(next, Some(b' ' | b'\t' | b'\r' | b'\n'))
}

fn parse_ascii_f32(value: &str) -> Result<f32, SliceError> {
    value.parse().map_err(|_| malformed_stl())
}

fn has_nan_vertex(vertices: &[Point3; 3]) -> bool {
    vertices
        .iter()
        .any(|point| point.x.is_nan() || point.y.is_nan() || point.z.is_nan())
}

fn zero_facet() -> Facet {
    Facet {
        normal: [0.0; 3],
        vertices: [Point3::new(0.0, 0.0, 0.0); 3],
    }
}

fn malformed_stl() -> SliceError {
    SliceError::InvalidInput("malformed STL input".to_owned())
}
