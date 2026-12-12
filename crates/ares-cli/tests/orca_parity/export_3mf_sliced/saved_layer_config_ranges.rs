use std::{
    fs,
    path::{Path, PathBuf},
};

use super::super::export_3mf_sliced::{comparator, invoke};
use crate::OrcaRunner;

const SLICED_ARGV: [&str; 7] = [
    "--slice",
    "1",
    "--arrange",
    "0",
    "--export-3mf",
    "export.3mf",
    "input.3mf",
];

const RANGES_MEMBER: &str = "Metadata/layer_config_ranges.xml";

// Canonicalize a tracked height-range fixture through an unsliced Native
// re-export so the measured input is Native-written.
fn write_resaved_input(runner: &OrcaRunner, root: &Path, label: &str, fixture: &[u8]) -> Vec<u8> {
    let resave = root.join(format!("{label}-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("fixture.3mf"), fixture).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--arrange", "0", "--export-3mf", "saved.3mf", "fixture.3mf"],
        ),
        Some(0),
        "{label} resave failed"
    );
    let input = fs::read(resave.join("saved.3mf")).unwrap();
    let _project = ares_core::load_project(&input).unwrap();
    input
}

fn assert_sliced_match(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) -> PathBuf {
    let native_cwd = root.join(format!("{label}-native/cwd"));
    let ares_cwd = root.join(format!("{label}-ares/cwd"));
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    assert_eq!(invoke(runner.bin(), &native_cwd, &SLICED_ARGV), Some(0));
    let native = comparator::read_members(&native_cwd.join("export.3mf"));
    assert_eq!(
        invoke(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &ares_cwd,
            &SLICED_ARGV
        ),
        Some(0),
        "sliced export failed"
    );
    let actual = comparator::read_members(&ares_cwd.join("export.3mf"));
    comparator::compare_members(native, actual);
    native_cwd.join("export.3mf")
}

#[test]
fn cli_saved_sliced_3mf_with_height_range_modifier_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture =
        include_bytes!("../../../../../tests/parity/object-layer-ranges/modifier-range.3mf");
    let input = write_resaved_input(&runner, root, "range", fixture);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert_eq!(object.layer_config_ranges().len(), 1);
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    let native_export = assert_sliced_match(&runner, root, "range", &input);
    let native = comparator::read_members(&native_export);
    assert!(
        native.iter().any(|entry| entry.name == RANGES_MEMBER),
        "{RANGES_MEMBER} missing in native export"
    );
    assert_eq!(native.len(), 14);
}

#[test]
fn cli_saved_sliced_3mf_without_height_range_modifier_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixture =
        include_bytes!("../../../../../tests/parity/object-layer-ranges/modifier-baseline.3mf");
    let input = write_resaved_input(&runner, root, "range-control", fixture);
    let project = ares_core::load_project(&input).unwrap();
    let [object] = project.objects() else {
        panic!("one object expected")
    };
    assert!(object.layer_config_ranges().is_empty());
    assert_eq!(object.instances().len(), 1);
    assert_eq!(project.plates().len(), 1);
    let native_export = assert_sliced_match(&runner, root, "range-control", &input);
    let native = comparator::read_members(&native_export);
    assert!(
        native.iter().all(|entry| entry.name != RANGES_MEMBER),
        "{RANGES_MEMBER} present in native export"
    );
    assert_eq!(native.len(), 13);
}
