//! Shared action-preparation parity for selected plates and repeated actions.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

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

fn compare_case(case: &str, args: &[&str], input: &str, settings: bool) {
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
        Some(0),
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
        result_comparison_bytes(&fs::read(&ares_rj).unwrap()),
        result_comparison_bytes(&fs::read(&native_rj).unwrap()),
        "{case}: result.json mismatch"
    );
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
