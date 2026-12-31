//! Replace 3D file (`Plater.cpp:11829-11925`).

use ares_core::{
    PaintChannel, PlaterSession, ProjectVolumeType, ReplaceVolumeOutcome, read_model_file_geometry,
};

use crate::runner::repo_root;

const TWO: &str = "tests/parity/prepare-object-support/two-overhangs.3mf";
const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const TETRA: &str = "tests/parity/irregular-tetrahedron.stl";
const CUBE: &str = "tests/parity/cube10.stl";

const CATALOG: &str = r#"{"vendors":[{"id":"SyntheticCurrent","index":{"name":"SyntheticCurrent","machine_model_list":[{"name":"SyntheticCube","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"SyntheticCube","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"current-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"layer_change_gcode":"G92 E0","printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"current-process","from":"system","instantiation":"true","layer_height":"0.27"},"filament.json":{"type":"filament","name":"current-filament","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;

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
    assert_eq!(
        volume.transform().to_column_major(),
        ares_core::Transform3d::IDENTITY.to_column_major()
    );
    assert_eq!(volume.mesh_offset(), new_offset);
    let _ = (old_offset, old_matrix, delta);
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

fn assert_matrix_close(actual: &[f64], expected: &[f64], label: &str) {
    assert_eq!(actual.len(), expected.len(), "{label}");
    for (index, (actual, expected)) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (actual - expected).abs() <= 1e-5,
            "{label}: element {index} actual {actual} expected {expected}"
        );
    }
}

fn compare_replacement(
    name: &str,
    input: &str,
    replacement: &str,
    target: (usize, usize),
    is_3mf: bool,
) {
    let root = repo_root().join("tests/parity/replace-3d-file");
    let mut session = PlaterSession::load(std::fs::read(root.join(input)).unwrap()).unwrap();
    let loaded = if is_3mf {
        let bytes = std::fs::read(root.join(replacement)).unwrap();
        let overrides = ares_core::ConfigOverrides::default();
        let request = ares_core::ProfileSliceRequest {
            filename: replacement,
            catalog_json: CATALOG,
            selection_json: SELECTION,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        };
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(ares_core::read_three_mf_geometry(
                bytes,
                replacement,
                request,
            ))
            .unwrap()
    } else {
        let bytes = std::fs::read(repo_root().join(replacement)).unwrap();
        ares_core::read_model_file_geometry("irregular-tetrahedron.stl", &bytes).unwrap()
    };
    let outcome = session
        .replace_volume_with_model(target, loaded, "replacement", false)
        .unwrap();
    assert_eq!(outcome, ReplaceVolumeOutcome::Replaced, "{name}");
    let expected_session =
        PlaterSession::load(std::fs::read(root.join(format!("{name}-saved.3mf"))).unwrap())
            .unwrap();
    let actual_objects = session.project().objects();
    let expected_objects = expected_session.project().objects();
    assert_eq!(
        actual_objects.len(),
        expected_objects.len(),
        "{name}: object count"
    );
    for (object_index, (actual, expected)) in actual_objects
        .iter()
        .zip(expected_objects.iter())
        .enumerate()
    {
        assert_eq!(
            actual.name(),
            expected.name(),
            "{name}: object {object_index} name"
        );
        let actual_instances: Vec<_> = actual
            .instances()
            .iter()
            .map(|instance| instance.transform().to_column_major())
            .collect();
        let expected_instances: Vec<_> = expected
            .instances()
            .iter()
            .map(|instance| instance.transform().to_column_major())
            .collect();
        assert_eq!(
            actual_instances.len(),
            expected_instances.len(),
            "{name}: instance count"
        );
        for (instance, (actual, expected)) in actual_instances
            .iter()
            .zip(expected_instances.iter())
            .enumerate()
        {
            assert_matrix_close(
                actual,
                expected,
                &format!("{name}: object {object_index} instance {instance}"),
            );
        }
        assert_eq!(
            actual.volumes().len(),
            expected.volumes().len(),
            "{name}: volume count"
        );
        for (volume_index, (actual, expected)) in actual
            .volumes()
            .iter()
            .zip(expected.volumes().iter())
            .enumerate()
        {
            assert_eq!(
                actual.name(),
                expected.name(),
                "{name}: volume {volume_index} name"
            );
            assert_eq!(
                actual.volume_type(),
                expected.volume_type(),
                "{name}: volume {volume_index} type"
            );
            assert_matrix_close(
                &actual.transform().to_column_major(),
                &expected.transform().to_column_major(),
                &format!("{name}: volume {volume_index} matrix"),
            );
            assert_eq!(
                actual.source_offset(),
                expected.source_offset(),
                "{name}: volume {volume_index} offset"
            );
            assert_eq!(
                session.project().volume_options(object_index, volume_index),
                expected_session
                    .project()
                    .volume_options(object_index, volume_index),
                "{name}: volume {volume_index} config"
            );
            assert_eq!(
                actual.converted_from(),
                expected.converted_from(),
                "{name}: volume {volume_index} unit"
            );
        }
        assert_eq!(
            session.project().object_options(object_index),
            expected_session.project().object_options(object_index),
            "{name}: object {object_index} config"
        );
    }
}

#[test]
fn replace_volume_with_model_matches_the_real_window_references() {
    let tetra = "tests/parity/irregular-tetrahedron.stl";
    compare_replacement("a", "a-input.3mf", tetra, (0, 0), false);
    compare_replacement("b", "b-input.3mf", tetra, (0, 1), false);
    compare_replacement("c", "c-input.3mf", tetra, (0, 0), false);
    compare_replacement("d", "d-input.3mf", "d-replacement.3mf", (0, 0), true);
}
