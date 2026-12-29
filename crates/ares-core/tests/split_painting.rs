use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};

use ares_core::{ConfigOverrides, PaintTool, PlaterSession};

const TWO_PARTS: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/two-parts-painted.3mf");
const ONE_PART_SHELLS: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/one-part-shells-painted.3mf");
const FLOATING_TWO_PARTS: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/two-parts-floating-painted.3mf");
const META_PART: &[u8] = include_bytes!("../../../tests/parity/split-painting/meta-part.3mf");
const META_OBJECTS_NATIVE: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/meta-part-objects-native.3mf");
const META_PARTS_NATIVE: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/meta-part-parts-native.3mf");
const ASSEMBLY: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/assembly-two-shells.3mf");
const ASSEMBLY_NATIVE: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/assembly-two-shells-objects-native.3mf");
const ONE_PART_OBJECTS_NATIVE: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/one-part-shells-objects-native.3mf");
const ONE_PART_PARTS_NATIVE: &[u8] =
    include_bytes!("../../../tests/parity/split-painting/one-part-shells-parts-native.3mf");

type PaintMap = BTreeMap<usize, BTreeMap<String, String>>;

#[test]
fn multi_part_split_to_objects_keeps_all_four_paintings_on_each_object() {
    let mut session = PlaterSession::load(TWO_PARTS.to_vec()).unwrap();
    session.split_to_objects(0, false).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let maps = paint_maps(&saved);
    assert_eq!(maps.len(), 2, "two result objects");
    let expected = paint_maps(TWO_PARTS);
    assert_eq!(expected.len(), 2, "fixture objects");
    for (index, map) in maps.iter().enumerate() {
        assert_eq!(map, &expected[index], "result object {index}");
        for key in [
            "paint_supports",
            "paint_seam",
            "paint_color",
            "paint_fuzzy_skin",
        ] {
            assert!(
                map.values().any(|attrs| attrs.contains_key(key)),
                "result object {index} keeps {key}"
            );
        }
    }
}

#[test]
fn single_part_split_to_objects_default_drops_painting() {
    let mut session = PlaterSession::load(ONE_PART_SHELLS.to_vec()).unwrap();
    session.split_to_objects(0, false).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let maps = paint_maps(&saved);
    assert_eq!(maps.len(), 2);
    assert!(maps.iter().all(|map| map.is_empty()), "{maps:?}");
}

#[test]
fn single_part_split_to_objects_with_painting_remaps_each_shell() {
    let mut session = PlaterSession::load(ONE_PART_SHELLS.to_vec()).unwrap();
    session
        .split_to_objects_with_painting(0, false, true)
        .unwrap();
    assert_eq!(session.project().objects().len(), 2);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let maps = paint_maps(&saved);
    assert_eq!(maps, paint_maps(ONE_PART_OBJECTS_NATIVE));
}

#[test]
fn split_to_parts_follows_painting_preference() {
    let mut dropped = PlaterSession::load(ONE_PART_SHELLS.to_vec()).unwrap();
    dropped.split_to_parts(0, 0).unwrap();
    assert_eq!(dropped.project().objects()[0].volumes().len(), 2);
    let saved = dropped.save_project(&ConfigOverrides::default()).unwrap();
    assert!(paint_maps(&saved).iter().all(|map| map.is_empty()));

    let mut kept = PlaterSession::load(ONE_PART_SHELLS.to_vec()).unwrap();
    kept.split_to_parts_with_painting(0, 0, true).unwrap();
    assert_eq!(kept.project().objects()[0].volumes().len(), 2);
    let saved = kept.save_project(&ConfigOverrides::default()).unwrap();
    let maps = paint_maps(&saved);
    assert_eq!(maps, paint_maps(ONE_PART_PARTS_NATIVE));
}

