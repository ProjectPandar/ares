use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum PresetAdmissionReason {
    NotFound,
    Ambiguous,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetAdmissionError {
    pub kind: String,
    pub source: String,
    pub reason: PresetAdmissionReason,
}

impl fmt::Display for PresetAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.reason {
            PresetAdmissionReason::NotFound => {
                f.write_str("Preset was not found in the loaded bundle")
            }
            PresetAdmissionReason::Ambiguous => f.write_str("Preset identity is ambiguous"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintValidationKind {
    Generic,
    FilamentNotMatchBedType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowSpacingError {
    NegativeSpacing,
    InvalidSpacing,
}

impl fmt::Display for FlowSpacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeSpacing => f.write_str(
                "Flow::spacing() produced negative spacing. Did you set some extrusion width too small?",
            ),
            Self::InvalidSpacing => f.write_str(
                "Invalid spacing supplied to Flow::with_spacing(), check your layer height and extrusion width.",
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SliceError {
    EmptyInput,
    MissingProjectPlate(u32),
    /// Signed saved-project plate selector outside 0..=plate count (`OrcaSlicer.cpp:5291-5299`).
    InvalidPlateSelection {
        selection: i32,
        total: usize,
    },
    /// Nozzle Manual CLI parameters were rejected for the selected plate.
    NozzleManualAdmission,
    InvalidInput(String),
    /// `Flow.cpp:147-164,201-206`: Flow spacing exceptions.
    FlowSpacing(FlowSpacingError),
    HubAms(String),
    /// A packed assembly-list item landed outside its manifest plate.
    AssemblyArrangeFailed,
    InvalidPresetFile(String),
    /// A preset scalar stream stored a bound and set failbit before assignment.
    PresetScalarOverflow(String),
    /// The CLI flush calculation cannot index the support flags for each slot.
    FilamentSupportCount {
        support_count: usize,
        palette_count: usize,
    },
    /// Model admission failed before any CLI action (`OrcaSlicer.cpp:1999–2002`).
    ModelRead(Box<SliceError>),
    PresetAdmission(PresetAdmissionError),
    /// `CLI_FILE_VERSION_NOT_SUPPORTED` (`Utils.hpp:67`): a BBL project
    /// whose effective major/minor version is newer than the CLI.
    FileVersionNotSupported,
    /// `CLI_FILELIST_INVALID_ORDER` (`OrcaSlicer.cpp:1759-1766`): a saved
    /// Bambu/Orca-family 3MF appears after the first positional input.
    FileListInvalidOrder,
    /// Support/palette admission (`OrcaSlicer.cpp:3929-3933`).
    FilamentSupportPaletteMismatch {
        support_count: usize,
        palette_count: usize,
    },
    /// Resolved non-FFF technology (`OrcaSlicer.cpp:3619,3627-3633`).
    InvalidPrinterTechnology,
    /// `CLI_POSTPROCESS_NOT_SUPPORTED` (`Utils.hpp:44`): a 3MF whose
    /// embedded `post_process` array is non-empty is rejected under the CLI
    /// (`OrcaSlicer.cpp:1682-1690`).
    PostProcessNotSupported,
    /// `CLI_PROCESS_NOT_COMPATIBLE` (`Utils.hpp:42`): a plain CLI 3MF slice
    /// whose embedded process `print_compatible_printers` does not contain
    /// the current printer's system name (`OrcaSlicer.cpp:2653-2654`).
    ProcessNotCompatible,
    /// `CLI_MODIFIED_PARAMS_TO_PRINTER` (`Utils.hpp:66`): retained project
    /// printable dimensions exceed the loaded machine's dimensions
    /// (`OrcaSlicer.cpp:2563-2600`).
    PrintableSizeExceedsDefault {
        width: i32,
        depth: i32,
        height: i32,
    },
    /// `CLI_NO_SUITABLE_OBJECTS` (`Utils.hpp:61`): the selected plate is
    /// empty or has no object fully inside it. The payload keeps the
    /// model-read detail for the stderr channel.
    NoSuitableObjects(String),
    /// No instance was fully inside the selected plate before print application.
    EmptyVolumeBeforeApply,
    /// The first unskipped instance crossing the plate boundary, by object name.
    PartlyOutside(String),
    /// `CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP` (`Utils.hpp:81`).
    NoPrintableObjectsAfterSkip {
        skipped: usize,
    },
    /// The saved CLI point grounding selection matched no object instance.
    GroundFacePointMiss,
    /// The pre-apply build-volume count was zero after arranging without rotations.
    EmptyVolumeAfterUnrotatedArrange {
        plate_index: u32,
    },
    /// `CLI_TRIANGLE_COUNT_EXCEEDS_LIMIT` (`OrcaSlicer.cpp:6637–6641`).
    TriangleCountExceedsLimit {
        count: usize,
        limit: i32,
    },
    /// `CLI_INVALID_VALUES_IN_3MF` (`Utils.hpp:43`): parameter values
    /// embedded in the 3MF/config fail validation; the payload is the
    /// `key: detail` block for the stderr channel.
    InvalidValuesInProject(String),
    /// `Print::validate` rejection and its upstream error kind.
    /// `sliced_info` is already populated at the validate point
    /// (`OrcaSlicer.cpp:5981-5987`), so the result.json fields ride along:
    /// plate_index, layer_height (the f32-stored value widened to f64),
    /// wall_loops, sparse_infill_density.
    Validate {
        kind: PrintValidationKind,
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    SequentialPrintCollision {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    FilamentsDifferentTemperature {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    LayeredPrintCollision {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    CustomGCode {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    /// `ToolOrdering.cpp:102–115`: a used filament cannot print on its mapped extruder.
    /// `filament_id` and `extruder` are zero-based.
    FilamentHeadGrouping {
        filament_id: usize,
        filament_type: String,
        extruder: i32,
        mode: crate::ProjectFilamentMapMode,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    /// The motion writer cannot encode a non-finite feedrate.
    NonFiniteFeedrate {
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    /// `GCode.cpp:2505–2526` collects failures in print object order.
    EmptyFirstLayers {
        object_names: Vec<String>,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    /// OrcaSlicer.cpp:6286-6291: a slicing/export exception, returned as CLI -100.
    Slicing {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    /// `Print.cpp:5637`: Type1 rib footprint bounds logged before the outside-printable refusal.
    WipeTowerOutsidePrintableArea {
        message: String,
        footprint_record: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
    Plugin {
        capability: String,
        step: crate::plugin::SlicingPipelineStep,
        error: crate::plugin::PluginError,
    },
    /// Saved-project CLI manual mapping rejects a used filament on its assigned extruder.
    FilamentNotSupportedByMappedExtruder {
        plate_index: u32,
    },
    /// `OrcaSlicer.cpp:6880-6888`: a filament cannot be mapped under manual mode.
    FilamentCanNotMap {
        plate_index: u32,
    },
    /// `Slic3r::CanceledException` (`PrintBase.hpp:47-51`): cooperative cancellation
    /// requested through [`crate::CancelToken::cancel`].
    Canceled,
    GcodePathConflict([String; 2]),
    /// The CLI warning check rejected export; the warnings are in the plate report.
    SlicingWarningsRejected,
    UnsupportedProjectFeature(String),
    /// Positional input format loaded upstream through an unported external pipeline.
    UnsupportedModelFormat {
        format: &'static str,
        reason: &'static str,
    },
    /// A byte-only slicedata payload failed parsing or target validation.
    SliceData(crate::project_slice::SliceDataError),
    ToolpathOutsidePrintableArea {
        error_code: u16,
        gcode: Vec<u8>,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
    },
}

// Print.cpp:1955–1970 prefixes each error with its model object's name.
fn write_empty_first_layers(f: &mut fmt::Formatter<'_>, object_names: &[String]) -> fmt::Result {
    for (index, name) in object_names.iter().enumerate() {
        if index != 0 {
            writeln!(f)?;
        }
        if !name.is_empty() {
            write!(f, "{name}: ")?;
        }
        f.write_str("One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.")?;
    }
    Ok(())
}

impl SliceError {
    /// Default CLI_NO_SUITABLE_OBJECTS reason (OrcaSlicer.cpp:220).
    pub const EMPTY_PLATE_REASON: &'static str = "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.";

    pub(crate) fn model_read(error: Self) -> Self {
        Self::ModelRead(Box::new(error))
    }

    pub(crate) fn slicing(
        settings: &crate::ProjectSettings,
        plate_index: u32,
        message: impl Into<String>,
    ) -> Self {
        Self::Slicing {
            message: message.into(),
            plate_index,
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
        }
    }
}

impl fmt::Display for SliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => f.write_str("slice input is empty"),
            Self::MissingProjectPlate(plate) => write!(f, "project has no plate {plate}"),
            Self::InvalidPlateSelection { selection, total } => {
                write!(f, "invalid plate id {selection}, total {total}")
            }
            Self::NozzleManualAdmission => f.write_str("Invalid parameters to the slicer."),
            Self::GroundFacePointMiss => f.write_str(
                "Invalid parameters: no face of any object contains the requested point",
            ),
            Self::InvalidInput(message) => f.write_str(message),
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
            Self::InvalidPresetFile(message) => f.write_str(message),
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
            Self::ProcessNotCompatible => f.write_str(
                "The selected printer is not compatible with the process preset in the 3mf.",
            ),
            Self::PrintableSizeExceedsDefault {
                width,
                depth,
                height,
            } => write!(
                f,
                "Printer Settings: the printable size {{{width}, {depth}, {height}}} exceeds the default size."
            ),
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
            Self::FilamentCanNotMap { .. } => f.write_str(
                "Some filaments cannot be mapped to correct extruders for multi-extruder Printer.",
            ),
            Self::Canceled => f.write_str("Background processing has been canceled"),
            Self::GcodePathConflict([first, second]) => {
                write!(f, "Found gcode path conflicts between object {first} and {second}")
            }
            Self::SlicingWarningsRejected => f.write_str("Slicing warnings prevented G-code export"),
            Self::UnsupportedProjectFeature(feature) => {
                write!(f, "unsupported project feature: {feature}")
            }
            Self::UnsupportedModelFormat { format, reason } => {
                write!(f, "unsupported model format .{format}: {reason}")
            }
            Self::SliceData(error) => write!(f, "slicedata load failed: {error}"),
            Self::ToolpathOutsidePrintableArea { .. } => f.write_str("Found G-code in unprintable area of multi-extruder printers after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer."),
        }
    }
}

impl std::error::Error for SliceError {}
