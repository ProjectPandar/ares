use crate::{
    GenerationMetadata, SliceError, SlicerContext,
    project_slice::{ProfileInput, ProjectSource, slice_source},
};

use super::catalog::selection;
mod cli_presets;
pub(crate) mod load_settings;
mod request;
mod validated;
pub use cli_presets::{CliPresetProject, cli_printer_technology, printer_technology_byte};
pub use load_settings::{
    LoadSettingsSliceRequest, export_assembly_3mf, export_assembly_stls, export_cli_stl_settings,
    export_stl_settings, slice_assembly, slice_imported_stl_with_load_settings_processed,
    slice_with_load_settings, slice_with_load_settings_and_refresh,
    slice_with_load_settings_processed,
};
pub use request::{Composition, GuiModelFileRequest, GuiProfileSliceRequest, ProfileRequest};
use validated::slice_validated_profile_source;
pub use validated::slice_with_profiles_processed_validated_with_custom_gcodes;

/// Model placement before slicing. `Center` mirrors the CLI `--center`
/// transform (`OrcaSlicer.cpp:4376-4392`): bed-center placement plus the
/// Z ground drop. `None` keeps the model's own coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Placement {
    None,
    Center,
    /// Arrange separate direct STL inputs with the loaded print configuration.
    Arrange,
}

impl Placement {
    pub fn parse(value: &str) -> Result<Self, SliceError> {
        match value {
            "none" => Ok(Self::None),
            "center" => Ok(Self::Center),
            other => Err(SliceError::InvalidInput(format!(
                "invalid placement: {other}"
            ))),
        }
    }
}

/// Model identity and selected-profile JSON supplied by the caller.
#[derive(Clone, Copy, Debug)]
pub struct ProfileSliceRequest<'a> {
    pub filename: &'a str,
    pub catalog_json: &'a str,
    pub selection_json: &'a str,
    pub plate: Option<u32>,
    /// M854 user edits; applied last over the selected profiles (GUI edit
    /// order, `Config.cpp:461`).
    pub overrides: &'a crate::ConfigOverrides,
    /// Model placement before slicing (`--center` transform).
    pub placement: Placement,
}

/// Compose selected Orca profiles and slice through the project Print lifecycle.
pub async fn slice_with_profiles<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_profile_source(input, request, metadata, false, context).map(|processed| processed.gcode)
}

/// The `slice_with_profiles` entry with processor move recording, mirroring
/// `slice_project_plate_processed`: the G-code is identical to the plain
/// entry and `ProcessedGCode::result` carries the toolpath moves.
pub async fn slice_with_profiles_processed<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<crate::gcode_processor::ProcessedGCode, SliceError> {
    slice_profile_source(input, request, metadata, true, context)
}

/// Adapter entry: compose and load once, then validate before processing.
pub async fn slice_with_profiles_validated<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_validated_profile_source(
        (input.as_ref(), None),
        (request.request(), request.composition()),
        metadata,
        (false, false, None, None),
        context,
    )
    .map(|output| output.gcode)
}

pub async fn slice_with_profiles_processed_validated<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<crate::gcode_processor::ProcessedGCode, SliceError> {
    slice_validated_profile_source(
        (input.as_ref(), None),
        (request.request(), request.composition()),
        metadata,
        (true, false, None, None),
        context,
    )
}

/// Selected profiles and the CLI's processing/report outputs.
pub struct CliProfileSliceRequest<'a> {
    pub profile: ProfileSliceRequest<'a>,
    pub orient: bool,
    pub record_moves: bool,
    pub sliced_plate: &'a mut crate::SlicedPlate,
    pub upward: crate::CliUpwardMachine<'a>,
}

