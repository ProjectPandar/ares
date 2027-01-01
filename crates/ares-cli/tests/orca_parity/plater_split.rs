//! Split to objects on multi-volume and multi-instance objects
//! (`docs/architecture/2026-12-22-plater-split-multi-volume.md`):
//! `ModelObject::split` (`Model.cpp:2220-2347`) and
//! `Plater::priv::split_object` (`Plater.cpp:10987-11045`). Native slices the
//! saved post-split project; Ares slices the session edits from the original.

use ares_core::{ConfigOverrides, PlaterSession, ProjectVolumeType, SliceError};

use super::{assert_oracle_like_native, rewrite_archive};
use crate::runner::repo_root;

const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";
const DISCONNECTED: &str = "tests/parity/planar-cut/split-disconnected.3mf";
const NONMODEL: &[(&str, &str)] = &[
    (
        "modifier",
        "tests/parity/planar-cut/split-nonmodel-modifier.3mf",
    ),
    (
        "negative",
        "tests/parity/planar-cut/split-nonmodel-negative.3mf",
    ),
    (
        "support-blocker",
        "tests/parity/planar-cut/split-nonmodel-blocker.3mf",
    ),
    (
        "support-enforcer",
        "tests/parity/planar-cut/split-nonmodel-enforcer.3mf",
    ),
];
const FLAT_PARTS: &[(&str, &str)] = &[
    (
        "flat-solid-sheet2",
        "tests/parity/planar-cut/split-flat-solid-sheet2.3mf",
    ),
    (
        "flat-solid-sheet4",
        "tests/parity/planar-cut/split-flat-solid-sheet4.3mf",
    ),
    (
        "flat-two-solids-sheet",
        "tests/parity/planar-cut/split-flat-two-solids-sheet.3mf",
    ),
];
const FLOATING_AUTO: &str = "tests/parity/planar-cut/split-floating-auto.3mf";
const FLOATING_OFF: &str = "tests/parity/planar-cut/split-floating-off.3mf";
const FLOATING_SECOND: &str = "tests/parity/planar-cut/split-floating-second.3mf";

fn read(path: &str) -> Vec<u8> {
    std::fs::read(repo_root().join(path)).unwrap()
}

/// `clone-multivolume.3mf` with its second component promoted to a model part: two
/// MODEL_PART volumes, one at the identity transform and one translated +10 in X.
fn multi_part() -> PlaterSession {
    let input = read(MULTIVOLUME);
    let input = rewrite_archive(&input, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| text.replacen("subtype=\"negative_part\"", "subtype=\"normal_part\"", 1))
    });
    PlaterSession::load(input).unwrap()
}

fn matrix(session: &PlaterSession, object: usize, instance: usize) -> [f64; 16] {
    session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major()
}

fn assert_close(actual: [f64; 16], expected: [f64; 16]) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() < 1e-9),
        "{actual:?} != {expected:?}"
    );
}

fn translation(matrix: [f64; 16]) -> [f64; 3] {
    [matrix[12], matrix[13], matrix[14]]
}

fn centered(mesh: &ares_core::ProjectMesh) -> bool {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.vertices() {
        let values = [vertex.x, vertex.y, vertex.z];
        for axis in 0..3 {
            min[axis] = min[axis].min(values[axis]);
            max[axis] = max[axis].max(values[axis]);
        }
    }
    (0..3).all(|axis| ((min[axis] + max[axis]) * 0.5).abs() < 1e-6)
}

#[test]
fn plater_split_multivolume_two_instances_like_native() {
    let mut session = multi_part();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    session.increase_instances(0, 1).unwrap();
    assert_eq!(session.plates()[0].instances, vec![(0, 0), (0, 1)]);
    let source = session.project().objects()[0].clone();
    let source_offsets = source
        .instances()
        .iter()
        .map(|instance| translation(instance.transform().to_column_major()))
        .collect::<Vec<_>>();
    assert_eq!(source_offsets, vec![[80.0, 50.0, 6.0], [93.5, 63.5, 6.0]]);

    session.split_to_objects(0, false).unwrap();

    let objects = session.project().objects();
    assert_eq!(objects.len(), 2);
    assert_eq!(
        objects.iter().map(|o| o.id()).collect::<Vec<_>>(),
        vec![4, 5]
    );
    assert_eq!(
        objects
            .iter()
            .map(|o| o.volumes()[0].id())
            .collect::<Vec<_>>(),
        vec![3, 4]
    );
    for (index, object) in objects.iter().enumerate() {
        assert_eq!(object.name(), "cut-prism.stl");
        assert_eq!(object.volumes().len(), 1);
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart
        );
        assert!(centered(object.volumes()[0].mesh()));
        assert_eq!(object.instances().len(), 2);
        let shift = 10.0 * index as f64;
        for (instance, source_offset) in source_offsets.iter().enumerate() {
            let actual = matrix(&session, index, instance);
            let expected = [
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                source_offset[0] + shift,
                source_offset[1],
                source_offset[2],
                1.0,
            ];
            assert_close(actual, expected);
        }
    }
    assert_eq!(
        session.plates()[0].instances,
        vec![(0, 0), (0, 1), (1, 0), (1, 1)]
    );
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("split-multivolume-two-instances", &mut session, oracle, 1);
}

#[test]
fn plater_split_disconnected_two_instances_like_native() {
    let mut session = PlaterSession::load(read(DISCONNECTED)).unwrap();
    session.increase_instances(0, 1).unwrap();
    session.split_to_objects(0, false).unwrap();
    let objects = session.project().objects();
    assert!(objects.len() > 1);
    for object in objects {
        assert_eq!(object.instances().len(), 2);
        assert!(centered(object.volumes()[0].mesh()));
    }
    let plates = session.plates();
    assert_eq!(plates[0].instances.len(), objects.len() * 2);
    let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("split-disconnected-two-instances", &mut session, oracle, 1);
}

#[test]
fn plater_split_refuses_a_single_model_part_with_modifier() {
    // The fixture has one MODEL_PART plus one negative modifier: Native emits one result
    // and leaves the object unchanged.
    let mut session = PlaterSession::load(read(MULTIVOLUME)).unwrap();
    assert!(matches!(
        session.split_to_objects(0, false),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.split_to_objects(9, false),
        Err(SliceError::InvalidInput(_))
    ));
}

#[test]
fn plater_split_to_parts_non_model_volumes_like_native() {
    for (label, path) in NONMODEL {
        let mut session = PlaterSession::load(read(path)).unwrap();
        session
            .split_to_parts(0, 1)
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
        assert_oracle_like_native(&format!("split-parts-{label}"), &mut session, oracle, 1);
    }
}

#[test]
fn plater_split_to_objects_auto_drop_answers_like_native() {
    for (label, path, keep_z) in [
        ("floating-yes", FLOATING_AUTO, true),
        ("floating-no", FLOATING_AUTO, false),
        ("floating-off", FLOATING_OFF, false),
        ("floating-second", FLOATING_SECOND, false),
    ] {
        let mut session = PlaterSession::load(read(path)).unwrap();
        session
            .split_to_objects(0, keep_z)
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
        assert_oracle_like_native(&format!("split-objects-{label}"), &mut session, oracle, 1);
    }
}

#[test]
fn plater_split_to_parts_flat_sheets_like_native() {
    for (label, path) in FLAT_PARTS {
        let mut session = PlaterSession::load(read(path)).unwrap();
        session
            .split_to_parts(0, 0)
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
        assert_oracle_like_native(&format!("split-parts-{label}"), &mut session, oracle, 1);
    }
}
