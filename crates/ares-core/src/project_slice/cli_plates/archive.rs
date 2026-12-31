use crate::{GenerationMetadata, ProcessedGCode, SliceError, SlicedPlate, SlicerContext};

use super::super::{ArchiveSource, ProjectSource, SavedArchiveConfig, slice_plate};
use super::{
    CliPlateFailure, CliPlateFailureKind, PlateInput, perimeters, prepare_plates, profile_entry,
    state,
};

pub(crate) fn slice_saved_archive_plates<P>(
    source: ProjectSource<'_>,
    archive: SavedArchiveConfig,
    mut context: SlicerContext<'_>,
    placed: impl FnOnce(&crate::Project) -> Result<P, SliceError>,
    mut complete: impl FnMut(&P, u32, ProcessedGCode, SlicedPlate) -> Result<(), SliceError>,
) -> Result<P, CliPlateFailure> {
    let failure = |plate, report, error| CliPlateFailure {
        kind: CliPlateFailureKind::Slice(Box::new(error)),
        plate,
        report: Box::new(report),
    };
    let overrides = source.overrides;
    overrides.validate_cli_config()?;
    let skip_modified_gcodes = context.skip_modified_gcodes();
    let mut source = ProjectSource {
        validate_post_process: source.validate_post_process & context.normative_check(),
        skip_modified_gcodes,
        refresh: source
            .refresh
            .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes)),
        custom_gcodes: context.custom_gcodes.take(),
        orientation_diagnostic: context.orientation_diagnostic,
        ..source
    };
    let downward = context.downward.take();
    let selected_printer = source
        .profile
        .map(super::super::source::ProfileInput::printer_name);
    let bed_reduction = context.cli_bed_reduction();
    let saved_diagnostic = context.saved_project_diagnostic_callback();
    let mut loaded = match source.profile.take() {
        Some(mut profile) => {
            profile.enable_timelapse = context.enable_timelapse;
            profile.retained_refresh = profile
                .retained_refresh
                .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
            profile_entry::load_profile_slice(
                &mut source,
                profile,
                None,
                (false, None, false),
                (bed_reduction, saved_diagnostic),
            )?
        }
        None => state::load_project_source(source, bed_reduction, saved_diagnostic)?,
    };
    crate::downward::check_project(&loaded.project, loaded.plate, downward);
    let selected = loaded.plate;
    if let Some(plate) = selected {
        loaded.project.prepare_import_scope(Some(plate));
    }
    loaded.project = crate::plater::initialize_slice_plates(loaded.project);
    let placed = placed(&loaded.project)?;
    let plates: Vec<_> = loaded
        .project
        .plates()
        .iter()
        .map(|plate| plate.id())
        .filter(|id| selected.is_none_or(|selected| selected == *id))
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
        (plates, selected_printer),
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
        complete(&placed, id, processed, loaded_report.clone())
            .map_err(|error| failure(current, std::mem::take(&mut loaded_report), error))?;
    }
    Ok(placed)
}