/// The validated profile entry with the existing CLI plate report channel
/// (`OrcaSlicer.cpp:6926-6931,7150-7160,8126-8136`).
pub async fn slice_cli_with_profiles_validated(
    input: impl AsRef<[u8]>,
    request: CliProfileSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<crate::gcode_processor::ProcessedGCode, SliceError> {
    slice_cli_profile_source((input.as_ref(), None), request, metadata, context)
}

fn slice_cli_profile_source(
    input: (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    request: CliProfileSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<crate::gcode_processor::ProcessedGCode, SliceError> {
    let CliProfileSliceRequest {
        profile,
        orient,
        record_moves,
        sliced_plate,
        upward,
    } = request;
    upward.report.clear();
    slice_validated_profile_source(
        input,
        (profile, Composition::Cli),
        metadata,
        (record_moves, orient, Some(sliced_plate), Some(upward)),
        context,
    )
}

/// Loads the model with the selected profiles and applies the requested
/// placement, returning the placed project for scene extraction without
/// slicing. Reuses the exact `load_with_profile` and placement logic from
/// `prepare_profile_slice` — no separate centering implementation.
pub async fn profile_placed_project<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
) -> Result<crate::Project, SliceError> {
    with_profile_source(
        input.as_ref(),
        request.request(),
        request.composition(),
        place_profile_source,
    )
}

/// Places an already parsed model file with the selected profiles and its
/// question answers, without reading the bytes again.
pub fn profile_placed_loaded_project<'a>(
    loaded: &crate::LoadedModelFile,
    request: impl ProfileRequest<'a>,
) -> Result<crate::Project, SliceError> {
    let decisions = request.model_file_decisions();
    with_edited_profile_source(
        crate::project_slice::ProjectInput::LoadedModel(loaded, decisions),
        (request.request(), request.composition()),
        &crate::plater::NO_EDITS,
        place_profile_source,
    )
}

fn place_profile_source(source: ProjectSource<'_>) -> Result<crate::Project, SliceError> {
    if let Some(refresh) = source.refresh {
        let mut project = crate::project_slice::load_profile_project(&source)?;
        project.apply_plater_edits(source.edits);
        refresh.place(&mut project);
        return Ok(project);
    }
    let Some(profile) = source.profile else {
        return Err(SliceError::InvalidInput(
            "a selected profile is required".to_owned(),
        ));
    };
    crate::project_slice::load_and_place(&source, profile)
}

/// Validation-only counterpart of `slice_with_profiles_processed_validated`: same profile
/// composition and load/apply/validate preparation, no geometry planning.
pub fn validate_with_profiles_processed<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    mut context: SlicerContext<'_>,
) -> Result<crate::PlateValidationOutcome, SliceError> {
    with_profile_source(
        input.as_ref(),
        request.request(),
        request.composition(),
        |mut source| {
            source.validate_print = true;
            source.validate_post_process = source.input.has_embedded_3mf();
            source.validate_config = false;
            crate::project_slice::validate_source(source, &mut context)
                .map(|applied| applied.validation_outcome())
        },
    )
}

pub fn validate_with_profiles<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
) -> Result<(), SliceError> {
    with_profile_source(
        input.as_ref(),
        request.request(),
        request.composition(),
        |source| {
            if let Some(profile) = source.profile {
                crate::project_slice::validate_profile_source(&source, profile)?;
            } else if source.refresh.is_some() {
                let project = crate::project_slice::load_profile_project(&source)?;
                project
                    .settings()
                    .validate_loaded_config(&project.documents().project_settings_raw, true)?;
                crate::print::validate::validate_loaded_project(project, source.plate, None)?;
            }
            Ok(())
        },
    )
}

fn slice_profile_source<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    metadata: GenerationMetadata,
    record_moves: bool,
    context: SlicerContext<'_>,
) -> Result<crate::gcode_processor::ProcessedGCode, SliceError> {
    with_profile_source(
        input.as_ref(),
        request.request(),
        request.composition(),
        |source| slice_source(source, metadata, record_moves, context),
    )
}

/// The effective config view for a selected-profile request.
#[derive(serde::Serialize)]
pub struct ProfileSettings(pub(crate) crate::project::raw_settings::ProjectSettingsRaw);

pub(crate) fn uses_project_selection(input: &str) -> Result<bool, SliceError> {
    if super::project_refresh::selection(input)?.is_some() {
        return Ok(true);
    }
    selection(input).map(|_| false)
}

/// Composes the request and runs `body` on the resulting source; both the
/// slice entries and the settings view share this single compose path.
pub(crate) fn with_profile_source<T>(
    input: &[u8],
    request: ProfileSliceRequest<'_>,
    composition: Composition,
    body: impl FnOnce(ProjectSource<'_>) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    if crate::project::model_file::uses_model_file(request.filename) {
        let loaded = crate::read_model_file(request.filename, input)?;
        return with_edited_profile_source(
            crate::project_slice::ProjectInput::LoadedModel(
                &loaded,
                crate::ModelFileDecisions::default(),
            ),
            (request, composition),
            &crate::plater::NO_EDITS,
            body,
        );
    }
    with_edited_profile_source(
        crate::project_slice::ProjectInput::Bytes(input),
        (request, composition),
        &crate::plater::NO_EDITS,
        body,
    )
}

