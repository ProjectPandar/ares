//! PrintConfig.cpp:600-615 and PresetBundle.cpp:7796-7839: legacy keys in
//! every authored preset layer must be converted before the layer is overlaid.
#![cfg(target_os = "linux")]

use std::fs;

use crate::{artifacts, load_settings_cli::banner_normalized, runner::OrcaRunner};

struct StockCase {
    name: &'static str,
    machine: &'static str,
    process: &'static str,
    filament: &'static str,
    clearance_radius: &'static str,
}

#[test]
fn inherited_legacy_radius_from_p1p_parent_matches_native() {
    compare_stock_case(StockCase {
        name: "bambu-p1p",
        machine: "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab P1P 0.4 nozzle.json",
        process: "OrcaSlicer/resources/profiles/BBL/process/0.20mm Standard @BBL P1P.json",
        filament: "OrcaSlicer/resources/profiles/BBL/filament/Bambu PLA Basic @BBL P1P.json",
        clearance_radius: "68",
    });
}

#[test]
fn inherited_legacy_radius_replaces_neptune_canonical_parent_value() {
    compare_stock_case(StockCase {
        name: "elegoo-neptune-3-pro",
        machine: "OrcaSlicer/resources/profiles/Elegoo/machine/EN3SERIES/Elegoo Neptune 3 Pro 0.4 nozzle.json",
        process: "OrcaSlicer/resources/profiles/Elegoo/process/EN3SERIES/0.20mm Standard @Elegoo N3Pro 0.4 nozzle.json",
        filament: "OrcaSlicer/resources/profiles/Elegoo/filament/EN3SERIES/Elegoo PLA @EN3 Series.json",
        clearance_radius: "68",
    });
}

#[test]
fn canonical_a1_radius_and_inherited_tool_change_time_match_native() {
    compare_stock_case(StockCase {
        name: "bambu-a1",
        machine: "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab A1 0.4 nozzle.json",
        process: "OrcaSlicer/resources/profiles/BBL/process/0.20mm Standard @BBL A1.json",
        filament: "OrcaSlicer/resources/profiles/BBL/filament/Bambu PLA Basic @BBL A1.json",
        clearance_radius: "73",
    });
}

fn compare_stock_case(case: StockCase) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("inherited-legacy-{}-", case.name))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = crate::runner::repo_root();
    let machine = repo.join(case.machine);
    let process = repo.join(case.process);
    let filament = repo.join(case.filament);
    let settings = format!("{};{}", machine.display(), process.display());
    let input = root.join("cube20.stl");
    fs::write(&input, cube_stl(20.0)).unwrap();
    let native_output = root.join("native-output");
    fs::create_dir(&native_output).unwrap();
    let native_args = [
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        native_output.display().to_string(),
        "--load-settings".to_owned(),
        settings.clone(),
        "--load-filaments".to_owned(),
        filament.display().to_string(),
        "--arrange".to_owned(),
        "0".to_owned(),
        input.display().to_string(),
    ];
    crate::runner::stages::run(
        runner.bin(),
        native_args,
        crate::runner::stages::Stage::Slice,
        &root,
    )
    .unwrap();
    let native = fs::read(native_output.join("plate_1.gcode")).unwrap();
    assert_header_value(&native, "extruder_clearance_radius", case.clearance_radius);
    assert_header_value(&native, "machine_tool_change_time", "0");

    let ares_output = root.join("ares.gcode");
    let ares = crate::runner::application::cli_command()
        .current_dir(&root)
        .args([
            "slice",
            "--load-settings",
            &settings,
            "--load-filaments",
            filament.to_str().unwrap(),
            "--arrange",
            "0",
            "-o",
            ares_output.to_str().unwrap(),
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        ares.status.success(),
        "Ares rejected {}: {}",
        case.name,
        String::from_utf8_lossy(&ares.stderr)
    );
    let ares = fs::read(ares_output).unwrap();
    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "whole-file divergence for {} at {}",
        case.name,
        root.display()
    );
}

fn assert_header_value(gcode: &[u8], key: &str, expected: &str) {
    let prefix = format!("; {key} = ");
    let text = String::from_utf8_lossy(gcode);
    let line = text
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("missing {key} header"));
    assert_eq!(line, format!("{prefix}{expected}"));
}

fn cube_stl(edge: f32) -> Vec<u8> {
    let vertices = [
        [100.0, 100.0, 0.0],
        [100.0 + edge, 100.0, 0.0],
        [100.0 + edge, 100.0 + edge, 0.0],
        [100.0, 100.0 + edge, 0.0],
        [100.0, 100.0, edge],
        [100.0 + edge, 100.0, edge],
        [100.0 + edge, 100.0 + edge, edge],
        [100.0, 100.0 + edge, edge],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend(12_u32.to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}
