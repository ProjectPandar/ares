//! Pure-Rust glTF/GLB subset matching the Assimp importer path used by
//! `Format/AssimpImport.cpp:60-93,188-334` for the coloured import fixtures:
//! `Triangulate | GenNormals | PreTransformVertices | SortByPType`, with the
//! glTF vertex first-use ordering and flat-normal vertex duplication.
use super::TexturedMesh;
use crate::SliceError;
use serde_json::Value;

mod material;
mod transform;

use material::load_materials;
use transform::{Matrix, determinant, multiply, node_matrix, transform};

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
    let accessor = array(doc, "accessors")
        .get(accessor_index)
        .ok_or_else(|| invalid("bad accessor"))?;
    let view = array(doc, "bufferViews")
        .get(index(accessor, "bufferView").ok_or_else(|| invalid("bad bufferView"))?)
        .ok_or_else(|| invalid("bad bufferView"))?;
    let count = index(accessor, "count").ok_or_else(|| invalid("bad accessor count"))?;
    let component = index(accessor, "componentType").ok_or_else(|| invalid("bad componentType"))?;
    let components = match accessor.get("type").and_then(Value::as_str).unwrap_or("") {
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
    let element = size * components;
    let stride = index(view, "byteStride").unwrap_or(element);
    if stride < element {
        return Err(invalid("bad accessor stride"));
    }
    let view_start = index(view, "byteOffset").unwrap_or(0);
    let view_length = index(view, "byteLength").ok_or_else(|| invalid("bad bufferView"))?;
    let view_end = view_start
        .checked_add(view_length)
        .ok_or_else(|| invalid("bad bufferView"))?;
    if view_end > bin.len() {
        return Err(invalid("truncated bufferView"));
    }
    let start = view_start
        .checked_add(index(accessor, "byteOffset").unwrap_or(0))
        .ok_or_else(|| invalid("bad accessor offset"))?;
    let needed = count
        .checked_mul(stride)
        .ok_or_else(|| invalid("accessor count too large"))?;
    let end = start
        .checked_add(needed)
        .ok_or_else(|| invalid("accessor count too large"))?;
    if count == 0 || end > view_end || end > bin.len() {
        return Err(invalid("truncated accessor"));
    }
    if accessor.get("sparse").is_some() {
        return Err(invalid("unsupported sparse accessor"));
    }
    let mut values = Vec::with_capacity(count * components);
    for element_index in 0..count {
        for component_index in 0..components {
            let offset = start + element_index * stride + component_index * size;
            let bytes = &bin[offset..offset + size];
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

fn collect_primitives(
    doc: &Value,
    node_index: usize,
    parent: Matrix,
    visiting: &mut [bool],
    primitives: &mut Vec<(usize, usize, Matrix, Option<usize>)>,
) -> Result<(), SliceError> {
    let node = array(doc, "nodes")
        .get(node_index)
        .ok_or_else(|| invalid("bad glTF node"))?;
    if visiting[node_index] {
        return Err(invalid("glTF node graph contains a cycle"));
    }
    visiting[node_index] = true;
    let world = multiply(parent, node_matrix(node));
    if let Some(mesh_index) = index(node, "mesh") {
        push_primitives(doc, mesh_index, world, primitives)?;
    }
    for child in array(node, "children") {
        let child = child.as_u64().ok_or_else(|| invalid("bad glTF child"))? as usize;
        collect_primitives(doc, child, world, visiting, primitives)?;
    }
    visiting[node_index] = false;
    Ok(())
}

fn push_primitives(
    doc: &Value,
    mesh_index: usize,
    world: Matrix,
    primitives: &mut Vec<(usize, usize, Matrix, Option<usize>)>,
) -> Result<(), SliceError> {
    let mesh = array(doc, "meshes")
        .get(mesh_index)
        .ok_or_else(|| invalid("bad glTF mesh"))?;
    for (primitive_index, primitive) in array(mesh, "primitives").iter().enumerate() {
        if index(primitive, "mode").unwrap_or(4) != 4 {
            continue;
        }
        let material = primitive
            .get("material")
            .and_then(Value::as_u64)
            .map(|v| v as usize);
        primitives.push((mesh_index, primitive_index, world, material));
    }
    Ok(())
}

type SplitFlat = (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[usize; 3]>);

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
            if raw >= position_len / 3 {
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
    if let Some(required) = doc.get("extensionsRequired").and_then(Value::as_array)
        && let Some(extension) = required.first()
    {
        return Err(invalid(&format!(
            "unsupported required glTF extension: {}",
            extension.as_str().unwrap_or("unknown")
        )));
    }
    let nodes = array(&doc, "nodes");
    let mut primitives = Vec::new();
    let scenes = array(&doc, "scenes");
    let scene_index = index(&doc, "scene").unwrap_or(0);
    let mut visiting = vec![false; nodes.len()];
    if let Some(scene) = scenes.get(scene_index) {
        for node in array(scene, "nodes") {
            let node = node
                .as_u64()
                .ok_or_else(|| invalid("bad glTF scene node"))? as usize;
            collect_primitives(
                &doc,
                node,
                [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
                ],
                &mut visiting,
                &mut primitives,
            )?;
        }
    }
    if primitives.is_empty() {
        return Err(invalid("glTF scene has no triangle primitives"));
    }
    let material_count = array(&doc, "materials").len();
    let default_key = material_count;
    let mut used_materials: Vec<usize> = Vec::new();
    let mut material_ids = Vec::with_capacity(primitives.len());
    for &(_, _, _, material) in &primitives {
        let key = match material {
            Some(index) if index < material_count => index,
            Some(_) => return Err(invalid("glTF material index out of range")),
            None => default_key,
        };
        let output = match used_materials.iter().position(|&used| used == key) {
            Some(position) => position,
            None => {
                used_materials.push(key);
                used_materials.len() - 1
            }
        };
        material_ids.push(output);
    }
    if !used_materials.contains(&default_key) {
        used_materials.push(default_key);
    }
    let meshes = array(&doc, "meshes");
    let mut out = TexturedMesh::default();
    let mut vertex_offset = 0usize;
    for (primitive_index, (mesh_index, primitive_in_mesh, matrix, _)) in
        primitives.into_iter().enumerate()
    {
        let mesh = &meshes[mesh_index];
        let primitive = array(mesh, "primitives")
            .get(primitive_in_mesh)
            .ok_or_else(|| invalid("missing primitive"))?;
        let attributes = primitive
            .get("attributes")
            .ok_or_else(|| invalid("missing attributes"))?;
        let position_index =
            index(attributes, "POSITION").ok_or_else(|| invalid("missing POSITION"))?;
        let (positions, _, _) = read_accessor(&doc, bin, position_index)?;
        if positions.len() % 3 != 0 {
            return Err(invalid("bad POSITION accessor"));
        }
        let (uvs, _, _) = match index(attributes, "TEXCOORD_0") {
            Some(index) => read_accessor(&doc, bin, index)?,
            None => (Vec::new(), 0, 0),
        };
        let (indices, _, _) = match index(primitive, "indices") {
            Some(index) => read_accessor(&doc, bin, index)?,
            None => ((0..positions.len() / 3).map(|v| v as f64).collect(), 0, 0),
        };
        let has_normals = attributes.get("NORMAL").is_some();
        let (order, mut triangles) = build_triangles(&indices, positions.len())?;
        let mirror = determinant(matrix) < 0.0;
        if mirror {
            for face in &mut triangles {
                face.swap(0, 2);
            }
        }
        let base_positions: Vec<[f32; 3]> = order
            .iter()
            .map(|&raw| {
                transform(
                    matrix,
                    [
                        positions[raw * 3] as f32,
                        positions[raw * 3 + 1] as f32,
                        positions[raw * 3 + 2] as f32,
                    ],
                )
            })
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
        out.material_ids.extend(std::iter::repeat_n(
            material_ids[primitive_index] as i32,
            face_count,
        ));
        vertex_offset += count;
    }
    load_materials(&doc, bin, default_key, &used_materials, &mut out)?;
    Ok(out)
}
