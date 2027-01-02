//! Drives the OrcaSlicer CLI for the parity harness: builds a 3MF from
//! flattened presets and the shared cube model, slices it for the reference
//! G-code, and caches reference output keyed by the input digest.
#[path = "runner/bbl_eager_enforce.rs"]
mod bbl_eager_enforce;
#[path = "runner/brim_bed_exclusion.rs"]
mod brim_bed_exclusion;
#[path = "brim_flow_ratio_state.rs"]
mod brim_flow_ratio_state;
#[path = "runner/fan_speedup_sign.rs"]
mod fan_speedup_sign;
#[path = "runner/loaded_filament_dev_scalars.rs"]
mod loaded_filament_dev_scalars;
#[path = "runner/loaded_system_inherits_group.rs"]
mod loaded_system_inherits_group;
#[path = "runner/modifier_feature_filament.rs"]
mod modifier_feature_filament;
#[path = "runner/native_stream_registry.rs"]
mod native_stream_registry;
#[path = "runner/printconfig_wave2/mod.rs"]
mod printconfig_wave2;
#[path = "runner/type2_tower_template_serialization.rs"]
mod type2_tower_template_serialization;
#[path = "runner/unmarked_uptodate_variants.rs"]
mod unmarked_uptodate_variants;
#[path = "runner/validation_edges/mod.rs"]
mod validation_edges;
pub(crate) use native_stream_registry::native_stream_case;
#[path = "runner/import_production_materials.rs"]
mod import_production_materials;
#[path = "runner/import_slice_parity.rs"]
mod import_slice_parity;
#[path = "runner/print_validate_parity/mod.rs"]
mod print_validate_parity;
#[path = "runner/printconfig_wave1/mod.rs"]
mod printconfig_wave1;
#[path = "runner/processor_255.rs"]
mod processor_255;
#[path = "processor_lowercase_dispatch.rs"]
mod processor_lowercase_dispatch;
#[path = "processor_lowercase_moves.rs"]
mod processor_lowercase_moves;
#[path = "runner/processor_time.rs"]
mod processor_time;
#[path = "runner/resource_item_ignore.rs"]
mod resource_item_ignore;
#[path = "runner/resource_part_build.rs"]
mod resource_part_build;
#[path = "runner/resource_triangle_defaults.rs"]
mod resource_triangle_defaults;
#[path = "runner/resource_vertex_defaults.rs"]
mod resource_vertex_defaults;
#[path = "runner/scarf_conditional.rs"]
mod scarf_conditional;
#[path = "runner/seam_physical_plane.rs"]
mod seam_physical_plane;
#[path = "runner/seam_rear.rs"]
mod seam_rear;
#[path = "skirt_brim_seam_state.rs"]
mod skirt_brim_seam_state;
#[path = "skirt_minlength_multitool.rs"]
mod skirt_minlength_multitool;
#[path = "skirt_seam_scope.rs"]
mod skirt_seam_scope;
#[path = "skirt_support_speed_state.rs"]
mod skirt_support_speed_state;

#[path = "runner/concentric_sparse_multiline.rs"]
mod concentric_sparse_multiline;

#[cfg(test)]
#[path = "runner/anchoring_zaa/mod.rs"]
mod anchoring_zaa;

#[path = "runner/modifier_sparse_loss.rs"]
mod modifier_sparse_loss;

use std::path::{Path, PathBuf};

#[path = "runner/tpms_d_rotation_precision.rs"]
mod tpms_d_rotation_precision;

#[path = "runner/adaptive_cubic_precision.rs"]
mod adaptive_cubic_precision;

#[path = "runner/aligned_rectilinear_multiline.rs"]
mod aligned_rectilinear_multiline;
#[path = "runner/aligned_template_identity.rs"]
mod aligned_template_identity;

#[path = "gcode_moves_oracle.rs"]
mod gcode_moves_oracle;

#[path = "vgcode_actual_speed_profile.rs"]
mod vgcode_actual_speed_profile;
#[path = "vgcode_custom_gcode_overview.rs"]
mod vgcode_custom_gcode_overview;
#[path = "vgcode_extrusion_roles.rs"]
mod vgcode_extrusion_roles;
#[path = "vgcode_heights_widths.rs"]
mod vgcode_heights_widths;
#[path = "vgcode_marker_time.rs"]
mod vgcode_marker_time;
#[path = "wasm_custom_gcode_overview.rs"]
mod wasm_custom_gcode_overview;
#[path = "wasm_marker_time.rs"]
mod wasm_marker_time;
#[path = "wasm_marker_time_tagged.rs"]
mod wasm_marker_time_tagged;
#[path = "wasm_slicing_warnings.rs"]
mod wasm_slicing_warnings;
#[path = "wasm_warning_links.rs"]
mod wasm_warning_links;

