use serde_json::{Map, Value, json};

pub(super) struct EdgeCase {
    pub(super) label: &'static str,
    pub(super) kind: &'static str,
    pub(super) edits: Value,
    pub(super) slice: bool,
}

pub(super) fn case(label: &'static str, kind: &'static str, key: &str, value: Value) -> EdgeCase {
    let mut map = Map::new();
    map.insert(key.to_owned(), value);
    EdgeCase {
        label,
        kind,
        edits: Value::Object(map),
        slice: false,
    }
}

pub(super) fn slice_case(
    label: &'static str,
    kind: &'static str,
    key: &str,
    value: Value,
) -> EdgeCase {
    EdgeCase {
        slice: true,
        ..case(label, kind, key, value)
    }
}

pub(super) fn success_cases() -> Vec<EdgeCase> {
    vec![
        case(
            "filament-old-wall-filament-string",
            "filament",
            "wall_filament",
            json!("2"),
        ),
        case(
            "filament-old-infill-extruder-string",
            "filament",
            "infill_extruder",
            json!("2"),
        ),
        case(
            "filament-old-wall-filament-array",
            "filament",
            "wall_filament",
            json!(["2"]),
        ),
        slice_case(
            "filament-support-object-xy-20",
            "filament",
            "support_object_xy_distance",
            json!(["20"]),
        ),
        slice_case(
            "filament-support-object-xy-1",
            "filament",
            "support_object_xy_distance",
            json!(["1"]),
        ),
        slice_case(
            "filament-support-object-xy-string-1",
            "filament",
            "support_object_xy_distance",
            json!("1"),
        ),
        slice_case(
            "filament-support-object-xy-string-0",
            "filament",
            "support_object_xy_distance",
            json!("0"),
        ),
        slice_case(
            "filament-ironing-direction",
            "filament",
            "ironing_direction",
            json!(["1,0"]),
        ),
        slice_case(
            "machine-printable-area-empty",
            "machine",
            "printable_area",
            json!([]),
        ),
        slice_case(
            "machine-printable-area-one-empty",
            "machine",
            "printable_area",
            json!([""]),
        ),
        case(
            "filament-different-settings-1",
            "filament",
            "different_settings_to_system",
            json!(["1"]),
        ),
        case(
            "filament-different-settings-0",
            "filament",
            "different_settings_to_system",
            json!(["0"]),
        ),
        case(
            "filament-different-settings-20",
            "filament",
            "different_settings_to_system",
            json!(["20"]),
        ),
        case(
            "filament-inherits-cummulative-auto",
            "filament",
            "inherits_cummulative",
            json!(["Auto"]),
        ),
        case(
            "filament-inherits-cummulative-joined",
            "filament",
            "inherits_cummulative",
            json!(["1,0"]),
        ),
        case(
            "machine-inherits-cummulative",
            "machine",
            "inherits_cummulative",
            json!("1"),
        ),
        case(
            "process-different-settings-empty",
            "process",
            "different_settings_to_system",
            json!([""]),
        ),
        case(
            "process-different-settings-unknown",
            "process",
            "different_settings_to_system",
            json!(["1"]),
        ),
        case(
            "process-different-settings-joined",
            "process",
            "different_settings_to_system",
            json!(["1,0"]),
        ),
        case(
            "machine-different-settings-joined",
            "machine",
            "different_settings_to_system",
            json!(["1,0"]),
        ),
        case(
            "filament-arc-fitting-array",
            "filament",
            "enable_arc_fitting",
            json!(["0"]),
        ),
        case(
            "filament-arc-fitting-string",
            "filament",
            "enable_arc_fitting",
            json!("0"),
        ),
        case(
            "filament-power-loss-array",
            "filament",
            "enable_power_loss_recovery",
            json!(["1"]),
        ),
        case(
            "filament-power-loss-string",
            "filament",
            "enable_power_loss_recovery",
            json!("enable"),
        ),
        case(
            "filament-vertical-shell-array",
            "filament",
            "ensure_vertical_shell_thickness",
            json!(["0"]),
        ),
        case(
            "machine-extruder-printable-area-spaces",
            "machine",
            "extruder_printable_area",
            json!(["  "]),
        ),
        case(
            "machine-extruder-printable-area-nil",
            "machine",
            "extruder_printable_area",
            json!(["nil"]),
        ),
        slice_case(
            "process-initial-layer-travel-acceleration-empty",
            "process",
            "initial_layer_travel_acceleration",
            json!([""]),
        ),
        slice_case(
            "process-overhang-1-4-speed-empty",
            "process",
            "overhang_1_4_speed",
            json!([]),
        ),
        case(
            "process-filament-type-two",
            "process",
            "filament_type",
            json!(["PLA", "PETG"]),
        ),
        case(
            "machine-filament-type-two",
            "machine",
            "filament_type",
            json!(["PLA", "PETG"]),
        ),
        case(
            "process-filament-variant-two",
            "process",
            "filament_extruder_variant",
            json!(["Direct Drive Standard", "Direct Drive Standard"]),
        ),
        case(
            "machine-filament-variant-two",
            "machine",
            "filament_extruder_variant",
            json!(["Direct Drive Standard", "Direct Drive Standard"]),
        ),
        case(
            "filament-variant-empty-string",
            "filament",
            "filament_extruder_variant",
            json!(""),
        ),
        case(
            "filament-variant-empty-array",
            "filament",
            "filament_extruder_variant",
            json!([]),
        ),
        case(
            "process-draft-shield-spaces",
            "process",
            "draft_shield",
            json!([" disabled "]),
        ),
        case(
            "machine-printer-technology-spaces",
            "machine",
            "printer_technology",
            json!([" FFF "]),
        ),
        case(
            "process-support-base-pattern-spaces",
            "process",
            "support_base_pattern",
            json!([" rectilinear "]),
        ),
        case(
            "process-support-ironing-pattern-spaces",
            "process",
            "support_ironing_pattern",
            json!([" rectilinear "]),
        ),
        case(
            "process-ironing-pattern-spaces",
            "process",
            "ironing_pattern",
            json!([" rectilinear "]),
        ),
        case(
            "process-adaptive-infill-gradient-spaces",
            "process",
            "adaptive_infill_gradient",
            json!([" linear "]),
        ),
        case(
            "process-print-order-spaces",
            "process",
            "print_order",
            json!([" default "]),
        ),
        case(
            "process-timelapse-type-spaces",
            "process",
            "timelapse_type",
            json!([" 0 "]),
        ),
        case(
            "machine-chamber-temperatures",
            "machine",
            "chamber_temperatures",
            json!(["1", "0"]),
        ),
        case(
            "process-chamber-temperatures",
            "process",
            "chamber_temperatures",
            json!(["1", "0"]),
        ),
        slice_case(
            "filament-extruder-variant-list-zero",
            "filament",
            "extruder_variant_list",
            json!(["0"]),
        ),
        slice_case(
            "process-default-junction-deviation-nil",
            "process",
            "default_junction_deviation",
            json!(["nil"]),
        ),
        slice_case(
            "process-belt-purge-tower-object",
            "process",
            "belt_purge_tower_object",
            json!(["1"]),
        ),
        slice_case(
            "process-timelapse-no-toolhead",
            "process",
            "timelapse_no_toolhead",
            json!(["1"]),
        ),
        slice_case(
            "filament-machine-max-acceleration-x",
            "filament",
            "machine_max_acceleration_x",
            json!(["10000,2500,10000"]),
        ),
        slice_case(
            "filament-machine-max-jerk-z-empty",
            "filament",
            "machine_max_jerk_z",
            json!([]),
        ),
    ]
}
