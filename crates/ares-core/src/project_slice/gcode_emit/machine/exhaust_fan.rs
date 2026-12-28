use crate::{
    OrcaBool, OrcaInt, project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::motion::{EmitState, tool_selection::active_filament_config_index};

// GCode.cpp:4468–4485 reduces during-print exhaust speed over eligible writer extruders.
pub(super) fn append_print_start(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &mut EmitState,
) {
    let views = &traversal.resolved.views;
    if !views.runtime_gcode.support_air_filtration.0 {
        return;
    }
    let filament = &views.full.filament.print;
    let ids = state.extruders.ids().to_vec();
    let columns = ids
        .into_iter()
        .map(|tool| active_filament_config_index(state, traversal, tool))
        .collect::<Vec<_>>();
    let activate = &filament.activate_air_filtration.0;
    let during_active = &filament.activate_air_filtration_during_print.0;
    let speeds = &filament.during_print_exhaust_fan_speed.0;
    if let Some(speed) = max_during_print_speed(activate, during_active, speeds, &columns) {
        append_speed(output, speed, views.full.process.print.gcode_comments.0);
    }
}

pub(super) fn append_print_end(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    state: &mut EmitState,
) {
    let views = &traversal.resolved.views;
    if !views.runtime_gcode.support_air_filtration.0 {
        return;
    }
    let filament = &views.full.filament.print;
    let ids = state.extruders.ids().to_vec();
    let columns = ids
        .into_iter()
        .map(|tool| active_filament_config_index(state, traversal, tool))
        .collect::<Vec<_>>();
    if let Some(speed) = max_active_speed(
        &filament.activate_air_filtration.0,
        &filament.activate_air_filtration_on_completion.0,
        &filament.complete_print_exhaust_fan_speed.0,
        &columns,
    ) {
        append_speed(output, speed, views.full.process.print.gcode_comments.0);
    }
}

fn append_speed(output: &mut Vec<u8>, speed: i32, comments: bool) {
    let pwm = (f64::from(speed) / 100.0 * 255.0) as i32;
    let comment = match (comments, speed == 0) {
        (true, true) => " ; disable exhaust fan ",
        (true, false) => " ; enable exhaust fan ",
        (false, _) => "",
    };
    output.extend_from_slice(format!("M106 P3 S{pwm}{comment}\n").as_bytes());
}

fn max_during_print_speed(
    activate: &[OrcaBool],
    during_active: &[OrcaBool],
    speeds: &[OrcaInt],
    used: &[usize],
) -> Option<i32> {
    max_active_speed(activate, during_active, speeds, used)
}

fn max_active_speed(
    activate: &[OrcaBool],
    phase_active: &[OrcaBool],
    speeds: &[OrcaInt],
    used: &[usize],
) -> Option<i32> {
    used.iter()
        .copied()
        .filter(|&index| {
            activate[index.min(activate.len() - 1)].0
                && phase_active[index.min(phase_active.len() - 1)].0
        })
        .map(|index| speeds[index.min(speeds.len() - 1)].0)
        .max()
}
