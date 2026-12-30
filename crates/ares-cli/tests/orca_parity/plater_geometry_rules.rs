//! `Object too large` measurement, volume sorting and 3MF batch rules for
//! geometry add (`Plater.cpp:10377-10403, 10355, 9008-9015`).

use ares_core::{ModelFileDecisions, ModelUnitScale, ProjectVolumeType, read_model_file_geometry};

use super::geometry_add::{
    ENDER3, read_painted_geometry, read_swapped_painted_geometry, size_of, stl_box, stl_cube,
};
use super::load;

#[test]
fn geometry_prepare_measures_too_large_after_unit_and_merge_answers() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let bytes = stl_cube([3000.0, 3000.0, 3000.0]);
    let prepared = session
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert_eq!(prepared.questions().len(), 1);
    let entry = &prepared.questions()[0];
    assert!((entry.ratio - 3000.0 / 218.0).abs() < 1e-4);
    assert!(!entry.scale_mesh);
    let mismatch = session
        .add_geometry_files(prepared, Vec::new())
        .unwrap_err();
    assert_eq!(
        mismatch.to_string(),
        "Object too large answers: expected 1, got 0"
    );
    assert!(session.project().objects().is_empty());

    let mut kept = load(ENDER3);
    kept.delete_all_objects().unwrap();
    let prepared = kept
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    kept.add_geometry_files(prepared, vec![false]).unwrap();
    assert!((size_of(&kept, 0)[0] - 3000.0).abs() < 1e-3);

    let mut scaled = load(ENDER3);
    scaled.delete_all_objects().unwrap();
    let prepared = scaled
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    scaled.add_geometry_files(prepared, vec![true]).unwrap();
    assert!((size_of(&scaled, 0)[0] - 218.0).abs() < 1e-3);

    let mesh_bytes = stl_cube([3_000_000.0, 3_000_000.0, 3_000_000.0]);
    let mut mesh = load(ENDER3);
    mesh.delete_all_objects().unwrap();
    let prepared = mesh
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &mesh_bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert!(prepared.questions()[0].scale_mesh);
    mesh.add_geometry_files(prepared, vec![true]).unwrap();
    assert!((size_of(&mesh, 0)[0] - 218.0).abs() < 1e-2);

    let meters_bytes = stl_box([2.5, 0.05, 0.05], [0.0; 3]);
    let mut raw = load(ENDER3);
    raw.delete_all_objects().unwrap();
    let prepared = raw
        .prepare_geometry_file(
            read_model_file_geometry("meters.stl", &meters_bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    let mut meters = load(ENDER3);
    meters.delete_all_objects().unwrap();
    let decisions = ModelFileDecisions {
        unit_scale: Some(ModelUnitScale::Meters),
        merge_multipart: false,
    };
    let prepared = meters
        .prepare_geometry_file(
            read_model_file_geometry("meters.stl", &meters_bytes).unwrap(),
            decisions,
            true,
        )
        .unwrap();
    assert_eq!(prepared.questions().len(), 1);
    assert!((prepared.questions()[0].ratio - 2500.0 / 218.0).abs() < 1e-4);
    meters.add_geometry_files(prepared, vec![true]).unwrap();
    assert!((size_of(&meters, 0)[0] - 218.0).abs() < 1e-3);

    let left = stl_box([1500.0; 3], [0.0; 3]);
    let right = stl_box([1500.0; 3], [1500.0, 0.0, 0.0]);
    for bytes in [&left, &right] {
        let mut single = load(ENDER3);
        single.delete_all_objects().unwrap();
        let prepared = single
            .prepare_geometry_file(
                read_model_file_geometry("part.stl", bytes).unwrap(),
                ModelFileDecisions::default(),
                true,
            )
            .unwrap();
        assert!(prepared.questions().is_empty());
    }
    let mut merged = load(ENDER3);
    merged.delete_all_objects().unwrap();
    let paired = vec![
        (
            read_model_file_geometry("left.stl", &left).unwrap(),
            ModelFileDecisions::default(),
        ),
        (
            read_model_file_geometry("right.stl", &right).unwrap(),
            ModelFileDecisions::default(),
        ),
    ];
    let prepared = merged.prepare_geometry_files(paired, true, true).unwrap();
    assert_eq!(prepared.questions().len(), 1);
    assert!((prepared.questions()[0].ratio - 3000.0 / 218.0).abs() < 1e-4);
    merged.add_geometry_files(prepared, vec![true]).unwrap();
    assert_eq!(merged.project().objects().len(), 1);
    assert!((size_of(&merged, 0)[0] - 218.0).abs() < 1e-3);
}

#[test]
fn geometry_prepare_sorts_volumes_and_ignores_batch_auto_drop_with_3mf() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let prepared = session
        .prepare_geometry_file(
            read_swapped_painted_geometry(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    session.add_geometry_files(prepared, Vec::new()).unwrap();
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(volumes[0].volume_type(), ProjectVolumeType::ModelPart);
    assert_eq!(
        volumes[1].volume_type(),
        ProjectVolumeType::ParameterModifier
    );

    let mut batch = load(ENDER3);
    batch.delete_all_objects().unwrap();
    let prepared = batch
        .prepare_geometry_files(
            vec![
                (read_painted_geometry(), ModelFileDecisions::default()),
                (
                    read_model_file_geometry("cube.stl", &stl_cube([4.0; 3])).unwrap(),
                    ModelFileDecisions::default(),
                ),
            ],
            true,
            false,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    batch.add_geometry_files(prepared, Vec::new()).unwrap();
    assert_eq!(batch.project().objects().len(), 2);
    assert!(
        batch
            .project()
            .objects()
            .iter()
            .all(|object| object.instances()[0].auto_drop())
    );
}
