//! Add Primitive (`ObjectList::load_shape_object`/`load_mesh_object`,
//! `GUI_ObjectList.cpp:2613-2805`): exact mesh generators, cooling orientation
//! (`Orient.cpp:650-740`), default dialog fields and the added-object channel.

use ares_core::{ConfigOverrides, FanDirection, PlaterSession, PrimitiveShape};
use std::fs;
use std::process::Command;

use super::{assert_oracle_like_native, load};

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const SHAPES: [PrimitiveShape; 6] = [
    PrimitiveShape::Cube,
    PrimitiveShape::Cylinder,
    PrimitiveShape::Sphere,
    PrimitiveShape::Cone,
    PrimitiveShape::Disc,
    PrimitiveShape::Torus,
];
const FANS: [FanDirection; 4] = [
    FanDirection::Undefined,
    FanDirection::Left,
    FanDirection::Right,
    FanDirection::Both,
];

fn empty_plate() -> PlaterSession {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    session
}

fn size_for(shape: PrimitiveShape, index: usize) -> Vec<f64> {
    let side = [0.1, 22.0, 3.333, 100.25][index];
    match shape {
        PrimitiveShape::Cube => vec![side, side * 1.75, side * 0.4],
        PrimitiveShape::Cylinder | PrimitiveShape::Cone | PrimitiveShape::Disc => {
            vec![side, side * (1.25 + index as f64 * 0.5)]
        }
        PrimitiveShape::Sphere => vec![side],
        PrimitiveShape::Torus => vec![side * 0.75, side * 0.25],
    }
}