#[path = "../../../../tests/support/direct_catalog.rs"]
mod direct_catalog;
#[path = "gcode_thumbnail_images.rs"]
mod gcode_thumbnail_images;
#[path = "glu_tessellation_native_oracle.rs"]
mod glu_tessellation_native_oracle;
#[path = "../../../../tests/support/marker_time.rs"]
mod marker_time_native;
#[path = "slicing_status.rs"]
mod slicing_status;

#[path = "runner/stock_project_native_stream.rs"]
mod stock_project_native_stream;

#[path = "runner/web_colour_painting.rs"]
mod web_colour_painting;
#[path = "runner/web_mixed_filament_add.rs"]
mod web_mixed_filament_add;
#[path = "runner/web_plate_filament_grouping.rs"]
mod web_plate_filament_grouping;
#[path = "runner/web_plate_filament_sequence.rs"]
mod web_plate_filament_sequence;
#[path = "runner/web_simplify_model.rs"]
mod web_simplify_model;

#[path = "runner/web_session_preset_refresh.rs"]
mod web_session_preset_refresh;

#[path = "runner/repetier_cached_feedrate.rs"]
mod repetier_cached_feedrate;

use serde_json::{Map, Value};

#[path = "runner/first_travel_acceleration_ordering.rs"]
pub(crate) mod first_travel_acceleration_ordering;
#[path = "runner/grid_multiline_mode0.rs"]
mod grid_multiline_mode0;
#[path = "runner/lateral_multiline_overlap.rs"]
mod lateral_multiline_overlap;
#[path = "runner/object_layer_ranges.rs"]
mod object_layer_ranges;
#[path = "runner/rectilinear_multiline.rs"]
mod rectilinear_multiline;
#[path = "runner/triangles_multiline_mode1.rs"]
mod triangles_multiline_mode1;

#[path = "runner/object_layer_profiles.rs"]
mod object_layer_profiles;

#[path = "runner/config_block_roundtrip.rs"]
mod config_block_roundtrip;
#[path = "runner/config_definitions.rs"]
mod config_definitions;
#[path = "runner/native_plate_origin_migration.rs"]
mod native_plate_origin_migration;

#[path = "runner/native_travel_reference_migration.rs"]
mod native_travel_reference_migration;

#[path = "runner/native_arachne_prisms_migration.rs"]
mod native_arachne_prisms_migration;

#[path = "runner/native_exclude_outline_migration.rs"]
mod native_exclude_outline_migration;

#[path = "runner/native_bbl_boundary_migration.rs"]
mod native_bbl_boundary_migration;

#[path = "runner/manual_first_approach_z.rs"]
mod manual_first_approach_z;

#[path = "runner/g92_auxiliary_axis.rs"]
mod g92_auxiliary_axis;
#[path = "runner/manual_toolchange_accounting.rs"]
mod manual_toolchange_accounting;
#[path = "runner/native_jerk_semm_migration.rs"]
mod native_jerk_semm_migration;
#[path = "runner/processor_exact_dispatch.rs"]
mod processor_exact_dispatch;
#[path = "runner/stock_exhaust_placement.rs"]
mod stock_exhaust_placement;
#[path = "runner/stock_exhaust_pwm_vector.rs"]
mod stock_exhaust_pwm_vector;

#[path = "runner/sweep_cli_support.rs"]
mod sweep_cli_support;

#[path = "runner/sweep_prusa_3mf_cli.rs"]
mod sweep_prusa_3mf_cli;

#[path = "runner/sweep_spiral_vase_narrow.rs"]
mod sweep_spiral_vase_narrow;

#[path = "runner/sweep_spiral_infinite_skirt.rs"]
mod sweep_spiral_infinite_skirt;

#[path = "runner/sweep_tool_filament.rs"]
mod sweep_tool_filament;

#[path = "runner/sweep_stl_loaded_filament_ids.rs"]
mod sweep_stl_loaded_filament_ids;
#[path = "runner/sweep_stl_loaded_filament_ids_edges.rs"]
mod sweep_stl_loaded_filament_ids_edges;
#[path = "runner/sweep_stl_loaded_filament_ids_import.rs"]
mod sweep_stl_loaded_filament_ids_import;

#[path = "runner/sweep_filament_dev_options.rs"]
mod sweep_filament_dev_options;

#[path = "runner/sweep_saved_plate_sequence.rs"]
mod sweep_saved_plate_sequence;

#[path = "runner/sweep_last_digit_differences.rs"]
mod sweep_last_digit_differences;

#[path = "runner/arranged_by_object_plate.rs"]
mod arranged_by_object_plate;
#[path = "runner/arranged_one_colour.rs"]
mod arranged_one_colour;
#[path = "runner/arranged_plain_after_saved_labels.rs"]
mod arranged_plain_after_saved_labels;
#[path = "runner/arranged_project_support.rs"]
mod arranged_project_support;

