//! Source-cited rewrite parity cases, grouped without changing case bodies.

#[path = "slice_error_output_parent.rs"]
mod slice_error_output_parent;

#[path = "filament_printer_option_fixture.rs"]
mod filament_printer_option_fixture;

#[path = "first_layer_lift_travel_speed.rs"]
mod first_layer_lift_travel_speed;
#[path = "mixed_sublayer_raw_z.rs"]
mod mixed_sublayer_raw_z;
#[path = "physical_extruder_map_hole.rs"]
mod physical_extruder_map_hole;
#[path = "type1_change_filament_fan_markers.rs"]
mod type1_change_filament_fan_markers;
#[path = "type1_prepare_time.rs"]
mod type1_prepare_time;
#[path = "used_mask_by_object_imex.rs"]
mod used_mask_by_object_imex;

#[path = "scarf_fitted_ramp_split.rs"]
mod scarf_fitted_ramp_split;

#[path = "mixed_overhang_reference_flow.rs"]
mod mixed_overhang_reference_flow;
#[path = "overhang_reference_speed.rs"]
mod overhang_reference_speed;

#[path = "custom_gcode_line_endings.rs"]
mod custom_gcode_line_endings;
#[path = "second_layer_bed_temperature.rs"]
mod second_layer_bed_temperature;
#[path = "second_layer_nozzle_temperature.rs"]
mod second_layer_nozzle_temperature;
#[path = "sequential_first_layer_nozzle_temperature.rs"]
mod sequential_first_layer_nozzle_temperature;
#[path = "spiral_inset.rs"]
mod spiral_inset;

#[path = "mixed_filament_runtime.rs"]
mod mixed_filament_runtime;

#[path = "by_object_filament_header.rs"]
mod by_object_filament_header;

#[path = "by_object_filament_maps.rs"]
mod by_object_filament_maps;

#[path = "by_object_slice_used_filaments.rs"]
mod by_object_slice_used_filaments;

#[path = "by_object_prime_tower.rs"]
mod by_object_prime_tower;
#[path = "by_object_wipe_tower.rs"]
mod by_object_wipe_tower;

#[path = "by_object_copy_tool_order.rs"]
mod by_object_copy_tool_order;

#[path = "by_object_painted_extruders.rs"]
mod by_object_painted_extruders;

#[path = "by_object_mixed_extruders.rs"]
mod by_object_mixed_extruders;

#[path = "by_object_skirt_refusal.rs"]
mod by_object_skirt_refusal;

#[path = "by_object_first_layer_order.rs"]
mod by_object_first_layer_order;

#[path = "option_only_stl.rs"]
mod option_only_stl;

#[path = "coints_comma_regression.rs"]
mod coints_comma_regression;

#[path = "direct_coints_placeholder.rs"]
mod direct_coints_placeholder;

#[path = "front_edge_numeric_cursor.rs"]
mod front_edge_numeric_cursor;

#[path = "spiral_lift_printable_area.rs"]
mod spiral_lift_printable_area;

#[path = "instance_name_sanitize.rs"]
mod instance_name_sanitize;

#[path = "ironing_equivalent_span.rs"]
mod ironing_equivalent_span;

#[path = "ironing_overrides_and_clamp.rs"]
mod ironing_overrides_and_clamp;

#[path = "medial_endpoint_zero.rs"]
mod medial_endpoint_zero;

#[path = "auto_orientation.rs"]
mod auto_orientation;
#[path = "mk4_curl_lifecycle.rs"]
mod mk4_curl_lifecycle;
#[path = "project_face_property.rs"]
mod project_face_property;
#[path = "project_metadata_order.rs"]
mod project_metadata_order;
#[path = "three_mf_import.rs"]
mod three_mf_import;

#[path = "perimeter_printable_lower_slices.rs"]
mod perimeter_printable_lower_slices;

#[path = "arachne_top_expansion.rs"]
mod arachne_top_expansion;
#[path = "classic_top_expansion.rs"]
mod classic_top_expansion;
#[path = "top_wall_expansion.rs"]
mod top_wall_expansion;

#[path = "mesh_center_precision.rs"]
mod mesh_center_precision;

