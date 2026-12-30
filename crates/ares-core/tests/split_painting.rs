use ares_core::{ConfigOverrides, PaintChannel, PaintTool, PlaterSession};

#[path = "split_painting_support.rs"]
mod support;
use support::{assemble_groups, assert_assemblies_match, cut_records, paint_maps, part_parametric};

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
        .paint_facets(
            (object_id, volume_id),
            PaintChannel::Color,
            (3, hit),
            (PaintTool::Triangle, 1),
        )
        .unwrap();
    session
        .release_paint(object_id, PaintChannel::Color)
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
    assert_assemblies_match(
        &assemble_groups(&saved),
        &assemble_groups(ASSEMBLY_NATIVE),
        "split objects",
    );
}
