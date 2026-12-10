use crate::{GenerationMetadata, ProcessedGCode, SliceError, SlicedPlate, SlicerContext};

use super::super::{ArchiveSource, ProjectSource, SavedArchiveConfig, slice_plate};
use super::{PlateInput, perimeters, prepare_plates, state};

pub(crate) fn slice_saved_archive_plates(
    mut source: ProjectSource<'_>,
    archive: SavedArchiveConfig,
    mut context: SlicerContext<'_>,
    mut complete: impl FnMut(u32, ProcessedGCode, SlicedPlate) -> Result<(), SliceError>,
) -> Result<(), SliceError> {
    let selected = source.plate;
    let overrides = source.overrides;
    overrides.validate_cli_config()?;
    source.custom_gcodes = context.custom_gcodes.take();
    let (project, preparation) = state::load_project_source(source)?;
    let project = crate::plater::initialize_slice_plates(project);
    let plates: Vec<_> = project
        .plates()
        .iter()
        .map(|plate| plate.id())
        .filter(|id| selected.is_none_or(|selected| selected == *id))
        .collect();
    if plates.is_empty() {
        return Err(SliceError::MissingProjectPlate(selected.unwrap_or(1)));
    }
    let applied = prepare_plates(
        project,
        (plates, selected.is_some(), None),
        (&preparation, overrides),
        &context,
        |_, _| {},
    )?;
    for (id, state, mut report) in applied {
        let processed = slice_plate(
            (GenerationMetadata::default(), false),
            &mut context,
            (Some(&mut report), None),
            Some(ArchiveSource::Saved(archive)),
            |_, context| {
                perimeters::prepare_post_layer_region_perimeters(
                    PlateInput::Applied(Box::new(state)),
                    context,
                )
            },
        )?;
        complete(id, processed, report)?;
    }
    Ok(())
}
