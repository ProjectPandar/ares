use std::{fs, path::Path};

use super::{comparator, invoke};
use crate::OrcaRunner;

const CUSTOM_GCODES: &str = "Metadata/custom_gcode_per_layer.xml";
// Full plate filament sequence is a separate residual.
const SEQUENCE: &str = "Metadata/filament_sequence.json";

#[test]
fn saved_single_plate_custom_gcodes_are_written_on_sliced_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("resave/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("fixture.3mf"),
        include_bytes!(
            "../../../../../tests/parity/session-tool-change-remap-once/x1c-cube-tool-change-to-3.3mf"
        ),
    )
    .unwrap();
    let resave = ["--export-3mf", "saved.3mf", "fixture.3mf"];
    assert_eq!(invoke(runner.bin(), &source, &resave), Some(0), "{root:?}");
    let saved = source.join("saved.3mf");
    assert!(
        comparator::read_members(&saved)
            .iter()
            .any(|entry| entry.name == CUSTOM_GCODES)
    );

    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&saved, cwd.join("saved.3mf")).unwrap();
        let argv = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        let mut members = comparator::read_members(&cwd.join("export.3mf"));
        members.retain(|entry| entry.name != SEQUENCE);
        members
    };
    let native = export(runner.bin(), "native");
    assert!(native.iter().any(|entry| entry.name == CUSTOM_GCODES));
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}
