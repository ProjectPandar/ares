//! Brim ears geometry parity against `tools/chain-probe/brim-ears.nix`, which
//! compiles the extracted bodies of `GLGizmoBrimEars.cpp`'s geometry methods.

use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::ProjectVolumeType;
use ares_core::brim_ears::{
    BrimEarExPolygon, BrimEarsVolume, BrimPoint, detection_radius_max, find_single, first_layer,
    generate_points, make_polygon,
};
use serde_json::{Value, json};

#[path = "brim_ears_geometry/random.rs"]
mod random;
use random::scene;

type Transform = [[f64; 4]; 4];
type Mesh = (Vec<[f32; 3]>, Vec<[u32; 3]>);

#[derive(Clone)]
struct Volume {
    kind: &'static str,
    mesh: Mesh,
    volume_transform: Transform,
}

#[derive(Clone)]
struct Request {
    polygon: Vec<[i64; 2]>,
    detection_radius: f32,
    max_angle: f32,
    is_outer: bool,
}

#[derive(Clone)]
struct Scene {
    category: &'static str,
    instance: Transform,
    volumes: Vec<Volume>,
    points: Vec<BrimPoint>,
    requests: Vec<Request>,
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / ((1u64 << 53) as f64)
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

fn identity() -> Transform {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn multiply(left: Transform, right: Transform) -> Transform {
    let mut out = [[0.0; 4]; 4];
    for row in 0..4 {
        for column in 0..4 {
            out[row][column] = (0..4).map(|k| left[row][k] * right[k][column]).sum();
        }
    }
    out
}

fn translation(x: f64, y: f64, z: f64) -> Transform {
    let mut m = identity();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

fn rotation_z(angle: f64) -> Transform {
    let (sin, cos) = angle.sin_cos();
    [
        [cos, -sin, 0.0, 0.0],
        [sin, cos, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotation_x(angle: f64) -> Transform {
    let (sin, cos) = angle.sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos, -sin, 0.0],
        [0.0, sin, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotation_y(angle: f64) -> Transform {
    let (sin, cos) = angle.sin_cos();
    [
        [cos, 0.0, sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn scaling(x: f64, y: f64, z: f64) -> Transform {
    let mut m = identity();
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

fn box_mesh(x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> Mesh {
    let (x0, x1) = x;
    let (y0, y1) = y;
    let (z0, z1) = z;
    let vertices = vec![
        [x0 as f32, y0 as f32, z0 as f32],
        [x1 as f32, y0 as f32, z0 as f32],
        [x1 as f32, y1 as f32, z0 as f32],
        [x0 as f32, y1 as f32, z0 as f32],
        [x0 as f32, y0 as f32, z1 as f32],
        [x1 as f32, y0 as f32, z1 as f32],
        [x1 as f32, y1 as f32, z1 as f32],
        [x0 as f32, y1 as f32, z1 as f32],
    ];
    let indices = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    (vertices, indices)
}

fn ring_mesh(outer: f64, inner: f64, height: f64, segments: usize) -> Mesh {
    let mut vertices = Vec::with_capacity(segments * 4);
    for index in 0..segments {
        let angle = 2.0 * std::f64::consts::PI * index as f64 / segments as f64;
        let (sin, cos) = angle.sin_cos();
        for (radius, z) in [(outer, 0.0), (outer, height), (inner, 0.0), (inner, height)] {
            vertices.push([(radius * cos) as f32, (radius * sin) as f32, z as f32]);
        }
    }
    let mut indices = Vec::new();
    for index in 0..segments {
        let next = (index + 1) % segments;
        let base = |i: usize| i * 4;
        let (ob_i, ot_i, ib_i, it_i) = (
            base(index),
            base(index) + 1,
            base(index) + 2,
            base(index) + 3,
        );
        let (ob_j, ot_j, ib_j, it_j) = (base(next), base(next) + 1, base(next) + 2, base(next) + 3);
        // outer wall
        indices.push([ob_i as u32, ob_j as u32, ot_j as u32]);
        indices.push([ob_i as u32, ot_j as u32, ot_i as u32]);
        // inner wall
        indices.push([ib_i as u32, it_j as u32, ib_j as u32]);
        indices.push([ib_i as u32, it_i as u32, it_j as u32]);
        // top and bottom annulus
        indices.push([it_i as u32, ot_i as u32, ot_j as u32]);
        indices.push([it_i as u32, ot_j as u32, it_j as u32]);
        indices.push([ib_i as u32, ob_j as u32, ob_i as u32]);
        indices.push([ib_i as u32, ib_j as u32, ob_j as u32]);
    }
    (vertices, indices)
}

fn transform_json(transform: Transform) -> Value {
    Value::Array(
        transform
            .iter()
            .map(|row| Value::Array(row.iter().copied().map(|v| json!(v)).collect()))
            .collect(),
    )
}

/// Clipper2's closing offset rounds a join coordinate one lattice unit differently
/// from the C++ build on a few thin rings; topology and every other output are exact.
fn assert_layer_close(actual: &[BrimEarExPolygon], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "{label}: polygon count");
    for (polygon, expected) in actual.iter().zip(expected) {
        let contour = expected["contour"].as_array().unwrap();
        assert_eq!(
            polygon.contour.len(),
            contour.len(),
            "{label}: contour points"
        );
        for (point, expected) in polygon.contour.iter().zip(contour) {
            let ex = expected[0].as_i64().unwrap();
            let ey = expected[1].as_i64().unwrap();
            assert!(
                (point[0] - ex).abs() <= 1 && (point[1] - ey).abs() <= 1,
                "{label}: contour {point:?} != {expected}"
            );
        }
        let holes = expected["holes"].as_array().unwrap();
        assert_eq!(polygon.holes.len(), holes.len(), "{label}: hole count");
        for (hole, expected) in polygon.holes.iter().zip(holes) {
            let expected = expected.as_array().unwrap();
            assert_eq!(hole.len(), expected.len(), "{label}: hole points");
            for (point, expected) in hole.iter().zip(expected) {
                let ex = expected[0].as_i64().unwrap();
                let ey = expected[1].as_i64().unwrap();
                assert!(
                    (point[0] - ex).abs() <= 1 && (point[1] - ey).abs() <= 1,
                    "{label}: hole {point:?} != {expected}"
                );
            }
        }
    }
}

fn expolygons_json(polygons: &[BrimEarExPolygon]) -> Value {
    Value::Array(
        polygons
            .iter()
            .map(|polygon| {
                json!({
                    "contour": polygon.contour,
                    "holes": polygon.holes,
                })
            })
            .collect(),
    )
}

fn polygon_json(points: &[[i64; 2]]) -> Value {
    Value::Array(points.iter().map(|point| json!(point)).collect())
}

fn points_json(points: &[BrimPoint]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|point| {
                json!({
                    "position": point.position,
                    "radius": point.head_front_radius,
                })
            })
            .collect(),
    )
}

fn requests_json(requests: &[Request]) -> Value {
    Value::Array(
        requests
            .iter()
            .map(|request| {
                json!({
                    "polygon": request.polygon,
                    "detection_radius": request.detection_radius,
                    "max_angle": request.max_angle,
                    "is_outer": request.is_outer,
                })
            })
            .collect(),
    )
}

fn scene_json(scene: &Scene) -> Value {
    json!({
        "instance_transform": transform_json(scene.instance),
        "volumes": scene.volumes.iter().map(|volume| json!({
            "kind": volume.kind,
            "vertices": volume.mesh.0,
            "indices": volume.mesh.1,
            "volume_transform": transform_json(volume.volume_transform),
        })).collect::<Vec<_>>(),
        "points": points_json(&scene.points),
        "generate_requests": requests_json(&scene.requests),
    })
}

fn probe_path() -> Option<PathBuf> {
    crate::native_environment::binary("ARES_ORCA_BRIM_EARS_BIN")
}

fn run_probe(probe: &Path, scenes: &[Scene]) -> Value {
    let directory = tempfile::Builder::new()
        .prefix("brim-ears-probe-")
        .tempdir()
        .unwrap();
    let input = directory.path().join("input.json");
    let output = directory.path().join("output.json");
    let request = json!({ "scenes": scenes.iter().map(scene_json).collect::<Vec<_>>() });
    std::fs::write(&input, serde_json::to_vec(&request).unwrap()).unwrap();
    let status = Command::new(probe)
        .arg(&input)
        .arg(&output)
        .status()
        .unwrap_or_else(|error| panic!("run brim-ears probe {probe:?}: {error}"));
    assert!(status.success(), "brim-ears probe failed: {status:?}");
    serde_json::from_slice(&std::fs::read(&output).unwrap()).unwrap()
}

#[test]
fn brim_ears_geometry_matches_original_probe_on_random_scenes() {
    let Some(probe) = probe_path() else {
        return;
    };
    let mut rng = Rng::new(0x6670_1228);
    let scenes: Vec<_> = (0..300).map(|index| scene(&mut rng, index)).collect();
    assert_eq!(scenes.len(), 300);
    let receipt = run_probe(&probe, &scenes);
    let package = probe.ancestors().nth(2).unwrap();
    let source_pin =
        std::fs::read_to_string(package.join("share/brim-ears-probe/source-pin")).unwrap();
    assert_eq!(receipt["source_pin"], source_pin.trim());
    let results = receipt["scenes"].as_array().unwrap();
    assert_eq!(results.len(), scenes.len());

    for (index, (scene, original)) in scenes.iter().zip(results).enumerate() {
        let volumes: Vec<BrimEarsVolume> = scene
            .volumes
            .iter()
            .map(|volume| BrimEarsVolume {
                volume_type: match volume.kind {
                    "part" => ProjectVolumeType::ModelPart,
                    "negative" => ProjectVolumeType::NegativeVolume,
                    "modifier" => ProjectVolumeType::ParameterModifier,
                    "support_blocker" => ProjectVolumeType::SupportBlocker,
                    "support_enforcer" => ProjectVolumeType::SupportEnforcer,
                    _ => unreachable!(),
                },
                vertices: &volume.mesh.0,
                indices: &volume.mesh.1,
                instance_transform: scene.instance,
                volume_transform: volume.volume_transform,
            })
            .collect();
        let layer = first_layer(&volumes)
            .unwrap_or_else(|error| panic!("scene {index} {}: {error}", scene.category));
        assert_layer_close(
            &layer,
            &original["first_layer"],
            &format!("scene {index} {} first layer", scene.category),
        );
        let radius_max = detection_radius_max(&layer);
        let expected_max = original["detection_radius_max"].as_f64().unwrap();
        assert!(
            (radius_max - expected_max).abs() <= 1e-9,
            "scene {index} {} detection radius max: {radius_max} != {expected_max}",
            scene.category
        );
        let polygons: Vec<_> = scene
            .points
            .iter()
            .map(|point| make_polygon(*point, scene.instance))
            .collect();
        assert_eq!(
            expolygons_json(&polygons),
            original["make_polygons"],
            "scene {index} {} make_polygon",
            scene.category
        );
        let errors = find_single(&scene.points, &layer, scene.instance).unwrap();
        assert_eq!(
            json!(&errors),
            original["errors"],
            "scene {index} {} find_single",
            scene.category
        );
        let generated = original["generate"].as_array().unwrap();
        assert_eq!(generated.len(), scene.requests.len());
        for (request_index, (request, expected)) in scene.requests.iter().zip(generated).enumerate()
        {
            let mut polygon = request.polygon.clone();
            let ears = generate_points(
                &mut polygon,
                request.detection_radius,
                request.max_angle,
                request.is_outer,
            );
            assert_eq!(
                polygon_json(&polygon),
                expected["polygon"],
                "scene {index} {} request {request_index} simplified polygon",
                scene.category
            );
            assert_eq!(
                polygon_json(&ears),
                expected["ears"],
                "scene {index} {} request {request_index} generated ears",
                scene.category
            );
        }
        if scene.category == "ear-chain" {
            // The first five chain ears are accepted in order; the far ear stays invalid.
            let flags = errors;
            assert!(
                flags[..5].iter().all(|error| !error),
                "scene {index}: chain ear unexpectedly invalid"
            );
            assert!(flags[5], "scene {index}: far ear unexpectedly valid");
        }
    }
}
