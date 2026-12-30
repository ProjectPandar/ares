//! Volume type ordering and changed_object grounding after a text edit.

use ares_core::plater::TextVolumeSettings;
use ares_core::{PlaterSession, ProjectVolumeType, Transform3d};

use super::load;
use crate::runner::repo_root;

const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";
const FONT_PATH: &str = "HarmonyOS_Sans_SC_Regular.ttf";

fn font_bytes() -> Vec<u8> {
    std::fs::read(
        repo_root()
            .join("OrcaSlicer/resources/fonts")
            .join(FONT_PATH),
    )
    .unwrap()
}

fn settings(text: &str) -> TextVolumeSettings {
    TextVolumeSettings::file_font(text, FONT_PATH, 6.0)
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
fn emboss_text_volume_sort_returns_sorted_index_and_update_grounds_object() {
    let mut session = {
        let mut session = load(MULTIVOLUME);
        session
            .register_text_font(FONT_PATH, &font_bytes())
            .unwrap();
        session
    };
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    let modifier = session
        .add_text_volume(
            0,
            ProjectVolumeType::ParameterModifier,
            &settings("TM"),
            Some(Transform3d::IDENTITY),
        )
        .unwrap();
    assert_eq!(modifier, 2);
    let part = session
        .add_text_volume(
            0,
            ProjectVolumeType::ModelPart,
            &settings("TP"),
            Some(Transform3d::IDENTITY),
        )
        .unwrap();
    assert_eq!(part, 1);
    let negative = session
        .add_text_volume(
            0,
            ProjectVolumeType::NegativeVolume,
            &settings("TN"),
            Some(Transform3d::IDENTITY),
        )
        .unwrap();
    assert_eq!(negative, 3);
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.volume_type())
            .collect::<Vec<_>>(),
        vec![
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::NegativeVolume,
            ProjectVolumeType::NegativeVolume,
            ProjectVolumeType::ParameterModifier,
        ]
    );
    assert_eq!(volumes[1].name(), "TP");
    assert_eq!(volumes[3].name(), "TN");
    assert_eq!(volumes[4].name(), "TM");

    let mut session = {
        let mut session = load(MULTIVOLUME);
        session
            .register_text_font(FONT_PATH, &font_bytes())
            .unwrap();
        session
    };
    let object = session.add_text_object(&settings("Ground"), None).unwrap();
    assert!(min_z(&session, object).abs() < 1e-6);
    session
        .update_text_volume(object, 0, &settings("Ground and longer"))
        .unwrap();
    assert!(
        min_z(&session, object).abs() < 1e-6,
        "text edit left object at {}",
        min_z(&session, object)
    );
    let mut deeper = settings("Ground and longer");
    deeper.depth = 5.0;
    session.update_text_volume(object, 0, &deeper).unwrap();
    assert!(
        min_z(&session, object).abs() < 1e-6,
        "depth edit left object at {}",
        min_z(&session, object)
    );
}
