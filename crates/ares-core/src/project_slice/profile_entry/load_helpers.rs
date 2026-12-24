//! Profile-entry placement helpers shared with the load routes.

use crate::Project;

pub(crate) fn validate_profile_source(
    source: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::ProfileInput<'_>,
) -> Result<(), crate::SliceError> {
    let project = super::load_with_profile(source, profile)?;
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    crate::print::validate::validate_loaded_project(
        project,
        source.plate,
        Some(
            &profile
                .composed
                .settings()
                .project
                .preset
                .printer_settings_id
                .0,
        ),
    )
}

/// CLI loaded-settings input carrier: replacement bytes carrying the CLI
/// arrange decision when the direct route marked load placement.
pub(crate) fn cli_loaded_input<'a>(
    bytes: &'a [u8],
    mode: Option<(crate::CliArrangeMode, bool, Option<bool>, Option<bool>)>,
    skip_objects: &'a [i32],
    repetitions: i32,
) -> crate::project_slice::ProjectInput<'a> {
    match mode {
        Some((arrange, allow_rotations, allow_multicolor_oneplate, align_to_y_axis)) => {
            crate::project_slice::ProjectInput::ReplacementCliBytes {
                bytes,
                arrange,
                allow_rotations,
                allow_multicolor_oneplate,
                align_to_y_axis,
                plain_load: true,
                skip_objects,
                repetitions,
            }
        }
        None => crate::project_slice::ProjectInput::Bytes(bytes),
    }
}

pub(crate) fn saved_model(
    model: &crate::Project,
    selected: crate::project::SelectedProfile<'_>,
    source: &crate::project_slice::ProjectSource<'_>,
    upward_report: Option<&mut Vec<String>>,
    cli_bbl_3mf: bool,
) -> Result<
    (
        crate::Project,
        crate::options::flush_matrix::PreparationContext,
    ),
    crate::SliceError,
> {
    let preparation = crate::options::flush_matrix::PreparationContext::capture(
        &model.documents().project_settings_raw,
        source.overrides,
    )?;
    crate::Project::with_3mf_profiles(
        (model.copy_for_slice(), preparation),
        selected,
        source.overrides,
        (source.plate, source.edits),
        (upward_report, None, cli_bbl_3mf),
    )
}

pub(crate) fn load_and_place(
    project: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::source::ProfileInput<'_>,
) -> Result<crate::Project, crate::SliceError> {
    load_and_place_with_arrange_options(project, profile, (false, None, false, None))
}

pub(crate) fn load_and_place_with_arrange_options(
    project: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::source::ProfileInput<'_>,
    arrange: (bool, Option<bool>, bool, Option<bool>),
) -> Result<crate::Project, crate::SliceError> {
    super::load_and_place_with_preparation(project, profile, None, None, (project.orient, arrange))
        .map(|(loaded, _, _)| loaded)
}

pub(crate) fn arrange_cli_stl_for_profile(
    loaded: Project,
    profile: &crate::project_slice::source::ProfileInput<'_>,
    options: crate::project::assembly::AssemblyArrangeOptions,
    preparation: (
        &crate::options::flush_matrix::PreparationContext,
        &crate::ConfigOverrides,
    ),
) -> Result<(Project, bool), crate::SliceError> {
    if profile.full_fff_config.is_none() {
        crate::plater::arrange_cli_stl_with_options_prepared(loaded, options, preparation)
    } else {
        crate::plater::arrange_cli_stl_with_options(loaded, options)
    }
}

/// `BuildVolume::bed_center()` (`BuildVolume.hpp:83`): the printable-area
/// polygon's bounding-box center.
pub(crate) fn center_profile_project(project: &mut Project) {
    let bed = bed_center(&project.settings().printer.remaining.printable_area);
    project.center_instances_around_point(bed);
    project.drop_instances_to_ground();
}

pub(crate) fn bed_center(printable_area: &crate::Point2dList) -> [f64; 2] {
    let Some(first) = printable_area.0.first() else {
        return [0.0, 0.0];
    };
    let (min_x, max_x, min_y, max_y) = printable_area.0.iter().skip(1).fold(
        (first.x, first.x, first.y, first.y),
        |(min_x, max_x, min_y, max_y), point| {
            (
                min_x.min(point.x),
                max_x.max(point.x),
                min_y.min(point.y),
                max_y.max(point.y),
            )
        },
    );
    [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5]
}

/// Loads with profiles and applies placement without slicing — the exact
/// load+placement prefix of `prepare_profile_slice`.
pub(crate) fn load_and_place_with_preparation(
    project: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    loaded: Option<Box<crate::project::LoadedProfileProject>>,
    (
        orient_before_placement,
        (allow_rotations, align_to_y_axis, avoid_extrusion_cali_region, allow_multicolor_oneplate),
    ): (bool, (bool, Option<bool>, bool, Option<bool>)),
) -> Result<
    (
        crate::Project,
        crate::options::flush_matrix::PreparationContext,
        bool,
    ),
    crate::SliceError,
> {
    let (mut loaded, preparation) =
        super::load_with_profile_preparation(project, profile, upward_report, loaded)?;
    let mut arranged_without_rotations = false;
    if orient_before_placement {
        crate::plater::apply_cli_orientation(&mut loaded, project.plate)?;
    }
    if profile.placement == crate::profiles::Placement::Center {
        let bed = bed_center(&profile.composed.settings().printer.remaining.printable_area);
        loaded.center_instances_around_point(bed);
        loaded.drop_instances_to_ground();
    } else if profile.placement == crate::profiles::Placement::Arrange
        && matches!(
            project.input,
            crate::project_slice::ProjectInput::ImportedStl(_)
                | crate::project_slice::ProjectInput::ImportedObj(_)
        )
    {
        let (arranged, without_rotations) = arrange_cli_stl_for_profile(
            loaded,
            &profile,
            crate::project::assembly::AssemblyArrangeOptions {
                allow_rotations,
                align_to_y_axis,
                avoid_extrusion_cali_region,
                allow_multicolor_oneplate,
            },
            (&preparation, project.overrides),
        )?;
        loaded = arranged;
        arranged_without_rotations = without_rotations;
    }
    Ok((loaded, preparation, arranged_without_rotations))
}
