use super::slice_pair;

#[path = "cli_imex_plate_routing/firmware_frame.rs"]
mod firmware_frame;

#[path = "cli_imex_plate_routing/heaters.rs"]
mod heaters;

#[path = "cli_imex_plate_routing/startup.rs"]
mod startup;

#[path = "cli_imex_plate_routing/validation.rs"]
mod validation;

#[path = "cli_imex_plate_routing/whole_file.rs"]
mod whole_file;

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/imex-plate-routing"
);

fn assert_copy_mode(case: &str) {
    let input = std::fs::read(format!("{FIXTURES}/{case}.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair(case, &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        let modes: Vec<_> = gcode
            .lines()
            .filter(|line| line.starts_with("SET_PRINT_MODE "))
            .collect();
        assert_eq!(modes, ["SET_PRINT_MODE MODE=COPY"]);
    }
}

#[test]
fn absent_plate_mode_uses_the_process_mode() {
    assert_copy_mode("process-copy");
}

#[test]
fn selected_plate_mode_overrides_the_process_mode() {
    assert_copy_mode("plate-copy");
}

#[test]
fn selected_plate_head_map_round_trips_through_startup_template() {
    let input = std::fs::read(format!("{FIXTURES}/head-filament-map.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair("head-filament-map", &input, 0) else {
        return;
    };
    for gcode in [native.unwrap(), ares.unwrap()] {
        assert!(gcode.lines().any(|line| line == "; selected-head-map=1:1"));
    }
}

fn routing_commands(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .map(|line| line.split(';').next().unwrap().trim())
        .filter(|line| matches!(*line, "T0" | "T1") || line.starts_with("SET_PRESSURE_ADVANCE "))
        .collect()
}

#[test]
fn idex_primary_selects_both_model_tools_with_unqualified_pressure_advance() {
    let input = std::fs::read(format!("{FIXTURES}/idex-two-colours.3mf")).unwrap();
    let Some([(_, native), (_, ares)]) = slice_pair("idex-two-colours", &input, 0) else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    let commands = routing_commands(&native);
    assert!(commands.contains(&"T0"));
    assert!(commands.contains(&"T1"));
    assert!(commands.contains(&"SET_PRESSURE_ADVANCE ADVANCE=0.021"));
    assert!(commands.contains(&"SET_PRESSURE_ADVANCE ADVANCE=0.036"));
    assert_eq!(routing_commands(&ares), commands);
}
