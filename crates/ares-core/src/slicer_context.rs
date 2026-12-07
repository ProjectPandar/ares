mod rng;
pub(crate) use rng::Mt19937;

use crate::{
    ProjectSettings, SliceError, ThumbnailData,
    plugin::{
        PluginError, PluginOptions, PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    project::raw_settings::RawConfigValue,
};
use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// `PrintBase::canceled()` / `PrintTryCancel` (`PrintBase.hpp:367-377,508-514,550-555`):
/// lightweight, thread-safe cooperative cancellation token.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the computation canceled (`PrintBase::cancel`, `PrintBase.hpp:510`).
    #[inline]
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Returns `true` if cancellation was requested (`PrintBase::canceled`, `PrintBase.hpp:508`).
    #[inline]
    pub fn is_canceled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Returns `Err(SliceError::Canceled)` when canceled (`PrintBase::throw_if_canceled`,
    /// `PrintBase.hpp:552`).
    #[inline]
    pub fn check(&self) -> Result<(), SliceError> {
        if self.is_canceled() {
            Err(SliceError::Canceled)
        } else {
            Ok(())
        }
    }
}

/// `PrintBase::SlicingStatus` (`PrintBase.hpp:443-481`): the slice's progress, its current
/// stage text and the scene flags. The warning fields are not ported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlicingStatus<'a> {
    pub percent: i32,
    pub text: &'a str,
    pub flags: u32,
}

impl SlicingStatus<'_> {
    pub const DEFAULT: u32 = 0;
    /// The slices changed; a viewer reloads the object shells.
    pub const RELOAD_SCENE: u32 = 1 << 1;
}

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
}

/// Execution-local state for one project slice.
pub struct SlicerContext<'a> {
    seed: u32,
    rng: Mt19937,
    cancel: CancelToken,
    plugin_session: Option<&'a mut PluginSliceSession>,
    pub(crate) export_capture: Option<&'a mut crate::project_slice::resident::ExportCapture>,
    status: Option<&'a mut dyn FnMut(&SlicingStatus<'_>)>,
    validation_warning: Option<&'a mut dyn FnMut(&str)>,
    thumbnail_images: Vec<ThumbnailData>,
    pub(crate) render_thumbnails: bool,
    pub(crate) max_triangle_count: i32,
    pub(crate) no_check: bool,
    pub(crate) path_conflict_mode: PathConflictMode,
    pub(crate) cli_manual_filament_check: bool,
    pub(crate) cli_arrange_rotations: bool,
    pub(crate) cli_align_to_y_axis: Option<bool>,
    pub(crate) cli_force_arrange: bool,
    pub(crate) cli_saved_transforms: &'a [CliSavedProjectTransform],
    pub(crate) enable_timelapse: bool,
    pub(crate) custom_gcodes: Option<(i32, crate::CustomGCodeInfo)>,
    pub(crate) downward: Option<crate::downward::ProjectCheck<'a>>,
    normative_check: bool,
    skip_modified_gcodes: bool,
    allow_mix_temp: bool,
}

