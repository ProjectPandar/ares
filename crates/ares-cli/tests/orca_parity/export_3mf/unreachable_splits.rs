use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_export_drops_split_listed_only_in_model_relationships() {
    let Some(runner) = runner() else {
        return;
    };
    let root = runner.work_dir().join("listed");
    let input = resaved_with_splits(
        &runner,
        &root,
        "tests/parity/adaptive-octree-spacing/control.3mf",
        &[("3D/Objects/epsilon-modifier.model", "3")],
        (true, false),
    );
    assert_same_export(&runner, &root, &input);
}

#[test]
fn unsliced_export_drops_split_members_listed_nowhere() {
    let Some(runner) = runner() else {
        return;
    };
    let root = runner.work_dir().join("nowhere");
    let input = resaved_with_splits(
        &runner,
        &root,
        "tests/parity/arrange-hull/duplicate-minimal.3mf",
        &[("3D/root.model", "2"), ("3D/Objects/dumbbell_1.model", "2")],
        (false, false),
    );
    assert_same_export(&runner, &root, &input);
}

#[test]
fn unsliced_export_drops_split_referenced_only_by_unbuilt_object() {
    let Some(runner) = runner() else {
        return;
    };
    let root = runner.work_dir().join("unbuilt");
    let input = resaved_with_splits(
        &runner,
        &root,
        "tests/parity/mixed-filament-runtime/alternating.3mf",
        &[("3D/Objects/cube1.stl_2.model", "3")],
        (true, true),
    );
    assert_same_export(&runner, &root, &input);
}

#[test]
fn unsliced_export_drops_further_unreachable_split_members() {
    let Some(runner) = runner() else {
        return;
    };
    let root = runner.work_dir().join("further");
    for (index, input) in [
        "tests/parity/brim-cross-entry/copy-far-wide.3mf",
        "tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf",
        "tests/parity/brim-plate-islands/single-wide.3mf",
    ]
    .iter()
    .enumerate()
    {
        let dir = root.join(index.to_string());
        let bytes = fs::read(repo_root().join(input)).unwrap();
        assert_same_export(&runner, &dir, &bytes);
    }
}

#[test]
fn unsliced_export_and_slice_flat_sheets_use_convex_hull_plate_box_and_log_failures() {
    let Some(runner) = runner() else {
        return;
    };
    let root = runner.work_dir().join("split-flat-two-sheets");
    let bytes =
        fs::read(repo_root().join("tests/parity/planar-cut/split-flat-two-sheets.3mf")).unwrap();
    assert_hull_export_and_slice(&runner, &root, &bytes, 2, true);
}

#[test]
fn unsliced_export_and_slice_duplicate_minimal_logs_single_convex_hull_failure() {
    let Some(runner) = runner() else {
        return;
    };
    let root = runner.work_dir().join("duplicate-minimal-hull");
    let bytes =
        fs::read(repo_root().join("tests/parity/arrange-hull/duplicate-minimal.3mf")).unwrap();
    assert_hull_export_and_slice(&runner, &root, &bytes, 1, false);
}

fn runner() -> Option<OrcaRunner> {
    OrcaRunner::from_env().unwrap()
}

fn assert_hull_export_and_slice(
    runner: &OrcaRunner,
    root: &Path,
    input: &[u8],
    expected_hull_lines: usize,
    ignore_nozzle_ub: bool,
) {
    let export_root = root.join("export");
    let (native_code, native_log) = run_cli_capture(
        (&export_root, "native"),
        runner.bin(),
        input,
        &["--export-3mf", "export.3mf", "--outputdir", "out"],
        ignore_nozzle_ub,
    );
    let (ares_code, ares_log) = run_cli_capture(
        (&export_root, "ares"),
        Path::new(env!("CARGO_BIN_EXE_ares")),
        input,
        &["--export-3mf", "export.3mf", "--outputdir", "out"],
        ignore_nozzle_ub,
    );
    assert_eq!(native_code, Some(0));
    assert_eq!(ares_code, native_code);
    assert_eq!(
        native_log
            .iter()
            .filter(|line| line.as_str() == "its_convex_hull: Unable to create convex hull")
            .count(),
        expected_hull_lines,
        "unexpected native hull failure count in {export_root:?}: {native_log:?}"
    );
    assert_eq!(ares_log, native_log, "export 00000.log in {export_root:?}");
    let native_archive = archive_members(&export_root.join("native/out/export.3mf"));
    let ares_archive = archive_members(&export_root.join("ares/out/export.3mf"));
    compare_archive_members(
        &native_archive,
        &ares_archive,
        &export_root.join("ares/out/export.3mf"),
    );

    let slice_root = root.join("slice");
    let (native_code, native_log) = run_cli_capture(
        (&slice_root, "native"),
        runner.bin(),
        input,
        &["--slice", "0", "--outputdir", "out"],
        ignore_nozzle_ub,
    );
    let (ares_code, ares_log) = run_cli_capture(
        (&slice_root, "ares"),
        Path::new(env!("CARGO_BIN_EXE_ares")),
        input,
        &["--slice", "0", "--outputdir", "out"],
        ignore_nozzle_ub,
    );
    assert_eq!(ares_code, native_code, "slice exit in {slice_root:?}");
    assert_eq!(ares_log, native_log, "slice 00000.log in {slice_root:?}");
}

