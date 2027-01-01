//! Adapter orchestration of `Print.hpp:911,935`: apply once, validate, process.
use super::source::CliUpwardMachine;
use super::{
    ArchiveSource, ProjectSource, SavedArchiveConfig, slice_source, slice_source_with_archive,
    slice_source_with_custom_gcodes,
};
use crate::{
    ConfigOverrides, GenerationMetadata, SliceError, SlicerContext, gcode_processor::ProcessedGCode,
};

mod post_process;
mod replacement;
pub(crate) use post_process::{embedded_post_process_nonempty, validate_post_process};
type ArchiveReplacement<'a> = (&'a str, crate::SavedSlicedReplacement<'a>);

/// CLI report-aware entry: early errors leave the caller's empty report
/// untouched; later errors preserve the snapshot committed by project state.
pub struct CliProjectSliceRequest<'a> {
    pub plate: Option<u32>,
    pub overrides: &'a ConfigOverrides,
    pub record_moves: bool,
    pub orient: bool,
    pub upward: CliUpwardMachine<'a>,
    /// Filled with the plate's success report values (`crate::SlicedPlate`).
    pub sliced_plate: &'a mut crate::SlicedPlate,
}

pub async fn slice_cli_project_plate_validated(
    input: impl AsRef<[u8]>,
    request: CliProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_cli_project_plate_validated_with_catalog(input, request, metadata, None, context).await
}

pub async fn slice_cli_project_plate_validated_with_catalog(
    input: impl AsRef<[u8]>,
    request: CliProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    system_catalog: Option<&crate::PresetCatalogHandle>,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_cli_project(
        (input.as_ref(), None),
        request,
        metadata,
        (system_catalog, None),
        context,
    )
}

pub async fn slice_cli_project_plate_with_refresh(
    input: impl AsRef<[u8]>,
    request: CliProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    refresh: &crate::NativeRefreshPresets,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_cli_project(
        (input.as_ref(), None),
        request,
        metadata,
        (None, Some(refresh)),
        context,
    )
}

impl crate::CliPresetProject {
    pub fn slice_project(
        self,
        request: CliProjectSliceRequest<'_>,
        metadata: GenerationMetadata,
        presets: (
            Option<&crate::PresetCatalogHandle>,
            Option<&crate::NativeRefreshPresets>,
        ),
        context: SlicerContext<'_>,
    ) -> Result<ProcessedGCode, SliceError> {
        let (input, loaded) = self.into_parts();
        slice_cli_project(
            (input.as_slice(), loaded),
            request,
            metadata,
            presets,
            context,
        )
    }
}

fn slice_cli_project(
    input: (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    request: CliProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    presets: (
        Option<&crate::PresetCatalogHandle>,
        Option<&crate::NativeRefreshPresets>,
    ),
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let mut gcode = Vec::new();
    let streamed = super::streaming::slice_cli_project_to_sink(
        input,
        request,
        (metadata, presets),
        context,
        &mut gcode,
    )?;
    Ok(streamed.into_processed(gcode))
}

pub struct DirectProjectSliceRequest<'a> {
    pub plate: Option<u32>,
    pub overrides: &'a ConfigOverrides,
    pub system_catalog: Option<&'a crate::PresetCatalogHandle>,
}

pub async fn slice_project_plate_validated(
    input: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    slice_project_plate_validated_with_catalog(
        input,
        DirectProjectSliceRequest {
            plate,
            overrides,
            system_catalog: None,
        },
        metadata,
        context,
    )
    .await
}

pub async fn slice_project_plate_validated_with_catalog(
    input: impl AsRef<[u8]>,
    request: DirectProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let DirectProjectSliceRequest {
        plate,
        overrides,
        system_catalog,
    } = request;
    overrides.validate_cli_config()?;
    let input = super::ProjectInput::Bytes(input.as_ref());
    slice_source(
        ProjectSource {
            filename: "",
            loaded: None,
            input,
            plate,
            profile: None,
            refresh: None,
            system_catalog,
            overrides,
            validate_print: true,
            validate_post_process: input.has_embedded_3mf(),
            allow_mix_temp: context.allow_mix_temp(),
            cli: true,
            cli_mixed_filament_checks: false,
            validate_config: true,
            validate_loaded_config: true,
            stop_after_validation: false,
            skip_modified_gcodes: false,
            orient: false,
            transforms: context.cli_saved_transforms().to_vec(),
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
            orientation_diagnostic: None,
        },
        metadata,
        false,
        context,
    )
    .map(|output| output.gcode)
}

pub async fn slice_project_plate_processed_validated(
    input: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_project_plate_processed_validated_with_catalog(
        input,
        DirectProjectSliceRequest {
            plate,
            overrides,
            system_catalog: None,
        },
        metadata,
        context,
    )
    .await
}

pub async fn slice_project_plate_processed_validated_with_catalog(
    input: impl AsRef<[u8]>,
    request: DirectProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_project_plate_processed_validated_with_custom_gcodes(input, request, metadata, context)
        .await
        .map(|(output, _)| output)
}

