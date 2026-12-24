use super::ArchiveReplacement;
use crate::{
    CliUpwardMachine, ConfigOverrides, GenerationMetadata, LoadSettingsSliceRequest,
    ProcessedGCode, SliceError, SlicedPlate, SlicerContext,
    profiles::{Placement, ProjectPresetRefresh, entry::load_settings::with_load_settings_source},
    project::LoadedProfileProject,
    project_slice::{
        ArchiveSource, ProjectInput, ProjectSource, SavedArchiveConfig, slice_source_with_archive,
    },
};

pub(super) fn slice(
    (input, loaded): (&[u8], Box<LoadedProfileProject>),
    (filename, crate::SavedSlicedReplacement { presets, uptodate }): ArchiveReplacement<'_>,
    (upward, refresh, plate, overrides): (
        Option<CliUpwardMachine<'_>>,
        Option<ProjectPresetRefresh<'_>>,
        Option<&mut SlicedPlate>,
        &ConfigOverrides,
    ),
    metadata: GenerationMetadata,
    overrides: &ConfigOverrides,
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    let embedded = loaded.embedded_raw().cloned();
    let orient = context.cli_orient;
    with_load_settings_source(
        (ProjectInput::Bytes(input), input, embedded.as_ref()),
        LoadSettingsSliceRequest {
            filename,
            catalog_json: None,
            loaded_sources: presets.loaded_sources,
            uptodate,
            settings: presets.settings,
            filaments: presets.filaments,
            plate: Some(1),
            overrides,
            placement: Placement::None,
            orient,
            sliced_plate: plate.unwrap_or(&mut SlicedPlate::default()),
        },
        refresh,
        true,
        |source| {
            slice_source_with_archive(
                ProjectSource {
                    filename: "",
                    loaded: Some(loaded),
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
