use super::Placement;
use crate::{
    GenerationMetadata, SliceError, SlicerContext,
    profiles::{
        ProjectPresetPolicy, ProjectPresetRefresh,
        load_settings::{LoadSettingsFile, LoadSettingsRequest, compose_project_load_settings},
    },
    project_slice::{
        ArchiveSource, ProfileInput, ProjectInput, ProjectSource, slice_source,
        slice_source_with_archive,
    },
};
mod compose;
pub(crate) use compose::compose_project_for_model;

/// Model identity and preset files supplied by the native
/// `--load-settings`/`--load-filaments` CLI lists.
pub struct LoadSettingsSliceRequest<'a> {
    pub filename: &'a str,
    /// Explicit catalog bytes for retained kinds (OrcaSlicer.cpp:3164–3200).
    pub catalog_json: Option<&'a str>,
    pub loaded_sources: Option<&'a crate::LoadedPresetSources>,
    pub uptodate: bool,
    pub settings: &'a [LoadSettingsFile<'a>],
    pub filaments: &'a [LoadSettingsFile<'a>],
    pub plate: Option<u32>,
    pub overrides: &'a crate::ConfigOverrides,
    pub placement: Placement,
    pub orient: bool,
    /// Filled with the plate's success report values (`crate::SlicedPlate`).
    pub sliced_plate: &'a mut crate::SlicedPlate,
}

/// Export the effective Orca CLI settings of a direct STL with loaded presets, without slicing.
pub fn export_stl_settings(
    input: impl AsRef<[u8]>,
    filename: &str,
    presets: LoadSettingsRequest<'_>,
) -> Result<Vec<u8>, SliceError> {
    let model =
        crate::ImportedStl::read(input.as_ref(), filename).map_err(SliceError::model_read)?;
    let has_presets = !presets.settings.is_empty() || !presets.filaments.is_empty();
    let request = LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate: false,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides: presets.overrides,
        placement: Placement::None,
        orient: false,
        sliced_plate: &mut Default::default(),
    };
    with_load_settings_source(
        (ProjectInput::ImportedStl(&model), &[], None),
        request,
        None,
        false,
        |source| {
            let project = if has_presets {
                crate::project_slice::load_profile_project_with_stages(&source)?
            } else {
                crate::project_slice::load_profile_project(&source)?
            };
            project.settings().validate_loaded_config(
                &project.documents().project_settings_raw,
                source.validate_print,
            )?;
            let mut raw = project.documents().project_settings_raw.clone();
            let mut settings = project.settings().clone();
            // OrcaSlicer.cpp:3857–4023 computes the flush values before the action loop.
            crate::options::flush_matrix::prepare_stl_settings_export(
                &mut settings,
                &mut raw,
                source.overrides,
            )?;
            crate::project::export_loaded_settings(raw, project.cli_filament_count())
        },
    )
}

/// Slices through the project Print lifecycle with the loaded preset
/// files composed by the same single merge as the profile entry
/// (`OrcaSlicer.cpp:1953-3495`).
pub async fn slice_with_load_settings(
    input: impl AsRef<[u8]>,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_with_load_settings_and_refresh(input, request, None, metadata, context).await
}

/// Native `--load-*` replacements take precedence over retained refresh.
pub async fn slice_with_load_settings_and_refresh(
    input: impl AsRef<[u8]>,
    request: LoadSettingsSliceRequest<'_>,
    refresh: Option<&crate::NativeRefreshPresets>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_load_settings_source(
        (input.as_ref(), None),
        request,
        refresh,
        (metadata, false),
        context,
    )
    .map(|processed| processed.gcode)
}

