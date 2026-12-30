//! Add Part / Negative Part / Modifier / Support Blocker / Support Enforcer
//! and Change Type (`ObjectList::load_generic_subobject`,
//! `GUI_ObjectList.cpp:2645-2753`; `set_volume_type`, `:6006-6193`).

use ares_core::plater::{PartType, ScaleEdit};
use ares_core::{
    ConfigOverrides, CoordinateType, PlaterSession, PrimitiveShape, ProjectVolumeType,
};

use super::{TWO_PLATES, assert_oracle_like_native, load};

const TWO_INSTANCE: &str = "tests/parity/plater-scale/two-instances.3mf";

fn saved_and_slice_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &mut reopened, saved, plate);
}

#[test]
fn add_part_creates_named_typed_volume_and_slices_like_native() {
    for (index, (part_type, volume_type)) in [
        (PartType::ModelPart, ProjectVolumeType::ModelPart),
        (PartType::NegativeVolume, ProjectVolumeType::NegativeVolume),
        (
            PartType::ParameterModifier,
            ProjectVolumeType::ParameterModifier,
        ),
        (PartType::SupportBlocker, ProjectVolumeType::SupportBlocker),
        (
            PartType::SupportEnforcer,
            ProjectVolumeType::SupportEnforcer,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut session = load(TWO_PLATES);
        let base_mesh = session.project().objects()[0].volumes()[0]
            .mesh()
            .vertices()
            .as_ptr();
        let added = session
            .add_part((0, 0), PrimitiveShape::Cube, &[10.0, 12.0, 14.0], part_type)
            .unwrap();
        let object = &session.project().objects()[0];
        let volume = &object.volumes()[added];
        assert_eq!(volume.name(), "Generic-Cube");
        assert_eq!(volume.volume_type(), volume_type);
        let expected_extruder = if volume_type == ProjectVolumeType::ModelPart {
            object.filament().unwrap_or(0)
        } else {
            0
        };
        assert_eq!(volume.filament(), Some(expected_extruder));
        assert_eq!(object.volumes()[0].mesh().vertices().as_ptr(), base_mesh);
        saved_and_slice_like_native(&format!("add-part-{index}"), &session, 1);
    }
}

#[test]
fn add_part_on_a_rotated_scaled_instance_slices_like_native() {
    let mut session = load(TWO_PLATES);
    session
        .rotate_instance(0, 0, [0.0, 0.0, std::f64::consts::FRAC_PI_2])
        .unwrap();
    session
        .set_scale(
            0,
            0,
            ScaleEdit {
                axis: 0,
                value: 150.0,
                uniform: false,
            },
            CoordinateType::World,
        )
        .unwrap();
    session
        .add_part(
            (0, 0),
            PrimitiveShape::Cylinder,
            &[8.0, 12.0],
            PartType::NegativeVolume,
        )
        .unwrap();
    saved_and_slice_like_native("add-part-rotated-scaled", &session, 1);
}

#[test]
fn add_part_on_a_two_instance_object_slices_like_native() {
    let mut session = load(TWO_INSTANCE);
    assert_eq!(session.project().objects()[0].instances().len(), 2);
    session
        .translate_instance(0, 1, [-110.0, -90.0, 0.0])
        .unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, -5.0]).unwrap();
    session.translate_instance(0, 1, [0.0, 0.0, -5.0]).unwrap();
    let added = session
        .add_part(
            (0, 1),
            PrimitiveShape::Torus,
            &[8.0, 3.0],
            PartType::ParameterModifier,
        )
        .unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes()[added].name(), "Generic-Torus");
    assert_eq!(
        object.volumes()[added].volume_type(),
        ProjectVolumeType::ParameterModifier
    );
    assert_eq!(object.instances().len(), 2);
    let offsets: Vec<[f64; 3]> = object
        .instances()
        .iter()
        .map(|instance| {
            let matrix = instance.transform().to_column_major();
            [matrix[12], matrix[13], matrix[14]]
        })
        .collect();
    let expected = [[90.0, 110.0, 5.0], [110.0, 130.0, 0.05]];
    for (actual, expected) in offsets.iter().zip(expected) {
        for (axis, value) in actual.iter().zip(expected) {
            assert!((axis - value).abs() < 1e-6, "{actual:?} vs {expected:?}");
        }
    }
    saved_and_slice_like_native("add-part-two-instances", &session, 1);
}

