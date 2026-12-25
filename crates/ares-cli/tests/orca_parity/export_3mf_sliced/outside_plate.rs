//! Saved `--export-3mf` with an instance outside every plate (`PartPlate.cpp:7490-7544,8450-8454`,
//! `PrintApply.cpp:193-225`). Spec: docs/architecture/saved-sliced-export-outside-plate-instance.md.
use std::{ffi::OsString, fs, path::Path};

use super::super::{
    super::export_3mf::{archive_members, compare_archive_members},
    compare_sliced_archives,
};
use crate::{
    case_support::cli_run as run,
    golden,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const FIXTURE: &str = "tests/parity/partial-volume/fully-outside.3mf";
const ARCHIVE: &str = "exported.3mf";

#[test]
fn saved_single_plate_slice_one_export_with_instance_outside_matches_native() {
    compare("outside-slice-1", &["--slice", "1"], true);
}

#[test]
fn saved_single_plate_slice_zero_export_with_instance_outside_matches_native() {
    compare("outside-slice-0", &["--slice", "0"], true);
}

#[test]
fn saved_single_plate_unsliced_export_with_instance_outside_matches_native() {
    compare("outside-unsliced", &[], false);
}

fn compare(label: &str, action: &[&str], sliced: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    fs::create_dir_all(&root).unwrap();
    let mut argv: Vec<OsString> = action.iter().map(OsString::from).collect();
    argv.extend(["--outputdir", "out", "--export-3mf", ARCHIVE].map(OsString::from));
    argv.push(repo_root().join(FIXTURE).into());
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert!(
        native.status.success(),
        "Native exit for {label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit for {label}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "stderr for {label}");
    assert_eq!(ares.stdout, native.stdout, "stdout for {label}");
    let [native_out, ares_out] = ["native", "ares"].map(|engine| root.join(engine).join("cwd/out"));
    let report = |out: &Path| result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
    assert_eq!(report(&ares_out), report(&native_out), "report for {label}");
    if sliced {
        let gcode = |out: &Path| fs::read(out.join("plate_1.gcode")).unwrap();
        golden::compare_ordered_bytes_generator_only(&gcode(&native_out), &gcode(&ares_out))
            .unwrap_or_else(|error| panic!("plate_1.gcode for {label}: {error}"));
        compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
    } else {
        compare_archive_members(
            &archive_members(&native_out.join(ARCHIVE)),
            &archive_members(&ares_out.join(ARCHIVE)),
            &ares_out.join(ARCHIVE),
        );
    }
}
