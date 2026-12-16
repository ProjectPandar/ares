use super::super::CliFailure;
use ares_core::{PrintValidationKind, SliceError};
use std::path::Path;

pub(super) fn validation_failure(output: &Path, error: SliceError) -> CliFailure {
    let family = super::family::for_output(output);
    match error {
        SliceError::Validate {
            kind,
            message,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            ..
        } => {
            // OrcaSlicer.cpp:7012–7040 selects the exit family by validation kind.
            let classification = match kind {
                PrintValidationKind::Generic => (
                    -51,
                    "There are some incorrect slicing parameters in the 3mf. Please verify the slicing of all plates in Orca Slicer before uploading.",
                ),
                PrintValidationKind::FilamentNotMatchBedType => (
                    -61,
                    "Filaments are not compatible with the plate type. Please verify the slicing of all plates in Orca Slicer before uploading.",
                ),
            };
            family(
                classification.0,
                #[cfg(target_os = "linux")]
                plate_index,
                #[cfg(target_os = "linux")]
                layer_height,
                #[cfg(target_os = "linux")]
                wall_loops,
                #[cfg(target_os = "linux")]
                sparse_infill_density,
                #[cfg(target_os = "linux")]
                classification.1,
                format!("{message}\n"),
            )
        }
        SliceError::FilamentsDifferentTemperature {
            message,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            ..
        } => family(
            -62,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            #[cfg(target_os = "linux")]
            "The temperature difference of the filaments used is too large. Please verify the slicing of all plates in Orca Slicer before uploading.",
            format!("{message}\n"),
        ),
        SliceError::SequentialPrintCollision {
            message,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            ..
        } => family(
            -63,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            #[cfg(target_os = "linux")]
            "Object conflicts were detected when using print-by-object mode. Please verify the slicing of all plates in Orca Slicer before uploading.",
            format!("{message}\n"),
        ),
        SliceError::LayeredPrintCollision {
            message,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            ..
        } => family(
            -64,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            #[cfg(target_os = "linux")]
            "Object conflicts were detected. Please verify the slicing of all plates in Orca Slicer before uploading.",
            // `OrcaSlicer.cpp:7016` writes `err.string` followed by one
            // terminating line feed; the layered messages preserve their
            // `Print.cpp:1352-1357,1620,1737` bytes.
            format!("{message}\n"),
        ),
        _ => unreachable!("slice error mapping selected validation failure"),
    }
}
