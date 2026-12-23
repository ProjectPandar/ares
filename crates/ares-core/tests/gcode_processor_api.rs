//! Public GCodeProcessor apply_config + process_buffer/finalize boundary.
//! Failure inventory before exposure: missing public entry, different processor
//! accounting, dropped moves/settings, or an unnecessary G-code rewrite.

use ares_core::{GCodeFlavor, ProjectSettings, gcode_processor};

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
