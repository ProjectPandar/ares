//! Shared construction, outcome, inventory and smoke-option helpers for the parity suite.

use crate::{BTreeMap, Runner, Value};
use case_helpers::ParityOutcome;
#[path = "adaptive_cubic_bodies.rs"]
mod adaptive_cubic_bodies;
#[path = "arachne_top_wall_split.rs"]
mod arachne_top_wall_split;
#[path = "case_helpers.rs"]
pub(crate) mod case_helpers;
#[cfg(target_os = "linux")]
#[path = "fifo_case.rs"]
pub(crate) mod fifo_case;
#[path = "outcomes.rs"]
pub(crate) mod outcomes;
#[path = "smoke_overrides.rs"]
pub(crate) mod smoke_overrides;
#[path = "vendor_inventory.rs"]
pub(crate) mod vendor_inventory;

#[cfg(target_os = "linux")]
#[path = "cli_bbl_old_wrapping.rs"]
mod cli_bbl_old_wrapping;
#[path = "cli_compatible_expression_group.rs"]
pub(crate) mod cli_compatible_expression_group;
#[cfg(target_os = "linux")]
#[path = "cli_filament_map_inventory.rs"]
mod cli_filament_map_inventory;
#[cfg(target_os = "linux")]
#[path = "cli_filament_map_mode.rs"]
mod cli_filament_map_mode;
#[cfg(target_os = "linux")]
#[path = "cli_layered_tower_clearance.rs"]
mod cli_layered_tower_clearance;
#[cfg(target_os = "linux")]
#[path = "cli_non_bbl_multi_extruder_trivial_map.rs"]
mod cli_non_bbl_multi_extruder_trivial_map;
#[path = "cli_normative_check.rs"]
mod cli_normative_check;
#[cfg(target_os = "linux")]
#[path = "cli_nozzle_override_cases.rs"]
mod cli_nozzle_override_cases;
#[cfg(target_os = "linux")]
#[path = "cli_nozzle_reader_clearance.rs"]
mod cli_nozzle_reader_clearance;
#[cfg(unix)]
#[path = "cli_nozzle_volume_type.rs"]
mod cli_nozzle_volume_type;
#[path = "cli_outputdir_parent.rs"]
mod cli_outputdir_parent;
#[path = "cli_project_plate_action_flags.rs"]
mod cli_project_plate_action_flags;
#[path = "cli_retained_preset_thumbnails.rs"]
mod cli_retained_preset_thumbnails;
#[cfg(unix)]
#[path = "cli_short_filament_vectors.rs"]
mod cli_short_filament_vectors;
#[cfg(target_os = "linux")]
#[path = "cli_single_extruder_nozzle_grouping.rs"]
mod cli_single_extruder_nozzle_grouping;
#[cfg(target_os = "linux")]
#[path = "cli_skip_modified_gcodes.rs"]
mod cli_skip_modified_gcodes;
#[path = "cli_slice_large_project_mesh.rs"]
mod cli_slice_large_project_mesh;
#[path = "cli_slice_plates.rs"]
mod cli_slice_plates;
#[cfg(target_os = "linux")]
#[path = "cli_substitution_routes.rs"]
mod cli_substitution_routes;
#[path = "cli_uptodate_printable_size.rs"]
mod cli_uptodate_printable_size;
#[path = "cli_uptodate_refresh.rs"]
mod cli_uptodate_refresh;
#[path = "export_3mf.rs"]
mod export_3mf;
#[path = "export_3mf_independent_presets.rs"]
mod export_3mf_independent_presets;
#[path = "export_3mf_model_settings.rs"]
mod export_3mf_model_settings;
#[path = "export_3mf_saved_presets.rs"]
mod export_3mf_saved_presets;
#[path = "export_3mf_sliced.rs"]
mod export_3mf_sliced;
#[cfg(target_os = "linux")]
#[path = "export_3mf_stl.rs"]
mod export_3mf_stl;
#[path = "export_stl.rs"]
mod export_stl;
#[path = "export_stls_multi_input.rs"]
mod export_stls_multi_input;
#[path = "grid_bridge_anchor_direction.rs"]
mod grid_bridge_anchor_direction;
#[cfg(unix)]
#[path = "h2c_stock_nozzles.rs"]
mod h2c_stock_nozzles;
#[cfg(unix)]
#[path = "h2c_tower_return.rs"]
mod h2c_tower_return;
#[path = "part_source_metadata.rs"]
mod part_source_metadata;
#[path = "physical_layer_nominal_z.rs"]
mod physical_layer_nominal_z;
#[path = "plate_filament_map_mode.rs"]
mod plate_filament_map_mode;
#[path = "plate_imex_mode_migration.rs"]
mod plate_imex_mode_migration;
#[path = "plate_scene_metadata.rs"]
mod plate_scene_metadata;
#[path = "plate_spiral_mode.rs"]
mod plate_spiral_mode;
#[path = "sparse_anchor_object_layer.rs"]
mod sparse_anchor_object_layer;
#[path = "trapezoidal_grid_raft.rs"]
mod trapezoidal_grid_raft;

