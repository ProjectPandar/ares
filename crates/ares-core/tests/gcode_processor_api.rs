//! Public GCodeProcessor apply_config + process_buffer/finalize boundary.
//! Failure inventory before exposure: missing public entry, different processor
//! accounting, dropped moves/settings, or an unnecessary G-code rewrite.

use ares_core::{GCodeFlavor, OrcaFloat, OrcaInt, ProjectSettings, gcode_processor};

#[test]
fn public_processor_delegates_handwritten_relative_extrusion() {
    let input = "M83\nG1 X1 E10 F1200\nG90\nG1 X2 E10\n";
    let output = gcode_processor::process_gcode(input, &ProjectSettings::default(), false, false);
    assert_eq!(output.gcode, input.as_bytes());
    assert_eq!(output.result.filament_diameters, [1.75]);
    assert_eq!(output.result.filament_densities, [0.0]);
    assert_eq!(
        format!("{:.2}", output.result.print_statistics.total_used_filament),
        "20.00"
    );
    let extrusion = output
        .result
        .moves
        .iter()
        .filter(|vertex| {
            vertex.move_type == gcode_processor::EMoveType::Extrude && !vertex.internal_only
        })
        .collect::<Vec<_>>();
    assert_eq!(extrusion.len(), 2);
    assert_eq!(extrusion[0].gcode_id, 2);
    assert_eq!(extrusion[1].gcode_id, 4);
    // `GCodeProcessor.cpp:84,5351-5365,4198`: the first extrusion ends at
    // Z=0, is rewritten to `DEFAULT_TOOLPATH_HEIGHT` (0.2f), and becomes the
    // next line's start Z, so the second extrusion stores [2, 0, 0.2].
    assert_eq!(extrusion[1].position, [2.0, 0.0, 0.2]);
    assert_eq!(extrusion[1].delta_extruder, 10.0);
}

#[test]
fn public_processor_fast_arc_matches_general_path_full_turn_and_signed_zero() {
    let settings = ProjectSettings::default();
    // GCodeProcessor.cpp:6185-6196: from 0,0 with I1 J0 and endpoint -1,0,
    // cross is 0 and dot is 2, so atan2 gives 0; clockwise subtracts 2 PI,
    // and length 2 PI * 1 > 0.001, so Native makes a full turn.
    let full_turn = "G1 X0 Y0 F1200\nG2 X-1 Y0 I1 J0 F1200\n";
    let output = gcode_processor::process_gcode(full_turn, &settings, false, false);
    assert!(output.result.moves.len() > 1);

    let negative_zero = "G1 X0 Y0 F1200\nG2 X-0 Y1 I1 J0 F1200\n";
    let output = gcode_processor::process_gcode(negative_zero, &settings, false, false);
    let last = output.result.moves.last().expect("arc emits moves");
    assert_eq!(last.position[0].to_bits(), 0.0_f32.to_bits());
}
#[test]
fn public_processor_matches_native_marlin_junction_deviation_start() {
    let mut settings = ProjectSettings::default();
    settings.printer.gcode.gcode_flavor = GCodeFlavor::MarlinFirmware;
    settings.printer.machine.machine_max_junction_deviation.0[0].0 = 0.0;
    let input = "M201 X1000 Y1000 Z500 E5000\nM203 X500 Y500 Z12 E120\nM205 X9 Y9 Z0.2 E2.5 J0.01\nM204 P1000 T1000\nG1 X100 F6000\nG1 X200 F6000\n";
    let output = gcode_processor::process_gcode(input, &settings, false, false);
    assert_eq!(
        format!("{:.6}", output.result.print_statistics.normal_time),
        "2.099956"
    );
}

#[test]
fn public_processor_keeps_classic_jerk_for_nonpositive_live_junction_deviation() {
    for junction_deviation in ["0", "-0.01"] {
        let mut settings = ProjectSettings::default();
        settings.printer.gcode.gcode_flavor = GCodeFlavor::MarlinFirmware;
        let input = format!(
            "M201 X1000 Y1000 Z500 E5000\nM203 X500 Y500 Z12 E120\nM205 X9 Y9 Z0.2 E2.5 J{junction_deviation}\nM204 P1000 T1000\nG1 X100 F6000\nG1 X200 F6000\n"
        );
        let output = gcode_processor::process_gcode(&input, &settings, false, false);
        assert_eq!(
            format!("{:.6}", output.result.print_statistics.normal_time),
            "2.082810",
            "M205 J{junction_deviation}"
        );
    }
}

#[test]
fn public_processor_resets_pressure_advance_without_a_command() {
    let settings = ProjectSettings::default();
    let square = "M83\nG90\nG1 X10 Y10 Z0.2 F12000\nG1 X50 Y10 E2 F3000\nG1 X50 Y50 E2\nG1 X10 Y50 E2\nG1 X10 Y10 E2\n";
    let with_pa =
        gcode_processor::process_gcode(&format!("M900 K0.05\n{square}"), &settings, false, false);
    assert!(with_pa.result.moves.iter().any(|vertex| {
        vertex.move_type == gcode_processor::EMoveType::Extrude
            && (vertex.pressure_advance - 0.05).abs() < 1e-6
    }));
    let without_pa = gcode_processor::process_gcode(square, &settings, false, false);
    assert!(
        without_pa
            .result
            .moves
            .iter()
            .filter(|vertex| vertex.move_type == gcode_processor::EMoveType::Extrude)
            .all(|vertex| vertex.pressure_advance == 0.0)
    );
}

