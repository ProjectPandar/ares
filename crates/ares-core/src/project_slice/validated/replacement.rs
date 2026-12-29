use super::ArchiveReplacement;
use crate::{
    CliUpwardMachine, GenerationMetadata, LoadSettingsSliceRequest, ProcessedGCode, SliceError,
    SlicedPlate, SlicerContext,
    profiles::{Placement, ProjectPresetRefresh, entry::load_settings::with_load_settings_source},
    project::LoadedProfileProject,
    project_slice::{
        ArchiveSource, ProjectInput, ProjectSource, SavedArchiveConfig, slice_source_with_archive,
    },
};

pub(super) fn slice(
    (input, loaded): (&[u8], Box<LoadedProfileProject>),
    (filename, crate::SavedSlicedReplacement { presets, uptodate }): ArchiveReplacement<'_>,
    (upward, refresh, request, report): (
        Option<CliUpwardMachine<'_>>,
        Option<ProjectPresetRefresh<'_>>,
        &super::DirectProjectSliceRequest<'_>,
        Option<&mut SlicedPlate>,
    ),
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let embedded = loaded.embedded_raw().cloned();
    let orient = context.cli_orient;
    with_load_settings_source(
        (
            ProjectInput::ReplacementCliBytes {
                bytes: input,
                arrange: context.cli_arrange,
                allow_rotations: context.cli_arrange_rotations,
                allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
                align_to_y_axis: context.cli_align_to_y_axis,
                plain_load: context.cli_load_placement,
                ensure_on_bed: context.cli_ensure_on_bed,
                skip_objects: context.cli_skip_objects,
                repetitions: context.cli_repetitions,
            },
            input,
            embedded.as_ref(),
        ),
        LoadSettingsSliceRequest {
            filename,
            catalog_json: None,
            loaded_sources: presets.loaded_sources,
            uptodate,
            settings: presets.settings,
            filaments: presets.filaments,
            plate: request.plate,
            overrides: request.overrides,
            placement: Placement::None,
            orient,
            sliced_plate: report.unwrap_or(&mut SlicedPlate::default()),
        },
        refresh,
        true,
        |source| {
            slice_source_with_archive(
                ProjectSource {
                    filename: "",
                    transforms: context.cli_saved_transforms().to_vec(),
                    loaded: Some(loaded),
                    stop_after_validation: context.cli_stop_after_validation,
                    upward,
                    ..source
                },
                metadata,
                false,
                context,
                Some(ArchiveSource::saved(SavedArchiveConfig::CliRefreshed)),
            )
        },
    )
}
