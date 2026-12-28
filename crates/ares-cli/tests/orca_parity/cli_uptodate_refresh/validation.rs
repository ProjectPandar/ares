use std::{fs, process::Command};

use serde_json::Value;

use super::{ares, artifact_dir, project};
use crate::runner::OrcaRunner;

#[test]
fn refresh_filament_list_checks_count_before_opening_files() {
    rejects(
        "--uptodate-filaments",
        "missing.json;also-missing.json",
        -2,
        "uptodate_filaments size 2 not equal to filament_count 1",
    );
}

#[test]
fn refresh_machine_checks_retained_system_name() {
    rejects(
        "--uptodate-settings",
        "wrong-machine.json",
        -5,
        "wrong machine config file Other machine loaded, current machine config name Prusa MK3S 0.4 nozzle",
    );
}

#[test]
fn refresh_process_checks_retained_system_name() {
    rejects(
        "--uptodate-settings",
        "wrong-process.json",
        -5,
        "wrong process config file Other process loaded, current process config name 0.20mm Quality @MK3S",
    );
}

#[test]
fn refresh_settings_rejects_filament_type() {
    rejects(
        "--uptodate-settings",
        "filament.json",
        -5,
        "found invalid config type filament from config filament.json",
    );
}

#[test]
fn refresh_filament_checks_slot_system_name() {
    rejects(
        "--uptodate-filaments",
        "wrong-filament.json",
        -5,
        "wrong filament config file Other filament loaded, current filament config name Prusa Generic PLA, index 0",
    );
}

#[test]
fn refresh_filament_rejects_process_type() {
    rejects(
        "--uptodate-filaments",
        "process.json",
        -5,
        "unknown config type process of file process.json in load-filaments",
    );
}

fn rejects(flag: &str, list: &str, code: i32, diagnostic: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    project(root);
    fs::create_dir(root.join("native")).unwrap();
    let argv = ["--uptodate", flag, list];
    let native = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(root)
            .args(argv)
            .args(["--slice", "0", "--outputdir", "native", "retained.3mf"]),
    );
    for (dir, output) in [("native", native), ("ares", ares((root, "ares"), &argv))] {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        fs::write(root.join(dir).join("stderr"), &output.stderr).unwrap();
        fs::write(root.join(dir).join("stdout"), &output.stdout).unwrap();
        assert_eq!(
            output.status.code(),
            Some(code.rem_euclid(256)),
            "{dir}: {stderr}{stdout}; {root:?}"
        );
        if dir == "ares" {
            assert!(
                stderr.is_empty(),
                "{dir} unexpected stderr: {stderr}; {root:?}"
            );
            let log = fs::read_to_string(root.join("00000.log")).unwrap_or_default();
            assert!(
                log.contains(diagnostic),
                "{dir} log missing {diagnostic}: {log}; {root:?}"
            );
        }
        let report: Value =
            serde_json::from_slice(&fs::read(root.join(dir).join("result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], code);
        assert!(!root.join(dir).join("plate_1.gcode").exists());
    }
    let report = |dir: &str| -> Value {
        serde_json::from_slice(&fs::read(root.join(dir).join("result.json")).unwrap()).unwrap()
    };
    assert_eq!(
        report("ares")["error_string"],
        report("native")["error_string"]
    );
}