/// `with_profile_source` with plater edits applied to the loaded model.
pub(crate) fn with_edited_profile_source<T>(
    input: crate::project_slice::ProjectInput<'_>,
    (request, composition): (ProfileSliceRequest<'_>, Composition),
    edits: &crate::plater::PlaterEdits,
    body: impl FnOnce(ProjectSource<'_>) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    let ProfileSliceRequest {
        filename,
        catalog_json,
        selection_json,
        plate,
        overrides,
        placement,
    } = request;
    if filename.is_empty() {
        return Err(SliceError::InvalidInput(
            "model filename is required".to_owned(),
        ));
    }
    let catalog = super::project_selection::loaded_catalog(catalog_json)?;
    if let Some(policy) = super::project_refresh::selection(selection_json)? {
        return body(ProjectSource {
            filename,
            loaded: None,
            input,
            plate,
            profile: None,
            refresh: Some(super::ProjectPresetRefresh {
                source: super::project_refresh::RefreshSource::Catalog {
                    catalog: &catalog,
                    skip_modified_gcodes: false,
                },
                policy,
                placement,
                opened: None,
            }),
            system_catalog: None,
            overrides,
            validate_print: false,
            validate_post_process: false,
            validate_config: true,
            validate_loaded_config: false,
            stop_after_validation: false,
            skip_modified_gcodes: false,
            allow_mix_temp: false,
            cli: !matches!(policy, super::ProjectPresetPolicy::Always),
            cli_mixed_filament_checks: !matches!(policy, super::ProjectPresetPolicy::Always),
            orient: false,
            transforms: Vec::new(),
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits,
            orientation_diagnostic: None,
        });
    }
    let selection = selection(selection_json)?;
    if matches!(composition, Composition::Gui)
        && let crate::project_slice::ProjectInput::ImportedThreeMf(
            _,
            crate::ThreeMfImportDecision::Project,
            Some(opened),
        ) = &input
    {
        let chosen = opened.with_names(&catalog, &selection)?;
        let input = match input {
            crate::project_slice::ProjectInput::ImportedThreeMf(model, decision, _) => {
                crate::project_slice::ProjectInput::ImportedThreeMf(model, decision, Some(&chosen))
            }
            other => other,
        };
        return body(ProjectSource {
            filename,
            loaded: None,
            input,
            plate,
            profile: None,
            refresh: Some(super::ProjectPresetRefresh {
                source: super::project_refresh::RefreshSource::Catalog {
                    catalog: &catalog,
                    skip_modified_gcodes: false,
                },
                policy: super::ProjectPresetPolicy::Always,
                placement,
                opened: Some(&chosen),
            }),
            stop_after_validation: false,
            system_catalog: None,
            overrides,
            validate_print: false,
            validate_post_process: false,
            validate_config: true,
            validate_loaded_config: false,
            skip_modified_gcodes: false,
            allow_mix_temp: false,
            cli: false,
            cli_mixed_filament_checks: false,
            orient: false,
            transforms: Vec::new(),
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits,
            orientation_diagnostic: None,
        });
    }
    let (composed, full_fff_config) = match composition {
        Composition::Cli => (catalog.catalog.compose(&selection)?, None),
        Composition::Gui => {
            let (composed, groups) =
                super::project_selection::explicit(&catalog, &selection, overrides.preset_edits())?;
            (composed, Some(groups))
        }
    };
    let default_bed_type = Some(
        crate::DefaultBedType(
            composed
                .profile
                .settings()
                .printer
                .remaining
                .default_bed_type
                .0
                .clone(),
        )
        .resolve(
            &catalog.catalog.model_id_for_printer_model(
                &composed
                    .profile
                    .settings()
                    .printer
                    .remaining
                    .printer_model
                    .0,
            ),
        ),
    );
    body(ProjectSource {
        filename,
        loaded: None,
        input,
        plate,
        profile: Some(ProfileInput {
            filename,
            composed: &composed.profile,
            raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            full_fff_config: full_fff_config.as_ref(),
            default_bed_type,
            process_sets_bed_type: composed.profile.process_sets_bed_type(),
            load_names: None,
            retained_refresh: None,
            placement,
            enable_timelapse: false,
        }),
        refresh: None,
        system_catalog: None,
        overrides,
        validate_print: false,
        validate_post_process: false,
        validate_config: true,
        validate_loaded_config: false,
        stop_after_validation: false,
        skip_modified_gcodes: false,
        allow_mix_temp: false,
        cli: full_fff_config.is_none(),
        cli_mixed_filament_checks: full_fff_config.is_none(),
        orient: false,
        transforms: Vec::new(),
        upward: None,
        sliced_plate: None,
        max_triangle_count: 0,
        custom_gcodes: None,
        downward: None,
        hub_ams: None,
        edits,
        orientation_diagnostic: None,
    })
}
