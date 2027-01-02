mod cancel;
mod cli_arrange;
mod diagnostics;
mod plugin;
mod slicedata;
pub use cancel::CancelToken;
mod rng;
mod status;
mod tree_support;
mod validation;
use crate::CalibParams;
use crate::{GroundFace, SliceError, ThumbnailData, plugin::PluginSliceSession};
pub use cli_arrange::CliArrangeMode;
pub(crate) use cli_arrange::CliLoadPlacement;
pub use diagnostics::{GCodeDiagnostic, SavedProjectDiagnostic, TreeSupportDiagnostic};
pub(crate) use rng::Mt19937;
pub use slicedata::SliceDataFallback;
pub use status::SlicingStatus;
#[derive(Clone, Copy)]
pub(crate) enum PathConflictMode {
    TowerOnly,
    Cli,
    Gui,
}

/// One explicit transform of the volumes admitted for a saved CLI plate.
#[derive(Clone, Copy, Debug)]
pub enum CliSavedProjectTransform {
    Scale(f64),
    RotateX(f64),
    RotateY(f64),
    RotateZ(f64),
    Ground(GroundFace),
    ConvertUnit,
    Assemble,
    Repair,
    Orient(bool),
    Repetitions(i32),
}

type GCodeFilename<'a> = (
    &'a str,
    &'a std::cell::RefCell<Option<Result<String, String>>>,
);

/// Execution-local state for one project slice.
mod gui_flags;
pub struct SlicerContext<'a> {
    seed: u32,
    rng: Mt19937,
    cancel: CancelToken,
    plugin_session: Option<&'a mut PluginSliceSession>,
    pub(crate) export_capture: Option<&'a mut crate::project_slice::resident::ExportCapture>,
    pub(crate) capture_slicedata: bool,
    pub(crate) export_statistics: bool,
    pub(crate) slicedata_load: Option<crate::SliceDataLoad>,
    pub(crate) cli_slicedata_fallback: Option<&'a dyn Fn(SliceDataFallback)>,
    status: Option<&'a mut dyn FnMut(&SlicingStatus<'_>)>,
    include_warning_statuses: bool,
    pending_export_warnings: Vec<crate::PrintWarning>,
    validation_warnings: Vec<crate::ValidationWarning>,
    validation_warning: Option<&'a mut dyn FnMut(&crate::ValidationWarning)>,
    pub(crate) gcode_diagnostic: Option<&'a dyn Fn(GCodeDiagnostic<'_>)>,
    pub(crate) tree_support_diagnostic: Option<&'a (dyn Fn(TreeSupportDiagnostic) + Sync)>,
    pub(crate) saved_project_diagnostic: Option<&'a dyn Fn(SavedProjectDiagnostic)>,
    pub(crate) orientation_diagnostic: Option<crate::OrientationDiagnostic<'static>>,
    pub(crate) gcode_filename: Option<GCodeFilename<'a>>,
    /// Source file name for the finished export filename (`Print::output_filename`).
    pub(crate) source_filename: Option<String>,
    thumbnail_images: Vec<ThumbnailData>,
    pub(crate) render_thumbnails: bool,
    pub(crate) max_triangle_count: i32,
    pub(crate) no_check: bool,
    cli_warning_strict: Option<bool>,
    pub(crate) path_conflict_mode: PathConflictMode,
    /// The GUI keeps the exported G-code when only the post-export printable-area check
    /// fails (`GLCanvas3D` warning); the CLI rejects that result (`OrcaSlicer.cpp:7199`).
    pub(crate) gui_toolpath_outside_ok: bool,
    pub(crate) cli_manual_filament_check: bool,
    pub(crate) cli_arrange_rotations: bool,
    pub(crate) cli_allow_multicolor_oneplate: Option<bool>,
    pub(crate) cli_align_to_y_axis: Option<bool>,
    pub(crate) cli_arrange: CliArrangeMode,
    pub(crate) cli_load_placement: bool,
    pub(crate) cli_precheck: bool,
    pub(crate) cli_stop_after_validation: bool,
    cli_bed_reduction: Option<&'a dyn Fn([i32; 3], [i32; 3])>,
    pub(crate) cli_saved_transforms: &'a [CliSavedProjectTransform],
    pub(crate) cli_skip_objects: &'a [i32],
    pub(crate) cli_repetitions: i32,
    pub(crate) cli_plate_selection: Option<i32>,
    pub(crate) cli_ensure_on_bed: bool,
    pub(crate) cli_orient: bool,
    pub(crate) enable_timelapse: bool,
    pub(crate) custom_gcodes: Option<(i32, crate::CustomGCodeInfo)>,
    pub(crate) downward: Option<crate::downward::ProjectCheck<'a>>,
    pub(crate) hub_ams: Option<crate::profiles::HubAmsSync<'a>>,
    normative_check: bool,
    skip_modified_gcodes: bool,
    allow_mix_temp: bool,
    model_metadata: &'a [(String, String)],
    /// `Print::set_calib_params` (`Print.cpp:661-663`): execution-local, never saved.
    pub(crate) calibration: Option<CalibParams>,
}

