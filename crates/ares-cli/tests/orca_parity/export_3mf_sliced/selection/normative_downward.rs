//! `--normative-check=0` and `--downward-check` on `--slice N --export-3mf`
//! (`OrcaSlicer.cpp:1104-1153,1577-1579,1800-1809,4723-4894,5291-5299,6431-6432`)
//! plus ARD-0123 refusal for STL with valid `--downward-settings` targets.
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

use super::options_support::{
    ARCHIVE, TWO, X1C, args, compare_case, edit_project_settings, run_bin as run, stl_inputs,
};
use crate::{
    case_support::direct_stl_slice::inventory,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const SCRIPT: &str = "echo post-process-store-only";
const MISSING_SETTING: &str = "operator(): can not find setting file: ";
const DEFAULT_TAIL: &str = "/profiles/BBL/machine_full/Bambu Lab A1 mini 0.4 nozzle.json\n";
const STL_REFUSAL: &str =
    "--downward-check with --downward-settings requires a 3MF project with saved plates";

#[test]
fn saved_one_plate_slice_zero_normative_check_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("normative-one");
    fs::create_dir_all(&root).unwrap();
    let input = edit_project_settings(&repo_root().join(X1C), &root.join("post.3mf"), |cfg| {
        cfg.insert("post_process".into(), json!([SCRIPT]));
    });
    let base = ["--debug", "0", "--slice", "0", "--outputdir", "out"];
    compare_case(
        &runner,
        &root.join("default"),
        &args(&base, &["--export-3mf", ARCHIVE], &input),
        (237, &[], false),
    );
    compare_case(
        &runner,
        &root.join("nc0"),
        &args(
            &base,
            &["--normative-check=0", "--export-3mf", ARCHIVE],
            &input,
        ),
        (0, &[1], true),
    );
}

#[test]
fn saved_two_plates_normative_check_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("normative-two");
    fs::create_dir_all(&root).unwrap();
    let input = edit_project_settings(&repo_root().join(TWO), &root.join("post.3mf"), |cfg| {
        cfg.insert("post_process".into(), json!([SCRIPT]));
    });
    for (selector, plates) in [("0", &[1, 2][..]), ("1", &[1][..]), ("2", &[2][..])] {
        let base = ["--debug", "0", "--slice", selector, "--outputdir", "out"];
        compare_case(
            &runner,
            &root.join(format!("s{selector}-default")),
            &args(&base, &["--export-3mf", ARCHIVE], &input),
            (237, &[], false),
        );
        compare_case(
            &runner,
            &root.join(format!("s{selector}-nc0")),
            &args(
                &base,
                &["--normative-check=0", "--export-3mf", ARCHIVE],
                &input,
            ),
            (0, plates, true),
        );
    }
}

#[test]
fn saved_one_plate_x1c_downward_check_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("downward-one");
    fs::create_dir_all(&root).unwrap();
    let input = repo_root().join(X1C);
    let fit = write_target(&root, "fit.json", "Downward Fit 0.4", (250, 250, 250));
    let small = write_target(&root, "small.json", "Downward Small 0.4", (5, 5, 5));
    let missing = root.join("missing.json");
    let bad = root.join("bad.json");
    fs::write(&bad, b"{").unwrap();

    for selector in ["0", "1", "2"] {
        let base = ["--debug", "0", "--slice", selector, "--outputdir", "out"];
        compare_default_downward(
            &runner,
            &root.join(format!("def-s{selector}")),
            &args(
                &base,
                &["--downward-check", "--export-3mf", ARCHIVE],
                &input,
            ),
        );
    }
    for (selector, exit, plates, archive) in [
        ("0", 0, &[1][..], true),
        ("1", 0, &[1][..], true),
        ("2", 254, &[][..], false),
    ] {
        let base = ["--debug", "0", "--slice", selector, "--outputdir", "out"];
        let report = compare_case(
            &runner,
            &root.join(format!("fit-s{selector}")),
            &args(
                &base,
                &[
                    "--downward-check",
                    "--downward-settings",
                    fit.to_str().unwrap(),
                    "--export-3mf",
                    ARCHIVE,
                ],
                &input,
            ),
            (exit, plates, archive),
        );
        assert_eq!(
            report["downward_compatible_machine"],
            json!(["Downward Fit 0.4"]),
            "s{selector} downward_compatible_machine at {root:?}"
        );
    }
    let base1 = ["--debug", "0", "--slice", "1", "--outputdir", "out"];
    for (label, target, exit, plates, archive) in [
        ("small-s1", &small, 0, &[1][..], true),
        ("missing-s1", &missing, 253, &[][..], false),
        ("bad-s1", &bad, 251, &[][..], false),
    ] {
        let report = compare_case(
            &runner,
            &root.join(label),
            &args(
                &base1,
                &[
                    "--downward-check",
                    "--downward-settings",
                    target.to_str().unwrap(),
                    "--export-3mf",
                    ARCHIVE,
                ],
                &input,
            ),
            (exit, plates, archive),
        );
        assert!(report.get("downward_compatible_machine").is_none());
    }
}

