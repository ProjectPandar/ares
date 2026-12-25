use crate::SliceError;

use super::{
    PlateValidation, ProjectSliceState, load_project_source,
    prepare_loaded_project_slice_with_validation,
};

pub(in crate::project_slice) fn prepare_project_source(
    source: super::super::ProjectSource<'_>,
    cli_manual_filament_check: bool,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
    slicedata_load: Option<&crate::SliceDataLoad>,
) -> Result<ProjectSliceState, SliceError> {
    cancel.check()?;
    let mut validation = PlateValidation {
        print: source.validate_print,
        max_triangle_count: source.max_triangle_count,
        allow_mix_temp: source.allow_mix_temp,
        cli: source.cli,
        cli_mixed_filament_checks: source.cli_mixed_filament_checks,
        cli_manual_filament_check,
        fresh_plate_map_mode: source.uses_fresh_plate_map_mode(),
        skip_fresh_stl: source.input.skip_fresh_stl(),
        skip_objects: source.input.skip_objects().to_vec(),
        sliced_count: source.input.sliced_count(),
        ..Default::default()
    };
    let overrides = source.overrides;
    let loaded = load_project_source(source)?;
    cancel.check()?;
    validation.arranged_without_rotations = loaded.arranged_without_rotations;
    validation.sliced_count = loaded
        .project
        .cli_sliced_count
        .unwrap_or(validation.sliced_count);
    prepare_loaded_project_slice_with_validation(
        (loaded.project, loaded.fit_tower),
        (loaded.plate, None),
        validation,
        Some((&loaded.preparation, overrides)),
        (cancel, reuse_shared, slicedata_load),
    )
}