pub(super) fn slice_load_settings_source(
    (input, loaded): (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    request: LoadSettingsSliceRequest<'_>,
    refresh: Option<&crate::NativeRefreshPresets>,
    (metadata, record_moves): (GenerationMetadata, bool),
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    let embedded_raw = loaded
        .as_deref()
        .and_then(crate::project::LoadedProfileProject::embedded_raw)
        .cloned();
    with_load_settings_source(
        (
            if context.cli_load_placement
                && crate::InputFormat::detect(input) == crate::InputFormat::ThreeMf
            {
                ProjectInput::ReplacementCliBytes {
                    bytes: input,
                    arrange: context.cli_arrange,
                    allow_rotations: context.cli_arrange_rotations,
                    align_to_y_axis: context.cli_align_to_y_axis,
                    plain_load: true,
                    skip_objects: context.cli_skip_objects,
                    repetitions: context.cli_repetitions,
                }
            } else if context.cli_arrange.forced() {
                ProjectInput::ReplacementCliBytes {
                    bytes: input,
                    arrange: crate::CliArrangeMode::Force,
                    allow_rotations: context.cli_arrange_rotations,
                    align_to_y_axis: context.cli_align_to_y_axis,
                    plain_load: false,
                    skip_objects: context.cli_skip_objects,
                    repetitions: context.cli_repetitions,
                }
            } else {
                ProjectInput::Bytes(input)
            },
            input,
            embedded_raw.as_ref(),
        ),
        request,
        refresh
            .map(|presets| ProjectPresetRefresh::native(presets, context.skip_modified_gcodes())),
        true,
        |mut source| {
            if let Some(profile) = source.profile.as_mut() {
                profile.retained_refresh = profile.retained_refresh.map(|refresh| {
                    refresh.with_skip_modified_gcodes(context.skip_modified_gcodes())
                });
            }
            slice_source(
                ProjectSource { loaded, ..source },
                metadata,
                record_moves,
                context,
            )
        },
    )
}

/// Slices one assembly plate with the ordinary CLI preset overlay.
pub async fn slice_assembly(
    assembly: &crate::Assembly<'_>,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let input = ProjectInput::Assembly(assembly);
    if request.placement != Placement::Arrange
        && request.settings.is_empty()
        && request.filaments.is_empty()
    {
        return slice_source(
            ProjectSource {
                loaded: None,
                input,
                plate: request.plate,
                profile: None,
                refresh: None,
                system_catalog: None,
                overrides: request.overrides,
                validate_print: true,
                validate_post_process: input.has_embedded_3mf(),
                validate_config: true,
                validate_loaded_config: true,
                skip_modified_gcodes: false,
                allow_mix_temp: false,
                cli: true,
                cli_mixed_filament_checks: true,
                orient: false,
                upward: None,
                sliced_plate: Some(request.sliced_plate),
                max_triangle_count: 0,
                custom_gcodes: None,
                downward: None,
                hub_ams: None,
                edits: &crate::plater::NO_EDITS,
            },
            metadata,
            false,
            context,
        )
        .map(|processed| processed.gcode);
    }
    let bytes = assembly.archive().map_or(&[][..], |file| file.bytes);
    with_load_settings_source((input, bytes, None), request, None, false, |source| {
        slice_source(source, metadata, false, context)
    })
    .map(|processed| processed.gcode)
}

pub async fn slice_with_load_settings_processed(
    input: impl AsRef<[u8]>,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    record_moves: bool,
) -> Result<crate::ProcessedGCode, SliceError> {
    slice_load_settings_source(
        (input.as_ref(), None),
        request,
        None,
        (metadata, record_moves),
        context,
    )
}

/// Slice a single STL with the model and plate facts needed for sliced 3MF export.
pub async fn slice_stl_with_load_settings_for_export(
    model: &crate::ImportedStl,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<crate::ProcessedGCode, SliceError> {
    with_load_settings_source(
        (ProjectInput::ImportedStl(model), &[], None),
        request,
        None,
        false,
        |source| {
            slice_source_with_archive(
                source,
                metadata,
                false,
                context,
                Some(ArchiveSource::DirectStl),
            )
        },
    )
}

/// Apply loaded presets to a previously imported STL and slice it.
pub async fn slice_imported_stl_with_load_settings_processed(
    model: &crate::ImportedStl,
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    record_moves: bool,
) -> Result<crate::ProcessedGCode, SliceError> {
    with_load_settings_source(
        (ProjectInput::ImportedStl(model), &[], None),
        request,
        None,
        true,
        |source| slice_source(source, metadata, record_moves, context),
    )
}

/// Slice a single untextured positional OBJ with its supplied presets.
pub async fn slice_obj_with_load_settings_processed(
    input: &[u8],
    request: LoadSettingsSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    record_moves: bool,
) -> Result<crate::ProcessedGCode, SliceError> {
    let volume =
        crate::project::obj::read(input, request.filename).map_err(SliceError::model_read)?;
    with_load_settings_source(
        (ProjectInput::ImportedObj(&volume), &[], None),
        request,
        None,
        false,
        |source| slice_source(source, metadata, record_moves, context),
    )
}

pub(crate) fn with_load_settings_source<T>(
    (input, bytes, embedded_raw): (
        ProjectInput<'_>,
        &[u8],
        Option<&crate::project::raw_settings::ProjectSettingsRaw>,
    ),
    request: LoadSettingsSliceRequest<'_>,
    refresh: Option<ProjectPresetRefresh<'_>>,
    stl_slice: bool,
    body: impl FnOnce(ProjectSource<'_>) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    let LoadSettingsSliceRequest {
        filename,
        catalog_json,
        loaded_sources,
        uptodate,
        settings,
        filaments,
        plate,
        overrides,
        placement,
        orient,
        sliced_plate,
    } = request;
    // Model input carries its own geometry; byte loaders need the filename.
    if filename.is_empty() && !matches!(&input, ProjectInput::Model(_)) {
        return Err(SliceError::InvalidInput(
            "model filename is required".to_owned(),
        ));
    }
    let request = LoadSettingsRequest {
        loaded_sources,
        settings,
        filaments,
        overrides,
    };
    let overlay = stl_slice && !uptodate && overrides.is_empty();
    let (composed, load_names) =
        compose_project_load_settings((bytes, embedded_raw), &request, overlay)?;
    // A retained system catalog can supply missing options without --uptodate.
    let refresh = refresh.map(|refresh| refresh.with_cli_uptodate(uptodate));
    let catalog = catalog_json
        .map(crate::profiles::project_selection::loaded_catalog)
        .transpose()?;
    // STEP keeps its existing validation policy.
    let step_input = crate::InputFormat::detect(bytes) == crate::InputFormat::Step;
    body(ProjectSource {
        loaded: None,
        input,
        plate,
        profile: Some(ProfileInput {
            filename,
            composed: &composed.profile,
            raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            full_fff_config: None,
            load_names: Some(&load_names),
            retained_refresh: refresh.or_else(|| {
                catalog
                    .as_ref()
                    .map(|catalog| crate::profiles::ProjectPresetRefresh {
                        source: crate::profiles::project_refresh::RefreshSource::Catalog {
                            catalog,
                            skip_modified_gcodes: false,
                        },
                        policy: ProjectPresetPolicy::Cli { uptodate },
                        filename,
                        placement,
                        opened: None,
                    })
            }),
            placement,
            enable_timelapse: false,
        }),
        refresh: None,
        system_catalog: None,
        overrides,
        validate_print: !step_input,
        validate_post_process: input.has_embedded_3mf(),
        validate_config: true,
        validate_loaded_config: !step_input,
        skip_modified_gcodes: false,
        allow_mix_temp: false,
        cli: true,
        cli_mixed_filament_checks: true,
        orient,
        upward: None,
        sliced_plate: Some(sliced_plate),
        max_triangle_count: 0,
        custom_gcodes: None,
        downward: None,
        hub_ams: None,
        edits: &crate::plater::NO_EDITS,
    })
}
