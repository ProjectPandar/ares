//! Object-form cache loading (`Print.cpp:6930-7120`).

mod build;
mod convert;
mod validate;

pub(in crate::project_slice) use validate::ConvertedObject;

use crate::{
    Project, SliceError, geometry::CoordinateScale,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

use super::super::layers::PlannedPrintObject;
use super::config_hash::region_config_hash;
use super::error::SliceDataError;
use super::model::{SliceDataLoad, SliceDataTarget};
use super::read::read_object;

pub(in crate::project_slice) struct LoadedSlice {
    pub(in crate::project_slice) planned_objects: Vec<PlannedPrintObject>,
    pub(in crate::project_slice) object: ConvertedObject,
}

pub(in crate::project_slice) struct LoadedPlateState {
    pub(in crate::project_slice) project: Project,
    pub(in crate::project_slice) resolved: BoundedResolvedProjectConfig,
    pub(in crate::project_slice) config_block: Option<Vec<u8>>,
    pub(in crate::project_slice) scale: CoordinateScale,
    pub(in crate::project_slice) validation_warnings: Vec<&'static str>,
    pub(in crate::project_slice) planned_objects: Vec<PlannedPrintObject>,
    pub(in crate::project_slice) object: ConvertedObject,
}

pub(in crate::project_slice) fn resolve(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    load: Option<&SliceDataLoad>,
) -> Result<Option<ConvertedObject>, SliceError> {
    let Some(load) = load else {
        return Ok(None);
    };
    if load.is_empty() {
        return Ok(None);
    }
    let plate = project.first_plate_id();
    let mut targets = Vec::new();
    for resolved_object in &resolved.objects {
        let source = &project.objects()[resolved_object.source_object_index];
        for print_object in &resolved_object.print_objects {
            let Some(instance_index) = print_object.instance_indices.first().copied() else {
                continue;
            };
            let instance = &source.instances()[instance_index];
            let identify_id = instance
                .loaded_label_id()
                .filter(|&id| id > 0)
                .map(u64::from)
                .unwrap_or_else(|| u64::from(instance.labeled_id()));
            if load.payload(plate, identify_id).is_some() {
                targets.push((resolved_object, source, identify_id));
            }
        }
    }
    if targets.is_empty() {
        return Ok(None);
    }
    if targets.len() != 1 || resolved.objects.len() != 1 {
        return Err(SliceError::UnsupportedProjectFeature(
            "slicedata multi-object or shared-object plate loading is not representable \
             (Print.cpp:6930-6953, 7000-7032, 7081-7102)"
                .to_owned(),
        ));
    }
    let (resolved_object, source, identify_id) = targets[0];
    let bytes = load.payload(plate, identify_id).ok_or_else(|| {
        SliceError::SliceData(SliceDataError::MissingField("object payload".to_owned()))
    })?;
    let target = SliceDataTarget {
        volume_count: source.volumes().len(),
        region_hashes: resolved_object
            .all_regions
            .iter()
            .map(region_config_hash)
            .collect(),
    };
    let object = match read_object(bytes, &target) {
        Ok(object) => object,
        Err(
            error @ (SliceDataError::UnsupportedSupportLayers
            | SliceDataError::UnsupportedBridgeEdges),
        ) => return Err(SliceError::UnsupportedProjectFeature(error.to_string())),
        Err(error @ SliceDataError::InvalidVolumeIndex { .. }) => {
            // `Print.cpp:7086-7099`: Native returns CLI_IMPORT_CACHE_LOAD_FAILED;
            // the CLI probe falls back to normal slicing with the same result.
            return Err(SliceError::SliceData(error));
        }
        Err(error) => return Err(SliceError::SliceData(error)),
    };
    let object = validate::validate(&object, source, resolved_object)?;
    if object.layers.is_empty() {
        return Ok(None);
    }
    Ok(Some(object))
}

pub(in crate::project_slice) fn build(
    state: LoadedPlateState,
    context: &mut crate::SlicerContext,
) -> Result<crate::project_slice::island_print_order::PreparedPostIslandPrintOrder, SliceError> {
    build::build(state, context)
}
