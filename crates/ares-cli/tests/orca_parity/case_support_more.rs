#[path = "config_rules/main.rs"]
mod config_rules;

#[path = "arachne_disconnected_loop.rs"]
mod arachne_disconnected_loop;
#[path = "arachne_ioi_proximity.rs"]
mod arachne_ioi_proximity;
#[path = "arachne_outline_collinear_cleanup.rs"]
mod arachne_outline_collinear_cleanup;
#[path = "arrange_hull_empty_routes.rs"]
mod arrange_hull_empty_routes;
#[path = "by_object_nozzle_grouping.rs"]
mod by_object_nozzle_grouping;
#[path = "cyclic_toolchange_ordering.rs"]
mod cyclic_toolchange_ordering;
#[path = "empty_int_vector_operands.rs"]
mod empty_int_vector_operands;
#[path = "empty_int_vector_variant_fill.rs"]
mod empty_int_vector_variant_fill;
#[path = "empty_points_enum_vector_operands.rs"]
mod empty_points_enum_vector_operands;
#[path = "empty_temperature_vector_defaults.rs"]
mod empty_temperature_vector_defaults;
#[path = "fan_mover_custom_fan_state.rs"]
mod fan_mover_custom_fan_state;
#[path = "fan_mover_lead_time_endpoint.rs"]
mod fan_mover_lead_time_endpoint;
#[path = "fan_mover_split_flush_remainder.rs"]
mod fan_mover_split_flush_remainder;
#[path = "fast_purge_temperature.rs"]
mod fast_purge_temperature;

#[path = "filament_gap_fill_wall.rs"]
mod filament_gap_fill_wall;
#[path = "filament_group_support_bowden_count.rs"]
mod filament_group_support_bowden_count;
#[path = "filament_group_switcher_capacity.rs"]
mod filament_group_switcher_capacity;
#[path = "filament_map_signed_slots.rs"]
mod filament_map_signed_slots;
#[path = "filament_map_value_compat.rs"]
mod filament_map_value_compat;
#[path = "filament_variant_retraction.rs"]
mod filament_variant_retraction;
#[path = "fill_support_255.rs"]
mod fill_support_255;
#[path = "fix_model.rs"]
mod fix_model;
#[path = "fix_model_info.rs"]
mod fix_model_info;
#[path = "fix_model_meshes.rs"]
mod fix_model_meshes;
#[path = "layer_ranges.rs"]
mod layer_ranges;
#[path = "other_layers_print_sequence.rs"]
mod other_layers_print_sequence;
#[path = "outer_brim_width_quantization.rs"]
mod outer_brim_width_quantization;
#[path = "precise_z_joined_tower.rs"]
mod precise_z_joined_tower;
#[path = "sequential_fan_mover.rs"]
mod sequential_fan_mover;
#[path = "split_assembly.rs"]
mod split_assembly;
#[path = "split_painting.rs"]
mod split_painting;
#[path = "../../../../crates/ares-core/tests/split_painting_support.rs"]
pub(crate) mod split_support;
#[path = "support_only_bowden_filament.rs"]
mod support_only_bowden_filament;
#[path = "timelapse_photo_head_count.rs"]
mod timelapse_photo_head_count;
#[path = "timelapse_picker_remainder.rs"]
mod timelapse_picker_remainder;
#[path = "timelapse_tower_keepout.rs"]
mod timelapse_tower_keepout;
#[path = "timelapse_type2_tower_keepout.rs"]
mod timelapse_type2_tower_keepout;
#[path = "toolpaths_obj.rs"]
mod toolpaths_obj;
#[path = "type1_change_travel_start.rs"]
mod type1_change_travel_start;
#[path = "type1_empty_change_travel.rs"]
mod type1_empty_change_travel;
#[path = "type1_fast_purge_multiplier.rs"]
mod type1_fast_purge_multiplier;
#[path = "type2_no_ramming_unretract.rs"]
mod type2_no_ramming_unretract;
#[path = "type2_single_tool_priming_wipe.rs"]
mod type2_single_tool_priming_wipe;
#[path = "type2_tower_approach_feedrate.rs"]
mod type2_tower_approach_feedrate;
#[path = "type2_tower_entry_z.rs"]
mod type2_tower_entry_z;
#[path = "unclear_travel_lift_cancellation.rs"]
mod unclear_travel_lift_cancellation;

#[path = "fan_mover_tower_wrap.rs"]
mod fan_mover_tower_wrap;

#[path = "avoid_crossing_top_surface_union.rs"]
mod avoid_crossing_top_surface_union;

#[path = "avoid_crossing_perimeter_spacing.rs"]
mod avoid_crossing_perimeter_spacing;

#[path = "cli_definition_ranges.rs"]
mod cli_definition_ranges;
#[path = "cli_loaded_filaments_extra.rs"]
mod cli_loaded_filaments_extra;
#[path = "cli_nozzle_manual_logs.rs"]
mod cli_nozzle_manual_logs;
#[path = "cli_open_causes.rs"]
mod cli_open_causes;
#[path = "cli_random_differences.rs"]
mod cli_random_differences;
#[path = "cli_second_differences.rs"]
mod cli_second_differences;
#[path = "cli_sequential_clearance_order.rs"]
mod cli_sequential_clearance_order;
#[path = "cli_slicing_error_warnings.rs"]
mod cli_slicing_error_warnings;
#[path = "mixed_open_colour.rs"]
mod mixed_open_colour;
#[path = "published_cli.rs"]
mod published_cli;
#[path = "published_load.rs"]
mod published_load;
#[path = "published_materials.rs"]
mod published_materials;
#[path = "published_materials_rest.rs"]
mod published_materials_rest;
#[path = "published_metadata_xml.rs"]
mod published_metadata_xml;
#[path = "published_overlay.rs"]
mod published_overlay;
#[path = "published_overlay_fixture.rs"]
mod published_overlay_fixture;
#[path = "published_overlay_support.rs"]
mod published_overlay_support;
#[path = "published_visibility.rs"]
mod published_visibility;
#[path = "published_visibility_more.rs"]
mod published_visibility_more;
#[path = "published_window.rs"]
mod published_window;
#[path = "published_writer.rs"]
mod published_writer;
#[path = "published_writer_open.rs"]
mod published_writer_open;
#[path = "timelapse_picker_hole_edge.rs"]
mod timelapse_picker_hole_edge;

#[path = "layer_ranges_slice.rs"]
mod layer_ranges_slice;

#[path = "layer_ranges_keys.rs"]
mod layer_ranges_keys;

#[path = "quadric_edge_collapse.rs"]
mod quadric_edge_collapse;

#[path = "../../../../crates/ares-core/tests/simplify_painting_support.rs"]
pub(crate) mod simplify_painting_support;

#[path = "simplify_paint.rs"]
mod simplify_paint;
