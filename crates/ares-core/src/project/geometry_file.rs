//! Geometry-only readers for adding files to the open plater (TODO 721 slice A).
//! Reuses the named model reader, the STEP volume builder and
//! `import_three_mf(LoadModel)` without opening a new project.

use crate::project::model_file::{
    LoadedModelFile, ModelFileFormat, ModelFileInfo, ModelUnitHint, leaf_name, read_model_file,
};
use crate::{
    CadImportOptions, LoadStrategy, Placement, ProfileSliceRequest, Project, ProjectObject,
    SliceError,
};

use super::domain::model_file::{looks_like_multipart, measure_too_large, object_volume};

const ZERO_VOLUME: f64 = 1e-10;

struct GeometrySource<'a> {
    format: ModelFileFormat,
    filename: &'a str,
    use_inches: bool,
    colors_dropped: bool,
    must_not_center: bool,
    bed_size: [f64; 2],
}

fn loaded_geometry(mut objects: Vec<ProjectObject>, source: GeometrySource<'_>) -> LoadedModelFile {
    let GeometrySource {
        format,
        filename,
        use_inches,
        colors_dropped,
        must_not_center,
        bed_size,
    } = source;
    let leaf = leaf_name(filename);
    for object in &mut objects {
        if object.name.is_empty() {
            object.name = leaf.to_owned();
        }
    }
    let before = objects.len();
    objects.retain(|object| f64::from(object_volume(object)) >= ZERO_VOLUME);
    let zero_volume_removed = before - objects.len();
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
    let project = Project::from_stl_objects(leaf, objects);
    let too_large = measure_too_large(&project, bed_size);
    LoadedModelFile {
        project,
        info: ModelFileInfo {
            format,
            object_names,
            use_inches,
            zero_volume_removed,
            unit_hint,
            multipart,
            colors_dropped,
            must_not_center,
            too_large,
        },
    }
}

/// Named model file with the `Object too large` answers measured against the
/// current build volume size (`Plater.cpp:10341,10377-10403`).
pub fn read_model_file_geometry(
    filename: &str,
    bytes: &[u8],
    bed_size: [f64; 2],
) -> Result<LoadedModelFile, SliceError> {
    let mut loaded = read_model_file(filename, bytes)?;
    loaded.info.too_large = measure_too_large(&loaded.project, bed_size);
    Ok(loaded)
}

/// STEP geometry with the same question facts as `Model::read_from_step`
/// (`STEP.cpp:564-685`): one object with the named solid volumes and no
/// instances, centered/grounded by the add path.
pub fn read_step_geometry(
    input: &[u8],
    filename: &str,
    options: CadImportOptions,
    bed_size: [f64; 2],
) -> Result<LoadedModelFile, SliceError> {
    let meshes = crate::step::load_step_meshes(input, options)?;
    let (volumes, _ground_z) = crate::cad::build_cad_volumes(filename, meshes)?;
    let leaf = leaf_name(filename);
    let object = ProjectObject::new(
        filename.to_owned(),
        1,
        (
            leaf.to_owned(),
            String::new(),
            Default::default(),
            Default::default(),
        ),
        volumes,
        Vec::new(),
    );
    Ok(loaded_geometry(
        vec![object],
        GeometrySource {
            format: ModelFileFormat::Step,
            filename,
            use_inches: false,
            colors_dropped: false,
            must_not_center: false,
            bed_size,
        },
    ))
}

/// 3MF loaded with `LoadStrategy::LoadModel` only (`Plater.cpp:19014-19029`):
/// geometry and `Metadata/model_settings.config` (names, part types, object
/// settings, modifiers and paint); project settings/presets/plates stay the
/// caller's.
pub async fn read_three_mf_geometry(
    input: impl AsRef<[u8]>,
    filename: &str,
    request: ProfileSliceRequest<'_>,
    bed_size: [f64; 2],
) -> Result<LoadedModelFile, SliceError> {
    let request = ProfileSliceRequest {
        placement: Placement::None,
        ..request
    };
    let imported = crate::import_three_mf(input, LoadStrategy::LOAD_MODEL, request).await?;
    let objects = imported.model.into_objects();
    Ok(loaded_geometry(
        objects,
        GeometrySource {
            format: ModelFileFormat::ThreeMf,
            filename,
            use_inches: false,
            colors_dropped: false,
            must_not_center: true,
            bed_size,
        },
    ))
}
