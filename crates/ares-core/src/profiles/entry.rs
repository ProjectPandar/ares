use crate::{
    GenerationMetadata, SliceError, SlicerContext,
    project_slice::{ProfileInput, ProjectSource, slice_source},
};

use super::catalog::selection;
mod cli_presets;
pub(crate) mod load_settings;
mod request;
pub use cli_presets::CliPresetProject;
pub use load_settings::{
    LoadSettingsSliceRequest, export_stl_settings, slice_assembly,
    slice_imported_stl_with_load_settings_processed, slice_with_load_settings,
    slice_with_load_settings_and_refresh, slice_with_load_settings_processed,
};
pub use request::{Composition, GuiProfileSliceRequest, ProfileRequest};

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

fn slice_validated_profile_source(
    (input, loaded): (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    (request, composition): (ProfileSliceRequest<'_>, Composition),
    metadata: GenerationMetadata,
    (record_moves, orient, sliced_plate, upward): (
        bool,
        bool,
        Option<&mut crate::SlicedPlate>,
        Option<crate::CliUpwardMachine<'_>>,
    ),
    context: SlicerContext<'_>,
) -> Result<crate::gcode_processor::ProcessedGCode, SliceError> {
    request.overrides.validate_cli_config()?;
    with_profile_source(input, request, composition, |source| {
        let mut source = ProjectSource {
            loaded,
            max_triangle_count: 0,
            orient,
            sliced_plate,
            upward,
            refresh: source
                .refresh
                .map(|refresh| refresh.with_skip_modified_gcodes(context.skip_modified_gcodes())),
            ..source
        };
        source.validate_print = true;
        if let Some(profile) = &mut source.profile {
            profile.validate_print = true;
        }
        slice_source(source, metadata, record_moves, context)
    })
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
        |source| {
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

/// Composes the selected profiles and returns their effective settings
/// view for `input` — the identical data `slice_with_profiles` slices with.
pub async fn profile_settings(
    input: impl AsRef<[u8]>,
    request: ProfileSliceRequest<'_>,
) -> Result<ProfileSettings, SliceError> {
    with_profile_source(input.as_ref(), request, |source| {
        let project = crate::project_slice::load_profile_project(&source)?;
        Ok(ProfileSettings(
            project.documents().project_settings_raw.clone(),
        ))
    })
}

/// Model identity and preset files supplied by the native
/// `--load-settings`/`--load-filaments` CLI lists.
#[derive(Debug)]
pub struct LoadSettingsSliceRequest<'a> {
    pub filename: &'a str,
    pub settings: &'a [LoadSettingsFile<'a>],
    pub filaments: &'a [LoadSettingsFile<'a>],
    pub plate: Option<u32>,
    pub overrides: &'a crate::ConfigOverrides,
    pub placement: Placement,
    /// Filled with the plate's success report values (`crate::SlicedPlate`).
    pub sliced_plate: &'a mut crate::SlicedPlate,
}

/// Slices through the project Print lifecycle with the loaded preset
/// files composed by the same single merge as the profile entry
/// (`OrcaSlicer.cpp:1953-3495`).
pub async fn slice_with_load_settings(
    input: impl AsRef<[u8]>,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext,
) -> Result<Vec<u8>, SliceError> {
    with_load_settings_source(input.as_ref(), request, |source| {
        slice_source(source, metadata, false, context)
    })
    .map(|processed| processed.gcode)
}

fn with_load_settings_source<T>(
    input: &[u8],
    request: LoadSettingsSliceRequest<'_>,
    body: impl FnOnce(ProjectSource<'_>) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    let LoadSettingsSliceRequest {
        filename,
        settings,
        filaments,
        plate,
        overrides,
        placement,
        sliced_plate,
    } = request;
    if filename.is_empty() {
        return Err(SliceError::InvalidInput(
            "model filename is required".to_owned(),
        ));
    }
    let request = LoadSettingsRequest {
        settings,
        filaments,
    };
    let load_names = super::load_settings::load_settings_preset_names(&request)?;
    let composed = compose_load_settings(&request)?;
    // `OrcaSlicer.cpp:1682-1690`: the embedded `post_process` check lives
    // in the 3MF load block, so the composite entry validates 3MF inputs
    // only — `from_3mf_with_profiles` checks the pre-overlay embedded raw.
    let validate_print = crate::InputFormat::detect(input) == crate::InputFormat::ThreeMf;
    body(ProjectSource {
        input: crate::project_slice::ProjectInput::Bytes(input),
        loaded: None,
        plate,
        profile: Some(ProfileInput {
            filename,
            composed: &composed.profile,
            raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            load_names: Some(&load_names),
            retained_refresh: None,
            full_fff_config: None,
            placement,
            enable_timelapse: false,
            validate_print,
        }),
        refresh: None,
        system_catalog: None,
        overrides,
        validate_print,
        normative_check: true,
        validate_config: true,
        skip_modified_gcodes: false,
        allow_mix_temp: false,
        orient: false,
        upward: None,
        sliced_plate: Some(sliced_plate),
        max_triangle_count: 0,
        custom_gcodes: None,
        downward: None,
        edits: &crate::plater::NO_EDITS,
    })
}

/// Composes the request and runs `body` on the resulting source; both the
/// slice entries and the settings view share this single compose path.
pub(crate) fn with_profile_source<T>(
    input: &[u8],
    request: ProfileSliceRequest<'_>,
    composition: Composition,
    body: impl FnOnce(ProjectSource<'_>) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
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
                filename,
                placement,
            }),
            system_catalog: None,
            overrides,
            validate_print: false,
            normative_check: true,
            validate_config: true,
            skip_modified_gcodes: false,
            allow_mix_temp: false,
            orient: false,
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            edits,
        });
    }
    let selection = selection(selection_json)?;
    let (composed, full_fff_config) = match composition {
        Composition::Cli => (catalog.catalog.compose(&selection)?, None),
        Composition::Gui => {
            let (composed, groups) = super::project_selection::explicit(&catalog, &selection)?;
            (composed, Some(groups))
        }
    };
    body(ProjectSource {
        loaded: None,
        input,
        plate,
        profile: Some(ProfileInput {
            filename,
            composed: &composed.profile,
            raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            full_fff_config: full_fff_config.as_ref(),
            load_names: None,
            retained_refresh: None,
            placement,
            enable_timelapse: false,
            validate_print: false,
        }),
        refresh: None,
        system_catalog: None,
        overrides,
        validate_print: false,
        normative_check: true,
        validate_config: true,
        skip_modified_gcodes: false,
        allow_mix_temp: false,
        orient: false,
        upward: None,
        sliced_plate: None,
        max_triangle_count: 0,
        custom_gcodes: None,
        downward: None,
        edits,
    })
}
