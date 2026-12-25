#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:4453,4699-4712`: a saved project's plates take the instances that reach
//! them on the saved bed, and only those move with a changed bed
//! (spec: docs/architecture/plain-3mf-plate-membership.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

fn compare(prefix: &str, input: &str, options: &[&str], presets: Option<[&str; 3]>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let mut argv: Vec<OsString> = ["--outputdir", "out", "--slice", "0"]
        .iter()
        .chain(options)
        .map(OsString::from)
        .collect();
    if let Some(files) = presets {
        let [machine, process, filament] = files.map(|file| repo.join(file));
        argv.extend([
            "--load-settings".into(),
            format!("{};{}", machine.display(), process.display()).into(),
            "--load-filaments".into(),
            filament.into_os_string(),
        ]);
    }
    argv.push(repo.join("tests/parity").join(input).into_os_string());
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_cli(Path::new(&root), &argv, &runner);
}

const LARGER_BED: [&str; 3] = [
    "OrcaSlicer/resources/profiles/Anycubic/machine/Anycubic Kobra 3 Max 0.4 nozzle.json",
    "OrcaSlicer/resources/profiles/Anycubic/process/0.20mm Standard @Anycubic Kobra 3 Max 0.4 nozzle.json",
    "OrcaSlicer/resources/profiles/Anycubic/filament/Anycubic PLA @Anycubic Kobra 3 Max 0.4 nozzle.json",
];
const SMALLER_BED: [&str; 3] = [
    "tests/parity/direct-stl-process-compatibility/machine.json",
    "tests/parity/direct-stl-process-compatibility/process.json",
    "tests/parity/direct-stl-process-compatibility/filament.json",
];

#[test]
fn saved_instance_outside_the_single_plate_matches_native() {
    compare(
        "sweep-saved-plate-outside-",
        "partial-volume/fully-outside.3mf",
        &["--arrange", "1"],
        Some(LARGER_BED),
    );
}

#[test]
fn saved_instance_without_a_plate_record_matches_native() {
    compare(
        "sweep-saved-plate-unlisted-",
        "saved-plate-membership/unlisted-instance.3mf",
        &[],
        Some(SMALLER_BED),
    );
}

#[test]
fn saved_instance_listed_on_another_plate_matches_native() {
    compare(
        "sweep-saved-plate-other-",
        "saved-plate-membership/listed-on-other-plate.3mf",
        &[],
        None,
    );
}

#[test]
fn saved_plate_with_its_own_print_sequence_arranges_like_native() {
    compare(
        "sweep-saved-plate-sequence-",
        "saved-plate-membership/plate-print-sequence.3mf",
        &["--arrange", "1"],
        None,
    );
}
