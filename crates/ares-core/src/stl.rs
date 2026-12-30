mod ascii;
mod repair;

use crate::{InputFormat, Model, Point3, SliceError, Triangle};
use repair::{Facet, ReadStats};

pub(crate) struct LoadedStl {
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

    pub(crate) fn is_splittable(&self) -> bool {
        crate::mesh_slicer::has_second_patch(&self.triangles)
    }

    pub(crate) fn into_model(self) -> Model {
        let triangles = self
            .triangles
            .iter()
            .map(|face| {
                Triangle::new(face.map(|index| {
                    let point = self.vertices[index as usize];
                    Point3::new(point[0], point[1], point[2])
                }))
            })
            .collect();
        Model::new(InputFormat::Stl, triangles)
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
    Ok(LoadedStl {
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
        ascii::parse(input)
    }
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
