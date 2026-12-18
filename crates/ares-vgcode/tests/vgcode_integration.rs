#[path = "actual_speed_profile.rs"]
mod actual_speed_profile;
#[path = "color_print.rs"]
mod color_print;
#[cfg(feature = "ares-core-convert")]
#[path = "color_print_legend.rs"]
mod color_print_legend;
#[cfg(feature = "ares-core-convert")]
#[path = "convert.rs"]
mod convert;
#[cfg(feature = "ares-core-convert")]
#[path = "custom_gcode_overview.rs"]
mod custom_gcode_overview;
#[path = "extrusion_roles.rs"]
mod extrusion_roles;
#[cfg(feature = "ares-core-convert")]
#[path = "filament_legend.rs"]
mod filament_legend;
#[path = "heights_widths.rs"]
mod heights_widths;
#[path = "marker_time.rs"]
pub mod marker_time;
#[path = "../../../tests/support/native_environment.rs"]
pub(crate) mod native_environment;
#[path = "visibility_equivalence.rs"]
mod visibility_equivalence;
