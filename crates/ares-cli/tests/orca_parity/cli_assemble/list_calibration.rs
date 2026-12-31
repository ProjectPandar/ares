use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::{OrcaRunner, presets};
use crate::{artifacts, runner::repo_root};

#[test]
fn cli_assemble_list_calibration_region_matches_native() {
    for scenario in [
        Scenario {
            label: "bambu-scan",
            vendor: "BBL",
            printer: "Bambu Lab X1 Carbon 0.4 nozzle",
            depth: 230.0,
            scan_first_layer: true,
            expected_g29: Some(("G29 A X121 Y11 I14 J234", "G29 A X121 Y13.9998 I14 J234")),
        },
        Scenario {
            label: "bambu-no-scan",
            vendor: "BBL",
            printer: "Bambu Lab X1 Carbon 0.4 nozzle",
            depth: 230.0,
            scan_first_layer: false,
            expected_g29: Some(("G29 A X121 Y11 I14 J234", "G29 A X121 Y13.9998 I14 J234")),
        },
        Scenario {
            label: "creality",
            vendor: "Creality",
            printer: "Creality Ender-3 0.4 nozzle",
            depth: 210.0,
            scan_first_layer: false,
            expected_g29: None,
        },
    ] {
        compare_scenario(scenario);
    }
}

#[derive(Clone, Copy)]
struct Scenario {
    label: &'static str,
    vendor: &'static str,
    printer: &'static str,
    depth: f32,
    scan_first_layer: bool,
    expected_g29: Option<(&'static str, &'static str)>,
}

fn compare_scenario(scenario: Scenario) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("assembly-list-calibration-{}-", scenario.label))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (settings, filament) = presets(&root, scenario.vendor, scenario.printer);
    let (machine_path, process_path) = settings.split_once(';').unwrap();
    let machine = Path::new(machine_path);
    let mut machine_config: Value = serde_json::from_slice(&fs::read(machine).unwrap()).unwrap();
    machine_config["scan_first_layer"] = json!(u8::from(scenario.scan_first_layer).to_string());
    if scenario.vendor == "BBL" {
        let template = repo_root().join(
            "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle template machine_start_gcode.json",
        );
        let template_config: Value = serde_json::from_slice(&fs::read(template).unwrap()).unwrap();
        machine_config["machine_start_gcode"] = template_config["machine_start_gcode"].clone();
    }
    fs::write(machine, serde_json::to_vec(&machine_config).unwrap()).unwrap();
    let settings = format!("{};{}", machine.display(), process_path);
    fs::write(
        root.join("rect-tall.stl"),
        rectangular_stl(10.0, scenario.depth, 10.0),
    )
    .unwrap();
    let center = if scenario.vendor == "BBL" { 128 } else { 110 };
    fs::write(
        root.join("list.json"),
        json!({"plates":[{"plate_name":"calibration", "need_arrange":true, "objects":[
            {"path":"rect-tall.stl", "count":1, "filaments":[1], "pos_x":[center], "pos_y":[center]}
        ]}]})
        .to_string(),
    )
    .unwrap();
    let native = [
        run_native(&runner, &root, "0", &settings, &filament),
        run_native(&runner, &root, "1", &settings, &filament),
    ];
    assert_success(&native[0], &root.join("native-0"));
    assert_success(&native[1], &root.join("native-1"));
    let control = fs::read_to_string(root.join("native-0/plate_1.gcode")).unwrap();
    let witness = fs::read_to_string(root.join("native-1/plate_1.gcode")).unwrap();
    if let Some((control_g29, witness_g29)) = scenario.expected_g29 {
        assert!(control.lines().any(|line| line.trim() == control_g29));
        assert!(witness.lines().any(|line| line.trim() == witness_g29));
    } else {
        assert!(
            !control
                .lines()
                .any(|line| line.trim().starts_with("G29 A "))
        );
        assert!(
            !witness
                .lines()
                .any(|line| line.trim().starts_with("G29 A "))
        );
    }
    assert_ne!(
        normalized_calibration_gcode(&root.join("native-0/plate_1.gcode")),
        normalized_calibration_gcode(&root.join("native-1/plate_1.gcode"))
    );
    for (value, expected) in [("0", &native[0]), ("1", &native[1])] {
        let actual = run_ares(&root, value, &settings, &filament);
        assert_eq!(actual.status, expected.status, "exit {value}: {root:?}");
        assert_eq!(actual.stdout, expected.stdout, "stdout {value}: {root:?}");
        assert_eq!(actual.stderr, expected.stderr, "stderr {value}: {root:?}");
        let native_dir = root.join(format!("native-{value}"));
        let ares_dir = root.join(format!("ares-{value}"));
        assert_eq!(
            inventory(&ares_dir),
            inventory(&native_dir),
            "inventory {value}"
        );
        assert_eq!(
            normalized_report(&ares_dir),
            normalized_report(&native_dir),
            "report {value}"
        );
        assert_eq!(
            normalized_calibration_gcode(&ares_dir.join("plate_1.gcode")),
            normalized_calibration_gcode(&native_dir.join("plate_1.gcode")),
            "G-code {value}"
        );
    }
}

