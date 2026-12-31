//! Slicing a plater session: the loaded input with the session's edits,
//! one plate at a time (`PartPlateList` per-plate `Print`,
//! `PartPlate.cpp:2398, 2520`). As the GUI's `BackgroundSlicingProcess::validate`
//! (`BackgroundSlicingProcess.cpp:726-734`), a session slice runs `Print::validate` only: the
//! CLI's `DynamicPrintConfig::validate` (`OrcaSlicer.cpp:4277-4282`) is not run.

use super::PlateValidationOutcome;
use super::PlaterSession;
use crate::project_slice::{
    ArchiveSource, ProjectSource, SavedArchiveConfig, slice_source_with_archive,
};
use crate::{
    ConfigOverrides, GenerationMetadata, ProcessedGCode, ProfileSliceRequest, SliceError,
    SlicerContext,
};

/// How a session plate is sliced.
#[derive(Clone, Copy, Debug)]
pub struct PlaterSlice<'a> {
    /// The plate id (`plater_id`, 1-based); `None` slices the first plate.
    pub plate: Option<u32>,
    pub overrides: &'a ConfigOverrides,
    /// Run `Print::validate`.
    pub validate_print: bool,
}

fn with_session_calibration<'a>(
    session: &PlaterSession,
    mut context: SlicerContext<'a>,
) -> SlicerContext<'a> {
    if context.calibration.is_none()
        && let Some(params) = session.calibration
    {
        context = context.with_calibration_params(params);
    }
    context
}

/// Live validation input for a session plate.
#[derive(Clone, Copy, Debug)]
pub struct PlaterValidation<'a> {
    pub plate: Option<u32>,
    pub overrides: &'a ConfigOverrides,
}

impl PlaterSession {
    /// True when the selected plate has no instances: validation shows nothing (`Plater.cpp:11284`).
    fn validation_plate_empty(&self, plate: Option<u32>) -> bool {
        let index = plate.map_or(self.current_plate, |id| id.saturating_sub(1) as usize);
        self.plates()
            .get(index)
            .is_none_or(|plate| plate.instances.is_empty())
    }
}

/// Validates a session plate through the same load/apply/validate preparation as slicing,
/// stopping before geometry planning. An empty plate has no validation result.
pub async fn validate_plater_plate(
    session: &PlaterSession,
    validation: PlaterValidation<'_>,
    context: SlicerContext<'_>,
) -> Result<PlateValidationOutcome, SliceError> {
    if session.validation_plate_empty(validation.plate) {
        return Ok(PlateValidationOutcome::default());
    }
    let mut context = context.with_gui_toolpath_outside_ok(true);
    let edits = session.edits_with_reloaded_towers()?;
    let input = session.source();
    let result = crate::project_slice::validate_source(
        crate::project_slice::ProjectSource {
            filename: "",
            loaded: None,
            input,
            plate: validation.plate,
            profile: None,
            refresh: None,
            system_catalog: None,
            overrides: validation.overrides,
            validate_print: true,
            validate_post_process: input.has_embedded_3mf(),
            allow_mix_temp: false,
            cli: false,
            cli_mixed_filament_checks: false,
            validate_config: false,
            validate_loaded_config: false,
            skip_modified_gcodes: false,
            orient: false,
            transforms: Vec::new(),
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            stop_after_validation: false,
            edits: &edits,
            orientation_diagnostic: None,
        },
        &mut context,
    );
    result.map(|applied| applied.validation_outcome())
}

/// Validates a session plate with selected presets through the same profile composition as
/// `slice_plater_with_profiles`.
pub async fn validate_plater_with_profiles<'a>(
    session: &PlaterSession,
    request: impl crate::ProfileRequest<'a>,
    context: SlicerContext<'_>,
) -> Result<PlateValidationOutcome, SliceError> {
    let plate = request.request().plate;
    if session.validation_plate_empty(plate) {
        return Ok(PlateValidationOutcome::default());
    }
    let composition = request.composition();
    let request = ProfileSliceRequest {
        placement: crate::Placement::None,
        ..request.request()
    };
    let mut context = context.with_gui_toolpath_outside_ok(true);
    let edits = session.edits_with_reloaded_towers()?;
    let request = (request, composition);
    let result = crate::profiles::with_edited_profile_source(
        session.source(),
        request,
        &edits,
        |mut source| {
            source.validate_print = true;
            source.validate_post_process = source.input.has_embedded_3mf();
            source.validate_config = false;
            crate::project_slice::validate_source(source, &mut context)
        },
    );
    result.map(|applied| applied.validation_outcome())
}

/// Slices a session plate with the project's own presets.
pub async fn slice_plater_plate(
    session: &PlaterSession,
    slice: PlaterSlice<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let context = context.with_gui_toolpath_outside_ok(true);
    let edits = session.edits_with_reloaded_towers()?;
    let input = session.source();
    slice_source_with_archive(
        ProjectSource {
            filename: "",
            loaded: None,
            input,
            plate: slice.plate,
            profile: None,
            refresh: None,
            system_catalog: None,
            overrides: slice.overrides,
            validate_print: slice.validate_print,
            validate_post_process: slice.validate_print && input.has_embedded_3mf(),
            allow_mix_temp: false,
            cli: false,
            cli_mixed_filament_checks: false,
            validate_config: false,
            validate_loaded_config: false,
            stop_after_validation: false,
            skip_modified_gcodes: false,
            orient: false,
            transforms: Vec::new(),
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &edits,
            orientation_diagnostic: None,
        },
        metadata,
        true,
        with_session_calibration(session, context),
        Some(ArchiveSource::saved(SavedArchiveConfig::Secure)),
    )
}

/// Slices a session plate with selected presets (`request.plate` selects it). The session's
/// transforms already hold any load placement, so `request.placement` is not applied again.
pub async fn slice_plater_with_profiles<'a>(
    session: &PlaterSession,
    request: impl crate::ProfileRequest<'a>,
    validate_print: bool,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let composition = request.composition();
    let source_filename = request.request().filename.to_owned();
    let request = ProfileSliceRequest {
        placement: crate::Placement::None,
        ..request.request()
    };
    let context = with_session_calibration(session, context)
        .with_gui_toolpath_outside_ok(true)
        .with_source_filename(source_filename);
    let edits = session.edits_with_reloaded_towers()?;
    let request = (request, composition);
    crate::profiles::with_edited_profile_source(session.source(), request, &edits, |mut source| {
        source.validate_print = validate_print;
        source.validate_post_process = validate_print && source.input.has_embedded_3mf();
        source.validate_config = false;
        slice_source_with_archive(
            source,
            metadata,
            true,
            context,
            Some(ArchiveSource::saved(SavedArchiveConfig::Secure)),
        )
    })
}
