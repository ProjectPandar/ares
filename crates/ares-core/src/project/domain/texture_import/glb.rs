//! Pure-Rust glTF/GLB subset matching the Assimp importer path used by
//! `Format/AssimpImport.cpp:60-93,188-334` for the coloured import fixtures:
//! `Triangulate | GenNormals | PreTransformVertices | SortByPType`, with the
//! glTF vertex first-use ordering and flat-normal vertex duplication.
use super::TexturedMesh;
mod material;
use crate::SliceError;
use material::load_materials;
use serde_json::Value;
fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
fn index(value: &Value, key: &str) -> Option<usize> {
    value.get(key).and_then(Value::as_u64).map(|v| v as usize)
}
fn read_accessor(
    doc: &Value,
    bin: &[u8],
    accessor_index: usize,
) -> Result<(Vec<f64>, usize, usize), SliceError> {
    let accessors = array(doc, "accessors");
    let accessor = accessors
        .get(accessor_index)
        .ok_or_else(|| invalid("bad accessor"))?;
    let views = array(doc, "bufferViews");
    let view = views
        .get(index(accessor, "bufferView").ok_or_else(|| invalid("bad bufferView"))?)
        .ok_or_else(|| invalid("bad bufferView"))?;
    let count = index(accessor, "count").ok_or_else(|| invalid("bad accessor count"))?;
    let component = index(accessor, "componentType").ok_or_else(|| invalid("bad componentType"))?;
    let kind = accessor.get("type").and_then(Value::as_str).unwrap_or("");
    let components = match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return Err(invalid("unsupported accessor type")),
    };
    let size = match component {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err(invalid("unsupported component type")),
    };
    let stride = index(view, "byteStride").unwrap_or(size * components);
    let start = index(view, "byteOffset").unwrap_or(0) + index(accessor, "byteOffset").unwrap_or(0);
    let mut values = Vec::with_capacity(count * components);
    for element in 0..count {
        for component_index in 0..components {
            let offset = start + element * stride + component_index * size;
            let bytes = bin
                .get(offset..offset + size)
                .ok_or_else(|| invalid("truncated accessor"))?;
            let value = match component {
                5120 => f64::from(bytes[0] as i8),
                5121 => f64::from(bytes[0]),
                5122 => f64::from(i16::from_le_bytes([bytes[0], bytes[1]])),
                5123 => f64::from(u16::from_le_bytes([bytes[0], bytes[1]])),
                5125 => f64::from(u32::from_le_bytes(bytes.try_into().unwrap())),
                _ => f64::from(f32::from_le_bytes(bytes.try_into().unwrap())),
            };
            values.push(value);
        }
    }
    Ok((values, components, component))
}
fn node_matrix(node: &Value) -> [f64; 16] {
    if let Some(matrix) = node.get("matrix").and_then(Value::as_array) {
        let values: Vec<f64> = matrix.iter().filter_map(Value::as_f64).collect();
        if values.len() == 16 {
            return values.try_into().unwrap();
        }
    }
    let t = node.get("translation").and_then(Value::as_array);
    let r = node.get("rotation").and_then(Value::as_array);
    let s = node.get("scale").and_then(Value::as_array);
    let tx = t
        .and_then(|v| v.first())
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let ty = t
        .and_then(|v| v.get(1))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let tz = t
        .and_then(|v| v.get(2))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let (qx, qy, qz, qw) = r.map_or((0.0, 0.0, 0.0, 1.0), |v| {
        (
            v.first().and_then(Value::as_f64).unwrap_or(0.0),
            v.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            v.get(2).and_then(Value::as_f64).unwrap_or(0.0),
            v.get(3).and_then(Value::as_f64).unwrap_or(1.0),
        )
    });
    let (sx, sy, sz) = s.map_or((1.0, 1.0, 1.0), |v| {
        (
            v.first().and_then(Value::as_f64).unwrap_or(1.0),
            v.get(1).and_then(Value::as_f64).unwrap_or(1.0),
            v.get(2).and_then(Value::as_f64).unwrap_or(1.0),
        )
    });
    let xx = 1.0 - 2.0 * (qy * qy + qz * qz);
    let xy = 2.0 * (qx * qy - qz * qw);
    let xz = 2.0 * (qx * qz + qy * qw);
    let yx = 2.0 * (qx * qy + qz * qw);
    let yy = 1.0 - 2.0 * (qx * qx + qz * qz);
    let yz = 2.0 * (qy * qz - qx * qw);
    let zx = 2.0 * (qx * qz - qy * qw);
    let zy = 2.0 * (qy * qz + qx * qw);
    let zz = 1.0 - 2.0 * (qx * qx + qy * qy);
    [
        xx * sx,
        xy * sy,
        xz * sz,
        0.0,
        yx * sx,
        yy * sy,
        yz * sz,
        0.0,
        zx * sx,
        zy * sy,
        zz * sz,
        0.0,
        tx,
        ty,
        tz,
        1.0,
    ]
}
fn multiply(a: [f64; 16], b: [f64; 16]) -> [f64; 16] {
    let mut out = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            out[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
        }
    }
    out
}
fn transform(matrix: [f64; 16], point: [f64; 3]) -> [f64; 3] {
    [
        (matrix[0] * point[0] + matrix[4] * point[1] + matrix[8] * point[2] + matrix[12]) as f32
            as f64,
        (matrix[1] * point[0] + matrix[5] * point[1] + matrix[9] * point[2] + matrix[13]) as f32
            as f64,
        (matrix[2] * point[0] + matrix[6] * point[1] + matrix[10] * point[2] + matrix[14]) as f32
            as f64,
    ]
}
fn collect_primitives(
    doc: &Value,
    node_index: usize,
    parent: [f64; 16],
    primitives: &mut Vec<(usize, usize, [f64; 16], usize)>,
) {
    let nodes = array(doc, "nodes");
    let Some(node) = nodes.get(node_index) else {
        return;
    };
    let world = multiply(parent, node_matrix(node));
    if let Some(mesh_index) = index(node, "mesh") {
        push_primitives(doc, mesh_index, world, primitives);
    }
    for child in array(node, "children") {
        if let Some(child) = child.as_u64() {
            collect_primitives(doc, child as usize, world, primitives);
        }
    }
}

