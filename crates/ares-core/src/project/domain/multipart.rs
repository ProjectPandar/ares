//! Fresh STL volumes, `Model::convert_multipart_object` and the multi-volume
//! `ModelObject::split` branch (OrcaSlicer v2.5.0 Model.cpp:926–977,2220–2346).

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectModel, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
    documents::{PlateMetadata, ProjectDocuments},
};
use crate::{SliceError, StlFile, StlImportOptions};

mod cli_saved;
mod cli_stl;
pub use cli_stl::{CliModel, CliModelLoad};

pub(super) fn stl_volume(
    input: &[u8],
    name: &str,
    id: u32,
) -> Result<(ProjectVolume, Option<f32>), SliceError> {
    let loaded = crate::load_stl_model(input)?;
    let mut volume = stl_model_volume(loaded.vertices, loaded.triangles, name, id);
    volume.set_stats_volume(loaded.volume);
    Ok((volume, Some(loaded.volume)))
}

pub(super) fn stl_oltp_volume(
    input: &[u8],
    name: &str,
    id: u32,
) -> Result<(ProjectVolume, Option<f32>), SliceError> {
    let loaded = crate::stl::load_oltp(input)?;
    let mut volume = stl_model_volume(loaded.vertices, loaded.triangles, name, id);
    volume.set_stats_volume(loaded.volume);
    Ok((volume, Some(loaded.volume)))
}

pub(super) fn stl_model_volume(
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    name: &str,
    id: u32,
) -> ProjectVolume {
    ProjectVolume::indexed_model_part(vertices, triangles, name, id)
}

impl ProjectVolume {
    pub(crate) fn indexed_model_part(
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
        name: &str,
        id: u32,
    ) -> Self {
        Self::indexed_model_part_named(vertices, triangles, name, name, id)
    }

    pub(crate) fn indexed_model_part_named(
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
        source_model_path: &str,
        name: &str,
        id: u32,
    ) -> Self {
        Self::indexed_volume_named(
            vertices,
            triangles,
            source_model_path,
            (name, ProjectVolumeType::ModelPart),
            id,
        )
    }

