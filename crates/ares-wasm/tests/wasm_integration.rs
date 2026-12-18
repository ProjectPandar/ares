#![allow(clippy::duplicate_mod)]

#[path = "actual_speed.rs"]
mod actual_speed;
#[path = "bounded_transfer.rs"]
mod bounded_transfer;
#[path = "cad_scene_plater.rs"]
mod cad_scene_plater;
#[path = "custom_gcode_overview.rs"]
mod custom_gcode_overview;
#[path = "direct_project_catalog.rs"]
mod direct_project_catalog;
#[path = "estimation.rs"]
mod estimation;
#[path = "marker_time.rs"]
pub mod marker_time;
#[path = "marker_time_tagged.rs"]
pub mod marker_time_tagged;
#[path = "motion_attributes.rs"]
mod motion_attributes;
#[path = "move_buffers.rs"]
mod move_buffers;
#[path = "print_validation.rs"]
mod print_validation;
#[path = "profile_bundle.rs"]
mod profile_bundle;
#[path = "profile_entry.rs"]
mod profile_entry;
#[path = "release_settings.rs"]
mod release_settings;
#[path = "ripple_sin_determinism.rs"]
mod ripple_sin_determinism;
#[path = "role_filament_usage.rs"]
mod role_filament_usage;