#[test]
fn multi_part_split_uses_painting_at_split_time_after_cancelled_prompt() {
    let mut session = PlaterSession::load(FLOATING_TWO_PARTS.to_vec()).unwrap();
    assert!(
        session.would_split_leave_floating_parts(0).unwrap(),
        "fixture opens the Auto-Drop question"
    );
    // Cancel leaves the cached preview in place; painting changes the first part.
    let (object_id, volume_id, hit) = {
        let object = &session.project().objects()[0];
        let volume = &object.volumes()[0];
        let triangle = volume.mesh().triangles()[3];
        let points = triangle.map(|index| volume.mesh().vertices()[index as usize]);
        let hit = [
            ((points[0].x + points[1].x + points[2].x) / 3.0) as f32,
            ((points[0].y + points[1].y + points[2].y) / 3.0) as f32,
            ((points[0].z + points[1].z + points[2].z) / 3.0) as f32,
        ];
        (object.id(), volume.id(), hit)
    };
    session
        .paint_facets((object_id, volume_id), (3, hit), (PaintTool::Triangle, 1))
        .unwrap();
    let before = paint_maps(&session.save_project(&ConfigOverrides::default()).unwrap());
    assert_ne!(before, paint_maps(FLOATING_TWO_PARTS));
    session
        .split_to_objects_with_painting(0, false, false)
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_eq!(paint_maps(&saved), before);
}

#[test]
fn split_preserves_emboss_shape_and_cut_connector_like_native() {
    for (objects, expected) in [(true, META_OBJECTS_NATIVE), (false, META_PARTS_NATIVE)] {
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
            part_parametric(expected),
            "objects={objects} parametric tags"
        );
        assert_eq!(
            cut_records(&saved),
            cut_records(expected),
            "objects={objects} cut information"
        );
    }
}

#[test]
fn split_objects_rewrites_assemble_items_like_native() {
    let mut session = PlaterSession::load(ASSEMBLY.to_vec()).unwrap();
    session
        .split_to_objects_with_painting(0, false, true)
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_assemblies_match(&assemble_groups(&saved), &assemble_groups(ASSEMBLY_NATIVE));
}

type AssembleGroup = Vec<(String, Vec<f64>, Vec<f64>)>;

fn assemble_groups(archive: &[u8]) -> Vec<AssembleGroup> {
    let mut groups: Vec<AssembleGroup> = Vec::new();
    let mut last_object: Option<String> = None;
    for xml in archive_members(archive, "model_settings.config") {
        let mut rest = xml.as_str();
        while let Some(start) = rest.find("<assemble_item ") {
            let tail = &rest[start + "<assemble_item ".len()..];
            let Some(close) = tail.find("/>") else {
                break;
            };
            let attrs = parse_attrs(&tail[..close]);
            let object = attrs["object_id"].clone();
            if last_object.as_deref() != Some(object.as_str()) {
                groups.push(Vec::new());
                last_object = Some(object);
            }
            groups.last_mut().unwrap().push((
                attrs["instance_id"].clone(),
                attrs["transform"]
                    .split_whitespace()
                    .map(|value| value.parse().unwrap())
                    .collect(),
                attrs["offset"]
                    .split_whitespace()
                    .map(|value| value.parse().unwrap())
                    .collect(),
            ));
            rest = &tail[close + 2..];
        }
    }
    groups
}

fn assert_assemblies_match(actual: &[AssembleGroup], expected: &[AssembleGroup]) {
    assert_eq!(actual.len(), expected.len(), "assemble object groups");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(actual.len(), expected.len(), "group {index} items");
        for (item, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(actual.0, expected.0, "group {index} item {item} instance");
            assert_eq!(actual.1.len(), expected.1.len());
            for (axis, (actual, expected)) in actual.1.iter().zip(&expected.1).enumerate() {
                assert!(
                    (actual - expected).abs() <= 1e-9,
                    "group {index} item {item} transform[{axis}]: {actual} != {expected}"
                );
            }
            for (axis, (actual, expected)) in actual.2.iter().zip(&expected.2).enumerate() {
                assert!(
                    (actual - expected).abs() <= 1e-9,
                    "group {index} item {item} offset[{axis}]: {actual} != {expected}"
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
