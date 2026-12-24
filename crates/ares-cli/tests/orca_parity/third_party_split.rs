#![cfg(target_os = "linux")]
//! Non-BBL, non-published multi-instance 3MF split in the archive loader
//! (`bbs_3mf.cpp:2140-2185`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use crate::{
    artifacts, case_support::cli_run as run, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const E3: &[u8] = include_bytes!("../../../../tests/parity/orca_cli_ender3.3mf");

fn fixture(prefix: &str) -> Option<(OrcaRunner, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

fn two_instance_3mf(published: bool) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(E3)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "3D/3dmodel.model" {
            let mut text = String::from_utf8(bytes).unwrap();
            for tag in ["OrcaSlicer", "Application", "BambuStudio:3mfVersion"] {
                text = text.replace(
                    &format!(" <metadata name=\"{tag}\">"),
                    &format!(" <metadata name=\"{tag}\" remove=\"1\">"),
                );
            }
            text = text.replace(
                " <metadata name=\"OrcaSlicer\" remove=\"1\">",
                " <metadata name=\"OrcaSlicer\" remove=\"1\">",
            );
            // Drop the original metadata values entirely so the file is non-BBL.
            let mut cleaned = String::new();
            for line in text.lines() {
                if line.contains("remove=\"1\"") {
                    continue;
                }
                cleaned.push_str(line);
                cleaned.push('\n');
            }
            let item_line = cleaned
                .lines()
                .find(|line| line.trim_start().starts_with("<item "))
                .unwrap()
                .trim()
                .to_owned();
            let second = item_line.replace(" 110 110 5\"", " 130 110 5\"");
            assert_ne!(second, item_line, "E3 build item transform");
            let mut model = cleaned.replace(&item_line, &format!("{item_line}\n    {second}"));
            if published {
                model = model.replace(
                    "<resources>",
                    "<metadata name=\"orca_published\">1</metadata><resources>",
                );
            }
            bytes = model.into_bytes();
        }
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn zip_members(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut members = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if !matches!(
            entry.name(),
            "Metadata/plate_1.gcode" | "Metadata/plate_1.gcode.md5"
        ) {
            members.push((entry.name().to_owned(), bytes));
        }
    }
    members.sort_by(|a, b| a.0.cmp(&b.0));
    members
}

fn compare_split(label: &str, published: bool) {
    let Some((runner, root)) = fixture(&format!("third-party-split-{label}-")) else {
        return;
    };
    let input = root.join("model.3mf");
    fs::write(&input, two_instance_3mf(published)).unwrap();
    let argv: Vec<OsString> = [
        "--slice",
        "0",
        "--export-3mf",
        "x.3mf",
        "--arrange",
        "0",
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{label} Native: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label} exit: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{label} stdout: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label} stderr: {root:?}");
    let native_report = fs::read(root.join("native/cwd/result.json")).unwrap_or_default();
    let ares_report = fs::read(root.join("ares/cwd/result.json")).unwrap_or_default();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{label} result: {root:?}"
    );
    let native_members = zip_members(&root.join("native/cwd/x.3mf"));
    let ares_members = zip_members(&root.join("ares/cwd/x.3mf"));
    if published {
        let model = |members: &[(String, Vec<u8>)]| {
            let xml = String::from_utf8(
                members
                    .iter()
                    .find(|(name, _)| name == "3D/3dmodel.model")
                    .unwrap()
                    .1
                    .clone(),
            )
            .unwrap();
            (
                xml.matches("<item ").count(),
                xml.matches("<object ").count(),
                members
                    .iter()
                    .any(|(name, _)| name == "3D/Objects/model_2.model"),
            )
        };
        assert_eq!(
            model(&ares_members),
            model(&native_members),
            "{label}: {root:?}"
        );
    } else {
        let member = |members: &[(String, Vec<u8>)], name: &str| {
            members
                .iter()
                .find(|(entry, _)| entry == name)
                .map(|(_, bytes)| bytes.clone())
        };
        assert_eq!(
            member(&ares_members, "3D/3dmodel.model"),
            member(&native_members, "3D/3dmodel.model"),
            "{label} model XML: {root:?}"
        );
        assert_eq!(
            member(&ares_members, "3D/Objects/model_2.model"),
            member(&native_members, "3D/Objects/model_2.model"),
            "{label} split mesh: {root:?}"
        );
        let object_order = |members: &[(String, Vec<u8>)]| {
            let xml = String::from_utf8(member(members, "Metadata/model_settings.config").unwrap())
                .unwrap();
            let mut objects: Vec<String> = xml
                .split("  <object ")
                .skip(1)
                .map(|block| block.split("  </object>").next().unwrap().to_owned())
                .collect();
            objects.sort();
            let mut instances: Vec<String> = xml
                .split("    <model_instance>")
                .skip(1)
                .map(|block| {
                    block
                        .split("    </model_instance>")
                        .next()
                        .unwrap()
                        .to_owned()
                })
                .collect();
            instances.sort();
            (objects, instances)
        };
        assert_eq!(
            object_order(&ares_members),
            object_order(&native_members),
            "{label} model settings: {root:?}"
        );
        let slice_objects = |members: &[(String, Vec<u8>)]| {
            let xml =
                String::from_utf8(member(members, "Metadata/slice_info.config").unwrap()).unwrap();
            let mut objects: Vec<String> = xml
                .lines()
                .filter(|line| line.trim_start().starts_with("<object identify_id="))
                .map(|line| line.trim().to_owned())
                .collect();
            objects.sort();
            objects
        };
        assert_eq!(
            slice_objects(&ares_members),
            slice_objects(&native_members),
            "{label} slice objects: {root:?}"
        );
    }
}

#[test]
fn third_party_split_non_published_instances_match_native() {
    compare_split("plain", false);
}

#[test]
fn third_party_split_published_instances_match_native() {
    compare_split("published", true);
}
