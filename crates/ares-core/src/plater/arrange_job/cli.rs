use super::{ArrangeOrigin, ArrangeScope, ArrangeSettings, PlaterSession};
use crate::arrangement::{
    ArrangeConfig, ArrangeParams, ArrangePolygon, Bed, SCALING_FACTOR, arrange, get_shrink_bedpts,
    update_arrange_params, update_selected_items_axis_align, update_selected_items_inflation,
    update_unselected_items_inflation,
};
use crate::geometry::{ExPolygon, Point, Polygon};
use crate::plater::{plate_list::Towers, session::Model};
use crate::project::assembly::AssemblyListArrangement;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, SliceError};

fn cli_settings(session: &PlaterSession) -> ArrangeSettings {
    ArrangeSettings {
        avoid_extrusion_cali_region: false,
        ..session.default_arrange_settings()
    }
}

/// Returns the project and whether the completed arrange ran without rotations.
pub(crate) fn arrange_cli_stl(
    project: Project,
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
) -> Result<(Project, bool), SliceError> {
    arrange_cli_all(project, allow_rotations, align_to_y_axis, false)
}

pub(crate) fn arrange_cli_saved_project(project: Project) -> Result<Project, SliceError> {
    arrange_cli_all(project, false, None, true).map(|(project, _)| project)
}

fn arrange_cli_all(
    project: Project,
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
    recycle_empty: bool,
) -> Result<(Project, bool), SliceError> {
    let mut session = PlaterSession::with_project(Vec::new(), project);
    let mut settings = ArrangeSettings {
        enable_rotation: allow_rotations,
        ..cli_settings(&session)
    };
    // OrcaSlicer.cpp:1600–1603,5978–5987: only an explicit option overrides
    // the printer-structure default before running axis alignment.
    if let Some(align) = align_to_y_axis {
        settings.align_to_y_axis = align;
    }
    session.arrange_job(ArrangeScope::All, settings, ArrangeOrigin::Cli)?;
    // PartPlate.cpp:8384–8405 recycles trailing empty plates after reloading membership.
    while recycle_empty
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
    // tower positions. Its actual tower fit happens at slice time.
    // OrcaSlicer.cpp:6037–6048,6089–6093,6483–6507.
    edits.wipe_tower = None;
    session.project.apply_plater_edits(&edits);
    Ok((session.project, !settings.enable_rotation))
}

/// Places assembly-list plates before the slice action (`OrcaSlicer.cpp:5375–5575`).
pub(crate) fn arrange_cli_assembly_plates(
    mut project: Project,
    arrangement: &AssemblyListArrangement,
    (preparation, overrides): (
        &crate::options::flush_matrix::PreparationContext,
        &crate::ConfigOverrides,
    ),
) -> Result<Project, SliceError> {
    project.place_fixed_assembly_plates(&arrangement.plates);
    let mut session = PlaterSession::with_project(Vec::new(), project);
    let settings = session.project.settings();
    let wrapping = settings.process.gcode.enable_wrapping_detection.0
        && !settings.printer.gcode.wrapping_exclude_area.0.is_empty();
    let belt = settings.printer.remaining.belt_printer.0;
    let defaults = cli_settings(&session);
    let arrange = ArrangeSettings {
        enable_rotation: arrangement.allow_rotations,
        align_to_y_axis: arrangement
            .align_to_y_axis
            .unwrap_or(defaults.align_to_y_axis),
        allow_multi_materials_on_same_plate: arrangement
            .allow_multicolor_oneplate
            .unwrap_or(defaults.allow_multi_materials_on_same_plate),
        ..defaults
    };
    let config = super::params::arrange_config(settings)?;
    // OrcaSlicer.cpp:3851–4023 rebuilds the purge matrix before the tower
    // footprint reads it during assembly-list arrangement (:5470).
    let prepared = crate::project::effective_config::phases::prepared_source(
        &session.project,
        preparation,
        overrides,
    )?;
    let full = DynamicPrintConfig::new(&prepared)?;
    let mut positions = session.tower_positions();
    let mut estimated_tower = false;
    for &plate in &arrangement.plates {
        let settings = session.project.settings();
        let sequence =
            super::prepare::real_print_sequence(&session.project, &session.plates, plate);
        let mut params = super::params::arrange_params(settings, arrange, 0.0, Some(sequence));
        let keys: Vec<_> = session.plates.plates[plate]
            .instances
            .iter()
            .copied()
            .collect();
        let mut items: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(index, &key)| {
                let mut item = super::polygon::instance_arrange_polygon(&session.project, key);
                item.itemid = index as i32;
                item
            })
            .collect();
        let filament_count = arrangement.filament_counts[plate];
        let mut fixed = Vec::new();
        if !belt && ((!params.is_seq_print && filament_count > 1) || wrapping) {
            fixed.push(assembly_list_tower(
                &session,
                &full,
                plate,
                filament_count,
                &mut positions,
            )?);
            estimated_tower = true;
        }
        fixed.extend(super::exclusion_items(settings, &full, 1, 0));
        params.excluded_regions =
            super::exclusion_items(settings, &full, 1, (1.0 / SCALING_FACTOR) as i64);
        pack_cli_plate(&mut items, &mut fixed, &config, &mut params)
            .ok_or(SliceError::AssemblyArrangeFailed)?;
        for (key, mut item) in keys.into_iter().zip(items) {
            session.plates.bed_index_for_current_plate(&mut item, plate);
            session.plates.move_to_plate(&mut item, true);
            super::finalize::apply(&mut session, key, &item);
        }
    }
    if estimated_tower {
        session
            .project
            .apply_plater_edits(&crate::plater::PlaterEdits {
                wipe_tower: Some(positions),
                ..crate::plater::PlaterEdits::NONE
            });
    }
    Ok(session.project)
}

