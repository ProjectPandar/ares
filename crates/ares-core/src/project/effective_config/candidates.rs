use crate::{
    ObjectOptions, Project, ProjectObject, ProjectSettings, ProjectVolume, ProjectVolumeType,
    RegionOptions, SliceError,
    options::{RegionBase, RegionOverrideSources},
    project::region_graph::{gradient, object_region_graph},
};

use super::{
    ValidatedMaterializedProject,
    grouping::{GroupedPrintObjects, ProjectObjectTransformGroups},
    layers::{LayerCandidateRange, layer_candidate_ranges, layer_range_source_index},
    occupancy::model_part_occupies_range,
    types::{
        ResolvedLayerCandidate, ResolvedModelPartCandidate, ResolvedPrintObjectConfig,
        ResolvedProjectObject,
    },
};

pub(crate) fn resolve_project_objects(
    settings: &ProjectSettings,
    validated: ValidatedMaterializedProject,
    objects: &[ProjectObject],
    grouped: &GroupedPrintObjects,
    process_variant_indices: &[usize],
) -> Result<Vec<ResolvedProjectObject>, SliceError> {
    grouped
        .by_object
        .iter()
        .filter(|groups| !groups.groups.is_empty())
        .map(|groups| {
            let object = &objects[groups.source_object_index];
            let object_options = ObjectOptions::resolve(
                &settings.process.object,
                object.object_overrides(),
                validated.logical_filament_count,
                process_variant_indices,
            );
            let print_objects = resolve_print_objects(objects, grouped, groups);
            Ok(ResolvedProjectObject {
                source_object_index: groups.source_object_index,
                object: object_options,
                print_objects,
                layer_candidates: Vec::new(),
                gradient_volume_slots: Vec::new(),
                all_regions: Vec::new(),
                own_regions: Vec::new(),
            })
        })
        .collect()
}

fn resolve_print_objects(
    objects: &[ProjectObject],
    grouped: &GroupedPrintObjects,
    groups: &ProjectObjectTransformGroups,
) -> Vec<ResolvedPrintObjectConfig> {
    let mut print_objects = groups.groups.clone();
    if grouped.belt {
        return print_objects;
    }
    let source_index = groups.source_object_index;
    let source = &objects[source_index];
    for (transform_index, group) in print_objects.iter_mut().enumerate() {
        group.representative = (source_index, transform_index);
        for (candidate_source_index, candidate_groups) in
            grouped.by_object.iter().take(source_index).enumerate()
        {
            if !objects[candidate_source_index].shares_print_toolpaths(source) {
                continue;
            }
            if let Some((candidate_transform_index, _)) = candidate_groups
                .groups
                .iter()
                .enumerate()
                .find(|(_, candidate)| {
                    candidate.transform == group.transform
                        && crate::project_slice::centering::same_center(
                            &objects[candidate_source_index],
                            candidate,
                            source,
                            group,
                        )
                })
            {
                group.representative = (candidate_source_index, candidate_transform_index);
                break;
            }
        }
    }
    print_objects
}

fn homogeneous_representative_source(print_objects: &[ResolvedPrintObjectConfig]) -> Option<usize> {
    let mut representatives = print_objects.iter().map(|group| group.representative.0);
    let first = representatives.next()?;
    representatives
        .all(|source| source == first)
        .then_some(first)
}