#[path = "negative_volume_seam_occlusion.rs"]
mod negative_volume_seam_occlusion;

#[path = "occlusion_volume_affine.rs"]
mod occlusion_volume_affine;

#[path = "overhang_angle30_arc_ij.rs"]
mod overhang_angle30_arc_ij;

#[path = "overall_chamber_placeholder.rs"]
mod overall_chamber_placeholder;

#[path = "placeholder_double_render.rs"]
mod placeholder_double_render;

#[path = "rear_seam_visibility.rs"]
mod rear_seam_visibility;

#[path = "retract_after_wipe.rs"]
mod retract_after_wipe;

#[path = "retraction_option_witnesses.rs"]
mod retraction_option_witnesses;

#[path = "type1_cross_head_precool_cap.rs"]
mod type1_cross_head_precool_cap;

#[path = "type1_cross_head_ramming_rate.rs"]
mod type1_cross_head_ramming_rate;

#[path = "type1_finish_result_merge.rs"]
mod type1_finish_result_merge;

#[path = "type1_incoming_category_purge_gap.rs"]
mod type1_incoming_category_purge_gap;

#[path = "type1_nozzle_depth_spacing.rs"]
mod type1_nozzle_depth_spacing;

#[path = "type1_outgoing_retraction.rs"]
mod type1_outgoing_retraction;

#[path = "type1_parked_retraction.rs"]
mod type1_parked_retraction;

#[path = "non_tower_retraction.rs"]
mod non_tower_retraction;

#[path = "type1_same_head_skip_points.rs"]
mod type1_same_head_skip_points;

#[path = "type1_skip_points_first_wipe_line.rs"]
mod type1_skip_points_first_wipe_line;

#[path = "type1_zero_area_flat_ironing.rs"]
mod type1_zero_area_flat_ironing;

#[path = "type1_zero_ramming_wipe_path.rs"]
mod type1_zero_ramming_wipe_path;

#[path = "type1_tower_retraction.rs"]
mod type1_tower_retraction;

#[path = "type1_tower_departure_wipe.rs"]
mod type1_tower_departure_wipe;

#[path = "type1_petg_switcher.rs"]
mod type1_petg_switcher;

#[path = "cli_switcher_flags.rs"]
mod cli_switcher_flags;
#[path = "cli_switcher_load_settings.rs"]
mod cli_switcher_load_settings;
#[path = "missing_project_keys.rs"]
mod missing_project_keys;
#[path = "saved_bed_columns.rs"]
mod saved_bed_columns;
#[path = "saved_process_defaults.rs"]
mod saved_process_defaults;

#[path = "xl_curl_segmentation.rs"]
mod xl_curl_segmentation;

#[path = "kobra_wipe_before_external.rs"]
mod kobra_wipe_before_external;

#[path = "zero_area_orientation.rs"]
mod zero_area_orientation;

#[path = "per_object_skirt_combine.rs"]
mod per_object_skirt_combine;

#[path = "project_scalar_string_arrays.rs"]
mod project_scalar_string_arrays;

#[path = "raw_intersection_capacity.rs"]
mod raw_intersection_capacity;

#[path = "moonraker_metadata.rs"]
mod moonraker_metadata;

#[path = "type1_writer_arc_mode.rs"]
mod type1_writer_arc_mode;

#[path = "adaptive_infill_field.rs"]
mod adaptive_infill_field;

#[path = "brim_leading_edge_only.rs"]
mod brim_leading_edge_only;

#[path = "scarf_complementary_ramp_trim.rs"]
mod scarf_complementary_ramp_trim;

#[path = "scarf_pre_external_wipe_tail.rs"]
mod scarf_pre_external_wipe_tail;

#[path = "scarf_overhang_percent_reference.rs"]
mod scarf_overhang_percent_reference;

#[path = "global_extruder_normalization.rs"]
mod global_extruder_normalization;
#[path = "height_range_extruder_above_count.rs"]
mod height_range_extruder_above_count;
#[path = "scarf_min_length_zero.rs"]
mod scarf_min_length_zero;

#[path = "curl_source_order.rs"]
mod curl_source_order;

