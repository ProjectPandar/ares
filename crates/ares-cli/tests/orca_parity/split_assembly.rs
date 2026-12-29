//! Split assembly item updates against the 2.5.5 model probe.

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::PathBuf,
    process::Command,
};

use ares_core::{ConfigOverrides, PlaterSession};

const ASSEMBLY: &[u8] =
    include_bytes!("../../../../tests/parity/split-painting/assembly-two-shells.3mf");

#[test]
fn split_assembly_matches_native_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_SPLIT_PAINTING_BIN").map(PathBuf::from) else {
        eprintln!(
            "SKIPPED: ARES_ORCA_SPLIT_PAINTING_BIN is unset; split assembly probe not executed"
        );
        return;
    };
    let resources = std::env::var_os("ARES_ORCA_RESOURCES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::runner::repo_root().join("OrcaSlicer/resources"));
    for (mode, objects) in [("objects", true), ("parts", false)] {
        check_assembly_case(&probe, &resources, mode, objects);
    }
}

fn check_assembly_case(
    probe: &std::path::Path,
    resources: &std::path::Path,
    mode: &str,
    objects: bool,
) {
    let root = tempfile::Builder::new()
        .prefix("split-assembly-probe-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, ASSEMBLY).unwrap();
    let data = root.join("data");
    fs::create_dir_all(&data).unwrap();
    let out = root.join("native.3mf");
    let manifest = root.join("manifest.json");
    let output = Command::new(probe)
        .args([mode, "1"])
        .arg(&input)
        .arg(resources)
        .arg(&data)
        .arg(&out)
        .arg(&manifest)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "assembly {mode}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let native_saved = fs::read(&out).unwrap();
    let mut session = PlaterSession::load(ASSEMBLY.to_vec()).unwrap();
    if objects {
        session
            .split_to_objects_with_painting(0, false, true)
            .unwrap();
    } else {
        session.split_to_parts_with_painting(0, 0, true).unwrap();
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_assemblies_match(
        &assemble_groups(&saved),
        &assemble_groups(&native_saved),
        mode,
    );
}

type AssembleGroup = Vec<(String, Vec<f64>, Vec<f64>)>;

fn parse_numbers(value: &str) -> Vec<f64> {
    value
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect()
}

fn parse_assemble_items(xml: &str) -> Vec<(String, String, Vec<f64>, Vec<f64>)> {
    let mut items = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<assemble_item ") {
        let tail = &rest[start + "<assemble_item ".len()..];
        let Some(close) = tail.find("/>") else {
            break;
        };
        let attrs = parse_attrs(&tail[..close]);
        items.push((
            attrs["object_id"].clone(),
            attrs["instance_id"].clone(),
            parse_numbers(&attrs["transform"]),
            parse_numbers(&attrs["offset"]),
        ));
        rest = &tail[close + 2..];
    }
    items
}

fn assemble_groups(archive: &[u8]) -> Vec<AssembleGroup> {
    let mut groups: Vec<AssembleGroup> = Vec::new();
    let mut last_object: Option<String> = None;
    for xml in archive_members(archive, "model_settings.config") {
        for (object, instance, transform, offset) in parse_assemble_items(&xml) {
            if last_object.as_deref() != Some(object.as_str()) {
                groups.push(Vec::new());
                last_object = Some(object);
            }
            groups
                .last_mut()
                .unwrap()
                .push((instance, transform, offset));
        }
    }
    groups
}

fn assert_assemblies_match(actual: &[AssembleGroup], expected: &[AssembleGroup], mode: &str) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "assembly {mode} object groups"
    );
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(
            actual.len(),
            expected.len(),
            "assembly {mode} group {index} items"
        );
        for (item, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(
                actual.0, expected.0,
                "assembly {mode} group {index} item {item} instance"
            );
            for (axis, (actual, expected)) in actual.1.iter().zip(&expected.1).enumerate() {
                assert!(
                    (actual - expected).abs() <= 1e-9,
                    "assembly {mode} group {index} item {item} transform[{axis}]: {actual} != {expected}"
                );
            }
            for (axis, (actual, expected)) in actual.2.iter().zip(&expected.2).enumerate() {
                assert!(
                    (actual - expected).abs() <= 1e-9,
                    "assembly {mode} group {index} item {item} offset[{axis}]: {actual} != {expected}"
                );
            }
        }
    }
}

fn archive_members(archive: &[u8], suffix: &str) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut out = Vec::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).unwrap();
        if !member.name().ends_with(suffix) {
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if let Ok(text) = String::from_utf8(bytes) {
            out.push(text);
        }
    }
    out
}

fn parse_attrs(text: &str) -> BTreeMap<String, String> {
    let mut attrs = BTreeMap::new();
    let mut rest = text;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        if !after.starts_with('"') {
            break;
        }
        let tail = &after[1..];
        let Some(end) = tail.find('"') else {
            break;
        };
        attrs.insert(key.to_owned(), tail[..end].to_owned());
        rest = &tail[end + 1..];
    }
    attrs
}
