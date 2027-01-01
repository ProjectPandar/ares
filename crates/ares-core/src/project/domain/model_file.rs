//! Core implementation of `Model::read_from_file` + Plater placement order.

use crate::{
    Project, ProjectInstance, ProjectModel, ProjectObject, ProjectVolume, ProjectVolumeType,
    SliceError, Transform3d,
    project::model_file::{LoadedModelFile, ModelFileFormat, ModelFileInfo, ModelUnitHint},
};

const LOAD_FAILED: &str = "Loading of a model file failed.";
const UNKNOWN_FORMAT: &str =
    "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.";
const EMPTY_MODEL: &str = "The supplied file couldn't be read because it's empty.";
const ZERO_VOLUME: f64 = 1e-10;

fn failed() -> SliceError {
    SliceError::InvalidInput(LOAD_FAILED.to_owned())
}

fn stl_object(vertices: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, name: &str) -> ProjectObject {
    let volume = ProjectVolume::indexed_model_part(vertices, triangles, name, 0);
    ProjectObject::new(
        name.to_owned(),
        1,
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

fn read_object(
    format: ModelFileFormat,
    bytes: &[u8],
    leaf: &str,
) -> Result<(Vec<ProjectObject>, bool, bool), SliceError> {
    match format {
        ModelFileFormat::Stl => {
            let loaded = crate::stl::load(bytes).map_err(|_| failed())?;
            if loaded.triangles.is_empty() {
                return Err(failed());
            }
            Ok((
                vec![stl_object(loaded.vertices, loaded.triangles, leaf)],
                false,
                false,
            ))
        }
        ModelFileFormat::Oltp => {
            let loaded = crate::stl::load_oltp(bytes).map_err(|_| failed())?;
            if loaded.triangles.is_empty() {
                return Err(failed());
            }
            Ok((
                vec![stl_object(loaded.vertices, loaded.triangles, leaf)],
                false,
                false,
            ))
        }
        ModelFileFormat::Obj => {
            let loaded = crate::project::obj::load(bytes, leaf, &|_, _| crate::MtlLookup::Missing)
                .map_err(SliceError::model_read)?;
            let colors_dropped = !loaded.info.vertex_colors.is_empty()
                || !loaded.info.face_colors.is_empty()
                || loaded.info.has_uv_png
                || !loaded.info.lost_material_name.is_empty();
            let mut volume = loaded.volume;
            volume.name = leaf.to_owned();
            let object = ProjectObject::new(
                leaf.to_owned(),
                1,
                (
                    leaf.to_owned(),
                    String::new(),
                    Default::default(),
                    Default::default(),
                ),
                vec![volume],
                Vec::new(),
            );
            Ok((vec![object], colors_dropped, false))
        }
        ModelFileFormat::Glb => {
            let textured = crate::texture_import::load_glb_textured_mesh(bytes)?;
            let mut unique: Vec<[f32; 3]> = Vec::new();
            let mut remap = vec![usize::MAX; textured.vertices.len()];
            for (index, vertex) in textured.vertices.iter().enumerate() {
                let found = unique.iter().position(|candidate| candidate == vertex);
                let target = match found {
                    Some(position) => position,
                    None => {
                        unique.push(*vertex);
                        unique.len() - 1
                    }
                };
                remap[index] = target;
            }
            let triangles: Vec<[u32; 3]> = textured
                .indices
                .iter()
                .map(|face| {
                    [
                        remap[face[0] as usize] as u32,
                        remap[face[1] as usize] as u32,
                        remap[face[2] as usize] as u32,
                    ]
                })
                .filter(|face| face[0] != face[1] && face[1] != face[2] && face[2] != face[0])
                .collect();
            let mut volume = ProjectVolume::indexed_model_part(unique, triangles, leaf, 0);
            volume.name = leaf.to_owned();
            let object = ProjectObject::new(
                leaf.to_owned(),
                1,
                (
                    leaf.to_owned(),
                    String::new(),
                    Default::default(),
                    Default::default(),
                ),
                vec![volume],
                Vec::new(),
            );
            Ok((vec![object], false, false))
        }
        ModelFileFormat::Drc => {
            let volume = crate::project::drc::read(bytes, leaf).map_err(|_| failed())?;
            let object = ProjectObject::new(
                leaf.to_owned(),
                1,
                (
                    leaf.to_owned(),
                    String::new(),
                    Default::default(),
                    Default::default(),
                ),
                vec![volume],
                Vec::new(),
            );
            Ok((vec![object], false, false))
        }
        ModelFileFormat::Amf => {
            let loaded = crate::project::amf::read_for_model_file(bytes, leaf)
                .map_err(|error| SliceError::InvalidInput(error.stderr_message().to_owned()))?;
            Ok((loaded.objects, false, loaded.use_inches))
        }
        ModelFileFormat::ThreeMf | ModelFileFormat::Step => Err(failed()),
    }
}

pub(crate) fn object_volume(object: &ProjectObject) -> f32 {
    let instance = object.instances.first().map(|instance| instance.transform);
    let mut total = 0.0_f32;
    for volume in &object.volumes {
        if volume.volume_type != ProjectVolumeType::ModelPart {
            continue;
        }
        let mesh_volume = volume.mesh.stats_volume();
        let transform = match instance {
            Some(instance) => instance.then(volume.transform),
            None => volume.transform,
        };
        total = (f64::from(total) + f64::from(mesh_volume) * transform.linear_determinant().abs())
            as f32;
    }
    total
}

pub(crate) fn object_min_z(object: &ProjectObject) -> f64 {
    // `ModelObject::min_z` (`Model.cpp:1645-1684`): the zero-initialized exact
    // bounding box when there is no instance; DBL_MAX with instances but no model part.
    let Some(instance) = object.instances.first() else {
        return 0.0;
    };
    let mut min = f64::MAX;
    for volume in &object.volumes {
        if volume.volume_type != ProjectVolumeType::ModelPart {
            continue;
        }
        let transform = instance.transform.then(volume.transform);
        for vertex in volume.mesh.vertices() {
            min = min.min(transform.transform_point(*vertex).z);
        }
    }
    min
}

fn config_key_count(object: &ProjectObject) -> usize {
    object
        .object_overrides()
        .serialized_options()
        .map_or(0, |options| options.len())
        + object
            .region_overrides()
            .serialized_options()
            .map_or(0, |options| options.len())
}

pub(crate) fn looks_like_multipart(objects: &[ProjectObject]) -> bool {
    if objects.len() <= 1 {
        return false;
    }
    let mut zmin = f64::MAX;
    for object in objects {
        if object.volumes.len() > 1 || config_key_count(object) > 1 {
            return false;
        }
        let this = object_min_z(object);
        if zmin == f64::MAX {
            zmin = this;
        } else if (zmin - this).abs() > 1e-4 {
            return true;
        }
    }
    false
}

pub(crate) fn normalize_identity(objects: &mut [ProjectObject], models: &mut [ProjectModel]) {
    let mut volume_id = 0u32;
    let mut label = 1u32;
    let mut ids = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter_mut().enumerate() {
        let id = index as u32 + 1;
        ids.push(id);
        object.id = id;
        for volume in &mut object.volumes {
            volume.id = volume_id;
            volume.mesh_preparation.key = volume_id as i32;
            volume_id += 1;
        }
        for (instance_index, instance) in object.instances.iter_mut().enumerate() {
            *instance = ProjectInstance::new(
                [id, instance_index as u32, label],
                instance.printable,
                instance.auto_drop,
                instance.transform,
            );
            label += 1;
        }
        object.import_instances.clone_from(&object.instances);
    }
    if let Some(model) = models.first_mut() {
        model.object_ids = ids;
    }
}

pub(crate) fn read(filename: &str, bytes: &[u8]) -> Result<LoadedModelFile, SliceError> {
    let format = ModelFileFormat::from_filename(filename)
        .ok_or_else(|| SliceError::InvalidInput(UNKNOWN_FORMAT.to_owned()))?;
    let leaf = crate::project::model_file::leaf_name(filename);
    let (mut objects, colors_dropped, use_inches) = read_object(format, bytes, leaf)?;
    if objects.is_empty() {
        return Err(SliceError::InvalidInput(EMPTY_MODEL.to_owned()));
    }
    for object in &mut objects {
        if object.name.is_empty() {
            object.name = leaf.to_owned();
        }
    }
    let mut removed = 0usize;
    objects.retain(|object| {
        let keep = f64::from(object_volume(object)) >= ZERO_VOLUME;
        if !keep {
            removed += 1;
        }
        keep
    });
    let unit_hint = if use_inches {
        None
    } else if objects
        .iter()
        .any(|object| f64::from(object_volume(object)) < 0.008)
    {
        Some(ModelUnitHint::Meters)
    } else if objects
        .iter()
        .any(|object| f64::from(object_volume(object)) < 8.0)
    {
        Some(ModelUnitHint::Inches)
    } else {
        None
    };
    let multipart = looks_like_multipart(&objects);
    let object_names = objects.iter().map(|object| object.name.clone()).collect();
    let mut project = Project::from_stl_objects(leaf, objects);
    normalize_identity(&mut project.objects, &mut project.models);
    let info = ModelFileInfo {
        format,
        object_names,
        use_inches,
        zero_volume_removed: removed,
        unit_hint,
        multipart,
        colors_dropped,
        must_not_center: matches!(format, ModelFileFormat::Amf),
    };
    Ok(LoadedModelFile { project, info })
}

mod finish;
mod too_large;
mod transform;
pub(crate) use finish::{finish, prepare_raw};
pub(crate) use too_large::{measure_too_large, scale_object_mesh};
pub(crate) use transform::merge_multipart;
pub(crate) use transform::{center_raw_volumes, detach_all_meshes, scale_objects_for_unit};

impl Project {
    /// Takes the finished loaded objects out of the temporary project.
    pub(crate) fn into_objects(self) -> Vec<ProjectObject> {
        self.objects
    }

    /// Appends finished model-file objects with fresh object/volume/label ids;
    /// returns every newly created `(object, instance)`. Object metadata
    /// (part types, paint, object/part overrides, ranges, profiles, cut
    /// identity) is kept from the loaded object.
    pub(crate) fn append_finished_model_objects(
        &mut self,
        objects: Vec<ProjectObject>,
        auto_drop: bool,
        next_label: &mut u32,
    ) -> Vec<(usize, usize)> {
        let mut added = Vec::new();
        for mut object in objects {
            let object_id = self.allocate_object_id();
            let volume_id = self.allocate_volume_ids(object.volumes.len());
            for (index, volume) in object.volumes.iter_mut().enumerate() {
                volume.id = volume_id + index as u32;
                volume.reset_live_mesh_preparation();
            }
            let mut instances = Vec::with_capacity(object.instances.len());
            for (index, old) in object.instances.iter().enumerate() {
                let label = *next_label;
                *next_label += 1;
                instances.push(cloned_instance(
                    old,
                    [object_id, index as u32, label],
                    auto_drop,
                ));
            }
            let mut new_object = object.clone();
            new_object.id = object_id;
            new_object.volumes = std::mem::take(&mut object.volumes);
            new_object.instances = instances;
            new_object.import_instances = new_object.instances.clone();
            if new_object.volumes.len() > 1 {
                new_object
                    .volumes
                    .sort_by_key(super::assemble::merge::volume_sort_key);
            }
            let index = self.objects.len();
            self.objects.push(new_object);
            if let Some(model) = self.models.first_mut() {
                model.object_ids.push(object_id);
            }
            for instance in 0..self.objects[index].instances.len() {
                added.push((index, instance));
            }
        }
        added
    }

    /// Appends a loaded file volume to an existing object with the
    /// `load_modifier` source/offset fields and stable volume-type sort.
    pub(crate) fn add_loaded_part_volume(
        &mut self,
        object: usize,
        mut volume: ProjectVolume,
        source: (&str, ProjectVolumeType, [f64; 3]),
    ) -> usize {
        let (filename, volume_type, source_shift) = source;
        let first_shift = self.objects[object].volumes[0].local_mesh_center_shift();
        volume.set_local_mesh_center_shift(source_shift);
        volume.source_provenance.offset = [
            Some(source_shift[0]),
            Some(source_shift[1]),
            Some(source_shift[2]),
        ];
        volume.transform = Transform3d::IDENTITY.pretranslated(crate::Point3d::new(
            source_shift[0] - first_shift[0],
            source_shift[1] - first_shift[1],
            source_shift[2] - first_shift[2],
        ));
        volume.source_provenance.input_file = filename.to_owned();
        volume.source_provenance.object_index = object as i32;
        volume.source_provenance.volume_index = self.objects[object].volumes.len() as i32;
        let extruder = if volume_type == ProjectVolumeType::ModelPart {
            self.objects[object].filament().unwrap_or(0)
        } else {
            0
        };
        volume.region_overrides.extruder = Some(crate::OrcaInt(extruder));
        volume.reset_live_mesh_preparation();
        let id = volume.id;
        self.objects[object].volumes.push(volume);
        if self.objects[object].volumes.len() > 1 {
            self.objects[object]
                .volumes
                .sort_by_key(super::assemble::merge::volume_sort_key);
        }
        self.objects[object]
            .volumes
            .iter()
            .position(|volume| volume.id == id)
            .expect("the loaded volume is present")
    }
}

fn cloned_instance(old: &ProjectInstance, ids: [u32; 3], auto_drop: bool) -> ProjectInstance {
    let mut instance = ProjectInstance::new(
        ids,
        old.printable(),
        auto_drop && old.auto_drop(),
        old.transform(),
    );
    if let Some((transform, offset)) = old.assemble() {
        instance.set_assemble((transform, offset));
    }
    instance
}
