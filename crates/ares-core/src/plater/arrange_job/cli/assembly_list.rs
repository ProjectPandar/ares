use super::{cli_settings_with_options, pack_cli_plate};
use crate::arrangement::{ArrangeConfig, ArrangePolygon, SCALING_FACTOR};
use crate::options::{ProcessPrintSequence, flush_matrix::PreparationContext};
use crate::plater::arrange_job::{
    TowerPositions, exclusion_items, finalize, params, polygon, prepare::real_print_sequence,
    set_at,
};
use crate::plater::plate_list::{PlateList, Towers, tower_seed_position};
use crate::plater::{ArrangeSettings, PlaterEdits, PlaterSession};
use crate::project::assembly::{AssemblyArrangeOptions, AssemblyListPlacement};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{ConfigOverrides, PrinterStructure, Project, SliceError};

/// Places assembly-list plates in manifest order (`OrcaSlicer.cpp:5375–5606`).
pub(crate) fn place_cli_assembly_list(
    mut project: Project,
    placement: &AssemblyListPlacement,
    options: AssemblyArrangeOptions,
    preparation: (&PreparationContext, &ConfigOverrides),
) -> Result<Project, SliceError> {
    let fixed_position = fixed_tower_position(&project);
    project.place_fixed_assembly_plates(&placement.arranged);
    let mut session = PlaterSession::with_project(Vec::new(), project);
    session.mark_command_line();
    let packing = (!placement.arranged.is_empty())
        .then(|| ListPacking::prepare(&session, options, preparation))
        .transpose()?;
    let mut positions = session.tower_positions();
    let mut wrote_positions = false;
    for (plate, &filament_count) in placement.filament_counts.iter().enumerate() {
        if let Some(packing) = packing
            .as_ref()
            .filter(|_| placement.arranged.contains(&plate))
        {
            wrote_positions |= packing.pack(&mut session, plate, filament_count, &mut positions)?;
        } else if let Some(position) = fixed_position
            && filament_count > 1
            && real_print_sequence(&session.project, &session.plates, plate)
                != ProcessPrintSequence::ByObject
        {
            set_position(&mut positions, plate, position);
            wrote_positions = true;
        }
    }
    if wrote_positions {
        session.project.apply_plater_edits(&PlaterEdits {
            wipe_tower: Some(positions),
            ..PlaterEdits::NONE
        });
    }
    session
        .plates
        .reload_all_objects(&crate::plater::session::Model(&mut session.project));
    let plate_instances = session.edits().plates;
    session.project.apply_plater_edits(&PlaterEdits {
        plates: plate_instances,
        ..PlaterEdits::NONE
    });
    Ok(session.project)
}

fn fixed_tower_position(project: &Project) -> Option<[f64; 2]> {
    // OrcaSlicer.cpp:4248–4256 captures the pair before FFF defaults are applied.
    let inputs = &project.documents().project_settings_raw;
    let supplied = inputs.contains_key("wipe_tower_x") && inputs.contains_key("wipe_tower_y");
    let printer = &project.settings().printer;
    (!printer.remaining.belt_printer.0 && !supplied)
        .then(|| tower_seed_position(printer.gcode.printer_structure == PrinterStructure::I3, 0.0))
}

struct ListPacking {
    settings: ArrangeSettings,
    config: ArrangeConfig,
    full: DynamicPrintConfig,
}

impl ListPacking {
    fn prepare(
        session: &PlaterSession,
        options: AssemblyArrangeOptions,
        (preparation, overrides): (&PreparationContext, &ConfigOverrides),
    ) -> Result<Self, SliceError> {
        let settings = cli_settings_with_options(session, options);
        let config = params::arrange_config(session.project.settings())?;
        // OrcaSlicer.cpp:3851–4023 rebuilds the purge matrix before the tower
        // footprint reads it during assembly-list arrangement (:5470).
        let prepared = crate::project::effective_config::phases::prepared_source(
            &session.project,
            preparation,
            overrides,
        )?;
        Ok(Self {
            settings,
            config,
            full: DynamicPrintConfig::new(&prepared)?,
        })
    }

    fn pack(
        &self,
        session: &mut PlaterSession,
        plate: usize,
        filament_count: usize,
        positions: &mut TowerPositions,
    ) -> Result<bool, SliceError> {
        // OrcaSlicer.cpp:5409: `partplate_list.select_plate(i)`.
        session.project.set_partplate_curr_index(plate as u32);
        let settings = session.project.settings();
        let sequence = real_print_sequence(&session.project, &session.plates, plate);
        let mut params = params::arrange_params(settings, self.settings, 0.0, Some(sequence));
        let keys: Vec<_> = session.plates.plates[plate]
            .instances
            .iter()
            .copied()
            .collect();
        let mut items: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(index, &key)| {
                let mut item = polygon::instance_arrange_polygon(&session.project, key);
                item.itemid = index as i32;
                item
            })
            .collect();
        let wrapping = settings.process.gcode.enable_wrapping_detection.0
            && !settings.printer.gcode.wrapping_exclude_area.0.is_empty();
        let estimate = !settings.printer.remaining.belt_printer.0
            && ((!params.is_seq_print && filament_count > 1) || wrapping);
        let mut fixed = Vec::new();
        if estimate {
            fixed.push(assembly_list_tower(
                session,
                &self.full,
                plate,
                filament_count,
                positions,
            )?);
        }
        fixed.extend(exclusion_items(settings, &self.full, 1, 0));
        if self.settings.avoid_extrusion_cali_region {
            fixed.extend(PlateList::nonprefered_areas(1));
        }
        params.excluded_regions =
            exclusion_items(settings, &self.full, 1, (1.0 / SCALING_FACTOR) as i64);
        pack_cli_plate(&mut items, &mut fixed, &self.config, &mut params)
            .ok_or(SliceError::AssemblyArrangeFailed)?;
        for (key, mut item) in keys.into_iter().zip(items) {
            session.plates.bed_index_for_current_plate(&mut item, plate);
            session.plates.move_to_plate(&mut item, true);
            finalize::apply(session, key, &item);
        }
        Ok(estimate)
    }
}

fn assembly_list_tower(
    session: &PlaterSession,
    config: &DynamicPrintConfig,
    plate: usize,
    filament_count: usize,
    positions: &mut TowerPositions,
) -> Result<ArrangePolygon, SliceError> {
    // OrcaSlicer.cpp:5432–5479 adds the brim to the base margin for the estimate.
    let brim = config.option("prime_tower_brim_width").float() as f32;
    let is_i3 = config.option("printer_structure").key() == "i3";
    set_position(
        positions,
        plate,
        tower_seed_position(is_i3, if brim < 0.0 { 8.0 } else { brim }),
    );
    let zones = session.plates.imex_zones(&session.project, config);
    let towers = Towers {
        plates: &session.plates,
        project: &session.project,
        config,
        positions: (&positions.0, &positions.1),
        zones: &zones,
    };
    // Use this plate's own footprint and stored tower position.
    let (mut item, position, _) = towers.polygon((plate, plate), filament_count, true, None)?;
    item.bed_idx = plate as i32;
    set_position(positions, plate, position);
    Ok(item)
}

fn set_position((xs, ys): &mut TowerPositions, plate: usize, [x, y]: [f64; 2]) {
    set_at(xs, plate, x);
    set_at(ys, plate, y);
}
