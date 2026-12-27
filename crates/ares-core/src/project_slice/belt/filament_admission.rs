use crate::{
    ExtruderType, NozzleVolumeType, Nullable, OrcaInt, Project, ProjectFilamentMapMode, SliceError,
    project::{
        effective_config::{
            types::BoundedResolvedProjectConfig,
            usage::{append_object_filaments, object_usage_input},
        },
        raw_settings::ProjectSettingsRaw,
    },
};

pub(super) fn admits_multiple_filaments(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    source: &crate::ProjectObject,
) -> bool {
    let settings = &resolved.views.full;
    if source.is_mm_painted(resolved.logical_filament_count)
        || (settings.project.print.nozzle_diameter.0.len() != 1
            && resolved.usage.supported_used_filaments.len() > 1)
    {
        return false;
    }
    let raw = &project.documents().project_settings_raw;
    !any_value(raw, "filament_is_mixed", enabled)
        && !any_value(raw, "extruder_max_nozzle_count", |count| {
            count.parse::<i32>().is_ok_and(|count| count > 1)
        })
}

// ToolOrdering.cpp:1799–1806 returns the non-BBL identity map before grouping.
pub(super) fn admits_independent_heads(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<bool, SliceError> {
    let settings = &resolved.views.full;
    let raw = &project.documents().project_settings_raw;
    let input = project.settings();
    let heads = &input.printer.gcode;
    let variant = "Direct Drive Standard";
    // Validate the source columns used by CLI matrix preparation, before the
    // materialized printer view can expand or substitute any missing columns.
    if resolved.logical_filament_count != 2
        || settings.project.gcode.filament_map_mode != ProjectFilamentMapMode::AutoForFlush
        || settings.filament.gcode.filament_type.0 != ["PLA", "PLA"]
        || settings.filament.gcode.filament_colour.0.len() != 2
        || input.project.print.nozzle_diameter.0.len() != 2
        || input.project.gcode.nozzle_volume_type.0 != [NozzleVolumeType::Standard; 2]
        || input.project.print.extruder_offset.0.len() != 2
        || heads.extruder_type.0 != [ExtruderType::DirectDrive; 2]
        || heads.printer_extruder_id.0 != [OrcaInt(1), OrcaInt(2)]
        || heads.printer_extruder_variant.0 != [variant; 2]
        || input.printer.remaining.extruder_variant_list.0 != [variant; 2]
        || heads.nozzle_flush_dataset.0 != [const { Nullable::Value(OrcaInt(0)) }; 2]
        || !raw.get("extruder_max_nozzle_count").is_some_and(|values| {
            values.len() == 2
                && values
                    .token()
                    .is_some_and(|values| values.split([';', ',']).eq(["1", "1"]))
        })
        || any_value(raw, "extruder_nozzle_stats", |value| !value.is_empty())
        || any_value(raw, "filament_is_mixed", enabled)
        || any_value(raw, "enable_filament_dynamic_map", enabled)
        || any_value(raw, "has_filament_switcher", enabled)
        || !project.curr_plate_custom_gcodes().gcodes.is_empty()
        || crate::print::validate::project_is_bbl(settings, raw, None)?
    {
        return Ok(false);
    }

    let objects = resolved
        .objects
        .iter()
        .filter(|o| !o.print_objects.is_empty());
    let single_object = objects.clone().nth(1).is_none();
    let mut assigned = [false; 2];
    for object in objects {
        let source = &project.objects()[object.source_object_index];
        let options = &object.object;
        // PrintObject.cpp:5088–5146 and BeltBrim.cpp:403–448 handle support and
        // brim independently of independent dual-head tool ordering.
        if object.print_objects.len() != 1
            || options.enforce_support_layers.0 != 0
            || options.raft_layers.0 != 0
            || !source.layer_config_ranges().is_empty()
            || !source.layer_height_profile().is_empty()
            || source.volumes().iter().any(|part| {
                let mesh = part.mesh();
                !mesh.mmu_segmentation_facets.mapping.is_empty()
                    || !mesh.supported_facets.mapping.is_empty()
                    || !mesh.seam_facets.mapping.is_empty()
                    || !mesh.fuzzy_skin_facets.mapping.is_empty()
            })
        {
            return Ok(false);
        }
        // ToolOrdering.cpp:3063–3090 updates only used slots for a single multipart placement.
        let used = resolved.usage.supported_used_filaments.as_slice();
        if single_object && source.volumes().len() == 2 {
            return Ok(matches!(used, [0] | [1] | [0, 1]));
        }
        if source.volumes().len() != 1 || used != [0, 1] {
            return Ok(false);
        }
        let mut demand = Vec::new();
        append_object_filaments(
            &mut demand,
            &object_usage_input(source, object),
            false,
            resolved.logical_filament_count,
        );
        let [slot, rest @ ..] = demand.as_slice() else {
            return Ok(false);
        };
        let Some(used) = assigned.get_mut(*slot) else {
            return Ok(false);
        };
        if *used || rest.iter().any(|value| value != slot) {
            return Ok(false);
        }
        *used = true;
    }
    Ok(assigned == [true; 2])
}

fn enabled(flag: &str) -> bool {
    matches!(flag, "1" | "true")
}

fn any_value(raw: &ProjectSettingsRaw, key: &str, matches: fn(&str) -> bool) -> bool {
    raw.get(key).is_some_and(|values| {
        (0..values.len()).any(|index| {
            values
                .element(index)
                .and_then(|value| value.token())
                .is_some_and(|value| value.split([';', ',']).any(matches))
        })
    })
}
