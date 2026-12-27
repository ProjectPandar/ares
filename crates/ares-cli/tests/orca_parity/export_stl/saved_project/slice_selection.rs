use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    OrcaRunner, cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes,
};

use super::super::{default_placement::inventory, run_inputs};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

struct Run {
    dir: PathBuf,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: Vec<PathBuf>,
}

fn run_side(root: &Path, label: &str, side: &str, mut command: Command, args: &[&str]) -> Run {
    let dir = root.join(format!("{label}-{side}"));
    fs::create_dir_all(&dir).unwrap();
    command
        .current_dir(&dir)
        .env("TMPDIR", dir.join("tmp"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .arg("--logfile")
        .arg(root.join(format!("{label}-{side}.log")))
        .args(args)
        .arg("../saved.3mf");
    let (code, stderr) = run_inputs(
        &mut command,
        &dir,
        side,
        &["../saved.3mf"],
        &dir.join("tmp"),
    );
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

fn compare_run(label: &str, args: &[&str]) -> (OrcaRunner, Run, Run) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("ARES_ORCA_BIN required");
    };
    let root = runner.work_dir();
    fs::write(root.join("saved.3mf"), TWO_PLATES).unwrap();
    let native = run_side(root, label, "native", Command::new(runner.bin()), args);
    let ares = run_side(
        root,
        label,
        "ares",
        Command::new(env!("CARGO_BIN_EXE_ares")),
        args,
    );
    assert_eq!(native.code, ares.code, "{label}: exit");
    assert_eq!(native.stdout, ares.stdout, "{label}: stdout");
    assert_eq!(native.stderr, ares.stderr, "{label}: stderr");
    assert_eq!(native.files, ares.files, "{label}: file inventory");
    for path in &native.files {
        let native_bytes = fs::read(native.dir.join(path)).unwrap();
        let ares_bytes = fs::read(ares.dir.join(path)).unwrap();
        if path.extension().is_some_and(|ext| ext == "gcode") {
            let normalize = |bytes: &[u8], producer: &str| {
                normalize_generator(&String::from_utf8_lossy(bytes), producer)
            };
            assert_eq!(
                normalize(&ares_bytes, "Ares"),
                normalize(&native_bytes, "OrcaSlicer"),
                "{label}: {path:?}"
            );
        } else if path.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{label}: {path:?}"
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "{label}: {path:?}");
        }
    }
    (runner, native, ares)
}

fn order_label(export_first: bool) -> &'static str {
    if export_first {
        "export-before-slice"
    } else {
        "slice-before-export"
    }
}

fn kind_label(plural: bool) -> &'static str {
    if plural { "plural" } else { "single" }
}

fn stl_path(plural: bool) -> &'static str {
    if plural {
        "out/plurals/obj_1_cube10.stl"
    } else {
        "out/stl/obj_1_cube10.stl"
    }
}

fn route_args(export_first: bool, plural: bool, slice_arg: &str) -> Vec<&str> {
    let export = if plural {
        "--export-stls"
    } else {
        "--export-stl"
    };
    let mut args = vec!["--outputdir", "out", "--arrange", "0"];
    if export_first {
        args.push(export);
        if plural {
            args.push("out/plurals");
        }
        args.push("--slice");
        args.push(slice_arg);
    } else {
        args.push("--slice");
        args.push(slice_arg);
        args.push(export);
        if plural {
            args.push("out/plurals");
        }
    }
    args
}

fn invalid_args(export_first: bool) -> Vec<&'static str> {
    let mut args = vec!["--outputdir", "out", "--arrange", "0"];
    if export_first {
        args.extend(["--export-stl", "--slice", "9"]);
    } else {
        args.extend(["--slice", "9", "--export-stl"]);
    }
    args
}

#[test]
fn cli_export_stl_saved_project_slice_selection_matches_native() {
    let Some(_runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (slice, slice_arg) in [(1, "1"), (2, "2")] {
        for plural in [false, true] {
            for export_first in [false, true] {
                let label = format!(
                    "slice-{slice}-{}-{}",
                    kind_label(plural),
                    order_label(export_first)
                );
                let args = route_args(export_first, plural, slice_arg);
                let (_runner, native, ares) = compare_run(&label, &args);
                assert_eq!(native.code, Some(0), "{label}");
                assert_eq!(ares.code, native.code, "{label}");
                let mut expected: Vec<PathBuf> = vec![
                    PathBuf::from(format!("out/plate_{slice}.gcode")),
                    PathBuf::from(stl_path(plural)),
                    PathBuf::from("out/result.json"),
                ];
                expected.sort();
                assert_eq!(native.files, expected, "{label}: native inventory");
                assert_eq!(ares.files, expected, "{label}: ares inventory");
            }
        }
    }
}

#[test]
fn cli_export_stl_saved_project_invalid_slice_writes_no_files_matches_native() {
    let Some(_runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for export_first in [false, true] {
        let label = format!("slice-9-{}", order_label(export_first));
        let args = invalid_args(export_first);
        let (_runner, native, ares) = compare_run(&label, &args);
        assert_eq!(native.code, Some(254), "{label}");
        assert_eq!(ares.code, native.code, "{label}");
        assert!(
            native.files.is_empty(),
            "{label}: native wrote {native:?}",
            native = native.files
        );
        assert!(
            ares.files.is_empty(),
            "{label}: ares wrote {ares:?}",
            ares = ares.files
        );
        assert!(!native.dir.join("out").exists(), "{label}");
        assert!(!ares.dir.join("out").exists(), "{label}");
    }
}
