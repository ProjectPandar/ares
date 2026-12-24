use crate::{ProjectSettings, SliceError, project::raw_settings::RawConfigValue};

struct EmptyVectorReads {
    variant_columns: bool,
    tower: bool,
    type2_tower: bool,
    support: bool,
    toolchange: bool,
    adaptive_pa: bool,
    enable_pa: bool,
    wipe_enabled: bool,
    tower_interface: bool,
}

impl EmptyVectorReads {
    fn new(project: &crate::Project) -> Result<Self, SliceError> {
        let settings = project.settings();
        let raw = &project.documents().project_settings_raw;
        let filament_count = settings.filament.gcode.filament_diameter.0.len();
        let tower =
            crate::project::effective_config::usage::has_wipe_tower(settings, filament_count);
        let is_bbl = crate::print::validate::project_is_bbl(settings, raw, None)?;
        let type2_tower = !is_bbl
            && tower
            && settings.printer.gcode.wipe_tower_type == crate::options::WipeTowerType::Type2;
        let semm = settings.printer.gcode.single_extruder_multi_material.0;
        let enable_pa = any_bool(&settings.filament.gcode.enable_pressure_advance.0);
        let adaptive_pa = paired_bool(
            &settings.filament.gcode.adaptive_pressure_advance.0,
            &settings.filament.gcode.enable_pressure_advance.0,
        );
        let support = settings.process.object.enable_support.0
            || settings.process.object.support_filament.0 != 0
            || settings.process.object.support_interface_filament.0 != 0;
        let toolchange = filament_count > 1 || settings.project.print.nozzle_diameter.0.len() > 1;
        Ok(Self {
            variant_columns: crate::options::printer_variants_materialize(settings, raw),
            tower,
            type2_tower,
            support,
            toolchange,
            adaptive_pa,
            enable_pa,
            wipe_enabled: any_bool(&settings.project.print.wipe.0),
            tower_interface: toolchange || (type2_tower && semm),
        })
    }

    fn semm(&self, settings: &ProjectSettings) -> bool {
        settings.printer.gcode.single_extruder_multi_material.0
    }
}

fn any_bool(values: &[crate::OrcaBool]) -> bool {
    values.iter().any(|value| value.0)
}

fn paired_bool(left: &[crate::OrcaBool], right: &[crate::OrcaBool]) -> bool {
    let len = left.len().max(right.len());
    if len == 0 {
        return false;
    }
    (0..len).any(|index| {
        let a = left.get(index).or_else(|| left.first());
        let b = right.get(index).or_else(|| right.first());
        a.is_some_and(|value| value.0) && b.is_some_and(|value| value.0)
    })
}

fn reject_empty_keys(
    project: &crate::Project,
    keys: impl Fn(&str) -> bool,
) -> Result<(), SliceError> {
    let raw = &project.documents().project_settings_raw;
    for (key, value) in raw.entries() {
        if !keys(key) {
            continue;
        }
        let empty = match value {
            RawConfigValue::List(items) => items.is_empty(),
            RawConfigValue::Text(text) => text.is_empty(),
            _ => false,
        };
        if empty {
            return Err(SliceError::InvalidInput(format!(
                "option {key} is empty after deserialization; Native reads an empty vector (undefined behaviour)"
            )));
        }
    }
    Ok(())
}

fn variant_column_key(key: &str) -> bool {
    matches!(
        key,
        "long_retractions_when_cut"
            | "nozzle_flush_dataset"
            | "nozzle_type"
            | "print_extruder_id"
            | "retract_lift_enforce"
            | "retract_when_changing_layer"
            | "wipe"
            | "z_hop_types"
    )
}

fn all_slicing_key(key: &str) -> bool {
    slicing_indexed_vector(key)
        || matches!(
            key,
            "adaptive_pressure_advance_overhangs"
                | "filament_cooling_moves"
                | "filament_is_support"
                | "filament_minimal_purge_on_wipe_tower"
                | "filament_multitool_ramming_flow"
                | "filament_multitool_ramming_volume"
                | "filament_ramming_parameters"
                | "filament_self_index"
                | "filament_soluble"
                | "filament_tower_interface_print_temp"
                | "pressure_advance"
                | "print_extruder_id"
                | "retract_after_wipe"
                | "retract_before_wipe"
                | "retract_length_toolchange"
                | "retract_restart_extra_toolchange"
                | "wipe_distance"
        )
}

