mod assembly_list;
mod plate;
pub(crate) use assembly_list::place_cli_assembly_list;
pub(crate) use plate::{arrange_cli_assembled_archive, arrange_cli_project_plate};

use super::{ArrangeOrigin, ArrangeScope, ArrangeSettings, PlaterSession};
use crate::arrangement::{
    ArrangeConfig, ArrangeParams, ArrangePolygon, Bed, arrange, get_shrink_bedpts,
    update_arrange_params, update_selected_items_axis_align, update_selected_items_inflation,
    update_unselected_items_inflation,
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
    arrange_cli_all(project, options, false, None)
}

pub(crate) fn arrange_cli_stl_with_options_prepared(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: (&PreparationContext, &ConfigOverrides),
) -> Result<(Project, bool), SliceError> {
    arrange_cli_all(project, options, false, Some(preparation))
}

/// CLI arrange for a loaded plain project (`OrcaSlicer.cpp:5619`): plate
/// initialization first, then the STL packer. Non-Bambu inputs never take
/// the selected-plate path (`:2042-2046` resets the plate selector to 0).
pub(crate) fn arrange_cli_plain_project(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    let project = crate::plater::initialize_slice_plates(project);
    arrange_cli_all(project, options, false, preparation)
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
    allow_rotations: bool,
    allow_multicolor_oneplate: Option<bool>,
    preparation: Prepared<'_>,
) -> Result<Project, SliceError> {
    arrange_cli_all(
        project,
        AssemblyArrangeOptions {
            allow_rotations,
            allow_multicolor_oneplate,
            ..AssemblyArrangeOptions::default()
        },
        true,
        preparation,
    )
    .map(|(project, _)| project)
}

fn arrange_cli_all(
    project: Project,
    options: AssemblyArrangeOptions,
    saved_project: bool,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    arrange_cli_all_impl(project, options, saved_project, preparation)
        .map(|(project, arranged, _)| (project, arranged))
}

fn arrange_cli_all_impl(
    project: Project,
    options: AssemblyArrangeOptions,
    saved_project: bool,
    preparation: Prepared<'_>,
) -> Result<(Project, bool, ArrangeOrders), SliceError> {
    let prepared_full = preparation
        .map(|(context, overrides)| super::prepared_full_config(&project, context, overrides))
        .transpose()?;
    let mut session = PlaterSession::with_project(Vec::new(), project);
    session.cli_arrange = true;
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
    while saved_project
        && session.plates.plates.len() > 1
        && session.plates.plates.last().unwrap().instances.is_empty()
    {
        session.plates.delete_plate(
            session.plates.plates.len() - 1,
            &mut Model(&mut session.project),
        );
    }
    let edits = session.edits();
    session.project.apply_plater_edits(&edits);
    let orders = session.arrange_orders.clone();
    Ok((session.project, !settings.enable_rotation, orders))
}

fn pack_cli_plate_bed(
    items: &mut [ArrangePolygon],
    fixed: &mut [ArrangePolygon],
    config: &ArrangeConfig,
    params: &mut ArrangeParams,
) -> Bed {
    update_arrange_params(params, config, items);
    update_selected_items_inflation(items, config, params);
    update_unselected_items_inflation(fixed, config, params);
    update_selected_items_axis_align(items, config, params);
    let bed = Bed::from_points(&get_shrink_bedpts(config, params));
    arrange(items, fixed, &bed, params);
    bed
}

fn pack_cli_plate(
    items: &mut [ArrangePolygon],
    fixed: &mut [ArrangePolygon],
    config: &ArrangeConfig,
    params: &mut ArrangeParams,
) -> Option<Bed> {
    let bed = pack_cli_plate_bed(items, fixed, config, params);
    items.iter().all(|ap| ap.bed_idx == 0).then_some(bed)
}
