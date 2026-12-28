#![cfg(unix)]
//! Plate retargeting, bounded manual filament maps, printer default bed type
//! and the no-display diagnostic.

use std::{ffi::OsString, fs, path::Path, process::Command};

use serde_json::{Value, json};

use crate::{OrcaRunner, case_support::cli_no_check::run, runner::repo_root};

use super::{Case, joined};

const CUBE: &str = "tests/parity/cube10.stl";

fn cube_stl() -> Vec<u8> {
    let mut out = String::from("solid cube\n");
    let v = [
        (0, 0, 0),
        (10, 0, 0),
        (10, 10, 0),
        (0, 10, 0),
        (0, 0, 10),
        (10, 0, 10),
        (10, 10, 10),
        (0, 10, 10),
    ];
    for (a, b, c, d) in [
        (0, 2, 3, 1),
        (4, 5, 7, 6),
        (0, 1, 5, 4),
        (2, 6, 7, 3),
        (0, 4, 6, 2),
        (1, 3, 7, 5),
    ] {
        for tri in [[a, b, c], [a, c, d]] {
            out.push_str("facet normal 0 0 0\nouter loop\n");
            for vertex in tri {
                let (x, y, z) = v[vertex];
                out.push_str(&format!("vertex {x} {y} {z}\n"));
            }
            out.push_str("endloop\nendfacet\n");
        }
    }
    out.push_str("endsolid cube\n");
    out.into_bytes()
}