pub async fn slice_project_plate_processed_validated_with_custom_gcodes(
    input: impl AsRef<[u8]>,
    request: DirectProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<(ProcessedGCode, Vec<crate::gcode_processor::CustomGCodeItem>), SliceError> {
    let DirectProjectSliceRequest {
        plate,
        overrides,
        system_catalog,
    } = request;
    overrides.validate_cli_config()?;
    let input = super::ProjectInput::Bytes(input.as_ref());
    slice_source_with_custom_gcodes(
        ProjectSource {
            filename: "",
            loaded: None,
            input,
            plate,
            profile: None,
            refresh: None,
            system_catalog,
            overrides,
            validate_print: true,
            validate_post_process: input.has_embedded_3mf(),
            allow_mix_temp: context.allow_mix_temp(),
            cli: true,
            cli_mixed_filament_checks: false,
            validate_config: true,
            validate_loaded_config: true,
            stop_after_validation: false,
            skip_modified_gcodes: false,
            orient: false,
            transforms: context.cli_saved_transforms().to_vec(),
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
            orientation_diagnostic: None,
        },
        metadata,
        true,
        context,
    )
}

pub async fn slice_project_plate_with_archive(
    input: impl AsRef<[u8]>,
    metadata: GenerationMetadata,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let source = ArchiveSource::saved(SavedArchiveConfig::Secure);
    slice_project_plate_with_archive_loaded(
        (super::ProjectInput::Bytes(input.as_ref()), None, source),
        metadata,
        DirectProjectSliceRequest {
            plate,
            overrides,
            system_catalog: None,
        },
        (None, None),
        (context, None),
    )
}

pub(crate) fn slice_loaded_project_plate_with_archive(
    (input, loaded, archive_config, plate_members): (
        &[u8],
        Box<crate::project::LoadedProfileProject>,
        SavedArchiveConfig,
        bool,
    ),
    metadata: GenerationMetadata,
    mut request: DirectProjectSliceRequest<'_>,
    (upward, refresh, replacement): (
        Option<CliUpwardMachine<'_>>,
        Option<crate::profiles::ProjectPresetRefresh<'_>>,
        Option<ArchiveReplacement<'_>>,
    ),
    (context, sliced_plate): (SlicerContext<'_>, Option<&mut crate::SlicedPlate>),
) -> Result<ProcessedGCode, SliceError> {
    let is_bbl = loaded.is_bbl_family_3mf();
    let refresh = refresh.filter(|_| is_bbl);
    if let Some(replacement) = replacement {
        let args = (upward, refresh, &request, sliced_plate);
        return replacement::slice((input, loaded), replacement, args, metadata, context);
    }
    let config = match (archive_config, refresh) {
        (SavedArchiveConfig::Cli, Some(_)) => SavedArchiveConfig::CliRefreshed,
        (config, _) => config,
    };
    request.system_catalog = request
        .system_catalog
        .filter(|_| is_bbl && refresh.is_none());
    let input = super::ProjectInput::SavedCliBytes {
        bytes: input,
        placement: context
            .cli_placement()
            .filter(|_| loaded.project().plates().len() == 1),
        arrange: context.cli_arrange,
        allow_rotations: context.cli_arrange_rotations,
        allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
        align_to_y_axis: context.cli_align_to_y_axis,
        ensure_on_bed: context.cli_ensure_on_bed,
        skip_objects: context.cli_skip_objects,
        repetitions: context.cli_repetitions,
    };
    let source = ArchiveSource::Saved {
        config,
        plate_members,
    };
    slice_project_plate_with_archive_loaded(
        (input, Some(loaded), source),
        metadata,
        request,
        (upward, refresh),
        (context, sliced_plate),
    )
}

fn slice_project_plate_with_archive_loaded(
    (input, loaded, source): (
        super::ProjectInput<'_>,
        Option<Box<crate::project::LoadedProfileProject>>,
        ArchiveSource,
    ),
    metadata: GenerationMetadata,
    request: DirectProjectSliceRequest<'_>,
    (upward, refresh): (
        Option<CliUpwardMachine<'_>>,
        Option<crate::profiles::ProjectPresetRefresh<'_>>,
    ),
    (context, sliced_plate): (SlicerContext<'_>, Option<&mut crate::SlicedPlate>),
) -> Result<ProcessedGCode, SliceError> {
    request.overrides.validate_cli_config()?;
    slice_source_with_archive(
        ProjectSource {
            filename: "",
            loaded,
            input,
            plate: request.plate,
            profile: None,
            refresh,
            system_catalog: request.system_catalog,
            overrides: request.overrides,
            validate_print: true,
            validate_post_process: input.has_embedded_3mf(),
            validate_config: true,
            validate_loaded_config: true,
            stop_after_validation: context.cli_stop_after_validation,
            skip_modified_gcodes: false,
            allow_mix_temp: context.allow_mix_temp(),
            cli: true,
            cli_mixed_filament_checks: true,
            orient: context.cli_orient,
            transforms: context.cli_saved_transforms().to_vec(),
            upward,
            sliced_plate,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
            orientation_diagnostic: None,
        },
        metadata,
        false,
        context,
        Some(source),
    )
}
