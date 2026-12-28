use crate::{
    ObjectOptions, ProcessBrimType, ProcessTimelapseType, ProjectObject, ProjectSettings,
    ProjectVolume, ProjectVolumeType, RegionOptions,
};

use super::{
    grouping::GroupedPrintObjects,
    types::{BoundedProjectUsage, ProjectUsageCoverage, ResolvedProjectObject},
};

pub(crate) struct ProjectUsageSources<'a> {
    pub(crate) settings: &'a ProjectSettings,
    pub(crate) objects: &'a [ProjectObject],
    pub(crate) grouped: &'a GroupedPrintObjects,
    pub(crate) resolved: &'a [ResolvedProjectObject],
    pub(crate) custom_tool_changes: &'a [i32],
}

pub(crate) struct ObjectUsageInput<'a> {
    pub(crate) object: &'a ObjectOptions,
    pub(crate) regions: &'a [RegionOptions],
    pub(crate) object_extruder: Option<i32>,
    /// `None` models the single default model part of a project without a loaded object.
    pub(crate) volumes: Option<&'a [ProjectVolume]>,
    pub(crate) layer_range_extruders: Vec<i32>,
    pub(crate) has_brim_points: bool,
}

pub(crate) fn collect_bounded_project_usage(
    sources: ProjectUsageSources<'_>,
    wipe_settings: &ProjectSettings,
) -> BoundedProjectUsage {
    let objects = sources
        .grouped
        .by_object
        .iter()
        .filter(|group| !group.groups.is_empty())
        .zip(sources.resolved)
        .map(|(group, resolved)| {
            object_usage_input(&sources.objects[group.source_object_index], resolved)
        })
        .collect::<Vec<_>>();
    collect_usage(
        &objects,
        wipe_settings,
        sources.settings.filament.gcode.filament_diameter.0.len(),
        sources.custom_tool_changes,
    )
}

pub(crate) fn object_usage_input<'a>(
    object: &'a ProjectObject,
    resolved: &'a ResolvedProjectObject,
) -> ObjectUsageInput<'a> {
    ObjectUsageInput {
        object: &resolved.object,
        // Print::extruders reads the model object's own regions; only the
        // schedule data is shared with an earlier representative.
        regions: &resolved.own_regions,
        object_extruder: object.region_overrides().extruder.map(|value| value.0),
        volumes: Some(object.volumes()),
        layer_range_extruders: object
            .layer_config_ranges()
            .iter()
            .filter_map(|range| range.region_overrides().extruder.map(|value| value.0))
            .collect(),
        has_brim_points: object.has_brim_points(),
    }
}

pub(crate) fn append_object_filaments(
    output: &mut Vec<usize>,
    input: &ObjectUsageInput<'_>,
    has_brim: bool,
    logical_filament_count: usize,
) {
    for region in input.regions {
        append_region_filaments(output, region, has_brim, logical_filament_count);
    }
    let Some(volumes) = input.volumes else {
        append_positive(output, input.object_extruder.unwrap_or(1));
        return;
    };
    for volume in volumes {
        if volume.precise_seam().is_some()
            || !matches!(
                volume.volume_type(),
                ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
            )
        {
            continue;
        }
        let states = volume.mesh().mmu_segmentation_facets.used_states();
        for (index, used) in states.iter().enumerate().skip(1) {
            if *used {
                output.push(index - 1);
            }
        }
        let selector = match volume.region_overrides().extruder {
            Some(value) if value.0 != 0 => value.0,
            _ => input.object_extruder.unwrap_or(1),
        };
        append_positive(output, selector);
    }
    for &selector in &input.layer_range_extruders {
        append_positive(output, selector);
    }
}

/// `PrintObject::printing_extruders` (`PrintObject.cpp:4586-4602`): B plus the
/// object's support filaments when support material is active, clamped to the
/// last filament, with slot 0 when the result is empty.
pub(crate) fn append_printing_filaments(
    output: &mut Vec<usize>,
    input: &ObjectUsageInput<'_>,
    has_brim: bool,
    logical_filament_count: usize,
) {
    append_object_filaments(output, input, has_brim, logical_filament_count);
    if has_support_material(input.object) {
        for selector in [
            input.object.support_filament.0,
            input.object.support_interface_filament.0,
        ] {
            if selector > 0 {
                let slot = (selector as usize - 1).min(logical_filament_count.saturating_sub(1));
                output.push(slot);
            }
        }
    }
    if output.is_empty() {
        output.push(0);
    }
    sort_remove_duplicates(output);
}

