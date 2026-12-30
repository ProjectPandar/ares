//! Center-of-mass `its_mass_properties` and `solid_bodies` parity against
//! the libslic3r 2.5.5 probe (`tools/chain-probe/center-of-mass.nix`).

#[path = "center_of_mass/cases.rs"]
mod cases;

use std::process::Command;

use ares_core::Transform3d;
use ares_core::center_of_mass::{MassProperties, MeshInPlace, its_mass_properties, solid_bodies};
use serde_json::{Value, json};

use self::cases::{cases, row_major};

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