fn push_primitives(
    doc: &Value,
    mesh_index: usize,
    world: [f64; 16],
    primitives: &mut Vec<(usize, usize, [f64; 16], usize)>,
) {
    let Some(mesh) = array(doc, "meshes").get(mesh_index) else {
        return;
    };
    for (primitive_index, primitive) in array(mesh, "primitives").iter().enumerate() {
        if index(primitive, "mode").unwrap_or(4) != 4 {
            continue;
        }
        let material = primitive
            .get("material")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        primitives.push((mesh_index, primitive_index, world, material));
    }
}
pub fn load_glb_textured_mesh(input: &[u8]) -> Result<TexturedMesh, SliceError> {
    if input.len() < 12 || &input[..4] != b"glTF" {
        return Err(invalid("not a GLB file"));
    }
    let length = u32::from_le_bytes(input[8..12].try_into().unwrap()) as usize;
    let mut offset = 12usize;
    let mut doc: Option<Value> = None;
    let mut bin: &[u8] = &[];
    while offset + 8 <= input.len().min(length) {
        let chunk_length =
            u32::from_le_bytes(input[offset..offset + 4].try_into().unwrap()) as usize;
        let kind = u32::from_le_bytes(input[offset + 4..offset + 8].try_into().unwrap());
        let start = offset + 8;
        let end = start
            .checked_add(chunk_length)
            .ok_or_else(|| invalid("bad GLB chunk"))?;
        if end > input.len() {
            return Err(invalid("truncated GLB chunk"));
        }
        if kind == 0x4E4F534A {
            doc = Some(
                serde_json::from_slice(&input[start..end]).map_err(|_| invalid("bad glTF JSON"))?,
            );
        } else if kind == 0x004E4942 {
            bin = &input[start..end];
        }
        offset = end;
    }
    let doc = doc.ok_or_else(|| invalid("missing glTF JSON"))?;
    let mut primitives = Vec::new();
    let scenes = array(&doc, "scenes");
    let scene_index = index(&doc, "scene").unwrap_or(0);
    if let Some(scene) = scenes.get(scene_index) {
        for node in array(scene, "nodes") {
            if let Some(node) = node.as_u64() {
                collect_primitives(
                    &doc,
                    node as usize,
                    [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
                        1.0,
                    ],
                    &mut primitives,
                );
            }
        }
    }
    if primitives.is_empty() {
        return Err(invalid("glTF scene has no triangle primitives"));
    }
    let meshes = array(&doc, "meshes");
    let mut out = TexturedMesh::default();
    let mut vertex_offset = 0usize;
    for (mesh_index, primitive_index, matrix, material) in primitives {
        let mesh = &meshes[mesh_index];
        let primitive = array(mesh, "primitives")
            .get(primitive_index)
            .ok_or_else(|| invalid("missing primitive"))?;
        let attributes = primitive
            .get("attributes")
            .ok_or_else(|| invalid("missing attributes"))?;
        let position_index =
            index(attributes, "POSITION").ok_or_else(|| invalid("missing POSITION"))?;
        let (positions, _, _) = read_accessor(&doc, bin, position_index)?;
        let (uvs, _, _) = match index(attributes, "TEXCOORD_0") {
            Some(index) => read_accessor(&doc, bin, index)?,
            None => (Vec::new(), 0, 0),
        };
        let (indices, _, _) = match index(primitive, "indices") {
            Some(index) => read_accessor(&doc, bin, index)?,
            None => ((0..positions.len() / 3).map(|v| v as f64).collect(), 0, 0),
        };
        let has_normals = attributes.get("NORMAL").is_some();
        let (order, triangles) = build_triangles(&indices, positions.len())?;
        let base_positions: Vec<[f32; 3]> = order
            .iter()
            .map(|&raw| {
                transform(
                    matrix,
                    [
                        positions[raw * 3],
                        positions[raw * 3 + 1],
                        positions[raw * 3 + 2],
                    ],
                )
            })
            .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
            .collect();
        let base_uvs: Vec<[f32; 2]> = order
            .iter()
            .map(|&raw| {
                if raw * 2 + 1 < uvs.len() {
                    [uvs[raw * 2] as f32, uvs[raw * 2 + 1] as f32]
                } else {
                    [0.0, 0.0]
                }
            })
            .collect();
        let (vertices, uvs_out, faces) = if has_normals {
            (base_positions.clone(), base_uvs.clone(), triangles)
        } else {
            split_flat_vertices(&base_positions, &base_uvs, triangles)
        };
        let count = vertices.len();
        let face_count = faces.len();
        out.vertices.extend(vertices);
        out.uvs.extend(uvs_out);
        out.indices.extend(faces.into_iter().map(|face| {
            [
                face[0] as u32 + vertex_offset as u32,
                face[1] as u32 + vertex_offset as u32,
                face[2] as u32 + vertex_offset as u32,
            ]
        }));
        out.material_ids
            .extend(std::iter::repeat_n(material as i32, face_count));
        vertex_offset += count;
    }
    load_materials(&doc, bin, &mut out)?;
    Ok(out)
}

