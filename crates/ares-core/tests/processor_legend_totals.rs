//! GCodeProcessor filament-change and travel totals read by the preview legend
//! (`GCodeProcessor.cpp:7527-7690,7767-7770`). Failure inventory: initial load
//! miscounted as a filament change, same-extruder filament changes losing
//! load/unload time, extruder switches missing the tool-change time, or travel
//! moves not counted.
use ares_core::{OrcaInt, gcode_processor};

const J1_PROJECT: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");

fn settings(load: f64, unload: f64, change: f64, map: [i32; 2]) -> ares_core::ProjectSettings {
    let project = ares_core::load_project(J1_PROJECT).unwrap();
    let mut settings = project.settings().clone();
    settings.printer.gcode.machine_load_filament_time.0 = load;
    settings.printer.gcode.machine_unload_filament_time.0 = unload;
    settings.printer.gcode.machine_tool_change_time.0 = change;
    settings.project.gcode.filament_map.0 = vec![OrcaInt(map[0]), OrcaInt(map[1])];
    settings
}

#[test]
fn filament_change_totals_follow_extruder_and_same_extruder_changes() {
    let input = "T0\nG0 X5 Y0 F1200\nG1 X10 Y0 E1 F1200\nT1\nG1 X20 Y0 E2 F1200\n";

    let extruder_switch =
        gcode_processor::process_gcode(input, &settings(1.0, 2.0, 3.0, [1, 2]), false, false);
    let stats = extruder_switch.result.print_statistics;
    assert_eq!(stats.total_filament_changes, 0);
    assert_eq!(stats.total_extruder_changes, 1);
    assert_eq!(stats.total_filament_load_time, 2.0);
    assert_eq!(stats.total_filament_unload_time, 0.0);
    assert_eq!(stats.total_tool_change_time, 3.0);
    assert_eq!(stats.total_travel_moves, 1);
    assert_eq!(stats.total_travel_distance, 5.0);

    let same_extruder =
        gcode_processor::process_gcode(input, &settings(1.0, 2.0, 3.0, [1, 1]), false, false);
    let stats = same_extruder.result.print_statistics;
    assert_eq!(stats.total_filament_changes, 1);
    assert_eq!(stats.total_extruder_changes, 0);
    assert_eq!(stats.total_filament_load_time, 2.0);
    assert_eq!(stats.total_filament_unload_time, 2.0);
    assert_eq!(stats.total_tool_change_time, 0.0);
}
