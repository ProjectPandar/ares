#![cfg(target_os = "linux")]
//! OrcaSlicer v2.5.5 configuration and preset loading parity: sibling user-preset inheritance
//! (`c8573bb5`), device option value counts (`f397dfb7`), and the moved small-support object
//! options (`d3d00931`).

#[path = "common.rs"]
mod common;
#[path = "device_values.rs"]
mod device_values;
#[path = "printer_variants.rs"]
mod printer_variants;
#[path = "process_columns.rs"]
mod process_columns;
#[path = "siblings.rs"]
mod siblings;
#[path = "small_support.rs"]
mod small_support;
