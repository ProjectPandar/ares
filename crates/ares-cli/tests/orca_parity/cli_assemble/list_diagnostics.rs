use std::{fs, path::Path};

use serde_json::json;

use super::route_harness::{
    assert_equal_outputs, normalize_result_json, parity_fixture, preset_paths, run_ares, run_native,
};
use crate::runner::OrcaRunner;

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-diag-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, rel: &str, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn load_assemble_list_defined_error_diagnostics_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();

    let mut plates_37 = Vec::with_capacity(37);
    for idx in 0..37 {
        plates_37.push(json!({
            "plate_name": format!("p{}", idx + 1),
            "need_arrange": true,
            "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1]}]
        }));
    }
    let too_many = serde_json::to_string(&json!({ "plates": plates_37 })).unwrap();

    let cases: &[(&str, Option<&str>, i32)] = &[
        ("missing-list", None, 253),
        ("eof-json", Some("{"), 251),
        ("missing-plates", Some("{}"), 251),
        ("empty-plates", Some(r#"{"plates":[]}"#), 251),
        ("too-many-plates", Some(&too_many), 251),
        ("plates-not-array", Some(r#"{"plates":"oops"}"#), 251),
        (
            "empty-objects",
            Some(r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[]}]}"#),
            251,
        ),
        (
            "count-zero",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":0,"filaments":[1]}]}]}"#,
            ),
            251,
        ),
        (
            "count-negative",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":-2,"filaments":[1]}]}]}"#,
            ),
            251,
        ),
        (
            "missing-filaments",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":1}]}]}"#,
            ),
            251,
        ),
        (
            "empty-filaments",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":1,"filaments":[]}]}]}"#,
            ),
            251,
        ),
        (
            "negative-filament",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":1,"filaments":[-1]}]}]}"#,
            ),
            251,
        ),
        (
            "mismatch-filaments",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":3,"filaments":[1,2]}]}]}"#,
            ),
            251,
        ),
        (
            "mismatch-assemble-index",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":3,"filaments":[1],"assemble_index":[1,2]}]}]}"#,
            ),
            251,
        ),
        (
            "mismatch-pos-x",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":3,"filaments":[1],"pos_x":[1.0,2.0]}]}]}"#,
            ),
            251,
        ),
        (
            "wrong-filaments-type",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":1,"filaments":"bad"}]}]}"#,
            ),
            251,
        ),
        (
            "missing-object-file",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/nope.stl","count":1,"filaments":[1]}]}]}"#,
            ),
            253,
        ),
        (
            "unsupported-object-ext",
            Some(
                r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/list.json","count":1,"filaments":[1]}]}]}"#,
            ),
            254,
        ),
    ];

    for &(name, json_text, expected_code) in cases {
        let label = format!("d3-{name}");
        let (_tmp, n, a) = pair_dirs(name);
        write_pair(&n, &a, "in/a.stl", &cube);
        if let Some(text) = json_text {
            write_pair(&n, &a, "in/list.json", text.as_bytes());
        }
        let args = [
            "--load-assemble-list",
            "in/list.json",
            "--slice",
            "0",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(expected_code), "{label}: native code");
        assert_equal_outputs(&label, &native, &ares, false);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log lines");
    }
}

#[test]
fn load_assemble_list_ub1_ub2_typed_refusal_and_ub4_safe() {
    let (settings, filament) = preset_paths();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();

    // UB1 (OrcaSlicer.cpp:1021-1024) and UB2 (AssembleList.cpp:74-76,93-96):
    // Ares returns a typed -5 refusal with empty stderr and its own clean log line.
    let typed_refusal_cases: &[(&str, &str)] = &[
        (
            "ub1-short-pos-yz",
            r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":2,"filaments":[1],"pos_x":[10.0,20.0],"pos_y":[10.0],"pos_z":[0.0]}]}]}"#,
        ),
        (
            "ub2-missing-plate-name",
            r#"{"plates":[{"need_arrange":true,"objects":[{"path":"in/a.stl","count":1,"filaments":[1]}]}]}"#,
        ),
        (
            "ub2-missing-need-arrange",
            r#"{"plates":[{"plate_name":"p1","objects":[{"path":"in/a.stl","count":1,"filaments":[1]}]}]}"#,
        ),
        (
            "ub2-missing-path",
            r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"count":1,"filaments":[1]}]}]}"#,
        ),
        (
            "ub2-missing-count",
            r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","filaments":[1]}]}]}"#,
        ),
    ];

    for &(name, text) in typed_refusal_cases {
        let dir = tempfile::Builder::new()
            .prefix(&format!("assemble-{name}-"))
            .tempdir()
            .unwrap();
        let a = dir.path();
        fs::create_dir_all(a.join("in")).unwrap();
        fs::write(a.join("in/a.stl"), &cube).unwrap();
        fs::write(a.join("in/list.json"), text).unwrap();
        let args = [
            "--load-assemble-list",
            "in/list.json",
            "--slice",
            "0",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        let ares = run_ares(a, None, &args);
        assert_eq!(ares.code, Some(251), "{name}: exit code");
        assert_eq!(ares.stderr, "", "{name}: stderr must be empty");
        let result = normalize_result_json(&ares.files["result.json"]);
        assert_eq!(result["return_code"], json!(-5), "{name}: result.json");
        assert!(
            ares.log_lines
                .iter()
                .any(|line| line.starts_with("load_assemble_plate_list:")),
            "{name}: expected load_assemble_plate_list diagnostic, got {:?}",
            ares.log_lines
        );
    }

    // UB4 (OrcaSlicer.cpp:1044-1046): --debug 5 with assemble_index.len() >= 2
    // and pos_x.len() == 1 must neither crash nor refuse.
    let dir = tempfile::Builder::new()
        .prefix("assemble-ub4-")
        .tempdir()
        .unwrap();
    let a = dir.path();
    fs::create_dir_all(a.join("in")).unwrap();
    fs::write(a.join("in/a.stl"), &cube).unwrap();
    fs::write(
        a.join("in/list.json"),
        r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"in/a.stl","count":2,"filaments":[1],"assemble_index":[1,2],"pos_x":[10.0],"pos_y":[10.0],"pos_z":[0.0]}]}]}"#,
    )
    .unwrap();
    let args = [
        "--debug",
        "5",
        "--load-assemble-list",
        "in/list.json",
        "--slice",
        "0",
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    let ares = run_ares(a, None, &args);
    assert_eq!(ares.code, Some(0), "ub4: exit code");
    assert_eq!(ares.stderr, "", "ub4: stderr");
    assert!(
        ares.files.contains_key("plate_1.gcode"),
        "ub4: missing plate_1.gcode"
    );
    let result = normalize_result_json(&ares.files["result.json"]);
    assert_eq!(result["return_code"], json!(0), "ub4: result.json");
}
