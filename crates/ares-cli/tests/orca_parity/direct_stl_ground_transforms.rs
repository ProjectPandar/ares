#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::super::{
    cli_no_check::run,
    direct_stl_slice::{inventory, normalized_gcode, normalized_report},
};
use super::direct_stl_ground_face::rectangular_prism_stl;
use crate::{
    artifacts, load_settings_cli::preset_files, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

struct Fixture {
    root: PathBuf,
    settings: String,
    filament: String,
    input: PathBuf,
}

fn fixture(prefix: &str) -> Fixture {
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let input = root.join("prism.stl");
    fs::write(&input, rectangular_prism_stl()).unwrap();
    Fixture {
        root,
        settings: presets[..2].join(";"),
        filament: presets[2].clone(),
        input,
    }
}

impl Fixture {
    fn arguments(&self, options: &[&str]) -> Vec<OsString> {
        let mut argv: Vec<OsString> = ["--slice", "0", "--arrange", "1"]
            .into_iter()
            .map(OsString::from)
            .collect();
        argv.extend(options.iter().map(OsString::from));
        argv.extend(
            [
                "--outputdir",
                "out",
                "--load-settings",
                &self.settings,
                "--load-filaments",
                &self.filament,
            ]
            .into_iter()
            .map(OsString::from),
        );
        argv.push(self.input.as_os_str().to_owned());
        argv
    }
}

#[test]
fn cli_direct_stl_multiple_ground_options_follow_argv_order_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fixture("direct-stl-ground-order-");
    let cases: [(&str, &[&str]); 5] = [
        ("control", &[]),
        ("largest", &["--ground-largest-face"]),
        ("normal", &["--ground-face-normal=1,0,0"]),
        (
            "two-ground-largest-normal",
            &["--ground-largest-face", "--ground-face-normal=1,0,0"],
        ),
        (
            "two-ground-normal-largest",
            &["--ground-face-normal=1,0,0", "--ground-largest-face"],
        ),
    ];
    let mut native_outputs = Vec::new();
    for (name, options) in cases {
        eprintln!("direct-stl-ground-order-case: {name}");
        let argv = fixture.arguments(options);
        let case_root = fixture.root.join(name);
        let native = run(runner.bin(), &case_root, "native", &argv);
        let cwd = case_root.join("native/cwd");
        assert_eq!(
            native.status.code(),
            Some(0),
            "Native {name}: {case_root:?}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert_eq!(
            inventory(&cwd.join("out")),
            ["plate_1.gcode", "result.json"],
            "Native {name}: {case_root:?}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], 0, "Native {name}: {case_root:?}");
        native_outputs.push((
            name,
            options,
            argv,
            normalized_gcode(&cwd.join("out/plate_1.gcode")),
            normalized_report(&cwd.join("out")),
        ));
    }
    assert_ne!(
        native_outputs[1].3, native_outputs[0].3,
        "Native largest did not change the control G-code"
    );
    assert_ne!(
        native_outputs[2].3, native_outputs[0].3,
        "Native normal did not change the control G-code"
    );
    assert_ne!(
        native_outputs[3].3, native_outputs[4].3,
        "Native ground argv order did not change the G-code"
    );

    let mut failures = Vec::new();
    for (name, options, argv, native_gcode, native_report) in &native_outputs {
        let case_root = fixture.root.join(name);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root,
            "ares",
            argv,
        );
        let cwd = case_root.join("ares/cwd");
        if ares.status.code() != Some(0) {
            failures.push(format!(
                "Ares {name} {options:?} exited {:?}: {cwd:?}: {}",
                ares.status,
                String::from_utf8_lossy(&ares.stderr)
            ));
            continue;
        }
        if inventory(&cwd.join("out")) != ["plate_1.gcode", "result.json"] {
            failures.push(format!("Ares inventory differs for {name}: {cwd:?}"));
            continue;
        }
        if &normalized_report(&cwd.join("out")) != native_report {
            failures.push(format!("Ares report differs for {name}: {cwd:?}"));
            continue;
        }
        if normalized_gcode(&cwd.join("out/plate_1.gcode")) != *native_gcode {
            failures.push(format!("Ares G-code differs for {name}: {cwd:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "direct-STL ground order parity failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn cli_direct_stl_rotate_then_ground_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fixture("direct-stl-rotate-ground-");
    let argv = fixture.arguments(&["--rotate-x", "30", "--ground-face-normal", "0,1,0"]);
    let case_root = fixture.root.join("rotate-then-ground");
    let native = run(runner.bin(), &case_root, "native", &argv);
    let native_cwd = case_root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native rotate-then-ground: {case_root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root,
        "ares",
        &argv,
    );
    let ares_cwd = case_root.join("ares/cwd");
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares rotate-then-ground: {ares_cwd:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        inventory(&ares_cwd.join("out")),
        inventory(&native_cwd.join("out")),
        "{case_root:?}"
    );
    assert_eq!(
        normalized_report(&ares_cwd.join("out")),
        normalized_report(&native_cwd.join("out")),
        "{case_root:?}"
    );
    assert_eq!(
        normalized_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normalized_gcode(&native_cwd.join("out/plate_1.gcode")),
        "{case_root:?}"
    );
}

#[test]
fn cli_direct_stl_ground_then_rotate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fixture("direct-stl-ground-rotate-");
    let argv = fixture.arguments(&["--ground-face-normal", "0,1,0", "--rotate-x", "30"]);
    let case_root = fixture.root.join("ground-then-rotate");
    let native = run(runner.bin(), &case_root, "native", &argv);
    let native_cwd = case_root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(156),
        "Native ground-then-rotate: {case_root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], -100, "{case_root:?}");
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root,
        "ares",
        &argv,
    );
    let ares_cwd = case_root.join("ares/cwd");
    assert_eq!(
        ares.status.code(),
        Some(156),
        "Ares ground-then-rotate: {ares_cwd:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "{case_root:?}");
    assert_eq!(ares.stderr, native.stderr, "{case_root:?}");
    assert_eq!(inventory(&native_cwd.join("out")), ["result.json"]);
    assert_eq!(inventory(&ares_cwd.join("out")), ["result.json"]);
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{case_root:?}"
    );
}

#[test]
fn cli_direct_stl_ground_input_errors_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fixture("direct-stl-ground-errors-");
    let cases = [
        (
            "point-miss",
            ["--ground-face-point=999,999,999"],
            "Invalid params: ground_face_point: no face of any object contains the point",
        ),
        (
            "normal-zero",
            ["--ground-face-normal=0,0,0"],
            "Invalid params: ground_face_normal expects three comma-separated numbers, got \"0,0,0\"",
        ),
    ];
    for (name, options, message) in cases {
        let argv = fixture.arguments(&options);
        let case_root = fixture.root.join(name);
        let native = run(runner.bin(), &case_root, "native", &argv);
        let native_cwd = case_root.join("native/cwd");
        assert_eq!(native.status.code(), Some(254), "{name}: {case_root:?}");
        assert_eq!(
            inventory(&native_cwd.join("out")),
            ["result.json"],
            "{name}: {case_root:?}"
        );
        let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
        let report: Value = serde_json::from_slice(&native_report).unwrap();
        assert_eq!(report["return_code"], -2, "{name}: {case_root:?}");
        assert!(
            diagnostic_text(&native_cwd, &native.stderr).contains(message),
            "{name} Native: {case_root:?}"
        );

        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root,
            "ares",
            &argv,
        );
        let ares_cwd = case_root.join("ares/cwd");
        assert_eq!(ares.status.code(), Some(254), "{name}: {ares_cwd:?}");
        assert_eq!(ares.stdout, native.stdout, "{name}: {ares_cwd:?}");
        assert_eq!(
            inventory(&ares_cwd.join("out")),
            ["result.json"],
            "{name}: {ares_cwd:?}"
        );
        let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
        assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "{name}: {ares_cwd:?}"
        );
        assert!(
            diagnostic_text(&ares_cwd, &ares.stderr).contains(message),
            "{name} Ares: {ares_cwd:?}"
        );
    }
}

fn diagnostic_text(cwd: &Path, stderr: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(stderr).into_owned();
    if let Ok(log) = fs::read_to_string(cwd.join("00000.log")) {
        text.push_str(&log);
    }
    text
}
