use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// Two objects sharing one mesh painted with filament 2 (`paint_color="8"`,
/// `TriangleSelector.cpp:1742-1743` packing in `Model.cpp:4123`): a GUI
/// clone of a color-painted object (`Selection.cpp:3293` copies the object
/// with its shared mesh and painting), whose painted resource the writer
/// reuses for the clone (`bbs_3mf.cpp:7371-7381`).
#[test]
fn unsliced_saved_painted_shared_mesh_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("painted-shared"),
        "painted-shared",
        "tests/parity/saved-painted/pshared.3mf",
    );
}

/// Two objects with differing paint codes (filament 2 vs filament 1,
/// `paint_color="8"` vs `"4"`): differing facet annotations allocate a
/// fresh resource per volume (`bbs_3mf.cpp:7381-7396`).
#[test]
fn unsliced_saved_painted_differing_meshes_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("painted-differing"),
        "painted-differing",
        "tests/parity/saved-painted/pdiffer.3mf",
    );
}

/// One multipart object whose two parts reference one painted mesh
/// (`paint_color="8"`): the writer keeps the single painted resource for
/// both parts (`bbs_3mf.cpp:7371-7381`).
#[test]
fn unsliced_saved_painted_multipart_shared_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("painted-multipart-shared"),
        "painted-multipart-shared",
        "tests/parity/saved-painted/mshared.3mf",
    );
}
