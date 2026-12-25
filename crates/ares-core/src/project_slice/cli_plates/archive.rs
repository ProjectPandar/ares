use crate::{
    GenerationMetadata, ProcessedGCode, SliceError, SlicedPlate, SlicerContext, Transform3d,
};

use super::super::{ArchiveSource, ProjectSource, SavedArchiveConfig, slice_plate};
use super::{CliPlateFailure, CliPlateFailureKind, PlateInput, perimeters, prepare_plates, state};

/// The id of a sliced object and the transforms of its instances, on and off the plates.
pub(crate) type PlacedObject = (u32, Vec<Transform3d>);

pub(crate) fn slice_saved_archive_plates(
    mut source: ProjectSource<'_>,
    archive: SavedArchiveConfig,
    mut context: SlicerContext<'_>,
    mut complete: impl FnMut(
        (u32, &[PlacedObject]),
        ProcessedGCode,
        SlicedPlate,
    ) -> Result<(), SliceError>,
) -> Result<(), CliPlateFailure> {
    let failure = |plate, report, error| CliPlateFailure {
        kind: CliPlateFailureKind::Slice(Box::new(error)),
        plate,
        report: Box::new(report),
    };
    let overrides = source.overrides;
    overrides.validate_cli_config()?;
    source.custom_gcodes = context.custom_gcodes.take();
    let mut loaded = state::load_project_source(source)?;
    let selected = loaded.plate;
    loaded.project = crate::plater::initialize_slice_plates(loaded.project);
    let plates: Vec<_> = loaded
        .project
        .plates()
        .iter()
        .map(|plate| plate.id())
        .filter(|id| selected.is_none_or(|selected| selected == *id))
        .collect();
    let placed: Vec<PlacedObject> = loaded
        .project
        .objects()
        .iter()
        .map(|object| {
            let transforms = object
                .instances()
                .iter()
                .map(crate::ProjectInstance::transform);
            (object.id(), transforms.collect())
        })
        .collect();
    if plates.is_empty() {
        let missing = selected.unwrap_or(1);
        return Err(failure(
            missing,
            SlicedPlate::default(),
            SliceError::MissingProjectPlate(missing),
        ));
    }
    let mut current = selected.unwrap_or(1);
    let mut loaded_report = SlicedPlate::default();
    let applied = prepare_plates(
        loaded,
        (plates, None),
        overrides,
        &context,
        |plate, report| {
            current = plate;
            if let Some(report) = report {
                loaded_report.clone_from(report);
            }
        },
    )
    .map_err(|error| failure(current, std::mem::take(&mut loaded_report), error))?;
    for (id, state, mut report) in applied {
        current = id;
        let result = slice_plate(
            (GenerationMetadata::default(), false),
            &mut context,
            (Some(&mut report), None),
            Some(ArchiveSource::saved(archive)),
            |_, context| {
                perimeters::prepare_post_layer_region_perimeters(
                    PlateInput::Applied(Box::new(state)),
                    context,
                )
            },
        );
        loaded_report = report;
        let processed =
            result.map_err(|error| failure(current, std::mem::take(&mut loaded_report), error))?;
        complete((id, &placed), processed, loaded_report.clone())
            .map_err(|error| failure(current, std::mem::take(&mut loaded_report), error))?;
    }
    Ok(())
}
