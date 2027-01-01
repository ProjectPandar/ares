//! Auto-Drop and plate notification rules for text emboss volume edits.

use ares_core::plater::{Clipboard, TextVolumeSettings};
use ares_core::{PlaterSession, ProjectVolumeType, Transform3d};

use crate::runner::repo_root;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const FONT_PATH: &str = "HarmonyOS_Sans_SC_Regular.ttf";

fn font_bytes() -> Vec<u8> {
    std::fs::read(
        repo_root()
            .join("OrcaSlicer/resources/fonts")
            .join(FONT_PATH),
    )
    .unwrap()
}

fn settings(text: &str, height: f32) -> TextVolumeSettings {
    TextVolumeSettings::file_font(text, FONT_PATH, height)
}

fn session() -> PlaterSession {
    let mut session = PlaterSession::load(std::fs::read(repo_root().join(PRISM)).unwrap()).unwrap();
    session
        .register_text_font(FONT_PATH, &font_bytes())
        .unwrap();
    session
}

fn min_z(session: &PlaterSession, object: usize) -> f64 {
    let item = &session.project().objects()[object];
    let instance = item.instances()[0].transform();
    item.volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .flat_map(|volume| {
            let matrix = instance.then(volume.transform());
            volume
                .mesh()
                .vertices()
                .iter()
                .map(move |point| matrix.transform_point(*point).z)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn emboss_text_part_keeps_auto_drop_off_height_and_paste_grounds_copy() {
    let mut session = session();
    session.set_auto_drop(&[0], false).unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, 5.0]).unwrap();
    let before = min_z(&session, 0);
    assert!((before - 5.0).abs() < 1e-6, "lifted object at {before}");

    session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &settings("Auto drop", 6.0),
            None,
        )
        .unwrap();
    let after_add = min_z(&session, 0);
    assert!(
        (after_add - before).abs() < 1e-6,
        "text part moved the auto-drop-off object from {before} to {after_add}"
    );

    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    let source = min_z(&session, 0);
    assert!(
        (source - before).abs() < 1e-6,
        "paste moved the source object from {before} to {source}"
    );
    let pasted = session.project().objects().len() - 1;
    assert!(
        session.project().objects()[pasted]
            .instances()
            .iter()
            .all(|instance| instance.auto_drop()),
        "the pasted object should reset Auto-Drop to on"
    );
    let after_paste = min_z(&session, pasted);
    assert!(
        after_paste.abs() < 1e-6,
        "paste left the on-bed copy at {after_paste}"
    );
}

#[test]
fn emboss_text_delete_volume_updates_every_instance_plate() {
    let mut session = session();
    let text = session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &settings("WWWWWW", 10.0),
            Some(Transform3d::IDENTITY),
        )
        .unwrap();
    session.increase_instances(0, 1).unwrap();
    let current = session.instance_transform(0, 1).unwrap().to_column_major();
    session
        .translate_instance(0, 1, [-10.0 - current[12], 136.0 - current[13], 0.0])
        .unwrap();
    assert!(
        session
            .plates()
            .iter()
            .any(|plate| plate.instances.contains(&(0, 1))),
        "second instance is not on a plate before the delete"
    );
    session.delete_volume(0, text).unwrap();
    assert!(
        !session
            .plates()
            .iter()
            .any(|plate| plate.instances.contains(&(0, 1))),
        "second instance stayed on a plate after the text volume was deleted"
    );
}

#[test]
fn emboss_text_delete_negative_volume_on_source_offset_object_slices_like_native() {
    use super::assert_oracle_like_native;
    use ares_core::ConfigOverrides;
    let mut session = PlaterSession::load(
        std::fs::read(repo_root().join("tests/parity/print-object-centering/single.3mf")).unwrap(),
    )
    .unwrap();
    session
        .register_text_font(FONT_PATH, &font_bytes())
        .unwrap();
    let negative = session
        .add_text_volume(
            0,
            ProjectVolumeType::NegativeVolume,
            &settings("Hi", 6.0),
            None,
        )
        .unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.close_text_volume(0, negative, "").unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 1);
    let matrix = session.project().objects()[0].instances()[0]
        .transform()
        .to_column_major();
    assert!(
        (matrix[12] - 127.0).abs() < 1e-6 && (matrix[13] - 107.0).abs() < 1e-6,
        "{matrix:?}"
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(
        "emboss-text-neg-delete-source-offset",
        &mut session,
        saved,
        1,
    );
}
