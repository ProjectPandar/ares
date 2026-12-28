use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes};

use super::super::{default_placement::inventory, run_inputs};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const MODIFIER: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/modifier.3mf");
const PLATE_LOCAL: &[u8] =
    include_bytes!("../../../../../../tests/parity/shared-mesh-centering/plate-local.3mf");

struct Run {
    dir: PathBuf,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: Vec<PathBuf>,
}

struct SideCase<'a> {
    args: &'a [&'a str],
    setup: fn(&Path),
}

fn run_side(root: &Path, label: &str, side: &str, mut command: Command, case: SideCase<'_>) -> Run {
    let SideCase { args, setup } = case;
    let dir = root.join(format!("{label}-{side}"));
    fs::create_dir_all(&dir).unwrap();
    setup(&dir);
    command
        .current_dir(&dir)
        .env("TMPDIR", dir.join("tmp"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .arg("--logfile")
        .arg(root.join(format!("{label}-{side}.log")))
        .args(args)
        .arg("../saved.3mf");
    let (code, stderr) = if args.contains(&"") {
        let output = command.output().unwrap();
        fs::create_dir_all(dir.join("tmp")).unwrap();
        fs::write(dir.with_extension("stdout"), &output.stdout).unwrap();
        fs::write(dir.with_extension("stderr"), &output.stderr).unwrap();
        (output.status.code(), output.stderr)
    } else {
        run_inputs(
            &mut command,
            &dir,
            side,
            &["../saved.3mf"],
            &dir.join("tmp"),
        )
    };
    let stdout = fs::read(dir.with_extension("stdout")).unwrap();
    let files = inventory(&dir);
    Run {
        dir,
        code,
        stdout,
        stderr,
        files,
    }
}

struct CompareCase<'a> {
    label: &'a str,
    input: &'a [u8],
    args: &'a [&'a str],
    setup: fn(&Path),
    compare_result: bool,
}

fn compare_run(runner: &OrcaRunner, case: CompareCase<'_>) -> (Run, Run) {
    let CompareCase {
        label,
        input,
        args,
        setup,
        compare_result,
    } = case;
    let root = runner.work_dir();
    fs::write(root.join("saved.3mf"), input).unwrap();
    let native = run_side(
        root,
        label,
        "native",
        Command::new(runner.bin()),
        SideCase { args, setup },
    );
    let ares = run_side(
        root,
        label,
        "ares",
        Command::new(env!("CARGO_BIN_EXE_ares")),
        SideCase { args, setup },
    );
    assert_eq!(native.code, ares.code, "{label}: exit");
    assert_eq!(native.stdout, ares.stdout, "{label}: stdout");
    assert_eq!(native.stderr, ares.stderr, "{label}: stderr");
    assert_eq!(native.files, ares.files, "{label}: inventory");
    for path in &native.files {
        let native_path = native.dir.join(path);
        let ares_path = ares.dir.join(path);
        if fs::symlink_metadata(&native_path).is_ok_and(|meta| meta.file_type().is_symlink()) {
            assert!(ares_path.is_symlink(), "{label}: {path:?}");
            continue;
        }
        let native_bytes = fs::read(&native_path).unwrap();
        let ares_bytes = fs::read(&ares_path).unwrap();
        if path.ends_with("result.json") {
            if compare_result {
                assert_eq!(
                    result_comparison_bytes(&ares_bytes),
                    result_comparison_bytes(&native_bytes),
                    "{label}: {path:?}"
                );
            }
        } else if path.extension().is_some_and(|ext| ext == "gcode") {
            continue;
        } else {
            assert_eq!(ares_bytes, native_bytes, "{label}: {path:?}");
        }
    }
    (native, ares)
}

#[test]
fn cli_export_stl_saved_project_repetitions_slice_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, input, slice) in [
        ("rep-plates-s1", TWO_PLATES, "1"),
        ("rep-plates-s2", TWO_PLATES, "2"),
        ("rep-modifier-s1", MODIFIER, "1"),
        ("rep-plate-local-s2", PLATE_LOCAL, "2"),
    ] {
        let args = [
            "--outputdir",
            "out",
            "--repetitions",
            "2",
            "--slice",
            slice,
            "--export-stl",
        ];
        let (native, _) = compare_run(
            &runner,
            CompareCase {
                label,
                input,
                args: &args,
                setup: |_| {},
                compare_result: false,
            },
        );
        assert_eq!(native.code, Some(0), "{label}");
        assert!(
            native
                .files
                .iter()
                .filter(|path| path.extension().is_some_and(|ext| ext == "stl"))
                .count()
                == 2,
            "{label}: {:?}",
            native.files
        );
    }
}

#[test]
fn cli_export_stl_saved_project_selected_plate_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, input, plural) in [
        ("arr-plates-single", TWO_PLATES, false),
        ("arr-plates-plural", TWO_PLATES, true),
        ("arr-plate-local-single", PLATE_LOCAL, false),
        ("arr-plate-local-plural", PLATE_LOCAL, true),
    ] {
        let args: Vec<&str> = if plural {
            vec![
                "--outputdir",
                "out",
                "--arrange",
                "1",
                "--slice",
                "2",
                "--export-stls",
                "out/plurals",
            ]
        } else {
            vec![
                "--outputdir",
                "out",
                "--arrange",
                "1",
                "--slice",
                "2",
                "--export-stl",
            ]
        };
        let (native, _) = compare_run(
            &runner,
            CompareCase {
                label,
                input,
                args: &args,
                setup: |_| {},
                compare_result: false,
            },
        );
        assert_eq!(native.code, Some(0), "{label}");
        assert!(
            native
                .files
                .iter()
                .any(|path| path.extension().is_some_and(|ext| ext == "stl")),
            "{label}: {:?}",
            native.files
        );
    }
}

#[cfg(unix)]
#[test]
fn cli_export_stl_saved_project_failure_retains_slice_report_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (native, _) = compare_run(
        &runner,
        CompareCase {
            label: "slice-export-fail-report",
            input: TWO_PLATES,
            args: &["--outputdir", "out", "--slice", "1", "--export-stl"],
            setup: |dir| {
                fs::create_dir(dir.join("out")).unwrap();
                std::os::unix::fs::symlink("missing", dir.join("out/stl")).unwrap();
            },
            compare_result: true,
        },
    );
    assert_eq!(native.code, Some(245), "slice-export-fail-report");
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(native.dir.join("out/result.json")).unwrap()).unwrap();
    assert_eq!(report["layer_height"], 0.20000000298023224, "layer_height");
    assert_eq!(report["wall_loops"], 2, "wall_loops");
    assert_eq!(
        report["sparse_infill_density"], 15.0,
        "sparse_infill_density"
    );
    assert_eq!(report["sliced_plates"][0]["id"], 1, "sliced_plates");
}

#[test]
fn cli_export_stl_empty_output_values_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved: &[u8] =
        include_bytes!("../../../../../../tests/parity/export-stl-saved-project/saved.3mf");
    for (label, args) in [
        ("empty-outputdir", vec!["--outputdir", "", "--export-stl"]),
        (
            "empty-export-stls",
            vec!["--outputdir", "out", "--export-stls", ""],
        ),
    ] {
        let (native, _) = compare_run(
            &runner,
            CompareCase {
                label,
                input: saved,
                args: &args,
                setup: |_| {},
                compare_result: true,
            },
        );
        assert_eq!(native.code, Some(0), "{label}");
        assert!(
            native
                .files
                .iter()
                .any(|path| path.extension().is_some_and(|ext| ext == "stl")),
            "{label}: {:?}",
            native.files
        );
    }
}
