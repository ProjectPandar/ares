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
mod assembly;
mod compose;
pub use assembly::{export_assembly_3mf, export_assembly_stls, slice_assembly};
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
        |source| compose::export_stl_settings_project(&source, has_presets),
    )
}

/// Export settings for CLI STL/OBJ/AMF models after placement/composition (`--export-settings`).
pub fn export_cli_stl_settings(
    models: Vec<crate::CliModel>,
    filename: &str,
    presets: LoadSettingsRequest<'_>,
    (placement, orient, arrange): (Placement, bool, (bool, Option<bool>)),
    transforms: &[crate::CliSavedProjectTransform],
) -> Result<Vec<u8>, SliceError> {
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
        placement,
        orient,
        sliced_plate: &mut Default::default(),
    };
    let project = crate::Project::from_cli_models(models);
    with_load_settings_source(
        (ProjectInput::Model(&project), &[], None),
        request,
        None,
        false,
        |mut source| {
            source.transforms = transforms.to_vec();
            compose::export_cli_stl_settings_project(&source, has_presets, arrange)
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
    .map_err(public_preset_wire_error)
}

fn public_preset_wire_error(error: SliceError) -> SliceError {
    match error {
        SliceError::InvalidPresetFile(crate::PresetFileFailure::PresetOption(
            crate::PresetOptionFailure {
                key,
                error: crate::options::LexicalError::Invalid(reason),
                ..
            },
        )) if key.is_empty() => SliceError::InvalidInput(reason),
        other => other,
    }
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
                    allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
                    align_to_y_axis: context.cli_align_to_y_axis,
                    plain_load: true,
                    ensure_on_bed: context.cli_ensure_on_bed,
                    skip_objects: context.cli_skip_objects,
                    repetitions: context.cli_repetitions,
                }
            } else if context.cli_arrange.forced() {
                ProjectInput::ReplacementCliBytes {
                    bytes: input,
                    arrange: crate::CliArrangeMode::Force,
                    allow_rotations: context.cli_arrange_rotations,
                    allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
                    align_to_y_axis: context.cli_align_to_y_axis,
                    plain_load: false,
                    ensure_on_bed: context.cli_ensure_on_bed,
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
            source.transforms = context.cli_saved_transforms().to_vec();
            slice_source(
                ProjectSource { loaded, ..source },
                metadata,
                record_moves,
                context,
            )
        },
    )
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
    let arrange_disabled = context.cli_arrange.disabled();
    let mut processed = with_load_settings_source(
        (ProjectInput::ImportedStl(model), &[], None),
        request,
        None,
        false,
        |mut source| {
            source.transforms = context.cli_saved_transforms().to_vec();
            slice_source_with_archive(
                source,
                metadata,
                false,
                context,
                Some(ArchiveSource::DirectStl),
            )
        },
    )?;
    if arrange_disabled && let Some(archive) = processed.archive.as_mut() {
        // With arrange disabled no arrange step assigns plate members:
        // load_from_3mf_structure is not called without plate data
        // (OrcaSlicer.cpp:4699), so no instance is on a plate and the
        // exported plate has no <model_instance>.
        archive.plate_instances.clear();
    }
    Ok(processed)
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
        |mut source| {
            source.transforms = context.cli_saved_transforms().to_vec();
            slice_source(source, metadata, record_moves, context)
        },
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
        |mut source| {
            source.transforms = context.cli_saved_transforms().to_vec();
            slice_source(source, metadata, record_moves, context)
        },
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
    let format = input.format();
    let (composed, load_names) =
        compose_project_load_settings((format, bytes, embedded_raw), &request, overlay)?;
    // A retained system catalog can supply missing options without --uptodate.
    let refresh = refresh.map(|refresh| refresh.with_cli_uptodate(uptodate));
    let catalog = catalog_json
        .map(crate::profiles::project_selection::loaded_catalog)
        .transpose()?;
    // STEP keeps its existing validation policy.
    let step_input = format == crate::InputFormat::Step;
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
        transforms: Vec::new(),
        upward: None,
        sliced_plate: Some(sliced_plate),
        max_triangle_count: 0,
        custom_gcodes: None,
        downward: None,
        hub_ams: None,
        edits: &crate::plater::NO_EDITS,
    })
}