#[path = "runner/command_line_per_plate.rs"]
mod command_line_per_plate;
#[cfg(target_os = "linux")]
#[path = "runner/custom_gcode_missing_attr.rs"]
mod custom_gcode_missing_attr;
#[path = "runner/filament_support_count.rs"]
mod filament_support_count;
#[cfg(target_os = "linux")]
#[path = "runner/manual_plate_maps.rs"]
mod manual_plate_maps;
#[cfg(target_os = "linux")]
#[path = "runner/saved_variant_defaults.rs"]
mod saved_variant_defaults;
#[path = "runner/two_loaded_filament_arrange.rs"]
mod two_loaded_filament_arrange;

#[path = "runner/mesh_edge_pairing.rs"]
mod mesh_edge_pairing;
#[path = "runner/mesh_odd_order_admission.rs"]
mod mesh_odd_order_admission;
#[path = "runner/modifier_bottom_shell.rs"]
mod modifier_bottom_shell;
#[path = "runner/modifier_top_shell.rs"]
mod modifier_top_shell;
#[path = "runner/modifier_wall_loops.rs"]
mod modifier_wall_loops;
#[path = "runner/object_range_epsilon.rs"]
mod object_range_epsilon;
#[path = "runner/stock_validation.rs"]
mod stock_validation;
#[path = "runner/vendor_profile_compatibility.rs"]
mod vendor_profile_compatibility;

#[path = "runner/adjacent_color.rs"]
mod adjacent_color;
#[path = "runner/adjacent_motion.rs"]
mod adjacent_motion;

#[path = "runner/application.rs"]
pub(crate) mod application;
#[path = "runner/filament_map.rs"]
pub(crate) mod filament_map;
#[path = "runner/object_copy_second_print_instance.rs"]
pub(crate) mod object_copy_second_print_instance;
#[cfg(all(test, target_os = "linux"))]
#[path = "runner/one_nozzle_preset_on_two_head_project.rs"]
mod one_nozzle_preset_on_two_head_project;
#[cfg(test)]
#[path = "runner/profile_entry.rs"]
mod profile_entry;
#[path = "runner/vg1_two_filament_inputs.rs"]
pub(crate) mod vg1_two_filament_inputs;
pub(crate) use profile_entry::placed_cube;
#[cfg(test)]
#[path = "runner/change_script.rs"]
pub(crate) mod change_script;
#[path = "runner/command.rs"]
mod command;
#[path = "runner/command_cache.rs"]
mod command_cache;
#[cfg(test)]
#[path = "runner/imex_ordinary_heaters.rs"]
mod imex_ordinary_heaters;
#[cfg(test)]
#[path = "runner/native_api_cli.rs"]
pub(crate) mod native_api_cli;
#[path = "runner/native_cleanup_abort.rs"]
pub(crate) mod native_cleanup_abort;
#[cfg(test)]
#[path = "runner/native_cleanup_attempt_rerun_tests.rs"]
mod native_cleanup_attempt_rerun_tests;
#[path = "runner/native_command.rs"]
pub(crate) mod native_command;
#[cfg(test)]
#[path = "runner/native_command_tests.rs"]
mod native_command_tests;
#[path = "runner/stages.rs"]
pub(crate) mod stages;
#[path = "runner/user_overrides.rs"]
mod user_overrides;

include!("runner/test_modules.rs");
include!("runner/test_modules_more.rs");

use stages::{FailureKind, Stage, StageError};
#[path = "runner/environment.rs"]
mod environment;
#[path = "runner/initialization.rs"]
mod initialization;
pub(crate) use environment::{
    official_reference_enabled, reference_available, seeded_reference_enabled, sweep_enabled,
};
#[path = "runner/cache.rs"]
mod cache;
pub(crate) use cache::EarlyExit;
#[path = "runner/cache_identity.rs"]
mod cache_identity;
#[path = "runner/native_replay_reference_migration.rs"]
pub(super) mod native_replay_reference_migration;

#[path = "runner/cases.rs"]
mod cases;
pub(super) use cases::{CaseInputs, ExportedCase, ParityCase};

pub(super) struct OrcaRunner {
    bin: PathBuf,
    work: PathBuf,
    /// Content-keyed export and reference outputs; the private work
    /// directory unless ARES_ORCA_CACHE_DIR shares them across runs.
    cache: PathBuf,
    producer: std::sync::OnceLock<cache_identity::Producer>,
}

#[path = "runner/fixture_support.rs"]
mod fixture_support;
pub(super) use fixture_support::preset_helpers::{
    PresetKind, apply_override, digest_slug, join_paths, repo_root, write_preset,
};
pub(super) use fixture_support::volume_fixture;
pub(crate) use fixture_support::wrapping_input;

#[path = "runner/locked_plate_arrange.rs"]
mod locked_plate_arrange;
#[path = "runner/old_plate_grid.rs"]
mod old_plate_grid;
#[path = "option_coverage/safc_reference.rs"]
pub(super) mod safc_reference;
#[path = "runner/spiral_transition_e_precision.rs"]
mod spiral_transition_e_precision;

#[path = "runner/center_of_mass.rs"]
mod center_of_mass;

#[path = "runner/sinking_contour.rs"]
mod sinking_contour;
