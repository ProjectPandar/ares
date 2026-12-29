//! Slicing a plater session: the loaded input with the session's edits,
//! one plate at a time (`PartPlateList` per-plate `Print`,
//! `PartPlate.cpp:2398, 2520`). As the GUI's `BackgroundSlicingProcess::validate`
//! (`BackgroundSlicingProcess.cpp:726-734`), a session slice runs `Print::validate` only: the
//! CLI's `DynamicPrintConfig::validate` (`OrcaSlicer.cpp:4277-4282`) is not run.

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
    let request = ProfileSliceRequest {
        placement: crate::Placement::None,
        ..request.request()
    };
    let context = with_session_calibration(session, context).with_gui_toolpath_outside_ok(true);
    let edits = session.edits_with_reloaded_towers()?;
    if session.calibration_project {
        // The prepared calibration project is already the live project the
        // plater operations edited; slice it directly without re-reading a
        // saved archive so mesh and setting precision match the probe.
        return slice_source(
            ProjectSource {
                filename: "",
                loaded: None,
                input: crate::project_slice::ProjectInput::Model(&session.project),
                plate: request.plate,
                profile: None,
                refresh: None,
                system_catalog: None,
                overrides: request.overrides,
                validate_print,
                validate_post_process: false,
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
                edits: &super::NO_EDITS,
                orientation_diagnostic: None,
            },
            metadata,
            true,
            context,
        );
    }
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
