//! Slicing a plater session: the loaded input with the session's edits,
//! one plate at a time (`PartPlateList` per-plate `Print`,
//! `PartPlate.cpp:2398, 2520`). As the GUI's `BackgroundSlicingProcess::validate`
//! (`BackgroundSlicingProcess.cpp:726-734`), a session slice runs `Print::validate` only: the
//! CLI's `DynamicPrintConfig::validate` (`OrcaSlicer.cpp:4277-4282`) is not run.

use super::PlaterSession;
use super::{PlacementNotices, PlateValidationOutcome};
use crate::project_slice::{ProjectSource, slice_source};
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
            edits: &edits,
            orientation_diagnostic: None,
        },
        &mut context,
    );
    match result {
        Ok(applied) => Ok(applied.validation_outcome()),
        Err(error) => session_error(session, validation.plate, error),
    }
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
    match result {
        Ok(applied) => Ok(applied.validation_outcome()),
        Err(error) => session_error(session, plate, error),
    }
}

fn session_error(
    session: &PlaterSession,
    plate: Option<u32>,
    error: SliceError,
) -> Result<PlateValidationOutcome, SliceError> {
    let placement = session_placement(session, plate).unwrap_or_default();
    if placement.object_clashed.is_some()
        && matches!(
            error,
            SliceError::PartlyOutside(_) | SliceError::EmptyVolumeBeforeApply
        )
    {
        return Ok(PlateValidationOutcome {
            warnings: error.validation_warnings().to_vec(),
            placement,
        });
    }
    if error.is_validation_error() {
        if error.validation_placement().is_some() {
            return Err(error);
        }
        return Err(error.with_validation_placement(placement));
    }
    Err(error)
}

fn session_placement(
    session: &PlaterSession,
    plate: Option<u32>,
) -> Result<PlacementNotices, SliceError> {
    let index = plate.map_or(session.current_plate, |id| id.saturating_sub(1) as usize);
    let project = session.project();
    let settings = project.settings();
    let is_bbl = crate::print::validate::project_is_bbl(
        settings,
        &project.documents().project_settings_raw,
        None,
    )?;
    let used: Vec<usize> = (0..settings.filament.gcode.filament_colour.0.len()).collect();
    crate::plater::validate_full_project_placement(project, settings, is_bbl, &used, index)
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
    slice_source(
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
        context,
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
    let request = ProfileSliceRequest {
        placement: crate::Placement::None,
        ..request.request()
    };
    let context = context.with_gui_toolpath_outside_ok(true);
    let edits = session.edits_with_reloaded_towers()?;
    let request = (request, composition);
    crate::profiles::with_edited_profile_source(session.source(), request, &edits, |mut source| {
        source.validate_print = validate_print;
        source.validate_post_process = validate_print && source.input.has_embedded_3mf();
        source.validate_config = false;
        slice_source(source, metadata, true, context)
    })
}
