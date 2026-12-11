use std::{fs, path::Path};

use serde_json::Value;

use super::super::export_3mf_sliced::{comparator, invoke, write_saved_input};
use crate::OrcaRunner;

#[test]
fn cli_saved_sliced_3mf_reexport_preserves_archive_and_streams() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    let input_cwd = root.join("input/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    fs::create_dir_all(input_cwd.join("out")).unwrap();

    write_saved_input(&runner, &source);
    let sliced_argv = [
        "--slice",
        "1",
        "--arrange",
        "0",
        "--export-3mf",
        "saved-sliced.3mf",
        "saved.3mf",
    ];
    fs::copy(source.join("saved.3mf"), input_cwd.join("saved.3mf")).unwrap();
    assert_eq!(invoke(runner.bin(), &input_cwd, &sliced_argv), Some(0));
    let saved_sliced = fs::read(input_cwd.join("saved-sliced.3mf")).unwrap();

    for (case, arrange) in [("off", "0"), ("on", "1")] {
        let native_cwd = root.join(format!("native-{case}/cwd"));
        let ares_cwd = root.join(format!("ares-{case}/cwd"));
        for cwd in [&native_cwd, &ares_cwd] {
            fs::create_dir_all(cwd.join("out")).unwrap();
            fs::write(cwd.join("saved-sliced.3mf"), &saved_sliced).unwrap();
        }
        let argv = [
            "--slice",
            "1",
            "--arrange",
            arrange,
            "--export-3mf",
            "export.3mf",
            "saved-sliced.3mf",
        ];
        assert_eq!(invoke(runner.bin(), &native_cwd, &argv), Some(0));
        assert_eq!(
            invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, &argv),
            Some(0),
            "saved sliced arrange {arrange} failed in {case} case"
        );

        let native_report = report(&native_cwd);
        let ares_report = report(&ares_cwd);
        assert_eq!(native_report["return_code"], 0);
        assert_eq!(ares_report["return_code"], 0);
        assert_eq!(native_report, ares_report);
        for stream in ["stdout.log", "stderr.log"] {
            assert_eq!(
                fs::read(root.join(format!("native-{case}/{stream}"))).unwrap(),
                fs::read(root.join(format!("ares-{case}/{stream}"))).unwrap(),
                "saved sliced arrange {arrange} {stream} differs"
            );
        }

        comparator::compare_members(
            comparator::read_members(&native_cwd.join("export.3mf")),
            comparator::read_members(&ares_cwd.join("export.3mf")),
        );
        for cwd in [&native_cwd, &ares_cwd] {
            assert!(!cwd.join("plate_1.gcode").exists());
            assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);
        }
    }
}

#[test]
fn cli_saved_sliced_3mf_align_to_y_axis_matches_native_archive() {
    assert_align_case(
        "align",
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--align-to-y-axis",
            "--export-3mf",
            "export.3mf",
            "saved-sliced.3mf",
        ],
    );
}

#[test]
fn cli_saved_sliced_3mf_align_with_rotations_matches_native_archive() {
    assert_align_case(
        "both",
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--allow-rotations",
            "--align-to-y-axis",
            "--export-3mf",
            "export.3mf",
            "saved-sliced.3mf",
        ],
    );
}

#[test]
fn cli_saved_sliced_3mf_align_without_arrange_matches_native_archive() {
    assert_align_case(
        "off",
        &[
            "--slice",
            "1",
            "--arrange",
            "0",
            "--align-to-y-axis",
            "--export-3mf",
            "export.3mf",
            "saved-sliced.3mf",
        ],
    );
}

fn assert_align_case(case: &str, argv: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("align-source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    super::write_inputs(&source);
    let machine_path = source.join("machine.json");
    let mut machine: Value = serde_json::from_slice(&fs::read(&machine_path).unwrap()).unwrap();
    machine["printable_area"] = serde_json::json!(["0x0", "52x0", "52x92", "0x92"]);
    machine["printer_structure"] = serde_json::json!("corexy");
    fs::write(&machine_path, serde_json::to_vec(&machine).unwrap()).unwrap();
    fs::write(source.join("prism.stl"), prism_stl()).unwrap();
    let export_argv = [
        super::SETTINGS.as_slice(),
        &["--export-3mf", "saved.3mf", "prism.stl"],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &source, &export_argv), Some(0));
    let slice_cwd = root.join("align-slice/cwd");
    fs::create_dir_all(&slice_cwd).unwrap();
    fs::copy(source.join("saved.3mf"), slice_cwd.join("saved.3mf")).unwrap();
    let slice_argv = [
        "--slice",
        "1",
        "--arrange",
        "0",
        "--export-3mf",
        "saved-sliced.3mf",
        "saved.3mf",
    ];
    assert_eq!(invoke(runner.bin(), &slice_cwd, &slice_argv), Some(0));
    let saved_sliced = fs::read(slice_cwd.join("saved-sliced.3mf")).unwrap();

    for (case, argv) in [(case, argv)] {
        let native_cwd = root.join(format!("align-native-{case}/cwd"));
        let ares_cwd = root.join(format!("align-ares-{case}/cwd"));
        for cwd in [&native_cwd, &ares_cwd] {
            fs::create_dir_all(cwd.join("out")).unwrap();
            fs::write(cwd.join("saved-sliced.3mf"), &saved_sliced).unwrap();
        }
        assert_eq!(invoke(runner.bin(), &native_cwd, argv), Some(0));
        assert_eq!(
            invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, argv),
            Some(0),
            "saved sliced align {case} failed"
        );
        let native_report = report(&native_cwd);
        let ares_report = report(&ares_cwd);
        assert_eq!(native_report["return_code"], 0);
        assert_eq!(ares_report["return_code"], 0);
        assert_eq!(native_report, ares_report);
        for stream in ["stdout.log", "stderr.log"] {
            assert_eq!(
                fs::read(root.join(format!("align-native-{case}/{stream}"))).unwrap(),
                fs::read(root.join(format!("align-ares-{case}/{stream}"))).unwrap(),
                "saved sliced align {case} {stream} differs"
            );
        }
        comparator::compare_members(
            comparator::read_members(&native_cwd.join("export.3mf")),
            comparator::read_members(&ares_cwd.join("export.3mf")),
        );
        for cwd in [&native_cwd, &ares_cwd] {
            assert!(!cwd.join("plate_1.gcode").exists());
            assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);
        }
    }
}

fn prism_stl() -> Vec<u8> {
    let vertices: [[f32; 3]; 8] = [
        [-13.0, -4.0, 0.0],
        [13.0, -4.0, 0.0],
        [13.0, 4.0, 0.0],
        [-13.0, 4.0, 0.0],
        [-13.0, -4.0, 2.0],
        [13.0, -4.0, 2.0],
        [13.0, 4.0, 2.0],
        [-13.0, 4.0, 2.0],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 4, 5],
        [0, 5, 1],
        [1, 5, 6],
        [1, 6, 2],
        [2, 6, 7],
        [2, 7, 3],
        [3, 7, 4],
        [3, 4, 0],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend((faces.len() as u32).to_le_bytes());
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

fn report(cwd: &Path) -> Value {
    let mut report: Value =
        serde_json::from_slice(&fs::read(cwd.join("result.json")).unwrap()).unwrap();
    normalize_times(&mut report);
    report
}

fn normalize_times(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if matches!(
                    key.as_str(),
                    "prepare_time" | "export_time" | "sliced_time" | "sliced_time_with_cache"
                ) {
                    *value = Value::from(0);
                } else {
                    normalize_times(value);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                normalize_times(value);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
