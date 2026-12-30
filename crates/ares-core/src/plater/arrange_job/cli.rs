mod assembly_list;
mod saved_plate;
pub(crate) use assembly_list::place_cli_assembly_list;

use super::{ArrangeOrigin, ArrangeScope, ArrangeSettings, PlaterSession};
use crate::arrangement::{
    ArrangeConfig, ArrangeParams, ArrangePolygon, Bed, arrange, get_shrink_bedpts,
    update_arrange_items,
};
use crate::options::flush_matrix::PreparationContext;
use crate::plater::session::Model;
use crate::project::assembly::AssemblyArrangeOptions;
use crate::{ConfigOverrides, Project, SliceError};

type Prepared<'a> = Option<(&'a PreparationContext, &'a ConfigOverrides)>;

fn cli_settings(session: &PlaterSession) -> ArrangeSettings {
    ArrangeSettings {
        avoid_extrusion_cali_region: false,
        ..session.default_arrange_settings()
    }
}

fn cli_settings_with_options(
    session: &PlaterSession,
    options: AssemblyArrangeOptions,
) -> ArrangeSettings {
    let defaults = cli_settings(session);
    ArrangeSettings {
        enable_rotation: options.allow_rotations,
        align_to_y_axis: options.align_to_y_axis.unwrap_or(defaults.align_to_y_axis),
        allow_multi_materials_on_same_plate: options
            .allow_multicolor_oneplate
            .unwrap_or(defaults.allow_multi_materials_on_same_plate),
        avoid_extrusion_cali_region: options.avoid_extrusion_cali_region,
        ..defaults
    }
}

/// Returns the project and whether the completed arrange ran without rotations.
pub(crate) fn arrange_cli_stl(
    project: Project,
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
) -> Result<(Project, bool), SliceError> {
    arrange_cli_stl_with_options(
        project,
        AssemblyArrangeOptions {
            allow_rotations,
            align_to_y_axis,
            ..AssemblyArrangeOptions::default()
        },
    )
}

pub(crate) fn arrange_cli_stl_with_options(
    project: Project,
    options: AssemblyArrangeOptions,
) -> Result<(Project, bool), SliceError> {
    let has_plate_records = project.has_plate_records;
    arrange_cli_all(project, options, has_plate_records, None)
}

pub(crate) fn arrange_cli_stl_with_options_prepared(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: (&PreparationContext, &ConfigOverrides),
) -> Result<(Project, bool), SliceError> {
    let has_plate_records = project.has_plate_records;
    arrange_cli_all(project, options, has_plate_records, Some(preparation))
}

/// CLI arrange for a loaded plain project (`OrcaSlicer.cpp:5619`): plate
/// initialization first, then the STL packer. Non-Bambu inputs never take
/// the selected-plate path (`:2042-2046` resets the plate selector to 0).
pub(crate) fn arrange_cli_plain_project(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    let has_plate_records = project.has_plate_records;
    let project = crate::plater::initialize_slice_plates(project);
    arrange_cli_all(project, options, has_plate_records, preparation)
}

/// Arrange order recorded by the job, keyed by `(object_id, instance_id)`.
pub(crate) type ArrangeOrders = std::collections::BTreeMap<(u32, u32), i32>;

/// `arrange_cli_plain_project` plus the arrange order recorded by the job
/// (`ModelInstance::apply_arrange_result`, the order
/// `PartPlate.cpp:8381` sorts model objects by), keyed by
/// `(object_id, instance_id)`.
pub(crate) fn arrange_cli_plain_project_with_order(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: Prepared<'_>,
) -> Result<(Project, ArrangeOrders), SliceError> {
    let project = crate::plater::initialize_slice_plates(project);
    let (project, _, orders) = arrange_cli_all_impl(project, options, false, preparation)?;
    Ok((project, orders))
}

pub(crate) fn arrange_cli_assembly(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    arrange_cli_all(project, options, false, preparation)
}

pub(crate) fn arrange_cli_saved_project(
    project: Project,
    (allow_rotations, allow_multicolor_oneplate, align_to_y_axis): (
        bool,
        Option<bool>,
        Option<bool>,
    ),
    preparation: Prepared<'_>,
) -> Result<Project, SliceError> {
    let has_plate_records = project.has_plate_records;
    arrange_cli_all(
        project,
        AssemblyArrangeOptions {
            allow_rotations,
            allow_multicolor_oneplate,
            align_to_y_axis,
            ..AssemblyArrangeOptions::default()
        },
        has_plate_records,
        preparation,
    )
    .map(|(project, _)| project)
}

fn arrange_cli_all(
    project: Project,
    options: AssemblyArrangeOptions,
    has_plate_records: bool,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    arrange_cli_all_impl(project, options, has_plate_records, preparation)
        .map(|(project, arranged, _)| (project, arranged))
}