/// `Print::object_extruders` (`Print.cpp:689-727`): B for every object plus
/// every raw layer-range `extruder > 0` selector, sorted and deduplicated.
pub(crate) fn append_print_object_filaments(
    output: &mut Vec<usize>,
    objects: &[ObjectUsageInput<'_>],
    has_brim: bool,
    logical_filament_count: usize,
) {
    for input in objects {
        append_object_filaments(output, input, has_brim, logical_filament_count);
        for &selector in &input.layer_range_extruders {
            append_positive(output, selector);
        }
    }
    sort_remove_duplicates(output);
}

/// `PrintObject::has_support_material` (`Print.hpp:506-511`).
pub(crate) fn has_support_material(object: &ObjectOptions) -> bool {
    object.enable_support.0 || object.enforce_support_layers.0 > 0 || object.raft_layers.0 > 0
}

pub(crate) fn collect_usage(
    objects: &[ObjectUsageInput<'_>],
    wipe_settings: &ProjectSettings,
    logical_filament_count: usize,
    custom_tool_changes: &[i32],
) -> BoundedProjectUsage {
    let has_brim = objects
        .iter()
        .any(|input| has_brim(input.object, input.has_brim_points));
    let mut object_filaments = Vec::new();
    append_print_object_filaments(
        &mut object_filaments,
        objects,
        has_brim,
        logical_filament_count,
    );
    let mut support_filaments = Vec::new();
    let mut support_uses_current = false;

    for input in objects {
        let object = input.object;
        if has_support_material(object) {
            for selector in [
                object.support_filament.0,
                object.support_interface_filament.0,
            ] {
                support_uses_current |=
                    append_support(&mut support_filaments, selector, logical_filament_count);
            }
        }
    }

    if support_uses_current {
        support_filaments.extend_from_slice(&object_filaments);
    }
    sort_remove_duplicates(&mut support_filaments);

    let mut supported_used_filaments = object_filaments;
    supported_used_filaments.extend(support_filaments);
    // Print.cpp:786-795 appends current-plate ToolChanges before the tower
    // selector and final deduplication, using unsigned 32-bit subtraction.
    // Negative ids are skipped rather than wrapped into large selectors.
    let colour_count = wipe_settings.filament.gcode.filament_colour.0.len();
    supported_used_filaments.extend(
        custom_tool_changes
            .iter()
            .copied()
            .filter(|&selector| selector as usize <= colour_count)
            .map(|selector| (selector.wrapping_sub(1) as u32) as usize),
    );
    let wipe_selector = wipe_settings.process.print.wipe_tower_filament.0;
    if has_wipe_tower(wipe_settings, logical_filament_count)
        && wipe_selector != 0
        && supported_used_filaments.len() > 1
    {
        append_positive(&mut supported_used_filaments, wipe_selector);
    }
    sort_remove_duplicates(&mut supported_used_filaments);

    BoundedProjectUsage {
        supported_used_filaments,
        coverage: ProjectUsageCoverage::TypedConfigSourcesOnly,
    }
}

/// `Print.hpp:419-423`, `PrintObject::has_brim`.
pub(crate) fn has_brim(object: &crate::ObjectOptions, has_brim_points: bool) -> bool {
    object.raft_layers.0 <= 0
        && (object.brim_type == ProcessBrimType::AutoBrim
            || (object.brim_type != ProcessBrimType::NoBrim && object.brim_width.0 > 0.0)
            || (object.brim_type == ProcessBrimType::Painted && has_brim_points))
}

pub(crate) fn append_region_filaments(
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

pub(crate) fn has_wipe_tower(settings: &ProjectSettings, logical_filament_count: usize) -> bool {
    !settings.printer.remaining.belt_printer.0
        && settings.process.print.enable_prime_tower.0
        && ((settings.process.gcode.enable_wrapping_detection.0
            && settings.printer.gcode.wrapping_exclude_area.0.len() > 2)
            || settings.process.print.timelapse_type == ProcessTimelapseType::Smooth
            || (!settings.process.print.spiral_mode.0 && logical_filament_count > 1))
}

fn append_positive(output: &mut Vec<usize>, one_based: i32) {
    if one_based > 0 {
        output.push(one_based as usize - 1);
    }
}

fn append_support(output: &mut Vec<usize>, selector: i32, logical_count: usize) -> bool {
    if selector == 0 {
        return true;
    }
    let normalized = selector.saturating_sub(1).max(0) as usize;
    output.push(if normalized >= logical_count {
        0
    } else {
        normalized
    });
    false
}

fn sort_remove_duplicates(values: &mut Vec<usize>) {
    values.sort_unstable();
    values.dedup();
}
