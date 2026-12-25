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
    pub use_f32_vertices: bool,
    pub source_offset: [f64; 3],
    /// The loaded mesh, shared by the clones of one CLI input.
    pub loaded: Option<crate::ProjectMesh>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Object {
    pub name: String,
    pub(super) backup_id: Option<i32>,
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

impl Object {
    fn from_placed_stl_object(
        object: &crate::ProjectObject,
        source_offset: Option<[f32; 3]>,
        keep_instance_pose: bool,
    ) -> Result<Self, SliceError> {
        let ([instance], volumes) = (object.instances(), object.volumes()) else {
            return Err(deferred("expected one STL instance and volumes"));
        };
        if volumes.is_empty() {
            return Err(deferred("expected one STL instance and volumes"));
        }
        let name = object.name();
        let [.., x, y, z, _] = instance.transform().to_column_major();
        let mut parts = Vec::with_capacity(volumes.len());
        for (index, volume) in volumes.iter().enumerate() {
            let volume_transform = volume.transform();
            let mesh = Mesh {
                name: volume.name().to_owned(),
                vertices: volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect(),
                triangles: volume
                    .mesh()
                    .triangles()
                    .iter()
                    .map(|tri| tri.map(|i| i as usize))
                    .collect(),
                paint_color: volume.mesh().mmu_segmentation_facets.clone(),
                paint_seam: FacetsAnnotation::default(),
                paint_fuzzy_skin: FacetsAnnotation::default(),
                use_f32_vertices: true,
                paint_supports: FacetsAnnotation::default(),
                source_offset: source_offset
                    .unwrap_or_else(|| volume.stl_source_offset())
                    .map(f64::from),
                loaded: Some(volume.mesh().clone()),
            };
            let metadata = volume.converted_from().map(|unit| Metadata {
                key: match unit {
                    crate::StlUnit::Meters => "source_in_meters",
                    crate::StlUnit::Inches => "source_in_inches",
                }
                .into(),
                value: "1".into(),
            });
            parts.push(Part {
                volume_type: crate::ProjectVolumeType::ModelPart,
                mesh,
                transform: volume_transform,
                matrix: volume_transform,
                source_file: volume.name().to_owned(),
                source_object: 0,
                source_volume: index as i32,
                precise_source_offsets: false,
                metadata: metadata.into_iter().collect(),
                precise_seam: None,
                mesh_stat: None,
                emboss_shape: None,
                text_configuration: None,
            });
        }
        Ok(Self {
            name: name.to_owned(),
            backup_id: None,
            creation_order: object.id(),
            instances: vec![if keep_instance_pose {
                Instance {
                    transform: instance.transform(),
                    ..Instance::at([0.; 3])
                }
            } else {
                Instance::at([x, y, z])
            }],
            metadata: cli_object_metadata(),
            auto_drop: true,
            parts,
        })
    }
    fn unsliced(mesh: Mesh, instance: Instance, filename: &str) -> Self {
        Self {
            name: mesh.name.clone(),
            backup_id: None,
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
mod saved_part;
pub(super) use part::Part;

pub(super) use saved::{from_saved_project_with_extras, from_saved_selection, load_saved};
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
