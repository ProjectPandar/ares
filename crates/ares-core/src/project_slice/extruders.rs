use crate::{
    ProjectObject, ProjectSettings,
    project::effective_config::{
        types::ResolvedProjectObject,
        usage::{
            append_object_filaments, append_print_object_filaments, append_printing_filaments,
            has_brim, has_support_material, has_wipe_tower, object_usage_input,
        },
    },
};

/// `Print::has_brim` (`Print.cpp:852-854`) across every resolved print object.
pub(crate) fn print_has_brim(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
) -> bool {
    resolved_objects.iter().any(|resolved| {
        has_brim(
            &resolved.object,
            source_objects[resolved.source_object_index].has_brim_points(),
        )
    })
}

/// `PrintObject::object_extruders` (**B**, `PrintObject.cpp:4565-4584`) for one
/// object, sorted and deduplicated.
pub(crate) fn object_filaments(
    source: &ProjectObject,
    resolved: &ResolvedProjectObject,
    has_brim: bool,
    logical_filament_count: usize,
) -> Vec<usize> {
    let input = object_usage_input(source, resolved);
    let mut extruders = Vec::new();
    append_object_filaments(&mut extruders, &input, has_brim, logical_filament_count);
    extruders.sort_unstable();
    extruders.dedup();
    extruders
}

/// **B** for every resolved print object, in resolved object order.
pub(crate) fn collect_object_filaments(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
    logical_filament_count: usize,
) -> Vec<Vec<usize>> {
    let has_brim = print_has_brim(source_objects, resolved_objects);
    resolved_objects
        .iter()
        .map(|resolved| {
            let source = &source_objects[resolved.source_object_index];
            object_filaments(source, resolved, has_brim, logical_filament_count)
        })
        .collect()
}

/// `Print::append_painted_everywhere_extruders` (`Print.cpp:2068-2084`):
/// when painting covers every facet and no band cut is active, the object
/// prints only its painted filaments (zero-based slots).
pub(crate) fn painted_everywhere_filaments(
    source: &ProjectObject,
    object: &crate::ObjectOptions,
) -> Option<Vec<usize>> {
    if !(object.interlocking_beam.0
        || (object.mmu_segmented_region_max_width.0 == 0.0
            && object.mmu_segmented_region_interlocking_depth.0 == 0.0))
    {
        return None;
    }
    if !source.volumes().iter().all(|volume| {
        volume.volume_type() != crate::ProjectVolumeType::ModelPart
            || volume.is_mm_painted_everywhere()
    }) {
        return None;
    }
    let mut filaments = Vec::new();
    for volume in source
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
    {
        let states = volume.mesh().mmu_segmentation_facets.used_states();
        filaments.extend(
            states
                .iter()
                .enumerate()
                .skip(1)
                .filter_map(|(state, &used)| used.then_some(state - 1)),
        );
    }
    filaments.sort_unstable();
    filaments.dedup();
    Some(filaments)
}

/// `PrintObject::printing_extruders` (**C**, `PrintObject.cpp:4586-4602`).
pub(crate) fn printing_filaments(
    source: &ProjectObject,
    resolved: &ResolvedProjectObject,
    has_brim: bool,
    logical_filament_count: usize,
) -> Vec<usize> {
    let input = object_usage_input(source, resolved);
    let mut extruders = Vec::new();
    append_printing_filaments(&mut extruders, &input, has_brim, logical_filament_count);
    extruders
}

/// `Print::object_extruders` (**A**, `Print.cpp:689-727`) for the whole print.
pub(crate) fn collect_print_object_filaments(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
    logical_filament_count: usize,
) -> Vec<usize> {
    let has_brim = print_has_brim(source_objects, resolved_objects);
    let inputs = resolved_objects
        .iter()
        .map(|resolved| object_usage_input(&source_objects[resolved.source_object_index], resolved))
        .collect::<Vec<_>>();
    let mut extruders = Vec::new();
    append_print_object_filaments(&mut extruders, &inputs, has_brim, logical_filament_count);
    extruders
}

/// `Print::extruders(false)` (`Print.cpp:730-805`): A plus print-level support
/// material extruders and the wipe-tower selector.
pub(crate) fn print_extruders(
    source_objects: &[ProjectObject],
    resolved_objects: &[ResolvedProjectObject],
    settings: &ProjectSettings,
    logical_filament_count: usize,
) -> Vec<usize> {
    let object_tools =
        collect_print_object_filaments(source_objects, resolved_objects, logical_filament_count);
    let mut support_tools = Vec::new();
    let mut support_uses_current = false;
    for resolved in resolved_objects {
        let options = &resolved.object;
        if !has_support_material(options) {
            continue;
        }
        for id in [
            options.support_filament.0,
            options.support_interface_filament.0,
        ] {
            if id == 0 {
                support_uses_current = true;
                continue;
            }
            let slot = (id as usize).saturating_sub(1);
            support_tools.push(if slot >= logical_filament_count {
                0
            } else {
                slot
            });
        }
    }
    if support_uses_current {
        support_tools.extend_from_slice(&object_tools);
    }
    let mut tools = object_tools;
    tools.extend(support_tools);
    if has_wipe_tower(settings, logical_filament_count)
        && settings.process.print.wipe_tower_filament.0 != 0
        && tools.len() > 1
    {
        tools.push(settings.process.print.wipe_tower_filament.0 as usize - 1);
    }
    tools.sort_unstable();
    tools.dedup();
    tools
}
