mod assembly_list;
pub(crate) use assembly_list::place_cli_assembly_list;

use super::{ArrangeOrigin, ArrangeScope, ArrangeSettings, PlaterSession};
use crate::arrangement::{
    ArrangeConfig, ArrangeParams, ArrangePolygon, Bed, SCALING_FACTOR, arrange, get_shrink_bedpts,
    update_arrange_params, update_selected_items_axis_align, update_selected_items_inflation,
    update_unselected_items_inflation,
};
use crate::geometry::{ExPolygon, Point, Polygon};
use crate::options::flush_matrix::PreparationContext;
use crate::plater::{plate_list::Towers, session::Model};
use crate::project::assembly::AssemblyArrangeOptions;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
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
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    let project = crate::plater::initialize_slice_plates(project);
    arrange_cli_all(
        project,
        AssemblyArrangeOptions {
            allow_rotations,
            align_to_y_axis,
            ..AssemblyArrangeOptions::default()
        },
        false,
        preparation,
    )
}

/// Arrange order recorded by the job, keyed by `(object_id, instance_id)`.
pub(crate) type ArrangeOrders = std::collections::BTreeMap<(u32, u32), i32>;

/// `arrange_cli_plain_project` plus the arrange order recorded by the job
/// (`ModelInstance::apply_arrange_result`, the order
/// `PartPlate.cpp:8381` sorts model objects by), keyed by
/// `(object_id, instance_id)`.
pub(crate) fn arrange_cli_plain_project_with_order(
    project: Project,
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
    preparation: Prepared<'_>,
) -> Result<(Project, ArrangeOrders), SliceError> {
    let project = crate::plater::initialize_slice_plates(project);
    let (project, _, orders) = arrange_cli_all_impl(
        project,
        AssemblyArrangeOptions {
            allow_rotations,
            align_to_y_axis,
            ..AssemblyArrangeOptions::default()
        },
        false,
        preparation,
    )?;
    Ok((project, orders))
}

