//! Copy/Paste Process Settings clipboard (`GUI_ObjectList.cpp:1398-1470`,
//! `GUI_Factories.cpp:2529-2544`).

use ares_core::plater::ProcessSettingsTarget;
use ares_core::{
    ConfigOverrides, Placement, PlaterSession, ProcessSettingsClipboard, ProfileSliceRequest,
};

use crate::runner::repo_root;

const TWO: &str = "tests/parity/prepare-object-support/two-overhangs.3mf";
const PARTS: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";

fn load(path: &str) -> PlaterSession {
    PlaterSession::load(std::fs::read(repo_root().join(path)).unwrap()).unwrap()
}

fn project_request<'a>(overrides: &'a ConfigOverrides) -> ProfileSliceRequest<'a> {
    ProfileSliceRequest {
        filename: "project.3mf",
        catalog_json: r#"{"vendors":[],"imports":[]}"#,
        selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
        plate: None,
        overrides,
        placement: Placement::None,
    }
}

fn paste(
    session: &mut PlaterSession,
    targets: &[ProcessSettingsTarget],
    clipboard: &ProcessSettingsClipboard,
) -> bool {
    let overrides = ConfigOverrides::default();
    session
        .paste_process_settings(targets, clipboard, project_request(&overrides))
        .unwrap()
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
    session
        .set_object_option(first_index, "wall_loops", Some("4"))
        .unwrap();
    session
        .set_object_option(first_index, "sparse_infill_density", Some("40%"))
        .unwrap();
    session
        .set_object_option(first_index, "enable_support", Some("1"))
        .unwrap();
    session
        .set_filament(
            &[ares_core::FilamentTarget {
                object: second,
                volume: None,
            }],
            (2, 2),
        )
        .unwrap();
    let target = ProcessSettingsTarget::Object {
        object: first_index,
    };
    let clipboard = session.copy_process_settings(target).unwrap();
    let paste_target = ProcessSettingsTarget::Object {
        object: second_index,
    };
    let snapshot = session.snapshot();
    assert!(paste(&mut session, &[paste_target], &clipboard));
    session.load_snapshot(&snapshot);
    assert!(
        !session
            .project()
            .object_options(second_index)
            .contains_key("wall_loops")
    );
    assert!(paste(&mut session, &[paste_target], &clipboard));
    assert_eq!(
        session.project().objects()[second_index].filament(),
        Some(2)
    );
    let options = session.project().object_options(second_index);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("4"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("40%")
    );
    assert_eq!(options.get("enable_support").map(String::as_str), Some("1"));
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
    let clipboard = session.copy_process_settings(target).unwrap();
    let paste_target = ProcessSettingsTarget::Volume {
        object: index,
        volume: destination,
    };
    assert!(paste(&mut session, &[paste_target], &clipboard));
    let options = session.project().volume_options(index, destination);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("5"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("40%")
    );
    assert!(!options.contains_key("enable_support"));
}

