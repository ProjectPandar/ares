use crate::{
    GenerationMetadata, SliceError, SlicerContext,
    gcode_processor::{CustomGCodeItem, ProcessedGCode},
    project_slice::{ProjectInput, ProjectSource, slice_source_with_custom_gcodes},
};

use super::{Composition, ProfileRequest, ProfileSliceRequest, with_profile_source};

/// Validated profile slice entry returning both the processed G-code and the
/// sliced plate's custom G-code records (`GCodeViewer.cpp:4477-4546`).
pub async fn slice_with_profiles_processed_validated_with_custom_gcodes<'a>(
    input: impl AsRef<[u8]>,
    request: impl ProfileRequest<'a>,
    metadata: GenerationMetadata,
    context: SlicerContext<'_>,
) -> Result<(ProcessedGCode, Vec<CustomGCodeItem>), SliceError> {
    slice_validated_profile_source_with_custom_gcodes(
        (input.as_ref(), None),
        (request.request(), request.composition()),
        metadata,
        (true, false, None, None),
        context,
    )
}

pub(super) fn slice_validated_profile_source(
    input: (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
    request: (ProfileSliceRequest<'_>, Composition),
    metadata: GenerationMetadata,
    options: (
        bool,
        bool,
        Option<&mut crate::SlicedPlate>,
        Option<crate::CliUpwardMachine<'_>>,
    ),
    context: SlicerContext<'_>,
) -> Result<ProcessedGCode, SliceError> {
    slice_validated_profile_source_with_custom_gcodes(input, request, metadata, options, context)
        .map(|(output, _)| output)
}

fn slice_validated_profile_source_with_custom_gcodes(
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
) -> Result<(ProcessedGCode, Vec<CustomGCodeItem>), SliceError> {
    request.overrides.validate_cli_config()?;
    let saved_input = context.cli_placement().map(|placement| {
        ProjectInput::saved_cli_bytes(input, &context, Some(placement), context.cli_arrange)
    });
    with_profile_source(input, request, composition, |source| {
        let input = if source.refresh.is_some() {
            saved_input.unwrap_or(source.input)
        } else {
            source.input
        };
        let source = ProjectSource {
            loaded,
            input,
            max_triangle_count: 0,
            orient,
            sliced_plate,
            upward,
            validate_print: true,
            validate_post_process: input.has_embedded_3mf(),
            validate_loaded_config: true,
            refresh: source
                .refresh
                .map(|refresh| refresh.with_skip_modified_gcodes(context.skip_modified_gcodes())),
            ..source
        };
        slice_source_with_custom_gcodes(source, metadata, record_moves, context)
    })
}
