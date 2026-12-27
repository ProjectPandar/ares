use std::{ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{STL_DIR, run_both, work_root};

fn run_wrong_array_case(prefix: &str, preset: &str, key: &str, slice: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let stl_dir = repo_root().join(STL_DIR);
    let mut argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--load-filaments".into(),
        "filament.json".into(),
    ];
    if slice {
        argv.extend(["--slice".into(), "0".into()]);
    }
    argv.extend([
        "--export-settings".into(),
        "out/settings.json".into(),
        "--outputdir".into(),
        "out".into(),
        stl_dir.join("cube10.stl").into_os_string(),
    ]);
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        let empty = json!({});
        let edit = json!({key: [1]});
        for (name, file, edits) in [
            (
                "machine.json",
                "machine.json",
                if preset == "machine" { &edit } else { &empty },
            ),
            (
                "process.json",
                "process.json",
                if preset == "process" { &edit } else { &empty },
            ),
            (
                "filament.json",
                "filament_1.json",
                if preset == "filament" { &edit } else { &empty },
            ),
        ] {
            let mut map: Map<String, Value> =
                serde_json::from_slice(&fs::read(stl_dir.join(file)).unwrap()).unwrap();
            for (k, v) in edits.as_object().unwrap() {
                map.insert(k.clone(), v.clone());
            }
            fs::write(
                cwd.join(name),
                serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
            )
            .unwrap();
        }
    });
    assert_eq!(
        native.code,
        Some(251),
        "{prefix}: native stderr:\n{}",
        native.stderr
    );
    assert_eq!(
        ares.code, native.code,
        "{prefix}: exit mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{prefix}: stderr mismatch\nnative:\n{}\nares:\n{}",
        native.stderr, ares.stderr
    );
    assert_eq!(
        ares.result_json, native.result_json,
        "{prefix}: result.json mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
}

#[test]
fn process_wrong_array_before_from_reports_unsupported_from() {
    run_wrong_array_case(
        "wrong-array-process-from-",
        "process",
        "filament_z_hop",
        false,
    );
}

#[test]
fn process_wrong_array_after_from_reports_unresolved_type() {
    run_wrong_array_case(
        "wrong-array-process-type-",
        "process",
        "print_extruder_id",
        false,
    );
}

#[test]
fn machine_wrong_array_before_from_reports_unsupported_from() {
    run_wrong_array_case(
        "wrong-array-machine-from-",
        "machine",
        "filament_z_hop",
        true,
    );
}

#[test]
fn filament_wrong_array_before_from_reports_unsupported_from() {
    run_wrong_array_case(
        "wrong-array-filament-from-",
        "filament",
        "filament_z_hop",
        false,
    );
}

#[test]
fn filament_wrong_array_after_from_reports_unresolved_type() {
    run_wrong_array_case(
        "wrong-array-filament-type-",
        "filament",
        "nozzle_temperature",
        false,
    );
}
