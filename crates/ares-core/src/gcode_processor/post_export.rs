//! G-code preview checks beyond `check_multi_extruder_gcode_valid`:
//! `GCodeViewer::load_as_gcode` containment, `ToolHeightOutside` and
//! `FilamentUnPrintableOnFirstLayer` (`GLCanvas3D.cpp:12314-12535`).

use std::collections::{BTreeMap, BTreeSet};

use crate::project_slice::PrintVolume;
use crate::{
    ExtrusionRole, Project, ProjectBedType, ProjectSettings, SliceError, gcode_processor::EMoveType,
};

use super::chunked_moves::ChunkedMoves;
use super::printable_area::PrintableAreaTracker;
use super::{GCodeCheckResult, GCodeProcessorResult};

pub(crate) fn finalize(
    result: &GCodeProcessorResult,
    project: &Project,
    settings: &ProjectSettings,
    tracker: &PrintableAreaTracker,
    check: &mut GCodeCheckResult,
) -> Result<(), SliceError> {
    let printer = &settings.printer.remaining;
    let max_print_height = printer.printable_height.0 as f32;
    let has_data = result
        .moves
        .iter()
        .any(|m| m.move_type == EMoveType::Extrude && m.extrusion_role != ExtrusionRole::Custom);
    let machine_frame_active =
        crate::project_slice::MachineFrameTransform::from_printer(printer).is_active();
    let is_belt = printer.belt_printer.0 && result.belt_tilt_angle > 0.0;
    let max_layer_z = if is_belt {
        tracker.max_tag_z()
    } else {
        layer_max_z(&result.moves)
    };
    let z = max_layer_z.unwrap_or(0.0);
    let contained = if is_belt {
        tracker.belt_bounds_inside(settings)
    } else {
        PrintVolume::new(project)?.all_paths_inside(&result.moves)
    };
    check.tool_height_outside =
        has_data && !machine_frame_active && (f64::from(z) - f64::from(max_print_height)) >= 1e-6;
    check.toolpath_outside =
        has_data && !contained && (f64::from(max_print_height) - f64::from(z)) >= 1e-6;
    check.filament_printable_conflict = filament_conflicts(settings, &result.moves);
    Ok(())
}

pub(crate) fn check_result(
    error_code: u16,
    check: super::printable_area::PrintableAreaCheck,
) -> (GCodeCheckResult, Vec<u64>) {
    (
        GCodeCheckResult {
            error_code: u32::from(error_code),
            print_area_error_infos: check.print_area_error_infos,
            print_height_error_infos: check.print_height_error_infos,
            ..Default::default()
        },
        check.limit_filament_maps,
    )
}

fn layer_max_z(moves: &ChunkedMoves) -> Option<f32> {
    let mut layer_z = BTreeMap::new();
    for m in moves.iter() {
        if m.move_type == EMoveType::Extrude && m.extrusion_role != ExtrusionRole::Custom {
            layer_z.insert(m.layer_id, m.position[2]);
        }
    }
    layer_z.values().copied().fold(None, |max: Option<f32>, z| {
        Some(max.map_or(z, |m| m.max(z)))
    })
}

fn filament_conflicts(settings: &ProjectSettings, moves: &ChunkedMoves) -> Vec<i32> {
    let temperatures = match settings.project.print.curr_bed_type {
        ProjectBedType::SupertackPlate => {
            &settings.filament.print.supertack_plate_temp_initial_layer.0
        }
        ProjectBedType::CoolPlate => &settings.filament.print.cool_plate_temp_initial_layer.0,
        ProjectBedType::TexturedCoolPlate => {
            &settings
                .filament
                .print
                .textured_cool_plate_temp_initial_layer
                .0
        }
        ProjectBedType::EngineeringPlate => &settings.filament.print.eng_plate_temp_initial_layer.0,
        ProjectBedType::HighTempPlate => &settings.filament.print.hot_plate_temp_initial_layer.0,
        ProjectBedType::TexturedPeiPlate => {
            &settings.filament.print.textured_plate_temp_initial_layer.0
        }
        ProjectBedType::DefaultPlate => return Vec::new(),
    };
    let first: BTreeSet<usize> = moves
        .iter()
        .filter(|m| {
            m.move_type == EMoveType::Extrude
                && m.extrusion_role != ExtrusionRole::Custom
                && m.layer_id == 0
        })
        .map(|m| m.extruder_id as usize)
        .collect();
    first
        .into_iter()
        .filter(|id| temperatures.get(*id).unwrap_or(&temperatures[0]).0 == 0)
        .map(|id| id as i32)
        .collect()
}
