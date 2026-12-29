use super::SliceError;
use super::support::write_empty_first_layers;
use std::fmt;

impl fmt::Display for SliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => f.write_str("slice input is empty"),
            Self::MissingProjectPlate(plate) => write!(f, "project has no plate {plate}"),
            Self::InvalidPlateSelection { selection, total } => {
                write!(f, "invalid plate id {selection}, total {total}")
            }
            Self::RepetitionsOfAllPlates => {
                f.write_str("Invalid params: can not set repetitions when slice all.")
            }
            Self::RepetitionsPlateOutOfRange { selection, total } => {
                write!(f, "Invalid params:invalid plate {selection} to slice, total {total}")
            }
            Self::CliValidationComplete => f.write_str("validation complete"),
            Self::NozzleManualAdmission => f.write_str("Invalid parameters to the slicer."),
            Self::ColoredObjMissingFilaments => {
                f.write_str("filament config not loaded when loading colored obj")
            }
            Self::ColoredObjFilamentColourOverride => {
                f.write_str("filament_colour should not be set when loading colored obj")
            }
            Self::InvalidScaleRatio(ratio) => write!(f, "invalid scale ratio {ratio}"),
            Self::InvalidRotationAngle(degrees) => write!(f, "invalid rotation angle {degrees}"),
            Self::GroundFacePointMiss => f.write_str(
                "Invalid parameters: no face of any object contains the requested point",
            ),
            Self::InvalidInput(message) => f.write_str(message),
            Self::LoadedFilamentsExceedProject { loaded, embedded } => write!(
                f,
                "loaded filament selection has {loaded} slots but the project embeds {embedded}; load at most {embedded} files or add the filament to the project first"
            ),
            Self::DownwardCheckRequiresSavedPlates => f.write_str(
                "--downward-check with --downward-settings requires a 3MF project with saved plates",
            ),
            Self::EmbeddedFilamentPresetEmptyId => {
                f.write_str("embedded filament preset has an empty filament_settings_id")
            }
            Self::EmbeddedPresetIni(detail) | Self::ModelConfigParse(detail) => f.write_str(detail),
            Self::StlRepairCycle => f.write_str(
                "STL import repair vertex fan cycle did not terminate",
            ),
            Self::NonFiniteStlGeometry => f.write_str(
                "STL import left non-finite vertex geometry after repair",
            ),
            Self::FlowSpacing(error) => error.fmt(f),
            Self::HubAms(message) => write!(f, "--load-hub-ams: {message}"),
            Self::AssemblyArrangeFailed => {
                f.write_str("An error occurred when auto-arranging object(s).")
            }
            Self::TriangleCountExceedsLimit { .. } => {
                f.write_str("plate triangle count exceeds the limit")
            }
            Self::ModelRead(error) => fmt::Display::fmt(error, f),
            Self::PresetAdmission(error) => error.fmt(f),
            Self::InvalidPresetFile(failure) => fmt::Display::fmt(failure, f),
            Self::UnsupportedPresetSource {
                file,
                from: Some(from),
            } => write!(f, "operator():file {file}'s from {from} unsupported"),
            Self::UnsupportedPresetSource { from: None, .. } => Ok(()),
            Self::VendorVersionInvalid { vendor, version } => {
                write!(f, "Vendor {vendor}'s config version: {version} invalid")
            }
            Self::PresetScalarOverflow(key) => write!(f, "invalid Orca option {key}: numeric prefix overflows"),
            Self::FileVersionNotSupported => f.write_str(
                "Unsupported 3MF version. Please make sure the 3MF file was created with the official version of Bambu Studio, not a beta version.",
            ),
            Self::FileListInvalidOrder => f.write_str(
                "File list order to the slicer is invalid. Please make sure the 3mf in the first place.",
            ),
            Self::FilamentSupportCount {
                support_count,
                palette_count,
            }
            | Self::FilamentSupportPaletteMismatch {
                support_count,
                palette_count,
            } => write!(
                f,
                "filament_is_support's count {support_count} not equal to filament_colour's size {palette_count}"
            ),
            Self::InvalidPrinterTechnology => f.write_str("invalid printer_technology"),
            Self::PostProcessNotSupported => {
                f.write_str("post_process is not supported under CLI.")
            }
            Self::NewMachineNotSupported { .. } => {
                f.write_str("The selected printer is not compatible with the 3mf.")
            }
            Self::ProcessNotCompatible => f.write_str(
                "The selected printer is not compatible with the process preset in the 3mf.",
            ),
            Self::MachineSwitchDefaultProcess { profile } if profile.is_empty() => {
                f.write_str("The input preset file is invalid and can not be parsed.")
            }
            Self::MachineSwitchDefaultProcess { profile } => write!(
                f,
                "machine-switch default process profile `{profile}` is not available"
            ),
            Self::PrintableSizeExceedsDefault {
                width,
                depth,
                height,
            } => write!(
                f,
                "Printer Settings: the printable size {{{width}, {depth}, {height}}} exceeds the default size."
            ),
            Self::EmptySelectedPlate => {
                f.write_str("The supplied file couldn't be read because it's empty.")
            }
            Self::NoSuitableObjects(message) => f.write_str(message),
            Self::EmptyVolumeBeforeApply => f.write_str(Self::EMPTY_PLATE_REASON),
            Self::PartlyOutside(_) => f.write_str("Some objects are located over the boundary of the heated bed."),
            Self::NoPrintableObjectsAfterSkip { .. } => {
                f.write_str("No printable objects to slice after skipping.")
            }
            Self::EmptyVolumeAfterUnrotatedArrange { .. } => f.write_str(
                "No object is fully inside the print volume after arranging without rotations.",
            ),
            Self::InvalidValuesInProject(message) => f.write_str(message),
            Self::FilamentHeadGrouping {
                filament_type,
                extruder,
                ..
            } => {
                let head = if *extruder == 0 { "left" } else { "right" };
                write!(f, "Grouping error: {filament_type} cannot be placed in the {head} nozzle")
            }
            Self::BedExcludeCoversBed { .. } => f.write_str("bed exclusion leaves no printable area"),
            Self::NonFiniteFeedrate { .. } => f.write_str("non-finite feedrate cannot be emitted"),
            Self::EmptyFirstLayers { object_names, .. } => write_empty_first_layers(f, object_names),
            Self::Validate { message, .. }
            | Self::FilamentsDifferentTemperature { message, .. }
            | Self::SequentialPrintCollision { message, .. }
            | Self::LayeredPrintCollision { message, .. }
            | Self::CustomGCode { message, .. }
            // OrcaSlicer.cpp:6286-6291 forwards ex.what() without decoration.
            | Self::Slicing { message, .. }
            | Self::WipeTowerOutsidePrintableArea { message, .. } => f.write_str(message),
            Self::Plugin { capability, step, error } => {
                write!(f, "slicing plugin '{capability}' at {step:?}: {error}")
            }
            Self::FilamentNotSupportedByMappedExtruder { .. } => {
                f.write_str("Some filaments cannot be printed on the extruder mapped to.")
            }
            Self::MixedFilamentInvalid { .. } => f.write_str(
                "A mixed filament is invalid: its components are different filament types, or it has no filament of its own.",
            ),
            Self::FilamentCanNotMap { .. } => f.write_str(
                "Some filaments cannot be mapped to correct extruders for multi-extruder Printer.",
            ),
            Self::Canceled => f.write_str("Background processing has been canceled"),
            Self::CliPrecheckComplete => f.write_str("CLI precheck complete"),
            Self::GcodePathConflict([first, second]) => {
                write!(f, "Found gcode path conflicts between object {first} and {second}")
            }
            Self::SlicingWarningsRejected => f.write_str("Slicing warnings prevented G-code export"),
            Self::UnsupportedProjectFeature(feature) => {
                write!(f, "unsupported project feature: {feature}")
            }
            Self::StlRepairOrderDependentHole => f.write_str(
                "STL repair requires a hole triangulation independent of memory layout",
            ),
            Self::UnsupportedModelFormat { format, reason } => {
                write!(f, "unsupported model format .{format}: {reason}")
            }
            Self::SliceData(error) => write!(f, "slicedata load failed: {error}"),
            Self::ToolpathOutsidePrintableArea { .. } => f.write_str("Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer."),
        }
    }
}