    pub(crate) fn indexed_volume_named(
        mut vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
        source_model_path: &str,
        (name, volume_type): (&str, ProjectVolumeType),
        id: u32,
    ) -> Self {
        // Model.cpp:2793–2809 centers a fresh volume and retains its offset.
        let pre_center = vertices.clone();
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for vertex in &vertices {
            for axis in 0..3 {
                min[axis] = min[axis].min(f64::from(vertex[axis]));
                max[axis] = max[axis].max(f64::from(vertex[axis]));
            }
        }
        let center: [f64; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
        let center_f32: [f32; 3] = center.map(|value| value as f32);
        let raw_vertices = crate::project::domain::center_vertices(&mut vertices, center_f32);
        let vertices = vertices
            .into_iter()
            .map(|vertex| {
                Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )
            })
            .collect();
        let mut mesh = ProjectMesh::new(vertices, triangles, Vec::new());
        if let Some(raw_vertices) = raw_vertices {
            mesh.set_raw_vertices(raw_vertices);
        }
        if center_f32 != [0.0; 3] && mesh.triangles().len() > 1 {
            mesh.set_pre_center_hull(pre_center, center_f32);
        }
        let mut volume = ProjectVolume::new(
            source_model_path.to_owned(),
            id,
            mesh,
            Transform3d::IDENTITY.pretranslated(Point3d::new(center[0], center[1], center[2])),
            (
                name.to_owned(),
                volume_type,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        volume.set_mesh_preparation(
            Point3d::new(center[0], center[1], center[2]),
            Transform3d::IDENTITY,
            id as i32,
        );
        volume.source_provenance.offset = [Some(center[0]), Some(center[1]), Some(center[2])];
        volume
    }
}

fn stl_object(name: &str, index: u32, volume: ProjectVolume) -> ProjectObject {
    ProjectObject::new(
        name.to_owned(),
        index + 1,
        (
            name.to_owned(),
            String::new(),
            Default::default(),
            Default::default(),
        ),
        vec![volume],
        Vec::new(),
    )
}

impl Project {
    pub(crate) fn from_stl_files(files: &[StlFile<'_>]) -> Result<Self, SliceError> {
        if files.len() < 2 {
            return Err(SliceError::InvalidInput(
                "select at least two STL files".to_owned(),
            ));
        }
        let mut objects = Vec::with_capacity(files.len());
        for (index, file) in files.iter().enumerate() {
            if !file.name.to_ascii_lowercase().ends_with(".stl") {
                return Err(SliceError::InvalidInput(
                    "multiple inputs must all be STL files".to_owned(),
                ));
            }
            let (volume, _) = stl_volume(file.bytes, file.name, index as u32)?;
            objects.push(stl_object(file.name, index as u32, volume));
        }
        Ok(Self::from_stl_objects(files[0].name, objects))
    }

    /// Multi-file load (`Plater.cpp:9000-10075`): each named model is read
    /// through the model-file boundary, then combined and placed like the
    /// STL batch below.  Questions are answered by the caller's decisions
    /// on the single-file route; the batch keeps the original raw model.
    pub(crate) fn from_model_files(files: &[StlFile<'_>]) -> Result<Self, SliceError> {
        if files.len() < 2 {
            return Err(SliceError::InvalidInput(
                "select at least two STL files".to_owned(),
            ));
        }
        let mut objects = Vec::new();
        for file in files {
            let loaded = crate::read_model_file(file.name, file.bytes)?;
            objects.extend(loaded.project.objects);
        }
        if objects.is_empty() {
            return Err(SliceError::InvalidInput(
                "The supplied file couldn't be read because it's empty.".to_owned(),
            ));
        }
        let mut project = Self::from_stl_objects(files[0].name, objects);
        super::model_file::normalize_identity(&mut project.objects, &mut project.models);
        Ok(project)
    }

    pub(crate) fn from_stl_objects(name: &str, objects: Vec<ProjectObject>) -> Self {
        Self::new(
            vec![ProjectModel::new(
                name.to_owned(),
                (1..=objects.len() as u32).collect(),
            )],
            objects,
            vec![PlateMetadata::new(1, Vec::new())],
            Default::default(),
            ProjectDocuments {
                model_settings: crate::project::model_settings::ModelSettings {
                    objects: Vec::new(),
                    plates: Vec::new(),
                    assemble: None,
                },
                project_settings_raw: Default::default(),
                embedded_post_process_nonempty: false,
                embedded_process_compatible: true,
                config_substitutions: Vec::new(),
                filament_sequences: crate::project::filament_sequence::FilamentSequences(
                    Default::default(),
                ),
                has_painted_layer_height_profile: false,
                bbl_family_3mf: false,
                cli_bbl_3mf: false,
                amf_inches_seen: false,
                preset_file_version: None,
                model_metadata: Default::default(),
                preset_selection: None,
                config_composer: crate::project::domain::ConfigComposer::CliRun,
                project_presets: Vec::new(),
                slice_plates: Vec::new(),
            },
        )
    }

    pub(crate) fn copy_stl_model(&self) -> Self {
        let mut project = Self::new(
            self.models.clone(),
            self.objects.clone(),
            self.plates.clone(),
            self.settings.clone(),
            self.documents.clone_shallow(),
        );
        project.has_plate_records = self.has_plate_records;
        project
            .cli_used_filaments
            .clone_from(&self.cli_used_filaments);
        project.import_scope = self.import_scope;
        project.has_plate_records = self.has_plate_records;
        project.cli_loaded_object_id = self.cli_loaded_object_id;
        project.cli_saved_plate_count = self.cli_saved_plate_count;
        project.cli_plate_records_cleared = self.cli_plate_records_cleared;
        project.cli_orient_marks = self.cli_orient_marks.clone();
        project.cli_repair_id_offset = self.cli_repair_id_offset;
        project
            .cli_assembled_plate_entries
            .clone_from(&self.cli_assembled_plate_entries);
        project
            .cli_assembled_plate_contained
            .clone_from(&self.cli_assembled_plate_contained);
        project
            .plates_custom_gcodes
            .clone_from(&self.plates_custom_gcodes);
        project.curr_plate_index = self.curr_plate_index;
        project
    }

    pub(crate) fn place_stl_files(&mut self, options: StlImportOptions) {
        // Plater.cpp:10075–10125 combines before placement, including No/Off.
        if options.as_multipart || !options.auto_drop {
            let first = &self.objects[0];
            let name = first.name.rsplit_once('.').unwrap().0.to_owned();
            let path = first.source_model_path.clone();
            let volumes = std::mem::take(&mut self.objects)
                .into_iter()
                .flat_map(|o| o.volumes)
                .collect();
            self.objects.push(ProjectObject::new(
                path,
                1,
                (name, String::new(), Default::default(), Default::default()),
                volumes,
                Vec::new(),
            ));
        }
        let area = &self.settings.printer.remaining.printable_area.0;
        let min_x = area.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        let min_y = area.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let max_x = area.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        let max_y = area.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
        let bed = [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5];
        for object in &mut self.objects {
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            let vertices = object.volumes.iter().flat_map(|volume| {
                volume
                    .mesh
                    .vertices()
                    .iter()
                    .map(|vertex| volume.transform.transform_point(*vertex))
            });
            for point in vertices {
                let position = [point.x, point.y, point.z];
                min = std::array::from_fn(|axis| min[axis].min(position[axis]));
                max = std::array::from_fn(|axis| max[axis].max(position[axis]));
            }
            let center: [f64; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
            for volume in &mut object.volumes {
                volume.transform = volume
                    .transform
                    .pretranslated(Point3d::new(-center[0], -center[1], -center[2]));
                let transform = volume.transform;
                volume.set_mesh_preparation(
                    Point3d::new(0.0, 0.0, 0.0),
                    transform,
                    volume.id as i32,
                );
            }
            let lift = if options.auto_drop {
                -min[2]
            } else {
                -min[2].min(0.0)
            };
            object.origin_translation = Point3d::new(-center[0], -center[1], -center[2]);
            let transform =
                Transform3d::IDENTITY.pretranslated(Point3d::new(bed[0], bed[1], center[2] + lift));
            object.instances = vec![ProjectInstance::new(
                [object.id, 0, object.id],
                true,
                options.auto_drop,
                transform,
            )];
            object.import_instances = object.instances.clone();
        }
        if !options.as_multipart && !options.auto_drop {
            let mut combined = self.objects.pop().unwrap();
            for (index, mut volume) in combined.volumes.drain(..).enumerate() {
                let offset = volume
                    .transform
                    .transform_point(Point3d::new(0.0, 0.0, 0.0));
                let transform = combined.instances[0].transform.pretranslated(offset);
                volume.transform = volume.transform.without_translation();
                volume.set_mesh_preparation(
                    Point3d::new(0.0, 0.0, 0.0),
                    volume.transform,
                    volume.id as i32,
                );
                let id = index as u32 + 1;
                let instance = ProjectInstance::new([id, 0, id], true, false, transform);
                self.objects.push(ProjectObject::new(
                    volume.source_model_path.clone(),
                    id,
                    (
                        volume.name.clone(),
                        String::new(),
                        Default::default(),
                        Default::default(),
                    ),
                    vec![volume],
                    vec![instance],
                ));
            }
        }
        self.models[0].object_ids = self.objects.iter().map(|o| o.id).collect();
        self.plates = vec![PlateMetadata::new(
            1,
            self.objects.iter().map(|o| [o.id, 0, o.id]).collect(),
        )];
    }
}

impl super::stl_units::ImportedStl {
    /// Loaded OBJ/AMF geometry with its centered volume frame and grounded
    /// instances, as produced by the direct format loader.
    pub(crate) fn from_format(
        (vertices, faces, transform): (&[[f32; 3]], &[[usize; 3]], Transform3d),
        solid_volume: f32,
        name: &str,
        instances: &[Transform3d],
    ) -> Self {
        let vertices = vertices
            .iter()
            .map(|p| Point3d::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])))
            .collect();
        let triangles = faces
            .iter()
            .map(|face| face.map(|index| index as u32))
            .collect();
        let volume = ProjectVolume::new(
            name.to_owned(),
            0,
            ProjectMesh::new(vertices, triangles, Vec::new()),
            transform,
            (
                name.to_owned(),
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        let mut instances = instances.iter().copied();
        let first = instances.next().unwrap_or(Transform3d::IDENTITY);
        let extra: Vec<Transform3d> = instances.collect();
        let mut imported = Self::from_volume(volume, Some(solid_volume));
        imported.instance_transform = first;
        imported.extra_instance_printable = vec![true; extra.len()];
        imported.extra_instance_auto_drop = vec![true; extra.len()];
        imported.extra_instance_transforms = extra;
        imported
    }
}
