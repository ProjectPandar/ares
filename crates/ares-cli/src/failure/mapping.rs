use super::{CliFailure, FamilyFailure};
use ares_core::{PrintValidationKind, SliceError};
use std::{fs, path::Path};

/// Exhaustive variant → CLI code mapping (`Utils.hpp:24-59`). The four
/// family variants carry the result.json payload; everything else keeps
/// the legacy `Error:` channel — those surfaces have no native family
/// emulation in this slice (recorded in clusters.md).
pub(crate) fn slice_error_to_failure(
    error: SliceError,
    output: &Path,
    #[cfg(target_os = "linux")] selected_plate_index: u32,
) -> CliFailure {
    let family = |return_code,
                  #[cfg(target_os = "linux")] plate_index,
                  #[cfg(target_os = "linux")] layer_height,
                  #[cfg(target_os = "linux")] wall_loops,
                  #[cfg(target_os = "linux")] sparse,
                  #[cfg(target_os = "linux")] error_string: &'static str,
                  stderr| {
        CliFailure::Family(Box::new(FamilyFailure {
            return_code,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            layer_height,
            #[cfg(target_os = "linux")]
            wall_loops,
            #[cfg(target_os = "linux")]
            sparse_infill_density: sparse,
            #[cfg(target_os = "linux")]
            error_string: error_string.to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr,
            #[cfg(target_os = "linux")]
            output: output.to_owned(),
        }))
    };
    match error {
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
        SliceError::MissingProjectPlate(_) => family(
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
            // Keep the existing diagnostic framing for wrapping and for the
            // containment message whose core representation omits Orca's final newline.
            // The compacted-tower diagnostic has no built-in newline (Print.cpp:1352–1357).
            if message.ends_with('\n')
                || message
                    == "Prime tower is partially outside the printable area, and it cannot be printed."
            {
                format!("{message}\n\n")
            } else {
                format!("{message}\n")
            },
        ),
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
        SliceError::EmptyInput
        | SliceError::InvalidInput(_)
        | SliceError::GcodePathConflict(_)
        | SliceError::OptionStlModelRead(_)
        | SliceError::ProjectSlicingIncomplete
        | SliceError::Canceled
        | SliceError::UnsupportedProjectFeature(_) => CliFailure::Legacy(Box::new(error)),
        SliceError::InvalidPresetFile(_) | SliceError::PresetAdmission(_) => {
            CliFailure::config_file_error(
                #[cfg(target_os = "linux")]
                output,
                format!("{error}\n"),
            )
        }
    }
}