impl<'a> SlicerContext<'a> {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            rng: Mt19937::new(seed),
            cancel: CancelToken::new(),
            plugin_session: None,
            export_capture: None,
            status: None,
            validation_warning: None,
            thumbnail_images: Vec::new(),
            render_thumbnails: false,
            max_triangle_count: 0,
            no_check: false,
            path_conflict_mode: PathConflictMode::TowerOnly,
            cli_manual_filament_check: false,
            cli_arrange_rotations: false,
            cli_align_to_y_axis: None,
            cli_force_arrange: false,
            cli_saved_transforms: &[],
            enable_timelapse: false,
            custom_gcodes: None,
            downward: None,
            normative_check: true,
            skip_modified_gcodes: false,
            allow_mix_temp: false,
        }
    }

    /// Attaches caller-supplied hooks for the capabilities selected by this slice.
    #[must_use]
    pub fn with_plugin_session(mut self, session: &'a mut PluginSliceSession) -> Self {
        self.plugin_session = Some(session);
        self
    }

    pub(crate) fn with_export_capture(
        mut self,
        capture: &'a mut crate::project_slice::resident::ExportCapture,
    ) -> Self {
        self.export_capture = Some(capture);
        self
    }

    pub(crate) fn has_plugin_session(&self) -> bool {
        self.plugin_session.is_some()
    }

    pub(crate) fn uses_plugin_step(&self, step: SlicingPipelineStep) -> bool {
        self.plugin_session
            .as_deref()
            .is_some_and(|session| session.uses(step))
    }

    pub(crate) fn select_plugins(
        &mut self,
        settings: &ProjectSettings,
        manifest: Option<&RawConfigValue>,
    ) -> Result<(), SliceError> {
        let Some(session) = self.plugin_session.as_deref_mut() else {
            return Ok(());
        };
        session.select(settings, manifest)?;
        if let Some(capture) = self.export_capture.as_deref_mut() {
            capture.selection = Some((Box::new(settings.clone()), manifest.cloned()));
        }
        Ok(())
    }

    pub(crate) fn run_plugin_step(
        &mut self,
        step: SlicingPipelineStep,
        run: impl FnMut(&mut dyn SlicingPipelineHook, &PluginOptions) -> Result<(), PluginError>,
    ) -> Result<(), SliceError> {
        let Some(session) = self.plugin_session.as_deref_mut() else {
            return Ok(());
        };
        session.run_step(step, &self.cancel, run)
    }

    pub(crate) fn plugin_session(&mut self) -> Option<(&mut PluginSliceSession, &CancelToken)> {
        self.plugin_session
            .as_deref_mut()
            .map(|session| (session, &self.cancel))
    }

    /// Sets the print's action-local `no_check` flag (OrcaSlicer.cpp:6988).
    #[must_use]
    pub fn with_no_check(mut self, no_check: bool) -> Self {
        self.no_check = no_check;
        self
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

    /// Allows the global arranger to rotate a single STL in a loaded-settings CLI slice.
    #[must_use]
    pub fn with_cli_arrange_rotations(mut self, allow_rotations: bool) -> Self {
        self.cli_arrange_rotations = allow_rotations;
        self
    }

    /// Overrides axis alignment for arranged direct STL batches.
    #[must_use]
    pub fn with_cli_align_to_y_axis(mut self, align_to_y_axis: Option<bool>) -> Self {
        self.cli_align_to_y_axis = align_to_y_axis;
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
            .map(|callback| callback as &mut dyn FnMut(&str));
        SlicerContext {
            status,
            validation_warning,
            downward: (!targets.is_empty()).then_some((targets, report)),
            ..self
        }
    }

    /// Receives a selected saved CLI plate's successful validation advisories before slicing.
    #[must_use]
    pub fn with_validation_warning(mut self, callback: &'a mut dyn FnMut(&str)) -> Self {
        self.validation_warning = Some(callback);
        self
    }

    pub(crate) fn report_validation_warnings(&mut self, warnings: &[&str]) {
        if let Some(callback) = &mut self.validation_warning {
            for warning in warnings {
                callback(warning);
            }
        }
    }

    /// Supplies the direct STL plate limit (`OrcaSlicer.cpp:6637`); zero is unlimited.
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

    /// Requests arrangement for a selected CLI plate sliced with its saved presets.
    #[must_use]
    pub fn with_cli_force_arrange(mut self, enabled: bool) -> Self {
        self.cli_force_arrange = enabled;
        self
    }

    /// Transforms imported volumes in argv order before packing and final plate selection.
    #[must_use]
    pub fn with_cli_saved_transforms(mut self, transforms: &'a [CliSavedProjectTransform]) -> Self {
        self.cli_saved_transforms = transforms;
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

    /// `PrintBase::set_status_callback` (`PrintBase.hpp:489`): `callback` receives every status
    /// of the slice, in the order `Print::process` reports them.
    pub fn set_status_callback(&mut self, callback: &'a mut dyn FnMut(&SlicingStatus<'_>)) {
        self.status = Some(callback);
    }

    /// `PrintBase::set_status` (`PrintBase.cpp:123-128`). The text is formatted only when a
    /// callback is registered.
    pub(crate) fn set_status(&mut self, percent: i32, text: fmt::Arguments<'_>, flags: u32) {
        let Some(callback) = self.status.as_mut() else {
            return;
        };
        match text.as_str() {
            Some(text) => callback(&SlicingStatus {
                percent,
                text,
                flags,
            }),
            None => callback(&SlicingStatus {
                percent,
                text: &text.to_string(),
                flags,
            }),
        }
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
