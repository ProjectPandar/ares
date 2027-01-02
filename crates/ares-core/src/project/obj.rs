//! OBJ geometry, materials and colours (`Format/OBJ.cpp:38-241`).

pub(crate) mod colour;
mod mtl;
mod number;
mod opencv;
mod parser;
mod tables;

use crate::{ProjectVolume, SliceError};

pub enum MtlLookup {
    Missing,
    Readable(Vec<u8>),
    Unreadable,
}

pub(crate) type MtlResolver<'a> = &'a dyn Fn(&str, &str) -> MtlLookup;

#[derive(Clone, Debug, Default)]
pub(crate) struct ObjMaterial {
    pub(crate) kd: [f32; 3],
    pub(crate) tr: f32,
    pub(crate) map_kd: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ObjInfo {
    pub(crate) vertex_colors: Vec<[f32; 4]>,
    pub(crate) face_colors: Vec<[f32; 4]>,
    pub(crate) uvs: Vec<[[f32; 2]; 3]>,
    pub(crate) material_ids: Vec<i32>,
    pub(crate) materials: Vec<ObjMaterial>,
    pub(crate) lost_material_name: String,
    pub(crate) has_uv_png: bool,
}

pub(crate) struct LoadedObj {
    pub(crate) volume: ProjectVolume,
    pub(crate) info: ObjInfo,
}

pub(crate) fn read(input: &[u8], filename: &str) -> Result<ProjectVolume, SliceError> {
    load(input, filename, &no_mtl).map(|loaded| loaded.volume)
}

fn no_mtl(_: &str, _: &str) -> MtlLookup {
    MtlLookup::Missing
}

fn usage_material(data: &parser::ObjData, face_index: usize) -> Option<&str> {
    if data.usemtls.len() == 1 {
        return Some(data.usemtls[0].name.as_str());
    }
    let face_index = face_index as i64;
    data.usemtls
        .iter()
        .find(|usage| face_index >= usage.face_start && face_index <= usage.face_end)
        .map(|usage| usage.name.as_str())
}

fn face_color(material: &mtl::Material) -> [f32; 4] {
    let merge_ka_kd = (0..3).all(|channel| material.ka[channel] + material.kd[channel] <= 1.0);
    let rgb: [f32; 3] = std::array::from_fn(|channel| {
        let value = if merge_ka_kd {
            material.ka[channel] + material.kd[channel]
        } else {
            material.kd[channel]
        };
        value.clamp(0.0, 1.0)
    });
    [rgb[0], rgb[1], rgb[2], 1.0]
}

fn record_face_material(
    info: &mut ObjInfo,
    data: &parser::ObjData,
    mtl_data: &mtl::MtlData,
    face_index: usize,
    uv: Option<[[f32; 2]; 3]>,
) {
    let Some(name) = usage_material(data, face_index) else {
        return;
    };
    let Some(material) = mtl_data.materials.get(name) else {
        if info.lost_material_name.is_empty() {
            info.lost_material_name = name.to_owned();
        }
        return;
    };
    info.face_colors.push(face_color(material));
    if let Some(uv) = uv {
        info.uvs.push(uv);
    }
    info.has_uv_png |= !material.map_kd.is_empty();
}

pub(crate) fn load(
    input: &[u8],
    filename: &str,
    resolve_mtl: MtlResolver<'_>,
) -> Result<LoadedObj, SliceError> {
    let data = parser::parse(input)?;
    let mut mtl_data = mtl::MtlData::default();
    for name in &data.mtllibs {
        if name.is_empty() {
            continue;
        }
        match resolve_mtl(filename, name) {
            MtlLookup::Missing => {}
            MtlLookup::Readable(bytes) => {
                if !mtl::parse(&bytes, &mut mtl_data) {
                    return Err(invalid("load mtl in obj: failed to parse"));
                }
            }
            MtlLookup::Unreadable => {
                return Err(invalid("load mtl in obj: failed to parse"));
            }
        }
    }

    let mut triangles = Vec::new();
    let mut all_uvs: Vec<Option<[[f32; 2]; 3]>> = Vec::new();
    let mut index = 0;
    while index < data.vertices.len() {
        if data.vertices[index] == -1 {
            index += 1;
            continue;
        }
        let start = index;
        while index < data.vertices.len() && data.vertices[index] != -1 {
            index += 1;
        }
        let uv_at = |corner: usize| -> [f32; 2] {
            let index = data.uv_vertices[start + corner];
            if index < 0 {
                return [0.0, 0.0];
            }
            data.texture_coordinates
                .get(index as usize)
                .copied()
                .unwrap_or([0.0, 0.0])
        };
        let face = &data.vertices[start..index];
        if face.len() > 4 {
            return Err(invalid(
                "The file contains polygons with more than 4 vertices.",
            ));
        }
        if face.len() < 3 {
            return Err(invalid(
                "The file contains polygons with less than 2 vertices.",
            ));
        }
        for &corner in face {
            if corner < 0 || corner as usize >= data.positions.len() {
                return Err(invalid("The file contains invalid vertex index."));
            }
        }
        triangles.push([face[0] as u32, face[1] as u32, face[2] as u32]);
        if data.texture_coordinates.is_empty() {
            all_uvs.push(None);
        } else {
            all_uvs.push(Some([uv_at(0), uv_at(1), uv_at(2)]));
        }
        if face.len() == 4 {
            triangles.push([face[0] as u32, face[2] as u32, face[3] as u32]);
            if data.texture_coordinates.is_empty() {
                all_uvs.push(None);
            } else {
                all_uvs.push(Some([uv_at(0), uv_at(2), uv_at(3)]));
            }
        }
    }

    let mut info = ObjInfo {
        has_uv_png: false,
        ..ObjInfo::default()
    };
    if data.has_vertex_color {
        info.vertex_colors = data
            .colors
            .iter()
            .map(|color| {
                [
                    color[0].clamp(0.0, 1.0),
                    color[1].clamp(0.0, 1.0),
                    color[2].clamp(0.0, 1.0),
                    color[3].clamp(0.0, 1.0),
                ]
            })
            .collect();
    }

    let exist_mtl = data.mtllibs.iter().any(|name| !name.is_empty());
    if exist_mtl {
        for order in &mtl_data.orders {
            if let Some(material) = mtl_data.materials.get(order) {
                info.materials.push(ObjMaterial {
                    kd: material.kd,
                    tr: material.tr,
                    map_kd: material.map_kd.clone(),
                });
            }
        }
        let material_index = |name: &str| -> i32 {
            mtl_data
                .orders
                .iter()
                .position(|order| order == name)
                .map_or(-1, |index| index as i32)
        };
        info.material_ids = vec![-1; triangles.len()];
        for (face_index, slot) in info.material_ids.iter_mut().enumerate() {
            if let Some(name) = usage_material(&data, face_index) {
                *slot = material_index(name);
            }
        }
        for face_index in 0..triangles.len() {
            let uv = all_uvs.get(face_index).copied().flatten();
            record_face_material(&mut info, &data, &mtl_data, face_index, uv);
        }
    }

    if triangles.is_empty() {
        return Err(invalid(
            "This OBJ file couldn't be read because it's empty.",
        ));
    }
    let positions = data.positions;
    super::indexed_winding::flip_if_negative(&positions, &mut triangles, |index| index as usize);
    // `OBJ.cpp:221`, `Model.cpp:2793-2808`, `TriangleMesh.cpp:353-363`:
    // `TriangleMesh(its)` caches `m_stats.volume` from the raw OBJ vertices
    // before import centering translates them by `-center` (det = 1).
    let pre_center_volume = crate::its_volume::its_volume(&positions, triangles.iter().copied());
    let mut volume = ProjectVolume::indexed_model_part(positions, triangles, filename, 0);
    volume.set_stats_volume(pre_center_volume);
    // `Model.cpp:2793-2808`: the import centering shift is recorded in
    // `source.mesh_offset`, independent of later volume/object transforms.
    let matrix = volume.transform().to_column_major();
    volume.source_provenance.offset = [Some(matrix[12]), Some(matrix[13]), Some(matrix[14])];
    Ok(LoadedObj { volume, info })
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
