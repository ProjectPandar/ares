mod cli_spellings;
mod metadata;
mod table;

pub(super) use cli_spellings::CLI_SPELLING_OVERRIDES;
pub(crate) use metadata::METADATA;
pub(super) use table::OPTION_DEFINITIONS;

/// `ConfigOptionDef::ratio_over` assignments in `PrintConfig.cpp`.
pub(super) fn ratio_over_for(key: &str) -> &'static str {
    match key {
        "bridge_line_width" => "nozzle_diameter",
        "min_width_top_surface" => "inner_wall_line_width",
        "overhang_reverse_threshold" => "line_width",
        "overhang_1_4_speed" | "overhang_2_4_speed" | "overhang_3_4_speed"
        | "overhang_4_4_speed" => "outer_wall_speed",
        "internal_bridge_speed" => "bridge_speed",
        "initial_layer_travel_acceleration" => "travel_acceleration",
        "bridge_acceleration" => "outer_wall_acceleration",
        "outer_wall_line_width"
        | "line_width"
        | "initial_layer_line_width"
        | "skin_infill_line_width"
        | "skeleton_infill_line_width"
        | "sparse_infill_line_width"
        | "inner_wall_line_width"
        | "internal_solid_infill_line_width"
        | "spiral_mode_max_xy_smoothing"
        | "support_line_width"
        | "top_surface_line_width" => "nozzle_diameter",
        "filament_shrink" => "",
        "filament_shrinkage_compensation_z" => "",
        "small_perimeter_speed" => "outer_wall_speed",
        "small_support_perimeter_speed" => "support_speed",
        "sparse_infill_acceleration" | "internal_solid_infill_acceleration" => {
            "default_acceleration"
        }
        "initial_layer_travel_jerk" => "travel_jerk",
        "initial_layer_travel_speed" => "travel_speed",
        "infill_anchor" => "sparse_infill_line_width",
        "infill_anchor_max" => "sparse_infill_line_width",
        "infill_wall_overlap" | "top_bottom_infill_wall_overlap" => "inner_wall_line_width",
        "ironing_flow" | "seam_slope_start_height" | "support_ironing_flow" => "layer_height",
        "wipe_inward_distance" => "outer_wall_line_width",
        "wipe_speed" => "travel_speed",
        _ => "",
    }
}
