//! Core implementation of `Model::read_from_file` + Plater placement order.

use crate::{
    Project, ProjectInstance, ProjectModel, ProjectObject, ProjectVolume, ProjectVolumeType,
    SliceError,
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
    }
}

fn object_volume(object: &ProjectObject) -> f32 {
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

fn object_min_z(object: &ProjectObject) -> f64 {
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

fn looks_like_multipart(objects: &[ProjectObject]) -> bool {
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
        must_not_center: format == ModelFileFormat::Amf,
    };
    Ok(LoadedModelFile { project, info })
}

mod finish;
mod transform;
pub(crate) use finish::finish;
pub(super) use transform::{
    center_raw_volumes, detach_all_meshes, merge_multipart, scale_objects_for_unit,
};
