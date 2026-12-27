use crate::{
    ProjectObject, ProjectVolumeType, RegionOptions,
    project::effective_config::{types::ResolvedProjectObject, usage::has_brim},
};

/// Zero-based logical filament slot indices for each resolved print object
/// (`Print.cpp:696-727`); callers index `filament_is_mixed` with them directly.
pub(crate) fn collect_project_object_extruders(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
    logical_filament_count: usize,
) -> Vec<Vec<usize>> {
    let has_brim = resolved_objects.iter().any(|resolved| {
        has_brim(
            &resolved.object,
            source_objects[resolved.source_object_index].has_brim_points(),
        )
    });

    resolved_objects
        .iter()
        .map(|resolved| {
            let mut extruders = Vec::new();
            // Print.cpp:696-727 collects object extruders from each model object's
            // own regions, including shared print objects' own raw ranges.
            for region in &resolved.own_regions {
                append_region_extruders(&mut extruders, region, has_brim, logical_filament_count);
            }

            let source = &source_objects[resolved.source_object_index];
            let object_extruder = source.region_overrides().extruder;
            for volume in source.volumes().iter().filter(|volume| {
                // Precise-seam helpers are non-printing (`Model.cpp:2719`):
                // they contribute no extruder (`PrintObjectSlice.cpp:173`).
                volume.precise_seam().is_none()
                    && matches!(
                        volume.volume_type(),
                        ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
                    )
            }) {
                // `Model.cpp:2690-2701,2738-2740` (`ModelVolume::extruder_id`): only
                // absent or `0` falls back to the object extruder; non-positive IDs
                // are skipped when collecting used extruders.
                let volume_extruder = volume.region_overrides().extruder;
                let selected = match volume_extruder {
                    Some(value) if value.0 != 0 => value.0,
                    _ => object_extruder.map_or(1, |value| value.0),
                };
                if selected > 0 {
                    extruders.push(selected as usize - 1);
                }
                let painted = volume.mesh().mmu_segmentation_facets.used_states();
                extruders.extend(
                    (1..painted.len())
                        .filter(|&state| painted[state])
                        .map(|state| state - 1),
                );
            }
            for range in source.layer_config_ranges() {
                if let Some(value) = range.region_overrides().extruder {
                    if value.0 > 0 {
                        extruders.push(value.0 as usize - 1);
                    }
                }
            }

            extruders.sort_unstable();
            extruders.dedup();
            extruders
        })
        .collect()
}

fn append_region_extruders(
    output: &mut Vec<usize>,
    region: &RegionOptions,
    has_brim: bool,
    logical_filament_count: usize,
) {
    if region.wall_loops.0 > 0 || has_brim {
        append_region_selector(
            output,
            region.outer_wall_filament_id.0,
            logical_filament_count,
        );
    }
    if region.wall_loops.0 > 1 {
        append_region_selector(
            output,
            region.inner_wall_filament_id.0,
            logical_filament_count,
        );
    }
    if region.sparse_infill_density.0 > 0.0 {
        append_region_selector(
            output,
            region.sparse_infill_filament_id.0,
            logical_filament_count,
        );
    }
    if region.sparse_infill_density.0 > 0.0
        || region.top_shell_layers.0 > 0
        || region.bottom_shell_layers.0 > 0
    {
        append_region_selector(
            output,
            region.internal_solid_filament_id.0,
            logical_filament_count,
        );
    }
    if region.top_shell_layers.0 > 0 {
        append_region_selector(
            output,
            region.top_surface_filament_id.0,
            logical_filament_count,
        );
    }
    if region.bottom_shell_layers.0 > 0 {
        append_region_selector(
            output,
            region.bottom_surface_filament_id.0,
            logical_filament_count,
        );
    }
}

fn append_region_selector(output: &mut Vec<usize>, selector: i32, logical_count: usize) {
    let normalized = selector.saturating_sub(1).max(0) as usize;
    output.push(if normalized >= logical_count {
        0
    } else {
        normalized
    });
}
