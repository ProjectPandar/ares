use std::{ffi::OsString, fs, path::Path};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{STL_DIR, run_both, work_root};

fn load_json(path: &Path) -> Map<String, Value> {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn write_presets(stl_dir: &Path, cwd: &Path, edits: [(&str, &str, Value); 3]) {
    fs::create_dir_all(cwd.join("out")).unwrap();
    for (output, source, edit) in edits {
        let mut map = load_json(&stl_dir.join(source));
        if let Value::Object(fields) = edit {
            for (key, value) in fields {
                map.insert(key, value);
            }
        }
        fs::write(
            cwd.join(output),
            serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
        )
        .unwrap();
    }
}

fn assert_equal(
    runner: &OrcaRunner,
    root: &Path,
    argv: Vec<OsString>,
    setup: impl Fn(&Path),
    expected_code: i32,
) {
    let (native, ares) = run_both(runner, root, &argv, "out/result.json", setup);
    assert_eq!(
        native.code,
        Some(expected_code),
        "native exit for {root:?}\n{}",
        native.stderr
    );
    assert_eq!(ares.code, native.code, "exit for {root:?}: {}", ares.stderr);
    assert_eq!(ares.stderr, native.stderr, "stderr for {root:?}");
    assert_eq!(ares.result_json, native.result_json, "report for {root:?}");
}

#[test]
fn invalid_bed_print_volume_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    // 2.5.5 rejects the unarranged fully-outside object as a layer collision
    // (CLI_OBJECT_COLLISION_IN_LAYER_PRINT, Utils.hpp:85), exit 192; the other
    // invalid-bed shapes and arranged runs exit 206 (nothing to slice).
    let cases = [
        ("nozzle-reader-clearance/left.3mf", "0x0", 206, 206),
        (
            "nozzle-reader-clearance/left.3mf",
            "400x400,500x500",
            206,
            206,
        ),
        ("nozzle-reader-clearance/left.3mf", "0x0,200x0", 206, 206),
        ("partial-volume/fully-outside.3mf", "0x0", 192, 206),
    ];
    for (project, area, unarranged, arranged) in cases {
        for (arrange, expected_code) in [(None, unarranged), (Some("1"), arranged)] {
            let root = work_root(&format!("bed-invalid-{arrange:?}-"));
            let saved = repo_root().join("tests/parity").join(project);
            let mut argv: Vec<OsString> = vec![
                format!("--printable-area={area}").into(),
                "--slice".into(),
                "1".into(),
                "--outputdir".into(),
                "out".into(),
            ];
            if let Some(mode) = arrange {
                argv.extend(["--arrange".into(), mode.into()]);
            }
            argv.push(saved.into_os_string());
            assert_equal(
                &runner,
                &root,
                argv,
                |cwd| {
                    fs::create_dir_all(cwd.join("out")).unwrap();
                },
                expected_code,
            );
        }
    }
}

#[test]
fn fresh_empty_bed_arrange_report_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl_dir = repo_root().join(STL_DIR);
    for (label, area) in [
        ("absent", json!([])),
        ("empty-text", json!([""])),
        ("zero-point", json!(["0x0"])),
    ] {
        let root = work_root(&format!("bed-empty-arrange-{label}-"));
        let argv: Vec<OsString> = vec![
            "--load-settings".into(),
            "machine.json;process.json".into(),
            "--load-filaments".into(),
            "filament.json".into(),
            "--arrange".into(),
            "1".into(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            stl_dir.join("cube10.stl").into_os_string(),
        ];
        let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
            let area = area.clone();
            write_presets(
                &stl_dir,
                cwd,
                [
                    (
                        "machine.json",
                        "machine.json",
                        json!({"printable_area": area}),
                    ),
                    ("process.json", "process.json", json!({})),
                    ("filament.json", "filament_1.json", json!({})),
                ],
            );
        });
        assert_eq!(
            native.code,
            Some(0),
            "{label}: native stderr:\n{}",
            native.stderr
        );
        assert_eq!(ares.code, native.code, "{label}: stderr:\n{}", ares.stderr);
        assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
        assert_eq!(ares.result_json, native.result_json, "{label}: report");
    }
}