#[path = "cubic_single_polyline_anchors.rs"]
mod cubic_single_polyline_anchors;
#[path = "support_cubic_bodies.rs"]
mod support_cubic_bodies;

#[path = "sparse_pattern_solid_anchor.rs"]
mod sparse_pattern_solid_anchor;
#[path = "turning_bridge_boundary_sampling.rs"]
mod turning_bridge_boundary_sampling;

#[path = "export_3mf_sliced_rejection.rs"]
mod export_3mf_sliced_rejection;
#[path = "startup_fan_initial_tool.rs"]
mod startup_fan_initial_tool;

#[path = "cli_assemble.rs"]
mod cli_assemble;
#[path = "seam_paint.rs"]
mod seam_paint;
#[path = "seam_paint_aligned_back.rs"]
mod seam_paint_aligned_back;
#[path = "seam_paint_extended_palette.rs"]
mod seam_paint_extended_palette;
#[path = "seam_paint_nearest_rear.rs"]
mod seam_paint_nearest_rear;
#[path = "seam_paint_random.rs"]
mod seam_paint_random;
#[path = "seam_paint_spiral.rs"]
mod seam_paint_spiral;
#[path = "seam_paint_split.rs"]
mod seam_paint_split;
#[path = "seam_paint_volumes.rs"]
mod seam_paint_volumes;

#[path = "precise_seam_strong.rs"]
mod precise_seam_strong;
#[path = "precise_seam_weak.rs"]
mod precise_seam_weak;

