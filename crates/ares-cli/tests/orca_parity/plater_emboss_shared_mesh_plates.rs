#![cfg(target_os = "linux")]
//! Deleting a text part on plate 1 keeps plate 2's shared-mesh import state
//! (`ModelObject::delete_volume`, `Model.cpp:1470-1495`).

use ares_core::plater::TextVolumeSettings;
use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType, Transform3d};

use super::super::plater_archive::rewrite_archive;
use super::assert_oracle_like_native;
use crate::gcode_regression_cases::auto_lift_plate_local_shifts::build_two_plate_overhang_3mf;
use crate::runner::repo_root;

const FONT_PATH: &str = "HarmonyOS_Sans_SC_Regular.ttf";

fn font() -> Vec<u8> {
    std::fs::read(
        repo_root()
            .join("OrcaSlicer/resources/fonts")
            .join(FONT_PATH),
    )
    .unwrap()
}

/// The two-plate shared-mesh fixture with a text part and a 3.5 mm offset on plate 1's box.
fn two_plate_text_project() -> Vec<u8> {
    let mut setup = PlaterSession::load(build_two_plate_overhang_3mf()).unwrap();
    setup.register_text_font(FONT_PATH, &font()).unwrap();
    setup
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &TextVolumeSettings::file_font("Plate one text", FONT_PATH, 6.0),
            Some(Transform3d::IDENTITY),
        )
        .unwrap();
    let saved = setup.save_project(&ConfigOverrides::default()).unwrap();
    rewrite_archive(&saved, |name, text| {
        (name == "Metadata/model_settings.config").then(|| {
            let object_start = text
                .find(r#"<metadata key="name" value="plate1_box"/>"#)
                .unwrap();
            let matrix_key = r#"<metadata key="matrix" value=""#;
            let start = text[object_start..].find(matrix_key).unwrap() + object_start;
            let value_start = start + matrix_key.len();
            let value_end = value_start + text[value_start..].find('"').unwrap();
            format!(
                "{}1 0 0 3.5 0 1 0 0 0 0 1 0 0 0 0 1{}",
                &text[..value_start],
                &text[value_end..]
            )
        })
    })
}

#[test]
fn emboss_text_delete_on_plate_one_keeps_shared_mesh_plate_two_like_native() {
    let mut session = PlaterSession::load(two_plate_text_project()).unwrap();
    let volumes = session.project().objects()[0].volumes().len();
    assert_eq!(volumes, 2);
    let text = (0..volumes)
        .find(|&volume| session.text_volume_settings(0, volume).unwrap().is_some())
        .unwrap();
    let box_part = (0..volumes).find(|&volume| volume != text).unwrap();
    let before_instance = session.project().objects()[0].instances()[0].transform();
    let part_transform = session.project().objects()[0].volumes()[box_part].transform();
    assert_ne!(part_transform, Transform3d::IDENTITY);
    session.close_text_volume(0, text, "").unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    assert_eq!(
        session.project().objects()[0].volumes()[0].transform(),
        Transform3d::IDENTITY
    );
    let after_instance = session.project().objects()[0].instances()[0].transform();
    let expected = before_instance.then(part_transform).to_column_major();
    let actual = after_instance.to_column_major();
    for (actual, expected) in actual.iter().zip(expected) {
        assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(
        "emboss-text-delete-shared-mesh-plate-two",
        &reloaded,
        saved,
        2,
    );
}