#[test]
fn two_filament_empty_variant_list_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl_dir = repo_root().join(STL_DIR);
    for (label, second) in [
        ("single-standard", json!(["Direct Drive Standard"])),
        (
            "two-variants",
            json!(["Direct Drive Standard", "High Flow"]),
        ),
    ] {
        let root = work_root(&format!("variant-two-{label}-"));
        let argv: Vec<OsString> = vec![
            "--load-settings".into(),
            "machine.json;process.json".into(),
            "--load-filaments".into(),
            "f1.json;f2.json".into(),
            "--export-settings".into(),
            "out/settings.json".into(),
            "--outputdir".into(),
            "out".into(),
            stl_dir.join("cube10.stl").into_os_string(),
        ];
        let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
            write_presets(
                &stl_dir,
                cwd,
                [
                    ("machine.json", "machine.json", json!({})),
                    ("process.json", "process.json", json!({})),
                    (
                        "f1.json",
                        "filament_1.json",
                        json!({"name": "F1", "filament_extruder_variant": []}),
                    ),
                ],
            );
            let mut second_map = load_json(&stl_dir.join("filament_1.json"));
            second_map.insert("name".to_owned(), json!("F2"));
            second_map.insert("filament_extruder_variant".to_owned(), second.clone());
            fs::write(
                cwd.join("f2.json"),
                serde_json::to_vec_pretty(&Value::Object(second_map)).unwrap(),
            )
            .unwrap();
        });
        assert_eq!(
            native.code,
            Some(0),
            "{label}: native stderr:\n{}",
            native.stderr
        );
        assert_eq!(ares.code, native.code, "{label}: stderr:\n{}", ares.stderr);
        assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
        assert_eq!(ares.result_json, native.result_json, "{label}: report");
        let native_settings: Value =
            serde_json::from_slice(&fs::read(native.cwd.join("out/settings.json")).unwrap())
                .unwrap();
        let ares_settings: Value =
            serde_json::from_slice(&fs::read(ares.cwd.join("out/settings.json")).unwrap()).unwrap();
        assert_eq!(ares_settings, native_settings, "{label}: settings");
    }
}

#[test]
fn compatible_printers_text_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl_dir = repo_root().join(STL_DIR);
    let printer = "Bambu Lab X1 Carbon 0.4 nozzle";
    for (label, value) in [
        ("unquoted", json!(format!("O;{printer}"))),
        ("quoted", json!(format!("\"O\";\"{printer}\""))),
    ] {
        let root = work_root(&format!("compat-text-{label}-"));
        let argv: Vec<OsString> = vec![
            "--load-settings".into(),
            "m.json;p.json".into(),
            "--load-filaments".into(),
            "f.json".into(),
            "--export-settings".into(),
            "out/settings.json".into(),
            "--outputdir".into(),
            "out".into(),
            stl_dir.join("cube10.stl").into_os_string(),
        ];
        let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
            fs::create_dir_all(cwd.join("out")).unwrap();
            let fixture = stl_dir
                .parent()
                .unwrap()
                .join("direct-stl-process-compatibility");
            let _ = fixture;
            let mut machine = load_json(&stl_dir.join("machine.json"));
            machine.insert("name".to_owned(), json!("Mine"));
            machine.insert("type".to_owned(), json!("machine"));
            machine.insert("from".to_owned(), json!("User"));
            fs::write(
                cwd.join("m.json"),
                serde_json::to_vec_pretty(&Value::Object(machine)).unwrap(),
            )
            .unwrap();
            let mut process = load_json(&stl_dir.join("process.json"));
            process.insert("name".to_owned(), json!("My P"));
            process.insert("type".to_owned(), json!("process"));
            process.insert("from".to_owned(), json!("User"));
            process.insert("compatible_printers".to_owned(), value.clone());
            fs::write(
                cwd.join("p.json"),
                serde_json::to_vec_pretty(&Value::Object(process)).unwrap(),
            )
            .unwrap();
            let mut filament = load_json(&stl_dir.join("filament_1.json"));
            filament.insert("type".to_owned(), json!("filament"));
            filament.insert("from".to_owned(), json!("User"));
            filament.insert("name".to_owned(), json!("F"));
            fs::write(
                cwd.join("f.json"),
                serde_json::to_vec_pretty(&Value::Object(filament)).unwrap(),
            )
            .unwrap();
        });
        assert_eq!(
            native.code,
            Some(0),
            "{label}: native stderr:\n{}",
            native.stderr
        );
        assert_eq!(ares.code, native.code, "{label}: stderr:\n{}", ares.stderr);
        assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
        assert_eq!(ares.result_json, native.result_json, "{label}: report");
        let native_settings: Value =
            serde_json::from_slice(&fs::read(native.cwd.join("out/settings.json")).unwrap())
                .unwrap();
        let ares_settings: Value =
            serde_json::from_slice(&fs::read(ares.cwd.join("out/settings.json")).unwrap()).unwrap();
        assert_eq!(ares_settings, native_settings, "{label}: settings");
    }
}
