//! Validates a byte-only cache payload against the resolved plate target.

use crate::{Project, SliceError, project::effective_config::types::BoundedResolvedProjectConfig};

use super::{
    config_hash::region_config_hash,
    model::{SliceDataLoad, SliceDataTarget},
    read::read_object,
};

pub(in crate::project_slice) fn probe_plate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    load: Option<&SliceDataLoad>,
) -> Result<(), SliceError> {
    let Some(load) = load else {
        return Ok(());
    };
    let plate = project.first_plate_id();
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
            let Some(bytes) = load.payload(plate, identify_id) else {
                continue;
            };
            let target = SliceDataTarget {
                volume_ids: source
                    .volumes()
                    .iter()
                    .map(|volume| volume.id() as usize)
                    .collect(),
                region_hashes: resolved_object
                    .all_regions
                    .iter()
                    .map(region_config_hash)
                    .collect(),
            };
            return match read_object(bytes, &target) {
                Ok(_) => Err(SliceError::UnsupportedProjectFeature(format!(
                    "loading slicedata cache object {identify_id} is not supported"
                ))),
                Err(error) => Err(SliceError::SliceData(error)),
            };
        }
    }
    Ok(())
}