fn run_cli_capture(
    (root, label): (&Path, &str),
    bin: &Path,
    input: &[u8],
    args: &[&str],
    ignore_nozzle_ub: bool,
) -> (Option<i32>, Vec<String>) {
    let cwd = root.join(label);
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args)
            .arg("input.3mf"),
    );
    let log = fs::read_to_string(cwd.join("00000.log")).unwrap_or_default();
    let lines = log
        .lines()
        .filter(|line| {
            !line.contains("error_code 65550")
                && !line.contains("error_code 65542")
                && !line.contains("glfwInit return error")
                && !line.contains("Failed to detect any supported platform")
                && !line.contains("Failed to create GLFW window")
                && !line.contains("OpenGL context unavailable")
                && !(ignore_nozzle_ub
                    && line
                        .starts_with("get_extruder_variant_string, unsupported NozzleVolumeType="))
        })
        .map(str::to_owned)
        .collect();
    (result.status.code(), lines)
}

fn assert_same_export(runner: &OrcaRunner, root: &Path, input: &[u8]) {
    let native = export(root, "native", runner.bin(), input);
    let ares = export(root, "ares", Path::new(env!("CARGO_BIN_EXE_ares")), input);
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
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

/// Re-export the tracked project once with live Native so its settings
/// are canonical in both lanes, then put the unreachable split members
/// back: listed in the model relationships, listed nowhere, or
/// referenced only by an object no build item instantiates.
fn resaved_with_splits(
    runner: &OrcaRunner,
    root: &Path,
    input: &str,
    splits: &[(&str, &str)],
    (list_in_rels, unbuilt_reference): (bool, bool),
) -> Vec<u8> {
    let source = fs::read(repo_root().join(input)).unwrap();
    let mut members = export(&root.join("resave"), "native", runner.bin(), &source);
    let split_bytes: Vec<(String, Vec<u8>, &str)> = splits
        .iter()
        .map(|(name, object_id)| ((*name).to_owned(), member_bytes(&source, name), *object_id))
        .collect();
    if list_in_rels {
        let rels = member_mut(&mut members, "3D/_rels/3dmodel.model.rels");
        let extra: String = split_bytes
            .iter()
            .enumerate()
            .map(|(index, (name, _, _))| {
                format!(
                    "<Relationship Target=\"/{name}\" Id=\"relx{index}\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>"
                )
            })
            .collect();
        replace_once(
            rels,
            "</Relationships>",
            &format!("{extra}</Relationships>"),
        );
    }
    if unbuilt_reference {
        let (name, _, object_id) = &split_bytes[0];
        let model = member_mut(&mut members, "3D/3dmodel.model");
        let text = String::from_utf8(model.clone()).unwrap();
        let mut object_id_new = 97;
        while text.contains(&format!("id=\"{object_id_new}\"")) {
            object_id_new += 1;
        }
        let extra = format!(
            "<object id=\"{object_id_new}\" type=\"model\"><components><component p:path=\"/{name}\" objectid=\"{object_id}\"/></components></object>"
        );
        replace_once(model, "</resources>", &format!("{extra}</resources>"));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in &members {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    for (name, bytes, _) in &split_bytes {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn member_bytes(archive: &[u8], name: &str) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut member = zip.by_name(name).unwrap();
    let mut bytes = Vec::new();
    member.read_to_end(&mut bytes).unwrap();
    bytes
}

fn member_mut<'a>(members: &'a mut [(String, Vec<u8>)], name: &str) -> &'a mut Vec<u8> {
    &mut members
        .iter_mut()
        .find(|(entry, _)| entry == name)
        .unwrap_or_else(|| panic!("member {name} missing"))
        .1
}

fn replace_once(bytes: &mut Vec<u8>, needle: &str, replacement: &str) {
    let text = String::from_utf8(bytes.clone()).unwrap();
    let position = text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} missing"));
    let replaced = format!(
        "{}{replacement}{}",
        &text[..position],
        &text[position + needle.len()..]
    );
    *bytes = replaced.into_bytes();
}