#[expect(
    clippy::too_many_arguments,
    reason = "keeps the resolved candidate inputs explicit"
)]
pub(crate) fn resolve_project_candidates(
    settings: &ProjectSettings,
    validated: ValidatedMaterializedProject,
    project: &Project,
    grouped: &GroupedPrintObjects,
    process_variant_indices: &[usize],
    (shrinkage_z, belt): (f64, bool),
) -> Result<Vec<ResolvedProjectObject>, SliceError> {
    let objects = project.objects();
    let gradient_slots = gradient::enabled_slots(&project.documents().project_settings_raw);
    let mut resolved = resolve_project_objects(
        settings,
        validated,
        objects,
        grouped,
        process_variant_indices,
    )?;
    let range_data = RangeDataContext {
        settings,
        validated: &validated,
        process_variant_indices,
        gradient_slots: &gradient_slots,
        layer_z_scale: if belt { 1.0 } else { shrinkage_z },
    };

    for (index, groups) in grouped
        .by_object
        .iter()
        .filter(|groups| !groups.groups.is_empty())
        .enumerate()
    {
        let object = &objects[groups.source_object_index];
        fill_range_data(&mut resolved[index], object, &range_data);
        resolved[index].own_regions = resolved[index].all_regions.clone();
        if let Some(representative_source) =
            homogeneous_representative_source(&resolved[index].print_objects)
            && representative_source != resolved[index].source_object_index
        {
            let schedule_index = resolved[..index]
                .iter()
                .position(|object| object.source_object_index == representative_source)
                .expect("shared schedule source must resolve before its clone");
            let layer_candidates = resolved[schedule_index].layer_candidates.clone();
            let gradient_volume_slots = resolved[schedule_index].gradient_volume_slots.clone();
            let all_regions = resolved[schedule_index].all_regions.clone();
            resolved[index].layer_candidates = layer_candidates;
            resolved[index].gradient_volume_slots = gradient_volume_slots;
            resolved[index].all_regions = all_regions;
        }
    }

    Ok(resolved)
}

struct RangeDataContext<'a> {
    settings: &'a ProjectSettings,
    validated: &'a ValidatedMaterializedProject,
    process_variant_indices: &'a [usize],
    gradient_slots: &'a [i32],
    layer_z_scale: f64,
}

fn fill_range_data(
    resolved_object: &mut ResolvedProjectObject,
    object: &ProjectObject,
    context: &RangeDataContext<'_>,
) {
    let settings = context.settings;
    let validated = context.validated;
    let process_variant_indices = context.process_variant_indices;
    let gradient_slots = context.gradient_slots;
    let representative = resolved_object.print_objects[0].transform;
    let resolve_region = |volume: &ProjectVolume, layer_range| {
        RegionOptions::resolve(
            &settings.filament.region,
            RegionOverrideSources {
                base: RegionBase::ModelPart {
                    process: &settings.process.region,
                    object: Some(object.region_overrides()),
                    layer_range,
                },
                volume: volume.region_overrides(),
                material: None,
            },
            validated.logical_filament_count,
            process_variant_indices,
        )
    };

    let normalized_ranges = layer_candidate_ranges(object.layer_config_ranges());
    let z_scale = context.layer_z_scale;
    let layer_candidates = normalized_ranges
        .iter()
        .copied()
        .map(|range| {
            let source_range_index =
                layer_range_source_index(&normalized_ranges, (range.min_z, range.max_z))
                    .expect("normalized candidate range must remain addressable");
            let layer_range = source_range_index
                .map(|index| object.layer_config_ranges()[index].region_overrides());
            let scaled_range = LayerCandidateRange {
                min_z: range.min_z * z_scale,
                max_z: if range.max_z == f64::MAX {
                    f64::MAX
                } else {
                    range.max_z * z_scale
                },
                source_range_index: range.source_range_index,
            };
            let model_parts = object
                .volumes()
                .iter()
                .enumerate()
                .filter(|(_, volume)| volume.volume_type() == ProjectVolumeType::ModelPart)
                .filter(|(_, volume)| {
                    model_part_occupies_range(
                        representative,
                        volume,
                        normalized_ranges.len(),
                        scaled_range,
                    )
                })
                .map(|(volume_index, volume)| ResolvedModelPartCandidate {
                    volume_index,
                    region: resolve_region(volume, layer_range),
                })
                .collect();
            ResolvedLayerCandidate {
                min_z: scaled_range.min_z,
                max_z: scaled_range.max_z,
                source_range_index,
                model_parts,
            }
        })
        .collect::<Vec<_>>();

    let first_range = layer_candidates[0]
        .source_range_index
        .map(|index| object.layer_config_ranges()[index].region_overrides());
    resolved_object.gradient_volume_slots = gradient::qualified_slots(
        gradient_slots,
        object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .map(|volume| resolve_region(volume, first_range)),
    );
    resolved_object.layer_candidates = layer_candidates;
    // PrintObject.cpp:3592-3705 resolves modifier feature IDs from parent regions.
    let all_regions = object_region_graph(
        object,
        resolved_object,
        &settings.filament.region,
        validated.logical_filament_count,
        process_variant_indices,
    )
    .all_regions
    .into_iter()
    .map(|region| region.options)
    .collect();
    resolved_object.all_regions = all_regions;
}
