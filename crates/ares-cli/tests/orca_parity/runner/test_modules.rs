#[cfg(test)]
#[path = "active_tower_relocation.rs"]
mod active_tower_relocation;
#[cfg(test)]
#[path = "adaptive_pa_activation_edits_hold_arachne_parity.rs"]
mod adaptive_pa_activation_edits_hold_arachne_parity;
#[cfg(test)]
#[path = "adaptive_pa_off_cannot_hide_arachne_mismatch.rs"]
mod adaptive_pa_off_cannot_hide_arachne_mismatch;
#[cfg(test)]
#[path = "application_tests.rs"]
mod application_tests;
#[cfg(test)]
#[path = "arachne_counterbore.rs"]
mod arachne_counterbore;
#[cfg(test)]
#[path = "arachne_counterbore_none.rs"]
mod arachne_counterbore_none;
#[cfg(test)]
#[path = "arachne_open_wall_order.rs"]
mod arachne_open_wall_order;
#[cfg(test)]
#[path = "arachne_wall_candidate_sort.rs"]
mod arachne_wall_candidate_sort;
#[cfg(test)]
#[path = "automatic_inner_brim_ears.rs"]
mod automatic_inner_brim_ears;
#[cfg(test)]
#[path = "avoid_crossing_routes_around_top_surfaces.rs"]
mod avoid_crossing_routes_around_top_surfaces;
#[cfg(test)]
#[path = "brim_to_object_travel.rs"]
mod brim_to_object_travel;
#[path = "by_object_layer_count.rs"]
mod by_object_layer_count;
#[path = "by_object_object_bottom.rs"]
mod by_object_object_bottom;
#[cfg(test)]
#[path = "cache_contract_tests.rs"]
mod cache_contract_tests;
mod calibration_cornering;
#[cfg(test)]
#[path = "calibration_flow_rate.rs"]
mod calibration_flow_rate;
#[cfg(test)]
#[path = "calibration_flow_rate_saved.rs"]
mod calibration_flow_rate_saved;
#[path = "calibration_flowrate_special_order.rs"]
mod calibration_flowrate_special_order;
mod calibration_input_shaping;
#[cfg(test)]
#[path = "calibration_max_flow.rs"]
mod calibration_max_flow;
#[cfg(test)]
#[path = "calibration_pa_cases.rs"]
mod calibration_pa_cases;
#[path = "calibration_pa_helpers.rs"]
mod calibration_pa_helpers;
#[path = "calibration_pa_methods.rs"]
mod calibration_pa_methods;
#[cfg(test)]
#[path = "calibration_pa_pattern_custom_gcode.rs"]
mod calibration_pa_pattern_custom_gcode;
#[path = "calibration_pa_runners.rs"]
mod calibration_pa_runners;
#[cfg(test)]
#[path = "calibration_pressure_advance.rs"]
mod calibration_pressure_advance;
#[cfg(test)]
#[path = "calibration_retraction.rs"]
mod calibration_retraction;
mod calibration_vfa;
mod calibration_vfa_saved;