pub(crate) fn arrange_cli_assembly(
    project: Project,
    options: AssemblyArrangeOptions,
    preparation: (&PreparationContext, &ConfigOverrides),
) -> Result<(Project, bool), SliceError> {
    arrange_cli_all(project, options, false, Some(preparation))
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
            saved_project,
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
    let mut edits = session.edits();
    // The CLI rebuilds plate membership without assigning GUI defaults to new
    // tower positions. A saved project keeps the CLI loop's loaded-plate
    // position writeback; a plain input's tower fit happens at slice time.
    // OrcaSlicer.cpp:6037–6048,6089–6093,6483–6507.
    if !saved_project && session.project.cli_used_filaments().is_empty() {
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
    update_arrange_params(params, config, items);
    update_selected_items_inflation(items, config, params);
    update_unselected_items_inflation(fixed, config, params);
    update_selected_items_axis_align(items, config, params);
    let bed = Bed::from_points(&get_shrink_bedpts(config, params));
    arrange(items, fixed, &bed, params);
    items.iter().all(|ap| ap.bed_idx == 0).then_some(bed)
}

pub(crate) fn arrange_cli_project_plate(
    mut project: Project,
    plate: u32,
    options: (bool, Option<bool>, Option<bool>),
    repetitions: (u32, &[i32]),
    preparation: Prepared<'_>,
) -> Result<Project, SliceError> {
    let (allow_rotations, allow_multicolor_oneplate, align_to_y_axis) = options;
    let (duplicate_count, skip_objects) = repetitions;
    let index = project
        .plates()
        .iter()
        .position(|saved| saved.id() == plate)
        .ok_or(SliceError::MissingProjectPlate(plate))?;
    project.prepare_import_scope(Some(plate));
    project.duplicate_plate_instances(index, duplicate_count, skip_objects);
    let prepared_full = preparation
        .map(|(context, overrides)| super::prepared_full_config(&project, context, overrides))
        .transpose()?;
    let mut session = PlaterSession::with_project(Vec::new(), project);
    session.arrange_saved_plate(
        index,
        (
            allow_rotations,
            allow_multicolor_oneplate,
            align_to_y_axis,
            duplicate_count > 0,
        ),
        prepared_full.as_ref(),
    )?;
    Ok(session.project)
}

impl PlaterSession {
    /// `OrcaSlicer.cpp:5814–6093`: pack only the loaded selected plate into bed zero,
    /// then map the result back onto that plate in the project grid.
    fn arrange_saved_plate(
        &mut self,
        plate: usize,
        options: (bool, Option<bool>, Option<bool>, bool),
        prepared_full: Option<&DynamicPrintConfig>,
    ) -> Result<(), SliceError> {
        let (allow_rotations, allow_multicolor_oneplate, align_to_y_axis, duplicate_active) =
            options;
        self.plates.plates[plate].locked = false;
        let settings = self.project.settings();
        let sequence = super::prepare::real_print_sequence(&self.project, &self.plates, plate);
        let defaults = cli_settings(self);
        let arrange_settings = ArrangeSettings {
            enable_rotation: allow_rotations,
            allow_multi_materials_on_same_plate: allow_multicolor_oneplate
                .unwrap_or(defaults.allow_multi_materials_on_same_plate),
            align_to_y_axis: align_to_y_axis.unwrap_or(defaults.align_to_y_axis),
            ..defaults
        };
        let mut params =
            super::params::arrange_params(settings, arrange_settings, 0.0, Some(sequence));
        let config = super::params::arrange_config(settings)?;
        let full = match prepared_full {
            Some(full) => full.clone(),
            None => super::full_config(&self.project)?,
        };
        let mut prepared = self.prepare_partplate(plate, &full);
        let (keys, mut items): (Vec<_>, Vec<_>) = prepared.selected.into_iter().unzip();
        if items.is_empty() && !duplicate_active {
            return Err(SliceError::NoSuitableObjects(
                "No printable objects to arrange on the selected plate.".to_owned(),
            ));
        }
        let mut positions = self.tower_positions();
        let tower = self.saved_plate_tower(
            plate,
            &full,
            params.is_seq_print && items.len() > 1,
            &mut positions,
        )?;
        let has_tower = tower.is_some();
        let mut fixed: Vec<_> = tower.into_iter().collect();
        fixed.extend(super::exclusion_items(settings, &full, plate as i32 + 1, 0));
        params.excluded_regions =
            super::exclusion_items(settings, &full, 1, (1.0 / SCALING_FACTOR) as i64);
        let bed = pack_cli_plate(&mut items, &mut fixed, &config, &mut params)
            .ok_or(SliceError::AssemblyArrangeFailed)?;
        prepared.selected = keys.into_iter().zip(items).collect();
        let (keys, mut unprintable): (Vec<_>, Vec<_>) = prepared.unprintable.into_iter().unzip();
        arrange(&mut unprintable, &[], &bed, &params);
        prepared.unprintable = keys.into_iter().zip(unprintable).collect();
        self.finalize(prepared, Some(plate), &[], None)?;

        let instances = self.plates.plates[plate]
            .instances
            .iter()
            .map(|&(object, instance)| {
                let instance = &self.project.objects()[object].instances()[instance];
                [
                    instance.object_id(),
                    instance.instance_id(),
                    instance
                        .saved_identify_id()
                        .unwrap_or_else(|| instance.labeled_id()),
                ]
            })
            .collect();
        self.project.replace_plate_instances(plate, instances);
        if has_tower {
            self.project
                .apply_plater_edits(&crate::plater::PlaterEdits {
                    wipe_tower: Some(positions),
                    ..crate::plater::PlaterEdits::NONE
                });
        }
        Ok(())
    }

    /// The selected plate keeps its saved tower as a fixed polygon (`OrcaSlicer.cpp:5856–5952`).
    fn saved_plate_tower(
        &self,
        plate: usize,
        config: &DynamicPrintConfig,
        sequential_multi_object: bool,
        (xs, ys): &mut super::TowerPositions,
    ) -> Result<Option<ArrangePolygon>, SliceError> {
        let printer = self.project.settings();
        let smooth = config.option("timelapse_type").key() == "1";
        if printer.printer.remaining.belt_printer.0 || (sequential_multi_object && !smooth) {
            return Ok(None);
        }
        let (Some(x), Some(y)) = (xs.get(plate).or(xs.first()), ys.get(plate).or(ys.first()))
        else {
            return Ok(None);
        };
        let zones = self.plates.imex_zones(&self.project, config);
        let extruders =
            self.plates
                .plate_extruders(plate, (&self.project, config, &zones), true)?;
        let wrapping = config.option("enable_wrapping_detection").bool()
            && !printer.printer.gcode.wrapping_exclude_area.0.is_empty();
        if extruders.len() <= 1 && !smooth && !wrapping {
            return Ok(None);
        }
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (xs, ys),
            zones: &zones,
        };
        let footprint = towers.footprint(plate, extruders.len(), false)?;
        let (width, depth, brim) = (
            footprint.width as f32,
            footprint.depth as f32,
            footprint.brim_width as f32,
        );
        let (bed_width, bed_depth) = self.plates.size();
        let x = (*x as f32)
            .min(bed_width as f32 - width - 15.0 - brim)
            .max(15.0);
        let y = (*y as f32)
            .min(bed_depth as f32 - depth - 15.0 - brim)
            .max(15.0);
        super::set_at(xs, plate, f64::from(x));
        super::set_at(ys, plate, f64::from(y));
        let point = |x: f32, y: f32| Point::new((x / 1e-6_f32) as i64, (y / 1e-6_f32) as i64);
        let contour = Polygon::new(vec![
            point(x - brim, y - brim),
            point(x + width + brim, y - brim),
            point(x + width + brim, y + depth + brim),
            point(x - brim, y + depth + brim),
        ]);
        Ok(Some(ArrangePolygon {
            poly: ExPolygon::new(contour, Vec::new()),
            bed_idx: 0,
            rotation: f64::from(config.option("wipe_tower_rotation_angle").float() as f32),
            name: "WipeTower".to_owned(),
            is_virt_object: true,
            is_wipe_tower: true,
            priority: 1,
            ..ArrangePolygon::default()
        }))
    }
}
