use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_saved_multi_part_export_matches_native_overlap_auto() {
    check("tests/parity/auto-brim-exact-group-assignment/overlap-auto.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_k1_stack_plain() {
    check("tests/parity/seam-paint-volumes/k1-stack-plain.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_mk4_stack_plain() {
    check("tests/parity/seam-paint-volumes/mk4-stack-plain.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_x1c_stack_plain() {
    check("tests/parity/seam-paint-volumes/x1c-stack-plain.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_k1_stack_painted() {
    check("tests/parity/seam-paint-volumes/k1-stack-painted.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_x1c_stack_painted() {
    check("tests/parity/seam-paint-volumes/x1c-stack-painted.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_local_id_bfs() {
    check("tests/parity/shared-mesh-centering/local-id-bfs.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_same_path_repeat() {
    check("tests/parity/shared-mesh-centering/same-path-repeat.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_filament_override_range() {
    check("tests/parity/filament-override-range/base.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_max_travel_detour_3parts() {
    check("tests/parity/max-travel-detour/detour-3parts.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_fuzzy_painted_multipart() {
    check("tests/parity/saved-fuzzy-painted/fuzzmultipart.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_painted_shared_multipart() {
    check("tests/parity/saved-painted/mshared.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_part_option_multipart() {
    check("tests/parity/saved-part-options/multipart.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_seam_painted_multipart() {
    check("tests/parity/saved-seam-painted/seammultipart.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_color_multipart() {
    check("tests/parity/saved-sliced-painted/color-multipart.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_seam_multipart() {
    check("tests/parity/saved-sliced-painted/seam-multipart.3mf");
}

#[test]
fn unsliced_saved_multi_part_export_matches_native_nested_bfs() {
    check("tests/parity/shared-mesh-centering/nested-bfs.3mf");
}

fn check(path: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tag = Path::new(path)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let root = runner.work_dir().join(format!("source-offsets-{tag}"));
    let source = repo_root().join(path);
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        let name = source.file_name().unwrap().to_str().unwrap().to_owned();
        fs::copy(&source, cwd.join(&name)).unwrap();
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf", &name]),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed for {path} in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}
