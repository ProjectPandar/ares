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
    pub(in crate::project_slice) validation_warnings: Vec<crate::ValidationWarning>,
    pub(in crate::project_slice) planned_objects: Vec<PlannedPrintObject>,
    pub(in crate::project_slice) object: ConvertedObject,
}

pub(in crate::project_slice) struct LoadedEntry {
    pub(in crate::project_slice) source_object_index: usize,
    pub(in crate::project_slice) transform_index: usize,
    pub(in crate::project_slice) object: ConvertedObject,
}

pub(in crate::project_slice) struct SliceDataAccess<'a> {
    pub(in crate::project_slice) load: Option<&'a mut SliceDataLoad>,
    pub(in crate::project_slice) fallback: Option<&'a dyn Fn(crate::SliceDataFallback)>,
}

impl SliceDataAccess<'_> {
    pub(in crate::project_slice) fn none() -> Self {
        Self {
            load: None,
            fallback: None,
        }
    }
}

/// Validates one plate's cache payload before slicing (`OrcaSlicer.cpp:7093-7100`).
/// Recoverable cache errors (`-55`, `-56`, `-57`) invoke the CLI fallback callback
/// and drop that plate from the loaded cache; unrepresentable payloads fail loudly.
pub(in crate::project_slice) fn admit_plate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    access: SliceDataAccess<'_>,
) -> Result<(), SliceError> {
    let Some(load) = access.load else {
        return Ok(());
    };
    if !load.is_active() {
        return Ok(());
    }
    let plate = project.first_plate_id();
    if let Some(fallback) = access.fallback
        && !load.has_plate_dir(plate)
    {
        fallback(crate::SliceDataFallback::PlateError { plate, ret: -55 });
        load.remove_plate(plate);
        return Ok(());
    }
    match resolve(project, resolved, Some(&*load)) {
        Ok(entries) => {
            if let Some(fallback) = access.fallback {
                warn_missing_shared_objects(project, resolved, entries.as_deref(), fallback);
            }
            Ok(())
        }
        Err(SliceError::SliceData(error)) => {
            if let Some(fallback) = access.fallback {
                fallback(crate::SliceDataFallback::PlateError {
                    plate,
                    ret: error.cli_code(),
                });
                load.remove_plate(plate);
                Ok(())
            } else {
                Err(SliceError::SliceData(error))
            }
        }
        Err(error) => Err(error),
    }
}

/// Emits `Print.cpp:3405` for objects without cached layers and without a shared twin.
fn warn_missing_shared_objects(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    entries: Option<&[LoadedEntry]>,
    fallback: &dyn Fn(crate::SliceDataFallback),
) {
    let reuse_shared = !resolved.views.full.printer.remaining.belt_printer.0;
    let layout = crate::project_slice::shared::SharedLayout::new(&resolved.objects, reuse_shared);
    let mut loaded_owners = std::collections::BTreeSet::new();
    for entry in entries.into_iter().flatten() {
        if let Some(owner) = layout.owner_of((entry.source_object_index, entry.transform_index)) {
            loaded_owners.insert(owner);
        }
    }
    for resolved_object in &resolved.objects {
        let source = &project.objects()[resolved_object.source_object_index];
        let loaded_id = source
            .instances()
            .first()
            .and_then(|instance| instance.loaded_label_id())
            .unwrap_or(0);
        for transform_index in 0..resolved_object.print_objects.len() {
            let Some(owner) =
                layout.owner_of((resolved_object.source_object_index, transform_index))
            else {
                continue;
            };
            if loaded_owners.insert(owner) {
                fallback(crate::SliceDataFallback::MissingSharedObject { loaded_id });
            }
        }
    }
}