#[test]
fn copy_paste_process_settings_type_gate() {
    let mut session = load(PARTS);
    let index = 0usize;
    let volume = session.project().objects()[0]
        .volumes()
        .iter()
        .position(|volume| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
        .unwrap();
    session
        .set_object_option(index, "wall_loops", Some("4"))
        .unwrap();
    let object_target = ProcessSettingsTarget::Object { object: index };
    let clipboard = session.copy_process_settings(object_target).unwrap();
    let volume_target = ProcessSettingsTarget::Volume {
        object: index,
        volume,
    };
    assert!(!paste(&mut session, &[volume_target], &clipboard));
    assert!(
        !session
            .project()
            .volume_options(index, volume)
            .contains_key("wall_loops")
    );
}

#[test]
fn copy_paste_process_settings_part_drops_keys_equal_to_the_object_value() {
    let mut session = load(PARTS);
    let index = 0usize;
    let parts: Vec<usize> = session.project().objects()[index]
        .volumes()
        .iter()
        .enumerate()
        .filter(|(_, volume)| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
        .map(|(volume, _)| volume)
        .collect();
    let (source, destination) = (parts[0], parts[1]);
    session
        .set_object_option(index, "wall_loops", Some("4"))
        .unwrap();
    session
        .set_volume_option(index, source, "sparse_infill_density", Some("40%"))
        .unwrap();
    let target = ProcessSettingsTarget::Volume {
        object: index,
        volume: source,
    };
    let clipboard = session.copy_process_settings(target).unwrap();
    let paste_target = ProcessSettingsTarget::Volume {
        object: index,
        volume: destination,
    };
    assert!(paste(&mut session, &[paste_target], &clipboard));
    let options = session.project().volume_options(index, destination);
    assert!(!options.contains_key("wall_loops"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("40%")
    );
}

#[test]
fn copy_paste_process_settings_clipboard_is_per_application_and_pastes_to_two_objects() {
    let mut source = load(PARTS);
    let index = 0usize;
    source
        .set_object_option(index, "wall_loops", Some("4"))
        .unwrap();
    let clipboard = source
        .copy_process_settings(ProcessSettingsTarget::Object { object: index })
        .unwrap();
    let mut target = load(TWO);
    let targets = [
        ProcessSettingsTarget::Object { object: 0 },
        ProcessSettingsTarget::Object { object: 1 },
    ];
    assert!(paste(&mut target, &targets, &clipboard));
    for index in 0..2 {
        assert_eq!(
            target
                .project()
                .object_options(index)
                .get("wall_loops")
                .map(String::as_str),
            Some("4")
        );
    }
}

#[test]
fn copy_paste_process_settings_part_uses_the_chosen_process_preset_value() {
    let mut session = load(TWO);
    session
        .set_volume_option(0, 0, "sparse_infill_density", Some("40%"))
        .unwrap();
    let clipboard = session
        .copy_process_settings(ProcessSettingsTarget::Volume {
            object: 0,
            volume: 0,
        })
        .unwrap();
    session
        .set_object_option(1, "wall_loops", Some("4"))
        .unwrap();
    let overrides = ConfigOverrides::from_cli_json(br#"{"wall_loops":"7"}"#).unwrap();
    let target = [ProcessSettingsTarget::Volume {
        object: 1,
        volume: 0,
    }];
    assert!(
        session
            .paste_process_settings(&target, &clipboard, project_request(&overrides))
            .unwrap()
    );
    let options = session.project().volume_options(1, 0);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("7"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("40%")
    );
}

#[test]
fn copy_paste_process_settings_later_parts_use_the_unfiltered_clipboard_keys() {
    let mut session = load(PARTS);
    let index = 0usize;
    let parts: Vec<usize> = session.project().objects()[index]
        .volumes()
        .iter()
        .enumerate()
        .filter(|(_, volume)| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
        .map(|(volume, _)| volume)
        .collect();
    let (source, first, second) = (parts[0], parts[0], parts[1]);
    session
        .set_object_option(index, "wall_loops", Some("4"))
        .unwrap();
    session
        .set_volume_option(index, source, "sparse_infill_density", Some("40%"))
        .unwrap();
    let clipboard = session
        .copy_process_settings(ProcessSettingsTarget::Volume {
            object: index,
            volume: source,
        })
        .unwrap();
    let targets = [
        ProcessSettingsTarget::Volume {
            object: index,
            volume: first,
        },
        ProcessSettingsTarget::Volume {
            object: index,
            volume: second,
        },
    ];
    assert!(paste(&mut session, &targets, &clipboard));
    assert!(
        !session
            .project()
            .volume_options(index, first)
            .contains_key("wall_loops")
    );
    assert_eq!(
        session
            .project()
            .volume_options(index, second)
            .get("wall_loops")
            .map(String::as_str),
        Some("4")
    );
}
