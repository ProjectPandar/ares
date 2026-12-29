mod display;
mod slicing;
mod support;
mod types;
mod validation;
pub use types::*;
pub use validation::ValidationData;

mod preset_file;
pub use preset_file::{PresetFileFailure, PresetOptionFailure};

#[derive(Clone, Debug, PartialEq)]
pub enum SliceError {
    EmptyInput,
    MissingProjectPlate(u32),
    /// Signed saved-project plate selector outside 0..=plate count (`OrcaSlicer.cpp:5291-5299`).
    InvalidPlateSelection {
        selection: i32,
        total: usize,
    },
    /// `--repetitions` copies one selected plate, never all plates (`OrcaSlicer.cpp:4938-4960`).
    RepetitionsOfAllPlates,
    /// `--repetitions` selected a plate above the project plate count (`OrcaSlicer.cpp:4946-4952`).
    RepetitionsPlateOutOfRange {
        selection: i32,
        total: usize,
    },
    /// Internal CLI stop after configuration validation when downward targets failed to load.
    CliValidationComplete,
    /// Nozzle Manual CLI parameters were rejected for the selected plate.
    NozzleManualAdmission,
    InvalidInput(String),
    /// Loaded filament files target more slots than the project embeds;
    /// Native indexes past its per-variant arrays (ARD-0123).
    LoadedFilamentsExceedProject {
        loaded: usize,
        embedded: usize,
    },
    /// STL input with `--downward-check` and a valid `--downward-settings`
    /// target dereferences empty `plate_obj_size_infos[0]` upstream
    /// (`OrcaSlicer.cpp:4836`, ARD-0123).
    DownwardCheckRequiresSavedPlates,
    /// `bbs_3mf.cpp:2882-2888`: a `filament_settings_*.config` whose
    /// `filament_settings_id` parsed to an empty list reaches `values[0]`,
    /// which is undefined in Native; refused instead (ARD-0124).
    EmbeddedFilamentPresetEmptyId,
    /// `bbs_3mf.cpp:2067-2069,2846` legacy `print_setting_N.config` INI parse
    /// or value failure (`Config.cpp:1175-1191`); Native returns CLI_DATA_FILE_ERROR.
    EmbeddedPresetIni(String),
    /// `OrcaSlicer.cpp:5142-5148`: scale ratio after the f32 narrowing is non-finite or <= 0.
    InvalidScaleRatio(f32),
    /// A rotation angle that overflows to a non-finite radian value.
    InvalidRotationAngle(f64),
    /// `Config.cpp:620-621`, `Config.hpp:2280`, `bbs_3mf.cpp:2280,3087,3099`:
    /// invalid option value, non-nullable vector `nil`, or non-numeric range bound
    /// in `model_settings.config` or `layer_config_ranges.xml` (`CLI_FILE_CAN_NOT_READ`).
    ModelConfigParse(String),
    /// STL import repair vertex-fan walk cycled without returning (`admesh/connect.cpp:340-407`).
    StlRepairCycle,
    /// A repaired STL mesh retains a non-finite coordinate; downstream geometry is undefined (`stlinit.cpp:297-308`, ARD-0120).
    NonFiniteStlGeometry,
    /// Coloured OBJ import requires loaded filament presets and no explicit filament_colour.
    ColoredObjMissingFilaments,
    ColoredObjFilamentColourOverride,
    /// `Flow.cpp:147-164,201-206`: Flow spacing exceptions.
    FlowSpacing(FlowSpacingError),
    HubAms(String),
    /// A packed assembly-list item landed outside its manifest plate.
    AssemblyArrangeFailed,
    InvalidPresetFile(PresetFileFailure),
    /// A loaded preset's `from` is neither system nor user (`OrcaSlicer.cpp:2228`).
    UnsupportedPresetSource {
        file: String,
        from: Option<String>,
    },
    VendorVersionInvalid {
        vendor: String,
        version: String,
    },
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
    /// `CLI_3MF_NEW_MACHINE_NOT_SUPPORTED` (`Utils.hpp:59`): a loaded machine
    /// differs from the saved BBL printer and is absent from `upward_compatible_machine`
    /// (`OrcaSlicer.cpp:2972-2992`).
    NewMachineNotSupported {
        printer_name: String,
        system_name: String,
    },
    /// `CLI_PROCESS_NOT_COMPATIBLE` (`Utils.hpp:42`): a plain CLI 3MF slice
    /// whose embedded process `print_compatible_printers` does not contain
    /// the current printer's system name (`OrcaSlicer.cpp:2653-2654`).
    ProcessNotCompatible,
    /// `OrcaSlicer.cpp:3466-3481`: machine-switch with changed extruder or
    /// variant count requires the new machine's `default_print_profile` from
    /// `<resources>/profiles/BBL/process_full/<profile>.json`.
    MachineSwitchDefaultProcess {
        profile: String,
    },
    /// `CLI_MODIFIED_PARAMS_TO_PRINTER` (`Utils.hpp:66`): retained project
    /// printable dimensions exceed the loaded machine's dimensions
    /// (`OrcaSlicer.cpp:2563-2600`).
    PrintableSizeExceedsDefault {
        width: i32,
        depth: i32,
        height: i32,
    },
    /// `bbs_3mf.cpp:2202-2220,2503-2515`: the selected plate import left no
    /// object with volumes (`Model.cpp:500-501`).
    EmptySelectedPlate,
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
        validation: Box<ValidationData>,
    },
    SequentialPrintCollision {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
        validation: Box<ValidationData>,
    },
    FilamentsDifferentTemperature {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
        validation: Box<ValidationData>,
    },
    LayeredPrintCollision {
        message: String,
        plate_index: u32,
        layer_height: f64,
        wall_loops: i32,
        sparse_infill_density: f64,
        validation: Box<ValidationData>,
    },
    CustomGCode {
        message: String,
        /// The unprocessed export that stays staged when the last check raises the error
        /// (`GCode.cpp:2965–2967`); an earlier check removes it (`GCode.cpp:2944–2949`).
        staged: Option<Vec<u8>>,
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
    /// Bed exclusion polygons cover the whole printable bed (`Model.cpp:3263`).
    BedExcludeCoversBed {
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
        /// Whether the failure occurs after `GCode::do_export` creates the output parent.
        export_started: bool,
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
    /// `CLI_MIXED_FILAMENT_INVALID` (`OrcaSlicer.cpp:4229-4240,6680-6721`).
    MixedFilamentInvalid {
        plate_index: u32,
        /// 1-based slot and loaded filament count for the load-time orphan slot log.
        missing_slot: Option<(usize, usize)>,
    },
    /// `OrcaSlicer.cpp:6763,6885`: a filament cannot be mapped under auto or manual mode.
    FilamentCanNotMap {
        plate_index: u32,
        auto_mode: bool,
    },
    /// `Slic3r::CanceledException` (`PrintBase.hpp:47-51`): cooperative cancellation
    /// requested through [`crate::CancelToken::cancel`].
    Canceled,
    /// The multi-action CLI preparation pass completed before applying the plate.
    CliPrecheckComplete,
    GcodePathConflict([String; 2]),
    /// The CLI warning check rejected export; the warnings are in the plate report.
    SlicingWarningsRejected,
    UnsupportedProjectFeature(String),
    /// A large hole reached an address-dependent CGAL DT3 tie; refuse it by name.
    StlRepairOrderDependentHole,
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

impl std::error::Error for SliceError {}
