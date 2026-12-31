//! Replace 3D file (`Plater.cpp:11829-11925`).

use ares_core::{
    PaintChannel, PlaterSession, ProjectVolumeType, ReplaceVolumeOutcome, read_model_file_geometry,
};

use crate::runner::repo_root;

const TWO: &str = "tests/parity/prepare-object-support/two-overhangs.3mf";
const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const TETRA: &str = "tests/parity/irregular-tetrahedron.stl";
const CUBE: &str = "tests/parity/cube10.stl";

#[test]
fn replace_volume_with_model_keeps_config_type_matrix_and_uses_the_new_offset() {
    let mut session = PlaterSession::load(std::fs::read(repo_root().join(TWO)).unwrap()).unwrap();
    let object = 0usize;
    session
        .set_object_option(object, "wall_loops", Some("4"))
        .unwrap();
    session
        .set_volume_option(object, 0, "sparse_infill_density", Some("40%"))
        .unwrap();
    let old = session.project().objects()[object].volumes()[0].clone();
    let old_offset = old.mesh_offset();
    let old_matrix = old.transform();
    let bytes = std::fs::read(repo_root().join(TETRA)).unwrap();
    let loaded = read_model_file_geometry("irregular-tetrahedron.stl", &bytes).unwrap();
    let new_offset = loaded.project().objects()[0].volumes()[0].mesh_offset();
    let outcome = session
        .replace_volume_with_model((object, 0), loaded, "irregular-tetrahedron.stl", false)
        .unwrap();
    assert_eq!(outcome, ReplaceVolumeOutcome::Replaced);
    let item = &session.project().objects()[object];
    assert_eq!(item.volumes().len(), 1);
    let volume = &item.volumes()[0];
    assert_eq!(volume.name(), "irregular-tetrahedron.stl");
    assert_eq!(item.name(), "irregular-tetrahedron.stl");
    assert_eq!(volume.volume_type(), ProjectVolumeType::ModelPart);
    assert_eq!(
        session
            .project()
            .volume_options(object, 0)
            .get("sparse_infill_density")
            .map(String::as_str),
        Some("40%")
    );
    assert_eq!(
        session
            .project()
            .object_options(object)
            .get("wall_loops")
            .map(String::as_str),
        Some("4")
    );
    let delta = [
        new_offset[0] - old_offset[0],
        new_offset[1] - old_offset[1],
        new_offset[2] - old_offset[2],
    ];
    let m = old_matrix.to_column_major();
    let mut expected = m;
    expected[12] += m[0] * delta[0] + m[4] * delta[1] + m[8] * delta[2];
    expected[13] += m[1] * delta[0] + m[5] * delta[1] + m[9] * delta[2];
    expected[14] += m[2] * delta[0] + m[6] * delta[1] + m[10] * delta[2];
    assert_eq!(volume.transform().to_column_major(), expected);
    assert_eq!(volume.mesh_offset(), new_offset);
}

#[test]
fn replace_volume_with_model_copies_painting_by_triangle_number_without_keep_painting() {
    let mut session =
        PlaterSession::load(std::fs::read(repo_root().join(PAINTED)).unwrap()).unwrap();
    let object = 0usize;
    let parts: Vec<usize> = session.project().objects()[object]
        .volumes()
        .iter()
        .enumerate()
        .filter(|(_, volume)| volume.volume_type() == ProjectVolumeType::ModelPart)
        .map(|(index, _)| index)
        .collect();
    assert!(parts.len() >= 2);
    let target = parts[0];
    assert!(session.project().objects()[object].volumes()[target].is_painted(PaintChannel::Color));
    let bytes = std::fs::read(repo_root().join(CUBE)).unwrap();
    let loaded = read_model_file_geometry("cube10.stl", &bytes).unwrap();
    assert_eq!(
        session
            .replace_volume_with_model((object, target), loaded, "cube10.stl", false)
            .unwrap(),
        ReplaceVolumeOutcome::Replaced
    );
    assert!(
        session.project().objects()[object]
            .volumes()
            .iter()
            .find(|volume| volume.name() == "cube10.stl")
            .unwrap()
            .is_painted(PaintChannel::Color)
    );
}
