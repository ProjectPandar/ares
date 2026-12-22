use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{OrcaRunner, runner::stages};

const DETAIL: &str = "enable_support: Invalid value when spiral vase mode is enabled: 1";

#[test]
fn rejects_belt_spiral_support_in_loaded_validation() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt spiral support rejection requires Native OrcaSlicer",
        );
        return;
    };
    let edits = [
        ("spiral_mode", json!("1")),
        ("wall_loops", json!("1")),
        ("bottom_shell_layers", json!("2")),
        ("top_shell_layers", json!("0")),
        ("sparse_infill_density", json!("0%")),
        ("enable_support", json!("1")),
        ("enforce_support_layers", json!("0")),
        ("skirt_loops", json!("0")),
        ("skirt_height", json!("0")),
        ("enable_prime_tower", json!("0")),
        ("enable_belt_purge_tower", json!("0")),
        ("brim_type", json!("no_brim")),
        ("brim_width", json!("0")),
        ("leading_brim_length", json!("0")),
        ("extra_brim_width", json!("0")),
    ];
    let input = super::project(true, false, &edits, false);
    let work = runner.work_dir().join("belt-spiral-support-loaded");
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        super::ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    let stderr = format!("Param values in 3mf/config error: \n{DETAIL}\n");
    assert_eq!(native.code, Some(238), "{work:?}");
    assert_eq!(native.stderr, stderr.as_bytes(), "{work:?}");
    check_report(&out);
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = super::run_ares_with_args(&work, &super::ARGS);
    assert_eq!(
        actual.status.code(),
        native.code,
        "{work:?}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert_eq!(actual.stderr, native.stderr, "{work:?}");
    check_report(&out);
}

fn check_report(out: &Path) {
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -18, "{out:?}");
    assert_eq!(
        report["error_string"], "Invalid parameter value(s) included in the 3mf file.",
        "{out:?}"
    );
    assert!(
        fs::read_dir(out).unwrap().all(|entry| {
            entry
                .unwrap()
                .path()
                .extension()
                .is_none_or(|ext| ext != "gcode")
        }),
        "unexpected G-code in {out:?}"
    );
}
