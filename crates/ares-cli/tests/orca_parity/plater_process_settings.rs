//! Copy/Paste Process Settings clipboard (`GUI_ObjectList.cpp:1398-1470`,
//! `GUI_Factories.cpp:2529-2544`).

use std::io::Read;

use ares_core::plater::{ProcessSettingsTarget, TextVolumeSettings};
use ares_core::{ConfigOverrides, PlaterSession};
use zip::ZipArchive;

use crate::runner::repo_root;

const TWO: &str = "tests/parity/prepare-object-support/two-overhangs.3mf";
const PARTS: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";

fn load(path: &str) -> PlaterSession {
    PlaterSession::load(std::fs::read(repo_root().join(path)).unwrap()).unwrap()
}

fn layer_xml(session: &PlaterSession) -> String {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let Ok(mut entry) = archive.by_name("Metadata/layer_config_ranges.xml") else {
        return String::new();
    };
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn copy_paste_process_settings_object_matches_original_key_rules() {
    let mut session = load(TWO);
    let objects = session.project().objects();
    assert!(objects.len() >= 2);
    let first = objects[0].id();
    let second = objects[1].id();
    // find project indices by id
    let first_index = session
        .project()
        .objects()
        .iter()
        .position(|object| object.id() == first)
        .unwrap();
    let second_index = session
        .project()
        .objects()
        .iter()
        .position(|object| object.id() == second)
        .unwrap();
    let second_before = session.project().object_options(second_index).clone();
    let second_extruder = session.project().objects()[second_index]
        .region_overrides()
        .extruder;
    session
        .set_object_option(first_index, "wall_loops", Some("4"))
        .unwrap();
    session
        .set_object_option(first_index, "sparse_infill_density", Some("40%"))
        .unwrap();
    session
        .set_object_option(first_index, "enable_support", Some("1"))
        .unwrap();
    let target = ProcessSettingsTarget::Object {
        object: first_index,
    };
    assert!(session.copy_process_settings(target).unwrap());
    let paste_target = ProcessSettingsTarget::Object {
        object: second_index,
    };
    assert!(session.can_paste_process_settings(&[paste_target]));
    assert!(session.paste_process_settings(&[paste_target]).unwrap());
    let options = session.project().object_options(second_index);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("4"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("40%")
    );
    assert_eq!(options.get("enable_support").map(String::as_str), Some("1"));
    assert_eq!(
        session.project().objects()[second_index]
            .region_overrides()
            .extruder,
        second_extruder
    );
    let _ = second_before;
}

#[test]
fn copy_paste_process_settings_part_filters_object_keys_and_keeps_extruder() {
    let mut session = load(PARTS);
    let object = session.project().objects()[0].id();
    let index = session
        .project()
        .objects()
        .iter()
        .position(|candidate| candidate.id() == object)
        .unwrap();
    let parts: Vec<usize> = session.project().objects()[index]
        .volumes()
        .iter()
        .enumerate()
        .filter(|(_, volume)| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
        .map(|(volume, _)| volume)
        .collect();
    assert!(parts.len() >= 2);
    let (source, destination) = (parts[0], parts[1]);
    session
        .set_object_option(index, "enable_support", Some("1"))
        .unwrap();
    session
        .set_object_option(index, "wall_loops", Some("4"))
        .unwrap();
    session
        .set_volume_option(index, source, "wall_loops", Some("5"))
        .unwrap();
    session
        .set_volume_option(index, source, "sparse_infill_density", Some("40%"))
        .unwrap();
    let target = ProcessSettingsTarget::Volume {
        object: index,
        volume: source,
    };
    assert!(session.copy_process_settings(target).unwrap());
    let paste_target = ProcessSettingsTarget::Volume {
        object: index,
        volume: destination,
    };
    assert!(session.can_paste_process_settings(&[paste_target]));
    assert!(session.paste_process_settings(&[paste_target]).unwrap());
    let options = session.project().volume_options(index, destination);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("5"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("40%")
    );
    assert!(!options.contains_key("enable_support"));
}

#[test]
fn copy_paste_process_settings_type_gate_and_layer_range() {
    let mut session = load(PARTS);
    let index = 0usize;
    let object = session.project().objects()[0].id();
    let volume = session.project().objects()[0]
        .volumes()
        .iter()
        .position(|volume| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
        .unwrap();
    session
        .set_object_option(index, "wall_loops", Some("4"))
        .unwrap();
    let object_target = ProcessSettingsTarget::Object { object: index };
    assert!(session.copy_process_settings(object_target).unwrap());
    let volume_target = ProcessSettingsTarget::Volume {
        object: index,
        volume,
    };
    assert!(!session.can_paste_process_settings(&[volume_target]));
    assert!(!session.paste_process_settings(&[volume_target]).unwrap());
    assert!(
        session
            .project()
            .volume_options(index, volume)
            .get("wall_loops")
            .is_none()
    );

    session
        .set_layer_range_option(index, (0.0, 1.0), "wall_loops", Some("3"))
        .unwrap_or_else(|_| {
            session
                .add_layer_range_after_current(index, (0.0, 1.0))
                .unwrap();
            session
                .set_layer_range_option(index, (0.0, 1.0), "wall_loops", Some("3"))
                .unwrap();
        });
    let ranges = session.project().objects()[index].layer_config_ranges();
    assert!(!ranges.is_empty());
    let range = (ranges[0].min_z(), ranges[0].max_z());
    let layer_target = ProcessSettingsTarget::Layer {
        object: index,
        range,
    };
    assert!(session.copy_process_settings(layer_target).unwrap());
    assert!(session.can_paste_process_settings(&[layer_target]));
    assert!(session.paste_process_settings(&[layer_target]).unwrap());
    let xml = layer_xml(&session);
    assert!(xml.contains("opt_key=\"wall_loops\">3<"), "{xml}");
    let _ = object;
    let _ = TextVolumeSettings::new;
}
