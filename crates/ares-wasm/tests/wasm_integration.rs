#[path = "actual_speed.rs"]
mod actual_speed;
#[path = "bounded_transfer.rs"]
mod bounded_transfer;
#[path = "cad_scene_plater.rs"]
mod cad_scene_plater;
#[path = "custom_gcode_overview.rs"]
mod custom_gcode_overview;
#[path = "../../../tests/support/direct_catalog.rs"]
pub(crate) mod direct_catalog;
#[path = "direct_project_catalog.rs"]
mod direct_project_catalog;
#[path = "estimation.rs"]
mod estimation;
#[path = "marker_time.rs"]
pub mod marker_time;
#[path = "../../../tests/support/marker_time.rs"]
pub(crate) mod marker_time_native;
#[path = "marker_time_tagged.rs"]
pub mod marker_time_tagged;
#[path = "motion_attributes.rs"]
mod motion_attributes;
#[path = "move_buffers.rs"]
mod move_buffers;
#[path = "../../../tests/support/native_environment.rs"]
pub(crate) mod native_environment;
#[path = "print_validation.rs"]
mod print_validation;
#[path = "profile_bundle.rs"]
mod profile_bundle;
#[path = "profile_entry.rs"]
mod profile_entry;
#[path = "project_settings_save.rs"]
mod project_settings_save;
#[path = "release_settings.rs"]
mod release_settings;
#[path = "ripple_sin_determinism.rs"]
mod ripple_sin_determinism;
#[path = "role_filament_usage.rs"]
mod role_filament_usage;
#[path = "../../../tests/support/slice_project_plate_processed.rs"]
pub(crate) mod slice_project_plate_processed_support;
#[path = "slicing_warnings.rs"]
mod slicing_warnings;
#[path = "warning_links.rs"]
mod warning_links;
