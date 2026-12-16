use std::{fs, path::Path};

use super::{comparator, invoke};
use crate::OrcaRunner;

const SETTINGS: &str = "Metadata/project_settings.config";

// A saved project whose config lacks filament-preset-only options exports
// without them: the archive and the G-code config block print the loaded config.
fn assert_loaded_config_exported(fixture: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("resave/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("fixture.3mf"), fixture).unwrap();
    let resave = ["--export-3mf", "saved.3mf", "fixture.3mf"];
    assert_eq!(invoke(runner.bin(), &source, &resave), Some(0), "{root:?}");
    let saved = source.join("saved.3mf");
    let settings = comparator::read_members(&saved)
        .into_iter()
        .find(|entry| entry.name == SETTINGS)
        .unwrap();
    let settings = String::from_utf8(settings.bytes).unwrap();
    for key in [
        "\"pellet_flow_coefficient\"",
        "\"compatible_process_expression_group\"",
        "\"filament_retract_after_wipe\"",
    ] {
        assert!(!settings.contains(key), "resave holds {key}");
    }

    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&saved, cwd.join("saved.3mf")).unwrap();
        let argv = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        comparator::read_members(&cwd.join("export.3mf"))
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}

#[test]
fn saved_prusa_project_without_filament_options_exports_the_loaded_config() {
    assert_loaded_config_exported(include_bytes!(
        "../../../../../tests/parity/adaptive-supportcubic-offset/mk4-supportcubic-d40.3mf"
    ));
}

#[test]
fn saved_creality_project_without_filament_options_exports_the_loaded_config() {
    assert_loaded_config_exported(include_bytes!(
        "../../../../../tests/parity/arachne-extra-overhang/arachne-control.3mf"
    ));
}
