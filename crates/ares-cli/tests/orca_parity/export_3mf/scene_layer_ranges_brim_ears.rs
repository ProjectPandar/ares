use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use ares_core::{ConfigOverrides, PlaterSession};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::saved_multi_object::check;
use super::super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, golden, runner::repo_root};

const PAINTED: &str = "tests/parity/validation/brim_support_and_painted_ears/painted.3mf";
const RANGES: &str = "Metadata/layer_config_ranges.xml";
const BRIM: &str = "Metadata/brim_ear_points.txt";
const RANGES_XML: &[u8] = b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects><object id=\"1\"><range min_z=\"0.3\" max_z=\"0.6\"><option opt_key=\"layer_height\">0.2</option><option opt_key=\"outer_wall_speed\">35</option></range></object></objects>";

#[test]
fn saved_cli_combined_layer_ranges_and_brim_ear_points_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = combined_fixture();
    let root = runner.work_dir().join("combined-layer-ranges-brim-cli");
    check(&runner, &root, &input);
}

#[test]
fn scene_save_layer_ranges_and_brim_ear_points_matches_native_and_reslices() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("combined-layer-ranges-brim-scene");
    fs::create_dir_all(&root).unwrap();
    let input = combined_fixture();
    let loaded = ares_core::load_project(&input).unwrap();
    let [object] = loaded.objects() else {
        panic!("one object expected")
    };
    assert_eq!(object.layer_config_ranges().len(), 1);
    fs::write(root.join("input.3mf"), &input).unwrap();
    let saved = PlaterSession::load(input.clone())
        .unwrap()
        .save_project(&ConfigOverrides::default())
        .unwrap_or_else(|error| panic!("save_project in {root:?}: {error}"));
    fs::write(root.join("saved.3mf"), &saved).unwrap();
    let saved_members = archive_members(&root.join("saved.3mf"));

    let native_input = native_export(&runner, &root, "input.3mf", "native-input");
    write_archive(&root.join("native-input.3mf"), &native_input);
    assert_eq!(
        saved_members
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        native_input
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        "saved member order"
    );
    for name in [RANGES, BRIM] {
        let expected = native_input
            .iter()
            .find(|(member, _)| member == name)
            .unwrap_or_else(|| panic!("{name} missing in native export"));
        let actual = saved_members
            .iter()
            .find(|(member, _)| member == name)
            .unwrap_or_else(|| panic!("{name} missing in saved project"));
        assert_eq!(actual.1, expected.1, "{name}");
    }

    let native_saved = native_export(&runner, &root, "saved.3mf", "native-saved");
    let native_input_reexport =
        native_export(&runner, &root, "native-input.3mf", "native-input-reexport");
    compare_archive_members(
        &native_input_reexport,
        &native_saved,
        &root.join("saved.3mf"),
    );

    let reopened = PlaterSession::load(saved.clone()).unwrap();
    let resaved = reopened.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(root.join("resaved.3mf"), &resaved).unwrap();
    let resaved_members = archive_members(&root.join("resaved.3mf"));
    assert_eq!(
        resaved_members
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        native_input
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        "resaved member order"
    );
    for name in [RANGES, BRIM] {
        let expected = saved_members
            .iter()
            .find(|(member, _)| member == name)
            .unwrap();
        let actual = resaved_members
            .iter()
            .find(|(member, _)| member == name)
            .unwrap();
        assert_eq!(actual.1, expected.1, "resaved {name}");
    }
    let native_resaved = native_export(&runner, &root, "resaved.3mf", "native-resaved");
    write_archive(&root.join("native-saved.3mf"), &native_saved);
    let native_saved_reexport =
        native_export(&runner, &root, "native-saved.3mf", "native-saved-reexport");
    compare_archive_members(
        &native_saved_reexport,
        &native_resaved,
        &root.join("resaved.3mf"),
    );
    compare_cli_slices(&runner, &root);
}

fn combined_fixture() -> Vec<u8> {
    let bytes = fs::read(repo_root().join(PAINTED)).unwrap();
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive
        .start_file(RANGES, SimpleFileOptions::default())
        .unwrap();
    archive.write_all(RANGES_XML).unwrap();
    archive.finish().unwrap().into_inner()
}

fn write_archive(path: &Path, members: &[(String, Vec<u8>)]) {
    let mut writer = ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in members {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
}

fn native_export(
    runner: &OrcaRunner,
    root: &Path,
    input: &str,
    label: &str,
) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::copy(root.join(input), cwd.join("input.3mf")).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(runner.bin())
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "Native export failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}

fn compare_cli_slices(runner: &OrcaRunner, root: &Path) {
    let native_dir = root.join("native-slice");
    fs::create_dir_all(&native_dir).unwrap();
    let native = crate::runner::native_command::output(
        std::process::Command::new(runner.bin())
            .current_dir(root)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--slice", "0", "--outputdir"])
            .arg(&native_dir)
            .arg(root.join("saved.3mf")),
    );
    assert!(
        native.status.success(),
        "Native slice failed in {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares_dir = root.join("ares-slice");
    fs::create_dir_all(&ares_dir).unwrap();
    let ares = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args(["--slice", "0", "--outputdir"])
        .arg(&ares_dir)
        .arg(root.join("saved.3mf"))
        .output()
        .unwrap();
    assert!(
        ares.status.success(),
        "Ares slice failed in {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_gcode = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_dir.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("saved slice differs in {root:?}: {error}"));
}
