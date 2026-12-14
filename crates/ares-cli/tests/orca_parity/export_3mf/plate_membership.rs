use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_export_reassigns_absent_selected_plate_instance_geometrically() {
    assert_export_matches_native(
        "tests/parity/object-layer-profiles/selected-plate-absent.3mf",
        "selected-plate-absent",
    );
}

fn assert_export_matches_native(input: &str, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    let source = fs::read(repo_root().join(input)).unwrap();
    let native = export(&root, "native", runner.bin(), &source);
    let ares = export(
        &root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &source,
    );
    // Split-member order is not stable upstream (the exporter's
    // object map iterates in allocation order), so compare payloads
    // by member name; membership itself is in the plate records.
    let mut native = native;
    let mut ares = ares;
    native.sort_by(|left, right| left.0.cmp(&right.0));
    ares.sort_by(|left, right| left.0.cmp(&right.0));
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn export(root: &Path, label: &str, bin: &Path, input: &[u8]) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = std::process::Command::new(bin)
        .current_dir(&cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}
