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

fn runner() -> Option<OrcaRunner> {
    OrcaRunner::from_env().unwrap()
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
    let result = std::process::Command::new(bin)
        .current_dir(&cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--export-3mf", "export.3mf", "input.3mf"])
        .output()
        .unwrap();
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
