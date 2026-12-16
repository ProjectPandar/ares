use std::{fs, path::Path};

use super::{comparator, invoke};
use crate::OrcaRunner;

// A selected-plate sliced export of a saved two-plate project writes the
// stored object members of the exported objects.
fn assert_stored_member_exported(fixture: &[u8], member: &str) {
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
    let project = ares_core::load_project(fs::read(&saved).unwrap()).unwrap();
    assert_eq!(project.plates().len(), 2);

    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&saved, cwd.join("saved.3mf")).unwrap();
        let argv = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        comparator::read_members(&cwd.join("export.3mf"))
    };
    let native = export(runner.bin(), "native");
    assert!(native.iter().any(|entry| entry.name == member));
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}

#[test]
fn selected_plate_export_writes_stored_layer_heights() {
    assert_stored_member_exported(
        include_bytes!("../../../../../tests/parity/object-layer-profiles/selected-plate.3mf"),
        "Metadata/layer_heights_profile.txt",
    );
}

// The identical clone on the exported plate reuses the ranged object's
// layers (Print.cpp:3155-3174,3372), so both print at the ranged heights.
#[test]
fn selected_plate_export_writes_stored_layer_config_ranges() {
    assert_stored_member_exported(
        include_bytes!("../../../../../tests/parity/object-layer-profiles/layer-ranges.3mf"),
        "Metadata/layer_config_ranges.xml",
    );
}
