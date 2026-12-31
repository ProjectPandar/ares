use std::collections::HashMap;

use super::super::{
    ArchiveLimits, PackagePath, ProjectArchive, Transform3d,
    model_settings::Metadata,
    model_xml::{Build, ModelDocument},
    xml::{XmlRole, deserialize_xml},
};
use super::{MODEL, SETTINGS, deferred, invalid};
use crate::SliceError;
use crate::project::facets_annotation::FacetsAnnotation;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mesh {
    pub name: String,
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[usize; 3]>,
    pub paint_color: FacetsAnnotation,
    pub paint_supports: FacetsAnnotation,
    pub paint_seam: FacetsAnnotation,
    pub paint_fuzzy_skin: FacetsAnnotation,
    pub paint_texture: [FacetsAnnotation; 8],
    pub use_f32_vertices: bool,
    pub source_offset: [f64; 3],
    /// The loaded mesh, shared by the clones of one CLI input.
    pub loaded: Option<crate::ProjectMesh>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Object {
    pub name: String,
    pub(super) backup_id: Option<i32>,
    pub(super) backup_id_floor: i64,
    /// CLI model creation order (`ProjectObject::id`) used for Native's
    /// pointer-order `model_settings.config` object stream.
    pub(super) creation_order: u32,
    pub(super) instances: Vec<Instance>,
    pub(super) parts: Vec<Part>,
    pub(super) metadata: Vec<Metadata>,
    pub(super) auto_drop: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Instance {
    pub transform: Transform3d,
    pub printable: bool,
    pub assemble: Option<(Transform3d, [f64; 3])>,
}

impl Instance {
    fn at([x, y, z]: [f64; 3]) -> Self {
        Self::from_transform(Transform3d::from_rows([
            [1.0, 0.0, 0.0, x],
            [0.0, 1.0, 0.0, y],
            [0.0, 0.0, 1.0, z],
            [0.0, 0.0, 0.0, 1.0],
        ]))
    }
    fn from_transform(transform: Transform3d) -> Self {
        Self {
            transform,
            printable: true,
            assemble: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SavedModel {
    pub objects: Vec<Object>,
    pub metadata: std::collections::BTreeMap<String, String>,
    pub thumbnails: Vec<Metadata>,
    pub(super) cut_information: Option<(String, Vec<u8>)>,
    pub(super) cli_loaded_object_id: u32,
    pub(crate) cli_repair_id_offset: u32,
    pub(super) saved_plate_count: u32,
    pub(super) texture_members: Vec<(String, Vec<u8>)>,
}

impl SavedModel {
    /// Transforms keep only the selected plate, but new ids follow those of all plates.
    pub(super) fn set_backup_id_floor(&mut self, floor: i64) {
        for object in &mut self.objects {
            object.backup_id_floor = floor;
        }
    }
}

pub(super) fn cut_mesh_center_shift(object: &crate::ProjectObject) -> Option<f64> {
    let bounds = object
        .volumes()
        .first()?
        .mesh()
        .vertices()
        .iter()
        .fold([f32::INFINITY, f32::NEG_INFINITY], |[min, max], point| {
            [min.min(point.z as f32), max.max(point.z as f32)]
        });
    let shift = (f64::from(bounds[0]) + f64::from(bounds[1])) * 0.5;
    (shift != 0.0).then_some(shift)
}

/// The volume's Native `ObjectBase` id at saved-project load (`bbs_3mf.cpp:2211-2219`).
pub(super) fn texture_volume_id(project: &crate::Project, object_id: u32, volume_id: u32) -> u32 {
    let mut ordinal = 0usize;
    for object in project.objects() {
        for volume in object.volumes() {
            if object.id() == object_id && volume.id() == volume_id {
                return crate::project::domain::object_id::ObjectIdCounter::loaded_volume_id(
                    project.objects(),
                    ordinal,
                );
            }
            ordinal += 1;
        }
    }
    panic!("texture volume belongs to the project");
}

/// PNG/JSON members of every painted volume in `project`, in load order.
pub(super) fn texture_members(project: &crate::Project) -> Vec<(String, Vec<u8>)> {
    let mut members = Vec::new();
    for object in project.objects() {
        for volume in object.volumes() {
            let Some(texture) = volume.texture_displacement() else {
                continue;
            };
            if !texture.has_layers() {
                continue;
            }
            let (_, mut files) = texture.write(texture.native_volume_id());
            members.append(&mut files);
        }
    }
    members
}

/// Adds the volume's `texture_displacement` metadata and returns its PNG/JSON archive members.
pub(super) fn attach_texture_displacement(
    part: &mut Part,
    volume: &crate::ProjectVolume,
    id: u32,
    members: &mut Vec<(String, Vec<u8>)>,
) {
    let Some(texture) = volume.texture_displacement() else {
        return;
    };
    if !texture.has_layers() {
        return;
    }
    let (json_path, mut files) = texture.write(id);
    part.metadata.push(Metadata {
        key: "texture_displacement".into(),
        value: json_path,
    });
    members.append(&mut files);
}

impl Object {
    fn from_placed_stl_object(
        object: &crate::ProjectObject,
        source_offset: Option<[f64; 3]>,
        keep_instance_pose: bool,
    ) -> Result<Self, SliceError> {
        let mut options = object.object_overrides().serialized_options()?;
        options.extend(object.region_overrides().serialized_options()?);
        let single_amf = object.region_overrides().extruder.is_none()
            && object
                .source_model_path()
                .to_ascii_lowercase()
                .ends_with(".amf");
        if !single_amf {
            options.insert(
                "extruder".into(),
                object
                    .region_overrides()
                    .extruder
                    .map_or(1, |selector| selector.0)
                    .to_string(),
            );
        }
        let parts = object
            .volumes()
            .iter()
            .enumerate()
            .map(|(index, volume)| {
                let mut part = saved_part::saved_part(volume, true, false)?;
                if volume.source_provenance.input_file.is_empty() {
                    part.source_file = volume.source_model_path().to_owned();
                    part.source_object = 0;
                    part.source_volume = index as i32;
                    part.mesh.source_offset =
                        source_offset.unwrap_or_else(|| volume.local_mesh_center_shift());
                }
                part.mesh.loaded = Some(volume.mesh().clone());
                Ok(part)
            })
            .collect::<Result<Vec<_>, SliceError>>()?;
        let instances = object
            .instances()
            .iter()
            .map(|instance| {
                let transform = if keep_instance_pose {
                    instance.transform()
                } else {
                    let [.., x, y, z, _] = instance.transform().to_column_major();
                    Instance::at([x, y, z]).transform
                };
                Instance {
                    transform,
                    printable: instance.printable(),
                    assemble: instance.assemble(),
                }
            })
            .collect();
        Ok(Self {
            name: object.name().to_owned(),
            backup_id: None,
            backup_id_floor: 0,
            creation_order: object.id(),
            instances,
            metadata: options
                .into_iter()
                .map(|(key, value)| Metadata { key, value })
                .collect(),
            auto_drop: object
                .instances()
                .iter()
                .all(crate::ProjectInstance::auto_drop),
            parts,
        })
    }
    fn unsliced(mesh: Mesh, instance: Instance, filename: &str) -> Self {
        Self {
            name: mesh.name.clone(),
            backup_id: None,
            backup_id_floor: 0,
            creation_order: 0,
            instances: vec![instance],
            metadata: cli_object_metadata(),
            auto_drop: true,
            parts: vec![Part {
                volume_type: crate::ProjectVolumeType::ModelPart,
                mesh,
                transform: Transform3d::IDENTITY,
                matrix: Transform3d::IDENTITY,
                source_file: filename.to_owned(),
                source_object: 0,
                source_volume: 0,
                precise_source_offsets: false,
                metadata: Vec::new(),
                precise_seam: None,
                mesh_stat: None,
                emboss_shape: None,
                text_configuration: None,
            }],
        }
    }
}

fn cli_object_metadata() -> Vec<Metadata> {
    vec![Metadata {
        key: "extruder".into(),
        value: "1".into(),
    }]
}

mod ground;
pub(crate) use ground::{placed_plain_model, placed_stl_model};
mod many;

mod part;
#[path = "saved.rs"]
mod saved;
pub(super) use saved::saved_extras_from_input;
mod saved_part;
pub(super) use part::Part;

pub(super) use super::saved_presets::saved_plates;
pub(super) use plain_labels::PlainWriterMembers;
pub(super) use saved::{
    backup_id_floor, from_saved_project_with_extras, from_saved_selection, load_saved, saved_model,
};
pub(super) use saved_part::{model_part, volume_config_metadata};

#[path = "source_offsets.rs"]
mod source_offsets;

mod build_transform;
use build_transform::PlainBuildTransform;

pub(crate) mod load;
mod plain_labels;
mod plain_options;

pub(crate) use {
    load::load_with_presets, many::load_many_with_presets, plain_options::PlainLoadOptions,
};

pub(super) fn unsupported_cli_format() -> SliceError {
    SliceError::ModelRead(Box::new(SliceError::InvalidInput(
        "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.".to_owned(),
    )))
}
