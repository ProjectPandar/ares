//! Geometry subset of OrcaSlicer's `Format/DRC.cpp`.

use draco_core::{
    DataType, DecoderBuffer, EncoderBuffer, EncoderOptions, FaceIndex, GeometryAttributeType, Mesh,
    MeshDecoder, MeshEncoder, PointAttribute, PointIndex,
};

use crate::{ProjectVolume, SliceError};

pub(crate) fn read(input: &[u8], filename: &str) -> Result<ProjectVolume, SliceError> {
    let mut buffer = DecoderBuffer::new(input);
    let mut mesh = Mesh::new();
    MeshDecoder::new()
        .decode(&mut buffer, &mut mesh)
        .map_err(|_| failed())?;

    let positions = positions(&mesh)?;
    let vertices = vertices(positions)?;
    let mut triangles = triangles(&mesh, positions, vertices.len())?;
    // TriangleMesh.cpp:1479-1496 flips negative-volume meshes.
    super::indexed_winding::flip_if_negative(&vertices, &mut triangles, |index| index as usize);
    // Format/DRC.cpp:95-118, Model.cpp:2793-2808, TriangleMesh.cpp:353-363:
    // `TriangleMesh(its)` caches `m_stats.volume` on raw decoded vertices
    // before centering shifts them by `-center` (det = 1).
    let pre_center_volume = crate::its_volume::its_volume(&vertices, triangles.iter().copied());
    let mut volume = ProjectVolume::indexed_model_part(vertices, triangles, filename, 0);
    volume.set_stats_volume(pre_center_volume);
    let matrix = volume.transform().to_column_major();
    volume.source_provenance.offset = [Some(matrix[12]), Some(matrix[13]), Some(matrix[14])];
    Ok(volume)
}

fn positions(mesh: &Mesh) -> Result<&PointAttribute, SliceError> {
    let id = mesh.named_attribute_id(GeometryAttributeType::Position);
    if id < 0 {
        return Err(failed());
    }
    mesh.try_attribute(id).map_err(|_| failed())
}

fn vertices(positions: &PointAttribute) -> Result<Vec<[f32; 3]>, SliceError> {
    let count = positions.size();
    let data = positions.buffer().data();
    let base = usize::try_from(positions.byte_offset()).map_err(|_| failed())?;
    let stride = usize::try_from(positions.byte_stride()).map_err(|_| failed())?;
    let width = positions.data_type().byte_length();
    if width == 0 || positions.num_components() < 3 {
        return Err(failed());
    }
    let mut vertices = Vec::with_capacity(count);
    for index in 0..count {
        let mut vertex = [0.0; 3];
        for (component, slot) in vertex.iter_mut().enumerate() {
            let start = index
                .checked_mul(stride)
                .and_then(|offset| offset.checked_add(base))
                .and_then(|offset| offset.checked_add(component * width))
                .ok_or_else(failed)?;
            let end = start.checked_add(width).ok_or_else(failed)?;
            let bytes = data.get(start..end).ok_or_else(failed)?;
            *slot = scalar_as_f32(positions.data_type(), bytes)?;
        }
        vertices.push(vertex);
    }
    Ok(vertices)
}

fn scalar_as_f32(kind: DataType, bytes: &[u8]) -> Result<f32, SliceError> {
    macro_rules! scalar {
        ($ty:ty) => {{
            let array: [u8; std::mem::size_of::<$ty>()] = bytes.try_into().map_err(|_| failed())?;
            <$ty>::from_le_bytes(array)
        }};
    }
    let value = match kind {
        DataType::Int8 => f32::from(scalar!(i8)),
        DataType::Uint8 => f32::from(scalar!(u8)),
        DataType::Int16 => f32::from(scalar!(i16)),
        DataType::Uint16 => f32::from(scalar!(u16)),
        DataType::Int32 => scalar!(i32) as f32,
        DataType::Uint32 => scalar!(u32) as f32,
        DataType::Int64 => scalar!(i64) as f32,
        DataType::Uint64 => scalar!(u64) as f32,
        DataType::Float32 => scalar!(f32),
        DataType::Float64 => scalar!(f64) as f32,
        DataType::Bool => u8::from(scalar!(u8) != 0) as f32,
        DataType::Invalid => return Err(failed()),
    };
    Ok(value)
}

fn triangles(
    mesh: &Mesh,
    positions: &PointAttribute,
    num_vertices: usize,
) -> Result<Vec<[u32; 3]>, SliceError> {
    // DRC.cpp:79-93 maps face corners through the position attribute and
    // rejects indices outside the point and vertex tables.
    let num_points = mesh.num_points();
    let mut triangles = Vec::with_capacity(mesh.num_faces());
    for index in 0..mesh.num_faces() {
        let face_index = u32::try_from(index).map_err(|_| failed())?;
        let face = mesh.face(FaceIndex(face_index));
        let mut triangle = [0u32; 3];
        for (slot, point) in triangle.iter_mut().zip(face) {
            let vertex = if (point.0 as usize) < num_points {
                positions.mapped_index(point).0 as usize
            } else {
                num_vertices
            };
            if vertex >= num_vertices {
                return Err(failed());
            }
            *slot = u32::try_from(vertex).map_err(|_| failed())?;
        }
        triangles.push(triangle);
    }
    Ok(triangles)
}

fn failed() -> SliceError {
    SliceError::InvalidInput("Loading of a model file failed.".to_owned())
}

/// Writes the Draco mesh of `vertices`/`faces` with the same encoder settings
/// as `Format/DRC.cpp:127-177`: speed 0 and POSITION quantization `bits`
/// (`drc_bits`, 0 = lossless, 8..30 lossy).
pub(crate) fn write(
    vertices: &[[f32; 3]],
    faces: &[[usize; 3]],
    bits: i32,
) -> Result<Vec<u8>, SliceError> {
    if !(0..=30).contains(&bits) {
        return Err(SliceError::InvalidInput(format!(
            "invalid Draco quantization bits {bits}"
        )));
    }
    let mut mesh = Mesh::new();
    let mut positions = PointAttribute::new();
    positions.init(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        vertices.len(),
    );
    for (index, vertex) in vertices.iter().enumerate() {
        for (component, value) in vertex.iter().enumerate() {
            positions
                .buffer_mut()
                .write((index * 3 + component) * 4, &value.to_le_bytes());
        }
    }
    mesh.add_attribute(positions);
    mesh.set_num_points(vertices.len());
    mesh.set_num_faces(faces.len());
    for (index, face) in faces.iter().enumerate() {
        let [a, b, c] = face.map(|vertex| PointIndex(vertex as u32));
        mesh.set_face(FaceIndex(index as u32), [a, b, c]);
    }
    let mut options = EncoderOptions::new();
    options.set_global_int("encoding_speed", 0);
    options.set_global_int("decoding_speed", 0);
    options.set_attribute_quantization(0, bits);
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);
    let mut buffer = EncoderBuffer::new();
    encoder
        .encode(&options, &mut buffer)
        .map_err(|error| SliceError::InvalidInput(format!("Failed to encode DRC file: {error}")))?;
    Ok(buffer.data().to_vec())
}
