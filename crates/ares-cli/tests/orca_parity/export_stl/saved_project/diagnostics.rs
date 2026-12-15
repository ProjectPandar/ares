use std::{fs, path::Path, process::Command};

use super::{inventory, report};
use crate::{
    OrcaRunner,
    runner::{repo_root, stages},
};

const ANKER: &str = "avoid-once-ankermake5/ankermake-m5.3mf";
const X1C: &str = "object-layer-profiles/tree-support-dome.3mf";
const TWO_SLOTS: &str = "height-range-extruder-above-count/x1c-range-extruder-3-of-2.3mf";
const CUSTOM: &[&str] = &[
    "--filament-settings-id",
    "Routing PLA 1",
    "--print-settings-id",
    "Local process",
];
const PAIR: &[&str] = &["--filament-settings-id", "Routing PLA 1;Routing PLA 2"];

#[test]
fn singular_logs_the_retained_filament() {
    compare(ANKER, &[], &["--export-stl"], &["Anker Generic PLA+"], 0);
}

#[test]
fn plural_repair_keeps_three_identical_misses() {
    compare(
        "by-object-first-layer-order/pool-flip-by-layer.3mf",
        &[],
        &["--repair", "--export-stls", "parts"],
        &["Creality Generic PLA"; 3],
        0,
    );
}

#[test]
fn singular_reports_the_saved_machine_list_without_a_log() {
    compare(X1C, &[], &["--export-stl"], &[], 12);
}

#[test]
fn plural_reports_the_original_list_in_saved_order() {
    compare(
        "bbl-type1-tower/support-caps-change-filament-extruder-tower-off.3mf",
        &[],
        &["--export-stls", "parts"],
        &[],
        9,
    );
}

#[test]
fn redirected_filament_and_process_misses_precede_singular_repair() {
    compare(
        X1C,
        CUSTOM,
        &["--repair", "--logfile", "project.log", "--export-stl"],
        &["Routing PLA 1", "Local process"],
        12,
    );
}

#[test]
fn fatal_only_keeps_the_machine_list() {
    compare(
        X1C,
        CUSTOM,
        &["--debug", "0", "--export-stls", "parts"],
        &[],
        12,
    );
}

#[test]
fn fatal_only_suppresses_a_vendor_miss() {
    compare(ANKER, &[], &["--debug", "0", "--export-stl"], &[], 0);
}

#[test]
fn replacing_the_second_filament_keeps_the_first_lookup() {
    compare(
        TWO_SLOTS,
        PAIR,
        &[
            "--load-filaments",
            ";../filament.json",
            "--export-stls",
            "parts",
        ],
        &["Routing PLA 1"],
        12,
    );
}

fn compare(input: &str, save: &[&str], flags: &[&str], misses: &[&str], machines: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = repo_root().join("tests/parity").join(input);
    let args = [
        save,
        &["--export-3mf", "saved.3mf", source.to_str().unwrap()],
    ]
    .concat();
    stages::run_live(
        runner.bin(),
        args.into_iter().map(str::to_owned),
        stages::Stage::Export,
        root,
    )
    .unwrap();
    if flags.contains(&"--load-filaments") {
        fs::write(root.join("filament.json"), serde_json::json!({
            "type": "filament", "name": "User replacement", "from": "user",
            "filament_type": ["PLA"], "filament_settings_id": ["User replacement"], "filament_id": "GX001"
        }).to_string()).unwrap();
    }
    let run = |side: &str, bin: &Path| {
        let dir = root.join(side);
        fs::create_dir_all(dir.join("tmp")).unwrap();
        let mut command = Command::new(bin);
        command
            .current_dir(&dir)
            .env("TMPDIR", dir.join("tmp"))
            .args(flags)
            .args(["--outputdir", "report", "../saved.3mf"]);
        let (status, stderr) = super::super::run_process(&mut command, &dir);
        assert_eq!(
            status,
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        assert!(
            stderr.is_empty(),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        dir
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    let logfile = if flags.contains(&"--logfile") {
        "project.log"
    } else {
        "00000.log"
    };
    if misses.is_empty() {
        assert!(!native.join(logfile).exists());
    } else {
        let expected = misses
            .iter()
            .map(|name| format!("find_preset_vendor Could not find vendor for preset {name}\n"))
            .collect::<String>();
        assert_eq!(fs::read_to_string(native.join(logfile)).unwrap(), expected);
    }
    let files = inventory(&native);
    assert!(
        files
            .iter()
            .any(|path| path.extension().is_some_and(|ext| ext == "stl"))
    );
    assert_eq!(inventory(&ares), files, "{root:?}");
    for path in files {
        let expected = fs::read(native.join(&path)).unwrap();
        let actual = fs::read(ares.join(&path)).unwrap();
        if path.ends_with("result.json") {
            let expected = report(&expected);
            assert_eq!(
                expected
                    .get("upward_compatible_machine")
                    .map(|v| v.as_array().unwrap().len()),
                (machines != 0).then_some(machines)
            );
            assert_eq!(report(&actual), expected, "{root:?}");
        } else {
            assert!(expected == actual, "bytes differ for {path:?} in {root:?}");
        }
    }
}
