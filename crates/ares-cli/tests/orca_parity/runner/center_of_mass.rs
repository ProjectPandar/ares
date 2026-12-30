//! Center-of-mass `its_mass_properties` and `solid_bodies` parity against
//! the libslic3r 2.5.5 probe (`tools/chain-probe/center-of-mass.nix`).

use std::path::PathBuf;
use std::process::Command;

use ares_core::Transform3d;
use ares_core::center_of_mass::{MassProperties, MeshInPlace, its_mass_properties, solid_bodies};
use serde_json::{Value, json};

#[derive(Clone)]
struct CaseMesh {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    transform: Transform3d,
    density: f64,
    json: Value,
}

struct Instance {
    solid: usize,
    transform: Transform3d,
    plate: i64,
}

struct Case {
    name: String,
    solids: Vec<CaseMesh>,
    negatives: Vec<CaseMesh>,
    instances: Vec<Instance>,
    slabs: usize,
}

fn row_major(transform: Transform3d) -> [f64; 16] {
    let c = transform.to_column_major();
    [
        c[0], c[4], c[8], c[12], c[1], c[5], c[9], c[13], c[2], c[6], c[10], c[14], c[3], c[7],
        c[11], c[15],
    ]
}

fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>, Value) {
    let mut vertices = Vec::with_capacity(8);
    for i in 0..8 {
        vertices.push([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]);
    }
    let faces: Vec<[u32; 3]> = [
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ]
    .to_vec();
    let json = json!({"min": lo, "max": hi});
    (vertices, faces, json)
}

fn make_mesh(
    mesh: Value,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    transform: Transform3d,
    density: f64,
) -> CaseMesh {
    CaseMesh {
        vertices,
        triangles,
        transform,
        density,
        json: mesh,
    }
}

fn box_case_mesh(lo: [f32; 3], hi: [f32; 3], transform: Transform3d, density: f64) -> CaseMesh {
    let (vertices, triangles, mesh) = box_mesh(lo, hi);
    make_mesh(mesh, vertices, triangles, transform, density)
}

