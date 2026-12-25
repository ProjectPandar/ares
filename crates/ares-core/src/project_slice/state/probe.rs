//! Byte-only cache preflight on a freshly loaded project copy.

use crate::SliceError;

use super::{PlateValidation, apply_plate, load_project_source};

pub(in crate::project_slice) fn probe_project_source(
    source: super::super::ProjectSource<'_>,
    cli_manual_filament_check: bool,
    cancel: &crate::CancelToken,
    slicedata_load: super::super::slicedata::load::SliceDataAccess<'_>,
) -> Result<(), SliceError> {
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
        ..Default::default()
    };
    let overrides = source.overrides;
    let loaded = load_project_source(source)?;
    cancel.check()?;
    validation.arranged_without_rotations = loaded.arranged_without_rotations;
    let project = crate::plater::initialize_slice_plates(loaded.project);
    let project = if loaded.fit_tower {
        crate::plater::fit_slice_wipe_tower(
            project,
            loaded.plate,
            Some((&loaded.preparation, overrides)),
        )?
    } else {
        project
    };
    apply_plate(
        project.select_plate(loaded.plate)?,
        (None, slicedata_load),
        validation,
        Some((&loaded.preparation, overrides)),
        |_| {},
    )?;
    Ok(())
}
