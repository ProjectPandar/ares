use super::{OrcaRunner, OsString, Path, Value, fixture_inputs, fs, json, slice};

#[test]
fn fresh_plate_uses_auto_mapping_over_a_manual_process_preset() {
    compare(Some("Manual"), true);
}

#[test]
fn fresh_plate_keeps_an_auto_process_preset() {
    compare(Some("Auto For Flush"), true);
}

#[test]
fn fresh_plate_defaults_to_auto_mapping_on_one_head() {
    compare(None, false);
}

fn compare(preset_mode: Option<&str>, two_heads: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "fresh plate filament mapping requires Native OrcaSlicer",
        );
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    let mut filaments = filament.clone();
    if two_heads {
        let variant = ["Direct Drive Standard"; 2];
        edit_preset(&root.join("machine.json"), |machine| {
            for (key, value) in [
                ("nozzle_diameter", json!(["0.4", "0.4"])),
                ("extruder_type", json!(["Direct Drive", "Direct Drive"])),
                ("nozzle_volume_type", json!(["Standard", "Standard"])),
                ("printer_extruder_id", json!(["1", "2"])),
                ("printer_extruder_variant", json!(variant)),
                ("extruder_variant_list", json!(variant)),
                ("single_extruder_multi_material", json!("0")),
                ("gcode_flavor", json!("reprapfirmware")),
                ("machine_start_gcode", json!("G90\nM83")),
                ("change_filament_gcode", json!("")),
                ("machine_end_gcode", json!("")),
                ("printer_agent", json!("")),
            ] {
                machine.insert(key.to_owned(), value);
            }
        });
        edit_preset(&root.join("process.json"), |process| {
            for (key, value) in [
                ("filament_map_mode", json!(preset_mode.unwrap())),
                ("print_extruder_id", json!(["1", "2"])),
                ("print_extruder_variant", json!(variant)),
                ("enable_prime_tower", json!("0")),
                ("travel_speed", json!(["150", "150"])),
                ("default_acceleration", json!(["1000", "1000"])),
                ("travel_acceleration", json!(["500", "500"])),
                ("default_jerk", json!(["9", "9"])),
                ("initial_layer_acceleration", json!(["0", "0"])),
                ("outer_wall_filament_id", json!("2")),
                ("inner_wall_filament_id", json!("2")),
                ("bottom_surface_filament_id", json!("2")),
                ("top_surface_filament_id", json!("2")),
                ("internal_solid_filament_id", json!("2")),
                ("sparse_infill_filament_id", json!("2")),
            ] {
                process.insert(key.to_owned(), value);
            }
        });
        let second = root.join("second-filament.json");
        fs::copy(&filament, &second).unwrap();
        edit_preset(&second, |preset| {
            preset.insert("filament_start_gcode".into(), json!(["; second filament"]));
        });
        filaments.push(';');
        filaments.push_str(second.to_str().unwrap());
    }
    let mut argv = vec![
        "--debug",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-filament-ids",
        "1",
        "--slice",
        "0",
    ];
    if two_heads {
        argv.push("--initial-layer-travel-speed=30,70");
    }
    let argv = argv
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let (_, native) = slice(runner.bin(), root, "native", &argv);
    let (_, ares) = slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_map(&native, two_heads, root);
    assert_map(&ares, two_heads, root);
    assert!(
        ares == native,
        "complete ordered G-code differs at {root:?}"
    );
}

fn edit_preset(path: &Path, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut preset = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    edit(&mut preset);
    fs::write(path, serde_json::to_vec_pretty(&preset).unwrap()).unwrap();
}

fn assert_map(gcode: &[u8], two_heads: bool, root: &Path) {
    let gcode = std::str::from_utf8(gcode).unwrap();
    let (map, physical) = if two_heads {
        ("1,2", "0,1")
    } else {
        ("1", "0")
    };
    for (key, expected) in [
        ("filament_map_mode", "Auto For Flush"),
        ("filament_map", map),
        ("filament_map_2", physical),
    ] {
        let prefix = format!("; {key} = ");
        let actual = gcode.lines().find_map(|line| line.strip_prefix(&prefix));
        assert_eq!(actual, Some(expected), "{key} at {root:?}");
    }
    if two_heads {
        assert!(gcode.lines().any(|line| line == "T1"), "{root:?}");
        assert!(
            gcode
                .lines()
                .any(|line| line.starts_with("G1 ") && line.ends_with(" F4200")),
            "second head's first-layer travel feedrate at {root:?}"
        );
    }
}
