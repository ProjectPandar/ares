//! Add Models (`Plater::add_file`) and Load... part files
//! (`ObjectList::load_modifier`) through the named model-file boundary.

use ares_core::{
    ArrangeScope, ArrangeSettings, ConfigOverrides, ModelFileDecisions, ModelUnitScale, PartType,
    PlaterSession, ProjectVolumeType, read_model_file,
};

use super::{TWO_PLATES, assert_oracle_like_native, load};

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";

fn stl(center: [f32; 3], size: [f32; 3]) -> Vec<u8> {
    let triangles: [[[f32; 3]; 3]; 12] = [
        [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.]],
        [[0., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
        [[0., 0., 1.], [1., 1., 1.], [1., 0., 1.]],
        [[0., 0., 1.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.]],
        [[0., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.]],
        [[1., 0., 0.], [1., 1., 1.], [1., 0., 1.]],
        [[1., 1., 0.], [0., 1., 0.], [0., 1., 1.]],
        [[1., 1., 0.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 1., 0.], [0., 0., 0.], [0., 0., 1.]],
        [[0., 1., 0.], [0., 0., 1.], [0., 1., 1.]],
    ];
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for [x, y, z] in triangle {
            out.extend_from_slice(&(center[0] + (x - 0.5) * size[0]).to_le_bytes());
            out.extend_from_slice(&(center[1] + (y - 0.5) * size[1]).to_le_bytes());
            out.extend_from_slice(&(center[2] + (z - 0.5) * size[2]).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn saved_and_slice_like_native(label: &str, session: &PlaterSession) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &mut reopened, saved, 1);
}

#[test]
fn add_model_file_appends_on_empty_and_occupied_plate_and_slices_like_native() {
    let bytes = stl([0., 0., 0.], [4., 4., 4.]);
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let objects = session
        .add_model_file(
            read_model_file("part.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert_eq!(objects, [0]);
    let object = &session.project().objects()[0];
    assert_eq!(object.name(), "part.stl");
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(object.volumes()[0].name(), "part.stl");
    assert_eq!(
        object.volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );
    let matrix = object.instances()[0].transform().to_column_major();
    assert_eq!([matrix[12], matrix[13], matrix[14]], [110.0, 110.0, 2.0]);
    let assemble = object.instances()[0]
        .assemble()
        .unwrap()
        .0
        .to_column_major();
    assert_eq!([assemble[12], assemble[13], assemble[14]], [0.0, 0.0, 2.0]);
    assert!(object.instances()[0].auto_drop());
    saved_and_slice_like_native("add-model-empty", &session);

    let second = session
        .add_model_file(
            read_model_file("other.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert_eq!(second, [1]);
    let first_matrix = session.project().objects()[0].instances()[0]
        .transform()
        .to_column_major();
    let second_matrix = session.project().objects()[1].instances()[0]
        .transform()
        .to_column_major();
    assert_eq!([first_matrix[12], first_matrix[13]], [110.0, 110.0]);
    assert_eq!([second_matrix[12], second_matrix[13]], [110.0, 110.0]);
    assert!((first_matrix[14] - second_matrix[14]).abs() < 1e-9);
}

#[test]
fn add_model_file_auto_drop_false_keeps_the_instance_unflagged() {
    let bytes = stl([0., 0., 0.], [4., 4., 4.]);
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    session
        .add_model_file(
            read_model_file("part.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            false,
        )
        .unwrap();
    let instance = &session.project().objects()[0].instances()[0];
    assert!(!instance.auto_drop());
    let matrix = instance.transform().to_column_major();
    assert_eq!([matrix[12], matrix[13], matrix[14]], [110.0, 110.0, 2.0]);
}

#[test]
fn add_model_files_merges_or_keeps_objects_and_slices_like_native() {
    let left = read_model_file("left.stl", &stl([0., 0., 0.], [4., 4., 4.])).unwrap();
    let right = read_model_file("right.stl", &stl([10., 0., 0.], [4., 4., 4.])).unwrap();
    let mut merged = load(ENDER3);
    merged.delete_all_objects().unwrap();
    let added = merged
        .add_model_files(
            vec![
                (left.clone(), ModelFileDecisions::default()),
                (right.clone(), ModelFileDecisions::default()),
            ],
            true,
            true,
        )
        .unwrap();
    assert_eq!(added, [0]);
    assert_eq!(merged.project().objects()[0].volumes().len(), 2);
    saved_and_slice_like_native("add-models-merged", &merged);

    let mut separate = load(ENDER3);
    separate.delete_all_objects().unwrap();
    let added = separate
        .add_model_files(
            vec![
                (left, ModelFileDecisions::default()),
                (right, ModelFileDecisions::default()),
            ],
            false,
            true,
        )
        .unwrap();
    assert_eq!(added, [0, 1]);
    assert_eq!(separate.project().objects().len(), 2);
    separate.translate_instance(1, 0, [40.0, 0.0, 0.0]).unwrap();
    saved_and_slice_like_native("add-models-separate", &separate);

    let mut kept = load(ENDER3);
    kept.delete_all_objects().unwrap();
    let added = kept
        .add_model_files(
            vec![
                (
                    read_model_file("left.stl", &stl([0., 0., 0.], [4., 4., 4.])).unwrap(),
                    ModelFileDecisions::default(),
                ),
                (
                    read_model_file("right.stl", &stl([10., 0., 0.], [4., 4., 4.])).unwrap(),
                    ModelFileDecisions::default(),
                ),
            ],
            false,
            false,
        )
        .unwrap();
    assert_eq!(added.len(), 2);
    assert_eq!(kept.project().objects().len(), 2);
    assert!(
        kept.project()
            .objects()
            .iter()
            .all(|object| !object.instances()[0].auto_drop())
    );
    saved_and_slice_like_native("add-models-keep-z", &kept);
}

#[test]
fn load_part_file_matches_native_placement_and_slices_like_native() {
    let mut session = load(TWO_PLATES);
    let filament = session.project().objects()[0].filament().unwrap_or(0);
    let index = session
        .load_part_file(
            (0, 0),
            "folder/part.stl",
            &stl([8., 0., 0.], [4., 4., 4.]),
            PartType::ModelPart,
        )
        .unwrap();
    let volume = &session.project().objects()[0].volumes()[index];
    assert_eq!(volume.name(), "part.stl");
    assert_eq!(volume.volume_type(), ProjectVolumeType::ModelPart);
    assert_eq!(volume.filament(), Some(filament));
    let matrix = volume.transform().to_column_major();
    assert_eq!([matrix[12], matrix[13], matrix[14]], [8.0, 0.0, 0.0]);
    assert_eq!(volume.source_model_path(), "folder/part.stl");
    saved_and_slice_like_native("load-part-model", &session);
}

#[test]
fn load_part_file_negative_and_modifier_extruder_and_refusals() {
    let mut session = load(TWO_PLATES);
    let negative = session
        .load_part_file(
            (0, 0),
            "hole.stl",
            &stl([0., 0., 0.], [4., 4., 4.]),
            PartType::NegativeVolume,
        )
        .unwrap();
    let volume = &session.project().objects()[0].volumes()[negative];
    assert_eq!(volume.name(), "hole.stl");
    assert_eq!(volume.volume_type(), ProjectVolumeType::NegativeVolume);
    assert_eq!(volume.filament(), Some(0));
    saved_and_slice_like_native("load-part-negative", &session);

    let modifier = session
        .load_part_file(
            (0, 0),
            "modifier.stl",
            &stl([0., 0., 0.], [2., 2., 2.]),
            PartType::ParameterModifier,
        )
        .unwrap();
    assert_eq!(
        session.project().objects()[0].volumes()[modifier].volume_type(),
        ProjectVolumeType::ParameterModifier
    );
    assert!(
        session
            .load_part_file(
                (9, 0),
                "missing.stl",
                &stl([0., 0., 0.], [2., 2., 2.]),
                PartType::NegativeVolume,
            )
            .is_err()
    );
    assert!(
        session
            .load_part_file((0, 0), "bad.stl", b"not an stl", PartType::NegativeVolume,)
            .is_err()
    );
}

fn arrange_settings() -> ArrangeSettings {
    ArrangeSettings {
        distance: 0.0,
        enable_rotation: false,
        allow_multi_materials_on_same_plate: true,
        avoid_extrusion_cali_region: false,
        align_to_y_axis: false,
    }
}

fn added_and_arranged(bytes: &[u8], decisions: ModelFileDecisions) -> [f64; 3] {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    session
        .add_model_file(read_model_file("part.stl", bytes).unwrap(), decisions, true)
        .unwrap();
    assert!(
        session.unprintable_instances().is_empty(),
        "converted instance must stay on the plate"
    );
    assert_eq!(session.plates()[0].instances.len(), 1);
    session
        .arrange(ArrangeScope::All, arrange_settings())
        .unwrap();
    let matrix = session.instance_transform(0, 0).unwrap().to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

#[test]
fn unit_conversion_keeps_instances_on_the_plate_and_arranges_like_millimeters() {
    let mm_position = added_and_arranged(
        &stl([0., 0., 0.], [25.4, 25.4, 25.4]),
        ModelFileDecisions::default(),
    );
    for (name, size, unit) in [
        ("inches.stl", 1.0_f32, ModelUnitScale::Inches),
        ("meters.stl", 0.0254_f32, ModelUnitScale::Meters),
    ] {
        let position = added_and_arranged(
            &stl([0., 0., 0.], [size, size, size]),
            ModelFileDecisions {
                unit_scale: Some(unit),
                merge_multipart: false,
            },
        );
        for (actual, expected) in position.iter().zip(mm_position) {
            assert!((actual - expected).abs() < 1e-3, "{name} arrange position");
        }
    }
}