fn labels(gcode: &[u8]) -> Vec<String> {
    let mut found: Vec<_> = String::from_utf8_lossy(gcode)
        .lines()
        .filter_map(|line| {
            line.strip_prefix("start printing object, unique label id: ")
                .map(str::to_owned)
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn retargeting_a_saved_plate_grid_keeps_every_object_like_native() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let x1c_machine = profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let x1c_process = profiles.join("BBL/process/0.20mm Standard @BBL X1C.json");
    let x1c_filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let h2s_machine = profiles.join("BBL/machine/Bambu Lab H2S 0.4 nozzle.json");
    let h2s_process = profiles.join("BBL/process/0.20mm Standard @BBL H2S.json");
    let a1m_machine = profiles.join("BBL/machine/Bambu Lab A1 mini 0.4 nozzle.json");
    let a1m_process = profiles.join("BBL/process/0.20mm Standard @BBL A1M.json");
    for (label, plate, machine, process, plates) in [
        (
            "larger",
            2,
            &h2s_machine,
            &h2s_process,
            json!([
                {"plate_name": "p1", "need_arrange": false, "objects": [{"path": "", "count": 1, "filaments": [1], "pos_x": [120.0], "pos_y": [120]}]},
                {"plate_name": "p2", "need_arrange": false, "objects": [
                    {"path": "", "count": 1, "filaments": [1], "pos_x": [20.0], "pos_y": [120]},
                    {"path": "", "count": 1, "filaments": [1], "pos_x": [120.0], "pos_y": [120]}
                ]}
            ]),
        ),
        (
            "smaller",
            1,
            &a1m_machine,
            &a1m_process,
            json!([
                {"plate_name": "p1", "need_arrange": false, "objects": [
                    {"path": "", "count": 1, "filaments": [1], "pos_x": [150.0], "pos_y": [120]},
                    {"path": "", "count": 1, "filaments": [1], "pos_x": [230.0], "pos_y": [120]}
                ]},
                {"plate_name": "p2", "need_arrange": false, "objects": [{"path": "", "count": 1, "filaments": [1], "pos_x": [120.0], "pos_y": [120]}]}
            ]),
        ),
    ] {
        let case = Case::new(label);
        let stl = case.write("cube.stl", &cube_stl());
        let mut plates = json!({"plates": plates});
        for plate_value in plates["plates"].as_array_mut().unwrap() {
            for object in plate_value["objects"].as_array_mut().unwrap() {
                object["path"] = json!(stl.to_str().unwrap());
            }
        }
        let list = case.write_json("plates.json", &plates);
        let project_argv: Vec<OsString> = vec![
            "--load-settings".into(),
            joined(&[x1c_machine.clone(), x1c_process.clone()]),
            "--load-filaments".into(),
            x1c_filament.clone().into_os_string(),
            "--load-assemble-list".into(),
            list.into_os_string(),
            "--export-3mf".into(),
            "project.3mf".into(),
            "--outputdir".into(),
            "out".into(),
        ];
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            panic!("ARES_ORCA_BIN required")
        };
        let generated = run(runner.bin(), &case.root, "native", &project_argv);
        assert!(
            generated.status.success(),
            "native project export failed; {:?}",
            case.root
        );
        let project = case.root.join("native/cwd/out/project.3mf");
        let project = case.write("project.3mf", &fs::read(&project).unwrap());
        fs::remove_dir_all(case.root.join("native")).unwrap();
        let slice_argv: Vec<OsString> = vec![
            "--datadir".into(),
            case.root.join("datadir").into_os_string(),
            "--load-settings".into(),
            joined(&[machine.clone(), process.clone()]),
            "--arrange".into(),
            "1".into(),
            "--slice".into(),
            plate.to_string().into(),
            "--outputdir".into(),
            "out".into(),
            project.into_os_string(),
        ];
        let (native_cwd, ares_cwd) = case.compare(&slice_argv, true);
        let native_gcode = fs::read(native_cwd.join(format!("out/plate_{plate}.gcode"))).unwrap();
        let ares_gcode = fs::read(ares_cwd.join(format!("out/plate_{plate}.gcode"))).unwrap();
        assert_eq!(
            labels(&ares_gcode),
            labels(&native_gcode),
            "{label}; {:?}",
            case.root
        );
        assert_eq!(
            labels(&ares_gcode).len(),
            if label == "larger" { 2 } else { 2 },
            "{label}; {:?}",
            case.root
        );
    }
}

#[test]
fn manual_filament_map_values_are_bounded_at_the_print_check_like_native() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let missing_span =
        include_bytes!("../../../../../tests/parity/imex-plate-routing/missing-span.3mf");
    let case = Case::new("manual-map-missing-span");
    let input = case.write("in.3mf", missing_span);
    let argv: Vec<OsString> = vec![
        "--filament-map-mode".into(),
        "Manual".into(),
        "--filament-map".into(),
        "0,1".into(),
        "--slice".into(),
        "0".into(),
        "--export-3mf".into(),
        "o.3mf".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    case.compare(&argv, false);

    let x2d = include_bytes!(
        "../../../../../tests/parity/per-head-retraction-column/x2d_pla_bowden_nozzle_placeholder.3mf"
    );
    let case = Case::new("manual-map-x2d");
    let input = case.write("in.3mf", x2d);
    let argv: Vec<OsString> = vec![
        "--filament-map-mode".into(),
        "Manual".into(),
        "--filament-map".into(),
        "-1,1".into(),
        "--export-settings".into(),
        "s.json".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let (native_cwd, ares_cwd) = case.compare(&argv, true);
    let read_map = |cwd: &Path| -> Vec<String> {
        let value: Value = serde_json::from_slice(&fs::read(cwd.join("s.json")).unwrap()).unwrap();
        value["filament_map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        read_map(&ares_cwd),
        read_map(&native_cwd),
        "{:?}",
        case.root
    );
}

#[test]
fn printer_default_bed_type_follows_loaded_printer_when_bundle_exists() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Qidi/machine/Qidi X-Plus 5 0.4 nozzle.json");
    let process = profiles.join("Qidi/process/0.20mm High Quality @X-Plus 5.json");
    let filament = profiles.join("Qidi/filament/Bambu ABS @0.2 nozzle.json");
    for (label, bundle) in [("bundle", true), ("no-bundle", false)] {
        let case = Case::new(label);
        let datadir = case.root.join("datadir");
        fs::create_dir_all(&datadir).unwrap();
        if bundle {
            std::os::unix::fs::symlink(&profiles, datadir.join("system")).unwrap();
        }
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            datadir.into_os_string(),
            "--load-settings".into(),
            joined(&[machine.clone(), process.clone()]),
            "--load-filaments".into(),
            filament.clone().into_os_string(),
            "--export-settings".into(),
            "s.json".into(),
            "--outputdir".into(),
            "out".into(),
            repo_root().join(CUBE).into_os_string(),
        ];
        let (native_cwd, ares_cwd) = case.compare(&argv, true);
        let bed = |cwd: &Path| -> String {
            let value: Value =
                serde_json::from_slice(&fs::read(cwd.join("s.json")).unwrap()).unwrap();
            value["curr_bed_type"].as_str().unwrap().to_owned()
        };
        assert_eq!(bed(&ares_cwd), bed(&native_cwd), "{label}; {:?}", case.root);
        assert_eq!(
            bed(&ares_cwd),
            if bundle {
                "Textured PEI Plate"
            } else {
                "Cool Plate"
            }
        );
    }
}

#[test]
fn no_action_message_is_printed_without_a_graphical_session() {
    for display in [None, Some(":0")] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ares"));
        command
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("WAYLAND_SOCKET");
        if let Some(display) = display {
            command.env("DISPLAY", display);
        }
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.starts_with(
                "Neither DISPLAY nor a Wayland socket found, GUI mode not available.\n\n"
            ),
            "{stderr}"
        );
        assert!(!stderr.contains("WAYLAND_DISPLAY set"));
    }
}
