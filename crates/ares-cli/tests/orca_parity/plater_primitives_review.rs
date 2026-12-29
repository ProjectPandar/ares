//! Review corrections for Add Part: mesh orientation, on-bed drop, assemble
//! update, singular transforms and Precise Seam creation.

use ares_core::plater::PartType;
use ares_core::{
    ConfigOverrides, FanDirection, PlaterSession, PreciseSeamType, PrimitiveShape, ProjectObject,
    ProjectVolumeType, SliceError, create_primitive_mesh,
};

use super::{TWO_PLATES, assert_oracle_like_native, load};

const TWO_INSTANCE: &str = "tests/parity/plater-scale/two-instances.3mf";
const COMPOUND: &str = "tests/parity/placeholder-max-print-z/compound.3mf";

fn patched(
    path: &str,
    edit: impl Fn(&str, &str) -> Option<String>,
) -> Result<PlaterSession, SliceError> {
    let bytes = std::fs::read(crate::runner::repo_root().join(path)).unwrap();
    PlaterSession::load(super::rewrite_archive(&bytes, edit))
}

fn world_min_z(object: &ProjectObject) -> f64 {
    let instance = object.instances()[0].transform();
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .flat_map(|volume| {
            let matrix = instance.then(volume.transform());
            volume
                .mesh()
                .vertices()
                .iter()
                .map(move |vertex| matrix.transform_point(*vertex).z)
        })
        .fold(f64::MAX, f64::min)
}

fn saved_and_slice_like_native(label: &str, session: &PlaterSession) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &reopened, saved, 1);
}

#[test]
fn add_part_uses_the_plain_create_mesh_for_every_shape_and_fan_direction() {
    let sizes = [
        (PrimitiveShape::Cube, vec![8.0, 9.0, 10.0]),
        (PrimitiveShape::Cylinder, vec![8.0, 10.0]),
        (PrimitiveShape::Sphere, vec![8.0]),
        (PrimitiveShape::Cone, vec![8.0, 10.0]),
        (PrimitiveShape::Disc, vec![8.0, 10.0]),
        (PrimitiveShape::Torus, vec![8.0, 4.0]),
    ];
    for (fan_name, fan) in [("left", FanDirection::Left), ("right", FanDirection::Right)] {
        for (shape, size) in &sizes {
            let mut session = patched(TWO_PLATES, |name, text| {
                if name != "Metadata/project_settings.config" {
                    return None;
                }
                let mut config: serde_json::Value = serde_json::from_str(text).unwrap();
                config["fan_direction"] = serde_json::Value::String(fan_name.to_owned());
                Some(serde_json::to_string(&config).unwrap())
            })
            .unwrap();
            assert_eq!(
                session.project().settings().printer.remaining.fan_direction,
                fan
            );
            let added = session
                .add_part((0, 0), *shape, size, PartType::ModelPart)
                .unwrap();
            let volume = &session.project().objects()[0].volumes()[added];
            let expected = create_primitive_mesh(*shape, size, FanDirection::Undefined).unwrap();
            let raw: Vec<[f32; 3]> = expected
                .vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect();
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            for vertex in &raw {
                for (axis, value) in vertex.iter().enumerate() {
                    min[axis] = min[axis].min(f64::from(*value));
                    max[axis] = max[axis].max(f64::from(*value));
                }
            }
            let center: [f32; 3] =
                std::array::from_fn(|axis| ((min[axis] + max[axis]) * 0.5) as f32);
            let expected_vertices: Vec<[f32; 3]> = raw
                .iter()
                .map(|vertex| {
                    [
                        vertex[0] - center[0],
                        vertex[1] - center[1],
                        vertex[2] - center[2],
                    ]
                })
                .collect();
            let actual_vertices: Vec<[f32; 3]> = volume
                .mesh()
                .vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect();
            assert_eq!(
                actual_vertices,
                expected_vertices,
                "{} under {fan_name} fan",
                shape.name()
            );
            assert_eq!(volume.mesh().triangles(), expected.triangles());
        }
    }
}

#[test]
fn change_type_grounds_the_object_when_the_last_model_part_is_floating() {
    let mut session = patched(COMPOUND, |name, text| match name {
        "3D/3dmodel.model" => Some(text.replace("0 0 0.6 7 0 3", "0 0 0.6 7 0 8")),
        "Metadata/model_settings.config" => Some(text.replace(
            "0 0 0.59999999999999998 3 0 0 0 1",
            "0 0 0.59999999999999998 8 0 0 0 1",
        )),
        _ => None,
    })
    .unwrap();
    let object = &session.project().objects()[0];
    let lower = object
        .volumes()
        .iter()
        .position(|volume| {
            volume.volume_type() == ProjectVolumeType::ModelPart
                && (volume.transform().to_column_major()[14] - 1.5).abs() < 1e-6
        })
        .unwrap();
    let upper = object
        .volumes()
        .iter()
        .find(|volume| {
            volume.volume_type() == ProjectVolumeType::ModelPart
                && (volume.transform().to_column_major()[14] - 8.0).abs() < 1e-6
        })
        .unwrap()
        .id();
    let upper_before = world_min_z(object);
    assert!(upper_before.abs() < 1e-6);
    assert!(
        session
            .set_part_type(&[(0, lower)], PartType::ParameterModifier)
            .unwrap()
    );
    let object = &session.project().objects()[0];
    let remaining = object
        .volumes()
        .iter()
        .find(|volume| volume.id() == upper)
        .unwrap();
    assert_eq!(remaining.volume_type(), ProjectVolumeType::ModelPart);
    let min = world_min_z(object);
    assert!(min.abs() < 1e-6, "floating last part should drop: {min}");
}

