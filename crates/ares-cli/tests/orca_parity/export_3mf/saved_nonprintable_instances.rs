use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// One object with two instances, the first scaled and marked
/// `printable="0"`, the second translated and printable: the importer
/// stores the flag per instance (`bbs_3mf.cpp:4361-4448`) and the writer
/// emits it per build item (`bbs_3mf.cpp:7425`, `:7874-7875`).
#[test]
fn unsliced_saved_nonprintable_first_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonprintable-first-instance"),
        "nonprintable-first-instance",
        "tests/parity/print-object-centering/nonprintable-first.3mf",
    );
}

/// Two objects, the first carrying only a non-printable instance
/// (`printable="0"`, translation only) and the second printable: the
/// translation-only projection keeps the flag instead of forcing it
/// (`bbs_3mf.cpp:7874-7875`).
#[test]
fn unsliced_saved_nonprintable_object_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("nonprintable-object"),
        "nonprintable-object",
        "tests/parity/shared-mesh-centering/unassigned-owner.3mf",
    );
}
