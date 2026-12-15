mod family;

use super::CliFailure;
use ares_core::{PrintValidationKind, SliceError};
use std::{fs, path::Path};

/// Maps slice errors to Native CLI exit codes and reports (`Utils.hpp`).
pub(crate) fn slice_error_to_failure(
    error: SliceError,
    output: &Path,
    #[cfg(target_os = "linux")] selected_plate_index: u32,
) -> CliFailure {
    let family = family::for_output(output);
    match error {
        SliceError::AssemblyArrangeFailed => family::assembly_arrange_failed(output, error),
        SliceError::FileVersionNotSupported => family(
            -24,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Unsupported 3MF version. Please make sure the 3MF file was created with the official version of Bambu Studio, not a beta version.",
            String::new(),
        ),
        SliceError::TriangleCountExceedsLimit { .. } => CliFailure::triangle_count_exceeds_limit(
            output,
            #[cfg(target_os = "linux")]
            selected_plate_index,
        ),
        // OrcaSlicer.cpp:5291–5295 rejects before slicing, with plate index 0.
        SliceError::MissingProjectPlate(_) | SliceError::InvalidPlateSelection { .. } => family(
            -2,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Invalid parameters to the slicer.",
            String::new(),
        ),
        SliceError::NozzleManualAdmission => CliFailure::admission_error(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
            -2,
            #[cfg(target_os = "linux")]
            selected_plate_index,
            "Invalid parameters to the slicer.",
        ),
        SliceError::FilamentSupportCount => CliFailure::invalid_preset_file(output),
        SliceError::FilamentSupportPaletteMismatch { .. } => CliFailure::config_file_error(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ),
        SliceError::InvalidPrinterTechnology => family(
            -7,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Unsupported printer technology (not FDM).",
            "invalid printer_technology \n".into(),
        ),
        SliceError::PostProcessNotSupported => family(
            -19,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "post_process is not supported under CLI.",
            String::new(),
        ),
        SliceError::ProcessNotCompatible => family(
            -17,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "The selected printer is not compatible with the process preset in the 3mf.",
            String::new(),
        ),
        SliceError::PrintableSizeExceedsDefault {
            width,
            depth,
            height,
        } => CliFailure::modified_printable_size(
            #[cfg(target_os = "linux")]
            output,
            width,
            depth,
            height,
        ),
        // OrcaSlicer.cpp:6522-6531 selects the active plate; :6572 passes
        // index+1 to record_exit_reson, and :552 writes that plate_id.
        // The progress callback's m_plate_index (:305,:319) is separate.
        // The reason is cli_errors[CLI_NO_SUITABLE_OBJECTS] (:220).
        SliceError::NoSuitableObjects(_) => family(
            -50,
            #[cfg(target_os = "linux")]
            selected_plate_index,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.",
            String::new(),
        ),
        SliceError::NoPrintableObjectsAfterSkip => family::no_printable_objects_after_skip(
            output,
            #[cfg(target_os = "linux")]
            selected_plate_index,
        ),
        SliceError::EmptyVolumeAfterUnrotatedArrange { plate_index } => {
            super::slicing::empty_volume_after_unrotated_arrange(output, plate_index)
        }
        SliceError::InvalidValuesInProject(detail) => family(
            -18,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Invalid parameter value(s) included in the 3mf file.",
            format!("Param values in 3mf/config error: \n{detail}\n"),
        ),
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
            // Upstream prints `err.string` followed by one newline
            // (`OrcaSlicer.cpp:7016`); the layered messages already carry
            // their trailing newline (`Print.cpp:1638`), so the framing
            // adds exactly one more. Messages without one (the compacted /
            // prime-tower diagnostics, `Print.cpp:1352-1357,1737` as ported
            // without the trailing newline) take two.
            if message.ends_with('\n') {
                format!("{message}\n")
            } else {
                format!("{message}\n\n")
            },
        ),
        SliceError::FilamentNotSupportedByMappedExtruder {
            #[cfg(target_os = "linux")]
            plate_index,
            ..
        } => family(
            -68,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Some filaments cannot be printed on the extruder mapped to.",
            String::new(),
        ),
        SliceError::NonFiniteFeedrate { .. } => family::nonfinite_feedrate(output, error),
        SliceError::EmptyFirstLayers { .. } => family::empty_first_layers(output, error),
        // OrcaSlicer.cpp:6286–6291: generic slicing/export exceptions share -100.
        SliceError::Slicing {
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            ..
        }
        | SliceError::CustomGCode {
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            ..
        }
        | SliceError::FilamentHeadGrouping {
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
            -100,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density,
            #[cfg(target_os = "linux")]
            "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.",
            format!("{error}\n"),
        ),
        SliceError::ToolpathOutsidePrintableArea {
            gcode,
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
            if let Err(error) = fs::write(output, gcode) {
                return error.into();
            }
            family(
                -102,
                #[cfg(target_os = "linux")]
                plate_index,
                #[cfg(target_os = "linux")]
                layer_height,
                #[cfg(target_os = "linux")]
                wall_loops,
                #[cfg(target_os = "linux")]
                sparse_infill_density,
                #[cfg(target_os = "linux")]
                "Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer.",
                String::new(),
            )
        }
        SliceError::HubAms(_) => crate::hub_ams::admission_error(output, -2, error.to_string()),
        SliceError::EmptyInput
        | SliceError::InvalidInput(_)
        | SliceError::GcodePathConflict(_)
        | SliceError::SlicingWarningsRejected
        | SliceError::ModelRead(_)
        | SliceError::Plugin { .. }
        | SliceError::ProjectSlicingIncomplete
        | SliceError::Canceled
        | SliceError::UnsupportedProjectFeature(_) => CliFailure::Legacy(Box::new(error)),
        // OrcaSlicer.cpp:2216–2220 logs lexical preset rejection, without a stderr line.
        SliceError::PresetScalarOverflow(_) => CliFailure::invalid_preset_file(output),
        SliceError::PresetAdmission(reason) => CliFailure::preset_admission(output, reason),
        SliceError::InvalidPresetFile(_) => CliFailure::config_file_error(
            #[cfg(target_os = "linux")]
            output,
            format!("{error}\n"),
        ),
    }
}
