//! `docs/architecture/2026-12-22-plater-split-multi-volume.md`: split-to-parts for
//! modifier, negative modifier and support volumes (`ModelVolume::split`, `Model.cpp:2965-3027`).

use ares_core::{PlaterSession, ProjectVolumeType, SliceError};

const FIXTURES: &[(&str, &[u8], ProjectVolumeType)] = &[
    (
        "modifier",
        include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf"),
        ProjectVolumeType::ParameterModifier,
    ),
    (
        "negative",
        include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-negative.3mf"),
        ProjectVolumeType::NegativeVolume,
    ),
    (
        "support blocker",
        include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-blocker.3mf"),
        ProjectVolumeType::SupportBlocker,
    ),
    (
        "support enforcer",
        include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-enforcer.3mf"),
        ProjectVolumeType::SupportEnforcer,
    ),
];

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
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
fn split_to_parts_splits_every_non_model_volume_type() {
    for (label, bytes, kind) in FIXTURES {
        let mut session = load(bytes);
        let object = &session.project().objects()[0];
        assert_eq!(object.volumes().len(), 2, "{label}");
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart,
            "{label}"
        );
        assert_eq!(object.volumes()[1].volume_type(), *kind, "{label}");
        assert!(object.volumes()[1].is_splittable(), "{label}");
        let source = object.volumes()[1].clone();
        let source_name = source.name().to_owned();

        session
            .split_to_parts(0, 1)
            .unwrap_or_else(|error| panic!("{label}: {error}"));

        let object = &session.project().objects()[0];
        // The model part is kept and the selected non-model volume becomes one part per shell.
        assert_eq!(object.volumes().len(), 4, "{label}");
        assert_eq!(
            object.volumes()[0].volume_type(),
            ProjectVolumeType::ModelPart,
            "{label}"
        );
        for (index, volume) in object.volumes()[1..].iter().enumerate() {
            assert_eq!(volume.volume_type(), *kind, "{label} part {index}");
            assert_eq!(
                volume.name(),
                format!("{source_name}_{}", index + 1),
                "{label}"
            );
            assert_eq!(volume.effective_filament(object), 1, "{label} part {index}");
            assert!(centered(volume.mesh()), "{label} part {index}");
            assert!(!volume.is_splittable(), "{label} part {index}");
            assert!(volume.id() > source.id(), "{label} part {index}");
        }
    }
}

#[test]
fn split_to_parts_refuses_a_single_shell_non_model_volume() {
    // The epsilon modifier in drop-parts is one connected shell.
    let mut session = load(include_bytes!(
        "../../../tests/parity/planar-cut/drop-parts.3mf"
    ));
    assert!(!session.project().objects()[0].volumes()[1].is_splittable());
    assert!(matches!(
        session.split_to_parts(0, 1),
        Err(SliceError::InvalidInput(_))
    ));
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
}
