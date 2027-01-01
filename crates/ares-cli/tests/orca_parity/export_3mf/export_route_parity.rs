//! Parity coverage for BBL plain `--arrange 1 --export-3mf`, mixed STL+3MF
//! unsliced `--export-3mf`, `--enable-timelapse` export routes, and `--uptodate`
//! on `print-bed-two-plates.3mf` plate 2 with explicit `X` in `change_filament_gcode`.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::sorted_object_block;
use crate::{native_wall_clock::result_comparison_bytes, runner::repo_root};

#[path = "export_route_parity/amf_and_mixed_unsliced.rs"]
mod amf_and_mixed_unsliced;
#[path = "export_route_parity/drc_export_3mf.rs"]
mod drc_export_3mf;
#[path = "export_route_parity/mixed_sliced.rs"]
mod mixed_sliced;
#[path = "export_route_parity/multiplate_offsets_and_ordinals.rs"]
mod multiplate_offsets_and_ordinals;
#[path = "export_route_parity/saved_backslash_name.rs"]
mod saved_backslash_name;
#[path = "export_route_parity/timelapse_and_uptodate.rs"]
mod timelapse_and_uptodate;

pub(super) fn run_side(
    base: &Path,
    side: &str,
    bin: &Path,
    args: &[String],
    files: &[(&str, &[u8])],
) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    for (name, bytes) in files {
        fs::write(cwd.join(name), bytes).unwrap();
    }
    let appdir = crate::orca_job_appdir::job_appdir(base.join(format!("{side}-app")));
    let mut cmd = Command::new(bin);
    cmd.current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .args(args);
    let output = if crate::runner::native_command::is_native(Path::new(cmd.get_program())) {
        let capture = cwd.with_file_name(format!("{side}.native.oracle"));
        crate::runner::native_command::run(&mut cmd, &capture)
    } else {
        cmd.output().unwrap()
    };
    (output, cwd)
}

pub(super) fn compare_3mf_export(
    root: &Path,
    runner: &OrcaRunner,
    case: &str,
    extra: &[&str],
    files: &[(&str, &[u8])],
) {
    let argv: Vec<String> = extra
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .map(str::to_owned)
        .collect();
    let base = root.join(case);
    let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native {case}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(
        &sorted_object_block(archive_members(&native_dir.join("out.3mf"))),
        &sorted_object_block(archive_members(&ares_dir.join("out.3mf"))),
        &ares_dir.join("out.3mf"),
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {case}"
    );
}

#[test]
fn bbl_plain_3mf_export_arrange_forced_and_default_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-plain-arrange");
    let tiny = fs::read(repo_root().join("tests/parity/convert-unit-inputs/tiny.3mf")).unwrap();
    for (case, extra) in [
        ("auto", &[][..]),
        ("arrange0", &["--arrange", "0"][..]),
        ("arrange1", &["--arrange", "1"][..]),
    ] {
        compare_3mf_export(&root, &runner, case, extra, &[("tiny.3mf", &tiny)]);
    }
}

#[test]
fn mixed_stl_and_3mf_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("mixed-stl-3mf");
    let repo = repo_root();
    let cube = fs::read(repo.join("tests/parity/cube10.stl")).unwrap();
    let fresh = fs::read(repo.join("tests/parity/stl-export-orient/fresh.stl")).unwrap();
    let plain = fs::read(repo.join("tests/parity/convert-unit-inputs/plain.3mf")).unwrap();
    let saved = fs::read(repo.join("tests/parity/export-stl-saved-project/saved.3mf")).unwrap();
    for (case, extra, files) in [
        (
            "stl-plain-auto",
            &[][..],
            &[("cube10.stl", cube.as_slice()), ("plain.3mf", &plain)][..],
        ),
        (
            "stl-plain-a0",
            &["--arrange", "0"][..],
            &[("cube10.stl", cube.as_slice()), ("plain.3mf", &plain)][..],
        ),
        (
            "stl-plain-a1",
            &["--arrange", "1"][..],
            &[("cube10.stl", cube.as_slice()), ("plain.3mf", &plain)][..],
        ),
        (
            "plain-stl-auto",
            &[][..],
            &[("plain.3mf", plain.as_slice()), ("cube10.stl", &cube)][..],
        ),
        (
            "plain-stl-a0",
            &["--arrange", "0"][..],
            &[("plain.3mf", plain.as_slice()), ("cube10.stl", &cube)][..],
        ),
        (
            "plain-stl-a1",
            &["--arrange", "1"][..],
            &[("plain.3mf", plain.as_slice()), ("cube10.stl", &cube)][..],
        ),
        (
            "fresh-plain-auto",
            &[][..],
            &[("fresh.stl", fresh.as_slice()), ("plain.3mf", &plain)][..],
        ),
        (
            "fresh-plain-a0",
            &["--arrange", "0"][..],
            &[("fresh.stl", fresh.as_slice()), ("plain.3mf", &plain)][..],
        ),
        (
            "saved-stl-auto",
            &[][..],
            &[("saved.3mf", saved.as_slice()), ("cube10.stl", &cube)][..],
        ),
        (
            "saved-stl-a0",
            &["--arrange", "0"][..],
            &[("saved.3mf", saved.as_slice()), ("cube10.stl", &cube)][..],
        ),
        (
            "saved-stl-a1",
            &["--arrange", "1"][..],
            &[("saved.3mf", saved.as_slice()), ("cube10.stl", &cube)][..],
        ),
        (
            "saved-fresh-auto",
            &[][..],
            &[("saved.3mf", saved.as_slice()), ("fresh.stl", &fresh)][..],
        ),
        (
            "saved-fresh-a0",
            &["--arrange", "0"][..],
            &[("saved.3mf", saved.as_slice()), ("fresh.stl", &fresh)][..],
        ),
    ] {
        compare_3mf_export(&root, &runner, case, extra, files);
    }

    let invalid_files: &[(&str, &[u8])] = &[("cube10.stl", &cube), ("saved.3mf", &saved)];
    let argv: Vec<String> = ["--export-3mf", "out.3mf", "cube10.stl", "saved.3mf"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let base = root.join("stl-saved-order");
    let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, invalid_files);
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        invalid_files,
    );
    assert_eq!(native.status.code(), Some(252));
    assert_eq!(ares.status.code(), native.status.code());
    assert!(!native_dir.join("out.3mf").exists());
    assert!(!ares_dir.join("out.3mf").exists());
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "stl-saved-order result.json"
    );
}