#[path = "absolute_e_reset_comment.rs"]
mod absolute_e_reset_comment;
#[path = "cli_bed_filament.rs"]
mod cli_bed_filament;
#[path = "cli_convert_unit.rs"]
mod cli_convert_unit;
#[path = "cli_debug_logfile.rs"]
mod cli_debug_logfile;
#[path = "cli_different_settings.rs"]
mod cli_different_settings;
#[path = "cli_empty_layer_warning.rs"]
mod cli_empty_layer_warning;
#[path = "cli_enable_timelapse.rs"]
mod cli_enable_timelapse;
#[path = "cli_export_datadir.rs"]
mod cli_export_datadir;
#[path = "cli_export_settings_stl.rs"]
mod cli_export_settings_stl;
#[cfg(target_os = "linux")]
#[path = "cli_export_settings_stl_routes.rs"]
mod cli_export_settings_stl_routes;
#[cfg(target_os = "linux")]
#[path = "cli_export_settings_stl_routes_print_options.rs"]
mod cli_export_settings_stl_routes_print_options;
#[path = "cli_export_system_presets.rs"]
mod cli_export_system_presets;
#[path = "cli_export_user_presets.rs"]
mod cli_export_user_presets;
#[path = "cli_info.rs"]
mod cli_info;
#[path = "cli_inspect_mesh.rs"]
mod cli_inspect_mesh;
#[path = "cli_inspect_paint.rs"]
mod cli_inspect_paint;
#[path = "cli_load_custom_gcodes.rs"]
mod cli_load_custom_gcodes;
#[path = "cli_load_defaultfila.rs"]
mod cli_load_defaultfila;
#[cfg(target_os = "linux")]
#[path = "cli_loose_printer_switch.rs"]
mod cli_loose_printer_switch;
#[path = "cli_mtcpp.rs"]
mod cli_mtcpp;
#[path = "cli_no_check.rs"]
mod cli_no_check;
#[path = "cli_preset_parents.rs"]
mod cli_preset_parents;
#[path = "small_area_flow.rs"]
mod small_area_flow;
#[cfg(target_os = "linux")]
pub(super) use self::{
    cli_no_check::{inventory as cli_inventory, run as cli_run},
    export_3mf_sliced::invoke as invoke_cli,
};
#[path = "cli_new_options.rs"]
mod cli_new_options;
#[path = "cli_no_check_support_warning.rs"]
mod cli_no_check_support_warning;
#[path = "cli_non_bbl_3mf.rs"]
mod cli_non_bbl_3mf;
#[path = "cli_ordered_slicing_warnings.rs"]
mod cli_ordered_slicing_warnings;
#[path = "cli_orient_3mf_slice.rs"]
mod cli_orient_3mf_slice;
#[path = "cli_path_conflict.rs"]
mod cli_path_conflict;
#[cfg(target_os = "linux")]
#[path = "cli_repair_sliced.rs"]
mod cli_repair_sliced;
#[path = "cli_saved_load_settings_remap.rs"]
mod cli_saved_load_settings_remap;
#[path = "cli_saved_project_family.rs"]
mod cli_saved_project_family;
#[path = "cli_saved_slice_zero_flags.rs"]
mod cli_saved_slice_zero_flags;
#[path = "cli_sparse_filament_slots.rs"]
mod cli_sparse_filament_slots;
#[path = "cli_strict.rs"]
mod cli_strict;
#[path = "concentric_thick_polyline_rotation.rs"]
mod concentric_thick_polyline_rotation;
#[path = "direct_stl_auto_arrange.rs"]
mod direct_stl_auto_arrange;
#[path = "direct_stl_plate_action.rs"]
mod direct_stl_plate_action;
#[path = "direct_stl_print_validation.rs"]
mod direct_stl_print_validation;
#[path = "direct_stl_slice.rs"]
mod direct_stl_slice;
#[path = "export_statistics.rs"]
mod export_statistics;
#[path = "nonfinite_feedrate.rs"]
mod nonfinite_feedrate;
#[path = "option_only_stl_exit_codes.rs"]
mod option_only_stl_exit_codes;
#[path = "preset_scalar_string_vectors.rs"]
mod preset_scalar_string_vectors;
#[path = "preset_vector_scalar_export.rs"]
mod preset_vector_scalar_export;
#[path = "third_party_amf.rs"]
mod third_party_amf;
#[path = "third_party_files.rs"]
mod third_party_files;
#[path = "third_party_lift.rs"]
mod third_party_lift;
#[path = "third_party_orient.rs"]
mod third_party_orient;
#[path = "third_party_split.rs"]
mod third_party_split;

#[path = "mk4_tree_support_base_connect.rs"]
mod mk4_tree_support_base_connect;
#[path = "mk4_tree_support_default_seam_anchor.rs"]
mod mk4_tree_support_default_seam_anchor;
#[path = "tree_raft_without_support.rs"]
mod tree_raft_without_support;

#[path = "organic_support_first_layer.rs"]
mod organic_support_first_layer;
#[path = "tree_style_raft_footprint.rs"]
mod tree_style_raft_footprint;

#[path = "raft_layer_change_lift.rs"]
mod raft_layer_change_lift;
#[path = "spiral_hole_projected_split.rs"]
mod spiral_hole_projected_split;
#[path = "support_base_extension_priority.rs"]
mod support_base_extension_priority;
#[path = "support_contact_overlap.rs"]
mod support_contact_overlap;
#[path = "support_interface_top_layers_base_connect.rs"]
mod support_interface_top_layers_base_connect;

