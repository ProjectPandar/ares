//! Shared action-preparation parity for selected plates and repeated actions.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::{
    OrcaRunner, artifacts, cli_retained_input::normalize_generator,
    native_wall_clock::result_comparison_bytes, runner::repo_root,
};

const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

fn run_side(base: &Path, side: &str, bin: &Path, args: &[&str], input: &Path) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = base.join(format!("{side}-app"));
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::copy(input, cwd.join(input.file_name().unwrap())).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .arg("--debug")
        .arg("0")
        .arg("--outputdir")
        .arg("out")
        .args(args)
        .arg(input.file_name().unwrap())
        .output()
        .unwrap();
    (output, cwd)
}

fn normalize(bytes: &[u8], cwd: &Path, base: &Path) -> String {
    String::from_utf8_lossy(bytes)
        .replace(&cwd.display().to_string(), "<cwd>")
        .replace(&base.display().to_string(), "<base>")
}

fn collect_outputs(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if !path.extension().is_some_and(|ext| ext == "log") {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn compare_outputs(case: &str, native_dir: &Path, ares_dir: &Path) {
    let native = collect_outputs(&native_dir.join("out"));
    let ares = collect_outputs(&ares_dir.join("out"));
    assert_eq!(
        ares.keys().collect::<Vec<_>>(),
        native.keys().collect::<Vec<_>>(),
        "{case}: output inventory"
    );
    for (name, bytes) in &native {
        let other = &ares[name];
        if name.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(other),
                result_comparison_bytes(bytes),
                "{case}: result.json mismatch"
            );
        } else if name.ends_with(".gcode") {
            let native_text = String::from_utf8_lossy(bytes);
            let ares_text = String::from_utf8_lossy(other);
            assert_eq!(
                normalize_generator(ares_text.as_ref(), "Ares"),
                normalize_generator(native_text.as_ref(), "OrcaSlicer"),
                "{case}: {name} mismatch"
            );
        } else {
            assert_eq!(other, bytes, "{case}: {name} mismatch");
        }
    }
}

fn compare_case(case: &str, args: &[&str], input: &str, settings: bool) {
    compare_case_code(case, args, input, settings, 0);
}

fn compare_case_code(case: &str, args: &[&str], input: &str, settings: bool, expected: i32) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let dir = tempfile::Builder::new()
        .prefix(&format!("cli-several-actions-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let base = dir.path();
    let input = repo_root().join(input);
    let (native, native_dir) = run_side(base, "native", runner.bin(), args, &input);
    assert_eq!(
        native.status.code(),
        Some(expected),
        "Native {case} stderr: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        args,
        &input,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{case}: exit code"
    );
    assert_eq!(
        normalize(&ares.stdout, &ares_dir, base),
        normalize(&native.stdout, &native_dir, base),
        "{case}: stdout mismatch"
    );
    assert_eq!(
        normalize(&ares.stderr, &ares_dir, base),
        normalize(&native.stderr, &native_dir, base),
        "{case}: stderr mismatch"
    );
    let native_rj = native_dir.join("out/result.json");
    let ares_rj = ares_dir.join("out/result.json");
    assert_eq!(
        native_rj.exists(),
        ares_rj.exists(),
        "{case}: result.json existence"
    );
    if native_rj.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&ares_rj).unwrap()),
            result_comparison_bytes(&fs::read(&native_rj).unwrap()),
            "{case}: result.json mismatch"
        );
    }
    compare_outputs(case, &native_dir, &ares_dir);
    if settings {
        let native_json = native_dir.join("out.json");
        let ares_json = ares_dir.join("out.json");
        assert_eq!(
            fs::read(&ares_json).unwrap(),
            fs::read(&native_json).unwrap(),
            "{case}: settings mismatch"
        );
    }
}

#[test]
fn selected_plate_scopes_info_and_export_settings_like_native() {
    for (case, selection) in [
        ("info-slice1", "1"),
        ("info-slice2", "2"),
        ("info-slice0", "0"),
    ] {
        compare_case(case, &["--info", "--slice", selection], TWO_PLATES, false);
    }
    for (case, selection) in [
        ("settings-slice1", "1"),
        ("settings-slice2", "2"),
        ("settings-slice0", "0"),
    ] {
        compare_case(
            case,
            &["--export-settings", "out.json", "--slice", selection],
            TWO_PLATES,
            true,
        );
    }
}

#[test]
fn repetitions_use_effective_plate_before_actions() {
    let saved = "tests/parity/custom-gcode-overview/two-plates.3mf";
    let mixed = "tests/parity/belt-placement/mixed-range-standard.3mf";
    let direct = "tests/parity/cube10.stl";
    let plain = "tests/parity/export-stl-plain-raw/plain.3mf";
    compare_case(
        "rep-info-slice1",
        &["--info", "--slice", "1", "--repetitions", "3"],
        saved,
        false,
    );
    compare_case(
        "rep-settings-slice1",
        &[
            "--export-settings",
            "out.json",
            "--slice",
            "1",
            "--repetitions",
            "3",
        ],
        saved,
        true,
    );
    compare_case_code(
        "rep-stl-slice0",
        &["--export-stl", "--slice", "0", "--repetitions", "3"],
        saved,
        false,
        254,
    );
    compare_case_code(
        "rep-direct-slice1",
        &["--export-stl", "--slice", "1", "--repetitions", "3"],
        direct,
        false,
        254,
    );
    compare_case_code(
        "rep-plain-slice1",
        &["--info", "--slice", "1", "--repetitions", "3"],
        plain,
        false,
        254,
    );
    compare_case_code(
        "rep-mixed-load-order",
        &["--slice", "0", "--repetitions", "2"],
        mixed,
        false,
        238,
    );
}