#[path = "calibration_temperature.rs"]
mod calibration_temperature;
#[cfg(test)]
#[path = "calibration_temperature_belt.rs"]
mod calibration_temperature_belt;
#[cfg(test)]
#[path = "calibration_temperature_prepare.rs"]
mod calibration_temperature_prepare;
#[cfg(test)]
#[path = "classic_layer_id.rs"]
mod classic_layer_id;
#[cfg(test)]
#[path = "clipped_loop_motion.rs"]
mod clipped_loop_motion;
#[cfg(test)]
#[path = "combined_brim_bed_exclusion.rs"]
mod combined_brim_bed_exclusion;
#[cfg(test)]
#[path = "compatible_regions.rs"]
mod compatible_regions;
#[cfg(test)]
#[path = "concentric_bottom_order.rs"]
mod concentric_bottom_order;
#[path = "concentric_ironing_order.rs"]
mod concentric_ironing_order;
#[cfg(test)]
#[path = "concentric_sparse_forced_order.rs"]
mod concentric_sparse_forced_order;
#[cfg(test)]
#[path = "concentric_sparse_gap_zero.rs"]
mod concentric_sparse_gap_zero;
#[cfg(test)]
#[path = "concentric_top_forced_order.rs"]
mod concentric_top_forced_order;
#[path = "concentric_top_order.rs"]
mod concentric_top_order;
#[path = "config_chain8.rs"]
mod config_chain8;
#[cfg(test)]
#[path = "content_cache_tests.rs"]
mod content_cache_tests;
#[cfg(test)]
#[path = "content_types_optional.rs"]
mod content_types_optional;
#[cfg(test)]
#[path = "costrings.rs"]
mod costrings;
#[cfg(test)]
#[path = "counterbore_filled.rs"]
mod counterbore_filled;
#[cfg(test)]
#[path = "counterbore_n_split.rs"]
mod counterbore_n_split;
#[cfg(test)]
#[path = "counterbore_partiallybridge.rs"]
mod counterbore_partiallybridge;
#[cfg(test)]
#[path = "cross_entry_brim_contact.rs"]
mod cross_entry_brim_contact;
#[path = "direct_stl_bed_placement.rs"]
mod direct_stl_bed_placement;
#[cfg(test)]
#[path = "direct_stl_override_bookkeeping.rs"]
mod direct_stl_override_bookkeeping;
#[cfg(test)]
#[path = "disabled_neighbor_brim_mask.rs"]
mod disabled_neighbor_brim_mask;
#[cfg(test)]
#[path = "embedded_script_whole_file.rs"]
mod embedded_script_whole_file;
#[cfg(test)]
#[path = "empty_tools.rs"]
mod empty_tools;
#[cfg(test)]
#[path = "empty_zip_member.rs"]
mod empty_zip_member;
#[path = "export_stl_lost_models.rs"]
mod export_stl_lost_models;
#[cfg(test)]
#[path = "extra_solid_infills_pattern.rs"]
mod extra_solid_infills_pattern;
#[cfg(test)]
#[path = "filament_map_ramming.rs"]
mod filament_map_ramming;
#[cfg(test)]
#[path = "filament_map_tests.rs"]
mod filament_map_tests;
#[cfg(test)]
#[path = "filament_self_index.rs"]
mod filament_self_index;
#[path = "first_3mf_bbl_identity.rs"]
mod first_3mf_bbl_identity;
#[cfg(test)]
#[path = "first_3mf_missing_keys.rs"]
mod first_3mf_missing_keys;
#[path = "first_3mf_missing_option_keys.rs"]
mod first_3mf_missing_option_keys;
#[cfg(test)]
#[path = "first_3mf_open_errors.rs"]
mod first_3mf_open_errors;
#[cfg(test)]
#[path = "first_3mf_recenter_cli.rs"]
mod first_3mf_recenter_cli;
#[cfg(test)]
#[path = "first_non_support_hotend.rs"]
mod first_non_support_hotend;
#[cfg(test)]
#[path = "flush_matrix_cli_reconstruction.rs"]
mod flush_matrix_cli_reconstruction;
#[cfg(test)]
#[path = "generated_printer_ids.rs"]
mod generated_printer_ids;
#[cfg(test)]
#[path = "hub_ams_sync.rs"]
mod hub_ams_sync;
#[cfg(test)]
#[path = "infill_first_ironing.rs"]
mod infill_first_ironing;
#[cfg(test)]
#[path = "initialization_tests.rs"]
mod initialization_tests;
#[cfg(test)]
#[path = "initialized_loop_chain.rs"]
mod initialized_loop_chain;
#[cfg(test)]
#[path = "initialized_overhang_intersections.rs"]
mod initialized_overhang_intersections;
#[cfg(test)]
#[path = "j1_used_extruder_mask_follows_emitted_tools.rs"]
mod j1_used_extruder_mask_follows_emitted_tools;
#[cfg(test)]
#[path = "lateral_bridge_anchoring.rs"]
mod lateral_bridge_anchoring;
#[cfg(test)]
#[path = "layer_change_current_filament.rs"]
mod layer_change_current_filament;
#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod lifecycle_tests;
#[cfg(test)]
#[path = "machine_end_current_filament.rs"]
mod machine_end_current_filament;
#[cfg(all(test, target_os = "linux"))]
#[path = "manual_filament_admission.rs"]
mod manual_filament_admission;
#[path = "mixed_filament_cli_gates.rs"]
mod mixed_filament_cli_gates;
#[path = "mixed_filament_cli_routes.rs"]
mod mixed_filament_cli_routes;
#[path = "mixed_first_3mf_cli.rs"]
mod mixed_first_3mf_cli;
#[cfg(test)]
#[path = "multi_3mf_first_plain_settings.rs"]
mod multi_3mf_first_plain_settings;
#[cfg(test)]
#[path = "multi_3mf_plate_data.rs"]
mod multi_3mf_plate_data;
#[cfg(test)]
#[path = "multi_object_skirt.rs"]
mod multi_object_skirt;
#[cfg(test)]
#[path = "native_affinity_tests.rs"]
mod native_affinity_tests;
#[cfg(test)]
#[path = "native_availability_tests.rs"]
mod native_availability_tests;
#[cfg(test)]
#[path = "nearest_seam_gaussian.rs"]
mod nearest_seam_gaussian;
#[cfg(test)]
#[path = "normal_support_plate_tilt.rs"]
mod normal_support_plate_tilt;
#[cfg(test)]
#[path = "nozzle_volume_templates.rs"]
mod nozzle_volume_templates;
#[path = "numeric_vector_edges.rs"]
mod numeric_vector_edges;
#[cfg(test)]
#[path = "object_layer_height_ranges.rs"]
mod object_layer_height_ranges;
#[cfg(test)]
#[path = "object_range_regions.rs"]
mod object_range_regions;
#[cfg(test)]
#[path = "overhang_reverse.rs"]
mod overhang_reverse;
#[cfg(test)]
#[path = "painted_brim_rotated_instance.rs"]
mod painted_brim_rotated_instance;
#[cfg(test)]
#[path = "painted_brim_small_positive_width.rs"]
mod painted_brim_small_positive_width;
#[cfg(test)]
#[path = "path_tests.rs"]
mod path_tests;
#[cfg(test)]
#[path = "planar_auto_brim_support.rs"]
mod planar_auto_brim_support;
#[cfg(test)]
#[path = "planar_brim_contact_retention.rs"]
mod planar_brim_contact_retention;
#[cfg(test)]
#[path = "planar_brim_raft.rs"]
mod planar_brim_raft;
#[cfg(test)]
#[path = "plane_path_forced_order.rs"]
mod plane_path_forced_order;
#[cfg(test)]
#[path = "plate_brim_object_island_contact.rs"]
mod plate_brim_object_island_contact;
#[cfg(test)]
#[path = "plate_custom_gcode_emission.rs"]
mod plate_custom_gcode_emission;
#[cfg(test)]
#[cfg(target_os = "linux")]
#[path = "precise_seam_warnings.rs"]
mod precise_seam_warnings;
#[path = "preset_malformed.rs"]
mod preset_malformed;
#[path = "print_sequence_by_object.rs"]
mod print_sequence_by_object;
#[cfg(test)]
#[path = "processor_migration.rs"]
mod processor_migration;
#[cfg(test)]
#[path = "profile_entry_3mf.rs"]
mod profile_entry_3mf;
#[cfg(test)]
#[path = "profile_inherits_group.rs"]
mod profile_inherits_group;
#[cfg(test)]
#[path = "profile_legacy_overlay.rs"]
mod profile_legacy_overlay;
#[cfg(test)]
#[path = "profile_overlay_default_gcodes.rs"]
mod profile_overlay_default_gcodes;
#[cfg(test)]
#[path = "project_export_metadata.rs"]
mod project_export_metadata;
#[path = "project_text_escapes.rs"]
mod project_text_escapes;
#[cfg(test)]
#[path = "scarf_default_threshold.rs"]
mod scarf_default_threshold;
#[cfg(test)]
#[path = "seam_layer_height.rs"]
mod seam_layer_height;
#[cfg(test)]
#[path = "seam_object_bias.rs"]
mod seam_object_bias;
#[cfg(test)]
#[path = "seam_visibility_eigen_distance.rs"]
mod seam_visibility_eigen_distance;
#[cfg(test)]
#[path = "seam_visibility_search_radius.rs"]
mod seam_visibility_search_radius;
#[cfg(test)]
#[path = "second_input_open_errors.rs"]
mod second_input_open_errors;
#[cfg(test)]
#[path = "second_input_order.rs"]
mod second_input_order;
#[cfg(test)]
#[path = "separated_infills.rs"]
mod separated_infills;
#[cfg(all(test, target_os = "linux"))]
#[path = "several_inputs.rs"]
mod several_inputs;
#[cfg(test)]
#[path = "short_curled_entity.rs"]
mod short_curled_entity;
#[path = "simple_rotation_list.rs"]
mod simple_rotation_list;
#[cfg(test)]
#[path = "skirt_start_angle.rs"]
mod skirt_start_angle;
#[cfg(test)]
#[path = "small_loop_speed.rs"]
mod small_loop_speed;
#[cfg(test)]
#[path = "snapmaker_u1.rs"]
mod snapmaker_u1;
#[cfg(test)]
#[path = "stage_tests.rs"]
mod stage_tests;
#[cfg(test)]
#[path = "start_temperature_extruders.rs"]
mod start_temperature_extruders;
#[cfg(test)]
#[path = "stl_model_label.rs"]
mod stl_model_label;
#[cfg(test)]
#[path = "stl_variant_whole_file.rs"]
mod stl_variant_whole_file;
#[cfg(test)]
#[path = "strict_reference_tests.rs"]
mod strict_reference_tests;
#[cfg(test)]
#[path = "support_annotations.rs"]
mod support_annotations;
#[cfg(test)]
#[path = "support_continuity.rs"]
mod support_continuity;
#[cfg(test)]
#[path = "support_modifier.rs"]
mod support_modifier;
#[cfg(test)]
#[path = "support_small_perimeter_speed.rs"]
mod support_small_perimeter_speed;
#[cfg(test)]
#[path = "surface_centering.rs"]
mod surface_centering;
#[cfg(test)]
#[path = "template_rng.rs"]
mod template_rng;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
#[path = "text_escape_export.rs"]
mod text_escape_export;
