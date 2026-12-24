//! Multi-input merges where the second file carries settings or instances.
use std::path::Path;

use super::super::OrcaRunner;
use super::plain_multi_support::{
    export, matches_native_fixture, plain, plain_b, plain_b_embedded, plain_b_two,
};

#[test]
fn unsliced_multi_plain_second_embedded_settings_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = plain();
    let second = plain_b_embedded(&runner, root, false);
    matches_native_fixture(
        root,
        "embedded-second",
        &[],
        &[("a.3mf", &first), ("b.3mf", &second)],
        "embedded-second",
    );
}

#[test]
fn unsliced_multi_plain_second_embedded_settings_arranges_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = plain();
    let second = plain_b_embedded(&runner, root, false);
    matches_native_fixture(
        root,
        "embedded-second-arrange",
        &["--arrange", "1"],
        &[("a.3mf", &first), ("b.3mf", &second)],
        "embedded-second-arrange",
    );
}

#[test]
fn unsliced_multi_plain_second_bbl_tag_rejected_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = plain_b();
    let second = plain_b_embedded(&runner, root, true);
    let files: &[(&str, &[u8])] = &[("a.3mf", &first), ("b.3mf", &second)];
    let base = root.join("embedded-bbl-second");
    let argv = ["--export-3mf", "out.3mf", "a.3mf", "b.3mf"];
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(
        native.status.code(),
        ares.status.code(),
        "Native vs Ares exit"
    );
    assert_ne!(native.status.code(), Some(0));
    assert!(!native_dir.join("out.3mf").exists());
    assert!(!ares_dir.join("out.3mf").exists());
}

#[test]
fn unsliced_multi_plain_second_multi_instance_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = plain();
    let second = plain_b_two();
    matches_native_fixture(
        root,
        "multi-instance-second",
        &[],
        &[("a.3mf", &first), ("b.3mf", &second)],
        "multi-instance-second",
    );
}
