#![cfg(target_os = "linux")]
//! Deleting a text part on plate 1 keeps plate 2's shared-mesh import state
//! (`ModelObject::delete_volume`, `Model.cpp:1470-1495`).

use ares_core::plater::TextVolumeSettings;
use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType, Transform3d};

use super::assert_oracle_like_native;
use crate::gcode_regression_cases::auto_lift_plate_local_shifts::build_two_plate_overhang_3mf;
use crate::runner::repo_root;

const FONT_PATH: &str = "HarmonyOS_Sans_SC_Regular.ttf";

#[test]
fn emboss_text_delete_on_plate_one_keeps_shared_mesh_plate_two_like_native() {
    let mut session = PlaterSession::load(build_two_plate_overhang_3mf()).unwrap();
    let font = std::fs::read(
        repo_root()
            .join("OrcaSlicer/resources/fonts")
            .join(FONT_PATH),
    )
    .unwrap();
    session.register_text_font(FONT_PATH, &font).unwrap();
    let text = session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &TextVolumeSettings::file_font("Plate one text", FONT_PATH, 6.0),
            Some(Transform3d::IDENTITY),
        )
        .unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.close_text_volume(0, text, "").unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(
        "emboss-text-delete-shared-mesh-plate-two",
        &session,
        saved,
        2,
    );
}