#[test]
fn add_part_updates_assemble_with_instance_zero_inverse() {
    let mut session = load(TWO_INSTANCE);
    session
        .rotate_instance(0, 1, [0.0, 0.0, std::f64::consts::FRAC_PI_2])
        .unwrap();
    let expected = session.project().objects()[0].instances()[0]
        .assemble()
        .map_or(ares_core::Transform3d::IDENTITY, |(matrix, _)| matrix);
    let added = session
        .add_part(
            (0, 1),
            PrimitiveShape::Cube,
            &[4.0, 4.0, 4.0],
            PartType::ModelPart,
        )
        .unwrap();
    assert!(added < session.project().objects()[0].volumes().len());
    let (assemble, _) = session.project().objects()[0].instances()[0]
        .assemble()
        .unwrap();
    assert_eq!(assemble.to_column_major(), expected.to_column_major());
}

#[test]
fn add_part_rejects_singular_instance_matrices() {
    let mut singular_instance0 = patched(TWO_INSTANCE, |name, text| {
        (name == "3D/3dmodel.model").then(|| {
            text.replace(
                "transform=\"1 0 0 0 1 0 0 0 1 90 110 5\"",
                "transform=\"0 0 0 0 1 0 0 0 1 90 110 5\"",
            )
        })
    })
    .unwrap();
    let volumes = singular_instance0.project().objects()[0].volumes().len();
    assert!(matches!(
        singular_instance0.add_part(
            (0, 1),
            PrimitiveShape::Cube,
            &[4.0, 4.0, 4.0],
            PartType::ModelPart,
        ),
        Err(SliceError::InvalidInput(_))
    ));
    assert_eq!(
        singular_instance0.project().objects()[0].volumes().len(),
        volumes
    );

    let mut singular_instance1 = patched(TWO_INSTANCE, |name, text| {
        (name == "3D/3dmodel.model").then(|| {
            text.replace(
                "transform=\"1 0 0 0 1 0 0 0 1 130 110 5\"",
                "transform=\"0 0 0 0 1 0 0 0 1 130 110 5\"",
            )
        })
    })
    .unwrap();
    let volumes = singular_instance1.project().objects()[0].volumes().len();
    assert!(matches!(
        singular_instance1.add_part(
            (0, 1),
            PrimitiveShape::Cube,
            &[4.0, 4.0, 4.0],
            PartType::ModelPart,
        ),
        Err(SliceError::InvalidInput(_))
    ));
    assert_eq!(
        singular_instance1.project().objects()[0].volumes().len(),
        volumes
    );
}

#[test]
fn add_part_precise_seam_creates_a_center_seam_modifier() {
    let mut session = load(TWO_PLATES);
    let added = session
        .add_part(
            (0, 0),
            PrimitiveShape::Cube,
            &[8.0, 8.0, 8.0],
            PartType::PreciseSeam,
        )
        .unwrap();
    let volume = &session.project().objects()[0].volumes()[added];
    assert_eq!(volume.name(), "Generic-Cube");
    assert_eq!(volume.volume_type(), ProjectVolumeType::ParameterModifier);
    assert_eq!(volume.precise_seam(), Some(PreciseSeamType::Center));
    saved_and_slice_like_native("add-part-precise-seam", &session);
}

#[test]
fn part_type_preflight_reports_refusals_and_noops_without_changing_the_model() {
    let mut session = load(TWO_PLATES);
    let part = session
        .add_part(
            (0, 0),
            PrimitiveShape::Cube,
            &[8.0, 8.0, 8.0],
            PartType::ModelPart,
        )
        .unwrap();
    assert!(
        !session
            .check_part_type(&[(0, part)], PartType::ModelPart)
            .unwrap()
    );
    let base = session.project().objects()[0]
        .volumes()
        .iter()
        .position(|volume| {
            volume.volume_type() == ProjectVolumeType::ModelPart && volume.name() != "Generic-Cube"
        })
        .unwrap();
    assert!(
        session
            .check_part_type(&[(0, part)], PartType::SupportBlocker)
            .unwrap()
    );
    let error = session
        .check_part_type(&[(0, base)], PartType::NegativeVolume)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "The type of the last solid object part cannot be changed."
    );
    assert_eq!(
        session.project().objects()[0].volumes()[base].volume_type(),
        ProjectVolumeType::ModelPart
    );
}
