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
            paint_color: FacetsAnnotation::default(),
            paint_seam: FacetsAnnotation::default(),
            paint_fuzzy_skin: FacetsAnnotation::default(),
            use_f32_vertices: true,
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

pub(crate) fn load(input: &[u8], filename: &str) -> Result<Object, SliceError> {
    if filename.to_ascii_lowercase().ends_with(".stl") {
        return stl(input, filename);
    }
    if !filename.to_ascii_lowercase().ends_with(".3mf") {
        return Err(deferred("expected an STL or a plain 3MF"));
    }
    plain(input, filename)
}

fn stl(input: &[u8], filename: &str) -> Result<Object, SliceError> {
    let (model, _) = crate::stl::load(input)?;
    let mut mesh = Mesh {
        name: filename.to_owned(),
        vertices: Vec::new(),
        triangles: Vec::with_capacity(model.triangles().len()),
        paint_color: FacetsAnnotation::default(),
        paint_seam: FacetsAnnotation::default(),
        paint_fuzzy_skin: FacetsAnnotation::default(),
        use_f32_vertices: false,
        source_offset: [0.0; 3],
    };
    // ADMesh indexes the facets in encounter order (`stl_generate_shared_vertices`).
    let mut index = HashMap::new();
    for triangle in model.triangles() {
        mesh.triangles.push(triangle.vertices().map(|p| {
            let vertex = [p.x, p.y, p.z];
            let key = vertex.map(|value| if value == 0.0 { 0 } else { value.to_bits() });
            *index.entry(key).or_insert_with(|| {
                mesh.vertices.push(vertex);
                mesh.vertices.len() - 1
            })
        }));
    }
    mesh.center()?;
    let z = 0.0
        - mesh
            .vertices
            .iter()
            .map(|p| p[2])
            .fold(f32::INFINITY, f32::min);
    Ok(Object::unsliced(
        mesh,
        Instance::at([0.0, 0.0, f64::from(z)]),
        filename,
    ))
}
fn plain(input: &[u8], filename: &str) -> Result<Object, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    if let Some(part) = archive
        .paths()
        .find(|path| !matches!(path.as_str(), MODEL | "_rels/.rels" | "[Content_Types].xml"))
    {
        return Err(deferred(&format!("archive member {}", part.as_str())));
    }
    let relationships = archive.read(&PackagePath::entry(b"_rels/.rels")?)?;
    let relationships: super::super::relationships::Relationships =
        quick_xml::de::from_reader(relationships.as_slice())
            .map_err(|err| invalid(err.to_string()))?;
    if relationships.relationships.len() != 1
        || relationships
            .resolve_required(
                &PackagePath::root(),
                super::super::relationships::MODEL_RELATIONSHIP_TYPE,
            )?
            .as_str()
            != MODEL
    {
        return Err(deferred("expected one root model relationship"));
    }
    let model_bytes = archive.read(&PackagePath::entry(MODEL.as_bytes())?)?;
    let doc: ModelDocument<Build<PlainBuildTransform>> =
        quick_xml::de::from_reader(model_bytes.as_slice())
            .map_err(|err| invalid(err.to_string()))?;
    doc.validate()?;
    let [object] = doc.resources.objects.as_slice() else {
        return Err(deferred("expected one object"));
    };
    let [item] = doc.build.items.as_slice() else {
        return Err(deferred("expected one build item"));
    };
    let Some(geometry) = &object.mesh else {
        return Err(deferred("object components"));
    };
    if !doc.required_extensions.is_empty()
        || !doc.metadata.is_empty()
        || !doc.resources.color_groups.is_empty()
        || object.pid != 0
        || object.object_type != super::super::model_xml::ModelObjectType::Model
        || item.object_id != object.id
        || item.path.is_some()
        || !item.printable
        || geometry.triangles.triangles.iter().any(|tri| {
            tri.paint_supports != Default::default()
                || tri.paint_color != Default::default()
                || tri.paint_fuzzy_skin != Default::default()
                || !tri.face_property.is_empty()
        })
    {
        return Err(deferred("advanced model metadata or facet properties"));
    }
    let factor = doc.unit.millimeter_factor();
    let name = if object.name.is_empty() {
        filename
    } else {
        &object.name
    };
    if name.contains(['/', '\\', '\0']) {
        return Err(deferred("object name cannot be used as a package path"));
    }
    let mut mesh = Mesh {
        name: name.to_owned(),
        vertices: geometry
            .vertices
            .vertices
            .iter()
            .map(|p| [p.x * factor, p.y * factor, p.z * factor])
            .collect(),
        triangles: geometry
            .triangles
            .triangles
            .iter()
            .map(|tri| [tri.v1 as usize, tri.v2 as usize, tri.v3 as usize])
            .collect(),
        paint_color: FacetsAnnotation::default(),
        paint_seam: FacetsAnnotation::default(),
        paint_fuzzy_skin: FacetsAnnotation::default(),
        use_f32_vertices: false,
        source_offset: [0.0; 3],
    };
    indexed_winding::flip_if_negative(&mesh.vertices, &mut mesh.triangles, std::convert::identity);
    mesh.source_offset = mesh.center()?;
    let transform = item.transform.place(&mesh);
    Ok(Object::unsliced(
        mesh,
        Instance::from_transform(transform),
        filename,
    ))
}

impl Mesh {
    fn center(&mut self) -> Result<[f64; 3], SliceError> {
        let Some(&first) = self.vertices.first() else {
            return Err(invalid("empty mesh"));
        };
        if self.triangles.is_empty() {
            return Err(invalid("empty mesh"));
        }
        let mut offset = [0.0; 3];
        for (axis, offset) in offset.iter_mut().enumerate() {
            let (min, max) = self
                .vertices
                .iter()
                .fold((first[axis], first[axis]), |(min, max), p| {
                    (min.min(p[axis]), max.max(p[axis]))
                });
            let center = (min + max) * 0.5;
            for vertex in &mut self.vertices {
                vertex[axis] -= center;
            }
            *offset = f64::from(center);
        }
        Ok(offset)
    }
}
