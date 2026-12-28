use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use ares_core::{ConfigOverrides, PlaterSession};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::saved_multi_object::check;
use super::super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, golden, runner::repo_root};

#[path = "scene_cut_information_edge_cases.rs"]
mod scene_cut_information_edge_cases;

const CUT: &str = "Metadata/cut_information.xml";
const NEGATIVE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const ALIGNED: &str = "tests/parity/planar-cut/align-z-two-objects.3mf";

const DAMAGED_CUT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
 <object id="1">
  <cut_id id="35" check_sum="3" connectors_cnt="4"/>
  <connectors>
   <connector volume_id="1" type="7" r_tolerance="0.123456789" h_tolerance="0.33333334"/>
   <connector volume_id="2" type="0" r_tolerance="-0.5" h_tolerance="1e-7"/>
   <connector volume_id="7" type="2" r_tolerance="0.125" h_tolerance="0.25"/>
  </connectors>
 </object>
</objects>"#;

const MULTI_CUT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
 <object id="1">
  <cut_id id="35" check_sum="2" connectors_cnt="1"/>
  <connectors>
   <connector volume_id="0" type="2" r_tolerance="0.25" h_tolerance="0.5"/>
  </connectors>
 </object>
 <object id="2">
  <cut_id id="36" check_sum="5" connectors_cnt="0"/>
 </object>
</objects>"#;

#[test]
fn saved_cli_damaged_cut_family_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fixture(NEGATIVE, DAMAGED_CUT);
    check(&runner, &runner.work_dir().join("cut-damaged-cli"), &input);
}

#[test]
fn saved_cli_multiple_cut_families_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fixture(ALIGNED, MULTI_CUT);
    check(&runner, &runner.work_dir().join("cut-multi-cli"), &input);
}

#[test]
fn scene_save_damaged_cut_family_matches_native_and_reslices() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("cut-damaged-scene");
    fs::create_dir_all(&root).unwrap();
    let input = fixture(NEGATIVE, DAMAGED_CUT);
    fs::write(root.join("input.3mf"), &input).unwrap();
    let saved = PlaterSession::load(input.clone())
        .unwrap()
        .save_project(&ConfigOverrides::default())
        .unwrap_or_else(|error| panic!("save_project in {root:?}: {error}"));
    fs::write(root.join("saved.3mf"), &saved).unwrap();

    let native_input = native_export(&runner, &root, "input.3mf", "native-input");
    write_archive(&root.join("native-input.3mf"), &native_input);
    let saved_members = archive_members(&root.join("saved.3mf"));
    assert_eq!(
        saved_members
            .iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        native_input
            .iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        member(&saved_members, CUT),
        member(&native_input, CUT),
        "cut information bytes in {root:?}"
    );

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
    let native_resaved = native_export(&runner, &root, "resaved.3mf", "native-resaved");
    write_archive(&root.join("native-saved.3mf"), &native_saved);
    let native_saved_reexport =
        native_export(&runner, &root, "native-saved.3mf", "native-saved-reexport");
    compare_archive_members(
        &native_saved_reexport,
        &native_resaved,
        &root.join("resaved.3mf"),
    );
    assert_eq!(
        member(&archive_members(&root.join("resaved.3mf")), CUT),
        member(&saved_members, CUT)
    );
    compare_cli_slices(&runner, &root);
}

fn fixture(source: &str, cut: &str) -> Vec<u8> {
    let bytes = fs::read(repo_root().join(source)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).unwrap();
        writer
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&body).unwrap();
    }
    writer
        .start_file(CUT, SimpleFileOptions::default())
        .unwrap();
    writer.write_all(cut.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

fn member<'a>(members: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    members
        .iter()
        .find_map(|(member, bytes)| (member == name).then_some(bytes.as_slice()))
        .unwrap_or_else(|| panic!("missing {name}"))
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