fn build_triangles(
    indices: &[f64],
    position_len: usize,
) -> Result<(Vec<usize>, Vec<[usize; 3]>), SliceError> {
    let mut order: Vec<usize> = Vec::new();
    let mut remap = vec![usize::MAX; position_len / 3];
    let mut triangles = Vec::with_capacity(indices.len() / 3);
    for chunk in indices.as_chunks::<3>().0 {
        let mut face = [0usize; 3];
        for corner in 0..3 {
            let raw = chunk[corner] as usize;
            if raw * 3 + 2 >= position_len {
                return Err(invalid("glTF index out of range"));
            }
            if remap[raw] == usize::MAX {
                remap[raw] = order.len();
                order.push(raw);
            }
            face[corner] = remap[raw];
        }
        triangles.push(face);
    }
    Ok((order, triangles))
}

type SplitFlat = (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[usize; 3]>);

fn split_flat_vertices(
    base_positions: &[[f32; 3]],
    base_uvs: &[[f32; 2]],
    triangles: Vec<[usize; 3]>,
) -> SplitFlat {
    let mut used = vec![false; base_positions.len()];
    let mut positions = base_positions.to_vec();
    let mut uvs = base_uvs.to_vec();
    let mut faces = Vec::with_capacity(triangles.len());
    for face in triangles {
        let mut out_face = [0usize; 3];
        for corner in 0..3 {
            let vertex = face[corner];
            if !used[vertex] {
                used[vertex] = true;
                out_face[corner] = vertex;
                continue;
            }
            let index = positions.len();
            positions.push(base_positions[vertex]);
            uvs.push(base_uvs[vertex]);
            out_face[corner] = index;
        }
        faces.push(out_face);
    }
    (positions, uvs, faces)
}