#[path = "concentric_smoothing.rs"]
mod concentric_smoothing;
#[path = "crosshatch_smoothing.rs"]
mod crosshatch_smoothing;
#[path = "lightning_smoothing.rs"]
mod lightning_smoothing;
#[path = "sparse_infill_smoothing.rs"]
mod sparse_infill_smoothing;
#[path = "trapezoidal_smoothing.rs"]
mod trapezoidal_smoothing;

#[path = "firmware_retraction_feedrate.rs"]
mod firmware_retraction_feedrate;

#[path = "by_object_ooze_cooldown.rs"]
mod by_object_ooze_cooldown;

#[path = "inch_mode_limits_and_arcs.rs"]
mod inch_mode_limits_and_arcs;

#[path = "by_object_restart_temperature.rs"]
mod by_object_restart_temperature;

#[path = "writer_extruder_machine_limits.rs"]
mod writer_extruder_machine_limits;

#[path = "processor_slot_machine_limits.rs"]
mod processor_slot_machine_limits;

#[path = "auto_lift_plate_local_shifts.rs"]
pub(crate) mod auto_lift_plate_local_shifts;

#[path = "bbs_3mf_plate_index.rs"]
mod bbs_3mf_plate_index;

#[path = "bbs_3mf_filament_sequence.rs"]
mod bbs_3mf_filament_sequence;

#[path = "negative_extruder_selector.rs"]
mod negative_extruder_selector;

#[path = "cooling_feedrate_atoi.rs"]
mod cooling_feedrate_atoi;

#[path = "layer_height_f32_subtraction.rs"]
mod layer_height_f32_subtraction;

#[path = "cli_no_suitable_objects_summary.rs"]
mod cli_no_suitable_objects_summary;
#[path = "processor_nonfinite_motion.rs"]
mod processor_nonfinite_motion;

#[path = "brim_filament_override.rs"]
mod brim_filament_override;
#[path = "placeholder_brace_literals.rs"]
mod placeholder_brace_literals;
#[path = "tool_change_override_wiping.rs"]
mod tool_change_override_wiping;

#[path = "placeholder_string_escapes.rs"]
mod placeholder_string_escapes;

#[path = "placeholder_regex_replace_boost.rs"]
mod placeholder_regex_replace_boost;

#[path = "placeholder_regex_replace_formatter.rs"]
mod placeholder_regex_replace_formatter;

#[path = "placeholder_regex_match_semantics.rs"]
mod placeholder_regex_match_semantics;

#[path = "placeholder_regex_replace_errors.rs"]
mod placeholder_regex_replace_errors;

#[path = "placeholder_regex_engine_differences.rs"]
mod placeholder_regex_engine_differences;

#[path = "tree_support_raft_plate_origin.rs"]
mod tree_support_raft_plate_origin;

#[path = "scarf_mixed_sublayer_flow.rs"]
mod scarf_mixed_sublayer_flow;

#[path = "mixed_sublayer_end_labels.rs"]
mod mixed_sublayer_end_labels;

#[path = "precise_seam_clockwise_loops.rs"]
mod precise_seam_clockwise_loops;

#[path = "brim_empty_area_first_layer_hull.rs"]
mod brim_empty_area_first_layer_hull;

#[path = "multiline_expansion_float_narrowing.rs"]
mod multiline_expansion_float_narrowing;

#[path = "mixed_gradient_collapsed_layer.rs"]
mod mixed_gradient_collapsed_layer;

#[path = "scarf_interpolation_lerp.rs"]
mod scarf_interpolation_lerp;

#[path = "mixed_sublayer_by_object_toolchange.rs"]
mod mixed_sublayer_by_object_toolchange;

#[path = "config_presets_255/mod.rs"]
mod config_presets_255;
#[path = "gcode_emission_255.rs"]
mod gcode_emission_255;
#[path = "gcode_travel_255.rs"]
mod gcode_travel_255;
#[path = "preset_editor_probe/mod.rs"]
mod preset_editor_probe;

#[path = "solid_infill_flow_spacing.rs"]
mod solid_infill_flow_spacing;

#[path = "preset_merge_255/mod.rs"]
mod preset_merge_255;

#[path = "create_presets_probe/mod.rs"]
mod create_presets_probe;
