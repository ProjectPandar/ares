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
