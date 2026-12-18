use std::{ffi::OsString, fs, path::Path};

use super::{
    OrcaRunner, compare_ordered_bytes_generator_only, saved_force_arrange::stage,
    saved_scale::assert_native_geometry,
};
use crate::{
    artifacts, case_support::cli_no_check::run, native_environment,
    native_wall_clock::result_comparison_bytes,
};

struct Case {
    name: &'static str,
    slice: &'static str,
    flags: &'static [&'static str],
    extent: [f64; 2],
    layers: usize,
    differs: bool,
}

const CASES: &[Case] = &[
    Case {
        name: "control",
        slice: "1",
        flags: &[],
        extent: [28.0, 12.0],
        layers: 10,
        differs: false,
    },
    Case {
        name: "largest",
        slice: "1",
        flags: &["--ground-largest-face"],
        extent: [28.0, 12.0],
        layers: 10,
        differs: false,
    },
    Case {
        name: "normal",
        slice: "1",
        flags: &["--ground-face-normal", "1,0,0"],
        extent: [2.0, 12.0],
        layers: 140,
        differs: true,
    },
    Case {
        name: "point",
        slice: "1",
        flags: &["--ground-face-point", "0,-6,0"],
        extent: [28.0, 2.0],
        layers: 60,
        differs: true,
    },
    Case {
        name: "rotate-largest",
        slice: "1",
        flags: &["--rotate-x", "30", "--ground-largest-face"],
        extent: [28.0, 12.0],
        layers: 10,
        differs: false,
    },
    Case {
        name: "rotate-normal",
        slice: "1",
        flags: &["--rotate-x", "30", "--ground-face-normal", "0,1,0"],
        extent: [28.0, 2.0],
        layers: 60,
        differs: true,
    },
    Case {
        name: "scale-normal",
        slice: "1",
        flags: &["--scale", "1.5", "--ground-face-normal", "1,0,0"],
        extent: [3.0, 18.0],
        layers: 210,
        differs: true,
    },
    Case {
        name: "normal-scale",
        slice: "1",
        flags: &["--ground-face-normal", "1,0,0", "--scale", "1.5"],
        extent: [3.0, 18.0],
        layers: 175,
        differs: true,
    },
    Case {
        name: "largest-normal",
        slice: "1",
        flags: &["--ground-largest-face", "--ground-face-normal", "1,0,0"],
        extent: [2.0, 12.0],
        layers: 140,
        differs: true,
    },
    Case {
        name: "normal-largest",
        slice: "1",
        flags: &["--ground-face-normal", "1,0,0", "--ground-largest-face"],
        extent: [28.0, 12.0],
        layers: 10,
        differs: false,
    },
    Case {
        name: "slice-zero-normal",
        slice: "0",
        flags: &["--ground-face-normal", "1,0,0"],
        extent: [2.0, 12.0],
        layers: 140,
        differs: true,
    },
];

#[test]
fn saved_plate_ground_face_transforms_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate ground Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-plate-ground-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(runner.bin(), &root);
    let saved = root.join("saved.3mf");
    let mut control: Option<Vec<u8>> = None;
    let mut failures = Vec::new();
    for case in CASES {
        let argv: Vec<OsString> = ["--slice", case.slice, "--outputdir", "out"]
            .into_iter()
            .chain(case.flags.iter().copied())
            .map(OsString::from)
            .chain([saved.clone().into_os_string()])
            .collect();
        let case_root = root.join(case.name);
        let native = run(runner.bin(), &case_root, "native", &argv);
        let native_cwd = case_root.join("native/cwd");
        if native.status.code() != Some(0) {
            failures.push(format!(
                "Native {} exited {:?}: {}",
                case.name,
                native.status,
                String::from_utf8_lossy(&native.stderr)
            ));
            continue;
        }
        assert_eq!(inventory(&native_cwd), ["plate_1.gcode", "result.json"]);
        let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
        assert_native_geometry(&native_gcode, case.extent, case.layers, &native_cwd);
        let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
        assert_eq!(report["return_code"], 0, "Native {}", case.name);
        if case.name == "control" {
            control = Some(native_gcode.clone());
        } else if case.differs {
            let control = control.as_ref().expect("control ran first");
            if compare_ordered_bytes_generator_only(control, &native_gcode).is_ok() {
                failures.push(format!("Native {} did not change control", case.name));
            }
        }
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root,
            "ares",
            &argv,
        );
        let ares_cwd = case_root.join("ares/cwd");
        if ares.status.code() != Some(0) {
            failures.push(format!(
                "Ares {} exited {:?}: {}",
                case.name,
                ares.status,
                String::from_utf8_lossy(&ares.stderr)
            ));
            continue;
        }
        if inventory(&ares_cwd) != inventory(&native_cwd) {
            failures.push(format!("Ares {} inventory differs", case.name));
            continue;
        }
        let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
        if result_comparison_bytes(&ares_report) != result_comparison_bytes(&native_report) {
            failures.push(format!("Ares {} report differs", case.name));
        }
        let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
        if let Err(difference) = compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode) {
            failures.push(format!("Ares {} G-code differs: {difference}", case.name));
        }
    }
    assert!(
        failures.is_empty(),
        "saved plate ground parity failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn saved_plate_ground_face_failures_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate ground Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-plate-ground-failures-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    stage(runner.bin(), &root);
    let saved = root.join("saved.3mf");
    let cases = [
        (
            "point-miss",
            ["--ground-face-point", "1000,1000,1000"],
            "Invalid params: ground_face_point: no face of any object contains the point",
        ),
        (
            "normal-zero",
            ["--ground-face-normal", "0,0,0"],
            "Invalid params: ground_face_normal expects three comma-separated numbers, got \"0,0,0\"",
        ),
    ];
    for (name, flags, message) in cases {
        let argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
            .into_iter()
            .chain(flags)
            .map(OsString::from)
            .chain([saved.clone().into_os_string()])
            .collect();
        let case_root = root.join(name);
        let native = run(runner.bin(), &case_root, "native", &argv);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root,
            "ares",
            &argv,
        );
        let native_cwd = case_root.join("native/cwd");
        let ares_cwd = case_root.join("ares/cwd");
        assert_eq!(native.status.code(), Some(254), "{name}: {case_root:?}");
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{name}: {case_root:?}"
        );
        assert_eq!(ares.stdout, native.stdout, "{name}: {case_root:?}");
        assert_eq!(ares.stderr, native.stderr, "{name}: {case_root:?}");
        assert_eq!(inventory(&native_cwd), ["result.json"], "{name}");
        assert_eq!(inventory(&ares_cwd), ["result.json"], "{name}");
        let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
        let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
        assert_eq!(report["return_code"], -2, "{name}");
        assert_eq!(
            report["error_string"], "Invalid parameters to the slicer.",
            "{name}"
        );
        assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "{name}: {case_root:?}"
        );
        for cwd in [&native_cwd, &ares_cwd] {
            let log = fs::read_to_string(cwd.join("00000.log")).unwrap();
            assert!(log.contains(message), "{name}: {cwd:?}");
        }
    }
}

fn inventory(cwd: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(cwd.join("out"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