fn normalized_calibration_gcode(path: &Path) -> Vec<u8> {
    let source = String::from_utf8(normalized_gcode(path)).unwrap();
    let mut normalized = String::new();
    for line in source.lines() {
        if line.starts_with("; estimated first layer printing time") {
            continue;
        } else if line.starts_with("; model label id:") {
            normalized.push_str("; model label id: 0");
        } else if let Some((prefix, _)) = line.split_once("unique label id:") {
            normalized.push_str(prefix);
            normalized.push_str("unique label id: 0");
        } else {
            normalized.push_str(line);
        }
        normalized.push('\n');
    }
    normalized.into_bytes()
}

fn run_native(
    runner: &OrcaRunner,
    root: &Path,
    value: &str,
    settings: &str,
    filament: &str,
) -> Output {
    let dir = format!("native-{value}");
    fs::create_dir_all(root.join(&dir)).unwrap();
    let mut command = Command::new(runner.bin());
    command
        .current_dir(root)
        .args([
            "--slice",
            "1",
            "--outputdir",
            &dir,
            "--load-assemble-list",
            "list.json",
            "--load-settings",
            settings,
            "--load-filaments",
            filament,
        ])
        .arg(format!("--avoid-extrusion-cali-region={value}"));
    let output = super::run_maybe_native(&mut command, root, &dir);
    save_output(root, &dir, &output);
    output
}

fn run_ares(root: &Path, value: &str, settings: &str, filament: &str) -> Output {
    let dir = format!("ares-{value}");
    fs::create_dir_all(root.join(&dir)).unwrap();
    let output = Command::new(ares_binary())
        .current_dir(root)
        .args(["slice", "--plate", "1", "-o"])
        .arg(format!("{dir}/plate_1.gcode"))
        .args([
            "--load-assemble-list",
            "list.json",
            "--load-settings",
            settings,
            "--load-filaments",
            filament,
        ])
        .arg(format!("--avoid-extrusion-cali-region={value}"))
        .output()
        .unwrap();
    save_output(root, &dir, &output);
    output
}

fn ares_binary() -> PathBuf {
    std::env::var_os("ARES_TEST_ARES_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_ares")))
}

fn save_output(root: &Path, dir: &str, output: &Output) {
    fs::write(root.join(format!("{dir}.stdout")), &output.stdout).unwrap();
    fs::write(root.join(format!("{dir}.stderr")), &output.stderr).unwrap();
}

fn assert_success(output: &Output, dir: &Path) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{dir:?}: {:?}",
        output.stderr
    );
    assert_eq!(inventory(dir), ["plate_1.gcode", "result.json"], "{dir:?}");
}

fn rectangular_stl(width: f32, depth: f32, height: f32) -> Vec<u8> {
    let vertices = [
        [0.0, 0.0, 0.0],
        [width, 0.0, 0.0],
        [width, depth, 0.0],
        [0.0, depth, 0.0],
        [0.0, 0.0, height],
        [width, 0.0, height],
        [width, depth, height],
        [0.0, depth, height],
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
