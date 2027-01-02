use crate::{
    Project, SavedProjectDiagnostic, SliceError, geometry::CoordinateScale,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

use super::super::looped_intersections::LoopedPrintObject;
use super::report::ReportConfig;

use super::{
    AppliedPlate, PlateValidation, load_project_source,
    prepare_loaded_project_plate_with_validation,
};

pub(crate) struct ProjectSliceState {
    pub(crate) project: Project,
    pub(crate) resolved: BoundedResolvedProjectConfig,
    pub(crate) config_block: Option<Vec<u8>>,
    pub(crate) scale: CoordinateScale,
    pub(crate) looped_objects: Vec<LoopedPrintObject>,
    pub(crate) validation_warnings: Vec<crate::ValidationWarning>,
    pub(crate) loaded: Option<super::super::slicedata::load::LoadedSlice>,
    pub(crate) report_config: ReportConfig,
}

pub(crate) struct LoadedSlice {
    pub(crate) project: Project,
    pub(crate) plate: Option<u32>,
    pub(crate) preparation: crate::options::flush_matrix::PreparationContext,
    pub(crate) arranged_without_rotations: bool,
    pub(crate) fit_tower: bool,
}

type BedReduction<'a> = Option<&'a dyn Fn([i32; 3], [i32; 3])>;
type SavedDiagnostic<'a> = Option<&'a dyn Fn(SavedProjectDiagnostic)>;

pub(in crate::project_slice) fn prepare_project_source(
    source: super::super::ProjectSource<'_>,
    (cli_manual_filament_check, reuse_shared, cli_precheck, placement_checks): (
        bool,
        bool,
        bool,
        bool,
    ),
    cancel: &crate::CancelToken,
    slicedata_load: super::super::slicedata::load::SliceDataAccess<'_>,
    (bed_reduction, report, saved_diagnostic, cli_plate_selection): (
        BedReduction<'_>,
        Option<&mut crate::SlicedPlate>,
        SavedDiagnostic<'_>,
        Option<i32>,
    ),
) -> Result<ProjectSliceState, SliceError> {
    let applied = prepare_project_plate(
        source,
        (cli_manual_filament_check, cli_precheck, placement_checks),
        cancel,
        slicedata_load,
        (bed_reduction, report, saved_diagnostic, cli_plate_selection),
    )?;
    applied.prepare(cancel, reuse_shared)
}

pub(in crate::project_slice) fn prepare_project_plate(
    source: super::super::ProjectSource<'_>,
    (cli_manual_filament_check, cli_precheck, placement_checks): (bool, bool, bool),
    cancel: &crate::CancelToken,
    slicedata_load: super::super::slicedata::load::SliceDataAccess<'_>,
    (bed_reduction, report, saved_diagnostic, cli_plate_selection): (
        BedReduction<'_>,
        Option<&mut crate::SlicedPlate>,
        SavedDiagnostic<'_>,
        Option<i32>,
    ),
) -> Result<AppliedPlate, SliceError> {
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
        cli_precheck,
        placement_checks,
        cli_selected_import: source.cli
            && matches!(
                source.input,
                super::super::ProjectInput::Bytes(_)
                    | super::super::ProjectInput::SavedCliBytes { .. }
            )
            && source.plate.is_some_and(|plate| plate > 0),
        ..Default::default()
    };
    let overrides = source.overrides;
    let loaded = load_project_source(
        source,
        (bed_reduction, saved_diagnostic, cli_plate_selection),
    )?;
    cancel.check()?;
    validation.arranged_without_rotations = loaded.arranged_without_rotations;
    prepare_loaded_project_plate_with_validation(
        (loaded.project, loaded.fit_tower),
        (loaded.plate, None),
        validation,
        (Some((&loaded.preparation, overrides)), report),
        (cancel, slicedata_load, saved_diagnostic),
    )
}
