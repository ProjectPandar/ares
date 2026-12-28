use serde_json::json;

use super::preset_edge_values_cases::{EdgeCase, case, slice_case};

pub(super) fn extra_cases() -> Vec<EdgeCase> {
    vec![
        case(
            "process-top-surface-pattern-spaces",
            "process",
            "top_surface_pattern",
            json!([" monotonicline "]),
        ),
        case(
            "process-ironing-type-spaces",
            "process",
            "ironing_type",
            json!([" no ironing "]),
        ),
        case(
            "process-toolchange-ordering-spaces",
            "process",
            "toolchange_ordering",
            json!([" default "]),
        ),
        case(
            "machine-fan-direction-spaces",
            "machine",
            "fan_direction",
            json!([" undefine "]),
        ),
        case(
            "filament-support-base-pattern-legacy",
            "filament",
            "support_base_pattern",
            json!(["1,0"]),
        ),
        case(
            "filament-tree-support-wall-count-string",
            "filament",
            "tree_support_wall_count",
            json!("1"),
        ),
        case(
            "filament-tree-support-wall-count-array",
            "filament",
            "tree_support_wall_count",
            json!(["1", "0"]),
        ),
        case(
            "filament-tree-support-wall-count-joined",
            "filament",
            "tree_support_wall_count",
            json!(["1,0"]),
        ),
        case(
            "filament-initial-layer-print-height",
            "filament",
            "initial_layer_print_height",
            json!(["1"]),
        ),
        slice_case(
            "filament-support-interface-speed",
            "filament",
            "support_interface_speed",
            json!(["1,0"]),
        ),
        case(
            "process-compatible-printers-one-empty",
            "process",
            "compatible_printers",
            json!([""]),
        ),
        case(
            "process-different-settings-pair",
            "process",
            "different_settings_to_system",
            json!(["1", "0"]),
        ),
        case(
            "machine-different-settings-pair",
            "machine",
            "different_settings_to_system",
            json!(["1", "0"]),
        ),
        case(
            "process-inherits-cummulative-pair",
            "process",
            "inherits_cummulative",
            json!(["1", "0"]),
        ),
        case(
            "machine-bed-exclude-area-nil",
            "machine",
            "bed_exclude_area",
            json!(["nil"]),
        ),
        case(
            "machine-compatible-printers-condition-spaces",
            "machine",
            "compatible_printers_condition",
            json!([
                " printer_notes=~/.*PRINTER_MODEL_COREONE[^_a-zA-Z0-9].*/ and nozzle_diameter[0]==0.4 and printer_notes!~/.*HF_NOZZLE.*/ "
            ]),
        ),
    ]
}