fn guarded_slicing_vector(key: &str, variant_columns: bool) -> bool {
    all_slicing_key(key) || (variant_columns && variant_column_key(key))
}

/// Interrupted loads and active printer-variant columns resolve before
/// `Print::validate`; those empty vectors refuse after the 238 range check so
/// the dropped suffix or invalid variant option cannot fail first. The rest
/// refuse after `Print::validate`, just before slicing reads the list.
pub(crate) fn reject_empty_crash_slicing_vectors(
    project: &crate::Project,
) -> Result<(), SliceError> {
    let raw = &project.documents().project_settings_raw;
    let interrupted = raw.load_interrupted();
    let variant_columns = crate::options::printer_variants_materialize(project.settings(), raw);
    if !interrupted && !variant_columns {
        return Ok(());
    }
    reject_empty_keys(project, |key| {
        (interrupted && guarded_slicing_vector(key, variant_columns))
            || (variant_columns && variant_column_key(key))
    })
}

pub(crate) fn reject_empty_slicing_vectors(project: &crate::Project) -> Result<(), SliceError> {
    let raw = &project.documents().project_settings_raw;
    let variant_columns = crate::options::printer_variants_materialize(project.settings(), raw);
    let reads = EmptyVectorReads::new(project)?;
    reject_empty_keys(project, |key| {
        reads_key(key, &reads, project.settings()) || (variant_columns && variant_column_key(key))
    })
}

fn reads_key(key: &str, reads: &EmptyVectorReads, settings: &ProjectSettings) -> bool {
    match key {
        "adaptive_pressure_advance_overhangs" => reads.adaptive_pa,
        "filament_cooling_moves" | "filament_ramming_parameters" => {
            reads.type2_tower && reads.semm(settings)
        }
        "filament_is_support" | "filament_soluble" => {
            reads.support || reads.tower || settings.filament.gcode.filament_diameter.0.len() > 1
        }
        "filament_minimal_purge_on_wipe_tower" => reads.type2_tower,
        "filament_multitool_ramming_flow" | "filament_multitool_ramming_volume" => {
            reads.type2_tower && !reads.semm(settings)
        }
        "filament_self_index" => !reads.variant_columns,
        "filament_tower_interface_print_temp" => reads.tower_interface,
        "pressure_advance" => reads.enable_pa,
        "print_extruder_id" => reads.variant_columns,
        "retract_after_wipe" | "retract_before_wipe" => reads.wipe_enabled,
        "retract_length_toolchange" | "retract_restart_extra_toolchange" => reads.toolchange,
        "wipe_distance" => reads.wipe_enabled || reads.tower,
        _ => slicing_indexed_vector(key),
    }
}

fn slicing_indexed_vector(key: &str) -> bool {
    matches!(
        key,
        "deretraction_speed"
            | "dont_slow_down_outer_wall"
            | "enable_pressure_advance"
            | "extruder_offset"
            | "extruder_type"
            | "fan_max_speed"
            | "fan_min_speed"
            | "filament_density"
            | "filament_diameter"
            | "filament_end_gcode"
            | "filament_max_volumetric_speed"
            | "filament_start_gcode"
            | "filament_type"
            | "max_layer_height"
            | "min_layer_height"
            | "nozzle_diameter"
            | "nozzle_temperature"
            | "nozzle_temperature_initial_layer"
            | "nozzle_temperature_range_high"
            | "nozzle_temperature_range_low"
            | "nozzle_volume_type"
            | "retract_lift_above"
            | "retract_lift_below"
            | "retract_restart_extra"
            | "retraction_distances_when_cut"
            | "retraction_length"
            | "retraction_minimum_travel"
            | "retraction_speed"
            | "slow_down_for_layer_cooling"
            | "slow_down_layer_time"
            | "slow_down_min_speed"
            | "travel_slope"
            | "z_hop"
    )
}
