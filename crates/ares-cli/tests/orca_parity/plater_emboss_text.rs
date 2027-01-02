//! Text emboss volumes in the plater session (slice B): object/part/negative/modifier,
//! edit, empty close deletion, save/load, undo and native slice parity.

use ares_core::plater::{TextVolumeSettings, is_text_empty};
use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType, Transform3d};

use super::{assert_oracle_like_native, load};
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

fn settings(text: &str) -> TextVolumeSettings {
    let mut settings = TextVolumeSettings::file_font(text, FONT_PATH, 6.0);
    settings.style.name = "HarmonyOS Sans SC".into();
    settings.style.prop.align = (
        ares_core::plater::HorizontalAlign::Center,
        ares_core::plater::VerticalAlign::Center,
    );
    settings
}

fn session_with_font() -> PlaterSession {
    let mut session = load(PRISM);
    session
        .register_text_font(FONT_PATH, &font_bytes())
        .unwrap();
    session
}

fn vertices(session: &PlaterSession, object: usize, volume: usize) -> Vec<[f64; 3]> {
    session.project().objects()[object].volumes()[volume]
        .mesh()
        .vertices()
        .iter()
        .map(|point| [point.x, point.y, point.z])
        .collect()
}

fn world_vertices(session: &PlaterSession, object: usize, volume: usize) -> Vec<[f64; 3]> {
    let item = &session.project().objects()[object];
    let matrix = item.instances()[0]
        .transform()
        .then(item.volumes()[volume].transform());
    item.volumes()[volume]
        .mesh()
        .vertices()
        .iter()
        .map(|point| {
            let p = matrix.transform_point(*point);
            [p.x, p.y, p.z]
        })
        .collect()
}

fn sorted_vertices(mut points: Vec<[f64; 3]>) -> Vec<[f64; 3]> {
    points.sort_by(|a, b| {
        a[0].total_cmp(&b[0])
            .then(a[1].total_cmp(&b[1]))
            .then(a[2].total_cmp(&b[2]))
    });
    points
}

fn assert_world_close(actual: &[[f64; 3]], expected: &[[f64; 3]]) {
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected) {
        for axis in 0..3 {
            assert!((a[axis] - e[axis]).abs() < 1e-4, "{a:?} != {e:?}");
        }
    }
}

