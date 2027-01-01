//! G-code preview checks beyond `check_multi_extruder_gcode_valid`:
//! `GCodeViewer::load_as_gcode` containment, `ToolHeightOutside` and
//! `FilamentUnPrintableOnFirstLayer` (`GLCanvas3D.cpp:12314-12535`).

mod belt;
mod layers;

use crate::{
    ExtrusionRole, Project, ProjectBedType, ProjectSettings, SliceError,
    gcode_processor::EMoveType, options::vector_at::int_def,
};

use super::{GCodeCheckResult, GCodeProcessorResult};

pub(crate) struct Inputs<'a> {
    pub(crate) project: &'a Project,
    pub(crate) settings: &'a ProjectSettings,
    pub(crate) first_layer_filaments: &'a [usize],
    pub(crate) model_bbox: Option<([f64; 3], [f64; 3])>,
}

pub(crate) fn finalize(
    result: &mut GCodeProcessorResult,
    inputs: Inputs<'_>,
    check: &mut GCodeCheckResult,
) -> Result<(), SliceError> {
    let Inputs {
        project,
        settings,
        first_layer_filaments,
        model_bbox,
    } = inputs;
    let printer = &settings.printer.remaining;
    let max_print_height = f64::from(printer.printable_height.0 as f32);
    let has_data = result
        .moves
        .iter()
        .any(|m| m.move_type == EMoveType::Extrude && m.extrusion_role != ExtrusionRole::Custom);
    let machine_frame_active =
        crate::project_slice::MachineFrameTransform::from_printer(printer).is_active();
    let (last_layer_z, contained, belt_view_transform) =
        match belt::analyze(result, project, settings, model_bbox) {
            Some(belt) => (belt.last_layer_z, belt.contained, belt.transform),
            None => {
                let (_, z) = layers::viewer_layers(&result.moves, None);
                // The recorded moves are relative to their plate.
                let contained = crate::project_slice::PrintVolume::at(project, (0.0, 0.0))?
                    .all_paths_inside(&result.moves);
                (z, contained, None)
            }
        };
    result.belt_view_transform = belt_view_transform;
    let z = last_layer_z.unwrap_or(0.0);
    check.tool_height_outside = has_data && !machine_frame_active && (z - max_print_height) >= 1e-6;
    check.toolpath_outside = has_data && !contained && (max_print_height - z) >= 1e-6;
    check.filament_printable_conflict = filament_conflicts(settings, first_layer_filaments);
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

fn filament_conflicts(settings: &ProjectSettings, first_layer_filaments: &[usize]) -> Vec<i32> {
    let print = &settings.filament.print;
    let (temperatures, key) = match settings.project.print.curr_bed_type {
        ProjectBedType::SupertackPlate => (
            &print.supertack_plate_temp_initial_layer.0,
            "supertack_plate_temp_initial_layer",
        ),
        ProjectBedType::CoolPlate => (
            &print.cool_plate_temp_initial_layer.0,
            "cool_plate_temp_initial_layer",
        ),
        ProjectBedType::TexturedCoolPlate => (
            &print.textured_cool_plate_temp_initial_layer.0,
            "textured_cool_plate_temp_initial_layer",
        ),
        ProjectBedType::EngineeringPlate => (
            &print.eng_plate_temp_initial_layer.0,
            "eng_plate_temp_initial_layer",
        ),
        ProjectBedType::HighTempPlate => (
            &print.hot_plate_temp_initial_layer.0,
            "hot_plate_temp_initial_layer",
        ),
        ProjectBedType::TexturedPeiPlate => (
            &print.textured_plate_temp_initial_layer.0,
            "textured_plate_temp_initial_layer",
        ),
        ProjectBedType::DefaultPlate => return Vec::new(),
    };
    first_layer_filaments
        .iter()
        .filter(|id| int_def(temperatures, **id, key) == 0)
        .map(|id| *id as i32)
        .collect()
}
