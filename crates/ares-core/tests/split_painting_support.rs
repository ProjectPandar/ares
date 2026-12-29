//! Shared saved-3MF parsing helpers for the split painting tests.
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};

pub(crate) type PaintMap = BTreeMap<usize, BTreeMap<String, String>>;

pub(crate) type AssembleGroup = Vec<(String, Vec<f64>, Vec<f64>)>;

fn parse_numbers(value: &str) -> Vec<f64> {
    value
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect()
}

pub(crate) fn parse_assemble_items(xml: &str) -> Vec<(String, String, Vec<f64>, Vec<f64>)> {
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

pub(crate) fn assemble_groups(archive: &[u8]) -> Vec<AssembleGroup> {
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

pub(crate) fn assert_assemblies_match(
    actual: &[AssembleGroup],
    expected: &[AssembleGroup],
    label: &str,
) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{label} assemble object groups"
    );
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(actual.len(), expected.len(), "{label} group {index} items");
        for (item, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(
                actual.0, expected.0,
                "{label} group {index} item {item} instance"
            );
            assert_eq!(actual.1.len(), expected.1.len());
            for (axis, (actual, expected)) in actual.1.iter().zip(&expected.1).enumerate() {
                assert!(
                    (actual - expected).abs() <= 1e-9,
                    "{label} group {index} item {item} transform[{axis}]: {actual} != {expected}"
                );
            }
            for (axis, (actual, expected)) in actual.2.iter().zip(&expected.2).enumerate() {
                assert!(
                    (actual - expected).abs() <= 1e-9,
                    "{label} group {index} item {item} offset[{axis}]: {actual} != {expected}"
                );
            }
        }
    }
}

pub(crate) fn archive_members(archive: &[u8], suffix: &str) -> Vec<String> {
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

pub(crate) fn parse_attrs(text: &str) -> BTreeMap<String, String> {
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

pub(crate) fn tags_named(body: &str, name: &str) -> Vec<BTreeMap<String, String>> {
    let needle = format!("<{name} ");
    let mut tags = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find(&needle) {
        let tail = &rest[start + needle.len()..];
        let Some(close) = tail.find("/>") else {
            break;
        };
        tags.push(parse_attrs(&tail[..close]));
        rest = &tail[close + 2..];
    }
    tags
}

fn object_part_tags(object: &str) -> Vec<Vec<(String, BTreeMap<String, String>)>> {
    let mut parts = Vec::new();
    for part in object.split("<part ").skip(1) {
        let Some(part_end) = part.find("</part>") else {
            continue;
        };
        let body = &part[..part_end];
        let mut tags = Vec::new();
        for name in ["slic3rpe:shape", "slic3rpe:text"] {
            tags.extend(
                tags_named(body, name)
                    .into_iter()
                    .map(|attrs| (name.to_owned(), attrs)),
            );
        }
        parts.push(tags);
    }
    parts
}

pub(crate) fn part_parametric(archive: &[u8]) -> Vec<Vec<(String, BTreeMap<String, String>)>> {
    let mut parts = Vec::new();
    for xml in archive_members(archive, "model_settings.config") {
        for object in xml.split("<object ").skip(1) {
            let Some(end) = object.find("</object>") else {
                continue;
            };
            parts.extend(object_part_tags(&object[..end]));
        }
    }
    parts
}

pub(crate) fn cut_records(archive: &[u8]) -> Vec<(String, BTreeMap<String, String>)> {
    let mut records = Vec::new();
    for xml in archive_members(archive, "cut_information.xml") {
        for name in ["cut_id", "connector"] {
            records.extend(
                tags_named(&xml, name)
                    .into_iter()
                    .map(|attrs| (name.to_owned(), attrs)),
            );
        }
    }
    records
}

pub(crate) fn paint_attrs(tag: &str) -> BTreeMap<String, String> {
    tag.split_whitespace()
        .filter_map(|item| {
            let (key, value) = item.split_once("=\"")?;
            if !key.starts_with("paint_") {
                return None;
            }
            Some((
                key.to_owned(),
                value.trim_end_matches(['"', '/']).to_owned(),
            ))
        })
        .collect()
}

fn paint_map_for(triangles: &str) -> PaintMap {
    let mut map = PaintMap::new();
    for (triangle, part) in triangles.split("<triangle ").skip(1).enumerate() {
        let tag = &part[..part.find('>').unwrap()];
        let attrs = paint_attrs(tag);
        if !attrs.is_empty() {
            map.insert(triangle, attrs);
        }
    }
    map
}

pub(crate) fn paint_maps(archive: &[u8]) -> Vec<PaintMap> {
    let mut maps = Vec::new();
    for xml in archive_members(archive, ".model") {
        let mut rest = xml.as_str();
        while let Some(start) = rest.find("<object ") {
            let tail = &rest[start..];
            let end = tail.find("</object>").unwrap();
            let object = &tail[..end];
            rest = &tail[end + "</object>".len()..];
            let Some(triangles) = object.find("<triangles>") else {
                continue;
            };
            let body_end = object[triangles..].find("</triangles>").unwrap() + triangles;
            maps.push(paint_map_for(&object[triangles..body_end]));
        }
    }
    maps
}