fn real_model(path: &str) -> (Vec<CaseMesh>, Vec<CaseMesh>) {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(repository.join(path)).unwrap();
    let project = ares_core::load_project(&bytes).unwrap();
    let mut solids = Vec::new();
    let mut negatives = Vec::new();
    for object in project.objects() {
        for volume in object.volumes() {
            let negative = volume.volume_type() == ares_core::ProjectVolumeType::NegativeVolume;
            if !negative && volume.volume_type() != ares_core::ProjectVolumeType::ModelPart {
                continue;
            }
            let vertices: Vec<[f32; 3]> = volume
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            let triangles = volume.mesh().triangles().to_vec();
            let mesh = json!({"vertices": vertices, "triangles": triangles});
            let density = 1.24;
            let entry = make_mesh(mesh, vertices, triangles, volume.transform(), density);
            if negative {
                negatives.push(entry)
            } else {
                solids.push(entry)
            }
        }
    }
    (solids, negatives)
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::with_capacity(13);
    cases.push(Case {
        name: "one_part".into(),
        solids: vec![box_case_mesh(
            [-5., 0., 0.],
            [5., 10., 20.],
            Transform3d::IDENTITY,
            1.25,
        )],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "two_touching_parts".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([10., 0., 0.], [20., 10., 10.], Transform3d::IDENTITY, 2.0),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "two_separate_parts".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([12., 0., 0.], [22., 10., 10.], Transform3d::IDENTITY, 2.0),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "overlap_different_densities".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([5., 0., 0.], [15., 10., 10.], Transform3d::IDENTITY, 2.0),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "negative_cuts_part".into(),
        solids: vec![box_case_mesh(
            [0., 0., 0.],
            [20., 10., 10.],
            Transform3d::IDENTITY,
            1.3,
        )],
        negatives: vec![box_case_mesh(
            [8., -1., -1.],
            [12., 11., 11.],
            Transform3d::IDENTITY,
            0.,
        )],
        instances: Vec::new(),
        slabs: 500,
    });
    let mirrored = Transform3d::parse_3mf("-2 0 0 0 1.5 0 0 0 0.5 3 4 5").unwrap();
    cases.push(Case {
        name: "mirrored_scaled_instance".into(),
        solids: vec![box_case_mesh(
            [0., 0., 0.],
            [4., 6., 8.],
            Transform3d::IDENTITY,
            1.4,
        )],
        negatives: Vec::new(),
        instances: vec![Instance {
            solid: 0,
            transform: mirrored,
            plate: 0,
        }],
        slabs: 500,
    });
    let shifted = Transform3d::parse_3mf("1 0 0 0 1 0 0 0 1 50 0 0").unwrap();
    cases.push(Case {
        name: "two_plates".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([-5., -5., 0.], [5., 5., 20.], Transform3d::IDENTITY, 1.5),
        ],
        negatives: Vec::new(),
        instances: vec![
            Instance {
                solid: 0,
                transform: Transform3d::IDENTITY,
                plate: 0,
            },
            Instance {
                solid: 0,
                transform: shifted,
                plate: 1,
            },
        ],
        slabs: 500,
    });
    let mirror_x = Transform3d::parse_3mf("-1 0 0 0 1 0 0 0 1 30 0 0").unwrap();
    cases.push(Case {
        name: "mirrored_assembly_part".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([20., 0., 0.], [30., 10., 10.], mirror_x, 1.5),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    let rotated =
        Transform3d::parse_3mf("0.8660254037844387 0.5 0 -0.5 0.8660254037844387 0 0 0 1 12 7 3")
            .unwrap();
    cases.push(Case {
        name: "rotated_part".into(),
        solids: vec![box_case_mesh([0., 0., 0.], [10., 20., 5.], rotated, 1.2)],
        negatives: Vec::new(),
        instances: vec![Instance {
            solid: 0,
            transform: rotated,
            plate: 0,
        }],
        slabs: 500,
    });
    let (cube_solids, cube_negatives) =
        real_model("tests/parity/mesh-edge-pairing/cube-control.3mf");
    let (overhang_solids, overhang_negatives) =
        real_model("tests/parity/planar-auto-brim-support/auto-grid.3mf");
    for (name, solids, negatives, slabs) in [
        (
            "real_cube_500",
            cube_solids.clone(),
            cube_negatives.clone(),
            500,
        ),
        (
            "real_overhang_500",
            overhang_solids.clone(),
            overhang_negatives.clone(),
            500,
        ),
        ("real_cube_100", cube_solids, cube_negatives, 100),
        (
            "real_overhang_100",
            overhang_solids,
            overhang_negatives,
            100,
        ),
    ] {
        cases.push(Case {
            name: name.into(),
            solids,
            negatives,
            instances: Vec::new(),
            slabs,
        });
    }
    cases
}

fn compare_mass(actual: &MassProperties, expected: &Value, context: &str) {
    assert_eq_bits(actual.mass, &expected["mass"], &format!("{context}.mass"));
    assert_eq_bits(
        actual.volume,
        &expected["volume"],
        &format!("{context}.volume"),
    );
    for (index, name) in ["x", "y", "z"].into_iter().enumerate() {
        assert_eq_bits(
            actual.center[index],
            &expected["center"][index],
            &format!("{context}.center.{name}"),
        );
    }
    for row in 0..3 {
        for column in 0..3 {
            assert_eq_bits(
                actual.spread[row][column],
                &expected["spread"][row][column],
                &format!("{context}.spread[{row}][{column}]"),
            );
        }
    }
}

fn assert_eq_bits(actual: f64, expected: &Value, context: &str) {
    let expected = expected
        .as_f64()
        .unwrap_or_else(|| panic!("{context}: not a number"));
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{context}: actual {actual} expected {expected}"
    );
}

