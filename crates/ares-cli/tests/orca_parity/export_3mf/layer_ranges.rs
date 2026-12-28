use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_export_regenerates_density_layer_ranges() {
    assert_resaved_export_matches("tests/parity/object-layer-ranges/density.3mf", "density");
}

#[test]
fn unsliced_export_regenerates_extruder_range_layer_ranges() {
    assert_resaved_export_matches(
        "tests/parity/height-range-extruder-above-count/x1c-range-extruder-3-of-2.3mf",
        "extruder-range",
    );
}

#[test]
fn unsliced_export_regenerates_speed_layer_ranges() {
    assert_resaved_export_matches("tests/parity/object-layer-ranges/speed.3mf", "speed");
}

#[test]
fn unsliced_export_regenerates_width_layer_ranges() {
    assert_resaved_export_matches("tests/parity/object-layer-ranges/width.3mf", "width");
}

#[test]
fn unsliced_export_regenerates_profile_gap_layer_ranges() {
    assert_resaved_export_matches(
        "tests/parity/object-layer-ranges/profile-gap.3mf",
        "profile-gap",
    );
}

#[test]
fn unsliced_export_regenerates_spiral_layer_ranges() {
    assert_resaved_export_matches("tests/parity/spiral-layer-ranges/active.3mf", "spiral");
}

fn assert_resaved_export_matches(input: &str, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    let source = fs::read(repo_root().join(input)).unwrap();
    export(&root, "resave", runner.bin(), &source);
    let input_bytes = fs::read(root.join("resave/export.3mf")).unwrap();
    let native = export(&root, "native", runner.bin(), &input_bytes);
    let ares = export(
        &root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &input_bytes,
    );
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
    for members in [&native, &ares] {
        assert!(
            members
                .iter()
                .any(|(name, _)| name == "Metadata/layer_config_ranges.xml"),
            "layer config ranges member missing in {label}"
        );
    }
}

fn export(root: &Path, label: &str, bin: &Path, input: &[u8]) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}
