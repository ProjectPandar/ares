#![cfg(target_os = "linux")]

//! `ArrangeJob.cpp:346-354`, `OrcaSlicer.cpp:5688-5727`: CLI global arrange skips only
//! project-locked plates, not plates that define their own print sequence
//! (spec: docs/architecture/cli-arrange-gui-plate-locks.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

#[test]
fn saved_plate_with_its_own_print_sequence_arranges_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let argv: Vec<OsString> = vec![
        "--outputdir".into(),
        "out".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        super::repo_root()
            .join("tests/parity/saved-plate-membership/plate-print-sequence.3mf")
            .into_os_string(),
    ];
    let root = tempfile::Builder::new()
        .prefix("sweep-saved-plate-sequence-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_cli(Path::new(&root), &argv, &runner);
}
