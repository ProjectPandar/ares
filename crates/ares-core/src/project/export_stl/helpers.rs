use super::*;

pub(super) fn leaf_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
}

pub(super) fn unsupported(reason: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(reason.to_owned())
}

/// Exact cleanup of one indexed shell (`MeshRepair.cpp::repair_its`
/// single-shell exact branch), shared with the sliced-route repair.
/// Vertices are only read for coincidence and convexity classification;
/// `faces` is rewritten in place when cleanup changes it. Returns the
/// provenance group of each output face: the source face indices that
/// mapped to it (degenerate sources map nowhere).
pub(crate) fn exact_cleanup_indexed(
    vertices: &[[f32; 3]],
    faces: &mut Vec<[usize; 3]>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    repair::exact_cleanup(vertices, faces)
}

/// Sliced-route variant (`docs/architecture/cli-repair-planar-hole-fill.md`):
/// exact cleanup plus the exact-planar hole fill. Only the sliced
/// repair path calls this; STL export stays on `exact_cleanup_indexed`.
pub(crate) fn exact_cleanup_indexed_sliced(
    vertices: &[[f32; 3]],
    faces: &mut Vec<[usize; 3]>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    repair::exact_cleanup_sliced(vertices, faces)
}

pub(super) fn invalid(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(reason.into())
}

pub(super) type Vertex = [f32; 3];
pub(super) type Face = [usize; 3];

pub(super) fn coordinate_key(vertex: Vertex) -> [u32; 3] {
    vertex.map(|value| if value == 0.0 { 0 } else { value.to_bits() })
}

pub(super) fn minus<T: Copy + std::ops::Sub<Output = T>>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(super) fn cross<T: Copy + std::ops::Mul<Output = T> + std::ops::Sub<Output = T>>(
    [x, y, z]: [T; 3],
    [a, b, c]: [T; 3],
) -> [T; 3] {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}

pub(super) fn dot<T: Copy + std::ops::Mul<Output = T> + std::ops::Add<Output = T>>(
    [x, y, z]: [T; 3],
    [a, b, c]: [T; 3],
) -> T {
    x * a + (y * b + z * c)
}

pub(super) fn normalized(v: Vertex) -> Vertex {
    let squared = dot(v, v);
    if squared > 0.0 {
        let length = squared.sqrt();
        v.map(|x| x / length)
    } else {
        v
    }
}

pub(super) fn write_binary(vertices: &[Vertex], faces: &[Face]) -> Result<Vec<u8>, SliceError> {
    // TriangleMesh::write_binary -> its_write_stl_binary: empty label and attributes.
    let count = u32::try_from(faces.len()).map_err(|_| invalid("too many STL faces"))?;
    let mut bytes = Vec::with_capacity(84 + 50 * faces.len());
    bytes.resize(80, 0);
    bytes.extend(count.to_le_bytes());
    for face in faces {
        let [a, b, c] = face.map(|index| vertices[index]);
        let normal = normalized(cross(minus(b, a), minus(c, b)));
        for component in [normal, a, b, c].into_iter().flatten() {
            if !component.is_finite() {
                return Err(invalid("non-finite STL output component"));
            }
            bytes.extend(component.to_le_bytes());
        }
        bytes.extend([0, 0]);
    }
    Ok(bytes)
}