#[test]
fn reprapfirmware_g10_sets_preview_temperature() {
    let mut settings = ProjectSettings::default();
    settings.printer.gcode.gcode_flavor = GCodeFlavor::RepRapFirmware;
    let input = "M104 S210 T0\nG10 P0 S200\nG90\nM83\nG1 X10 Y10 Z0.2 F3000\nG1 X20 Y10 E1 F1200\nG10 P0 S0\nG1 X30 Y10 E1 F1200\nG10 P0 S190\nG1 X40 Y10 E1 F1200\n";
    let output = gcode_processor::process_gcode(input, &settings, false, false);
    let temperatures: Vec<f32> = output
        .result
        .moves
        .iter()
        .filter(|vertex| vertex.move_type == gcode_processor::EMoveType::Extrude)
        .map(|vertex| vertex.temperature)
        .collect();
    assert!(!temperatures.is_empty());
    for expected in [0.0_f32, 190.0] {
        assert!(
            temperatures
                .iter()
                .any(|temperature| (temperature - expected).abs() < 1e-3),
            "{expected}: {temperatures:?}"
        );
    }
}

fn extrusion_temperatures(gcode: &str, filaments: usize, bbl: bool, imex: bool) -> Vec<f32> {
    let mut settings = ProjectSettings::default();
    settings.printer.gcode.gcode_flavor = GCodeFlavor::MarlinFirmware;
    settings.filament.gcode.filament_diameter.0 = vec![OrcaFloat(1.75); filaments];
    settings.filament.gcode.filament_density.0 = vec![OrcaFloat(1.24); filaments];
    settings.project.gcode.filament_map.0 = vec![OrcaInt(1); filaments];
    settings.printer.gcode.is_imex.0 = imex;
    let output = gcode_processor::process_gcode(gcode, &settings, bbl, false);
    output
        .result
        .moves
        .iter()
        .filter(|vertex| vertex.move_type == gcode_processor::EMoveType::Extrude)
        .map(|vertex| vertex.temperature)
        .collect()
}

#[test]
fn nozzle_temperature_t_word_follows_selected_tool() {
    let extrude = "G90\nM83\nG1 X10 Y10 Z0.2 F3000\nG1 X20 Y10 E1 F1200\n";
    for off in ["M104 S0 T1\n", "M109 S0 T1\n", "M109 R0 T1\n"] {
        let temperatures =
            extrusion_temperatures(&format!("M104 S210 T0\n{off}{extrude}"), 1, false, false);
        assert!(
            temperatures
                .last()
                .is_some_and(|temperature| (temperature - 210.0).abs() < 1e-3),
            "{off}: {temperatures:?}"
        );
    }
    let temperatures =
        extrusion_temperatures(&format!("T1\nM109 T1 S215\n{extrude}"), 1, false, false);
    assert!(
        temperatures
            .last()
            .is_some_and(|temperature| (temperature - 215.0).abs() < 1e-3),
        "{temperatures:?}"
    );
    let temperatures = extrusion_temperatures(
        &format!("T0\nM104 S200\nM104 S230 T1\n{extrude}T1\nG1 X30 Y10 E1 F1200\n"),
        2,
        false,
        false,
    );
    assert!(temperatures.len() >= 2, "{temperatures:?}");
    assert!((temperatures[0] - 200.0).abs() < 1e-3, "{temperatures:?}");
    assert!(
        (temperatures.last().unwrap() - 230.0).abs() < 1e-3,
        "{temperatures:?}"
    );
    for (bbl, imex) in [(true, false), (false, true)] {
        let temperatures =
            extrusion_temperatures(&format!("T0\nM104 S220 T1\n{extrude}"), 2, bbl, imex);
        assert!(
            temperatures
                .last()
                .is_some_and(|temperature| (temperature - 220.0).abs() < 1e-3),
            "bbl={bbl} imex={imex}: {temperatures:?}"
        );
    }
}

#[test]
fn manual_tool_change_comment_updates_selected_tool() {
    let mut settings = ProjectSettings::default();
    settings.printer.gcode.gcode_flavor = GCodeFlavor::MarlinFirmware;
    settings.filament.gcode.filament_diameter.0 = vec![OrcaFloat(1.75); 2];
    settings.filament.gcode.filament_density.0 = vec![OrcaFloat(1.24); 2];
    settings.project.gcode.filament_map.0 = vec![OrcaInt(1); 2];
    settings.printer.gcode.manual_filament_change.0 = true;
    let input = "M104 S210 T0\n; MANUAL_TOOL_CHANGE T1\nM104 S205 T0\nG90\nM83\nG1 X10 Y10 Z0.2 F3000\nG1 X20 Y10 E1 F1200\n";
    let output = gcode_processor::process_gcode(input, &settings, false, false);
    let last = output
        .result
        .moves
        .iter()
        .rev()
        .find(|vertex| vertex.move_type == gcode_processor::EMoveType::Extrude)
        .expect("extrusion");
    assert!(
        (last.temperature - 0.0).abs() < 1e-3,
        "manual tool change should make T0 another tool: {}",
        last.temperature
    );
}

#[test]
fn klipper_move_speed_uses_cxx_stof_prefix() {
    let mut settings = ProjectSettings::default();
    settings.printer.gcode.gcode_flavor = GCodeFlavor::Klipper;
    let input = |speed: &str| {
        format!(
            "G90\nG1 Z10 F600\nSAVE_GCODE_STATE NAME=park\nG1 X20 Y20 F3000\nRESTORE_GCODE_STATE NAME=park MOVE=1 MOVE_SPEED={speed}\nG1 X30 Y10 E1 F1200\n"
        )
    };
    let prefixed = gcode_processor::process_gcode(&input("50mm"), &settings, false, false);
    let numeric = gcode_processor::process_gcode(&input("50"), &settings, false, false);
    assert_eq!(
        prefixed.result.print_statistics.normal_time,
        numeric.result.print_statistics.normal_time
    );
    assert!(prefixed.result.print_statistics.normal_time.is_finite());
}
