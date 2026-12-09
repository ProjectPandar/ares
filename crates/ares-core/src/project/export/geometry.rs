use std::collections::HashMap;

use super::super::{
    ArchiveLimits, PackagePath, ProjectArchive, Transform3d, indexed_winding,
    model_settings::{MeshStatistics, Metadata, SourceProvenance},
    model_xml::{Build, ModelDocument},
};
use super::{MODEL, deferred, invalid};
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
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Object {
    pub name: String,
    pub(super) backup_id: Option<i32>,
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
pub(super) struct Part {
    pub volume_type: crate::ProjectVolumeType,
    pub mesh: Mesh,
    pub transform: Transform3d,
    pub matrix: Transform3d,
    pub source_file: String,
    pub source_object: i32,
    pub source_volume: i32,
    pub precise_source_offsets: bool,
    pub metadata: Vec<Metadata>,
    pub mesh_stat: Option<MeshStatistics>,
}

impl Part {
    pub(super) fn apply_loaded_source(&mut self, source: &SourceProvenance) {
        self.source_file.clone_from(&source.input_file);
        self.source_object = source.object_index;
        self.source_volume = source.volume_index;
        for (offset, loaded) in self.mesh.source_offset.iter_mut().zip(source.offset) {
            *offset = loaded.unwrap_or(*offset);
        }
        self.precise_source_offsets = true;
        let key = if source.converted_from_inches {
            "source_in_inches"
        } else if source.converted_from_meters {
            "source_in_meters"
        } else {
            return;
        };
        self.metadata.push(Metadata {
            key: key.into(),
            value: "1".into(),
        });
    }
    pub(super) fn strip_source_directory(&mut self) {
        // bbs_3mf.cpp:8249–8259,8374–8387: write the basename.
        if let Some(separator) = self.source_file.rfind(['/', '\\']) {
            self.source_file.replace_range(..=separator, "");
        }
    }
    pub(super) fn subtype(&self) -> &'static str {
        use crate::ProjectVolumeType::*;
        match self.volume_type {
            ModelPart => "normal_part",
            NegativeVolume => "negative_part",
            ParameterModifier => "modifier_part",
            SupportEnforcer => "support_enforcer",
            SupportBlocker => "support_blocker",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SavedModel {
    pub objects: Vec<Object>,
    pub orca_version: Option<String>,
    pub thumbnails: Vec<Metadata>,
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
        let ([instance], [volume]) = (object.instances(), object.volumes()) else {
            return Err(deferred("expected one STL instance and volume"));
        };
        let name = object.name();
        let [.., x, y, z, _] = instance.transform().to_column_major();
        // Model.cpp:1990–1998 scales vertices in float, but the
        // scaled volume offset remains in the double-precision transform.
        let volume_transform = volume.transform();
        let mesh = Mesh {
            name: name.to_owned(),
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
            // bbs_3mf.cpp:7781-7788 writes each volume's MMU segmentation painting.
            paint_color: volume.mesh().mmu_segmentation_facets.clone(),
            paint_seam: FacetsAnnotation::default(),
            paint_fuzzy_skin: FacetsAnnotation::default(),
            use_f32_vertices: true,
            paint_supports: FacetsAnnotation::default(),
            source_offset: source_offset
                .unwrap_or_else(|| volume.stl_source_offset())
                .map(f64::from),
        };
        let metadata = volume.converted_from().map(|unit| Metadata {
            key: match unit {
                crate::StlUnit::Meters => "source_in_meters",
                crate::StlUnit::Inches => "source_in_inches",
            }
            .into(),
            value: "1".into(),
        });
        Ok(Self {
            name: name.to_owned(),
            backup_id: None,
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
            parts: vec![Part {
                volume_type: crate::ProjectVolumeType::ModelPart,
                mesh,
                transform: volume_transform,
                matrix: volume_transform,
                source_file: name.to_owned(),
                source_object: 0,
                source_volume: 0,
                precise_source_offsets: false,
                metadata: metadata.into_iter().collect(),
                mesh_stat: None,
            }],
        })
    }
    fn unsliced(mesh: Mesh, instance: Instance, filename: &str) -> Self {
        Self {
            name: mesh.name.clone(),
            backup_id: None,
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
                mesh_stat: None,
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
pub(crate) use ground::placed_stl_model;

#[path = "saved.rs"]
mod saved;
mod saved_part;

pub(super) use saved::{from_saved_project_with_extras, from_saved_selection, load_saved};
pub(super) use saved_part::model_part;

#[path = "source_offsets.rs"]
mod source_offsets;

mod build_transform;
use build_transform::PlainBuildTransform;

mod load;

pub(crate) use load::load;
