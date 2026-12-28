#![cfg(target_os = "linux")]

#[path = "cli_route_options/admission.rs"]
mod admission;
#[path = "cli_route_options/archive_compare.rs"]
mod archive_compare;
#[path = "cli_route_options/bed_adaptation.rs"]
mod bed_adaptation;
#[path = "cli_route_options/drc_transforms_and_info.rs"]
mod drc_transforms_and_info;
#[path = "cli_route_options/obj_info_and_nozzle_enum.rs"]
mod obj_info_and_nozzle_enum;
#[path = "cli_route_options/print_options_matrix.rs"]
mod print_options_matrix;
#[path = "cli_route_options/saved_slice_presets.rs"]
mod saved_slice_presets;
#[path = "cli_route_options/support.rs"]
mod support;
#[path = "cli_route_options/transforms.rs"]
mod transforms;