fn arrange_cli_all_impl(
    project: Project,
    options: AssemblyArrangeOptions,
    has_plate_records: bool,
    preparation: Prepared<'_>,
) -> Result<(Project, bool, ArrangeOrders), SliceError> {
    // PartPlateList::init ensures plate 1 exists before CLI arrange/load.
    let mut project = crate::plater::initialize_slice_plates(project);
    let prepared_full = preparation
        .map(|(context, overrides)| super::prepared_full_config(&project, context, overrides))
        .transpose()?;
    // `OrcaSlicer.cpp:4699-4701 -> PartPlate.cpp:8690`: when `plate_data_src`
    // is non-empty, `load_from_3mf_structure` reloads spatial plate membership
    // against the resolved bed grid before arrange counts plate extruders.
    if has_plate_records && !project.is_cli_assembled() {
        project = crate::plater::reload_slice_plate_membership(project);
    }
    let mut session = PlaterSession::with_project(Vec::new(), project);
    session.cli_arrange = true;
    session.mark_command_line();
    let settings = cli_settings_with_options(&session, options);
    session.arrange_job(
        ArrangeScope::All,
        settings,
        super::ArrangeRun {
            origin: ArrangeOrigin::Cli,
            prepared_full: prepared_full.as_ref(),
        },
    )?;
    // PartPlate.cpp:8384–8405 recycles trailing empty plates after reloading membership.
    while has_plate_records
        && session.plates.plates.len() > 1
        && session.plates.plates.last().unwrap().instances.is_empty()
    {
        let index = session.plates.plates.len() - 1;
        let old_len = session.plates.plates.len();
        if !session
            .plates
            .delete_plate(index, &mut Model(&mut session.project))
        {
            break;
        }
        session.project.remove_plate_custom_gcodes(index, old_len);
    }
    let persist_tower = has_plate_records || !session.project.cli_used_filaments().is_empty();
    let mut edits = session.edits();
    // The CLI rebuilds plate membership without assigning GUI defaults to new
    // tower positions. A saved project and a fresh STL with explicit filament
    // ids keep the CLI loop's position writeback; other plain inputs keep the
    // legacy slice-time fit. OrcaSlicer.cpp:6037–6048,6089–6093,6483–6507.
    if !persist_tower {
        edits.wipe_tower = None;
    }
    session.project.apply_plater_edits(&edits);
    let orders = session.arrange_orders.clone();
    Ok((session.project, !settings.enable_rotation, orders))
}

fn pack_cli_plate(
    items: &mut [ArrangePolygon],
    fixed: &mut [ArrangePolygon],
    config: &ArrangeConfig,
    params: &mut ArrangeParams,
) -> Option<Bed> {
    update_arrange_items(items, fixed, config, params);
    let bed = Bed::from_points(&get_shrink_bedpts(config, params));
    arrange(items, fixed, &bed, params);
    items.iter().all(|ap| ap.bed_idx == 0).then_some(bed)
}

fn copied_object_ids(objects: &[crate::ProjectObject]) -> u32 {
    objects
        .iter()
        .map(|object| 4 + 14 * object.volumes().len() as u32 + object.instances().len() as u32)
        .sum()
}

fn restore_without_fit(
    mut original: Project,
    plate: usize,
    tower: Option<super::TowerPositions>,
    (retry_ids, reloads): (u32, u32),
) -> Project {
    let restore_saved = {
        let print = &original.settings().project.print;
        print
            .wipe_tower_x
            .0
            .get(plate)
            .zip(print.wipe_tower_y.0.get(plate))
            .is_some_and(|(x, y)| x.0 > 0.0 && y.0 > 0.0)
    };
    if !restore_saved && let Some(positions) = tower {
        original.apply_plater_edits(&crate::plater::PlaterEdits {
            wipe_tower: Some(positions),
            ..crate::plater::PlaterEdits::NONE
        });
    }
    original.cli_repetitions_arranged = true;
    original.cli_sliced_count = None;
    original.cli_arrange_retry_ids = retry_ids;
    original.cli_arranged_plate_reloads = reloads;
    original.clear_object_backup_ids();
    original
}

fn record_spiral_skip(project: &mut Project, spiral_skipped: bool) {
    if spiral_skipped {
        project
            .push_saved_project_diagnostic(crate::SavedProjectDiagnostic::SpiralDuplicateSkipped);
    }
}

