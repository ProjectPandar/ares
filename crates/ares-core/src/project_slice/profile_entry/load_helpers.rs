//! Profile-entry placement helpers shared with the load routes.

use crate::{Project, project_slice::state::prints_by_object};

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
    ensure_on_bed: bool,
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
                ensure_on_bed,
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
        model.documents().bbl_family_3mf,
    )?;
    crate::Project::with_3mf_profiles(
        (model.copy_for_slice(), preparation),
        selected,
        source.overrides,
        (source.plate, source.edits),
        (upward_report, None),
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
    super::load_and_place_with_preparation(
        project,
        profile,
        None,
        None,
        ((project.orient, false), arrange),
    )
    .map(|(loaded, _, _)| loaded)
}

pub(crate) fn load_and_place_export_models(
    project: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::source::ProfileInput<'_>,
    arrange: (bool, Option<bool>, bool, Option<bool>),
) -> Result<crate::Project, crate::SliceError> {
    super::load_and_place_with_preparation(
        project,
        profile,
        None,
        None,
        ((project.orient, true), arrange),
    )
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

pub(super) fn arrange_profile_loaded(
    mut loaded: Project,
    project: &crate::project_slice::ProjectSource<'_>,
    profile: &crate::project_slice::ProfileInput<'_>,
    preparation: &crate::options::flush_matrix::PreparationContext,
    (allow_rotations, align_to_y_axis, plain_cli_input, bbl_family, placed_without_rotations): (
        bool,
        Option<bool>,
        bool,
        bool,
        bool,
    ),
) -> Result<(Project, bool), crate::SliceError> {
    let placement = profile.placement;
    let replacement_arrange = match project.input {
        crate::project_slice::ProjectInput::ReplacementCliBytes { arrange, .. } => Some(arrange),
        _ => None,
    };
    // OrcaSlicer.cpp:1926,2042-2046,5687,6016-6034: non-BBL inputs reset
    // plate_to_slice to 0 and use the global plain arranger; BBL inputs use
    // the global saved arranger for --slice 0 and arrange_cli_project_plate
    // for --slice N.
    let plain_arranger = plain_cli_input && !bbl_family;
    let arrange_plain =
        plain_arranger && !matches!(replacement_arrange, Some(crate::CliArrangeMode::Disable));
    let arrange_project = !plain_arranger
        && replacement_arrange.is_some()
        && (matches!(replacement_arrange, Some(crate::CliArrangeMode::Force))
            || project.input.duplicate_count() > 0
            // OrcaSlicer.cpp:5329-5341, even after --arrange 0.
            || (loaded.cli_clearance_changed
                && project
                    .plate
                    .is_some_and(|plate| plate > 0 && prints_by_object(&loaded, plate))));
    let mut arranged_without_rotations = false;
    if let crate::project_slice::ProjectInput::ReplacementCliBytes {
        allow_rotations,
        allow_multicolor_oneplate,
        align_to_y_axis,
        ..
    } = project.input
        && arrange_project
        && let Some(plate) = project.plate.filter(|&plate| plate > 0)
    {
        let (arranged_project, arranged) = crate::plater::arrange_cli_project_plate(
            loaded,
            plate,
            (allow_rotations, allow_multicolor_oneplate, align_to_y_axis),
            (
                project.input.duplicate_count(),
                project.input.skip_objects(),
            ),
            (
                Some((preparation, project.overrides)),
                matches!(replacement_arrange, Some(crate::CliArrangeMode::Force)),
            ),
        )?;
        loaded = arranged_project;
        loaded.cli_plate_placement = crate::project::CliPlatePlacement::Arranged;
        arranged_without_rotations = arranged && !allow_rotations;
    }
    let (loaded, matched_without_rotations) = match project.input {
        crate::project_slice::ProjectInput::Assembly(assembly) => match &assembly.source {
            crate::project::assembly::AssemblySource::List(_, placement) => Ok((
                crate::plater::place_cli_assembly_list(
                    loaded,
                    placement,
                    assembly.arrange_options,
                    (preparation, project.overrides),
                )?,
                !placement.arranged.is_empty() && !assembly.arrange_options.allow_rotations,
            )),
            crate::project::assembly::AssemblySource::Model(_)
            | crate::project::assembly::AssemblySource::Archive(_)
                if placement == crate::profiles::Placement::Arrange =>
            {
                crate::plater::arrange_cli_assembly(
                    loaded,
                    assembly.arrange_options,
                    Some((preparation, project.overrides)),
                )
            }
            _ => Ok((loaded, false)),
        },
        crate::project_slice::ProjectInput::SavedModel(..)
            if placement == crate::profiles::Placement::Arrange =>
        {
            Ok((
                crate::plater::arrange_cli_saved_project(
                    loaded,
                    (allow_rotations, None, align_to_y_axis),
                    Some((preparation, project.overrides)),
                )?,
                !allow_rotations,
            ))
        }
        crate::project_slice::ProjectInput::Model(..)
            if placement == crate::profiles::Placement::Arrange
                && project.input.duplicate_count() > 0 =>
        {
            let plate = project
                .plate
                .ok_or(crate::SliceError::MissingProjectPlate(0))?;
            let sliced_count = project.input.sliced_count();
            let (mut arranged, without_rotations) = crate::plater::arrange_cli_project_plate(
                loaded,
                plate,
                (allow_rotations, None, align_to_y_axis),
                (0, project.input.skip_objects()),
                (Some((preparation, project.overrides)), false),
            )?;
            arranged.cli_plate_placement = crate::project::CliPlatePlacement::Arranged;
            if let Some(count) = sliced_count {
                arranged.cli_repetitions_arranged = true;
                arranged.cli_sliced_count = Some(count);
            }
            Ok((arranged, without_rotations && !allow_rotations))
        }
        crate::project_slice::ProjectInput::Model(..)
            if placement == crate::profiles::Placement::Arrange =>
        {
            arrange_cli_stl_for_profile(
                loaded,
                profile,
                crate::project::assembly::AssemblyArrangeOptions {
                    allow_rotations,
                    align_to_y_axis,
                    ..crate::project::assembly::AssemblyArrangeOptions::default()
                },
                (preparation, project.overrides),
            )
        }
        crate::project_slice::ProjectInput::ReplacementCliBytes {
            allow_rotations,
            allow_multicolor_oneplate,
            align_to_y_axis,
            ..
        } if arrange_plain => crate::plater::arrange_cli_plain_project(
            loaded,
            crate::project::assembly::AssemblyArrangeOptions {
                allow_rotations,
                align_to_y_axis,
                allow_multicolor_oneplate,
                ..crate::project::assembly::AssemblyArrangeOptions::default()
            },
            Some((preparation, project.overrides)),
        ),
        crate::project_slice::ProjectInput::ReplacementCliBytes {
            allow_rotations,
            allow_multicolor_oneplate,
            ..
        } if bbl_family && arrange_project && project.plate.is_none() => Ok((
            crate::plater::arrange_cli_saved_project(
                loaded,
                (allow_rotations, allow_multicolor_oneplate, align_to_y_axis),
                Some((preparation, project.overrides)),
            )?,
            !allow_rotations,
        )),
        _ => Ok((loaded, placed_without_rotations)),
    }?;
    Ok((
        loaded,
        arranged_without_rotations || matched_without_rotations,
    ))
}

type PlacementChoice = (bool, bool);
type ArrangeChoice = (bool, Option<bool>, bool, Option<bool>);

/// Loads with profiles and applies placement without slicing — the exact
/// load+placement prefix of `prepare_profile_slice`.
pub(crate) fn load_and_place_with_preparation(
    project: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::ProfileInput<'_>,
    upward_report: Option<&mut Vec<String>>,
    loaded: Option<Box<crate::project::LoadedProfileProject>>,
    (
        (orient_before_placement, arrange_model),
        (allow_rotations, align_to_y_axis, avoid_extrusion_cali_region, allow_multicolor_oneplate),
    ): (PlacementChoice, ArrangeChoice),
) -> Result<
    (
        crate::Project,
        crate::options::flush_matrix::PreparationContext,
        bool,
    ),
    crate::SliceError,
> {
    let (loaded, preparation) =
        super::load_with_profile_preparation(project, profile, upward_report, loaded)?;
    let (loaded, arranged_without_rotations) = place_with_preparation(
        loaded,
        &preparation,
        project,
        profile,
        (
            (orient_before_placement, arrange_model),
            (
                allow_rotations,
                align_to_y_axis,
                avoid_extrusion_cali_region,
                allow_multicolor_oneplate,
            ),
        ),
    )?;
    Ok((loaded, preparation, arranged_without_rotations))
}

pub(super) fn place_with_preparation(
    mut loaded: crate::Project,
    preparation: &crate::options::flush_matrix::PreparationContext,
    project: &crate::project_slice::ProjectSource<'_>,
    profile: crate::project_slice::ProfileInput<'_>,
    (
        (orient_before_placement, arrange_model),
        (allow_rotations, align_to_y_axis, avoid_extrusion_cali_region, allow_multicolor_oneplate),
    ): (PlacementChoice, ArrangeChoice),
) -> Result<(crate::Project, bool), crate::SliceError> {
    let mut arranged_without_rotations = false;
    if orient_before_placement {
        crate::plater::apply_cli_orientation(
            &mut loaded,
            project.plate,
            project.orientation_diagnostic,
        )?;
    }
    if profile.placement == crate::profiles::Placement::Center {
        let bed = bed_center(&profile.composed.settings().printer.remaining.printable_area);
        loaded.center_instances_around_point(bed);
        loaded.drop_instances_to_ground();
    } else if profile.placement == crate::profiles::Placement::Arrange
        && (matches!(
            project.input,
            crate::project_slice::ProjectInput::ImportedStl(_)
                | crate::project_slice::ProjectInput::ImportedObj(_)
                | crate::project_slice::ProjectInput::LoadedModel(..)
        ) || (arrange_model
            && matches!(project.input, crate::project_slice::ProjectInput::Model(..))))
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
            (preparation, project.overrides),
        )?;
        loaded = arranged;
        arranged_without_rotations = without_rotations;
    }
    Ok((loaded, arranged_without_rotations))
}
