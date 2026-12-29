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
    assert_eq!(maps.len(), 2);
    assert!(!maps[0].is_empty(), "first shell keeps paint");
    assert!(!maps[1].is_empty(), "second shell keeps paint");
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
    assert_eq!(maps.len(), 2, "two split parts");
    assert!(!maps[0].is_empty(), "first split part keeps remapped paint");
    assert!(
        !maps[1].is_empty(),
        "second split part keeps remapped paint"
    );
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