#[test]
fn saved_two_plates_downward_check_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("downward-two");
    fs::create_dir_all(&root).unwrap();
    let input = repo_root().join(TWO);
    let fit = write_target(&root, "fit.json", "Downward Fit 0.4", (250, 250, 250));
    let small = write_target(&root, "small.json", "Downward Small 0.4", (5, 5, 5));
    for (selector, plates) in [("0", &[1, 2][..]), ("1", &[1][..]), ("2", &[2][..])] {
        let base = ["--debug", "0", "--slice", selector, "--outputdir", "out"];
        let fit_report = compare_case(
            &runner,
            &root.join(format!("fit-s{selector}")),
            &args(
                &base,
                &[
                    "--downward-check",
                    "--downward-settings",
                    fit.to_str().unwrap(),
                    "--export-3mf",
                    ARCHIVE,
                ],
                &input,
            ),
            (0, plates, true),
        );
        assert_eq!(
            fit_report["downward_compatible_machine"],
            json!(["Downward Fit 0.4"])
        );
        let small_report = compare_case(
            &runner,
            &root.join(format!("small-s{selector}")),
            &args(
                &base,
                &[
                    "--downward-check",
                    "--downward-settings",
                    small.to_str().unwrap(),
                    "--export-3mf",
                    ARCHIVE,
                ],
                &input,
            ),
            (0, plates, true),
        );
        assert!(small_report.get("downward_compatible_machine").is_none());
    }
}

#[test]
fn direct_stl_downward_check_parity_and_valid_target_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("downward-stl");
    fs::create_dir_all(&root).unwrap();
    let (settings, filament, stl) = stl_inputs();
    let presets = ["--load-settings", &settings, "--load-filaments", &filament];
    let fit = write_target(&root, "fit.json", "Downward Fit 0.4", (250, 250, 250));
    let missing = root.join("missing.json");
    let bad = root.join("bad.json");
    fs::write(&bad, b"{").unwrap();

    for (selector, plates) in [("0", &[1][..]), ("1", &[1][..]), ("2", &[][..])] {
        let mut argv = vec!["--debug", "0", "--slice", selector, "--outputdir", "out"];
        argv.extend(presets);
        argv.extend(["--downward-check", "--export-3mf", ARCHIVE]);
        compare_case(
            &runner,
            &root.join(format!("def-s{selector}")),
            &args(&argv, &[], &stl),
            (0, plates, true),
        );
    }
    for (label, target, exit) in [("missing", &missing, 253), ("bad", &bad, 251)] {
        let mut argv = vec!["--debug", "0", "--slice", "1", "--outputdir", "out"];
        argv.extend(presets);
        argv.extend([
            "--downward-check",
            "--downward-settings",
            target.to_str().unwrap(),
            "--export-3mf",
            ARCHIVE,
        ]);
        compare_case(
            &runner,
            &root.join(label),
            &args(&argv, &[], &stl),
            (exit, &[], false),
        );
    }
    // ARD-0123: Native dereferences empty plate_obj_size_infos[0] (OrcaSlicer.cpp:4836);
    // Ares refuses deterministically with exit 1 and no output files.
    for (label, selector, with_export) in [
        ("alone-s1", "1", false),
        ("export-s0", "0", true),
        ("export-s1", "1", true),
        ("export-s2", "2", true),
    ] {
        let case = root.join(format!("refuse-{label}"));
        fs::create_dir_all(&case).unwrap();
        let mut argv = vec!["--debug", "0", "--slice", selector, "--outputdir", "out"];
        argv.extend(presets);
        argv.extend([
            "--downward-check",
            "--downward-settings",
            fit.to_str().unwrap(),
        ]);
        if with_export {
            argv.extend(["--export-3mf", ARCHIVE]);
        }
        let output = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case,
            "ares",
            &args(&argv, &[], &stl),
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{label}: {stderr}");
        assert!(output.stdout.is_empty(), "{label} stdout");
        assert!(stderr.contains(STL_REFUSAL), "{label} stderr: {stderr}");
        assert!(
            inventory(&case.join("ares/cwd/out")).is_empty(),
            "{label} wrote files in out/"
        );
    }
}

fn write_target(root: &Path, file: &str, name: &str, (w, d, h): (i32, i32, i32)) -> PathBuf {
    let path = root.join(file);
    let body = json!({
        "name": name,
        "type": "machine",
        "from": "system",
        "printable_area": ["0x0", format!("{w}x0"), format!("{w}x{d}"), format!("0x{d}")],
        "printable_height": h.to_string(),
        "bed_exclude_area": [],
        "wrapping_exclude_area": []
    });
    fs::write(&path, serde_json::to_vec(&body).unwrap()).unwrap();
    path
}

fn compare_default_downward(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    fs::create_dir_all(root).unwrap();
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(native.status.code(), Some(253), "Native at {root:?}");
    assert_eq!(ares.status.code(), Some(253), "Ares at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    for (label, stderr) in [("native", &native.stderr), ("ares", &ares.stderr)] {
        let text = std::str::from_utf8(stderr).unwrap();
        assert!(
            text.starts_with(MISSING_SETTING) && text.ends_with(DEFAULT_TAIL),
            "{label} stderr at {root:?}: {text:?}"
        );
    }
    let [native_out, ares_out] = ["native", "ares"].map(|s| root.join(s).join("cwd/out"));
    assert_eq!(inventory(&native_out), ["result.json"]);
    assert_eq!(inventory(&ares_out), ["result.json"]);
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result.json at {root:?}"
    );
}
