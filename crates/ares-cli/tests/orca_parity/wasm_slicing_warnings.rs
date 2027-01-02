//! Public WASM slice output carries the slicing and validation warnings that
//! Native reports for the same project (`PrintBase.cpp:131-169`,
//! `Print.cpp:1972-1985`, `GCode.cpp:2458-2467`, `PrintObject.cpp:966-986`).
use crate::runner::native_command::Command;

use ares_wasm::slice_project_plate_processed_with_catalog_bytes;
use serde_json::{Value, json};

use crate::native_environment;

struct NativeWarnings {
    non_critical: Vec<String>,
    plate_warning: String,
    validation: Vec<String>,
}

fn repo() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn catalog() -> String {
    std::env::var("ARES_PARITY_PROJECT_PRESET_CATALOG")
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_else(|| r#"{"vendors":[],"imports":[]}"#.to_owned())
}

fn slice_warnings(fixture: &str) -> Vec<Value> {
    let input = std::fs::read(repo().join(fixture)).unwrap();
    let mut output = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(slice_project_plate_processed_with_catalog_bytes(
            input,
            Some(1),
            None,
            Some(&catalog()),
        ))
        .unwrap();
    let warnings: Vec<Value> = serde_json::from_str(&output.warnings()).unwrap();
    output.take_gcode();
    warnings
}

/// Scene identity of `fixture`'s object named `name` (or its only object).
fn scene_object(fixture: &str, name: Option<&str>) -> (u32, String) {
    let input = std::fs::read(repo().join(fixture)).unwrap();
    let scene = ares_wasm::scene_from_bytes(&input).unwrap();
    let metadata: Value = serde_json::from_str(&scene.metadata()).unwrap();
    let objects = metadata["objects"].as_array().unwrap();
    let object = match name {
        Some(name) => objects
            .iter()
            .find(|object| object["name"] == name)
            .unwrap(),
        None => {
            assert_eq!(objects.len(), 1);
            &objects[0]
        }
    };
    (
        object["id"].as_u64().unwrap() as u32,
        object["name"].as_str().unwrap().to_owned(),
    )
}

fn allowed_cpu() -> Option<String> {
    if let Ok(cpu) = std::env::var("ORCA_REPLAY_CPU") {
        return Some(cpu);
    }
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find(|line| line.starts_with("Cpus_allowed_list:"))?;
    line.split_whitespace()
        .nth(1)?
        .split(',')
        .next()?
        .split('-')
        .next()
        .map(str::to_owned)
}

/// Runs the lane's Native wrapper on `fixture` and returns its warning texts.
fn native_warnings(fixture: &str) -> Option<NativeWarnings> {
    let bin = native_environment::value("ARES_ORCA_BIN")?;
    native_environment::value("ARES_ORCA_RESOURCES_DIR")?;
    let artifact_root = native_environment::value("ARES_PARITY_ARTIFACT_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("ares-wasm-slicing-warnings"));
    std::fs::create_dir_all(&artifact_root).unwrap();
    let root = tempfile::Builder::new()
        .prefix("slicing-warnings-")
        .tempdir_in(&artifact_root)
        .unwrap()
        .keep();
    let cwd = root.join("cwd");
    std::fs::create_dir_all(cwd.join("out")).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(root.join("app"));
    let project = repo().join(fixture);
    let mut command = Command::new(&bin);
    command
        .current_dir(&cwd)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_REPLAY_SEED", "0")
        .env("LC_ALL", "C")
        .arg("--debug")
        .arg("2")
        .arg("--outputdir")
        .arg("out");
    if let Some(cpu) = allowed_cpu() {
        command.env("ORCA_REPLAY_CPU", cpu);
    }
    let output = command
        .arg("--slice")
        .arg("1")
        .arg(&project)
        .output()
        .unwrap();
    assert!(
        matches!(output.status.code(), Some(0 | 156)),
        "Native slice failed for {fixture}: {:?}\nstdout: {}\nstderr: {}\nartifacts: {:?}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        root
    );
    let report: Value =
        serde_json::from_slice(&std::fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
    let non_critical = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["text"].as_str().unwrap().to_owned())
        .collect();
    let plate_warning = report["sliced_plates"][0]["warning_message"]
        .as_str()
        .unwrap()
        .to_owned();
    let log = std::fs::read_to_string(cwd.join("00000.log")).unwrap();
    let validation = log
        .lines()
        .filter_map(|line| line.strip_prefix("got warnings: "))
        .map(str::to_owned)
        .collect();
    Some(NativeWarnings {
        non_critical,
        plate_warning,
        validation,
    })
}

#[test]
fn cantilever_slicing_warnings_match_native() {
    let Some(native) =
        native_warnings("tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf")
    else {
        return;
    };
    assert_eq!(native.non_critical.len(), 1);
    assert!(native.non_critical[0].contains("floating"));
    assert!(
        native
            .plate_warning
            .starts_with("The object has empty layers between ")
    );
    assert!(native.validation.is_empty());
    let (object_id, object_name) = scene_object(
        "tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf",
        Some("cantilever-with-gap"),
    );
    assert_eq!(object_name, "cantilever-with-gap");
    let expected = vec![
        json!({
            "kind": "slicing",
            "level": "non_critical",
            "messageType": "needSupportOn",
            "message": native.non_critical[0],
            "target": {
                "objectId": object_id,
                "objectName": object_name,
            },
        }),
        json!({
            "kind": "slicing",
            "level": "critical",
            "messageType": "emptyGcodeLayers",
            "message": native.plate_warning,
        }),
    ];
    assert_eq!(
        slice_warnings("tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf"),
        expected
    );
}

#[test]
fn belt_brim_validation_warning_matches_native() {
    let Some(native) =
        native_warnings("tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf")
    else {
        return;
    };
    assert!(native.non_critical.is_empty());
    assert!(native.plate_warning.is_empty());
    assert_eq!(native.validation.len(), 1);
    assert!(native.validation[0].starts_with("Belt printers support outer and inner brim only."));
    let (object_id, object_name) = scene_object(
        "tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf",
        Some("cube-plate-1.stl"),
    );
    let expected = vec![json!({
        "kind": "validation",
        "message": native.validation[0],
        "target": {
            "objectId": object_id,
            "objectName": object_name,
            "optionKey": "brim_type",
        },
    })];
    assert_eq!(
        slice_warnings("tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf"),
        expected
    );
}

#[test]
fn adaptive_pa_validation_warning_carries_option_link() {
    let fixture = "tests/parity/belt-brim-fallback/auto-brim-adaptive-pa.3mf";
    let Some(native) = native_warnings(fixture) else {
        return;
    };
    assert!(native.non_critical.is_empty());
    assert!(native.plate_warning.is_empty());
    assert_eq!(native.validation.len(), 2);
    assert!(native.validation[0].starts_with("Belt printers support outer and inner brim only."));
    assert!(native.validation[1].starts_with("Adaptive pressure advance is enabled"));
    let (object_id, object_name) = scene_object(fixture, Some("cube-plate-1.stl"));
    let expected = vec![
        json!({
            "kind": "validation",
            "message": native.validation[0],
            "target": {
                "objectId": object_id,
                "objectName": object_name,
                "optionKey": "brim_type",
            },
        }),
        json!({
            "kind": "validation",
            "message": native.validation[1],
            "target": {
                "optionKey": "adaptive_pressure_advance_model",
            },
        }),
    ];
    assert_eq!(slice_warnings(fixture), expected);
}