pub(crate) fn arrange_cli_project_plate(
    project: Project,
    plate: u32,
    options: (bool, Option<bool>, Option<bool>),
    repetitions: (u32, &[i32]),
    (preparation, force_arrange): (Prepared<'_>, bool),
) -> Result<(Project, bool), SliceError> {
    let (allow_rotations, allow_multicolor_oneplate, align_to_y_axis) = options;
    let (requested_duplicate_count, skip_objects) = repetitions;
    let has_plate_data = !project.plates().is_empty();
    let base = if project.is_cli_assembled() {
        let mut base = crate::plater::initialize_slice_plates(project);
        base.prepare_import_scope(Some(plate));
        base
    } else {
        let mut project = project;
        project.prepare_import_scope(Some(plate));
        crate::plater::reload_slice_plate_membership(project)
    };
    let index = base
        .plates()
        .iter()
        .position(|saved| saved.id() == plate)
        .ok_or(SliceError::MissingProjectPlate(plate))?;
    let original = base.copy_for_slice();
    let probe = PlaterSession::with_project(Vec::new(), base);
    let sequence = super::prepare::real_print_sequence(&probe.project, &probe.plates, index);
    let spiral = probe.project.settings().process.print.spiral_mode.0;
    let mut duplicate_count = requested_duplicate_count;
    let mut spiral_skipped = false;
    if duplicate_count > 0 && spiral && sequence != crate::options::ProcessPrintSequence::ByObject {
        duplicate_count = 0;
        spiral_skipped = true;
        if !force_arrange {
            let mut project = original;
            project.cli_repetitions_arranged = true;
            project.cli_sliced_count = None;
            project.push_saved_project_diagnostic(
                crate::SavedProjectDiagnostic::SpiralDuplicateSkipped,
            );
            return Ok((project, false));
        }
    }
    let prepared_full = preparation
        .map(|(context, overrides)| super::prepared_full_config(&original, context, overrides))
        .transpose()?;
    let mut low = 0u32;
    let mut up = duplicate_count;
    let mut retry_ids = 0u32;
    let mut reloads = 0u32;
    let mut first_attempt = true;
    loop {
        if !first_attempt {
            reloads += 1;
        }
        let mut project = original.copy_for_slice();
        if has_plate_data && duplicate_count > 0 {
            let before = project.objects().len();
            project.duplicate_plate_instances(index, duplicate_count, skip_objects);
            if !first_attempt {
                retry_ids += copied_object_ids(&project.objects()[before..]);
            }
        }
        first_attempt = false;
        let mut session = PlaterSession::with_project(Vec::new(), project);
        session.mark_command_line();
        if duplicate_count > 0 {
            let (x, y) = match session.project.settings().printer.gcode.printer_structure {
                crate::options::PrinterStructure::I3 => (0.0, 250.0),
                _ => (165.0, 250.0),
            };
            let mut positions = session.tower_positions();
            super::set_at(&mut positions.0, index, x);
            super::set_at(&mut positions.1, index, y);
            session.wipe_tower = Some(positions);
        }
        let attempt = session.arrange_saved_plate(
            index,
            (
                allow_rotations,
                allow_multicolor_oneplate,
                align_to_y_axis,
                !skip_objects.is_empty(),
            ),
            duplicate_count,
            prepared_full.as_ref(),
        )?;
        if attempt.failed && !attempt.single_object {
            if duplicate_count == 0 {
                return Err(SliceError::AssemblyArrangeFailed);
            }
            if duplicate_count == 1 {
                let mut project =
                    restore_without_fit(original, index, attempt.tower, (retry_ids, reloads + 1));
                record_spiral_skip(&mut project, spiral_skipped);
                return Ok((project, true));
            }
            if duplicate_count == low {
                up = duplicate_count;
                low = low.saturating_sub(1);
                duplicate_count -= 1;
            } else {
                up = duplicate_count;
                duplicate_count = (up + low) / 2;
            }
            continue;
        }
        if attempt.single_object {
            if attempt.real_duplicate_count <= 1 {
                let mut project =
                    restore_without_fit(original, index, attempt.tower, (retry_ids, reloads + 1));
                record_spiral_skip(&mut project, spiral_skipped);
                return Ok((project, true));
            }
            duplicate_count = attempt.real_duplicate_count - 1;
            let mut project = session.project;
            project.cli_repetitions_arranged = true;
            project.cli_sliced_count = (duplicate_count > 0).then_some(duplicate_count + 1);
            project.cli_arrange_retry_ids = retry_ids;
            project.cli_arranged_plate_reloads = reloads;
            record_spiral_skip(&mut project, spiral_skipped);
            return Ok((project, true));
        }
        if duplicate_count == up || (up > 0 && duplicate_count == up - 1) {
            let mut project = session.project;
            project.cli_repetitions_arranged = true;
            project.cli_sliced_count = (duplicate_count > 0).then_some(duplicate_count + 1);
            project.cli_arrange_retry_ids = retry_ids;
            project.cli_arranged_plate_reloads = reloads;
            record_spiral_skip(&mut project, spiral_skipped);
            return Ok((project, true));
        }
        low = duplicate_count;
        duplicate_count = (up + low) / 2;
    }
}
