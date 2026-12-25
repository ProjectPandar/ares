//! Streaming `GCodeSink` entry points mirroring `project_slice` and `validated`
//! (`GCode.cpp:2850-3060`, `GCodeProcessor.cpp:859-898`).

use super::{
    CliProjectSliceRequest, DirectProjectSliceRequest, ProjectInput, ProjectSource,
    slice_source_to_sink,
};
use crate::{GCodeSink, GenerationMetadata, SliceError, SlicerContext, StreamedGCode};

/// Validates a CLI byte-only slicedata payload against a fresh load of one plate.
pub fn probe_slicedata_load(
    (input, filename): (&[u8], &str),
    (allow_newer_file, repair, plate, overrides, orient): (
        bool,
        bool,
        Option<u32>,
        &crate::ConfigOverrides,
        bool,
    ),
    (system_catalog, refresh): (
        Option<&crate::PresetCatalogHandle>,
        Option<&crate::NativeRefreshPresets>,
    ),
    context: SlicerContext<'_>,
) -> Result<(), SliceError> {
    let mut project =
        crate::CliPresetProject::open_3mf(input.to_vec(), allow_newer_file, filename)?;
    if repair {
        project.repair_volumes()?;
    }
    let (input, loaded) = project.into_parts();
    let input = input.as_slice();
    let source_input = match refresh {
        None => ProjectInput::SavedCliBytes {
            bytes: input,
            placement: context.cli_placement(),
            arrange: context.cli_arrange,
            allow_rotations: context.cli_arrange_rotations,
            allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
            align_to_y_axis: context.cli_align_to_y_axis,
            transforms: context.cli_saved_transforms,
            ensure_on_bed: context.cli_ensure_on_bed,
            skip_objects: context.cli_skip_objects,
            repetitions: context.cli_repetitions,
        },
        Some(_) => ProjectInput::Bytes(input),
    };
    let validate_post_process = source_input.has_embedded_3mf();
    super::state::probe_project_source(
        ProjectSource {
            filename: "",
            loaded,
            input: source_input,
            plate,
            profile: None,
            refresh: refresh.map(|presets| {
                crate::profiles::ProjectPresetRefresh::native_cli_slice(
                    presets,
                    context.skip_modified_gcodes(),
                    plate,
                    context.enable_timelapse,
                )
            }),
            overrides,
            validate_print: true,
            validate_post_process,
            allow_mix_temp: false,
            cli: true,
            cli_mixed_filament_checks: true,
            validate_config: true,
            validate_loaded_config: true,
            skip_modified_gcodes: false,
            orient,
            upward: None,
            sliced_plate: None,
            system_catalog,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
            orientation_diagnostic: None,
        },
        context.cli_manual_filament_check,
        context.cancel_ref(),
        context.slicedata_load.as_ref(),
    )
}

/// Slices one plate of a 3MF project and streams finalized G-code chunks into
/// `sink` (`GCode.cpp:do_export`).
pub async fn slice_project_plate_to_sink(
    project: impl AsRef<[u8]>,
    request: DirectProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    slice_project_plate_to_sink_inner(
        project.as_ref(),
        request,
        (metadata, false, false),
        context,
        sink,
    )
}

/// Slices one plate with move recording enabled and streams finalized G-code
/// chunks into `sink` while returning the exact [`crate::GCodeProcessorResult`].
pub async fn slice_project_plate_processed_to_sink(
    project: impl AsRef<[u8]>,
    request: DirectProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    slice_project_plate_to_sink_inner(
        project.as_ref(),
        request,
        (metadata, true, false),
        context,
        sink,
    )
}

/// Validated streaming counterpart to [`crate::slice_project_plate_validated`].
pub async fn slice_project_plate_validated_to_sink(
    input: impl AsRef<[u8]>,
    request: DirectProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    request.overrides.validate_cli_config()?;
    slice_project_plate_to_sink_inner(
        input.as_ref(),
        request,
        (metadata, false, true),
        context,
        sink,
    )
}

/// CLI report-aware streaming counterpart to
/// [`crate::slice_cli_project_plate_validated`].
pub async fn slice_cli_project_plate_validated_to_sink(
    input: impl AsRef<[u8]>,
    request: CliProjectSliceRequest<'_>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    slice_cli_project_plate_validated_with_catalog_to_sink(
        input,
        request,
        (metadata, None),
        context,
        sink,
    )
    .await
}

/// CLI report-aware streaming counterpart to
/// [`crate::slice_cli_project_plate_validated_with_catalog`].
pub async fn slice_cli_project_plate_validated_with_catalog_to_sink(
    input: impl AsRef<[u8]>,
    request: CliProjectSliceRequest<'_>,
    (metadata, system_catalog): (GenerationMetadata, Option<&crate::PresetCatalogHandle>),
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    slice_cli_project_to_sink(
        (input.as_ref(), None),
        request,
        (metadata, (system_catalog, None)),
        context,
        sink,
    )
}