#[path = "non_bbl_support_object_skip_flush.rs"]
mod non_bbl_support_object_skip_flush;
#[path = "normal_raft_interface_arcs.rs"]
mod normal_raft_interface_arcs;
#[path = "organic_vertical_enforcer.rs"]
mod organic_vertical_enforcer;

#[path = "no_move_z_lift.rs"]
mod no_move_z_lift;
#[path = "sequential_incoming_tool.rs"]
mod sequential_incoming_tool;
#[path = "sequential_origin_label_flush.rs"]
mod sequential_origin_label_flush;

#[path = "non_tower_flush_precision.rs"]
mod non_tower_flush_precision;
#[path = "plate_loaded_label_first_entry.rs"]
mod plate_loaded_label_first_entry;

#[path = "auto_lift_query_frame.rs"]
mod auto_lift_query_frame;
#[path = "sequential_template_layer_count.rs"]
mod sequential_template_layer_count;
#[path = "unknown_key_config_block.rs"]
mod unknown_key_config_block;

#[path = "extruded_weight_totals.rs"]
mod extruded_weight_totals;

#[path = "spiral_vase_admission.rs"]
mod spiral_vase_admission;

#[path = "spiral_vase_object_start_z.rs"]
mod spiral_vase_object_start_z;

#[path = "spiral_byobject_transition.rs"]
mod spiral_byobject_transition;

#[path = "brim_auto_group_clamp.rs"]
mod brim_auto_group_clamp;

#[path = "arachne_disconnected_loop.rs"]
mod arachne_disconnected_loop;
#[path = "arachne_ioi_proximity.rs"]
mod arachne_ioi_proximity;
#[path = "arachne_outline_collinear_cleanup.rs"]
mod arachne_outline_collinear_cleanup;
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
#[path = "other_layers_print_sequence.rs"]
mod other_layers_print_sequence;
#[path = "outer_brim_width_quantization.rs"]
mod outer_brim_width_quantization;
#[path = "sequential_fan_mover.rs"]
mod sequential_fan_mover;
#[path = "timelapse_photo_head_count.rs"]
mod timelapse_photo_head_count;
#[path = "timelapse_picker_remainder.rs"]
mod timelapse_picker_remainder;
#[path = "timelapse_tower_keepout.rs"]
mod timelapse_tower_keepout;
#[path = "timelapse_type2_tower_keepout.rs"]
mod timelapse_type2_tower_keepout;
#[path = "traditional_timelapse_tower_layer.rs"]
mod traditional_timelapse_tower_layer;
#[path = "type1_compacted_exit.rs"]
mod type1_compacted_exit;
#[path = "type1_fast_purge_multiplier.rs"]
mod type1_fast_purge_multiplier;
#[path = "type1_plate_exit.rs"]
mod type1_plate_exit;
#[path = "type2_tower_approach_feedrate.rs"]
mod type2_tower_approach_feedrate;
#[path = "type2_tower_entry_z.rs"]
mod type2_tower_entry_z;
#[path = "unclear_travel_lift_cancellation.rs"]
mod unclear_travel_lift_cancellation;

#[path = "overhang_wall_retract_wipe.rs"]
mod overhang_wall_retract_wipe;

#[path = "fixed_surface_layer_direction.rs"]
mod fixed_surface_layer_direction;

#[path = "ironing_layer_direction.rs"]
mod ironing_layer_direction;
#[path = "pressure_equalizer_fractional_feedrate.rs"]
mod pressure_equalizer_fractional_feedrate;
#[path = "pressure_equalizer_original_feedrate.rs"]
mod pressure_equalizer_original_feedrate;
#[path = "raft_snug_style.rs"]
mod raft_snug_style;

#[cfg(target_os = "linux")]
#[path = "sweep_parity.rs"]
mod sweep_parity;

#[cfg(target_os = "linux")]
#[path = "case_support/cli_cases.rs"]
mod cli_cases;
