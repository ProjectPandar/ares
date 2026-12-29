mod family;
mod preset;
mod validation;

use super::CliFailure;
use ares_core::SliceError;
use std::{fs, path::Path};

/// Maps slice errors to Native CLI exit codes and reports (`Utils.hpp`).
pub(crate) fn slice_error_to_failure(
    error: SliceError,
    output: &Path,
    #[cfg(target_os = "linux")] selected_plate_index: u32,
) -> CliFailure {
    if let SliceError::ToolpathOutsidePrintableArea { gcode, .. } = &error
        && let Err(error) = fs::write(output, gcode)
    {
        return error.into();
    }
    slice_error_to_failure_staged(
        error,
        output,
        #[cfg(target_os = "linux")]
        selected_plate_index,
    )
}

pub(crate) fn mixed_filament_load_failure(
    error: SliceError,
    output: &Path,
    upward: Vec<String>,
) -> CliFailure {
    slice_error_to_failure(
        error,
        output,
        #[cfg(target_os = "linux")]
        0,
    )
    .with_upward_report(upward)
}

pub(crate) fn slice_error_to_failure_staged(
    error: SliceError,
    output: &Path,
    #[cfg(target_os = "linux")] selected_plate_index: u32,
) -> CliFailure {
    let family = family::for_output(output);
    // OrcaSlicer.cpp:6572,6618 records the active plate on either refusal.
    let volume_failure = |code, reason: String| {
        CliFailure::admission_error(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
            code,
            #[cfg(target_os = "linux")]
            selected_plate_index,
            reason,
        )
    };
    match error {
        SliceError::CliPrecheckComplete => {
            unreachable!("CLI precheck pass completes before failure mapping")
        }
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
        SliceError::FileListInvalidOrder => CliFailure::invalid_file_list_order(output),
        SliceError::TriangleCountExceedsLimit { .. } => CliFailure::triangle_count_exceeds_limit(
            output,
            #[cfg(target_os = "linux")]
            selected_plate_index,
        ),
        // OrcaSlicer.cpp:5291–5295 rejects before slicing, with plate index 0.
        SliceError::MissingProjectPlate(_)
        | SliceError::InvalidPlateSelection { .. }
        | SliceError::RepetitionsOfAllPlates
        | SliceError::RepetitionsPlateOutOfRange { .. }
        | SliceError::CliValidationComplete
        | SliceError::GroundFacePointMiss => family(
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
        SliceError::ColoredObjMissingFilaments
        | SliceError::ColoredObjFilamentColourOverride
        | SliceError::InvalidScaleRatio(_)
        | SliceError::InvalidRotationAngle(_) => CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ),
        SliceError::FilamentSupportCount { .. } => CliFailure::invalid_preset_file(output),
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
        SliceError::NewMachineNotSupported { .. } => family::new_machine_not_supported(output),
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
        SliceError::NoSuitableObjects(_)
        | SliceError::EmptySelectedPlate
        | SliceError::EmptyVolumeBeforeApply => {
            volume_failure(-50, SliceError::EMPTY_PLATE_REASON.to_owned())
        }
        SliceError::PartlyOutside(_) => volume_failure(-52, error.to_string()),
        SliceError::NoPrintableObjectsAfterSkip { .. } => family::no_printable_objects_after_skip(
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
        SliceError::Validate { .. }
        | SliceError::FilamentsDifferentTemperature { .. }
        | SliceError::SequentialPrintCollision { .. }
        | SliceError::LayeredPrintCollision { .. } => validation::validation_failure(output, error),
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
        SliceError::MixedFilamentInvalid { plate_index, .. } => {
            #[cfg(not(target_os = "linux"))]
            let _ = plate_index;
            family(
                -69,
                #[cfg(target_os = "linux")]
                plate_index,
                #[cfg(target_os = "linux")]
                0.0,
                #[cfg(target_os = "linux")]
                0,
                #[cfg(target_os = "linux")]
                0.0,
                #[cfg(target_os = "linux")]
                "A mixed filament is invalid: its components are different filament types, or it has no filament of its own.",
                String::new(),
            )
        }
        SliceError::FilamentCanNotMap {
            #[cfg(target_os = "linux")]
            plate_index,
            ..
        } => family(
            -66,
            #[cfg(target_os = "linux")]
            plate_index,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Some filaments cannot be mapped to correct extruders for multi-extruder Printer.",
            String::new(),
        ),
        SliceError::BedExcludeCoversBed { .. } => family::bed_exclude_covers_bed(output, error),
        SliceError::NonFiniteFeedrate { .. } => family::nonfinite_feedrate(output, error),
        SliceError::EmptyFirstLayers { .. } => family::empty_first_layers(output, error),
        // OrcaSlicer.cpp:6286–6291: generic slicing/export exceptions share -100.
        SliceError::FlowSpacing(_) => family(
            -100,
            #[cfg(target_os = "linux")]
            selected_plate_index,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            0,
            #[cfg(target_os = "linux")]
            0.0,
            #[cfg(target_os = "linux")]
            "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.",
            format!("{error}\n"),
        ),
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
        | SliceError::WipeTowerOutsidePrintableArea {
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
        ),
        SliceError::HubAms(_) => crate::hub_ams::admission_error(output, -2, error.to_string()),
        SliceError::EmptyInput
        | SliceError::InvalidInput(_)
        | SliceError::LoadedFilamentsExceedProject { .. }
        | SliceError::DownwardCheckRequiresSavedPlates
        | SliceError::EmbeddedFilamentPresetEmptyId
        | SliceError::EmbeddedPresetIni(_)
        | SliceError::ModelConfigParse(_)
        | SliceError::StlRepairCycle
        | SliceError::NonFiniteStlGeometry
        | SliceError::GcodePathConflict(_)
        | SliceError::SlicingWarningsRejected
        | SliceError::ModelRead(_)
        | SliceError::Plugin { .. }
        | SliceError::Canceled
        | SliceError::SliceData(_)
        | SliceError::UnsupportedModelFormat { .. }
        | SliceError::UnsupportedProjectFeature(_)
        | SliceError::VendorVersionInvalid { .. }
        | SliceError::StlRepairOrderDependentHole => CliFailure::Legacy(Box::new(error)),
        // OrcaSlicer.cpp:2216–2220 logs lexical preset rejection, without a stderr line.
        SliceError::PresetScalarOverflow(_) => CliFailure::invalid_preset_file(output),
        SliceError::PresetAdmission(reason) => CliFailure::preset_admission(output, reason),
        SliceError::InvalidPresetFile(failure) => preset::invalid_preset_file(output, failure),
        SliceError::UnsupportedPresetSource { .. } => CliFailure::config_file_error(
            #[cfg(target_os = "linux")]
            output,
            error.to_string(),
        ),
        SliceError::MachineSwitchDefaultProcess { profile } => {
            super::preset_stages::machine_switch_default_process(&profile, output)
        }
    }
}