impl crate::CliPresetProject {
    /// Streams finalized G-code chunks directly into `sink` using the
    /// already-opened 3MF archive.
    pub fn slice_project_to_sink(
        self,
        request: CliProjectSliceRequest<'_>,
        metadata_and_presets: (
            GenerationMetadata,
            (
                Option<&crate::PresetCatalogHandle>,
                Option<&crate::NativeRefreshPresets>,
            ),
        ),
        context: SlicerContext<'_>,
        sink: &mut dyn GCodeSink,
    ) -> Result<StreamedGCode, SliceError> {
        let (input, loaded) = self.into_parts();
        slice_cli_project_to_sink(
            (input.as_slice(), loaded),
            request,
            metadata_and_presets,
            context,
            sink,
        )
    }
}

pub(super) fn slice_cli_project_to_sink(
    (input, loaded): (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    request: CliProjectSliceRequest<'_>,
    (metadata, (system_catalog, refresh)): (
        GenerationMetadata,
        (
            Option<&crate::PresetCatalogHandle>,
            Option<&crate::NativeRefreshPresets>,
        ),
    ),
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    let CliProjectSliceRequest {
        plate,
        overrides,
        record_moves,
        orient,
        upward,
        sliced_plate,
    } = request;
    upward.report.clear();
    overrides.validate_cli_config()?;
    let input = match refresh {
        None => ProjectInput::SavedCliBytes {
            bytes: input,
            placement: context.cli_placement(),
            arrange: context.cli_arrange,
            allow_rotations: context.cli_arrange_rotations,
            allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
            align_to_y_axis: context.cli_align_to_y_axis,
            transforms: context.cli_saved_transforms,
            ensure_on_bed: context.cli_ensure_on_bed,
            skip_objects: context.cli_skip_objects,
            repetitions: context.cli_repetitions,
        },
        // OrcaSlicer.cpp:4713,5051–5066: force arrangement uses the refreshed grid.
        Some(_)
            if context.cli_arrange.forced()
                && loaded
                    .as_deref()
                    .is_some_and(crate::project::LoadedProfileProject::is_bbl_family_3mf) =>
        {
            ProjectInput::SavedCliBytes {
                bytes: input,
                placement: None,
                arrange: crate::CliArrangeMode::Force,
                allow_rotations: context.cli_arrange_rotations,
                allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
                align_to_y_axis: context.cli_align_to_y_axis,
                transforms: context.cli_saved_transforms(),
                ensure_on_bed: context.cli_ensure_on_bed,
                skip_objects: context.cli_skip_objects,
                repetitions: context.cli_repetitions,
            }
        }
        Some(_) => ProjectInput::SavedCliBytes {
            bytes: input,
            placement: context.cli_placement(),
            arrange: context.cli_arrange,
            allow_rotations: context.cli_arrange_rotations,
            allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
            align_to_y_axis: context.cli_align_to_y_axis,
            transforms: context.cli_saved_transforms(),
            ensure_on_bed: context.cli_ensure_on_bed,
            skip_objects: context.cli_skip_objects,
            repetitions: context.cli_repetitions,
        },
    };
    slice_source_to_sink(
        ProjectSource {
            filename: "",
            loaded,
            input,
            plate,
            profile: None,
            refresh: refresh.map(|presets| {
                crate::profiles::ProjectPresetRefresh::native_cli_slice(
                    presets,
                    context.skip_modified_gcodes(),
                    plate,
                    context.enable_timelapse,
                )
            }),
            overrides,
            validate_print: true,
            validate_post_process: input.has_embedded_3mf(),
            allow_mix_temp: false,
            cli: true,
            cli_mixed_filament_checks: true,
            validate_config: true,
            validate_loaded_config: true,
            skip_modified_gcodes: false,
            orient,
            upward: Some(upward),
            sliced_plate: Some(sliced_plate),
            system_catalog,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
            orientation_diagnostic: None,
        },
        (metadata, record_moves),
        context,
        sink,
    )
}

pub(super) fn slice_project_plate_to_sink_inner(
    input: &[u8],
    request: DirectProjectSliceRequest<'_>,
    (metadata, record_moves, validated): (GenerationMetadata, bool, bool),
    context: SlicerContext<'_>,
    sink: &mut dyn GCodeSink,
) -> Result<StreamedGCode, SliceError> {
    let DirectProjectSliceRequest {
        plate,
        overrides,
        system_catalog,
    } = request;
    let input = ProjectInput::Bytes(input);
    slice_source_to_sink(
        ProjectSource {
            filename: "",
            loaded: None,
            input,
            plate,
            profile: None,
            refresh: None,
            system_catalog,
            overrides,
            validate_print: validated,
            validate_post_process: validated && input.has_embedded_3mf(),
            allow_mix_temp: false,
            cli: true,
            cli_mixed_filament_checks: false,
            validate_config: true,
            validate_loaded_config: validated,
            skip_modified_gcodes: false,
            orient: false,
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
            orientation_diagnostic: None,
        },
        (metadata, record_moves),
        context,
        sink,
    )
}
