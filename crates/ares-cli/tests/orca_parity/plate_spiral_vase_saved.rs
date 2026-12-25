#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use ares_core::{ConfigOverrides, PlaterSession};
use serde_json::Value;

use super::super::cli_no_check::{inventory, run};
use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only, native_environment, runner::OrcaRunner,
};

const SINGLE: &[u8] = include_bytes!("../../../../tests/parity/planar-cut/clone-single.3mf");

#[test]
fn saved_plate_spiral_mode_true_and_false_slice_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("plate spiral-mode Native unavailable");
        return;
    };
    for (label, mode) in [("enabled", Some(true)), ("disabled", Some(false))] {
        let mut session = PlaterSession::load(SINGLE.to_vec()).unwrap();
        assert!(session.set_plate_spiral_mode(0, mode).unwrap());
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        let root = tempfile::Builder::new()
            .prefix(&format!("plate-spiral-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("input.3mf");
        fs::write(&input, &saved).unwrap();
        let argv = [
            "--debug".into(),
            "0".into(),
            "--slice".into(),
            "1".into(),
            "--outputdir".into(),
            "out".into(),
            input.into_os_string(),
        ];
        let native = run(runner.bin(), &root, "native", &argv);
        let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
        let native_cwd = root.join("native/cwd");
        let ares_cwd = root.join("ares/cwd");
        assert_eq!(
            native.status.code(),
            Some(0),
            "{label}: Native failed: {root:?}"
        );
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{label}: exit: {root:?}"
        );
        assert_eq!(ares.stderr, native.stderr, "{label}: stderr: {root:?}");
        assert_eq!(ares.stdout, native.stdout, "{label}: stdout: {root:?}");
        assert_eq!(
            inventory(&ares_cwd),
            inventory(&native_cwd),
            "{label}: inventory: {root:?}"
        );
        let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
        let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
        let ares_value: Value = serde_json::from_slice(&ares_report).unwrap();
        assert_eq!(ares_value["return_code"], 0, "{label}: {root:?}");
        let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
        let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
        compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|error| panic!("{label}: G-code differs: {error}: {root:?}"));
        let report: Value = serde_json::from_slice(&native_report).unwrap();
        assert_eq!(report["return_code"], 0, "{label}: {root:?}");
    }
}
