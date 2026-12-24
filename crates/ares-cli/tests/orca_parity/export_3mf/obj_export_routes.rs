//! OBJ sliced-export route cells: arrange-disabled STL/OBJ archives and OBJ
//! slice 0/2 behavior.
use std::fs;
use std::path::Path;

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, presets};
use super::route_regressions::OBJ;
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

fn compat_presets() -> (String, String) {
    let dir = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        dir.join("machine.json").display(),
        dir.join("process.json").display()
    );
    let filament = dir.join("filament.json").display().to_string();
    (settings, filament)
}

fn run(
    runner: &OrcaRunner,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
) -> (
    std::process::Output,
    std::path::PathBuf,
    std::process::Output,
    std::path::PathBuf,
) {
    let base = runner.work_dir().join("obj-export-routes").join(case);
    let argv: Vec<&str> = args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .collect();
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    (native, native_dir, ares, ares_dir)
}

fn assert_result_eq(native_dir: &Path, ares_dir: &Path, case: &str) {
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {case}"
    );
}

#[test]
fn stl_and_obj_arrange_disabled_match_native_complete_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = compat_presets();
    let stl = fs::read(repo_root().join("tests/parity/stl-export-orient/fresh.stl")).unwrap();
    let obj = OBJ.as_bytes();
    for (case, name, bytes) in [
        ("stl-arrange0", "a.stl", stl.as_slice()),
        ("obj-arrange0", "c.obj", obj),
    ] {
        let files: &[(&str, &[u8])] = &[(name, bytes)];
        let args = [
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--arrange",
            "0",
            "--slice",
            "1",
        ];
        let (native, native_dir, ares, ares_dir) = run(&runner, case, &args, files);
        assert!(
            native.status.success(),
            "Native {case}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
        assert_result_eq(&native_dir, &ares_dir, case);
    }
}

#[test]
fn obj_slice_zero_and_two_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let obj = OBJ.as_bytes();
    let files: &[(&str, &[u8])] = &[("c.obj", obj)];
    for (case, slice) in [("obj-slice0", "0"), ("obj-slice2", "2")] {
        let args = [
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--slice",
            slice,
        ];
        let (native, native_dir, ares, ares_dir) = run(&runner, case, &args, files);
        assert!(
            native.status.success(),
            "Native {case}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        if slice == "0" {
            compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
        } else {
            compare_archive_members(
                &archive_members(&native_dir.join("out.3mf")),
                &archive_members(&ares_dir.join("out.3mf")),
                &ares_dir.join("out.3mf"),
            );
        }
        assert_result_eq(&native_dir, &ares_dir, case);
    }
}
