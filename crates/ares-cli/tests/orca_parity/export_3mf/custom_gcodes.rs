use std::fs;
use std::path::Path;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_export_regenerates_pause_custom_gcode() {
    assert_resaved_export_matches(
        "tests/parity/plate-custom-gcode-emission/pause.3mf",
        "pause",
    );
}

#[test]
fn unsliced_export_regenerates_color_change_custom_gcode() {
    assert_resaved_export_matches(
        "tests/parity/plate-custom-gcode-emission/color-change.3mf",
        "color-change",
    );
}

#[test]
fn unsliced_export_regenerates_template_custom_gcode() {
    assert_resaved_export_matches(
        "tests/parity/plate-custom-gcode-emission/template.3mf",
        "template",
    );
}

#[test]
fn unsliced_export_regenerates_tool_change_custom_gcode() {
    assert_resaved_export_matches(
        "tests/parity/plate-custom-gcode-emission/tool-change.3mf",
        "tool-change",
    );
}

#[test]
fn unsliced_export_regenerates_overview_custom_gcodes() {
    assert_resaved_export_matches(
        "tests/parity/custom-gcode-overview/overview.3mf",
        "overview",
    );
}

#[test]
fn unsliced_export_regenerates_all_custom_gcode_types() {
    assert_resaved_export_matches("tests/parity/plate-custom-gcodes/plates.3mf", "plates");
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
                .any(|(name, _)| name == "Metadata/custom_gcode_per_layer.xml"),
            "custom G-code member missing in {label}"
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