fn matrix_diff(a: Transform3d, b: Transform3d) -> f64 {
    a.to_column_major()
        .into_iter()
        .zip(b.to_column_major())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

fn triangles(session: &PlaterSession, object: usize, volume: usize) -> Vec<[u32; 3]> {
    session.project().objects()[object].volumes()[volume]
        .mesh()
        .triangles()
        .to_vec()
}

#[test]
fn emboss_text_object_save_load_slice_and_undo_like_native() {
    let mut session = session_with_font();
    session
        .translate_instance(0, 0, [-60.0, -60.0, 0.0])
        .unwrap();
    let before = session.snapshot();
    let object = session.add_text_object(&settings("Ab"), None).unwrap();
    assert_eq!(object, 1);
    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    let added = &objects[object];
    assert_eq!(added.name(), "Ab");
    assert_eq!(added.volumes().len(), 1);
    let volume = &added.volumes()[0];
    assert_eq!(volume.name(), "Ab");
    assert_eq!(volume.volume_type(), ProjectVolumeType::ModelPart);
    assert!(volume.is_text());
    let shape = volume.emboss_shape().unwrap();
    assert_eq!(shape.depth, 1.0);
    assert!(!shape.use_surface);
    assert!(shape.fix_3mf_tr.is_none());
    let text = volume.text_configuration().unwrap();
    assert_eq!(text.text, "Ab");
    assert_eq!(text.style.path, FONT_PATH);
    assert_eq!(text.style.prop.size_in_mm, 6.0);
    assert!(!triangles(&session, object, 0).is_empty());
    assert!(session.plates()[0].instances.contains(&(object, 0)));

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reloaded = PlaterSession::load(saved.clone()).unwrap();
    let loaded_volume = &reloaded.project().objects()[object].volumes()[0];
    assert_eq!(
        loaded_volume.mesh().triangles().len(),
        session.project().objects()[object].volumes()[0]
            .mesh()
            .triangles()
            .len()
    );
    assert_world_close(
        &sorted_vertices(world_vertices(&reloaded, object, 0)),
        &sorted_vertices(world_vertices(&session, object, 0)),
    );
    assert_eq!(
        reloaded.text_volume_settings(object, 0).unwrap(),
        Some(settings("Ab"))
    );
    assert_eq!(loaded_volume.name(), "Ab");
    assert_eq!(loaded_volume.volume_type(), ProjectVolumeType::ModelPart);
    assert_oracle_like_native("emboss-text-object", &mut session, saved, 1);

    session.load_snapshot(&before);
    assert_eq!(session.project().objects().len(), 1);
}

#[test]
fn emboss_text_volume_kinds_edit_empty_close_and_undo() {
    for volume_type in [
        ProjectVolumeType::ModelPart,
        ProjectVolumeType::NegativeVolume,
        ProjectVolumeType::ParameterModifier,
    ] {
        let mut session = session_with_font();
        let transform = Transform3d::IDENTITY;
        let before = session.snapshot();
        let volume = session
            .add_text_volume(0, volume_type, &settings("Ab"), Some(transform))
            .unwrap();
        assert_eq!(volume, 1);
        let item = &session.project().objects()[0];
        assert_eq!(item.volumes().len(), 2);
        let added = &item.volumes()[volume];
        assert_eq!(added.volume_type(), volume_type);
        assert!(added.is_text());
        assert_eq!(added.transform(), transform);
        assert!(!triangles(&session, 0, volume).is_empty());

        let world_before = sorted_vertices(world_vertices(&session, 0, volume));
        let triangles_before = triangles(&session, 0, volume);
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        assert_oracle_like_native(
            &format!("emboss-text-volume-{volume_type:?}"),
            &mut session,
            saved.clone(),
            1,
        );
        let reloaded = PlaterSession::load(saved.clone()).unwrap();
        let loaded = &reloaded.project().objects()[0].volumes()[volume];
        assert_eq!(loaded.volume_type(), volume_type);
        assert_eq!(
            triangles(&reloaded, 0, volume).len(),
            triangles_before.len()
        );
        assert_world_close(
            &sorted_vertices(world_vertices(&reloaded, 0, volume)),
            &world_before,
        );
        assert_eq!(
            reloaded.text_volume_settings(0, volume).unwrap(),
            Some(settings("Ab"))
        );
        assert_eq!(loaded.emboss_shape().unwrap().depth, 1.0);
        // A loaded volume has a baked 3mf transform correction; editing applies its inverse.
        let loaded_fix = loaded.emboss_shape().unwrap().fix_3mf_tr;
        let mut edited = PlaterSession::load(saved.clone()).unwrap();
        edited.register_text_font(FONT_PATH, &font_bytes()).unwrap();
        let old_transform = edited.project().objects()[0].volumes()[volume].transform();
        let before_edit = edited.project().objects()[0].volumes()[volume]
            .mesh()
            .triangles()
            .to_vec();
        assert!(
            edited
                .update_text_volume(0, volume, &settings("C"))
                .unwrap()
        );
        let after = &edited.project().objects()[0].volumes()[volume];
        assert_eq!(after.name(), "C");
        assert_ne!(after.mesh().triangles(), before_edit.as_slice());
        assert!(after.emboss_shape().unwrap().fix_3mf_tr.is_none());
        if let Some(fix) = loaded_fix {
            assert!(matrix_diff(after.transform(), old_transform) > 1e-6);
            assert!(matrix_diff(after.transform().then(fix), old_transform) < 1e-5);
        }
        let resaved = edited.save_project(&ConfigOverrides::default()).unwrap();
        let reloaded_edit = PlaterSession::load(resaved).unwrap();
        assert_eq!(
            reloaded_edit.text_volume_settings(0, volume).unwrap(),
            Some(settings("C"))
        );

        session.load_snapshot(&before);
        assert_eq!(session.project().objects()[0].volumes().len(), 1);

        let volume = session
            .add_text_volume(0, volume_type, &settings("Ab"), Some(transform))
            .unwrap();
        let before_close = session.snapshot();
        let mesh_before = vertices(&session, 0, volume);
        assert!(
            !session
                .update_text_volume(0, volume, &settings(" \n\t\r"))
                .unwrap()
        );
        assert_eq!(vertices(&session, 0, volume), mesh_before);
        assert!(session.close_text_volume(0, volume, " \n\t").unwrap());
        assert_eq!(session.project().objects()[0].volumes().len(), 1);
        session.load_snapshot(&before_close);
        assert_eq!(session.project().objects()[0].volumes().len(), 2);
    }
}

#[test]
fn emboss_text_close_removes_sole_volume_object_and_collapses_remaining_volume() {
    let mut session = session_with_font();
    let object = session.add_text_object(&settings("X"), None).unwrap();
    let before = session.snapshot();
    assert!(session.close_text_volume(object, 0, "").unwrap());
    assert_eq!(session.project().objects().len(), 1);
    assert!(!session.plates()[0].instances.contains(&(object, 0)));
    session.load_snapshot(&before);
    assert_eq!(session.project().objects().len(), 2);

    let mut session = session_with_font();
    let before = session.snapshot();
    let volume = session
        .add_text_volume(0, ProjectVolumeType::ModelPart, &settings("Y"), None)
        .unwrap();
    let instance_transform = session.project().objects()[0].instances()[0].transform();
    let remaining_transform = session.project().objects()[0].volumes()[0].transform();
    assert!(session.close_text_volume(0, volume, " ").unwrap());
    let item = &session.project().objects()[0];
    assert_eq!(item.volumes().len(), 1);
    assert_eq!(item.volumes()[0].transform(), Transform3d::IDENTITY);
    assert_eq!(
        item.instances()[0].transform(),
        instance_transform.then(remaining_transform)
    );
    session.load_snapshot(&before);
    assert_eq!(session.project().objects()[0].volumes().len(), 1);

    let mut session = session_with_font();
    let error = session
        .add_text_volume(0, ProjectVolumeType::SupportBlocker, &settings("Y"), None)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("part, negative part or modifier")
    );
    session.remove_text_font(FONT_PATH);
    assert!(!session.is_text_font_loaded(FONT_PATH));
    let error = session
        .add_text_volume(0, ProjectVolumeType::ModelPart, &settings("Y"), None)
        .unwrap_err();
    assert!(error.to_string().contains("UnknownFont"));
    assert!(is_text_empty(" \t\n\r"));
}

#[test]
fn emboss_text_close_removes_object_when_text_is_only_part_with_modifiers() {
    let mut session = session_with_font();
    let object = session
        .add_text_object(&settings("OnlyPart"), None)
        .unwrap();
    assert_eq!(session.project().objects().len(), 2);
    session
        .add_text_volume(
            object,
            ProjectVolumeType::ParameterModifier,
            &settings("Mod"),
            None,
        )
        .unwrap();
    assert_eq!(session.project().objects()[object].volumes().len(), 2);
    assert!(session.close_text_volume(object, 0, "").unwrap());
    assert_eq!(session.project().objects().len(), 1);
}