#[test]
fn set_part_type_refuses_changing_the_last_model_part_and_noops_same_type() {
    let mut session = load(TWO_PLATES);
    let negative = session
        .add_part(
            (0, 0),
            PrimitiveShape::Cube,
            &[10.0, 10.0, 10.0],
            PartType::NegativeVolume,
        )
        .unwrap();
    assert!(
        !session
            .set_part_type(&[(0, negative)], PartType::NegativeVolume)
            .unwrap()
    );
    assert!(
        session
            .set_part_type(&[(0, negative)], PartType::SupportBlocker)
            .unwrap()
    );
    let model_part = session.project().objects()[0]
        .volumes()
        .iter()
        .position(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .unwrap();
    let error = session
        .set_part_type(&[(0, model_part)], PartType::NegativeVolume)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "The type of the last solid object part cannot be changed."
    );
    assert_eq!(
        session.project().objects()[0].volumes()[model_part].volume_type(),
        ProjectVolumeType::ModelPart
    );
    assert!(
        session
            .set_part_type(&[(0, negative)], PartType::ParameterModifier)
            .unwrap()
    );
    // Now the second part is a modifier and the last model part still cannot leave.
    let error = session
        .set_part_type(&[(0, model_part)], PartType::PreciseSeam)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "The type of the last solid object part cannot be changed."
    );
}

#[test]
fn set_part_type_sorts_changed_volumes_stably_and_slices_like_native() {
    let mut session = load(TWO_PLATES);
    let part = session
        .add_part(
            (0, 0),
            PrimitiveShape::Cube,
            &[8.0, 8.0, 8.0],
            PartType::ModelPart,
        )
        .unwrap();
    session
        .add_part(
            (0, 0),
            PrimitiveShape::Sphere,
            &[8.0],
            PartType::NegativeVolume,
        )
        .unwrap();
    session
        .add_part(
            (0, 0),
            PrimitiveShape::Cone,
            &[8.0, 8.0],
            PartType::ParameterModifier,
        )
        .unwrap();
    assert!(
        session
            .set_part_type(&[(0, part)], PartType::SupportBlocker)
            .unwrap()
    );
    let kinds: Vec<ProjectVolumeType> = session.project().objects()[0]
        .volumes()
        .iter()
        .map(|volume| volume.volume_type())
        .collect();
    assert_eq!(
        kinds,
        [
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::NegativeVolume,
            ProjectVolumeType::ParameterModifier,
            ProjectVolumeType::SupportBlocker,
        ]
    );
    let part = session.project().objects()[0]
        .volumes()
        .iter()
        .position(|volume| volume.name() == "Generic-Cube")
        .unwrap();
    assert!(
        session
            .set_part_type(&[(0, part)], PartType::PreciseSeam)
            .unwrap()
    );
    let kinds: Vec<ProjectVolumeType> = session.project().objects()[0]
        .volumes()
        .iter()
        .map(|volume| volume.volume_type())
        .collect();
    assert_eq!(
        kinds,
        [
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::NegativeVolume,
            ProjectVolumeType::ParameterModifier,
            ProjectVolumeType::ParameterModifier,
        ]
    );
    let seam = session.project().objects()[0]
        .volumes()
        .last()
        .unwrap()
        .precise_seam();
    assert_eq!(seam, Some(ares_core::PreciseSeamType::Center));
    saved_and_slice_like_native("change-part-type-sort", &session, 1);
}
