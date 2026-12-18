#[path = "support/configdef_dump_cache.rs"]
pub(crate) mod configdef_dump_cache;
pub(crate) mod enum_declarations_support;
#[path = "stock_project_whole_file/golden.rs"]
pub(crate) mod golden;
#[path = "../../../tests/support/native_environment.rs"]
pub(crate) mod native_environment;
#[path = "support/orca_job_appdir.rs"]
pub(crate) mod orca_job_appdir;
pub(crate) mod slice_gcode_support;

#[path = "brim_gcode.rs"]
mod brim_gcode;
#[path = "brim_outer_inner_wall_order.rs"]
mod brim_outer_inner_wall_order;
#[path = "cad_import_slice.rs"]
mod cad_import_slice;
#[path = "cli.rs"]
mod cli;
#[path = "cli_export_settings.rs"]
mod cli_export_settings;
#[path = "cli_legacy_channels.rs"]
mod cli_legacy_channels;
#[path = "cli_load_settings_progress.rs"]
mod cli_load_settings_progress;
#[cfg(target_os = "linux")]
#[path = "cli_master_extruder_id.rs"]
mod cli_master_extruder_id;
#[cfg(target_os = "linux")]
#[path = "cli_master_extruder_id_out_of_range.rs"]
mod cli_master_extruder_id_out_of_range;
#[path = "cli_overrides.rs"]
mod cli_overrides;
#[path = "cli_progress.rs"]
mod cli_progress;
#[path = "cli_system_catalog.rs"]
mod cli_system_catalog;
#[path = "configdef_context_metadata.rs"]
mod configdef_context_metadata;
#[path = "enum_admission_controls.rs"]
mod enum_admission_controls;
#[path = "enum_metadata.rs"]
mod enum_metadata;
#[path = "enum_unsupported.rs"]
mod enum_unsupported;
#[path = "filament_sequence_import.rs"]
mod filament_sequence_import;
#[path = "gcode_streaming_cli.rs"]
mod gcode_streaming_cli;
#[cfg(target_os = "linux")]
#[path = "organic_merge_affinity.rs"]
mod organic_merge_affinity;
#[path = "plugin_attachment.rs"]
mod plugin_attachment;
#[path = "plugin_reload.rs"]
mod plugin_reload;
#[path = "processor_output_isolation.rs"]
mod processor_output_isolation;
#[path = "project_filament_refresh.rs"]
mod project_filament_refresh;
#[path = "project_preset_selection.rs"]
mod project_preset_selection;
#[path = "reproducible_output.rs"]
mod reproducible_output;
#[path = "skirt_gcode.rs"]
mod skirt_gcode;
#[path = "slice_gcode.rs"]
mod slice_gcode;
#[path = "speed_gcode.rs"]
mod speed_gcode;
#[path = "stl_format_detection.rs"]
mod stl_format_detection;
#[path = "stl_import_repair.rs"]
mod stl_import_repair;
#[path = "stl_import_slice.rs"]
mod stl_import_slice;
#[path = "support_ironing_defined_domain.rs"]
mod support_ironing_defined_domain;
#[path = "test_script.rs"]
mod test_script;
#[path = "voronoi_incident_native.rs"]
mod voronoi_incident_native;