fn assembly_list_tower(
    session: &PlaterSession,
    config: &DynamicPrintConfig,
    plate: usize,
    filament_count: usize,
    (xs, ys): &mut super::TowerPositions,
) -> Result<ArrangePolygon, SliceError> {
    // OrcaSlicer.cpp:5432–5479 seeds the estimate from the printer-structure defaults.
    let brim = config.option("prime_tower_brim_width").float() as f32;
    let margin = 1.0 + if brim < 0.0 { 8.0 } else { brim };
    let default_x = if config.option("printer_structure").key() == "i3" {
        0.0_f32
    } else {
        165.0
    };
    super::set_at(xs, plate, f64::from(default_x.max(margin)));
    super::set_at(ys, plate, f64::from(250.0_f32.max(margin)));
    let zones = session.plates.imex_zones(&session.project, config);
    let towers = Towers {
        plates: &session.plates,
        project: &session.project,
        config,
        positions: (xs, ys),
        zones: &zones,
    };
    // The seed is indexed by plate, but the assembly packer works on bed zero.
    let (mut item, [x, y], _) = towers.polygon((plate, plate), filament_count, true, None)?;
    item.bed_idx = 0;
    super::set_at(xs, plate, x);
    super::set_at(ys, plate, y);
    Ok(item)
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
) -> Result<Project, SliceError> {
    let index = project
        .plates()
        .iter()
        .position(|saved| saved.id() == plate)
        .ok_or(SliceError::MissingProjectPlate(plate))?;
    project.prepare_import_scope(Some(plate));
    let mut session = PlaterSession::with_project(Vec::new(), project);
    session.arrange_saved_plate(index)?;
    Ok(session.project)
}

impl PlaterSession {
    /// `OrcaSlicer.cpp:5814–6093`: pack only the loaded selected plate into bed zero,
    /// then map the result back onto that plate in the project grid.
    fn arrange_saved_plate(&mut self, plate: usize) -> Result<(), SliceError> {
        self.plates.plates[plate].locked = false;
        let settings = self.project.settings();
        let sequence = super::prepare::real_print_sequence(&self.project, &self.plates, plate);
        let mut params =
            super::params::arrange_params(settings, cli_settings(self), 0.0, Some(sequence));
        let config = super::params::arrange_config(settings)?;
        let full = DynamicPrintConfig::new(settings)?;
        let mut prepared = self.prepare_partplate(plate, &full);
        let (keys, mut items): (Vec<_>, Vec<_>) = prepared.selected.into_iter().unzip();
        if items.is_empty() {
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
        let bed =
            pack_cli_plate(&mut items, &mut fixed, &config, &mut params).ok_or_else(|| {
                SliceError::InvalidInput(
                    "The arranged objects do not fit on the selected plate.".to_owned(),
                )
            })?;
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
        let extruders = self
            .plates
            .plate_extruders(plate, (&self.project, config, &zones))?;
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
