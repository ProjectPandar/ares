use std::{fs, path::Path};

use super::{comparator, invoke};
use crate::OrcaRunner;

const SETTINGS: &str = "Metadata/model_settings.config";
const SMALL: &str = "Metadata/plate_1_small.png";
const REFERENCES: [&str; 4] = [
    r#"key="thumbnail_file" value="Metadata/plate_1.png""#,
    r#"key="thumbnail_no_light_file" value="Metadata/plate_no_light_1.png""#,
    r#"key="top_file" value="Metadata/top_1.png""#,
    r#"key="pick_file" value="Metadata/pick_1.png""#,
];
const PREVIEW_MEMBERS: [&str; 7] = [
    "[Content_Types].xml",
    "Metadata/plate_1.png",
    SMALL,
    "Metadata/plate_no_light_1.png",
    "Metadata/top_1.png",
    "Metadata/pick_1.png",
    "_rels/.rels",
];

#[test]
fn saved_small_preview_is_regenerated_on_sliced_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("resave/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("fixture.3mf"),
        include_bytes!(
            "../../../../../tests/parity/height-range-extruder-above-count/x1c-range-extruder-3-of-2.3mf"
        ),
    )
    .unwrap();
    let resave = ["--export-3mf", "saved.3mf", "fixture.3mf"];
    assert_eq!(invoke(runner.bin(), &source, &resave), Some(0), "{root:?}");
    let saved = source.join("saved.3mf");
    let members = comparator::read_members(&saved);
    assert!(members.iter().any(|entry| entry.name == SMALL));
    let settings = members.iter().find(|entry| entry.name == SETTINGS).unwrap();
    let settings = std::str::from_utf8(&settings.bytes).unwrap();
    for reference in REFERENCES {
        assert!(settings.contains(reference), "{reference}");
    }

    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&saved, cwd.join("saved.3mf")).unwrap();
        let argv = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        let mut members = comparator::read_members(&cwd.join("export.3mf"));
        members.retain(|entry| PREVIEW_MEMBERS.contains(&entry.name.as_str()));
        members
    };
    let native = export(runner.bin(), "native");
    assert_eq!(native.len(), PREVIEW_MEMBERS.len());
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}