#[test]
fn primitive_meshes_match_native_generators_and_cooling_orientation() {
    let Some(probe) = crate::native_environment::binary("ARES_PRIMITIVES_BIN") else {
        return;
    };
    let mut cases = Vec::new();
    for shape in SHAPES {
        for index in 0..4 {
            for fan_dir in FANS {
                cases.push(serde_json::json!({
                    "shape": shape.name(),
                    "size": size_for(shape, index),
                    "fan_dir": match fan_dir {
                        FanDirection::Undefined => "undefine",
                        FanDirection::Left => "left",
                        FanDirection::Right => "right",
                        FanDirection::Both => "both",
                    },
                }));
            }
        }
    }
    let root = tempfile::Builder::new()
        .prefix("primitives-probe-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let input = root.path().join("cases.json");
    let output = root.path().join("result.json");
    fs::write(&input, serde_json::to_vec(&cases).unwrap()).unwrap();
    let status = Command::new(&probe)
        .args([input.to_str().unwrap(), output.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(
        status.success(),
        "primitives probe failed in {:?}",
        root.path()
    );
    let result: serde_json::Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(
        result["source_pin"],
        "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a"
    );
    let native = result["cases"].as_array().unwrap();
    assert_eq!(native.len(), cases.len());
    for (index, case) in cases.iter().enumerate() {
        let shape = PrimitiveShape::from_name(case["shape"].as_str().unwrap()).unwrap();
        let size: Vec<f64> = case["size"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_f64().unwrap())
            .collect();
        let fan_dir = FANS[index % 4];
        let mesh = ares_core::create_primitive_mesh(shape, &size, fan_dir).unwrap();
        let vertex_bits: Vec<u64> = mesh
            .vertices()
            .iter()
            .flat_map(|point| {
                [point.x as f32, point.y as f32, point.z as f32]
                    .map(|value| u64::from(value.to_bits()))
            })
            .collect();
        let indices: Vec<u64> = mesh
            .triangles()
            .iter()
            .flatten()
            .map(|&value| u64::from(value))
            .collect();
        assert_eq!(
            case["fan_dir"],
            match fan_dir {
                FanDirection::Undefined => "undefine",
                FanDirection::Left => "left",
                FanDirection::Right => "right",
                FanDirection::Both => "both",
            }
        );
        assert_eq!(
            native[index]["vertex_bits"],
            serde_json::json!(vertex_bits),
            "{} vertices at case {index}",
            shape.name()
        );
        assert_eq!(
            native[index]["indices"],
            serde_json::json!(indices),
            "{} triangles at case {index}",
            shape.name()
        );
    }
}

#[test]
fn primitive_size_fields_use_ten_percent_of_the_larger_bed_side() {
    let session = load(ENDER3);
    let fields = |shape| {
        session
            .primitive_size_fields(shape)
            .into_iter()
            .map(|field| (field.label, field.value))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        fields(PrimitiveShape::Cube),
        [("X", 22.0), ("Y", 22.0), ("Z", 22.0)]
    );
    for shape in [PrimitiveShape::Cylinder, PrimitiveShape::Cone] {
        assert_eq!(fields(shape), [("Diameter", 22.0), ("Height", 22.0)]);
    }
    assert_eq!(fields(PrimitiveShape::Sphere), [("Diameter", 22.0)]);
    assert_eq!(
        fields(PrimitiveShape::Disc),
        [("Diameter", 22.0), ("Height", 0.2)]
    );
    assert_eq!(
        fields(PrimitiveShape::Torus),
        [("Inner diameter", 16.5), ("Tube diameter", 5.5)]
    );
}

#[test]
fn add_primitive_refuses_a_selection_and_invalid_sizes() {
    let mut session = empty_plate();
    assert!(
        session
            .add_primitive(PrimitiveShape::Cube, &[22.0, 22.0, 22.0], true)
            .unwrap()
            .is_none()
    );
    assert!(session.project().objects().is_empty());
    for size in [
        vec![22.0, 22.0],
        vec![22.0, 0.0, 22.0],
        vec![22.0, f64::NAN, 22.0],
        vec![1.0, 2.0, 3.0, 4.0],
    ] {
        assert!(matches!(
            session.add_primitive(PrimitiveShape::Cube, &size, false),
            Err(ares_core::SliceError::InvalidInput(_))
        ));
    }
    assert!(session.project().objects().is_empty());
}

#[test]
fn add_primitive_creates_a_centered_grounded_object_at_the_nearest_empty_cell() {
    let expected = [
        (PrimitiveShape::Cube, 4.4),
        (PrimitiveShape::Cylinder, 19.25),
        (PrimitiveShape::Sphere, 11.0),
        (PrimitiveShape::Cone, 19.25),
        (PrimitiveShape::Disc, 19.25),
        (PrimitiveShape::Torus, 2.75),
    ];
    for (shape, ground_z) in expected {
        let mut fresh = empty_plate();
        let object = fresh
            .add_primitive(shape, &size_for(shape, 1), false)
            .unwrap();
        assert_eq!(object, Some(0));
        let object_index = object.unwrap();
        let added = &fresh.project().objects()[object_index];
        assert_eq!(added.name(), shape.name());
        assert_eq!(added.volumes().len(), 1);
        let volume = &added.volumes()[0];
        assert_eq!(volume.name(), shape.name());
        assert_eq!(
            volume.volume_type(),
            ares_core::ProjectVolumeType::ModelPart
        );
        assert_eq!(volume.filament(), None);
        assert_eq!(added.filament(), Some(1));
        let matrix = volume.transform().to_column_major();
        assert_eq!(
            matrix,
            [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.
            ]
        );
        assert_eq!(added.instances().len(), 1);
        let instance = &added.instances()[0];
        assert!(instance.printable());
        assert!(instance.auto_drop());
        let offset = fresh
            .instance_transform(object_index, 0)
            .unwrap()
            .to_column_major();
        assert_eq!([offset[12], offset[13]], [110.0, 110.0]);
        assert!((offset[14] - ground_z).abs() < 1e-3);
        assert_eq!(fresh.plates()[0].instances, vec![(object_index, 0)]);
        let saved = fresh.save_project(&ConfigOverrides::default()).unwrap();
        let reopened = PlaterSession::load(saved).unwrap();
        assert_eq!(reopened.project().objects().len(), 1);
        assert_eq!(reopened.project().objects()[0].name(), shape.name());
        assert_eq!(
            reopened.project().objects()[0].volumes()[0].name(),
            shape.name()
        );
    }
}

#[test]
fn add_primitive_saved_projects_slice_like_native() {
    for shape in SHAPES {
        let mut session = empty_plate();
        session
            .add_primitive(shape, &size_for(shape, 1), false)
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        let mut reopened = PlaterSession::load(saved.clone()).unwrap();
        assert_oracle_like_native(
            &format!("add-primitive-{}", shape.name().to_lowercase()),
            &mut reopened,
            saved,
            1,
        );
    }
}

#[test]
fn add_primitive_undo_restores() {
    let mut session = empty_plate();
    session
        .add_primitive(PrimitiveShape::Cube, &[22.0, 22.0, 22.0], false)
        .unwrap();
    let snapshot = session.snapshot();
    session
        .add_primitive(PrimitiveShape::Cylinder, &[22.0, 22.0], false)
        .unwrap();
    assert_eq!(session.project().objects().len(), 2);
    session.load_snapshot(&snapshot);
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(session.project().objects()[0].name(), "Cube");
}

#[test]
fn add_primitive_keeps_existing_meshes_shared() {
    let mut session = load(ENDER3);
    let before = session.project().objects()[0].volumes()[0].mesh().clone();
    session
        .add_primitive(PrimitiveShape::Cone, &[22.0, 22.0], false)
        .unwrap();
    let after = &session.project().objects()[0].volumes()[0].mesh();
    assert_eq!(before.vertices().as_ptr(), after.vertices().as_ptr());
    assert_eq!(before.triangles().as_ptr(), after.triangles().as_ptr());
}

#[test]
fn primitive_size_preflight_matches_add_validation() {
    let session = empty_plate();
    assert!(
        session
            .check_primitive_size(PrimitiveShape::Cube, &[22.0, 22.0, 22.0])
            .is_ok()
    );
    for size in [
        vec![22.0, 22.0],
        vec![22.0, 0.0, 22.0],
        vec![22.0, f64::NAN, 22.0],
    ] {
        assert!(matches!(
            session.check_primitive_size(PrimitiveShape::Cube, &size),
            Err(ares_core::SliceError::InvalidInput(_))
        ));
    }
}
