//! Split painting preservation and remapping against the 2.5.5 model probe
//! (`tools/chain-probe/split-painting.nix`: Model.cpp:2233-2360,2978-3040).

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::PathBuf,
    process::Command,
};

use ares_core::{ConfigOverrides, PlaterSession};
use serde_json::Value;

type PaintMap = BTreeMap<usize, BTreeMap<String, String>>;

const TWO_PARTS: &[u8] =
    include_bytes!("../../../../tests/parity/split-painting/two-parts-painted.3mf");
const ONE_PART: &[u8] =
    include_bytes!("../../../../tests/parity/split-painting/one-part-shells-painted.3mf");
const META_PART: &[u8] = include_bytes!("../../../../tests/parity/split-painting/meta-part.3mf");

#[test]
fn split_painting_matches_native_model_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_SPLIT_PAINTING_BIN").map(PathBuf::from) else {
        eprintln!(
            "SKIPPED: ARES_ORCA_SPLIT_PAINTING_BIN is unset; split painting probe not executed"
        );
        return;
    };
    let resources = std::env::var_os("ARES_ORCA_RESOURCES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::runner::repo_root().join("OrcaSlicer/resources"));
    for (fixture, bytes, modes) in [
        ("two-parts", TWO_PARTS, &["objects"][..]),
        ("one-part-shells", ONE_PART, &["objects", "parts"][..]),
    ] {
        for &mode in modes {
            for keep in [false, true] {
                let root = tempfile::Builder::new()
                    .prefix("split-painting-probe-")
                    .tempdir_in(crate::artifacts::root_from_env().unwrap())
                    .unwrap()
                    .keep();
                let input = root.join("input.3mf");
                fs::write(&input, bytes).unwrap();
                let data = root.join("data");
                fs::create_dir_all(&data).unwrap();
                let out = root.join("native.3mf");
                let manifest = root.join("manifest.json");
                let output = Command::new(&probe)
                    .args([mode, if keep { "1" } else { "0" }])
                    .arg(&input)
                    .arg(&resources)
                    .arg(&data)
                    .arg(&out)
                    .arg(&manifest)
                    .env("LC_ALL", "C")
                    .output()
                    .unwrap();
                assert!(
                    output.status.success(),
                    "{fixture} {mode} keep={keep}: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let native: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
                assert_eq!(native["ok"], true);

                let mut session = PlaterSession::load(bytes.to_vec()).unwrap();
                if mode == "objects" {
                    session
                        .split_to_objects_with_painting(0, false, keep)
                        .unwrap();
                } else {
                    session.split_to_parts_with_painting(0, 0, keep).unwrap();
                }
                let saved = session.save_project(&ConfigOverrides::default()).unwrap();
                let actual = paint_maps(&saved);
                let expected = probe_paint_maps(&native["reopened"]);
                assert_eq!(
                    actual, expected,
                    "{fixture} {mode} keep={keep}: painting triangle by triangle"
                );
                let native_before = probe_paint_maps(&native["after_split"]);
                assert_eq!(
                    expected, native_before,
                    "{fixture} {mode} keep={keep}: native reopened painting"
                );
            }
        }
    }
}

#[test]
fn split_metadata_matches_native_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_SPLIT_PAINTING_BIN").map(PathBuf::from) else {
        eprintln!(
            "SKIPPED: ARES_ORCA_SPLIT_PAINTING_BIN is unset; split metadata probe not executed"
        );
        return;
    };
    let resources = std::env::var_os("ARES_ORCA_RESOURCES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::runner::repo_root().join("OrcaSlicer/resources"));
    for (mode, objects) in [("objects", true), ("parts", false)] {
        let root = tempfile::Builder::new()
            .prefix("split-meta-probe-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("input.3mf");
        fs::write(&input, META_PART).unwrap();
        let data = root.join("data");
        fs::create_dir_all(&data).unwrap();
        let out = root.join("native.3mf");
        let manifest = root.join("manifest.json");
        let output = Command::new(&probe)
            .args([mode, "1"])
            .arg(&input)
            .arg(&resources)
            .arg(&data)
            .arg(&out)
            .arg(&manifest)
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "meta {mode}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let native_saved = fs::read(&out).unwrap();
        let mut session = PlaterSession::load(META_PART.to_vec()).unwrap();
        if objects {
            session
                .split_to_objects_with_painting(0, false, true)
                .unwrap();
        } else {
            session.split_to_parts_with_painting(0, 0, true).unwrap();
        }
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        assert_eq!(
            part_parametric(&saved),
            part_parametric(&native_saved),
            "meta {mode}: parametric part tags"
        );
        assert_eq!(
            cut_records(&saved),
            cut_records(&native_saved),
            "meta {mode}: cut information"
        );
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

fn part_parametric(archive: &[u8]) -> Vec<Vec<(String, BTreeMap<String, String>)>> {
    let mut parts = Vec::new();
    for xml in archive_members(archive, "model_settings.config") {
        for object in xml.split("<object ").skip(1) {
            let Some(end) = object.find("</object>") else {
                continue;
            };
            for part in object[..end].split("<part ").skip(1) {
                let Some(part_end) = part.find("</part>") else {
                    continue;
                };
                let body = &part[..part_end];
                let mut tags = Vec::new();
                for name in ["slic3rpe:shape", "slic3rpe:text"] {
                    let needle = format!("<{name} ");
                    let mut rest = body;
                    while let Some(start) = rest.find(&needle) {
                        let tail = &rest[start + needle.len()..];
                        let Some(close) = tail.find("/>") else {
                            break;
                        };
                        tags.push((name.to_owned(), parse_attrs(&tail[..close])));
                        rest = &tail[close + 2..];
                    }
                }
                parts.push(tags);
            }
        }
    }
    parts
}

fn cut_records(archive: &[u8]) -> Vec<(String, BTreeMap<String, String>)> {
    let mut records = Vec::new();
    for xml in archive_members(archive, "cut_information.xml") {
        for name in ["cut_id", "connector"] {
            let needle = format!("<{name} ");
            let mut rest = xml.as_str();
            while let Some(start) = rest.find(&needle) {
                let tail = &rest[start + needle.len()..];
                let Some(close) = tail.find("/>") else {
                    break;
                };
                records.push((name.to_owned(), parse_attrs(&tail[..close])));
                rest = &tail[close + 2..];
            }
        }
    }
    records
}

fn probe_paint_maps(model: &Value) -> Vec<PaintMap> {
    let mut maps = Vec::new();
    for object in model["objects"].as_array().unwrap() {
        for volume in object["volumes"].as_array().unwrap() {
            let mut map = PaintMap::new();
            for (key, field) in [
                ("supports", "paint_supports"),
                ("seam", "paint_seam"),
                ("color", "paint_color"),
                ("fuzzy", "paint_fuzzy_skin"),
            ] {
                for (triangle, code) in volume["paint"][key].as_object().unwrap() {
                    map.entry(triangle.parse().unwrap())
                        .or_default()
                        .insert(field.to_owned(), code.as_str().unwrap().to_owned());
                }
            }
            maps.push(map);
        }
    }
    maps
}

fn paint_maps(archive: &[u8]) -> Vec<PaintMap> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut maps = Vec::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).unwrap();
        if !member.name().ends_with(".model") {
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let Ok(xml) = String::from_utf8(bytes) else {
            continue;
        };
        let mut rest = xml.as_str();
        while let Some(start) = rest.find("<object ") {
            let tail = &rest[start..];
            let end = tail.find("</object>").unwrap();
            let object = &tail[..end];
            let Some(triangles) = object.find("<triangles>") else {
                rest = &tail[end + "</object>".len()..];
                continue;
            };
            let body_end = object[triangles..].find("</triangles>").unwrap() + triangles;
            let mut map = PaintMap::new();
            for (triangle, part) in object[triangles..body_end]
                .split("<triangle ")
                .skip(1)
                .enumerate()
            {
                let tag = &part[..part.find('>').unwrap()];
                let attrs: BTreeMap<String, String> = tag
                    .split_whitespace()
                    .filter_map(|item| {
                        let (key, value) = item.split_once("=\"")?;
                        key.starts_with("paint_").then(|| {
                            (
                                key.to_owned(),
                                value.trim_end_matches(['"', '/']).to_owned(),
                            )
                        })
                    })
                    .collect();
                if !attrs.is_empty() {
                    map.insert(triangle, attrs);
                }
            }
            maps.push(map);
            rest = &tail[end + "</object>".len()..];
        }
    }
    maps
}
