//! Large printable area (`3000 x 3000` mm) Native whole-output parity.
//!
//! ARD-0130 keeps Ares on OrcaSlicer's single `1e-6` coordinate scale. These
//! cases cross the upstream `2147` mm GUI threshold and compare complete
//! Native/API/CLI output for the slicing paths and the arrange/export-settings
//! CLI actions.
#![cfg(target_os = "linux")]

#[path = "large_bed_scale/cli_routes.rs"]
mod cli_routes;
#[path = "large_bed_scale/fixtures.rs"]
mod fixtures;
#[path = "large_bed_scale/slices.rs"]
mod slices;
