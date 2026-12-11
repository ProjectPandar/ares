use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// Two objects sharing one mesh fuzzy-painted with the single fuzzy state
/// (`paint_fuzzy_skin="4"`, `TriangleSelector.cpp:1742-1743` packing in
/// `Model.cpp:4123`): a GUI clone of a fuzzy-painted object
/// (`Selection.cpp:3293` copies the object with its shared mesh and
/// painting), whose painted resource the writer reuses for the clone
/// (`bbs_3mf.cpp:7371-7382`).
#[test]
fn unsliced_saved_fuzzy_painted_shared_mesh_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("fuzzy-painted-shared"),
        "fuzzy-painted-shared",
        "tests/parity/saved-fuzzy-painted/fuzzshared.3mf",
    );
}

/// Two objects differing in fuzzy paint (painted vs unpainted,
/// `paint_fuzzy_skin="4"`): differing facet annotations allocate a
/// fresh resource per volume (`bbs_3mf.cpp:7382-7396`).
#[test]
fn unsliced_saved_fuzzy_painted_differing_meshes_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("fuzzy-painted-differing"),
        "fuzzy-painted-differing",
        "tests/parity/saved-fuzzy-painted/fuzzdiffer.3mf",
    );
}

/// One multipart object whose two parts reference one fuzzy-painted mesh
/// (`paint_fuzzy_skin="4"`): the writer keeps the single painted resource
/// for both parts (`bbs_3mf.cpp:7371-7382`).
#[test]
fn unsliced_saved_fuzzy_painted_multipart_shared_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("fuzzy-painted-multipart-shared"),
        "fuzzy-painted-multipart-shared",
        "tests/parity/saved-fuzzy-painted/fuzzmultipart.3mf",
    );
}