pub(in crate::project_slice) fn resolve(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    load: Option<&SliceDataLoad>,
) -> Result<Option<Vec<LoadedEntry>>, SliceError> {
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
        for (transform_index, print_object) in resolved_object.print_objects.iter().enumerate() {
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
                targets.push((resolved_object, source, identify_id, transform_index));
            }
        }
    }
    let mut entries = Vec::with_capacity(targets.len());
    for (resolved_object, source, identify_id, transform_index) in targets {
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
            Err(error @ SliceDataError::UnsupportedBridgeEdges) => {
                return Err(SliceError::UnsupportedProjectFeature(error.to_string()));
            }
            Err(error @ SliceDataError::InvalidVolumeIndex { .. }) => {
                // `Print.cpp:7086-7099`: Native returns CLI_IMPORT_CACHE_LOAD_FAILED;
                // the CLI probe falls back to normal slicing with the same result.
                return Err(SliceError::SliceData(error));
            }
            Err(error) => return Err(SliceError::SliceData(error)),
        };
        let object = validate::validate(&object, source, resolved_object)?;
        if object.layers.is_empty() {
            continue;
        }
        entries.push(LoadedEntry {
            source_object_index: resolved_object.source_object_index,
            transform_index,
            object,
        });
    }
    Ok((!entries.is_empty()).then_some(entries))
}

pub(in crate::project_slice) fn overlay(
    ordered: &mut crate::project_slice::island_print_order::PreparedPostIslandPrintOrder,
    context: &mut crate::SlicerContext<'_>,
) -> Result<(), SliceError> {
    let reuse_shared = context.reuses_shared_clone_geometry();
    let cancel = context.cancel_token();
    let built = {
        let traversal = &ordered
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor;
        let Some(entries) = resolve(
            &traversal.project,
            &traversal.resolved,
            context.slicedata_load.as_ref(),
        )?
        else {
            return Ok(());
        };
        let layout = crate::project_slice::shared::SharedLayout::new(
            &traversal.resolved.objects,
            reuse_shared,
        );
        let mut built = Vec::with_capacity(entries.len());
        for entry in entries {
            let owner = layout
                .owner_of((entry.source_object_index, entry.transform_index))
                .ok_or_else(|| {
                    SliceError::InvalidInput(
                        "loaded cache entry has no kept geometry slot".to_owned(),
                    )
                })?;
            let resolved_object = traversal
                .resolved
                .objects
                .iter()
                .find(|object| object.source_object_index == entry.source_object_index)
                .ok_or_else(|| {
                    SliceError::InvalidInput("loaded cache entry has no resolved object".to_owned())
                })?;
            let normal_prelude = &traversal.objects[owner]
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object;
            let (normal_plan, _, _) = normal_prelude.as_parts().0.as_parts().0.as_parts();
            let loaded = build::build_slot(build::SlotBuildInput {
                project: &traversal.project,
                resolved: &traversal.resolved,
                resolved_object,
                transform_index: entry.transform_index,
                normal_plan,
                object: &entry.object,
                scale: traversal.scale,
                cancel: &cancel,
            })?;
            built.push((owner, loaded));
        }
        built
    };
    for (owner, loaded) in built {
        let build::LoadedSlotEntries {
            traversal_object,
            surface_records,
            object_spacing,
            fill_layers,
            island_layers,
            ordered_layers,
            support_layers,
            top_surfaces,
        } = loaded;
        ordered.objects[owner] = ordered_layers;
        ordered.support_layers[owner] = support_layers;
        ordered.top_surfaces[owner] = top_surfaces;
        ordered.curled_lines[owner] = Vec::new();
        let islands = &mut ordered.predecessor;
        islands.objects[owner] = island_layers;
        let filled = &mut islands.predecessor;
        filled.objects[owner] = fill_layers;
        let infill = &mut filled.predecessor;
        let bridged = &mut infill.predecessor;
        bridged.lightning_generators[owner] = None;
        bridged.adaptive_infill_fields[owner] = Default::default();
        let external = &mut bridged.predecessor;
        external.object_spacings[owner] = object_spacing;
        let horizontal = &mut external.predecessor;
        horizontal.objects[owner] =
            crate::project_slice::prepare_infill::surface_type_detection::types::PreparedSurfaceTypeObject {
                records: surface_records,
            };
        let traversal = &mut horizontal.predecessor;
        traversal.objects[owner] = traversal_object;
    }
    Ok(())
}

pub(in crate::project_slice) fn build(
    state: LoadedPlateState,
    context: &mut crate::SlicerContext,
) -> Result<crate::project_slice::island_print_order::PreparedPostIslandPrintOrder, SliceError> {
    build::build(state, context)
}