impl<'a> SlicerContext<'a> {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            rng: Mt19937::new(seed),
            cancel: CancelToken::new(),
            plugin_session: None,
            export_capture: None,
            capture_slicedata: false,
            export_statistics: false,
            slicedata_load: None,
            cli_slicedata_fallback: None,
            status: None,
            include_warning_statuses: false,
            pending_export_warnings: Vec::new(),
            validation_warnings: Vec::new(),
            validation_warning: None,
            gcode_diagnostic: None,
            tree_support_diagnostic: None,
            saved_project_diagnostic: None,
            orientation_diagnostic: None,
            gcode_filename: None,
            source_filename: None,
            thumbnail_images: Vec::new(),
            render_thumbnails: false,
            max_triangle_count: 0,
            no_check: false,
            cli_warning_strict: None,
            path_conflict_mode: PathConflictMode::TowerOnly,
            gui_toolpath_outside_ok: false,
            cli_manual_filament_check: false,
            cli_arrange_rotations: false,
            cli_allow_multicolor_oneplate: None,
            cli_align_to_y_axis: None,
            cli_arrange: CliArrangeMode::Auto,
            cli_load_placement: false,
            cli_precheck: false,
            cli_stop_after_validation: false,
            cli_bed_reduction: None,
            cli_saved_transforms: &[],
            cli_skip_objects: &[],
            cli_repetitions: 1,
            cli_plate_selection: None,
            cli_ensure_on_bed: false,
            cli_orient: false,
            enable_timelapse: false,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            normative_check: true,
            skip_modified_gcodes: false,
            allow_mix_temp: false,
            model_metadata: &[],
            calibration: None,
        }
    }

    pub(crate) fn with_export_capture(
        mut self,
        capture: &'a mut crate::project_slice::resident::ExportCapture,
    ) -> Self {
        self.export_capture = Some(capture);
        self
    }

    #[must_use]
    pub fn with_slicedata_capture(mut self, enabled: bool) -> Self {
        self.capture_slicedata = enabled;
        self
    }

    #[must_use]
    pub fn with_slicedata_load(mut self, load: crate::SliceDataLoad) -> Self {
        self.slicedata_load = Some(load);
        self
    }

    pub(crate) fn check_export_warnings(
        &self,
        warnings: &[crate::PrintWarning],
    ) -> Result<(), SliceError> {
        if self.cli_warning_strict.is_some_and(|strict| {
            warnings
                .iter()
                .any(|warning| warning.rejects_cli_export(self.no_check, strict))
        }) {
            return Err(SliceError::SlicingWarningsRejected);
        }
        Ok(())
    }

    /// Enables the direct CLI's `Print::process` conflict check without a wipe tower
    /// (`Print.cpp:3946–3964`) and reports a typed conflict to the CLI consumer.
    #[must_use]
    pub fn with_cli_path_conflict_check(mut self) -> Self {
        self.path_conflict_mode = PathConflictMode::Cli;
        self
    }

    /// Reports no-tower `Print::process` conflicts in the processed result (`Print.cpp:3946–3964,4020`).
    #[must_use]
    pub fn with_gui_path_conflict_check(mut self) -> Self {
        self.path_conflict_mode = PathConflictMode::Gui;
        self
    }

    /// Enables the saved-project CLI manual filament map preflight.
    #[must_use]
    pub fn with_cli_manual_filament_check(mut self) -> Self {
        self.cli_manual_filament_check = true;
        self
    }

    /// Sets the CLI's runtime timelapse flag for the saved-project preset overlay
    /// (`OrcaSlicer.cpp:1593-1595,4303-4320`). This does not select a timelapse mode.
    #[must_use]
    pub fn with_enable_timelapse(mut self, enable_timelapse: bool) -> Self {
        self.enable_timelapse = enable_timelapse;
        self
    }

    /// Skips saved-project instances whose saved identify ID appears in `ids`.
    #[must_use]
    pub fn with_cli_skip_objects(mut self, ids: &'a [i32]) -> Self {
        self.cli_skip_objects = ids;
        self
    }

    /// Sets the CLI repetition count (`OrcaSlicer.cpp:4936-4958`).
    #[must_use]
    pub fn with_cli_repetitions(mut self, repetitions: i32) -> Self {
        self.cli_repetitions = repetitions;
        self
    }

    /// Defers the signed CLI plate-number check until after earlier refusals (`OrcaSlicer.cpp:5354-5362`).
    #[must_use]
    pub fn with_cli_plate_selection(mut self, selection: i32) -> Self {
        self.cli_plate_selection = Some(selection);
        self
    }

    /// Replaces model layer events with the supplied events for one zero-based plate.
    #[must_use]
    pub fn with_custom_gcodes(mut self, plate_index: i32, info: crate::CustomGCodeInfo) -> Self {
        self.custom_gcodes = Some((plate_index, info));
        self
    }

    /// Reports explicit target machines compatible with the imported saved plates.
    #[must_use]
    pub fn with_downward_check<'b>(
        self,
        targets: &'b [crate::DownwardMachine],
        report: &'b mut Vec<String>,
    ) -> SlicerContext<'b>
    where
        'a: 'b,
    {
        report.clear();
        let status = self
            .status
            .map(|callback| callback as &mut dyn FnMut(&SlicingStatus<'_>));
        let validation_warning = self
            .validation_warning
            .map(|callback| callback as &mut dyn FnMut(&crate::ValidationWarning));
        SlicerContext {
            status,
            validation_warning,
            downward: (!targets.is_empty()).then_some((targets, report)),
            ..self
        }
    }

    /// The source file name used by the finished export filename
    /// (`Print::output_filename`).
    #[must_use]
    pub fn with_source_filename(mut self, filename: impl Into<String>) -> Self {
        self.source_filename = Some(filename.into());
        self
    }

    /// Request the output name when the supplied G-code path is a directory.
    #[must_use]
    pub fn with_gcode_filename(
        mut self,
        input_file: &'a str,
        name: &'a std::cell::RefCell<Option<Result<String, String>>>,
    ) -> Self {
        self.gcode_filename = Some((input_file, name));
        self
    }

    /// Reports export errors in generated G-code order.
    #[must_use]
    pub fn with_gcode_diagnostic(mut self, callback: &'a dyn Fn(GCodeDiagnostic<'_>)) -> Self {
        self.gcode_diagnostic = Some(callback);
        self
    }

    /// Supplies the plate triangle limit (`OrcaSlicer.cpp:6637`). Zero is unlimited.
    #[must_use]
    pub fn with_max_triangle_count(mut self, count: i32) -> Self {
        self.max_triangle_count = count;
        self
    }

    /// Controls admission of embedded post-processing settings on CLI slice paths.
    #[must_use]
    pub fn with_normative_check(mut self, enabled: bool) -> Self {
        self.normative_check = enabled;
        self
    }

    pub(crate) fn normative_check(&self) -> bool {
        self.normative_check
    }

    /// Applies the CLI `--skip-modified-gcodes` policy to this slice.
    #[must_use]
    pub fn with_skip_modified_gcodes(mut self, enabled: bool) -> Self {
        self.skip_modified_gcodes = enabled;
        self
    }

    pub(crate) fn skip_modified_gcodes(&self) -> bool {
        self.skip_modified_gcodes
    }

    /// Render configured thumbnails in core when no caller-supplied frames are present.
    #[must_use]
    pub fn with_render_thumbnails(mut self, render_thumbnails: bool) -> Self {
        self.render_thumbnails = render_thumbnails;
        self
    }

    /// Supplies the image payload of `ThumbnailsGeneratorCallback` for this slice.
    #[must_use]
    pub fn with_thumbnail_images(mut self, images: Vec<ThumbnailData>) -> Self {
        self.thumbnail_images = images;
        self
    }

    /// `Print::set_check_multi_filaments_compatibility(!allow)` (`Print.hpp:1360`).
    #[must_use]
    pub fn with_allow_mix_temp(mut self, allow: bool) -> Self {
        self.allow_mix_temp = allow;
        self
    }

    pub(crate) fn allow_mix_temp(&self) -> bool {
        self.allow_mix_temp
    }

    /// `Model::md_name`/`md_value` assignment before export (`OrcaSlicer.cpp:8070-8079`).
    #[must_use]
    pub fn with_model_metadata(mut self, metadata: &'a [(String, String)]) -> Self {
        self.model_metadata = metadata;
        self
    }

    pub(crate) fn model_metadata(&self) -> &[(String, String)] {
        self.model_metadata
    }

    /// Attaches a caller-owned [`CancelToken`] to this slice (`PrintBase::cancel` /
    /// `PrintBase::throw_if_canceled`, `PrintBase.hpp:510,552`).
    #[must_use]
    pub fn with_cancel_token(mut self, token: CancelToken) -> Self {
        self.cancel = token;
        self
    }

    /// Returns a cloned [`CancelToken`] handle sharing this context's cancellation state
    /// (`PrintBase::make_try_cancel`, `PrintBase.hpp:554`).
    pub fn cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }

    pub(crate) fn cancel_ref(&self) -> &CancelToken {
        &self.cancel
    }

    /// Returns `Err(SliceError::Canceled)` if cancellation was requested
    /// (`PrintBase::throw_if_canceled`, `PrintBase.hpp:552`).
    #[inline]
    pub fn check_canceled(&self) -> Result<(), SliceError> {
        self.cancel.check()
    }

    pub(crate) fn thumbnail_images(&self) -> &[ThumbnailData] {
        &self.thumbnail_images
    }

    pub(crate) fn seed(&self) -> u32 {
        self.seed
    }
    pub(crate) fn rng(&mut self) -> &mut Mt19937 {
        &mut self.rng
    }
}