#[test]
fn center_of_mass_matches_libslic3r_probe_exactly() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_CENTER_OF_MASS_BIN") else {
        return;
    };
    let cases = cases();
    let request = json!({
        "cases": cases.iter().map(|case| json!({
            "name": case.name,
            "slabs": case.slabs,
            "solids": case.solids.iter().map(|mesh| json!({
                "mesh": mesh.json,
                "transform": row_major(mesh.transform),
                "density": mesh.density,
            })).collect::<Vec<_>>(),
            "negatives": case.negatives.iter().map(|mesh| json!({
                "mesh": mesh.json,
                "transform": row_major(mesh.transform),
            })).collect::<Vec<_>>(),
            "instances": case.instances.iter().map(|instance| json!({
                "solid": instance.solid,
                "transform": row_major(instance.transform),
                "plate": instance.plate,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>()
    });
    let directory = tempfile::Builder::new()
        .prefix("center-of-mass")
        .tempdir()
        .unwrap();
    let request_path = directory.path().join("request.json");
    std::fs::write(&request_path, serde_json::to_vec(&request).unwrap()).unwrap();
    let output = Command::new(&probe).arg(&request_path).output().unwrap();
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let oracle: Value = serde_json::from_slice(&output.stdout).unwrap();
    let oracle_cases = oracle["cases"].as_array().unwrap();
    assert_eq!(oracle_cases.len(), cases.len());
    for (case, expected) in cases.iter().zip(oracle_cases) {
        assert_eq!(expected["name"], case.name);
        let result = &expected["result"];
        let solids: Vec<MeshInPlace<'_>> = case
            .solids
            .iter()
            .map(|solid| MeshInPlace {
                vertices: &solid.vertices,
                triangles: &solid.triangles,
                transform: solid.transform,
            })
            .collect();
        let negatives: Vec<MeshInPlace<'_>> = case
            .negatives
            .iter()
            .map(|mesh| MeshInPlace {
                vertices: &mesh.vertices,
                triangles: &mesh.triangles,
                transform: mesh.transform,
            })
            .collect();
        let densities: Vec<f64> = case.solids.iter().map(|solid| solid.density).collect();
        for (index, solid) in case.solids.iter().enumerate() {
            let raw = its_mass_properties(&solid.vertices, &solid.triangles);
            compare_mass(
                &raw,
                &result["solids"][index],
                &format!("{}.solids[{index}]", case.name),
            );
            let transformed = raw.transformed(solid.transform);
            compare_mass(
                &transformed,
                &result["transformed"][index],
                &format!("{}.transformed[{index}]", case.name),
            );
        }
        let bodies = solid_bodies(&solids, &densities, &negatives, case.slabs).unwrap();
        let oracle_bodies = result["bodies"].as_array().unwrap();
        assert_eq!(
            bodies.len(),
            oracle_bodies.len(),
            "{}.bodies count",
            case.name
        );
        for (index, (body, expected_body)) in bodies.iter().zip(oracle_bodies).enumerate() {
            let context = format!("{}.bodies[{index}]", case.name);
            compare_mass(
                &body.transformed(Transform3d::IDENTITY),
                &expected_body["mass"],
                &format!("{context}.mass"),
            );
            let local = MassProperties {
                mass: body.mass,
                volume: body.volume,
                center: body.center,
                spread: body.spread,
            };
            compare_mass(&local, &expected_body["local"], &format!("{context}.local"));
            assert_eq_bits(
                body.z_min,
                &expected_body["z_min"],
                &format!("{context}.z_min"),
            );
            assert_eq_bits(
                body.z_max,
                &expected_body["z_max"],
                &format!("{context}.z_max"),
            );
            let hull = expected_body["hull"].as_array().unwrap();
            assert_eq!(body.hull.len(), hull.len(), "{context}.hull count");
            for (point_index, (point, expected_point)) in body.hull.iter().zip(hull).enumerate() {
                assert_eq!(
                    point.x().to_string(),
                    expected_point[0].to_string(),
                    "{context}.hull[{point_index}].x"
                );
                assert_eq!(
                    point.y().to_string(),
                    expected_point[1].to_string(),
                    "{context}.hull[{point_index}].y"
                );
            }
            let box_ = body.bounding_box(Transform3d::IDENTITY);
            assert_eq!(
                box_.defined,
                expected_body["box"]["defined"].as_bool().unwrap()
            );
            for axis in 0..3 {
                assert_eq_bits(
                    box_.min[axis],
                    &expected_body["box"]["min"][axis],
                    &format!("{context}.box.min[{axis}]"),
                );
                assert_eq_bits(
                    box_.max[axis],
                    &expected_body["box"]["max"][axis],
                    &format!("{context}.box.max[{axis}]"),
                );
            }
        }
        for (index, instance) in case.instances.iter().enumerate() {
            let raw = its_mass_properties(
                &case.solids[instance.solid].vertices,
                &case.solids[instance.solid].triangles,
            )
            .transformed(instance.transform);
            compare_mass(
                &raw,
                &result["instances"][index]["mesh_mass"],
                &format!("{}.instances[{index}]", case.name),
            );
        }
    }
}
